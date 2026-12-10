//! ECON4d: the later wares' prices follow the basic chemicals' prices of the day
//! (data/economy/price-links.toml). A price is its base-era value plus the kg of
//! each basic chemical its cost formula holds times that chemical's change since
//! the base era. With an index of 1 (or none) the price is the base one, bit for
//! bit.
use std::{collections::BTreeMap, sync::OnceLock};

use serde::Deserialize;

use crate::new_method::BasicIndex;

const DATA: &str = include_str!("../../../data/economy/price-links.toml");

/// The least a linked price falls to, of its base-era value: a price never
/// reaches zero [simplification].
const LEAST_SHARE: f64 = 0.01;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    h2so4: f64,
    na2co3: f64,
    naoh: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct Link {
    h2so4: f64,
    na2co3: f64,
    naoh: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    code: String,
    #[serde(default)]
    h2so4: f64,
    #[serde(default)]
    na2co3: f64,
    #[serde(default)]
    naoh: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    reference: Reference,
    links: Vec<Row>,
}

struct Links {
    reference: Reference,
    by_code: BTreeMap<String, Link>,
}

fn links() -> &'static Links {
    static LINKS: OnceLock<Links> = OnceLock::new();
    LINKS.get_or_init(|| {
        let file: File = toml::from_str(DATA).expect("price-links.toml parses");
        assert_eq!(file.schema_version, 1, "price-links.toml schema");
        let mut by_code = BTreeMap::new();
        for row in file.links {
            let link = Link {
                h2so4: row.h2so4,
                na2co3: row.na2co3,
                naoh: row.naoh,
            };
            assert!(
                by_code.insert(row.code.clone(), link).is_none(),
                "price-links.toml: duplicate code {}",
                row.code
            );
        }
        Links {
            reference: file.reference,
            by_code,
        }
    })
}

/// Whether `code` follows the basic chemicals.
pub(crate) fn has(code: &str) -> bool {
    links().by_code.contains_key(code)
}

/// The price of the ware `code` whose base-era price is `base`, at the day's
/// `index` (None: unchanged).
pub fn linked_price(code: &str, base: f64, index: Option<BasicIndex>) -> f64 {
    let Some(index) = index else {
        return base;
    };
    let links = links();
    let Some(link) = links.by_code.get(code) else {
        return base;
    };
    let r = links.reference;
    let delta = link.h2so4 * r.h2so4 * (index.h2so4 - 1.0)
        + link.na2co3 * r.na2co3 * (index.na2co3 - 1.0)
        + link.naoh * r.naoh * (index.naoh - 1.0);
    (base + delta).max(LEAST_SHARE * base)
}
