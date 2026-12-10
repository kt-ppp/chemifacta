//! RES3a: the public-health water analyses of the 1870s, from the readings
//! of a balance, a pipette and a burette.
//!
//! Sources (OCR of the archive.org scans read on 2026-12-10; page images not
//! compared; see `docs/process/RES3.md` 2):
//! - J. A. Wanklyn, *Water-analysis*, 4th ed. 1874: the residue of 70 cc
//!   evaporated in a platinum dish; **chlorine** with a silver nitrate
//!   solution of 4.79 g/L (1 cc = 1 mg Cl), potassium chromate as indicator,
//!   70 cc of water, a blank trial with distilled water; **hardness** by
//!   Clark's soap test (1 cc of the soap solution = 1 mg CaCO3, 70 cc of
//!   water, a lather lasting 5 minutes, never more than 16 cc of soap in 70 cc,
//!   and the 70 cc of distilled water itself consume soap equal to 1 mg CaCO3).
//! - E. Frankland, *Water analysis for sanitary purposes*, 1880: the same
//!   soap test, "if more than 16 volumes of soap to 50 of water are needed,
//!   dilute"; salts of magnesium make the curd light, dilute until less than
//!   7 cc of soap are needed.
//! - The gravimetric sulfate (BaSO4) and the pycnometer are textbook methods
//!   (Fresenius's *Quantitative chemical analysis*): the page was not checked.
//!
//! Classes of the values: [出典] the standard solutions, the 70 cc, 16 cc and
//! the soap blank; [推算] the solubility of BaSO4 from its solubility product
//! and the density from the usual brine tables; [暫定] every resolution,
//! random half-width, endpoint blank and duration below; [簡略化] the salts
//! are anhydrous neutral salts, no organic matter, no carbonate.
//!
//! The model never returns the true composition. [`perform`] draws the
//! readings (the only place the composition is read) from a seeded stream;
//! [`evaluate`] turns the readings into a value with its uncertainty and
//! detection limit from the readings alone.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Neutral salts a water sample can hold (the salts of the planet's waters).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Salt {
    NaCl,
    KCl,
    MgCl2,
    CaCl2,
    Na2SO4,
}

// Standard atomic weights (IUPAC), g/mol.
const NA: f64 = 22.98977;
const K: f64 = 39.0983;
const MG: f64 = 24.305;
const CA: f64 = 40.078;
const CL: f64 = 35.45;
const S: f64 = 32.06;
const O: f64 = 15.999;
const SO4: f64 = S + 4.0 * O;
const CACO3: f64 = CA + 12.011 + 3.0 * O;
const BASO4: f64 = 137.327 + SO4;

impl Salt {
    pub fn molar_mass(self) -> f64 {
        match self {
            Salt::NaCl => NA + CL,
            Salt::KCl => K + CL,
            Salt::MgCl2 => MG + 2.0 * CL,
            Salt::CaCl2 => CA + 2.0 * CL,
            Salt::Na2SO4 => 2.0 * NA + SO4,
        }
    }
    /// Mass of chloride per mass of salt.
    fn chloride_fraction(self) -> f64 {
        let n = match self {
            Salt::NaCl | Salt::KCl => 1.0,
            Salt::MgCl2 | Salt::CaCl2 => 2.0,
            Salt::Na2SO4 => 0.0,
        };
        n * CL / self.molar_mass()
    }
    fn sulfate_fraction(self) -> f64 {
        if self == Salt::Na2SO4 {
            SO4 / self.molar_mass()
        } else {
            0.0
        }
    }
    /// Moles of hardness ions (Ca2+ and Mg2+) per mole of salt.
    fn hardness_ions(self) -> f64 {
        matches!(self, Salt::MgCl2 | Salt::CaCl2) as u8 as f64
    }
}

/// The true composition of a water, mg per litre of water. Backend only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Composition {
    pub salts_mg_per_l: BTreeMap<Salt, f64>,
    /// Solutes the methods cannot name (counted in the residue only).
    pub other_mg_per_l: f64,
}

