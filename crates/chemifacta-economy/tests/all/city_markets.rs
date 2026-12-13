//! W3 city markets of planet regions 2.. : own demand, price pressure and
//! merchant caps; orders delivered only in their city's region; the founding
//! region's market, merchant and orders are unchanged by any city market.
use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::{
    CityMarketSettings, DemandMultiplier, Economy, EconomyError, ExportSettings, OrderState,
};
use chemifacta_lab::{ChemicalAmount, Phase, Vessel, VesselSpec};

fn lot(formula: &str, kg: f64) -> Vessel {
    let elements = ElementTable::builtin().unwrap();
    let mut lot = Vessel::empty(VesselSpec::beaker(1e6));
    lot.inventory.push(ChemicalAmount {
        formula: formula.into(),
        phase: Phase::Solid,
        mol: kg
            / Formula::parse(formula, &elements)
                .unwrap()
                .molar_mass(&elements)
                .unwrap()
                .0,
    });
    lot
}

/// The design table's port town (provisional): soda ×2.0, salt ×1.5,
/// freight out of the region 1.2 silver/kg (BAL6 P9: 1,000 km of sea beyond
/// the port), 60 t a month.
pub(crate) fn port(population: u64, cap_kg: f64) -> CityMarketSettings {
    let mut exports = ExportSettings::bundled().unwrap();
    exports.products[0].remote_freight_per_kg = 1.2;
    exports.products[0].monthly_cap_kg = cap_kg;
    CityMarketSettings {
        population,
        demand_multipliers: vec![
            DemandMultiplier {
                component: "NaCl".into(),
                multiplier: 1.5,
            },
            DemandMultiplier {
                component: "Na2CO3".into(),
                multiplier: 2.0,
            },
        ],
        exports,
        maximum_active_orders: None,
        salt_price_per_kg: None,
        sulfuric_acid_price_per_kg: None,
    }
}

fn soda_view(views: &[chemifacta_economy::MarketView]) -> &chemifacta_economy::MarketView {
    views.iter().find(|v| v.component == "Na2CO3").unwrap()
}

#[test]
fn a_city_has_its_own_demand_price_pressure_and_merchant() {
    let mut e = Economy::new(42).unwrap();
    e.open_city_market(2, port(42_000, 60_000.0)).unwrap();
    assert!(e.has_city_market(1) && e.has_city_market(2) && !e.has_city_market(3));
    let city = e.market_view_in(2).unwrap();
    assert_eq!(soda_view(&city).population, 42_000);
    assert_eq!(
        soda_view(&city).demand_kg_per_day,
        42_000.0 * 0.41 * 2.0 / 365.0
    );
    let salt = city.iter().find(|v| v.component == "NaCl").unwrap();
    assert_eq!(salt.demand_kg_per_day, 42_000.0 * 11.3 * 1.5 / 365.0);
    // Same lot, same buyer assay: the larger city demand pays more.
    let product = lot("Na2CO3", 400.0);
    let home = e.market_quote("Na2CO3", &product).unwrap();
    let away = e.market_quote_in(2, "Na2CO3", &product).unwrap();
    assert_eq!(home.mass_kg, away.mass_kg);
    assert_eq!(home.base_price_per_kg, away.base_price_per_kg);
    assert!(away.demand_price_coefficient > home.demand_price_coefficient);
    assert!(away.amount > home.amount);
    // Selling in the city lowers only the city's price.
    let home_market = e.market_view();
    e.sell_to_market_in(2, "Na2CO3", &product, 1).unwrap();
    assert_eq!(e.market_view(), home_market);
    let after = e.market_view_in(2).unwrap();
    assert!(soda_view(&after).marginal_price_per_kg < soda_view(&city).marginal_price_per_kg);
    assert_eq!(
        soda_view(&after).supplied_today_kg,
        away.mass_kg.value * away.quality_coefficient
    );
    assert!(e.market_quote_in(2, "Na2CO3", &product).unwrap().amount < away.amount);
    // The city merchant: 70.74 − 1.2 − 1 = 68.54 silver/kg, its own 60 t a month (BAL7b).
    let merchant = e.export_view_in(2).unwrap().remove(0);
    assert!((merchant.export_price_per_kg - 68.54).abs() < 1e-12);
    assert_eq!(merchant.monthly_cap_kg, 60_000.0);
    // BAL7b / BAL6 P9: the founding (inland) city's merchant buys at 70.74 - 10.026 - 1.
    assert!((e.export_view()[0].export_price_per_kg - (70.74 - 10.026 - 1.0)).abs() < 1e-12);
    let home_exports = e.export_view();
    let sale = e.sell_to_export_in(2, "Na2CO3", &product, 2).unwrap();
    // ECON1b: the mean remote price over the lot, below the first kilogram's.
    assert!(sale.quote.base_price_per_kg < merchant.export_price_per_kg);
    let sold = sale.quote.mass_kg.value * sale.quote.quality_coefficient;
    assert_eq!(
        e.export_view_in(2).unwrap()[0].committed_this_month_kg,
        sold
    );
    // Every port sells to the same remote market: the founding merchant's
    // price fell by the same remote price; its month is its own.
    let home_after = e.export_view().remove(0);
    let port_after = e.export_view_in(2).unwrap().remove(0);
    assert_eq!(
        home_after.remote_price_per_kg,
        port_after.remote_price_per_kg
    );
    assert!(home_after.export_price_per_kg < home_exports[0].export_price_per_kg);
    assert_eq!(home_after.committed_this_month_kg, 0.0);
    assert_eq!(home_after.remote_supplied_today_kg, Some(sold));
    // Without a market, a region cannot be sold to.
    assert!(e.market_quote_in(3, "Na2CO3", &product).is_err());
}

