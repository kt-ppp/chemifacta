//! What is seen of a lot on the organic bench: no composition. The tar cuts'
//! float or sink follows the measured gravities of the works cuts, and
//! crystals on cooling follow their naphthalene and anthracene
//! (docs/core/ORG1c.md).

use serde::{Deserialize, Serialize};

use super::{
    DISTILLATE_CUT_MATERIAL, PITCH_MATERIAL, StillError,
    binary::{ETHANOL_RECORD, WATER_RECORD},
    data, tar,
};
use crate::{element::ElementTable, ledger::Ledger, metallurgy::lot::Lot, organic::OrganicLot};

const SOLID_ON_COOLING: [&str; 2] = ["substance.naphthalene", "substance.anthracene"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceKind {
    /// A clear colourless liquid (ethanol, water or both).
    ClearLiquid,
    /// A raw coal tar as it comes from the retort.
    BlackTar,
    /// A tar oil.
    TarOil,
    /// The "green oil" of the anthracene cut.
    GreenOil,
    /// Tar left in the still before all the oils came over.
    TarResidue,
    /// Pitch.
    BlackPitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrganicView {
    pub appearance: AppearanceKind,
    /// On water: floats, sinks, or not tried (mixes with it, or a mixed cut).
    pub floats_on_water: Option<bool>,
    /// Solid crystals separate when it cools.
    pub crystals_on_cooling: bool,
}

impl OrganicView {
    fn plain(appearance: AppearanceKind) -> Self {
        Self {
            appearance,
            floats_on_water: None,
            crystals_on_cooling: false,
        }
    }
}

/// The retort's tar before distillation.
pub fn view_tar_source(lot: &Lot) -> Result<OrganicView, StillError> {
    if tar::tar_mass_kg(lot) > 0.0 {
        Ok(OrganicView::plain(AppearanceKind::BlackTar))
    } else {
        Err(StillError::Range("nothing to observe in this lot"))
    }
}

pub fn view_lot(
    lot: &OrganicLot,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<OrganicView, StillError> {
    let mass = lot.mass_kg(ledger, elements)?;
    if !mass.is_finite() || mass <= 0.0 {
        return Err(StillError::Range("nothing to observe in this lot"));
    }
    let spirit = lot.unidentified.is_empty()
        && lot
            .components
            .iter()
            .all(|c| c.record == ETHANOL_RECORD || c.record == WATER_RECORD);
    if spirit {
        return Ok(OrganicView::plain(AppearanceKind::ClearLiquid));
    }
    if lot.material == PITCH_MATERIAL {
        return Ok(OrganicView::plain(AppearanceKind::BlackPitch));
    }
    let mut solids_kg = 0.0;
    for c in &lot.components {
        if SOLID_ON_COOLING.contains(&c.record.as_str()) {
            let one = OrganicLot {
                components: vec![c.clone()],
                unidentified: Vec::new(),
                polymers: Vec::new(),
                ..lot.clone()
            };
            solids_kg += one.mass_kg(ledger, elements)?;
        }
    }
    let threshold = data::settings()?.tar.solids_on_cooling_fraction;
    let crystals = solids_kg / mass >= threshold;
    let cuts = &data::tar()?.reference_tar.cuts;
    let measured = cuts.iter().find(|c| c.record == lot.material);
    let appearance = match &measured {
        Some(c) if c.id == "anthracene_oil" => AppearanceKind::GreenOil,
        Some(_) => AppearanceKind::TarOil,
        None if lot.material == DISTILLATE_CUT_MATERIAL => AppearanceKind::TarOil,
        None => AppearanceKind::TarResidue,
    };
    Ok(OrganicView {
        appearance,
        floats_on_water: measured.map(|c| c.specific_gravity_max < 1.0),
        crystals_on_cooling: crystals,
    })
}
