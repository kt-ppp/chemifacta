//! MET1b-1 laboratory metallurgy: phase-resolved USGS thermochemistry, the
//! equilibrium bound of the iron/carbon/lime reaction set (MET1a case A),
//! composition-preserving lots, the carbonization distribution table and the
//! wet gravimetric iron assay. See docs/process/MET1b-1.md.
//!
//! Named lot components are distinct from phases and from measured analyses:
//! coal fixed carbon is a test result, not elemental C.

pub mod amalgam;
pub mod ash;
pub mod assay;
pub mod balance;
pub mod blast_furnace;
pub mod carbonization;
pub mod copper_smelter;
pub mod copper_sulfide;
pub mod equilibrium;
pub mod lead;
pub mod lead_smelt;
pub mod lot;
pub mod mercury;
pub mod nickel;
pub mod parkes;
pub mod reduction;
pub mod retort;
pub mod silver;
pub mod silver_works;
pub mod slag;
pub mod thermo;
pub mod tin;
pub mod zinc;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum Error {
    #[error("invalid metallurgy input: {0}")]
    Input(&'static str),
    #[error("metallurgy model outside supported conditions: {0}")]
    Range(&'static str),
    #[error("metallurgy source data: {0}")]
    Data(String),
    #[error("metallurgy balance did not close: {0}")]
    Balance(String),
    #[error("metallurgy solve did not converge: {0}")]
    Solve(&'static str),
}

pub(crate) fn nonnegative(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}
