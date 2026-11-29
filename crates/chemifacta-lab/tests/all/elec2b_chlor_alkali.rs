//! ELEC2b salt cell bench: brine, the diaphragm cell, gas absorption,
//! titrations, bleaching powder, readings only, RT1 times, replay and old
//! records.

use chemifacta_core::electro::{
    FARADAY_C_PER_MOL,
    chlor_alkali::{DiaphragmStop, Liquor, assay},
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, StepResult, Unit,
    Warning,
    chlor_alkali::{
        self, AVAILABLE_CHLORINE, CATHOLYTE_WHOLE, CURRENT_EFFICIENCY, ChlorAlkaliEvaluation,
        ChlorAlkaliEvent, GAS_CHLORINE_SHARE, GAS_OXYGEN_SHARE, GAS_RESIDUE_SHARE,
        NACL_CONCENTRATION, NACL_FRACTION, NAOH_CONCENTRATION, NAOH_FRACTION, chlor_alkali_lab,
        operation_seconds,
    },
    electro::{ElectroEvaluation, ElectroObservation, ElectrodeSide, electro_lab},
};

const T: f64 = 358.15;

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected =
        operation_seconds(&op).or_else(|| chemifacta_lab::electro::operation_seconds(&op));
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    let expected = expected.expect("every operation has a duration");
    assert!(
        (lab.state().elapsed_s - before - expected).abs() < 1e-6,
        "{op:?}"
    );
    r
}

fn mass(lab: &Lab, id: &str) -> f64 {
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    lab.state().lots[id].mass_kg(&e).unwrap()
}

fn reading<'a>(r: &'a StepResult, instrument: &str) -> &'a Measurement {
    r.measurements
        .iter()
        .find(|m| m.instrument == instrument)
        .unwrap_or_else(|| panic!("no reading {instrument}: {:?}", r.measurements))
}

fn truth(r: &StepResult) -> &ChlorAlkaliEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::ChlorAlkali(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .expect("backend evaluation")
}

fn charge_cell(lab: &mut Lab, anode: &str, anode_kg: f64) {
    for (into, water, salt) in [("cat-brine", 0.55, 0.1045), ("an-brine", 0.4, 0.2)] {
        run(
            lab,
            Operation::PrepareSaltBrine {
                solvent: chlor_alkali::WATER.into(),
                solvent_kg: water,
                salt: chlor_alkali::SALT.into(),
                salt_kg: salt,
                into: into.into(),
            },
        );
    }
    let (catholyte_kg, anolyte_kg) = (mass(lab, "cat-brine"), mass(lab, "an-brine"));
    run(
        lab,
        Operation::AssembleDiaphragmCell {
            cell: "salt-cell".into(),
            anode: anode.into(),
            anode_kg,
            cathode: chlor_alkali::IRON_CATHODE.into(),
            cathode_kg: 0.3,
            catholyte: "cat-brine".into(),
            catholyte_kg,
            anolyte: "an-brine".into(),
            anolyte_kg,
            box_salt: chlor_alkali::SALT.into(),
            box_salt_kg: 0.4,
        },
    );
}

fn electrolyse(lab: &mut Lab, hours: f64) -> StepResult {
    run(
        lab,
        Operation::RunDiaphragmCell {
            cell: "salt-cell".into(),
            current_a: 1.5,
            duration_s: hours * 3600.0,
            temperature_k: T,
            anode_gas: "anode-gas".into(),
            cathode_gas: Some("cathode-gas".into()),
        },
    )
}

