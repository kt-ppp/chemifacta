//! W3: a region's city market opens with its first base (slot settings,
//! provisional); planet saves from before W3 open theirs on the next day;
//! regional operations act on their own region only; soda ash received from
//! another region can be sold and the planet balance stays closed.
use crate::support;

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
        population as f64 * 0.41 * 2.0 / 365.0
    );
    // BAL6 P9: the port's merchant pays the sea beyond the port only (70.74 - 1.2 - 1).
    let merchant = economy.export_view_in(2).unwrap().remove(0);
    assert!((merchant.remote_freight_per_kg - 1.2).abs() < 1e-12);
    assert!((merchant.export_price_per_kg - 68.54).abs() < 1e-12);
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
        (1, 1.0, 1.0, 20_000.0),
        (2, 2.0, 1.5, 60_000.0),
        (3, 0.5, 1.0, 20_000.0),
        (4, 0.5, 0.8, 10_000.0),
        (5, 1.2, 1.0, 40_000.0),
        (6, 0.5, 1.0, 10_000.0),
    ];
    for (n, soda, salt, cap) in expect {
        let m = config.slot(n).unwrap().market.clone().unwrap();
        assert_eq!(
            (
                m.soda_ash_demand_multiplier,
                m.salt_demand_multiplier,
                m.export_freight_silver_per_kg,
                m.export_monthly_cap_kg
            ),
            (soda, salt, None, cap),
            "slot {n}"
        );
    }
    // Slot 1 must equal the founding economy (SX1 merchant, BAL2 market).
    let text = include_str!("../../../../data/planet/planet.toml").replacen(
        "export_monthly_cap_kg = 20000.0",
        "export_monthly_cap_kg = 30000.0",
        1,
    );
    assert!(PlanetConfig::from_toml(&text).is_err());
    // An older save's fixed freight still reads (and is not used).
    let text = include_str!("../../../../data/planet/planet.toml").replacen(
        "export_monthly_cap_kg = 20000.0",
        "export_freight_silver_per_kg = 2.0\nexport_monthly_cap_kg = 20000.0",
        1,
    );
    let old = PlanetConfig::from_toml(&text).unwrap();
    assert_eq!(
        old.slot(1)
            .unwrap()
            .market
            .as_ref()
            .unwrap()
            .export_freight_silver_per_kg,
        Some(2.0)
    );
}

