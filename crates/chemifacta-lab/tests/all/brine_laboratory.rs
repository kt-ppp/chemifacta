use chemifacta_core::{
    element::ElementTable,
    species::{Phase as CorePhase, Species},
};
use chemifacta_lab::*;

fn amount(formula: &str, phase: Phase, mol: f64) -> ChemicalAmount {
    ChemicalAmount {
        formula: formula.into(),
        phase,
        mol,
    }
}
fn vessel(water_kg: f64) -> Vessel {
    let mut v = Vessel::empty(VesselSpec::beaker(0.005));
    v.spec.maximum_temperature_k = 400.0;
    v.inventory = vec![amount("H2O", Phase::Liquid, water_kg / 0.018015)];
    v.bath_k = Some(298.15);
    v
}
fn bench(v: Vessel) -> Bench {
    let mut b = Bench::default();
    b.vessels.insert("sample".into(), v);
    b.vessels.insert("filtrate".into(), vessel(0.0));
    let mut p = vessel(0.0);
    p.spec.kind = VesselKind::FilterPaper;
    b.vessels.insert("gypsum-paper".into(), p.clone());
    b.vessels.insert("paper".into(), p);
    b.instruments.insert(
        "balance".into(),
        Instrument {
            kind: InstrumentKind::Balance,
            resolution: 0.0001,
            random_half_width: 0.0001,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    b
}
fn mol(lab: &Lab, id: &str, formula: &str, phase: Phase) -> f64 {
    let e = ElementTable::builtin().unwrap();
    let target = Species::parse(
        formula,
        if phase == Phase::Solid {
            CorePhase::Solid
        } else {
            CorePhase::Aqueous
        },
        &e,
    )
    .unwrap();
    lab.state().vessels[id]
        .inventory
        .iter()
        .filter(|a| a.phase == phase)
        .filter(|a| Species::parse(&a.formula, target.phase(), &e).unwrap() == target)
        .map(|a| a.mol)
        .sum()
}
fn mix(lab: &mut Lab, id: &str) -> StepResult {
    lab.execute(Operation::Mix { vessel: id.into() }).unwrap()
}
fn evaporate_to(lab: &mut Lab, id: &str, kg: f64) -> StepResult {
    let water: f64 = lab.state().vessels[id]
        .inventory
        .iter()
        .filter(|a| a.phase == Phase::Liquid)
        .map(|a| a.mol * 0.018015)
        .sum();
    lab.execute(Operation::Evaporate {
        vessel: id.into(),
        water_kg: water - kg,
    })
    .unwrap()
}
fn evaluation(r: &StepResult) -> &EquilibriumEvaluation {
    r.warnings
        .iter()
        .rev()
        .find_map(|w| {
            if let Warning::EquilibriumEvaluation(e) = w {
                Some(e)
            } else {
                None
            }
        })
        .unwrap()
}

fn assert_bit_replay(lab: &Lab) {
    let bytes = serde_json::to_vec(&lab.record()).unwrap();
    let record: ExperimentRecord = serde_json::from_slice(&bytes).unwrap();
    let replay = Lab::replay(&record).unwrap();
    assert_eq!(bytes, serde_json::to_vec(&replay.record()).unwrap());
}
fn conserved(r: &StepResult) {
    let co2: f64 = r
        .warnings
        .iter()
        .filter_map(|w| {
            if let Warning::EquilibriumEvaluation(e) = w {
                Some(e.co2_exchange_mol)
            } else {
                None
            }
        })
        .sum();
    for key in r
        .before
        .elements_mol
        .keys()
        .chain(r.after.elements_mol.keys())
    {
        let before = r.before.elements_mol.get(key).copied().unwrap_or(0.0);
        let exchange = match key.as_str() {
            "C" => co2,
            "O" => 2.0 * co2,
            _ => 0.0,
        };
        let after = r.after.elements_mol.get(key).copied().unwrap_or(0.0);
        assert!(
            (after - before - exchange).abs() < 2e-9 + 2e-9 * after.abs(),
            "{key}"
        );
    }
    assert!((r.before.charge_c - r.after.charge_c).abs() < 2e-7);
    assert!(
        r.heat.residual_j.abs() < 2e-6 + 2e-12 * r.heat.before_j.abs().max(r.heat.after_j.abs())
    );
}

#[test]
fn seawater_evaporation_gypsum_then_halite_filter_dry_weigh_and_replay() {
    let unknown = samples::standard_seawater_unknown(VesselSpec::beaker(0.005), 1.0).unwrap();
    let view = serde_json::to_string(&unknown.player_view()).unwrap();
    assert!(!view.contains("Na") && !view.contains("composition") && !view.contains("seawater"));
    let mut v = unknown.into_vessel();
    v.bath_k = Some(298.15);
    let mut lab = Lab::new_brine(bench(v), 777).unwrap();
    let initial_sodium = lab.totals().unwrap().elements_mol["Na"];
    conserved(&mix(&mut lab, "sample"));
    let first = evaporate_to(&mut lab, "sample", 0.25);
    assert!(evaluation(&first).evaluated);
    assert_eq!(evaluation(&first).selected_model, LabActivityModel::Pitzer);
    assert!(mol(&lab, "sample", "CaSO4.2H2O", Phase::Solid) > 1e-4);
    assert_eq!(mol(&lab, "sample", "NaCl", Phase::Solid), 0.0);
    // Remove most gypsum before halite saturation. Further traces are below
    // this early laboratory balance's explicit 0.15-g maximum error.
    evaporate_to(&mut lab, "sample", 0.095);
    assert_eq!(mol(&lab, "sample", "NaCl", Phase::Solid), 0.0);
    lab.execute(Operation::Filter {
        from: "sample".into(),
        filtrate: "filtrate".into(),
        paper: "gypsum-paper".into(),
    })
    .unwrap();
    let second = evaporate_to(&mut lab, "filtrate", 0.075);
    assert!(evaluation(&second).evaluated);
    let n_salt = mol(&lab, "filtrate", "NaCl", Phase::Solid);
    assert!(n_salt > 0.03);
    // Independent stoichiometric inventory balance: initial sodium minus
    // mother-liquor sodium must equal crystalline sodium (1 Na per NaCl).
    let theoretical_kg =
        (initial_sodium - mol(&lab, "filtrate", "Na+", Phase::Aqueous)) * 0.05843977;
    lab.execute(Operation::Filter {
        from: "filtrate".into(),
        filtrate: "sample".into(),
        paper: "paper".into(),
    })
    .unwrap();
    lab.execute(Operation::Dry {
        vessel: "paper".into(),
    })
    .unwrap();
    let r = lab
        .execute(Operation::Measure {
            vessel: "paper".into(),
            instrument: "balance".into(),
            tare_kg: 0.05,
        })
        .unwrap();
    let measurement = &r.measurements[0];
    assert!(
        (measurement.value - theoretical_kg).abs() <= measurement.maximum_error + 1e-7,
        "mass={}, NaCl={}, error={}, solids={:?}",
        measurement.value,
        theoretical_kg,
        measurement.maximum_error,
        lab.state().vessels["paper"].inventory
    );
    for step in &lab.record().steps {
        conserved(&step.result);
    }
    let encoded = serde_json::to_vec(&lab.record()).unwrap();
    let record: ExperimentRecord = serde_json::from_slice(&encoded).unwrap();
    let replay = Lab::replay(&record).unwrap();
    assert_eq!(encoded, serde_json::to_vec(&replay.record()).unwrap());
    let player = serde_json::to_string(&first.player_view()).unwrap();
    for hidden in [
        "NaCl",
        "CaSO4",
        "Pitzer",
        "ionic_strength",
        "molalities",
        "inventory",
        "missing_species",
    ] {
        assert!(!player.contains(hidden));
    }
}

#[test]
fn pure_halite_recovery_matches_independent_saturation_and_balance_error() {
    let mut v = vessel(1.0);
    v.inventory.push(amount("NaCl", Phase::Solid, 8.0));
    let mut lab = Lab::new_brine(bench(v), 89).unwrap();
    mix(&mut lab, "sample");
    let r = evaporate_to(&mut lab, "sample", 0.5);
    assert!(evaluation(&r).evaluated);
    // Independent M3a/PHREEQC benchmark: halite saturation at 25 C.
    let expected = (8.0 - 6.129227565 * 0.5) * 0.05843977;
    lab.execute(Operation::Filter {
        from: "sample".into(),
        filtrate: "filtrate".into(),
        paper: "paper".into(),
    })
    .unwrap();
    lab.execute(Operation::Dry {
        vessel: "paper".into(),
    })
    .unwrap();
    let r = lab
        .execute(Operation::Measure {
            vessel: "paper".into(),
            instrument: "balance".into(),
            tare_kg: 0.05,
        })
        .unwrap();
    assert!((r.measurements[0].value - expected).abs() <= r.measurements[0].maximum_error);
    for step in &lab.record().steps {
        conserved(&step.result);
    }
}

#[test]
fn kcl_cooling_crystallizes_and_temperature_data_limits_clear_ph() {
    let mut v = vessel(1.0);
    v.temperature_k = 303.15;
    v.bath_k = Some(303.15);
    v.inventory.extend([
        amount("K+", Phase::Aqueous, 4.99),
        amount("Cl-", Phase::Aqueous, 4.99),
    ]);
    let mut lab = Lab::new_brine(bench(v), 1).unwrap();
    let warm = mix(&mut lab, "sample");
    assert!(evaluation(&warm).evaluated);
    assert_eq!(mol(&lab, "sample", "KCl", Phase::Solid), 0.0);
    let cold = lab
        .execute(Operation::SetBath {
            vessel: "sample".into(),
            temperature_k: Some(288.15),
        })
        .unwrap();
    assert!(evaluation(&cold).evaluated);
    assert!(mol(&lab, "sample", "KCl", Phase::Solid) > 0.4);
    assert!(lab.state().vessels["sample"].equilibrium_ph.is_some());
    let inventory = lab.state().vessels["sample"].inventory.clone();
    let outside = lab
        .execute(Operation::SetBath {
            vessel: "sample".into(),
            temperature_k: Some(383.15),
        })
        .unwrap();
    assert!(!evaluation(&outside).evaluated);
    assert!(lab.state().vessels["sample"].equilibrium_ph.is_none());
    assert_eq!(inventory, lab.state().vessels["sample"].inventory);
    assert!(
        outside
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::EquilibriumOutsideRange { .. }))
    );
    for step in &lab.record().steps {
        conserved(&step.result);
    }
}