impl Composition {
    fn total_mg_per_l(&self) -> f64 {
        self.salts_mg_per_l.values().sum::<f64>() + self.other_mg_per_l
    }
    fn chloride_mg_per_l(&self) -> f64 {
        self.salts_mg_per_l
            .iter()
            .map(|(s, m)| m * s.chloride_fraction())
            .sum()
    }
    fn sulfate_mg_per_l(&self) -> f64 {
        self.salts_mg_per_l
            .iter()
            .map(|(s, m)| m * s.sulfate_fraction())
            .sum()
    }
    /// mmol of Ca2+ + Mg2+ per litre; the hardness in mg CaCO3 per litre is
    /// this times the molar mass of CaCO3.
    fn hardness_mmol_per_l(&self) -> (f64, f64) {
        let mut mg_part = 0.0;
        let mut total = 0.0;
        for (s, m) in &self.salts_mg_per_l {
            let n = m / s.molar_mass() * s.hardness_ions();
            total += n;
            if *s == Salt::MgCl2 {
                mg_part += n;
            }
        }
        (total, mg_part)
    }
    fn hardness_mg_per_l(&self) -> f64 {
        self.hardness_mmol_per_l().0 * CACO3
    }
    /// Density of the solution at 25 C, g/mL [推算]: water 0.997047 plus
    /// 0.72 g/mL per 1000 g/L of solute (the sodium chloride and seawater
    /// tables: 10 g/L raises it by about 0.007).
    fn density_g_per_ml(&self) -> f64 {
        0.997047 + 0.72e-3 * self.total_mg_per_l() / 1000.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Method {
    /// Total solids: evaporation to dryness at 100 C and weighing.
    Residue,
    /// Chloride by the silver nitrate titration, chromate indicator.
    Chloride,
    /// Total hardness by Clark's soap test.
    Hardness,
    /// Sulfate as barium sulfate, weighed after ignition.
    Sulfate,
    /// Density by a 50 mL pycnometer at 25 C.
    Density,
}

pub const METHODS: [Method; 5] = [
    Method::Residue,
    Method::Chloride,
    Method::Hardness,
    Method::Sulfate,
    Method::Density,
];

impl Method {
    pub fn code(self) -> &'static str {
        match self {
            Method::Residue => "residue",
            Method::Chloride => "chloride",
            Method::Hardness => "hardness",
            Method::Sulfate => "sulfate",
            Method::Density => "density",
        }
    }
    pub fn from_code(code: &str) -> Option<Method> {
        METHODS.into_iter().find(|m| m.code() == code)
    }
    /// The aliquot of the sample the method takes, mL: (minimum, maximum).
    pub fn aliquot_range_ml(self) -> (f64, f64) {
        match self {
            Method::Residue => (10.0, 250.0),
            Method::Chloride | Method::Hardness => (1.0, 70.0),
            Method::Sulfate => (50.0, 500.0),
            Method::Density => (50.0, 50.0),
        }
    }
    /// Unit of the value.
    pub fn unit(self) -> &'static str {
        match self {
            Method::Residue | Method::Chloride | Method::Sulfate => "mg/L",
            Method::Hardness => "mg/L CaCO3",
            Method::Density => "g/mL",
        }
    }
}

/// Why a method was refused. Codes only; the screen has the sentences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Error {
    /// The aliquot is outside what the glassware or the dish takes.
    AliquotRange,
    /// The titration needs more than the burette holds (chloride 25 mL) or
    /// than the soap test allows (16 mL): take less of the sample.
    TooConcentrated,
}

impl Error {
    pub fn code(self) -> &'static str {
        match self {
            Error::AliquotRange => "aliquot_range",
            Error::TooConcentrated => "too_concentrated",
        }
    }
}

