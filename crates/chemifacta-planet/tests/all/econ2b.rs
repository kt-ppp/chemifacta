//! ECON2b-1 (docs/design/econ2-merchant-prices.md): the works buy merchant
//! sulfuric acid and ammonia from their city's market in factory order, each
//! lot paid the integral of the price curve; a new game starts the markets,
//! an older save on its next day; saves replay.
use crate::support;

use chemifacta_economy::{
    Economy, LedgerCategory, MerchantChemical,
    regional::{FactorySize, MerchantRecord, RegionalIndustry},
    saved,
};
use chemifacta_industry::Material;
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use serde_json::Value;
use support::*;

const ACID: MerchantChemical = MerchantChemical::SulfuricAcid;

fn leblanc(world: &mut World, factor: f64) -> u64 {
    let node = city_node(world, HOME_REGION);
    world
        .build_factory(
            HOME_REGION,
            node,
            SodaRoute::Leblanc,
            SodaSettings::default(),
            FactorySize::Pilot,
            factor,
        )
        .unwrap()
}

fn record(world: &World, id: u64, chemical: MerchantChemical) -> Option<MerchantRecord> {
    world.region(HOME_REGION).unwrap().industry().factories()[&id]
        .merchant_last
        .get(&chemical)
        .copied()
}

/// Silver booked on `day` for the feed material in region 1.
fn booked(economy: &Economy, day: u64, material: Material) -> i64 {
    -economy
        .player_view()
        .ledger
        .iter()
        .filter(|e| {
            e.day == day
                && e.category == LedgerCategory::FuelAndRawMaterial
                && e.description == saved::material(material)
                && e.region.region == 1
        })
        .map(|e| e.amount)
        .sum::<i64>()
}

#[test]
fn a_new_game_starts_the_markets_and_quotes_at_the_works_own_quantity() {
    let mut world = planet(SEED);
    survey(&mut world, HOME_REGION);
    let economy = world.economy();
    assert!(economy.chemical_markets_started() && !economy.chemical_markets_pending());
    let view = economy.chemical_market_view(1).unwrap();
    assert_eq!(view.adopted_day, 1);
    let [acid, ammonia] = [&view.chemicals[0], &view.chemicals[1]];
    let population = economy.market_view()[0].population as f64;
    // Region 1 has sulfur: no freight (BAL7b F2).
    assert_eq!(
        (acid.reference_price_per_kg, acid.outside_price_per_kg),
        (30.75, 84.56)
    );
    assert!((acid.demand_kg_per_day - population * 0.2 / 365.0).abs() < 1e-9);
    assert!((ammonia.demand_kg_per_day - population * 0.015 / 365.0).abs() < 1e-9);
    assert_eq!(
        (
            ammonia.reference_price_per_kg,
            ammonia.marginal_price_per_kg
        ),
        (692.4, 692.4)
    );
    // The quote prices this works' own day of acid added to today's market.
    let node = city_node(&world, HOME_REGION);
    let quote = world
        .quote_factory(
            HOME_REGION,
            node,
            SodaRoute::Leblanc,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.25,
        )
        .unwrap();
    let feed = quote
        .feeds
        .iter()
        .find(|f| f.material == Material::SulfuricAcid)
        .unwrap();
    // The merchant's acid lot holds the acid itself.
    assert!(
        feed.daily_stock
            .entries()
            .iter()
            .all(|(c, _)| ACID.is_formula(c.formula()))
    );
    let kg = feed.daily_stock.total().unwrap().0 as f64 / 1e9;
    let lot = economy
        .merchant_quote_book(1)
        .unwrap()
        .quote(ACID, kg)
        .unwrap();
    assert!((feed.silver_per_kg.unwrap() - lot.silver_per_kg).abs() < 1e-9);
    assert!((30.75..84.56).contains(&lot.silver_per_kg), "{lot:?}");
    assert!(lot.outside_kg > 0.0, "{kg} kg/day exceeds the bell makers");
}

