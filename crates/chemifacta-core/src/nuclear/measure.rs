//! NUC1b: radiation measurement. Gold-leaf electroscope, ionisation chamber
//! with electrometer, Geiger counter; Poisson counting with a seeded
//! generator; background, efficiency and dead time; half-life fits.
//!
//! **What the detectors can see.** Only alpha particles. The table holds no
//! beta or gamma energies or intensities (ENSDF is not acquired, NUC1.md), so
//! beta and gamma emitters read as background and are reported as
//! `unmodelled_bq`. An alpha line's energy is `Q·(A−4)/A` of the main branch
//! [estimate from the mass tables; one line per nuclide, fine structure
//! ignored]. Range in air is Geiger's rule `R = 0.318·E^1.5` cm [historical
//! rule, 4–7 MeV; used 3.0–9.5 MeV with extrapolation marked provisional];
//! other materials by the Bragg–Kleeman rule `R_mat = 0.56·A^(1/3)·R_air`
//! (mg/cm²) [approximation]. Energy per ion pair in air 35 eV [ICRU value from
//! memory, not re-checked: provisional]. Samples are thin 2π sources unless a
//! `source_fraction` (self-absorption of a thick layer, the player's or the
//! scenario's setting) is given [simplification].
//!
//! Instrument constants (capacitance, window, dead time, background rates,
//! noise) are scenario settings [provisional], not data of a real instrument.
//! The crate holds no display text: errors return keys.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{AVOGADRO, NuclearError, NuclideInventory, NuclideTable};

