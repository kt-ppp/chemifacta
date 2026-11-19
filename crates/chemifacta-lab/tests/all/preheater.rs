//! R3a: free and fixed ammonia of the mother liquor on the bench; the
//! pre-heater pilot.
use chemifacta_lab::{
    ammonia_recovery::{FLASK, RecoveryConditions},
    preheater::*,
    *,
};

fn conditions() -> RecoveryConditions {
    RecoveryConditions {
        temperature_k: 373.15,
        steam_ratio_kg_per_kg_water: 1.0,
        contact_time_s: 1800.0,
        ..Default::default()
    }
}

fn amount(inventory: &[ChemicalAmount], formula: &str, phase: Phase) -> f64 {
    inventory
        .iter()
        .filter(|a| a.formula == formula && a.phase == phase)
        .map(|a| a.mol)
        .sum()
}

/// Backend truth: NH3 the distillations delivered to one bottle, mol.
fn delivered(lab: &Lab, bottle: &str) -> f64 {
    lab.record()
        .steps
        .iter()
        .filter(|s| match &s.operation {
            Operation::DistillWithoutLime { absorber, .. }
            | Operation::DistillWithLime { absorber, .. } => absorber == bottle,
            _ => false,
        })
        .flat_map(|s| &s.result.warnings)
        .filter_map(|w| match w {
            Warning::AmmoniaRecovery(e) => Some(e.recovered_nh3_mol),
            _ => None,
        })
        .sum()
}

/// Titrate with the pH readings only: large doses, then 0.01 mL.
fn titrate_to_endpoint(lab: &mut Lab, bottle: &str, start_m3: f64) -> f64 {
    let mut total = start_m3;
    titrate_bottle(lab, bottle, start_m3).unwrap();
    loop {
        let ph = lab
            .record()
            .steps
            .iter()
            .rev()
            .flat_map(|s| &s.result.measurements)
            .find(|m| m.vessel == bottle && m.unit == Unit::Ph)
            .unwrap()
            .value;
        if ph >= 3.8 {
            assert!(ph <= 5.5, "overshot: pH {ph}");
            return total;
        }
        titrate_bottle(lab, bottle, 1e-8).unwrap();
        total += 1e-8;
    }
}

#[test]
fn mother_liquor_sample_is_the_works_filtrate() {
    let per_kg = mother_liquor_per_kg_water().unwrap();
    let nh4 = amount(&per_kg, "NH4^1+", Phase::Aqueous) + amount(&per_kg, "H4N^1+", Phase::Aqueous);
    let lab = mother_liquor_lab(1).unwrap();
    let flask = &lab.state().vessels[FLASK];
    let water: f64 = amount(&flask.inventory, "H2O", Phase::Liquid) * 0.018015;
    assert!((water - 0.01).abs() < 1e-12, "{water}");
    // Fixed (chloride) ammonium about 4.6 of 5 mol NH3 per kg brine water;
    // free ammonia and carbonate about 1:1 (ammonium bicarbonate).
    let cl = amount(&per_kg, "Cl^1-", Phase::Aqueous);
    let na = amount(&per_kg, "Na^1+", Phase::Aqueous);
    assert!(cl > na && cl - na > 4.0, "{per_kg:?} {nh4}");
}

