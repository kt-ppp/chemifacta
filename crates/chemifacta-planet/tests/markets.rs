//! W3: a region's city market opens with its first base (slot settings,
//! provisional); planet saves from before W3 open theirs on the next day;
//! regional operations act on their own region only; soda ash received from
//! another region can be sold and the planet balance stays closed.
mod support;

use chemifacta_economy::regional::{FactorySize, ShipmentSource};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use serde_json::Value;
use support::*;

fn soda(views: &[chemifacta_economy::MarketView]) -> &chemifacta_economy::MarketView {
    views.iter().find(|v| v.component == "Na2CO3").unwrap()
}

#[test]
fn a_region_opens_its_city_market_with_its_first_base() {
    let mut world = planet(SEED);
    let mut alone = planet(SEED);
    open(&mut world, 2, BaseKind::FactorySite);
    while alone.today() < world.today() {
        alone.advance_day().unwrap();
    }
    let economy = world.economy();
    assert!(economy.has_city_market(2) && !economy.has_city_market(3));
    let population = world.region(2).unwrap().region().truth().cities()[0].population;
    assert_eq!(population, 42_000);
    let city = economy.market_view_in(2).unwrap();
    assert_eq!(soda(&city).population, population);
    assert_eq!(
        soda(&city).demand_kg_per_day,
        population as f64 * 2.5 * 2.0 / 365.0
    );
    let merchant = economy.export_view_in(2).unwrap().remove(0);
    assert_eq!(merchant.remote_freight_per_kg, 1.0);
    assert_eq!(merchant.export_price_per_kg, 7.0);
    assert_eq!(merchant.monthly_cap_kg, 60_000.0);
    // Region 1's market, merchant and orders are those of a planet without
    // the port (funds differ by the expedition and the base only).
    assert_eq!(economy.market_view(), alone.economy().market_view());
    assert_eq!(economy.export_view(), alone.economy().export_view());
    let home = |w: &World| {
        w.economy()
            .player_view()
            .orders
            .into_iter()
            .filter(|o| o.region == 1)
            .collect::<Vec<_>>()
    };
    assert_eq!(home(&world), home(&alone));
    // A second base in the same region opens nothing new.
    let bytes = serde_json::to_vec(world.economy()).unwrap();
    world.establish(2, BaseKind::ResearchStation).unwrap();
    assert!(!world.ensure_city_markets().unwrap());
    assert_ne!(serde_json::to_vec(world.economy()).unwrap(), bytes);
    assert_eq!(world.economy().market_view_in(2).unwrap(), city);
}

#[test]
fn the_slot_settings_are_the_design_table() {
    let config = PlanetConfig::bundled().unwrap();
    let expect = [
        (1, 1.0, 1.0, 2.0, 20_000.0),
        (2, 2.0, 1.5, 1.0, 60_000.0),
        (3, 0.5, 1.0, 2.0, 20_000.0),
        (4, 0.5, 0.8, 2.5, 10_000.0),
        (5, 1.2, 1.0, 1.5, 40_000.0),
        (6, 0.5, 1.0, 3.5, 10_000.0),
    ];
    for (n, soda, salt, freight, cap) in expect {
        let m = config.slot(n).unwrap().market.clone().unwrap();
        assert_eq!(
            (
                m.soda_ash_demand_multiplier,
                m.salt_demand_multiplier,
                m.export_freight_silver_per_kg,
                m.export_monthly_cap_kg
            ),
            (soda, salt, freight, cap),
            "slot {n}"
        );
    }
    // Slot 1 must equal the founding economy (SX1 merchant, BAL2 market).
    let text = include_str!("../../../data/planet/planet.toml").replacen(
        "export_freight_silver_per_kg = 2.0",
        "export_freight_silver_per_kg = 2.5",
        1,
    );
    assert!(PlanetConfig::from_toml(&text).is_err());
}

#[test]
fn analysis_travels_the_fewest_route_days_to_the_central_laboratory() {
    let config = PlanetConfig::bundled().unwrap();
    // Road 32 km/day (BAL4): 460 km / 32 → 15; 390 / 32 → 13; 530 / 32 → 17;
    // port 15 + sea 600 / 150 = 4 (fewer than road 520 / 32 → 17); 920 / 32
    // → 29 (the hills: 13 + 870 / 32 → 28 = 41).
    let days: Vec<_> = (1..=6)
        .map(|n| config.route_days_between(n, HOME_REGION).unwrap())
        .collect();
    assert_eq!(days, vec![0, 15, 13, 17, 19, 29]);
}

