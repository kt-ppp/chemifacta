//! NUC1b.1 the radiation bench: samples of natural uranium or thorium (and what
//! they decay into), precipitation and filtering, detectors (electroscope,
//! ionisation chamber, Geiger counter), counting for a time, and the readings
//! worked into a net rate or a half-life.
//!
//! All physics is `chemifacta_core::nuclear`; the bench state is
//! `Bench::nuclear`. The detectors are set up with `InstallNuclearDetector`
//! (a purchase or build handled elsewhere), not by a research flag. A
//! measurement has the reading and its statistical uncertainty only; the true
//! rate is not given. Every operation advances the clock by
//! [`operation_seconds`]. This crate holds no display text; refusals carry the
//! key of the error before the colon (`measure.not_equipped: ...`).

use std::sync::OnceLock;

use chemifacta_core::nuclear::{
    NuclearBench, NuclideInventory, NuclideTable,
    measure::{self, DetectorKind, MeasureError, ReadingUnit},
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, model::*};

/// Manifest tag of the radiation bench (replay selects it).
pub const MODEL_TAG: &str =
    "NUC1b1-decay-NUBASE2020-ENSDF-detectors-Hubbell1969-NSRDS-NBS29-Geiger1910";

pub const ELECTROSCOPE: &str = "nuc-electroscope";
pub const IONIZATION_CHAMBER: &str = "nuc-ionization-chamber";
pub const GEIGER_COUNTER: &str = "nuc-geiger-counter";

/// Precipitating and filtering takes this long, s [provisional]. The samples
/// go on decaying meanwhile.
pub const SEPARATION_S: f64 = 3600.0;
/// Oldest ore age accepted, years (the ore may be older than the table's
/// time limit allows; 1×10¹⁰ years).
pub const MAX_AGE_YEARS: f64 = 1e10;
/// Most moles of a stock one sample may hold.
pub const MAX_SAMPLE_MOL: f64 = 1e6;

/// What a sample is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NuclearStock {
    /// Natural uranium (U-238, U-235, U-234), aged.
    Uranium,
    /// Natural thorium (Th-232), aged.
    Thorium,
}

pub fn detector_id(kind: DetectorKind) -> &'static str {
    match kind {
        DetectorKind::Electroscope => ELECTROSCOPE,
        DetectorKind::IonizationChamber => IONIZATION_CHAMBER,
        DetectorKind::GeigerCounter => GEIGER_COUNTER,
    }
}

pub fn detector_kind(id: &str) -> Option<DetectorKind> {
    [
        DetectorKind::Electroscope,
        DetectorKind::IonizationChamber,
        DetectorKind::GeigerCounter,
    ]
    .into_iter()
    .find(|k| detector_id(*k) == id)
}

/// Time a radiation operation takes on the bench; None for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    match op {
        Operation::InstallNuclearDetector { .. }
        | Operation::ReceiveNuclearSample { .. }
        | Operation::CalculateNuclearNet { .. }
        | Operation::FitNuclearHalfLife { .. } => Some(0.0),
        Operation::SeparateNuclearSample { .. } => Some(SEPARATION_S),
        Operation::ReceiveNuclearLot { .. } => Some(0.0),
        Operation::RunOreStep { step, .. } => Some(step.seconds()),
        Operation::WaitNuclear { seconds } => Some(*seconds),
        Operation::MeasureNuclearBackground { seconds, .. }
        | Operation::MeasureNuclearSample { seconds, .. } => Some(*seconds),
        _ => None,
    }
}

fn table() -> Result<&'static NuclideTable, LabError> {
    static T: OnceLock<Result<std::sync::Arc<NuclideTable>, String>> = OnceLock::new();
    T.get_or_init(|| NuclideTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map(|a| &**a)
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// A refusal of the radiation bench, with its key in front.
fn nuc(e: MeasureError) -> LabError {
    LabError::Invalid(format!("{}: {e}", e.key()))
}

fn data_fingerprint() -> String {
    let hash = [
        include_str!("../../../data/nuclear/nuclides.toml"),
        include_str!("../../../data/nuclear/radiation.toml"),
        include_str!("../../../data/nuclear/air-photon.toml"),
    ]
    .iter()
    .flat_map(|s| s.bytes())
    .fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("NUC1b1-data-fnv1a64:{hash:016x}")
}

/// A fresh radiation bench: no detectors set up, no samples.
pub fn standard_bench(seed: u64) -> Bench {
    Bench {
        nuclear: Some(NuclearBench::new(seed)),
        ..Bench::default()
    }
}

pub fn nuclear_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_nuclear(standard_bench(seed), seed)
}

fn reading_unit(u: ReadingUnit) -> Unit {
    match u {
        ReadingUnit::PerSecond => Unit::PerSecond,
        ReadingUnit::VoltPerSecond => Unit::VoltPerSecond,
        ReadingUnit::Ampere => Unit::Ampere,
    }
}

