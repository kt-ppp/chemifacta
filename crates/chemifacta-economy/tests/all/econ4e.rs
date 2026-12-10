//! ECON4e (docs/process/ECON4.md 11): the market screen's readout of the new
//! methods and of the prices' origins.
use chemifacta_economy::{Economy, PriceOrigin, price_origin_rows};
use toml::Value;

use super::econ3_price_eras::load;

/// The origin rule of price-origin.toml's header, over one ledger row.
fn rule(row: &Value) -> PriceOrigin {
    let class = row["class"].as_str().unwrap();
    let method = row["method"].as_str().unwrap();
    let tier = row["tier"].as_integer().unwrap();
    if class == "provisional" || matches!(method, "wage_parity" | "pending") {
        PriceOrigin::Provisional
    } else if class == "estimate"
        || matches!(
            method,
            "cost_formula" | "feed_cost" | "cost_model" | "ratio_parent"
        )
        || (tier == 3 && class != "source")
    {
        PriceOrigin::Estimate
    } else {
        PriceOrigin::Source
    }
}

#[test]
fn every_origin_is_what_the_ledger_rule_gives() {
    let ledger = load("price-eras.toml");
    let rows = ledger["prices"].as_array().unwrap();
    let origins = price_origin_rows();
    assert!(origins.len() > 40);
    let mut seen = std::collections::BTreeSet::new();
    for (code, id, origin, link) in origins {
        assert!(seen.insert(code.clone()), "{code} twice");
        let row = rows
            .iter()
            .find(|r| r["id"].as_str() == Some(&id))
            .unwrap_or_else(|| panic!("{code}: no ledger row {id}"));
        assert_eq!(origin, rule(row), "{code} ({id})");
        if let Some(link) = link {
            let links = load("price-links.toml");
            assert!(
                links["links"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|l| l["code"].as_str() == Some(&link)),
                "{code}: {link} is not a price link"
            );
        }
    }
}

#[test]
fn only_a_game_with_the_new_methods_has_the_readout() {
    let mut without = Economy::new(7).unwrap();
    assert!(without.adopt_chemical_markets(&Default::default()).unwrap());
    assert_eq!(without.new_method_view(1), None);
    let mut with = Economy::new(7).unwrap();
    assert!(with.adopt_chemical_markets(&Default::default()).unwrap());
    assert!(with.adopt_new_methods().unwrap());
    let view = with.new_method_view(1).unwrap();
    // Nobody has sold anything: the capacities are 0, so no "fallen" line.
    assert_eq!(view.capacity_kg.len(), 3);
    assert!(view.capacity_kg.values().all(|m| *m == 0.0));
    assert_eq!(view.origin["bleaching_powder"], PriceOrigin::Estimate);
    assert!(view.daily.contains(&"rayon_fiber".to_owned()));
    assert!(!view.daily.contains(&"soda_ash".to_owned()));
}
