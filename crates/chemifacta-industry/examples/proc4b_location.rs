//! PROC4b model-only location costs, using the R3c location experiment.
use chemifacta_core::ammonia_recovery::{ContactorDesign, RecoveryConditions};
use chemifacta_industry::{
    Costs, Evaluator, ProcessPlan,
    scenario::{fully_surveyed_knowledge, omniscient_demo_scenario},
};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
use chemifacta_world::Region;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let region = Region::generate(0x4348_454d)?;
    let scenario = omniscient_demo_scenario(&region, 40)?;
    let knowledge = fully_surveyed_knowledge(&region)?;
    let costs = Costs::bundled()?;
    let model = ProcessModel::soda()?;
    let evaluator = Evaluator {
        network: &scenario.network,
        catalog: &scenario.catalog,
        knowledge: &knowledge,
        terminals: &scenario.terminals,
        costs: &costs,
        product_t_per_day: 0.1,
    };
    println!(
        "preheater,ratio,site_x,site_z,total_t,raw_t,fuel_t,makeup_t,freight_t,recovery,limestone_kg_t,fuel_GJ_t"
    );
    for pre in [0, 4] {
        for ratio in [1.0, 1.1, 1.35] {
            let mut c = RecoveryConditions::improved();
            c.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
            c.absorber.contactor = c.contactor;
            c.stages = 0;
            c.absorber.stages = 0;
            c.preheater_stages = pre;
            c.lime_stoichiometric_ratio = ratio;
            let plan = ProcessPlan::solve(
                &model,
                SodaRoute::Solvay,
                SodaSettings {
                    ammonia_recovery_conditions: Some(c),
                    ..Default::default()
                },
            )?;
            let set = evaluator.evaluate(&plan, &scenario.candidates)?;
            // The source-backed R3c lake-shore site, regardless of whether the
            // changed chemistry makes it the overall cheapest location.
            let shore = set
                .candidates
                .iter()
                .find(|p| p.position.x_m == 20250 && p.position.z_m == 19750)
                .ok_or("R3c lake-shore site missing")?;
            let sum = |prefix: &str| {
                shore
                    .costs
                    .iter()
                    .filter(|(k, _)| k.starts_with(prefix))
                    .map(|(_, v)| v)
                    .sum::<f64>()
            };
            println!(
                "{pre},{ratio},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.8},{:.3},{:.6}",
                shore.position.x_m,
                shore.position.z_m,
                shore.total_cost_per_t,
                sum("raw:"),
                sum("fuel:"),
                sum("makeup:"),
                sum("transport:"),
                plan.metrics.ammonia_recovery_fraction.unwrap(),
                plan.metrics.raw_materials_kg_per_t["CaCO3"],
                plan.metrics.fuel_energy_gj_per_t
            );
        }
    }
    Ok(())
}
