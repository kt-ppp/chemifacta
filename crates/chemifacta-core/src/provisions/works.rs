//! A day of the two FERM3 works on the bench's own operations. The days of liming and curing
//! are those of the recipe; a day's lot stands for what the rows of vats turn out each day
//! [simplification].

use serde::{Deserialize, Serialize};

use super::*;
use crate::fermentation::works as ferm;

use gelatin::{Grade, Split};

/// What the glue works boils.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlueRaw {
    Hide,
    Bone,
}

/// Whether the first runs are kept apart as gelatin or everything goes to glue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlueTarget {
    Gelatin,
    Glue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GlueSetting {
    pub raw: GlueRaw,
    pub target: GlueTarget,
}

/// What a day asks of the warehouse and the river, kg.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GlueNeed {
    pub lime_kg: f64,
    /// Hydrochloric acid, as HCl.
    pub hcl_kg: f64,
    pub water_kg: f64,
}

/// Reagents per kg of raw material [recipe; provisional]. The bones' acid is a little over
/// 4 HCl per Ca3(PO4)2, about one weight of 22 degree Baume acid (Bogue).
struct Recipe {
    lime_per_kg: f64,
    leach_acid: f64,
    precipitation_lime: f64,
    delime_acid: f64,
    wash: f64,
    liming_water: f64,
    run_water: f64,
    liming_days: f64,
}

fn recipe(raw: GlueRaw) -> Recipe {
    match raw {
        GlueRaw::Hide => Recipe {
            lime_per_kg: 0.10,
            leach_acid: 0.0,
            precipitation_lime: 0.0,
            delime_acid: 0.06,
            wash: 15.0,
            liming_water: 3.0,
            run_water: 2.5,
            liming_days: 45.0,
        },
        GlueRaw::Bone => Recipe {
            lime_per_kg: 0.09,
            leach_acid: 1.05,
            precipitation_lime: 0.15,
            delime_acid: 0.03,
            wash: 10.0,
            liming_water: 2.0,
            run_water: 2.0,
            liming_days: 30.0,
        },
    }
}

/// Water the leach adds to bring the acid to about 4 %, per kg of bone.
const LEACH_WATER: f64 = 6.5;

pub fn glue_need(raw_kg: f64, raw: GlueRaw) -> Result<GlueNeed, ProvisionError> {
    let r = recipe(raw);
    let strength = settings()?.bench.acid_strength;
    let leach_water = if raw == GlueRaw::Bone {
        LEACH_WATER
    } else {
        0.0
    };
    Ok(GlueNeed {
        lime_kg: raw_kg * (r.lime_per_kg + r.precipitation_lime),
        hcl_kg: raw_kg * (r.leach_acid + r.delime_acid) * strength,
        water_kg: raw_kg * (2.0 * r.wash + r.liming_water + 4.0 * r.run_water + leach_water),
    })
}

