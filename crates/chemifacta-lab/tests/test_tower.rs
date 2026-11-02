use chemifacta_lab::{ammonia_recovery::*, *};

fn conditions(design: ContactorDesign) -> RecoveryConditions {
    RecoveryConditions {
        contactor: Some(design),
        stages: 4,
        temperature_k: 363.15,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 600.0,
        lime_stoichiometric_ratio: 1.1,
        absorber: AbsorberConditions {
            contactor: Some(ContactorDesign::BubbleCapTray),
            stages: 4,
            ..Default::default()
        },
        ..Default::default()
    }
}
fn read<'a>(result: &'a StepResult, name: &str) -> &'a Measurement {
    result
        .measurements
        .iter()
        .find(|m| m.instrument == name)
        .unwrap_or_else(|| panic!("missing {name}: {:?}", result.measurements))
}

#[test]
fn selected_towers_are_finite_measured_and_replayable() {
    for design in [
        ContactorDesign::SieveTray,
        ContactorDesign::BubbleCapTray,
        ContactorDesign::Packed { height_m: 2.0 },
    ] {
        let c = conditions(design);
        let mut lab = recovery_lab(21).unwrap();
        let before = lab.record();
        assert!(before.steps.is_empty());
        let report = run_test_tower(&mut lab, &c).unwrap();
        assert_ne!(
            lab.state().vessels[LIME].inventory,
            before.initial.vessels[LIME].inventory
        );
        assert_ne!(
            lab.state().vessels[BOILER].inventory,
            before.initial.vessels[BOILER].inventory
        );
        let inlet = read(&report, TOWER_INLET_CONCENTRATION);
        let outlet = read(&report, TOWER_OUTLET_CONCENTRATION);
        assert!((inlet.value - 0.1).abs() <= inlet.maximum_error);
        assert!(outlet.value < inlet.value);
        assert_eq!(inlet.unit, Unit::MolPerKilogramWater);
        assert!(inlet.standard_uncertainty > 0.0);
        let packed = matches!(design, ContactorDesign::Packed { .. });
        let inferred = read(&report, if packed { TOWER_HETP } else { TOWER_EFFICIENCY });
        let truth = c.contactor_performance().unwrap();
        let parameter = if packed {
            truth.hetp_m.unwrap()
        } else {
            truth.stage_efficiency
        };
        assert!(
            (inferred.value - parameter).abs() <= inferred.maximum_error + 1e-6,
            "{design:?}: {} ± {} vs {parameter}",
            inferred.value,
            inferred.maximum_error
        );
        assert_ne!(
            inferred.value.to_bits(),
            parameter.to_bits(),
            "must infer noisy measurements, not copy correlation"
        );
        assert!(inferred.maximum_error > 0.0);
        assert_eq!(
            inferred.unit,
            if packed { Unit::Metre } else { Unit::Fraction }
        );
        assert!(
            !report
                .measurements
                .iter()
                .any(|m| m.instrument == PILOT_TOTAL_RECOVERY)
        );
        assert!(report.heat.residual_j.abs() < 1e-5);
        for (element, initial) in &report.before.elements_mol {
            assert!((initial - report.after.elements_mol[element]).abs() < 1e-10);
        }
        assert_eq!(lab.state().elapsed_s, c.residence_seconds().unwrap());
        let encoded = serde_json::to_vec(&lab.record()).unwrap();
        let restored: ExperimentRecord = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(lab.record(), Lab::replay(&restored).unwrap().record());
        let mut repeat = recovery_lab(21).unwrap();
        run_test_tower(&mut repeat, &c).unwrap();
        assert_eq!(encoded, serde_json::to_vec(&repeat.record()).unwrap());
        let public = serde_json::to_string(&report.player_view()).unwrap();
        assert!(!public.contains("stage_efficiency"));
        assert!(!public.contains("hetp_m"));
    }
}

#[test]
fn blank_is_a_concentration_control_without_invented_efficiency() {
    let mut lab = recovery_lab_blank(2).unwrap();
    let result = run_test_tower(&mut lab, &conditions(ContactorDesign::BubbleCapTray)).unwrap();
    let inlet = read(&result, TOWER_INLET_CONCENTRATION);
    assert!(inlet.value.abs() <= inlet.maximum_error);
    assert!(!result.measurements.iter().any(|m| {
        [TOWER_EFFICIENCY, TOWER_HETP, TOWER_STRIPPING_RECOVERY].contains(&m.instrument.as_str())
    }));
    Lab::replay(&lab.record()).unwrap();
}

#[test]
fn measured_values_change_the_inference_and_errors_are_atomic() {
    let c = conditions(ContactorDesign::BubbleCapTray);
    let mut a = recovery_lab(1).unwrap();
    let mut biased = recovery_lab(1).unwrap().state().clone();
    biased
        .instruments
        .values_mut()
        .find(|m| m.kind == InstrumentKind::AmmoniaConcentration)
        .unwrap()
        .systematic_bias = 0.005;
    let mut b = Lab::new_brine(biased, 1).unwrap();
    let first = run_test_tower(&mut a, &c).unwrap();
    let second = run_test_tower(&mut b, &c).unwrap();
    assert_ne!(
        read(&first, TOWER_EFFICIENCY).value,
        read(&second, TOWER_EFFICIENCY).value
    );
    let mut lab = recovery_lab(5).unwrap();
    let before = lab.record();
    let mut bad = c;
    bad.lime_stoichiometric_ratio = 1000.0;
    assert!(run_test_tower(&mut lab, &bad).is_err());
    assert_eq!(before, lab.record());
    bad = c;
    bad.steam_ratio_kg_per_kg_water = 1.0;
    assert!(run_test_tower(&mut lab, &bad).is_err());
    assert_eq!(before, lab.record());
    bad = c;
    bad.contactor = None;
    assert!(run_test_tower(&mut lab, &bad).is_err());
    assert_eq!(before, lab.record());
    let mut forged = a.record();
    forged.steps[0].result.measurements[0].value += 0.01;
    assert!(Lab::replay(&forged).is_err());
}

#[test]
fn r2_pilot_measures_total_and_infers_the_same_performance() {
    for design in [
        None,
        Some(ContactorDesign::BubbleCapTray),
        Some(ContactorDesign::Packed { height_m: 2.0 }),
    ] {
        let mut c = conditions(ContactorDesign::BubbleCapTray);
        c.contactor = design;
        let pilot = run_pilot(&c, 100.0, 30).unwrap();
        let report = &pilot.record().steps[0].result;
        let m = read(report, PILOT_TOTAL_RECOVERY);
        assert!((m.value - pilot.evaluation().unwrap().recovery_fraction).abs() <= m.maximum_error);
        assert!(m.maximum_error > 0.0);
        assert!(m.value <= read(report, TOWER_STRIPPING_RECOVERY).value + m.maximum_error);
        read(
            report,
            if matches!(design, Some(ContactorDesign::Packed { .. })) {
                TOWER_HETP
            } else {
                TOWER_EFFICIENCY
            },
        );
        assert_eq!(pilot.run_seconds(), c.residence_seconds().unwrap());
        pilot.validate().unwrap();
    }
}
