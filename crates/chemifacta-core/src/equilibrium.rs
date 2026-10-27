//! Source-verified thermodynamic log10 equilibrium constants at 25 C.
//! Literature constants are used for speciation; thermochemical reconstructions
//! are independent consistency checks, not silent replacements of these data.

use std::collections::BTreeMap;

use serde::Deserialize;
use thiserror::Error;

use crate::{
    provenance::{Classification, Conditions, NumericDatum, ProvenanceError, Range, Validity},
    units::{Pressure, Temperature},
};

#[derive(Debug, Clone, PartialEq)]
pub struct EquilibriumConstant {
    pub id: String,
    /// Dimensionless log10 K in the reaction direction described in `notes`.
    pub log10_k: NumericDatum,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EquilibriumDatabase {
    constants: BTreeMap<String, EquilibriumConstant>,
}

#[derive(Debug, Error)]
pub enum EquilibriumDataError {
    #[error("invalid equilibrium TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid equilibrium data: {0}")]
    Invalid(String),
    #[error("missing equilibrium constant {0}")]
    Missing(String),
    #[error(transparent)]
    Provenance(#[from] ProvenanceError),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: u32,
    constants: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    log10_k: f64,
    source: String,
    notes: String,
    uncertainty: Option<f64>,
}

impl EquilibriumDatabase {
    pub fn builtin() -> Result<Self, EquilibriumDataError> {
        Self::from_toml(include_str!("../../../data/equilibrium.toml"))
    }

    pub fn from_toml(input: &str) -> Result<Self, EquilibriumDataError> {
        let doc: Document = toml::from_str(input)?;
        if doc.schema_version != 1 {
            return Err(EquilibriumDataError::Invalid(
                "schema_version must be 1".into(),
            ));
        }
        let mut constants = BTreeMap::new();
        for row in doc.constants {
            if row.id.trim().is_empty()
                || row.notes.trim().is_empty()
                || constants.contains_key(&row.id)
            {
                return Err(EquilibriumDataError::Invalid(
                    "empty or duplicate identity/notes".into(),
                ));
            }
            let log10_k = NumericDatum {
                value: row.log10_k,
                source: row.source,
                classification: Classification::Evaluated,
                validity: Validity {
                    temperature_k: Some(Range {
                        min: 298.15,
                        max: 298.15,
                    }),
                    pressure_pa: Some(Range {
                        min: 100_000.0,
                        max: 100_000.0,
                    }),
                    ionic_strength_mol_kg: None,
                },
                uncertainty: row.uncertainty,
                notes: Some(format!(
                    "{} Source pressure is 1 atm; use at 1 bar without a pressure correction is a CHEMIFACTA simplification.",
                    row.notes
                )),
            };
            log10_k.validate()?;
            let id = row.id;
            constants.insert(id.clone(), EquilibriumConstant { id, log10_k });
        }
        Ok(Self { constants })
    }

    pub fn get(&self, id: &str) -> Option<&EquilibriumConstant> {
        self.constants.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &EquilibriumConstant> {
        self.constants.values()
    }

    pub fn log10_k(
        &self,
        id: &str,
        temperature: Temperature,
        pressure: Pressure,
    ) -> Result<f64, EquilibriumDataError> {
        let datum = &self
            .get(id)
            .ok_or_else(|| EquilibriumDataError::Missing(id.to_owned()))?
            .log10_k;
        Ok(datum.at(Conditions {
            temperature,
            pressure,
            ionic_strength_mol_kg: None,
        })?)
    }
}
