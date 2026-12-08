//! ECON3c: the prices the works read from the merchants and the crop supply come
//! from the price ledger (`data/economy/price-eras.toml`): every such price has a
//! row, one ware has one price, a merchant never sells a ware under the price of
//! its market, and the crops of the base era make the plain spirit at its price.
use std::collections::BTreeSet;

use toml::Value;

use super::econ3_price_eras::{load, resolve};

const WORKS_FILES: [&str; 5] = [
    "cellulose-works.toml",
    "rubber-works.toml",
    "dyestuff-works.toml",
    "resin-works.toml",
    "fermentation-works.toml",
];

fn number(file: &str, key: &str) -> f64 {
    let root = load(file);
    let found = resolve(&root, key).unwrap_or_else(|| panic!("{file} {key}"));
    found
        .as_float()
        .or_else(|| found.as_integer().map(|n| n as f64))
        .unwrap()
}

/// The prices of the file: a key that ends in `silver_per_kg` (a price of a kg of a
/// ware), and everything under `ferm2_merchant`. Fractions and plants' costs are not prices.
fn collect_prices(value: &Value, path: &str, found: &mut BTreeSet<String>) {
    let Value::Table(table) = value else { return };
    for (name, inner) in table {
        let here = format!("{path}.{name}").trim_start_matches('.').to_string();
        let is_number = inner.is_float() || inner.is_integer();
        if is_number
            && (name.ends_with("silver_per_kg") && !name.starts_with("construction")
                || path == "ferm2_merchant")
        {
            found.insert(here.clone());
        }
        collect_prices(inner, &here, found);
    }
}

