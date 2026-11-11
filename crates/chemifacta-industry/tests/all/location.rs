use chemifacta_industry::scenario::*;
use chemifacta_industry::*;
use chemifacta_logistics::{FlowDirection, FreightRequest, LogisticsState, RouteMetric};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
use chemifacta_world::{Mineral, PlayerKnowledge, Position, Region, SurveyTarget};
use std::{collections::BTreeSet, sync::OnceLock};

struct Fixture {
    region: Region,
    scenario: DemoScenario,
    knowledge: PlayerKnowledge,
    costs: Costs,
    comparison: ResearchComparison,
}
fn fixture() -> &'static Fixture {
    static FIXTURE: OnceLock<Fixture> = OnceLock::new();
    FIXTURE.get_or_init(|| {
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
        let comparison = compare_recovery(
            &evaluator,
            &ProcessModel::soda().unwrap(),
            &scenario.candidates,
            &SodaSettings::default(),
            0.80,
            0.995,
        )
        .unwrap();
        Fixture {
            region,
            scenario,
            knowledge,
            costs,
            comparison,
        }
    })
}
fn evaluator<'a>(
    f: &'a Fixture,
    knowledge: &'a PlayerKnowledge,
    costs: &'a Costs,
) -> Evaluator<'a> {
    Evaluator {
        network: &f.scenario.network,
        catalog: &f.scenario.catalog,
        knowledge,
        terminals: &f.scenario.terminals,
        costs,
        product_t_per_day: 0.1,
    }
}
fn distance(a: Position, b: Position) -> f64 {
    f64::from(a.x_m.abs_diff(b.x_m)).hypot(f64::from(a.z_m.abs_diff(b.z_m)))
}
fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-8 * a.abs().max(b.abs()).max(1.0),
        "{a} != {b}"
    );
}

#[test]
fn research_moves_the_optimum_from_fuel_or_sulfur_toward_brine_and_limestone() {
    let f = fixture();
    let before = f.comparison.before.best().unwrap();
    let after = f.comparison.after.best().unwrap();
    assert_eq!(before.route, SodaRoute::Leblanc);
    assert!(f.comparison.before.solvay.best().unwrap().total_cost_per_t > before.total_cost_per_t);
    assert_eq!(after.route, SodaRoute::Solvay);
    assert!(after.total_cost_per_t < f.comparison.after.leblanc.best().unwrap().total_cost_per_t);
    assert_ne!(before.site, after.site);
    // Relative resource proximity, never an absolute coordinate or node ID.
    let p = &f.scenario.resource_positions;
    assert!(
        ["coal", "sulfur"]
            .into_iter()
            .any(|key| distance(before.position, p[key]) < distance(after.position, p[key]))
    );
    for key in ["lake", "limestone"] {
        assert!(
            distance(after.position, p[key]) < distance(before.position, p[key]),
            "did not approach {key}"
        );
    }
}

#[test]
fn unassayed_limestone_is_unavailable_even_after_research() {
    let f = fixture();
    let limestone = f
        .region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Limestone)
        .unwrap()
        .id;
    let mut knowledge = PlayerKnowledge::default();
    for report in f
        .knowledge
        .reports()
        .iter()
        .filter(|r| r.target != SurveyTarget::Deposit(limestone))
    {
        knowledge.apply(report.clone()).unwrap();
    }
    let result = evaluator(f, &knowledge, &f.costs)
        .evaluate(&f.comparison.plans[3], &f.scenario.candidates)
        .unwrap();
    assert!(result.best().is_none());
    assert_eq!(result.rejected.len(), f.scenario.candidates.len());
}

#[test]
fn unknown_world_resources_never_become_suppliers() {
    let f = fixture();
    let empty = PlayerKnowledge::default();
    for plan in &f.comparison.plans {
        assert!(
            evaluator(f, &empty, &f.costs)
                .evaluate(plan, &f.scenario.candidates)
                .unwrap()
                .best()
                .is_none()
        );
    }
    assert!(f.region.knowledge().reports().is_empty());
}

