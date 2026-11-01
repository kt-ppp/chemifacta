//! M12c: process boundaries -> actual freight -> uniform quantity-based costs.
//! No technology flags or site coefficients. See docs/industry/M12c.md.
#![forbid(unsafe_code)]

mod acid;
pub mod capital;
mod evaluation;
pub mod public;
mod research;
pub mod scenario;

pub use acid::*;
pub use evaluation::*;
pub use research::*;

use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IndustryError {
    #[error("invalid industry input: {0}")]
    Invalid(String),
    #[error(transparent)]
    World(#[from] chemifacta_world::WorldError),
    #[error(transparent)]
    Logistics(#[from] chemifacta_logistics::LogisticsError),
    #[error(transparent)]
    Process(#[from] chemifacta_process::ProcessError),
}

pub(crate) fn require(ok: bool, message: &str) -> Result<(), IndustryError> {
    if ok {
        Ok(())
    } else {
        Err(IndustryError::Invalid(message.into()))
    }
}

/// Uniform provisional economy. There is deliberately no site or route field.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Costs {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub salt_per_kg: f64,
    pub limestone_per_kg: f64,
    pub sulfuric_acid_per_kg: f64,
    pub sulfur_per_kg: f64,
    pub carbon_per_kg: f64,
    pub ammonia_per_kg: f64,
    pub water_per_kg: f64,
    pub co2_per_kg: f64,
    pub solid_waste_per_kg: f64,
    pub liquid_waste_per_kg: f64,
    pub hcl_emission_per_kg: f64,
    pub external_heat_per_gj: f64,
}
impl Costs {
    pub fn bundled() -> Result<Self, IndustryError> {
        Self::from_toml(include_str!("../../../data/industry/costs.toml"))
    }
    pub fn from_toml(text: &str) -> Result<Self, IndustryError> {
        let costs: Self =
            toml::from_str(text).map_err(|e| IndustryError::Invalid(e.to_string()))?;
        costs.validate()?;
        Ok(costs)
    }
    pub fn validate(&self) -> Result<(), IndustryError> {
        require(
            self.schema_version == 1
                && self.classification == "game_simplification"
                && !self.source.is_empty(),
            "cost provenance",
        )?;
        require(
            [
                self.salt_per_kg,
                self.limestone_per_kg,
                self.sulfuric_acid_per_kg,
                self.sulfur_per_kg,
                self.carbon_per_kg,
                self.ammonia_per_kg,
                self.water_per_kg,
                self.co2_per_kg,
                self.solid_waste_per_kg,
                self.liquid_waste_per_kg,
                self.hcl_emission_per_kg,
                self.external_heat_per_gj,
            ]
            .into_iter()
            .all(|x| x.is_finite() && x >= 0.0),
            "nonnegative finite costs",
        )
    }
}
