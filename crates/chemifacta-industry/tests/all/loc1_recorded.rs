//! LOC1: an ammonia-route plan at the player's recorded recovery.
use chemifacta_core::ammonia_recovery::{ContactorDesign, RecoveryConditions};
use chemifacta_industry::{Material, ProcessPlan, RecordedRecovery};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};

fn settings(conditions: RecoveryConditions) -> SodaSettings {
    SodaSettings {
        ammonia_recovery_conditions: Some(conditions),
        ..Default::default()
    }
}

fn makeup(plan: &ProcessPlan) -> f64 {
    plan.metrics.raw_materials_kg_per_t["NH3-makeup"]
}

fn demand(plan: &ProcessPlan, material: Material) -> f64 {
    plan.demands
        .iter()
        .filter(|d| d.material == material)
        .map(|d| d.mass_kg_per_t)
        .sum()
}

#[test]
fn the_plan_reproduces_the_supplied_recovery_and_keeps_the_conditions() {
    let model = ProcessModel::soda().unwrap();
    let conditions = RecoveryConditions::default();
    let truth = ProcessPlan::solve(&model, SodaRoute::Solvay, settings(conditions)).unwrap();
    let true_recovery = truth.metrics.ammonia_recovery_fraction.unwrap();
    // A record that disagrees with the model by a wide margin.
    let recorded = (true_recovery + 0.3).min(0.9);
    let (plan, outcome) =
        ProcessPlan::solve_at_recovery(&model, settings(conditions), recorded).unwrap();
    assert_eq!(outcome, RecordedRecovery::Reproduced);
    assert!((plan.metrics.ammonia_recovery_fraction.unwrap() - recorded).abs() < 1e-9);
    assert!(plan.all_unit_balances_close && plan.balance.closes(1e-8, 1e-8));
    assert_eq!(plan.settings, settings(conditions));
    // The player's lime and steam are kept: limestone and the stripper's
    // boiler water do not move with the recovery.
    let raw = |p: &ProcessPlan, k: &str| p.metrics.raw_materials_kg_per_t[k];
    assert!((raw(&plan, "CaCO3") - raw(&truth, "CaCO3")).abs() < 1e-9);
    // R3d B2: top steam G_top = steam_ratio * feed_water is unchanged, while
    // boiler water G_bot = G_top + condensation rises slightly with higher NH3
    // desorption enthalpy.
    assert!(
        raw(&plan, "water") >= raw(&truth, "water")
            && (raw(&plan, "water") - raw(&truth, "water")) < 200.0,
        "plan water {} vs truth water {}",
        raw(&plan, "water"),
        raw(&truth, "water"),
    );
    // More recovered ammonia: less makeup, carried on the road.
    assert!(makeup(&plan) < makeup(&truth) - 1.0);
    assert!((demand(&plan, Material::Ammonia) - makeup(&plan)).abs() < 1e-9);
}

