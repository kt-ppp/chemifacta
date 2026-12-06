//! NUC1b: the nuclear bench. Samples (nuclide inventories), the clock, the
//! installed detectors, and a log of every measurement. All randomness comes
//! from the bench seed and the measurement's index, so the same operations on
//! the same seed give the same bench to the bit (saved as serde data).
//!
//! Also the base of the exposure record: who stood where for how long at what
//! dose rate. The dose *rate* is given by the caller; this stage has no beta
//! or gamma data to compute it (NUC1f). No health model: the record only
//! counts and flags a limit [provisional, a stated hypothesis].

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::measure::{
    DetectorKind, DetectorSpecs, MeasureError, ReadingUnit, Rng, Setup, check_symbols,
    expected_reading, expected_response,
};
use super::radiation::RadiationTable;
use super::{DecayPropagator, NuclideInventory, NuclideTable};
use crate::metallurgy::lot::Lot;

/// Longest counting time, s.
pub const MAX_LIVE_TIME_S: f64 = 1e7;
/// The counting window may change the sample's expected reading by at most
/// this much between the trapezoid and Simpson estimates.
pub const WINDOW_TOLERANCE: f64 = 1e-3;

/// One logged reading. `value` and `sigma` are the *observed* reading and its
/// statistical standard deviation, in `unit`; the true rate is not stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measurement {
    pub index: u64,
    pub detector: DetectorKind,
    /// `None` for a background run (nothing in front of the detector).
    pub sample: Option<String>,
    pub setup: Setup,
    /// Start of the count, bench seconds.
    pub start_s: f64,
    pub live_time_s: f64,
    pub unit: ReadingUnit,
    pub value: f64,
    pub sigma: f64,
    /// Raw counts (Geiger counter only).
    pub counts: Option<f64>,
    /// Activity of the sample in modes the detectors cannot see, Bq
    /// (beta, gamma, capture: data not acquired). Shown so the player knows
    /// the reading is not the whole activity.
    pub unmodelled_bq: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NuclearBench {
    seed: u64,
    elapsed_s: f64,
    next_index: u64,
    installed: BTreeSet<DetectorKind>,
    specs: DetectorSpecs,
    samples: BTreeMap<String, NuclideInventory>,
    /// NUC1d: ore and the lots made from it (they carry their nuclides).
    /// Omitted when empty, so older benches keep their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    lots: BTreeMap<String, Lot>,
    log: Vec<Measurement>,
    #[serde(skip)]
    propagators: BTreeMap<u64, DecayPropagator>,
}

impl PartialEq for NuclearBench {
    /// The propagator cache is not part of the state.
    fn eq(&self, o: &Self) -> bool {
        self.seed == o.seed
            && self.elapsed_s == o.elapsed_s
            && self.next_index == o.next_index
            && self.installed == o.installed
            && self.specs == o.specs
            && self.samples == o.samples
            && self.lots == o.lots
            && self.log == o.log
    }
}

