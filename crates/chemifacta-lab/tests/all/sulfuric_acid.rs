//! CH1a laboratory entry: the bell jar runs on the shared core model.
use chemifacta_core::sulfuric_acid::SulfuricAcidModel;
use chemifacta_lab::sulfuric_acid::{
    BellJarObservation, BellJarSetup, PrecipitateObservation, precipitate_code, run_bell_jar,
    sulfate_fraction_from_titration,
};

#[test]
fn bench_units_map_to_the_core_model() {
    let model = SulfuricAcidModel::builtin().unwrap();
    let setup = BellJarSetup {
        nitre_g: 0.2,
        temperature_c: 25.0,
        ..BellJarSetup::default()
    };
    let run = run_bell_jar(&model, &setup).unwrap();
    let core = model.bell_jar(&setup.conditions()).unwrap();
    assert_eq!(run.backend_result(), &core);
    assert!(run.observation_codes().contains(&"reddish_brown_gas"));
}

#[test]
fn barium_test_distinguishes_sulfite_from_sulfate() {
    let model = SulfuricAcidModel::builtin().unwrap();
    let plain = run_bell_jar(&model, &BellJarSetup::default()).unwrap();
    assert_eq!(
        plain.barium_chloride_test(&model).unwrap(),
        PrecipitateObservation::Dissolved
    );
    let nitre = run_bell_jar(
        &model,
        &BellJarSetup {
            nitre_g: 0.2,
            ..BellJarSetup::default()
        },
    )
    .unwrap();
    let outcome = nitre.barium_chloride_test(&model).unwrap();
    assert_eq!(outcome, PrecipitateObservation::Remained);
    assert_eq!(precipitate_code(outcome), "remained");
    assert!(
        nitre
            .observations()
            .contains(&BellJarObservation::BlueFlame)
    );
}

#[test]
fn titration_curve_rises_and_player_calculation_uses_readings_only() {
    let model = SulfuricAcidModel::builtin().unwrap();
    let run = run_bell_jar(
        &model,
        &BellJarSetup {
            nitre_g: 0.2,
            ..BellJarSetup::default()
        },
    )
    .unwrap();
    let mut last = f64::NEG_INFINITY;
    for naoh in [0.0, 0.005, 0.01, 0.02, 0.03, 0.04] {
        let ph = run.titration_ph(&model, naoh).unwrap();
        assert!(ph > last, "{naoh}: {ph}");
        last = ph;
    }
    // The helper divides the player's end point by the weighed sulfur.
    let f = sulfate_fraction_from_titration(0.02, 0.5).unwrap();
    assert!((f - 0.02 / 2.0 / (0.5e-3 / 0.03206)).abs() < 1e-3);
    assert!(sulfate_fraction_from_titration(-1.0, 0.5).is_err());
}

// ---- CH1c-1: replayable bench operations ---------------------------------
use chemifacta_lab::{
    Lab, ObservationKind, Operation, Unit, Warning,
    sulfuric_acid::{
        self as acid, AbsorberDesign, ContactorDesign, LeadChamberPilotConditions,
        NitrousTestConditions, SulfuricEvaluation,
    },
};

fn last_ph(lab: &Lab) -> Option<f64> {
    lab.record()
        .steps
        .iter()
        .flat_map(|s| &s.result.measurements)
        .filter(|m| m.unit == Unit::Ph && m.vessel == acid::DISH)
        .map(|m| m.value)
        .next_back()
}

fn used_ml(lab: &Lab) -> f64 {
    let volumes: Vec<f64> = lab
        .record()
        .steps
        .iter()
        .flat_map(|s| &s.result.measurements)
        .filter(|m| m.unit == Unit::CubicMetre && m.vessel == acid::TITRANT)
        .map(|m| m.value)
        .collect();
    (volumes[0] - volumes[volumes.len() - 1]) * 1e6
}