/// What was read off the instruments. This and the aliquot are all
/// [`evaluate`] sees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Readings {
    pub method: Method,
    pub aliquot_ml: f64,
    /// Burette reading (mL), mass of the residue or of the BaSO4 (mg), or the
    /// mass of the liquid in the pycnometer (mg).
    pub reading: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flag {
    /// The value is below the detection limit; no value is reported.
    BelowLimit,
    /// More than 7 mL of soap in 70 mL: with magnesium the curd is light and
    /// the endpoint less sure, so Frankland has the water diluted. The
    /// readings cannot tell the cause, only the amount.
    MuchSoap,
    /// The sulfate precipitate is light: the loss in the filtrate is a large
    /// part of it.
    SolubilityLoss,
}

impl Flag {
    pub fn code(self) -> &'static str {
        match self {
            Flag::BelowLimit => "below_limit",
            Flag::MuchSoap => "much_soap",
            Flag::SolubilityLoss => "solubility_loss",
        }
    }
}

/// The result of one analysis: what the player is told.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assay {
    pub method: Method,
    pub aliquot_ml: f64,
    pub reading: f64,
    /// `None` below the detection limit.
    pub value: Option<f64>,
    /// Standard uncertainty, same unit as the value.
    pub uncertainty: f64,
    pub detection_limit: f64,
    /// Hardness in Clark degrees (grains of CaCO3 in 70 000 grains of water,
    /// Wanklyn's soap-measures of a 70 cc "gallon").
    pub clark_degrees: Option<f64>,
    pub flags: Vec<Flag>,
}

// ---- instruments [暫定] ----
const BURETTE_CAPACITY_ML: f64 = 25.0;
const BURETTE_RESOLUTION_ML: f64 = 0.05;
const ENDPOINT_HALF_WIDTH_ML: f64 = 0.05;
const CHLORIDE_BLANK_ML: f64 = 0.15;
const CHLORIDE_BLANK_CORRECTED_ML: f64 = 0.10;
const SOAP_BURETTE_RESOLUTION_ML: f64 = 0.1;
const SOAP_ENDPOINT_HALF_WIDTH_ML: f64 = 0.2;
const SOAP_MAX_ML: f64 = 16.0;
/// [出典] Wanklyn: 70 cc of distilled water consume soap of 1 mg CaCO3.
const SOAP_BLANK_ML: f64 = 1.0;
const SOAP_MAGNESIUM_LIMIT_ML: f64 = 7.0;
const REACTION_ML: f64 = 70.0;
const BALANCE_RESOLUTION_MG: f64 = 0.1;
const BALANCE_HALF_WIDTH_MG: f64 = 0.2;
const DRYING_RESIDUAL_FRACTION: f64 = 0.003;
const PIPETTE_FRACTION: f64 = 0.001;
const PIPETTE_ABSOLUTE_ML: f64 = 0.02;
const FILTER_ASH_MG: f64 = 0.2;
/// [推算] BaSO4 in water at 25 C from the solubility product, mg/L; washing
/// and filtrate together are taken as the aliquot plus 20 mL.
const BASO4_SOLUBILITY_MG_PER_L: f64 = 2.4;
const PYCNOMETER_ML: f64 = 50.0;
const PYCNOMETER_RESOLUTION_MG: f64 = 1.0;
const PYCNOMETER_HALF_WIDTH_MG: f64 = 2.0;
/// One mg of CaCO3 in 70 cc is 1 grain in a gallon: mg/L per Clark degree.
const CLARK_MG_PER_L: f64 = 1000.0 / REACTION_ML;

/// SplitMix64: the high 53 bits map to [0,1).
fn uniform(rng: &mut u64) -> f64 {
    *rng = rng.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *rng;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^= x >> 31;
    (x >> 11) as f64 / 9007199254740992.0
}

fn round_to(value: f64, resolution: f64) -> f64 {
    (value / resolution).round() * resolution
}

/// A measurement error uniform in ±`half`.
fn noise(rng: &mut u64, half: f64) -> f64 {
    (2.0 * uniform(rng) - 1.0) * half
}

