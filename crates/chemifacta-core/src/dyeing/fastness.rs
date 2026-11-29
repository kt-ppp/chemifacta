//! The old fastness tests: light behind a south window (Matthews
//! pp. 608-610), washing plaited with white wool and cotton in soap
//! (pp. 610-611), and rubbing on white calico (pp. 612-613). A test uses a
//! piece cut from the dyed cloth.
//!
//! No model of fading, bleeding or rubbing exists: the result is what the old
//! books say of the recipe the piece followed, and only when it followed the
//! documented conditions (lime where the colour needs it, and the soaping or
//! clearing that is part of the recipe). Where they say nothing, the result
//! says nothing. Measured grades are reference values from open-access papers
//! under their own conditions ([`super::data::References::grades_for`]).

use serde::{Deserialize, Serialize};

use super::{
    ClothSample, DyeError, Fibre, Reagent, Refusal, WASTE_MATERIAL, audit,
    data::{self, LimeRule},
    process::{self, Stores},
};
use crate::{element::ElementTable, ledger::Ledger, organic::OrganicLot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestKind {
    Light,
    Washing,
    Rubbing,
}

/// What the old books say; the screen words the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatementCode {
    /// Fast to light (Hummel's "fast" class of one to twelve months'
    /// exposure, or his statement for the dyeing).
    LightFast,
    /// Comparatively fugitive.
    LightFugitive,
    FastToBoilingSoap,
    FastToMillingWithSoap,
    FastToBoilingAlkali,
    BluerByMilling,
    ProneToRub,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    pub code: StatementCode,
    /// Ledger source ID.
    pub source: String,
    pub locator: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FastnessResult {
    pub test: TestKind,
    /// Weeks of light (light test only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weeks: Option<u32>,
    /// The piece was dyed under the conditions the statements are about.
    pub documented_conditions: bool,
    /// Empty: nothing is recorded for this dyeing.
    pub statements: Vec<Statement>,
}

/// Whether a dyed cloth followed the conditions its statements are about.
pub fn documented_conditions(cloth: &ClothSample) -> Result<bool, DyeError> {
    let recipe = process::recipe_of(cloth)?;
    let dyeing = cloth.dyeing.as_ref().ok_or(Refusal::NotDyed)?;
    let lime_ok = recipe.lime != LimeRule::RequiredForShade || dyeing.lime_share > 0.0;
    let finished = !recipe.soaping_is_a_step() || cloth.soaped;
    Ok(lime_ok && finished)
}

fn result(
    cloth: &ClothSample,
    test: TestKind,
    weeks: Option<u32>,
) -> Result<FastnessResult, DyeError> {
    let recipe = process::recipe_of(cloth)?;
    let documented = documented_conditions(cloth)?;
    let statements = if documented {
        recipe
            .fastness
            .iter()
            .filter(|s| s.test == test)
            .map(|s| Statement {
                code: s.statement,
                source: s.source.clone(),
                locator: s.locator.clone(),
            })
            .collect()
    } else {
        Vec::new()
    };
    Ok(FastnessResult {
        test,
        weeks,
        documented_conditions: documented,
        statements,
    })
}

/// A test piece of `piece_kg` of a dyed cloth, and what is left of it.
pub fn cut_test_piece(
    cloth: &ClothSample,
    piece_kg: f64,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, ClothSample), DyeError> {
    if cloth.test.is_some() {
        return Err(Refusal::Tested.into());
    }
    if cloth.dyeing.is_none() {
        return Err(Refusal::NotDyed.into());
    }
    let limits = &data::settings()?.sample;
    if !(limits.minimum_test_piece_kg..=limits.maximum_test_piece_kg).contains(&piece_kg) {
        return Err(Refusal::PieceSize.into());
    }
    process::split_cloth(cloth, piece_kg, ledger, elements)
}

/// Light for `weeks` (1, 2 or 4): nothing leaves the piece.
pub fn light(piece: &ClothSample, weeks: u32) -> Result<ClothSample, DyeError> {
    if !data::recipes()?.light_test.weeks.contains(&weeks) {
        return Err(Refusal::Weeks.into());
    }
    let mut next = piece.clone();
    next.test = Some(result(piece, TestKind::Light, Some(weeks))?);
    Ok(next)
}

/// White cloth of a fibre cut from its stock for a test.
fn white(
    stock: &mut ClothSample,
    fibre_kg: f64,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<ClothSample, DyeError> {
    let (piece, rest) = process::split_cloth(stock, fibre_kg, ledger, elements)?;
    *stock = rest;
    Ok(piece)
}

/// Washing: the piece plaited with as much white wool and white cotton,
/// scoured in soap; the soap liquor and the white pieces go to the waste.
/// No colour moves in this model [simplification].
pub fn washing(
    piece: &ClothSample,
    white_wool: &mut ClothSample,
    white_cotton: &mut ClothSample,
    stores: &mut Stores,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, OrganicLot), DyeError> {
    if white_wool.fibre != Fibre::Wool || white_cotton.fibre != Fibre::Cotton {
        return Err(DyeError::Balance("white cloth of the wrong fibre".into()));
    }
    let tested = result(piece, TestKind::Washing, None)?;
    let test = &data::recipes()?.washing_test;
    // Taken from copies, kept only when every draw succeeds.
    let (mut wool_stock, mut cotton_stock, mut shelf) =
        (white_wool.clone(), white_cotton.clone(), stores.clone());
    let wool = white(&mut wool_stock, piece.fibre_kg, ledger, elements)?;
    let cotton = white(&mut cotton_stock, piece.fibre_kg, ledger, elements)?;
    // About 50 cc of soap solution at 5 g/L, taken as water plus the soap.
    let water_kg = test.liquor_ml * 1e-3;
    let soap_kg = test.liquor_ml * 1e-3 * test.soap_g_per_l * 1e-3;
    let water = process::draw(&mut shelf, Reagent::Water, water_kg, ledger, elements)?;
    let soap = process::draw(&mut shelf, Reagent::Soap, soap_kg, ledger, elements)?;
    let inputs = [wool.lot, cotton.lot, water, soap];
    let waste = process::pour_together(WASTE_MATERIAL, inputs.to_vec(), ledger, elements)?;
    audit(&inputs, [&waste], ledger, elements)?;
    *white_wool = wool_stock;
    *white_cotton = cotton_stock;
    *stores = shelf;
    let mut next = piece.clone();
    next.test = Some(tested);
    Ok((next, waste))
}

/// Rubbing on as much white calico, which then goes to the waste.
pub fn rubbing(
    piece: &ClothSample,
    white_cotton: &mut ClothSample,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<(ClothSample, OrganicLot), DyeError> {
    if white_cotton.fibre != Fibre::Cotton {
        return Err(DyeError::Balance("calico is cotton".into()));
    }
    let tested = result(piece, TestKind::Rubbing, None)?;
    let calico = white(white_cotton, piece.fibre_kg, ledger, elements)?;
    let waste = process::pour_together(WASTE_MATERIAL, vec![calico.lot.clone()], ledger, elements)?;
    audit([&calico.lot], [&waste], ledger, elements)?;
    let mut next = piece.clone();
    next.test = Some(tested);
    Ok((next, waste))
}
