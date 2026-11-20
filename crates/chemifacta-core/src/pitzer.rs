//! Molality-based Pitzer activities, independent of speciation and inventory.
//!
//! Parameters are read from an unchanged, pinned USGS PHREEQC distribution.
//! See `data/M3a-pitzer-sources.md` for equations, provenance and limitations.
//! Missing empirical interactions are **zero approximations**, returned in
//! [`PitzerResult::missing_interactions`]; use [`PitzerDatabase::evaluate_strict`]
//! to reject them. Individual-ion coefficients use the unscaled Pitzer
//! convention (no MacInnes transformation). No pressure correction is applied.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::units::Temperature;

pub const MIN_TEMPERATURE_K: f64 = 273.15;
pub const MAX_TEMPERATURE_K: f64 = 373.15;
/// Implementation guard, not a universal validity claim for every salt.
pub const MAX_IONIC_STRENGTH_MOL_KG: f64 = 12.0;
pub const MAX_TOTAL_MOLALITY: f64 = 24.0;
/// Avoid cancellation in the empirical Chebyshev electrostatic mixing fit.
pub const MIN_NONZERO_IONIC_STRENGTH_MOL_KG: f64 = 1e-12;
pub const SOURCE_URL: &str = "https://raw.githubusercontent.com/phreeqc-dev/phreeqc3/875716e9163a34d00bfcfdfbe80b44145e67fa3f/database/pitzer.dat";
pub const SOURCE_SHA256: &str = "3640e62aee63a118f800b115b46a2760576e63e05e1792022315a28f75dbe9bb";

const SPECIES: [(&str, i32); 16] = [
    ("Na+", 1),
    ("K+", 1),
    ("Mg^2+", 2),
    ("Ca^2+", 2),
    ("H+", 1),
    ("Cl-", -1),
    ("SO4^2-", -2),
    ("OH-", -1),
    ("HCO3-", -1),
    ("CO3^2-", -2),
    ("NH4+", 1),
    ("CO2", 0),
    ("NH3", 0),
    ("HSO4-", -1),
    ("MgOH+", 1),
    ("MgCO3", 0),
];
const N: usize = SPECIES.len();
const TR: f64 = 298.15;
const WATER_MOLES_PER_KG: f64 = 55.50837; // PHREEQC convention.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InteractionKind {
    Beta0,
    Beta1,
    Beta2,
    Cphi,
    Theta,
    Lambda,
    Psi,
    Zeta,
}

impl InteractionKind {
    fn arity(self) -> usize {
        match self {
            Self::Psi | Self::Zeta => 3,
            _ => 2,
        }
    }
}

/// PHREEQC's six-coefficient P(T), distinct from its analytic log K(T).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TemperatureCoefficients(pub [f64; 6]);

