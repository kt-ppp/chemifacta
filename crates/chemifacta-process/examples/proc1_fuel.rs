//! PROC1: per-apparatus heat duty, efficiency and fuel of the soda presets.
//! `cargo run -p chemifacta-process --release --example proc1_fuel [recovery]`
//! recovery: `after` (R2 best at factor 1, packed 4 m / 4 m; BAL6), `default`.
//! Second argument `proc1` selects the PROC1 rules (fuel_model_revision 0),
//! `proc2` the PROC2 rules (2); without it the default PROC3 rules (3:
//! PROC2's fuel model and the still's carbonate-first liming,
//! docs/core/PROC3.md).
use chemifacta_core::ammonia_recovery::{AbsorberConditions, ContactorDesign, RecoveryConditions};
use chemifacta_process::{
    ProcessModel, Unit,
    chemical_unit::ChemicalUnit,
    soda::{SodaRoute, SodaSettings},
};

fn r2_best() -> RecoveryConditions {
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    RecoveryConditions {
        lime_stage: Default::default(),
        contactor: packed,
        lime_stoichiometric_ratio: 1.1,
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
        preheater_stages: 0,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let recovery = std::env::args().nth(1).unwrap_or_else(|| "after".into());
    let revision = match std::env::args().nth(2).as_deref() {
        Some("proc1") => 0,
        Some("proc2") => 2,
        _ => 3,
    };
    let model = ProcessModel::soda()?;
    for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
        let mut settings = SodaSettings {
            fuel_model_revision: revision,
            ..SodaSettings::default()
        };
        if route == SodaRoute::Solvay {
            settings.ammonia_recovery_conditions = match recovery.as_str() {
                "after" => Some(r2_best()),
                "default" => Some(RecoveryConditions::default()),
                _ => None,
            };
        }
        let (graph, state, k) = settings.solve(&model, route)?;
        let per_t = 1000.0 / k.product_kg_s;
        println!("## {route:?} (recovery {recovery}, fuel model revision {revision})");
        println!("| unit | efficiency | duty GJ/t | fuel LHV GJ/t | fuel C kg/t | rejected GJ/t |");
        println!("|---|---:|---:|---:|---:|---:|");
        let carbon = model.species("C", chemifacta_core::species::Phase::Solid)?;
        let mut total = 0.0;
        for node in &graph.nodes {
            let r = &state.units[&node.id];
            let Some(c) = &r.combustion else { continue };
            let Unit::Chemical(unit) = &node.unit else {
                continue;
            };
            let efficiency = match unit {
                ChemicalUnit::Fired { efficiency, .. } => *efficiency,
                ChemicalUnit::EngineHouse {
                    boiler_efficiency,
                    operation,
                    ..
                } => {
                    let ins = node
                        .inputs
                        .iter()
                        .map(|id| state.streams[id].clone())
                        .collect::<Vec<_>>();
                    let w = unit.indicated_work_w(&model, &ins)? * per_t / 1e9;
                    // The still alone (the steam-heated operation's own heat).
                    let (nin, _) = operation.port_counts();
                    let still =
                        operation.evaluate(&model, &ins[..nin])?.external_heat.0 * per_t / 1e9;
                    println!(
                        "engine house {}: indicated work {w:.4} GJ/t ({:.1} IHP-h/t, {:.1} metric hp-h/t); still heat {still:.4} GJ/t",
                        node.id,
                        w * 1e9 / (745.699_871_582_270_2 * 3600.0),
                        w * 1e9 / chemifacta_process::soda::METRIC_HORSEPOWER_HOUR_J,
                    );
                    *boiler_efficiency
                }
                _ => continue,
            };
            let lhv = c.lower_heating_power.0 * per_t / 1e9;
            let kg = c.reactants.rates.amount(&carbon).0 * model.molar_mass("C")? * per_t;
            total += kg;
            println!(
                "| {} | {efficiency} | {:.4} | {:.4} | {:.2} | {:.4} |",
                node.id,
                lhv * efficiency,
                lhv,
                kg,
                r.rejected_heat.0 * per_t / 1e9
            );
        }
        println!(
            "fuel C total {total:.2} kg/t; fuel {:.4} GJ/t",
            k.fuel_energy_gj_per_t
        );
        for (key, v) in &k.raw_materials_kg_per_t {
            println!("raw {key} {v:.3}");
        }
        for (key, v) in &k.byproducts_kg_per_t {
            println!("by {key} {v:.3}");
        }
        for load in &k.location_loads {
            if [
                "evaporated-water",
                "ammonia-stripper:feed",
                "ammonia-vent",
                "brine-water-intake:feed",
                "cacl2-effluent",
                "calciner-water",
                "leach-water-intake:feed",
                "slaking-water-intake:feed",
            ]
            .contains(&load.port.as_str())
            {
                println!("load {} {:.1} kg/t", load.port, load.mass_kg_per_t_product);
            }
        }
        if let Some(f) = k.ammonia_recovery_fraction {
            println!("recovery {f:.4}");
        }
        println!("product {:.6} kg/s", k.product_kg_s);
        println!();
    }
    Ok(())
}