#[test]
fn wet_brine_and_all_transported_boundaries_are_counted_once() {
    let f = fixture();
    for plan in &f.comparison.plans {
        if plan.acid_synthesis.is_some() {
            continue;
        }
        let ports: BTreeSet<_> = plan
            .demands
            .iter()
            .flat_map(|d| &d.boundary_ports)
            .collect();
        let expected: BTreeSet<_> = plan
            .metrics
            .location_loads
            .iter()
            .filter(|p| p.transport_required && p.mass_kg_per_t_product > 0.0)
            .map(|p| &p.port)
            .collect();
        assert_eq!(ports, expected);
        close(
            plan.demands.iter().map(|d| d.mass_kg_per_t).sum(),
            plan.metrics
                .location_loads
                .iter()
                .filter(|p| p.transport_required)
                .map(|p| p.mass_kg_per_t_product)
                .sum(),
        );
    }
    let plan = &f.comparison.plans[3];
    let brine = plan
        .demands
        .iter()
        .find(|d| d.material == Material::Brine)
        .unwrap();
    let raw = &plan.metrics.raw_materials_kg_per_t;
    assert!(brine.mass_kg_per_t > 3.0 * raw["NaCl"]);
    assert!(
        brine
            .boundary_ports
            .iter()
            .any(|p| p.starts_with("brine-water"))
    );
    let after = f.comparison.after.best().unwrap();
    let flow = after
        .transport
        .iter()
        .find(|t| t.demand.material == Material::Brine)
        .unwrap();
    assert!(flow.cost_per_t > 0.0 && flow.distance_km > 0.0);
    close(flow.demand.mass_kg_per_t, brine.mass_kg_per_t);
    assert!(
        (flow.flow.grams_per_day.0 as f64 / 1000.0 / after.product_t_per_day - brine.mass_kg_per_t)
            .abs()
            < 0.011
    );
}

