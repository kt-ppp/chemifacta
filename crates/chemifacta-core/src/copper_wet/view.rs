//! What the bench sees of the wet copper tank and its materials: looks and
//! temperature, never concentrations or amounts.

use serde::{Deserialize, Serialize};

use super::{
    species::{
        IRON_LUMP, IRON_POWDER, IRON_SHEET, Inv, LIQUOR, OIL_OF_VITRIOL, ORE_CRUSHED, ORE_GROUND,
        ORE_LUMP, Sp, WET_SOLIDS,
    },
    tank::WetTank,
};
use crate::{electro::Error, element::ElementTable, metallurgy::lot::Lot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WetLook {
    // Liquids.
    ColorlessLiquid,
    OilyColorlessLiquid,
    BlueLiquid,
    /// Copper chloride in the liquor turns it green.
    GreenLiquid,
    PaleGreenLiquid,
    YellowishGreenLiquid,
    // Solids.
    GreenSpeckledRock,
    GreyRockOrSand,
    GreyMetalPieces,
    GreyPowder,
    /// Precipitated copper: red-brown, spongy, with grey iron fines.
    RedBrownSpongyPowder,
    /// A solid of nothing the eye can tell.
    DullSolid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WetLotView {
    pub look: WetLook,
}

/// Cu2+ above this (g/L) shows as coloured [provisional].
const COLOURED_ABOVE_G_PER_L: f64 = 0.5;
/// Cl- above this (g/L) with copper makes it green [provisional].
const GREEN_ABOVE_CHLORIDE_G_PER_L: f64 = 2.0;
/// Fe3+ above this (g/L) makes it yellowish [provisional].
const YELLOW_ABOVE_G_PER_L: f64 = 1.0;
/// Fe2+ above this (g/L) makes it pale green [provisional].
const PALE_GREEN_ABOVE_G_PER_L: f64 = 1.0;

/// The look of a liquor from the amounts alone (no speciation), for the
/// colour. Not shown to the player.
fn liquor_look(inv: &Inv, elements: &ElementTable) -> Result<WetLook, Error> {
    // Litres taken as the mass in kg over 1.1 kg/L.
    let litres = inv.mass_kg(elements)? / 1.1;
    if litres.is_nan() || litres <= 0.0 {
        return Ok(WetLook::ColorlessLiquid);
    }
    let g = |sp: Sp| -> Result<f64, Error> {
        Ok(inv.get(sp) * sp.kg_per_mol(elements)? * 1000.0 / litres)
    };
    let (cu, cl, fe2, fe3) = (
        g(Sp::Cu2Plus)?,
        g(Sp::Cl)?,
        g(Sp::Fe2Plus)?,
        g(Sp::Fe3Plus)?,
    );
    Ok(if fe3 > YELLOW_ABOVE_G_PER_L {
        WetLook::YellowishGreenLiquid
    } else if cu > COLOURED_ABOVE_G_PER_L {
        if cl > GREEN_ABOVE_CHLORIDE_G_PER_L {
            WetLook::GreenLiquid
        } else {
            WetLook::BlueLiquid
        }
    } else if fe2 > PALE_GREEN_ABOVE_G_PER_L {
        WetLook::PaleGreenLiquid
    } else {
        WetLook::ColorlessLiquid
    })
}

fn solids_look(inv: &Inv, elements: &ElementTable) -> Result<WetLook, Error> {
    let kg = |sp: Sp| -> Result<f64, Error> { Ok(inv.get(sp) * sp.kg_per_mol(elements)?) };
    let (cu, fe, at, q) = (
        kg(Sp::Cu)?,
        kg(Sp::Fe)?,
        kg(Sp::Atacamite)?,
        kg(Sp::Quartz)?,
    );
    // The look of the solid itself: shares of the dry solids, not of the
    // liquor the cake keeps.
    let total = cu + fe + at + q;
    if total.is_nan() || total <= 0.0 {
        return Ok(WetLook::DullSolid);
    }
    Ok(if cu / total > 0.3 {
        WetLook::RedBrownSpongyPowder
    } else if at / total > 0.05 {
        WetLook::GreenSpeckledRock
    } else if q / total > 0.5 {
        WetLook::GreyRockOrSand
    } else if fe / total > 0.5 {
        WetLook::GreyPowder
    } else {
        WetLook::DullSolid
    })
}

/// The look of a lot of the wet copper materials, or `None` for others.
pub fn view_lot(lot: &Lot, elements: &ElementTable) -> Result<Option<WetLotView>, Error> {
    let look = match lot.material.as_str() {
        ORE_LUMP | ORE_CRUSHED | ORE_GROUND => {
            solids_look(&Inv::from_lot(lot)?, elements).map(|l| {
                if l == WetLook::DullSolid {
                    WetLook::GreyRockOrSand
                } else {
                    l
                }
            })?
        }
        IRON_LUMP | IRON_SHEET => WetLook::GreyMetalPieces,
        IRON_POWDER => WetLook::GreyPowder,
        OIL_OF_VITRIOL => WetLook::OilyColorlessLiquid,
        LIQUOR => liquor_look(&Inv::from_lot(lot)?, elements)?,
        WET_SOLIDS => solids_look(&Inv::from_lot(lot)?, elements)?,
        _ => return Ok(None),
    };
    Ok(Some(WetLotView { look }))
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WetTankView {
    pub liquor: WetLook,
    pub solids: WetLook,
    pub solids_visible: bool,
    /// Bubbles rose from the iron in the last run.
    pub bubbling: bool,
    pub temperature_k: f64,
}

pub fn view_tank(tank: &WetTank, elements: &ElementTable) -> Result<WetTankView, Error> {
    let solids_visible = !tank.solids.is_empty();
    Ok(WetTankView {
        liquor: liquor_look(&tank.liquor, elements)?,
        solids: solids_look(&tank.solids, elements)?,
        solids_visible,
        bubbling: tank.bubbling,
        temperature_k: tank.temperature_k,
    })
}