#[test]
fn salt_cell_gases_titrations_bleaching_powder_and_replay() {
    let mut lab = chlor_alkali_lab(5).unwrap();
    charge_cell(&mut lab, chlor_alkali::CARBON_ANODE, 0.2);
    let seen = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "salt-cell".into(),
        },
    );
    assert!(seen.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::DiaphragmCell(c)) if !c.current_passed
    )));

    let r = electrolyse(&mut lab, 24.0);
    let volts: Vec<f64> = r
        .measurements
        .iter()
        .filter(|m| m.unit == Unit::Volt)
        .map(|m| m.value)
        .collect();
    assert_eq!(volts.len(), 2);
    assert!(volts.iter().all(|v| (2.4..4.2).contains(v)), "{volts:?}");
    assert!(r.measurements.iter().any(|m| m.unit == Unit::Ampere));
    let ChlorAlkaliEvaluation::Run { report, .. } = truth(&r) else {
        panic!("run truth");
    };
    // The player sees no truths.
    let view = r.player_view();
    assert!(view.observations.iter().all(|o| !matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::SaltEvent(
            ChlorAlkaliEvent::SupplyStopped(_)
        ))
    )));

    // Anode gas: absorptions, shares from the readings.
    let g = run(
        &mut lab,
        Operation::AnalyseCellGas {
            gas_lot: "anode-gas".into(),
        },
    );
    let chlorine = reading(&g, GAS_CHLORINE_SHARE);
    let oxygen = reading(&g, GAS_OXYGEN_SHARE);
    let dry = report.cl2_mol + report.o2_mol + report.co2_mol;
    assert!((chlorine.value - report.cl2_mol / dry).abs() <= chlorine.maximum_error);
    assert!((oxygen.value - report.o2_mol / dry).abs() <= oxygen.maximum_error);
    assert!(chlorine.value > 0.5);
    let h = run(
        &mut lab,
        Operation::AnalyseCellGas {
            gas_lot: "cathode-gas".into(),
        },
    );
    assert!(reading(&h, GAS_RESIDUE_SHARE).value > 0.98);
    assert!(h.observations.iter().any(|o| matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::SaltEvent(
            ChlorAlkaliEvent::GasResidue { burns: true }
        ))
    )));
    run(
        &mut lab,
        Operation::WeighElectroElectrode {
            cell: "salt-cell".into(),
            side: ElectrodeSide::Anode,
        },
    );
    run(
        &mut lab,
        Operation::DisassembleElectroCell {
            cell: "salt-cell".into(),
            anode_out: "anode".into(),
            cathode_out: "cathode".into(),
            anolyte_out: "anolyte".into(),
            catholyte_out: Some("catholyte".into()),
        },
    );
    // ELEC2c: the liquor as it came out, for the truths below.
    let elements = chemifacta_core::element::ElementTable::builtin().unwrap();
    let (liquor, _) = Liquor::from_lot(&lab.state().lots["catholyte"], &elements).unwrap();
    let whole_kg = mass(&lab, "catholyte");
    let t = run(
        &mut lab,
        Operation::TitrateCatholyte {
            lot: "catholyte".into(),
            sample_kg: 0.010,
        },
    );
    let naoh = reading(&t, NAOH_FRACTION);
    let nacl = reading(&t, NACL_FRACTION);
    // About 1.6 mol/L NaOH and 2.2 mol/L NaCl after a day.
    assert!((0.03..0.09).contains(&naoh.value), "{naoh:?}");
    assert!((0.07..0.16).contains(&nacl.value), "{nacl:?}");
    assert!(naoh.maximum_error < 0.002);
    // ELEC2c: the whole liquor is weighed first and the current efficiency
    // comes from that weighing, the ammeter and clock and the caustic read.
    let whole = t
        .measurements
        .iter()
        .find(|m| m.vessel == CATHOLYTE_WHOLE)
        .unwrap();
    assert!((whole.value - whole_kg).abs() <= whole.maximum_error);
    let efficiency = reading(&t, CURRENT_EFFICIENCY);
    let truly = liquor.oh_mol / (1.5 * report.run_s / FARADAY_C_PER_MOL);
    assert!(
        (efficiency.value - truly).abs() <= efficiency.maximum_error + 1e-3,
        "{efficiency:?} {truly}"
    );
    assert!((0.5..0.9).contains(&efficiency.value), "{efficiency:?}");
    // mol/L and g/L at 25 C from the two fractions read.
    let (molar, grams) =
        assay::catholyte_concentrations_from_readings(naoh.value, nacl.value).unwrap();
    let shown = reading(&t, NAOH_CONCENTRATION);
    assert_eq!((shown.value, shown.unit), (molar, Unit::MolPerLitre));
    let shown = reading(&t, NACL_CONCENTRATION);
    assert_eq!(
        (shown.value, shown.unit),
        (grams, Unit::KilogramPerCubicMetre)
    );
    assert!((1.0..2.5).contains(&molar) && (80.0..200.0).contains(&grams));
    // A second sample of the same liquor: it is no longer whole.
    let again = run(
        &mut lab,
        Operation::TitrateCatholyte {
            lot: "catholyte".into(),
            sample_kg: 0.010,
        },
    );
    assert!(
        again
            .measurements
            .iter()
            .all(|m| { m.instrument != CURRENT_EFFICIENCY && m.vessel != CATHOLYTE_WHOLE })
    );
    reading(&again, NAOH_CONCENTRATION);

    let b = run(
        &mut lab,
        Operation::AbsorbChlorine {
            lime: chlor_alkali::SLAKED_LIME.into(),
            lime_kg: 0.05,
            gas: "anode-gas".into(),
            temperature_k: 308.15,
            exposure_s: 6.0 * 3600.0,
            into: "powder".into(),
            off_gas: "off-gas".into(),
        },
    );
    let ChlorAlkaliEvaluation::AbsorbChlorine { report: bleach, .. } = truth(&b) else {
        panic!("bleach truth");
    };
    let a = run(
        &mut lab,
        Operation::AssayAvailableChlorine {
            lot: "powder".into(),
            sample_kg: 0.005,
        },
    );
    let found = reading(&a, AVAILABLE_CHLORINE);
    assert!(
        (found.value - bleach.available_chlorine_mass_fraction).abs() <= found.maximum_error,
        "{found:?} {bleach:?}"
    );
    assert!(found.value > 0.2, "{found:?}");
    assert!(a.player_view().measurements.len() >= 3);

    // Save, load and replay (JSON round trip).
    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(replayed.record(), record);
    let prefix = Lab::replay_prefix(&back, 4).unwrap();
    assert_eq!(prefix.record().steps.len(), 4);
}

