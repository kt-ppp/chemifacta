//! R2 location recalculation on the original M12c map and candidate grid.
use chemifacta_core::ammonia_recovery::{ContactorDesign, RecoveryConditions};
use chemifacta_industry::{
    Costs, Evaluator, compare_operating_conditions,
    scenario::{fully_surveyed_knowledge, omniscient_demo_scenario},
};
use chemifacta_process::{ProcessModel, soda::SodaSettings};
use chemifacta_world::Region;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let region = Region::generate(0x4348_454d)?;
    let scenario = omniscient_demo_scenario(&region, 40)?;
    let knowledge = fully_surveyed_knowledge(&region)?;
    let costs = Costs::bundled()?;
    let mut before = RecoveryConditions {
        contactor: Some(ContactorDesign::SieveTray),
        ..Default::default()
    };
    before.absorber.contactor = Some(ContactorDesign::SieveTray);
    // A declared physical candidate. Economic search reports whether it is
    // selected at each site/scale; no research state enters this comparison.
    let mut after = RecoveryConditions::improved();
    after.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    after.absorber.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    let comparison = compare_operating_conditions(
        &Evaluator {
            network: &scenario.network,
            catalog: &scenario.catalog,
            knowledge: &knowledge,
            terminals: &scenario.terminals,
            costs: &costs,
            product_t_per_day: 0.1,
        },
        &ProcessModel::soda()?,
        &scenario.candidates,
        &SodaSettings::default(),
        &before,
        &after,
    )?;
    println!(
        "conditions,method,acid_supply,site,x_m,z_m,selected,recovery,cost_t,fuel_gj_t,external_heat_gj_t,ammonia_kg_t,raw_cost_t,fuel_cost_t,ammonia_cost_t,waste_cost_t,heat_cost_t,freight_cost_t"
    );
    for (i, (name, stage)) in [
        ("initial-sieve", &comparison.before),
        ("packing-4m", &comparison.after),
    ]
    .into_iter()
    .enumerate()
    {
        for (method, set) in [("sulfate", &stage.leblanc), ("ammonia", &stage.solvay)] {
            for c in &set.candidates {
                let selected = stage
                    .best()
                    .is_some_and(|best| best.site == c.site && best.route == c.route);
                let sum = |prefix: &str| {
                    c.costs
                        .iter()
                        .filter(|(k, _)| k.starts_with(prefix))
                        .map(|(_, v)| v)
                        .sum::<f64>()
                };
                let rate = if method == "ammonia" {
                    format!("{:.12}", stage.ammonia_recovery)
                } else {
                    String::new()
                };
                let nh3 = if method == "ammonia" {
                    comparison.plans[2 + i].metrics.raw_materials_kg_per_t["NH3-makeup"]
                } else {
                    0.0
                };
                println!(
                    "{name},{method},{:?},{},{},{},{selected},{rate},{:.9},{:.9},{:.9},{nh3:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9}",
                    c.acid_supply,
                    c.site.0,
                    c.position.x_m,
                    c.position.z_m,
                    c.total_cost_per_t,
                    c.fuel_energy_gj_per_t,
                    c.external_heating_gj_per_t,
                    sum("raw:"),
                    sum("fuel:"),
                    sum("makeup:"),
                    sum("waste:") + sum("emission:"),
                    sum("heat:"),
                    sum("transport:")
                );
            }
        }
    }
    if let Some(movement) = comparison.movement {
        eprintln!(
            "best site {:?} -> {:?}, cost change {:.3}/t",
            movement.from, movement.to, movement.cost_change_per_t
        );
    }
    for point in &comparison.break_even {
        eprintln!("{point:?}");
    }
    Ok(())
}
