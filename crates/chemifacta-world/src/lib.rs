//! Integer, display-independent regional state. See `docs/world/M10.md` for
//! fictional geology, model limits, units, conservation boundaries and APIs.
#![forbid(unsafe_code)]

mod archive;
mod coal;
mod forest;
mod generation;
mod knowledge;
mod landscape;
mod material;
mod model;
mod petroleum;
mod prospect;
mod sampling;
mod simulation;

pub use coal::{COALQUAL_SOURCE, CoalQualRow, CoalSeam, SeamSource, coal_lot};
pub use forest::{ForestAudit, ForestCell, ForestCut, WoodHarvest, wood_analysis};
pub use generation::{GenerationConfig, hot_spring_water, seawater_mg_per_kg_water};
pub use knowledge::*;
pub use material::*;
pub use model::*;
pub use petroleum::*;
pub use prospect::{ProspectSign, SignLevel};
pub use simulation::*;

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorldError {
    #[error("invalid world data: {0}")]
    Invalid(String),
    #[error("unknown world object: {0}")]
    Missing(&'static str),
    #[error("insufficient resource")]
    Insufficient,
    #[error("integer quantity overflow")]
    Overflow,
    #[error("unsupported save version")]
    SaveVersion,
    /// The region kind exists in the planet configuration, but this build has
    /// no generation rule for it (docs/planet/W1.md, TODO list).
    #[error("region generation not implemented: {0}")]
    Unsupported(&'static str),
}

pub(crate) fn require(condition: bool, message: &str) -> Result<(), WorldError> {
    if condition {
        Ok(())
    } else {
        Err(WorldError::Invalid(message.into()))
    }
}

pub(crate) fn add(a: u64, b: u64) -> Result<u64, WorldError> {
    a.checked_add(b).ok_or(WorldError::Overflow)
}

pub(crate) fn narrow(value: u128) -> Result<u64, WorldError> {
    u64::try_from(value).map_err(|_| WorldError::Overflow)
}
