//! MINE1: a mine on Tal plateau (6) fills Tal's warehouse with soda nitre; a
//! lot sent to Gram hills (3) enters Gram's warehouse, and Gram's
//! lead-chamber works takes its nitre there before the city merchant. Mines
//! run the same whether their region is displayed or not.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        FactoryDesign, FactorySize, FeedSupply, LeadChamberPilotConditions, ShipmentSource,
    },
};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_lab::sulfuric_acid::SulfurSource;
use chemifacta_logistics::NodeId;
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral};

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "MINE1 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    for n in [3, 6] {
        world.send_expedition(n).unwrap();
    }
    while [3, 6]
        .iter()
        .any(|&n| world.knowledge().region(n).unwrap().report.is_none())
    {
        world.advance_day().unwrap();
    }
    for n in [3, 6] {
        world.establish(n, BaseKind::FactorySite).unwrap();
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
fn city(world: &World, n: RegionNumber) -> NodeId {
    let state = world.region(n).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let city = state.region().truth().cities()[0].position;
    topology
        .network
        .nodes()
        .values()
        .find(|node| node.position == city)
        .unwrap()
        .id
}
fn deposit(world: &World, n: RegionNumber, mineral: Mineral) -> DepositId {
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}
fn depot_kg(world: &World, n: RegionNumber, cargo: &str) -> f64 {
    world
        .region(n)
        .unwrap()
        .industry()
        .depot()
        .get(cargo)
        .map_or(0.0, |s| {
            s.entries().values().map(|m| m.0 as f64 / 1e9).sum()
        })
}

#[test]
fn tal_nitre_reaches_grams_works_through_the_warehouses() {
    let mut world = planet();
    let nitre = Material::Nitre.cargo();
    let mine = world
        .build_mine(6, deposit(&world, 6, Mineral::Nitratine), 2_000_000)
        .unwrap();
    // Mines outside region 1 need a factory site, like factories.
    assert!(matches!(
        world.quote_mine(2, DepositId(1), 1_000_000),
        Err(PlanetError::Stage { .. })
    ));
    let works = world
        .build_factory_design(
            3,
            city(&world, 3),
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                source: SulfurSource::Pyrite,
                ..LeadChamberPilotConditions::default()
            }),
            FactorySize::Pilot,
            0.1,
            None,
        )
        .unwrap();
    let supply = |world: &World| {
        world
            .region(3)
            .unwrap()
            .industry()
            .factory_feed_supplies(works)
            .unwrap()
            .into_iter()
            .find(|(_, m, _)| *m == Material::Nitre)
            .unwrap()
            .2
    };
    assert_eq!(supply(&world), FeedSupply::Merchant);
    for _ in 0..4 {
        world.advance_day().unwrap();
    }
    let mined = world.region(6).unwrap().industry().mines()[&mine].mined_grams;
    assert_eq!(mined, 8_000_000);
    let held = depot_kg(&world, 6, nitre);
    assert!(held > 0.0, "no nitre in Tal's warehouse");
    // Send it all to Gram by road.
    world
        .send(
            6,
            3,
            RouteKind::Road,
            ShipmentSource::Depot {
                cargo: nitre.into(),
            },
            held,
        )
        .unwrap();
    assert_eq!(depot_kg(&world, 6, nitre), 0.0);
    let mut arrived = false;
    for _ in 0..60 {
        let report = world.advance_day().unwrap();
        if report.arrivals.iter().any(|a| a.cargo == nitre) {
            arrived = true;
            break;
        }
    }
    assert!(arrived);
    assert!(depot_kg(&world, 3, nitre) > 0.0);
    assert_eq!(supply(&world), FeedSupply::Depot);
    let before = depot_kg(&world, 3, nitre);
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    assert!(
        depot_kg(&world, 3, nitre) < before,
        "the works did not take the warehouse's nitre"
    );
    assert!(world.conservation_audit().unwrap().balanced);
}

#[test]
fn a_mine_runs_the_same_when_its_region_is_not_displayed() {
    let mut world = planet();
    world
        .build_mine(3, deposit(&world, 3, Mineral::Limestone), 3_000_000)
        .unwrap();
    let mut shown = world.clone();
    world.set_displayed(Some(6)).unwrap();
    shown.set_displayed(Some(3)).unwrap();
    for _ in 0..3 {
        world.advance_day().unwrap();
        shown.advance_day().unwrap();
    }
    world.set_displayed(None).unwrap();
    shown.set_displayed(None).unwrap();
    assert_eq!(world.save_json().unwrap(), shown.save_json().unwrap());
    let state = world.region(3).unwrap();
    assert_eq!(
        state
            .industry()
            .mines()
            .values()
            .next()
            .unwrap()
            .mined_grams,
        9_000_000
    );
    // Planet save and load keep the mine.
    let bytes = world.save_json().unwrap();
    let loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
}