impl NuclearBench {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }

    pub fn elapsed_s(&self) -> f64 {
        self.elapsed_s
    }

    pub fn log(&self) -> &[Measurement] {
        &self.log
    }

    pub fn specs(&self) -> &DetectorSpecs {
        &self.specs
    }

    pub fn set_specs(&mut self, specs: DetectorSpecs) -> Result<(), MeasureError> {
        specs.validate()?;
        self.specs = specs;
        Ok(())
    }

    /// Makes an instrument usable (a purchase or a build outside this crate;
    /// no research flag is involved).
    pub fn install(&mut self, kind: DetectorKind) {
        self.installed.insert(kind);
    }

    pub fn is_installed(&self, kind: DetectorKind) -> bool {
        self.installed.contains(&kind)
    }

    pub fn sample(&self, name: &str) -> Option<&NuclideInventory> {
        self.samples.get(name)
    }

    pub fn sample_names(&self) -> impl Iterator<Item = &str> {
        self.samples.keys().map(String::as_str)
    }

    /// NUC1d: a lot on the bench.
    pub fn lot(&self, name: &str) -> Option<&Lot> {
        self.lots.get(name)
    }

    pub fn lot_names(&self) -> impl Iterator<Item = &str> {
        self.lots.keys().map(String::as_str)
    }

    /// Whether a sample or a lot of this name is on the bench.
    fn name_taken(&self, name: &str) -> bool {
        self.samples.contains_key(name) || self.lots.contains_key(name)
    }

    /// NUC1d: puts a lot with nuclides on the bench.
    pub fn add_lot(&mut self, name: &str, lot: Lot) -> Result<(), MeasureError> {
        if name.is_empty() {
            return Err(MeasureError::InvalidParameter("sample name"));
        }
        if self.name_taken(name) {
            return Err(MeasureError::SampleExists(name.into()));
        }
        if lot.nuclides.is_none() {
            return Err(MeasureError::InvalidParameter("lot without nuclides"));
        }
        self.lots.insert(name.into(), lot);
        Ok(())
    }

    /// NUC1d: takes a lot off the bench (a step that uses it up).
    pub fn take_lot(&mut self, name: &str) -> Result<Lot, MeasureError> {
        self.lots
            .remove(name)
            .ok_or_else(|| MeasureError::UnknownSample(name.into()))
    }

    pub fn add_sample(
        &mut self,
        table: &NuclideTable,
        name: &str,
        inv: NuclideInventory,
    ) -> Result<(), MeasureError> {
        if name.is_empty() {
            return Err(MeasureError::InvalidParameter("sample name"));
        }
        if self.name_taken(name) {
            return Err(MeasureError::SampleExists(name.into()));
        }
        inv.validate(table)?;
        self.samples.insert(name.into(), inv);
        Ok(())
    }

    /// Precipitation and filtration: `fraction[element]` of the sample goes to
    /// the precipitate, the rest to the liquid. The original is used up.
    pub fn separate(
        &mut self,
        table: &NuclideTable,
        sample: &str,
        fraction: &BTreeMap<String, f64>,
        precipitate: &str,
        liquid: &str,
    ) -> Result<(), MeasureError> {
        check_symbols(fraction)?;
        if precipitate.is_empty() || liquid.is_empty() || precipitate == liquid {
            return Err(MeasureError::InvalidParameter("sample name"));
        }
        for n in [precipitate, liquid] {
            if n != sample && self.name_taken(n) {
                return Err(MeasureError::SampleExists(n.into()));
            }
        }
        let inv = self
            .samples
            .get(sample)
            .ok_or_else(|| MeasureError::UnknownSample(sample.into()))?;
        let (p, l) = inv.split_by_elements(table, fraction)?;
        self.samples.remove(sample);
        self.samples.insert(precipitate.into(), p);
        self.samples.insert(liquid.into(), l);
        Ok(())
    }

    fn propagator(
        &mut self,
        table: &NuclideTable,
        seconds: f64,
    ) -> Result<&DecayPropagator, MeasureError> {
        use std::collections::btree_map::Entry;
        Ok(match self.propagators.entry(seconds.to_bits()) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(DecayPropagator::new(table, seconds)?),
        })
    }

    /// Lets time pass: every sample decays, the clock advances.
    pub fn wait(&mut self, table: &NuclideTable, seconds: f64) -> Result<(), MeasureError> {
        if !(seconds.is_finite() && seconds >= 0.0) {
            return Err(MeasureError::InvalidParameter("duration"));
        }
        if seconds > 0.0 {
            let p = self.propagator(table, seconds)?.clone();
            let mut next = self.samples.clone();
            for inv in next.values_mut() {
                inv.decay_with(table, &p)?;
            }
            let mut lots = self.lots.clone();
            if !lots.is_empty() {
                let elements = lot_elements()?;
                for lot in lots.values_mut() {
                    lot.decay(table, &p, &elements).map_err(lot_error)?;
                }
            }
            self.samples = next;
            self.lots = lots;
        }
        self.elapsed_s += seconds;
        Ok(())
    }

    /// Counts the background (nothing in front of the detector).
    pub fn measure_background(
        &mut self,
        table: &NuclideTable,
        kind: DetectorKind,
        setup: &Setup,
        live_time_s: f64,
    ) -> Result<Measurement, MeasureError> {
        self.measure_inner(table, kind, None, setup, live_time_s)
    }

    /// Counts a sample for `live_time_s`; the sample keeps decaying during the
    /// count and the clock advances by it. Refuses when the window is so long
    /// that the reading is not well defined by a mean over the window.
    pub fn measure(
        &mut self,
        table: &NuclideTable,
        kind: DetectorKind,
        sample: &str,
        setup: &Setup,
        live_time_s: f64,
    ) -> Result<Measurement, MeasureError> {
        self.measure_inner(table, kind, Some(sample), setup, live_time_s)
    }

    fn measure_inner(
        &mut self,
        table: &NuclideTable,
        kind: DetectorKind,
        sample: Option<&str>,
        setup: &Setup,
        t: f64,
    ) -> Result<Measurement, MeasureError> {
        if !self.installed.contains(&kind) {
            return Err(MeasureError::NotEquipped(kind));
        }
        if !(t.is_finite() && t > 0.0 && t <= MAX_LIVE_TIME_S) {
            return Err(MeasureError::OutOfRange("live_time"));
        }
        setup.validate()?;
        // A lot's nuclides stand for the sample; its components decay with them.
        let lot_sample = sample.and_then(|n| self.lots.get(n)).cloned();
        let start = match (sample, &lot_sample) {
            (Some(_), Some(l)) => l
                .nuclides
                .as_deref()
                .cloned()
                .ok_or(MeasureError::InvalidParameter("lot without nuclides"))?,
            (Some(n), None) => self
                .samples
                .get(n)
                .ok_or_else(|| MeasureError::UnknownSample(n.into()))?
                .clone(),
            (None, _) => NuclideInventory::new(),
        };
        let rad = RadiationTable::builtin()?;
        // Mean over the window (Simpson); the trapezoid must agree.
        let mut end_lot = lot_sample.clone();
        let (mid, end) = if sample.is_some() {
            let mut mid = start.clone();
            mid.decay_with(table, &self.propagator(table, t / 2.0)?.clone())?;
            let mut end = start.clone();
            let p_end = self.propagator(table, t)?.clone();
            end.decay_with(table, &p_end)?;
            if let Some(l) = end_lot.as_mut() {
                l.decay(table, &p_end, &lot_elements()?)
                    .map_err(lot_error)?;
            }
            (mid, end)
        } else {
            (start.clone(), start.clone())
        };
        let mut full = [0.0; 3];
        let mut only = [0.0; 3];
        let mut unmodelled = 0.0;
        for (i, inv) in [&start, &mid, &end].into_iter().enumerate() {
            let resp = expected_response(table, &rad, inv, setup, kind, &self.specs)?;
            if i == 0 {
                unmodelled = resp.unmodelled_bq;
            }
            full[i] = expected_reading(kind, &self.specs, &resp, setup, true)?;
            only[i] = expected_reading(kind, &self.specs, &resp, setup, false)?;
        }
        let simpson = (only[0] + 4.0 * only[1] + only[2]) / 6.0;
        let trapezoid = (only[0] + only[2]) / 2.0;
        if (simpson - trapezoid).abs() > WINDOW_TOLERANCE * simpson.abs().max(f64::MIN_POSITIVE)
            && (simpson - trapezoid).abs() > 0.0
        {
            return Err(MeasureError::CountWindowTooLong);
        }
        let mean = (full[0] + 4.0 * full[1] + full[2]) / 6.0;

        let mut rng = Rng::for_measurement(self.seed, self.next_index);
        let (unit, value, sigma, counts) = match kind {
            DetectorKind::GeigerCounter => {
                let n = rng.poisson(mean * t)?;
                (
                    ReadingUnit::PerSecond,
                    n / t,
                    n.max(1.0).sqrt() / t,
                    Some(n),
                )
            }
            DetectorKind::Electroscope => {
                let drop = mean * t;
                if drop > self.specs.electroscope_charge_v {
                    return Err(MeasureError::OutOfRange("electroscope_discharged"));
                }
                let s = std::f64::consts::SQRT_2 * self.specs.electroscope_read_sigma_v;
                (
                    ReadingUnit::VoltPerSecond,
                    (drop + s * rng.normal()) / t,
                    s / t,
                    None,
                )
            }
            DetectorKind::IonizationChamber => {
                let s = self.specs.electrometer_sigma_a / t.max(1.0).sqrt();
                (ReadingUnit::Ampere, mean + s * rng.normal(), s, None)
            }
        };
        let rec = Measurement {
            index: self.next_index,
            detector: kind,
            sample: sample.map(str::to_string),
            setup: setup.clone(),
            start_s: self.elapsed_s,
            live_time_s: t,
            unit,
            value,
            sigma,
            counts,
            unmodelled_bq: unmodelled,
        };
        // Commit: nothing above changed the bench.
        if let Some(n) = sample {
            match end_lot {
                Some(l) => {
                    self.lots.insert(n.to_string(), l);
                }
                None => {
                    self.samples.insert(n.to_string(), end);
                }
            }
        }
        self.next_index += 1;
        self.elapsed_s += t;
        self.log.push(rec.clone());
        Ok(rec)
    }
}

