//! ECON5: the city's merchant buys the raw goods out of the regional warehouse
//! (wood and whole-ore lots here): silver and mass balance, the freight, the
//! falling price, the yearly limit, save and load.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        RegionalError,
        mine::MineOutput,
        raw::RawSource,
        works::{LotKey, WorksKind, WorksRefusal},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{Mineral, Position};

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "ECON5 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(3).unwrap();
    while world.knowledge().region(3).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(3, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), 3).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(3, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    world
}

/// The forest cell nearest to the city (with forest enough for some days).
fn near_forest(world: &World) -> Position {
    let region = world.region(3).unwrap().region();
    let city = region.truth().cities()[0].position;
    let terrain = region.truth().terrain();
    region
        .forest_cells()
        .unwrap()
        .into_iter()
        .filter(|c| c.capacity_g > 20_000_000)
        .map(|c| terrain.position(c.cell).unwrap())
        .min_by_key(|p| {
            let (dx, dz) = (
                p.x_m.abs_diff(city.x_m) as u128,
                p.z_m.abs_diff(city.z_m) as u128,
            );
            dx * dx + dz * dz
        })
        .unwrap()
}

fn audits(world: &World) {
    let planet = world.conservation_audit().unwrap();
    assert!(planet.balanced);
    let state = world.region(3).unwrap();
    let industry = state.industry();
    assert!(
        industry
            .conservation_audit(state.region())
            .unwrap()
            .balanced
    );
    assert!(industry.works_audit().unwrap().balanced);
}

fn funds(world: &World) -> u64 {
    world.economy().funds()
}

fn refusal(result: Result<RawSaleQuote>) -> WorksRefusal {
    match result {
        Err(PlanetError::Regional(RegionalError::Works(r))) => r,
        other => panic!("{other:?}"),
    }
}

fn round_trip(world: &World) {
    let bytes = world.save_json().unwrap();
    let loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
}

#[test]
fn a_camps_wood_sells_to_the_merchant_and_the_price_falls() {
    let mut world = planet();
    let at = near_forest(&world);
    let source = RawSource::from_code("item:wood_conifer").unwrap();
    assert_eq!(
        refusal(world.quote_raw(3, &source)),
        WorksRefusal::NoRawGoods
    );
    assert!(!String::from_utf8_lossy(&world.save_json().unwrap()).contains("raw_sales"));
    world
        .build_works(3, WorksKind::LoggingCamp, at, 2_000_000, None, None)
        .unwrap();
    for _ in 0..10 {
        world.advance_day().unwrap();
    }
    let held = world
        .region(3)
        .unwrap()
        .industry()
        .works_item_kg("wood_conifer")
        .unwrap();
    assert!(held > 1_000.0, "{held}");
    let quote = world.quote_raw(3, &source).unwrap();
    // 0.20 silver/kg less a third, a little down for the sale's own size.
    let price = 0.20 * (1.0 - 1.0 / 3.0);
    assert!(quote.coefficient < 1.0 && quote.coefficient > 0.99);
    assert_eq!(
        quote.amount,
        (quote.counted_kg * price * quote.coefficient).floor() as u64
    );
    assert!(
        quote.freight > 0 && quote.freight < quote.amount,
        "{quote:?}"
    );
    assert!((quote.lot_kg - held).abs() < 1e-6 && quote.left_kg < 1e-6);
    assert!(
        (quote.cap_kg - 40.0 * 25_000.0).abs() / quote.cap_kg < 0.5,
        "{quote:?}"
    );

    let before = funds(&world);
    let sold = world.sell_raw(3, &source).unwrap();
    assert_eq!(sold, quote);
    assert_eq!(funds(&world), before + quote.amount - quote.freight);
    assert_eq!(
        world
            .region(3)
            .unwrap()
            .industry()
            .works_item_kg("wood_conifer")
            .unwrap(),
        0.0
    );
    audits(&world);
    round_trip(&world);
    assert_eq!(
        world.economy().raw_sold_in(3, "wood").unwrap().total_kg,
        sold.counted_kg
    );

    // The next lot fetches less for what was just sold.
    for _ in 0..10 {
        world.advance_day().unwrap();
    }
    let next = world.quote_raw(3, &source).unwrap();
    assert!(next.coefficient < sold.coefficient, "{next:?} {sold:?}");
    assert!((next.room_kg - (sold.cap_kg - sold.counted_kg)).abs() < 1e-6);
}