#[test]
fn activity_selection_configuration_range_rejection_and_replay() {
    let mut v = vessel(1.0);
    v.inventory.extend([
        amount("Na+", Phase::Aqueous, 0.01),
        amount("Cl-", Phase::Aqueous, 0.01),
    ]);
    let mut lab = Lab::new_brine(bench(v), 98).unwrap();
    assert_eq!(
        evaluation(&mix(&mut lab, "sample")).selected_model,
        LabActivityModel::Davies
    );
    lab.execute(Operation::ConfigureEquilibrium {
        vessel: "sample".into(),
        settings: EquilibriumSettings {
            activity_model: LabActivityModel::Ideal,
            ..Default::default()
        },
    })
    .unwrap();
    let rejected = mix(&mut lab, "sample");
    assert!(!evaluation(&rejected).evaluated);
    assert!(lab.state().vessels["sample"].equilibrium_ph.is_none());
    lab.execute(Operation::ConfigureEquilibrium {
        vessel: "sample".into(),
        settings: EquilibriumSettings {
            activity_model: LabActivityModel::Pitzer,
            ..Default::default()
        },
    })
    .unwrap();
    assert!(evaluation(&mix(&mut lab, "sample")).evaluated);
    let encoded = serde_json::to_vec(&lab.record()).unwrap();
    assert_eq!(
        encoded,
        serde_json::to_vec(&Lab::replay(&lab.record()).unwrap().record()).unwrap()
    );
    let mut pure = Lab::new_brine(bench(vessel(0.1)), 9).unwrap();
    assert_eq!(
        evaluation(&mix(&mut pure, "sample")).selected_model,
        LabActivityModel::Ideal
    );
}

