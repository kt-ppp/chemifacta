//! W4 long run: the six-region measurement planet (`measure_w1 6`) for 365
//! days after the 3 warm-up days, recording the planet and economy archive
//! sizes and the mean day time of each window (docs/planet/W4.md).
//! Run: cargo run -p chemifacta-planet --release --example w4_long [days]
//! Set MEASURE_W1_SEQUENTIAL=1 for one thread.
use std::time::Instant;

use chemifacta_economy::{Economy, LedgerCategory, regional::FactorySize};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};

fn setup() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "W1 benchmark capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    for region in [3, 2] {
        world.send_expedition(region).unwrap();
        while world.knowledge().region(region).unwrap().stage != KnowledgeStage::Surveyed {
            world.advance_day().unwrap();
        }
        world.establish(region, BaseKind::FactorySite).unwrap();
    }
    for region in [4, 5, 6] {
        world.send_expedition(region).unwrap();
    }
    while (4..=6).any(|n| world.knowledge().region(n).unwrap().stage != KnowledgeStage::Surveyed) {
        world.advance_day().unwrap();
    }
    for region in [4, 5, 6] {
        world.establish(region, BaseKind::FactorySite).unwrap();
    }
    for region in [1, 2, 3] {
        let fresh = world
            .config()
            .generate_region(world.seed(), region)
            .unwrap();
        let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
        world
            .with_region(region, |r, industry, _| {
                for report in knowledge.reports() {
                    industry.apply_survey(r, report.clone())?;
                }
                Ok(())
            })
            .unwrap();
        let state = world.region(region).unwrap();
        let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
        let city = state.region().truth().cities()[0].position;
        let node = topology
            .network
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;
        for route in [SodaRoute::Solvay, SodaRoute::Leblanc, SodaRoute::Solvay] {
            world
                .build_factory(
                    region,
                    node,
                    route,
                    SodaSettings::default(),
                    FactorySize::Pilot,
                    0.1,
                )
                .unwrap();
        }
    }
    world
}

fn main() {
    let days: u32 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(365);
    let sequential = std::env::var("MEASURE_W1_SEQUENTIAL").is_ok_and(|v| v == "1");
    let mut world = setup();
    world.set_parallel(!sequential);
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    let marks = [30, 90, 180, 365, days];
    let mut window = Instant::now();
    let mut since = 0;
    let mut produced = 0usize;
    for day in 1..=days {
        let report = world.advance_day().unwrap();
        produced += report.regions.values().map(|r| r.produced.len()).sum::<usize>();
        if marks.contains(&day) && day > since {
            let ms = window.elapsed().as_secs_f64() * 1000.0 / f64::from(day - since);
            let economy = serde_json::to_vec(world.economy()).unwrap().len();
            let t = Instant::now();
            let planet = world.save_json().unwrap();
            let save_ms = t.elapsed().as_secs_f64() * 1000.0;
            let t = Instant::now();
            let loaded = World::load_json(&planet).unwrap();
            let load_ms = t.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(loaded.save_json().unwrap(), planet);
            let view = world.economy().player_view();
            let summaries = view.ledger.iter().filter(|e| e.summary.is_some()).count();
            println!(
                "day {day} (economy day {}): {ms:.3} ms/day over days {}-{day}; planet {} bytes, economy {economy} bytes; ledger {} rows ({summaries} summary rows); save {save_ms:.0} ms, load {load_ms:.0} ms; factory-days {produced}",
                world.today(),
                since + 1,
                planet.len(),
                view.ledger.len(),
            );
            since = day;
            window = Instant::now();
        }
    }
}