#[test]
fn the_works_buy_in_factory_order_and_pay_the_integral() {
    let mut world = planet(SEED);
    survey(&mut world, HOME_REGION);
    let first = leblanc(&mut world, 0.25);
    let second = leblanc(&mut world, 0.25);
    // Run until both works order acid on the same day.
    let mut checked = 0;
    for _ in 0..30 {
        let before = world.clone();
        let book = world.economy().merchant_day_book(1).unwrap();
        world.advance_day().unwrap();
        let day = world.region(1).unwrap().industry().day();
        let bought: Vec<_> = [first, second]
            .into_iter()
            .map(|id| record(&world, id, ACID).filter(|r| r.day == day))
            .collect();
        let (Some(a), Some(b)) = (bought[0], bought[1]) else {
            continue;
        };
        // The first works takes the cheaper acid.
        assert!(a.silver_per_kg() < b.silver_per_kg(), "{a:?} {b:?}");
        // Each lot is the integral over its own part, in factory order.
        let mut book = book;
        for r in [a, b] {
            let lot = book.buy(ACID, r.micrograms as f64 / 1e9).unwrap();
            assert_eq!(r.silver, lot.silver.ceil() as u64, "{r:?} {lot:?}");
            // ECON2b-2: the average shown is the price before the rounding up.
            assert!(
                (r.silver_per_kg() - lot.silver_per_kg).abs() < 1e-5,
                "{r:?}"
            );
            let outside = (lot.outside_kg * 1e9).round() as u64;
            assert_eq!(r.outside_micrograms, outside.min(r.micrograms));
        }
        // The ledger pays exactly that; the economy holds the quantity.
        assert_eq!(
            booked(world.economy(), world.today(), Material::SulfuricAcid),
            (a.silver + b.silver) as i64
        );
        let acid = world.economy().chemical_market_view(1).unwrap().chemicals[0].clone();
        assert_eq!(
            (acid.bought_previous_day_kg * 1e9).round() as u64,
            a.micrograms + b.micrograms
        );
        assert!(acid.incumbent_utilization_previous_day > 0.99);
        // A new works' quote meets the market after these buy again.
        let quoted = world.economy().merchant_quote_book(1).unwrap();
        assert!((quoted.quote(ACID, 1.0).unwrap().silver_per_kg - 84.56).abs() < 1e-9);
        // The same day again gives the same world.
        let mut again = before;
        again.advance_day().unwrap();
        assert_eq!(again.save_json().unwrap(), world.save_json().unwrap());
        checked += 1;
        if checked == 2 {
            break;
        }
    }
    assert_eq!(checked, 2, "both works buy acid within 30 days");
    assert!(world.conservation_audit().unwrap().balanced);
    let bytes = world.save_json().unwrap();
    let loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
}

#[test]
fn an_ammonia_works_pays_the_old_price_for_its_makeup() {
    let mut world = planet(SEED);
    survey(&mut world, HOME_REGION);
    let node = city_node(&world, HOME_REGION);
    let works = world
        .build_factory(
            HOME_REGION,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.1,
        )
        .unwrap();
    for _ in 0..10 {
        world.advance_day().unwrap();
        if record(&world, works, MerchantChemical::Ammonia).is_some() {
            break;
        }
    }
    let r = record(&world, works, MerchantChemical::Ammonia).expect("makeup bought");
    // N1: the imported sal ammoniac meets every purchase at P0.
    let exact = 692.4 * r.micrograms as f64 / 1e9;
    assert_eq!(r.silver, exact.ceil() as u64, "{r:?}");
    assert_eq!(r.outside_micrograms, r.micrograms);
    assert_eq!(
        booked(world.economy(), world.today(), Material::Ammonia),
        r.silver as i64
    );
    // ECON2b-2: shown at the price before the silver was rounded up.
    assert!(
        (r.silver_per_kg() - 692.4).abs() < 1e-3,
        "{}",
        r.silver_per_kg()
    );
    assert!(r.silver as f64 / (r.micrograms as f64 / 1e9) > 692.4);
    // A record saved before that price was kept (ECON2b-1) loads and saves
    // as it was, and gives the silver paid per kg.
    let mut old: Value = serde_json::from_slice(&world.save_json().unwrap()).unwrap();
    strip_quoted(&mut old);
    let old = serde_json::to_vec(&old).unwrap();
    let loaded = World::load_json(&old).unwrap();
    let kept = record(&loaded, works, MerchantChemical::Ammonia).unwrap();
    assert_eq!(kept.quoted_microsilver, 0);
    assert_eq!(
        kept.silver_per_kg(),
        r.silver as f64 / (r.micrograms as f64 / 1e9)
    );
    let again: Value = serde_json::from_slice(&loaded.save_json().unwrap()).unwrap();
    assert_eq!(again, serde_json::from_slice::<Value>(&old).unwrap());
}