#[test]
fn the_makeup_follows_the_supplied_recovery_not_the_model() {
    let model = ProcessModel::soda().unwrap();
    // The circulating ammonia per tonne: the makeup with nothing recovered.
    let legacy = |r| {
        ProcessPlan::solve(
            &model,
            SodaRoute::Solvay,
            SodaSettings {
                ammonia_recovery: r,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let circulating = makeup(&legacy(0.0));
    for conditions in [
        RecoveryConditions::default(),
        RecoveryConditions::improved(),
    ] {
        for recorded in [0.123, 0.5, 0.8] {
            let (plan, outcome) =
                ProcessPlan::solve_at_recovery(&model, settings(conditions), recorded).unwrap();
            if outcome == RecordedRecovery::AboveOperatingLimit {
                continue;
            }
            assert!(
                (makeup(&plan) - circulating * (1.0 - recorded)).abs() < 1e-6 * circulating,
                "{recorded}: {} vs {}",
                makeup(&plan),
                circulating * (1.0 - recorded)
            );
        }
    }
}

/// The result depends on the player's operating inputs and the supplied
/// recovery only: internals that give different true recoveries give the
/// same plan at the same recorded recovery.
#[test]
fn internals_with_different_true_recoveries_give_the_same_recorded_plan() {
    let model = ProcessModel::soda().unwrap();
    let base = RecoveryConditions::improved();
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
    let truths: Vec<f64> = variants
        .iter()
        .map(|c| {
            ProcessPlan::solve(&model, SodaRoute::Solvay, settings(*c))
                .unwrap()
                .metrics
                .ammonia_recovery_fraction
                .unwrap()
        })
        .collect();
    assert!(
        truths.iter().any(|r| (r - truths[0]).abs() > 1e-3),
        "the variants must differ in the model: {truths:?}"
    );
    let plans: Vec<ProcessPlan> = variants
        .iter()
        .map(|c| {
            let (plan, outcome) =
                ProcessPlan::solve_at_recovery(&model, settings(*c), 0.6).unwrap();
            assert_eq!(outcome, RecordedRecovery::Reproduced);
            plan
        })
        .collect();
    for plan in &plans[1..] {
        assert_eq!(plan.demands.len(), plans[0].demands.len());
        for (a, b) in plan.demands.iter().zip(&plans[0].demands) {
            assert_eq!(a.material, b.material);
            assert!((a.mass_kg_per_t - b.mass_kg_per_t).abs() < 1e-6);
        }
        assert!(
            (plan.metrics.fuel_energy_gj_per_t - plans[0].metrics.fuel_energy_gj_per_t).abs()
                < 1e-9
        );
        assert!(
            (plan.metrics.external_heating_gj_per_t - plans[0].metrics.external_heating_gj_per_t)
                .abs()
                < 1e-9
        );
    }
}

#[test]
fn recoveries_beyond_the_operating_limit_and_invalid_inputs() {
    let model = ProcessModel::soda().unwrap();
    let (plan, outcome) =
        ProcessPlan::solve_at_recovery(&model, settings(RecoveryConditions::default()), 1.0)
            .unwrap();
    assert_eq!(outcome, RecordedRecovery::AboveOperatingLimit);
    assert!(plan.metrics.ammonia_recovery_fraction.unwrap() < 1.0);
    for bad in [-0.1, 1.1, f64::NAN] {
        assert!(
            ProcessPlan::solve_at_recovery(&model, settings(RecoveryConditions::default()), bad)
                .is_err()
        );
    }
    assert!(ProcessPlan::solve_at_recovery(&model, SodaSettings::default(), 0.5).is_err());
    let idle = RecoveryConditions {
        contact_time_s: 0.0,
        ..RecoveryConditions::default()
    };
    let (plan, outcome) = ProcessPlan::solve_at_recovery(&model, settings(idle), 0.5).unwrap();
    assert_eq!(outcome, RecordedRecovery::NoStripping);
    assert_eq!(plan.metrics.ammonia_recovery_fraction, Some(0.0));
}

/// A record of exactly the model's recovery gives the model's plan (the
/// M12UI fixture relies on it).
#[test]
fn the_model_recovery_gives_the_model_plan() {
    let model = ProcessModel::soda().unwrap();
    for conditions in [
        RecoveryConditions::default(),
        RecoveryConditions::improved(),
    ] {
        let truth = ProcessPlan::solve(&model, SodaRoute::Solvay, settings(conditions)).unwrap();
        let recovery = truth.metrics.ammonia_recovery_fraction.unwrap();
        let (plan, outcome) =
            ProcessPlan::solve_at_recovery(&model, settings(conditions), recovery).unwrap();
        assert_eq!(outcome, RecordedRecovery::Reproduced);
        for (a, b) in plan.demands.iter().zip(&truth.demands) {
            assert_eq!(a.material, b.material);
            assert!((a.mass_kg_per_t - b.mass_kg_per_t).abs() < 1e-6 * (1.0 + b.mass_kg_per_t));
        }
        assert!(
            (plan.metrics.fuel_energy_gj_per_t - truth.metrics.fuel_energy_gj_per_t).abs() < 1e-9
        );
    }
}