/// The aliquot actually delivered, mL (the pipette's own error).
fn delivered_ml(aliquot: f64, rng: &mut u64) -> f64 {
    aliquot + noise(rng, PIPETTE_FRACTION * aliquot + PIPETTE_ABSOLUTE_ML)
}

fn aliquot_check(method: Method, aliquot_ml: f64) -> Result<(), Error> {
    let (low, high) = method.aliquot_range_ml();
    if aliquot_ml.is_finite() && aliquot_ml >= low && aliquot_ml <= high {
        Ok(())
    } else {
        Err(Error::AliquotRange)
    }
}

/// Carry out the method on a water of the given true composition and read the
/// instruments. The seed fixes the instrument errors: the same seed gives the
/// same readings (a repeated analysis uses another seed).
pub fn read(
    composition: &Composition,
    method: Method,
    aliquot_ml: f64,
    seed: u64,
) -> Result<Readings, Error> {
    aliquot_check(method, aliquot_ml)?;
    let mut rng = seed ^ 0x5eed_0a7e_0000_0000 ^ ((method as u64) << 56);
    let v = delivered_ml(aliquot_ml, &mut rng);
    let reading = match method {
        Method::Residue => {
            let mg = composition.total_mg_per_l() * v / 1000.0;
            let mg = mg * (1.0 + DRYING_RESIDUAL_FRACTION) + noise(&mut rng, BALANCE_HALF_WIDTH_MG);
            round_to(mg, BALANCE_RESOLUTION_MG)
        }
        Method::Chloride => {
            let titre = composition.chloride_mg_per_l() * v / 1000.0 + CHLORIDE_BLANK_ML;
            if titre > BURETTE_CAPACITY_ML {
                return Err(Error::TooConcentrated);
            }
            round_to(
                titre + noise(&mut rng, ENDPOINT_HALF_WIDTH_ML),
                BURETTE_RESOLUTION_ML,
            )
        }
        Method::Hardness => {
            let titre = composition.hardness_mg_per_l() * v / 1000.0 + SOAP_BLANK_ML;
            if titre > SOAP_MAX_ML {
                return Err(Error::TooConcentrated);
            }
            let (total, magnesium) = composition.hardness_mmol_per_l();
            let curd = total > 0.0 && magnesium / total > 0.5 && titre > SOAP_MAGNESIUM_LIMIT_ML;
            let half = SOAP_ENDPOINT_HALF_WIDTH_ML * if curd { 2.0 } else { 1.0 };
            round_to(titre + noise(&mut rng, half), SOAP_BURETTE_RESOLUTION_ML)
        }
        Method::Sulfate => {
            let mg_so4 = composition.sulfate_mg_per_l() * v / 1000.0;
            let precipitate = mg_so4 * BASO4 / SO4;
            let lost = (BASO4_SOLUBILITY_MG_PER_L * (aliquot_ml + 20.0) / 1000.0).min(precipitate);
            let mg = precipitate - lost
                + FILTER_ASH_MG * uniform(&mut rng)
                + noise(&mut rng, BALANCE_HALF_WIDTH_MG);
            round_to(mg.max(0.0), BALANCE_RESOLUTION_MG)
        }
        Method::Density => {
            let mg = composition.density_g_per_ml() * PYCNOMETER_ML * 1000.0
                + noise(&mut rng, PYCNOMETER_HALF_WIDTH_MG);
            round_to(mg, PYCNOMETER_RESOLUTION_MG)
        }
    };
    Ok(Readings {
        method,
        aliquot_ml,
        reading,
    })
}

