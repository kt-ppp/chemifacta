//! What the eye sees of the cuprous oxide bench's lots. No amounts, no composition.

use serde::{Deserialize, Serialize};

use crate::{electro::Error, metallurgy::lot::Lot};

use super::{Amounts, Cs, PLATE, POWDER, SLURRY, SOLUTION, cuprous_params, scale_thickness_m};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CuprousForm {
    Plate,
    Powder,
    Slurry,
    Liquid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolidColour {
    /// The salmon red of clean copper.
    Copper,
    Black,
    /// The glassy dark red of the scale on a plate.
    DarkRed,
    /// The bright red of finely divided cuprous oxide.
    Red,
    /// Red with black in it.
    Brown,
    YellowRed,
    PaleBlue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiquidColour {
    Colourless,
    Blue,
    DeepBlue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuprousLook {
    pub form: CuprousForm,
    pub solid: Option<SolidColour>,
    pub liquid: Option<LiquidColour>,
}

/// Colour of a powder or precipitate by the shares of its copper.
fn powder_colour(solid: &Amounts) -> Option<SolidColour> {
    let total = solid.copper();
    if total <= 0.0 {
        return None;
    }
    let share = |s: Cs| s.copper() * solid.get(s) / total;
    Some(if share(Cs::CupricOxide) > 0.5 {
        SolidColour::Black
    } else if share(Cs::CupricOxide) > 0.05 {
        SolidColour::Brown
    } else if share(Cs::CupricHydroxide) > 0.5 {
        SolidColour::PaleBlue
    } else if share(Cs::Copper) > 0.5 {
        SolidColour::Copper
    } else if share(Cs::CuprousHydrate) > 0.2 {
        SolidColour::YellowRed
    } else {
        SolidColour::Red
    })
}

fn liquid_colour(a: &Amounts) -> LiquidColour {
    let water = a.get(Cs::Water).max(1e-12);
    let copper = a.get(Cs::CopperTwo);
    // Copper held by tartrate or ammonia is a far deeper blue than the plain salt.
    if a.get(Cs::CupricAmmine) > 1e-4 * water
        || (copper > 1e-4 * water && a.get(Cs::Tartrate) > 0.0 && a.get(Cs::Hydroxide) > 0.0)
    {
        LiquidColour::DeepBlue
    } else if copper > 1e-4 * water {
        LiquidColour::Blue
    } else {
        LiquidColour::Colourless
    }
}

/// `None` for a lot that is not of this bench.
pub fn view_lot(lot: &Lot) -> Result<Option<CuprousLook>, Error> {
    let form = match lot.material.as_str() {
        PLATE => CuprousForm::Plate,
        POWDER => CuprousForm::Powder,
        SLURRY => CuprousForm::Slurry,
        SOLUTION => CuprousForm::Liquid,
        _ => return Ok(None),
    };
    let a = Amounts::from_lot(lot)?;
    let look = |solid, liquid| {
        Ok(Some(CuprousLook {
            form,
            solid,
            liquid,
        }))
    };
    match form {
        CuprousForm::Plate => {
            let p = cuprous_params()?.plate;
            let (scale, black) = scale_thickness_m(&a, &p);
            let colour = if black >= p.black_seen_m {
                SolidColour::Black
            } else if scale >= p.red_seen_m {
                SolidColour::DarkRed
            } else {
                SolidColour::Copper
            };
            look(Some(colour), None)
        }
        CuprousForm::Powder => look(powder_colour(&a), None),
        CuprousForm::Slurry => look(powder_colour(&a.solids()), Some(liquid_colour(&a))),
        CuprousForm::Liquid => look(powder_colour(&a.solids()), Some(liquid_colour(&a))),
    }
}
