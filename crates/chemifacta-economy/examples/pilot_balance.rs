#[path = "../tests/support/pilot.rs"]
mod pilot;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!(
        "case | kg/day | purity | fuel kg/day | brine kg/day | sales/day | fuel/day | raw/day | labor/day | net/day | capital | years"
    );
    for (name, improved) in [("standard", false), ("improved", true)] {
        let c = pilot::measure(improved)?;
        println!(
            "{name} | {:.6} | {:.6} | {:.3} | {:.3} | {} | {} | {} | {} | {} | {} | {}",
            c.product_kg_day,
            c.purity,
            c.fuel_kg_day,
            c.brine_kg_day,
            c.revenue,
            c.fuel_cost,
            c.raw_cost,
            c.labor_cost,
            c.net,
            c.construction,
            c.payback_years
                .map_or_else(|| "none".into(), |y| format!("{y:.6}"))
        );
    }
    Ok(())
}
