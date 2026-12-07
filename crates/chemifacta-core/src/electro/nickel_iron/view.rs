//! What the bench sees of the nickel route and of a nickel-iron cell: looks, never amounts, grades
//! or voltages.

use serde::{Deserialize, Serialize};

use super::{
    cell::NickelIronCell,
    species::{
        FILTRATE, HYDROXIDE_CAKE, Inv, LIQUOR, NEGATIVE, POSITIVE, POTASH_LYE, RESIDUE, SODA_LYE,
        Sp,
    },
};
use crate::{
    electro::Error,
    metallurgy::{lot::Lot, nickel},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NickelLook {
    /// The ore: grey rock with brassy needles and grains.
    SulfideOre,
    /// Roasted ore: dull brown to black powder.
    Calcine,
    /// A matte: heavy, brittle, bronze-grey metal-like cake.
    Matte,
    /// Black glassy slag.
    Slag,
    /// Nickel oxide: grey-green powder.
    GreenOxide,
    /// Sintered grey metal.
    GreyMetal,
    ClearLiquid,
    GreenLiquid,
    DarkResidue,
    /// Nickel hydroxide: apple-green cake.
    GreenCake,
    /// Charged positive material: black.
    BlackCake,
    /// Iron powder, with or without its hydroxide.
    DarkPowder,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NickelLotView {
    pub look: NickelLook,
}

fn positive_look(inv: &Inv) -> NickelLook {
    if inv.get(Sp::NickelicHydroxide) > 0.05 * inv.get(Sp::NickelHydroxide) {
        NickelLook::BlackCake
    } else {
        NickelLook::GreenCake
    }
}

/// The look of a lot of the nickel bench's materials, or `None` for other materials.
pub fn view_lot(lot: &Lot) -> Result<Option<NickelLotView>, Error> {
    let look = match lot.material.as_str() {
        nickel::ORE_RECORD => NickelLook::SulfideOre,
        nickel::CALCINE_RECORD => NickelLook::Calcine,
        nickel::MATTE_RECORD | nickel::REFINED_RECORD => NickelLook::Matte,
        nickel::MATTE_SLAG_RECORD | nickel::REFINING_SLAG_RECORD => NickelLook::Slag,
        nickel::OXIDE_RECORD => NickelLook::GreenOxide,
        nickel::METAL_RECORD => NickelLook::GreyMetal,
        SODA_LYE | POTASH_LYE => NickelLook::ClearLiquid,
        LIQUOR => NickelLook::GreenLiquid,
        FILTRATE => {
            if Inv::from_lot(lot)?.get(Sp::NickelIon) > 0.0 {
                NickelLook::GreenLiquid
            } else {
                NickelLook::ClearLiquid
            }
        }
        RESIDUE => NickelLook::DarkResidue,
        HYDROXIDE_CAKE => NickelLook::GreenCake,
        POSITIVE => positive_look(&Inv::from_lot(lot)?),
        NEGATIVE => NickelLook::DarkPowder,
        _ => return Ok(None),
    };
    Ok(Some(NickelLotView { look }))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NickelIronView {
    pub positive: NickelLook,
    /// Bubbles rose from the plates during the last run.
    pub gassing: bool,
    pub temperature_k: f64,
}

pub fn view_cell(cell: &NickelIronCell) -> NickelIronView {
    NickelIronView {
        positive: positive_look(&cell.positive),
        gassing: cell.gassed,
        temperature_k: cell.temperature_k,
    }
}
