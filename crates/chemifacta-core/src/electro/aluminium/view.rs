//! What the bench sees of the aluminium cell and its materials: looks, glow, bubbles and
//! fume, never amounts, ratios or voltages.

use serde::{Deserialize, Serialize};

use super::{
    cell::SmelterCell,
    species::{
        ALF3_POWDER, ALUMINA_POWDER, ALUMINIUM_INGOT, CARBON_ANODE, CRYOLITE_POWDER,
        FLUORSPAR_POWDER, SMELTER_BATH,
    },
};
use crate::{
    electro::Error,
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmelterLook {
    /// White or off-white powder (cryolite, aluminium fluoride, alumina).
    WhitePowder,
    /// Fluorspar, glassy pale grains.
    PaleGlassyGrains,
    /// A block of black carbon.
    BlackCarbonBlock,
    /// A mixed bath, cold: a grey-white heap.
    GreyWhiteHeap,
    /// A bath that is molten: a bright clear liquid.
    GlowingMolten,
    /// Silvery metal.
    SilverMetal,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SmelterLotView {
    pub look: SmelterLook,
}

fn molten(lot: &Lot) -> bool {
    lot.components
        .iter()
        .any(|c| matches!(c, Component::Chemical { phase, .. } if phase == "l"))
}

/// The look of a lot of the aluminium bench's materials, or `None` for other materials.
pub fn view_lot(lot: &Lot) -> Option<SmelterLotView> {
    let look = match lot.material.as_str() {
        CRYOLITE_POWDER | ALF3_POWDER | ALUMINA_POWDER => SmelterLook::WhitePowder,
        FLUORSPAR_POWDER => SmelterLook::PaleGlassyGrains,
        CARBON_ANODE => SmelterLook::BlackCarbonBlock,
        SMELTER_BATH if molten(lot) => SmelterLook::GlowingMolten,
        SMELTER_BATH => SmelterLook::GreyWhiteHeap,
        ALUMINIUM_INGOT => SmelterLook::SilverMetal,
        _ => return None,
    };
    Some(SmelterLotView { look })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmelterCellView {
    pub bath: SmelterLook,
    pub metal_pad: bool,
    /// Bubbles at the anode during the last run.
    pub bubbling: bool,
    /// White fume over the bath during the last run.
    pub fuming: bool,
    /// Sparks and a bright flash at the anode: the last run ended in an anode effect.
    pub sparking: bool,
    pub temperature_k: f64,
    pub current_passed: bool,
}

pub fn view_cell(cell: &SmelterCell, elements: &ElementTable) -> Result<SmelterCellView, Error> {
    let hot_molten = cell.is_molten(elements)?;
    Ok(SmelterCellView {
        bath: if hot_molten {
            SmelterLook::GlowingMolten
        } else {
            SmelterLook::GreyWhiteHeap
        },
        metal_pad: cell.metal_mol > 0.0,
        bubbling: cell.last_current_a > 0.0 && hot_molten,
        fuming: cell.last_current_a > 0.0 && hot_molten,
        sparking: cell.last_anode_effect,
        temperature_k: cell.temperature_k,
        current_passed: cell.cumulative_charge_c > 0.0,
    })
}
