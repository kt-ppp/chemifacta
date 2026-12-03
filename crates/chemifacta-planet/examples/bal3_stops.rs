//! BAL3: why factories stop in long runs. Records, for every factory and
//! every day, whether it produced and, if not, why (the `FactoryDay` of the
//! day report: the ports that held less than one daily lot and what their
//! replenishment did: in transit, short of silver, or refused by the source,
//! with the model's message). Also follows the sources of every feed: the
//! water of each river intake, the lake and the deposits, and the funds.
//!
//! Modes:
//! - `six` (default): the W4 long run (`w4_long`, `measure_w1 6`): six
//!   regions, three PILOT (0.1) in each of regions 1-3, 100,000,000 benchmark
//!   silver, three warm-up days, then `days` days.
//! - `home <solvay|leblanc> <factor> [days] [funded]`: a new game with
//!   region 1 only: the bundled starting funds (loans taken only if the build
//!   needs them), the fully surveyed home region and one PILOT factory at the
//!   first city. Nothing is sold. `funded` adds 100,000,000 benchmark silver
//!   after the build, so that only physical causes can stop the factory.
//!
//! - `water [days]`: the water balance of region 1 with the three pilot
//!   trains of `six` (benchmark silver): (a) the intake reach in the planet
//!   run (arriving, discharged and withdrawn water, its storage) and the
//!   water the lake received; (b) the same environment alone, with the same
//!   daily withdrawals and without them: the difference of the water the
//!   lake received. Uses only APIs that predate BAL3, so the same file
//!   measures the pre-BAL3 model.
//!
//! Run: cargo run -p chemifacta-planet --release --example bal3_stops -- [six [days]|home ...|water [days]]
//! Set BAL3_DAILY=<path> to write the daily table (CSV) of reasons.
use std::collections::BTreeMap;
use std::fmt::Write as _;

use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{FactoryDay, FactorySize, IdleReason, Replenishment},
};
use chemifacta_industry::{
    Material, Origin, public::PublicScenario, scenario::fully_surveyed_knowledge,
};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};

const SEED: u64 = 0x4348_454d;

fn surveyed(world: &mut World, region: RegionNumber) {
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
}

fn city_node(world: &World, region: RegionNumber) -> chemifacta_logistics::NodeId {
    let state = world.region(region).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let city = state.region().truth().cities()[0].position;
    topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id
}

fn six() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "W1 benchmark capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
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
        surveyed(&mut world, region);
        let node = city_node(&world, region);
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
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    world
}

fn home(route: SodaRoute, factor: f64, funded: bool) -> World {
    let economy = Economy::new(12).unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    surveyed(&mut world, HOME_REGION);
    let node = city_node(&world, HOME_REGION);
    let quote = world
        .quote_factory(
            HOME_REGION,
            node,
            route,
            SodaSettings::default(),
            FactorySize::Pilot,
            factor,
        )
        .unwrap();
    // Loans only as far as the construction needs them.
    let kinds: Vec<String> = world
        .economy()
        .loan_quotes()
        .iter()
        .map(|q| q.kind.clone())
        .collect();
    for kind in kinds {
        if world.economy().funds() >= quote.construction_silver {
            break;
        }
        let loan = world.economy_mut().borrow(&kind).unwrap();
        eprintln!("borrowed {kind}: {loan:?}");
    }
    eprintln!(
        "home: {route:?} x{factor}: {:.3} kg/day, construction {} silver, funds {}",
        quote.product_kg_per_day,
        quote.construction_silver,
        world.economy().funds()
    );
    world
        .build_factory(
            HOME_REGION,
            node,
            route,
            SodaSettings::default(),
            FactorySize::Pilot,
            factor,
        )
        .unwrap();
    if funded {
        world
            .economy_mut()
            .credit(LedgerCategory::Sale, 100_000_000, "BAL3 benchmark capital")
            .unwrap();
    }
    world
}

