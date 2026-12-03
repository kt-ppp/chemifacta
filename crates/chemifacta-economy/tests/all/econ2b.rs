//! ECON2b-1: the merchant chemical markets in the economy alone: adoption,
//! the laboratory's and pilot's prices, acid sales on the same curve as the
//! works' purchases (a sale and a purchase of the same day net out), and
//! replay.
use std::collections::BTreeMap;

use chemifacta_economy::{Economy, LedgerCategory, MerchantChemical};
use serde_json::Value;

const ACID: MerchantChemical = MerchantChemical::SulfuricAcid;

/// A lot of 96 % acid holding about `kg` of H2SO4.
fn acid_lot(kg: f64) -> chemifacta_lab::Vessel {
    let h2so4 = kg / 0.098_072;
    let water = h2so4 * 0.098_072 * 4.0 / 96.0 / 0.018_015;
    let amount = |formula: &str, mol: f64| chemifacta_lab::ChemicalAmount {
        formula: formula.into(),
        phase: chemifacta_lab::Phase::Liquid,
        mol,
    };
    chemifacta_lab::Vessel {
        spec: chemifacta_lab::VesselSpec::beaker(1e6),
        inventory: vec![amount("H2SO4", h2so4), amount("H2O", water)],
        ..chemifacta_lab::Vessel::empty(chemifacta_lab::VesselSpec::beaker(1e6))
    }
}

fn adopted() -> Economy {
    let mut e = Economy::new(7).unwrap();
    assert!(e.chemical_markets_pending() && !e.chemical_markets_started());
    assert!(e.merchant_day_book(1).is_none());
    assert!(e.adopt_chemical_markets(&BTreeMap::new()).unwrap());
    assert!(!e.chemical_markets_pending() && e.chemical_markets_started());
    assert!(!e.adopt_chemical_markets(&BTreeMap::new()).unwrap());
    e
}

fn charged(e: &mut Economy, f: impl FnOnce(&mut Economy)) -> u64 {
    let before = e.funds();
    f(e);
    before - e.funds()
}

#[test]
fn adoption_sets_the_laboratory_and_pilot_acid_prices() {
    let mut old = Economy::new(7).unwrap();
    let mut new = adopted();
    let reagent = |e: &mut Economy, formula: &str| {
        charged(e, |e| {
            e.charge_reagent(formula, 100.0).unwrap();
        })
    };
    // 100 mol: 41.4648416 before, 15.07857 after (30.75 x M x 5).
    assert_eq!(reagent(&mut old, "H2SO4"), 4147);
    assert_eq!(reagent(&mut new, "H2SO4"), 1508);
    assert_eq!(reagent(&mut old, "NH3"), reagent(&mut new, "NH3"));
    let pilot = |e: &mut Economy, item: &str| {
        charged(e, |e| {
            e.charge_operating(item, 10.0).unwrap();
        })
    };
    assert_eq!(pilot(&mut old, "sulfuric_acid"), 846);
    assert_eq!(pilot(&mut new, "sulfuric_acid"), 308);
    assert_eq!(pilot(&mut old, "ammonia"), pilot(&mut new, "ammonia"));
    // ECON2c: sulfur at the deposit's price (6.3 -> 2.17), nitre 9.8421 -> 7.30.
    assert_eq!(pilot(&mut old, "sulfur"), 63);
    assert_eq!(pilot(&mut new, "sulfur"), 22);
    assert_eq!(pilot(&mut old, "nitre"), 99);
    assert_eq!(pilot(&mut new, "nitre"), 73);
}

#[test]
fn acid_sales_and_purchases_share_one_curve() {
    let mut e = adopted();
    let view = e.chemical_market_view(1).unwrap();
    let d0 = view.chemicals[0].demand_kg_per_day;
    // A new sale is quoted from the new reference price.
    let lot = acid_lot(20.0);
    let quote = e.market_quote("H2SO4", &lot).unwrap();
    assert_eq!(quote.base_price_per_kg, 30.75);
    let pure = quote.mass_kg.value * quote.quality_coefficient;
    assert!((pure - 20.0).abs() < 0.2, "{pure}");
    // The sale's coefficient is the curve's mean over [0, pure].
    let mut book = e.merchant_day_book(1).unwrap();
    let sold = e
        .sell_to_market_with_transport_days("H2SO4", &lot, 1)
        .unwrap();
    assert_eq!(sold.quote.amount, quote.amount);
    // The market now holds the sale: the incumbents' price fell.
    let after = e.chemical_market_view(1).unwrap().chemicals[0].clone();
    assert!((after.sold_today_kg - pure).abs() < 1e-12);
    assert!(after.marginal_price_per_kg < 30.75);
    // Buying the same quantity back the same day costs what the sale paid
    // (one curve: no round trip gains), up to the silver rounding.
    let mut buyer = e.merchant_day_book(1).unwrap();
    let back = buyer.buy(ACID, pure).unwrap();
    assert!(
        (back.silver - (quote.base_price_per_kg * pure * quote.demand_price_coefficient)).abs()
            < 1e-6,
        "{back:?} {quote:?}"
    );
    assert!(back.silver >= quote.amount as f64);
    // Bought the day before and sold the day after, the same quantity
    // loses: the purchase is above P0, the sale below it.
    let cost = book.buy(ACID, pure).unwrap().silver;
    assert!(cost > quote.amount as f64);
    // A purchase beyond the bell makers is met by green vitriol.
    let big = adopted()
        .merchant_day_book(1)
        .unwrap()
        .quote(ACID, 10.0 * d0)
        .unwrap();
    assert!(big.silver_per_kg > 70.0 && big.silver_per_kg < 84.56);
    assert!(big.outside_kg > 8.0 * d0);
}

