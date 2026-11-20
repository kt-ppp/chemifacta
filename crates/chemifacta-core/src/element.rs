//! Data-driven element identities and CIAAW abridged relative atomic weights.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeightClassification {
    /// Abridged, evaluated standard weight; not an individual atomic mass.
    Measured,
    /// Single abridged value for an interval-valued standard atomic weight.
    Conventional,
    /// No standard atomic weight is defined; never substituted with a mass number.
    Undefined,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Element {
    pub atomic_number: u8,
    pub symbol: String,
    pub name: String,
    /// Dimensionless relative atomic weight, not kg or an isotope mass number.
    pub atomic_weight: Option<f64>,
    /// Absolute uncertainty as published in the abridged table (not propagated).
    pub uncertainty: Option<f64>,
    pub classification: WeightClassification,
    pub source: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElementTable {
    pub dataset: String,
    pub source: String,
    pub accessed: String,
    pub license_note: String,
    elements: std::sync::Arc<BTreeMap<String, Element>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: u32,
    dataset: String,
    source: String,
    accessed: String,
    license_note: String,
    elements: Vec<Element>,
}

#[derive(Debug, Error)]
pub enum ElementDataError {
    #[error("invalid element TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid element data: {0}")]
    Invalid(String),
}

impl ElementTable {
    /// Parse and validate a complete table of all 118 elements.
    pub fn from_toml(input: &str) -> Result<Self, ElementDataError> {
        let doc: Document = toml::from_str(input)?;
        if doc.schema_version != 1 {
            return Err(ElementDataError::Invalid(
                "unsupported schema_version".into(),
            ));
        }
        if [&doc.dataset, &doc.source, &doc.accessed, &doc.license_note]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(ElementDataError::Invalid(
                "missing dataset provenance".into(),
            ));
        }
        let mut elements = BTreeMap::new();
        let mut numbers = BTreeSet::new();
        for element in doc.elements {
            let mut chars = element.symbol.chars();
            let valid_symbol = chars.next().is_some_and(|c| c.is_ascii_uppercase())
                && chars.all(|c| c.is_ascii_lowercase())
                && element.symbol.len() <= 2;
            let valid_weight = match element.classification {
                WeightClassification::Undefined => {
                    element.atomic_weight.is_none() && element.uncertainty.is_none()
                }
                _ => {
                    element
                        .atomic_weight
                        .is_some_and(|v| v.is_finite() && v > 0.0)
                        && element
                            .uncertainty
                            .is_some_and(|v| v.is_finite() && v > 0.0)
                }
            };
            if !(1..=118).contains(&element.atomic_number)
                || !valid_symbol
                || element.name.trim().is_empty()
                || element.source.trim().is_empty()
                || !valid_weight
                || !numbers.insert(element.atomic_number)
                || elements.contains_key(&element.symbol)
            {
                return Err(ElementDataError::Invalid(format!(
                    "invalid/duplicate identity, weight, or provenance for {} (Z={})",
                    element.symbol, element.atomic_number
                )));
            }
            elements.insert(element.symbol.clone(), element);
        }
        if elements.len() != 118 {
            return Err(ElementDataError::Invalid(format!(
                "expected 118 unique elements, found {}",
                elements.len()
            )));
        }
        Ok(Self {
            dataset: doc.dataset,
            source: doc.source,
            accessed: doc.accessed,
            license_note: doc.license_note,
            elements: std::sync::Arc::new(elements),
        })
    }

    /// Embedded at build time, parsed as TOML at runtime; no network or global state.
    pub fn builtin() -> Result<Self, ElementDataError> {
        static BUILTIN: std::sync::OnceLock<ElementTable> = std::sync::OnceLock::new();
        if let Some(table) = BUILTIN.get() {
            return Ok(table.clone());
        }
        let table = Self::from_toml(include_str!("../../../data/elements.toml"))?;
        let _ = BUILTIN.set(table.clone());
        Ok(table)
    }

    pub fn get(&self, symbol: &str) -> Option<&Element> {
        self.elements.get(symbol)
    }

    pub fn by_atomic_number(&self, number: u8) -> Option<&Element> {
        self.elements.values().find(|e| e.atomic_number == number)
    }

    /// Lexicographic symbol order, stable across runs.
    pub fn iter(&self) -> impl Iterator<Item = &Element> {
        self.elements.values()
    }
}
