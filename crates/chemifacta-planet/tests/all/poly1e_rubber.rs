//! POLY1e planet-layer tests: a rubber works in the port region (region 2,
//! with its coal mine): the port's crude rubber and its yearly cap, a day's
//! goods, ebonite and off-standard rubber, their markets, shipments, the
//! conservation of the planet, and saves byte for byte.
use crate::elec2d_works::{Chains, audits, deposit, item_kg, step, supplies, wet_site, works_of};
use crate::pet1d_refinery::refused;
use chemifacta_core::rubber::works::Cure;
use chemifacta_economy::{
    FeedBuyOutcome, LedgerCategory, Ware,
    regional::{
        ShipmentSource,
        works::{self, RubberRecord, WorksReason, WorksRefusal},
    },
};
use chemifacta_planet::*;

const GOODS: Cure = Cure {
    sulphur_parts: 10,
    temperature_c: 130,
    minutes: 180,
};
const OFF_STANDARD: Cure = Cure {
    sulphur_parts: 10,
    temperature_c: 135,
    minutes: 150,
};
const HARD: Cure = Cure {
    sulphur_parts: 50,
    temperature_c: 138,
    minutes: 720,
};

fn record(world: &World, n: RegionNumber, id: u64) -> RubberRecord {
    let w = works_of(world, n, id);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    w.last.unwrap().rubber.unwrap()
}

/// A 50 kg a day works in region 2 with crude rubber arriving.
fn rubber_world() -> (World, Chains, u64) {
    let (mut world, chains) = supplies();
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 20_000_000, "POLY1e test capital")
        .unwrap();
    let site = wet_site(&world, 2);
    let plant = world.build_rubber_works(2, site, 50_000, GOODS).unwrap();
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoCrudeRubber)
    );
    world.set_rubber_order(2, 120.0).unwrap();
    (world, chains, plant)
}

#[test]
fn the_rubber_works_washes_cures_and_sells_with_the_port_rubber() {
    let (mut world, chains) = supplies();
    assert!(world.set_rubber_order(2, 10.0).is_err());
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 20_000_000, "POLY1e test capital")
        .unwrap();
    let site = wet_site(&world, 2);
    for (grams, cure, why) in [
        (9_999, GOODS, WorksRefusal::InvalidRubberRate),
        (1_000_001, GOODS, WorksRefusal::InvalidRubberRate),
        (
            50_000,
            Cure {
                minutes: 200,
                ..GOODS
            },
            WorksRefusal::InvalidRubberWorks,
        ),
    ] {
        let e = world.quote_rubber_works(2, site, grams, cure).unwrap_err();
        assert!(refused(&e, why), "{why:?} {e:?}");
    }
    let quote = world.quote_rubber_works(2, site, 50_000, GOODS).unwrap();
    assert_eq!(quote.construction_silver, 750_000);
    assert_eq!(quote.crew_count, 27);
    assert!(world.economy().rubber_import().is_none());
    let plant = world.build_rubber_works(2, site, 50_000, GOODS).unwrap();
    for ware in [Ware::RubberGoods, Ware::Ebonite] {
        assert!(world.economy().ware_market_started(ware));
    }
    let import = world.economy().rubber_import().unwrap();
    assert_eq!(import.settings.port_region, 2);
    let e = world.set_works_rate(2, plant, 20_000).unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidRate), "{e:?}");
    assert!(world.set_rubber_order(HOME_REGION, 10.0).is_err());
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoCrudeRubber)
    );

    // A day's arrivals are 300 t a year.
    world.set_rubber_order(2, 120.0).unwrap();
    let funds = world.economy().funds();
    step(&mut world, &chains);
    let import = world.economy().rubber_import().unwrap();
    assert!(matches!(
        import.last_buy,
        Some(FeedBuyOutcome::Bought {
            spent_silver: 27_600,
            ..
        })
    ));
    assert!(funds - world.economy().funds() >= 27_600);
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    println!("rubber day: {r:?}");
    assert!((r.crude_kg - 50.0).abs() < 1e-6);
    assert!((r.loss_kg - 8.5).abs() < 1e-6);
    assert!((r.sulphur_kg - 4.15).abs() < 1e-6);
    assert!((r.goods_kg - 45.65).abs() < 1e-6 && r.ebonite_kg == 0.0);
    assert!(r.off_standard_kg == 0.0 && r.limit.is_none());
    assert!((r.coal_kg - 450.0).abs() < 1e-3, "{}", r.coal_kg);
    assert!((r.water_t - 1.0).abs() < 1e-3, "{}", r.water_t);
    assert!((r.coefficient - 3.03).abs() < 0.01);
    assert_eq!((r.sulfur_silver, r.materials_silver), (10, 7_800));
    assert!(item_kg(&world, 2, works::RUBBER_GOODS) >= 45.6);
    // Each day's delivery arrives after the works' day.
    assert!((item_kg(&world, 2, works::CRUDE_RUBBER) - (240.0 - 50.0)).abs() < 1e-6);
    audits(&world);

    // The goods sell at the city's market.
    let quote = world.quote_ware(2, Ware::RubberGoods).unwrap();
    assert!(quote.demand_price_coefficient > 0.0);
    world.sell_ware(2, Ware::RubberGoods).unwrap();
    assert_eq!(item_kg(&world, 2, works::RUBBER_GOODS), 0.0);
    let e = world.quote_ware(2, Ware::RubberGoods).unwrap_err();
    assert!(refused(&e, WorksRefusal::NoRubberGoods), "{e:?}");
    audits(&world);
}