#[test]
fn salt_cell_refusals_and_supply_cut_out() {
    // The ELEC1b bench has no salt cell.
    let mut plain = electro_lab(1).unwrap();
    assert!(
        plain
            .execute(Operation::AnalyseCellGas {
                gas_lot: "x".into()
            })
            .is_err()
    );
    let mut lab = chlor_alkali_lab(2).unwrap();
    charge_cell(&mut lab, chlor_alkali::MAGNETITE_ANODE, 0.4);
    let before = lab.state().clone();
    let bad = |op: Operation, lab: &mut Lab| -> LabError { lab.execute(op).unwrap_err() };
    let run_op = |current_a: f64, temperature_k: f64, anode: &str, cathode: Option<&str>| {
        Operation::RunDiaphragmCell {
            cell: "salt-cell".into(),
            current_a,
            duration_s: 3600.0,
            temperature_k,
            anode_gas: anode.into(),
            cathode_gas: cathode.map(str::to_owned),
        }
    };
    bad(run_op(6.0, T, "g", None), &mut lab);
    bad(run_op(1.5, 380.0, "g", None), &mut lab);
    bad(run_op(1.5, T, "g", Some("g")), &mut lab);
    bad(run_op(1.5, T, chlor_alkali::SALT, None), &mut lab);
    bad(
        Operation::MeasureOpenCircuitVoltage {
            strings: vec![vec!["salt-cell".into()]],
            wiring_ohm: 0.1,
        },
        &mut lab,
    );
    bad(
        Operation::AbsorbChlorine {
            lime: chlor_alkali::SLAKED_LIME.into(),
            lime_kg: 0.05,
            gas: "none".into(),
            temperature_k: 308.15,
            exposure_s: 60.0,
            into: "p".into(),
            off_gas: "o".into(),
        },
        &mut lab,
    );
    assert_eq!(lab.state(), &before, "refusals change nothing");
    // The hydrogen goes to the hood without a collector; a very long run
    // ends when the supply cuts out.
    let r = lab
        .execute(Operation::RunDiaphragmCell {
            cell: "salt-cell".into(),
            current_a: 1.5,
            duration_s: 8.0 * 86400.0,
            temperature_k: T,
            anode_gas: "g1".into(),
            cathode_gas: None,
        })
        .unwrap();
    assert!(r.observations.iter().any(|o| matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::SaltEvent(
            ChlorAlkaliEvent::SupplyStopped(DiaphragmStop::ConcentrationRange)
        ))
    )));
    assert!(!lab.state().lots.contains_key("cathode-gas"));
    let record = lab.record();
    assert_eq!(Lab::replay(&record).unwrap().state(), lab.state());
}

