//! T1b.1: factory sites 1 m above the day's water, in every region of the
//! planet and through `World` (docs/logistics/T1b.md 11).
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{FactorySize, RegionalError},
};
use chemifacta_industry::{SiteRules, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};

#[test]
fn every_region_keeps_its_candidates_a_metre_above_the_water() {
    let config = PlanetConfig::bundled().unwrap();
    let rules = SiteRules::bundled().unwrap();
    for n in 1..=6 {
        let mut region = config.generate_region(8141, n).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let terrain = region.truth().terrain();
        let water = terrain
            .lake_geometry(region.lake_water_projection())
            .unwrap()
            .surface_elevation_mm
            .max(terrain.sea_level_mm().unwrap_or(0));
        let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
        for c in &topology.candidates {
            let cell = terrain
                .cell_at(topology.network.nodes()[c].position)
                .unwrap();
            assert!(
                terrain.elevation_mm(cell).unwrap() >= rules.floor_mm(water),
                "region {n}"
            );
        }
        // Every lake shore has its site among the candidates.
        for site in topology.shore_sites.values() {
            assert!(topology.candidates.contains(site), "region {n}");
        }
    }
}

#[test]
fn the_world_refuses_a_factory_at_the_water_edge() {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "T1b.1 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 8141, economy).unwrap();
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
    let shore = *topology.shores.values().next().unwrap();
    let site = *topology.shore_sites.values().next().unwrap();
    let settings = SodaSettings {
        ammonia_recovery: 0.995,
        ..SodaSettings::default()
    };
    let before = world.save_json().unwrap();
    for refused in [
        world
            .quote_factory(
                1,
                shore,
                SodaRoute::Solvay,
                settings.clone(),
                FactorySize::Pilot,
                1.0,
            )
            .map(|_| ()),
        world
            .build_factory(
                1,
                shore,
                SodaRoute::Solvay,
                settings.clone(),
                FactorySize::Pilot,
                1.0,
            )
            .map(|_| ()),
    ] {
        assert!(matches!(
            refused,
            Err(PlanetError::Regional(RegionalError::SiteTooLow))
        ));
    }
    assert_eq!(world.save_json().unwrap(), before);
    let id = world
        .build_factory(
            1,
            site,
            SodaRoute::Solvay,
            settings,
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    assert_eq!(
        world.region(1).unwrap().industry().factories()[&id].site,
        site
    );
}