#[test]
fn two_stage_distillation_separates_free_and_fixed_ammonia() {
    let mut lab = mother_liquor_lab(7).unwrap();
    // Under R3d (condensate diluting the cooled flask on every batch), slightly
    // higher steam ratio clears carbonate in 11 passes and strips fixed NH3
    // in 7 passes within the finite 1 kg boiler stock.
    let free_cond = RecoveryConditions {
        steam_ratio_kg_per_kg_water: 1.2,
        ..conditions()
    };
    // The first lime-free distillation, gas through barium hydroxide.
    let first = distill_without_lime(&mut lab, ABSORBER_FREE, true, &free_cond).unwrap();
    assert!(
        first
            .observations
            .iter()
            .any(|o| o.vessel == BARIUM && o.kind == ObservationKind::WhitePrecipitateFormed)
    );
    let view = serde_json::to_string(&first.player_view()).unwrap();
    assert!(!view.contains("preheater_co2") && !view.contains("recovered_nh3"));
    for _ in 0..9 {
        distill_without_lime(&mut lab, ABSORBER_FREE, false, &free_cond).unwrap();
    }
    // The carbonate is gone: no precipitate any more.
    let last = distill_without_lime(&mut lab, ABSORBER_FREE, true, &free_cond).unwrap();
    assert!(
        last.observations
            .iter()
            .any(|o| o.kind == ObservationKind::NoPrecipitateFormed)
    );
    // Lime, then distillation continued into the second bottle.
    let mut limed =
        distill_with_lime(&mut lab, ABSORBER_FIXED, true, 0.004, &conditions()).unwrap();
    assert!(
        limed
            .observations
            .iter()
            .any(|o| o.kind == ObservationKind::NoPrecipitateFormed)
    );
    for _ in 0..4 {
        limed = distill_with_lime(&mut lab, ABSORBER_FIXED, false, 0.0, &conditions()).unwrap();
    }
    let _ = limed;
    // Free: acid 0.02 mol, the delivered NH3 neutralised part of it.
    let free_truth = delivered(&lab, ABSORBER_FREE);
    let fixed_truth = delivered(&lab, ABSORBER_FIXED);
    let start = (FREE_ACID_MOL - free_truth) / TITRANT_MOL_PER_M3 - 2e-7;
    let endpoint = titrate_to_endpoint(&mut lab, ABSORBER_FREE, (start * 1e8).round() / 1e8);
    let free = calculate_ammonia(&mut lab, ABSORBER_FREE, (endpoint * 1e8).round() / 1e8)
        .unwrap()
        .measurements
        .remove(0);
    assert_eq!(free.unit, Unit::KilogramPerCubicMetre);
    let free_truth_g_l = free_truth * 17.031 / 0.01;
    assert!(
        (free.value - free_truth_g_l).abs() <= free.maximum_error,
        "{} {free_truth_g_l} {}",
        free.value,
        free.maximum_error
    );
    let start = (FIXED_ACID_MOL - fixed_truth) / TITRANT_MOL_PER_M3 - 2e-7;
    let endpoint = titrate_to_endpoint(&mut lab, ABSORBER_FIXED, (start * 1e8).round() / 1e8);
    let fixed = calculate_ammonia(&mut lab, ABSORBER_FIXED, (endpoint * 1e8).round() / 1e8)
        .unwrap()
        .measurements
        .remove(0);
    let fixed_truth_g_l = fixed_truth * 17.031 / 0.01;
    assert!((fixed.value - fixed_truth_g_l).abs() <= fixed.maximum_error);
    // The sample: free about 9 g/L, fixed about 99 g/L (the works' liquor).
    let per_kg = mother_liquor_per_kg_water().unwrap();
    let sample_fixed = (amount(&per_kg, "Cl^1-", Phase::Aqueous)
        - amount(&per_kg, "Na^1+", Phase::Aqueous))
        * 0.01
        * 17.031
        / 0.01;
    assert!(fixed.value > free.value * 5.0);
    assert!(
        (fixed.value - sample_fixed).abs() < 0.02 * sample_fixed,
        "{} {sample_fixed}",
        fixed.value
    );
    eprintln!(
        "R3a bench: free {:.3} ± {:.3} g/L (truth {free_truth_g_l:.3}), fixed {:.3} ± {:.3} g/L (truth {fixed_truth_g_l:.3}, sample {sample_fixed:.3})",
        free.value, free.maximum_error, fixed.value, fixed.maximum_error
    );
    // A wrong endpoint is refused.
    assert!(calculate_ammonia(&mut lab, ABSORBER_FIXED, endpoint + 1e-6).is_err());
    // The barium carbonate on the filter weighs about CO2 x M(BaCO3).
    lab.execute(Operation::Filter {
        from: BARIUM.into(),
        filtrate: FILTRATE.into(),
        paper: FILTER.into(),
    })
    .unwrap();
    let weighed = lab
        .execute(Operation::Measure {
            vessel: FILTER.into(),
            instrument: BALANCE.into(),
            tare_kg: lab.state().vessels[FILTER].spec.tare_kg,
        })
        .unwrap()
        .measurements
        .remove(0);
    let co2_truth: f64 = lab
        .record()
        .steps
        .iter()
        .flat_map(|s| &s.result.warnings)
        .filter_map(|w| match w {
            Warning::AmmoniaRecovery(e) => Some(e.preheater_co2_mol),
            _ => None,
        })
        .take(1)
        .sum();
    assert!(
        (weighed.value - co2_truth * 0.197_336).abs() < 1e-6,
        "{} {}",
        weighed.value,
        co2_truth
    );
    eprintln!(
        "R3a bench: BaCO3 {:.4} g (CO2 of the first distillation {co2_truth:.6} mol)",
        weighed.value * 1000.0
    );
    // Exact replay and JSON round trip.
    let record = lab.record();
    let bytes = serde_json::to_vec(&record).unwrap();
    let restored: ExperimentRecord = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(Lab::replay(&restored).unwrap().record(), record);
}

