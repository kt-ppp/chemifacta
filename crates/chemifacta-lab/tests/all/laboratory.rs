use chemifacta_lab::*;

fn amount(formula: &str, phase: Phase, mol: f64) -> ChemicalAmount {
    ChemicalAmount {
        formula: formula.into(),
        phase,
        mol,
    }
}

fn solution(litres: f64, solutes: &[(&str, f64)]) -> Vessel {
    let mut v = Vessel::empty(VesselSpec::beaker(0.002));
    v.inventory
        .push(amount("H2O", Phase::Liquid, litres / 0.018015));
    for (formula, mol) in solutes {
        v.inventory.push(amount(formula, Phase::Aqueous, *mol));
    }
    v
}

fn instrument(kind: InstrumentKind, resolution: f64, error: f64) -> Instrument {
    Instrument {
        kind,
        resolution,
        random_half_width: error,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.3,
    }
}

fn bench() -> Bench {
    let mut b = Bench::default();
    b.instruments.insert(
        "balance".into(),
        instrument(InstrumentKind::Balance, 1e-6, 1e-6),
    );
    b.instruments.insert(
        "temperature".into(),
        instrument(InstrumentKind::Thermometer, 0.01, 0.02),
    );
    b.instruments.insert(
        "ph".into(),
        instrument(InstrumentKind::PhMeter, 0.001, 0.002),
    );
    b.instruments.insert(
        "volume".into(),
        instrument(InstrumentKind::Volume, 1e-7, 2e-7),
    );
    b.heaters.insert(
        "heater".into(),
        Heater {
            maximum_power_w: 1000.0,
            vessel: None,
            power_w: 0.0,
            evaporation_fraction: 0.0,
        },
    );
    b
}

fn isothermal(lab: &mut Lab, id: &str) -> StepResult {
    lab.execute(Operation::SetBath {
        vessel: id.into(),
        temperature_k: Some(298.15),
    })
    .unwrap()
}

fn transfer(lab: &mut Lab, from: &str, to: &str, f: f64, selection: Selection) -> StepResult {
    lab.execute(Operation::Transfer {
        from: from.into(),
        to: to.into(),
        fraction: f,
        selection,
    })
    .unwrap()
}

fn measure(lab: &mut Lab, id: &str, i: &str, tare: f64) -> StepResult {
    lab.execute(Operation::Measure {
        vessel: id.into(),
        instrument: i.into(),
        tare_kg: tare,
    })
    .unwrap()
}

fn assert_ledgers(r: &StepResult) {
    for (element, initial) in &r.before.elements_mol {
        let final_n = r.after.elements_mol.get(element).copied().unwrap_or(0.0);
        assert!(
            (initial - final_n).abs() <= 1e-10 + initial.abs() * 2e-10,
            "{element}: {initial} != {final_n}"
        );
    }
    assert!((r.before.charge_c - r.after.charge_c).abs() < 2e-7);
    assert!(r.heat.residual_j.abs() < 1e-5, "{:?}", r.heat);
}