#[test]
fn purchases_close_with_the_day_and_replay() {
    let mut e = adopted();
    // A region without a city market cannot buy.
    assert!(e.record_merchant_purchase(2, ACID, 1).is_err());
    assert!(e.record_merchant_purchase(1, ACID, 0).is_err());
    // 40 kg of acid and 5 kg of ammonia today.
    e.record_merchant_purchase(1, ACID, 40_000_000_000).unwrap();
    e.record_merchant_purchase(1, MerchantChemical::Ammonia, 5_000_000_000)
        .unwrap();
    // Booked silver is posted apart (the works' day).
    e.expense(LedgerCategory::FuelAndRawMaterial, 100, "硫酸")
        .unwrap();
    let today = e.chemical_market_view(1).unwrap().chemicals[0].clone();
    assert!(today.marginal_price_per_kg > 30.75);
    assert_eq!(today.bought_previous_day_kg, 0.0);
    e.advance_day(0).unwrap();
    let closed = e.chemical_market_view(1).unwrap();
    let acid = &closed.chemicals[0];
    assert_eq!(acid.bought_previous_day_kg, 40.0);
    assert_eq!(acid.bought_kg, 40.0);
    // Prices return each day; the incumbents ran by yesterday's net.
    assert!((acid.marginal_price_per_kg - 30.75).abs() < 1e-9);
    assert!(acid.incumbent_utilization_previous_day > 0.9);
    // Ammonia: the import price, whatever the quantity.
    assert_eq!(closed.chemicals[1].marginal_price_per_kg, 692.4);
    for _ in 0..70 {
        e.advance_day(0).unwrap();
    }
    assert_eq!(
        e.chemical_market_view(1).unwrap().chemicals[0].bought_previous_day_kg,
        0.0
    );
    // Replay (load validation, across a snapshot) gives the same economy.
    let bytes = serde_json::to_vec(&e).unwrap();
    let loaded: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(loaded, e);
    assert_eq!(serde_json::to_vec(&loaded).unwrap(), bytes);
}

#[test]
fn a_game_before_the_markets_keeps_its_bytes() {
    let mut e = Economy::new(7).unwrap();
    for _ in 0..40 {
        e.advance_day(0).unwrap();
    }
    let text = serde_json::to_string(&e).unwrap();
    for word in ["chemicals", "adopt_chemical_markets", "acid_freight"] {
        assert!(!text.contains(word), "{word}");
    }
    let mut value: Value = serde_json::from_str(&text).unwrap();
    let loaded: Economy = serde_json::from_value(value.take()).unwrap();
    assert_eq!(serde_json::to_string(&loaded).unwrap(), text);
}

/// ECON2c: the settings of a save adopted under ECON2b-1 (no annual limits,
/// the acid and ammonia reagents and pilot prices only).
fn econ2b_settings() -> chemifacta_economy::ChemicalMarketSettings {
    let mut s = chemifacta_economy::ChemicalMarketSettings::bundled().unwrap();
    s.sulfuric_acid.outside_annual_cap_kg = None;
    s.ammonia.outside_annual_cap_kg = None;
    s.reagent_prices
        .retain(|p| p.formula == "H2SO4" || p.formula == "NH3");
    s.operating_prices
        .retain(|p| p.item == "sulfuric_acid" || p.item == "ammonia");
    s
}

