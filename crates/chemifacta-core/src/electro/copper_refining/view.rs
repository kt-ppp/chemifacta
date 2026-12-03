//! What the bench sees of the refining cell and its materials: looks and
//! temperature, never concentrations or amounts.

use serde::{Deserialize, Serialize};

use super::{
    cell::{RefiningCell, RefiningStop},
    species::{
        BATH, CRUDE_ANODE, HYDROCHLORIC_ACID, Inv, OIL_OF_VITRIOL, SLIME, STARTER_SHEET, Sp,
    },
};
use crate::{electro::Error, element::ElementTable, metallurgy::lot::Lot};

/// A warning raised while running the refining cell. The player's view redacts
/// the cause (the bench does the redaction).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefiningWarning {
    Stopped(RefiningStop),
    ShortOfCopper,
    NearlyNeutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefiningLook {
    BlueLiquid,
    PaleBlueLiquid,
    /// A bath rich in nickel sulphate.
    GreenishBlueLiquid,
    ColorlessLiquid,
    /// Concentrated acid: heavy, oily.
    OilyColorlessLiquid,
    /// A cast red-brown copper plate.
    CopperPlate,
    /// A thin copper sheet or a cathode with clean copper on it.
    CopperSheet,
    DarkBrownPowder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CathodeSurface {
    Smooth,
    /// Grey or crystalline patches: other metals went down with the copper.
    Rough,
    /// Dark: slime on the cathode.
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RefiningLotView {
    pub look: RefiningLook,
    pub surface: Option<CathodeSurface>,
}

/// Cu2+ that looks pale blue below this, g/L [provisional].
const PALE_BELOW_G_PER_L: f64 = 8.0;
/// Ni2+ at which a bath looks green, g/L [provisional].
const GREEN_ABOVE_G_PER_L: f64 = 5.0;
/// Mass fraction of non-copper metal on a cathode that shows as rough.
const ROUGH_ABOVE: f64 = 1e-3;
/// Mass fraction of slime on a cathode that shows as dark.
const DARK_ABOVE: f64 = 5e-4;

fn surface(inv: &Inv, elements: &ElementTable) -> Result<CathodeSurface, Error> {
    let total = inv.mass_kg(elements)?;
    if total.is_nan() || total <= 0.0 {
        return Ok(CathodeSurface::Smooth);
    }
    let kg = |sp: Sp| -> Result<f64, Error> { Ok(inv.get(sp) * sp.kg_per_mol(elements)?) };
    let slime = kg(Sp::Cu2O)? + kg(Sp::Au)? + kg(Sp::PbSO4)? + kg(Sp::Sb2O3)? + kg(Sp::As2O3)?;
    let others = kg(Sp::Ag)? + kg(Sp::As)? + kg(Sp::Fe)? + kg(Sp::Ni)? + kg(Sp::Pb)? + kg(Sp::Sb)?;
    Ok(if slime / total > DARK_ABOVE {
        CathodeSurface::Dark
    } else if others / total > ROUGH_ABOVE {
        CathodeSurface::Rough
    } else {
        CathodeSurface::Smooth
    })
}

/// The look of a lot of the refining cell's materials, or `None` for other
/// materials.
pub fn view_lot(lot: &Lot, elements: &ElementTable) -> Result<Option<RefiningLotView>, Error> {
    let plain = |look| RefiningLotView {
        look,
        surface: None,
    };
    let view = match lot.material.as_str() {
        BATH => {
            let inv = Inv::from_lot(lot)?;
            let cell_bath = RefiningCellProbe::new(&inv, elements)?;
            let look = if cell_bath.nickel_g_per_l > GREEN_ABOVE_G_PER_L {
                RefiningLook::GreenishBlueLiquid
            } else if cell_bath.copper_g_per_l < 0.1 {
                RefiningLook::ColorlessLiquid
            } else if cell_bath.copper_g_per_l < PALE_BELOW_G_PER_L {
                RefiningLook::PaleBlueLiquid
            } else {
                RefiningLook::BlueLiquid
            };
            plain(look)
        }
        OIL_OF_VITRIOL => plain(RefiningLook::OilyColorlessLiquid),
        HYDROCHLORIC_ACID => plain(RefiningLook::ColorlessLiquid),
        CRUDE_ANODE => plain(RefiningLook::CopperPlate),
        STARTER_SHEET => {
            let inv = Inv::from_lot(lot)?;
            RefiningLotView {
                look: RefiningLook::CopperSheet,
                surface: Some(surface(&inv, elements)?),
            }
        }
        SLIME => plain(RefiningLook::DarkBrownPowder),
        _ => return Ok(None),
    };
    Ok(Some(view))
}

/// Approximate nickel and copper content of a bath, from the amounts alone
/// (no speciation), to choose the colour. Not shown to the player.
struct RefiningCellProbe {
    copper_g_per_l: f64,
    nickel_g_per_l: f64,
}

impl RefiningCellProbe {
    fn new(inv: &Inv, elements: &ElementTable) -> Result<Self, Error> {
        // Litres of the bath taken as its mass in kg over 1.1 kg/L.
        let litres = inv.mass_kg(elements)? / 1.1;
        if litres.is_nan() || litres <= 0.0 {
            return Err(Error::Input("empty bath"));
        }
        let g = |sp: Sp| -> Result<f64, Error> {
            Ok(inv.get(sp) * sp.kg_per_mol(elements)? * 1000.0 / litres)
        };
        Ok(Self {
            copper_g_per_l: g(Sp::Cu2Plus)?,
            nickel_g_per_l: g(Sp::Ni2Plus)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefiningCellView {
    pub bath: RefiningLook,
    pub anode_slime_visible: bool,
    pub cathode_surface: CathodeSurface,
    pub current_passed: bool,
    pub temperature_k: f64,
}

pub fn view_cell(cell: &RefiningCell, elements: &ElementTable) -> Result<RefiningCellView, Error> {
    let bath = view_lot(&cell.bath.lot(BATH, ""), elements)?
        .map(|v| v.look)
        .unwrap_or(RefiningLook::ColorlessLiquid);
    Ok(RefiningCellView {
        bath,
        anode_slime_visible: cell.slime.0.values().any(|n| *n > 0.0),
        cathode_surface: surface(&cell.cathode, elements)?,
        current_passed: cell.cumulative_charge_c > 0.0,
        temperature_k: cell.temperature_k,
    })
}
