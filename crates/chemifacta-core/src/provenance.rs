//! Shared numeric evidence and explicit, inclusive applicability limits.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    element::{Element, WeightClassification},
    units::{Pressure, Temperature},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Classification {
    Evaluated,
    Empirical,
    Theoretical,
    Estimated,
    Simplification,
    Conventional,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}

impl Range {
    pub const fn point(value: f64) -> Self {
        Self {
            min: value,
            max: value,
        }
    }

    pub fn contains(self, value: f64) -> bool {
        value.is_finite() && value >= self.min && value <= self.max
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conditions {
    pub temperature: Temperature,
    pub pressure: Pressure,
    /// Molality-based ionic strength, mol/kg solvent. `None` means unspecified.
    pub ionic_strength_mol_kg: Option<f64>,
}

impl Conditions {
    pub const fn standard() -> Self {
        Self {
            temperature: Temperature(298.15),
            pressure: Pressure(100_000.0),
            ionic_strength_mol_kg: Some(0.0),
        }
    }

    pub fn validate(self) -> Result<(), ProvenanceError> {
        if !self.temperature.0.is_finite() || self.temperature.0 <= 0.0 {
            return Err(ProvenanceError::Invalid(
                "temperature must be finite and positive".into(),
            ));
        }
        if !self.pressure.0.is_finite() || self.pressure.0 <= 0.0 {
            return Err(ProvenanceError::Invalid(
                "pressure must be finite and positive".into(),
            ));
        }
        if self
            .ionic_strength_mol_kg
            .is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err(ProvenanceError::Invalid(
                "ionic strength must be finite and nonnegative".into(),
            ));
        }
        Ok(())
    }
}

/// `None` means that this datum states no restriction for that coordinate;
/// it is not evidence of universal physical validity. A specified range requires
/// the corresponding condition to be supplied, including ionic strength.
#[derive(Debug, Default, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub temperature_k: Option<Range>,
    pub pressure_pa: Option<Range>,
    pub ionic_strength_mol_kg: Option<Range>,
}

impl Validity {
    pub fn validate(self) -> Result<(), ProvenanceError> {
        for (name, range, strictly_positive) in [
            ("temperature", self.temperature_k, true),
            ("pressure", self.pressure_pa, true),
            ("ionic strength", self.ionic_strength_mol_kg, false),
        ] {
            if let Some(r) = range
                && (!r.min.is_finite()
                    || !r.max.is_finite()
                    || r.min > r.max
                    || r.min < 0.0
                    || (strictly_positive && r.min == 0.0))
            {
                return Err(ProvenanceError::Invalid(format!("invalid {name} range")));
            }
        }
        Ok(())
    }

    pub fn check(self, conditions: Conditions) -> Result<(), ProvenanceError> {
        self.validate()?;
        conditions.validate()?;
        for (coordinate, range, value) in [
            (
                "temperature (K)",
                self.temperature_k,
                Some(conditions.temperature.0),
            ),
            (
                "pressure (Pa)",
                self.pressure_pa,
                Some(conditions.pressure.0),
            ),
            (
                "ionic strength (mol/kg)",
                self.ionic_strength_mol_kg,
                conditions.ionic_strength_mol_kg,
            ),
        ] {
            if let Some(range) = range {
                let value = value.ok_or(ProvenanceError::Unspecified(coordinate))?;
                if !range.contains(value) {
                    return Err(ProvenanceError::OutsideValidity {
                        coordinate,
                        value,
                        min: range.min,
                        max: range.max,
                    });
                }
            }
        }
        Ok(())
    }
}

/// Units are supplied by the owning property (e.g. J/mol for formation enthalpy).
/// Uncertainty is absolute, in the same units; no coverage level is inferred.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumericDatum {
    pub value: f64,
    pub source: String,
    pub classification: Classification,
    pub validity: Validity,
    pub uncertainty: Option<f64>,
    pub notes: Option<String>,
}

impl NumericDatum {
    pub fn validate(&self) -> Result<(), ProvenanceError> {
        if !self.value.is_finite()
            || self.source.trim().is_empty()
            || self.uncertainty.is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err(ProvenanceError::Invalid(
                "nonfinite value, invalid uncertainty, or empty source".into(),
            ));
        }
        self.validity.validate()
    }

    pub fn at(&self, conditions: Conditions) -> Result<f64, ProvenanceError> {
        self.validate()?;
        self.validity.check(conditions)?;
        Ok(self.value)
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ProvenanceError {
    #[error("invalid numeric provenance: {0}")]
    Invalid(String),
    #[error("condition {0} is required but unspecified")]
    Unspecified(&'static str),
    #[error("{coordinate}={value} is outside [{min}, {max}]")]
    OutsideValidity {
        coordinate: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
}

impl Element {
    /// Adapt M1 without substituting a mass number for an undefined atomic weight.
    /// M1 `Measured` represents an evaluated CIAAW abridged standard weight.
    pub fn atomic_weight_datum(&self) -> Option<NumericDatum> {
        let classification = match self.classification {
            WeightClassification::Measured => Classification::Evaluated,
            WeightClassification::Conventional => Classification::Conventional,
            WeightClassification::Undefined => return None,
        };
        Some(NumericDatum {
            value: self.atomic_weight?,
            source: self.source.clone(),
            classification,
            validity: Validity::default(),
            uncertainty: self.uncertainty,
            notes: self.notes.clone(),
        })
    }
}
