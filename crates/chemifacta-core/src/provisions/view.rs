//! What is seen and measured on FERM3 lots, as codes and readings (no text).

use serde::{Deserialize, Serialize};

use super::*;
use crate::fermentation::{STARCH_POLYMER, works as ferm};

/// The look of a lot.
pub fn appearance(lot: &Lot) -> Result<&'static str, ProvisionError> {
    let m = Mix::of(lot)?;
    let dry = m.dry_kg()?.max(1e-30);
    let impurity = (m.matrix_kg(FAT) + m.matrix_kg(TISSUE) + m.matrix_kg(MUCIN)) / dry;
    let intact = gelatin::intact_share(&m)?;
    Ok(match lot.material.as_str() {
        HIDE_MATERIAL => {
            if preserve::salt_in_water(&m)? > 0.05 {
                "salted_hide"
            } else if m.matrix_kg(LIMED_COLLAGEN) > m.matrix_kg(COLLAGEN) {
                "plump_hide"
            } else {
                "washed_hide"
            }
        }
        BONE_MATERIAL => "crushed_bone",
        OSSEIN_MATERIAL => "soft_ossein",
        LIQUOR_MATERIAL => {
            if m.mol(MONOCALCIUM) > 0.0 && m.matrix_kg(GELATIN) == 0.0 {
                "clear_liquid"
            } else if impurity > 0.10 {
                "cloudy_liquor"
            } else if intact < 0.5 {
                "dark_liquor"
            } else {
                "pale_liquor"
            }
        }
        JELLY_MATERIAL => {
            if intact >= 0.6 {
                "firm_jelly"
            } else {
                "soft_jelly"
            }
        }
        GELATIN_MATERIAL => {
            if impurity > 0.05 {
                "cloudy_sheets"
            } else if intact >= 0.65 {
                "pale_sheets"
            } else if intact >= 0.4 {
                "amber_sheets"
            } else {
                "brown_sheets"
            }
        }
        PHOSPHATE_MATERIAL => "white_precipitate",
        STARCH_MILK_MATERIAL => "starch_milk",
        STARCH_CAKE_MATERIAL => "wet_starch",
        STARCH_PULP_MATERIAL => "fibrous_pulp",
        x if x == ferm::DRIED_STARCH_ITEM => {
            if starch::quality(lot)?.remainder > settings()?.starch.dried_remainder_max {
                "grey_starch"
            } else {
                "white_starch"
            }
        }
        x if x == ferm::TUBER_ITEM => "tubers",
        x if x == ferm::ROOT_ITEM => "roots",
        MEAT_MATERIAL => "fresh_meat",
        PRESERVED_MEAT_MATERIAL => "salted_meat",
        PRESERVED_ROOTS_MATERIAL => "pickled_roots",
        SPOILED_MATERIAL => "spoiled_food",
        SALT_MATERIAL => "white_salt",
        LIME_MATERIAL => "white_powder",
        WATER_MATERIAL | PHOSPHORIC_MATERIAL => "clear_liquid",
        ACID_MATERIAL => "fuming_liquid",
        VINEGAR_MATERIAL => "sharp_liquid",
        BRINE_MATERIAL => "curing_liquor",
        VAPOUR_MATERIAL => "vapour",
        _ => "waste",
    })
}

/// A test of the bench.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    /// Look only.
    Look,
    /// Jelly strength on Alexander's tester.
    Jelly,
    Ash,
    Moisture,
    Iodine,
    /// Salt in the water of the lot (chloride titration).
    Salt,
    /// Water activity from the vapour pressure.
    WaterActivity,
    /// Acetic acid in the water of the lot.
    Acidity,
}

impl Test {
    pub fn code(self) -> &'static str {
        match self {
            Self::Look => "look",
            Self::Jelly => "jelly_strength",
            Self::Ash => "ash",
            Self::Moisture => "moisture",
            Self::Iodine => "iodine",
            Self::Salt => "salt_content",
            Self::WaterActivity => "water_activity",
            Self::Acidity => "acidity",
        }
    }
}

/// A reading (if the test gives a number) and a verdict code (if it gives a sign).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub value: Option<f64>,
    pub verdict: &'static str,
}

fn number(value: f64) -> Reading {
    Reading {
        value: Some(value),
        verdict: "",
    }
}

pub fn examine(lot: &Lot, test: Test) -> Result<Reading, ProvisionError> {
    let m = Mix::of(lot)?;
    let total = m.total_kg()?;
    require(total > 0.0, "empty_lot")?;
    Ok(match test {
        Test::Look => Reading {
            value: None,
            verdict: "",
        },
        Test::Jelly => {
            let q = gelatin::quality(lot)?;
            Reading {
                value: Some(q.jelly_g),
                verdict: if q.jelly_g > 0.0 {
                    "sets"
                } else {
                    "does_not_set"
                },
            }
        }
        Test::Ash => {
            if [GELATIN_MATERIAL, JELLY_MATERIAL, LIQUOR_MATERIAL].contains(&lot.material.as_str())
            {
                number(gelatin::quality(lot)?.ash)
            } else {
                number(starch::quality(lot)?.ash)
            }
        }
        Test::Moisture => number(m.water_kg()? / total),
        Test::Iodine => Reading {
            value: None,
            verdict: if m.matrix_kg(STARCH_POLYMER) > 0.0 {
                "iodine_blue"
            } else {
                "iodine_no_colour"
            },
        },
        Test::Salt => number(preserve::salt_in_water(&m)?),
        Test::WaterActivity => {
            require(m.water_kg()? > 0.0, "no_water")?;
            number(preserve::water_activity(preserve::salt_in_water(&m)?)?)
        }
        Test::Acidity => number(preserve::acid_in_water(&m)?),
    })
}
