//! M1 species identity = composition, net charge, and phase.
//! Isomers and solid polymorphs cannot yet be distinguished.

use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

use thiserror::Error;

use crate::{
    element::ElementTable,
    formula::{Formula, FormulaError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Phase {
    #[serde(rename = "s")]
    Solid,
    #[serde(rename = "l")]
    Liquid,
    #[serde(rename = "g")]
    Gas,
    #[serde(rename = "aq")]
    Aqueous,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unsupported phase {0:?}; expected s, l, g, or aq")]
pub struct PhaseError(pub String);

impl FromStr for Phase {
    type Err = PhaseError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "s" => Ok(Self::Solid),
            "l" => Ok(Self::Liquid),
            "g" => Ok(Self::Gas),
            "aq" => Ok(Self::Aqueous),
            _ => Err(PhaseError(value.to_owned())),
        }
    }
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Solid => "s",
            Self::Liquid => "l",
            Self::Gas => "g",
            Self::Aqueous => "aq",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Species {
    formula: Formula,
    phase: Phase,
}

impl Species {
    pub fn new(formula: Formula, phase: Phase) -> Self {
        Self { formula, phase }
    }

    pub fn parse(
        formula: &str,
        phase: Phase,
        elements: &ElementTable,
    ) -> Result<Self, FormulaError> {
        Ok(Self::new(Formula::parse(formula, elements)?, phase))
    }

    pub fn formula(&self) -> &Formula {
        &self.formula
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }
}
