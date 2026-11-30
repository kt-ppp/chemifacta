//! ORG1f: the dye market (docs/design/org1-organic.md decision 5,
//! docs/process/ORG1f.md 2.6): the madder growers are the incumbents of the
//! residual demand, and cheap synthetic alizarin drives them out.

use std::collections::BTreeMap;

use chemifacta_economy::{Economy, LedgerCategory, Ware};

fn view(e: &Economy) -> chemifacta_economy::WareView {
    e.ware_view(Ware::Dye, 1).unwrap().unwrap()
}

/// Sell `ratio` × D0 of alizarin in one lot, then end the day.
fn day_selling(e: &mut Economy, ratio: f64) -> u64 {
    let mut earned = 0;
    if ratio > 0.0 {
        let kg = ratio * view(e).demand_kg_per_day;
        let sale = e
            .sell_ware_in(Ware::Dye, 1, kg, &BTreeMap::new(), 0)
            .unwrap();
        earned = sale.quote.amount;
    }
    e.advance_day(0).unwrap();
    earned
}

#[test]
fn cheap_synthetic_alizarin_displaces_the_madder_growers() {
    let mut e = Economy::new(7).unwrap();
    e.credit(LedgerCategory::Sale, 10_000_000, "ORG1f test capital")
        .unwrap();
    assert!(e.ensure_ware_market(Ware::Dye).unwrap());
    assert!(!e.ensure_ware_market(Ware::Dye).unwrap());
    let start = view(&e);
    // P0 2,000 silver a kg of alizarin; 5 g a person a year; the growers can
    // meet twice the demand.
    assert_eq!(start.reference_price_per_kg, 2000.0);
    let d0 = start.population as f64 * 0.005 / 365.0;
    assert!((start.demand_kg_per_day / d0 - 1.0).abs() < 1e-12);
    assert!((start.incumbent_capacity_kg_per_day / d0 - 2.0).abs() < 1e-12);
    // At the opening the growers clear the market at P0, at half capacity.
    assert!((start.marginal_price_per_kg - 2000.0).abs() < 1e-6);
    assert!((start.incumbent_utilization_previous_day - 0.5).abs() < 1e-6);

    // A supply of about the demand cuts the price (about 1,367) and the
    // growers' work.
    day_selling(&mut e, 1.0);
    let half = view(&e);
    let u = half.incumbent_utilization_previous_day;
    assert!(u > 0.09 && u < 0.12, "{u}");

    // The growers' costs begin at 0.60 P0: a supply of 1.29 times the
    // demand brings the price there and stops them.
    day_selling(&mut e, 1.28);
    assert!(view(&e).incumbent_utilization_previous_day > 0.0);
    day_selling(&mut e, 1.30);
    let out = view(&e);
    assert_eq!(out.incumbent_utilization_previous_day, 0.0);
    assert_eq!(out.incumbent_supply_previous_day_kg, 0.0);

    // Twice the demand: the price falls to a quarter of P0.
    let before = view(&e).consumed_kg;
    let earned = day_selling(&mut e, 2.0);
    let sold = view(&e).consumed_kg - before;
    assert!((sold / (2.0 * d0) - 1.0).abs() < 1e-9);
    let mean = earned as f64 / sold;
    assert!(mean < 1400.0 && mean > 500.0, "mean price {mean}");
    assert_eq!(view(&e).incumbent_utilization_previous_day, 0.0);

    // Without the synthetic dye the growers come back at once (their slow
    // adjustment is not modelled).
    day_selling(&mut e, 0.0);
    let back = view(&e);
    assert!((back.incumbent_utilization_previous_day - 0.5).abs() < 1e-6);
    assert!((back.marginal_price_per_kg - 2000.0).abs() < 1e-6);

    // The market is kept in a save.
    let text = serde_json::to_string(&e).unwrap();
    let loaded: Economy = serde_json::from_str(&text).unwrap();
    assert_eq!(
        loaded.ware_view(Ware::Dye, 1).unwrap(),
        e.ware_view(Ware::Dye, 1).unwrap()
    );
}