#[test]
fn lime_present_refuses_the_lime_free_distillation_and_stocks_are_finite() {
    let mut lab = mother_liquor_lab(3).unwrap();
    let short_gas_contact = RecoveryConditions {
        contact_time_s: 30.0,
        ..conditions()
    };
    distill_with_lime(&mut lab, ABSORBER_FIXED, false, 0.006, &short_gas_contact).unwrap();
    assert_eq!(
        lab.state().elapsed_s,
        short_gas_contact.lime_stage.residence_time_s
    );
    // Lime in the flask is refused, but it is not a short stock.
    let refused = distill_without_lime(&mut lab, ABSORBER_FREE, false, &conditions());
    assert!(matches!(&refused, Err(e) if !matches!(e, LabError::InsufficientStock(_))));
    // R3b.1: a finite stock running out has its own error type.
    assert!(matches!(
        distill_with_lime(&mut lab, ABSORBER_FIXED, false, 1.0, &conditions()),
        Err(LabError::InsufficientStock(Stock::Lime))
    ));
    let mut lab = mother_liquor_lab(4).unwrap();
    let steamy = RecoveryConditions {
        steam_ratio_kg_per_kg_water: 100.0,
        ..conditions()
    };
    let mut result = Ok(());
    for _ in 0..6 {
        result = distill_without_lime(&mut lab, ABSORBER_FREE, false, &steamy).map(|_| ());
        if result.is_err() {
            break;
        }
    }
    assert_eq!(result, Err(LabError::InsufficientStock(Stock::BoilerWater)));
}