#[test]
fn gravimetric_agcl_precipitation_filter_dry_and_weigh() {
    let mut b = bench();
    b.vessels.insert(
        "unknown-a".into(),
        solution(0.050, &[("Ag+", 0.001), ("NO3-", 0.001)]),
    );
    b.vessels.insert(
        "unknown-b".into(),
        solution(0.050, &[("Na+", 0.002), ("Cl-", 0.002)]),
    );
    b.vessels
        .insert("filtrate".into(), Vessel::empty(VesselSpec::beaker(0.001)));
    let mut paper = VesselSpec::beaker(0.0001);
    paper.kind = VesselKind::FilterPaper;
    paper.material = Material::Paper;
    paper.tare_kg = 0.001;
    paper.heat_capacity_j_per_k = 1.0;
    b.vessels.insert("paper".into(), Vessel::empty(paper));
    let mut lab = Lab::new(b, 42).unwrap();
    isothermal(&mut lab, "unknown-b");
    let r = transfer(&mut lab, "unknown-a", "unknown-b", 1.0, Selection::Liquid);
    assert!(r.observations.iter().any(|o| o.kind
        == ObservationKind::PrecipitateAppeared {
            color: Color::White
        }));
    assert_ledgers(&r);
    let player_json = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!player_json.contains("AgCl"));
    assert!(!player_json.contains("NO3"));
    lab.execute(Operation::Mix {
        vessel: "unknown-b".into(),
    })
    .unwrap();
    let obs = lab
        .execute(Operation::Observe {
            vessel: "unknown-b".into(),
        })
        .unwrap();
    assert!(obs.observations.iter().any(|o| o.kind
        == ObservationKind::Turbid {
            color: Color::White
        }));
    let filtered = lab
        .execute(Operation::Filter {
            from: "unknown-b".into(),
            filtrate: "filtrate".into(),
            paper: "paper".into(),
        })
        .unwrap();
    assert_ledgers(&filtered);
    let dry = lab
        .execute(Operation::Dry {
            vessel: "paper".into(),
        })
        .unwrap();
    assert_ledgers(&dry);
    let measured = measure(&mut lab, "paper", "balance", 0.001).measurements[0].clone();
    // Ag+ limiting: 0.001 mol, 143.318 g/mol. Residual dissolved Ag is
    // Ksp/[Cl-] ~1.8e-8 M, so the solubility correction is under 0.3 microgram.
    let theoretical = 0.001 * 0.143318;
    assert!((measured.value - theoretical).abs() <= measured.maximum_error + 3e-10);
    assert_eq!(measured.unit, Unit::Kilogram);
    for step in lab.record().steps {
        assert_ledgers(&step.result);
    }
}

#[test]
fn hcl_naoh_titration_indicator_and_ph_locate_equivalence() {
    let mut b = bench();
    b.vessels.insert(
        "acid".into(),
        solution(0.025, &[("H+", 0.0025), ("Cl-", 0.0025)]),
    );
    b.vessels.insert(
        "base".into(),
        solution(0.050, &[("Na+", 0.005), ("OH-", 0.005)]),
    );
    let mut lab = Lab::new(b, 99).unwrap();
    isothermal(&mut lab, "acid");
    assert!((measure(&mut lab, "acid", "ph", 0.0).measurements[0].value - 1.0).abs() < 0.01);
    transfer(&mut lab, "base", "acid", 0.49, Selection::Liquid); // 24.5 mL
    let below = lab
        .execute(Operation::Indicate {
            vessel: "acid".into(),
            indicator: Indicator::BromothymolBlue,
        })
        .unwrap();
    assert_eq!(below.indicator.unwrap().color, Color::Yellow);
    transfer(
        &mut lab,
        "base",
        "acid",
        0.00005 / 0.00255,
        Selection::Liquid,
    ); // +0.5 mL
    let equivalent = measure(&mut lab, "acid", "ph", 0.0);
    assert!(
        (equivalent.measurements[0].value - 6.9985).abs() < 0.02,
        "{equivalent:?}"
    );
    let mid = lab
        .execute(Operation::Indicate {
            vessel: "acid".into(),
            indicator: Indicator::BromothymolBlue,
        })
        .unwrap();
    assert!(
        !serde_json::to_string(&mid.player_view())
            .unwrap()
            .contains("transition_fraction")
    );
    assert_eq!(mid.indicator.unwrap().color, Color::Green);
    transfer(
        &mut lab,
        "base",
        "acid",
        0.00005 / 0.0025,
        Selection::Liquid,
    );
    let above = lab
        .execute(Operation::Indicate {
            vessel: "acid".into(),
            indicator: Indicator::BromothymolBlue,
        })
        .unwrap();
    assert_eq!(above.indicator.unwrap().color, Color::Blue);
    assert!(measure(&mut lab, "acid", "ph", 0.0).measurements[0].value > 10.5);
    assert!(
        lab.record()
            .steps
            .iter()
            .any(|s| s.result.heat.bath_j < -100.0)
    );
    for step in lab.record().steps {
        assert_ledgers(&step.result);
    }
}

