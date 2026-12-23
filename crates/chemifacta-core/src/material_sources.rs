//! PH3i (docs/design/ph3i-materials-and-tut3.md 2): where a good or a raw
//! material comes from in the game, for the screen 「製法」. The hand-written
//! ways (a mine, a camp, the merchant, water) are `data/process/material-sources.toml`;
//! the by-products and the intermediate goods a facility makes are read from
//! `data/process/routes.toml`. Keys only; the screen words them.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};

use crate::routes::RouteBook;

pub const SOURCES_TOML: &str = include_str!("../../../data/process/material-sources.toml");

/// The fuels the build forms let the player choose (the page 「燃料」).
pub const FUELS: [&str; 3] = ["coal", "charcoal", "wood"];
/// The code of the page of the fuel.
pub const FUEL_PAGE: &str = "fuel";

/// One way to get a good.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    /// A mine at a surveyed deposit of a mineral (snake_case).
    Mine { deposit: String },
    /// A works that gathers it (`place = "forest"`: it needs a forest).
    Gather {
        works: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<String>,
    },
    /// A works that makes it from its main raw material.
    Make { works: String, from: String },
    /// The city's merchant sells this chemical; the works buy it themselves.
    Buy { chemical: String },
    /// Drawn from a river or a lake near the facility.
    Water,
    /// Made together with the good `of` (a by-product).
    Byproduct { of: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemSources {
    pub key: String,
    #[serde(default)]
    pub source: Vec<Source>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialSources {
    pub schema: u32,
    pub item: Vec<ItemSources>,
}

impl MaterialSources {
    pub fn bundled() -> &'static MaterialSources {
        static BOOK: OnceLock<MaterialSources> = OnceLock::new();
        BOOK.get_or_init(|| Self::parse(SOURCES_TOML).expect("bundled material sources"))
    }

    pub fn parse(source: &str) -> Result<Self, String> {
        let book: Self = toml::from_str(source).map_err(|e| e.to_string())?;
        if book.schema != 1 {
            return Err("material sources: schema".into());
        }
        let mut keys = BTreeSet::new();
        for item in &book.item {
            if !keys.insert(item.key.as_str()) {
                return Err(format!("material sources: {} twice", item.key));
            }
            if item
                .source
                .iter()
                .any(|s| matches!(s, Source::Byproduct { .. }))
            {
                return Err(format!(
                    "material sources: {}: by-products are read from the routes",
                    item.key
                ));
            }
        }
        Ok(book)
    }

    /// The hand-written ways of one item.
    pub fn written(&self, key: &str) -> &[Source] {
        self.item
            .iter()
            .find(|i| i.key == key)
            .map_or(&[], |i| i.source.as_slice())
    }
}

/// What the routes say about an item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Derived {
    /// The goods whose recipes give this item as a by-product.
    pub byproduct_of: BTreeSet<String>,
    /// (works kind, main raw material): the facility of a band that makes the
    /// item as an intermediate good (not the product of the route).
    pub made_by: BTreeSet<(String, String)>,
}

/// Every item of a recipe card of any route, with what the routes say of it.
pub fn derive(book: &RouteBook) -> BTreeMap<String, Derived> {
    let mut items: BTreeMap<String, Derived> = BTreeMap::new();
    for route in &book.routes {
        let bands = book.bands(route);
        for index in 0..bands.len().max(1) {
            let kind = bands
                .get(index)
                .and_then(|band| band.first())
                .map(|step| step.facility.kind.clone());
            for card in book.cards(route, index) {
                for part in [&card.inputs, &card.fuel, &card.targets, &card.byproducts] {
                    for entry in part {
                        items.entry(entry.key.clone()).or_default();
                    }
                }
                for entry in &card.byproducts {
                    if entry.key != route.product {
                        items
                            .entry(entry.key.clone())
                            .or_default()
                            .byproduct_of
                            .insert(route.product.clone());
                    }
                }
                if let (Some(kind), Some(main)) = (&kind, card.inputs.first()) {
                    for entry in &card.targets {
                        if entry.key != route.product && entry.key != main.key {
                            items
                                .entry(entry.key.clone())
                                .or_default()
                                .made_by
                                .insert((kind.clone(), main.key.clone()));
                        }
                    }
                }
            }
        }
    }
    items
}

/// The goods of the routes (each has a page of routes).
pub fn products(book: &RouteBook) -> BTreeSet<String> {
    book.routes.iter().map(|r| r.product.clone()).collect()
}

/// Every way to get `key`: the written ones, the facilities that make it as an
/// intermediate good, and the goods it comes out with.
pub fn sources_of(
    written: &MaterialSources,
    derived: &BTreeMap<String, Derived>,
    key: &str,
) -> Vec<Source> {
    let mut list: Vec<Source> = written.written(key).to_vec();
    if let Some(found) = derived.get(key) {
        for (works, from) in &found.made_by {
            list.push(Source::Make {
                works: works.clone(),
                from: from.clone(),
            });
        }
        for of in &found.byproduct_of {
            list.push(Source::Byproduct { of: of.clone() });
        }
    }
    list
}

/// The raw materials and the intermediate goods the diagrams show (the items
/// that are not a good of a route): each has a page of its own.
pub fn material_pages(book: &RouteBook) -> BTreeSet<String> {
    let goods = products(book);
    derive(book)
        .into_keys()
        .filter(|key| !goods.contains(key))
        .collect()
}

/// The materials of the diagrams (items that are not a good of a route) with
/// no way to get them in the data.
pub fn without_source(book: &RouteBook) -> Vec<String> {
    let written = MaterialSources::bundled();
    let derived = derive(book);
    let goods = products(book);
    derived
        .keys()
        .filter(|key| !goods.contains(*key))
        .filter(|key| sources_of(written, &derived, key).is_empty())
        .cloned()
        .collect()
}
