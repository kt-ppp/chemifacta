//! OPS1: only fresh water is a factory water intake (coordinator decision B,
//! USGS: fresh water < 1,000 ppm). Region 1's salt lake, region 2's sea and
//! region 3's brackish lake are never choices; the rivers are.
use chemifacta_economy::{
    Economy,
    regional::{FactorySize, OperationSettings, WaterSourceKind},
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::NodeId;
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};

fn planet() -> World {
    let mut world = World::new(
        PlanetConfig::bundled().unwrap(),
        0x4348_454d,
        Economy::new(12).unwrap(),
    )
    .unwrap();
    for n in [2, 3] {
        world.send_expedition(n).unwrap();
    }
    while [2, 3]
        .iter()
        .any(|&n| world.knowledge().region(n).unwrap().report.is_none())
    {
        world.advance_day().unwrap();
    }
    for n in [2, 3] {
        world.establish(n, BaseKind::FactorySite).unwrap();
    }
    for n in [1, 2, 3] {
        let fresh = world.config().generate_region(world.seed(), n).unwrap();
        let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
        world
            .with_region(n, |r, industry, _| {
                for report in knowledge.reports() {
                    industry.apply_survey(r, report.clone())?;
                }
                Ok(())
            })
            .unwrap();
    }
    world
}

fn sites(world: &World, n: RegionNumber) -> Vec<NodeId> {
    let state = world.region(n).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let city = state.region().truth().cities()[0].position;
    let city = topology
        .network
        .nodes()
        .values()
        .find(|node| node.position == city)
        .unwrap()
        .id;
    // T1b.1: the lake shore's factory site, 1 m above the water.
    vec![city, *topology.shore_sites.values().next().unwrap()]
}

#[test]
fn only_fresh_water_bodies_are_intakes() {
    let world = planet();
    let fresh = OperationSettings::bundled()
        .unwrap()
        .fresh_water_max_dissolved_mg_per_kg;
    for n in [1, 2, 3] {
        let industry = world.region(n).unwrap().industry();
        let lake = industry.environment().lake_node().unwrap();
        let stock = &industry.environment().water_nodes()[&lake].stock;
        let dissolved: u128 = stock
            .entries()
            .iter()
            .filter(|(c, _)| c.phase() == chemifacta_environment::Phase::Aqueous)
            .map(|(_, m)| m.0)
            .sum();
        let mg_per_kg = dissolved * 1_000_000 / stock.water_mass().0;
        // Salt lake, sea, brackish lake (2-11 g/L in W3.1): none is fresh.
        assert!(
            mg_per_kg > u128::from(fresh),
            "region {n}: {mg_per_kg} mg/kg"
        );
        if n == 3 {
            assert!(
                (2_000..=11_000).contains(&mg_per_kg),
                "region 3: {mg_per_kg}"
            );
        }
        for site in sites(&world, n) {
            let quote = world
                .quote_factory(
                    n,
                    site,
                    SodaRoute::Solvay,
                    SodaSettings::default(),
                    FactorySize::Pilot,
                    0.25,
                )
                .unwrap();
            assert!(!quote.intakes.is_empty(), "region {n} site {site:?}");
            for o in &quote.intakes {
                assert_eq!(o.kind, WaterSourceKind::River, "region {n}");
                assert_ne!(o.water_node, lake);
                assert!(o.dissolved_mg_per_kg <= fresh);
            }
        }
    }
}
