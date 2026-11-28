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
#[derive(Debug, Clone)]
pub struct Chemical {
    // Builtin identities already determine the full canonical formula. Keep
    // those strings static so cloning a parcel does not touch an atomic string
    // reference count for every component; arbitrary chemicals still share Arc.
    formula: Option<Arc<str>>,
    phase: Phase,
    model_identity: u8,
}

const MODEL_FORMULAS: [&str; 19] = [
    "", "H2O", "ClH", "O2S", "CaS", "ClNa", "ClK", "Cl2Mg", "ClH4N", "HNaO", "HKO", "Cl^-", "H^+",
    "HO^-", "Na^+", "K^+", "CaCl2", "Mg^2+", "Ca^2+",
];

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
                self.formula() == other.formula()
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
            (self.formula(), self.phase).cmp(&(other.formula(), other.phase))
        }
    }
}

impl Serialize for Chemical {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Wire<'a> {
            formula: &'a str,
            phase: Phase,
        }
        Wire {
            formula: self.formula(),
            phase: self.phase,
        }
        .serialize(s)
    }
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
        let model_identity = model_identity(&normalized);
        Ok(Self {
            model_identity,
            formula: (model_identity == 0).then(|| normalized.into()),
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
        self.formula
            .as_deref()
            .unwrap_or(MODEL_FORMULAS[self.model_identity as usize])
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
        Formula::parse(self.formula(), elements()).expect("validated formula")
    }
    #[inline(always)]
    pub(crate) fn is(&self, formula: &str) -> bool {
        // Model identities in Hill order. Arbitrary public diagnostic queries
        // still go through the same parser/canonicalizer as Chemical::new.
        let identity = model_identity(formula);
        if identity != 0 {
            self.model_identity == identity
        } else {
            self.formula()
                == Self::new(formula, self.phase)
                    .expect("model formula")
                    .formula()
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
            formula: None,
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
    water: OnceLock<Micrograms>,
}
impl Clone for StockData {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
            map: OnceLock::new(),
            fingerprint: OnceLock::new(),
            water: OnceLock::new(),
        }
    }
}
#[derive(Debug, Clone, Default)]
pub struct Stock(Option<Arc<StockData>>);
impl PartialEq for Stock {
    fn eq(&self, other: &Self) -> bool {
        if let (Some(left), Some(right)) = (&self.0, &other.0)
            && Arc::ptr_eq(left, right)
        {
            return true;
        }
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
        state.write_u64(self.fingerprint());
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
    #[inline]
    pub(crate) fn fingerprint(&self) -> u64 {
        self.0
            .as_ref()
            .filter(|d| !d.entries.is_empty())
            .map(|data| {
                *data.fingerprint.get_or_init(|| {
                    // Equal chemicals have equal model identities (or, when
                    // the identity is 0, equal formulas), so this agrees with
                    // Eq without hashing every formula string (W4).
                    let mut hash = FastHasher::default();
                    for (c, m) in &data.entries {
                        if c.model_identity != 0 {
                            hash.write_u64(u64::from(c.model_identity));
                        } else {
                            hash.write(c.formula().as_bytes());
                        }
                        hash.write_u64(c.phase as u64);
                        hash.write_u64(m.0 as u64);
                        hash.write_u64((m.0 >> 64) as u64);
                    }
                    hash.finish()
                })
            })
            .unwrap_or(0)
    }
    /// The same two checked additions and complete-mixing division as a reach
    /// update, keeping temporary arrival/mixed entries off the Arc heap.
    /// `deficit` is the water (µg) withdrawals took from the reach's holdup
    /// (BAL3): the arriving water first restores it, at most all of it, and
    /// only the rest of the arriving volume flows on. With no deficit the
    /// reach discharges exactly its arriving volume, as before.
    pub(crate) fn mix_reach_fast(
        &self,
        upstream: &Self,
        natural: &Self,
        deficit: u128,
        before_water: Micrograms,
        nat_water: Micrograms,
    ) -> Result<(Self, Self, Micrograms, Micrograms)> {
        let up_water = upstream.water_mass().0;
        let water = up_water.checked_add(nat_water.0).ok_or(Error::Overflow)?;
        let available = before_water.0.checked_add(water).ok_or(Error::Overflow)?;
        let outflow = water - deficit.min(water);

        let a = self.items();
        let b = upstream.items();
        let c = natural.items();
        let (mut i, mut j, mut k) = (0, 0, 0);
        let (mut s_sum, mut u_sum, mut n_sum) = (0u128, 0u128, 0u128);
        let cap = a.len().max(b.len()).max(c.len()) + 4;
        let mut remaining = Vec::with_capacity(cap);
        let mut discharged = if outflow != 0 {
            Vec::with_capacity(cap)
        } else {
            Vec::new()
        };
        let (mut rem_water, mut dis_water) = (0u128, 0u128);

        while i < a.len() || j < b.len() || k < c.len() {
            let mut key: Option<&Chemical> = None;
            if let Some((ca, _)) = a.get(i) {
                key = Some(ca);
            }
            if let Some((cb, _)) = b.get(j)
                && key.is_none_or(|cur| cb < cur)
            {
                key = Some(cb);
            }
            if let Some((cc, _)) = c.get(k)
                && key.is_none_or(|cur| cc < cur)
            {
                key = Some(cc);
            }
            let chem = key.expect("non-empty cursor");
            let mut sum = 0u128;
            if let Some((ca, ma)) = a.get(i)
                && ca == chem
            {
                s_sum = s_sum.checked_add(ma.0).ok_or(Error::Overflow)?;
                sum = sum.checked_add(ma.0).ok_or(Error::Overflow)?;
                i += 1;
            }
            if let Some((cb, mb)) = b.get(j)
                && cb == chem
            {
                u_sum = u_sum.checked_add(mb.0).ok_or(Error::Overflow)?;
                sum = sum.checked_add(mb.0).ok_or(Error::Overflow)?;
                j += 1;
            }
            if let Some((cc, mc)) = c.get(k)
                && cc == chem
            {
                n_sum = n_sum.checked_add(mc.0).ok_or(Error::Overflow)?;
                sum = sum.checked_add(mc.0).ok_or(Error::Overflow)?;
                k += 1;
            }
            let is_water = chem.model_identity == 1 && chem.phase == Phase::Liquid;
            let amount = if outflow != 0 {
                sum.checked_mul(outflow).ok_or(Error::Overflow)? / available
            } else {
                0
            };
            let rem = sum - amount;
            if rem != 0 {
                if is_water {
                    rem_water = rem;
                }
                remaining.push((chem.clone(), Micrograms(rem)));
            }
            if amount != 0 {
                if is_water {
                    dis_water = amount;
                }
                discharged.push((chem.clone(), Micrograms(amount)));
            }
        }
        let arrival_total = u_sum.checked_add(n_sum).ok_or(Error::Overflow)?;
        s_sum.checked_add(arrival_total).ok_or(Error::Overflow)?;
        Ok((
            Self::from_sorted_with_water(remaining, Micrograms(rem_water)),
            Self::from_sorted_with_water(discharged, Micrograms(dis_water)),
            Micrograms(water),
            Micrograms(rem_water),
        ))
    }
    #[cfg(test)]
    pub(crate) fn mix_reach(
        &self,
        upstream: &Self,
        natural: &Self,
        deficit: u128,
    ) -> Result<(Self, Self, Micrograms)> {
        let before_water = self.water_mass();
        let nat_water = natural.water_mass();
        let (remaining, discharged, water, _) =
            self.mix_reach_fast(upstream, natural, deficit, before_water, nat_water)?;
        Ok((remaining, discharged, water))
    }
    /// Sum every component for a full inventory audit, without creating and
    /// invalidating an Arc-backed stock for each input compartment.
    pub(crate) fn sum<'a>(stocks: impl Iterator<Item = &'a Self>) -> Result<Self> {
        let mut sum = StockSum::default();
        for stock in stocks {
            sum.add(stock)?;
        }
        sum.finish()
    }
    /// Whether any component is CaS or SO2 (the unsupported-process notes).
    pub(crate) fn has_unsupported(&self) -> bool {
        self.iter()
            .any(|(c, _)| c.model_identity == MODEL_SO2 || c.model_identity == MODEL_CAS)
    }
    fn from_sorted(entries: Vec<(Chemical, Micrograms)>) -> Self {
        if entries.is_empty() {
            Self::default()
        } else {
            Self(Some(Arc::new(StockData {
                entries,
                map: OnceLock::new(),
                fingerprint: OnceLock::new(),
                water: OnceLock::new(),
            })))
        }
    }
    fn from_sorted_with_water(entries: Vec<(Chemical, Micrograms)>, water: Micrograms) -> Self {
        if entries.is_empty() {
            Self::default()
        } else {
            let water_cell = OnceLock::new();
            let _ = water_cell.set(water);
            Self(Some(Arc::new(StockData {
                entries,
                map: OnceLock::new(),
                fingerprint: OnceLock::new(),
                water: water_cell,
            })))
        }
    }
    pub fn items_slice(&self) -> &[(Chemical, Micrograms)] {
        self.items()
    }
    pub fn add_stock(&mut self, other: &Self) -> Result<()> {
        self.add(other)
    }
    pub fn all_gas(&self) -> bool {
        self.items().iter().all(|(c, _)| c.phase == Phase::Gas)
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
        data.water.take();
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
        self.0
            .as_ref()
            .map(|data| *data.water.get_or_init(|| self.mass(Chemical::water_ref())))
            .unwrap_or_default()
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
            return Ok(());
        }
        let a = self.items();
        let b = other.items();
        if a.len() == b.len()
            && self
                .0
                .as_ref()
                .is_some_and(|arc| Arc::strong_count(arc) == 1)
            && a.iter().zip(b.iter()).all(|((ca, _), (cb, _))| ca == cb)
        {
            let mut total = 0u128;
            let mut water = 0u128;
            for ((ca, ma), (_, mb)) in a.iter().zip(b.iter()) {
                let sum = ma.0.checked_add(mb.0).ok_or(Error::Overflow)?;
                total = total.checked_add(sum).ok_or(Error::Overflow)?;
                if ca.model_identity == 1 && ca.phase == Phase::Liquid {
                    water = sum;
                }
            }
            let data = Arc::make_mut(self.0.as_mut().expect("non-empty"));
            for ((_, dst), (_, src)) in data.entries.iter_mut().zip(b.iter()) {
                dst.0 += src.0;
            }
            data.map.take();
            data.fingerprint.take();
            data.water = OnceLock::new();
            let _ = data.water.set(Micrograms(water));
            return Ok(());
        }
        let (mut i, mut j) = (0, 0);
        let mut total = 0u128;
        let mut water = 0u128;
        let mut merged = Vec::with_capacity(a.len() + b.len());
        while i < a.len() || j < b.len() {
            let (chem, mass) = match (a.get(i), b.get(j)) {
                (Some((ca, ma)), Some((cb, mb))) => match ca.cmp(cb) {
                    std::cmp::Ordering::Less => {
                        i += 1;
                        (ca, ma.0)
                    }
                    std::cmp::Ordering::Greater => {
                        j += 1;
                        (cb, mb.0)
                    }
                    std::cmp::Ordering::Equal => {
                        i += 1;
                        j += 1;
                        (ca, ma.0.checked_add(mb.0).ok_or(Error::Overflow)?)
                    }
                },
                (Some((ca, ma)), None) => {
                    i += 1;
                    (ca, ma.0)
                }
                (None, Some((cb, mb))) => {
                    j += 1;
                    (cb, mb.0)
                }
                (None, None) => break,
            };
            total = total.checked_add(mass).ok_or(Error::Overflow)?;
            if chem.model_identity == 1 && chem.phase == Phase::Liquid {
                water = mass;
            }
            merged.push((chem.clone(), Micrograms(mass)));
        }
        let data = Arc::make_mut(self.0.get_or_insert_with(|| Arc::new(StockData::default())));
        data.entries = merged;
        data.map.take();
        data.fingerprint.take();
        data.water = OnceLock::new();
        let _ = data.water.set(Micrograms(water));
        Ok(())
    }
    pub(crate) fn add_scaled(&mut self, other: &Self, count: usize) -> Result<()> {
        for (c, m) in other.iter() {
            self.add_one(
                c.clone(),
                m.0.checked_mul(count as u128).ok_or(Error::Overflow)?,
            )?;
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

const MODEL_SO2: u8 = 3;
const MODEL_CAS: u8 = 4;

/// Running exact sum of many stocks (the full inventory audit). Integer sums
/// of nonnegative terms do not depend on the order of the additions, and a
/// component overflows in some order exactly when its total exceeds u128.
#[derive(Debug)]
pub(crate) struct StockSum {
    // Validated model identities include composition and are unique; phase
    // keeps liquid/gas/aqueous equivalents in separate physical accounts.
    known: [Option<(Chemical, Micrograms)>; 19 * 4],
    entries: Vec<(Chemical, Micrograms)>,
}
impl Default for StockSum {
    fn default() -> Self {
        Self {
            known: std::array::from_fn(|_| None),
            entries: Vec::new(),
        }
    }
}
impl StockSum {
    pub(crate) fn add(&mut self, stock: &Stock) -> Result<()> {
        for (chemical, mass) in stock.iter() {
            if chemical.model_identity != 0 {
                let index = usize::from(chemical.model_identity) * 4 + chemical.phase as usize;
                if let Some((_, sum)) = &mut self.known[index] {
                    sum.0 = sum.0.checked_add(mass.0).ok_or(Error::Overflow)?;
                } else {
                    self.known[index] = Some((chemical.clone(), *mass));
                }
                continue;
            }
            match self.entries.binary_search_by(|(c, _)| c.cmp(chemical)) {
                Ok(i) => {
                    self.entries[i].1.0 = self.entries[i]
                        .1
                        .0
                        .checked_add(mass.0)
                        .ok_or(Error::Overflow)?;
                }
                Err(i) => self.entries.insert(i, (chemical.clone(), *mass)),
            }
        }
        Ok(())
    }
    pub(crate) fn finish(self) -> Result<Stock> {
        let mut entries = self.entries;
        entries.extend(self.known.into_iter().flatten());
        entries.sort_by(|(a, _), (b, _)| a.cmp(b));
        let result = Stock::from_sorted(entries);
        result.total()?;
        Ok(result)
    }
}

/// Small multiplicative hasher for derived fingerprints and in-day memo keys.
/// Hash values never select a result: every hit is confirmed by exact
/// equality, and no map iteration order is used.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct FastHasher(u64);
impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word) ^ ((chunk.len() as u64) << 59));
        }
    }
    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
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
            assert_eq!(
                Formula::parse(chemical.formula(), elements()).unwrap(),
                Formula::parse(left, elements()).unwrap()
            );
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
        assert_eq!(before.water_mass(), Micrograms(5_000_000_000));
        after.add(&Stock::water(2)).unwrap();
        assert_eq!(after.water_mass(), Micrograms(7_000_000_000));
        assert_eq!(before.water_mass(), Micrograms(5_000_000_000));
        assert_eq!(after.entries(), Stock::water(7).entries());
        assert_eq!(map.get(&Stock::water(5)), Some(&1));
        assert_eq!(map.get(&after), None);
        after.remove(&Chemical::water(), 2_000_000_000).unwrap();
        assert_eq!(after.water_mass(), Micrograms(5_000_000_000));
        assert_eq!(map.get(&after), Some(&1));
        let taken = after.withdraw_water(1_000_000_000).unwrap();
        assert_eq!(taken.water_mass(), Micrograms(1_000_000_000));
        assert_eq!(after.water_mass(), Micrograms(4_000_000_000));
    }

    #[test]
    fn fused_reach_matches_original_checked_operations_at_integer_boundaries() {
        let species = [
            Chemical::water(),
            Chemical::new("NaCl", Phase::Aqueous).unwrap(),
            Chemical::new("CaS", Phase::Solid).unwrap(),
            Chemical::new("C2H5Cl", Phase::Aqueous).unwrap(),
            Chemical::new("Na^+", Phase::Aqueous).unwrap(),
        ];
        let amounts = [0, 1, 999_999_999, 1 << 35, 1 << 60, 1 << 100, u128::MAX / 8];
        let mut seed = 0x4348454d_u64;
        for case in 0..2048 {
            let mut sample = || {
                Stock::new(species.iter().map(|c| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    (
                        c.clone(),
                        Micrograms(if case < 1024 {
                            u128::from(seed) % 1_000_000_000_000
                        } else {
                            amounts[(seed >> 32) as usize % amounts.len()]
                        }),
                    )
                }))
                .unwrap()
            };
            let before = sample();
            let upstream = sample();
            let natural = sample();
            // BAL3: a holdup deficit keeps up to the whole arriving water.
            let arriving = upstream
                .water_mass()
                .0
                .saturating_add(natural.water_mass().0);
            for deficit in [
                0,
                arriving / 3,
                arriving,
                arriving.saturating_mul(2),
                u128::MAX,
            ] {
                let original = (|| {
                    let mut arrival = upstream.clone();
                    arrival.add(&natural)?;
                    let water = arrival.water_mass();
                    let mut remaining = before.clone();
                    remaining.add(&arrival)?;
                    let discharged = remaining.withdraw_water(water.0 - deficit.min(water.0))?;
                    Ok((remaining, discharged, water))
                })();
                assert_eq!(before.mix_reach(&upstream, &natural, deficit), original);
            }
        }
    }

    #[test]
    fn audit_sum_and_scaled_input_match_repeated_additions_and_overflow() {
        let components = [
            Chemical::water(),
            Chemical::new("H2O", Phase::Gas).unwrap(),
            Chemical::new("NaCl", Phase::Aqueous).unwrap(),
            Chemical::new("NaCl", Phase::Solid).unwrap(),
            Chemical::new("C2H5Cl", Phase::Liquid).unwrap(),
            Chemical::new("Na2SO4", Phase::Aqueous).unwrap(),
        ];
        for scale in [1, 1 << 60, u128::MAX / 64] {
            let stocks: Vec<_> = components
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    Stock::new([(c.clone(), Micrograms((i as u128 + 1) * scale))]).unwrap()
                })
                .collect();
            let mut expected = Stock::default();
            let result = stocks
                .iter()
                .try_for_each(|s| expected.add(s))
                .map(|_| expected);
            assert_eq!(Stock::sum(stocks.iter()), result);
            assert_eq!(Stock::sum(stocks.iter().rev()), result);
            for count in [0, 1, 2, 9, 100] {
                let mut expected = stocks[0].clone();
                let result = (0..count)
                    .try_for_each(|_| expected.add(&stocks[1]))
                    .map(|_| expected);
                let mut actual = stocks[0].clone();
                assert_eq!(actual.add_scaled(&stocks[1], count).map(|_| actual), result);
            }
        }
        let huge = Stock::new([(Chemical::water(), Micrograms(u128::MAX))]).unwrap();
        assert_eq!(
            Stock::sum([&huge, &Stock::water(1)].into_iter()),
            Err(Error::Overflow)
        );
    }
}