fn unit_of(kind: DetectorKind) -> Unit {
    match kind {
        DetectorKind::GeigerCounter => Unit::PerSecond,
        DetectorKind::Electroscope => Unit::VoltPerSecond,
        DetectorKind::IonizationChamber => Unit::Ampere,
    }
}

/// The step of an analogue readout or a derived value [provisional]: well
/// below its own scatter. A notebook reading needs a positive one.
fn fine_resolution(sigma: f64) -> f64 {
    (sigma / 10.0).max(f64::MIN_POSITIVE)
}

impl Lab {
    /// NUC1b.1: the radiation bench.
    pub fn new_nuclear(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new(bench, seed)?;
        lab.nuclear_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-14-nuclear".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn nuclear_bench<'a>(&self, b: &'a mut Bench) -> Result<&'a mut NuclearBench, LabError> {
        if !self.nuclear_mode {
            return Err(LabError::Invalid(
                "use Lab::new_nuclear for the radiation bench".into(),
            ));
        }
        b.nuclear
            .as_mut()
            .ok_or_else(|| LabError::Invalid("the bench holds no radiation apparatus".into()))
    }

    fn detector(&self, id: &str) -> Result<DetectorKind, LabError> {
        detector_kind(id).ok_or_else(|| LabError::MissingEquipment(id.into()))
    }

    pub(crate) fn install_nuclear_detector_op(
        &self,
        b: &mut Bench,
        instrument: &str,
    ) -> Result<(), LabError> {
        let kind = self.detector(instrument)?;
        self.nuclear_bench(b)?.install(kind);
        Ok(())
    }

    pub(crate) fn receive_nuclear_sample_op(
        &self,
        b: &mut Bench,
        into: &str,
        stock: NuclearStock,
        mol: f64,
        age_years: f64,
    ) -> Result<(), LabError> {
        if !(mol.is_finite() && mol > 0.0 && mol <= MAX_SAMPLE_MOL) {
            return Err(nuc(MeasureError::OutOfRange("sample_amount")));
        }
        if !(age_years.is_finite() && (0.0..=MAX_AGE_YEARS).contains(&age_years)) {
            return Err(nuc(MeasureError::OutOfRange("sample_age")));
        }
        let t = table()?;
        let symbol = match stock {
            NuclearStock::Uranium => "U",
            NuclearStock::Thorium => "Th",
        };
        let mut inv =
            NuclideInventory::natural(t, symbol, mol).map_err(|e| nuc(MeasureError::Nuclear(e)))?;
        inv.decay(t, age_years * 31_557_600.0)
            .map_err(|e| nuc(MeasureError::Nuclear(e)))?;
        self.nuclear_bench(b)?.add_sample(t, into, inv).map_err(nuc)
    }

    pub(crate) fn separate_nuclear_sample_op(
        &self,
        b: &mut Bench,
        sample: &str,
        precipitate: &str,
        liquid: &str,
        fractions: &[(String, f64)],
    ) -> Result<(), LabError> {
        let map: std::collections::BTreeMap<String, f64> = fractions.iter().cloned().collect();
        if map.len() != fractions.len() {
            return Err(nuc(MeasureError::InvalidParameter("element listed twice")));
        }
        let t = table()?;
        let nb = self.nuclear_bench(b)?;
        // The samples keep decaying while it is done; the split follows.
        let mut trial = nb.clone();
        trial.wait(t, SEPARATION_S).map_err(nuc)?;
        trial
            .separate(t, sample, &map, precipitate, liquid)
            .map_err(nuc)?;
        *nb = trial;
        self.advance(b, SEPARATION_S)
    }

    /// NUC1d: an ore lot (with its nuclides) goes on the bench.
    pub(crate) fn receive_nuclear_lot_op(
        &self,
        b: &mut Bench,
        into: &str,
        lot: &chemifacta_core::metallurgy::lot::Lot,
    ) -> Result<(), LabError> {
        self.nuclear_bench(b)?
            .add_lot(into, lot.clone())
            .map_err(nuc)
    }

