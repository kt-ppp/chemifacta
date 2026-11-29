//! What is seen of a cloth or a bath on the dyeing bench. A cloth's colour is
//! not computed: it is the word the old books give for the recipe it
//! followed, with where they say it, and "not described" where they say
//! nothing. No colour numbers or swatches come from here; measured colours
//! are separate references ([`super::data::References::colours_for`]). No
//! composition is told.

use serde::{Deserialize, Serialize};

use super::{
    ALIZARIN, ClothSample, DYE_LIQUOR_MATERIAL, DyeError, Dyestuff, Fibre, MORDANT_LIQUOR_MATERIAL,
    Mordant, OIL_EMULSION_MATERIAL, ROOT_MATTER, SOAP_LIQUOR_MATERIAL, WASTE_MATERIAL,
    data::{self, LimeRule, SoapingKind},
    fastness::FastnessResult,
    process,
};
use crate::{element::ElementTable, ledger::Ledger, organic::OrganicLot, species::Phase};

/// A colour word of the old books; the screen words the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shade {
    PaleBrownDrabStain,
    FugitiveOrangeBrown,
    BrownishRed,
    BrighterBrownishRed,
    VeryBluishRed,
    PoorDullRed,
    DarkBrown,
    PurplishBrown,
    /// "No affinity for the vegetable fibres."
    HardlyDyed,
    RedBeforeClearing,
    TurkeyRed,
    TurkeyRedBrilliant,
    PurpleOrLilac,
    /// The old books say nothing of this colour.
    NotDescribed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadeNote {
    pub shade: Shade,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locator: Option<String>,
    /// Brightened in soap or bran ("somewhat brighter").
    pub brightened: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClothView {
    pub fibre: Fibre,
    pub oiled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mordant: Option<Mordant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dyestuff: Option<Dyestuff>,
    pub soaped: bool,
    /// Only after dyeing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shade: Option<ShadeNote>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiquorKind {
    OilEmulsion,
    Mordant,
    DyeBath,
    Soap,
    Waste,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiquorView {
    pub kind: LiquorKind,
    /// The liquor still holds colour.
    pub coloured: bool,
    /// Ground root in it.
    pub root_residue: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DyeView {
    Cloth(ClothView),
    Liquor(LiquorView),
    /// What the old books say of a tested piece.
    Fastness(FastnessResult),
}

/// The colour of a dyed cloth, from the recipe it followed.
pub fn shade(cloth: &ClothSample) -> Result<Option<ShadeNote>, DyeError> {
    let Some(dyeing) = &cloth.dyeing else {
        return Ok(None);
    };
    let recipe = process::recipe_of(cloth)?;
    let cite = match (&recipe.shade_before_clearing, &recipe.without_lime) {
        (Some(before), _) if !cloth.soaped => before,
        (_, Some(without))
            if recipe.lime == LimeRule::RequiredForShade && dyeing.lime_share == 0.0 =>
        {
            without
        }
        _ => match &recipe.low_temperature {
            Some(low) if dyeing.low_temperature => &low.shade,
            _ => &recipe.shade,
        },
    };
    let brightened = cloth.soaped
        && recipe
            .soaping
            .as_ref()
            .is_some_and(|s| s.kind == SoapingKind::Brighten);
    Ok(Some(ShadeNote {
        shade: cite.code,
        source: cite.source.clone(),
        locator: cite.locator.clone(),
        brightened,
    }))
}

pub fn cloth_view(cloth: &ClothSample) -> Result<ClothView, DyeError> {
    Ok(ClothView {
        fibre: cloth.fibre,
        oiled: cloth.oiled,
        mordant: cloth.mordanting.map(|m| m.mordant),
        dyestuff: cloth.dyeing.as_ref().map(|d| d.dyestuff),
        soaped: cloth.soaped,
        shade: shade(cloth)?,
    })
}

/// A spent bath or the waste (`None`: not a liquor of this bench).
pub fn liquor_view(
    lot: &OrganicLot,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<Option<LiquorView>, DyeError> {
    let kind = match lot.material.as_str() {
        OIL_EMULSION_MATERIAL => LiquorKind::OilEmulsion,
        MORDANT_LIQUOR_MATERIAL => LiquorKind::Mordant,
        DYE_LIQUOR_MATERIAL => LiquorKind::DyeBath,
        SOAP_LIQUOR_MATERIAL => LiquorKind::Soap,
        WASTE_MATERIAL => LiquorKind::Waste,
        _ => return Ok(None),
    };
    let mass_kg = lot.mass_kg(ledger, elements)?;
    let alizarin_kg =
        lot.mol_of(ALIZARIN, Phase::Solid) * super::molar_mass_of("C14H8O4", elements)?;
    let threshold = data::settings()?.baths.coloured_bath_alizarin_mg_per_kg;
    Ok(Some(LiquorView {
        kind,
        coloured: mass_kg > 0.0 && alizarin_kg / mass_kg * 1e6 > threshold,
        root_residue: lot
            .unidentified
            .iter()
            .any(|u| u.label == ROOT_MATTER && u.mass_kg > 0.0),
    }))
}
