//! ECON4e: what the market screen reads of the new methods and of the prices'
//! origins (data/economy/price-origin.toml). Keys only: the screen writes the
//! sentences.
use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{SaveData, new_method};

const DATA: &str = include_str!("../../../data/economy/price-origin.toml");

/// The market components that have a new method (new-methods.toml).
const COMPONENTS: [&str; 3] = ["H2SO4", "Na2CO3", "caustic_soda"];

/// Where a reference price comes from [simplification]: one rule over the
/// price ledger (price-origin.toml header).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceOrigin {
    /// A record of the base era or its direct conversion.
    Source,
    /// Worked out from the feeds and labour.
    Estimate,
    /// A placeholder without a source.
    Provisional,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    code: String,
    #[allow(dead_code)]
    ledger: String,
    origin: PriceOrigin,
    link: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    wares: Vec<Row>,
}

fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let file: File = toml::from_str(DATA).expect("price-origin.toml parses");
        assert_eq!(file.schema_version, 1, "price-origin.toml schema");
        file.wares
    })
}

/// A ware's price origin and the price-links code it is computed from every
/// day (the data's rows, for the tests).
pub fn price_origin_rows() -> Vec<(String, String, PriceOrigin, Option<String>)> {
    rows()
        .iter()
        .map(|r| (r.code.clone(), r.ledger.clone(), r.origin, r.link.clone()))
        .collect()
}

/// What a new game's market screen shows of the new methods in a city.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NewMethodView {
    /// M, the new method's capacity in kg a day, by market component (0: none yet).
    pub capacity_kg: BTreeMap<String, f64>,
    /// The origin of each market ware's reference price.
    pub origin: BTreeMap<String, PriceOrigin>,
    /// The wares whose price is worked out every day from the basic chemicals'.
    pub daily: Vec<String>,
}

pub(crate) fn view(data: &SaveData, region: u32) -> Option<NewMethodView> {
    if !new_method::started(data) {
        return None;
    }
    Some(NewMethodView {
        capacity_kg: COMPONENTS
            .iter()
            .map(|c| ((*c).to_owned(), new_method::capacity_kg(data, region, c)))
            .collect(),
        origin: rows().iter().map(|r| (r.code.clone(), r.origin)).collect(),
        daily: rows()
            .iter()
            .filter(|r| r.link.is_some())
            .map(|r| r.code.clone())
            .collect(),
    })
}
