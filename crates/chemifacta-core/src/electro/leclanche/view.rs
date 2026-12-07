//! What the bench sees of a dry cell and its materials: looks and temperature, never amounts,
//! grades or voltages.

use serde::{Deserialize, Serialize};

use super::{
    cell::DryCell,
    species::{
        CARBON, DEPOLARIZER, Inv, LIQUOR, MANGANESE_ORE, PASTE, SAL_AMMONIAC_RECORD, Sp,
        ZINC_CHLORIDE_RECORD,
    },
};
use crate::{electro::Error, metallurgy::lot::Lot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DryCellLook {
    ColorlessLiquid,
    /// Sal ammoniac or zinc chloride as it comes.
    WhiteCrystals,
    /// A manganese ore: heavy, black, soiling the fingers.
    BlackOre,
    BlackPowder,
    /// The packed mix of ore and carbon.
    BlackMix,
    /// Paste with white crystals in it.
    CrystallinePaste,
    ClearPaste,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DryCellLotView {
    pub look: DryCellLook,
}

fn paste_look(inv: &Inv) -> DryCellLook {
    if inv.get(Sp::Diammine) > 1e-3 * inv.get(Sp::Water) {
        DryCellLook::CrystallinePaste
    } else {
        DryCellLook::ClearPaste
    }
}

/// The look of a lot of the dry-cell bench's materials, or `None` for other materials.
pub fn view_lot(lot: &Lot) -> Result<Option<DryCellLotView>, Error> {
    let look = match lot.material.as_str() {
        LIQUOR => DryCellLook::ColorlessLiquid,
        SAL_AMMONIAC_RECORD | ZINC_CHLORIDE_RECORD => DryCellLook::WhiteCrystals,
        MANGANESE_ORE => DryCellLook::BlackOre,
        CARBON => DryCellLook::BlackPowder,
        DEPOLARIZER => DryCellLook::BlackMix,
        PASTE => paste_look(&Inv::from_lot(lot)?),
        _ => return Ok(None),
    };
    Ok(Some(DryCellLotView { look }))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DryCellView {
    pub paste: DryCellLook,
    /// The zinc can is visibly eaten.
    pub zinc_eaten: bool,
    /// Gas came off during the last run or rest.
    pub gassing: bool,
    pub current_passed: bool,
    pub temperature_k: f64,
}

pub fn view_cell(cell: &DryCell) -> DryCellView {
    DryCellView {
        paste: paste_look(&cell.paste),
        zinc_eaten: cell.zinc.get(Sp::Zn) < 0.8 * cell.initial_zinc_mol,
        gassing: cell.gassed,
        current_passed: cell.cumulative_charge_c > 0.0,
        temperature_k: cell.temperature_k,
    }
}