#[test]
fn open_atmosphere_co2_exchange_is_recorded_and_conserved_with_reservoir() {
    let mut lab = Lab::new_brine(bench(vessel(1.0)), 4).unwrap();
    lab.execute(Operation::ConfigureEquilibrium {
        vessel: "sample".into(),
        settings: EquilibriumSettings {
            atmosphere: AtmosphereBoundary::OpenCo2 {
                partial_pressure_pa: samples::PREINDUSTRIAL_CO2_PARTIAL_PRESSURE_PA,
                source: samples::PREINDUSTRIAL_CO2_SOURCE.url.into(),
            },
            ..Default::default()
        },
    })
    .unwrap();
    let r = mix(&mut lab, "sample");
    assert!(evaluation(&r).evaluated);
    assert!(evaluation(&r).co2_exchange_mol > 1e-6);
    assert_eq!(
        lab.atmosphere_co2_exchange_mol(),
        evaluation(&r).co2_exchange_mol
    );
    assert!(lab.state().vessels["sample"].equilibrium_ph.unwrap() < 6.0);
    conserved(&r);
    assert!(
        r.player_view()
            .notices
            .contains(&PlayerNotice::ReactionHeatUnevaluated)
    );
    assert_bit_replay(&lab);
}

#[test]
fn heater_evaporation_crystallizes_salt_with_closed_model_energy_ledger() {
    let mut v = vessel(0.1);
    v.inventory.extend([
        amount("Na+", Phase::Aqueous, 0.58),
        amount("Cl-", Phase::Aqueous, 0.58),
    ]);
    let mut b = bench(v);
    b.heaters.insert(
        "heater".into(),
        Heater {
            maximum_power_w: 1000.0,
            vessel: None,
            power_w: 0.0,
            evaporation_fraction: 0.0,
        },
    );
    let mut lab = Lab::new_brine(b, 17).unwrap();
    mix(&mut lab, "sample");
    assert_eq!(mol(&lab, "sample", "NaCl", Phase::Solid), 0.0);
    lab.execute(Operation::SetHeater {
        heater: "heater".into(),
        vessel: "sample".into(),
        power_w: 500.0,
        evaporation_fraction: 1.0,
    })
    .unwrap();
    let r = lab.execute(Operation::Advance { seconds: 30.0 }).unwrap();
    assert!(mol(&lab, "sample", "NaCl", Phase::Solid) > 0.001);
    assert!(r.heat.heater_j > 0.0 && r.heat.latent_j > 0.0);
    assert!(
        lab.state()
            .escaped
            .iter()
            .any(|a| a.phase == Phase::Gas && a.mol > 0.0)
    );
    for step in &lab.record().steps {
        conserved(&step.result);
    }
    assert_bit_replay(&lab);
}

