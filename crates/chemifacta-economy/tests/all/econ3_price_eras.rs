//! ECON3a: the price ledger `data/economy/price-eras.toml` agrees with the data
//! files it describes, with the arithmetic of its base-era values and with the
//! currency's two anchors (a day's wage and the silver of a coin).
use std::collections::BTreeSet;
use std::path::PathBuf;

use toml::Value;

pub(crate) fn economy_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/economy")
}

pub(crate) fn load(name: &str) -> Value {
    let text = std::fs::read_to_string(economy_dir().join(name)).unwrap();
    toml::from_str(&text).unwrap()
}

/// `a.b[field=value].c`: tables by name, an array of tables by a field.
pub(crate) fn resolve<'a>(root: &'a Value, key: &str) -> Option<&'a Value> {
    let mut at = root;
    for part in key.split('.') {
        at = match part.split_once('[') {
            Some((name, rest)) => {
                let (field, value) = rest.trim_end_matches(']').split_once('=')?;
                at.get(name)?
                    .as_array()?
                    .iter()
                    .find(|row| row.get(field).and_then(Value::as_str) == Some(value))?
            }
            None => at.get(part)?,
        };
    }
    Some(at)
}

fn collect(value: &Value, path: &str, found: &mut BTreeSet<String>) {
    if let Value::Table(table) = value {
        for (name, inner) in table {
            if name == "reference_price_per_kg" {
                found.insert(format!("{path}.{name}").trim_start_matches('.').to_string());
            }
            collect(inner, &format!("{path}.{name}"), found);
        }
    }
}

fn ledger() -> Value {
    load("price-eras.toml")
}

/// The price a ware has in the data: its base-era value, or its own value while the
/// base-era datum is pending.
fn effective(row: &Value) -> f64 {
    row.get("target")
        .map_or_else(|| float(row, "value"), |t| t.as_float().unwrap())
}

fn float(row: &Value, name: &str) -> f64 {
    row.get(name).and_then(Value::as_float).unwrap()
}

#[test]
fn every_row_reads_the_value_the_file_holds() {
    let ledger = ledger();
    for row in ledger["prices"].as_array().unwrap() {
        let (file, key) = (row["file"].as_str().unwrap(), row["key"].as_str().unwrap());
        let root = load(file);
        let found = resolve(&root, key)
            .unwrap_or_else(|| panic!("{} : {file} {key} not found", row["id"].as_str().unwrap()));
        let held = found
            .as_float()
            .or_else(|| found.as_integer().map(|n| n as f64))
            .unwrap();
        assert!(
            (held - float(row, "value")).abs() < 1e-9,
            "{}: the file holds {held}, the ledger {}",
            row["id"].as_str().unwrap(),
            row["value"].as_float().unwrap()
        );
    }
}

#[test]
fn every_reference_price_of_the_markets_has_a_row() {
    let ledger = ledger();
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
    // The caustic soda's reference price is a fallback that is never used while the
    // city has a soda ash price (data/economy/chlor-alkali-market.toml); its price
    // is the causticizing cost, which the `caustic` row follows.
    let exempt = [("chlor-alkali-market.toml", "caustic.reference_price_per_kg")];
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(economy_dir()).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if !name.ends_with(".toml") || name == "price-eras.toml" {
            continue;
        }
        let mut found = BTreeSet::new();
        collect(&load(&name), "", &mut found);
        for key in found {
            if !rows.contains(&(name.clone(), key.clone()))
                && !exempt.contains(&(name.as_str(), key.as_str()))
            {
                missing.push(format!("{name}: {key}"));
            }
        }
    }
    assert!(missing.is_empty(), "no ledger row for {missing:?}");
}

