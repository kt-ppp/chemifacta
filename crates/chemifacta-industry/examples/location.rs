use chemifacta_industry::{
    Costs, Evaluator, compare_recovery,
    scenario::{
        fully_surveyed_knowledge, omniscient_demo_scenario, omniscient_demo_scenario_with_options,
    },
};
use chemifacta_process::{ProcessModel, soda::SodaSettings};
use chemifacta_world::Region;
use std::time::Instant;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let region = Region::generate(0x4348_454d)?;
    let stride = std::env::args()
        .nth(1)
        .map(|s| s.parse::<u32>())
        .transpose()?
        .unwrap_or(40);
    let start = Instant::now();
    let scenario = omniscient_demo_scenario(&region, stride)?;
    println!(
        "network nodes={} links={} candidates={} build_ms={:.3}",
        scenario.network.nodes().len(),
        scenario.network.links().len(),
        scenario.candidates.len(),
        start.elapsed().as_secs_f64() * 1000.0
    );
    println!("resources={:?}", scenario.resource_positions);
    let knowledge = fully_surveyed_knowledge(&region)?;
    let costs = Costs::bundled()?;
    let evaluator = Evaluator {
        network: &scenario.network,
        catalog: &scenario.catalog,
        knowledge: &knowledge,
        terminals: &scenario.terminals,
        costs: &costs,
        product_t_per_day: 0.1,
    };
    let model = ProcessModel::soda()?;
    let start = Instant::now();
    let comparison = compare_recovery(
        &evaluator,
        &model,
        &scenario.candidates,
        &SodaSettings::default(),
        0.80,
        0.995,
    )?;
    println!(
        "comparison_ms={:.3}",
        start.elapsed().as_secs_f64() * 1000.0
    );
    for (name, stage) in [("before", &comparison.before), ("after", &comparison.after)] {
        for (method, set) in [("Leblanc", &stage.leblanc), ("Solvay", &stage.solvay)] {
            if let Some(best) = set.best() {
                println!(
                    "{name} {method} site={:?} pos={:?} cost={:.6} fuel_GJ={:.6} transport_GJ={:.6} rejected={}",
                    best.site,
                    best.position,
                    best.total_cost_per_t,
                    best.fuel_energy_gj_per_t,
                    best.transport_energy_gj_per_t,
                    set.rejected.len()
                );
                println!(
                    "  acid_supply={:?} acid_heat_upper_GJ={:.6}",
                    best.acid_supply, best.acid_rejected_heat_upper_bound_gj_per_t
                );
                for (key, cost) in &best.costs {
                    println!("  {key}: {cost:.6}");
                }
                for t in &best.transport {
                    println!(
                        "  {:?}: kg/t={:.3} km={:.3} endpoint={:?}",
                        t.demand.material, t.demand.mass_kg_per_t, t.distance_km, t.counterparty
                    );
                }
            } else {
                println!(
                    "{name} {method}: NO FEASIBLE SITE {:?}",
                    set.rejected.first()
                );
            }
        }
    }
    for point in &comparison.break_even {
        println!("break_even={point:?}");
    }
    println!("\n| NH3 price/kg | before winner | before cost/t | after winner | after cost/t |");
    println!("|---:|---|---:|---|---:|");
    for price in [0.5, 2.0, 6.0, 80.0, 100.0] {
        let mut winners = Vec::new();
        for point in &comparison.break_even {
            let cost = point.solvay_cost_without_ammonia + price * point.ammonia_kg_per_t;
            winners.push(if cost < point.leblanc_cost_per_t {
                ("Solvay", cost)
            } else {
                ("Leblanc", point.leblanc_cost_per_t)
            });
        }
        if winners.len() == 2 {
            println!(
                "| {price} | {} | {:.6} | {} | {:.6} |",
                winners[0].0, winners[0].1, winners[1].0, winners[1].1
            );
        }
    }
    let city_waste = omniscient_demo_scenario_with_options(&region, stride, false)?;
    let baseline = Evaluator {
        network: &city_waste.network,
        catalog: &city_waste.catalog,
        terminals: &city_waste.terminals,
        ..evaluator
    };
    for (name, plan) in [
        ("purchased-acid/city-waste baseline", &comparison.plans[0]),
        ("after/city-waste baseline", &comparison.plans[3]),
    ] {
        if let Some(best) = baseline.evaluate(plan, &city_waste.candidates)?.best() {
            println!(
                "{name}: site={:?} cost={:.6}/t",
                best.site, best.total_cost_per_t
            );
        }
    }
    if let Some(movement) = comparison.movement {
        println!(
            "best site {:?} -> {:?}, cost change {:.3}/t",
            movement.from, movement.to, movement.cost_change_per_t
        );
    }
    Ok(())
}