#[test]
fn merchant_caps_are_independent_and_a_refusal_changes_nothing() {
    let mut e = Economy::new(42).unwrap();
    let product = lot("Na2CO3", 100.0);
    let measured = {
        let q = e.market_quote("Na2CO3", &product).unwrap();
        q.mass_kg.value * q.quality_coefficient
    };
    e.open_city_market(2, port(42_000, measured * 1.5)).unwrap();
    e.sell_to_export_in(2, "Na2CO3", &product, 1).unwrap();
    let before = serde_json::to_vec(&e).unwrap();
    assert!(matches!(
        e.sell_to_export_in(2, "Na2CO3", &product, 1),
        Err(EconomyError::ExportCapacity { .. })
    ));
    assert_eq!(serde_json::to_vec(&e).unwrap(), before);
    // The founding region's merchant still has its whole month unaffected by
    // city 2's cap exhaustion, and accepts its own export lot (BAL7b).
    assert_eq!(e.export_view()[0].committed_this_month_kg, 0.0);
    assert_eq!(e.export_view()[0].monthly_cap_kg, 20_000.0);
    e.sell_to_export_with_transport_days("Na2CO3", &product, 1)
        .unwrap();
    assert!(e.export_view()[0].committed_this_month_kg > 0.0);
    // Refusal of a merchant whose freight eats the remote price leaves state untouched.
    let mut zero_export = port(42_000, 20_000.0).exports;
    zero_export.products[0].remote_freight_per_kg = 75.0;
    e.set_export_settings(zero_export).unwrap();
    let before_zero = serde_json::to_vec(&e).unwrap();
    assert!(matches!(
        e.sell_to_export_with_transport_days("Na2CO3", &product, 1),
        Err(EconomyError::ExportNotBought { .. })
    ));
    assert_eq!(serde_json::to_vec(&e).unwrap(), before_zero);
    // Every merchant renews on the same month boundary (day 31).
    while e.day() < 31 {
        e.advance_day(0).unwrap();
    }
    assert_eq!(e.export_view_in(2).unwrap()[0].committed_this_month_kg, 0.0);
    e.sell_to_export_in(2, "Na2CO3", &product, 1).unwrap();
}

