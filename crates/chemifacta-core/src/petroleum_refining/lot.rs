//! Oil lots: parts of cuts as element masses, with the chemicals the
//! treatments put in.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{RefineError, require};
use crate::{element::ElementTable, formula::Formula, metallurgy::lot::species_molar_mass_formula};

/// Masses below this are dropped, kg.
const TRACE_KG: f64 = 1e-15;

/// Which oil a part came from: PET1b's three crude families and the oils of
/// the two organic beds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OilOrigin {
    Paraffinic,
    Naphthenic,
    SourHeavy,
    Shale,
    Cannel,
}
impl OilOrigin {
    pub fn code(self) -> &'static str {
        match self {
            Self::Paraffinic => "paraffinic",
            Self::Naphthenic => "naphthenic",
            Self::SourHeavy => "sour_heavy",
            Self::Shale => "shale",
            Self::Cannel => "cannel",
        }
    }
    pub fn is_crude(self) -> bool {
        matches!(self, Self::Paraffinic | Self::Naphthenic | Self::SourHeavy)
    }
}

/// The rows of the yield tables, in the order they come over. `Residue` and
/// `Coke` stay in the still; `Gas` is lost uncondensed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cut {
    Naphtha,
    Kerosene,
    Middle,
    Heavy,
    Residue,
    Coke,
    Gas,
}
impl Cut {
    pub const DISTILLABLE: [Cut; 4] = [Cut::Naphtha, Cut::Kerosene, Cut::Middle, Cut::Heavy];
    pub fn code(self) -> &'static str {
        match self {
            Self::Naphtha => "naphtha",
            Self::Kerosene => "kerosene",
            Self::Middle => "middle",
            Self::Heavy => "heavy",
            Self::Residue => "residue",
            Self::Coke => "coke",
            Self::Gas => "gas",
        }
    }
    pub fn parse(code: &str) -> Option<Self> {
        [
            Self::Naphtha,
            Self::Kerosene,
            Self::Middle,
            Self::Heavy,
            Self::Residue,
            Self::Coke,
            Self::Gas,
        ]
        .into_iter()
        .find(|c| c.code() == code)
    }
    pub fn is_distillable(self) -> bool {
        Self::DISTILLABLE.contains(&self)
    }
    /// The ledger material of a lot holding only this cut.
    pub fn material(self) -> &'static str {
        match self {
            Self::Naphtha => "material.petroleum_naphtha",
            Self::Kerosene => "material.petroleum_burning_oil",
            Self::Middle => "material.petroleum_middle_oil",
            Self::Heavy => "material.petroleum_heavy_distillate",
            Self::Residue => "material.petroleum_fuel_residue",
            Self::Coke => "material.petroleum_still_coke",
            Self::Gas => "material.petroleum_still_loss",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// The cut itself.
    Oil,
    /// What the sulphuric acid takes from the unwashed distillate.
    Tar,
    /// Paraffin that separates on chilling (only in the heavy cut).
    Wax,
}

/// One cut of one oil: element masses, kg.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub origin: OilOrigin,
    pub cut: Cut,
    pub class: Class,
    /// PET1e: from slow (cracking) distillation; it keeps its own volume and
    /// fire test, and its paraffin cannot be pressed. Omitted when not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cracked: bool,
    pub elements_kg: BTreeMap<String, f64>,
}
impl Part {
    pub fn key(&self) -> (OilOrigin, Cut, Class, bool) {
        (self.origin, self.cut, self.class, self.cracked)
    }
    pub fn mass_kg(&self) -> f64 {
        self.elements_kg.values().sum()
    }
    fn scaled(&self, factor: f64) -> Self {
        Self {
            origin: self.origin,
            cut: self.cut,
            class: self.class,
            cracked: self.cracked,
            elements_kg: self
                .elements_kg
                .iter()
                .map(|(e, kg)| (e.clone(), kg * factor))
                .collect(),
        }
    }
}

/// The chemicals a petroleum lot may hold.
pub const CHEMICALS: [&str; 5] = ["H2O", "H2SO4", "NH3", "NaOH", "Na2SO4"];

/// A lot on the petroleum bench: oil parts and chemicals (acid, soda, water,
/// ammonia liquor, what is left in a washed oil).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PetroleumLot {
    /// Ledger material record.
    pub record: String,
    /// Sorted by origin, cut, class and cracking, one each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    /// Formula -> kg.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub chemicals_kg: BTreeMap<String, f64>,
}

