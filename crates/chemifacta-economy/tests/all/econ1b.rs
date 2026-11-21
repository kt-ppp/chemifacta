//! ECON1b model A (docs/economy/ECON1a.md decisions 1–4, ECON1b.md): soda
//! ash in every city market and the remote market shared by every port is
//! priced by the daily residual demand against incumbent producers; salt and
//! acid keep P7; a save that began with P7 moves to the model by a replayed
//! command, from its state of that day.
use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::{
    CityMarketSettings, DemandMultiplier, Economy, EconomyConfig, EconomyError, ExportSettings,
    MarketView, OrderDefinition, SODA_ORDER_ID,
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

fn soda(views: &[MarketView]) -> &MarketView {
    views.iter().find(|v| v.component == "Na2CO3").unwrap()
}

/// A port city (W3 design table): soda ×2.0, freight 1.2 beyond the port.
fn port(population: u64) -> CityMarketSettings {
    let mut exports = ExportSettings::bundled().unwrap();
    exports.products[0].remote_freight_per_kg = 1.2;
    exports.products[0].monthly_cap_kg = 1e9;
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

/// A save written before ECON1b: the bundled settings without model A.
fn p7_economy(seed: u64) -> Economy {
    let mut config = EconomyConfig::bundled().unwrap();
    config.market.as_mut().unwrap().residual = None;
    Economy::with_config(seed, config, OrderDefinition::bundled().unwrap()).unwrap()
}

fn roundtrip(e: &Economy) -> Economy {
    let bytes = serde_json::to_vec(e).unwrap();
    let back: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_vec(&back).unwrap(), bytes);
    back
}

#[test]
fn soda_ash_clears_at_its_reference_price_and_falls_with_the_day_supply() {
    let mut e = Economy::new(42).unwrap();
    e.set_market_population(43_672).unwrap();
    let start = soda(&e.market_view()).clone();
    let d0 = 43_672.0 * 0.41 / 365.0;
    assert!((start.demand_kg_per_day - d0).abs() < 1e-12);
    // No player supply: the incumbents fill the reference demand at P0.
    assert_eq!(start.marginal_price_per_kg, 70.74);
    assert!((start.incumbent_supply_previous_day_kg.unwrap() - d0).abs() < 1e-9);
    assert_eq!(start.incumbent_utilization_previous_day, Some(0.5));
    assert_eq!(start.consumed_kg, Some(0.0));
    // A small lot is paid almost P0 (P7 paid up to ×1.738 for it).
    let small = e.market_quote("Na2CO3", &lot("Na2CO3", 0.5)).unwrap();
    assert_eq!(small.base_price_per_kg, 70.74);
    assert!(small.demand_price_coefficient < 1.0 && small.demand_price_coefficient > 0.99);
    // One day's reference demand: the mean of the curve over [0, D0].
    let day = lot("Na2CO3", d0);
    let q = e.market_quote("Na2CO3", &day).unwrap();
    assert!((0.82..0.86).contains(&q.demand_price_coefficient), "{q:?}");
    e.sell_to_market("Na2CO3", &day).unwrap();
    let after = soda(&e.market_view()).clone();
    let sold = q.mass_kg.value * q.quality_coefficient;
    assert_eq!(after.supplied_today_kg, sold);
    assert_eq!(after.consumed_kg, Some(sold));
    // The marginal price after D0 (ECON1a 5: about 0.685 P0).
    assert!((after.marginal_price_per_kg / 70.74 - 0.685).abs() < 0.005);
    // Salt and acid keep P7: the first kilogram is above the configured price.
    let salt = e.market_quote("NaCl", &lot("NaCl", 0.5)).unwrap();
    assert!(salt.demand_price_coefficient > 1.7);
    assert!(
        soda(&e.market_view())
            .incumbent_supply_previous_day_kg
            .is_some()
    );
    assert!(
        e.market_view()
            .iter()
            .filter(|v| v.component != "Na2CO3")
            .all(|v| v.incumbent_supply_previous_day_kg.is_none() && v.consumed_kg.is_none())
    );
    // The day closes: the incumbents ran at the day's last price, and the
    // buyers took the player's and the incumbents' supply at that price.
    e.advance_day(0).unwrap();
    let next = soda(&e.market_view()).clone();
    let incumbents = next.incumbent_supply_previous_day_kg.unwrap();
    assert!(incumbents < d0);
    let utilization = next.incumbent_utilization_previous_day.unwrap();
    assert!((incumbents - utilization * 2.0 * d0).abs() < 1e-9);
    let x = after.marginal_price_per_kg / 70.74;
    let buyers = d0 / x.sqrt();
    assert!((buyers - (sold + incumbents)).abs() < 1e-9 * buyers);
    // A new day starts from P0 again (the residual demand is daily).
    assert_eq!(next.marginal_price_per_kg, 70.74);
    assert_eq!(next.supplied_previous_day_kg, sold);
    e.validate().unwrap();
}

#[test]
fn the_same_total_in_the_same_order_is_paid_the_same_up_to_rounding() {
    let make = || {
        let mut e = Economy::new(7).unwrap();
        e.set_market_population(43_672).unwrap();
        e.open_city_market(2, port(42_000)).unwrap();
        e
    };
    for (region, export) in [(1, false), (2, false), (2, true)] {
        let mut whole = make();
        let mut split = make();
        let total = 120.0;
        let sell = |e: &mut Economy, kg: f64| {
            if export {
                e.sell_to_export_in(region, "Na2CO3", &lot("Na2CO3", kg), 0)
            } else {
                e.sell_to_market_in(region, "Na2CO3", &lot("Na2CO3", kg), 0)
            }
            .unwrap()
            .quote
        };
        let one = sell(&mut whole, total);
        let mut sum = 0;
        let mut quantity = 0.0;
        for _ in 0..6 {
            let q = sell(&mut split, total / 6.0);
            sum += q.amount;
            quantity += q.mass_kg.value * q.quality_coefficient;
        }
        let single = one.mass_kg.value * one.quality_coefficient;
        // The buyer's weighing resolution (1e-5 kg a lot) and the whole
        // silver of each lot are the only differences.
        assert!(
            (quantity - single).abs() < 6.0 * 2e-5,
            "{quantity} {single}"
        );
        let amount = one.amount as i64;
        assert!(
            (sum as i64 - amount).abs() <= 7,
            "region {region} export {export}: {sum} vs {amount}"
        );
        assert_eq!(whole.funds(), split.funds() + amount as u64 - sum);
    }
}

#[test]
fn every_port_sells_to_one_remote_market_and_the_merchant_refuses_a_loss() {
    let mut e = Economy::new(42).unwrap();
    e.open_city_market(2, port(42_000)).unwrap();
    e.open_city_market(5, port(30_000)).unwrap();
    let remote = e.remote_market_view("Na2CO3").unwrap();
    assert!((remote.demand_kg_per_day - 500_000.0 / 365.0).abs() < 1e-9);
    assert_eq!(remote.price_coefficient, 1.0);
    assert!((remote.incumbent_supply_previous_day_kg - remote.demand_kg_per_day).abs() < 1e-9);
    let first = e
        .export_quote_in(5, "Na2CO3", &lot("Na2CO3", 300.0))
        .unwrap();
    e.sell_to_export_in(2, "Na2CO3", &lot("Na2CO3", 300.0), 3)
        .unwrap();
    // Port 2's lot lowered port 5's price; the months stay their own.
    let second = e
        .export_quote_in(5, "Na2CO3", &lot("Na2CO3", 300.0))
        .unwrap();
    assert!(second.base_price_per_kg < first.base_price_per_kg);
    assert_eq!(e.export_view_in(5).unwrap()[0].committed_this_month_kg, 0.0);
    let remote = e.remote_market_view("Na2CO3").unwrap();
    assert!(remote.price_coefficient < 1.0);
    assert_eq!(remote.supplied_today_kg, remote.consumed_kg);
    // A lot so large that the remote price at its end no longer covers the
    // freight and margin is refused, with nothing changed (BAL6 P9's error).
    let before = serde_json::to_vec(&e).unwrap();
    let refused = e.export_quote_in(2, "Na2CO3", &lot("Na2CO3", 200_000.0));
    match refused {
        Err(EconomyError::ExportNotBought {
            export_price_per_kg,
            ..
        }) => assert!(export_price_per_kg <= 0.0),
        other => panic!("{other:?}"),
    }
    assert!(
        e.sell_to_export_in(2, "Na2CO3", &lot("Na2CO3", 200_000.0), 3)
            .is_err()
    );
    assert_eq!(serde_json::to_vec(&e).unwrap(), before);
    // The next day the remote market starts again from its reference price.
    e.advance_day(0).unwrap();
    let remote = e.remote_market_view("Na2CO3").unwrap();
    assert_eq!(remote.price_coefficient, 1.0);
    assert!(remote.supplied_previous_day_kg > 0.0);
    assert!(remote.incumbent_supply_previous_day_kg < remote.demand_kg_per_day);
    assert_eq!(
        e.export_view_in(2).unwrap()[0].export_price_per_kg,
        70.74 - 1.2 - 1.0
    );
    roundtrip(&e).validate().unwrap();
}

#[test]
fn what_the_player_supplies_is_recorded_as_the_buyers_consumption() {
    let mut e = Economy::new(42).unwrap();
    e.open_city_market(2, port(42_000)).unwrap();
    let mut city = 0.0;
    let mut home = 0.0;
    let mut remote = 0.0;
    for day in 0..12 {
        let q = e
            .sell_to_market_in(2, "Na2CO3", &lot("Na2CO3", 40.0 + f64::from(day)), 1)
            .unwrap()
            .quote;
        city += q.mass_kg.value * q.quality_coefficient;
        let q = e
            .sell_to_market("Na2CO3", &lot("Na2CO3", 10.0))
            .unwrap()
            .quote;
        home += q.mass_kg.value * q.quality_coefficient;
        let q = e
            .sell_to_export_in(2, "Na2CO3", &lot("Na2CO3", 25.0), 2)
            .unwrap()
            .quote;
        remote += q.mass_kg.value * q.quality_coefficient;
        e.advance_day(0).unwrap();
    }
    // The initial soda-ash order's delivery is consumed by the founding city.
    e.accept_order(SODA_ORDER_ID).unwrap();
    let minimum = e
        .player_view()
        .orders
        .into_iter()
        .find(|o| o.id == SODA_ORDER_ID)
        .unwrap()
        .minimum_mass_kg;
    let report = e
        .submit_order(SODA_ORDER_ID, &lot("Na2CO3", minimum * 1.01))
        .unwrap();
    assert!(report.inspection.passed);
    home += report.inspection.mass_kg.value.max(0.0)
        * report.inspection.nacl_mass_fraction.value.clamp(0.0, 1.0);
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9 * a.max(1.0);
    assert!(close(
        soda(&e.market_view_in(2).unwrap()).consumed_kg.unwrap(),
        city
    ));
    assert!(close(soda(&e.market_view()).consumed_kg.unwrap(), home));
    assert!(close(
        e.remote_market_view("Na2CO3").unwrap().consumed_kg,
        remote
    ));
    roundtrip(&e).validate().unwrap();
}

#[test]
fn a_p7_save_moves_to_the_model_from_its_state_by_a_replayed_command() {
    let run = || {
        let mut e = p7_economy(8141);
        e.set_market_population(43_672).unwrap();
        e.open_city_market(2, port(42_000)).unwrap();
        assert!(e.remote_market_view("Na2CO3").is_none());
        // P7: a small lot of soda ash is paid ×1.738 of the configured price.
        let p7 = e.market_quote("Na2CO3", &lot("Na2CO3", 0.5)).unwrap();
        assert!(p7.demand_price_coefficient > 1.7);
        for _ in 0..3 {
            e.sell_to_market("Na2CO3", &lot("Na2CO3", 30.0)).unwrap();
            e.sell_to_market_in(2, "Na2CO3", &lot("Na2CO3", 60.0), 1)
                .unwrap();
            e.advance_day(0).unwrap();
        }
        let p7_export = e.export_view_in(2).unwrap().remove(0);
        assert_eq!(p7_export.remote_supplied_today_kg, None);
        e.sell_to_market("Na2CO3", &lot("Na2CO3", 20.0)).unwrap();
        let before = soda(&e.market_view()).clone();
        assert!(e.residual_market_pending());
        assert!(e.ensure_residual_market().unwrap());
        assert!(!e.residual_market_pending() && !e.ensure_residual_market().unwrap());
        // Today's and the previous day's supply carry over.
        let after = soda(&e.market_view()).clone();
        assert_eq!(after.supplied_today_kg, before.supplied_today_kg);
        assert_eq!(
            after.supplied_previous_day_kg,
            before.supplied_previous_day_kg
        );
        assert_eq!(after.consumed_kg, Some(0.0));
        // The incumbents' previous day follows the previous day's supply
        // (30 kg) on the new curve: below their equilibrium output.
        let d0 = after.demand_kg_per_day;
        let incumbents = after.incumbent_supply_previous_day_kg.unwrap();
        assert!(incumbents < d0 && incumbents > 0.4 * d0);
        // Priced by the model from now on, the day's supply included.
        assert!(after.marginal_price_per_kg < 70.74);
        let city = soda(&e.market_view_in(2).unwrap()).clone();
        assert!(city.incumbent_supply_previous_day_kg.is_some());
        assert_eq!(
            e.remote_market_view("Na2CO3").unwrap().supplied_today_kg,
            0.0
        );
        e.sell_to_export_in(2, "Na2CO3", &lot("Na2CO3", 50.0), 2)
            .unwrap();
        e.advance_day(0).unwrap();
        e
    };
    let a = run();
    let b = run();
    // Deterministic, and the archive replays through the command.
    assert_eq!(
        serde_json::to_vec(&a).unwrap(),
        serde_json::to_vec(&b).unwrap()
    );
    let back = roundtrip(&a);
    back.validate().unwrap();
    assert_eq!(back, a);
    let text = String::from_utf8(serde_json::to_vec(&a).unwrap()).unwrap();
    assert!(text.contains("\"action\":\"adopt_residual_market\""));
    // A tampered model state fails the replay.
    let mut saved = serde_json::to_value(&a).unwrap();
    saved["state"]["market"]["residual"]["remote"]["previous_day_kg"] = serde_json::json!(1.0);
    assert!(serde_json::from_value::<Economy>(saved).is_err());
    // A new game starts with the model and never needs the command.
    let mut new = Economy::new(8141).unwrap();
    assert!(!new.residual_market_pending() && !new.ensure_residual_market().unwrap());
    // A configuration without the demand model has nothing to move.
    let mut config = EconomyConfig::bundled().unwrap();
    config.market = None;
    let mut fixed = Economy::with_config(1, config, OrderDefinition::bundled().unwrap()).unwrap();
    assert!(!fixed.ensure_residual_market().unwrap());
}

#[test]
fn invalid_model_settings_are_rejected() {
    for index in 0..7 {
        let mut config = EconomyConfig::bundled().unwrap();
        let r = config.market.as_mut().unwrap().residual.as_mut().unwrap();
        match index {
            0 => r.component = "NaCl".into(),
            1 => r.elasticity = 0.0,
            2 => r.elasticity = f64::NAN,
            3 => r.incumbent_capacity_ratio = 0.0,
            4 => r.incumbent_cost_low_ratio = 1.5,
            5 => r.incumbent_cost_low_ratio = 0.0,
            _ => r.remote_demand_kg_per_year = f64::INFINITY,
        }
        assert!(
            Economy::with_config(1, config, OrderDefinition::bundled().unwrap()).is_err(),
            "{index}"
        );
    }
}

/// ECON1a decision 4: the sensitivity values 0.25 and 1.0 run as settings.
#[test]
fn the_sensitivity_elasticities_price_the_same_markets() {
    let mut prices = Vec::new();
    for elasticity in [0.25, 0.5, 1.0] {
        let mut config = EconomyConfig::bundled().unwrap();
        config
            .market
            .as_mut()
            .unwrap()
            .residual
            .as_mut()
            .unwrap()
            .elasticity = elasticity;
        let mut e = Economy::with_config(3, config, OrderDefinition::bundled().unwrap()).unwrap();
        e.set_market_population(43_672).unwrap();
        assert_eq!(soda(&e.market_view()).marginal_price_per_kg, 70.74);
        e.sell_to_market("Na2CO3", &lot("Na2CO3", 100.0)).unwrap();
        prices.push(soda(&e.market_view()).marginal_price_per_kg);
        e.validate().unwrap();
    }
    // Less elastic buyers: a deeper fall for the same supply.
    assert!(prices[0] < prices[1] && prices[1] < prices[2], "{prices:?}");
}