/// ECON2c (decision Q1 A): a rubber works uses the sulfur in its region's
/// warehouse before the city merchant's, and pays the merchant only for the
/// rest.
#[test]
fn the_rubber_works_uses_the_warehouse_sulfur_before_the_merchants() {
    let (mut world, mut chains, plant) = rubber_world();
    // The home region mines native sulfur and sends 3 kg to region 2 (a
    // day's sulfur is 4.15 kg: 1.15 kg are left to the merchant).
    let (sulfur, _) = deposit(&world, HOME_REGION, chemifacta_world::Mineral::NativeSulfur);
    let mine = world.build_mine(HOME_REGION, sulfur, 2_000_000).unwrap();
    chains.add_mine(HOME_REGION, mine);
    let held = |world: &World, n| {
        world
            .region(n)
            .unwrap()
            .industry()
            .depot_sulfur_kg()
            .unwrap()
    };
    for _ in 0..5 {
        if held(&world, HOME_REGION) > 10.0 {
            break;
        }
        step(&mut world, &chains);
    }
    assert!(held(&world, HOME_REGION) > 10.0);
    // Stop the mine's supply and the rubber works' first purchase, then ship.
    let source = ShipmentSource::Depot {
        cargo: "sulfur".into(),
    };
    let kind = [RouteKind::Road, RouteKind::Sea]
        .into_iter()
        .find(|&k| {
            world
                .quote_shipment(HOME_REGION, 2, k, &source, 3.0)
                .is_ok()
        })
        .unwrap();
    let days = world
        .quote_shipment(HOME_REGION, 2, kind, &source, 3.0)
        .unwrap()
        .days;
    world.send(HOME_REGION, 2, kind, source, 3.0).unwrap();
    for _ in 0..days {
        step(&mut world, &chains);
    }
    assert!((held(&world, 2) - 3.0).abs() < 1e-6, "{}", held(&world, 2));
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    assert!((r.sulphur_kg - 4.15).abs() < 1e-6);
    // The merchant sold 1.15 kg at 2.17 (3 silver, rounded up), not 4.15 kg.
    assert_eq!(r.sulfur_silver, 3);
    assert!(held(&world, 2).abs() < 1e-9, "{}", held(&world, 2));
    audits(&world);
    // The warehouse is empty: the next day pays for all of it.
    step(&mut world, &chains);
    assert_eq!(record(&world, 2, plant).sulfur_silver, 10);
}