/// One label per factory-day: "produced", or the idle reason with the ports
/// that held less than one lot and what their replenishment did.
fn label(day: &FactoryDay) -> String {
    match day.idle {
        None => "produced".into(),
        Some(IdleReason::Disabled) => "disabled".into(),
        Some(IdleReason::Funds) => "funds (running cost and wages)".into(),
        Some(IdleReason::Reassembling) => "crew reassembling".into(),
        Some(IdleReason::WarehouseAmmonia) => "no warehouse ammonia".into(),
        Some(IdleReason::Damaged) => "damaged".into(),
        Some(IdleReason::Feeds) => {
            let mut text = String::from("feeds:");
            for feed in day.feeds.iter().filter(|f| !f.ready) {
                let what = match &feed.replenishment {
                    Replenishment::NotNeeded => "full after delivery".into(),
                    Replenishment::InTransit => "in transit".into(),
                    Replenishment::Procured => "procured today".into(),
                    Replenishment::Funds => "short of silver".into(),
                    Replenishment::Refused { cause, detail } => {
                        format!("refused {cause:?} ({detail})")
                    }
                };
                let _ = write!(text, " {} {what};", feed.port);
            }
            text
        }
    }
}

/// Water (litres) at every river-intake node used by a factory feed, the
/// lake water and every deposit feeding a factory (remaining t).
fn sources(world: &World) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for (&n, state) in world.regions() {
        let industry = state.industry();
        let env = industry.environment();
        for factory in industry.factories().values() {
            for feed in &factory.feeds {
                match feed.source.origin {
                    Origin::Public if feed.material == Material::Water => {
                        let position =
                            industry.logistics().network().nodes()[&feed.source.node].position;
                        let node = env
                            .world_grid()
                            .and_then(|g| g.water_node_at(position))
                            .unwrap();
                        let liters = env.water_nodes()[&node].stock.water_mass().0 as f64 / 1e9;
                        out.insert(format!("r{n} river node {node} (L)"), liters);
                    }
                    Origin::Lake(_) => {
                        let node = env.lake_node().unwrap();
                        let liters = env.water_nodes()[&node].stock.water_mass().0 as f64 / 1e9;
                        out.insert(format!("r{n} lake (L)"), liters);
                    }
                    Origin::Deposit(id) => {
                        let deposit = state
                            .region()
                            .truth()
                            .deposits()
                            .iter()
                            .find(|d| d.id == id)
                            .unwrap();
                        out.insert(
                            format!("r{n} deposit {} {:?} (t)", id.0, deposit.mineral),
                            deposit.remaining().unwrap().0 as f64 / 1e6,
                        );
                    }
                    Origin::Public => {}
                }
            }
        }
    }
    out
}