/// Elementary charge, C (exact, SI 2019).
pub const ELEMENTARY_CHARGE_C: f64 = 1.602_176_634e-19;
/// Mean energy per ion pair of alpha particles in air, eV [provisional].
pub const W_AIR_EV: f64 = 35.0;
/// Geiger's rule: range in air (15 °C, 101.3 kPa) = 0.318·E^1.5, cm, E in MeV.
#[allow(clippy::approx_constant)] // 0.318 is Geiger's coefficient, not 1/π
pub const GEIGER_RULE_CM: f64 = 0.318;
/// Alpha energies the range rule is used for, MeV.
pub const ALPHA_ENERGY_RANGE_MEV: (f64, f64) = (3.0, 9.5);
/// Fraction of the emission going toward a plane detector (2π source).
pub const GEOMETRY_2PI: f64 = 0.5;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MeasureError {
    #[error(transparent)]
    Nuclear(#[from] NuclearError),
    #[error("detector {0:?} is not installed")]
    NotEquipped(DetectorKind),
    #[error("{0} is outside the range of the model")]
    OutOfRange(&'static str),
    #[error("invalid setting: {0}")]
    InvalidParameter(&'static str),
    #[error("the counter is saturated: dead time swallows more than half the time")]
    DeadTimeSaturated,
    #[error("the counting window is too long for the sample's decay")]
    CountWindowTooLong,
    #[error("not enough usable points for a fit")]
    InsufficientData,
    #[error("no sample named {0:?}")]
    UnknownSample(String),
    #[error("a sample named {0:?} already exists")]
    SampleExists(String),
    #[error("the exposure record is invalid: {0}")]
    InvalidExposure(&'static str),
}

impl MeasureError {
    /// Stable key for the UI text layer.
    pub fn key(&self) -> &'static str {
        match self {
            MeasureError::Nuclear(e) => e.key(),
            MeasureError::NotEquipped(_) => "measure.not_equipped",
            MeasureError::OutOfRange(_) => "measure.out_of_range",
            MeasureError::InvalidParameter(_) => "measure.invalid_parameter",
            MeasureError::DeadTimeSaturated => "measure.dead_time_saturated",
            MeasureError::CountWindowTooLong => "measure.count_window_too_long",
            MeasureError::InsufficientData => "measure.insufficient_data",
            MeasureError::UnknownSample(_) => "measure.unknown_sample",
            MeasureError::SampleExists(_) => "measure.sample_exists",
            MeasureError::InvalidExposure(_) => "measure.invalid_exposure",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectorKind {
    Electroscope,
    IonizationChamber,
    GeigerCounter,
}

/// Unit of a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingUnit {
    /// Counts per second.
    PerSecond,
    /// Leaf voltage drop, V/s.
    VoltPerSecond,
    /// Electrometer current, A.
    Ampere,
}

/// Instrument constants [provisional scenario settings].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectorSpecs {
    /// Natural ionisation of air in a closed vessel, ion pairs per cm³ per s
    /// [order of magnitude from Wilson's measurements as quoted by
    /// Rutherford 1904 §56; not re-checked].
    pub natural_ionization_per_cm3_s: f64,
    pub electroscope_volume_cm3: f64,
    pub electroscope_depth_cm: f64,
    pub electroscope_capacitance_f: f64,
    /// Standard deviation of one voltage reading, V.
    pub electroscope_read_sigma_v: f64,
    /// Voltage the leaf is charged to, V.
    pub electroscope_charge_v: f64,
    pub chamber_volume_cm3: f64,
    pub chamber_depth_cm: f64,
    /// Voltage at which recombination loses 1 % of the current, V.
    pub chamber_saturation_v: f64,
    pub chamber_max_v: f64,
    /// Standard deviation of one electrometer reading, A.
    pub electrometer_sigma_a: f64,
    pub geiger_depth_cm: f64,
    /// Window thickness, mg/cm², and its effective mass number.
    pub geiger_window_mg_cm2: f64,
    pub geiger_window_a_eff: f64,
    /// Dead time (non-paralysable), s.
    pub geiger_dead_time_s: f64,
    /// Background count rate, 1/s.
    pub geiger_background_cps: f64,
    /// Fraction of alpha particles that reach the gas and are counted.
    pub geiger_intrinsic_efficiency: f64,
}

impl Default for DetectorSpecs {
    fn default() -> Self {
        Self {
            natural_ionization_per_cm3_s: 10.0,
            electroscope_volume_cm3: 1000.0,
            electroscope_depth_cm: 6.0,
            electroscope_capacitance_f: 1.5e-12,
            electroscope_read_sigma_v: 0.2,
            electroscope_charge_v: 300.0,
            chamber_volume_cm3: 300.0,
            chamber_depth_cm: 2.0,
            chamber_saturation_v: 300.0,
            chamber_max_v: 3000.0,
            electrometer_sigma_a: 2e-15,
            geiger_depth_cm: 3.0,
            geiger_window_mg_cm2: 2.0,
            geiger_window_a_eff: 20.0,
            geiger_dead_time_s: 150e-6,
            geiger_background_cps: 0.5,
            geiger_intrinsic_efficiency: 1.0,
        }
    }
}

impl DetectorSpecs {
    pub fn validate(&self) -> Result<(), MeasureError> {
        let pos = [
            self.electroscope_volume_cm3,
            self.electroscope_depth_cm,
            self.electroscope_capacitance_f,
            self.electroscope_charge_v,
            self.chamber_volume_cm3,
            self.chamber_depth_cm,
            self.chamber_saturation_v,
            self.chamber_max_v,
            self.geiger_depth_cm,
            self.geiger_window_a_eff,
            self.geiger_dead_time_s,
            self.geiger_intrinsic_efficiency,
        ];
        let nonneg = [
            self.natural_ionization_per_cm3_s,
            self.electroscope_read_sigma_v,
            self.electrometer_sigma_a,
            self.geiger_window_mg_cm2,
            self.geiger_background_cps,
        ];
        if pos.iter().any(|v| !(v.is_finite() && *v > 0.0))
            || nonneg.iter().any(|v| !(v.is_finite() && *v >= 0.0))
            || self.geiger_intrinsic_efficiency > 1.0
        {
            return Err(MeasureError::InvalidParameter("detector specs"));
        }
        Ok(())
    }
}

/// A flat absorber between sample and detector.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Absorber {
    /// Areal density, mg/cm².
    pub areal_mg_cm2: f64,
    /// Effective mass number of the material.
    pub a_eff: f64,
}

impl Absorber {
    /// Air-equivalent thickness for alpha particles, cm (Bragg–Kleeman).
    pub fn air_equivalent_cm(&self) -> f64 {
        air_equivalent_cm(self.areal_mg_cm2, self.a_eff)
    }
}

/// Bragg–Kleeman: `R_mat[mg/cm²] = 0.56·A^(1/3)·R_air[cm]`.
pub fn air_equivalent_cm(areal_mg_cm2: f64, a_eff: f64) -> f64 {
    areal_mg_cm2 / (0.56 * a_eff.cbrt())
}

/// How a sample sits in front of a detector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// Air gap between the sample and the sensitive gas, cm.
    pub gap_cm: f64,
    pub absorbers: Vec<Absorber>,
    /// Fraction of the alpha emission that leaves the sample surface
    /// (1 for a thin source; a thick layer loses most) [setting].
    pub source_fraction: f64,
    /// Chamber voltage, V (ionisation chamber only).
    pub voltage_v: f64,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            gap_cm: 0.5,
            absorbers: Vec::new(),
            source_fraction: 1.0,
            voltage_v: 300.0,
        }
    }
}