#[test]
fn every_price_a_works_reads_has_a_ledger_row() {
    let ledger = load("price-eras.toml");
    let rows: BTreeSet<(String, String)> = ledger["prices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["file"].as_str().unwrap().to_string(),
                row["key"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let mut missing = Vec::new();
    for file in WORKS_FILES {
        let mut found = BTreeSet::new();
        collect_prices(&load(file), "", &mut found);
        assert!(!found.is_empty(), "{file}: no prices found");
        for key in found {
            if !rows.contains(&(file.to_string(), key.clone())) {
                missing.push(format!("{file}: {key}"));
            }
        }
    }
    assert!(missing.is_empty(), "no ledger row for {missing:?}");
    // The explosives and the soap's tallow are single prices.
    for (file, key) in [
        ("explosives.toml", "trade.black_powder_silver_per_kg"),
        ("explosives.toml", "trade.dynamite_silver_per_kg"),
        ("soap-market.toml", "feedstock.tallow_price_per_kg"),
    ] {
        assert!(rows.contains(&(file.to_string(), key.to_string())), "{key}");
    }
}

#[test]
fn every_ware_has_one_price_in_the_works_files() {
    // A ware the ledger has a row for is bought at that row's base-era value in every
    // works file (a `ref` row is checked against its parent by the ledger's own test).
    let ledger = load("price-eras.toml");
    let rows = ledger["prices"].as_array().unwrap();
    for row in rows {
        if row["method"].as_str() != Some("ref") {
            continue;
        }
        let held = number(row["file"].as_str().unwrap(), row["key"].as_str().unwrap());
        let parent = rows
            .iter()
            .find(|p| p["id"].as_str() == row["parent"].as_str())
            .unwrap();
        let price = parent
            .get("target")
            .unwrap_or(&parent["value"])
            .as_float()
            .unwrap();
        assert!(
            (held - price).abs() < 1e-9,
            "{}: the file holds {held}, the ware's price is {price}",
            row["id"].as_str().unwrap()
        );
    }
}

#[test]
fn a_merchant_never_sells_under_its_markets_price() {
    // Buying at the merchant to sell on the market of the same ware must not pay.
    // (merchant file, key, kg of the ware a kg holds, market file, market key)
    let pairs = [
        (
            "cellulose-works.toml",
            "merchant.sulfuric_acid_silver_per_kg",
            1.0,
            "chemical-markets.toml",
            "sulfuric_acid.reference_price_per_kg",
        ),
        (
            "cellulose-works.toml",
            "merchant.ammonia_silver_per_kg",
            1.0,
            "chemical-markets.toml",
            "ammonia.reference_price_per_kg",
        ),
        (
            "cellulose-works.toml",
            "merchant.bleaching_powder_silver_per_kg",
            1.0,
            "chlor-alkali-market.toml",
            "bleaching_powder.reference_price_per_kg",
        ),
        (
            "cellulose-works.toml",
            "merchant.glycerin_silver_per_kg",
            1.0,
            "glycerin-market.toml",
            "glycerin.reference_price_per_kg",
        ),
        (
            "cellulose-works.toml",
            "merchant.cuso4_5h2o_silver_per_kg",
            1.0,
            "copper-refining-markets.toml",
            "bluestone.reference_price_per_kg",
        ),
        (
            "cellulose-works.toml",
            "merchant.slaked_lime_silver_per_kg",
            1.0,
            "glass-lime.toml",
            "lime.reference_price_per_kg",
        ),
        (
            "resin-works.toml",
            "merchant.sulfuric_acid_silver_per_kg",
            1.0,
            "chemical-markets.toml",
            "sulfuric_acid.reference_price_per_kg",
        ),
        (
            "resin-works.toml",
            "merchant.slaked_lime_silver_per_kg",
            1.0,
            "glass-lime.toml",
            "lime.reference_price_per_kg",
        ),
        (
            "fermentation-works.toml",
            "ferm2_merchant.ethanol_90",
            0.9,
            "fermentation-markets.toml",
            "ethanol.reference_price_per_kg",
        ),
        (
            "fermentation-works.toml",
            "ferm2_merchant.bleaching_powder",
            1.0,
            "chlor-alkali-market.toml",
            "bleaching_powder.reference_price_per_kg",
        ),
        (
            "fermentation-works.toml",
            "ferm2_merchant.lime",
            1.0,
            "glass-lime.toml",
            "lime.reference_price_per_kg",
        ),
        (
            "fermentation-works.toml",
            "merchant.chalk_silver_per_kg",
            1.0,
            "glass-lime.toml",
            "lime.reference_price_per_kg",
        ),
    ];
    for (file, key, share, market_file, market_key) in pairs {
        let merchant = number(file, key);
        let market = number(market_file, market_key);
        assert!(
            merchant >= market * share - 1e-9,
            "{file} {key}: the merchant's {merchant} a kg is under the market's {} for the ware it holds",
            market * share
        );
    }
}

#[test]
fn the_crops_of_the_base_era_make_the_plain_spirit_at_its_price() {
    // No profit from the crop supply alone: a kg of ethanol costs the grain it takes
    // at the supply's base price plus the model's other costs, and that is the market's
    // price (the ledger's cost model). With the grain at the 1900 price the same
    // distillery would have made three times its cost: the arbitrage this test closes.
    let ledger = load("price-eras.toml");
    let ethanol = ledger["prices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"].as_str() == Some("ethanol"))
        .unwrap();
    let grain_kg = ethanol["grain_kg_per_kg"].as_float().unwrap();
    let other = ethanol["other_cost"].as_float().unwrap();
    let grain = number(
        "fermentation-works.toml",
        "crop_supply.grain.base_price_silver_per_kg",
    );
    let price = number(
        "fermentation-markets.toml",
        "ethanol.reference_price_per_kg",
    );
    let cost = grain_kg * grain + other;
    assert!(
        (cost - price).abs() < 0.01 * price,
        "cost {cost} against the market's {price}"
    );
    // The other crops are dearer than nothing and cheaper than the grain a kg.
    for crop in ["root", "tuber"] {
        let value = number(
            "fermentation-works.toml",
            &format!("crop_supply.{crop}.base_price_silver_per_kg"),
        );
        assert!(value > 0.0 && value < grain, "{crop}");
    }
}

#[test]
fn no_product_is_cheaper_than_the_wares_it_is_made_from() {
    // The raw materials of a kg of each product at the prices of the data (kg from the
    // stoichiometry at a yield of 100 %, acetanilide with 10 % acid over; docs/process/ECON3.md 13.2),
    // against the product's market price. Wages, heat and capital are not counted.
    let ethanol = number(
        "fermentation-markets.toml",
        "ethanol.reference_price_per_kg",
    );
    let acetic = number(
        "fermentation-markets.toml",
        "acetic_acid.reference_price_per_kg",
    );
    let merchant = |key: &str| number("fermentation-works.toml", &format!("ferm2_merchant.{key}"));
    let ferm2 = |name: &str| {
        number(
            "ferm2-markets.toml",
            &format!("{name}.reference_price_per_kg"),
        )
    };
    let cases = [
        ("acetic acid", 0.767 * ethanol, acetic),
        (
            "acetanilide",
            0.489 * acetic + 0.689 * merchant("aniline"),
            ferm2("acetanilide"),
        ),
        (
            "aspirin",
            0.767 * ferm2("salicylic_acid") + 0.567 * merchant("acetic_anhydride"),
            ferm2("aspirin"),
        ),
        ("ether", 1.243 * ethanol, ferm2("ether")),
        ("chloroform", 0.39 * ethanol, ferm2("chloroform")),
    ];
    for (name, raw, price) in cases {
        assert!(
            raw < price,
            "{name}: the raw materials {raw} against the price {price}"
        );
    }
}

#[test]
fn the_earlier_and_current_tables_are_the_ledgers_previous_and_base_era_values() {
    // ECON3c.1: the table a new works copies is the base era's; the table of a region
    // with works from before is the previous column of the ledger.
    use chemifacta_economy::regional::works::WorksInputPrices;
    let ledger = load("price-eras.toml");
    let rows = ledger["prices"].as_array().unwrap();
    let row = |id: &str| rows.iter().find(|r| r["id"].as_str() == Some(id)).unwrap();
    let (now, before) = (
        WorksInputPrices::current().unwrap(),
        WorksInputPrices::earlier().unwrap(),
    );
    let pairs = [
        ("black_powder", now.black_powder, before.black_powder),
        ("dynamite", now.dynamite, before.dynamite),
        ("rub_sulfur", now.rubber_sulfur, before.rubber_sulfur),
        ("cel_sulfur", now.cellulose_sulfur, before.cellulose_sulfur),
        (
            "cel_glycerin",
            now.cellulose_glycerin,
            before.cellulose_glycerin,
        ),
        ("cel_cuso4", now.cellulose_cuso4, before.cellulose_cuso4),
        (
            "ferm_naoh",
            now.ferm2["sodium_hydroxide"],
            before.ferm2["sodium_hydroxide"],
        ),
        (
            "ferm_bleach",
            now.ferm2["bleaching_powder"],
            before.ferm2["bleaching_powder"],
        ),
        (
            "ferm_ethanol90",
            now.ferm2["ethanol_90"],
            before.ferm2["ethanol_90"],
        ),
        ("ferm_lime", now.ferm2["lime"], before.ferm2["lime"]),
        ("ferm_salt", now.ferm2["salt"], before.ferm2["salt"]),
    ];
    for (id, current, earlier) in pairs {
        let r = row(id);
        assert_eq!(current, r["value"].as_float().unwrap(), "{id}: the data");
        assert_eq!(earlier, r["previous"].as_float().unwrap(), "{id}: before");
    }
    // Every other price is the same in both.
    assert_eq!(
        now.ferm2["graphite_electrode"],
        before.ferm2["graphite_electrode"]
    );
    assert_ne!(now, before);
}

/// ECON4: a table copied before it keeps its values, and a code it does not
/// hold is the price of before, not the data's.
#[test]
fn a_table_from_before_econ4_keeps_the_prices_of_then() {
    use chemifacta_economy::regional::works::WorksInputPrices;
    let ledger = load("price-eras.toml");
    let rows = ledger["prices"].as_array().unwrap();
    let then = |id: &str| {
        let r = rows.iter().find(|r| r["id"].as_str() == Some(id)).unwrap();
        r["before_econ4"].as_float().unwrap()
    };
    let codes = [
        ("ferm_hcl", "hydrochloric_acid"),
        ("ferm_aniline", "aniline"),
        ("ferm_anhydride", "acetic_anhydride"),
        ("merchant_alumina", "alumina"),
        ("merchant_cryolite", "cryolite"),
        ("merchant_aluminium_fluoride", "aluminium_fluoride"),
    ];
    let now = WorksInputPrices::current().unwrap();
    let mut old = WorksInputPrices::earlier().unwrap();
    for (id, code) in codes {
        assert_eq!(old.ferm2_price(code).unwrap(), then(id), "{code}");
        old.ferm2.remove(code);
        assert_eq!(old.ferm2_price(code).unwrap(), then(id), "{code} not held");
        assert!(now.ferm2_price(code).unwrap() > then(id), "{code}");
    }
    // The solution was paid by its weight then; by the chemical in it now.
    assert_eq!(old.content_share(0.3), 1.0);
    assert_eq!(now.content_share(0.3), 0.3);
    // A copy from before ECON4 has no version in its save and writes none.
    let mut copy = serde_json::to_value(&now).unwrap();
    assert_eq!(copy["version"], 1);
    copy.as_object_mut().unwrap().remove("version");
    let read: WorksInputPrices = serde_json::from_value(copy).unwrap();
    assert_eq!(read.version, 0);
    assert!(!serde_json::to_string(&read).unwrap().contains("version"));
}