fn water(days: u32) {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "W1 benchmark capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    surveyed(&mut world, HOME_REGION);
    let node = city_node(&world, HOME_REGION);
    for route in [SodaRoute::Solvay, SodaRoute::Leblanc, SodaRoute::Solvay] {
        world
            .build_factory(
                HOME_REGION,
                node,
                route,
                SodaSettings::default(),
                FactorySize::Pilot,
                0.1,
            )
            .unwrap();
    }
    let env0 = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .environment()
        .clone();
    let industry = world.region(HOME_REGION).unwrap().industry();
    let feed = industry
        .factories()
        .values()
        .flat_map(|f| &f.feeds)
        .find(|f| f.material == Material::Water && f.source.origin == Origin::Public)
        .unwrap();
    let position = industry.logistics().network().nodes()[&feed.source.node].position;
    let intake = env0
        .world_grid()
        .and_then(|g| g.water_node_at(position))
        .unwrap();
    let lake = env0.lake_node().unwrap();
    let litres = |ug: u128| ug as f64 / 1e9;
    let start = env0.water_nodes()[&intake].stock.water_mass().0;
    // (a) The planet run.
    let (mut arriving, mut discharged, mut withdrawn, mut lake_in) = (0u128, 0u128, 0u128, 0u128);
    let mut daily = Vec::new();
    let mut storage = start;
    let mut produced = 0usize;
    for _ in 0..days {
        let report = world.advance_day().unwrap();
        let home = &report.regions[&HOME_REGION];
        produced += home.produced.len();
        let w = home
            .environment
            .water
            .iter()
            .find(|w| w.id == intake)
            .unwrap();
        // Withdrawn before today's update: yesterday's end less today's start.
        let taken = storage - w.before_water.0;
        daily.push(taken);
        withdrawn += taken;
        arriving += w.incoming_water.0;
        discharged += w.discharged.water_mass().0;
        storage = w.after_water.0;
        lake_in += home
            .environment
            .water
            .iter()
            .find(|w| w.id == lake)
            .unwrap()
            .incoming_water
            .0;
    }
    println!("region 1, {days} days, factory-days produced {produced}");
    println!(
        "(a) intake reach {intake}: storage {:.3} L at the start, {:.3} L at the end",
        litres(start),
        litres(storage)
    );
    println!(
        "    withdrawn {:.3} L; arriving {:.3} L; discharged {:.3} L; arriving - discharged {:.3} L",
        litres(withdrawn),
        litres(arriving),
        litres(discharged),
        litres(arriving - discharged)
    );
    println!(
        "    water the lake received from upstream: {:.3} L",
        litres(lake_in)
    );
    // (b) The same environment alone, with and without the same withdrawals.
    let mut with = env0.clone();
    let mut without = env0;
    let (mut lake_with, mut lake_without, mut taken_with) = (0u128, 0u128, 0u128);
    let mut refused = Vec::new();
    for (i, liters_ug) in daily.iter().enumerate() {
        let day = without.day() + 1;
        let liters = u64::try_from(liters_ug / 1_000_000_000).unwrap();
        if liters > 0 {
            match with.extract_water(intake, liters) {
                Ok(parcel) => taken_with += parcel.water_mass().0,
                Err(_) => refused.push(i + 1),
            }
        }
        let forcing = |day| chemifacta_environment::DayForcing {
            day,
            emissions: vec![],
            rain_mm_day: 0.0,
            withdrawals_liters: BTreeMap::new(),
        };
        let a = with.advance_day(forcing(day)).unwrap();
        let b = without.advance_day(forcing(day)).unwrap();
        let at = |r: &chemifacta_environment::DayReport| {
            r.water
                .iter()
                .find(|w| w.id == lake)
                .unwrap()
                .incoming_water
                .0
        };
        lake_with += at(&a);
        lake_without += at(&b);
    }
    println!(
        "(b) environment alone: withdrawn {:.3} L (refused on {} days{}); the lake received {:.3} L with the withdrawals and {:.3} L without: {:+.3} L",
        litres(taken_with),
        refused.len(),
        refused
            .first()
            .map(|d| format!(", first day {d}"))
            .unwrap_or_default(),
        litres(lake_with),
        litres(lake_without),
        litres(lake_with) - litres(lake_without)
    );
    println!(
        "    intake reach storage at the end: {:.3} L with the withdrawals, {:.3} L without",
        litres(with.water_nodes()[&intake].stock.water_mass().0),
        litres(without.water_nodes()[&intake].stock.water_mass().0)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("water") {
        water(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(365));
        return;
    }
    let (mut world, days) = match args.first().map(String::as_str) {
        Some("home") => {
            let route = match args.get(1).map(String::as_str) {
                Some("leblanc") => SodaRoute::Leblanc,
                _ => SodaRoute::Solvay,
            };
            let factor = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(1.0);
            let days = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(365);
            let funded = args.get(4).is_some_and(|a| a == "funded");
            (home(route, factor, funded), days)
        }
        _ => {
            let days = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(365);
            (six(), days)
        }
    };
    // Daily water lot of every river-intake feed (litres) and the daily
    // through-flow of its node on the first day (arriving water).
    let mut intake_nodes = BTreeMap::new();
    for (&n, state) in world.regions() {
        let industry = state.industry();
        for factory in industry.factories().values() {
            for feed in &factory.feeds {
                if feed.source.origin == Origin::Public && feed.material == Material::Water {
                    let position =
                        industry.logistics().network().nodes()[&feed.source.node].position;
                    let node = industry
                        .environment()
                        .world_grid()
                        .and_then(|g| g.water_node_at(position))
                        .unwrap();
                    let liters = feed.daily_stock.water_mass().0 as f64 / 1e9;
                    println!(
                        "r{n} factory {} {:?} port {}: river node {node}, lot {liters:.1} L/day",
                        factory.id, factory.method, feed.port
                    );
                    *intake_nodes.entry((n, node)).or_insert(0.0) += liters;
                }
            }
        }
    }
    println!("{:?}", sources(&world));
    let daily = std::env::var("BAL3_DAILY").ok();
    let mut csv = String::from("day,economy_day,region,factory,status,label\n");
    // The first day without production after the factory had produced
    // (the first days, before the first lots arrive, are not stops), and
    // the number of days after that on which it produced again.
    let mut first_stop: BTreeMap<(RegionNumber, u64), (u32, String)> = BTreeMap::new();
    let mut started = std::collections::BTreeSet::new();
    let mut resumed: BTreeMap<(RegionNumber, u64), u32> = BTreeMap::new();
    let mut windows: BTreeMap<u32, BTreeMap<String, u32>> = BTreeMap::new();
    let mut produced_total = 0u32;
    let mut factory_days = 0u32;
    let mut flow: BTreeMap<(RegionNumber, u32), (f64, f64)> = BTreeMap::new();
    let marks = [1, 30, 60, 90, 120, 180, 240, 300, 365];
    for day in 1..=days {
        let report = world.advance_day().unwrap();
        for (&n, region) in &report.regions {
            for water in &region.environment.water {
                if let Some(lot) = intake_nodes.get(&(n, water.id)) {
                    let incoming = water.incoming_water.0 as f64 / 1e9;
                    let entry = flow.entry((n, water.id)).or_insert((f64::MAX, 0.0));
                    entry.0 = entry.0.min(incoming);
                    entry.1 = *lot;
                }
            }
            for (&id, f) in &region.factories {
                let text = label(f);
                factory_days += 1;
                if f.idle.is_none() {
                    produced_total += 1;
                    started.insert((n, id));
                    if first_stop.contains_key(&(n, id)) {
                        *resumed.entry((n, id)).or_default() += 1;
                    }
                } else if started.contains(&(n, id)) {
                    first_stop
                        .entry((n, id))
                        .or_insert_with(|| (day, text.clone()));
                }
                let window = (day - 1) / 30;
                *windows
                    .entry(window)
                    .or_default()
                    .entry(text.clone())
                    .or_default() += 1;
                if daily.is_some() {
                    let _ = writeln!(
                        csv,
                        "{day},{},{n},{id},{:?},\"{}\"",
                        report.day,
                        f.status,
                        text.replace('"', "'")
                    );
                }
            }
        }
        if marks.contains(&day) || day == days {
            let view = world.economy().player_view();
            println!(
                "day {day} (economy day {}): produced {produced_total}/{factory_days}, funds {}, ledger rows {}",
                report.day,
                world.economy().funds(),
                view.ledger.len()
            );
            for (k, v) in sources(&world) {
                println!("    {k}: {v:.1}");
            }
        }
    }
    println!("\nleast daily arriving water at each intake node vs the summed daily lots:");
    for ((n, node), (least, lot)) in &flow {
        println!("  r{n} node {node}: arriving >= {least:.1} L/day, lots {lot:.1} L/day");
    }
    println!(
        "\nfirst day without production after producing (day, reason; days produced after it):"
    );
    for ((n, id), (day, text)) in &first_stop {
        let again = resumed.get(&(*n, *id)).copied().unwrap_or(0);
        println!("  r{n} factory {id}: day {day}: {text} (produced again on {again} days)");
    }
    println!("\nfactory-days by 30-day window:");
    for (w, counts) in &windows {
        println!("  days {}-{}:", w * 30 + 1, (w + 1) * 30);
        for (text, count) in counts {
            println!("    {count:5} {text}");
        }
    }
    if let Some(path) = daily {
        std::fs::write(path, csv).unwrap();
    }
}