/// Titrate from the readings only, as the player does: smaller doses when
/// the pH starts to rise quickly.
fn titrate_to_endpoint(lab: &mut Lab) -> usize {
    let mut dose: f64 = 0.01;
    let mut ph = 0.0;
    let mut steps = 0;
    for _ in 0..600 {
        acid::titrate(lab, dose * 1e-6).unwrap();
        steps += 1;
        let next = last_ph(lab).unwrap();
        if next >= acid::ENDPOINT_PH[0] {
            ph = next;
            break;
        }
        let rise = next - ph;
        ph = next;
        if rise > 0.3 {
            dose = (dose / 4.0).max(0.01);
        } else if rise < 0.05 {
            dose = (dose * 2.0).min(5.0);
        }
        if ph > 3.5 && rise > 0.1 {
            dose = dose.min(0.05);
        }
        dose = (dose * 100.0).round() / 100.0;
    }
    assert!(
        (acid::ENDPOINT_PH[0]..=acid::ENDPOINT_PH[1]).contains(&ph),
        "end point pH {ph}"
    );
    steps
}

fn precipitate_outcome(result: &chemifacta_lab::StepResult) -> Option<&ObservationKind> {
    result.observations.iter().map(|o| &o.kind).find(|k| {
        matches!(
            k,
            ObservationKind::PrecipitateDissolvedInAcid
                | ObservationKind::PrecipitateRemainedInAcid
        )
    })
}