#[test]
fn off_standard_rubber_is_dumped_and_ebonite_is_sold() {
    let (mut world, chains, plant) = rubber_world();
    step(&mut world, &chains);
    step(&mut world, &chains);
    let goods = item_kg(&world, 2, works::RUBBER_GOODS);
    assert!(goods > 0.0);
    world.set_rubber_works(2, plant, OFF_STANDARD).unwrap();
    step(&mut world, &chains);
    audits(&world);
    let r = record(&world, 2, plant);
    assert!(r.off_standard_kg > 40.0 && r.goods_kg == 0.0 && r.coefficient > 4.0);
    assert_eq!(item_kg(&world, 2, works::RUBBER_GOODS), goods);
    assert!(
        world
            .region(2)
            .unwrap()
            .industry()
            .works_released()
            .values()
            .any(|lot| lot.port == "off-standard-rubber")
    );

    world.set_rubber_works(2, plant, HARD).unwrap();
    step(&mut world, &chains);
    audits(&world);
    let r = record(&world, 2, plant);
    println!("ebonite day: {r:?}");
    assert!((r.ebonite_kg - 62.25).abs() < 1e-6 && r.combined_percent > 20.0);
    assert!((item_kg(&world, 2, works::EBONITE) - r.ebonite_kg).abs() < 1e-6);
    world.sell_ware(2, Ware::Ebonite).unwrap();
    assert_eq!(item_kg(&world, 2, works::EBONITE), 0.0);
    audits(&world);

    // Saves keep it byte for byte and go on alike.
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    for _ in 0..5 {
        step(&mut world, &chains);
        step(&mut loaded, &chains);
    }
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    audits(&world);
}

#[test]
fn crude_rubber_and_goods_travel_between_regions() {
    let (mut world, chains, _) = rubber_world();
    for _ in 0..4 {
        step(&mut world, &chains);
    }
    for (item, kg) in [(works::CRUDE_RUBBER, 60.0), (works::RUBBER_GOODS, 20.0)] {
        let source = ShipmentSource::WorksItem { item: item.into() };
        let kind = [RouteKind::Road, RouteKind::Sea]
            .into_iter()
            .find(|&k| world.quote_shipment(2, HOME_REGION, k, &source, kg).is_ok())
            .unwrap();
        let quote = world
            .quote_shipment(2, HOME_REGION, kind, &source, kg)
            .unwrap();
        println!("{item} to home: {quote:?}");
        world.send(2, HOME_REGION, kind, source, kg).unwrap();
        audits(&world);
        for _ in 0..quote.days {
            step(&mut world, &chains);
        }
        assert!(
            (item_kg(&world, HOME_REGION, item) - kg).abs() < 1e-6,
            "{item}"
        );
        audits(&world);
    }
}

#[test]
fn the_port_sells_no_more_than_its_arrivals_or_the_funds() {
    let (mut world, chains, _) = rubber_world();
    world.set_rubber_order(2, 100_000.0).unwrap();
    // All the day's arrivals (those gathered since the order began).
    step(&mut world, &chains);
    let import = world.economy().rubber_import().unwrap();
    assert!(
        matches!(import.last_buy, Some(FeedBuyOutcome::ShortSupply { bought_kg, .. }) if bought_kg > 0.0),
        "{:?}",
        import.last_buy
    );
    assert!(import.pool_kg < 1e-6);
    step(&mut world, &chains);
    let import = world.economy().rubber_import().unwrap();
    assert!(
        matches!(import.last_buy, Some(FeedBuyOutcome::ShortSupply { bought_kg, .. })
            if (bought_kg - 300_000.0 / 365.0).abs() < 1e-6),
        "{:?}",
        import.last_buy
    );
    // Without the funds, nothing is bought.
    let funds = world.economy().funds();
    world
        .economy_mut()
        .expense(LedgerCategory::Disposal, funds, "POLY1e test spend")
        .unwrap();
    step(&mut world, &chains);
    let import = world.economy().rubber_import().unwrap();
    assert!(
        matches!(
            import.last_buy,
            Some(FeedBuyOutcome::InsufficientFunds { .. })
        ),
        "{:?}",
        import.last_buy
    );
    audits(&world);
}