#[test]
fn the_founding_region_is_unchanged_by_a_city_market() {
    let run = |city: bool| {
        let mut e = Economy::new(8141).unwrap();
        e.set_market_population(43_672).unwrap();
        // BAL6 P9: a founding merchant that buys (the bundled one does not),
        // so its state is compared too.
        e.set_export_settings(port(1, 20_000.0).exports).unwrap();
        if city {
            e.open_city_market(2, port(42_000, 60_000.0)).unwrap();
        }
        let product = lot("Na2CO3", 500.0);
        for day in 0..45 {
            if day % 3 == 0 {
                e.sell_to_market_with_transport_days("Na2CO3", &product, 1)
                    .unwrap();
                e.sell_to_export_with_transport_days("Na2CO3", &lot("Na2CO3", 50.0), 2)
                    .unwrap();
            }
            if city && day % 4 == 0 {
                e.sell_to_market_in(2, "Na2CO3", &product, 1).unwrap();
            }
            e.advance_day(0).unwrap();
        }
        e
    };
    let alone = run(false);
    let with_city = run(true);
    assert_eq!(alone.market_view(), with_city.market_view());
    assert_eq!(alone.export_view(), with_city.export_view());
    let home_orders = |e: &Economy| {
        e.player_view()
            .orders
            .into_iter()
            .filter(|o| o.region == 1)
            .collect::<Vec<_>>()
    };
    assert_eq!(home_orders(&alone), home_orders(&with_city));
    assert!(home_orders(&alone).len() > 2, "demand orders were raised");
    // The city raised its own orders, numbered by its region.
    let city_orders: Vec<_> = with_city
        .player_view()
        .orders
        .into_iter()
        .filter(|o| o.region == 2)
        .collect();
    assert!(!city_orders.is_empty());
    for order in &city_orders {
        assert!(order.id.ends_with("-r2"));
        assert!(order.client.starts_with("地域2の"));
    }
    // Without any city, the archive has no W3 fields at all.
    let bytes = String::from_utf8(serde_json::to_vec(&alone).unwrap()).unwrap();
    assert!(!bytes.contains("\"cities\"") && !bytes.contains("\"region\":"));
}

#[test]
fn an_order_is_delivered_only_in_its_city_region() {
    let mut e = Economy::new(42).unwrap();
    e.open_city_market(2, port(42_000, 60_000.0)).unwrap();
    while e.day() < 15 {
        e.advance_day(0).unwrap();
    }
    let order = e
        .player_view()
        .orders
        .into_iter()
        .find(|o| o.region == 2)
        .expect("the port's unmet demand raised an order on day 15");
    e.accept_order(&order.id).unwrap();
    let delivery = lot(&order.component, order.minimum_mass_kg * 1.2);
    let before = serde_json::to_vec(&e).unwrap();
    assert!(matches!(
        e.submit_order_in(&order.id, &delivery, 1),
        Err(EconomyError::OrderRegion {
            order_region: 2,
            region: 1,
            ..
        })
    ));
    assert!(matches!(
        e.submit_order(&order.id, &delivery),
        Err(EconomyError::OrderRegion {
            order_region: 2,
            region: 1,
            ..
        })
    ));
    assert_eq!(serde_json::to_vec(&e).unwrap(), before);
    let report = e.submit_order_in(&order.id, &delivery, 2).unwrap();
    assert!(report.consume_submission, "{report:?}");
    let delivered = e
        .player_view()
        .orders
        .into_iter()
        .find(|o| o.id == order.id)
        .unwrap();
    assert_eq!(delivered.state, OrderState::Delivered);
    // The delivery is supply in the port's market, not in the founding one.
    let supplied = e
        .market_view_in(2)
        .unwrap()
        .into_iter()
        .find(|v| v.component == order.component)
        .unwrap()
        .supplied_today_kg;
    assert!(supplied > 0.0);
    assert!(e.market_view().iter().all(|v| v.supplied_today_kg == 0.0));
    // A founding-region order refuses a lot from the port.
    e.accept_order("soda_ash").unwrap();
    assert!(matches!(
        e.submit_order_in("soda_ash", &lot("Na2CO3", 300.0), 2),
        Err(EconomyError::OrderRegion {
            order_region: 1,
            region: 2,
            ..
        })
    ));
}

#[test]
fn open_orders_are_capped_per_city() {
    let mut e = Economy::new(7).unwrap();
    e.open_city_market(2, port(42_000, 60_000.0)).unwrap();
    for _ in 0..200 {
        e.advance_day(0).unwrap();
        for city in [1, 2] {
            let open = e
                .player_view()
                .orders
                .into_iter()
                .filter(|o| {
                    o.region == city
                        && matches!(o.state, OrderState::Offered | OrderState::Accepted)
                })
                .count();
            assert!(open <= 6, "city {city} has {open} open orders");
        }
    }
    let city = e
        .player_view()
        .orders
        .into_iter()
        .filter(|o| o.region == 2)
        .count();
    assert_eq!(city, 6, "the port fills its own six places");
}