#[test]
fn base_era_values_follow_their_method() {
    let ledger = ledger();
    let rows = ledger["prices"].as_array().unwrap();
    let by_id = |id: &str| {
        rows.iter()
            .find(|row| row["id"].as_str() == Some(id))
            .unwrap()
    };
    let gold = float(&ledger["anchors"], "gold_parity_coins_per_dollar");
    let default_wage = float(&ledger["anchors"], "us_1900_day_wage_dollars");
    for row in rows {
        let id = row["id"].as_str().unwrap();
        let method = row["method"].as_str().unwrap();
        let value = float(row, "value");
        let applied = row["applied"].as_bool().unwrap();
        let tier = row["tier"].as_integer().unwrap();
        assert!((1..=3).contains(&tier), "{id}");
        let target = row.get("target").map(|t| t.as_float().unwrap());
        // An applied row holds its base-era value in its file; the others say why not.
        if applied {
            assert!((target.unwrap() - value).abs() < 1e-9, "{id}");
        } else {
            assert!(!row["reason"].as_str().unwrap_or("").is_empty(), "{id}");
        }
        let base = row.get("previous").map_or(value, |p| p.as_float().unwrap());
        match method {
            "same" => assert_eq!(target, Some(value), "{id}"),
            "legacy" => assert!(target.is_none(), "{id}"),
            "pending" => {
                assert!(target.is_none() && !applied, "{id}");
                assert!(
                    !row["pending"].as_str().unwrap_or("").is_empty(),
                    "{id}: a pending row names the missing datum"
                );
            }
            "wage_parity" => {
                // Wage parity applies to the dollars of the United States only (the gold
                // parity of those prices): 100 coins is the day's wage of that year.
                assert_eq!(row["currency"].as_str(), Some("dollars"), "{id}");
                let wage = row
                    .get("wage_dollars")
                    .map_or(default_wage, |w| w.as_float().unwrap());
                assert!(
                    (target.unwrap() - base * (100.0 / wage) / gold).abs() < 0.006,
                    "{id}"
                );
            }
            "ref" => {
                // ECON3c: one value for one ware: the price the parent's ware has.
                let parent = by_id(row["parent"].as_str().unwrap());
                assert_eq!(target, Some(effective(parent)), "{id}");
            }
            "wheat" => {
                // The grain of the crop supply is the wheat of the base era, the
                // series of the ethanol row (shillings a Winchester quarter).
                let ethanol = by_id(row["parent"].as_str().unwrap());
                let series: Vec<f64> = ethanol["wheat_series"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_float().unwrap())
                    .collect();
                let expected = series.iter().sum::<f64>() / series.len() as f64
                    * float(ethanol, "silver_per_shilling")
                    / float(ethanol, "quarter_kg");
                assert!(
                    (target.unwrap() - expected).abs() < 0.006 * expected,
                    "{id}: {expected}"
                );
            }
            "ratio_parent" => {
                let parent = by_id(row["parent"].as_str().unwrap());
                let expected = effective(parent) * float(row, "ratio");
                assert!(
                    (target.unwrap() - expected).abs() < 0.006,
                    "{id}: {expected}"
                );
            }
            "cost_model" => {
                // The cost of a plain spirit: the wheat of the base era (shillings a
                // Winchester quarter to silver a kg) times the grain the distillery
                // takes a kg of ethanol, and the model's other costs; under the rum's
                // price, which is the upper bound.
                let floats = |key: &str| -> Vec<f64> {
                    row[key]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_float().unwrap())
                        .collect()
                };
                let wheat = floats("wheat_series");
                let mean = wheat.iter().sum::<f64>() / wheat.len() as f64;
                let silver_per_kg =
                    mean * float(row, "silver_per_shilling") / float(row, "quarter_kg");
                let expected =
                    silver_per_kg * float(row, "grain_kg_per_kg") + float(row, "other_cost");
                assert!(
                    (target.unwrap() - expected).abs() < 0.006 * expected,
                    "{id}: {expected}"
                );
                let rum = floats("upper_series");
                let upper = rum.iter().sum::<f64>() / rum.len() as f64 * float(row, "upper_factor");
                assert!(
                    (upper - float(row, "upper")).abs() < 0.006 * upper,
                    "{id}: {upper}"
                );
                assert!(
                    target.unwrap() <= float(row, "upper"),
                    "{id}: over its upper bound"
                );
            }
            "feed_cost" => {
                let copper = float(by_id("copper_refined"), "target");
                let acid = float(by_id("h2so4_market"), "target");
                let expected = (float(row, "cu_kg") * copper + float(row, "h2so4_kg") * acid)
                    / float(row, "material_share");
                assert!(
                    (target.unwrap() - expected).abs() < 0.05,
                    "{id}: {expected}"
                );
            }
            "cost_formula" => {
                // ECON4: the estimate of this row's formula (econ4_costs recomputes it).
                let formula = ledger["costs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|c| c["id"].as_str() == Some(id))
                    .unwrap_or_else(|| panic!("{id}: no cost formula"));
                assert_eq!(target, Some(float(formula, "estimate")), "{id}");
                assert!(float(row, "before_econ4") > 0.0, "{id}");
            }
            // The cement copper has no series of its own: see the end of the test.
            "tooke" if id == "copper_cement" => {}
            "tooke" | "tooke_ratio" | "tooke_upper" => {
                let series: Vec<f64> = row["series"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| {
                        v.as_float()
                            .or_else(|| v.as_integer().map(|n| n as f64))
                            .unwrap()
                    })
                    .collect();
                let mean = series.iter().sum::<f64>() / series.len() as f64;
                let mut expected = mean * float(row, "factor");
                if method == "tooke_ratio" {
                    // Refined from raw sugar by the ratio of 1900: 17.48 / 12.46.
                    expected *= 17.48 / 12.46;
                }
                assert!(
                    (target.unwrap() - expected).abs() < 0.006 * expected.max(1.0),
                    "{id}: ledger {target:?}, recomputed {expected}"
                );
            }
            other => panic!("{id}: unknown method {other}"),
        }
    }
    // The cement copper is the refined copper at its 0.75 copper share (MET2a-2).
    let refined = float(by_id("copper_refined"), "target");
    let cement = float(by_id("copper_cement"), "target");
    assert!((cement - 0.75 * refined).abs() < 0.006);
}

#[test]
fn the_two_anchors_of_the_currency_agree() {
    let anchors = &ledger()["anchors"];
    // One pound of the old mint rate in fine silver, over 800 coins, is the coin of MET3.
    let pound_grams = float(anchors, "troy_pound_grains") * float(anchors, "standard_fineness")
        / float(anchors, "mint_standard_shillings_per_troy_pound")
        * 20.0
        / float(anchors, "grains_per_gram");
    assert!((pound_grams - 111.37).abs() < 0.01, "{pound_grams}");
    let coin = pound_grams / float(anchors, "pound_coins");
    assert!(
        (coin - float(anchors, "coin_silver_grams")).abs() < 5e-5,
        "{coin}"
    );
    let precious: Value = load("precious-metals.toml");
    assert_eq!(
        precious["currency"]["silver_grams_per_coin"].as_float(),
        anchors["coin_silver_grams"].as_float()
    );
    // 1 dollar of wage parity: a 2-dollar day is the 100-coin day.
    assert_eq!(
        float(anchors, "coins_per_day") / float(anchors, "us_1900_day_wage_dollars"),
        50.0
    );
}
