//! R3c (docs/core/R3c.md): an ammonia-route plan with a pre-heater at the
//! player's recorded recovery and limestone.
use chemifacta_core::{
    ammonia_recovery::{AbsorberConditions, ContactorDesign, RecoveryConditions},
    brine_purification::PurificationSettings,
};
use chemifacta_industry::{
    LimestoneBasis, Material, ProcessPlan, RecordedLimestone, RecordedRecovery,
};
use chemifacta_process::{
    ProcessModel,
    brine_purification::BrinePurificationDesign,
    soda::{SodaRoute, SodaSettings},
};
use std::collections::BTreeMap;

fn settings(conditions: RecoveryConditions) -> SodaSettings {
    SodaSettings {
        ammonia_recovery_conditions: Some(conditions),
        ..Default::default()
    }
}

fn raw(plan: &ProcessPlan, key: &str) -> f64 {
    plan.metrics.raw_materials_kg_per_t[key]
}

/// R2's best still (packed 4 m / 4 m, 100 ℃, steam 0.3, 1,800 s), lime 1.0.
fn r2_best(trays: u32) -> RecoveryConditions {
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    RecoveryConditions {
        lime_stage: Default::default(),
        contactor: packed,
        lime_stoichiometric_ratio: 1.0,
        temperature_k: 373.15,
        stages: 0,
        stage_efficiency: 0.65,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 1800.0,
        absorber: AbsorberConditions {
            contactor: packed,
            stages: 0,
            ..AbsorberConditions::default()
        },
        preheater_stages: trays,
    }
}

fn assert_same_plan(a: &ProcessPlan, b: &ProcessPlan, tolerance: f64) {
    assert_eq!(a.demands.len(), b.demands.len());
    for (x, y) in a.demands.iter().zip(&b.demands) {
        assert_eq!(x.material, y.material);
        assert!(
            (x.mass_kg_per_t - y.mass_kg_per_t).abs() <= tolerance * y.mass_kg_per_t.max(1.0),
            "{:?}: {} vs {}",
            x.material,
            x.mass_kg_per_t,
            y.mass_kg_per_t
        );
    }
    for (name, x, y) in [
        (
            "fuel",
            a.metrics.fuel_energy_gj_per_t,
            b.metrics.fuel_energy_gj_per_t,
        ),
        (
            "external heat",
            a.metrics.external_heating_gj_per_t,
            b.metrics.external_heating_gj_per_t,
        ),
        (
            "pre-heater CO2",
            a.metrics.preheater_co2_kg_per_t.unwrap(),
            b.metrics.preheater_co2_kg_per_t.unwrap(),
        ),
        (
            "recovery",
            a.metrics.ammonia_recovery_fraction.unwrap(),
            b.metrics.ammonia_recovery_fraction.unwrap(),
        ),
    ] {
        assert!(
            (x - y).abs() <= tolerance * y.abs().max(1.0),
            "{name}: {x} vs {y}"
        );
    }
}

/// When the records equal the model's values for the player's still, the
/// plan is the model's plan (the equivalent pre-heater has the same tray
/// efficiency, the lime section reproduces the same recovery).
#[test]
fn records_equal_to_the_model_give_the_model_plan() {
    let model = ProcessModel::soda().unwrap();
    for conditions in [
        RecoveryConditions {
            preheater_stages: 3,
            ..RecoveryConditions::improved()
        },
        RecoveryConditions {
            preheater_stages: 4,
            ..RecoveryConditions::default()
        },
        r2_best(4),
    ] {
        let truth = ProcessPlan::solve(&model, SodaRoute::Solvay, settings(conditions)).unwrap();
        let (plan, recovery, limestone) = ProcessPlan::solve_at_estimates(
            &model,
            settings(conditions),
            truth.metrics.ammonia_recovery_fraction.unwrap(),
            raw(&truth, "CaCO3"),
        )
        .unwrap();
        assert_eq!(recovery, RecordedRecovery::Reproduced);
        assert_eq!(limestone, RecordedLimestone::Reproduced);
        assert_eq!(plan.settings, settings(conditions));
        assert!(plan.all_unit_balances_close && plan.balance.closes(1e-8, 1e-8));
        assert_same_plan(&plan, &truth, 1e-6);
    }
}

