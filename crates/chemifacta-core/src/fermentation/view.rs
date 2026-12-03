//! What the player can see of a fermentation lot: its appearance, and the
//! classical tests of sugar, starch, vinegar and spirit analysis (polarimeter
//! with Clerget's inversion, Fehling's titration, Barfoed's test, the iodine
//! colour, the hydrometer, the acid titration with steam distillation, the
//! barium test for mineral acid, and the Riche-Bardy and refractometer tests
//! for methanol). Nothing here discloses a composition: every test reads the
//! true lot and gives a number or a verdict, and the bench adds the errors of
//! its instruments.

use serde::{Deserialize, Serialize};

use super::{
    BEER_RECORD, Content, FERM_LIQUIDS, FermError, GAS_RECORD, GRAIN_RECORD, JUICE_RECORD,
    MALT_RECORD, MASH_RECORD, PULP_RECORD, PYROLIGNEOUS_RECORD, ROOT_RECORD, SLUDGE_RECORD,
    SPIRIT_RECORD, STILLAGE_RECORD, TUBER_RECORD, Tables, VINEGAR_RECORD, WOOD_SPIRIT_RECORD,
    require,
};
use crate::{organic::OrganicLot, organic_still::binary};

/// Density of water at 15 C, kg/L (specific gravity is relative to it).
const WATER_15C: f64 = 0.999_10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceCode {
    CerealGrain,
    MaltedCerealGrain,
    FreshRoot,
    FreshTuber,
    SweetJuice,
    PressedPulp,
    PaleMash,
    CloudyBeer,
    ClearSourLiquid,
    DarkStillage,
    WhiteSludge,
    ClearSpirit,
    Gas,
    WoodSpirit,
    DarkWoodVinegar,
}

