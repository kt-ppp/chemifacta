//! MET4: the zinc smelter through the planet: blende and coal mined in region 3, the smelter
//! fed from the warehouse, the spelter sold on the city's zinc market, every audit balanced,
//! the blue powder charged again and the same run giving the same bytes.
use chemifacta_economy::{
    Economy, LedgerCategory, Ware,
    regional::{
        mine::MineOutput,
        works::{self, WorksKind},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::Mineral;

const HILLS: RegionNumber = 3;

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "MET4 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(HILLS).unwrap();
    while world.knowledge().region(HILLS).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(HILLS, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), HILLS).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(HILLS, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    world
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for s in world.regions().values() {
        let audit = s.industry().works_audit().unwrap();
        assert!(audit.balanced, "works account {}", audit.max_relative_error);
    }
}

fn held(world: &World, item: &str) -> f64 {
    world
        .region(HILLS)
        .unwrap()
        .industry()
        .works_item_kg(item)
        .unwrap()
}

/// Blende and coal mines (lots in the depot) and a zinc smelter at the city.
fn smelting() -> World {
    let mut world = planet();
    let mut ids = Vec::new();
    for mineral in [Mineral::Sphalerite, Mineral::Coal] {
        let deposit = world
            .region(HILLS)
            .unwrap()
            .region()
            .truth()
            .deposits()
            .iter()
            .find(|d| d.mineral == mineral)
            .unwrap()
            .id;
        let id = world.build_mine(HILLS, deposit, 12_000_000).unwrap();
        ids.push((id, mineral));
    }
    world
        .with_region(HILLS, |_, industry, _| {
            for (id, mineral) in &ids {
                if *mineral == Mineral::Coal {
                    industry.set_mine_output(*id, MineOutput::Lots)?;
                }
            }
            Ok(())
        })
        .unwrap();
    for _ in 0..4 {
        world.advance_day().unwrap();
    }
    world
        .with_region(HILLS, |_, industry, _| {
            for (id, _) in &ids {
                if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                    industry.move_mine_yard_to_depot(*id)?;
                }
            }
            Ok(())
        })
        .unwrap();
    let at = world.region(HILLS).unwrap().region().truth().cities()[0].position;
    world
        .build_works(
            HILLS,
            WorksKind::ZincSmelterWorks,
            at,
            2_000_000,
            None,
            None,
        )
        .unwrap();
    world
}

fn last_day(world: &World) -> works::ZincSmelterRecord {
    world
        .region(HILLS)
        .unwrap()
        .industry()
        .works()
        .values()
        .find(|w| w.kind == WorksKind::ZincSmelterWorks)
        .unwrap()
        .last
        .clone()
        .expect("a working day")
        .zinc_smelter
        .expect("a zinc day")
}

#[test]
fn a_zinc_smelter_makes_spelter_that_sells_and_charges_its_blue_powder_again() {
    let mut world = smelting();
    assert!(world.economy().ware_market_started(Ware::Zinc));
    world.advance_day().unwrap();
    audits(&world);
    let first = last_day(&world);
    assert_eq!(first.powder_charged_kg, 0.0);
    assert!(first.spelter_kg > 0.0 && first.so2_kg > 0.0 && first.co_kg > 0.0);
    assert!(first.fume_kg > 0.0 && first.residue_zinc_kg > 0.0);
    // Belgian practice loses 10 to 25 % of the charged zinc (the blue powder returns).
    assert!((0.70..0.90).contains(&first.recovery), "{}", first.recovery);
    // The coal of the printed practice: about 2.1 t per t of roasted ore plus the roast.
    let coal = first.roasting_coal_kg + first.reducing_coal_kg + first.heating_coal_kg;
    assert!((1.8..2.3).contains(&(coal / first.ore_kg)), "{first:?}");
    world.advance_day().unwrap();
    audits(&world);
    let second = last_day(&world);
    assert!(second.powder_charged_kg > 0.0);
    assert!((second.powder_charged_kg - first.blue_powder_kg).abs() < 1e-6 * first.blue_powder_kg);
    let stock = held(&world, works::ZINC);
    assert!((stock - first.spelter_kg - second.spelter_kg).abs() < 1e-6 * stock);
    let quote = world.quote_ware(HILLS, Ware::Zinc).unwrap();
    assert!(quote.amount > 0 && quote.base_price_per_kg == 12.95);
    let sale = world.sell_ware(HILLS, Ware::Zinc).unwrap();
    assert_eq!(sale.quote.mass_kg.value, stock);
    assert_eq!(held(&world, works::ZINC), 0.0);
    assert!(world.sell_ware(HILLS, Ware::Zinc).is_err());
    audits(&world);
}

#[test]
fn ten_days_of_the_smelter_repeat_byte_for_byte_and_reload() {
    let run = || {
        let mut world = smelting();
        for _ in 0..10 {
            world.advance_day().unwrap();
        }
        audits(&world);
        assert!(held(&world, works::ZINC) > 0.0);
        world
    };
    let (a, b) = (run(), run());
    let bytes = a.save_json().unwrap();
    assert_eq!(bytes, b.save_json().unwrap());
    let loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
}