/// The plan follows the records, not the model: the limestone and the
/// recovery are the recorded ones, and the balance closes.
#[test]
fn the_plan_reproduces_both_records() {
    let model = ProcessModel::soda().unwrap();
    let conditions = r2_best(4);
    let truth = ProcessPlan::solve(&model, SodaRoute::Solvay, settings(conditions)).unwrap();
    let without = ProcessPlan::solve(&model, SodaRoute::Solvay, settings(r2_best(0))).unwrap();
    // Between the still without a pre-heater and the model's pre-heater.
    let limestone = 0.5 * (raw(&truth, "CaCO3") + raw(&without, "CaCO3"));
    let recovery = truth.metrics.ammonia_recovery_fraction.unwrap() - 0.05;
    let (plan, r, l) =
        ProcessPlan::solve_at_estimates(&model, settings(conditions), recovery, limestone).unwrap();
    assert_eq!(
        (r, l),
        (RecordedRecovery::Reproduced, RecordedLimestone::Reproduced)
    );
    assert!(
        (raw(&plan, "CaCO3") - limestone).abs() < 1e-6,
        "{}",
        raw(&plan, "CaCO3")
    );
    assert!((plan.metrics.ammonia_recovery_fraction.unwrap() - recovery).abs() < 1e-9);
    assert!(plan.all_unit_balances_close && plan.balance.closes(1e-8, 1e-8));
    // Less pre-heater effect than the model's: more limestone, more kiln
    // fuel, less CO2 driven off; the limestone is carried on the road.
    assert!(raw(&plan, "CaCO3") > raw(&truth, "CaCO3") + 1.0);
    assert!(
        plan.metrics.preheater_co2_kg_per_t.unwrap()
            < truth.metrics.preheater_co2_kg_per_t.unwrap()
    );
    let carried: f64 = plan
        .demands
        .iter()
        .filter(|d| d.material == Material::Limestone)
        .map(|d| d.mass_kg_per_t)
        .sum();
    assert!((carried - raw(&plan, "CaCO3")).abs() < 1e-6);
}

/// Pre-heaters whose true efficiencies differ (R1 trays, bubble caps,
/// packing with sieve-tray pre-heaters, more lime-section stages) give the
/// same plan at the same records: no apparatus correlation enters it.
#[test]
fn internals_with_different_true_performance_give_the_same_recorded_plan() {
    let model = ProcessModel::soda().unwrap();
    let base = RecoveryConditions {
        preheater_stages: 3,
        ..RecoveryConditions::improved()
    };
    let variants = [
        base,
        RecoveryConditions { stages: 4, ..base },
        RecoveryConditions {
            contactor: Some(ContactorDesign::BubbleCapTray),
            ..base
        },
        RecoveryConditions {
            contactor: Some(ContactorDesign::Packed { height_m: 3.0 }),
            ..base
        },
    ];
    let truths: Vec<(f64, f64)> = variants
        .iter()
        .map(|c| {
            let p = ProcessPlan::solve(&model, SodaRoute::Solvay, settings(*c)).unwrap();
            (
                raw(&p, "CaCO3"),
                p.metrics.ammonia_recovery_fraction.unwrap(),
            )
        })
        .collect();
    assert!(
        truths.iter().any(|t| (t.0 - truths[0].0).abs() > 1.0),
        "the variants' pre-heaters must differ in the model: {truths:?}"
    );
    let plans: Vec<ProcessPlan> = variants
        .iter()
        .map(|c| {
            let (plan, r, l) =
                ProcessPlan::solve_at_estimates(&model, settings(*c), 0.6, 1100.0).unwrap();
            assert_eq!(
                (r, l),
                (RecordedRecovery::Reproduced, RecordedLimestone::Reproduced)
            );
            plan
        })
        .collect();
    for plan in &plans[1..] {
        assert_same_plan(plan, &plans[0], 1e-9);
    }
}

#[test]
fn records_outside_the_pre_heater_range_and_invalid_inputs() {
    let model = ProcessModel::soda().unwrap();
    let conditions = r2_best(4);
    let without = ProcessPlan::solve(&model, SodaRoute::Solvay, settings(r2_best(0))).unwrap();
    // More limestone than the still without a pre-heater: tray efficiency 0.
    let (high, _, l) = ProcessPlan::solve_at_estimates(
        &model,
        settings(conditions),
        0.9,
        raw(&without, "CaCO3") + 50.0,
    )
    .unwrap();
    assert_eq!(l, RecordedLimestone::OutsidePreheaterRange);
    assert!(high.metrics.preheater_co2_kg_per_t.unwrap().abs() < 1e-9);
    assert!((raw(&high, "CaCO3") - raw(&without, "CaCO3")).abs() < 0.5);
    // Less than any efficiency gives: efficiency 1.
    let (low, _, l) =
        ProcessPlan::solve_at_estimates(&model, settings(conditions), 0.9, 100.0).unwrap();
    assert_eq!(l, RecordedLimestone::OutsidePreheaterRange);
    assert!(raw(&low, "CaCO3") > 100.0);
    // The LOC1 function refuses a pre-heater; this one needs one.
    assert!(ProcessPlan::solve_at_recovery(&model, settings(conditions), 0.9).is_err());
    assert!(ProcessPlan::solve_at_estimates(&model, settings(r2_best(0)), 0.9, 1000.0).is_err());
    for (r, l) in [
        (1.1, 1000.0),
        (f64::NAN, 1000.0),
        (0.9, 0.0),
        (0.9, f64::INFINITY),
    ] {
        assert!(ProcessPlan::solve_at_estimates(&model, settings(conditions), r, l).is_err());
    }
    // Equivalent internals are never a player's setting.
    let mut carried = settings(conditions);
    carried.equivalent_preheater_efficiency = Some(0.5);
    assert!(ProcessPlan::solve_at_estimates(&model, carried, 0.9, 1000.0).is_err());
    // Determinism.
    let again = ProcessPlan::solve_at_estimates(&model, settings(conditions), 0.9, 100.0).unwrap();
    assert_eq!(
        raw(&again.0, "CaCO3").to_bits(),
        raw(&low, "CaCO3").to_bits()
    );
}

