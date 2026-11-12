//! R3a (docs/core/R3a.md): cost per t of the ammonia method with and without
//! the still's pre-heater, on R2's M12c map and candidate grid (R2's best
//! still, packing 4 m / 4 m). Arguments: `[trays] [lime ratio]` (4, 1.0).
use chemifacta_core::ammonia_recovery::{ContactorDesign, RecoveryConditions};
use chemifacta_industry::{
    Costs, Evaluator,
    capital::estimated_construction_cost,
    compare_operating_conditions,
    scenario::{fully_surveyed_knowledge, omniscient_demo_scenario},
};
use chemifacta_process::{
    ProcessModel,
    equipment::{Dimensions, Scale},
    soda::{SodaRoute, SodaSettings},
};
use chemifacta_world::Region;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let trays: u32 = args.first().map_or(Ok(4), |a| a.parse())?;
    let ratio: f64 = args.get(1).map_or(Ok(1.0), |a| a.parse())?;
    let region = Region::generate(0x4348_454d)?;
    let scenario = omniscient_demo_scenario(&region, 40)?;
    let knowledge = fully_surveyed_knowledge(&region)?;
    let costs = Costs::bundled()?;
    let model = ProcessModel::soda()?;
    let mut before = RecoveryConditions::improved();
    before.lime_stoichiometric_ratio = ratio;
    before.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    before.absorber.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    before.stages = 0;
    before.absorber.stages = 0;
    let after = RecoveryConditions {
        preheater_stages: trays,
        ..before
    };
    let comparison = compare_operating_conditions(
        &Evaluator {
            network: &scenario.network,
            catalog: &scenario.catalog,
            knowledge: &knowledge,
            terminals: &scenario.terminals,
            costs: &costs,
            product_t_per_day: 0.1,
        },
        &model,
        &scenario.candidates,
        &SodaSettings::default(),
        &before,
        &after,
    )?;
    println!(
        "# R2 best still, lime ratio {ratio}; pre-heater 0 vs {trays} trays; silver per product t"
    );
    println!(
        "trays,site_x,site_z,total_t,raw_t,fuel_t,makeup_t,waste_t,heat_t,freight_t,limestone_kg_t,fuel_gj_t,construction_pilot,construction_industry"
    );
    for (i, (n, stage)) in [(0, &comparison.before), (trays, &comparison.after)]
        .into_iter()
        .enumerate()
    {
        let Some(best) = stage.solvay.best() else {
            continue;
        };
        let sum = |prefix: &str| {
            best.costs
                .iter()
                .filter(|(k, _)| k.starts_with(prefix))
                .map(|(_, v)| v)
                .sum::<f64>()
        };
        let plan = &comparison.plans[2 + i];
        let settings = SodaSettings {
            ammonia_recovery_conditions: Some(if n == 0 { before } else { after }),
            ..SodaSettings::default()
        };
        let nodes = settings.flowsheet(&model, SodaRoute::Solvay)?.nodes.len() as u64;
        let construction = |scale| {
            estimated_construction_cost(
                nodes,
                SodaRoute::Solvay,
                &settings,
                Dimensions::preset(scale),
                &model,
            )
        };
        println!(
            "{n},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.1},{:.3},{:.0},{:.0}",
            best.position.x_m,
            best.position.z_m,
            best.total_cost_per_t,
            sum("raw:"),
            sum("fuel:"),
            sum("makeup:"),
            sum("waste:") + sum("emission:"),
            sum("heat:"),
            sum("transport:"),
            plan.metrics.raw_materials_kg_per_t["CaCO3"],
            plan.metrics.fuel_energy_gj_per_t,
            construction(Scale::Pilot)?,
            construction(Scale::Industry)?,
        );
    }
    Ok(())
}