impl TemperatureCoefficients {
    pub fn evaluate(self, temperature: Temperature) -> Result<f64, PitzerError> {
        check_temperature(temperature)?;
        let t = temperature.0;
        let a = self.0;
        let value = a[0]
            + a[1] * (1.0 / t - 1.0 / TR)
            + a[2] * (t / TR).ln()
            + a[3] * (t - TR)
            + a[4] * (t * t - TR * TR)
            + a[5] * (1.0 / (t * t) - 1.0 / (TR * TR));
        if !value.is_finite() {
            return Err(PitzerError::NonfiniteResult);
        }
        Ok(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Parameter {
    kind: InteractionKind,
    species: [usize; 3],
    coefficients: TemperatureCoefficients,
    source_line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitzerDatabase {
    parameters: std::sync::Arc<BTreeMap<(InteractionKind, Vec<usize>), Parameter>>,
    alphas: std::sync::Arc<BTreeMap<[usize; 2], [f64; 2]>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitzerResult {
    /// Dimensionless molal activity coefficient, for every supplied key,
    /// including supplied zero-molality species (infinite-dilution probes).
    pub log10_gammas: BTreeMap<String, f64>,
    pub water_activity: f64,
    /// mol/kg water; not mol/L solution.
    pub ionic_strength: f64,
    pub osmotic_coefficient: f64,
    /// Missing binary/like-ion/ternary/neutral parameter families that affect
    /// the requested coefficients. Their empirical terms were set to zero.
    /// An explicitly tabulated zero is never reported as missing.
    pub missing_interactions: Vec<String>,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum PitzerError {
    #[error("unsupported Pitzer species {0}; canonical formulas are required")]
    UnsupportedSpecies(String),
    #[error("invalid molality for {species}: {value}")]
    InvalidMolality { species: String, value: f64 },
    #[error("Pitzer temperature {0} K is outside 273.15..=373.15 K")]
    TemperatureOutOfRange(f64),
    #[error("Pitzer ionic strength {0} mol/kg is outside {{0}} or [1e-12,12]")]
    IonicStrengthOutOfRange(f64),
    #[error("Pitzer total molality {0} exceeds 24 mol/kg")]
    TotalMolalityOutOfRange(f64),
    #[error("invalid Pitzer database at line {line}: {reason}")]
    InvalidDatabase { line: usize, reason: String },
    #[error("missing empirical Pitzer interactions: {0:?}")]
    MissingInteractions(Vec<String>),
    #[error("Pitzer result has a nonfinite coefficient")]
    NonfiniteResult,
    #[error("Pitzer osmotic coefficient {0} gives nonphysical water activity")]
    NonphysicalWaterActivity(f64),
}

impl PitzerDatabase {
    pub fn builtin() -> Result<Self, PitzerError> {
        static BUILTIN: std::sync::OnceLock<PitzerDatabase> = std::sync::OnceLock::new();
        if let Some(db) = BUILTIN.get() {
            return Ok(db.clone());
        }
        // Raw upstream bytes contain non-UTF8 degree signs in comments.
        let db = Self::from_phreeqc(&String::from_utf8_lossy(include_bytes!(
            "../../../data/pitzer.dat"
        )))?;
        let _ = BUILTIN.set(db.clone());
        Ok(db)
    }

    /// Read the supported subset of a PHREEQC PITZER data block. Non-target
    /// species are skipped; malformed target rows and unsupported block options
    /// are errors. Last definitions replace earlier rows, as in PHREEQC.
    pub fn from_phreeqc(input: &str) -> Result<Self, PitzerError> {
        let mut parameters = BTreeMap::new();
        let mut alphas = BTreeMap::new();
        let mut active = false;
        let mut kind = None;
        let mut is_alphas = false;
        for (index, raw) in input.lines().enumerate() {
            let line = index + 1;
            let text = raw.split('#').next().unwrap_or("").trim();
            if text == "PITZER" {
                active = true;
                continue;
            }
            if !active || text.is_empty() {
                continue;
            }
            let fields: Vec<_> = text.split_whitespace().collect();
            let first = fields[0]; // Nonempty text has at least one field.
            if first.starts_with('-') {
                is_alphas = false;
                kind = match first.to_ascii_uppercase().as_str() {
                    "-B0" => Some(InteractionKind::Beta0),
                    "-B1" => Some(InteractionKind::Beta1),
                    "-B2" => Some(InteractionKind::Beta2),
                    "-C0" => Some(InteractionKind::Cphi),
                    "-THETA" => Some(InteractionKind::Theta),
                    "-LAMBDA" => Some(InteractionKind::Lambda),
                    "-PSI" => Some(InteractionKind::Psi),
                    "-ZETA" => Some(InteractionKind::Zeta),
                    "-ALPHAS" => {
                        is_alphas = true;
                        None
                    }
                    _ => return Err(invalid(line, "unsupported PITZER option")),
                };
                if fields.len() != 1 {
                    return Err(invalid(line, "parameter block header must stand alone"));
                }
                continue;
            }
            if fields.len() == 1 {
                break;
            } // Next PHREEQC keyword.
            let arity = kind.map_or(2, InteractionKind::arity);
            if fields.len() < arity + 1 {
                return Err(invalid(line, "missing parameter fields"));
            }
            let mut indices = Vec::new();
            for field in &fields[..arity] {
                if let Some(i) = source_species_index(field) {
                    indices.push(i);
                }
            }
            if indices.len() != arity {
                continue;
            }
            indices.sort_unstable();
            let numbers = &fields[arity..];
            let limit = if is_alphas { 2 } else { 6 };
            if numbers.len() > limit {
                return Err(invalid(line, "too many coefficients"));
            }
            let mut coefficients = [0.0; 6];
            for (i, number) in numbers.iter().enumerate() {
                let value = number
                    .parse::<f64>()
                    .map_err(|_| invalid(line, "invalid coefficient"))?;
                if !value.is_finite() {
                    return Err(invalid(line, "nonfinite coefficient"));
                }
                coefficients[i] = value;
            }
            if is_alphas {
                if numbers.len() != 2
                    || coefficients[0] <= 0.0
                    || coefficients[1] <= 0.0
                    || SPECIES[indices[0]].1 * SPECIES[indices[1]].1 >= 0
                {
                    return Err(invalid(
                        line,
                        "alphas require an opposite-charge pair and two positive values",
                    ));
                }
                alphas.insert([indices[0], indices[1]], [coefficients[0], coefficients[1]]);
                continue;
            }
            let parameter_kind =
                kind.ok_or_else(|| invalid(line, "missing interaction block header"))?;
            validate_interaction(parameter_kind, &indices, line)?;
            let mut species = [0; 3];
            species[..arity].copy_from_slice(&indices);
            parameters.insert(
                (parameter_kind, indices),
                Parameter {
                    kind: parameter_kind,
                    species,
                    coefficients: TemperatureCoefficients(coefficients),
                    source_line: line,
                },
            );
        }
        if parameters.is_empty() {
            return Err(invalid(0, "no supported Pitzer parameters"));
        }
        Ok(Self {
            parameters: std::sync::Arc::new(parameters),
            alphas: std::sync::Arc::new(alphas),
        })
    }

    pub fn supported_species(&self) -> impl Iterator<Item = &'static str> {
        SPECIES.iter().map(|entry| entry.0)
    }

    pub fn parameter(
        &self,
        kind: InteractionKind,
        species: &[&str],
    ) -> Option<TemperatureCoefficients> {
        self.parameter_row(kind, species)
            .map(|row| row.coefficients)
    }

    /// 1-based source line in the supplied PHREEQC text.
    pub fn parameter_source_line(&self, kind: InteractionKind, species: &[&str]) -> Option<usize> {
        self.parameter_row(kind, species).map(|row| row.source_line)
    }

    fn parameter_row(&self, kind: InteractionKind, species: &[&str]) -> Option<&Parameter> {
        if species.len() != kind.arity() {
            return None;
        }
        let mut indices: Vec<usize> = species
            .iter()
            .map(|s| species_index(s))
            .collect::<Option<_>>()?;
        indices.sort_unstable();
        self.parameters.get(&(kind, indices))
    }

    pub fn evaluate_strict(
        &self,
        molalities: &BTreeMap<String, f64>,
        temperature: Temperature,
    ) -> Result<PitzerResult, PitzerError> {
        let result = self.evaluate(molalities, temperature)?;
        if !result.missing_interactions.is_empty() {
            return Err(PitzerError::MissingInteractions(
                result.missing_interactions,
            ));
        }
        Ok(result)
    }

    /// Inputs are mol/kg **solvent water**, with no implicit speciation or
    /// electroneutrality adjustment. Non-neutral trial states are permitted for
    /// numerical solvers; the caller owns their physical validation.
    pub fn evaluate(
        &self,
        molalities: &BTreeMap<String, f64>,
        temperature: Temperature,
    ) -> Result<PitzerResult, PitzerError> {
        self.evaluate_inner(molalities, temperature, true)
    }

    pub(crate) fn evaluate_without_missing(
        &self,
        molalities: &BTreeMap<String, f64>,
        temperature: Temperature,
    ) -> Result<PitzerResult, PitzerError> {
        self.evaluate_inner(molalities, temperature, false)
    }

    pub(crate) fn missing_interactions_for(
        &self,
        molalities: &BTreeMap<String, f64>,
    ) -> Result<Vec<String>, PitzerError> {
        let mut m = [0.0; N];
        let mut requested = [false; N];
        for (name, &value) in molalities {
            let i =
                species_index(name).ok_or_else(|| PitzerError::UnsupportedSpecies(name.clone()))?;
            m[i] = value;
            requested[i] = true;
        }
        Ok(self.missing_interactions(&m, &requested))
    }

    fn evaluate_inner(
        &self,
        molalities: &BTreeMap<String, f64>,
        temperature: Temperature,
        compute_missing: bool,
    ) -> Result<PitzerResult, PitzerError> {
        check_temperature(temperature)?;
        let mut m = [0.0; N];
        let mut requested = [false; N];
        for (name, &value) in molalities {
            let i =
                species_index(name).ok_or_else(|| PitzerError::UnsupportedSpecies(name.clone()))?;
            if !value.is_finite() || value < 0.0 {
                return Err(PitzerError::InvalidMolality {
                    species: name.clone(),
                    value,
                });
            }
            m[i] = value;
            requested[i] = true;
        }
        let mut ionic_strength = 0.0;
        let mut total = 0.0;
        let mut z_sum = 0.0;
        for (i, &(_, charge)) in SPECIES.iter().enumerate() {
            let z = f64::from(charge);
            ionic_strength += 0.5 * m[i] * z * z;
            total += m[i];
            z_sum += m[i] * z.abs();
        }
        if !ionic_strength.is_finite()
            || ionic_strength > MAX_IONIC_STRENGTH_MOL_KG
            || (ionic_strength > 0.0 && ionic_strength < MIN_NONZERO_IONIC_STRENGTH_MOL_KG)
        {
            return Err(PitzerError::IonicStrengthOutOfRange(ionic_strength));
        }
        if !total.is_finite() || total > MAX_TOTAL_MOLALITY {
            return Err(PitzerError::TotalMolalityOutOfRange(total));
        }
        let sqrt_i = ionic_strength.sqrt();
        let aphi = aphi(temperature)?;
        let mut f = -aphi * (sqrt_i / (1.0 + 1.2 * sqrt_i) + 2.0 / 1.2 * (1.2 * sqrt_i).ln_1p());
        let mut osmotic_sum = -aphi * ionic_strength * sqrt_i / (1.0 + 1.2 * sqrt_i);
        let mut c_sum = 0.0;
        let mut ln_gamma = [0.0; N];

        for row in self.parameters.values() {
            let [i, j, k] = row.species;
            match row.kind {
                InteractionKind::Psi | InteractionKind::Zeta => {
                    if (m[i] == 0.0 && m[j] == 0.0)
                        || (m[i] == 0.0 && m[k] == 0.0)
                        || (m[j] == 0.0 && m[k] == 0.0)
                    {
                        continue;
                    }
                }
                _ => {
                    if (m[i] == 0.0 && !requested[j]) || (m[j] == 0.0 && !requested[i]) {
                        continue;
                    }
                }
            }
            let p = row.coefficients.evaluate(temperature)?;
            match row.kind {
                InteractionKind::Beta0 => {
                    ln_gamma[i] += 2.0 * m[j] * p;
                    ln_gamma[j] += 2.0 * m[i] * p;
                    osmotic_sum += m[i] * m[j] * p;
                }
                InteractionKind::Beta1 | InteractionKind::Beta2 => {
                    let default_alpha = if row.kind == InteractionKind::Beta2 {
                        12.0
                    } else if SPECIES[i].1.abs() == 2 && SPECIES[j].1.abs() == 2 {
                        1.4
                    } else {
                        2.0
                    };
                    let slot = usize::from(row.kind == InteractionKind::Beta2);
                    let alpha = self.alphas.get(&[i, j]).map_or(default_alpha, |a| a[slot]);
                    let x = alpha * sqrt_i;
                    let (g, gp) = g_functions(x);
                    ln_gamma[i] += 2.0 * m[j] * p * g;
                    ln_gamma[j] += 2.0 * m[i] * p * g;
                    if ionic_strength > 0.0 {
                        f += m[i] * m[j] * p * gp / ionic_strength;
                    }
                    osmotic_sum += m[i] * m[j] * p * (-x).exp();
                }
                InteractionKind::Cphi => {
                    let c = p / (2.0 * f64::from((SPECIES[i].1 * SPECIES[j].1).abs()).sqrt());
                    c_sum += m[i] * m[j] * c;
                    ln_gamma[i] += m[j] * z_sum * c;
                    ln_gamma[j] += m[i] * z_sum * c;
                    osmotic_sum += m[i] * m[j] * z_sum * c;
                }
                InteractionKind::Theta => {
                    ln_gamma[i] += 2.0 * m[j] * p;
                    ln_gamma[j] += 2.0 * m[i] * p;
                    osmotic_sum += m[i] * m[j] * p;
                }
                InteractionKind::Lambda => {
                    // PHREEQC's identical-neutral lambda has half the osmotic
                    // factor of a dissimilar pair, but the same final 2*m*l gamma.
                    let factor = if i == j { 1.0 } else { 2.0 };
                    ln_gamma[i] += factor * m[j] * p;
                    ln_gamma[j] += factor * m[i] * p;
                    osmotic_sum += if i == j { 0.5 } else { 1.0 } * m[i] * m[j] * p;
                }
                InteractionKind::Psi | InteractionKind::Zeta => {
                    ln_gamma[i] += m[j] * m[k] * p;
                    ln_gamma[j] += m[i] * m[k] * p;
                    ln_gamma[k] += m[i] * m[j] * p;
                    osmotic_sum += m[i] * m[j] * m[k] * p;
                }
            }
        }
        // Electrostatic unsymmetrical mixing exists even without a theta row.
        if ionic_strength > 0.0 {
            for i in 0..N {
                if !requested[i] {
                    continue;
                }
                for j in (i + 1)..N {
                    if !requested[j] || SPECIES[i].1 * SPECIES[j].1 <= 0 {
                        continue;
                    }
                    let (etheta, etheta_prime) = electrostatic_theta(
                        f64::from(SPECIES[i].1),
                        f64::from(SPECIES[j].1),
                        ionic_strength,
                        aphi,
                    );
                    f += m[i] * m[j] * etheta_prime;
                    ln_gamma[i] += 2.0 * m[j] * etheta;
                    ln_gamma[j] += 2.0 * m[i] * etheta;
                    osmotic_sum += m[i] * m[j] * (etheta + ionic_strength * etheta_prime);
                }
            }
        }
        for (i, &(_, charge)) in SPECIES.iter().enumerate() {
            let z = f64::from(charge).abs();
            ln_gamma[i] += z * z * f + z * c_sum;
        }
        let osmotic_coefficient = if total == 0.0 {
            1.0
        } else {
            1.0 + 2.0 * osmotic_sum / total
        };
        let water_activity = (-total * osmotic_coefficient / WATER_MOLES_PER_KG).exp();
        if !osmotic_coefficient.is_finite()
            || !water_activity.is_finite()
            || ln_gamma.iter().any(|v| !v.is_finite())
        {
            return Err(PitzerError::NonfiniteResult);
        }
        if osmotic_coefficient <= 0.0 || water_activity <= 0.0 || water_activity > 1.0 {
            return Err(PitzerError::NonphysicalWaterActivity(osmotic_coefficient));
        }
        let log10_gammas = SPECIES
            .iter()
            .enumerate()
            .filter(|(i, _)| requested[*i])
            .map(|(i, &(name, _))| (name.to_owned(), ln_gamma[i] / std::f64::consts::LN_10))
            .collect();
        let missing_interactions = if compute_missing {
            self.missing_interactions(&m, &requested)
        } else {
            Vec::new()
        };
        Ok(PitzerResult {
            log10_gammas,
            water_activity,
            ionic_strength,
            osmotic_coefficient,
            missing_interactions,
        })
    }

    fn missing_interactions(&self, m: &[f64; N], requested: &[bool; N]) -> Vec<String> {
        let mut missing = BTreeSet::new();
        let has = |kind, indices: &[usize]| {
            let mut key = indices.to_vec();
            key.sort_unstable();
            self.parameters.contains_key(&(kind, key))
        };
        for i in 0..N {
            if !requested[i] {
                continue;
            }
            for j in i..N {
                if !requested[j] || m[i] + m[j] == 0.0 {
                    continue;
                }
                let zi = SPECIES[i].1;
                let zj = SPECIES[j].1;
                let family = if zi * zj < 0 {
                    if has(InteractionKind::Beta0, &[i, j])
                        || has(InteractionKind::Beta1, &[i, j])
                        || has(InteractionKind::Beta2, &[i, j])
                    {
                        continue;
                    }
                    "binary beta/Cphi"
                } else if zi * zj > 0 && i != j {
                    if has(InteractionKind::Theta, &[i, j]) {
                        continue;
                    }
                    "theta (empirical part)"
                } else if zi == 0 || zj == 0 {
                    if has(InteractionKind::Lambda, &[i, j]) {
                        continue;
                    }
                    "lambda"
                } else {
                    continue;
                };
                missing.insert(format!("{family}: {} / {}", SPECIES[i].0, SPECIES[j].0));
            }
            for j in (i + 1)..N {
                if !requested[j] {
                    continue;
                }
                for k in (j + 1)..N {
                    if !requested[k] || m[i] * m[j] + m[i] * m[k] + m[j] * m[k] == 0.0 {
                        continue;
                    }
                    let charges = [SPECIES[i].1, SPECIES[j].1, SPECIES[k].1];
                    let positives = charges.iter().filter(|&&z| z > 0).count();
                    let negatives = charges.iter().filter(|&&z| z < 0).count();
                    let kind = if positives + negatives == 3 && positives > 0 && negatives > 0 {
                        InteractionKind::Psi
                    } else if positives == 1 && negatives == 1 {
                        InteractionKind::Zeta
                    } else {
                        continue;
                    };
                    if !has(kind, &[i, j, k]) {
                        missing.insert(format!(
                            "{kind:?}: {} / {} / {}",
                            SPECIES[i].0, SPECIES[j].0, SPECIES[k].0
                        ));
                    }
                }
            }
        }
        missing.into_iter().collect()
    }
}

fn invalid(line: usize, reason: &str) -> PitzerError {
    PitzerError::InvalidDatabase {
        line,
        reason: reason.to_owned(),
    }
}

fn species_index(name: &str) -> Option<usize> {
    SPECIES.iter().position(|&(s, _)| s == name)
}

fn source_species_index(name: &str) -> Option<usize> {
    species_index(match name {
        "Mg+2" => "Mg^2+",
        "Ca+2" => "Ca^2+",
        "SO4-2" => "SO4^2-",
        "CO3-2" => "CO3^2-",
        _ => name,
    })
}

fn validate_interaction(
    kind: InteractionKind,
    ids: &[usize],
    line: usize,
) -> Result<(), PitzerError> {
    let charges: Vec<_> = ids.iter().map(|&i| SPECIES[i].1).collect();
    let valid = match kind {
        InteractionKind::Beta0
        | InteractionKind::Beta1
        | InteractionKind::Beta2
        | InteractionKind::Cphi => charges[0] * charges[1] < 0,
        InteractionKind::Theta => charges[0] * charges[1] > 0 && ids[0] != ids[1],
        InteractionKind::Lambda => charges.contains(&0),
        InteractionKind::Psi => {
            !charges.contains(&0)
                && ids[0] != ids[1]
                && ids[1] != ids[2]
                && charges.iter().any(|&z| z > 0)
                && charges.iter().any(|&z| z < 0)
        }
        InteractionKind::Zeta => {
            charges.contains(&0) && charges.iter().any(|&z| z > 0) && charges.iter().any(|&z| z < 0)
        }
    };
    if !valid {
        return Err(invalid(
            line,
            "species charges do not match interaction type",
        ));
    }
    Ok(())
}

fn check_temperature(temperature: Temperature) -> Result<(), PitzerError> {
    if !temperature.0.is_finite()
        || !(MIN_TEMPERATURE_K..=MAX_TEMPERATURE_K).contains(&temperature.0)
    {
        return Err(PitzerError::TemperatureOutOfRange(temperature.0));
    }
    Ok(())
}

/// Stable g(x) and I * dg/dI; Taylor series avoids cancellation near dilution.
fn g_functions(x: f64) -> (f64, f64) {
    if x < 0.01 {
        let g = 1.0
            + x * (-2.0 / 3.0
                + x * (1.0 / 4.0
                    + x * (-1.0 / 15.0 + x * (1.0 / 72.0 + x * (-1.0 / 420.0 + x / 2880.0)))));
        let gp = x
            * (-1.0 / 3.0
                + x * (1.0 / 4.0
                    + x * (-1.0 / 10.0 + x * (1.0 / 36.0 + x * (-1.0 / 168.0 + x / 960.0)))));
        (g, gp)
    } else {
        let e = (-x).exp();
        (
            2.0 * (1.0 - (1.0 + x) * e) / (x * x),
            -2.0 * (1.0 - (1.0 + x + 0.5 * x * x) * e) / (x * x),
        )
    }
}

fn electrostatic_theta(zi: f64, zj: f64, i: f64, aphi: f64) -> (f64, f64) {
    if zi == zj {
        return (0.0, 0.0);
    }
    let scale = 6.0 * aphi * i.sqrt();
    let (jij, dij) = j_function(scale * zi * zj);
    let (jii, dii) = j_function(scale * zi * zi);
    let (jjj, djj) = j_function(scale * zj * zj);
    let etheta = zi * zj * (jij - 0.5 * jii - 0.5 * jjj) / (4.0 * i);
    let derivative = zi * zj * (dij - 0.5 * dii - 0.5 * djj) / (8.0 * i * i) - etheta / i;
    (etheta, derivative)
}

/// USGS PHREEQC Harvie Chebyshev approximation; second output is x*J'(x).
/// Adapted by CHEMIFACTA (2026-10-27), local state, fixed evaluation order.
fn j_function(x: f64) -> (f64, f64) {
    const LOW: [f64; 21] = [
        1.925154014814667,
        -0.060076477753119,
        -0.029779077456514,
        -0.007299499690937,
        0.000388260636404,
        0.000636874599598,
        0.000036583601823,
        -0.000045036975204,
        -0.000004537895710,
        0.000002937706971,
        0.000000396566462,
        -0.000000202099617,
        -0.000000025267769,
        0.000000013522610,
        0.000000001229405,
        -0.000000000821969,
        -0.000000000050847,
        0.000000000046333,
        0.000000000001943,
        -0.000000000002563,
        -0.000000000010991,
    ];
    const HIGH: [f64; 21] = [
        0.628023320520852,
        0.462762985338493,
        0.150044637187895,
        -0.028796057604906,
        -0.036552745910311,
        -0.001668087945272,
        0.006519840398744,
        0.001130378079086,
        -0.000887171310131,
        -0.000242107641309,
        0.000087294451594,
        0.000034682122751,
        -0.000004583768938,
        -0.000003548684306,
        -0.000000250453880,
        0.000000216991779,
        0.000000080779570,
        0.000000004558555,
        -0.000000006944757,
        -0.000000002849257,
        0.000000000237816,
    ];
    let (a, z, dz) = if x <= 1.0 {
        let p = x.powf(0.2);
        (&LOW, 4.0 * p - 2.0, 0.4 * p)
    } else {
        let p = x.powf(-0.1);
        (&HIGH, (40.0 * p - 22.0) / 9.0, -4.0 * p / 18.0)
    };
    let mut b = [0.0; 23];
    let mut d = [0.0; 23];
    for k in (0..=20).rev() {
        b[k] = z * b[k + 1] - b[k + 2] + a[k];
        d[k] = b[k + 1] + z * d[k + 1] - d[k + 2];
    }
    (
        0.25 * x - 1.0 + 0.5 * (b[0] - b[2]),
        0.25 * x + dz * (d[0] - d[2]),
    )
}

/// Osmotic Debye-Huckel slope at 1 atm. Bradley-Pitzer dielectric correlation,
/// Wagner-Pruss density with PHREEQC's small pressure interpolation.
/// Adapted from pinned USGS utilities.cpp, not fitted to NaCl benchmarks.
pub fn aphi(temperature: Temperature) -> Result<f64, PitzerError> {
    check_temperature(temperature)?;
    let t = temperature.0;
    let tc = t - 273.15;
    let dielectric = 342.79 * (t * (-5.0866e-3 + t * 9.469e-7)).exp()
        + (-2.0525 + 3115.9 / (t - 182.89))
            * ((-8032.5 + 4.2142e6 / t + 2.1417 * t + 1.01325)
                / (-8032.5 + 4.2142e6 / t + 2.1417 * t + 1000.0))
                .ln();
    let th = 1.0 - t / 647.096;
    let rho_sat = 322.0
        * (1.0 + 1.99274064 * th.powf(1.0 / 3.0) + 1.09965342 * th.powf(2.0 / 3.0)
            - 0.510839303 * th.powf(5.0 / 3.0)
            - 1.75493479 * th.powf(16.0 / 3.0)
            - 45.5170352 * th.powf(43.0 / 3.0)
            - 6.7469445e5 * th.powf(110.0 / 3.0));
    let p0 = 5.188e-2
        + tc * (-4.1885519e-4 + tc * (6.6780748e-6 + tc * (-3.6648699e-8 + tc * 8.3501912e-11)));
    let p1 = -6.0251348e-6
        + tc * (3.6696407e-7 + tc * (-9.2056269e-9 + tc * (6.7024182e-11 - tc * 1.5947241e-13)));
    let p2 = -2.2983596e-9
        + tc * (-4.0133819e-10 + tc * (1.2619821e-11 + tc * (-9.8952363e-14 + tc * 2.3363281e-16)));
    let p3 = 7.0517647e-11
        + tc * (6.8566831e-12 + tc * (-2.282975e-13 + tc * (1.8113313e-15 - tc * 4.2475324e-18)));
    let psat = (11.6702 - 3816.44 / (t - 46.13)).exp();
    let p = 1.0_f64.max(psat) - psat + 1e-6;
    let density = rho_sat + p * (p0 + p * (p1 + p * (p2 + p.sqrt() * p3)));
    let electrostatic = 1.671008e-3 / (dielectric * t);
    // density is kg/m³; convert to g/cm³ and apply PHREEQC's further /1000.
    let value = (8.0 * std::f64::consts::PI * 6.02214076e23 * electrostatic * density / 1e6).sqrt()
        * electrostatic
        / 6.0;
    if !value.is_finite() || value <= 0.0 {
        return Err(PitzerError::NonfiniteResult);
    }
    Ok(value)
}