/// W4.1: a city's own cap (provisional) bounds only that city's open
/// orders; the founding region's orders are those of the uncapped economy.
#[test]
fn a_city_cap_bounds_only_its_own_orders() {
    let open_in = |e: &Economy, city: u32| {
        e.player_view()
            .orders
            .into_iter()
            .filter(|o| {
                o.region == city && matches!(o.state, OrderState::Offered | OrderState::Accepted)
            })
            .count()
    };
    let home = |e: &Economy| {
        e.player_view()
            .orders
            .into_iter()
            .filter(|o| o.region == 1)
            .collect::<Vec<_>>()
    };
    let mut wide = Economy::new(7).unwrap();
    wide.open_city_market(2, port(42_000, 60_000.0)).unwrap();
    let mut capped = Economy::new(7).unwrap();
    let three = CityMarketSettings {
        maximum_active_orders: Some(3),
        ..port(42_000, 60_000.0)
    };
    capped.open_city_market(2, three.clone()).unwrap();
    let mut most = 0;
    for _ in 0..200 {
        wide.advance_day(0).unwrap();
        capped.advance_day(0).unwrap();
        assert!(open_in(&capped, 2) <= 3);
        most = most.max(open_in(&capped, 2));
        assert_eq!(home(&capped), home(&wide));
        assert_eq!(capped.market_view(), wide.market_view());
    }
    assert_eq!(most, 3, "the port fills its three places");
    assert_eq!(open_in(&wide, 2), 6);
    // The cap is part of the replayed opening; a tampered cap is rejected.
    let bytes = serde_json::to_vec(&capped).unwrap();
    let restored: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_vec(&restored).unwrap(), bytes);
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("\"maximum_active_orders\":3"));
    let tampered = text.replacen(
        "\"maximum_active_orders\":3",
        "\"maximum_active_orders\":4",
        1,
    );
    assert!(serde_json::from_str::<Economy>(&tampered).is_err());
    // A city without the field (opened before W4.1) writes no field.
    let wide: serde_json::Value = serde_json::to_value(&wide).unwrap();
    let settings = wide["state"]["cities"]["2"]["settings"]
        .as_object()
        .unwrap();
    assert!(settings.contains_key("population"));
    assert!(!settings.contains_key("maximum_active_orders"));
    for bad in [0, 21] {
        let mut e = Economy::new(7).unwrap();
        let settings = CityMarketSettings {
            maximum_active_orders: Some(bad),
            ..three.clone()
        };
        assert!(e.open_city_market(2, settings).is_err());
    }
}

#[test]
fn city_markets_replay_from_the_archive() {
    let mut e = Economy::new(42).unwrap();
    e.open_city_market(2, port(42_000, 60_000.0)).unwrap();
    e.open_city_market(3, port(28_000, 20_000.0)).unwrap();
    assert!(e.open_city_market(2, port(42_000, 60_000.0)).is_err());
    assert!(e.open_city_market(1, port(42_000, 60_000.0)).is_err());
    let product = lot("Na2CO3", 200.0);
    e.sell_to_market_in(3, "Na2CO3", &product, 2).unwrap();
    e.sell_to_export_in(2, "Na2CO3", &product, 3).unwrap();
    for _ in 0..20 {
        e.advance_day(0).unwrap();
    }
    let bytes = serde_json::to_vec(&e).unwrap();
    let restored: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_vec(&restored).unwrap(), bytes);
    assert_eq!(
        restored.market_view_in(3).unwrap(),
        e.market_view_in(3).unwrap()
    );
    // A tampered city setting is rejected by the replay check.
    let text = String::from_utf8(bytes).unwrap();
    let tampered = text.replacen("\"population\":28000", "\"population\":29000", 1);
    assert_ne!(tampered, text);
    assert!(serde_json::from_str::<Economy>(&tampered).is_err());
}