#[test]
fn process_upstream_and_wet_boundary_balances_close() {
    let f = fixture();
    for plan in &f.comparison.plans {
        assert!(plan.balance.closes(1e-8, 1e-8));
        assert!(plan.all_unit_balances_close);
        let input: f64 = plan
            .metrics
            .location_loads
            .iter()
            .filter(|p| p.incoming)
            .map(|p| p.mass_kg_per_t_product)
            .sum();
        let output: f64 = plan
            .metrics
            .location_loads
            .iter()
            .filter(|p| !p.incoming)
            .map(|p| p.mass_kg_per_t_product)
            .sum();
        close(input, output);
        if let Some(acid) = &plan.acid_synthesis {
            assert!(acid.closes());
            close(
                input - acid.acid_kg_per_t
                    + acid.sulfur_kg_per_t
                    + acid.oxygen_kg_per_t
                    + acid.water_kg_per_t,
                output,
            );
            assert!(acid.rejected_heat_upper_bound_gj_per_t > 0.0);
        }
    }
    assert!(f.region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn freight_can_be_dispatched_and_all_cargo_conserved() {
    let f = fixture();
    let best = f.comparison.after.best().unwrap();
    let mut logistics =
        LogisticsState::new(f.scenario.catalog.clone(), f.scenario.network.clone()).unwrap();
    for t in &best.transport {
        let flow = &t.flow;
        let (from, to) = match flow.direction {
            FlowDirection::Procurement => (flow.counterparty, best.site),
            FlowDirection::Shipment => (best.site, flow.counterparty),
        };
        logistics
            .deposit(from, &flow.cargo, flow.grams_per_day)
            .unwrap();
        if from != to {
            logistics
                .dispatch(&FreightRequest {
                    from,
                    to,
                    cargo: flow.cargo.clone(),
                    amount: flow.grams_per_day,
                    metric: RouteMetric::Cost,
                })
                .unwrap();
        }
    }
    for _ in 0..10 {
        logistics.advance_day().unwrap();
    }
    assert!(
        logistics
            .conservation_audit()
            .unwrap()
            .values()
            .all(|a| a.is_balanced())
    );
    assert!(logistics.shipments().is_empty());
}

#[test]
fn cost_decomposition_contains_no_site_or_technology_bonus() {
    let f = fixture();
    for set in [
        &f.comparison.before.leblanc,
        &f.comparison.before.solvay,
        &f.comparison.after.solvay,
    ] {
        for result in &set.candidates {
            close(result.total_cost_per_t, result.costs.values().sum());
            close(
                result.transport.iter().map(|t| t.cost_per_t).sum(),
                result.logistics.cost_microcredits_per_day as f64 / 1e6 / result.product_t_per_day,
            );
            assert!(result.costs.keys().all(|k| {
                [
                    "raw:",
                    "fuel:",
                    "makeup:",
                    "waste:",
                    "emission:",
                    "heat:",
                    "transport:",
                ]
                .iter()
                .any(|p| k.starts_with(p))
            }));
        }
    }
    // deny_unknown_fields makes an injected site/research coefficient invalid.
    let data = include_str!("../../../../data/industry/costs.toml");
    assert!(Costs::from_toml(&format!("{data}\nsite_bonus = 123.0\n")).is_err());
    assert!(Costs::from_toml(&format!("{data}\nresearch_bonus = 123.0\n")).is_err());
    let movement = f.comparison.movement.as_ref().unwrap();
    close(
        movement.cost_change_per_t,
        movement.cost_changes.values().sum(),
    );
}

#[test]
fn ammonia_break_even_prices_predict_both_routes_without_rerouting() {
    let f = fixture();
    let points = &f.comparison.break_even;
    assert_eq!(points.len(), 2);
    assert!(points[0].ammonia_price_per_kg.unwrap() < f.costs.ammonia_per_kg);
    assert!(points[1].ammonia_price_per_kg.unwrap() > f.costs.ammonia_per_kg);
    for (point, plan) in points.iter().zip(&f.comparison.plans[2..]) {
        let p = point.ammonia_price_per_kg.unwrap();
        for multiplier in [0.5, 2.0] {
            let mut costs = f.costs.clone();
            costs.ammonia_per_kg = p * multiplier;
            let set = evaluator(f, &f.knowledge, &costs)
                .evaluate(plan, &f.scenario.candidates)
                .unwrap();
            let cost = set.best().unwrap().total_cost_per_t;
            close(
                cost,
                point.solvay_cost_without_ammonia + costs.ammonia_per_kg * point.ammonia_kg_per_t,
            );
            assert_eq!(cost < point.leblanc_cost_per_t, multiplier < 1.0);
        }
    }
}

#[test]
fn reordered_candidates_and_terminals_produce_identical_results() {
    let f = fixture();
    let mut candidates = f.scenario.candidates.clone();
    candidates.reverse();
    let mut terminals = f.scenario.terminals.clone();
    terminals.reverse();
    let mut e = evaluator(f, &f.knowledge, &f.costs);
    e.terminals = &terminals;
    assert_eq!(
        e.evaluate(&f.comparison.plans[3], &candidates).unwrap(),
        f.comparison.after.solvay
    );
}

#[test]
fn purchased_acid_remains_an_option_when_sulfur_is_unknown_or_expensive() {
    let f = fixture();
    let mut costs = f.costs.clone();
    costs.sulfur_per_kg = 100.0;
    let comparison = compare_recovery(
        &evaluator(f, &f.knowledge, &costs),
        &ProcessModel::soda().unwrap(),
        &f.scenario.candidates,
        &SodaSettings::default(),
        0.8,
        0.995,
    )
    .unwrap();
    assert_eq!(
        comparison.before.leblanc.best().unwrap().acid_supply,
        AcidSupply::Purchased
    );
}

#[test]
fn centralized_waste_sensitivity_can_legitimately_keep_industry_in_the_city() {
    let f = fixture();
    let s = omniscient_demo_scenario_with_options(&f.region, 40, false).unwrap();
    let e = Evaluator {
        network: &s.network,
        catalog: &s.catalog,
        terminals: &s.terminals,
        ..evaluator(f, &f.knowledge, &f.costs)
    };
    // Original purchased-acid / city-waste baseline is preserved as a sensitivity.
    let before = e.evaluate(&f.comparison.plans[0], &s.candidates).unwrap();
    let after = e.evaluate(&f.comparison.plans[3], &s.candidates).unwrap();
    assert_eq!(before.best().unwrap().site, after.best().unwrap().site);
}

#[test]
fn invalid_inputs_and_capacity_fail_without_partial_results() {
    let f = fixture();
    let plan = &f.comparison.plans[3];
    let mut costs = f.costs.clone();
    costs.ammonia_per_kg = f64::NAN;
    assert!(
        evaluator(f, &f.knowledge, &costs)
            .evaluate(plan, &f.scenario.candidates)
            .is_err()
    );
    let mut e = evaluator(f, &f.knowledge, &f.costs);
    assert!(e.evaluate(plan, &[]).is_err());
    assert!(e.evaluate(plan, &[f.scenario.candidates[0]; 2]).is_err());
    e.product_t_per_day = 1e5;
    assert!(
        e.evaluate(plan, &f.scenario.candidates)
            .unwrap()
            .best()
            .is_none()
    );
    e.product_t_per_day = f64::INFINITY;
    assert!(e.evaluate(plan, &f.scenario.candidates).is_err());
    assert!(
        compare_recovery(
            &evaluator(f, &f.knowledge, &f.costs),
            &ProcessModel::soda().unwrap(),
            &f.scenario.candidates,
            &SodaSettings::default(),
            -0.1,
            0.995
        )
        .is_err()
    );
}

#[test]
fn quantity_costs_are_identical_at_every_site_for_the_same_plan() {
    let f = fixture();
    for plan in &f.comparison.plans {
        let set = evaluator(f, &f.knowledge, &f.costs)
            .evaluate(plan, &f.scenario.candidates)
            .unwrap();
        let base = |e: &CandidateEvaluation| {
            e.costs
                .iter()
                .filter(|(k, _)| !k.starts_with("transport:"))
                .map(|(k, v)| (k.clone(), *v))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let expected = base(set.best().unwrap());
        for candidate in &set.candidates {
            assert_eq!(base(candidate), expected);
        }
    }
}

#[test]
fn unknown_sulfur_forces_purchase_without_unlocking_or_disabling_chemistry() {
    let f = fixture();
    let sulfur = f
        .region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::NativeSulfur)
        .unwrap()
        .id;
    let mut knowledge = PlayerKnowledge::default();
    for report in f
        .knowledge
        .reports()
        .iter()
        .filter(|r| r.target != SurveyTarget::Deposit(sulfur))
    {
        knowledge.apply(report.clone()).unwrap();
    }
    let e = evaluator(f, &knowledge, &f.costs);
    assert!(
        e.evaluate(&f.comparison.plans[1], &f.scenario.candidates)
            .unwrap()
            .best()
            .is_none()
    );
    assert!(
        e.evaluate(&f.comparison.plans[0], &f.scenario.candidates)
            .unwrap()
            .best()
            .is_some()
    );
}

#[test]
fn hcl_capture_transports_the_entire_acid_including_absorption_water() {
    let f = fixture();
    let plan = ProcessPlan::solve(
        &ProcessModel::soda().unwrap(),
        SodaRoute::Leblanc,
        SodaSettings {
            hcl_capture_fraction: 1.0,
            ..Default::default()
        },
    )
    .unwrap();
    let acid = plan
        .demands
        .iter()
        .find(|d| d.material == Material::RecoveredAcid)
        .unwrap();
    assert!(acid.mass_kg_per_t > 3.0 * plan.metrics.byproducts_kg_per_t["HCl-recovered"]);
    let set = evaluator(f, &f.knowledge, &f.costs)
        .evaluate(&plan, &f.scenario.candidates)
        .unwrap();
    assert!(set.best().is_some());
}

#[test]
fn lake_salinity_alone_does_not_prove_a_nacl_feedstock() {
    let f = fixture();
    let mut knowledge = PlayerKnowledge::default();
    for mut report in f.knowledge.reports().iter().cloned() {
        if matches!(report.target, SurveyTarget::Lake(_)) {
            report.measurements.retain(|m| {
                m.property
                    != chemifacta_world::Property::MassFractionPpm(
                        chemifacta_world::Substance::NaCl,
                    )
            });
        }
        knowledge.apply(report).unwrap();
    }
    assert!(
        evaluator(f, &knowledge, &f.costs)
            .evaluate(&f.comparison.plans[3], &f.scenario.candidates)
            .unwrap()
            .best()
            .is_none()
    );
}