/// How a lot looks (no composition).
pub fn observe(lot: &OrganicLot) -> AppearanceCode {
    match lot.material.as_str() {
        GRAIN_RECORD => AppearanceCode::CerealGrain,
        MALT_RECORD => AppearanceCode::MaltedCerealGrain,
        ROOT_RECORD => AppearanceCode::FreshRoot,
        TUBER_RECORD => AppearanceCode::FreshTuber,
        JUICE_RECORD => AppearanceCode::SweetJuice,
        PULP_RECORD => AppearanceCode::PressedPulp,
        MASH_RECORD => AppearanceCode::PaleMash,
        BEER_RECORD => AppearanceCode::CloudyBeer,
        VINEGAR_RECORD => AppearanceCode::ClearSourLiquid,
        STILLAGE_RECORD => AppearanceCode::DarkStillage,
        SLUDGE_RECORD => AppearanceCode::WhiteSludge,
        SPIRIT_RECORD => AppearanceCode::ClearSpirit,
        GAS_RECORD => AppearanceCode::Gas,
        WOOD_SPIRIT_RECORD => AppearanceCode::WoodSpirit,
        PYROLIGNEOUS_RECORD => AppearanceCode::DarkWoodVinegar,
        _ => AppearanceCode::ClearSpirit,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    /// Polarimeter, 200 mm tube, 20 C; `inverted` first inverts the sucrose
    /// with hydrochloric acid at 68-70 C (Clerget).
    Polarimeter {
        inverted: bool,
    },
    /// Soxhlet-Fehling titration of a sample diluted `dilution` times.
    Fehling {
        dilution: f64,
    },
    Barfoed,
    Iodine,
    /// Specific gravity at 15 C and the Balling degree (sucrose equivalent).
    Gravity,
    /// N/10 sodium hydroxide on a weighed sample: all acid.
    TotalAcid,
    /// The same on the steam distillate: volatile acid only.
    VolatileAcid,
    /// Barium chloride and the methyl violet test.
    MineralAcid,
    MethanolColour,
    MethanolRefractometer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reading {
    RotationDegrees,
    FehlingTitreMl,
    SpecificGravity,
    BallingFraction,
    AcidTitreMl,
    RefractometerScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    NoReduction,
    BarfoedQuickRed,
    BarfoedSlowRed,
    BarfoedNone,
    IodineBlue,
    IodineViolet,
    IodineRedBrown,
    IodineColourless,
    BariumPrecipitate,
    BariumClear,
    MethanolRed,
    MethanolReddishViolet,
    MethanolViolet,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub readings: Vec<(Reading, f64)>,
    pub verdict: Option<Verdict>,
}

/// The dissolved part of a lot.
#[derive(Debug, Clone)]
struct Solution {
    mass_kg: f64,
    volume_l: f64,
    c: Content,
}

struct Volumes {
    glucose: f64,
    disaccharide: f64,
}

fn volumes(t: &Tables) -> Volumes {
    let g = &t.sourced.sugars.solution_gravity;
    // 100 g of solution of 10 g sugar: 100 / SG mL, of which 90 mL is water.
    let partial = |sg: f64| (100.0 / sg - (100.0 - g[0])) / g[0];
    Volumes {
        glucose: partial(g[1]),
        disaccharide: partial(g[2]),
    }
}

fn require_solution(lot: &OrganicLot) -> Result<(), FermError> {
    require(
        FERM_LIQUIDS.contains(&lot.material.as_str()),
        "not_a_solution",
    )
}

fn solution(lot: &OrganicLot, t: &Tables) -> Result<Solution, FermError> {
    require_solution(lot)?;
    let c = Content::of(lot);
    require(c.water > 0.0, "not_a_solution")?;
    let mm = &t.mm;
    let a = &t.settings.analysis;
    let v = volumes(t);
    let water = c.water * mm.water;
    let ethanol = c.ethanol * mm.ethanol + c.methanol * mm.methanol;
    let mut volume = 0.0;
    let mut mass = water;
    if ethanol > 0.0 {
        let strength = ethanol / (ethanol + water);
        let sg = binary::specific_gravity(strength).map_err(|e| FermError::Data(e.to_string()))?;
        volume += (ethanol + water) / (sg * WATER_15C);
        mass += ethanol;
    } else {
        volume += water / WATER_15C;
    }
    let mut add = |kg: f64, ml_per_g: f64| {
        mass += kg;
        volume += kg * ml_per_g;
    };
    add((c.glucose + c.fructose) * mm.hexose, v.glucose);
    add((c.sucrose + c.maltose) * mm.disaccharide, v.disaccharide);
    add(c.starch_units * mm.unit, a.partial_volume_dextrin);
    add(c.glycerol * mm.glycerol, a.partial_volume_glycerol);
    add(c.succinic * mm.succinic, a.partial_volume_succinic);
    add(c.acetic * mm.acetic, a.partial_volume_acetic);
    add(c.fusel * mm.fusel, a.partial_volume_other);
    add(c.acetaldehyde * mm.acetaldehyde, a.partial_volume_other);
    add(c.h2so4 * mm.h2so4, a.partial_volume_other);
    Ok(Solution {
        mass_kg: mass,
        volume_l: volume,
        c,
    })
}

impl Solution {
    /// Specific gravity at 15 C.
    fn gravity(&self) -> f64 {
        self.mass_kg / self.volume_l / WATER_15C
    }

    /// g per mL of the dissolved amount `mol` of a substance of `molar_kg`.
    fn per_ml(&self, mol: f64, molar_kg: f64) -> f64 {
        mol * molar_kg * 1000.0 / (self.volume_l * 1000.0)
    }
}

/// Rotation, degrees, of the solution in a tube of `tube_dm` at 20 C.
fn rotation(s: &Solution, t: &Tables) -> f64 {
    let r = &t.sourced.sugars.rotation;
    let mm = &t.mm;
    let a = &t.settings.analysis;
    let mass_pct = |mol: f64, molar: f64| 100.0 * mol * molar / s.mass_kg;
    let p_glc = mass_pct(s.c.glucose, mm.hexose);
    let alpha_glc = r[1] + r[2] * p_glc + r[3] * p_glc * p_glc;
    let p_mal = mass_pct(s.c.maltose, mm.disaccharide);
    let alpha_mal = r[5] - r[6] * p_mal - r[7] * 20.0;
    let alpha_fru = r[4];
    let alpha_suc = r[0];
    let c_glc = s.per_ml(s.c.glucose, mm.hexose);
    let c_fru = s.per_ml(s.c.fructose, mm.hexose);
    let c_suc = s.per_ml(s.c.sucrose, mm.disaccharide);
    let c_mal = s.per_ml(s.c.maltose, mm.disaccharide);
    let c_dex = s.per_ml(s.c.starch_units, mm.unit);
    (alpha_glc * c_glc
        + alpha_fru * c_fru
        + alpha_suc * c_suc
        + alpha_mal * c_mal
        + a.dextrin_rotation * c_dex)
        * a.tube_dm
}

fn inverted(s: &Solution) -> Solution {
    let mut out = s.clone();
    out.c.glucose += s.c.sucrose;
    out.c.fructose += s.c.sucrose;
    out.c.water = (s.c.water - s.c.sucrose).max(0.0);
    out.c.sucrose = 0.0;
    out
}

/// Glucose-equivalent reducing sugar, g/mL (Soxhlet: fructose and maltose
/// reduce less per gram).
fn reducing(s: &Solution, t: &Tables) -> f64 {
    let f = &t.sourced.sugars.fehling_ratios;
    let mm = &t.mm;
    let maltose_power = 0.5 * (f[2] + f[3]);
    s.per_ml(s.c.glucose, mm.hexose)
        + s.per_ml(s.c.fructose, mm.hexose) * f[0] / f[1]
        + s.per_ml(s.c.maltose, mm.disaccharide) * maltose_power
}

/// Balling degree (mass fraction of the sucrose solution of the same
/// gravity).
pub fn balling(sg: f64, t: &Tables) -> f64 {
    let v = volumes(t).disaccharide;
    (1.0 - 1.0 / sg) / (1.0 - v)
}

/// Acid equivalents per g of the sample (acetic acid is volatile; succinic
/// acid and sulfuric acid are not).
fn acid_equivalents_per_g(s: &Solution, volatile_only: bool) -> f64 {
    let mut eq = s.c.acetic;
    if !volatile_only {
        eq += 2.0 * s.c.succinic + 2.0 * s.c.h2so4;
    }
    eq / (s.mass_kg * 1000.0)
}

/// Run one classical test on a lot (the true outcome, before instrument
/// errors).
pub fn run_test(lot: &OrganicLot, test: Test, t: &Tables) -> Result<Outcome, FermError> {
    let s = solution(lot, t)?;
    let a = &t.settings.analysis;
    let mm = &t.mm;
    match test {
        Test::Polarimeter { inverted: inv } => {
            let alpha = if inv {
                rotation(&inverted(&s), t)
            } else {
                rotation(&s, t)
            };
            Ok(Outcome {
                readings: vec![(Reading::RotationDegrees, alpha)],
                verdict: None,
            })
        }
        Test::Fehling { dilution } => {
            require(
                dilution.is_finite() && (1.0..=1000.0).contains(&dilution),
                "dilution",
            )?;
            let c = reducing(&s, t) / dilution;
            if c <= 1e-12 {
                return Ok(Outcome {
                    readings: Vec::new(),
                    verdict: Some(Verdict::NoReduction),
                });
            }
            // 10 mL of Fehling's solution take 0.0475 g of glucose.
            let titre_ml = t.sourced.sugars.fehling_ratios[0] / 10.0 / c;
            require(
                titre_ml >= a.fehling_titre_ml[0] && titre_ml <= a.fehling_titre_ml[1],
                "titre_out_of_range",
            )?;
            Ok(Outcome {
                readings: vec![(Reading::FehlingTitreMl, titre_ml)],
                verdict: None,
            })
        }
        Test::Barfoed => {
            let mono = (s.c.glucose + s.c.fructose) * mm.hexose * 1000.0 / s.volume_l;
            let di = s.c.maltose * mm.disaccharide * 1000.0 / s.volume_l;
            let verdict = if mono >= a.barfoed_monosaccharide_g_per_l {
                Verdict::BarfoedQuickRed
            } else if di >= a.barfoed_disaccharide_g_per_l {
                Verdict::BarfoedSlowRed
            } else {
                Verdict::BarfoedNone
            };
            Ok(Outcome {
                readings: Vec::new(),
                verdict: Some(verdict),
            })
        }
        Test::Iodine => {
            let kg = s.c.starch_units * mm.unit;
            let verdict = if kg < 1e-9 {
                Verdict::IodineColourless
            } else if s.c.starch_dp >= a.iodine_dp[0] {
                Verdict::IodineBlue
            } else if s.c.starch_dp >= a.iodine_dp[1] {
                Verdict::IodineViolet
            } else if s.c.starch_dp >= a.iodine_dp[2] {
                Verdict::IodineRedBrown
            } else {
                Verdict::IodineColourless
            };
            Ok(Outcome {
                readings: Vec::new(),
                verdict: Some(verdict),
            })
        }
        Test::Gravity => {
            let sg = s.gravity();
            Ok(Outcome {
                readings: vec![
                    (Reading::SpecificGravity, sg),
                    (Reading::BallingFraction, balling(sg, t)),
                ],
                verdict: None,
            })
        }
        Test::TotalAcid | Test::VolatileAcid => {
            let volatile = test == Test::VolatileAcid;
            let titre_ml = acid_equivalents_per_g(&s, volatile) * a.titration_sample_g * 1.0e4;
            require(titre_ml <= 50.0, "titre_out_of_range")?;
            Ok(Outcome {
                readings: vec![(Reading::AcidTitreMl, titre_ml)],
                verdict: None,
            })
        }
        Test::MineralAcid => {
            let per_kg = s.c.h2so4 * 1000.0 / s.mass_kg;
            Ok(Outcome {
                readings: Vec::new(),
                verdict: Some(if per_kg >= a.mineral_acid_mmol_per_kg {
                    Verdict::BariumPrecipitate
                } else {
                    Verdict::BariumClear
                }),
            })
        }
        Test::MethanolColour => {
            let e = s.c.ethanol * mm.ethanol;
            let m = s.c.methanol * mm.methanol;
            require(e + m > 1e-12, "no_alcohol")?;
            let share = 100.0 * m / (e + m);
            let verdict = if share >= t.sourced.methanol.detection[0] {
                Verdict::MethanolViolet
            } else if share >= a.methanol_reddish_wt {
                Verdict::MethanolReddishViolet
            } else {
                Verdict::MethanolRed
            };
            Ok(Outcome {
                readings: Vec::new(),
                verdict: Some(verdict),
            })
        }
        Test::MethanolRefractometer => {
            let d = &t.sourced.methanol.detection;
            let e_wt = 100.0 * s.c.ethanol * mm.ethanol / s.mass_kg;
            let m_wt = 100.0 * s.c.methanol * mm.methanol / s.mass_kg;
            require(e_wt + m_wt > 1e-9, "no_alcohol")?;
            let scale = e_wt * d[2] / d[1] + m_wt * d[3] / d[1];
            Ok(Outcome {
                readings: vec![(Reading::RefractometerScale, scale)],
                verdict: None,
            })
        }
    }
}

/// Ethanol mass fraction a hydrometer would give for a gravity (the ORG1c
/// table), for tests of the spirit.
pub fn ethanol_fraction_from_gravity(sg: f64) -> Result<f64, FermError> {
    binary::strength_from_gravity(sg)
        .map(|(x, _)| x)
        .map_err(|e| FermError::Data(e.to_string()))
}