#[test]
fn neutralization_heats_and_newton_cooling_cools() {
    let mut b = bench();
    b.vessels.insert(
        "acid".into(),
        solution(0.050, &[("H+", 0.005), ("Cl-", 0.005)]),
    );
    b.vessels.insert(
        "base".into(),
        solution(0.050, &[("Na+", 0.005), ("OH-", 0.005)]),
    );
    let mut lab = Lab::new(b, 2).unwrap();
    let r = transfer(&mut lab, "base", "acid", 1.0, Selection::Liquid);
    let hot = lab.state().vessels["acid"].temperature_k;
    assert!((r.heat.reaction_release_j - 279.18).abs() < 0.05);
    assert!(hot > 298.7 && hot < 298.9);
    assert!(
        r.warnings
            .iter()
            .any(|w| matches!(w, Warning::EquilibriumOutsideRange { .. }))
    );
    assert!(measure(&mut lab, "acid", "ph", 0.0).measurements.is_empty());
    let cooled = lab.execute(Operation::Advance { seconds: 600.0 }).unwrap();
    let cold = lab.state().vessels["acid"].temperature_k;
    assert!(cold < hot && cold > 298.15);
    assert!(cooled.heat.ambient_j < 0.0);
    assert_ledgers(&cooled);
}

#[test]
fn saline_heating_evaporation_and_dry_range_warning() {
    let mut b = bench();
    b.vessels.insert(
        "salt".into(),
        solution(0.01, &[("Na+", 0.0001), ("Cl-", 0.0001)]),
    );
    let mut lab = Lab::new(b, 1).unwrap();
    lab.execute(Operation::SetHeater {
        heater: "heater".into(),
        vessel: "salt".into(),
        power_w: 5.0,
        evaporation_fraction: 0.8,
    })
    .unwrap();
    let r = lab.execute(Operation::Advance { seconds: 20.0 }).unwrap();
    assert!((r.heat.heater_j - 100.0).abs() < 1e-10);
    assert!(r.heat.latent_j > 79.9);
    assert!(lab.state().escaped[0].mol > 0.0);
    assert!(lab.state().vessels["salt"].temperature_k > 298.15);
    assert!(
        r.warnings
            .iter()
            .any(|w| matches!(w, Warning::EquilibriumOutsideRange { .. }))
    );
    assert_ledgers(&r);
    let dry = lab
        .execute(Operation::Dry {
            vessel: "salt".into(),
        })
        .unwrap();
    assert!(
        dry.warnings
            .contains(&Warning::DryResidueSpeciationUnavailable)
    );
    assert!(
        !lab.state().vessels["salt"]
            .inventory
            .iter()
            .any(|a| a.phase == Phase::Liquid)
    );
    assert!(dry.heat.external_evaporation_j > 20000.0);
    assert_ledgers(&dry);
    let m = measure(&mut lab, "salt", "balance", 0.05).measurements[0].clone();
    assert!((m.value - 0.0001 * 0.05844).abs() <= m.maximum_error);
}

fn reproducible_experiment(seed: u64) -> ExperimentRecord {
    let mut b = bench();
    b.vessels.insert(
        "sample".into(),
        solution(0.1, &[("H+", 0.001), ("Cl-", 0.001)]),
    );
    b.vessels
        .insert("empty".into(), Vessel::empty(VesselSpec::beaker(0.001)));
    let mut lab = Lab::new(b, seed).unwrap();
    isothermal(&mut lab, "sample");
    measure(&mut lab, "sample", "balance", 0.05);
    measure(&mut lab, "sample", "temperature", 0.0);
    measure(&mut lab, "sample", "ph", 0.0);
    measure(&mut lab, "sample", "volume", 0.0);
    lab.execute(Operation::Mix {
        vessel: "sample".into(),
    })
    .unwrap();
    transfer(&mut lab, "sample", "empty", 0.25, Selection::Liquid);
    lab.execute(Operation::Advance { seconds: 1.25 }).unwrap();
    lab.record()
}

#[test]
fn record_json_roundtrip_replays_all_bits_and_seed_only_changes_measurements() {
    let first = reproducible_experiment(17);
    let again = reproducible_experiment(17);
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&again).unwrap()
    );
    let json = serde_json::to_vec(&first).unwrap();
    let decoded: ExperimentRecord = serde_json::from_slice(&json).unwrap();
    let replay = Lab::replay(&decoded).unwrap().record();
    assert_eq!(json, serde_json::to_vec(&replay).unwrap());
    let changed = reproducible_experiment(18);
    assert_eq!(
        serde_json::to_vec(&first.final_state).unwrap(),
        serde_json::to_vec(&changed.final_state).unwrap()
    );
    let mut measurements_differ = false;
    for (a, b) in first.steps.iter().zip(&changed.steps) {
        measurements_differ |= a.result.measurements != b.result.measurements;
        let mut x = a.result.clone();
        let mut y = b.result.clone();
        x.measurements.clear();
        y.measurements.clear();
        assert_eq!(
            serde_json::to_vec(&x).unwrap(),
            serde_json::to_vec(&y).unwrap()
        );
    }
    assert!(measurements_differ);
}

