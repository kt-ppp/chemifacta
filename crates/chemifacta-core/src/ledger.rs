//! Versioned substance identities and evidence. This registry never changes the
//! active species, reaction models, inventory keys, or their numerical results.
use crate::{
    element::ElementTable,
    provenance::Validity,
    species::{Phase, Species},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};
use thiserror::Error;

mod packs;
pub const VERSION: &str = "ledger-1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Cleared,
    OnHold,
    Unconfirmed,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub citation: String,
    pub url: String,
    pub retrieved: String,
    pub revision: String,
    pub sha256: String,
    pub permission: Permission,
    pub terms_quote: String,
    pub terms_url: String,
    pub scope: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Molecule,
    Ion,
    Element,
    Crystal,
    Amorphous,
    Polymer,
    Material,
    NaturalFeed,
    Family,
    Method,
    Grade,
    Formulation,
    Alias,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    One,
    Two,
    Three,
    Grade,
    Formulation,
    Duplicate,
}
/// No values in an L0 record. Names cannot make a material visible or reactive.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub kind: Kind,
    pub priority: Priority,
    pub domain: String,
    pub source: String,
    pub duplicate_of: Option<String>,
    pub structure: Option<Structure>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    pub formula: Option<String>,
    pub phase: Option<String>,
    pub description: String,
    /// Unknown composition is explicit; never a fictitious fixed molecular formula.
    pub components: Vec<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub namespace: String,
    pub key: String,
    pub record: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    Measured,
    Empirical,
    Theoretical,
    Estimated,
    Simplification,
    Conventional,
    Unspecified,
}
/// Evaluated editing is distinct from the method that generated a value.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Property {
    pub id: String,
    pub record: String,
    pub quantity: String,
    pub unit: String,
    pub source: String,
    pub locator: String,
    pub permission: Permission,
    pub classification: Evidence,
    pub evaluated: bool,
    pub uncertainty: Option<f64>,
    pub legacy: bool,
    pub model: String,
    pub values: Vec<f64>,
    pub validity: Validity,
    pub notes: String,
}
impl Property {
    /// Exact published samples only. Between-node interpolation is a separate
    /// estimated model; parameter vectors are not scalar observations.
    pub fn tabulated_at(
        &self,
        conditions: crate::provenance::Conditions,
    ) -> Result<Option<f64>, LedgerError> {
        self.validity
            .check(conditions)
            .map_err(|e| invalid(e.to_string()))?;
        Ok(match self.model.as_str() {
            "scalar" => self.values.first().copied(),
            "table" => self
                .values
                .as_chunks::<2>()
                .0
                .iter()
                .find(|point| point[0] == conditions.temperature.0)
                .map(|point| point[1]),
            _ => None,
        })
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerStamp {
    pub version: String,
    pub content_hash: String,
}
impl LedgerStamp {
    pub fn current() -> Self {
        static STAMP: OnceLock<LedgerStamp> = OnceLock::new();
        STAMP
            .get_or_init(|| {
                // Change detector, not authentication. Byte order and pack names
                // are fixed; include inherited data as well as the new registry.
                let mut h = 0xcbf29ce484222325_u64;
                for (name, bytes) in packs::ALL.iter().chain(packs::LEGACY.iter()) {
                    for b in name.bytes().chain([0]).chain(bytes.bytes()).chain([0]) {
                        h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
                    }
                }
                for &b in include_bytes!("../../../data/pitzer.dat") {
                    h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
                Self {
                    version: VERSION.into(),
                    content_hash: format!("fnv1a64:{h:016x}"),
                }
            })
            .clone()
    }
    /// Schema compatibility is independent of dataset identity: stable IDs may
    /// be added without invalidating existing saves. Only ledger-1 exists so far.
    pub fn validate(&self) -> Result<(), LedgerError> {
        let current = Self::current();
        let compatible = self.version == current.version;
        if *self != current {
            eprintln!(
                "ledger save compatibility: saved version={:?}, content_hash={:?}; current version={:?}, content_hash={:?}; {}",
                self.version,
                self.content_hash,
                current.version,
                current.content_hash,
                if compatible { "accepted" } else { "rejected" }
            );
        }
        if !compatible {
            return Err(invalid(format!(
                "unsupported ledger schema {:?}; supported schema {:?}",
                self.version, current.version
            )));
        }
        Ok(())
    }
}
#[derive(Debug, Clone)]
pub struct Ledger {
    inner: Arc<Inner>,
}
#[derive(Debug)]
struct Inner {
    records: BTreeMap<String, Record>,
    sources: BTreeMap<String, Source>,
    properties: BTreeMap<String, Property>,
    bindings: BTreeMap<(String, String), String>,
    species: BTreeMap<Species, String>,
}
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pack {
    schema_version: u32,
    #[serde(default)]
    records: Vec<Record>,
    #[serde(default)]
    sources: Vec<Source>,
    #[serde(default)]
    properties: Vec<Property>,
    #[serde(default)]
    bindings: Vec<Binding>,
}
#[derive(Debug, Error)]
pub enum LedgerError {
    #[error("invalid ledger TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid ledger: {0}")]
    Invalid(String),
}
fn invalid(message: impl Into<String>) -> LedgerError {
    LedgerError::Invalid(message.into())
}
fn id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 120
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}
fn text(value: &str) -> bool {
    !value.trim().is_empty()
}
impl Ledger {
    pub fn builtin() -> Result<Self, LedgerError> {
        static DB: OnceLock<Result<Ledger, String>> = OnceLock::new();
        DB.get_or_init(|| {
            Self::from_packs(packs::ALL.iter().map(|(_, s)| *s)).map_err(|e| e.to_string())
        })
        .clone()
        .map_err(invalid)
    }
    pub fn from_packs<'a>(packs: impl IntoIterator<Item = &'a str>) -> Result<Self, LedgerError> {
        let mut inner = Inner {
            records: BTreeMap::new(),
            sources: BTreeMap::new(),
            properties: BTreeMap::new(),
            bindings: BTreeMap::new(),
            species: BTreeMap::new(),
        };
        for input in packs {
            let p: Pack = toml::from_str(input)?;
            if p.schema_version != 1 {
                return Err(invalid("pack schema"));
            }
            for r in p.records {
                if !id(&r.id) || inner.records.insert(r.id.clone(), r).is_some() {
                    return Err(invalid("record id/duplicate"));
                }
            }
            for s in p.sources {
                if !id(&s.id) || inner.sources.insert(s.id.clone(), s).is_some() {
                    return Err(invalid("source id/duplicate"));
                }
            }
            for p in p.properties {
                if !id(&p.id) || inner.properties.insert(p.id.clone(), p).is_some() {
                    return Err(invalid("property id/duplicate"));
                }
            }
            for b in p.bindings {
                if !id(&b.namespace)
                    || !text(&b.key)
                    || inner
                        .bindings
                        .insert((b.namespace, b.key), b.record)
                        .is_some()
                {
                    return Err(invalid("binding duplicate"));
                }
            }
        }
        let elements = ElementTable::builtin().map_err(|e| invalid(e.to_string()))?;
        for s in inner.sources.values() {
            if ![
                &s.citation,
                &s.url,
                &s.retrieved,
                &s.revision,
                &s.terms_quote,
                &s.terms_url,
                &s.scope,
            ]
            .into_iter()
            .all(|s| text(s))
                || s.sha256.len() != 64
                || !s.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(invalid(format!("source metadata {}", s.id)));
            }
        }
        for r in inner.records.values() {
            if !text(&r.name)
                || !text(&r.domain)
                || !inner.sources.contains_key(&r.source)
                || r.aliases.iter().any(|s| !text(s))
            {
                return Err(invalid(format!("record metadata {}", r.id)));
            }
            let mut seen = BTreeSet::new();
            let mut cursor = r;
            while let Some(next) = &cursor.duplicate_of {
                if !seen.insert(&cursor.id) {
                    return Err(invalid("alias cycle"));
                }
                cursor = inner
                    .records
                    .get(next)
                    .ok_or_else(|| invalid("missing duplicate target"))?;
            }
            if (r.kind == Kind::Alias) != r.duplicate_of.is_some() {
                return Err(invalid("alias kind/target"));
            }
            if let Some(s) = &r.structure {
                if !text(&s.description)
                    || s.components.iter().any(|c| !inner.records.contains_key(c))
                {
                    return Err(invalid("structure description/components"));
                }
                match (&s.formula, &s.phase) {
                    (Some(f), Some(p)) => {
                        let phase = p.parse::<Phase>().map_err(|e| invalid(e.to_string()))?;
                        let species = Species::parse(f, phase, &elements)
                            .map_err(|e| invalid(e.to_string()))?;
                        // Only the explicitly selected legacy binding defines the old
                        // species identity; other structural states may share a formula.
                        if inner
                            .bindings
                            .contains_key(&("legacy_species".into(), r.id.clone()))
                            && inner.species.insert(species, r.id.clone()).is_some()
                        {
                            return Err(invalid("ambiguous old species"));
                        }
                    }
                    (None, None) => (),
                    _ => return Err(invalid("formula/phase pair")),
                }
            }
        }
        for ((namespace, key), r) in &inner.bindings {
            if namespace == "legacy_species" && key != r {
                return Err(invalid(
                    "legacy species binding must select its own identity",
                ));
            }
            if !inner.records.contains_key(r) {
                return Err(invalid("missing binding target"));
            }
        }
        for p in inner.properties.values() {
            let source = inner
                .sources
                .get(&p.source)
                .ok_or_else(|| invalid("missing property source"))?;
            if !inner.records.contains_key(&p.record)
                || !text(&p.quantity)
                || !text(&p.unit)
                || !text(&p.locator)
                || !text(&p.notes)
                || p.values.is_empty()
                || p.values.iter().any(|x| !x.is_finite())
                || p.uncertainty.is_some_and(|v| !v.is_finite() || v < 0.0)
            {
                return Err(invalid(format!("property metadata {}", p.id)));
            }
            p.validity.validate().map_err(|e| invalid(e.to_string()))?;
            if p.permission == Permission::Cleared && source.permission != Permission::Cleared {
                return Err(invalid("property cannot promote source permission"));
            }
            if !p.legacy
                && (source.permission != Permission::Cleared || p.permission != Permission::Cleared)
            {
                return Err(invalid("new values require cleared permission"));
            }
            if !matches!(
                p.model.as_str(),
                "scalar" | "table" | "shomate" | "parameters"
            ) {
                return Err(invalid("property model"));
            }
            if p.model == "scalar" && p.values.len() != 1 {
                return Err(invalid("scalar arity"));
            }
            if p.model == "shomate" && p.values.len() != 8 {
                return Err(invalid("Shomate arity"));
            }
            if p.model == "table" {
                if p.values.len() < 4 || !p.values.len().is_multiple_of(2) {
                    return Err(invalid("table arity"));
                }
                let mut last = 0.0;
                for point in p.values.as_chunks::<2>().0 {
                    if point[0] <= last {
                        return Err(invalid("table order"));
                    }
                    last = point[0];
                }
                let range = p
                    .validity
                    .temperature_k
                    .ok_or_else(|| invalid("table needs temperature range"))?;
                if range.min != p.values[0] || range.max != p.values[p.values.len() - 2] {
                    return Err(invalid("table range"));
                }
            }
        }
        Ok(Self {
            inner: Arc::new(inner),
        })
    }
    pub fn records(&self) -> impl Iterator<Item = &Record> {
        self.inner.records.values()
    }
    pub fn sources(&self) -> impl Iterator<Item = &Source> {
        self.inner.sources.values()
    }
    pub fn property(&self, id: &str) -> Option<&Property> {
        self.inner.properties.get(id)
    }
    pub fn properties(&self) -> impl Iterator<Item = &Property> {
        self.inner.properties.values()
    }
    pub fn get(&self, id: &str) -> Option<&Record> {
        self.inner.records.get(id)
    }
    /// Check IDs actually used by a save, never all IDs from its old dataset.
    /// Current saves still use legacy species; future ID-based loaders must call
    /// this after validating the stamp, even when the content hashes match.
    pub fn validate_references<'a>(
        &self,
        ids: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), LedgerError> {
        for id in ids {
            if self.get(id).is_none() {
                return Err(invalid(format!("unknown saved ledger ID {id:?}")));
            }
        }
        Ok(())
    }
    pub fn resolve(&self, id: &str) -> Option<&Record> {
        let mut r = self.get(id)?;
        while let Some(next) = &r.duplicate_of {
            r = self.get(next)?;
        }
        Some(r)
    }
    pub fn binding(&self, namespace: &str, key: &str) -> Option<&Record> {
        self.inner
            .bindings
            .get(&(namespace.into(), key.into()))
            .and_then(|r| self.get(r))
    }
    pub fn legacy_species(&self, species: &Species) -> Option<&Record> {
        self.inner.species.get(species).and_then(|r| self.get(r))
    }
    /// L0 name stubs deliberately remain unavailable to the game's view layer.
    pub fn has_properties(&self, id: &str) -> bool {
        self.inner.properties.values().any(|p| p.record == id)
    }
    pub fn permission_counts(&self) -> BTreeMap<(Permission, bool), usize> {
        let mut out = BTreeMap::new();
        for p in self.properties() {
            *out.entry((p.permission, p.legacy)).or_default() += p.values.len();
        }
        out
    }
    pub fn shares_storage(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// Missing application headers are upgraded through serde(current_stamp); an explicitly present header
/// must use a supported schema; a different content hash is logged and accepted.
/// Subsequent saves record the current dataset. The registry is not loaded,
/// copied, or recomputed on daily ticks.
pub fn deserialize_stamp<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<LedgerStamp>, D::Error> {
    let stamp = Option::<LedgerStamp>::deserialize(deserializer)?;
    if let Some(value) = &stamp {
        value.validate().map_err(serde::de::Error::custom)?;
    }
    Ok(current_stamp())
}

/// Upgrade a headerless application archive on its next save.
pub fn current_stamp() -> Option<LedgerStamp> {
    Some(LedgerStamp::current())
}