/// The value, uncertainty and detection limit from the readings alone.
pub fn evaluate(r: &Readings) -> Assay {
    let v = r.aliquot_ml;
    let rel_volume = PIPETTE_FRACTION + PIPETTE_ABSOLUTE_ML / v;
    let uniform_sd = |half: f64| half / 3.0_f64.sqrt();
    let resolution_sd = |res: f64| res / 12.0_f64.sqrt();
    let mut flags = Vec::new();
    let mut clark = None;
    // (value, standard uncertainty, detection limit) in the unit of the method.
    let (value, uncertainty, limit) = match r.method {
        Method::Residue => {
            let sd_mg =
                uniform_sd(BALANCE_HALF_WIDTH_MG).hypot(resolution_sd(BALANCE_RESOLUTION_MG));
            let value = r.reading / v * 1000.0;
            let unc = (sd_mg * 1000.0 / v)
                .hypot(value * rel_volume)
                .hypot(value * DRYING_RESIDUAL_FRACTION);
            (value, unc, 3.0 * sd_mg * 1000.0 / v)
        }
        Method::Chloride => {
            let sd_ml = uniform_sd(ENDPOINT_HALF_WIDTH_ML)
                .hypot(resolution_sd(BURETTE_RESOLUTION_ML))
                .hypot(CHLORIDE_BLANK_ML - CHLORIDE_BLANK_CORRECTED_ML);
            let value = (r.reading - CHLORIDE_BLANK_CORRECTED_ML).max(0.0) * 1000.0 / v;
            let unc = (sd_ml * 1000.0 / v).hypot(value * rel_volume);
            (value, unc, 3.0 * sd_ml * 1000.0 / v)
        }
        Method::Hardness => {
            let curd = r.reading > SOAP_MAGNESIUM_LIMIT_ML;
            let half = SOAP_ENDPOINT_HALF_WIDTH_ML;
            let sd_ml = uniform_sd(half).hypot(resolution_sd(SOAP_BURETTE_RESOLUTION_ML));
            let value = (r.reading - SOAP_BLANK_ML).max(0.0) * 1000.0 / v;
            let unc = (sd_ml * 1000.0 / v).hypot(value * rel_volume);
            if curd {
                flags.push(Flag::MuchSoap);
            }
            clark = Some(value / CLARK_MG_PER_L);
            (value, unc, 3.0 * sd_ml * 1000.0 / v)
        }
        Method::Sulfate => {
            let sd_mg = uniform_sd(BALANCE_HALF_WIDTH_MG)
                .hypot(resolution_sd(BALANCE_RESOLUTION_MG))
                .hypot(FILTER_ASH_MG / 12.0_f64.sqrt());
            let to_so4 = SO4 / BASO4;
            let value = r.reading * to_so4 / v * 1000.0;
            let loss_mg = BASO4_SOLUBILITY_MG_PER_L * (v + 20.0) / 1000.0;
            let unc = (sd_mg * to_so4 * 1000.0 / v)
                .hypot(value * rel_volume)
                .hypot(loss_mg * to_so4 * 1000.0 / v / 2.0);
            if r.reading < 5.0 * loss_mg {
                flags.push(Flag::SolubilityLoss);
            }
            (value, unc, 3.0 * sd_mg * to_so4 * 1000.0 / v)
        }
        Method::Density => {
            let sd_mg =
                uniform_sd(PYCNOMETER_HALF_WIDTH_MG).hypot(resolution_sd(PYCNOMETER_RESOLUTION_MG));
            let value = r.reading / 1000.0 / PYCNOMETER_ML;
            let unc = (sd_mg / 1000.0 / PYCNOMETER_ML).hypot(value * 1e-4);
            // The density of pure water at 25 C is known; a difference below
            // three standard uncertainties of it is not a measurement of salt.
            (value, unc, 0.997047 + 3.0 * unc)
        }
    };
    let below = match r.method {
        Method::Density => false,
        _ => value < limit,
    };
    if below {
        flags.push(Flag::BelowLimit);
    }
    Assay {
        method: r.method,
        aliquot_ml: r.aliquot_ml,
        reading: r.reading,
        value: if below { None } else { Some(value) },
        uncertainty,
        detection_limit: limit,
        clark_degrees: if below { None } else { clark },
        flags,
    }
}

