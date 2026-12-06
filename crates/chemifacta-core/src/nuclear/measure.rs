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

use super::radiation::RadiationTable;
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
    /// NUC1d: a lot on the bench could not follow the step.
    #[error("a lot could not follow the step: {0}")]
    Lot(String),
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
            MeasureError::Lot(_) => "measure.lot",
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
#[serde(deny_unknown_fields, default)]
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
    /// Sensitive area facing the source for gamma rays, cm².
    pub geiger_area_cm2: f64,
    /// Fraction of gamma photons crossing the tube that are counted
    /// [provisional, a flat value of the order of 1 %].
    pub geiger_gamma_efficiency: f64,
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
            geiger_area_cm2: 5.0,
            geiger_gamma_efficiency: 0.01,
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
            self.geiger_area_cm2,
            self.geiger_gamma_efficiency,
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
            || self.geiger_gamma_efficiency > 1.0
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
            if !(a.areal_mg_cm2.is_finite() && (0.0..=5000.0).contains(&a.areal_mg_cm2))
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
    /// Counts per second a Geiger counter would register from the sample
    /// (alpha + beta + gamma, efficiencies applied). Meaningful for the
    /// Geiger counter only.
    pub counted_per_s: f64,
    /// Beta particles per second that reach the sensitive gas.
    pub beta_reach_per_s: f64,
    /// Energy deposited in the sensitive gas by alpha, beta and gamma, MeV/s.
    pub deposit_mev_per_s: f64,
    /// Activity of decays the model has no radiation data for (neither alpha
    /// nor an ENSDF beta/gamma entry), Bq.
    pub unmodelled_bq: f64,
}

/// Air density at 20 °C, g/cm³ (used for the stopping of beta particles).
pub const AIR_DENSITY_G_CM3: f64 = 1.2047e-3;
/// Collision stopping power of air for beta particles, MeV cm²/g [rough
/// constant, close to the minimum value; provisional].
pub const BETA_STOPPING_AIR: f64 = 2.0;
/// Empirical beta absorption coefficient μ = 17·E_max^−1.14 cm²/g (E_max in
/// MeV, light absorbers) [remembered from health-physics texts, not
/// re-checked: provisional].
pub fn beta_mass_absorption(emax_mev: f64) -> f64 {
    17.0 * emax_mev.powf(-1.14)
}

/// Katz–Penfold range of a beta of end-point energy `emax_mev` in light
/// materials, mg/cm² [empirical, remembered, provisional].
pub fn beta_range_mg_cm2(emax_mev: f64) -> f64 {
    if emax_mev > 2.5 {
        530.0 * emax_mev - 106.0
    } else {
        412.0 * emax_mev.powf(1.265 - 0.0954 * emax_mev.ln())
    }
}

/// Expected response of a detector to a sample.
pub fn expected_response(
    table: &NuclideTable,
    rad: &RadiationTable,
    sample: &NuclideInventory,
    setup: &Setup,
    kind: DetectorKind,
    specs: &DetectorSpecs,
) -> Result<Response, MeasureError> {
    setup.validate()?;
    let depth = depth_cm(kind, specs);
    let volume = match kind {
        DetectorKind::Electroscope => specs.electroscope_volume_cm3,
        DetectorKind::IonizationChamber => specs.chamber_volume_cm3,
        DetectorKind::GeigerCounter => 0.0,
    };
    let window = if kind == DetectorKind::GeigerCounter {
        Some(geiger_window(specs))
    } else {
        None
    };
    let mut path_air = setup.path_air_cm();
    let mut sheet_mg = setup.absorbers.iter().map(|a| a.areal_mg_cm2).sum::<f64>();
    if let Some(w) = window {
        path_air += w.air_equivalent_cm();
        sheet_mg += w.areal_mg_cm2;
    }
    // Everything a beta crosses: the air gap and the sheets.
    let beta_mg = setup.gap_cm * AIR_DENSITY_G_CM3 * 1000.0 + sheet_mg;
    let lines = alpha_lines(table);
    let mut out = Response::default();
    let (mut alpha_counted, mut beta_counted, mut gamma_counted) = (0.0, 0.0, 0.0);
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
        let r = alpha_range_air_cm(line.energy_mev) - path_air;
        if r <= 0.0 {
            continue;
        }
        let e_res = alpha_energy_for_range_mev(r);
        let e_dep = if r <= depth {
            e_res
        } else {
            e_res - alpha_energy_for_range_mev(r - depth)
        };
        let emitted = rate * GEOMETRY_2PI * setup.source_fraction;
        out.reach_per_s += emitted;
        out.deposit_mev_per_s += emitted * e_dep;
        alpha_counted += emitted;
    }
    // Beta and gamma from the ENSDF data (absolute intensities per decay).
    let d_cm = (setup.gap_cm + depth / 2.0).max(1.0);
    let sphere = 4.0 * std::f64::consts::PI * d_cm * d_cm;
    let high_z = setup.absorbers.iter().any(|a| a.a_eff > 40.0);
    for (i, n) in table.nuclides().iter().enumerate() {
        let amount = sample.amount(&n.id);
        if amount == 0.0 {
            continue;
        }
        let Some(l) = n.decay_constant() else {
            continue;
        };
        let activity = amount * AVOGADRO * l;
        let has_alpha = lines.iter().any(|a| a.nuclide == i);
        let Some(r) = rad.get(&n.id) else {
            if !has_alpha {
                out.unmodelled_bq += activity;
            }
            continue;
        };
        for b in &r.beta {
            let emax = b.endpoint_kev / 1000.0;
            if beta_mg >= beta_range_mg_cm2(emax) {
                continue;
            }
            let t = (-beta_mass_absorption(emax) * beta_mg / 1000.0).exp();
            let reach = activity * b.percent / 100.0 * GEOMETRY_2PI * t;
            out.beta_reach_per_s += reach;
            beta_counted += reach;
            let stop = BETA_STOPPING_AIR * AIR_DENSITY_G_CM3 * depth;
            out.deposit_mev_per_s += reach * (b.mean_kev / 1000.0).min(stop);
        }
        for g in &r.gamma {
            if high_z {
                return Err(MeasureError::OutOfRange("gamma_high_z_absorber"));
            }
            let e = g.energy_kev / 1000.0;
            let (mu, mu_en) = rad
                .air_coefficients(e.max(0.01))
                .map_err(|_| MeasureError::OutOfRange("gamma_energy"))?;
            let rate = activity * g.percent / 100.0;
            let atten = (-mu * sheet_mg / 1000.0).exp();
            let fluence = rate / sphere * atten;
            gamma_counted += fluence * specs.geiger_area_cm2;
            out.deposit_mev_per_s += fluence * e * mu_en * AIR_DENSITY_G_CM3 * volume;
        }
    }
    out.counted_per_s = (alpha_counted + beta_counted) * specs.geiger_intrinsic_efficiency
        + gamma_counted * specs.geiger_gamma_efficiency;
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

