use chemifacta_core::ammonia_recovery::RecoveryConditions;
use chemifacta_industry::{
    Costs, Evaluator, Material, ProcessPlan,
    capital::installed_equipment_count,
    compare_operating_conditions, compare_recovery,
    scenario::{fully_surveyed_knowledge, omniscient_demo_scenario},
};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
use chemifacta_world::Region;

#[test]
fn r2_single_columns_price_height_and_internals_without_research_state() {
    use chemifacta_core::ammonia_recovery::ContactorDesign::*;
    use chemifacta_industry::capital::estimated_construction_cost;
    use chemifacta_process::equipment::{Dimensions, Scale};
    let model = ProcessModel::soda().unwrap();
    let mut conditions = RecoveryConditions::improved();
    let quote = |c| {
        estimated_construction_cost(
            20,
            SodaRoute::Solvay,
            &SodaSettings {
                ammonia_recovery_conditions: Some(c),
                ..Default::default()
            },
            Dimensions::preset(Scale::Pilot),
            &model,
        )
        .unwrap()
    };
    let legacy = quote(conditions);
    conditions.contactor = Some(SieveTray);
    conditions.absorber.contactor = Some(SieveTray);
    let sieve = quote(conditions);
    assert!(sieve < legacy);
    conditions.contactor = Some(BubbleCapTray);
    conditions.absorber.contactor = Some(BubbleCapTray);
    assert!(quote(conditions) > sieve);
    conditions.stages *= 2;
    assert!(quote(conditions) > sieve);
    conditions.contactor = Some(Packed { height_m: 2.0 });
    conditions.absorber.contactor = conditions.contactor;
    let low = quote(conditions);
    conditions.contactor = Some(Packed { height_m: 4.0 });
    conditions.absorber.contactor = conditions.contactor;
    assert!(quote(conditions) > low);
}

#[test]
fn conditions_control_actual_boundaries_and_scalar_recovery_cannot_override_them() {
    let model = ProcessModel::soda().unwrap();
    let settings = |c, old| SodaSettings {
        ammonia_recovery_conditions: Some(c),
        ammonia_recovery: old,
        ..Default::default()
    };
    let default = ProcessPlan::solve(
        &model,
        SodaRoute::Solvay,
        settings(RecoveryConditions::default(), 0.1),
    )
    .unwrap();
    let good = ProcessPlan::solve(
        &model,
        SodaRoute::Solvay,
        settings(RecoveryConditions::improved(), 0.1),
    )
    .unwrap();
    let same = ProcessPlan::solve(
        &model,
        SodaRoute::Solvay,
        settings(RecoveryConditions::improved(), 0.99),
    )
    .unwrap();
    assert_eq!(good.metrics, same.metrics);
    assert!(
        good.metrics.ammonia_recovery_fraction.unwrap()
            > default.metrics.ammonia_recovery_fraction.unwrap()
    );
    assert!(
        good.metrics.raw_materials_kg_per_t["NH3-makeup"]
            < default.metrics.raw_materials_kg_per_t["NH3-makeup"]
    );
    for key in ["CaCO3", "water", "fuel-carbon"] {
        assert!(
            good.metrics.raw_materials_kg_per_t[key] > default.metrics.raw_materials_kg_per_t[key],
            "missing increased {key}"
        );
    }
    assert!(good.balance.closes(1e-8, 1e-8) && good.all_unit_balances_close);
    let water = good
        .demands
        .iter()
        .find(|d| d.material == Material::Water)
        .unwrap();
    assert!(
        water
            .boundary_ports
            .iter()
            .any(|p| p == "ammonia-stripper:feed")
    );
    for plan in [&default, &good] {
        let count = plan
            .demands
            .iter()
            .map(|d| d.boundary_ports.len())
            .sum::<usize>();
        assert_eq!(
            count,
            plan.metrics
                .location_loads
                .iter()
                .filter(|l| l.transport_required && l.mass_kg_per_t_product > 0.0)
                .count()
        );
    }
    let graph = good.settings.flowsheet(&model, SodaRoute::Solvay).unwrap();
    let count =
        installed_equipment_count(graph.nodes.len() as u64, SodaRoute::Solvay, &good.settings)
            .unwrap();
    let base_count = installed_equipment_count(
        graph.nodes.len() as u64,
        SodaRoute::Solvay,
        &default.settings,
    )
    .unwrap();
    let a = RecoveryConditions::default();
    let b = RecoveryConditions::improved();
    assert_eq!(
        count - base_count,
        u64::from(b.stages - a.stages + b.absorber.stages - a.absorber.stages)
    );
}

#[test]
fn location_comparison_preserves_additive_costs_and_has_no_knowledge_flag() {
    let region = Region::generate(0x4348_454d).unwrap();
    let scenario = omniscient_demo_scenario(&region, 40).unwrap();
    let knowledge = fully_surveyed_knowledge(&region).unwrap();
    let costs = Costs::bundled().unwrap();
    let evaluator = Evaluator {
        network: &scenario.network,
        catalog: &scenario.catalog,
        knowledge: &knowledge,
        terminals: &scenario.terminals,
        costs: &costs,
        product_t_per_day: 0.1,
    };
    let model = ProcessModel::soda().unwrap();
    let before = RecoveryConditions::default();
    let after = RecoveryConditions::improved();
    let comparison = compare_operating_conditions(
        &evaluator,
        &model,
        &scenario.candidates,
        &SodaSettings::default(),
        &before,
        &after,
    )
    .unwrap();
    for (stage, plan) in [
        (&comparison.before, &comparison.plans[2]),
        (&comparison.after, &comparison.plans[3]),
    ] {
        assert_eq!(
            Some(stage.ammonia_recovery),
            plan.metrics.ammonia_recovery_fraction
        );
        for c in &stage.solvay.candidates {
            assert_eq!(c.costs.values().sum::<f64>(), c.total_cost_per_t);
        }
    }
    let change = comparison.movement.as_ref().unwrap();
    let delta = change.cost_changes.values().sum::<f64>();
    assert!((delta - change.cost_change_per_t).abs() < 1e-8);
    // No experiment/research state enters this API. Identical conditions must
    // give identical rates, candidates, routes and costs in both stages.
    let repeated = compare_operating_conditions(
        &evaluator,
        &model,
        &scenario.candidates,
        &SodaSettings::default(),
        &after,
        &after,
    )
    .unwrap();
    assert_eq!(repeated.before, repeated.after);
    let mut invalid = after;
    invalid.temperature_k = 400.0;
    assert!(
        compare_operating_conditions(
            &evaluator,
            &model,
            &scenario.candidates,
            &SodaSettings::default(),
            &before,
            &invalid
        )
        .is_err()
    );
    let conditions_settings = SodaSettings {
        ammonia_recovery_conditions: Some(before),
        ..Default::default()
    };
    assert!(
        compare_recovery(
            &evaluator,
            &model,
            &scenario.candidates,
            &conditions_settings,
            0.8,
            0.995
        )
        .is_err()
    );
}