fn strip_quoted(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("quoted_microsilver");
            map.values_mut().for_each(strip_quoted);
        }
        Value::Array(list) => list.iter_mut().for_each(strip_quoted),
        _ => {}
    }
}

#[test]
fn a_city_opened_later_adds_its_freight_to_both_acid_prices() {
    let mut world = planet(SEED);
    open(&mut world, 2, BaseKind::FactorySite);
    let merchant = world.merchant_prices(2).unwrap();
    let view = world.economy().chemical_market_view(2).unwrap();
    let acid = &view.chemicals[0];
    let freight = merchant.sulfuric_acid_freight_per_kg;
    assert!((freight - 15.004).abs() < 1e-9, "{freight}");
    assert!((acid.reference_price_per_kg - 30.75 - freight).abs() < 1e-9);
    // The outside supply's price is the city's old merchant price.
    assert!((acid.outside_price_per_kg - merchant.sulfuric_acid_per_kg).abs() < 1e-9);
    // Ammonia takes no regional freight.
    assert_eq!(view.chemicals[1].reference_price_per_kg, 692.4);
    // The city's acid sales are priced from the same reference.
    let sale = world.economy().market_view_in(2).unwrap();
    let h2so4 = sale.iter().find(|v| v.component == "H2SO4").unwrap();
    assert!((h2so4.marginal_price_per_kg - acid.reference_price_per_kg).abs() < 1e-9);
    assert!(h2so4.incumbent_supply_previous_day_kg.is_some());
}

/// An older save: a planet wrapped without the markets (as every save from
/// before ECON2b loads) keeps the old prices until its next day.
#[test]
fn an_older_save_starts_the_markets_on_its_next_day() {
    let config = PlanetConfig::bundled().unwrap();
    let mut region = config.generate_region(SEED, HOME_REGION).unwrap();
    let industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 100_000_000, "W1 benchmark capital")
        .unwrap();
    let mut old = World::from_single_region(config, region, industry, economy).unwrap();
    survey(&mut old, HOME_REGION);
    let works = leblanc(&mut old, 0.25);
    assert!(old.economy().chemical_markets_pending());
    assert!(old.economy().chemical_market_view(1).is_none());
    let feed_price = |w: &World| {
        w.region(1).unwrap().industry().factories()[&works]
            .feeds
            .iter()
            .find(|f| f.material == Material::SulfuricAcid)
            .unwrap()
            .silver_per_kg
    };
    assert_eq!(feed_price(&old), Some(84.56));
    // Loading and saving changes nothing; the old rules hold until the day.
    let bytes = old.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    assert!(!String::from_utf8_lossy(&bytes).contains("adopt_chemical_markets"));
    assert!(!String::from_utf8_lossy(&bytes).contains("merchant_last"));
    let adopt_day = loaded.today();
    loaded.advance_day().unwrap();
    let view = loaded.economy().chemical_market_view(1).unwrap();
    assert_eq!(view.adopted_day, adopt_day);
    let mut bought = record(&loaded, works, ACID);
    for _ in 0..10 {
        if bought.is_some() {
            break;
        }
        loaded.advance_day().unwrap();
        bought = record(&loaded, works, ACID);
    }
    let bought = bought.expect("the works buys from the market");
    assert!(bought.silver_per_kg() < 84.56, "{bought:?}");
    // The feed keeps the price it was built with (the screens show the
    // market price paid).
    assert_eq!(feed_price(&loaded), Some(84.56));
    let saved = loaded.save_json().unwrap();
    assert_eq!(
        World::load_json(&saved).unwrap().save_json().unwrap(),
        saved
    );
    // A purchase the history does not hold is caught on loading.
    let mut tampered: Value = serde_json::from_slice(&saved).unwrap();
    let commands = tampered["economy"]["commands"].as_array_mut().unwrap();
    let purchase = commands
        .iter_mut()
        .find(|c| c["action"] == "merchant_purchase")
        .expect("a recorded purchase");
    purchase["micrograms"] = Value::from(purchase["micrograms"].as_u64().unwrap() + 1);
    assert!(World::load_json(&serde_json::to_vec(&tampered).unwrap()).is_err());
}

