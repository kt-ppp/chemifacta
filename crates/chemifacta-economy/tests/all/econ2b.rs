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
    assert_eq!(pilot(&mut old, "sulfur"), pilot(&mut new, "sulfur"));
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
