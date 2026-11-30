//! PET1c (docs/process/PET1c.md): refining crude oil and the oil of retorted
//! shale and cannel coal on a bench — straight distillation by the historical
//! yield tables (plan A: cuts only at the tables' rows), the sulphuric acid
//! and caustic soda treatment with their sludge and spent lye, the fire test
//! of lamp oil, pressing paraffin from chilled heavy oil, and the retorting
//! itself.
//!
//! No molecules are resolved: an oil lot is a set of parts, each the element
//! masses of one cut of one oil (its distillate, the matter the acid takes
//! from it, or its paraffin), with any chemicals the treatments add. Every
//! operation only moves and splits parts and reacts the added chemicals, so
//! elements are conserved and the audit checks it.

pub mod data;
pub mod distill;
pub mod lamp;
pub mod lot;
pub mod plant;
pub mod retort;
pub mod stock;
pub mod treat;
pub mod view;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::element::ElementTable;

pub use lot::{Class, Cut, OilOrigin, Part, PetroleumLot};
pub use retort::{PetroleumSample, RockGround, RockSample};

/// Reference temperature of the heat figures, K.
pub const REFERENCE_K: f64 = 298.15;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RefineError {
    /// A refusal the screen words by its code.
    #[error("petroleum refused: {0}")]
    Refused(&'static str),
    #[error("petroleum data error: {0}")]
    Data(String),
    #[error("petroleum balance: {0}")]
    Balance(String),
}

pub(crate) fn refused<T>(code: &'static str) -> Result<T, RefineError> {
    Err(RefineError::Refused(code))
}

pub(crate) fn require(ok: bool, code: &'static str) -> Result<(), RefineError> {
    if ok { Ok(()) } else { refused(code) }
}

/// Heat of an operation, J: the burner gives `burner_j` = what the
/// condenser takes (`condenser_j`) plus what leaves hot in residues, spent
/// shale or vented gas (`held_j`). Reaction heats are not counted
/// [simplification]. `cooling_j` is heat taken out by chilling.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heat {
    pub burner_j: f64,
    pub condenser_j: f64,
    pub held_j: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cooling_j: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Heat {
    pub fn of(condenser_j: f64, held_j: f64) -> Self {
        Self {
            burner_j: condenser_j + held_j,
            condenser_j,
            held_j,
            cooling_j: 0.0,
        }
    }
    pub fn residual_j(&self) -> f64 {
        self.burner_j - self.condenser_j - self.held_j
    }
}

/// Elements (mol) and unresolved mineral mass (kg, as `unresolved:<record>`)
/// of petroleum lots and metallurgy lots.
pub fn totals(
    oils: &[&PetroleumLot],
    solids: &[&crate::metallurgy::lot::Lot],
    elements: &ElementTable,
) -> Result<BTreeMap<String, f64>, RefineError> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for lot in oils {
        for (e, n) in lot.element_mol(elements)? {
            *out.entry(e).or_default() += n;
        }
    }
    for lot in solids {
        for (e, n) in lot
            .element_mol(elements)
            .map_err(|e| RefineError::Balance(e.to_string()))?
        {
            *out.entry(e).or_default() += n;
        }
        for (record, kg) in lot.unresolved_kg() {
            *out.entry(format!("unresolved:{record}")).or_default() += kg;
        }
    }
    Ok(out)
}

/// Check that the products hold exactly what went in.
pub fn audit(
    inputs: &BTreeMap<String, f64>,
    outputs: &BTreeMap<String, f64>,
) -> Result<(), RefineError> {
    let scale: f64 = inputs.values().map(|v| v.abs()).sum::<f64>().max(1e-12);
    for key in inputs.keys().chain(outputs.keys()) {
        let a = inputs.get(key).copied().unwrap_or(0.0);
        let b = outputs.get(key).copied().unwrap_or(0.0);
        if (a - b).abs() > 1e-10 * scale {
            return Err(RefineError::Balance(format!("{key}: in {a}, out {b}")));
        }
    }
    Ok(())
}