#[test]
fn still_only_limestone_adds_purification_lime_and_keeps_preheater_inside_range() {
    let model = ProcessModel::soda().unwrap();
    let conditions = r2_best(4);
    let design = BrinePurificationDesign {
        dissolved_salt: false,
        impurities_kg_per_kg_nacl: BTreeMap::from([
            ("MgCl2".into(), 0.30),
            ("CaCl2".into(), 0.15),
            ("Na2SO4".into(), 0.25),
        ]),
        extra_components_kg_per_kg_nacl: BTreeMap::new(),
        charge_uncertainty_c_per_mol_nacl: 0.0,
        conditions: PurificationSettings::bundled().unwrap(),
    };
    let purified = SodaSettings {
        brine_purification: Some(design),
        ..settings(conditions)
    };
    let truth_still = ProcessPlan::solve(&model, SodaRoute::Solvay, settings(conditions)).unwrap();
    let without_still =
        ProcessPlan::solve(&model, SodaRoute::Solvay, settings(r2_best(0))).unwrap();
    let truth_total = ProcessPlan::solve(&model, SodaRoute::Solvay, purified.clone()).unwrap();
    let purification_caco3 = raw(&truth_total, "CaCO3") - raw(&truth_still, "CaCO3");
    assert!(purification_caco3 > 10.0, "{purification_caco3}");

    let still_limestone = 0.5 * (raw(&truth_still, "CaCO3") + raw(&without_still, "CaCO3"));
    let recovery = truth_still.metrics.ammonia_recovery_fraction.unwrap();
    let (unpurified_at_mid, _, l0) = ProcessPlan::solve_at_estimates_with_basis(
        &model,
        settings(conditions),
        recovery,
        still_limestone,
        LimestoneBasis::StillOnly,
    )
    .unwrap();
    assert_eq!(l0, RecordedLimestone::Reproduced);

    let (plan_still, r1, l1) = ProcessPlan::solve_at_estimates_with_basis(
        &model,
        purified.clone(),
        recovery,
        still_limestone,
        LimestoneBasis::StillOnly,
    )
    .unwrap();
    assert_eq!(
        (r1, l1),
        (RecordedRecovery::Reproduced, RecordedLimestone::Reproduced),
    );
    assert!(plan_still.all_unit_balances_close && plan_still.balance.closes(1e-8, 1e-8));
    let purif = plan_still.metrics.purification.as_ref().unwrap();
    let gross_per_net = 1.0 + purif.soda_recycled_kg_per_t / 1000.0;
    let decomposed = chemifacta_process::soda::FuelData::builtin()
        .unwrap()
        .proc2
        .lime_kiln_decomposed_fraction;
    let purif_caco3_per_t = purif.lime_kg_per_t
        * (model.molar_mass("CaCO3").unwrap() / model.molar_mass("Ca(OH)2").unwrap())
        / decomposed;
    // Upper bound when unpurified still was CO2-limited (purification kiln CO2 offsets gas shortfall):
    let additive = raw(&unpurified_at_mid, "CaCO3") * gross_per_net + purif_caco3_per_t;
    assert!(
        raw(&plan_still, "CaCO3") <= additive + 0.1
            && raw(&plan_still, "CaCO3") > raw(&unpurified_at_mid, "CaCO3") * gross_per_net,
        "still basis total {} vs additive {additive} (purif_caco3={purif_caco3_per_t}, gross_per_net={gross_per_net})",
        raw(&plan_still, "CaCO3"),
    );

    let (plan_total, r2, l2) = ProcessPlan::solve_at_estimates_with_basis(
        &model,
        purified,
        recovery,
        raw(&plan_still, "CaCO3"),
        LimestoneBasis::TotalPlant,
    )
    .unwrap();
    assert_eq!(
        (r2, l2),
        (RecordedRecovery::Reproduced, RecordedLimestone::Reproduced)
    );
    assert!(
        (raw(&plan_total, "CaCO3") - raw(&plan_still, "CaCO3")).abs() < 1e-4,
        "total basis {} vs still basis {}",
        raw(&plan_total, "CaCO3"),
        raw(&plan_still, "CaCO3")
    );
}
