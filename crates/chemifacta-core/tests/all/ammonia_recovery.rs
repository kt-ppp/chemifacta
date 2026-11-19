use chemifacta_core::{
    ammonia_recovery::{AmmoniaRecoveryModel, LimeChemistry, RecoveryConditions, RecoveryResult},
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

#[test]
fn r2_formats_conserve_scale_and_do_not_use_legacy_efficiency_sliders() {
    use chemifacta_core::ammonia_recovery::ContactorDesign::*;
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    for stripper in [SieveTray, BubbleCapTray, Packed { height_m: 4.0 }] {
        for absorber in [SieveTray, BubbleCapTray, Packed { height_m: 4.0 }] {
            let mut c = RecoveryConditions::improved();
            c.contactor = Some(stripper);
            c.absorber.contactor = Some(absorber);
            let reference = model.recover(&feed(1.0, 1.2), &c).unwrap();
            conserves(&feed(1.0, 1.2), &reference);
            assert_eq!(reference, model.recover(&feed(1.0, 1.2), &c).unwrap());
            c.stage_efficiency = 0.01;
            c.absorber.stage_efficiency = 0.02;
            assert_eq!(reference, model.recover(&feed(1.0, 1.2), &c).unwrap());
            for scale in [0.001, 100.0] {
                let f = feed(scale, 1.2);
                let result = model.recover(&f, &c).unwrap();
                conserves(&f, &result);
                close(reference.recovery_fraction, result.recovery_fraction);
                close(reference.heat_required_j * scale, result.heat_required_j);
            }
        }
    }
}

#[test]
fn r2_packing_height_monotonicity_and_ignored_tray_count() {
    use chemifacta_core::ammonia_recovery::ContactorDesign;
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    let mut c = RecoveryConditions::improved();
    let mut previous = 0.0;
    for height in [0.0, 0.1, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 20.0] {
        c.contactor = Some(ContactorDesign::Packed { height_m: height });
        c.absorber.contactor = c.contactor;
        let r = model.recover(&f, &c).unwrap();
        assert!(r.recovery_fraction + 1e-12 >= previous);
        previous = r.recovery_fraction;
        c.stages = 0;
        c.absorber.stages = 128;
        assert_eq!(r, model.recover(&f, &c).unwrap());
    }
    c.contactor = Some(ContactorDesign::Packed { height_m: 1e-8 });
    assert!(model.strip(&f, &c).unwrap().recovery_fraction < 1e-6);
    // Inspect both sides of every integer equivalent-stage transition.
    let hetp = c.contactor_performance().unwrap().hetp_m.unwrap();
    for n in 1..20 {
        let mut values = Vec::new();
        for delta in [-1e-6, 0.0, 1e-6] {
            c.contactor = Some(ContactorDesign::Packed {
                height_m: (f64::from(n) + delta) * hetp,
            });
            values.push(model.strip(&f, &c).unwrap().recovery_fraction);
        }
        assert!(
            values.windows(2).all(|v| v[1] + 1e-10 >= v[0]),
            "{values:?}"
        );
    }
}

#[test]
fn r2_packing_imposed_time_is_known_geometry_and_time_improves_transfer() {
    use chemifacta_core::ammonia_recovery::ContactorDesign;
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    let mut c = RecoveryConditions::improved();
    c.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    let mut previous = 0.0;
    for seconds_per_m in [0.0, 30.0, 300.0, 900.0, 1800.0] {
        c.contact_time_s = seconds_per_m;
        assert_eq!(
            c.residence_seconds().unwrap(),
            (4.0 * seconds_per_m).max(c.lime_stage.residence_time_s)
        );
        let result = model.strip(&f, &c).unwrap();
        assert!(result.recovery_fraction >= previous);
        previous = result.recovery_fraction;
        // HETP changes with the gas load, but known imposed time cannot.
        let time = c.residence_seconds().unwrap();
        c.steam_ratio_kg_per_kg_water = 0.15;
        assert_eq!(time, c.residence_seconds().unwrap());
        c.stages = 128;
        assert_eq!(time, c.residence_seconds().unwrap());
        c.steam_ratio_kg_per_kg_water = 0.3;
    }
}

#[test]
fn r2_candidate_inverse_kernels_and_operating_envelope() {
    use chemifacta_core::ammonia_recovery::ContactorDesign::*;
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = feed(1.0, 1.2);
    let mut c = RecoveryConditions::improved();
    c.contactor = Some(BubbleCapTray);
    let eta = c.contactor_performance().unwrap().stage_efficiency;
    assert_eq!(
        model.strip(&f, &c).unwrap(),
        model.strip_with_efficiency(&f, &c, eta).unwrap()
    );
    assert!(
        model
            .strip_with_efficiency(&f, &c, eta / 2.0)
            .unwrap()
            .recovery_fraction
            < model.strip(&f, &c).unwrap().recovery_fraction
    );
    c.contactor = Some(Packed { height_m: 4.0 });
    let hetp = c.contactor_performance().unwrap().hetp_m.unwrap();
    assert_eq!(
        model.strip(&f, &c).unwrap(),
        model.strip_with_hetp(&f, &c, hetp).unwrap()
    );
    assert!(
        model
            .strip_with_hetp(&f, &c, 2.0 * hetp)
            .unwrap()
            .recovery_fraction
            < model.strip(&f, &c).unwrap().recovery_fraction
    );
    for height in [-1.0, f64::NAN, 20.01] {
        c.contactor = Some(Packed { height_m: height });
        assert!(model.recover(&f, &c).is_err());
    }
    c.contactor = Some(SieveTray);
    c.steam_ratio_kg_per_kg_water = 0.61;
    assert!(model.recover(&f, &c).is_err());
    c.steam_ratio_kg_per_kg_water = 0.0;
    assert_eq!(model.recover(&f, &c).unwrap().recovery_fraction, 0.0);
    let sieve = RecoveryConditions {
        contactor: Some(SieveTray),
        ..Default::default()
    };
    let mut cap = sieve;
    cap.contactor = Some(BubbleCapTray);
    assert!(
        cap.contactor_performance().unwrap().stage_efficiency
            > sieve.contactor_performance().unwrap().stage_efficiency
    );
    for c in [sieve, cap] {
        eprintln!(
            "R2 correlation reference: {:?}",
            c.contactor_performance().unwrap()
        );
    }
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
    // Explicit old meter basis, but PROC4 physics applies to all actual inventory.
    let model = AmmoniaRecoveryModel::builtin()
        .unwrap()
        .with_lime_chemistry(LimeChemistry::Legacy);
    let mut previous = -1.0;
    for ratio in [0.0, 0.25, 0.5, 1.0] {
        let c = RecoveryConditions {
            lime_stoichiometric_ratio: ratio,
            ..RecoveryConditions::default()
        };
        let f = feed(1.0, ratio);
        let r = model.recover(&f, &c).unwrap();
        conserves(&f, &r);
        assert!(r.recovery_fraction > previous);
        assert!(r.lime_consumed_mol <= ratio + 1e-12);
        assert!(
            r.residual_ammonia_mol + amount(&r.residual, "H+", Phase::Aqueous)
                >= 2.0 * (1.0 - ratio) - 1e-9
        );
        previous = r.recovery_fraction;
    }
    let r = model
        .recover(&feed(1.0, 0.1), &RecoveryConditions::improved())
        .unwrap();
    assert!(r.lime_consumed_mol > 0.0 && r.lime_consumed_mol <= 0.1);
    assert!(r.residual_ammonia_mol + amount(&r.residual, "H+", Phase::Aqueous) >= 1.8 - 1e-9);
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
        close(r.residual_ammonia_mol, 2.0);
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

/// PROC3 (docs/core/PROC3.md): a liquor with the carbonation tower's
/// carbonate. NH4+ balances Cl- (fixed) and the carbonate (free).
fn carbonated_feed(lime_mol: f64) -> Mixture {
    let elements = ElementTable::builtin().unwrap();
    let mut feed = Mixture::new();
    for (formula, phase, mol) in [
        ("H2O", Phase::Liquid, 1.0 / 0.018015),
        ("NH4+", Phase::Aqueous, 2.0 + 0.3 + 2.0 * 0.05),
        ("Cl-", Phase::Aqueous, 2.0),
        ("HCO3-", Phase::Aqueous, 0.3),
        ("CO3^2-", Phase::Aqueous, 0.05),
        ("CO2", Phase::Aqueous, 0.04),
        ("Ca(OH)2", Phase::Solid, lime_mol),
    ] {
        feed.set_amount(
            Species::parse(formula, phase, &elements).unwrap(),
            AmountOfSubstance(mol),
        )
        .unwrap();
    }
    feed
}
fn amount(m: &Mixture, formula: &str, phase: Phase) -> f64 {
    m.amount(&Species::parse(formula, phase, &ElementTable::builtin().unwrap()).unwrap())
        .0
}

#[test]
fn proc4_finite_lime_precipitates_carbonate_and_conserves_unused_solid() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let c = RecoveryConditions::improved();
    let mut previous = -1.0;
    for lime in [0.0, 0.2, 0.39, 0.8, 1.2, 1.39, 1.6, 2.4] {
        let f = carbonated_feed(lime);
        let r = model.recover(&f, &c).unwrap();
        conserves(&f, &r);
        assert!(r.lime_consumed_mol >= -1e-12 && r.lime_consumed_mol <= lime + 1e-12);
        close(
            r.lime_consumed_mol + amount(&r.residual, "Ca(OH)2", Phase::Solid),
            lime,
        );
        close(
            r.carbonate_precipitated_mol,
            amount(&r.residual, "CaCO3", Phase::Solid),
        );
        assert!(r.carbonate_precipitated_mol <= 0.39 + 1e-12);
        // R3d thermal coupling: below carbonate equivalence (0..0.39), exothermic
        // CaCO3 precipitation cuts live-steam condensation (G_bot) slightly (~1e-5);
        // once lime exceeds carbonate, recovery rises strictly.
        if lime > 0.39 {
            assert!(r.recovery_fraction > previous);
        } else {
            assert!(r.recovery_fraction + 1e-4 >= previous);
        }
        previous = r.recovery_fraction;
    }
}

#[test]
fn proc3_charged_lime_reacts_whatever_the_stated_ratio() {
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let f = carbonated_feed(1.6);
    let base = model.recover(&f, &RecoveryConditions::improved()).unwrap();
    for ratio in [0.0, 0.5, 1.0, 3.0] {
        let c = RecoveryConditions {
            lime_stoichiometric_ratio: ratio,
            ..RecoveryConditions::improved()
        };
        let r = model.recover(&f, &c).unwrap();
        assert_eq!(r.recovery_fraction, base.recovery_fraction);
        // R3c.1: the stated ratio is over the stoichiometric lime,
        // CO2(aq) + (NH4+ + HCO3-)/2 = 0.04 + 2.7/2 = 1.39.
        close(r.lime_required_mol, ratio * 1.39);
    }
}

/// R3c.1 (docs/core/R3c.md 13 章): the stoichiometric slaked lime frees all
/// the ammonia and precipitates all the carbonate, leaving no lime; it is
/// C_total + ½(Cl- − Na+) by the element and charge balance, and NH4+/2
/// (the same bits) for an NH4Cl solution.
#[test]
fn stoichiometric_lime_is_a_material_requirement_not_a_finite_time_guarantee() {
    use chemifacta_core::ammonia_recovery::{ammonia_and_carbonate, lime_stoichiometric_mol};
    let elements = ElementTable::builtin().unwrap();
    let model = AmmoniaRecoveryModel::builtin().unwrap();
    let dry = carbonated_feed(0.0);
    let stoichiometric = lime_stoichiometric_mol(&dry, &elements).unwrap();
    let (_, carbon) = ammonia_and_carbonate(&dry, &elements).unwrap();
    close(
        stoichiometric,
        carbon + 0.5 * amount(&dry, "Cl-", Phase::Aqueous),
    );
    close(stoichiometric, 1.39);
    // Exactly that lime: every NH4+ freed, every carbonate calcite, no lime
    // left over; a little less leaves NH4+ fixed.
    let r = model
        .recover(
            &carbonated_feed(stoichiometric),
            &RecoveryConditions::improved(),
        )
        .unwrap();
    assert!(amount(&r.residual, "NH4+", Phase::Aqueous) > 0.0);
    conserves(&carbonated_feed(stoichiometric), &r);
    close(r.carbonate_precipitated_mol, carbon);
    assert!(amount(&r.residual, "Ca(OH)2", Phase::Solid) > 0.0);
    let short = model
        .recover(
            &carbonated_feed(0.99 * stoichiometric),
            &RecoveryConditions::improved(),
        )
        .unwrap();
    assert!(amount(&short.residual, "NH4+", Phase::Aqueous) > 0.02);
    // NH4Cl: NH4+/2, bit for bit (R1's definition).
    let mut nh4cl = Mixture::new();
    for (formula, phase, mol) in [
        ("H2O", Phase::Liquid, 0.01 / 0.018015),
        ("NH4+", Phase::Aqueous, 0.001_234_567),
        ("Cl-", Phase::Aqueous, 0.001_234_567),
    ] {
        nh4cl
            .set_amount(
                Species::parse(formula, phase, &elements).unwrap(),
                AmountOfSubstance(mol),
            )
            .unwrap();
    }
    assert_eq!(
        lime_stoichiometric_mol(&nh4cl, &elements)
            .unwrap()
            .to_bits(),
        (0.5 * 0.001_234_567_f64).to_bits()
    );
}

#[test]
fn proc3_equals_legacy_for_a_carbonate_free_liquor() {
    // The R1/R2 laboratory charges exactly ratio * NH4+/2 of lime to an
    // NH4Cl solution: the two lime chemistries must agree exactly.
    let proc3 = AmmoniaRecoveryModel::builtin().unwrap();
    let legacy = proc3.clone().with_lime_chemistry(LimeChemistry::Legacy);
    for ratio in [0.0, 0.5, 1.0, 1.1, 1.5] {
        let f = feed(1.0, ratio);
        let c = RecoveryConditions {
            lime_stoichiometric_ratio: ratio,
            ..RecoveryConditions::improved()
        };
        let (a, b) = (
            proc3.recover(&f, &c).unwrap(),
            legacy.recover(&f, &c).unwrap(),
        );
        assert_eq!(a.recovery_fraction, b.recovery_fraction);
        assert_eq!(a.residual, b.residual);
        assert_eq!(a.heat_required_j, b.heat_required_j);
        assert_eq!(a.carbonate_precipitated_mol, 0.0);
        let (a, b) = (proc3.strip(&f, &c).unwrap(), legacy.strip(&f, &c).unwrap());
        assert_eq!(a.stripping_recovery_fraction, b.stripping_recovery_fraction);
    }
}

#[test]
fn proc4_old_meter_basis_does_not_restore_instant_lime_or_a_ratio_cap() {
    let legacy = AmmoniaRecoveryModel::builtin()
        .unwrap()
        .with_lime_chemistry(LimeChemistry::Legacy);
    let new = AmmoniaRecoveryModel::builtin().unwrap();
    let f = carbonated_feed(1.6);
    let c = RecoveryConditions::improved();
    let a = legacy.recover(&f, &c).unwrap();
    let b = new.recover(&f, &c).unwrap();
    assert_eq!(a.residual, b.residual);
    assert_eq!(a.recovery_fraction, b.recovery_fraction);
    assert!(amount(&a.residual, "Ca(OH)2", Phase::Solid) > 0.0);
    conserves(&f, &a);
}
