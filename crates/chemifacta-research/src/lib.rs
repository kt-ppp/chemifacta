//! Display-independent research. Only player-visible data enters the notebook.
//! Backend replay artifacts live in the separate [`ReplayArchive`].
#![doc = include_str!("../../../docs/research/M4.md")]
pub mod ammonia_recovery;
mod evidence;
mod measured_estimate;
mod notebook;
mod operation;
pub mod preheater;
mod procedure;
mod record;
mod recovery_prediction;
pub mod route_study;
pub mod saved;
mod study;
pub mod sulfuric_acid;
pub mod verification;
pub mod water;
pub mod work;

pub use evidence::*;
pub use notebook::*;
pub use operation::*;
pub use procedure::*;
pub use record::*;
pub use recovery_prediction::{
    FACTORY_RECOVERY, RecoveryPrediction, RecoveryPredictionQuery, RecoveryPredictionScope,
};

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ResearchError {
    #[error("invalid research data: {0}")]
    Invalid(String),
    #[error("missing research item: {0}")]
    Missing(String),
    #[error("duplicate research item: {0}")]
    Duplicate(String),
    #[error("mixed units on {0} axis")]
    MixedUnits(&'static str),
    #[error("no measurements match the graph query")]
    NoMeasurements,
}

pub(crate) fn require(condition: bool, message: &str) -> Result<(), ResearchError> {
    if condition {
        Ok(())
    } else {
        Err(ResearchError::Invalid(message.into()))
    }
}

macro_rules! id {
    ($($name:ident),+ $(,)?) => {$ (
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord,
                 serde::Serialize, serde::Deserialize)]
        pub struct $name(pub u64);
    )+};
}
id!(
    RecordId,
    TemplateId,
    ClaimId,
    EvidenceId,
    PredictionId,
    SampleId
);
