use chemifacta_core::{
    ammonia_recovery::{AmmoniaRecoveryModel, RecoveryConditions, RecoveryResult},
    element::ElementTable,
    mixture::Mixture,
    species::{Phase, Species},
    units::AmountOfSubstance,
};

fn feed(scale: f64, lime_mol: f64) -> Mixture {
    let elements = ElementTable::builtin().unwrap();
    let mut feed = Mixture::new();
    for (formula, phase, mol) in [
        ("H2O", Phase::Liquid, 1.0 / 0.018015),
        ("NH4+", Phase::Aqueous, 2.0),
        ("Cl-", Phase::Aqueous, 2.0),
        ("Ca(OH)2", Phase::Solid, lime_mol),
        ("Na+", Phase::Aqueous, 0.5),
        ("Cl-", Phase::Aqueous, 2.5),
    ] {
        feed.set_amount(
            Species::parse(formula, phase, &elements).unwrap(),
            AmountOfSubstance(mol * scale),
        )
        .unwrap();
    }
    feed
}
fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-8 + 1e-11 * a.abs().max(b.abs()),
        "{a} != {b}"
    );
}
fn conserves(feed: &Mixture, r: &RecoveryResult) {
    let elements = ElementTable::builtin().unwrap();
    let mut element_ledger = std::collections::BTreeMap::<String, f64>::new();
    let mut mass = 0.0;
    let mut charge = 0.0;
    for (inventory, sign) in [
        (feed, 1.0),
        (&r.steam_feed, 1.0),
        (&r.residual, -1.0),
        (&r.recovered, -1.0),
        (&r.vent, -1.0),
    ] {
        for (e, n) in inventory.element_amounts().unwrap() {
            *element_ledger.entry(e).or_default() += sign * n.0;
        }
        mass += sign * inventory.total_mass(&elements).unwrap().0;
        charge += sign * inventory.total_charge().unwrap().0;
        assert!(inventory.amounts().values().all(|n| n.0 >= 0.0));
    }
    for n in element_ledger.values() {
        close(*n, 0.0);
    }
    close(mass, 0.0);
    close(charge, 0.0);
    close(
        r.inlet_enthalpy_j + r.heat_required_j,
        r.outlet_enthalpy_j + r.rejected_heat_j,
    );
    assert!(
        r.energy_residual_j.abs()
            <= 1e-8 + 1e-12 * r.inlet_enthalpy_j.abs().max(r.outlet_enthalpy_j.abs())
    );
    let ammonium = Species::parse("NH4+", Phase::Aqueous, &elements).unwrap();
    let ammonia = Species::parse("NH3", Phase::Aqueous, &elements).unwrap();
    close(
        r.recovered_nh3_mol + r.residual_ammonia_mol + r.vent_nh3_mol,
        feed.amount(&ammonium).0 + feed.amount(&ammonia).0,
    );
}

#[test]
fn finite_materials_energy_losses_and_determinism() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    let saved = f.clone();
    for c in [
        RecoveryConditions::default(),
        RecoveryConditions::improved(),
    ] {
        let result = model.recover(&f, &c).unwrap();
        conserves(&f, &result);
        assert_eq!(f, saved);
        assert_eq!(result, model.recover(&f, &c).unwrap());
        assert!(result.residual_ammonia_mol > 0.0 && result.vent_nh3_mol > 0.0);
        assert!(result.heat_required_j > 0.0 && result.steam_kg > 0.0);
        assert!(
            result
                .warnings
                .iter()
                .any(|w| w.contains("UnspecifiedSourceTemperatureRange"))
        );
        eprintln!(
            "recovery={} heat={} steam={}",
            result.recovery_fraction, result.heat_required_j, result.steam_kg
        );
    }
}

#[test]
fn stronger_operation_improves_recovery_at_real_utility_cost() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    let before = model.recover(&f, &RecoveryConditions::default()).unwrap();
    let after = model.recover(&f, &RecoveryConditions::improved()).unwrap();
    assert!(after.recovery_fraction > before.recovery_fraction);
    assert!(after.heat_required_j > before.heat_required_j);
    assert!(after.steam_kg > before.steam_kg);
    assert_eq!(
        RecoveryConditions::default().stage_efficiency,
        RecoveryConditions::improved().stage_efficiency
    );
    assert_eq!(
        RecoveryConditions::default().absorber.stage_efficiency,
        RecoveryConditions::improved().absorber.stage_efficiency
    );
}

#[test]
fn analytical_acid_trap_uses_exactly_the_same_stripping_model() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    for c in [
        RecoveryConditions::default(),
        RecoveryConditions::improved(),
    ] {
        let total = model.recover(&f, &c).unwrap();
        let analytical = model.strip(&f, &c).unwrap();
        assert_eq!(analytical.residual, total.residual);
        assert_eq!(analytical.steam_feed, total.steam_feed);
        assert_eq!(analytical.stripped_nh3_mol, total.stripped_nh3_mol);
        assert_eq!(
            analytical.stripping_recovery_fraction,
            total.stripping_recovery_fraction
        );
        assert_eq!(
            analytical.recovery_fraction,
            analytical.stripping_recovery_fraction
        );
        assert_eq!(analytical.recovered_nh3_mol, total.stripped_nh3_mol);
        assert_eq!(analytical.vent_nh3_mol, 0.0);
        assert!(analytical.recovery_fraction > total.recovery_fraction);
        conserves(&f, &analytical);
        assert_eq!(analytical, model.strip(&f, &c).unwrap());
        let mut different_absorber = c;
        different_absorber.absorber.stages = 0;
        different_absorber.absorber.temperature_k = 373.15;
        different_absorber.absorber.water_ratio_kg_per_kg_feed_water = 0.0;
        assert_eq!(analytical, model.strip(&f, &different_absorber).unwrap());
    }
}