/// Result of a decay-plus-constant fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HalfLifeFloorFit {
    pub half_life_s: f64,
    pub sigma_s: f64,
    pub amplitude: f64,
    /// The constant part (a long-lived or equilibrium contribution).
    pub floor: f64,
    pub chi2_per_dof: f64,
    pub used: usize,
}

/// Fits `v(t) = a·exp(−λt) + c` to points `(t, v, σ)`; for each λ the linear
/// parameters `a` and `c` are solved exactly, λ is found by golden-section
/// search on ln λ between half-lives of 0.01× and 100× the time span, and σ
/// comes from the Δχ² = 1 interval. Needs ≥ 5 points with σ > 0.
pub fn fit_half_life_with_floor(
    points: &[(f64, f64, f64)],
) -> Result<HalfLifeFloorFit, MeasureError> {
    let pts: Vec<_> = points
        .iter()
        .filter(|(t, v, s)| t.is_finite() && v.is_finite() && s.is_finite() && *s > 0.0)
        .copied()
        .collect();
    if pts.len() < 5 {
        return Err(MeasureError::InsufficientData);
    }
    let span = pts.iter().map(|p| p.0).fold(f64::MIN, f64::max)
        - pts.iter().map(|p| p.0).fold(f64::MAX, f64::min);
    if span <= 0.0 {
        return Err(MeasureError::InsufficientData);
    }
    // chi² at λ, with the best linear parameters.
    let solve = |lam: f64| -> (f64, f64, f64) {
        let (mut s11, mut s12, mut s22, mut b1, mut b2) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (t, v, s) in &pts {
            let w = 1.0 / (s * s);
            let e = (-lam * t).exp();
            s11 += w * e * e;
            s12 += w * e;
            s22 += w;
            b1 += w * e * v;
            b2 += w * v;
        }
        let d = s11 * s22 - s12 * s12;
        if d <= 0.0 {
            return (f64::MAX, 0.0, 0.0);
        }
        let a = (b1 * s22 - b2 * s12) / d;
        let c = (s11 * b2 - s12 * b1) / d;
        let chi2: f64 = pts
            .iter()
            .map(|(t, v, s)| ((v - a * (-lam * t).exp() - c) / s).powi(2))
            .sum();
        (chi2, a, c)
    };
    let ln2 = std::f64::consts::LN_2;
    let (mut lo, mut hi) = ((ln2 / (100.0 * span)).ln(), (ln2 / (0.01 * span)).ln());
    let phi = (5.0_f64.sqrt() - 1.0) / 2.0;
    let f = |x: f64| solve(x.exp()).0;
    for _ in 0..120 {
        let (x1, x2) = (hi - phi * (hi - lo), lo + phi * (hi - lo));
        if f(x1) < f(x2) {
            hi = x2;
        } else {
            lo = x1;
        }
    }
    let x0 = 0.5 * (lo + hi);
    let lam = x0.exp();
    let (chi2, a, c) = solve(lam);
    if !(lam > 0.0 && a > 0.0) {
        return Err(MeasureError::InsufficientData);
    }
    // Δχ² = 1 on each side of the minimum, by bisection on ln λ.
    let edge = |dir: f64| {
        let (mut near, mut far) = (x0, x0 + dir * 8.0);
        if f(far) <= chi2 + 1.0 {
            return far;
        }
        for _ in 0..80 {
            let mid = 0.5 * (near + far);
            if f(mid) <= chi2 + 1.0 {
                near = mid;
            } else {
                far = mid;
            }
        }
        near
    };
    let sigma_lam = 0.5 * (edge(1.0).exp() - edge(-1.0).exp());
    let half = ln2 / lam;
    Ok(HalfLifeFloorFit {
        half_life_s: half,
        sigma_s: half * sigma_lam / lam,
        amplitude: a,
        floor: c,
        chi2_per_dof: chi2 / (pts.len() - 3) as f64,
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
            let n = response.counted_per_s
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