#[test]
fn planet_saves_from_before_w3_open_their_markets_on_the_next_day() {
    let mut world = planet(SEED);
    open(&mut world, 2, BaseKind::FactorySite);
    let mut save: Value = serde_json::from_slice(&world.save_json().unwrap()).unwrap();
    // The W2 document: no slot markets in the embedded configuration, no
    // city market (state and replay command) in the economy.
    for slot in save["config"]["slots"].as_array_mut().unwrap() {
        slot.as_object_mut().unwrap().remove("market");
    }
    let economy = &mut save["economy"];
    economy["state"].as_object_mut().unwrap().remove("cities");
    economy["commands"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["action"] != "open_city_market");
    let old = serde_json::to_vec(&save).unwrap();
    let mut loaded = World::load_json(&old).unwrap();
    assert!(!loaded.economy().has_city_market(2));
    assert!(loaded.config().slot(2).unwrap().market.is_none());
    // The bundled slot values open the port's market on the next day.
    loaded.advance_day().unwrap();
    assert!(loaded.economy().has_city_market(2));
    assert_eq!(
        loaded.economy().export_view_in(2).unwrap()[0].export_price_per_kg,
        7.0
    );
    let again = World::load_json(&loaded.save_json().unwrap()).unwrap();
    assert_eq!(again.save_json().unwrap(), loaded.save_json().unwrap());
}

#[test]
fn a_regional_operation_changes_its_own_region_only() {
    let mut world = planet(SEED);
    open(&mut world, 2, BaseKind::FactorySite);
    open(&mut world, 3, BaseKind::FactorySite);
    survey(&mut world, 2);
    let before = [1, 3].map(|n| region_bytes(&world, n));
    let node = city_node(&world, 2);
    world
        .build_factory(
            2,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.1,
        )
        .unwrap();
    assert_eq!([1, 3].map(|n| region_bytes(&world, n)), before);
    assert_eq!(world.region(2).unwrap().industry().factories().len(), 1);
}

#[test]
fn received_soda_ash_sells_and_the_planet_stays_balanced() {
    let mut world = planet(SEED);
    open(&mut world, 2, BaseKind::FactorySite);
    open(&mut world, 3, BaseKind::FactorySite);
    survey(&mut world, 2);
    let node = city_node(&world, 2);
    let factory = world
        .build_factory(
            2,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.1,
        )
        .unwrap();
    let source = ShipmentSource::Warehouse { factory };
    advance_until(&mut world, |w| {
        w.region(2)
            .unwrap()
            .industry()
            .shipment_stock(&source)
            .is_ok_and(|(_, s)| s.total().unwrap().0 > 5_000_000_000)
    });
    world.send(2, 3, RouteKind::Road, source, 5.0).unwrap();
    advance_until(&mut world, |w| w.network().shipments().is_empty());
    let lot = world
        .region(3)
        .unwrap()
        .industry()
        .depot_product_vessel()
        .unwrap()
        .expect("soda ash in the hills depot");
    let sale = world
        .with_region(3, |_, industry, economy| {
            let sale = economy.sell_to_market_in(3, "Na2CO3", &lot, 1)?;
            industry.consume_depot_product()?;
            Ok(sale)
        })
        .unwrap();
    assert!(sale.quote.amount > 0);
    assert!(
        world
            .region(3)
            .unwrap()
            .industry()
            .depot_product_vessel()
            .unwrap()
            .is_none()
    );
    let audit = world.conservation_audit().unwrap();
    assert!(audit.balanced && audit.transit_closed);
    world.advance_day().unwrap();
    assert!(world.conservation_audit().unwrap().balanced);
    // The sale is supply in the hills market only.
    assert!(soda(&world.economy().market_view_in(3).unwrap()).supplied_previous_day_kg > 0.0);
    assert_eq!(
        soda(&world.economy().market_view_in(2).unwrap()).supplied_previous_day_kg,
        0.0
    );
}