impl Setup {
    pub fn validate(&self) -> Result<(), MeasureError> {
        if !(self.gap_cm.is_finite() && (0.0..=50.0).contains(&self.gap_cm)) {
            return Err(MeasureError::OutOfRange("gap"));
        }
        if self.absorbers.len() > 8 {
            return Err(MeasureError::OutOfRange("absorbers"));
        }
        for a in &self.absorbers {
            if !(a.areal_mg_cm2.is_finite() && (0.0..=1000.0).contains(&a.areal_mg_cm2))
                || !(a.a_eff.is_finite() && (1.0..=210.0).contains(&a.a_eff))
            {
                return Err(MeasureError::OutOfRange("absorber"));
            }
        }
        if !(self.source_fraction.is_finite()
            && self.source_fraction > 0.0
            && self.source_fraction <= 1.0)
        {
            return Err(MeasureError::OutOfRange("source_fraction"));
        }
        if !self.voltage_v.is_finite() {
            return Err(MeasureError::OutOfRange("voltage"));
        }
        Ok(())
    }

    /// Air-equivalent path from the sample to the sensitive gas, cm.
    pub fn path_air_cm(&self) -> f64 {
        self.gap_cm
            + self
                .absorbers
                .iter()
                .map(Absorber::air_equivalent_cm)
                .sum::<f64>()
    }
}

/// Range of an alpha particle of `e_mev` in air, cm.
pub fn alpha_range_air_cm(e_mev: f64) -> f64 {
    GEIGER_RULE_CM * e_mev.powf(1.5)
}

/// Energy of an alpha particle with residual range `r_cm` in air, MeV.
pub fn alpha_energy_for_range_mev(r_cm: f64) -> f64 {
    if r_cm <= 0.0 {
        0.0
    } else {
        (r_cm / GEIGER_RULE_CM).powf(2.0 / 3.0)
    }
}

/// One alpha line of the table: nuclide index, energy (MeV), branch fraction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlphaLine {
    pub nuclide: usize,
    pub energy_mev: f64,
    pub fraction: f64,
    pub decay_constant: f64,
}

pub fn alpha_lines(table: &NuclideTable) -> Vec<AlphaLine> {
    let mut v = Vec::new();
    for (i, n) in table.nuclides().iter().enumerate() {
        let Some(l) = n.decay_constant() else {
            continue;
        };
        for m in &n.modes {
            if m.kind == super::DecayKind::Alpha {
                v.push(AlphaLine {
                    nuclide: i,
                    energy_mev: m.q_kev * f64::from(n.a - 4) / f64::from(n.a) / 1000.0,
                    fraction: m.fraction,
                    decay_constant: l,
                });
            }
        }
    }
    v
}

/// What a detector sees of a sample (noise-free, expected values).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Response {
    /// Alpha particles per second that reach the sensitive gas.
    pub reach_per_s: f64,
    /// Alpha energy deposited in the sensitive gas, MeV/s.
    pub deposit_mev_per_s: f64,
    /// Activity of the sample in modes the model cannot see (everything but
    /// alpha decay), Bq: beta, gamma and capture data are not acquired.
    pub unmodelled_bq: f64,
}

/// Expected response of a detector with sensitive depth `depth_cm` to a sample.
pub fn expected_response(
    table: &NuclideTable,
    sample: &NuclideInventory,
    setup: &Setup,
    depth_cm: f64,
) -> Result<Response, MeasureError> {
    setup.validate()?;
    let x = setup.path_air_cm();
    let lines = alpha_lines(table);
    let mut out = Response::default();
    let mut alpha_bq = 0.0;
    for line in &lines {
        let id = &table.nuclides()[line.nuclide].id;
        let n = sample.amount(id);
        if n == 0.0 {
            continue;
        }
        let (lo, hi) = ALPHA_ENERGY_RANGE_MEV;
        if !(lo..=hi).contains(&line.energy_mev) {
            return Err(MeasureError::OutOfRange("alpha_energy"));
        }
        let rate = n * AVOGADRO * line.decay_constant * line.fraction;
        alpha_bq += rate;
        let r = alpha_range_air_cm(line.energy_mev) - x;
        if r <= 0.0 {
            continue;
        }
        let e_res = alpha_energy_for_range_mev(r);
        let e_dep = if r <= depth_cm {
            e_res
        } else {
            e_res - alpha_energy_for_range_mev(r - depth_cm)
        };
        let emitted = rate * GEOMETRY_2PI * setup.source_fraction;
        out.reach_per_s += emitted;
        out.deposit_mev_per_s += emitted * e_dep;
    }
    out.unmodelled_bq = (sample.total_activity_bq(table) - alpha_bq).max(0.0);
    Ok(out)
}