#[test]
fn replay_detects_data_version_and_result_tampering() {
    let mut record = reproducible_experiment(5);
    record.manifest.model_version.push('x');
    assert!(matches!(Lab::replay(&record), Err(LabError::Replay(_))));
    record = reproducible_experiment(5);
    record.steps[0].result.time_s = 4.0;
    assert!(matches!(Lab::replay(&record), Err(LabError::Replay(_))));
}

#[test]
fn capacity_missing_container_and_invalid_operation_are_atomic_errors() {
    let mut b = bench();
    b.vessels.insert("a".into(), solution(0.05, &[]));
    b.vessels
        .insert("tiny".into(), Vessel::empty(VesselSpec::beaker(1e-6)));
    let mut lab = Lab::new(b, 5).unwrap();
    let before = lab.record();
    let error = lab
        .execute(Operation::Transfer {
            from: "a".into(),
            to: "tiny".into(),
            fraction: 1.0,
            selection: Selection::Liquid,
        })
        .unwrap_err();
    assert!(matches!(error, LabError::Capacity { .. }));
    let error = lab
        .execute(Operation::Mix {
            vessel: "missing".into(),
        })
        .unwrap_err();
    assert!(matches!(error, LabError::MissingVessel(_)));
    assert!(
        lab.execute(Operation::Transfer {
            from: "a".into(),
            to: "tiny".into(),
            fraction: -1.0,
            selection: Selection::Liquid
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::Transfer {
            from: "a".into(),
            to: "tiny".into(),
            fraction: 0.1,
            selection: Selection::Suspension
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::Advance { seconds: f64::NAN })
            .is_err()
    );
    assert!(
        lab.execute(Operation::Evaporate {
            vessel: "a".into(),
            water_kg: 1.0
        })
        .is_err()
    );
    assert_eq!(lab.record(), before);
}

#[test]
fn temperature_limit_rolls_back_entire_time_advance() {
    let mut b = bench();
    b.vessels.insert("a".into(), solution(0.001, &[]));
    let mut lab = Lab::new(b, 3).unwrap();
    lab.execute(Operation::SetHeater {
        heater: "heater".into(),
        vessel: "a".into(),
        power_w: 1000.0,
        evaporation_fraction: 0.0,
    })
    .unwrap();
    let before = lab.record();
    assert!(matches!(
        lab.execute(Operation::Advance { seconds: 5.0 }),
        Err(LabError::Temperature { .. })
    ));
    assert_eq!(lab.record(), before);
}

#[test]
fn finite_reagent_stock_weigh_add_and_volume_measurement() {
    let mut b = bench();
    b.vessels.insert(
        "stock".into(),
        solution(0.1, &[("Na+", 0.001), ("Cl-", 0.001)]),
    );
    b.vessels
        .insert("sample".into(), Vessel::empty(VesselSpec::beaker(0.001)));
    let mut lab = Lab::new(b, 5).unwrap();
    isothermal(&mut lab, "sample");
    let r = lab
        .execute(Operation::WeighAdd {
            from: "stock".into(),
            to: "sample".into(),
            mass_kg: 0.02,
            selection: Selection::Liquid,
        })
        .unwrap();
    assert!(r.warnings.contains(&Warning::IdealDispensing));
    assert_ledgers(&r);
    let m = measure(&mut lab, "sample", "balance", 0.05).measurements[0].clone();
    assert!((m.value - 0.02).abs() <= m.maximum_error);
    let v = measure(&mut lab, "sample", "volume", 0.0).measurements[0].clone();
    assert_eq!(v.unit, Unit::CubicMetre);
    assert!((v.value - 0.00002).abs() <= v.maximum_error);
    assert!(
        lab.execute(Operation::WeighAdd {
            from: "stock".into(),
            to: "sample".into(),
            mass_kg: 2.0,
            selection: Selection::Liquid
        })
        .is_err()
    );
}

#[test]
fn ph_calibration_changes_bias_and_reported_uncertainty() {
    let mut b = bench();
    b.vessels.insert("a".into(), solution(0.1, &[]));
    b.instruments.get_mut("ph").unwrap().calibration = Calibration::Uncalibrated;
    let mut lab = Lab::new(b, 5).unwrap();
    isothermal(&mut lab, "a");
    let uncal = measure(&mut lab, "a", "ph", 0.0);
    assert!(uncal.warnings.contains(&Warning::UncalibratedInstrument));
    assert!(uncal.measurements[0].value > 7.29);
    lab.execute(Operation::Calibrate {
        instrument: "ph".into(),
        systematic_bias: 0.001,
    })
    .unwrap();
    let cal = measure(&mut lab, "a", "ph", 0.0);
    assert!(cal.measurements[0].maximum_error < 0.004);
    assert!(cal.measurements[0].standard_uncertainty < uncal.measurements[0].standard_uncertainty);
    assert!((cal.measurements[0].value - 6.9985).abs() < 0.005);
}

#[test]
fn unsupported_salt_equilibrium_is_a_warning_not_fabricated_dissolution() {
    let mut b = bench();
    let mut v = solution(0.01, &[]);
    v.inventory.push(amount("NaCl", Phase::Solid, 0.01));
    b.vessels.insert("a".into(), v);
    let mut lab = Lab::new(b, 5).unwrap();
    let initial = lab.state().vessels["a"].inventory.clone();
    let r = lab.execute(Operation::Mix { vessel: "a".into() }).unwrap();
    assert!(
        r.warnings
            .iter()
            .any(|w| matches!(w, Warning::EquilibriumUnavailable { .. }))
    );
    assert_eq!(lab.state().vessels["a"].inventory, initial);
    assert!(lab.state().vessels["a"].equilibrium_ph.is_none());
    let safe = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!safe.contains("NaCl"));
    assert_ledgers(&r);
}

#[test]
fn invalid_initial_state_and_instrument_fields_are_rejected() {
    for invalid in [f64::NAN, f64::INFINITY, -1.0] {
        let mut b = bench();
        let mut v = solution(0.01, &[]);
        v.inventory[0].mol = invalid;
        b.vessels.insert("a".into(), v);
        assert!(Lab::new(b, 1).is_err());
        let mut b = bench();
        b.instruments.get_mut("balance").unwrap().resolution = invalid;
        assert!(Lab::new(b, 1).is_err());
    }
    let mut b = bench();
    b.instruments.get_mut("balance").unwrap().resolution = 0.0;
    assert!(Lab::new(b, 1).is_err());
    let mut b = bench();
    b.vessels.insert("a".into(), solution(3.0, &[]));
    assert!(matches!(Lab::new(b, 1), Err(LabError::Capacity { .. })));
}

#[test]
fn explicit_cooling_bath_and_nonstandard_equilibrium_are_recorded() {
    let mut b = bench();
    b.vessels.insert("a".into(), solution(0.05, &[]));
    let mut lab = Lab::new(b, 5).unwrap();
    let r = lab
        .execute(Operation::SetBath {
            vessel: "a".into(),
            temperature_k: Some(293.15),
        })
        .unwrap();
    assert!(r.heat.bath_j < 0.0);
    assert!(r.warnings.iter().any(|w| matches!(w, Warning::EquilibriumOutsideRange { temperature_k, .. } if *temperature_k == 293.15)));
    assert_ledgers(&r);
    assert!(measure(&mut lab, "a", "ph", 0.0).measurements.is_empty());
}

#[test]
fn phase_selection_keeps_solids_and_moves_homogeneous_suspensions() {
    let mut b = bench();
    let mut v = solution(0.02, &[]);
    v.inventory.push(amount("AgCl", Phase::Solid, 0.001));
    b.vessels.insert("a".into(), v);
    b.vessels
        .insert("b".into(), Vessel::empty(VesselSpec::beaker(0.001)));
    let mut lab = Lab::new(b, 5).unwrap();
    isothermal(&mut lab, "a");
    lab.execute(Operation::Mix { vessel: "a".into() }).unwrap();
    transfer(&mut lab, "a", "b", 0.5, Selection::Suspension);
    assert!(
        lab.state().vessels["a"]
            .inventory
            .iter()
            .any(|a| a.phase == Phase::Solid)
    );
    assert!(
        lab.state().vessels["b"]
            .inventory
            .iter()
            .any(|a| a.phase == Phase::Solid)
    );
    let before = lab.state().vessels["a"]
        .inventory
        .iter()
        .filter(|a| a.phase == Phase::Solid)
        .map(|a| a.mol)
        .sum::<f64>();
    transfer(&mut lab, "a", "b", 0.2, Selection::Liquid);
    let after = lab.state().vessels["a"]
        .inventory
        .iter()
        .filter(|a| a.phase == Phase::Solid)
        .map(|a| a.mol)
        .sum::<f64>();
    assert_eq!(before, after);
}

#[test]
fn instrument_draw_failure_does_not_consume_rng() {
    let mut b = bench();
    b.vessels.insert("a".into(), solution(0.1, &[]));
    b.instruments.insert(
        "bad".into(),
        instrument(InstrumentKind::Balance, 1e-320, 0.0),
    );
    let mut first = Lab::new(b.clone(), 22).unwrap();
    let mut second = Lab::new(b, 22).unwrap();
    assert!(
        first
            .execute(Operation::Measure {
                vessel: "a".into(),
                instrument: "bad".into(),
                tare_kg: 0.0
            })
            .is_err()
    );
    assert_eq!(
        measure(&mut first, "a", "balance", 0.0),
        measure(&mut second, "a", "balance", 0.0)
    );
}

#[test]
fn dilution_can_make_observed_solid_disappear() {
    let mut b = bench();
    let mut solid = solution(0.001, &[]);
    solid.inventory.push(amount("AgCl", Phase::Solid, 1e-6));
    b.vessels.insert("solid".into(), solid);
    b.vessels.insert("water".into(), solution(0.1, &[]));
    let mut lab = Lab::new(b, 7).unwrap();
    isothermal(&mut lab, "solid");
    let r = transfer(&mut lab, "water", "solid", 1.0, Selection::Liquid);
    assert!(
        r.observations
            .iter()
            .any(|o| o.kind == ObservationKind::SolidDisappeared)
    );
    assert!(
        !lab.state().vessels["solid"]
            .inventory
            .iter()
            .any(|a| a.phase == Phase::Solid)
    );
    assert_ledgers(&r);
}

#[test]
fn all_three_indicators_give_supported_colors_and_refuse_high_ph_fading() {
    let mut b = bench();
    b.vessels.insert(
        "acid".into(),
        solution(0.1, &[("H+", 0.001), ("Cl-", 0.001)]),
    );
    b.vessels.insert(
        "weak-base".into(),
        solution(0.1, &[("Na+", 1e-6), ("OH-", 1e-6)]),
    );
    b.vessels.insert(
        "strong-base".into(),
        solution(0.1, &[("Na+", 0.01), ("OH-", 0.01)]),
    );
    let mut lab = Lab::new(b, 7).unwrap();
    for id in ["acid", "weak-base", "strong-base"] {
        isothermal(&mut lab, id);
    }
    for (vessel, indicator, expected) in [
        ("acid", Indicator::MethylOrange, Color::Red),
        ("weak-base", Indicator::MethylOrange, Color::YellowOrange),
        ("acid", Indicator::Phenolphthalein, Color::Colorless),
        ("weak-base", Indicator::Phenolphthalein, Color::RedViolet),
    ] {
        let r = lab
            .execute(Operation::Indicate {
                vessel: vessel.into(),
                indicator,
            })
            .unwrap();
        assert_eq!(r.indicator.unwrap().color, expected);
        assert!(r.warnings.contains(&Warning::IndicatorIsNonPerturbingProbe));
    }
    let r = lab
        .execute(Operation::Indicate {
            vessel: "strong-base".into(),
            indicator: Indicator::Phenolphthalein,
        })
        .unwrap();
    assert!(r.indicator.is_none());
    assert!(r.warnings.contains(&Warning::IndicatorOutsideColorModel));
}

#[test]
fn cooling_matches_analytic_newton_solution_and_vessel_heat_capacity() {
    let mut b = bench();
    let mut v = solution(0.1, &[]);
    v.temperature_k = 303.15;
    v.spec.ambient_conductance_w_per_k = 0.4;
    b.vessels.insert("hot".into(), v);
    let mut lab = Lab::new(b, 7).unwrap();
    let r = lab.execute(Operation::Advance { seconds: 100.0 }).unwrap();
    // M2 water Cp=75.291 J/(mol K), plus 40 J/K apparatus. No
    // chemistry evaluation at non-reference T, so this has an analytic result.
    let cp = 0.1 / 0.018015 * 75.291 + 40.0;
    let expected = 298.15 + 5.0 * (-0.4_f64 * 100.0 / cp).exp();
    assert!((lab.state().vessels["hot"].temperature_k - expected).abs() < 1e-10);
    assert_ledgers(&r);
}

#[test]
fn filtering_a_clear_solution_is_valid_and_keeps_paper_empty() {
    let mut b = bench();
    b.vessels.insert("source".into(), solution(0.01, &[]));
    b.vessels
        .insert("filtrate".into(), Vessel::empty(VesselSpec::beaker(0.001)));
    let mut paper = Vessel::empty(VesselSpec::beaker(0.001));
    paper.spec.kind = VesselKind::FilterPaper;
    paper.spec.material = Material::Paper;
    b.vessels.insert("paper".into(), paper);
    let mut lab = Lab::new(b, 7).unwrap();
    let r = lab
        .execute(Operation::Filter {
            from: "source".into(),
            filtrate: "filtrate".into(),
            paper: "paper".into(),
        })
        .unwrap();
    assert!(lab.state().vessels["paper"].inventory.is_empty());
    assert_ledgers(&r);
}

#[test]
fn apparatus_material_limit_is_independent_of_model_temperature_limit() {
    let mut b = bench();
    let mut v = solution(0.01, &[]);
    v.spec.maximum_temperature_k = 600.0; // declared material limit, not a model extension
    b.vessels.insert("a".into(), v);
    let mut lab = Lab::new(b, 1).unwrap();
    assert!(matches!(
        lab.execute(Operation::SetBath {
            vessel: "a".into(),
            temperature_k: Some(350.0)
        }),
        Err(LabError::Temperature { .. })
    ));
    let mut b = bench();
    let mut v = solution(0.01, &[]);
    v.spec.maximum_temperature_k = 299.0;
    b.vessels.insert("a".into(), v);
    let mut lab = Lab::new(b, 1).unwrap();
    assert!(matches!(
        lab.execute(Operation::SetBath {
            vessel: "a".into(),
            temperature_k: Some(300.0)
        }),
        Err(LabError::Temperature { .. })
    ));
}

/// RT1b-3: skipping the computation of idle vessels in a long Advance gives
/// the same bench, bit for bit, as computing every 1-s step (separate 1-s
/// operations compute each step in full).
#[test]
fn idle_vessels_in_a_long_advance_end_bit_for_bit_the_same() {
    let mut b = bench();
    b.vessels.insert(
        "salt".into(),
        solution(0.05, &[("Na+", 0.001), ("Cl-", 0.001)]),
    );
    b.vessels.insert("idle".into(), solution(0.02, &[]));
    let mut bath = solution(0.03, &[("Na+", 0.0005), ("Cl-", 0.0005)]);
    bath.bath_k = Some(303.15);
    bath.temperature_k = 303.15;
    b.vessels.insert("bath".into(), bath);
    let heat = |lab: &mut Lab| {
        lab.execute(Operation::SetHeater {
            heater: "heater".into(),
            vessel: "salt".into(),
            power_w: 2.0,
            evaporation_fraction: 0.5,
        })
        .unwrap();
    };
    let mut long = Lab::new(b.clone(), 9).unwrap();
    heat(&mut long);
    let one = long.execute(Operation::Advance { seconds: 600.0 }).unwrap();
    let mut short = Lab::new(b, 9).unwrap();
    heat(&mut short);
    // An operation's own warnings come first, then each step's.
    let base = Lab::replay(&short.record())
        .unwrap()
        .execute(Operation::Advance { seconds: 0.0 })
        .unwrap()
        .warnings;
    let mut warnings = base.clone();
    for _ in 0..600 {
        let step = short
            .execute(Operation::Advance { seconds: 1.0 })
            .unwrap()
            .warnings;
        assert_eq!(step[..base.len()], base[..]);
        warnings.extend_from_slice(&step[base.len()..]);
    }
    assert_eq!(
        serde_json::to_string(long.state()).unwrap(),
        serde_json::to_string(short.state()).unwrap()
    );
    assert_eq!(one.warnings, warnings);
    // The skipped steps' warnings are those a computed step gives.
    let replayed = Lab::replay(&long.record()).unwrap();
    assert_eq!(replayed.record(), long.record());
}
