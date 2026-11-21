//! Selected, pinned PHREEQC thermodynamic data for the M3a brine model.
//!
//! Activities use the 1 mol/kg-water standard state. Water activity is explicit
//! in reaction definitions and hydrate dissolution products. These constants
//! are independent of M2's intentionally reference-temperature-only dataset.

use std::collections::BTreeMap;

use serde::Deserialize;
use thiserror::Error;

use crate::{element::ElementTable, formula::Formula, provenance::Range, units::Temperature};

pub const MIN_TEMPERATURE_K: f64 = 273.15;
pub const MAX_TEMPERATURE_K: f64 = 373.15;
pub const REFERENCE_TEMPERATURE_K: f64 = 298.15;
const GAS_CONSTANT_J_PER_MOL_K: f64 = 8.314_462_618_153_24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstantKind {
    AcidDissociation,
    Complexation,
    Henry,
    PhaseDissolution,
}

/// Original source metadata, including a hash of the unmodified upstream file.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrineSource {
    pub id: String,
    pub url: String,
    pub commit: String,
    pub retrieved_on: String,
    pub sha256: String,
    pub bytes: usize,
}

/// A source-direction reaction. Analytical coefficients override both explicit
/// 25 C log K and delta_h, including at 298.15 K, as in PHREEQC.
#[derive(Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceReaction {
    pub id: String,
    pub source_id: String,
    pub first_line: usize,
    pub last_line: usize,
    pub reaction: String,
    pub notes: String,
    pub explicit_log10_k_25: Option<f64>,
    /// A1 + A2*T + A3/T + A4*log10(T) + A5/T^2 + A6*T^2;
    /// trailing omitted coefficients are exactly zero by PHREEQC convention.
    pub analytical: Option<Vec<f64>>,
    /// Source-direction enthalpy, converted to J/mol; used only without an
    /// analytical law. Its constant-enthalpy van't Hoff use is an approximation.
    pub delta_h_j_per_mol: Option<f64>,
    /// Opt-in software envelope for an explicitly selected estimate, not a
    /// source-validated temperature interval. Legacy rows keep their envelope.
    pub temperature_range_k: Option<[f64; 2]>,
}

// Preserve pre-PROC5 debug fingerprints for untouched legacy data rows.
impl std::fmt::Debug for SourceReaction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("SourceReaction");
        d.field("id", &self.id)
            .field("source_id", &self.source_id)
            .field("first_line", &self.first_line)
            .field("last_line", &self.last_line)
            .field("reaction", &self.reaction)
            .field("notes", &self.notes)
            .field("explicit_log10_k_25", &self.explicit_log10_k_25)
            .field("analytical", &self.analytical)
            .field("delta_h_j_per_mol", &self.delta_h_j_per_mol);
        if self.temperature_range_k.is_some() {
            d.field("temperature_range_k", &self.temperature_range_k);
        }
        d.finish()
    }
}

#[derive(Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrineConstant {
    pub id: String,
    pub kind: ConstantKind,
    pub reaction: String,
    pub notes: String,
    /// (source reaction ID, signed multiplier). Inversion negates log K;
    /// summing balanced reactions adds their log K values.
    pub terms: Vec<(String, f64)>,
    /// FAT1b.2: the constant's value at 298.15 K is that of this other
    /// constant (the same reaction); the terms give only the change from
    /// 298.15 K: log K(T) = anchor(298.15) + terms(T) - terms(298.15)
    /// [estimate]. Absent in the bundled rows.
    #[serde(default)]
    pub anchored_to: Option<String>,
}

// Preserve the debug fingerprints of rows without an anchor (the lab's
// manifest hashes the database's Debug output).
impl std::fmt::Debug for BrineConstant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("BrineConstant");
        d.field("id", &self.id)
            .field("kind", &self.kind)
            .field("reaction", &self.reaction)
            .field("notes", &self.notes)
            .field("terms", &self.terms);
        if self.anchored_to.is_some() {
            d.field("anchored_to", &self.anchored_to);
        }
        d.finish()
    }
}