impl PetroleumLot {
    pub fn new(record: &str) -> Self {
        Self {
            record: record.to_owned(),
            parts: Vec::new(),
            chemicals_kg: BTreeMap::new(),
        }
    }
    pub fn mass_kg(&self) -> f64 {
        self.parts.iter().map(Part::mass_kg).sum::<f64>() + self.chemicals_kg.values().sum::<f64>()
    }
    pub fn is_empty(&self) -> bool {
        self.mass_kg() <= 1e-12
    }
    pub fn chemical_kg(&self, formula: &str) -> f64 {
        self.chemicals_kg.get(formula).copied().unwrap_or(0.0)
    }
    pub fn cut_kg(&self, cut: Cut) -> f64 {
        self.parts
            .iter()
            .filter(|p| p.cut == cut)
            .map(Part::mass_kg)
            .sum()
    }
    pub fn class_kg(&self, class: Class) -> f64 {
        self.parts
            .iter()
            .filter(|p| p.class == class)
            .map(Part::mass_kg)
            .sum()
    }
    /// Add a part, joining one of the same oil, cut, class and cracking.
    pub fn add_part(&mut self, part: Part) {
        if part.mass_kg() <= TRACE_KG {
            return;
        }
        match self.parts.binary_search_by_key(&part.key(), Part::key) {
            Ok(i) => {
                for (e, kg) in part.elements_kg {
                    *self.parts[i].elements_kg.entry(e).or_default() += kg;
                }
            }
            Err(i) => self.parts.insert(i, part),
        }
    }
    pub fn add_chemical(&mut self, formula: &str, kg: f64) {
        if kg > TRACE_KG {
            *self.chemicals_kg.entry(formula.to_owned()).or_default() += kg;
        }
    }
    pub fn merge(&mut self, other: Self) {
        for part in other.parts {
            self.add_part(part);
        }
        for (formula, kg) in other.chemicals_kg {
            self.add_chemical(&formula, kg);
        }
    }
    /// The lot `factor` times over (a plant's day from a unit charge).
    pub fn times(&self, factor: f64) -> Self {
        let mut out = Self::new(&self.record);
        for part in &self.parts {
            out.add_part(part.scaled(factor));
        }
        for (formula, &kg) in &self.chemicals_kg {
            out.add_chemical(formula, kg * factor);
        }
        out
    }
    /// `(fraction of the lot, the rest)`, every part and chemical alike.
    pub fn split(&self, fraction: f64) -> Result<(Self, Self), RefineError> {
        require(
            fraction.is_finite() && fraction > 0.0 && fraction <= 1.0 + 1e-12,
            "short",
        )?;
        let fraction = fraction.min(1.0);
        let mut taken = Self::new(&self.record);
        let mut rest = Self::new(&self.record);
        for part in &self.parts {
            taken.add_part(part.scaled(fraction));
            rest.add_part(part.scaled(1.0 - fraction));
        }
        for (formula, &kg) in &self.chemicals_kg {
            taken.add_chemical(formula, kg * fraction);
            rest.add_chemical(formula, kg - kg * fraction);
        }
        Ok((taken, rest))
    }
    /// `(kg, the rest)`; the whole lot when `kg` is its mass within 1 mg.
    pub fn take_kg(&self, kg: f64) -> Result<(Self, Self), RefineError> {
        let mass = self.mass_kg();
        require(kg.is_finite() && kg > 0.0 && kg <= mass + 1e-6, "short")?;
        if kg >= mass - 1e-6 {
            return Ok((self.clone(), Self::new(&self.record)));
        }
        self.split(kg / mass)
    }

    /// Element amounts, mol.
    pub fn element_mol(
        &self,
        elements: &ElementTable,
    ) -> Result<BTreeMap<String, f64>, RefineError> {
        let data = |e: crate::metallurgy::Error| RefineError::Data(e.to_string());
        let mut out: BTreeMap<String, f64> = BTreeMap::new();
        for part in &self.parts {
            for (symbol, kg) in &part.elements_kg {
                let atom = species_molar_mass_formula(symbol, elements).map_err(data)?;
                *out.entry(symbol.clone()).or_default() += kg / atom;
            }
        }
        for (formula, kg) in &self.chemicals_kg {
            let mol = kg / species_molar_mass_formula(formula, elements).map_err(data)?;
            let parsed =
                Formula::parse(formula, elements).map_err(|e| RefineError::Data(e.to_string()))?;
            for (symbol, count) in parsed.composition() {
                *out.entry(symbol.to_string()).or_default() += mol * f64::from(*count);
            }
        }
        Ok(out)
    }

    pub fn validate(&self, elements: &ElementTable) -> Result<(), RefineError> {
        let bad = |m: &str| Err(RefineError::Data(format!("oil lot: {m}")));
        if !self.record.starts_with("material.") && !self.record.starts_with("species.") {
            return bad("record");
        }
        if !self.parts.windows(2).all(|w| w[0].key() < w[1].key()) {
            return bad("parts out of order");
        }
        for part in &self.parts {
            if part.elements_kg.is_empty()
                || part
                    .elements_kg
                    .iter()
                    .any(|(e, kg)| elements.get(e).is_none() || !kg.is_finite() || *kg < 0.0)
                || (part.class == Class::Wax && part.cut != Cut::Heavy)
                // PET1e: the cracked residue carries the acid's share of it too.
                || (part.class != Class::Oil
                    && !(part.cut.is_distillable() || (part.cracked && part.cut == Cut::Residue)))
            {
                return bad("part");
            }
        }
        if self
            .chemicals_kg
            .iter()
            .any(|(f, kg)| !CHEMICALS.contains(&f.as_str()) || !kg.is_finite() || *kg < 0.0)
        {
            return bad("chemical");
        }
        Ok(())
    }
}
