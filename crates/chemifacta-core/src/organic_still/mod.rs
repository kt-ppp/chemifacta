//! ORG1c: the distillation of coal tar into its works cuts (plan A, a measured
//! aggregate, [`tar`]) and the bench still for ethanol and water on
//! Rayleigh's measured equilibrium ([`binary`]), with element, mass, charge
//! and energy audits (docs/design/org1-organic.md decision 3,
//! docs/core/ORG1c.md).
//!
//! Every run splits its feed into receivers, a still residue, an uncondensed
//! vent and the liquid held by the apparatus, so that
//! `receivers + residue + vent + holdup = feed`.

pub mod binary;
pub mod data;
pub mod tar;
pub mod view;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{element::ElementTable, ledger::Ledger, organic::OrganicLot};

/// Reference temperature of the enthalpies, K (liquid at 298.15 K = 0).
pub const REFERENCE_K: f64 = 298.15;

pub const SPIRIT_MIXTURE_MATERIAL: &str = "material.ethanol_water_mixture";
pub const DISTILLATE_CUT_MATERIAL: &str = "material.organic_distillate_cut";
pub const RESIDUE_MATERIAL: &str = "material.organic_still_residue";
pub const VENT_MATERIAL: &str = "material.organic_still_vent";
pub const HOLDUP_MATERIAL: &str = "material.organic_still_holdup";
pub const PITCH_MATERIAL: &str = "material.pitch";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StillError {
    #[error("invalid still input: {0}")]
    Input(&'static str),
    #[error("outside the still data: {0}")]
    Range(&'static str),
    #[error("still data error: {0}")]
    Data(String),
    #[error("still balance: {0}")]
    Balance(String),
}

impl From<crate::organic::OrganicError> for StillError {
    fn from(value: crate::organic::OrganicError) -> Self {
        Self::Balance(value.to_string())
    }
}

/// First-law balance of a run, J (liquids at 298.15 K are zero):
/// `feed + heat_in = cuts + residue + vent + holdup + condenser`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnergyBalance {
    pub feed_j: f64,
    /// Heat given by the burner (not counting losses of the burner itself).
    pub heat_in_j: f64,
    pub cuts_j: f64,
    pub residue_j: f64,
    /// Vapour lost uncondensed.
    pub vent_j: f64,
    pub holdup_j: f64,
    /// Heat removed by the condenser water.
    pub condenser_j: f64,
    pub residual_j: f64,
}

impl EnergyBalance {
    #[allow(clippy::too_many_arguments)]
    pub fn closed(
        feed_j: f64,
        heat_in_j: f64,
        cuts_j: f64,
        residue_j: f64,
        vent_j: f64,
        holdup_j: f64,
        condenser_j: f64,
    ) -> Self {
        Self {
            feed_j,
            heat_in_j,
            cuts_j,
            residue_j,
            vent_j,
            holdup_j,
            condenser_j,
            residual_j: feed_j + heat_in_j - cuts_j - residue_j - vent_j - holdup_j - condenser_j,
        }
    }
}

/// One receiver of a run: what came over while the cut was open. `lot` is
/// `None` when nothing distilled in its temperature window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Receiver {
    /// Lower boundary (the previous cut's upper one); `None` for the first.
    pub lower_k: Option<f64>,
    pub upper_k: f64,
    pub lot: Option<OrganicLot>,
}

/// Result of a distillation run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StillRun {
    pub receivers: Vec<Receiver>,
    pub residue: Option<OrganicLot>,
    pub vent: Option<OrganicLot>,
    pub holdup: Option<OrganicLot>,
    /// Still-head temperature at the first drop (bench still only: the tar
    /// aggregate has no such measurement).
    pub first_drop_k: Option<f64>,
    /// Temperature at which the run stopped.
    pub end_temperature_k: f64,
    pub energy: EnergyBalance,
    pub assumptions: Vec<String>,
}

impl StillRun {
    /// The lots that left the feed, in a fixed order.
    pub fn lots(&self) -> impl Iterator<Item = &OrganicLot> {
        self.receivers
            .iter()
            .filter_map(|r| r.lot.as_ref())
            .chain(self.residue.iter())
            .chain(self.vent.iter())
            .chain(self.holdup.iter())
    }
}

fn totals(
    lots: &[&OrganicLot],
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(BTreeMap<String, f64>, f64, f64, f64), StillError> {
    let mut el = BTreeMap::new();
    let (mut mass, mut charge, mut unresolved) = (0.0, 0.0, 0.0);
    for lot in lots {
        for (symbol, n) in lot.element_mol(ledger, elements)? {
            *el.entry(symbol).or_insert(0.0) += n;
        }
        mass += lot.mass_kg(ledger, elements)?;
        charge += lot.charge_mol(ledger, elements)?;
        unresolved += lot.unresolved_mass_kg();
    }
    Ok((el, mass, charge, unresolved))
}

/// Check that the products of a run hold exactly the feed (elements, mass,
/// charge) and that the first law closes.
pub fn audit(
    feed: &OrganicLot,
    run: &StillRun,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(), StillError> {
    let outputs: Vec<&OrganicLot> = run.lots().collect();
    audit_products(feed, &outputs, &run.energy, ledger, elements)
}

/// [`audit`] for any list of products.
pub fn audit_products(
    feed: &OrganicLot,
    products: &[&OrganicLot],
    energy: &EnergyBalance,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(), StillError> {
    let (in_el, in_mass, in_q, in_unresolved) = totals(&[feed], ledger, elements)?;
    let (out_el, out_mass, out_q, out_unresolved) = totals(products, ledger, elements)?;
    let scale: f64 = in_el.values().map(|v| v.abs()).sum::<f64>().max(1e-12);
    for symbol in in_el.keys().chain(out_el.keys()) {
        let a = in_el.get(symbol).copied().unwrap_or(0.0);
        let b = out_el.get(symbol).copied().unwrap_or(0.0);
        if (a - b).abs() > 1e-10 * scale {
            return Err(StillError::Balance(format!(
                "element {symbol}: feed {a} mol, products {b} mol"
            )));
        }
    }
    if (in_mass - out_mass).abs() > 1e-10 * in_mass.max(1e-12) {
        return Err(StillError::Balance(format!(
            "mass: feed {in_mass} kg, products {out_mass} kg"
        )));
    }
    if (in_q - out_q).abs() > 1e-12 * scale || (in_unresolved - out_unresolved).abs() > 1e-12 {
        return Err(StillError::Balance("charge or unresolved mass".into()));
    }
    let heat_scale =
        energy.heat_in_j.abs() + energy.condenser_j.abs() + energy.residue_j.abs() + 1.0;
    if !energy.residual_j.is_finite() || energy.residual_j.abs() > 1e-9 * heat_scale {
        return Err(StillError::Balance(format!(
            "energy residual {} J",
            energy.residual_j
        )));
    }
    Ok(())
}

/// Bench time of a run: setting up, heating at the burner's working power,
/// changing receivers and cooling (RT1).
pub fn run_seconds(run: &StillRun) -> Result<f64, StillError> {
    let t = &data::settings()?.time;
    Ok(t.still_setup_s
        + run.energy.heat_in_j.max(0.0) / t.heater_power_w
        + t.cut_switch_s * run.receivers.len() as f64
        + t.cooling_s)
}

/// Bench time of a total-reflux sample.
pub fn reflux_seconds(settings: &binary::RefluxSettings) -> Result<f64, StillError> {
    let t = &data::settings()?.time;
    Ok(t.still_setup_s + settings.reflux_s + t.cut_switch_s + t.cooling_s)
}
