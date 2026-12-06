//! MET2a-2: the wet copper works of region 6 fed over the planet's own trade:
//! the sulfuric acid of a lead chamber in region 1 and the pig iron of region
//! 3's blast furnace are sent by road to region 6 (`World::send`), the
//! atacamite is mined there. The planet's, the regional and the works'
//! accounts balance on every day, the shipments included.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        FactoryDesign, FactorySize, LeadChamberPilotConditions, ShipmentSource,
        mine::MineOutput,
        works::{CEMENT_COPPER, FurnaceFuel, FurnaceInput, PIG_IRON, WorksKind},
    },
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::NodeId;
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral, Position};

const SEED: u64 = 0x4348_454d;
const IRON: u32 = 3;
const ARID: u32 = 6;

fn survey_all(world: &mut World, n: RegionNumber) {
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

fn setup() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 800_000_000, "MET2a-2 trade test")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    survey_all(&mut world, HOME_REGION);
    for n in [IRON, ARID] {
        world.send_expedition(n).unwrap();
        while world.knowledge().region(n).unwrap().report.is_none() {
            world.advance_day().unwrap();
        }
        world.establish(n, BaseKind::FactorySite).unwrap();
        survey_all(&mut world, n);
    }
    world
}

fn city(world: &World, n: RegionNumber) -> Position {
    world.region(n).unwrap().region().truth().cities()[0].position
}

/// The city's node of the region's public network (for the factories).
fn city_node(world: &World, n: RegionNumber) -> NodeId {
    let region = world.region(n).unwrap().region();
    let pos = city(world, n);
    PublicScenario::build(region, region.knowledge())
        .unwrap()
        .network
        .nodes()
        .values()
        .find(|nd| nd.position == pos)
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

fn check_planet(world: &World) {
    assert!(
        world.conservation_audit().unwrap().balanced,
        "planet conservation audit failed"
    );
    for (&n, s) in world.regions() {
        let m = s.industry().conservation_audit(s.region()).unwrap();
        assert!(m.balanced, "region {n} regional audit failed: {m:?}");
        let w = s.industry().works_audit().unwrap();
        assert!(w.balanced, "region {n} works audit failed: {w:?}");
    }
}

fn move_yards(world: &mut World, n: RegionNumber, mines: &[u64]) {
    world
        .with_region(n, |_, industry, _| {
            for id in mines {
                if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                    industry.move_mine_yard_to_depot(*id)?;
                }
            }
            Ok(())
        })
        .unwrap();
}