#[test]
fn stripper_monotonicity_temperature_stages_time_steam_and_efficiency() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    let base = RecoveryConditions::default();
    for axis in 0..5 {
        let mut previous_residual = f64::INFINITY;
        for value in [0.25, 0.5, 0.75, 1.0] {
            let mut c = base;
            match axis {
                0 => c.temperature_k = 298.15 + 75.0 * value,
                1 => c.stages = (8.0 * value) as u32,
                2 => c.contact_time_s = 1200.0 * value,
                3 => c.steam_ratio_kg_per_kg_water = 0.4 * value,
                _ => c.stage_efficiency = value,
            }
            let r = model.recover(&f, &c).unwrap();
            assert!(r.residual_ammonia_mol < previous_residual, "axis {axis}");
            previous_residual = r.residual_ammonia_mol;
        }
    }
}

#[test]
fn lime_shortage_retains_ammonium_and_cannot_consume_absent_inventory() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    let mut previous = -1.0;
    for ratio in [0.0, 0.25, 0.5, 1.0] {
        let c = RecoveryConditions {
            lime_stoichiometric_ratio: ratio,
            ..RecoveryConditions::default()
        };
        let r = model.recover(&f, &c).unwrap();
        conserves(&f, &r);
        assert!(r.recovery_fraction > previous);
        close(r.lime_consumed_mol, ratio);
        assert!(r.residual_ammonia_mol >= 2.0 * (1.0 - ratio));
        previous = r.recovery_fraction;
    }
    let r = model
        .recover(&feed(1.0, 0.1), &RecoveryConditions::improved())
        .unwrap();
    close(r.lime_consumed_mol, 0.1);
    assert!(r.residual_ammonia_mol >= 1.8);
}

#[test]
fn colder_larger_and_more_efficient_absorber_reduces_vent_only() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    for axis in 0..4 {
        let mut previous = f64::INFINITY;
        let mut residual = None;
        for value in [0.25, 0.5, 0.75, 1.0] {
            let mut c = RecoveryConditions::default();
            match axis {
                0 => c.absorber.temperature_k = 373.15 - 75.0 * value,
                1 => c.absorber.water_ratio_kg_per_kg_feed_water = value,
                2 => c.absorber.stages = (8.0 * value) as u32,
                _ => c.absorber.stage_efficiency = value,
            }
            let r = model.recover(&f, &c).unwrap();
            assert!(r.vent_nh3_mol < previous, "axis {axis}");
            if let Some(old) = residual {
                assert_eq!(old, r.residual_ammonia_mol);
            }
            residual = Some(r.residual_ammonia_mol);
            previous = r.vent_nh3_mol;
        }
    }
}

#[test]
fn zero_contact_or_steam_and_zero_absorber_are_explicit_limits() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    for axis in 0..4 {
        let mut c = RecoveryConditions::default();
        match axis {
            0 => c.stages = 0,
            1 => c.contact_time_s = 0.0,
            2 => c.steam_ratio_kg_per_kg_water = 0.0,
            _ => c.stage_efficiency = 0.0,
        }
        let r = model.recover(&f, &c).unwrap();
        assert_eq!(r.recovered_nh3_mol, 0.0);
        assert_eq!(r.residual_ammonia_mol, 2.0);
        conserves(&f, &r);
    }
    let mut c = RecoveryConditions::default();
    c.absorber.stages = 0;
    let r = model.recover(&f, &c).unwrap();
    assert_eq!(r.recovery_fraction, 0.0);
    assert!(r.vent_nh3_mol > 0.0);
    close(r.vent_nh3_mol, r.stripped_nh3_mol);
    conserves(&f, &r);
}

#[test]
fn scale_invariance_and_saved_conditions() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let c = RecoveryConditions::improved();
    let saved: RecoveryConditions = toml::from_str(
        r#"
lime_stoichiometric_ratio = 1.0
temperature_k = 353.15
stages = 2
stage_efficiency = 0.65
steam_ratio_kg_per_kg_water = 0.08
contact_time_s = 300.0
[absorber]
temperature_k = 298.15
stages = 2
stage_efficiency = 0.9
water_ratio_kg_per_kg_feed_water = 1.0
"#,
    )
    .unwrap();
    assert_eq!(saved, RecoveryConditions::default());
    let reference = model.recover(&feed(1.0, 1.2), &c).unwrap();
    for scale in [0.001, 0.1, 10.0, 1000.0] {
        let f = feed(scale, 1.2);
        let r = model.recover(&f, &c).unwrap();
        conserves(&f, &r);
        close(r.recovery_fraction, reference.recovery_fraction);
        close(r.heat_required_j / scale, reference.heat_required_j);
        close(r.steam_kg / scale, reference.steam_kg);
    }
}

#[test]
fn rejects_invalid_and_unsupported_inputs_transactionally() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    for axis in 0..9 {
        let mut c = RecoveryConditions::default();
        match axis {
            0 => c.temperature_k = 374.0,
            1 => c.temperature_k = 298.0,
            2 => c.stages = 129,
            3 => c.steam_ratio_kg_per_kg_water = -1.0,
            4 => c.stage_efficiency = 1.01,
            5 => c.contact_time_s = f64::NAN,
            6 => c.absorber.temperature_k = 272.0,
            7 => c.absorber.water_ratio_kg_per_kg_feed_water = f64::INFINITY,
            _ => c.lime_stoichiometric_ratio = -1.0,
        }
        assert!(model.recover(&f, &c).is_err(), "axis {axis}");
    }
    assert!(
        model
            .recover(&Mixture::new(), &RecoveryConditions::default())
            .is_err()
    );
}
