//! Standard-state thermochemistry at 298.15 K, with explicit local approximations.
//! Aqueous single-ion quantities use H+(aq) = 0 by convention. K is dimensionless
//! and uses activities, not unqualified concentration products.

use std::collections::BTreeMap;

use serde::Deserialize;
use thiserror::Error;

use crate::{
    element::ElementTable,
    provenance::{Conditions, NumericDatum, ProvenanceError, Validity},
    reaction::{Reaction, ReactionError},
    species::{Phase, Species},
};

pub const REFERENCE_TEMPERATURE_K: f64 = 298.15;
pub const STANDARD_PRESSURE_PA: f64 = 100_000.0;
/// Exact SI gas constant N_A k_B, rounded to f64, J/(mol K).
pub const GAS_CONSTANT_J_PER_MOL_K: f64 = 8.314_462_618_153_24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemperatureModel {
    /// No temperature extrapolation; only tabulated reference conditions.
    Reference,
    /// Delta Cp = 0, so reaction H and S retain their reference values.
    ConstantEnthalpy,
    /// Every component Cp is held at its tabulated reference value.
    ConstantHeatCapacity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThermoEntry {
    pub id: String,
    pub name: String,
    pub species: Species,
    pub standard_state: String,
    /// Standard formation enthalpy in J/mol, at the reference temperature.
    pub enthalpy: Option<NumericDatum>,
    /// Standard molar entropy in J/(mol K); conventional for aqueous ions.
    pub entropy: Option<NumericDatum>,
    /// Standard molar Cp in J/(mol K); single-ion partial molar Cp may be negative.
    pub heat_capacity: Option<NumericDatum>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReactionThermodynamics {
    pub delta_h_j_per_mol: f64,
    pub delta_s_j_per_mol_k: f64,
    pub delta_g_j_per_mol: f64,
    pub ln_k: f64,
    pub k: f64,
    pub conditions: Conditions,
    pub temperature_model: TemperatureModel,
    pub validity: Validity,
    /// No uncertainty propagation is implied by these model calculations.
    pub approximation_notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThermoDatabase {
    pub dataset: String,
    pub source: String,
    pub accessed: String,
    pub license_note: String,
    pub approximation_validity: Validity,
    pub approximation_notes: String,
    entries: BTreeMap<Species, ThermoEntry>,
    ids: BTreeMap<String, Species>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: u32,
    dataset: String,
    source: String,
    accessed: String,
    license_note: String,
    approximation_validity: Validity,
    approximation_notes: String,
    species: Vec<EntryDocument>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryDocument {
    id: String,
    name: String,
    formula: String,
    phase: String,
    standard_state: String,
    enthalpy: Option<NumericDatum>,
    entropy: Option<NumericDatum>,
    heat_capacity: Option<NumericDatum>,
    notes: Option<String>,
}

#[derive(Debug, Error)]
pub enum ThermoError {
    #[error("invalid thermochemistry TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid thermochemistry data: {0}")]
    InvalidData(String),
    #[error(transparent)]
    Provenance(#[from] ProvenanceError),
    #[error(transparent)]
    Reaction(#[from] ReactionError),
    #[error("no thermochemistry for {0:?}")]
    MissingSpecies(Species),
    #[error("missing {property} for {species:?}")]
    MissingProperty {
        species: Species,
        property: &'static str,
    },
    #[error("nonfinite or unrepresentable result computing {0}")]
    NumericRange(&'static str),
}

impl ThermoDatabase {
    pub fn builtin() -> Result<Self, ThermoError> {
        Self::from_toml(include_str!("../../../data/thermo.toml"))
    }

    /// Parse a 298.15 K standard-state dataset. Missing numeric properties remain
    /// absent, never silently replaced with zero. Duplicate M1 identities fail.
    pub fn from_toml(input: &str) -> Result<Self, ThermoError> {
        let doc: Document = toml::from_str(input)?;
        if doc.schema_version != 1
            || doc.species.is_empty()
            || [
                &doc.dataset,
                &doc.source,
                &doc.accessed,
                &doc.license_note,
                &doc.approximation_notes,
            ]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(ThermoError::InvalidData(
                "schema, dataset provenance, or entries".into(),
            ));
        }
        doc.approximation_validity.check(Conditions::standard())?;
        // Approximations may extend temperature only, never silently pressure or
        // ionic strength. Both bounds must be explicit in this specialized table.
        if doc.approximation_validity.temperature_k.is_none()
            || doc.approximation_validity.pressure_pa
                != Some(crate::provenance::Range::point(STANDARD_PRESSURE_PA))
            || doc.approximation_validity.ionic_strength_mol_kg
                != Some(crate::provenance::Range::point(0.0))
        {
            return Err(ThermoError::InvalidData(
                "explicit temperature range, p=1 bar and I=0 required".into(),
            ));
        }
        let elements =
            ElementTable::builtin().map_err(|e| ThermoError::InvalidData(e.to_string()))?;
        let mut entries = BTreeMap::new();
        let mut ids = BTreeMap::new();
        for entry in doc.species {
            let phase: Phase = entry
                .phase
                .parse()
                .map_err(|e: crate::species::PhaseError| ThermoError::InvalidData(e.to_string()))?;
            let species = Species::parse(&entry.formula, phase, &elements)
                .map_err(|e| ThermoError::InvalidData(e.to_string()))?;
            if [&entry.id, &entry.name, &entry.standard_state]
                .iter()
                .any(|s| s.trim().is_empty())
                || entries.contains_key(&species)
                || ids.contains_key(&entry.id)
            {
                return Err(ThermoError::InvalidData(format!(
                    "empty or duplicate identity {}",
                    entry.id
                )));
            }
            for datum in [&entry.enthalpy, &entry.entropy, &entry.heat_capacity]
                .into_iter()
                .flatten()
            {
                datum.at(Conditions::standard())?;
                if datum.validity.temperature_k
                    != Some(crate::provenance::Range::point(REFERENCE_TEMPERATURE_K))
                    || datum.validity.pressure_pa
                        != Some(crate::provenance::Range::point(STANDARD_PRESSURE_PA))
                    || (phase == Phase::Aqueous
                        && datum.validity.ionic_strength_mol_kg
                            != Some(crate::provenance::Range::point(0.0)))
                {
                    return Err(ThermoError::InvalidData(format!(
                        "reference validity required for {}",
                        entry.id
                    )));
                }
            }
            ids.insert(entry.id.clone(), species.clone());
            entries.insert(
                species.clone(),
                ThermoEntry {
                    id: entry.id,
                    name: entry.name,
                    species,
                    standard_state: entry.standard_state,
                    enthalpy: entry.enthalpy,
                    entropy: entry.entropy,
                    heat_capacity: entry.heat_capacity,
                    notes: entry.notes,
                },
            );
        }
        Ok(Self {
            dataset: doc.dataset,
            source: doc.source,
            accessed: doc.accessed,
            license_note: doc.license_note,
            approximation_validity: doc.approximation_validity,
            approximation_notes: doc.approximation_notes,
            entries,
            ids,
        })
    }

    pub fn get(&self, species: &Species) -> Option<&ThermoEntry> {
        self.entries.get(species)
    }

    pub fn by_id(&self, id: &str) -> Option<&ThermoEntry> {
        self.ids.get(id).and_then(|s| self.get(s))
    }

    /// Stable M1 species order, independent of input-file insertion order.
    pub fn iter(&self) -> impl Iterator<Item = &ThermoEntry> {
        self.entries.values()
    }

    pub(crate) fn entry(&self, species: &Species) -> Result<&ThermoEntry, ThermoError> {
        self.get(species)
            .ok_or_else(|| ThermoError::MissingSpecies(species.clone()))
    }

    pub(crate) fn conditions_for_model(
        &self,
        conditions: Conditions,
        model: TemperatureModel,
    ) -> Result<Conditions, ThermoError> {
        conditions.validate()?;
        if model == TemperatureModel::Reference {
            Validity {
                temperature_k: Some(crate::provenance::Range::point(REFERENCE_TEMPERATURE_K)),
                pressure_pa: Some(crate::provenance::Range::point(STANDARD_PRESSURE_PA)),
                ionic_strength_mol_kg: Some(crate::provenance::Range::point(0.0)),
            }
            .check(conditions)?;
        } else {
            self.approximation_validity.check(conditions)?;
        }
        Ok(Conditions {
            temperature: crate::units::Temperature(REFERENCE_TEMPERATURE_K),
            ..conditions
        })
    }

    /// Reaction values are per mol of the reaction as written (integer coefficient
    /// scaling changes delta H/S/G and raises K to the same power).
    pub fn reaction(
        &self,
        reaction: &Reaction,
        conditions: Conditions,
        model: TemperatureModel,
    ) -> Result<ReactionThermodynamics, ThermoError> {
        reaction.validate_balance()?;
        let reference = self.conditions_for_model(conditions, model)?;
        let (mut h, mut s, mut cp) = (0.0, 0.0, 0.0);
        for (species, coefficient) in reaction.net_stoichiometry()? {
            if coefficient.unsigned_abs() > (1_u128 << 53) {
                return Err(ThermoError::NumericRange("net coefficient"));
            }
            let n = coefficient as f64;
            let entry = self.entry(&species)?;
            h = finite(
                h + n * property(&entry.enthalpy, &species, "formation enthalpy", reference)?,
                "reaction enthalpy",
            )?;
            s = finite(
                s + n * property(&entry.entropy, &species, "entropy", reference)?,
                "reaction entropy",
            )?;
            if model == TemperatureModel::ConstantHeatCapacity {
                cp = finite(
                    cp + n * property(&entry.heat_capacity, &species, "heat capacity", reference)?,
                    "reaction heat capacity",
                )?;
            }
        }
        let t = conditions.temperature.0;
        if model == TemperatureModel::ConstantHeatCapacity {
            h = finite(h + cp * (t - REFERENCE_TEMPERATURE_K), "corrected enthalpy")?;
            s = finite(
                s + cp * (t / REFERENCE_TEMPERATURE_K).ln(),
                "corrected entropy",
            )?;
        }
        let g = finite(h - t * s, "reaction Gibbs energy")?;
        let ln_k = finite(-g / (GAS_CONSTANT_J_PER_MOL_K * t), "ln K")?;
        let k = finite(ln_k.exp(), "K")?;
        if k == 0.0 {
            return Err(ThermoError::NumericRange("K underflow"));
        }
        let approximate = model != TemperatureModel::Reference;
        Ok(ReactionThermodynamics {
            delta_h_j_per_mol: h,
            delta_s_j_per_mol_k: s,
            delta_g_j_per_mol: g,
            ln_k,
            k,
            conditions,
            temperature_model: model,
            validity: if approximate {
                self.approximation_validity
            } else {
                Validity {
                    temperature_k: Some(crate::provenance::Range::point(REFERENCE_TEMPERATURE_K)),
                    pressure_pa: Some(crate::provenance::Range::point(STANDARD_PRESSURE_PA)),
                    ionic_strength_mol_kg: Some(crate::provenance::Range::point(0.0)),
                }
            },
            approximation_notes: approximate.then(|| self.approximation_notes.clone()),
        })
    }
}

pub(crate) fn property(
    datum: &Option<NumericDatum>,
    species: &Species,
    property: &'static str,
    conditions: Conditions,
) -> Result<f64, ThermoError> {
    datum
        .as_ref()
        .ok_or_else(|| ThermoError::MissingProperty {
            species: species.clone(),
            property,
        })?
        .at(conditions)
        .map_err(ThermoError::from)
}

pub(crate) fn finite(value: f64, context: &'static str) -> Result<f64, ThermoError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ThermoError::NumericRange(context))
    }
}