/// Ion pairs per second made by an energy deposit rate, MeV/s.
pub fn ion_pairs_per_s(deposit_mev_per_s: f64) -> f64 {
    deposit_mev_per_s * 1e6 / W_AIR_EV
}

/// Recombination: fraction of the saturation current collected at `v`
/// [simplification: `1/(1+(V_h/V)²)` with V_h = V_sat/10, after Mie's
/// volume-recombination form `1/I = 1/I_sat + c/V²`].
pub fn collection_fraction(v: f64, saturation_v: f64) -> f64 {
    let vh = 0.1 * saturation_v;
    1.0 / (1.0 + (vh / v).powi(2))
}

/// Observed rate of a non-paralysable counter for a true rate `n`.
pub fn observed_rate(true_rate: f64, dead_time_s: f64) -> f64 {
    true_rate / (1.0 + true_rate * dead_time_s)
}

/// True rate from an observed rate `m`; refuses when the dead-time loss is
/// more than half (`m·τ ≥ 0.5`).
pub fn true_rate(observed: f64, dead_time_s: f64) -> Result<f64, MeasureError> {
    if observed * dead_time_s >= 0.5 {
        return Err(MeasureError::DeadTimeSaturated);
    }
    Ok(observed / (1.0 - observed * dead_time_s))
}

/// Net rate and its standard deviation from a gross and a background
/// measurement (independent: variances add).
pub fn net_rate(gross: f64, gross_sigma: f64, bg: f64, bg_sigma: f64) -> (f64, f64) {
    (gross - bg, gross_sigma.hypot(bg_sigma))
}

/// Whether a net signal stands out of the noise (> `k` σ).
pub fn significant(net: f64, sigma: f64, k: f64) -> bool {
    net > k * sigma
}

/// SplitMix64: a small seeded generator (identical on every platform).
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// An independent stream for the `index`-th measurement of a bench.
    pub fn for_measurement(seed: u64, index: u64) -> Self {
        let mut r = Self(seed ^ index.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        r.next_u64();
        r
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in (0, 1).
    pub fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    /// Standard normal (Box–Muller).
    pub fn normal(&mut self) -> f64 {
        let (u1, u2) = (self.uniform(), self.uniform());
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }

    /// Poisson-distributed count with mean `lambda`. Exact (inversion) in
    /// chunks of mean ≤ 30 up to 2×10⁵; above that a rounded normal
    /// [simplification].
    pub fn poisson(&mut self, lambda: f64) -> Result<f64, MeasureError> {
        if !lambda.is_finite() || lambda < 0.0 {
            return Err(MeasureError::InvalidParameter("mean count"));
        }
        if lambda > 1e12 {
            return Err(MeasureError::OutOfRange("count"));
        }
        if lambda > 2e5 {
            return Ok((lambda + lambda.sqrt() * self.normal()).round().max(0.0));
        }
        let chunks = (lambda / 30.0).ceil().max(1.0);
        let mu = lambda / chunks;
        let mut total = 0.0;
        for _ in 0..chunks as u64 {
            let l = (-mu).exp();
            let (mut k, mut p) = (0.0, 1.0);
            loop {
                p *= self.uniform();
                if p <= l {
                    break;
                }
                k += 1.0;
            }
            total += k;
        }
        Ok(total)
    }
}

/// Result of a weighted exponential fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HalfLifeFit {
    pub half_life_s: f64,
    pub sigma_s: f64,
    pub lambda_per_s: f64,
    pub chi2_per_dof: f64,
    pub used: usize,
}

