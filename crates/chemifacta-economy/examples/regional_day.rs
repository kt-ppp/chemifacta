//! Explicit fully-surveyed benchmark fixture, never a player initialization.
use chemifacta_economy::{Economy, regional::RegionalIndustry};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut region = Region::generate(0x4348454d)?;
    for report in fully_surveyed_knowledge(&region)?.reports() {
        region.apply_survey(report.clone())?;
    }
    let mut engine = RegionalIndustry::new(&mut region)?;
    let topology = PublicScenario::build(&region, region.knowledge())?;
    let city = region.truth().cities()[0].position;
    let node = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .ok_or("city route")?
        .id;
    let mut economy = Economy::new(12)?;
    economy.borrow("medium")?;
    engine.build(
        &mut region,
        node,
        SodaRoute::Solvay,
        SodaSettings::default(),
        &mut economy,
    )?;
    for _ in 0..3 {
        engine.advance_day(&mut region, &mut economy)?;
    }
    let days = 10;
    let started = std::time::Instant::now();
    for _ in 0..days {
        engine.advance_day(&mut region, &mut economy)?;
    }
    let elapsed = started.elapsed();
    println!(
        "platform={} {}, factories={}, terrain={}x{}, measured_days={}, mean_ms={:.3}, conservation={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        engine.factories().len(),
        region.truth().terrain().side(),
        region.truth().terrain().side(),
        days,
        elapsed.as_secs_f64() * 1000.0 / f64::from(days),
        engine.conservation_audit(&region)?.balanced
    );
    println!(
        "Daily stage includes full source extraction, freight, emissions, economy, physical and subsystem conservation validation. Generation/build/warmup/serialization are excluded."
    );
    println!("save_bytes={}", engine.save_json()?.len());
    Ok(())
}