/// One stay of a worker in a place, with the dose rate there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExposureEntry {
    pub worker: String,
    pub place: String,
    pub start_s: f64,
    pub duration_s: f64,
    /// Effective dose rate, Sv/h, given by the caller.
    pub dose_rate_sv_per_h: f64,
}

const YEAR_S: f64 = 365.25 * 86_400.0;

/// Exposure record (no health model).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExposureLog {
    /// Limit per rolling year, Sv. Default 0.020 (the ICRP Publication 103
    /// occupational value, an average over 5 years, used here as a stated
    /// hypothesis [provisional; the source was not read]).
    pub annual_limit_sv: f64,
    entries: Vec<ExposureEntry>,
}

impl Default for ExposureLog {
    fn default() -> Self {
        Self {
            annual_limit_sv: 0.020,
            entries: Vec::new(),
        }
    }
}

impl ExposureLog {
    pub fn entries(&self) -> &[ExposureEntry] {
        &self.entries
    }

    pub fn record(&mut self, e: ExposureEntry) -> Result<(), MeasureError> {
        if e.worker.is_empty() || e.place.is_empty() {
            return Err(MeasureError::InvalidExposure("name"));
        }
        if !(e.start_s.is_finite() && e.start_s >= 0.0)
            || !(e.duration_s.is_finite() && e.duration_s >= 0.0)
        {
            return Err(MeasureError::InvalidExposure("time"));
        }
        if !(e.dose_rate_sv_per_h.is_finite() && e.dose_rate_sv_per_h >= 0.0) {
            return Err(MeasureError::InvalidExposure("dose_rate"));
        }
        self.entries.push(e);
        Ok(())
    }