    /// NUC1d: one step of the ore chemistry. The bench's lots decay for the
    /// time of the step first; the step then works on what is left, and the
    /// three lots it makes replace the input. Nothing changes on a refusal.
    pub(crate) fn run_ore_step_op(
        &self,
        b: &mut Bench,
        step: &chemifacta_core::nuclear::radiochem::OreStep,
        from: &str,
        liquid: &str,
        solid: &str,
        gas: &str,
    ) -> Result<(), LabError> {
        use chemifacta_core::nuclear::radiochem::RadioSettings;
        let names = [liquid, solid, gas];
        for (i, n) in names.iter().enumerate() {
            if n.is_empty() || *n == from || names[..i].contains(n) {
                return Err(nuc(MeasureError::InvalidParameter("sample name")));
            }
        }
        let t = table()?;
        let elements = chemifacta_core::element::ElementTable::builtin()
            .map_err(|e| LabError::Chemistry(e.to_string()))?;
        let settings = RadioSettings::builtin().map_err(|e| LabError::Chemistry(e.to_string()))?;
        let seconds = step.seconds();
        let nb = self.nuclear_bench(b)?;
        let mut trial = nb.clone();
        trial.wait(t, seconds).map_err(nuc)?;
        for n in names {
            if trial.lot(n).is_some() || trial.sample(n).is_some() {
                return Err(nuc(MeasureError::SampleExists(n.into())));
            }
        }
        let input = trial.take_lot(from).map_err(nuc)?;
        let routed = step
            .apply(&input, &settings, t, &elements)
            .map_err(|e| LabError::Invalid(format!("{}: {e}", e.key())))?;
        for (n, lot) in [
            (liquid, routed.liquid),
            (solid, routed.solid),
            (gas, routed.gas),
        ] {
            if !lot.components.is_empty() {
                trial.add_lot(n, lot).map_err(nuc)?;
            }
        }
        *nb = trial;
        self.advance(b, seconds)
    }

    pub(crate) fn wait_nuclear_op(&self, b: &mut Bench, seconds: f64) -> Result<(), LabError> {
        let t = table()?;
        self.nuclear_bench(b)?.wait(t, seconds).map_err(nuc)?;
        self.advance(b, seconds)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn measure_nuclear_op(
        &self,
        b: &mut Bench,
        instrument: &str,
        sample: Option<&str>,
        setup: &measure::Setup,
        seconds: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        let kind = self.detector(instrument)?;
        let t = table()?;
        let nb = self.nuclear_bench(b)?;
        let m = match sample {
            Some(s) => nb.measure(t, kind, s, setup, seconds),
            None => nb.measure_background(t, kind, setup, seconds),
        }
        .map_err(nuc)?;
        // A reading is taken when its count ends, the report's time. The
        // counter steps by one count over the counting time.
        self.advance(b, seconds)?;
        r.measurements.push(Measurement {
            vessel: m.sample.clone().unwrap_or_default(),
            instrument: instrument.into(),
            time_s: b.elapsed_s,
            value: m.value,
            unit: reading_unit(m.unit),
            resolution: match kind {
                measure::DetectorKind::GeigerCounter => 1.0 / seconds,
                _ => fine_resolution(m.sigma),
            },
            standard_uncertainty: m.sigma,
            maximum_error: 3.0 * m.sigma,
            calibration: Calibration::Calibrated,
        });
        Ok(())
    }

    pub(crate) fn calculate_nuclear_net(
        &self,
        b: &Bench,
        instrument: &str,
        gross: (f64, f64),
        background: (f64, f64),
    ) -> Result<Measurement, LabError> {
        let kind = self.detector(instrument)?;
        for v in [gross.0, gross.1, background.0, background.1] {
            if !v.is_finite() {
                return Err(nuc(MeasureError::InvalidParameter("reading")));
            }
        }
        if gross.1 < 0.0 || background.1 < 0.0 {
            return Err(nuc(MeasureError::InvalidParameter("uncertainty")));
        }
        let (net, sigma) = measure::net_rate(gross.0, gross.1, background.0, background.1);
        Ok(Measurement {
            vessel: String::new(),
            instrument: instrument.into(),
            time_s: b.elapsed_s,
            value: net,
            unit: unit_of(kind),
            resolution: fine_resolution(sigma),
            standard_uncertainty: sigma,
            maximum_error: 3.0 * sigma,
            calibration: Calibration::Calibrated,
        })
    }

    pub(crate) fn fit_nuclear_half_life(
        &self,
        b: &Bench,
        instrument: &str,
        points: &[(f64, f64, f64)],
        with_floor: bool,
    ) -> Result<Measurement, LabError> {
        self.detector(instrument)?;
        if points.len() > 10_000 {
            return Err(nuc(MeasureError::OutOfRange("points")));
        }
        let (half, sigma) = if with_floor {
            let f = measure::fit_half_life_with_floor(points).map_err(nuc)?;
            (f.half_life_s, f.sigma_s)
        } else {
            let f = measure::fit_half_life(points).map_err(nuc)?;
            (f.half_life_s, f.sigma_s)
        };
        Ok(Measurement {
            vessel: String::new(),
            instrument: instrument.into(),
            time_s: b.elapsed_s,
            value: half,
            unit: Unit::Second,
            resolution: fine_resolution(sigma),
            standard_uncertainty: sigma,
            maximum_error: 3.0 * sigma,
            calibration: Calibration::Calibrated,
        })
    }
}