/// BAL6 P9 (BAL5 case B, BAL5.md 2.2): the merchant's freight is the road
/// freight to the nearest seaport (T1a rate: 16.308 silver/(t km), sacks at
/// 85 %) plus 1,000 km of sea beyond the port (0.72 silver/kg per 600 km).
#[test]
fn merchant_freight_follows_the_routes_to_the_nearest_seaport() {
    let config = PlanetConfig::bundled().unwrap();
    let catalog = chemifacta_logistics::Catalog::bundled().unwrap();
    let expect = [
        (1, 2, vec![1, 2], 460, 8.826),
        (2, 2, vec![2], 0, 0.0),
        (3, 2, vec![3, 2], 720, 13.814),
        (4, 2, vec![4, 1, 2], 990, 18.995),
        (5, 5, vec![5], 0, 0.0),
        (6, 2, vec![6, 1, 2], 1380, 26.478),
    ];
    for (n, port, path, km, road) in expect {
        let f = InterRegionNetwork::export_freight(&config, &catalog, n).unwrap();
        assert_eq!(
            (f.port, f.path.clone(), f.road_km),
            (port, path, km),
            "region {n}"
        );
        assert!((f.road_per_kg - road).abs() < 1e-9, "region {n}: {f:?}");
        assert!((f.sea_per_kg - 1.2).abs() < 1e-9, "region {n}: {f:?}");
        assert!(
            (f.freight_per_kg - road - 1.2).abs() < 1e-9,
            "region {n}: {f:?}"
        );
    }
    // The founding city's merchant (data/economy/exports.toml) carries the
    // same figure; its price 9 - 10.026 - 1 is below zero: it does not buy.
    let founding = chemifacta_economy::ExportSettings::bundled().unwrap();
    let soda = founding
        .products
        .iter()
        .find(|p| p.component == "Na2CO3")
        .unwrap();
    let home = InterRegionNetwork::export_freight(&config, &catalog, HOME_REGION).unwrap();
    assert!((soda.remote_freight_per_kg - home.freight_per_kg).abs() < 1e-9);
    assert!((soda.price_per_kg() - (70.74 - 10.026 - 1.0)).abs() < 1e-9);
    // A port city's merchant buys at 70.74 - 1.2 - 1 = 68.54 (BAL7b).
    let mut world = planet(SEED);
    open(&mut world, 2, BaseKind::FactorySite);
    let settings = world.city_market_settings(2).unwrap();
    let port = settings
        .exports
        .products
        .iter()
        .find(|p| p.component == "Na2CO3")
        .unwrap();
    assert!((port.price_per_kg() - 68.54).abs() < 1e-9);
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
    // Nor the ECON1b soda-ash model, the ACID2d fertilizer market or the
    // ECON2b merchant chemical markets (W2 saves predate all three).
    economy["config"]["market"]
        .as_object_mut()
        .unwrap()
        .remove("residual");
    economy["config"]["market"]
        .as_object_mut()
        .unwrap()
        .remove("fertilizer");
    for state in ["state", "base"] {
        if let Some(market) = economy
            .get_mut(state)
            .and_then(|s| s.get_mut("market"))
            .and_then(Value::as_object_mut)
        {
            market.remove("residual");
            market.remove("fertilizer");
            market.remove("chemicals");
        }
    }
    // A snapshot market now equal to the current one is written as shared.
    let current = economy["state"]["market"].clone();
    if let Some(base) = economy.get_mut("base").and_then(Value::as_object_mut)
        && base.get("market") == Some(&current)
    {
        base.remove("market");
        let order = [
            "generator",
            "pending_sales",
            "market",
            "exports",
            "loans",
            "cities",
        ];
        let same = base
            .entry("same")
            .or_insert_with(|| Value::Array(vec![]))
            .as_array_mut()
            .unwrap();
        same.push(Value::from("market"));
        same.sort_by_key(|f| order.iter().position(|o| f == o));
    }
    economy["commands"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["action"] != "open_city_market" && c["action"] != "adopt_chemical_markets");
    let old = serde_json::to_vec(&save).unwrap();
    let mut loaded = World::load_json(&old).unwrap();
    assert!(!loaded.economy().has_city_market(2));
    assert!(loaded.config().slot(2).unwrap().market.is_none());
    assert!(loaded.economy().residual_market_pending());
    assert!(loaded.economy().chemical_markets_pending());
    // The bundled slot values open the port's market on the next day, and
    // the soda-ash model starts with it (ECON1b), as do the merchant
    // chemical markets (ECON2b).
    loaded.advance_day().unwrap();
    assert!(loaded.economy().has_city_market(2));
    assert!(!loaded.economy().residual_market_pending());
    assert!(loaded.economy().chemical_markets_started());
    assert!(
        soda(&loaded.economy().market_view_in(2).unwrap())
            .incumbent_supply_previous_day_kg
            .is_some()
    );
    // (BAL7b / BAL6 P9: at the routes' freight, 70.74 - 1.2 - 1.)
    assert!(
        (loaded.economy().export_view_in(2).unwrap()[0].export_price_per_kg - 68.54).abs() < 1e-12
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

/// SALT1b-4 (rules 1-4): each city merchant sells the cheapest delivered
/// traditional boiled salt `c(s) + f_local(s) + f_planet(s -> r)` across the
/// planet's salt-producing regions (with the source region's composition,
/// except region 6 which keeps its local raked crust at region 1's delivered
/// price cap); each city's market and demand-driven salt orders use that
/// city's merchant salt price per kg of halite as their reference price.
#[test]
fn merchant_salt_prices_and_city_salt_markets_follow_traditional_salt_cost_and_freight() {
    use chemifacta_economy::regional::{
        CRUST_SALT_PROVENANCE, LocalTraditionalSalt, MERCHANT_SALT_PROVENANCE,
        local_traditional_salt,
    };
    let mut world = planet(SEED);
    for r in 2..=6 {
        open(&mut world, r, BaseKind::FactorySite);
    }
    let s1 = world.merchant_prices(1).unwrap().salt.unwrap();
    let s2 = world.merchant_prices(2).unwrap().salt.unwrap();
    let expected_sources = [1, 2, 1, 1, 2, 1];
    for (idx, region) in (1..=6).enumerate() {
        let salt = world.merchant_prices(region).unwrap().salt.unwrap();
        assert_eq!(
            salt.source_region,
            Some(expected_sources[idx]),
            "region {region}"
        );
        assert!(
            (salt.production_silver_per_kg
                + salt.local_freight_silver_per_kg
                + salt.interregion_freight_silver_per_kg
                - salt.silver_per_kg)
                .abs()
                < 1e-12,
            "region {region}: {salt:?}"
        );
        if region == 6 {
            assert_eq!(salt.provenance, CRUST_SALT_PROVENANCE);
            let r6 = world.config().generate_region(SEED, 6).unwrap();
            let Some(LocalTraditionalSalt::Crust(crust)) = local_traditional_salt(&r6).unwrap()
            else {
                panic!("expected crust in region 6");
            };
            assert_eq!(salt.template, crust);
        } else {
            assert_eq!(salt.provenance, MERCHANT_SALT_PROVENANCE);
            let source_template = if expected_sources[idx] == 1 {
                &s1.template
            } else {
                &s2.template
            };
            assert_eq!(&salt.template, source_template, "region {region}");
        }
        if region >= 2 {
            let settings = world.city_market_settings(region).unwrap();
            let halite_price = salt.halite_silver_per_kg().unwrap();
            assert_eq!(settings.salt_price_per_kg, Some(halite_price));
            let scale = chemifacta_economy::EconomyConfig::bundled()
                .unwrap()
                .market
                .unwrap()
                .price_scale();
            let view = world
                .economy()
                .market_view_in(region)
                .unwrap()
                .into_iter()
                .find(|v| v.component == "NaCl")
                .unwrap();
            assert!((view.marginal_price_per_kg - halite_price * scale).abs() < 1e-9);
        }
    }
    // Region 3's own lake salt is much more expensive than importing from region 1.
    let r3 = world.config().generate_region(SEED, 3).unwrap();
    let Some(LocalTraditionalSalt::Boiled(local_r3)) = local_traditional_salt(&r3).unwrap() else {
        panic!("expected boiled salt in region 3");
    };
    let s3 = world.merchant_prices(3).unwrap().salt.unwrap();
    assert!(s3.silver_per_kg < local_r3.silver_per_kg * 0.5);
    // Region 5 imports from region 2 by sea (0.72 silver/kg), cheaper than from region 1.
    let s5 = world.merchant_prices(5).unwrap().salt.unwrap();
    assert!((s5.interregion_freight_silver_per_kg - 0.72).abs() < 1e-9);
}

#[test]
fn f2_sulfuric_acid_prices_follow_sulfur_pyrite_regions_and_legacy_saves_load() {
    let mut world = planet(SEED);
    open(&mut world, 2, BaseKind::FactorySite);
    open(&mut world, 3, BaseKind::FactorySite);
    survey(&mut world, 2);
    // R1, R3, R4 have native sulfur or pyrite; R2, R5, R6 pay F2 freight.
    let config = world.config().clone();
    let catalog = chemifacta_logistics::Catalog::bundled().unwrap();
    let sources = [1_u32, 3, 4];
    for r in 1..=6_u32 {
        let prices = world.merchant_prices(r).unwrap();
        let expected_freight = sources
            .iter()
            .map(|&s| {
                if s == r {
                    0.0
                } else {
                    InterRegionNetwork::acid_freight(&config, &catalog, s, r)
                        .unwrap()
                        .freight_per_kg
                }
            })
            .min_by(f64::total_cmp)
            .unwrap();
        assert!(
            (prices.sulfuric_acid_per_kg - (84.56 + expected_freight)).abs() < 1e-9,
            "region {r}: got {}",
            prices.sulfuric_acid_per_kg
        );
        if sources.contains(&r) {
            assert!((prices.sulfuric_acid_per_kg - 84.56).abs() < 1e-9);
        } else {
            assert!(prices.sulfuric_acid_per_kg > 84.56);
        }
    }
    let p2 = world.merchant_prices(2).unwrap().sulfuric_acid_per_kg;
    assert_eq!(
        world
            .city_market_settings(2)
            .unwrap()
            .sulfuric_acid_price_per_kg,
        Some(p2)
    );
    let scale = chemifacta_economy::EconomyConfig::bundled()
        .unwrap()
        .market
        .unwrap()
        .price_scale();
    let acid_market = world
        .economy()
        .market_view_in(2)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "H2SO4")
        .unwrap();
    // ECON2b: the city's acid sales start from the merchant market's
    // reference price with the same freight (30.75 + F2).
    let freight = world
        .merchant_prices(2)
        .unwrap()
        .sulfuric_acid_freight_per_kg;
    assert!((p2 - 84.56 - freight).abs() < 1e-9);
    assert!((acid_market.marginal_price_per_kg - (30.75 + freight)).abs() < 1e-9);

    // Building a sulfate factory in region 2 via the UI path (`!dissolved_salt`)
    // preserves `sulfuric_acid_per_kg` on its H2SO4 feed.
    let site = city_node(&world, 2);
    let fid = world
        .build_factory_purification_with_salt(
            2,
            site,
            SodaRoute::Leblanc,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.25,
            None,
            None,
            false,
        )
        .unwrap();
    let feed_price = world
        .region(2)
        .unwrap()
        .industry()
        .factories()
        .get(&fid)
        .unwrap()
        .feeds
        .iter()
        .find(|f| f.material == chemifacta_industry::Material::SulfuricAcid)
        .and_then(|f| f.silver_per_kg);
    // ECON2b: the feed keeps the mean price quoted at the works' own daily
    // quantity (between the bell makers and green vitriol, with freight).
    let quoted = feed_price.unwrap();
    assert!((30.75 + freight..=p2 + 1e-9).contains(&quoted), "{quoted}");

    // Legacy save compatibility (no version bump):
    // 1) A pre-BAL7b `CityMarketSettings` JSON without `sulfuric_acid_price_per_kg`
    //    deserializes cleanly, re-serializes without that key, and falls back
    //    to `config.market_prices`.
    let mut settings_json = serde_json::to_value(world.city_market_settings(2).unwrap()).unwrap();
    settings_json
        .as_object_mut()
        .unwrap()
        .remove("sulfuric_acid_price_per_kg");
    let legacy_settings: chemifacta_economy::CityMarketSettings =
        serde_json::from_value(settings_json).unwrap();
    assert_eq!(legacy_settings.sulfuric_acid_price_per_kg, None);
    let mut legacy_econ = chemifacta_economy::Economy::new(SEED).unwrap();
    legacy_econ.open_city_market(2, legacy_settings).unwrap();
    let econ_bytes = serde_json::to_vec(&legacy_econ).unwrap();
    let loaded_econ: chemifacta_economy::Economy = serde_json::from_slice(&econ_bytes).unwrap();
    let acid_after = loaded_econ
        .market_view_in(2)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "H2SO4")
        .unwrap();
    assert!((acid_after.marginal_price_per_kg - 84.56 * scale).abs() < 1e-9);
    // 2) A pre-BAL7b sulfate feed without `silver_per_kg` loads via `World::load_json`.
    let mut save: Value = serde_json::from_slice(&world.save_json().unwrap()).unwrap();
    for reg in save["regions"].as_array_mut().unwrap() {
        if reg["number"] == 2 {
            let f = reg["runtime"]["runtime"]["factories"]
                .as_object_mut()
                .unwrap()
                .get_mut(&fid.to_string())
                .unwrap();
            for feed in f["feeds"].as_array_mut().unwrap() {
                if feed["material"] == "SulfuricAcid" {
                    feed.as_object_mut().unwrap().remove("silver_per_kg");
                }
            }
        }
    }
    let old_world = World::load_json(&serde_json::to_vec(&save).unwrap()).unwrap();
    assert!(old_world.region(2).is_ok());
}