/// Carry out and evaluate: the readings, then the result from them.
pub fn perform(
    composition: &Composition,
    method: Method,
    aliquot_ml: f64,
    seed: u64,
) -> Result<Assay, Error> {
    Ok(evaluate(&read(composition, method, aliquot_ml, seed)?))
}

/// Seconds of a laboratory working day [暫定]: 8 hours.
pub const LAB_DAY_SECONDS: u64 = 8 * 3600;

/// Whole working days the analysis takes after the day it is started (work
/// that fits in the rest of the day is done on the same day).
pub fn duration_days(method: Method, aliquot_ml: f64) -> u64 {
    duration_seconds(method, aliquot_ml) / LAB_DAY_SECONDS
}

/// Seconds of the work [暫定]: the water bath takes 100 W off the evaporation
/// (2257 J/g), then drying, cooling and weighing; the titrations are short;
/// the sulfate stands over the night (12 hours) before the filtration.
pub fn duration_seconds(method: Method, aliquot_ml: f64) -> u64 {
    let s = match method {
        Method::Residue => aliquot_ml * 2257.0 / 100.0 + 600.0 + 3600.0 + 1800.0,
        Method::Chloride => 900.0,
        Method::Hardness => 1200.0,
        Method::Sulfate => 1800.0 + 12.0 * 3600.0 + 1200.0 + 1800.0 + 1200.0,
        Method::Density => 900.0,
    };
    s.ceil() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn river() -> Composition {
        // A river of the planet: 120 mg/L of solutes, a little hard.
        Composition {
            salts_mg_per_l: BTreeMap::from([
                (Salt::NaCl, 30.0),
                (Salt::CaCl2, 50.0),
                (Salt::Na2SO4, 40.0),
            ]),
            other_mg_per_l: 0.0,
        }
    }

    fn brine() -> Composition {
        Composition {
            salts_mg_per_l: BTreeMap::from([
                (Salt::NaCl, 25_000.0),
                (Salt::MgCl2, 3_000.0),
                (Salt::Na2SO4, 4_000.0),
                (Salt::KCl, 700.0),
            ]),
            other_mg_per_l: 0.0,
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_readings_and_another_seed_a_different_one() {
        let a = read(&river(), Method::Chloride, 70.0, 7).unwrap();
        assert_eq!(a, read(&river(), Method::Chloride, 70.0, 7).unwrap());
        let others: Vec<f64> = (0..8)
            .map(|s| read(&river(), Method::Chloride, 70.0, s).unwrap().reading)
            .collect();
        assert!(others.iter().any(|r| *r != others[0]));
    }

    #[test]
    fn each_method_finds_the_truth_within_a_few_uncertainties() {
        let c = river();
        let truth = |m: Method| match m {
            Method::Residue => c.total_mg_per_l(),
            Method::Chloride => c.chloride_mg_per_l(),
            Method::Hardness => c.hardness_mg_per_l(),
            Method::Sulfate => c.sulfate_mg_per_l(),
            Method::Density => c.density_g_per_ml(),
        };
        for method in METHODS {
            let (low, high) = method.aliquot_range_ml();
            for seed in 0..40 {
                let a = perform(&c, method, high.min(low.max(70.0)), seed);
                let Ok(a) = a else { continue };
                let Some(value) = a.value else { continue };
                let t = truth(method);
                // The residue keeps the 0.3 % of water left in it; the
                // sulfate loses what dissolves: both inside the uncertainty
                // within four standard uncertainties.
                assert!(
                    (value - t).abs() <= 4.0 * a.uncertainty,
                    "{method:?} seed {seed}: {value} vs {t} ± {}",
                    a.uncertainty
                );
            }
        }
    }

    #[test]
    fn a_dilute_water_has_chloride_below_the_limit_of_a_small_aliquot() {
        // 20 mg/L of chloride in 1 mL: 0.02 mg, below the blank of the endpoint.
        let a = perform(&river(), Method::Chloride, 1.0, 3).unwrap();
        assert_eq!(a.value, None);
        assert!(a.flags.contains(&Flag::BelowLimit));
        // The larger aliquot finds it.
        let a = perform(&river(), Method::Chloride, 70.0, 3).unwrap();
        assert!(a.value.is_some());
    }

    #[test]
    fn a_strong_brine_needs_a_smaller_aliquot() {
        let c = brine();
        assert_eq!(
            read(&c, Method::Chloride, 70.0, 1).err(),
            Some(Error::TooConcentrated)
        );
        assert_eq!(
            read(&c, Method::Hardness, 70.0, 1).err(),
            Some(Error::TooConcentrated)
        );
        let a = perform(&c, Method::Chloride, 1.0, 1).unwrap();
        let t = c.chloride_mg_per_l();
        let v = a.value.unwrap();
        assert!((v - t).abs() <= 4.0 * a.uncertainty, "{v} vs {t}");
        // A dilute aliquot of the brine is not a precise one: the pipette's
        // own error enters.
        assert!(a.uncertainty / v > 0.01);
    }

    #[test]
    fn the_hardness_in_clark_degrees_follows_the_soap_measures_of_70_cc() {
        // 100 mg/L CaCO3 equivalent: 7 grains per gallon (7 soap measures).
        let c = Composition {
            salts_mg_per_l: BTreeMap::from([(
                Salt::CaCl2,
                100.0 * Salt::CaCl2.molar_mass() / CACO3,
            )]),
            other_mg_per_l: 0.0,
        };
        assert!((c.hardness_mg_per_l() - 100.0).abs() < 1e-9);
        let a = perform(&c, Method::Hardness, 70.0, 5).unwrap();
        let clark = a.clark_degrees.unwrap();
        assert!((clark - 7.0).abs() < 0.5, "{clark}");
    }

    #[test]
    fn a_hard_water_with_much_soap_is_flagged() {
        let c = Composition {
            salts_mg_per_l: BTreeMap::from([(Salt::MgCl2, 100.0)]),
            other_mg_per_l: 0.0,
        };
        let a = perform(&c, Method::Hardness, 70.0, 1).unwrap();
        assert!(a.flags.contains(&Flag::MuchSoap));
    }

    #[test]
    fn the_aliquot_must_fit_the_glassware() {
        for (m, a) in [
            (Method::Chloride, 0.5),
            (Method::Chloride, 71.0),
            (Method::Residue, 5.0),
            (Method::Sulfate, 600.0),
            (Method::Density, 40.0),
            (Method::Residue, f64::NAN),
        ] {
            assert_eq!(read(&river(), m, a, 1).err(), Some(Error::AliquotRange));
        }
    }

    #[test]
    fn a_fresh_water_density_is_not_told_apart_from_pure_water_but_a_brine_is() {
        let fresh = perform(&river(), Method::Density, 50.0, 2).unwrap();
        assert!(fresh.value.unwrap() - 0.997047 < 3.0 * fresh.uncertainty + 1e-4);
        let sea = perform(&brine(), Method::Density, 50.0, 2).unwrap();
        assert!(sea.value.unwrap() > 1.02);
    }

    #[test]
    fn the_result_does_not_carry_the_composition() {
        let a = perform(&river(), Method::Chloride, 70.0, 9).unwrap();
        // Everything in the result is a reading or derived from the readings.
        let text = serde_json::to_string(&a).unwrap();
        assert!(!text.contains("salts"));
        assert_eq!(
            a,
            evaluate(&read(&river(), Method::Chloride, 70.0, 9).unwrap())
        );
    }

    #[test]
    fn durations_follow_the_work() {
        assert!(duration_seconds(Method::Residue, 250.0) > duration_seconds(Method::Residue, 10.0));
        assert!(duration_seconds(Method::Sulfate, 100.0) > 12 * 3600);
        assert!(duration_seconds(Method::Chloride, 70.0) < 3600);
        assert_eq!(duration_days(Method::Chloride, 70.0), 0);
        assert_eq!(duration_days(Method::Sulfate, 100.0), 1);
    }
}