#[test]
fn an_econ2b_save_adopts_the_price_review_once_and_keeps_its_bytes_before() {
    let mut e = Economy::new(7).unwrap();
    assert!(
        e.adopt_chemical_markets_with(econ2b_settings(), None, &BTreeMap::new())
            .unwrap()
    );
    assert!(e.merchant_price_review_pending());
    assert!(!e.merchant_price_review_adopted());
    let view = e.chemical_market_view(1).unwrap();
    assert_eq!(view.chemicals[0].outside_annual_cap_kg, None);
    // Loading and saving changes nothing before the adoption.
    let bytes = serde_json::to_vec(&e).unwrap();
    let loaded: Economy = serde_json::from_slice(&bytes).unwrap();
    assert!(loaded.merchant_price_review_pending());
    assert_eq!(serde_json::to_vec(&loaded).unwrap(), bytes);
    let reagent = |e: &mut Economy, formula: &str| {
        charged(e, |e| {
            e.charge_reagent(formula, 100.0).unwrap();
        })
    };
    let pilot = |e: &mut Economy, item: &str| {
        charged(e, |e| {
            e.charge_operating(item, 10.0).unwrap();
        })
    };
    // Before: the configuration's prices (AgNO3 200, NaOH 0.79994 a mol;
    // sulfur 6.3, nitre 9.8421 a kg).
    assert_eq!(reagent(&mut e, "AgNO3"), 20_000);
    assert_eq!(reagent(&mut e, "NaOH"), 80);
    assert_eq!(pilot(&mut e, "sulfur"), 63);
    assert_eq!(pilot(&mut e, "nitre"), 99);
    assert!(e.adopt_merchant_price_review().unwrap());
    assert!(!e.merchant_price_review_pending() && e.merchant_price_review_adopted());
    assert!(!e.adopt_merchant_price_review().unwrap());
    // After: silver bullion for the nitrate, urban caustic for the soda.
    assert_eq!(reagent(&mut e, "AgNO3"), 100_000);
    assert_eq!(reagent(&mut e, "NaOH"), 2_134);
    assert_eq!(pilot(&mut e, "sulfur"), 22);
    assert_eq!(pilot(&mut e, "nitre"), 73);
    let view = e.chemical_market_view(1).unwrap();
    assert_eq!(view.chemicals[0].outside_annual_cap_kg, Some(250_000.0));
    assert_eq!(view.chemicals[0].outside_remaining_kg, Some(250_000.0));
    assert_eq!(view.chemicals[1].outside_annual_cap_kg, Some(6_150.0));
    // The adoption replays.
    let bytes = serde_json::to_vec(&e).unwrap();
    let loaded: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(loaded, e);
    assert_eq!(serde_json::to_vec(&loaded).unwrap(), bytes);
}

#[test]
fn the_outside_supply_stops_at_its_annual_limit_and_a_new_year_restores_it() {
    let mut e = adopted();
    let cap = 250_000.0;
    let remaining = |e: &Economy| {
        e.chemical_market_view(1).unwrap().chemicals[0]
            .outside_remaining_kg
            .unwrap()
    };
    assert_eq!(remaining(&e), cap);
    // More than the whole year's outside supply in one day: refused, and
    // nothing is recorded.
    let before = serde_json::to_vec(&e).unwrap();
    let refused = e
        .record_merchant_purchase(1, ACID, 600_000_000_000_000)
        .unwrap_err();
    assert!(
        matches!(
            refused,
            chemifacta_economy::EconomyError::MerchantOutsideCap { .. }
        ),
        "{refused:?}"
    );
    assert_eq!(serde_json::to_vec(&e).unwrap(), before);
    // 100 t: the incumbents cover their part, the rest is the outside supply.
    e.record_merchant_purchase(1, ACID, 100_000_000_000_000)
        .unwrap();
    let left = remaining(&e);
    assert!(left < cap && left > cap - 100_000.0, "{left}");
    // A purchase the book would quote past the limit is refused by the book.
    let book = e.merchant_day_book(1).unwrap();
    assert!(book.take_quote(ACID, 400_000.0).is_err());
    assert!(book.take_quote(ACID, 1_000.0).is_ok());
    // Ammonia has its own limit: 6.15 t a year.
    assert!(
        e.record_merchant_purchase(1, MerchantChemical::Ammonia, 5_000_000_000_000)
            .is_ok()
    );
    assert!(
        e.record_merchant_purchase(1, MerchantChemical::Ammonia, 5_000_000_000_000)
            .is_err()
    );
    // The limit holds through the year and returns with the new one.
    let mut returned = None;
    for day in 1..=400 {
        e.advance_day(0).unwrap();
        if returned.is_none() && remaining(&e) == cap {
            returned = Some(day);
        } else if returned.is_none() {
            assert!(remaining(&e) <= left + 1e-6, "day {day}");
        }
    }
    let day = returned.expect("the new year restores the supply");
    assert!((362..=366).contains(&day), "{day}");
    let bytes = serde_json::to_vec(&e).unwrap();
    let loaded: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(loaded, e);
}

#[test]
fn adopting_the_reviewed_markets_reprices_an_older_fertilizer_market_once() {
    let mut e = Economy::new(7).unwrap();
    assert!(e.fertilizer_market_started());
    let price = |e: &Economy| {
        let text = serde_json::to_string(&e).unwrap();
        text.contains("\"p2o5\":{\"reference_price_per_kg\":40.0")
    };
    assert!(!price(&e));
    // The command carries the price: the older market is repriced with the
    // reviewed settings, in one replayed command.
    let settings = chemifacta_economy::ChemicalMarketSettings::bundled().unwrap();
    assert!(
        e.adopt_chemical_markets_with(settings, Some(40.0), &BTreeMap::new())
            .unwrap()
    );
    assert!(price(&e));
    assert!(!e.merchant_price_review_pending());
    let bytes = serde_json::to_vec(&e).unwrap();
    let loaded: Economy = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_vec(&loaded).unwrap(), bytes);
    assert!(price(&loaded));
}
