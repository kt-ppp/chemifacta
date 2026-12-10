//! GEO1d-5: the porcelain kiln (docs/process/GEO1d5.md): a body of the merchants' kaolin, washed river
//! sand and pegmatite ore, fired by the porcelain core at the set temperature and hold, its fuel from the
//! kiln heat balance, the ware sold at the city by the grade of its water absorption.
use chemifacta_economy::{
    Economy, LedgerCategory, Ware,
    regional::{
        ShipmentSource,
        mine::MineOutput,
        works::{self, KilnForm, KilnFuel, LotKey, PorcelainInput, WorksKind, WorksReason},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral, Position};

const SEED: u64 = 0x4348_454d;

const BODY: PorcelainInput = PorcelainInput {
    kaolin_kg_per_t: 450,
    sand_kg_per_t: 150,
    feldspar_ore_kg_per_t: 400,
    kiln_c: 1300,
    hold_hours: 8,
    fuel: KilnFuel::Coal,
};

fn surveyed(world: &mut World, n: RegionNumber) {
    world.send_expedition(n).unwrap();
    while world.knowledge().region(n).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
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

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "GEO1d-5 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    for n in [2, 5] {
        surveyed(&mut world, n);
    }
    world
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

fn position(world: &World, n: RegionNumber, mineral: Mineral) -> Position {
    let id = deposit(world, n, mineral);
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.id == id)
        .unwrap()
        .position
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for s in world.regions().values() {
        let audit = s.industry().works_audit().unwrap();
        assert!(audit.balanced, "works account {}", audit.max_relative_error);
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

fn lots_only(world: &mut World, n: RegionNumber, mineral: Mineral, grams: u64) -> u64 {
    let id = world
        .build_mine(n, deposit(world, n, mineral), grams)
        .unwrap();
    world
        .with_region(n, |_, industry, _| {
            industry.set_mine_output(id, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    id
}

/// A world with the kiln built in region 2 and the pegmatite, coal and (shipped) sand in its warehouse.
fn working(input: PorcelainInput, kiln_grams: u64) -> (World, u64, Vec<u64>) {
    let mut world = planet();
    let ore = lots_only(&mut world, 2, Mineral::Pegmatite, 4_000_000);
    let coal = lots_only(&mut world, 2, Mineral::Coal, 4_000_000);
    let sand = lots_only(&mut world, 5, Mineral::RiverSand, 2_000_000);
    let at = position(&world, 2, Mineral::Pegmatite);
    let id = world
        .build_kiln_works(
            2,
            WorksKind::PorcelainKiln,
            at,
            kiln_grams,
            None,
            None,
            Some(KilnForm::Porcelain(input)),
        )
        .unwrap();
    // Sand from region 5 by sea (its lots move to the depot first).
    for _ in 0..3 {
        move_yards(&mut world, 5, &[sand]);
        world.advance_day().unwrap();
    }
    move_yards(&mut world, 5, &[sand]);
    world
        .send(
            5,
            2,
            RouteKind::Sea,
            ShipmentSource::DepotLot {
                key: LotKey::Mine(sand).code(),
            },
            1000.0,
        )
        .unwrap();
    while !world.network().shipments().is_empty() {
        move_yards(&mut world, 2, &[ore, coal]);
        world.advance_day().unwrap();
        audits(&world);
    }
    (world, id, vec![ore, coal])
}

#[test]
fn a_porcelain_kiln_fires_its_body_by_its_heat_balance_and_sells_by_the_grade() {
    let (mut world, id, mines) = working(BODY, 500_000);
    assert!(world.economy().ware_market_started(Ware::Porcelain));
    for _ in 0..3 {
        move_yards(&mut world, 2, &mines);
        world.advance_day().unwrap();
        audits(&world);
    }
    let w = world.region(2).unwrap().industry().works()[&id].clone();
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let last = w.last.clone().unwrap();
    let k = last.kiln.clone().unwrap();
    assert!((last.input_kg - 500.0).abs() < 1e-6, "{}", last.input_kg);
    // The body gives its steam away: less ware than body, and ware of a class.
    assert!(
        k.product_kg > 350.0 && k.product_kg < 500.0,
        "{}",
        k.product_kg
    );
    let absorption = k.absorption_percent.unwrap();
    println!(
        "porcelain: {:.1} kg ware, absorption {absorption:.2} %, grade {:?}, fuel {:.2} t coal / t ware, kaolin {} silver",
        k.product_kg,
        k.grade,
        k.fuel_kg / k.product_kg,
        k.merchant_silver
    );
    assert!(k.merchant_silver > 0);
    assert!(k.fuel_kg > 0.0 && k.wall_j > 0.0 && k.process_j > 0.0);
    let ware = world
        .region(2)
        .unwrap()
        .industry()
        .works_item_kg(works::PORCELAIN)
        .unwrap();
    let pool: f64 = world
        .region(2)
        .unwrap()
        .industry()
        .porcelain_grades()
        .values()
        .sum();
    assert!((pool - ware).abs() < 1e-9 * ware);
    // Selling by grade: the quote carries the grade coefficient.
    let quote = world.quote_ware(2, Ware::Porcelain).unwrap();
    assert!(quote.quality_coefficient > 0.0 && quote.quality_coefficient <= 1.0);
    assert!(quote.amount > 0);
    world.sell_ware(2, Ware::Porcelain).unwrap();
    assert_eq!(
        world
            .region(2)
            .unwrap()
            .industry()
            .works_item_kg(works::PORCELAIN)
            .unwrap(),
        0.0
    );
    assert!(world.sell_ware(2, Ware::Porcelain).is_err());
    audits(&world);
    // Save, load and the same next day (determinism).
    let json = world.save_json().unwrap();
    let mut loaded = World::load_json(&json).unwrap();
    assert_eq!(loaded.save_json().unwrap(), json);
    move_yards(&mut world, 2, &mines);
    move_yards(&mut loaded, 2, &mines);
    world.advance_day().unwrap();
    loaded.advance_day().unwrap();
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
}

#[test]
fn the_firing_temperature_changes_the_ware_and_a_cold_kiln_makes_no_ware() {
    // Hotter and longer: a lower absorption than a cooler, shorter firing.
    let absorption = |kiln_c: u32, hold: u32| {
        let input = PorcelainInput {
            kiln_c,
            hold_hours: hold,
            ..BODY
        };
        let (mut world, id, mines) = working(input, 200_000);
        for _ in 0..3 {
            move_yards(&mut world, 2, &mines);
            world.advance_day().unwrap();
        }
        let w = world.region(2).unwrap().industry().works()[&id].clone();
        (w.reason, w.last.and_then(|l| l.kiln))
    };
    let (reason, kiln) = absorption(1200, 2);
    assert_eq!(reason, None);
    let cool = kiln.unwrap().absorption_percent.unwrap();
    let (reason, kiln) = absorption(1350, 12);
    assert_eq!(reason, None);
    let hot = kiln.unwrap().absorption_percent.unwrap();
    println!("absorption: 1200 C 2 h {cool:.2} %, 1350 C 12 h {hot:.2} %");
    assert!(hot < cool, "{hot} {cool}");
    // A firing outside the kiln's range is refused at the form.
    let mut world = planet();
    let at = position(&world, 2, Mineral::Pegmatite);
    for bad in [
        PorcelainInput {
            kiln_c: 900,
            ..BODY
        },
        PorcelainInput {
            hold_hours: 100,
            ..BODY
        },
        PorcelainInput {
            kaolin_kg_per_t: 0,
            sand_kg_per_t: 0,
            feldspar_ore_kg_per_t: 0,
            ..BODY
        },
    ] {
        assert!(
            world
                .quote_kiln_works(
                    2,
                    WorksKind::PorcelainKiln,
                    at,
                    500_000,
                    None,
                    None,
                    Some(KilnForm::Porcelain(bad))
                )
                .is_err()
        );
    }
    assert!(
        world
            .quote_kiln_works(2, WorksKind::PorcelainKiln, at, 500_000, None, None, None)
            .is_err()
    );
    // Nothing in the warehouse: the kiln waits for its sand.
    let kiln = world
        .build_kiln_works(
            2,
            WorksKind::PorcelainKiln,
            at,
            500_000,
            None,
            None,
            Some(KilnForm::Porcelain(BODY)),
        )
        .unwrap();
    world.advance_day().unwrap();
    assert_eq!(
        world.region(2).unwrap().industry().works()[&kiln].reason,
        Some(WorksReason::NoSand)
    );
}
