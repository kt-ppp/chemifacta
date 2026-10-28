use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    sync::{Arc, OnceLock},
};

use chemifacta_core::{element::ElementTable, formula::Formula, species::Species};
use serde::{Deserialize, Deserializer, Serialize, Serializer, ser::SerializeSeq};

use crate::{Error, Result, ensure};

pub(crate) fn elements() -> &'static ElementTable {
    static TABLE: OnceLock<ElementTable> = OnceLock::new();
    TABLE.get_or_init(|| ElementTable::builtin().expect("bundled element table"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Phase {
    Solid,
    Liquid,
    Gas,
    Aqueous,
}

/// Composition/charge/phase identity. Formula spelling is canonical Hill order;
/// it is not a molecular structure, aqueous speciation, or proof of solubility.
#[derive(Debug, Clone, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Chemical {
    #[serde(serialize_with = "serialize_formula")]
    formula: Arc<str>,
    phase: Phase,
    #[serde(skip)]
    model_identity: u8,
}

#[inline(always)]
fn model_identity(formula: &str) -> u8 {
    match formula {
        "H2O" => 1,
        "HCl" | "ClH" => 2,
        "SO2" | "O2S" => 3,
        "CaS" => 4,
        "NaCl" | "ClNa" => 5,
        "KCl" | "ClK" => 6,
        "MgCl2" | "Cl2Mg" => 7,
        "NH4Cl" | "ClH4N" => 8,
        "NaOH" | "HNaO" => 9,
        "KOH" | "HKO" => 10,
        "Cl-" | "Cl^-" => 11,
        "H+" | "H^+" => 12,
        "OH-" | "HO^-" => 13,
        "Na+" | "Na^+" => 14,
        "K+" | "K^+" => 15,
        "CaCl2" => 16,
        "Mg^2+" => 17,
        "Ca^2+" => 18,
        _ => 0,
    }
}
impl PartialEq for Chemical {
    fn eq(&self, other: &Self) -> bool {
        self.phase == other.phase
            && (if self.model_identity != 0 {
                self.model_identity == other.model_identity
            } else {
                self.formula == other.formula
            })
    }
}
impl Eq for Chemical {}
impl PartialOrd for Chemical {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Chemical {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        if self.model_identity != 0 && self.model_identity == other.model_identity {
            self.phase.cmp(&other.phase)
        } else {
            (&self.formula, self.phase).cmp(&(&other.formula, other.phase))
        }
    }
}

fn serialize_formula<S: Serializer>(
    formula: &Arc<str>,
    s: S,
) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(formula)
}

// Validate at the only untrusted construction boundary. Once constructed,
// identity is immutable: stock audits need not reparse it for every cell/day.
impl<'de> Deserialize<'de> for Chemical {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            formula: String,
            phase: Phase,
        }
        let wire = Wire::deserialize(d)?;
        let chemical = Self::new(&wire.formula, wire.phase).map_err(serde::de::Error::custom)?;
        if chemical.formula() != wire.formula {
            return Err(serde::de::Error::custom("noncanonical chemical"));
        }
        Ok(chemical)
    }
}

