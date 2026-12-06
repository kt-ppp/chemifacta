//! What a player can see of a lot of the silicon bench without an instrument. Keys only, no text.

use serde::{Deserialize, Serialize};

use super::species::{
    ASSAY_SLURRY, CARBIDE_LUMP, CHLORINATION_RESIDUE, CHLOROSILANE_CUT, CRUDE_CHLOROSILANE,
    FURNACE_RESIDUE, POT_RESIDUE, SILICA_FUME, SILICON_METAL,
};
use crate::{electro::Error, metallurgy::lot::Lot};

/// What kind of thing a lot is, by its material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Hard grey metallic lumps (crude silicon).
    SiliconMetal,
    /// Dark, glittering crystalline lumps (carbide).
    CarbideLump,
    /// Part-reacted charge, slag and carbon.
    FurnaceResidue,
    /// Fine light powder that was smoke.
    Fume,
    /// A flask with a grey sludge in an alkaline liquid.
    AssaySlurry,
    /// A colourless liquid that smokes in air.
    FumingLiquid,
    /// What is left in the reactor or the pot: grey and brown solids.
    SaltResidue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiliconLotView {
    pub kind: Kind,
    /// Solid particles are seen in the liquid (dust of the chlorides).
    pub cloudy: bool,
}

/// The view of a lot of this bench; `None` for any other lot.
pub fn view_lot(lot: &Lot) -> Result<Option<SiliconLotView>, Error> {
    let kind = match lot.material.as_str() {
        SILICON_METAL => Kind::SiliconMetal,
        CARBIDE_LUMP => Kind::CarbideLump,
        FURNACE_RESIDUE => Kind::FurnaceResidue,
        SILICA_FUME => Kind::Fume,
        ASSAY_SLURRY => Kind::AssaySlurry,
        CRUDE_CHLOROSILANE | CHLOROSILANE_CUT => Kind::FumingLiquid,
        CHLORINATION_RESIDUE | POT_RESIDUE => Kind::SaltResidue,
        _ => return Ok(None),
    };
    // Solid chlorides in a fuming liquid show as a cloud.
    let cloudy = matches!(kind, Kind::FumingLiquid)
        && lot.components.iter().any(|c| {
            matches!(c, crate::metallurgy::lot::Component::Chemical { phase, mol, .. } if phase == "s" && *mol > 0.0)
        });
    Ok(Some(SiliconLotView { kind, cloudy }))
}
