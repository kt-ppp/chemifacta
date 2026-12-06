//! What the player can see of a lot of FERM2-2: its appearance, the instruments of the sugar
//! house (refractometer, polarimeter, reducing-sugar test, alkalinity, colour, ash, moisture,
//! the char tests) and the pharmacopoeial test of sodium bicarbonate. No test discloses a
//! composition: each reads the true lot and gives a number or a verdict; the bench adds the
//! errors of its instruments. The sale specifications are checked by [`spec_check`].

use serde::{Deserialize, Serialize};

use super::{
    ADS_COLOUR, ADS_ORGANIC, BICARBONATE_MATERIAL, CA_LACTATE, CA_OXALATE, CA_SULFITE, CACO3,
    CAOH2, CAS, CASO4, CHAR_MATERIAL, COAG_COLOUR, COAG_ORGANIC, COLOUR, CRYSTALS_MATERIAL,
    FERM1_ASH, FRUCTOSE, FoodError, GLUCOSE, IRON_COLOUR, LIME_MATERIAL, NA2CO3, NACL, NAHCO3,
    Parts, RAW_SUGAR_MATERIAL, SCUM_MATERIAL, SUCROSE, SULPHIDE_COLOUR, Tables, VAPOUR_MATERIAL,
    WATER, WHITLOCKITE, bed, require,
    sugar::{brix, dissolved_kg},
};
use crate::{organic::OrganicLot, species::Phase};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceCode {
    WhiteCrystals,
    TintedCrystals,
    BrownCrystals,
    DampCrystals,
    WhitePowder,
    DampPowder,
    Paste,
    ClearLiquid,
    AmberLiquid,
    DarkLiquid,
    CloudyLiquid,
    BlackGranules,
    WetBlackGranules,
    Gas,
}

/// The mass of the coloured lumps of a lot, kg.
fn colour_kg(p: &Parts) -> f64 {
    [
        COLOUR,
        SULPHIDE_COLOUR,
        IRON_COLOUR,
        COAG_COLOUR,
        ADS_COLOUR,
    ]
    .iter()
    .map(|l| p.unid_mass(l))
    .sum()
}