impl Chemical {
    pub fn new(formula: &str, phase: Phase) -> Result<Self> {
        let parsed =
            Formula::parse(formula, elements()).map_err(|e| Error::Invalid(e.to_string()))?;
        parsed
            .molar_mass(elements())
            .map_err(|e| Error::Invalid(e.to_string()))?;
        let mut composition = parsed.composition().clone();
        let mut normalized = String::new();
        let mut append = |symbol: &str, count: u32| {
            normalized.push_str(symbol);
            if count != 1 {
                normalized.push_str(&count.to_string());
            }
        };
        if let Some(c) = composition.remove("C") {
            append("C", c);
            if let Some(h) = composition.remove("H") {
                append("H", h);
            }
        }
        for (symbol, count) in composition {
            append(&symbol, count);
        }
        let charge = parsed.charge_number();
        if charge != 0 {
            normalized.push('^');
            if charge.unsigned_abs() != 1 {
                normalized.push_str(&charge.unsigned_abs().to_string());
            }
            normalized.push(if charge > 0 { '+' } else { '-' });
        }
        Ok(Self {
            model_identity: model_identity(&normalized),
            formula: normalized.into(),
            phase,
        })
    }
    pub fn from_species(species: &Species) -> Result<Self> {
        use chemifacta_core::species::Phase as P;
        let mut formula = String::new();
        for (symbol, count) in species.formula().composition() {
            formula.push_str(symbol);
            if *count != 1 {
                formula.push_str(&count.to_string());
            }
        }
        let charge = species.formula().charge_number();
        if charge != 0 {
            formula.push_str(&format!(
                "^{}{sign}",
                charge.unsigned_abs(),
                sign = if charge > 0 { '+' } else { '-' }
            ));
        }
        Self::new(
            &formula,
            match species.phase() {
                P::Solid => Phase::Solid,
                P::Liquid => Phase::Liquid,
                P::Gas => Phase::Gas,
                P::Aqueous => Phase::Aqueous,
            },
        )
    }
    pub fn formula(&self) -> &str {
        &self.formula
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub(crate) fn with_phase(&self, phase: Phase) -> Self {
        Self {
            formula: self.formula.clone(),
            phase,
            model_identity: self.model_identity,
        }
    }
    pub(crate) fn parsed(&self) -> Formula {
        Formula::parse(&self.formula, elements()).expect("validated formula")
    }
    #[inline(always)]
    pub(crate) fn is(&self, formula: &str) -> bool {
        // Model identities in Hill order. Arbitrary public diagnostic queries
        // still go through the same parser/canonicalizer as Chemical::new.
        let identity = model_identity(formula);
        if identity != 0 {
            self.model_identity == identity
        } else {
            self.formula
                == Self::new(formula, self.phase)
                    .expect("model formula")
                    .formula
        }
    }
    pub(crate) fn molar_mass_kg(&self) -> f64 {
        self.parsed()
            .molar_mass(elements())
            .expect("validated molar mass")
            .0
    }
    pub(crate) fn water() -> Self {
        Self::water_ref().clone()
    }
    fn water_ref() -> &'static Self {
        static WATER: OnceLock<Chemical> = OnceLock::new();
        WATER.get_or_init(|| Self {
            formula: "H2O".into(),
            phase: Phase::Liquid,
            model_identity: 1,
        })
    }
}

