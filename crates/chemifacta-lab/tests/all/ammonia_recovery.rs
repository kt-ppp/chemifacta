use chemifacta_lab::{ammonia_recovery::*, *};

fn conditions() -> RecoveryConditions {
    RecoveryConditions {
        lime_stoichiometric_ratio: 1.1,
        temperature_k: 373.15,
        stages: 12,
        stage_efficiency: 0.65,
        steam_ratio_kg_per_kg_water: 1.0,
        contact_time_s: 1800.0,
        ..Default::default()
    }
}
fn model_fraction(lab: &Lab) -> f64 {
    lab.record()
        .steps
        .iter()
        .flat_map(|s| &s.result.warnings)
        .find_map(|w| {
            if let Warning::AmmoniaRecovery(e) = w {
                Some(e.recovery_fraction)
            } else {
                None
            }
        })
        .unwrap()
}

#[test]
fn finite_distillation_back_titration_and_replay() {
    let mut lab = recovery_lab(10).unwrap();
    assert!(calculate_recovery(&mut lab, 0.0001).is_err());
    let initial = lab.totals().unwrap();
    let result = distill(&mut lab, &conditions()).unwrap();
    assert_eq!(
        initial.elements_mol.keys().collect::<Vec<_>>(),
        lab.totals()
            .unwrap()
            .elements_mol
            .keys()
            .collect::<Vec<_>>()
    );
    let fraction = model_fraction(&lab);
    assert!(fraction > 0.5, "{fraction}");
    let view = serde_json::to_string(&result.player_view()).unwrap();
    assert!(!view.contains("recovery_fraction"));
    assert!(!view.contains("NH3"));
    let dose = (INITIAL_ACID_MOL - fraction * INITIAL_AMMONIUM_MOL - 1e-5) / TITRANT_MOL_PER_M3;
    titrate(&mut lab, dose).unwrap();
    let endpoint = (dose * 1e8).round() / 1e8;
    let measurement = calculate_recovery(&mut lab, endpoint)
        .unwrap()
        .measurements
        .remove(0);
    assert_eq!(measurement.unit, Unit::Fraction);
    assert!((measurement.value - fraction).abs() <= measurement.maximum_error);
    assert!(calculate_recovery(&mut lab, endpoint + 0.00001).is_err());
    let record = lab.record();
    let bytes = serde_json::to_vec(&record).unwrap();
    let restored = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(record, Lab::replay(&restored).unwrap().record());
    assert!(RecoveryPilotRecord::from_lab(record).is_err());
    let mut same_hardware = conditions();
    same_hardware.stages = 1;
    same_hardware.lime_stage.flow = chemifacta_core::ammonia_recovery::LimeFlow::Batch;
    let pilot = run_pilot(&same_hardware, 100.0, 10).unwrap();
    assert!((pilot.evaluation().unwrap().stripping_fraction - fraction).abs() < 1e-12);
    assert!(pilot.evaluation().unwrap().recovery_fraction <= fraction);
    assert!(!pilot.evaluation().unwrap().analytical_acid_trap);
}

#[test]
fn quantitative_acid_trap_controls_change_real_preparation() {
    let mut lab = recovery_lab_with_trap(2, false, 303.15, 150.0).unwrap();
    assert!(lab.record().steps.is_empty());
    let report = distill(&mut lab, &conditions()).unwrap();
    assert!(
        report
            .player_view()
            .notices
            .contains(&PlayerNotice::QuantitativeAcidTrapStrippingRecovery)
    );
    let evaluation = report
        .warnings
        .iter()
        .find_map(|w| {
            if let Warning::AmmoniaRecovery(e) = w {
                Some(e)
            } else {
                None
            }
        })
        .unwrap();
    assert!(evaluation.analytical_acid_trap);
    assert_eq!(evaluation.vent_nh3_mol, 0.0);
    assert_eq!(evaluation.conditions.stages, 1);
    assert_eq!(evaluation.conditions.stage_efficiency, 0.65);
    assert_eq!(evaluation.conditions.absorber.temperature_k, 303.15);
    assert!(
        (evaluation
            .conditions
            .absorber
            .water_ratio_kg_per_kg_feed_water
            - 1.5)
            .abs()
            < 1e-12
    );
    let dose = (INITIAL_ACID_MOL - evaluation.stripped_nh3_mol - 1e-5) / TITRANT_MOL_PER_M3;
    titrate(&mut lab, dose).unwrap();
    calculate_recovery(&mut lab, (dose * 1e8).round() / 1e8).unwrap();
    Lab::replay(&lab.record()).unwrap();
    assert!(recovery_lab_with_trap(0, false, 400.0, 100.0).is_err());
    assert!(recovery_lab_with_trap(0, false, 298.15, f64::NAN).is_err());
}

#[test]
fn invalid_conditions_and_finite_stock_fail_atomically() {
    let mut lab = recovery_lab(10).unwrap();
    let initial = lab.record();
    let mut bad = conditions();
    bad.steam_ratio_kg_per_kg_water = 20.0;
    assert!(distill(&mut lab, &bad).is_err());
    assert_eq!(initial, lab.record());
    bad = conditions();
    bad.lime_stoichiometric_ratio = 1000.0;
    assert!(distill(&mut lab, &bad).is_err());
    assert_eq!(initial, lab.record());
    assert!(titrate(&mut lab, f64::NAN).is_err());
    assert_eq!(initial, lab.record());
}

#[test]
fn real_blank_and_uncalibrated_analysis_are_distinct() {
    let mut lab = recovery_lab_blank(1).unwrap();
    distill(&mut lab, &conditions()).unwrap();
    assert_eq!(model_fraction(&lab), 0.0);
    titrate(&mut lab, 0.0001499).unwrap();
    let m = calculate_recovery(&mut lab, 0.0001499)
        .unwrap()
        .measurements
        .remove(0);
    assert!(m.value.abs() < m.maximum_error);
    let mut record = recovery_lab(1).unwrap().record();
    record
        .initial
        .instruments
        .get_mut(VOLUME_METER)
        .unwrap()
        .calibration = Calibration::Uncalibrated;
    let mut lab = Lab::new_brine(record.initial, 1).unwrap();
    distill(&mut lab, &conditions()).unwrap();
    let dose = (INITIAL_ACID_MOL - model_fraction(&lab) * INITIAL_AMMONIUM_MOL - 1e-5)
        / TITRANT_MOL_PER_M3;
    titrate(&mut lab, dose).unwrap();
    let endpoint = (dose * 1e8).round() / 1e8;
    assert_eq!(
        calculate_recovery(&mut lab, endpoint).unwrap().measurements[0].calibration,
        Calibration::Uncalibrated
    );
}