/// A mine's whole lot taken into the warehouse, and its key.
fn lot_in_the_warehouse(world: &mut World, mineral: Mineral) -> LotKey {
    let deposit = world
        .region(3)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id;
    let mine = world.build_mine(3, deposit, 2_000_000).unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    world.advance_day().unwrap();
    world
        .with_region(3, |_, industry, _| {
            Ok(industry.move_mine_yard_to_depot(mine)?)
        })
        .unwrap();
    let industry = world.region(3).unwrap().industry();
    match industry.depot_seam_lots().get(&mine) {
        Some(seams) => LotKey::Seam(mine, seams.keys().next().unwrap().clone()),
        None => LotKey::Mine(mine),
    }
}

fn held_kg(world: &World, key: &LotKey) -> f64 {
    let held = world
        .region(3)
        .unwrap()
        .industry()
        .warehouse_lot(key)
        .unwrap();
    held.stock
        .entries()
        .values()
        .map(|m| m.0 as f64 / 1e9)
        .sum()
}

#[test]
fn coal_far_from_the_city_is_not_worth_the_cart() {
    let mut world = planet();
    let key = lot_in_the_warehouse(&mut world, Mineral::Coal);
    let source = RawSource::Lot(key.clone());
    assert_eq!(
        RawSource::from_code(&format!("lot:{}", key.code())),
        Some(source.clone())
    );
    assert_eq!(
        refusal(world.quote_raw(3, &source)),
        WorksRefusal::RawFreight
    );
    let before = world.save_json().unwrap();
    assert!(world.sell_raw(3, &source).is_err());
    assert_eq!(
        world.save_json().unwrap(),
        before,
        "a refused sale changes nothing"
    );
}

#[test]
fn a_lead_ore_lot_sells_by_its_lead_and_its_mass_leaves_the_region() {
    let mut world = planet();
    let key = lot_in_the_warehouse(&mut world, Mineral::Galena);
    let kg = held_kg(&world, &key);
    let source = RawSource::Lot(key.clone());
    let quote = world.quote_raw(3, &source).unwrap();
    assert_eq!(quote.code, "lead_ore");
    assert_eq!(quote.element.as_deref(), Some("Pb"));
    assert!(quote.counted_kg > 0.0 && quote.counted_kg < quote.lot_kg);
    // Only what the merchant takes in a year goes; the rest stays.
    assert!(quote.lot_kg <= kg + 1e-6 && (quote.lot_kg + quote.left_kg - kg).abs() < 1e-6);
    assert!(quote.counted_kg <= quote.room_kg + 1e-9);
    let before = funds(&world);
    world.sell_raw(3, &source).unwrap();
    assert_eq!(funds(&world), before + quote.amount - quote.freight);
    let industry = world.region(3).unwrap().industry();
    assert!((industry.raw_sold_kg().unwrap() - quote.lot_kg).abs() < 1e-3);
    if quote.left_kg > 1e-6 {
        assert!((held_kg(&world, &key) - quote.left_kg).abs() < 1e-3);
    } else {
        assert!(industry.warehouse_lot(&key).is_none());
    }
    audits(&world);
    round_trip(&world);
}

#[test]
fn the_merchant_takes_only_so_much_a_year() {
    let mut world = planet();
    let key = lot_in_the_warehouse(&mut world, Mineral::Galena);
    let source = RawSource::Lot(key);
    let mut sold = 0.0;
    let cap = world.quote_raw(3, &source).unwrap().cap_kg;
    for _ in 0..400 {
        match world.quote_raw(3, &source) {
            Ok(q) => {
                sold += world.sell_raw(3, &source).unwrap().counted_kg;
                assert!(sold <= cap * (1.0 + 1e-9), "{sold} {cap} {q:?}");
                if q.left_kg <= 1e-6 {
                    break;
                }
            }
            Err(PlanetError::Regional(RegionalError::Works(r))) => {
                assert!(
                    matches!(r, WorksRefusal::RawSoldOut | WorksRefusal::RawFreight),
                    "{r:?}"
                );
                break;
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    audits(&world);
    round_trip(&world);
}