/// Fits `v(t) = v0·exp(−λt)` to points `(t, v, σ)` by weighted least squares
/// on `ln v` (weights from σ/v). Points with `v ≤ 0` or `σ/v ≥ 0.5` are
/// dropped. Needs ≥ 3 usable points and a decreasing trend.
pub fn fit_half_life(points: &[(f64, f64, f64)]) -> Result<HalfLifeFit, MeasureError> {
    let pts: Vec<(f64, f64, f64)> = points
        .iter()
        .filter(|(t, v, s)| t.is_finite() && v.is_finite() && s.is_finite() && *v > 0.0 && *s > 0.0)
        .filter(|(_, v, s)| s / v < 0.5)
        .map(|(t, v, s)| (*t, v.ln(), (s / v).powi(2)))
        .collect();
    if pts.len() < 3 {
        return Err(MeasureError::InsufficientData);
    }
    let (mut sw, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (t, y, var) in &pts {
        let w = 1.0 / var;
        sw += w;
        sx += w * t;
        sy += w * y;
        sxx += w * t * t;
        sxy += w * t * y;
    }
    let d = sw * sxx - sx * sx;
    if d <= 0.0 {
        return Err(MeasureError::InsufficientData);
    }
    let b = (sw * sxy - sx * sy) / d;
    let a = (sy - b * sx) / sw;
    let sigma_b = (sw / d).sqrt();
    let lambda = -b;
    if lambda <= 0.0 {
        return Err(MeasureError::InsufficientData);
    }
    let chi2: f64 = pts
        .iter()
        .map(|(t, y, var)| (y - a - b * t).powi(2) / var)
        .sum();
    let half = std::f64::consts::LN_2 / lambda;
    Ok(HalfLifeFit {
        half_life_s: half,
        sigma_s: half * sigma_b / lambda,
        lambda_per_s: lambda,
        chi2_per_dof: chi2 / (pts.len() - 2) as f64,
        used: pts.len(),
    })
}

/// Everything per-setup that a bench needs from the specs.
pub fn depth_cm(kind: DetectorKind, s: &DetectorSpecs) -> f64 {
    match kind {
        DetectorKind::Electroscope => s.electroscope_depth_cm,
        DetectorKind::IonizationChamber => s.chamber_depth_cm,
        DetectorKind::GeigerCounter => s.geiger_depth_cm,
    }
}

/// Sample-free (background) reading means and the sample's expected extra,
/// per detector, in the detector's own unit. Noise-free.
pub fn expected_reading(
    kind: DetectorKind,
    specs: &DetectorSpecs,
    response: &Response,
    setup: &Setup,
    with_background: bool,
) -> Result<f64, MeasureError> {
    specs.validate()?;
    let ions = ion_pairs_per_s(response.deposit_mev_per_s);
    Ok(match kind {
        DetectorKind::Electroscope => {
            let bg = if with_background {
                specs.natural_ionization_per_cm3_s * specs.electroscope_volume_cm3
            } else {
                0.0
            };
            (ions + bg) * ELEMENTARY_CHARGE_C / specs.electroscope_capacitance_f
        }
        DetectorKind::IonizationChamber => {
            if !(setup.voltage_v > 0.0 && setup.voltage_v <= specs.chamber_max_v) {
                return Err(MeasureError::OutOfRange("voltage"));
            }
            let bg = if with_background {
                specs.natural_ionization_per_cm3_s * specs.chamber_volume_cm3
            } else {
                0.0
            };
            (ions + bg)
                * ELEMENTARY_CHARGE_C
                * collection_fraction(setup.voltage_v, specs.chamber_saturation_v)
        }
        DetectorKind::GeigerCounter => {
            let n = response.reach_per_s * specs.geiger_intrinsic_efficiency
                + if with_background {
                    specs.geiger_background_cps
                } else {
                    0.0
                };
            if n * specs.geiger_dead_time_s > 1.0 {
                return Err(MeasureError::DeadTimeSaturated);
            }
            observed_rate(n, specs.geiger_dead_time_s)
        }
    })
}

/// Geiger window as an absorber (always in front of the gas).
pub(crate) fn geiger_window(specs: &DetectorSpecs) -> Absorber {
    Absorber {
        areal_mg_cm2: specs.geiger_window_mg_cm2,
        a_eff: specs.geiger_window_a_eff,
    }
}

/// Elements named in a map are validated as `Xx` symbols (letters only).
pub(crate) fn check_symbols(m: &BTreeMap<String, f64>) -> Result<(), MeasureError> {
    for k in m.keys() {
        if k.is_empty() || !k.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(MeasureError::InvalidParameter("element symbol"));
        }
    }
    Ok(())
}
