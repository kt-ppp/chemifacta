//! Display-independent regional freight. All rates in the bundled catalogue
//! are game simplifications, not measured engineering or safety data.
//! See `docs/logistics/M11.md` for units, boundaries and integration examples.
#![forbid(unsafe_code)]

mod catalog;
mod evaluation;
mod network;
mod pipelines;
mod planning;
mod routing;
mod simulation;
mod water;

pub use catalog::*;
pub use chemifacta_world::{Grams, Position};
pub use evaluation::*;
pub use network::*;
pub use pipelines::*;
pub use planning::*;
pub use routing::*;
pub use simulation::*;
pub use water::*;

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LogisticsError {
    #[error("invalid logistics data: {0}")]
    Invalid(String),
    #[error("unknown logistics object: {0}")]
    Missing(&'static str),
    #[error("no compatible route with sufficient capacity")]
    NoRoute,
    #[error("link daily capacity exceeded")]
    Capacity,
    /// T1: a lot on its way uses the line (it cannot be removed now).
    #[error("a shipment on its way uses this line")]
    InUse,
    #[error("insufficient inventory")]
    Insufficient,
    #[error("integer quantity overflow")]
    Overflow,
    #[error("unsupported save version")]
    SaveVersion,
    #[error(transparent)]
    World(#[from] chemifacta_world::WorldError),
}

pub(crate) fn require(ok: bool, message: &str) -> Result<(), LogisticsError> {
    if ok {
        Ok(())
    } else {
        Err(LogisticsError::Invalid(message.into()))
    }
}
pub(crate) fn add(a: u64, b: u64) -> Result<u64, LogisticsError> {
    a.checked_add(b).ok_or(LogisticsError::Overflow)
}
pub(crate) fn narrow(n: u128) -> Result<u64, LogisticsError> {
    u64::try_from(n).map_err(|_| LogisticsError::Overflow)
}
pub(crate) fn ceil(n: u128, d: u128) -> Result<u64, LogisticsError> {
    require(d != 0, "zero divisor")?;
    narrow(n.div_ceil(d))
}