    /// Dose received by `worker` in `[from_s, to_s]`, Sv (stays prorated).
    pub fn dose_sv(&self, worker: &str, from_s: f64, to_s: f64) -> f64 {
        self.entries
            .iter()
            .filter(|e| e.worker == worker)
            .map(|e| {
                let a = e.start_s.max(from_s);
                let b = (e.start_s + e.duration_s).min(to_s);
                (b - a).max(0.0) / 3600.0 * e.dose_rate_sv_per_h
            })
            .sum()
    }

    /// Dose over the year before `now_s`, and whether it passes the limit.
    pub fn rolling_year(&self, worker: &str, now_s: f64) -> (f64, bool) {
        let d = self.dose_sv(worker, now_s - YEAR_S, now_s);
        (d, d > self.annual_limit_sv)
    }
}

/// Dose rate at distance `r_m` from a point source, from one at `r_ref_m`
/// (inverse square; the source is no closer than 1 cm).
pub fn scale_dose_rate_by_distance(
    rate_ref: f64,
    r_ref_m: f64,
    r_m: f64,
) -> Result<f64, MeasureError> {
    if !(rate_ref.is_finite() && rate_ref >= 0.0)
        || !(r_ref_m.is_finite() && r_ref_m >= 0.01)
        || !(r_m.is_finite() && r_m >= 0.01)
    {
        return Err(MeasureError::InvalidExposure("distance"));
    }
    Ok(rate_ref * (r_ref_m / r_m).powi(2))
}

fn lot_elements() -> Result<crate::element::ElementTable, MeasureError> {
    crate::element::ElementTable::builtin().map_err(|_| MeasureError::InvalidParameter("elements"))
}

fn lot_error(e: crate::metallurgy::Error) -> MeasureError {
    MeasureError::Lot(e.to_string())
}