/// A record written by the code before ELEC2b (main 9a0ded5) loads and
/// replays step by step.
#[test]
fn records_from_before_elec2b_still_replay() {
    let text = include_str!("../fixtures/elec1b-record-before-elec2b.json");
    let record: ExperimentRecord = serde_json::from_str(text).unwrap();
    assert_eq!(record.steps.len(), 5);
    let lab = Lab::replay(&record).unwrap();
    assert_eq!(lab.record(), record);
}

/// ELEC2c: no current efficiency from a catholyte charged with caustic soda.
#[test]
fn a_caustic_charge_gives_no_current_efficiency() {
    let mut lab = chlor_alkali_lab(6).unwrap();
    charge_cell(&mut lab, chlor_alkali::MAGNETITE_ANODE, 0.4);
    electrolyse(&mut lab, 6.0);
    let apart = |lab: &mut Lab, n: u32| {
        run(
            lab,
            Operation::DisassembleElectroCell {
                cell: "salt-cell".into(),
                anode_out: format!("anode-{n}"),
                cathode_out: format!("cathode-{n}"),
                anolyte_out: format!("anolyte-{n}"),
                catholyte_out: Some(format!("catholyte-{n}")),
            },
        )
    };
    apart(&mut lab, 1);
    let (catholyte_kg, anolyte_kg) = (mass(&lab, "catholyte-1"), mass(&lab, "anolyte-1"));
    let (anode_kg, cathode_kg) = (mass(&lab, "anode-1"), mass(&lab, "cathode-1"));
    run(
        &mut lab,
        Operation::AssembleDiaphragmCell {
            cell: "salt-cell".into(),
            anode: "anode-1".into(),
            anode_kg,
            cathode: "cathode-1".into(),
            cathode_kg,
            catholyte: "catholyte-1".into(),
            catholyte_kg,
            anolyte: "anolyte-1".into(),
            anolyte_kg,
            box_salt: chlor_alkali::SALT.into(),
            box_salt_kg: 0.1,
        },
    );
    run(
        &mut lab,
        Operation::RunDiaphragmCell {
            cell: "salt-cell".into(),
            current_a: 1.5,
            duration_s: 3600.0,
            temperature_k: T,
            anode_gas: "anode-gas-2".into(),
            cathode_gas: None,
        },
    );
    apart(&mut lab, 2);
    let t = run(
        &mut lab,
        Operation::TitrateCatholyte {
            lot: "catholyte-2".into(),
            sample_kg: 0.010,
        },
    );
    reading(&t, NAOH_FRACTION);
    assert!(
        t.measurements
            .iter()
            .all(|m| m.instrument != CURRENT_EFFICIENCY)
    );
    let record = lab.record();
    assert_eq!(Lab::replay(&record).unwrap().record(), record);
}