fn backend(record: &chemifacta_lab::ExperimentRecord) -> Vec<SulfuricEvaluation> {
    record
        .steps
        .iter()
        .flat_map(|s| &s.result.warnings)
        .filter_map(|w| match w {
            Warning::SulfuricAcid(e) => Some((**e).clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn bench_precipitate_dissolves_without_nitre_and_remains_with_nitre() {
    let mut plain = acid::sulfuric_lab(1).unwrap();
    let burn = acid::burn(&mut plain, &BellJarSetup::default()).unwrap();
    assert!(
        burn.observations
            .iter()
            .any(|o| o.kind == ObservationKind::BlueFlame)
    );
    let test = acid::test_precipitate(&mut plain).unwrap();
    assert_eq!(
        precipitate_outcome(&test),
        Some(&ObservationKind::PrecipitateDissolvedInAcid)
    );
    let mut nitre = acid::sulfuric_lab(2).unwrap();
    let burn = acid::burn(
        &mut nitre,
        &BellJarSetup {
            nitre_g: 0.2,
            ..BellJarSetup::default()
        },
    )
    .unwrap();
    assert!(
        burn.observations
            .iter()
            .any(|o| o.kind == ObservationKind::ReddishBrownGas)
    );
    let test = acid::test_precipitate(&mut nitre).unwrap();
    assert_eq!(
        precipitate_outcome(&test),
        Some(&ObservationKind::PrecipitateRemainedInAcid)
    );
    // The player view carries no true amounts.
    let view = serde_json::to_string(&test.player_view()).unwrap();
    assert!(!view.contains("barium_sulfate") && !view.contains("BaSO4"));
}

#[test]
fn titration_fraction_uses_readings_and_replays_exactly() {
    let setup = BellJarSetup {
        nitre_g: 0.2,
        ..BellJarSetup::default()
    };
    let mut lab = acid::sulfuric_lab(3).unwrap();
    acid::burn(&mut lab, &setup).unwrap();
    acid::test_precipitate(&mut lab).unwrap();
    let steps = titrate_to_endpoint(&mut lab);
    assert!(steps < 200, "{steps} doses");
    let endpoint_ml = used_ml(&lab);
    // Another basis than the weighed sulfur is refused.
    assert!(acid::calculate_fraction(&mut lab, endpoint_ml * 1e-6, 0.4).is_err());
    // An endpoint that disagrees with the burette is refused.
    assert!(acid::calculate_fraction(&mut lab, (endpoint_ml + 1.0) * 1e-6, 0.5).is_err());
    let step = acid::calculate_fraction(&mut lab, endpoint_ml * 1e-6, 0.5).unwrap();
    let m = &step.measurements[0];
    assert_eq!(m.instrument, acid::ANALYSIS);
    // The value is the player's arithmetic: NaOH / 2 / (remaining half) / S.
    let expected = endpoint_ml * 1e-6 * acid::TITRANT_MOL_PER_M3 / 2.0 / 0.5 / (0.5e-3 / 0.03206);
    assert!(
        (m.value - expected).abs() < 2e-3 * expected,
        "{} {expected}",
        m.value
    );
    // The truth (acid + dissolved S(IV)) lies within the stated bound.
    let truth = backend(&lab.record())
        .into_iter()
        .find_map(|e| match e {
            SulfuricEvaluation::BellJar {
                sulfur_to_sulfate_mol,
                ..
            } => Some(sulfur_to_sulfate_mol / (0.5e-3 / 0.03206)),
            _ => None,
        })
        .unwrap();
    assert!(
        m.value >= truth - m.maximum_error - 0.01,
        "{} vs {truth}",
        m.value
    );
    assert!(m.maximum_error > 0.0 && m.maximum_error < 0.05);
    // Save -> load -> same results, bit for bit.
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let back: chemifacta_lab::ExperimentRecord = serde_json::from_str(&json).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.record(), record);
    // A tampered measurement is refused on replay.
    let mut tampered = back.clone();
    let last = tampered.steps.len() - 1;
    tampered.steps[last].result.measurements[0].value += 0.01;
    assert!(Lab::replay(&tampered).is_err());
    // Finite stocks were used.
    let stocks = acid::stock_mol(lab.state()).unwrap();
    assert!(stocks["NaOH"] < acid::INITIAL_TITRANT_M3 * acid::TITRANT_MOL_PER_M3);
    assert!(stocks["S"] < acid::SULFUR_STOCK_KG / 0.03206);
}

#[test]
fn blank_and_no_nitre_titrations() {
    // Sulfur alone: the acid in the water is sulfurous (counted by titration).
    let mut lab = acid::sulfuric_lab(4).unwrap();
    acid::burn(&mut lab, &BellJarSetup::default()).unwrap();
    titrate_to_endpoint(&mut lab);
    let ml = used_ml(&lab);
    let m = acid::calculate_fraction(&mut lab, ml * 1e-6, 0.5)
        .unwrap()
        .measurements[0]
        .clone();
    assert!(m.value > 0.0 && m.value < 0.9, "{}", m.value);
    // Blank: no sulfur, the basis of the experiment it controls.
    let mut blank = acid::sulfuric_lab(5).unwrap();
    acid::burn(
        &mut blank,
        &BellJarSetup {
            sulfur_g: 0.0,
            ..BellJarSetup::default()
        },
    )
    .unwrap();
    titrate_to_endpoint(&mut blank);
    let ml = used_ml(&blank);
    let m = acid::calculate_fraction(&mut blank, ml * 1e-6, 0.5)
        .unwrap()
        .measurements[0]
        .clone();
    assert!(
        m.value.abs() <= m.maximum_error,
        "{} ± {}",
        m.value,
        m.maximum_error
    );
}

#[test]
fn pilot_and_absorber_test_are_replayable_measurements() {
    let conditions = LeadChamberPilotConditions::default();
    let record = acid::run_pilot(&conditions, 9).unwrap();
    assert_eq!(Lab::replay(&record).unwrap().record(), record);
    assert_eq!(acid::run_pilot(&conditions, 9).unwrap(), record);
    let readings = &record.steps[0].result.measurements;
    assert_eq!(readings.len(), 5);
    let conversion = readings
        .iter()
        .find(|m| m.instrument == acid::PILOT_CONVERSION)
        .unwrap();
    assert!(conversion.value > 0.9, "{}", conversion.value);
    // No nitre: no sulfuric acid (no research input exists).
    let none = acid::run_pilot(
        &LeadChamberPilotConditions {
            nitre_per_100_sulfur: 0.0,
            ..conditions
        },
        9,
    )
    .unwrap();
    let c = none.steps[0]
        .result
        .measurements
        .iter()
        .find(|m| m.instrument == acid::PILOT_CONVERSION)
        .unwrap();
    assert!(c.value.abs() <= c.maximum_error, "{}", c.value);
    // Water short: chamber crystals are seen.
    let dry = acid::run_pilot(
        &LeadChamberPilotConditions {
            steam_ratio: 0.5,
            ..conditions
        },
        9,
    )
    .unwrap();
    assert!(
        dry.steps[0]
            .result
            .observations
            .iter()
            .any(|o| o.kind == ObservationKind::ChamberCrystals)
    );
    // Towers.
    let towers = acid::run_pilot(
        &LeadChamberPilotConditions {
            nitre_per_100_sulfur: 4.0,
            glover: true,
            absorber: Some(AbsorberDesign {
                contactor: ContactorDesign::Packed { height_m: 10.0 },
                stages: 0,
            }),
            ..conditions
        },
        9,
    )
    .unwrap();
    assert!(Lab::replay(&towers).is_ok());
    // CH1c-2: with an absorber the pilot reads the absorber's inlet and
    // derives the recovery from the inlet and exit readings; its interval
    // holds the true recovery. Without an absorber there is no such reading.
    let measured = &towers.steps[0].result.measurements;
    assert_eq!(measured.len(), 7);
    let inlet = measured
        .iter()
        .find(|m| m.instrument == acid::PILOT_ABSORBER_INLET)
        .unwrap();
    let exit = measured
        .iter()
        .find(|m| m.instrument == acid::PILOT_EXIT_NOX)
        .unwrap();
    let nox = measured
        .iter()
        .find(|m| m.instrument == acid::PILOT_NOX_RECOVERY)
        .unwrap();
    assert!((nox.value - (1.0 - exit.value / inlet.value)).abs() < 1e-12);
    let truth = backend(&towers)
        .into_iter()
        .find_map(|e| match e {
            SulfuricEvaluation::Pilot {
                nox_recovery_fraction,
                ..
            } => nox_recovery_fraction,
            _ => None,
        })
        .unwrap();
    assert!(
        (nox.value - truth).abs() <= nox.maximum_error && nox.maximum_error < 0.05,
        "{} ± {} vs {truth}",
        nox.value,
        nox.maximum_error
    );
    assert_eq!(nox.calibration, chemifacta_lab::Calibration::Calibrated);
    assert!(
        record.steps[0]
            .result
            .measurements
            .iter()
            .all(|m| m.instrument != acid::PILOT_NOX_RECOVERY
                && m.instrument != acid::PILOT_ABSORBER_INLET)
    );
    // A record made before the inlet meter (CH1c-1) replays as it was.
    let mut bench = acid::sulfuric_plant_lab(9).unwrap().record().initial;
    bench.instruments.remove(acid::PILOT_ABSORBER_INLET);
    let mut old = Lab::new_sulfuric(bench, 9).unwrap();
    old.execute(Operation::RunLeadChamberPilot {
        conditions: LeadChamberPilotConditions {
            nitre_per_100_sulfur: 4.0,
            glover: true,
            absorber: Some(AbsorberDesign {
                contactor: ContactorDesign::Packed { height_m: 10.0 },
                stages: 0,
            }),
            ..conditions
        },
    })
    .unwrap();
    let old = old.record();
    assert_eq!(old.steps[0].result.measurements.len(), 5);
    assert_eq!(
        old.steps[0].result.measurements[..],
        towers.steps[0].result.measurements[..5]
    );
    assert_eq!(Lab::replay(&old).unwrap().record(), old);
    // Absorber test: inlet/outlet readings and the derived recovery bound
    // the true recovery.
    let test = acid::run_absorber_test(&NitrousTestConditions::default(), 3).unwrap();
    let readings = &test.steps[0].result.measurements;
    let recovery = readings
        .iter()
        .find(|m| m.instrument == acid::ABSORBER_RECOVERY)
        .unwrap();
    let truth = backend(&test)
        .into_iter()
        .find_map(|e| match e {
            SulfuricEvaluation::Absorber {
                recovery_fraction, ..
            } => Some(recovery_fraction),
            _ => None,
        })
        .unwrap();
    assert!(
        (recovery.value - truth).abs() <= recovery.maximum_error,
        "{} ± {} vs {truth}",
        recovery.value,
        recovery.maximum_error
    );
    assert!(Lab::replay(&test).is_ok());
    let blank = acid::run_absorber_test(
        &NitrousTestConditions {
            blank: true,
            ..NitrousTestConditions::default()
        },
        3,
    )
    .unwrap();
    let inlet = &blank.steps[0].result.measurements[0];
    assert!(inlet.value.abs() <= inlet.maximum_error);
    assert!(
        blank.steps[0]
            .result
            .measurements
            .iter()
            .all(|m| m.instrument != acid::ABSORBER_RECOVERY)
    );
    // Not a laboratory operation of the ordinary bench.
    let mut plain = Lab::new(chemifacta_lab::Bench::default(), 1).unwrap();
    assert!(
        plain
            .execute(Operation::RunLeadChamberPilot { conditions })
            .is_err()
    );
}