#[test]
fn reference_only_solids_and_invalid_configuration_do_not_reuse_ph_or_mutate_history() {
    let mut lab = Lab::new_brine(bench(vessel(0.1)), 42).unwrap();
    mix(&mut lab, "sample");
    let settings = EquilibriumSettings {
        enabled_solids: vec!["natron".into()],
        ..Default::default()
    };
    lab.execute(Operation::ConfigureEquilibrium {
        vessel: "sample".into(),
        settings,
    })
    .unwrap();
    assert!(lab.state().vessels["sample"].equilibrium_ph.is_none());
    let r = lab
        .execute(Operation::SetBath {
            vessel: "sample".into(),
            temperature_k: Some(293.15),
        })
        .unwrap();
    assert_eq!(evaluation(&r).temperature_range_k, [298.15, 298.15]);
    assert!(!evaluation(&r).evaluated);
    let before = lab.record();
    let invalid = EquilibriumSettings {
        atmosphere: AtmosphereBoundary::OpenCo2 {
            partial_pressure_pa: f64::NAN,
            source: String::new(),
        },
        ..Default::default()
    };
    assert!(
        lab.execute(Operation::ConfigureEquilibrium {
            vessel: "sample".into(),
            settings: invalid
        })
        .is_err()
    );
    assert_eq!(before, lab.record());
}

#[test]
fn real_thermochemistry_precedes_missing_data_proxy() {
    let mut v = vessel(0.1);
    v.inventory.push(amount("KCl", Phase::Solid, 0.6));
    let mut lab = Lab::new_brine(bench(v), 0).unwrap();
    let r = mix(&mut lab, "sample");
    assert!(evaluation(&r).reaction_enthalpy_change_j.is_some());
    assert!(!r.warnings.iter().any(|w| matches!(
        w,
        Warning::ReactionHeatUnevaluated | Warning::UncalibratedBrineCaloricProxy { .. }
    )));
    let sample = samples::standard_seawater_unknown(VesselSpec::beaker(0.005), 0.1).unwrap();
    let mut v = sample.into_vessel();
    v.bath_k = Some(298.15);
    let mut lab = Lab::new_brine(bench(v), 0).unwrap();
    let r = mix(&mut lab, "sample");
    assert!(r.warnings.iter().any(|w| matches!(w, Warning::UncalibratedBrineCaloricProxy { missing_species } if !missing_species.is_empty())));
    assert!(
        r.player_view()
            .notices
            .contains(&PlayerNotice::ReactionHeatUnevaluated)
    );
}

#[test]
fn free_brine_equilibrium_recalculates_composition_at_energy_balanced_temperature() {
    let mut v = vessel(0.1);
    v.bath_k = None;
    v.inventory.push(amount("NaCl", Phase::Solid, 0.01));
    let mut lab = Lab::new_brine(bench(v), 13).unwrap();
    let r = mix(&mut lab, "sample");
    assert!(evaluation(&r).evaluated);
    assert!(lab.state().vessels["sample"].temperature_k < 298.15);
    assert!(
        (evaluation(&r).temperature_k - lab.state().vessels["sample"].temperature_k).abs() <= 1e-10
    );
    assert!(lab.state().vessels["sample"].equilibrium_ph.is_some());
    conserved(&r);
    assert_bit_replay(&lab);
}
