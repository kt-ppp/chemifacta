use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = ProcessModel::soda()?;
    println!(
        "| Case | NaCl kg/t | CaCO3 | H2SO4 | reducing C | fuel C | NH3 makeup | water | fuel GJ/t | cost/t | HCl vent | HCl recovered | CaS | CaCl2 | CO2 | iterations |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (name, route, settings) in [
        ("Leblanc", SodaRoute::Leblanc, SodaSettings::default()),
        (
            "Leblanc HCl capture",
            SodaRoute::Leblanc,
            SodaSettings {
                hcl_capture_fraction: 1.0,
                ..Default::default()
            },
        ),
        ("Solvay", SodaRoute::Solvay, SodaSettings::default()),
    ] {
        let (_, state, k) = settings.solve(&model, route)?;
        let r = &k.raw_materials_kg_per_t;
        let b = &k.byproducts_kg_per_t;
        println!(
            "| {name} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.6} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {} |",
            r["NaCl"],
            r["CaCO3"],
            r["H2SO4"],
            r["reducing-carbon"],
            r["fuel-carbon"],
            r["NH3-makeup"],
            r["water"],
            k.fuel_energy_gj_per_t,
            k.provisional_cost_per_t,
            b["HCl-emitted"],
            b["HCl-recovered"],
            b["CaS"],
            b["CaCl2-equivalent"],
            b["CO2-total"],
            state.iterations
        );
        for p in &k.location_loads {
            if p.port == "cas-residue"
                || p.port == "cacl2-effluent"
                || p.port == "hydrochloric-acid"
            {
                eprintln!(
                    "{name}: {} wet load {:.6} kg/t",
                    p.port, p.mass_kg_per_t_product
                );
            }
        }
    }
    println!("\n| NH3 recovery | NH3 makeup kg/t | provisional cost/t | fuel GJ/t |");
    println!("|---:|---:|---:|---:|");
    for recovery in [0.8, 0.95, 0.98, 0.995, 1.0] {
        let (_, _, k) = SodaSettings {
            ammonia_recovery: recovery,
            ..Default::default()
        }
        .solve(&model, SodaRoute::Solvay)?;
        println!(
            "| {recovery} | {:.6} | {:.6} | {:.6} |",
            k.raw_materials_kg_per_t["NH3-makeup"],
            k.provisional_cost_per_t,
            k.fuel_energy_gj_per_t
        );
    }
    println!("\n| Carbonation K | product kg/s | NaCl kg/t | fuel GJ/t |");
    println!("|---:|---:|---:|---:|");
    for temperature in [288.15, 298.15, 308.15] {
        let (_, _, k) = SodaSettings {
            carbonation_temperature_k: temperature,
            ..Default::default()
        }
        .solve(&model, SodaRoute::Solvay)?;
        println!(
            "| {temperature} | {:.9} | {:.6} | {:.6} |",
            k.product_kg_s, k.raw_materials_kg_per_t["NaCl"], k.fuel_energy_gj_per_t
        );
    }
    Ok(())
}
