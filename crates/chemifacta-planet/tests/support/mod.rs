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
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "W1 benchmark capital")
        .unwrap();
    World::new(PlanetConfig::bundled().unwrap(), seed, economy).unwrap()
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

/// Region-by-region archive bytes (M10 world, M14 runtime).
pub fn region_bytes(world: &World, region: RegionNumber) -> (Vec<u8>, Vec<u8>) {
    let s = world.region(region).unwrap();
    (
        s.region().save_json().unwrap(),
        s.industry().save_json().unwrap(),
    )
}