#[test]
fn the_rubber_comparison_hauls_the_port_rubber_and_the_coal() {
    let (world, _) = supplies();
    let port = world.compare_rubber_sites(2).unwrap();
    assert_eq!(port.unestimated, None);
    let best = port.sites[0].estimate.clone().unwrap();
    println!("rubber at the port: best {best:?}");
    assert_eq!(best.transit_days, 0);
    let leg = |material: &str| {
        best.legs
            .iter()
            .find(|l| l.material == material)
            .unwrap()
            .kg_per_t
    };
    // A tonne of goods: 1.095 t of crude, 0.091 t of sulphur and 9.86 t of
    // coal; coal is the heaviest.
    assert!((leg("crude_rubber") - 1095.3).abs() < 0.5);
    assert!((leg("sulfur") - 90.9).abs() < 0.1);
    assert!((leg("coal") - 9857.7).abs() < 1.0);
    let wages = best.costs["wages"];
    assert!((wages - 2700.0 * 1000.0 / 45.65).abs() < 1e-6, "{wages}");
    assert!((best.costs["raw:cloth_and_compounds"] - 156.0 * 1095.29).abs() < 10.0);

    // At home the same rubber travels from the port, with its days.
    let home = world.compare_rubber_sites(HOME_REGION).unwrap();
    assert_eq!(home.unestimated, None, "{:?}", home.unestimated);
    let away = home.sites[0].estimate.clone().unwrap();
    println!("rubber at home: best {away:?}");
    assert!(away.transit_days > 0);
    assert!(away.costs["transport:crude_rubber"] > best.costs["transport:crude_rubber"]);
}

fn strip_input_prices(value: &mut serde_json::Value) -> usize {
    match value {
        serde_json::Value::Object(map) => {
            let mut n = usize::from(map.remove("input_prices").is_some());
            for inner in map.values_mut() {
                n += strip_input_prices(inner);
            }
            n
        }
        serde_json::Value::Array(items) => items.iter_mut().map(strip_input_prices).sum(),
        _ => 0,
    }
}

/// ECON3c.1: the first works of a region copies the merchants' prices into the
/// save; a region that has works but no copy (a save from before) keeps running
/// on the earlier prices, so its days are what they were.
#[test]
fn a_region_without_a_price_table_runs_on_the_earlier_prices() {
    let (mut world, chains, plant) = rubber_world();
    let json = String::from_utf8(world.save_json().unwrap()).unwrap();
    assert!(
        json.contains("\"input_prices\""),
        "a new works copies the table"
    );
    // The save of a region with works from before: no table.
    let mut tree: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(strip_input_prices(&mut tree) >= 1);
    let mut older = World::load_json(&serde_json::to_vec(&tree).unwrap()).unwrap();
    let prices = |w: &World| w.region(2).unwrap().industry().input_prices().unwrap();
    assert_eq!(prices(&world).rubber_sulfur, 2.17);
    assert_eq!(prices(&older).rubber_sulfur, 6.3);
    step(&mut world, &chains);
    step(&mut older, &chains);
    step(&mut world, &chains);
    step(&mut older, &chains);
    assert_eq!(record(&world, 2, plant).sulfur_silver, 10);
    assert_eq!(record(&older, 2, plant).sulfur_silver, 27);
    // The copy stays: the older region is not given a table by running.
    let after = String::from_utf8(older.save_json().unwrap()).unwrap();
    assert!(!after.contains("\"input_prices\""));
}
