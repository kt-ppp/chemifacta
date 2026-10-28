use chemifacta_environment::*;
use chemifacta_world::Region;
use std::{collections::BTreeMap, time::Instant};

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let region = Region::generate(0x4348454d)?;
    let start = Instant::now();
    let mut environment = Environment::from_region(region.truth())?;
    let adapter_ms = start.elapsed().as_secs_f64() * 1000.0;
    let intake = environment.intakes()[0].water_node;
    let upstream = environment
        .water_nodes()
        .values()
        .find(|n| n.downstream == Some(intake))
        .ok_or("missing upstream intake cell")?
        .id;
    let point = environment.water_nodes()[&upstream].position;
    let start = Instant::now();
    for day in 1..=30 {
        let emissions = if day <= 10 {
            vec![Emission {
                day,
                facility_id: 1,
                port: "CaCl2-effluent".into(),
                position: point,
                release: Release::Water(upstream),
                stock: Stock::new([(
                    Chemical::new("CaCl2", Phase::Aqueous)?,
                    Micrograms(1_000_000_000),
                )])?,
            }]
        } else {
            vec![]
        };
        environment.advance_day(DayForcing {
            day,
            emissions,
            rain_mm_day: f64::from(region.truth().climate().annual_precipitation_mm) / 365.0,
            withdrawals_liters: BTreeMap::new(),
        })?;
        if [1, 10, 20, 30].contains(&day) {
            let w = environment.water_indicators(intake)?;
            println!(
                "day={day}, intake={intake}, chloride_mg_l={:?}, calcium_mg_l={:?}, ph={:?}",
                w.chloride.value, w.calcium.value, w.ph.value
            );
        }
    }
    let daily_ms = start.elapsed().as_secs_f64() * 1000.0 / 30.0;
    let bytes = environment.save_json()?;
    println!(
        "nodes={}, adapter_ms={adapter_ms:.3}, daily_ms={daily_ms:.3}, save_bytes={}, balanced={}",
        environment.water_nodes().len(),
        bytes.len(),
        environment.conservation_audit()?.balanced
    );
    Ok(())
}