/// Integer micrograms. Decimal-string serde preserves all 128 bits in JSON.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Micrograms(pub u128);
impl TryFrom<String> for Micrograms {
    type Error = String;
    fn try_from(s: String) -> std::result::Result<Self, Self::Error> {
        let n = s.parse::<u128>().map_err(|e| e.to_string())?;
        if n.to_string() != s {
            return Err("noncanonical quantity".into());
        }
        Ok(Self(n))
    }
}
impl From<Micrograms> for String {
    fn from(m: Micrograms) -> Self {
        m.0.to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub chemical: Chemical,
    pub mass: Micrograms,
}

// A BTreeMap allocates a full eleven-key node even for one water component.
// Daily flow creates many tiny stocks, so keep sorted compact entries and build
// the public map view only when a caller actually asks for it.
#[derive(Debug, Default)]
struct StockData {
    entries: Vec<(Chemical, Micrograms)>,
    map: OnceLock<BTreeMap<Chemical, Micrograms>>,
    fingerprint: OnceLock<u64>,
}
impl Clone for StockData {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
            map: OnceLock::new(),
            fingerprint: OnceLock::new(),
        }
    }
}
#[derive(Debug, Clone, Default)]
pub struct Stock(Option<Arc<StockData>>);
impl PartialEq for Stock {
    fn eq(&self, other: &Self) -> bool {
        self.items() == other.items()
    }
}
impl Eq for Stock {}
impl PartialOrd for Stock {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Stock {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.items().cmp(other.items())
    }
}
impl Hash for Stock {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Exact equality still resolves every hash collision. Cached hashes
        // are derived only; map iteration never selects a simulation result.
        let fingerprint = self
            .0
            .as_ref()
            .filter(|d| !d.entries.is_empty())
            .map(|data| {
                *data.fingerprint.get_or_init(|| {
                    let mut hash = std::collections::hash_map::DefaultHasher::new();
                    for (c, m) in &data.entries {
                        c.formula().hash(&mut hash);
                        (c.phase() as u8).hash(&mut hash);
                        m.0.hash(&mut hash);
                    }
                    hash.finish()
                })
            })
            .unwrap_or(0);
        state.write_u64(fingerprint);
    }
}
impl Serialize for Stock {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Entry<'a> {
            chemical: &'a Chemical,
            mass: Micrograms,
        }
        let mut seq = s.serialize_seq(Some(self.items().len()))?;
        for (chemical, mass) in self.iter() {
            seq.serialize_element(&Entry {
                chemical,
                mass: *mass,
            })?;
        }
        seq.end()
    }
}
impl<'de> Deserialize<'de> for Stock {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        Self::try_from(Vec::<Material>::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}
impl TryFrom<Vec<Material>> for Stock {
    type Error = String;
    fn try_from(entries: Vec<Material>) -> std::result::Result<Self, Self::Error> {
        let mut entries_by_chemical = BTreeMap::new();
        for entry in entries {
            if entry.mass.0 == 0
                || entries_by_chemical
                    .insert(entry.chemical, entry.mass)
                    .is_some()
            {
                return Err("zero or duplicate stock entry".into());
            }
        }
        let stock = Self::from_sorted(entries_by_chemical.into_iter().collect());
        stock.total().map_err(|e| e.to_string())?;
        Ok(stock)
    }
}
impl From<Stock> for Vec<Material> {
    fn from(stock: Stock) -> Self {
        stock
            .0
            .map(|data| Arc::unwrap_or_clone(data).entries)
            .unwrap_or_default()
            .into_iter()
            .map(|(chemical, mass)| Material { chemical, mass })
            .collect()
    }
}
impl Stock {
    fn from_sorted(entries: Vec<(Chemical, Micrograms)>) -> Self {
        if entries.is_empty() {
            Self::default()
        } else {
            Self(Some(Arc::new(StockData {
                entries,
                map: OnceLock::new(),
                fingerprint: OnceLock::new(),
            })))
        }
    }
    fn items(&self) -> &[(Chemical, Micrograms)] {
        self.0
            .as_ref()
            .map(|data| data.entries.as_slice())
            .unwrap_or_default()
    }
    pub(crate) fn iter(&self) -> std::slice::Iter<'_, (Chemical, Micrograms)> {
        self.items().iter()
    }
    fn writable(&mut self) -> &mut Vec<(Chemical, Micrograms)> {
        let data = Arc::make_mut(self.0.get_or_insert_with(|| Arc::new(StockData::default())));
        data.map.take();
        data.fingerprint.take();
        &mut data.entries
    }
    pub fn new(entries: impl IntoIterator<Item = (Chemical, Micrograms)>) -> Result<Self> {
        let mut stock = Self::default();
        for (c, m) in entries {
            stock.add_one(c, m.0)?;
        }
        stock.total()?;
        Ok(stock)
    }
    pub fn water(liters: u64) -> Self {
        if liters == 0 {
            Self::default()
        } else {
            Self::from_sorted(vec![(
                Chemical::water(),
                Micrograms(u128::from(liters) * 1_000_000_000),
            )])
        }
    }
    pub fn entries(&self) -> &BTreeMap<Chemical, Micrograms> {
        static EMPTY: OnceLock<BTreeMap<Chemical, Micrograms>> = OnceLock::new();
        match &self.0 {
            Some(data) => data
                .map
                .get_or_init(|| data.entries.iter().cloned().collect()),
            None => EMPTY.get_or_init(BTreeMap::new),
        }
    }
    pub fn mass(&self, chemical: &Chemical) -> Micrograms {
        self.items()
            .binary_search_by(|(c, _)| c.cmp(chemical))
            .map(|i| self.items()[i].1)
            .unwrap_or_default()
    }
    pub fn total(&self) -> Result<Micrograms> {
        Ok(Micrograms(self.iter().try_fold(0_u128, |a, (_, b)| {
            a.checked_add(b.0).ok_or(Error::Overflow)
        })?))
    }
    pub fn water_mass(&self) -> Micrograms {
        self.mass(Chemical::water_ref())
    }
    pub fn water_liters(&self) -> f64 {
        self.water_mass().0 as f64 / 1e9
    }
    pub(crate) fn add_one(&mut self, c: Chemical, mass: u128) -> Result<()> {
        if mass != 0 {
            let entries = self.writable();
            match entries.binary_search_by(|(key, _)| key.cmp(&c)) {
                Ok(i) => {
                    entries[i].1.0 = entries[i].1.0.checked_add(mass).ok_or(Error::Overflow)?
                }
                Err(i) => entries.insert(i, (c, Micrograms(mass))),
            }
        }
        Ok(())
    }
    pub(crate) fn add(&mut self, other: &Self) -> Result<()> {
        if other.items().is_empty() {
            return self.total().map(|_| ());
        }
        if self.items().is_empty() {
            *self = other.clone();
            return self.total().map(|_| ());
        }
        let entries = self.writable();
        for (c, m) in other.iter() {
            match entries.binary_search_by(|(key, _)| key.cmp(c)) {
                Ok(i) => entries[i].1.0 = entries[i].1.0.checked_add(m.0).ok_or(Error::Overflow)?,
                Err(i) => entries.insert(i, (c.clone(), *m)),
            }
        }
        self.total().map(|_| ())
    }
    pub(crate) fn remove(&mut self, c: &Chemical, mass: u128) -> Result<()> {
        if mass == 0 {
            return Ok(());
        }
        let entries = self.writable();
        let i = entries
            .binary_search_by(|(key, _)| key.cmp(c))
            .map_err(|_| Error::Invalid("insufficient material".into()))?;
        let remaining = entries[i]
            .1
            .0
            .checked_sub(mass)
            .ok_or_else(|| Error::Invalid("insufficient material".into()))?;
        if remaining == 0 {
            entries.remove(i);
        } else {
            entries[i].1 = Micrograms(remaining);
        }
        Ok(())
    }
    /// Complete-mixing withdrawal. Preserve the original checked multiplication
    /// even for full drainage, including its overflow rejection boundary.
    pub(crate) fn withdraw_water(&mut self, water: u128) -> Result<Self> {
        let available = self.water_mass().0;
        ensure(water <= available, "water withdrawal exceeds stock")?;
        if water == 0 {
            return Ok(Self::default());
        }
        let mut taken = Vec::with_capacity(self.items().len());
        for (c, m) in self.iter() {
            let amount = m.0.checked_mul(water).ok_or(Error::Overflow)? / available;
            if amount != 0 {
                taken.push((c.clone(), Micrograms(amount)));
            }
        }
        let entries = self.writable();
        for (c, m) in &taken {
            let i = entries
                .binary_search_by(|(key, _)| key.cmp(c))
                .expect("source component");
            entries[i].1.0 -= m.0;
        }
        entries.retain(|(_, m)| m.0 != 0);
        Ok(Self::from_sorted(taken))
    }
    pub(crate) fn validate(&self) -> Result<()> {
        for (_, m) in self.iter() {
            ensure(m.0 > 0, "zero stock")?;
        }
        self.total().map(|_| ())
    }
}