#[test]
fn pilot_readings_follow_the_preheater() {
    let base = RecoveryConditions {
        lime_stoichiometric_ratio: 1.0,
        ..RecoveryConditions::improved()
    };
    let mut last: Option<(f64, f64, f64)> = None;
    for stages in [0, 1, 3, 6] {
        let c = RecoveryConditions {
            preheater_stages: stages,
            ..base
        };
        let pilot = run_preheater_pilot(&c, 100.0, 11).unwrap();
        pilot.validate().unwrap();
        assert_eq!(pilot.conditions(), Some(&c));
        let read = |id: &str| {
            pilot
                .readings()
                .iter()
                .find(|m| m.instrument == id)
                .unwrap()
                .value
        };
        let co2 = read(PILOT_PREHEATER_CO2);
        let carbonate = read(PILOT_LIME_STAGE_CARBONATE);
        let limestone = read(PILOT_LIMESTONE);
        eprintln!(
            "R3a pilot: trays {stages}: CO2 {co2:.3} kg/day, lime-stage carbonate {carbonate:.2} g/L, limestone {limestone:.1} kg/t"
        );
        if stages == 0 {
            assert!(co2.abs() <= 0.01);
        }
        if let Some((c0, k0, l0)) = last {
            // kg/day is per the batch's run time (R1 rule): more trays run
            // longer, so the rate need not grow; the carbonate and the
            // limestone fall.
            assert!(
                co2 > 0.0 && c0 >= -0.01 && carbonate < k0 && limestone < l0,
                "{stages}"
            );
        }
        last = Some((co2, carbonate, limestone));
        // Deterministic.
        assert_eq!(
            run_preheater_pilot(&c, 100.0, 11).unwrap().readings(),
            pilot.readings()
        );
    }
    // The R1 conditions JSON keeps no pre-heater field when 0.
    let json = serde_json::to_string(&base).unwrap();
    assert!(!json.contains("preheater"));
    let three = RecoveryConditions {
        preheater_stages: 3,
        ..base
    };
    let back: RecoveryConditions =
        serde_json::from_str(&serde_json::to_string(&three).unwrap()).unwrap();
    assert_eq!(back, three);
}

// PROC4 replaces instantaneous lime chemistry even without a preheater.
// Current records replay strictly; archived observations remain unchanged.