/// A product of the day with the grade its tests give.
#[derive(Debug, Clone, PartialEq)]
pub struct GlueProduct {
    pub lot: Lot,
    pub grade: Grade,
    pub quality: gelatin::Quality,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlueDay {
    pub products: Vec<GlueProduct>,
    /// Dicalcium phosphate of the bones, a manure.
    pub phosphate: Option<Lot>,
    /// Wash waters, liquors, cakes and the spent stock.
    pub wastes: Vec<Lot>,
    pub vapour: Vec<Lot>,
    pub heat_j: f64,
}

fn finish(liquor: &Lot, day: &mut GlueDay) -> Result<(), ProvisionError> {
    let clear = gelatin::clarify(liquor, None)?;
    day.wastes.push(clear.drawn);
    let jelly = gelatin::evaporate(&clear.kept, 0.30, 333.15)?;
    day.heat_j += jelly.heat_j;
    day.vapour.push(jelly.drawn);
    let dried = gelatin::dry(&jelly.kept, 293.15)?;
    day.heat_j += dried.heat_j;
    day.vapour.push(dried.drawn);
    let quality = gelatin::quality(&dried.kept)?;
    day.products.push(GlueProduct {
        grade: gelatin::grade(&quality)?,
        quality,
        lot: dried.kept,
    });
    Ok(())
}

/// A day of the glue works: `raw` is the day's hide pieces or bones; the reagents must be
/// those of [`glue_need`], and the water.
pub fn run_glue(
    raw: &Lot,
    setting: GlueSetting,
    lime: &Lot,
    acid: &Lot,
    water: &Lot,
) -> Result<GlueDay, ProvisionError> {
    let r = recipe(setting.raw);
    let expected = match setting.raw {
        GlueRaw::Hide => HIDE_MATERIAL,
        GlueRaw::Bone => BONE_MATERIAL,
    };
    require(raw.material == expected, "wrong_material")?;
    require(lime.material == LIME_MATERIAL, "wrong_material")?;
    require(acid.material == ACID_MATERIAL, "wrong_material")?;
    require(water.material == WATER_MATERIAL, "not_water")?;
    let raw_kg = mass_kg(raw)?;
    let need = glue_need(raw_kg, setting.raw)?;
    let have = (
        Mix::of(lime)?.kg(LIME)?,
        Mix::of(acid)?.kg(HYDROCHLORIC)?,
        Mix::of(water)?.water_kg()?,
    );
    require(
        have.0 >= need.lime_kg * (1.0 - 1e-9)
            && have.1 >= need.hcl_kg * (1.0 - 1e-9)
            && have.2 >= need.water_kg * (1.0 - 1e-9),
        "not_enough_reagent",
    )?;

    // Shares of the day's reagents for each step.
    let mut water_left = water.clone();
    let mut draw_water = |kg: f64| -> Result<Lot, ProvisionError> {
        let total = mass_kg(&water_left)?;
        let (taken, rest) = water_left
            .split((kg / total).min(1.0))
            .map_err(|e| ProvisionError::Data(e.to_string()))?;
        water_left = rest;
        Ok(taken)
    };
    let lime_total = r.lime_per_kg + r.precipitation_lime;
    let (soak_lime, precipitation_lime) = lime
        .split(r.lime_per_kg / lime_total)
        .map_err(|e| ProvisionError::Data(e.to_string()))?;
    let acid_total = r.leach_acid + r.delime_acid;
    let (leach_acid, delime_acid) = acid
        .split(r.leach_acid / acid_total)
        .map_err(|e| ProvisionError::Data(e.to_string()))?;

    let mut day = GlueDay {
        products: Vec::new(),
        phosphate: None,
        wastes: Vec::new(),
        vapour: Vec::new(),
        heat_j: 0.0,
    };
    let mut stock = match setting.raw {
        GlueRaw::Hide => {
            let washed = gelatin::wash(raw, &draw_water(raw_kg * r.wash)?)?;
            day.wastes.push(washed.drawn);
            day.wastes.push(precipitation_lime.clone());
            day.wastes.push(leach_acid.clone());
            washed.kept
        }
        GlueRaw::Bone => {
            let leached = gelatin::demineralise(
                raw,
                &leach_acid,
                &draw_water(raw_kg * LEACH_WATER)?,
                288.15,
                21.0,
            )?;
            day.vapour.push(leached.gas);
            let Split { kept, drawn, .. } =
                gelatin::precipitate_phosphate(&leached.leach, &precipitation_lime)?;
            day.phosphate = Some(kept);
            day.wastes.push(drawn);
            let washed = gelatin::wash(&leached.ossein, &draw_water(raw_kg * r.wash)?)?;
            day.wastes.push(washed.drawn);
            washed.kept
        }
    };
    let limed = gelatin::lime(
        &stock,
        &soak_lime,
        &draw_water(raw_kg * r.liming_water)?,
        283.15,
        // The glue maker is in more of a hurry than the gelatin maker.
        match setting.target {
            GlueTarget::Gelatin => r.liming_days,
            GlueTarget::Glue => r.liming_days * 0.6,
        },
    )?;
    day.wastes.push(limed.split.drawn);
    let delimed = gelatin::delime(
        &limed.split.kept,
        &delime_acid,
        &draw_water(raw_kg * r.wash)?,
    )?;
    day.wastes.push(delimed.drawn);
    stock = delimed.kept;

    // Four runs: gentle first runs kept apart as gelatin, or hotter ones that get more out of
    // the stock as glue.
    let runs: [(f64, f64); 4] = match setting.target {
        GlueTarget::Gelatin => [(333.15, 8.0), (343.15, 6.0), (358.15, 5.0), (373.15, 4.0)],
        GlueTarget::Glue => [(348.15, 8.0), (363.15, 7.0), (373.15, 6.0), (373.15, 6.0)],
    };
    let mut liquors: Vec<Lot> = Vec::new();
    for (temperature_k, hours) in runs {
        let run = gelatin::boil(
            &stock,
            &draw_water(raw_kg * r.run_water)?,
            temperature_k,
            hours,
        )?;
        day.heat_j += run.heat_j;
        stock = run.kept;
        liquors.push(run.drawn);
    }
    day.wastes.push(stock);
    let first = gelatin::blend(&liquors[0], &liquors[1])?;
    let later = gelatin::blend(&liquors[2], &liquors[3])?;
    match setting.target {
        GlueTarget::Gelatin => {
            finish(&first, &mut day)?;
            finish(&later, &mut day)?;
        }
        GlueTarget::Glue => finish(&gelatin::blend(&first, &later)?, &mut day)?,
    }
    // Water that was drawn but not used.
    if mass_kg(&water_left)? > 0.0 {
        day.wastes.push(water_left);
    }

    let mut outputs: Vec<&Lot> = day.products.iter().map(|p| &p.lot).collect();
    outputs.extend(day.phosphate.iter());
    outputs.extend(day.wastes.iter());
    outputs.extend(day.vapour.iter());
    audit(&[raw, lime, acid, water], &outputs)?;
    Ok(day)
}

// ------------------------------------------------------------------ Preserving works

/// What the preserving works lays down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreserveFood {
    Meat,
    Tuber,
    SweetRoot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreserveMethod {
    Salt,
    Vinegar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PreserveSetting {
    pub food: PreserveFood,
    pub method: PreserveMethod,
}

/// Salt (kg), vinegar (as the 6 % liquor of the recipe, kg) and brine water per kg of food.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PreserveNeed {
    pub salt_kg: f64,
    /// Acetic acid, as the pure acid.
    pub acid_kg: f64,
    pub water_kg: f64,
}

const MEAT_SALT: f64 = 0.25;
const ROOT_SALT: f64 = 0.35;
const ROOT_BRINE: f64 = 1.0;
/// Vinegar of each of the two changes, kg per kg of roots, and its strength.
const PICKLE_VINEGAR: f64 = 1.5;
const PICKLE_STRENGTH: f64 = 0.06;

pub fn preserve_need(
    food_kg: f64,
    setting: PreserveSetting,
) -> Result<PreserveNeed, ProvisionError> {
    Ok(match (setting.food, setting.method) {
        (PreserveFood::Meat, PreserveMethod::Salt) => PreserveNeed {
            salt_kg: food_kg * MEAT_SALT,
            ..Default::default()
        },
        (PreserveFood::Meat, PreserveMethod::Vinegar) => {
            return Err(ProvisionError::Refused("meat_is_salted"));
        }
        (_, PreserveMethod::Salt) => PreserveNeed {
            salt_kg: food_kg * ROOT_SALT,
            water_kg: food_kg * ROOT_BRINE,
            acid_kg: 0.0,
        },
        (_, PreserveMethod::Vinegar) => PreserveNeed {
            salt_kg: 0.0,
            acid_kg: food_kg * 2.0 * PICKLE_VINEGAR * PICKLE_STRENGTH,
            water_kg: food_kg * 2.0 * PICKLE_VINEGAR * (1.0 - PICKLE_STRENGTH),
        },
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreserveDay {
    pub product: Lot,
    pub liquors: Vec<Lot>,
    pub outcome: preserve::Outcome,
}

/// A day of the preserving works. `salt`, `acid_liquor` (the vinegar, any strength) and `water`
/// together hold at least [`preserve_need`].
pub fn run_preserving(
    food: &Lot,
    setting: PreserveSetting,
    salt: Option<&Lot>,
    liquor: Option<&Lot>,
) -> Result<PreserveDay, ProvisionError> {
    let expected = match setting.food {
        PreserveFood::Meat => MEAT_MATERIAL,
        PreserveFood::Tuber => ferm::TUBER_ITEM,
        PreserveFood::SweetRoot => ferm::ROOT_ITEM,
    };
    require(food.material == expected, "wrong_material")?;
    let need = preserve_need(mass_kg(food)?, setting)?;
    let have_salt = salt.map(Mix::of).transpose()?.unwrap_or_default();
    let have_liquor = liquor.map(Mix::of).transpose()?.unwrap_or_default();
    require(
        have_salt.total_kg()? >= need.salt_kg * (1.0 - 1e-9)
            && have_liquor.kg(ACETIC_ACID)? >= need.acid_kg * (1.0 - 1e-9)
            && have_liquor.water_kg()? >= need.water_kg * (1.0 - 1e-9),
        "not_enough_reagent",
    )?;
    let days = 40.0;
    let temperature_k = 283.15;
    let thickness = 0.05;
    let (product, liquors, outcome) = match setting.method {
        PreserveMethod::Salt => {
            let c = preserve::cure(food, salt, liquor, thickness, temperature_k, days)?;
            (c.food, vec![c.liquor], c.outcome)
        }
        PreserveMethod::Vinegar => {
            // The vinegar is changed once: the roots' own water weakens the first.
            let (first, second) = liquor
                .ok_or(ProvisionError::Refused("no_preservative"))?
                .split(0.5)
                .map_err(|e| ProvisionError::Data(e.to_string()))?;
            let a = preserve::cure(food, None, Some(&first), thickness, temperature_k, 10.0)?;
            require(a.outcome != preserve::Outcome::Spoiled, "spoiled")?;
            let b = preserve::cure(&a.food, None, Some(&second), thickness, temperature_k, days)?;
            (b.food, vec![a.liquor, b.liquor], b.outcome)
        }
    };
    Ok(PreserveDay {
        product,
        liquors,
        outcome,
    })
}

// ------------------------------------------------------------------ The warehouse and the buyers

/// Pure acetic acid in a lot, kg (the warehouse's vinegar or wood acid).
pub fn acetic_kg(lot: &Lot) -> Result<f64, ProvisionError> {
    Mix::of(lot)?.kg(ACETIC_ACID)
}

/// Water in a lot, kg.
pub fn water_kg(lot: &Lot) -> Result<f64, ProvisionError> {
    Mix::of(lot)?.water_kg()
}

/// Lots poured into one drain, heap or flue.
pub fn pooled(lots: &[Lot], material: &str, origin: &str) -> Result<Lot, ProvisionError> {
    let mut m = Mix::default();
    for lot in lots {
        m.merge(&Mix::of(lot)?);
    }
    Ok(m.lot(material, origin))
}

/// The pickling vinegar the works lets down from the warehouse's acid with river water.
pub fn pickling_liquor(acid: &Lot, water: &Lot) -> Result<Lot, ProvisionError> {
    let mut m = Mix::of(acid)?;
    m.merge(&Mix::of(water)?);
    Ok(m.lot(VINEGAR_MATERIAL, "ferm3:pickling_liquor"))
}

/// A day's preserved food as the warehouse keeps it: meat and roots are one item.
pub fn stored_food(product: &Lot) -> Lot {
    let mut lot = product.clone();
    lot.material = PRESERVED_FOOD_MATERIAL.to_owned();
    lot
}

/// The inspection of edible gelatin before a sale.
pub fn edible_meets_spec(lot: &Lot) -> Result<bool, ProvisionError> {
    let grade = gelatin::grade(&gelatin::quality(lot)?)?;
    Ok(matches!(grade, Grade::Photographic | Grade::Edible))
}

/// The inspection of glue: it must be dry and set.
pub fn glue_meets_spec(lot: &Lot) -> Result<bool, ProvisionError> {
    Ok(gelatin::grade(&gelatin::quality(lot)?)? != Grade::Unsaleable)
}

/// The inspection of dried starch.
pub fn starch_meets_spec(lot: &Lot) -> Result<bool, ProvisionError> {
    starch::passes(&starch::quality(lot)?)
}

/// The inspection of preserved food: salt and acid together still hold off spoilage. The
/// warehouse's lot is the two kept side by side, so their shares of what is needed add up
/// [simplification].
pub fn food_meets_spec(lot: &Lot) -> Result<bool, ProvisionError> {
    let s = settings()?;
    let m = Mix::of(lot)?;
    let held = preserve::salt_in_water(&m)? / s.sourced.salt_keeps[0]
        + preserve::acid_in_water(&m)? / s.sourced.acid_keeps;
    Ok(held >= 1.0)
}

/// What a glue fetches against the best, by its jelly strength.
pub fn glue_price_ratio(lot: &Lot) -> Result<f64, ProvisionError> {
    let s = settings()?;
    let [low, high] = s.sourced.jelly_grades_g;
    let share = ((gelatin::quality(lot)?.jelly_g - low) / (high - low)).clamp(0.0, 1.0);
    Ok(s.market.glue_low_ratio + (1.0 - s.market.glue_low_ratio) * share)
}

/// What preserved food fetches against salted meat, by its meat protein.
pub fn food_price_ratio(lot: &Lot) -> Result<f64, ProvisionError> {
    let s = settings()?;
    let m = Mix::of(lot)?;
    let total = m.total_kg()?;
    if total <= 0.0 {
        return Ok(s.market.roots_ratio);
    }
    let meat = (m.matrix_kg(MEAT_PROTEIN) / total / s.market.meat_protein_full).clamp(0.0, 1.0);
    Ok(s.market.roots_ratio + (1.0 - s.market.roots_ratio) * meat)
}