#[test]
fn wet_copper_gets_its_acid_and_iron_over_the_trade_and_every_account_balances() {
    let mut world = setup();

    // Region 1: a lead chamber makes the sulfuric acid.
    let acid = world
        .build_factory_design(
            HOME_REGION,
            city_node(&world, HOME_REGION),
            FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();

    // Region 3: ore, limestone and coal mined, coke ovens, the blast furnace.
    let iron_mines: Vec<u64> = [Mineral::Hematite, Mineral::Limestone, Mineral::Coal]
        .into_iter()
        .map(|m| {
            world
                .build_mine(IRON, deposit(&world, IRON, m), 12_000_000)
                .unwrap()
        })
        .collect();
    world
        .with_region(IRON, |_, industry, _| {
            for id in &iron_mines[1..] {
                industry.set_mine_output(*id, MineOutput::Lots)?;
            }
            Ok(())
        })
        .unwrap();
    world
        .build_works(
            IRON,
            WorksKind::CokeOvens,
            city(&world, IRON),
            10_000_000,
            None,
            None,
        )
        .unwrap();
    world
        .build_works(
            IRON,
            WorksKind::BlastFurnace,
            city(&world, IRON),
            1_000_000,
            None,
            Some(FurnaceInput {
                fuel: FurnaceFuel::Coke,
                limestone_kg_per_t: 1000,
                stove: false,
                blast_c: None,
            }),
        )
        .unwrap();

    // Region 6: the atacamite mine and the wet copper works in the city.
    let copper_mine = world
        .build_mine(ARID, deposit(&world, ARID, Mineral::Atacamite), 5_000_000)
        .unwrap();
    world
        .build_works(
            ARID,
            WorksKind::WetCopperWorks,
            city(&world, ARID),
            10_000,
            None,
            None,
        )
        .unwrap();

    // Days until acid and pig iron lie in their warehouses.
    let mut shipped = false;
    for _ in 0..40 {
        move_yards(&mut world, IRON, &iron_mines);
        move_yards(&mut world, ARID, &[copper_mine]);
        world.advance_day().unwrap();
        check_planet(&world);
        if !shipped
            && world
                .region(IRON)
                .unwrap()
                .industry()
                .works_item_kg(PIG_IRON)
                .unwrap()
                > 0.0
            && world
                .send(
                    IRON,
                    ARID,
                    RouteKind::Road,
                    ShipmentSource::WorksItem {
                        item: PIG_IRON.to_owned(),
                    },
                    50.0,
                )
                .is_ok()
            && world
                .send(
                    HOME_REGION,
                    ARID,
                    RouteKind::Road,
                    ShipmentSource::Warehouse { factory: acid },
                    500.0,
                )
                .is_ok()
        {
            shipped = true;
        }
    }
    assert!(shipped, "acid and pig iron never reached a warehouse");

    // Until the shipments have arrived, every day balances in every account.
    while !world.network().shipments().is_empty() {
        move_yards(&mut world, IRON, &iron_mines);
        move_yards(&mut world, ARID, &[copper_mine]);
        world.advance_day().unwrap();
        check_planet(&world);
    }
    for _ in 0..3 {
        move_yards(&mut world, ARID, &[copper_mine]);
        world.advance_day().unwrap();
        check_planet(&world);
    }
    let record = world
        .region(ARID)
        .unwrap()
        .industry()
        .works()
        .values()
        .find_map(|w| w.last.clone().and_then(|r| r.wet_copper));
    let wet = record.expect("the wet copper works never ran");
    assert!(
        wet.ore_kg > 0.0 && wet.h2so4_kg > 0.0 && wet.pig_iron_kg > 0.0,
        "{wet:?}"
    );
    assert!(wet.copper_in_cement_kg > 0.0, "{wet:?}");

    // The cement copper in the warehouse sells to the outside refiner at the price of
    // the copper the cake holds, and the accounts still balance.
    let (held, share) = {
        let industry = world.region(ARID).unwrap().industry();
        (
            industry.works_item_kg(CEMENT_COPPER).unwrap(),
            industry.cement_copper_fraction().unwrap(),
        )
    };
    assert!(held > 0.3, "cement copper held {held}");
    // The arid region's ore is poor (about 2.5 % copper): the cake holds about a
    // fifth to a quarter copper, and the refiner pays for that copper only.
    assert!((0.1..0.5).contains(&share), "copper share {share}");
    let sale = world.sell_cement_copper(ARID, 0.2).unwrap();
    // The price per kg is the refined copper's price for the copper the cake holds less
    // the deduction of 1.3 units, less the refining toll (MET2b-1.2).
    let per_kg = (share - 0.013) * (48.45 / 0.75 - 0.56);
    assert!((sale.quote.base_price_per_kg - per_kg).abs() < 1e-9 * per_kg);
    let expected: f64 = per_kg * (1.0 - 0.5 * 0.1 / 1000.0) * 0.2;
    assert_eq!(sale.quote.amount, expected.floor() as u64);
    let left = world
        .region(ARID)
        .unwrap()
        .industry()
        .works_item_kg(CEMENT_COPPER)
        .unwrap();
    assert!((held - 0.2 - left).abs() < 1e-9 * held, "{held} {left}");
    check_planet(&world);
    // ECON3b.1: a save written after only a part of the cement copper was sold loads
    // (the places of the item must follow the mass left), writes the same bytes, and
    // the same days after it repeat.
    let saved = world.save_json().unwrap();
    let mut twin = World::load_json(&saved).unwrap();
    assert!(twin.save_json().unwrap() == saved, "the round trip differs");
    for _ in 0..3 {
        world.advance_day().unwrap();
        twin.advance_day().unwrap();
    }
    assert!(world.save_json().unwrap() == twin.save_json().unwrap());
}
