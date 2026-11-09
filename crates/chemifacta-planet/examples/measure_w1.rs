//! W1 performance: region 1 (salt-lake basin), 2 (coastal port) and 3 (coal
//! and iron hills), three pilot factories each, 30 planet days.
//! W1.2: with a second argument `6`, regions 4 (volcanic field), 5 (alluvial
//! plain) and 6 (arid plateau) also get a factory site (no factories), so all
//! six regions are simulated every day.
//! W4: `6f` builds the same three pilot factories in regions 4-6 as well
//! (where their sources allow; the run prints how many were built: none, as
//! regions 4-6 have no known limestone). `6x` builds six pilot factories in
//! each of regions 1-3 (18 factories, the load of three in each of six).
//! Run: cargo run -p chemifacta-planet --release --example measure_w1 [runs] [3|6|6f|6x]
//! Set MEASURE_W1_SAVE=<path> to write the final planet save (last run).
use std::time::Instant;

use chemifacta_economy::{Economy, LedgerCategory, regional::FactorySize};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};

fn setup(regions: u32, factory_regions: u32, per_region: usize) -> World {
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
    if regions == 6 {
        // W1.2 regions: survey parties leave together, bases without factories.
        for region in [4, 5, 6] {
            world.send_expedition(region).unwrap();
        }
        while (4..=6)
            .any(|n| world.knowledge().region(n).unwrap().stage != KnowledgeStage::Surveyed)
        {
            world.advance_day().unwrap();
        }
        for region in [4, 5, 6] {
            world.establish(region, BaseKind::FactorySite).unwrap();
        }
    }
    for region in 1..=factory_regions {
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
        let routes = [SodaRoute::Solvay, SodaRoute::Leblanc, SodaRoute::Solvay];
        for route in routes.into_iter().cycle().take(per_region) {
            let built = world.build_factory(
                region,
                node,
                route,
                SodaSettings::default(),
                FactorySize::Pilot,
                0.1,
            );
            match built {
                Ok(_) => {}
                Err(e) if region > 3 => eprintln!("region {region}: {route:?} not built: {e}"),
                Err(e) => panic!("region {region}: {e}"),
            }
        }
    }
    world
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn ms(t: Instant, n: u32) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0 / f64::from(n)
}

fn main() {
    let runs: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(3);
    let mode = std::env::args().nth(2).unwrap_or_else(|| "3".into());
    let (regions, factory_regions, per_region): (u32, u32, usize) = match mode.as_str() {
        "3" => (3, 3, 3),
        "6" => (6, 3, 3),
        "6f" => (6, 6, 3),
        "6x" => (6, 3, 6),
        _ => panic!("regions: 3, 6, 6f or 6x"),
    };
    // W4: MEASURE_W1_SEQUENTIAL=1 computes every region on one thread.
    let sequential = std::env::var("MEASURE_W1_SEQUENTIAL").is_ok_and(|v| v == "1");
    let mut totals = Vec::new();
    let mut last = None;
    for run in 0..runs {
        let mut world = setup(regions, factory_regions, per_region);
        world.set_parallel(!sequential);
        for _ in 0..3 {
            world.advance_day().unwrap(); // warm-up (first production, caches)
        }
        let entries = world.economy().player_view().ledger.len();
        let start = Instant::now();
        let mut produced = 0;
        for _ in 0..30 {
            let report = world.advance_day().unwrap();
            produced += report
                .regions
                .values()
                .map(|r| r.produced.len())
                .sum::<usize>();
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0 / 30.0;
        totals.push(ms);
        let posted = world.economy().player_view().ledger.len() - entries;
        eprintln!(
            "run {run}: {ms:.3} ms/day, factory-days produced {produced}/{}, ledger entries {:.1}/day",
            30 * world
                .regions()
                .values()
                .map(|s| s.industry().factories().len())
                .sum::<usize>(),
            posted as f64 / 30.0
        );
        last = Some((world, posted as f64 / 30.0));
    }
    let (world, posts_per_day) = last.unwrap();
    println!(
        "planet day ({regions} regions, factories in regions 1-{factory_regions}), median of {runs}: {:.3} ms/day",
        median(totals.clone())
    );
    println!("  all runs: {totals:.3?}");
    // Attribution on the final state (separate timings, not additive).
    let t = Instant::now();
    for _ in 0..10 {
        assert!(world.conservation_audit().unwrap().balanced);
    }
    println!(
        "  planet audit ({regions} regions + transit): {:.3} ms",
        ms(t, 10)
    );
    let t = Instant::now();
    for _ in 0..10 {
        std::hint::black_box(world.clone());
    }
    println!("  World clone (day transaction): {:.3} ms", ms(t, 10));
    let mut economy = world.economy().clone();
    let t = Instant::now();
    for _ in 0..20 {
        economy
            .expense(LedgerCategory::Transport, 1, "probe")
            .unwrap();
    }
    let post = ms(t, 20);
    println!(
        "  economy: {} bytes, one ledger post {post:.3} ms x {posts_per_day:.1} posts/day = {:.1} ms/day",
        serde_json::to_vec(world.economy()).unwrap().len(),
        post * posts_per_day
    );
    for n in 1..=regions {
        let env = world.region(n).unwrap().industry().environment().clone();
        let t = Instant::now();
        for _ in 0..5 {
            let mut e = env.clone();
            e.advance_day(chemifacta_environment::DayForcing {
                day: env.day() + 1,
                emissions: vec![],
                rain_mm_day: 1.0,
                withdrawals_liters: Default::default(),
            })
            .unwrap();
        }
        println!("  region {n} environment day alone: {:.3} ms", ms(t, 5));
    }
    let bytes = world.save_json().unwrap();
    println!("planet save: {} bytes", bytes.len());
    // Optional: write the final planet save to compare implementations byte for byte.
    if let Ok(path) = std::env::var("MEASURE_W1_SAVE") {
        std::fs::write(path, &bytes).unwrap();
    }
    for n in 1..=regions {
        let s = world.region(n).unwrap();
        println!(
            "  region {n}: world {} bytes, runtime {} bytes",
            s.region().save_json().unwrap().len(),
            s.industry().save_json().unwrap().len()
        );
    }
    println!(
        "  economy {} bytes",
        serde_json::to_vec(world.economy()).unwrap().len()
    );
    // Same state with the factory count of one region only, for comparison.
    let mut single = setup_single();
    for _ in 0..3 {
        single.advance_day().unwrap();
    }
    let t = Instant::now();
    for _ in 0..30 {
        single.advance_day().unwrap();
    }
    println!(
        "reference: region 1 only (3 factories, same schedule): {:.3} ms/day",
        ms(t, 30)
    );
}

/// Region 1 only, factories built on the same day as in `setup`.
fn setup_single() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "W1 benchmark capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    // Same 64 quiet days as the expeditions in `setup`.
    for _ in 0..64 {
        world.advance_day().unwrap();
    }
    let fresh = world.config().generate_region(world.seed(), 1).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(1, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    let state = world.region(1).unwrap();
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
                1,
                node,
                route,
                SodaSettings::default(),
                FactorySize::Pilot,
                0.1,
            )
            .unwrap();
    }
    world
}
