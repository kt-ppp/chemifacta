//! What a player can see of a sheet or a lot without an instrument. Keys only, no text.

use serde::{Deserialize, Serialize};

use super::{
    chem::density,
    dry_params::dry_params,
    emulsion::Emulsion,
    params::params,
    sheet::{PhotoSheet, Substrate},
    species::{self, Inv, Sp},
};
use crate::{electro::Error, element::ElementTable, metallurgy::lot::Lot};

/// How dark a zone looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tone {
    Blank,
    Faint,
    Light,
    Medium,
    Dark,
    Black,
}

fn tone(d: f64) -> Tone {
    match d {
        d if d < 0.03 => Tone::Blank,
        d if d < 0.15 => Tone::Faint,
        d if d < 0.5 => Tone::Light,
        d if d < 1.0 => Tone::Medium,
        d if d < 1.6 => Tone::Dark,
        _ => Tone::Black,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetView {
    pub substrate: Substrate,
    pub zones: Vec<Tone>,
    /// The layer is wet (holds liquid).
    pub wet: bool,
    /// The layer still has a pale salt in it (silver chloride), seen as a cloudy white.
    pub has_pale_salt: bool,
    /// A bright metallic film (a mirror) covers the glass.
    pub mirror_like: bool,
}

pub fn view_sheet(sheet: &PhotoSheet, elements: &ElementTable) -> Result<SheetView, Error> {
    let p = params()?;
    let mut zones = Vec::new();
    for i in 0..sheet.zones.len() {
        let g = sheet.silver_mol(i) * Sp::Ag.kg_per_mol(elements)? * 1000.0 / sheet.zone_area_m2();
        zones.push(tone(density(g, sheet.substrate == Substrate::Paper, p)));
    }
    let total = sheet.total();
    let single_glass = sheet.substrate == Substrate::Glass && sheet.zones.len() == 1;
    // A dried plate keeps its salts but no water.
    let wet = match sheet.layer {
        Some(_) => total.get(Sp::Water) > 0.0,
        None => total.liquid_mass_kg(elements)? > 0.0,
    };
    Ok(SheetView {
        substrate: sheet.substrate,
        wet,
        has_pale_salt: total.get(Sp::AgCl) > 0.0 || total.get(Sp::AgBr) > 0.0,
        mirror_like: single_glass && total.get(Sp::Ag) > 0.0,
        zones,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cloud {
    Clear,
    /// Brown cloud (silver oxide).
    Brown,
    /// White cloud (silver chloride).
    White,
    /// Grey or black fine solid (silver).
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiquidView {
    pub cloud: Cloud,
    /// Smell of ammonia (free ammonia present).
    pub ammonia_smell: bool,
}

/// A liquid lot's look; `None` if the lot is not one of this bench's.
pub fn view_lot(lot: &Lot, _elements: &ElementTable) -> Result<Option<LiquidView>, Error> {
    let inv = match Inv::from_lot(lot) {
        Ok(i) => i,
        Err(_) => return Ok(None),
    };
    let cloud = if inv.get(Sp::Ag) > 0.0 {
        Cloud::Dark
    } else if inv.get(Sp::Ag2O) > 0.0 {
        Cloud::Brown
    } else if inv.get(Sp::AgCl) > 0.0 {
        Cloud::White
    } else {
        Cloud::Clear
    };
    Ok(Some(LiquidView {
        cloud,
        ammonia_smell: inv.get(Sp::Nh3) > 0.0,
    }))
}

/// ADV1f-3: how a lot of the bromine and dry-plate work looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DryPlateLook {
    ColorlessLiquid,
    /// Bittern the tower has worked, with no bromine left in it to colour it.
    SpentLiquor,
    /// Spent bittern still coloured orange by bromine the steam did not carry off.
    OrangeLiquor,
    PaleGreenLiquor,
    WhiteCrystals,
    GreyResidue,
    YellowGreenGas,
    GelatinSheets,
    /// The ferrous oxalate developer.
    RedLiquid,
    /// A developer used up (only the ferric oxalate left).
    GreenishLiquid,
    /// Ferrous oxalate fell out: too much iron for the oxalate.
    YellowPrecipitate,
    PaleYellowPrecipitate,
}

/// Colour of a thin layer of emulsion held against the light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EmulsionTint {
    Orange,
    Violet,
    Green,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmulsionView {
    pub tint: EmulsionTint,
}

pub fn view_emulsion(e: &Emulsion) -> Result<EmulsionView, Error> {
    let v = dry_params()?.view;
    let tint = if e.grain_diameter_um > v.green_above_um {
        EmulsionTint::Green
    } else if e.grain_diameter_um > v.violet_above_um {
        EmulsionTint::Violet
    } else {
        EmulsionTint::Orange
    };
    Ok(EmulsionView { tint })
}

/// The look of a lot of the bromine and dry-plate work; `None` for a lot that looks as the
/// ADV1c bench already says.
pub fn view_dry_lot(lot: &Lot) -> Option<DryPlateLook> {
    use DryPlateLook as L;
    match lot.material.as_str() {
        species::GELATIN => return Some(L::GelatinSheets),
        species::CHLORINE => return Some(L::YellowGreenGas),
        _ => {}
    }
    let inv = Inv::from_lot(lot).ok()?;
    let has = |s: Sp| inv.get(s) > 0.0;
    match lot.material.as_str() {
        species::BITTERN => Some(L::ColorlessLiquid),
        species::SPENT_BITTERN => Some(if has(Sp::Br2) {
            L::OrangeLiquor
        } else {
            L::SpentLiquor
        }),
        species::FERROUS_BROMIDE_LIQUOR => Some(L::PaleGreenLiquor),
        species::BROMIDE_SALT => Some(L::WhiteCrystals),
        species::IRON_CARBONATE => Some(L::GreyResidue),
        species::POTASH => Some(L::ColorlessLiquid),
        _ if has(Sp::FeC2O4) => Some(L::YellowPrecipitate),
        _ if has(Sp::FeOx2) => Some(L::RedLiquid),
        _ if has(Sp::FeOx3) => Some(L::GreenishLiquid),
        _ if has(Sp::AgBr) => Some(L::PaleYellowPrecipitate),
        _ if has(Sp::Oxalate) => Some(L::ColorlessLiquid),
        _ => None,
    }
}