/// ECON2c: a save adopted under ECON2b-1 (no annual limits, the old reagent
/// and pilot prices, the remote nitre at 9.8421) keeps its rules and bytes
/// until its next day, then adopts the price review once.
#[test]
fn an_econ2b_save_adopts_the_merchant_price_review_on_its_next_day() {
    let config = PlanetConfig::bundled().unwrap();
    let mut region = config.generate_region(SEED, HOME_REGION).unwrap();
    let industry = RegionalIndustry::new(&mut region).unwrap();
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(
            LedgerCategory::Sale,
            100_000_000,
            "ECON2c benchmark capital",
        )
        .unwrap();
    let mut settings = chemifacta_economy::ChemicalMarketSettings::bundled().unwrap();
    settings.sulfuric_acid.outside_annual_cap_kg = None;
    settings.ammonia.outside_annual_cap_kg = None;
    settings
        .reagent_prices
        .retain(|p| p.formula == "H2SO4" || p.formula == "NH3");
    settings
        .operating_prices
        .retain(|p| p.item == "sulfuric_acid" || p.item == "ammonia");
    assert!(
        economy
            .adopt_chemical_markets_with(settings, None, &Default::default())
            .unwrap()
    );
    let mut old = World::from_single_region(config, region, industry, economy).unwrap();
    survey(&mut old, HOME_REGION);
    leblanc(&mut old, 0.25);
    assert!(old.economy().merchant_price_review_pending());
    let nitre_before = old.merchant_prices(HOME_REGION).unwrap().nitre_per_kg;
    // Loading and saving changes nothing before the day.
    let bytes = old.save_json().unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("adopt_merchant_price_review"));
    assert!(!String::from_utf8_lossy(&bytes).contains("outside_annual_cap_kg"));
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    assert!(loaded.economy().merchant_price_review_pending());
    loaded.advance_day().unwrap();
    assert!(!loaded.economy().merchant_price_review_pending());
    let view = loaded.economy().chemical_market_view(1).unwrap();
    assert_eq!(view.chemicals[0].outside_annual_cap_kg, Some(250_000.0));
    // The remote nitre drops from 9.8421 to 7.30 a kg (the freight and the
    // margin are unchanged).
    let nitre_after = loaded.merchant_prices(HOME_REGION).unwrap().nitre_per_kg;
    assert!(
        (nitre_before - nitre_after - (9.8421 - 7.30)).abs() < 1e-9,
        "{nitre_before} {nitre_after}"
    );
    for _ in 0..5 {
        loaded.advance_day().unwrap();
    }
    let saved = loaded.save_json().unwrap();
    assert!(String::from_utf8_lossy(&saved).contains("adopt_merchant_price_review"));
    assert_eq!(
        World::load_json(&saved).unwrap().save_json().unwrap(),
        saved
    );
}
