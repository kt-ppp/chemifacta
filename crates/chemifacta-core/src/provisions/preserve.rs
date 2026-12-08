//! Salting and pickling. Salt (or acetic acid) works its way into the piece; spoiling is held
//! off once the water at the centre holds enough of it (USDA Farmers' Bulletin 1438), and the
//! piece is lost if that takes longer than the meat or the root lasts at that temperature
//! (Taylor 1922: a race between the salt and the decay). Salt with calcium and magnesium goes
//! in more slowly, and brine more slowly than dry salt.
//!
//! [simplification] No microbe is modelled one by one: a piece keeps or spoils, and spoiling
//! changes no composition. Salt and acid spread in all the water of the piece. Nothing is said
//! about food value or health.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::{fermentation::works as ferm, pitzer::PitzerDatabase, units::Temperature};

/// What became of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Keeps for a long time.
    KeepsLong,
    /// Keeps for some weeks.
    KeepsShort,
    /// Not yet cured and not yet spoiled.
    NotCured,
    Spoiled,
}

impl Outcome {
    pub fn code(self) -> &'static str {
        match self {
            Self::KeepsLong => "keeps_long",
            Self::KeepsShort => "keeps_short",
            Self::NotCured => "not_cured",
            Self::Spoiled => "spoiled",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cured {
    pub food: Lot,
    pub liquor: Lot,
    pub outcome: Outcome,
    /// Days the piece keeps from now (0 when it does not).
    pub keeps_days: f64,
}

fn share(solute: f64, water: f64) -> f64 {
    if solute + water > 0.0 {
        solute / (solute + water)
    } else {
        0.0
    }
}

/// Salt in the water of a lot, mass fraction.
pub fn salt_in_water(m: &Mix) -> Result<f64, ProvisionError> {
    Ok(share(m.kg(SALT)?, m.water_kg()?))
}

/// Acetic acid in the water of a lot, mass fraction.
pub fn acid_in_water(m: &Mix) -> Result<f64, ProvisionError> {
    Ok(share(m.kg(ACETIC_ACID)?, m.water_kg()?))
}

/// Water activity of a salt solution of the given mass fraction at 298.15 K (the brine model of
/// the salt works). [simplification] Acid and the food's own solutes are left out.
pub fn water_activity(salt_fraction: f64) -> Result<f64, ProvisionError> {
    if salt_fraction <= 0.0 {
        return Ok(1.0);
    }
    let saturation = settings()?.cure.saturation;
    let w = salt_fraction.min(saturation);
    let molality = w / (1.0 - w) / molar_kg(SALT.formula)?;
    let db = PitzerDatabase::builtin().map_err(|e| ProvisionError::Data(e.to_string()))?;
    let ions: BTreeMap<String, f64> = [("Na+", molality), ("Cl-", molality)]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
    db.evaluate(&ions, Temperature(298.15))
        .map(|r| r.water_activity)
        .map_err(|e| ProvisionError::Data(e.to_string()))
}

const ROOTS: [&str; 3] = [ferm::TUBER_ITEM, ferm::ROOT_ITEM, PRESERVED_ROOTS_MATERIAL];

/// Days until the centre holds `threshold`, from `from` towards `end`.
fn reach(from: f64, end: f64, threshold: f64, tau: f64) -> f64 {
    if from >= threshold {
        0.0
    } else if end <= threshold {
        f64::INFINITY
    } else {
        tau * ((end - from) / (end - threshold)).ln()
    }
}

/// Lay a piece in salt, or under a liquid (brine water or vinegar, with or without salt), for
/// some days. `thickness_m` is how thick the pieces are cut.
pub fn cure(
    food: &Lot,
    salt: Option<&Lot>,
    liquid: Option<&Lot>,
    thickness_m: f64,
    temperature_k: f64,
    days: f64,
) -> Result<Cured, ProvisionError> {
    let s = settings()?;
    let c = &s.cure;
    range(temperature_k, s.ranges.cure_k, "temperature_out_of_range")?;
    range(days, s.ranges.cure_days, "days_out_of_range")?;
    range(thickness_m, s.ranges.thickness_m, "thickness_out_of_range")?;
    let roots = ROOTS.contains(&food.material.as_str());
    let mut piece = mix_of(
        food,
        &[
            MEAT_MATERIAL,
            PRESERVED_MEAT_MATERIAL,
            ferm::TUBER_ITEM,
            ferm::ROOT_ITEM,
            PRESERVED_ROOTS_MATERIAL,
        ],
    )?;
    require(salt.is_some() || liquid.is_some(), "no_preservative")?;
    let added_salt = match salt {
        Some(l) => {
            require(l.material == SALT_MATERIAL, "wrong_material")?;
            Mix::of(l)?
        }
        None => Mix::default(),
    };
    let bath = match liquid {
        Some(l) => {
            require(
                [
                    WATER_MATERIAL,
                    VINEGAR_MATERIAL,
                    BRINE_MATERIAL,
                    ferm::VINEGAR_ITEM,
                ]
                .contains(&l.material.as_str()),
                "wrong_material",
            )?;
            Mix::of(l)?
        }
        None => Mix::default(),
    };

    let (start_salt, start_acid) = (salt_in_water(&piece)?, acid_in_water(&piece)?);
    let own_water = piece.water_kg()?;
    require(own_water > 0.0, "no_water")?;

    // The salt's impurities slow it (Taylor 1922).
    let salt_kg = added_salt.total_kg()?;
    let impurity = if salt_kg > 0.0 {
        1.0 + s.sourced.penetration_calcium * added_salt.kg(CALCIUM_CHLORIDE)? / salt_kg
            + s.sourced.penetration_magnesium * added_salt.kg(MAGNESIUM_CHLORIDE)? / salt_kg
    } else {
        1.0
    };
    let immersed = bath.water_kg()? > 0.0;
    let tau = c.penetration_days
        * (thickness_m / c.penetration_thickness_m).powi(2)
        * impurity
        * if immersed {
            s.sourced.brine_slowness
        } else {
            1.0
        }
        / c.penetration_q10.powf((temperature_k - 288.15) / 10.0);
    let done = 1.0 - (-days / tau).exp();

    // All that is dissolved and all the water, piece and bath together.
    let mut whole = piece.clone();
    whole.merge(&added_salt);
    whole.merge(&bath);
    let water = whole.water_kg()?;
    let end_salt = salt_in_water(&whole)?.min(c.saturation);
    let end_acid = share(whole.kg(ACETIC_ACID)?, water);
    let now_salt = start_salt + (end_salt - start_salt) * done;
    let now_acid = start_acid + (end_acid - start_acid) * done;

    // A dry-salted piece gives up water; a piece under liquid keeps what it had.
    let kept_water = if immersed {
        own_water
    } else {
        own_water * (1.0 - c.dry_extraction * done)
    };

    // Divide the whole into the piece and the liquor.
    let mut liquor = whole;
    let mut out = Mix::default();
    for label in [
        MEAT_PROTEIN,
        FAT,
        crate::fermentation::STARCH_POLYMER,
        crate::fermentation::REMAINDER_LABEL,
    ] {
        liquor.move_matrix(&mut out, label, 1.0);
    }
    liquor.move_unresolved(&mut out, MEAT_ASH, 1.0);
    liquor.move_unresolved(&mut out, crate::fermentation::ASH_LABEL, 1.0);
    // The root's own sugar stays in it.
    let sugar = crate::fermentation::SUCROSE_RECORD;
    liquor.move_record(&mut out, sugar, 1.0);
    liquor.move_chemical(&mut out, WATER, kept_water / water);
    let take = |wanted_fraction: f64, have: f64| {
        let wanted = wanted_fraction / (1.0 - wanted_fraction) * kept_water;
        if have > 0.0 {
            (wanted / have).min(1.0)
        } else {
            0.0
        }
    };
    let salt_share = take(now_salt, liquor.kg(SALT)?);
    for chloride in [SALT, CALCIUM_CHLORIDE, MAGNESIUM_CHLORIDE] {
        liquor.move_chemical(&mut out, chloride, salt_share);
    }
    let acid_share = take(now_acid, liquor.kg(ACETIC_ACID)?);
    liquor.move_chemical(&mut out, ACETIC_ACID, acid_share);
    piece = out;

    // The race between the preservative and the decay.
    let protected_after = reach(start_salt, end_salt, s.sourced.salt_keeps[0], tau).min(reach(
        start_acid,
        end_acid,
        s.sourced.acid_keeps,
        tau,
    ));
    let lasts = c.spoil_days / c.spoil_q10.powf((temperature_k - c.spoil_at_k) / 10.0)
        * if roots { c.roots_factor } else { 1.0 };
    let (held_salt, held_acid) = (salt_in_water(&piece)?, acid_in_water(&piece)?);
    let protected =
        held_salt >= s.sourced.salt_keeps[0] - 1e-9 || held_acid >= s.sourced.acid_keeps - 1e-9;
    let outcome = if protected && protected_after <= lasts {
        if held_salt >= s.sourced.salt_keeps[1] || held_acid >= s.sourced.acid_keeps - 1e-9 {
            Outcome::KeepsLong
        } else {
            Outcome::KeepsShort
        }
    } else if days > lasts || protected {
        Outcome::Spoiled
    } else {
        Outcome::NotCured
    };
    let material = match outcome {
        Outcome::Spoiled => SPOILED_MATERIAL,
        _ if roots => PRESERVED_ROOTS_MATERIAL,
        _ => PRESERVED_MEAT_MATERIAL,
    };
    let food_out = piece.lot(material, &food.origin);
    let liquor = liquor.lot(BRINE_MATERIAL, "ferm3:curing");
    let mut inputs = vec![food];
    inputs.extend(salt);
    inputs.extend(liquid);
    audit(&inputs, &[&food_out, &liquor])?;
    Ok(Cured {
        food: food_out,
        liquor,
        outcome,
        keeps_days: match outcome {
            Outcome::KeepsLong => c.keep_days[1],
            Outcome::KeepsShort => c.keep_days[0],
            _ => 0.0,
        },
    })
}
