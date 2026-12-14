//! Shared W1 test setup: a funded planet, opened regions, surveyed sources.
#![allow(dead_code)]
use chemifacta_economy::{Economy, LedgerCategory, regional::FactorySize};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::NodeId;
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};

pub const SEED: u64 = 0x4348_454d;

/// A planet with benchmark capital (not a playable balance fixture).
pub fn planet(seed: u64) -> World {
    planet_with(Economy::new(12).unwrap(), seed)
}
pub fn planet_with(economy: Economy, seed: u64) -> World {
    planet_with_config(PlanetConfig::bundled().unwrap(), economy, seed)
}
pub fn planet_with_config(config: PlanetConfig, mut economy: Economy, seed: u64) -> World {
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "W1 benchmark capital")
        .unwrap();
    World::new(config, seed, economy).unwrap()
}

/// The bundled planet without the W4.1 per-city order caps: every city keeps
/// the founding market's cap, and the slot settings write their pre-W4.1
/// bytes (fixtures written before W4.1).
pub fn config_before_w4_1() -> PlanetConfig {
    let mut config = PlanetConfig::bundled().unwrap();
    for slot in &mut config.slots {
        if let Some(market) = &mut slot.market {
            market.maximum_active_orders = None;
        }
    }
    config
}

pub fn advance_until(world: &mut World, mut done: impl FnMut(&World) -> bool) {
    for _ in 0..400 {
        if done(world) {
            return;
        }
        world.advance_day().unwrap();
    }
    panic!("condition not reached");
}

/// Send a survey party, wait for its report and place a base.
pub fn open(world: &mut World, region: RegionNumber, kind: BaseKind) {
    world.send_expedition(region).unwrap();
    advance_until(world, |w| {
        w.knowledge().region(region).unwrap().stage == KnowledgeStage::Surveyed
    });
    world.establish(region, kind).unwrap();
}

/// Apply surveys of every deposit and the water body, measured on a fresh
/// copy of the same deterministic region (the live one's water is delegated).
pub fn survey(world: &mut World, region: RegionNumber) {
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

pub fn city_node(world: &World, region: RegionNumber) -> NodeId {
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

/// Three pilot trains at the city: ammonia, sulfate, ammonia (0.1 design).
pub fn build_three(world: &mut World, region: RegionNumber) -> Vec<u64> {
    let node = city_node(world, region);
    [SodaRoute::Solvay, SodaRoute::Leblanc, SodaRoute::Solvay]
        .into_iter()
        .map(|route| {
            world
                .build_factory(
                    region,
                    node,
                    route,
                    SodaSettings::default(),
                    FactorySize::Pilot,
                    0.1,
                )
                .unwrap()
        })
        .collect()
}

/// Region 1 plus the coastal port (2) and the coal-and-iron hills (3), each
/// with three surveyed pilot factories.
pub fn three_regions(seed: u64) -> World {
    let mut world = planet(seed);
    open(&mut world, 3, BaseKind::FactorySite);
    open(&mut world, 2, BaseKind::FactorySite);
    for region in [1, 2, 3] {
        survey(&mut world, region);
        build_three(&mut world, region);
    }
    world
}

/// The W1.2/W4 measurement planet (`examples/measure_w1.rs` with `6`):
/// regions 3 and 2 opened in turn, then 4-6 together (factory sites), three
/// surveyed pilot factories in each of regions 1-3 and none in 4-6.
pub fn six_regions(economy: Economy) -> World {
    six_regions_with(PlanetConfig::bundled().unwrap(), economy)
}
pub fn six_regions_with(config: PlanetConfig, economy: Economy) -> World {
    let mut world = planet_with_config(config, economy, SEED);
    open(&mut world, 3, BaseKind::FactorySite);
    open(&mut world, 2, BaseKind::FactorySite);
    for region in [4, 5, 6] {
        world.send_expedition(region).unwrap();
    }
    advance_until(&mut world, |w| {
        (4..=6).all(|n| w.knowledge().region(n).unwrap().stage == KnowledgeStage::Surveyed)
    });
    for region in [4, 5, 6] {
        world.establish(region, BaseKind::FactorySite).unwrap();
    }
    for region in [1, 2, 3] {
        survey(&mut world, region);
        build_three(&mut world, region);
    }
    world
}

/// Region-by-region archive bytes (M10 world, M14 runtime).
pub fn region_bytes(world: &World, region: RegionNumber) -> (Vec<u8>, Vec<u8>) {
    let s = world.region(region).unwrap();
    (
        s.region().save_json().unwrap(),
        s.industry().save_json().unwrap(),
    )
}

pub mod archive_parts;

/// PH3c: every step of the routes already tried on the bench and in a pilot.
pub fn tried_all() -> chemifacta_core::routes::StepProgress {
    let keys: std::collections::BTreeSet<String> = chemifacta_core::routes::RouteBook::bundled()
        .steps
        .iter()
        .map(|s| s.key.clone())
        .collect();
    chemifacta_core::routes::StepProgress {
        experimented: keys.clone(),
        piloted: keys,
    }
}

/// PH3c 「この製法で進める」: the first route of every good of `work`.
pub fn choose_first_routes(world: &mut World, work: &str) {
    let goods = world.great_work_data().work(work).unwrap().goods.clone();
    for good in goods {
        let book = chemifacta_core::routes::RouteBook::bundled();
        let first = book.routes_of(&good.item).find(|r| r.available);
        if let Some(route) = first {
            world
                .select_great_work_route(work, &good.item, &route.key)
                .unwrap();
        }
    }
}