pub(crate) fn rounded_ug(kg: f64) -> Result<u128> {
    // Bound far below the float/u128 cast saturation edge.
    ensure(
        kg.is_finite() && (0.0..=1e20).contains(&kg),
        "mass outside adapter range 0..1e20 kg",
    )?;
    Ok((kg * 1e9).round() as u128)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_identity_fast_paths_match_the_formula_parser_and_ordering() {
        let formulas = [
            "H2O", "OH2", "HCl", "ClH", "SO2", "O2S", "CaS", "NaCl", "KCl", "MgCl2", "NH4Cl",
            "NaOH", "KOH", "Cl-", "H+", "OH-", "Na+", "K+", "CaCl2", "Mg^2+", "Ca^2+", "C2H5Cl",
            "Na2SO4", "H2SO4", "ClO4^-", "H^2+", "Ca",
        ];
        for left in formulas {
            let chemical = Chemical::new(left, Phase::Aqueous).unwrap();
            for right in formulas {
                let other = Chemical::new(right, Phase::Aqueous).unwrap();
                let expected = Formula::parse(left, elements()).unwrap()
                    == Formula::parse(right, elements()).unwrap();
                assert_eq!(chemical.is(right), expected, "{left} vs {right}");
                assert_eq!(chemical == other, expected, "{left} vs {right}");
                assert_eq!(
                    chemical.cmp(&other),
                    chemical.formula().cmp(other.formula())
                );
                assert_ne!(chemical, other.with_phase(Phase::Gas));
            }
        }
    }

    #[test]
    fn lazy_views_and_hashes_do_not_change_keys_and_cow_invalidates_caches() {
        use std::collections::HashMap;
        let before = Stock::water(5);
        #[allow(clippy::mutable_key_type)] // Derived caches are not part of identity.
        let map = HashMap::from([(before.clone(), 1)]);
        assert_eq!(before.entries().len(), 1);
        let mut after = before.clone();
        after.add(&Stock::water(2)).unwrap();
        assert_eq!(after.entries(), Stock::water(7).entries());
        assert_eq!(map.get(&Stock::water(5)), Some(&1));
        assert_eq!(map.get(&after), None);
        after.remove(&Chemical::water(), 2_000_000_000).unwrap();
        assert_eq!(map.get(&after), Some(&1));
    }
}
