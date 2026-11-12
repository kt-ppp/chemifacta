//! R3c (docs/core/R3c.md 7 章): the ammonia method's cost per t at the best
//! site of R2's M12c map, for R2's best still with a pre-heater, costed
//! three ways: the model's plan (what the works would really do), the plan
//! at recorded estimates (`solve_at_estimates`), and the still without a
//! pre-heater. Arguments: `[trays] [lime ratio] [recovery] [limestone kg/t]`
//! (the records; default: the mother-liquor pilot's readings of R2's best
//! still at lime 1.0 and 4 trays, `r3c_pilot_works`).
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
    let args: Vec<String> = std::env::args().skip(1).collect();
    let trays: u32 = args.first().map_or(Ok(4), |a| a.parse())?;
    let ratio: f64 = args.get(1).map_or(Ok(1.0), |a| a.parse())?;
    let recovery: f64 = args.get(2).map_or(Ok(0.9254), |a| a.parse())?;
    let limestone: f64 = args.get(3).map_or(Ok(1006.4), |a| a.parse())?;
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
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    let mut still = RecoveryConditions::improved();
    still.lime_stoichiometric_ratio = ratio;
    still.contactor = packed;
    still.absorber.contactor = packed;
    still.stages = 0;
    still.absorber.stages = 0;
    let settings = |trays: u32| SodaSettings {
        ammonia_recovery_conditions: Some(RecoveryConditions {
            preheater_stages: trays,
            ..still
        }),
        ..SodaSettings::default()
    };
    let (recorded, r, l) =
        ProcessPlan::solve_at_estimates(&model, settings(trays), recovery, limestone)?;
    let plans = [
        (
            "without a pre-heater (model)",
            ProcessPlan::solve(&model, SodaRoute::Solvay, settings(0))?,
        ),
        (
            "pre-heater, model",
            ProcessPlan::solve(&model, SodaRoute::Solvay, settings(trays))?,
        ),
        ("pre-heater, records", recorded),
    ];
    println!(
        "# R2 best still, lime ratio {ratio}, {trays} trays; records: recovery {recovery}, limestone {limestone} kg/t ({r:?}, {l:?}); silver per product t at the best site"
    );
    println!(
        "plan,site_x,site_z,total_t,raw_t,fuel_t,makeup_t,freight_t,recovery,limestone_kg_t,fuel_gj_t"
    );
    for (name, plan) in &plans {
        let mut set = evaluator.evaluate(plan, &scenario.candidates)?;
        set.candidates
            .sort_by(|a, b| a.total_cost_per_t.total_cmp(&b.total_cost_per_t));
        let Some(best) = set.candidates.first() else {
            continue;
        };
        let sum = |prefix: &str| {
            best.costs
                .iter()
                .filter(|(k, _)| k.starts_with(prefix))
                .map(|(_, v)| v)
                .sum::<f64>()
        };
        println!(
            "{name},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.4},{:.1},{:.3}",
            best.position.x_m,
            best.position.z_m,
            best.total_cost_per_t,
            sum("raw:"),
            sum("fuel:"),
            sum("makeup:"),
            sum("transport:"),
            plan.metrics.ammonia_recovery_fraction.unwrap_or(f64::NAN),
            plan.metrics.raw_materials_kg_per_t["CaCO3"],
            plan.metrics.fuel_energy_gj_per_t,
        );
    }
    Ok(())
}
