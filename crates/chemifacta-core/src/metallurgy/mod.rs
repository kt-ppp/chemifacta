//! MET1b laboratory models. Named lot components are distinct from phases
//! and from measured analyses (e.g. coal fixed carbon is not elemental C).

pub mod assay;
pub mod lot;
pub mod reduction;
pub mod retort;
pub mod thermo;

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
    Balance(&'static str),
    #[error("metallurgy solve did not converge: {0}")]
    Solve(&'static str),
}

fn nonnegative(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= 2e-10 * expected.abs().max(actual.abs()) + 1e-12
}