/// Pure-solid dissolution, with water separated from solute products. Formula
/// and species strings follow M1's parser (e.g. Mg^2+, SO4^2-, hydrate dot).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    pub id: String,
    pub formula: String,
    pub products: Vec<(String, f64)>,
    /// Positive for product water, in mol water / mol dissolved solid.
    pub water_coefficient: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrineDataWarning {
    /// The 273.15..373.15 K software envelope is not a source-validated range.
    UnspecifiedSourceTemperatureRange {
        source_reaction_id: String,
    },
    ReferenceTemperatureOnly {
        source_reaction_id: String,
    },
    ConstantEnthalpyApproximation {
        source_reaction_id: String,
    },
    /// The gas constant is fugacity based; replacing fugacity by partial
    /// pressure in atm is the ideal-gas approximation.
    IdealGasFugacityApproximation,
    /// Source standard pressure is 1 atm; no pressure correction is applied.
    StandardPressureOnly,
    /// FAT1b.2: the value at 298.15 K is another constant's; only the change
    /// with temperature comes from this constant's terms [estimate].
    AnchoredAtReferenceTemperature {
        anchor_constant_id: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConstantEvaluation {
    pub log10_k: f64,
    pub warnings: Vec<BrineDataWarning>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrineDatabase {
    sources: BTreeMap<String, BrineSource>,
    source_reactions: BTreeMap<String, SourceReaction>,
    constants: BTreeMap<String, BrineConstant>,
    phases: BTreeMap<String, Phase>,
    unavailable: BTreeMap<String, String>,
}

#[derive(Debug, Error)]
pub enum BrineDataError {
    #[error("invalid brine TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid brine data: {0}")]
    Invalid(String),
    #[error("missing brine equilibrium constant {0}")]
    Missing(String),
    #[error("temperature {temperature_k} K is outside [{min}, {max}] K for {id}")]
    OutsideTemperatureRange {
        id: String,
        temperature_k: f64,
        min: f64,
        max: f64,
    },
    #[error("nonfinite equilibrium calculation for {0}")]
    Nonfinite(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: u32,
    sources: Vec<BrineSource>,
    source_reactions: Vec<SourceReaction>,
    constants: Vec<BrineConstant>,
    phases: Vec<Phase>,
    unavailable: BTreeMap<String, String>,
}

impl BrineDatabase {
    pub fn builtin() -> Result<Self, BrineDataError> {
        static BUILTIN: std::sync::OnceLock<BrineDatabase> = std::sync::OnceLock::new();
        if let Some(db) = BUILTIN.get() {
            return Ok(db.clone());
        }
        let db = Self::from_toml(include_str!("../../../data/brine-equilibria.toml"))?;
        let _ = BUILTIN.set(db.clone());
        Ok(db)
    }

    /// PROC5 opt-in phases. Original M3 data and default phase selection stay
    /// unchanged; purification is at 25 C, downstream van't Hoff is estimated.
    pub fn purification() -> Result<Self, BrineDataError> {
        static PURIFICATION: std::sync::OnceLock<BrineDatabase> = std::sync::OnceLock::new();
        if let Some(db) = PURIFICATION.get() {
            return Ok(db.clone());
        }
        let db = Self::with_purification(include_str!("../../../data/brine-equilibria.toml"))?;
        let _ = PURIFICATION.set(db.clone());
        Ok(db)
    }

    pub fn with_purification(base: &str) -> Result<Self, BrineDataError> {
        Self::from_toml(&format!(
            "{base}\n{}",
            include_str!("../../../data/brine-purification.toml")
        ))
    }

    pub fn from_toml(input: &str) -> Result<Self, BrineDataError> {
        let doc: Document = toml::from_str(input)?;
        if doc.schema_version != 1 {
            return Err(BrineDataError::Invalid("schema_version must be 1".into()));
        }
        let mut db = Self {
            sources: BTreeMap::new(),
            source_reactions: BTreeMap::new(),
            constants: BTreeMap::new(),
            phases: BTreeMap::new(),
            unavailable: doc.unavailable,
        };
        for source in doc.sources {
            if source.id.trim().is_empty()
                || !source.url.starts_with("https://")
                || source.commit.len() != 40
                || !source.commit.bytes().all(|b| b.is_ascii_hexdigit())
                || source.sha256.len() != 64
                || !source.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                || source.retrieved_on.trim().is_empty()
                || source.bytes == 0
                || db.sources.insert(source.id.clone(), source).is_some()
            {
                return Err(BrineDataError::Invalid(
                    "invalid or duplicate source".into(),
                ));
            }
        }
        for row in doc.source_reactions {
            if row.id.trim().is_empty()
                || !db.sources.contains_key(&row.source_id)
                || row.first_line == 0
                || row.last_line < row.first_line
                || row.reaction.trim().is_empty()
                || row.notes.trim().is_empty()
                || row.explicit_log10_k_25.is_some_and(|v| !v.is_finite())
                || row.delta_h_j_per_mol.is_some_and(|v| !v.is_finite())
                || row.temperature_range_k.is_some_and(|[lo, hi]| {
                    !lo.is_finite()
                        || !hi.is_finite()
                        || lo > REFERENCE_TEMPERATURE_K
                        || hi < REFERENCE_TEMPERATURE_K
                        || lo < MIN_TEMPERATURE_K
                        || hi > MAX_TEMPERATURE_K
                })
                || row.analytical.as_ref().is_some_and(|a| {
                    a.is_empty() || a.len() > 6 || a.iter().any(|v| !v.is_finite())
                })
                || (row.analytical.is_none() && row.explicit_log10_k_25.is_none())
                || db.source_reactions.insert(row.id.clone(), row).is_some()
            {
                return Err(BrineDataError::Invalid(
                    "invalid, missing-law, or duplicate source reaction".into(),
                ));
            }
        }
        for row in doc.constants {
            if row.id.trim().is_empty()
                || row.reaction.trim().is_empty()
                || row.notes.trim().is_empty()
                || row.terms.is_empty()
                || row.terms.iter().any(|(id, multiplier)| {
                    !db.source_reactions.contains_key(id)
                        || !multiplier.is_finite()
                        || *multiplier == 0.0
                })
                || db.constants.insert(row.id.clone(), row).is_some()
            {
                return Err(BrineDataError::Invalid(
                    "invalid or duplicate constant".into(),
                ));
            }
        }
        for row in db.constants.values() {
            if let Some(anchor) = &row.anchored_to
                && (anchor == &row.id
                    || !db
                        .constants
                        .get(anchor)
                        .is_some_and(|a| a.anchored_to.is_none() && a.kind == row.kind))
            {
                return Err(BrineDataError::Invalid(format!(
                    "invalid anchor of constant {}",
                    row.id
                )));
            }
        }
        let elements =
            ElementTable::builtin().map_err(|e| BrineDataError::Invalid(e.to_string()))?;
        for phase in doc.phases {
            validate_phase(&phase, &elements)?;
            if !db
                .constants
                .get(&phase.id)
                .is_some_and(|c| c.kind == ConstantKind::PhaseDissolution)
                || db.phases.insert(phase.id.clone(), phase).is_some()
            {
                return Err(BrineDataError::Invalid(
                    "duplicate phase or missing dissolution constant".into(),
                ));
            }
        }
        if db.unavailable.iter().any(|(id, reason)| {
            id.trim().is_empty() || reason.trim().is_empty() || db.constants.contains_key(id)
        }) {
            return Err(BrineDataError::Invalid(
                "invalid unavailable-data note".into(),
            ));
        }
        Ok(db)
    }

    pub fn get(&self, id: &str) -> Option<&BrineConstant> {
        self.constants.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &BrineConstant> {
        self.constants.values()
    }

    pub fn phase(&self, id: &str) -> Option<&Phase> {
        self.phases.get(id)
    }

    pub fn phases(&self) -> impl Iterator<Item = &Phase> {
        self.phases.values()
    }

    pub fn sources(&self) -> impl Iterator<Item = &BrineSource> {
        self.sources.values()
    }

    pub fn source_reactions(&self) -> impl Iterator<Item = &SourceReaction> {
        self.source_reactions.values()
    }

    pub fn missing_reason(&self, id: &str) -> Option<&str> {
        self.unavailable.get(id).map(String::as_str)
    }

    fn constant(&self, id: &str) -> Result<&BrineConstant, BrineDataError> {
        self.get(id)
            .ok_or_else(|| BrineDataError::Missing(id.into()))
    }

    pub fn temperature_range(&self, id: &str) -> Result<Range, BrineDataError> {
        let row = self.constant(id)?;
        let mut range = Range {
            min: MIN_TEMPERATURE_K,
            max: MAX_TEMPERATURE_K,
        };
        for (source_id, _) in &row.terms {
            let source = &self.source_reactions[source_id];
            if source.analytical.is_none() && source.delta_h_j_per_mol.is_none() {
                return Ok(Range::point(REFERENCE_TEMPERATURE_K));
            }
            if let Some([lo, hi]) = source.temperature_range_k {
                range.min = range.min.max(lo);
                range.max = range.max.min(hi);
            }
        }
        Ok(range)
    }

    /// Limitations are inspectable even when an evaluation is rejected.
    pub fn warnings(&self, id: &str) -> Result<Vec<BrineDataWarning>, BrineDataError> {
        let row = self.constant(id)?;
        let mut warnings = vec![BrineDataWarning::StandardPressureOnly];
        for (source_id, _) in &row.terms {
            let source = &self.source_reactions[source_id];
            if source.analytical.is_none() && source.delta_h_j_per_mol.is_none() {
                warnings.push(BrineDataWarning::ReferenceTemperatureOnly {
                    source_reaction_id: source_id.clone(),
                });
            } else {
                warnings.push(BrineDataWarning::UnspecifiedSourceTemperatureRange {
                    source_reaction_id: source_id.clone(),
                });
                if source.analytical.is_none() {
                    warnings.push(BrineDataWarning::ConstantEnthalpyApproximation {
                        source_reaction_id: source_id.clone(),
                    });
                }
            }
        }
        if row.kind == ConstantKind::Henry {
            warnings.push(BrineDataWarning::IdealGasFugacityApproximation);
        }
        if let Some(anchor) = &row.anchored_to {
            warnings.push(BrineDataWarning::AnchoredAtReferenceTemperature {
                anchor_constant_id: anchor.clone(),
            });
        }
        Ok(warnings)
    }

    pub fn log10_k(&self, id: &str, temperature: Temperature) -> Result<f64, BrineDataError> {
        let row = self.constant(id)?;
        let range = self.temperature_range(id)?;
        let t = temperature.0;
        if !range.contains(t) {
            return Err(BrineDataError::OutsideTemperatureRange {
                id: id.into(),
                temperature_k: t,
                min: range.min,
                max: range.max,
            });
        }
        let value = self.terms_log10_k(row, t)? + self.anchor_offset(row)?;
        if !value.is_finite() {
            return Err(BrineDataError::Nonfinite(id.into()));
        }
        Ok(value)
    }

    fn terms_log10_k(&self, row: &BrineConstant, t: f64) -> Result<f64, BrineDataError> {
        let mut value = 0.0;
        for (source_id, multiplier) in &row.terms {
            value += multiplier * source_log10_k(&self.source_reactions[source_id], t)?;
        }
        Ok(value)
    }

    /// anchor(298.15) - terms(298.15) for an anchored constant, else 0.
    fn anchor_offset(&self, row: &BrineConstant) -> Result<f64, BrineDataError> {
        let Some(anchor) = &row.anchored_to else {
            return Ok(0.0);
        };
        let reference = Temperature(REFERENCE_TEMPERATURE_K);
        Ok(self.log10_k(anchor, reference)? - self.terms_log10_k(row, REFERENCE_TEMPERATURE_K)?)
    }

    pub fn evaluate(
        &self,
        id: &str,
        temperature: Temperature,
    ) -> Result<ConstantEvaluation, BrineDataError> {
        Ok(ConstantEvaluation {
            log10_k: self.log10_k(id, temperature)?,
            warnings: self.warnings(id)?,
        })
    }

    /// Activity-based Henry coefficient, mol/(kg-water atm). For gas fugacity f
    /// in atm, gamma_i*m_i = H_i*f. Using partial pressure for f assumes ideal
    /// gas behavior. This returns neither total inorganic carbon nor total NHx.
    pub fn henry_mol_kg_atm(
        &self,
        gas: &str,
        temperature: Temperature,
    ) -> Result<f64, BrineDataError> {
        let id = match gas {
            "co2" => "henry_co2",
            "nh3" => "henry_nh3",
            _ => return Err(BrineDataError::Missing(format!("henry_{gas}"))),
        };
        let value = 10.0_f64.powf(self.log10_k(id, temperature)?);
        if !value.is_finite() || value <= 0.0 {
            return Err(BrineDataError::Nonfinite(id.into()));
        }
        Ok(value)
    }

    pub fn compile_constant(&self, id: &str) -> Result<CompiledConstant<'_>, BrineDataError> {
        let row = self.constant(id)?;
        let range = self.temperature_range(id)?;
        let mut terms = Vec::with_capacity(row.terms.len());
        for (source_id, multiplier) in &row.terms {
            terms.push((&self.source_reactions[source_id], *multiplier));
        }
        Ok(CompiledConstant {
            id: row.id.as_str(),
            range,
            terms,
            offset: self.anchor_offset(row)?,
        })
    }

    pub fn compile_henry(&self, gas: &str) -> Result<CompiledConstant<'_>, BrineDataError> {
        let id = match gas {
            "co2" => "henry_co2",
            "nh3" => "henry_nh3",
            _ => return Err(BrineDataError::Missing(format!("henry_{gas}"))),
        };
        self.compile_constant(id)
    }
}

#[derive(Clone)]
pub struct CompiledConstant<'a> {
    id: &'a str,
    range: Range,
    terms: Vec<(&'a SourceReaction, f64)>,
    /// FAT1b.2: an anchored constant's offset (0 for others).
    offset: f64,
}

impl<'a> CompiledConstant<'a> {
    pub fn log10_k(&self, temperature: Temperature) -> Result<f64, BrineDataError> {
        let t = temperature.0;
        if !self.range.contains(t) {
            return Err(BrineDataError::OutsideTemperatureRange {
                id: self.id.into(),
                temperature_k: t,
                min: self.range.min,
                max: self.range.max,
            });
        }
        let mut value = self.offset;
        for (source, multiplier) in &self.terms {
            value += multiplier * source_log10_k(source, t)?;
        }
        if !value.is_finite() {
            return Err(BrineDataError::Nonfinite(self.id.into()));
        }
        Ok(value)
    }
}

fn source_log10_k(row: &SourceReaction, t: f64) -> Result<f64, BrineDataError> {
    let result = if let Some(a) = &row.analytical {
        let mut coefficients = [0.0; 6];
        coefficients[..a.len()].copy_from_slice(a);
        let [a1, a2, a3, a4, a5, a6] = coefficients;
        a1 + a2 * t + a3 / t + a4 * t.log10() + a5 / (t * t) + a6 * t * t
    } else {
        let log_k = row
            .explicit_log10_k_25
            .ok_or_else(|| BrineDataError::Missing(row.id.clone()))?;
        match row.delta_h_j_per_mol {
            Some(dh) => {
                log_k
                    + dh / (GAS_CONSTANT_J_PER_MOL_K * std::f64::consts::LN_10)
                        * (1.0 / REFERENCE_TEMPERATURE_K - 1.0 / t)
            }
            None => log_k,
        }
    };
    if !result.is_finite() {
        return Err(BrineDataError::Nonfinite(row.id.clone()));
    }
    Ok(result)
}

fn validate_phase(phase: &Phase, elements: &ElementTable) -> Result<(), BrineDataError> {
    let invalid = || BrineDataError::Invalid(format!("unbalanced or invalid phase {}", phase.id));
    if phase.id.trim().is_empty()
        || phase.products.is_empty()
        || !phase.water_coefficient.is_finite()
        || phase.water_coefficient < 0.0
    {
        return Err(invalid());
    }
    let solid = Formula::parse(&phase.formula, elements).map_err(|_| invalid())?;
    if solid.charge_number() != 0 {
        return Err(invalid());
    }
    let mut balance: BTreeMap<String, f64> = solid
        .composition()
        .iter()
        .map(|(e, n)| (e.clone(), -f64::from(*n)))
        .collect();
    let mut charge = 0.0;
    let mut species = std::collections::BTreeSet::new();
    for (formula, n) in &phase.products {
        if !n.is_finite() || *n <= 0.0 || formula == "H2O" || !species.insert(formula) {
            return Err(invalid());
        }
        let parsed = Formula::parse(formula, elements).map_err(|_| invalid())?;
        charge += f64::from(parsed.charge_number()) * n;
        for (element, count) in parsed.composition() {
            *balance.entry(element.clone()).or_default() += f64::from(*count) * n;
        }
    }
    *balance.entry("H".into()).or_default() += 2.0 * phase.water_coefficient;
    *balance.entry("O".into()).or_default() += phase.water_coefficient;
    if !charge.is_finite()
        || charge.abs() > 1e-12
        || balance.values().any(|v| !v.is_finite() || v.abs() > 1e-12)
    {
        return Err(invalid());
    }
    Ok(())
}