fn r1_evaluation(
    record: &ExperimentRecord,
) -> chemifacta_lab::ammonia_recovery::RecoveryEvaluation {
    record
        .steps
        .iter()
        .flat_map(|s| &s.result.warnings)
        .find_map(|w| match w {
            Warning::AmmoniaRecovery(e) => Some(e.clone()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn zero_trays_lab_retains_its_readings_and_replays_new_finite_physics() {
    use chemifacta_lab::ammonia_recovery::{distill, recovery_lab};
    let c = RecoveryConditions {
        temperature_k: 373.15,
        steam_ratio_kg_per_kg_water: 1.0,
        contact_time_s: 1800.0,
        ..Default::default()
    };
    let reference = recovery_lab(10).unwrap();
    let mut bench = reference.state().clone();
    bench
        .instruments
        .get_mut(chemifacta_lab::ammonia_recovery::PH_METER)
        .unwrap()
        .random_half_width = 0.02;
    let mut lab = Lab::new_brine(bench, 10).unwrap();
    distill(&mut lab, &c).unwrap();
    let e = r1_evaluation(&lab.record());
    assert!(e.recovery_fraction > 0.0 && e.recovery_fraction < 1.0);
    assert!(e.lime_model_quality.is_some());
    assert_eq!(
        e.conditions.lime_stage.flow,
        chemifacta_core::ammonia_recovery::LimeFlow::Batch
    );
    // Include direct noisy readings to verify the archived RNG continuation.
    chemifacta_lab::ammonia_recovery::titrate(&mut lab, 1e-8).unwrap();
    let record = lab.record();
    assert_eq!(record, Lab::replay(&record).unwrap().record());
    // Historical readings remain stored observations, never rerun with new
    // true kinetics and silently replaced during archive validation.
    let mut old = record;
    for step in &mut old.steps {
        for w in &mut step.result.warnings {
            if let Warning::AmmoniaRecovery(e) = w {
                e.lime_model_quality = None;
                e.warnings = vec!["PROC3: no lime dissolution kinetics".into()];
            }
        }
    }
    let bytes = serde_json::to_vec(&old).unwrap();
    let restored = serde_json::from_slice(&bytes).unwrap();
    let mut archived = Lab::replay(&restored).unwrap();
    assert_eq!(old, archived.record());
    let measurement = Operation::Measure {
        vessel: chemifacta_lab::ammonia_recovery::ABSORBER.into(),
        instrument: chemifacta_lab::ammonia_recovery::PH_METER.into(),
        tare_kg: 0.0,
    };
    for _ in 0..4 {
        assert_eq!(
            lab.execute(measurement.clone()).unwrap(),
            archived.execute(measurement.clone()).unwrap()
        );
    }
    let mut broken = old.clone();
    broken.steps[0]
        .result
        .after
        .elements_mol
        .insert("N".into(), 999.0);
    assert!(Lab::replay(&broken).is_err());
    let mut broken = old;
    broken.steps[0].result.heat.before_j += 1000.0;
    broken.steps[0].result.heat.after_j += 1000.0;
    assert!(Lab::replay(&broken).is_err());

    // Pre-R3d (PROC4-era, without R3d warning) bench records retain their saved
    // observations verbatim via archival validation, whereas R3d records replay
    // strictly.
    let mut pre_r3d = lab.record();
    for step in &mut pre_r3d.steps {
        for w in &mut step.result.warnings {
            if let Warning::AmmoniaRecovery(e) = w {
                e.warnings.retain(|x| !x.starts_with("R3d:"));
                e.recovery_fraction = (e.recovery_fraction * 0.5).max(0.01);
            }
        }
    }
    let mut archived_r3d = Lab::replay(&pre_r3d).unwrap();
    assert_eq!(pre_r3d, archived_r3d.record());
    assert_eq!(
        lab.execute(measurement.clone()).unwrap(),
        archived_r3d.execute(measurement).unwrap(),
    );
    // Strict replay rejects altering a post-R3d step evaluation.
    let mut strict = lab.record();
    for w in &mut strict.steps[0].result.warnings {
        if let Warning::AmmoniaRecovery(e) = w {
            e.recovery_fraction *= 0.5;
        }
    }
    assert!(Lab::replay(&strict).is_err());
}

#[test]
fn zero_trays_pilot_is_deterministic_with_the_new_defaults() {
    use chemifacta_lab::ammonia_recovery::{ContactorDesign, run_pilot};
    let mut packed = RecoveryConditions::improved();
    packed.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    packed.absorber.contactor = packed.contactor;
    for c in [RecoveryConditions::improved(), packed] {
        let a = run_pilot(&c, 100.0, 7).unwrap();
        let b = run_pilot(&c, 100.0, 7).unwrap();
        assert_eq!(a, b);
        let e = a.evaluation().unwrap();
        assert!(e.lime_model_quality.is_some());
        assert!(e.steam_kg > 3.0); // explicitly metered milk water accompanies the feed
        assert!(e.energy_residual_j.abs() < 1e-6);
    }
}

#[test]
fn zero_trays_factory_excess_can_improve_finite_lime_utilization() {
    use chemifacta_lab::ammonia_recovery::ContactorDesign;
    use chemifacta_process::{
        ProcessModel,
        soda::{SodaRoute, SodaSettings},
    };
    let model = ProcessModel::soda().unwrap();
    for packed in [false, true] {
        let mut c = RecoveryConditions::improved();
        if packed {
            c.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
            c.absorber.contactor = c.contactor;
        }
        let solve = |c| {
            SodaSettings {
                ammonia_recovery_conditions: Some(c),
                ..Default::default()
            }
            .solve(&model, SodaRoute::Solvay)
            .unwrap()
        };
        c.lime_stoichiometric_ratio = 1.0;
        let (_, _, a) = solve(c);
        c.lime_stoichiometric_ratio = 1.35;
        let (_, _, b) = solve(c);
        assert!(b.raw_materials_kg_per_t["CaCO3"] > a.raw_materials_kg_per_t["CaCO3"]);
        assert!(b.ammonia_recovery_fraction.unwrap() > a.ammonia_recovery_fraction.unwrap());
        assert!(b.fuel_energy_gj_per_t > a.fuel_energy_gj_per_t);
    }
}
