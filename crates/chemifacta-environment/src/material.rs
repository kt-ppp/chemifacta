use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{element::ElementTable, formula::Formula, species::Species};
use serde::{Deserialize, Serialize};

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
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chemical {
    formula: String,
    phase: Phase,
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
            formula: normalized,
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
    pub(crate) fn parsed(&self) -> Formula {
        Formula::parse(&self.formula, elements()).expect("validated formula")
    }
    pub(crate) fn is(&self, formula: &str) -> bool {
        self.parsed() == Formula::parse(formula, elements()).expect("model formula")
    }
    pub(crate) fn molar_mass_kg(&self) -> f64 {
        self.parsed()
            .molar_mass(elements())
            .expect("validated molar mass")
            .0
    }
    pub(crate) fn water() -> Self {
        Self {
            formula: "H2O".into(),
            phase: Phase::Liquid,
        }
    }
    fn validate(&self) -> Result<()> {
        ensure(
            Self::new(&self.formula, self.phase)? == *self,
            "noncanonical chemical",
        )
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

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Material>", into = "Vec<Material>")]
pub struct Stock(BTreeMap<Chemical, Micrograms>);
impl TryFrom<Vec<Material>> for Stock {
    type Error = String;
    fn try_from(entries: Vec<Material>) -> std::result::Result<Self, Self::Error> {
        let mut stock = Self::default();
        for entry in entries {
            entry.chemical.validate().map_err(|e| e.to_string())?;
            if entry.mass.0 == 0 || stock.0.insert(entry.chemical, entry.mass).is_some() {
                return Err("zero or duplicate stock entry".into());
            }
        }
        stock.total().map_err(|e| e.to_string())?;
        Ok(stock)
    }
}
impl From<Stock> for Vec<Material> {
    fn from(stock: Stock) -> Self {
        stock
            .0
            .into_iter()
            .map(|(chemical, mass)| Material { chemical, mass })
            .collect()
    }
}

impl Stock {
    pub fn new(entries: impl IntoIterator<Item = (Chemical, Micrograms)>) -> Result<Self> {
        let mut stock = Self::default();
        for (c, m) in entries {
            c.validate()?;
            stock.add_one(c, m.0)?;
        }
        stock.total()?;
        Ok(stock)
    }
    pub fn water(liters: u64) -> Self {
        Self(
            BTreeMap::from([(
                Chemical::water(),
                Micrograms(u128::from(liters) * 1_000_000_000),
            )])
            .into_iter()
            .filter(|(_, m)| m.0 != 0)
            .collect(),
        )
    }
    pub fn entries(&self) -> &BTreeMap<Chemical, Micrograms> {
        &self.0
    }
    pub fn mass(&self, chemical: &Chemical) -> Micrograms {
        self.0.get(chemical).copied().unwrap_or_default()
    }
    pub fn total(&self) -> Result<Micrograms> {
        Ok(Micrograms(self.0.values().try_fold(0_u128, |a, b| {
            a.checked_add(b.0).ok_or(Error::Overflow)
        })?))
    }
    pub fn water_mass(&self) -> Micrograms {
        self.mass(&Chemical::water())
    }
    pub fn water_liters(&self) -> f64 {
        self.water_mass().0 as f64 / 1e9
    }
    pub(crate) fn add_one(&mut self, c: Chemical, mass: u128) -> Result<()> {
        if mass != 0 {
            self.0.insert(
                c.clone(),
                Micrograms(self.mass(&c).0.checked_add(mass).ok_or(Error::Overflow)?),
            );
        }
        Ok(())
    }
    pub(crate) fn add(&mut self, other: &Self) -> Result<()> {
        for (c, m) in &other.0 {
            self.add_one(c.clone(), m.0)?;
        }
        self.total()?;
        Ok(())
    }
    pub(crate) fn remove(&mut self, c: &Chemical, mass: u128) -> Result<()> {
        let remaining = self
            .mass(c)
            .0
            .checked_sub(mass)
            .ok_or_else(|| Error::Invalid("insufficient material".into()))?;
        if remaining == 0 {
            self.0.remove(c);
        } else {
            self.0.insert(c.clone(), Micrograms(remaining));
        }
        Ok(())
    }
    /// Complete-mixing withdrawal; floors component shares, retaining every
    /// fractional microgram in the source. Full drainage takes all material.
    pub(crate) fn withdraw_water(&mut self, water: u128) -> Result<Self> {
        let available = self.water_mass().0;
        ensure(water <= available, "water withdrawal exceeds stock")?;
        if water == 0 {
            return Ok(Self::default());
        }
        let mut taken = Self::default();
        for (c, m) in &self.0 {
            taken.add_one(
                c.clone(),
                m.0.checked_mul(water).ok_or(Error::Overflow)? / available,
            )?;
        }
        for (c, m) in &taken.0 {
            self.remove(c, m.0)?;
        }
        Ok(taken)
    }
    pub(crate) fn validate(&self) -> Result<()> {
        for (c, m) in &self.0 {
            c.validate()?;
            ensure(m.0 > 0, "zero stock")?;
        }
        self.total()?;
        Ok(())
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