/// How a lot looks (no composition).
pub fn observe(lot: &OrganicLot, t: &Tables) -> Result<AppearanceCode, FoodError> {
    let p = Parts::of(lot);
    let total = p.mass_kg(t)?;
    require(total > 0.0, "empty_lot")?;
    let water = p.kg(WATER, t) / total;
    let col = colour_kg(&p) / total;
    let solid_sugar = p.kg_in(SUCROSE, Phase::Solid, t) / total;
    Ok(match lot.material.as_str() {
        VAPOUR_MATERIAL => AppearanceCode::Gas,
        CHAR_MATERIAL => {
            if water > 0.05 {
                AppearanceCode::WetBlackGranules
            } else {
                AppearanceCode::BlackGranules
            }
        }
        LIME_MATERIAL | BICARBONATE_MATERIAL => {
            if water > 0.03 {
                AppearanceCode::DampPowder
            } else {
                AppearanceCode::WhitePowder
            }
        }
        SCUM_MATERIAL => {
            if water > 0.1 {
                AppearanceCode::Paste
            } else {
                AppearanceCode::WhitePowder
            }
        }
        RAW_SUGAR_MATERIAL | CRYSTALS_MATERIAL if water < 0.5 && solid_sugar > 0.5 => {
            if water > 0.2 {
                AppearanceCode::Paste
            } else if water > 0.02 {
                AppearanceCode::DampCrystals
            } else if col > 0.004 {
                AppearanceCode::BrownCrystals
            } else if col > 0.0005 {
                AppearanceCode::TintedCrystals
            } else {
                AppearanceCode::WhiteCrystals
            }
        }
        _ => {
            let coagulum = p.unid_mass(COAG_ORGANIC) + p.unid_mass(COAG_COLOUR);
            let suspended = p.kg_in(CAOH2, Phase::Aqueous, t)
                + p.kg_in(CACO3, Phase::Solid, t)
                + p.kg_in(CA_OXALATE, Phase::Solid, t)
                + p.kg_in(CA_SULFITE, Phase::Solid, t)
                + p.kg_in(WHITLOCKITE, Phase::Solid, t)
                + solid_sugar * total
                + coagulum;
            if suspended / total > 0.002 {
                AppearanceCode::CloudyLiquid
            } else if col > 0.004 {
                AppearanceCode::DarkLiquid
            } else if col > 0.0005 {
                AppearanceCode::AmberLiquid
            } else {
                AppearanceCode::ClearLiquid
            }
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    /// Refractometer: dissolved solids over lot, by mass.
    Brix,
    /// Polarimeter: sucrose by polarisation, as a share of the lot (invert sugar lowers it).
    Polarisation,
    /// Reducing sugars (Fehling): glucose and fructose, as a share of the lot.
    Reducing,
    /// Alkalinity as kg CaO per kg, with the phenolphthalein.
    Alkalinity,
    /// Colorimeter: coloured matter as a share of the lot.
    Colour,
    /// Ash of the lot, sulphated.
    Ash,
    /// Moisture (drying loss).
    Moisture,
    /// Decolourising power of a bone-black against a new one.
    CharActivity,
    /// Sulphide of the black.
    CharSulphide,
    /// Loss on ignition of a bicarbonate.
    IgnitionLoss,
    /// N sulphuric acid on a weighed sample of bicarbonate.
    BicarbonateTitration,
    /// Silver nitrate in nitric acid.
    Chloride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reading {
    BrixFraction,
    PolarisationFraction,
    ReducingFraction,
    AlkalinityCao,
    ColourFraction,
    AshFraction,
    MoistureFraction,
    CharActivityFraction,
    CharSulphideFraction,
    IgnitionLossFraction,
    TitreMl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    PhenolphthaleinRed,
    PhenolphthaleinColourless,
    ChlorideTurbid,
    ChlorideClear,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub readings: Vec<(Reading, f64)>,
    pub verdict: Option<Verdict>,
}

fn reading(r: Reading, v: f64) -> Outcome {
    Outcome {
        readings: vec![(r, v)],
        verdict: None,
    }
}

/// Apparent sucrose by polarisation, kg (sucrose as its own, the invert sugar by its rotation
/// relative to sucrose, which is negative with the fructose).
pub fn polarisation_kg(p: &Parts, t: &Tables) -> f64 {
    let [s, g, f] = t.rotation;
    (p.kg(SUCROSE, t) * s + p.kg(GLUCOSE, t) * g + p.kg(FRUCTOSE, t) * f) / s
}

/// Ash (sulphated, taken as the carbonate of the metal): the mineral species and the lime
/// salts of organic acids at their carbonate equivalent.
pub fn ash_kg(p: &Parts, t: &Tables) -> Result<f64, FoodError> {
    let mut kg = p.unid_mass(FERM1_ASH);
    for r in [NACL, CASO4, CACO3, CAOH2, CAS, WHITLOCKITE, NA2CO3] {
        kg += p.kg(r, t);
    }
    let ca_salts = p.mol(CA_LACTATE) + p.mol(CA_OXALATE) + p.mol(CA_SULFITE);
    kg += ca_salts * t.molar(CACO3)?;
    Ok(kg)
}

/// Mass lost on igniting a bicarbonate: the water and, from 2 NaHCO3, one CO2 and one H2O.
pub fn ignition_loss_kg(p: &Parts, t: &Tables) -> Result<f64, FoodError> {
    let m_loss = t.molar(super::CO2)? + t.molar(WATER)?;
    Ok(p.kg(WATER, t) + p.mol(NAHCO3) / 2.0 * m_loss)
}

pub fn run_test(lot: &OrganicLot, test: Test, t: &Tables) -> Result<Outcome, FoodError> {
    let p = Parts::of(lot);
    let total = p.mass_kg(t)?;
    require(total > 0.0, "empty_lot")?;
    let s = &t.settings.tests;
    Ok(match test {
        Test::Brix => {
            require(lot.material != CHAR_MATERIAL, "wrong_material")?;
            reading(Reading::BrixFraction, brix(&p, t)?)
        }
        Test::Polarisation => {
            require(p.mol(SUCROSE) > 0.0, "no_sugar")?;
            reading(
                Reading::PolarisationFraction,
                polarisation_kg(&p, t) / total,
            )
        }
        Test::Reducing => reading(
            Reading::ReducingFraction,
            (p.kg(GLUCOSE, t) + p.kg(FRUCTOSE, t)) / total,
        ),
        Test::Alkalinity => {
            let cao = t.atomic_kg("Ca")? + t.atomic_kg("O")?;
            let base = p.mol_in(CAOH2, Phase::Aqueous) + p.mol(NA2CO3);
            let verdict = if base * 1000.0 / total >= s.phenolphthalein_mmol_per_kg {
                Verdict::PhenolphthaleinRed
            } else {
                Verdict::PhenolphthaleinColourless
            };
            Outcome {
                readings: vec![(
                    Reading::AlkalinityCao,
                    p.mol_in(CAOH2, Phase::Aqueous) * cao / total,
                )],
                verdict: Some(verdict),
            }
        }
        Test::Colour => reading(Reading::ColourFraction, colour_kg(&p) / total),
        Test::Ash => reading(Reading::AshFraction, ash_kg(&p, t)? / total),
        Test::Moisture => reading(Reading::MoistureFraction, p.kg(WATER, t) / total),
        Test::CharActivity => {
            require(lot.material == CHAR_MATERIAL, "wrong_material")?;
            reading(Reading::CharActivityFraction, bed::activity(&p, t)?)
        }
        Test::CharSulphide => {
            require(lot.material == CHAR_MATERIAL, "wrong_material")?;
            let dry = bed::dry_kg(&p, t)?;
            reading(Reading::CharSulphideFraction, p.kg(CAS, t) / dry)
        }
        Test::IgnitionLoss => {
            require(lot.material == BICARBONATE_MATERIAL, "wrong_material")?;
            reading(
                Reading::IgnitionLossFraction,
                ignition_loss_kg(&p, t)? / total,
            )
        }
        Test::BicarbonateTitration => {
            require(lot.material == BICARBONATE_MATERIAL, "wrong_material")?;
            // N acid: a mole of bicarbonate takes one equivalent, a mole of carbonate two;
            // the sample is weighed in grams and read in mL (1 mL N is 1 mmol).
            let mmol_per_g = (p.mol(NAHCO3) + 2.0 * p.mol(NA2CO3)) / (total * 1000.0) * 1000.0;
            reading(Reading::TitreMl, mmol_per_g * s.sample_g)
        }
        Test::Chloride => {
            let cl = p.mol(NACL) * 1000.0 / total;
            Outcome {
                readings: vec![],
                verdict: Some(if cl >= s.chloride_mmol_per_kg {
                    Verdict::ChlorideTurbid
                } else {
                    Verdict::ChlorideClear
                }),
            }
        }
    })
}

// ---------------------------------------------------------------- specifications

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Product {
    GranulatedSugar,
    SodiumBicarbonate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecItem {
    Polarisation,
    Moisture,
    Ash,
    Colour,
    Reducing,
    Assay,
    IgnitionLoss,
    Carbonate,
    Chloride,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecReport {
    pub product: Product,
    pub failed: Vec<SpecItem>,
}

impl SpecReport {
    pub fn meets(&self) -> bool {
        self.failed.is_empty()
    }
}

/// Whether a lot meets the description of a sale product, by its true composition (the
/// buyer's test; the player sees only what the tests show).
pub fn spec_check(product: Product, lot: &OrganicLot, t: &Tables) -> Result<SpecReport, FoodError> {
    let p = Parts::of(lot);
    let total = p.mass_kg(t)?;
    require(total > 0.0, "empty_lot")?;
    let mut failed = Vec::new();
    match product {
        Product::GranulatedSugar => {
            require(
                matches!(
                    lot.material.as_str(),
                    CRYSTALS_MATERIAL | RAW_SUGAR_MATERIAL
                ),
                "wrong_material",
            )?;
            let g = &t.settings.granulated;
            if polarisation_kg(&p, t) / total < g.pol_min {
                failed.push(SpecItem::Polarisation);
            }
            if p.kg(WATER, t) / total > g.moisture_max {
                failed.push(SpecItem::Moisture);
            }
            if ash_kg(&p, t)? / total > g.ash_max {
                failed.push(SpecItem::Ash);
            }
            if colour_kg(&p) / total > g.colour_max {
                failed.push(SpecItem::Colour);
            }
            if (p.kg(GLUCOSE, t) + p.kg(FRUCTOSE, t)) / total > g.reducing_max {
                failed.push(SpecItem::Reducing);
            }
        }
        Product::SodiumBicarbonate => {
            require(lot.material == BICARBONATE_MATERIAL, "wrong_material")?;
            let [assay_min, loss_min, _] = t.bicarbonate_spec;
            let dry = total - p.kg(WATER, t);
            require(dry > 0.0, "empty_lot")?;
            if p.kg(NAHCO3, t) / dry < assay_min {
                failed.push(SpecItem::Assay);
            }
            if ignition_loss_kg(&p, t)? / total < loss_min {
                failed.push(SpecItem::IgnitionLoss);
            }
            if p.mol(NA2CO3) * 1000.0 / total >= t.settings.tests.phenolphthalein_mmol_per_kg {
                failed.push(SpecItem::Carbonate);
            }
            if p.mol(NACL) * 1000.0 / total >= t.settings.tests.chloride_mmol_per_kg {
                failed.push(SpecItem::Chloride);
            }
        }
    }
    Ok(SpecReport { product, failed })
}

/// The share of the dissolved solids that is sucrose (apparent purity by polarisation over
/// Brix is what the player computes; this is the true one).
pub fn true_purity(lot: &OrganicLot, t: &Tables) -> Result<f64, FoodError> {
    let p = Parts::of(lot);
    let d = dissolved_kg(&p, t)?;
    require(d > 0.0, "empty_lot")?;
    Ok(p.kg(SUCROSE, t) / d)
}

// Adsorbed lumps count as nothing to the colorimeter of the liquor (they are on the black).
#[allow(dead_code)]
const _UNUSED: [&str; 1] = [ADS_ORGANIC];
