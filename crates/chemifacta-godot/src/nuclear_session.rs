//! NUC1b.1 / NUC1S boundary of the radiation bench (「放射能」): setting up a
//! detector, samples of aged uranium or thorium, separating by element,
//! counting a sample or the background, waiting, fitting a half-life and the
//! exposure record (docs/process/NUC1S.md).
//!
//! Returns readings, their statistical uncertainties, counts, container IDs
//! and refusal KEYS (`measure.not_equipped`, `nuclear.out_of_scope`, ...). No
//! true rate, amount of a nuclide or composition is returned. The one derived
//! number is the dose rate of the exposure record, which the coordinator
//! decided (NUC1S Q1): each separation and each count of a sample is entered
//! with the sample's external gamma dose rate at 0.5 m [provisional], rounded
//! to one significant figure. The record replays on restore.

use std::collections::BTreeMap;

use chemifacta_core::nuclear::{
    ExposureEntry, ExposureLog, NuclideTable,
    dose::gamma_dose_rate_msv_per_h,
    measure::{self, Absorber, DetectorKind, Setup},
    radiation::RadiationTable,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Operation, RecordedStep, Unit,
    nuclear::{self, NuclearStock},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Distance of the experimenter from the sample, m [provisional, NUC1S Q1].
const HANDLING_DISTANCE_M: f64 = 0.5;
/// Who and where the exposure entries are written for (codes).
const WORKER: &str = "experimenter";
const PLACE: &str = "bench";
/// Works whose results the screen shows.
const MAXIMUM_SHOWN_BATCHES: usize = 3;
/// Exposure entries the screen lists, newest first.
const MAXIMUM_SHOWN_ENTRIES: usize = 12;
const DAY_S: f64 = 86_400.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BenchFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    made: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
    #[serde(default)]
    exposure: ExposureLog,
}

/// One step of a work (the screen sends a JSON array).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    Install {
        instrument: DetectorKind,
    },
    Receive {
        stock: String,
        mol: f64,
        age_years: f64,
    },
    /// 「元素ごとに分ける」: the listed elements go wholly into the solid,
    /// the others stay in the liquid [simplification].
    Separate {
        sample: String,
        precipitate: Vec<String>,
    },
    Measure {
        instrument: DetectorKind,
        sample: String,
        seconds: f64,
        gap_cm: f64,
        #[serde(default)]
        absorbers: Vec<String>,
        voltage_v: f64,
    },
    Background {
        instrument: DetectorKind,
        seconds: f64,
        gap_cm: f64,
        #[serde(default)]
        absorbers: Vec<String>,
        voltage_v: f64,
    },
    Wait {
        days: f64,
    },
    /// 「半減期を当てはめる」 from the sample's own readings.
    Fit {
        instrument: DetectorKind,
        sample: String,
        #[serde(default)]
        with_floor: bool,
    },
}

#[derive(Debug)]
enum Fail {
    /// A refusal key and, for a value out of range, which value.
    Key(String, Option<String>),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

fn key(code: &str) -> Fail {
    Fail::Key(code.to_string(), None)
}

fn invalid() -> Fail {
    key("measure.invalid_parameter")
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The refusal of the radiation bench (`None`: an internal problem).
fn refusal(error: &LabError) -> Option<(String, Option<String>)> {
    match error {
        LabError::Invalid(m) => {
            let (code, rest) = m.split_once(':')?;
            if !(code.starts_with("measure.")
                || code.starts_with("nuclear.")
                || code.starts_with("radiochem."))
            {
                return None;
            }
            let detail = (code == "measure.out_of_range")
                .then(|| rest.split_whitespace().next().map(str::to_string))
                .flatten();
            Some((code.to_string(), detail))
        }
        LabError::MissingEquipment(_) => Some(("measure.not_equipped".into(), None)),
        LabError::MissingVessel(_) => Some(("measure.unknown_sample".into(), None)),
        _ => None,
    }
}

fn classify(error: LabError) -> Fail {
    match refusal(&error) {
        Some((code, detail)) => Fail::Key(code, detail),
        None => Fail::Other(error.to_string()),
    }
}

/// The absorbers the bench has: code, areal density (mg/cm²), mass number.
const ABSORBERS: [(&str, f64, f64); 3] = [
    ("paper", 8.0, 6.7),
    ("card", 20.0, 6.7),
    ("aluminium_foil", 4.0, 27.0),
];

fn setup(gap_cm: f64, absorbers: &[String], voltage_v: f64) -> Result<Setup, Fail> {
    let absorbers = absorbers
        .iter()
        .map(|code| {
            ABSORBERS
                .iter()
                .find(|(c, _, _)| c == code)
                .map(|&(_, areal_mg_cm2, a_eff)| Absorber {
                    areal_mg_cm2,
                    a_eff,
                })
                .ok_or_else(invalid)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Setup {
        gap_cm,
        absorbers,
        voltage_v,
        ..Setup::default()
    })
}

fn steps(file: &BenchFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| r.steps.as_slice())
}

fn new_id(file: &mut BenchFile, tag: &str) -> String {
    let n = file.made.entry(tag.to_string()).or_insert(0);
    *n += 1;
    format!("nuc-{tag}-{n}")
}

/// A sample's tag (`uranium`, `thorium`, `solid`, `liquid`) and number.
fn named(id: &str) -> Value {
    match id.strip_prefix("nuc-").and_then(|r| r.rsplit_once('-')) {
        Some((tag, n)) => json!({"id": id, "tag": tag, "number": n.parse::<u32>().ok()}),
        None => json!({"id": id, "tag": id, "number": null}),
    }
}

fn operation(file: &mut BenchFile, step: &Step) -> Result<Operation, Fail> {
    Ok(match step {
        Step::Install { instrument } => Operation::InstallNuclearDetector {
            instrument: nuclear::detector_id(*instrument).into(),
        },
        Step::Receive {
            stock,
            mol,
            age_years,
        } => {
            let (stock, tag) = match stock.as_str() {
                "uranium" => (NuclearStock::Uranium, "uranium"),
                "thorium" => (NuclearStock::Thorium, "thorium"),
                _ => return Err(invalid()),
            };
            Operation::ReceiveNuclearSample {
                into: new_id(file, tag),
                stock,
                mol: *mol,
                age_years: *age_years,
            }
        }
        Step::Separate {
            sample,
            precipitate,
        } => {
            if precipitate.is_empty() {
                return Err(invalid());
            }
            Operation::SeparateNuclearSample {
                sample: sample.clone(),
                precipitate: new_id(file, "solid"),
                liquid: new_id(file, "liquid"),
                fractions: precipitate.iter().map(|e| (e.clone(), 1.0)).collect(),
            }
        }
        Step::Measure {
            instrument,
            sample,
            seconds,
            gap_cm,
            absorbers,
            voltage_v,
        } => Operation::MeasureNuclearSample {
            instrument: nuclear::detector_id(*instrument).into(),
            sample: sample.clone(),
            setup: setup(*gap_cm, absorbers, *voltage_v)?,
            seconds: *seconds,
        },
        Step::Background {
            instrument,
            seconds,
            gap_cm,
            absorbers,
            voltage_v,
        } => Operation::MeasureNuclearBackground {
            instrument: nuclear::detector_id(*instrument).into(),
            setup: setup(*gap_cm, absorbers, *voltage_v)?,
            seconds: *seconds,
        },
        Step::Wait { days } => {
            if !(days.is_finite() && *days > 0.0) {
                return Err(key("nuclear.invalid_duration"));
            }
            Operation::WaitNuclear {
                seconds: days * DAY_S,
            }
        }
        Step::Fit {
            instrument,
            sample,
            with_floor,
        } => {
            let id = nuclear::detector_id(*instrument);
            Operation::FitNuclearHalfLife {
                instrument: id.into(),
                points: points(steps(file), id, sample),
                with_floor: *with_floor,
            }
        }
    })
}

/// The sample's readings with the instrument, each less the newest background
/// of the instrument when there is one; the time of a reading is the middle of
/// its count.
fn points(all: &[RecordedStep], id: &str, sample: &str) -> Vec<(f64, f64, f64)> {
    let (background, sigma) = background_before(all, all.len(), id).unwrap_or((0.0, 0.0));
    all.iter()
        .filter_map(|s| match &s.operation {
            Operation::MeasureNuclearSample {
                instrument,
                sample: name,
                seconds,
                ..
            } if instrument == id && name == sample => s.result.measurements.first().map(|m| {
                (
                    m.time_s - seconds / 2.0,
                    m.value - background,
                    m.standard_uncertainty.hypot(sigma),
                )
            }),
            _ => None,
        })
        .collect()
}

/// One significant figure.
fn rounded(x: f64) -> f64 {
    if !(x.is_finite() && x > 0.0) {
        return 0.0;
    }
    let scale = 10f64.powf(x.log10().floor());
    (x / scale).round() * scale
}

/// The exposure of handling the sample of `op`, from the bench before it.
fn exposure_of(lab: &Lab, op: &Operation) -> Result<Option<ExposureEntry>, Fail> {
    let (sample, seconds) = match op {
        Operation::SeparateNuclearSample { sample, .. } => (sample, nuclear::SEPARATION_S),
        Operation::MeasureNuclearSample {
            sample, seconds, ..
        } => (sample, *seconds),
        _ => return Ok(None),
    };
    let Some(inventory) = lab.state().nuclear.as_ref().and_then(|n| n.sample(sample)) else {
        return Ok(None);
    };
    let table = NuclideTable::builtin().map_err(reason)?;
    let radiation = RadiationTable::builtin().map_err(reason)?;
    let rate = gamma_dose_rate_msv_per_h(inventory, &table, &radiation, HANDLING_DISTANCE_M)
        .map_err(reason)?;
    Ok(Some(ExposureEntry {
        worker: WORKER.into(),
        place: PLACE.into(),
        start_s: lab.state().elapsed_s,
        duration_s: seconds,
        dose_rate_sv_per_h: rounded(rate) / 1000.0,
    }))
}

fn lab_of<'a>(file: &mut BenchFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = nuclear::nuclear_lab(serial).map_err(reason)?;
                file.serial = serial;
                file.experiment = Some(lab.record());
                lab
            }
        };
        *live = Some(lab);
    }
    live.as_mut()
        .ok_or_else(|| Fail::Other("no active laboratory".to_string()))
}

fn run_step(file: &mut BenchFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    let mut numbered = file.clone();
    let op = operation(&mut numbered, step)?;
    let lab = lab_of(file, live)?;
    let entry = exposure_of(lab, &op)?;
    lab.execute(op).map_err(classify)?;
    file.made = numbered.made;
    file.experiment = Some(lab.record());
    if let Some(entry) = entry {
        file.exposure.record(entry).map_err(reason)?;
    }
    Ok(())
}

fn detector_code(id: &str) -> Value {
    json!(nuclear::detector_kind(id))
}

fn unit_code(unit: Unit) -> &'static str {
    match unit {
        Unit::PerSecond => "per_second",
        Unit::VoltPerSecond => "volt_per_second",
        Unit::Ampere => "ampere",
        _ => "second",
    }
}

/// The newest background of `instrument` among the first `end` steps.
fn background_before(
    all: &[RecordedStep],
    end: usize,
    instrument: &str,
) -> Option<(f64, f64)> {
    all[..end.min(all.len())].iter().rev().find_map(|s| {
        match &s.operation {
            Operation::MeasureNuclearBackground {
                instrument: i, ..
            } if i == instrument => s
                .result
                .measurements
                .first()
                .map(|m| (m.value, m.standard_uncertainty)),
            _ => None,
        }
    })
}

/// The count's own figures (counts and counted time) of the `n`-th count.
fn logged(lab: &Lab, n: usize) -> (Option<f64>, Option<f64>) {
    lab.state()
        .nuclear
        .as_ref()
        .and_then(|b| b.log().get(n))
        .map_or((None, None), |m| (m.counts, Some(m.live_time_s)))
}

fn step_view(lab: &Lab, all: &[RecordedStep], at: usize) -> Value {
    let s = &all[at];
    let mut view = json!({"kind": "other"});
    match &s.operation {
        Operation::InstallNuclearDetector { instrument } => {
            view = json!({"kind": "install", "instrument": detector_code(instrument)});
        }
        Operation::ReceiveNuclearSample {
            into,
            stock,
            mol,
            age_years,
        } => {
            view = json!({"kind": "receive", "sample": named(into),
                "stock": if *stock == NuclearStock::Uranium { "uranium" } else { "thorium" },
                "mol": mol, "age_years": age_years});
        }
        Operation::SeparateNuclearSample {
            sample,
            precipitate,
            liquid,
            fractions,
        } => {
            view = json!({"kind": "separate", "sample": named(sample),
                "solid": named(precipitate), "liquid": named(liquid),
                "elements": fractions.iter().map(|(e, _)| e).collect::<Vec<_>>()});
        }
        Operation::WaitNuclear { seconds } => {
            view = json!({"kind": "wait", "days": seconds / DAY_S});
        }
        Operation::MeasureNuclearSample {
            instrument,
            sample,
            seconds,
            ..
        } => {
            view = json!({"kind": "measure", "instrument": detector_code(instrument),
                "sample": named(sample), "seconds": seconds});
        }
        Operation::MeasureNuclearBackground {
            instrument,
            seconds,
            ..
        } => {
            view = json!({"kind": "background", "instrument": detector_code(instrument),
                "seconds": seconds});
        }
        Operation::FitNuclearHalfLife {
            instrument,
            points,
            with_floor,
        } => {
            // The same fit over the same recorded readings, for how well it fits.
            let quality = if *with_floor {
                measure::fit_half_life_with_floor(points)
                    .ok()
                    .map(|f| (f.chi2_per_dof, f.used))
            } else {
                measure::fit_half_life(points)
                    .ok()
                    .map(|f| (f.chi2_per_dof, f.used))
            };
            view = json!({"kind": "fit", "instrument": detector_code(instrument),
                "used": quality.map(|q| q.1), "chi2_per_dof": quality.map(|q| q.0),
                "with_floor": with_floor});
        }
        _ => {}
    }
    if let Some(m) = s.result.measurements.first() {
        view["reading"] = json!({
            "value": m.value,
            "uncertainty": m.standard_uncertainty,
            "unit": unit_code(m.unit),
        });
        if matches!(
            s.operation,
            Operation::MeasureNuclearSample { .. } | Operation::MeasureNuclearBackground { .. }
        ) {
            let number = all[..at]
                .iter()
                .filter(|s| {
                    matches!(
                        s.operation,
                        Operation::MeasureNuclearSample { .. }
                            | Operation::MeasureNuclearBackground { .. }
                    )
                })
                .count();
            let (counts, live) = logged(lab, number);
            view["counts"] = json!(counts);
            view["live_s"] = json!(live);
        }
        if let Operation::MeasureNuclearSample { instrument, .. } = &s.operation
            && let Some((background, sigma)) = background_before(all, at, instrument)
        {
            view["background"] = json!(background);
            view["net"] = json!(m.value - background);
            view["net_uncertainty"] = json!(m.standard_uncertainty.hypot(sigma));
        }
    }
    view
}

fn batches_view(file: &BenchFile, lab: &Lab) -> Vec<Value> {
    let all = steps(file);
    file.works
        .iter()
        .enumerate()
        .rev()
        .take(MAXIMUM_SHOWN_BATCHES)
        .map(|(index, work)| {
            json!({
                "action": work.action,
                "batch_index": index,
                "batch_count": file.works.len(),
                "steps": (work.start..work.end.min(all.len()))
                    .map(|at| step_view(lab, all, at))
                    .collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// The newest fit of the record, if any.
fn fit_view(file: &BenchFile, lab: &Lab) -> Value {
    let all = steps(file);
    all.iter()
        .rposition(|s| matches!(s.operation, Operation::FitNuclearHalfLife { .. }))
        .map_or(Value::Null, |at| step_view(lab, all, at))
}

fn exposure_view(file: &BenchFile, lab: &Lab) -> Value {
    let log = &file.exposure;
    let (year_sv, over) = log.rolling_year(WORKER, lab.state().elapsed_s);
    json!({
        "entries": log.entries().iter().rev().take(MAXIMUM_SHOWN_ENTRIES).map(|e| json!({
            "worker": e.worker,
            "place": e.place,
            "start_s": e.start_s,
            "duration_s": e.duration_s,
            "msv_per_h": e.dose_rate_sv_per_h * 1000.0,
        })).collect::<Vec<_>>(),
        "year_msv": year_sv * 1000.0,
        "over_limit": over,
        "limit_msv": log.annual_limit_sv * 1000.0,
    })
}

fn public_state(file: &BenchFile, lab: Option<&Lab>) -> Value {
    let bench = match lab.and_then(|l| l.state().nuclear.as_ref().map(|n| (l, n))) {
        None => Value::Null,
        Some((lab, nuclear_bench)) => {
            let detectors: Vec<DetectorKind> = [
                DetectorKind::Electroscope,
                DetectorKind::IonizationChamber,
                DetectorKind::GeigerCounter,
            ]
            .into_iter()
            .filter(|&k| nuclear_bench.is_installed(k))
            .collect();
            json!({
                "elapsed_s": lab.state().elapsed_s,
                "detectors": detectors,
                "samples": nuclear_bench.sample_names().map(named).collect::<Vec<_>>(),
                "batches": batches_view(file, lab),
                "fit": fit_view(file, lab),
                "exposure": exposure_view(file, lab),
            })
        }
    };
    json!({"ok": true, "bench": bench, "claim": file.claim})
}

fn work_action(steps: &[Step]) -> &'static str {
    steps
        .iter()
        .map(|step| match step {
            Step::Install { .. } => "nuc_install",
            Step::Receive { .. } => "nuc_receive",
            Step::Separate { .. } => "nuc_separate",
            Step::Measure { .. } => "nuc_measure",
            Step::Background { .. } => "nuc_background",
            Step::Wait { .. } => "nuc_wait",
            Step::Fit { .. } => "nuc_fit",
        })
        .next()
        .unwrap_or("nuc_wait")
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    if input.len() > 64 * 1024 {
        return Err(invalid());
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| invalid())?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(invalid());
    }
    Ok(steps)
}

fn work_on(mut file: BenchFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live = None;
    lab_of(&mut file, &mut live)?;
    let start = self::steps(&file).len();
    let batch = file.works.len();
    let action = work_action(steps);
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        let end = self::steps(&file).len();
        match file.works.get_mut(batch) {
            Some(work) => work.end = end,
            None => file.works.push(WorkBatch {
                start,
                end,
                action: action.to_string(),
            }),
        }
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

fn restore(input: &str) -> Result<(BenchFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("bench archive too large".to_string().into());
    }
    let file: BenchFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid bench archive".to_string().into());
    }
    let lab = file
        .experiment
        .as_ref()
        .map(Lab::replay)
        .transpose()
        .map_err(reason)?;
    Ok((file, lab))
}

type Work = crate::background::Background<Result<(String, Vec<String>), Fail>>;

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct NuclearSession {
    file: BenchFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for NuclearSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: BenchFile::default(),
            live_lab: None,
            work: None,
            base,
        }
    }
}

impl NuclearSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn state_value(&self) -> Value {
        public_state(&self.file, self.live_lab.as_ref())
    }
}

#[godot_api]
impl NuclearSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    #[func]
    fn work_now(&mut self, steps_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let steps = parse_steps(&steps_json.to_string())?;
            let (before, stages) = work_on(self.file.clone(), &steps)?;
            Ok(json!({"ok": true, "before": before, "stages": stages}))
        })())
    }

    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, _days: i64) -> VarDictionary {
        if self.work.is_some() {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into(),
            )));
        }
        let steps = (|| {
            if action != "steps" {
                return Err(invalid());
            }
            self.ensure()?;
            let args = crate::background::Arguments::read(&args)?;
            parse_steps(&args.text(0)?)
        })();
        let steps = match steps {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let file = self.file.clone();
        match Work::spawn("panel", move || work_on(file, &steps)) {
            Ok(work) => {
                self.work = Some(work);
                dictionary(json!({"ok": true}))
            }
            Err(e) => respond(Err(Fail::Other(e))),
        }
    }

    #[func]
    fn poll_work(&mut self) -> VarDictionary {
        let Some(work) = self.work.as_mut() else {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_WORKER_MISSING").into(),
            )));
        };
        match work.poll() {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                self.work = None;
                respond(result.map_err(Fail::Other).and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| invalid())?;
            self.file.claim = (id > 0).then_some(id);
            Ok(self.state_value())
        })())
    }

    #[func]
    fn export_json(&self) -> GString {
        GString::from(&serde_json::to_string(&self.file).unwrap_or_default())
    }

    #[func]
    fn restore_json(
        &mut self,
        input: GString,
        _notebook: Gd<crate::notebook_session::NotebookSession>,
    ) -> VarDictionary {
        respond(restore(&input.to_string()).map(|(file, lab)| {
            self.file = file;
            self.live_lab = lab;
            self.state_value()
        }))
    }
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Key(code, detail)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "nuclear",
                "code": code,
                "detail": detail,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("radiation bench diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "Nuclear",
                    "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
                }
            }))
        }
    }
}

fn dictionary(value: Value) -> VarDictionary {
    crate::lab_session::dictionary(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worked(file: BenchFile, value: Value) -> Result<BenchFile, Fail> {
        let steps = parse_steps(&value.to_string())?;
        let (_, stages) = work_on(file, &steps)?;
        serde_json::from_str(stages.last().expect("a stage"))
            .map_err(|e| Fail::Other(e.to_string()))
    }

    fn count(sample: &str, seconds: f64) -> Value {
        json!({"kind": "measure", "instrument": "geiger_counter", "sample": sample,
               "seconds": seconds, "gap_cm": 0.5, "voltage_v": 300.0})
    }

    fn view(file: &BenchFile) -> Value {
        let (_, lab) = restore(&serde_json::to_string(file).unwrap()).unwrap();
        public_state(file, lab.as_ref())
    }

    #[test]
    fn separation_decay_fit_and_exposure_without_truths() {
        let mut file = worked(
            BenchFile::default(),
            json!([
                {"kind": "install", "instrument": "geiger_counter"},
                {"kind": "receive", "stock": "thorium", "mol": 1e-3, "age_years": 100.0},
                {"kind": "background", "instrument": "geiger_counter", "seconds": 600.0,
                 "gap_cm": 0.5, "voltage_v": 300.0},
                {"kind": "separate", "sample": "nuc-thorium-1", "precipitate": ["Th", "Ac"]},
                {"kind": "wait", "days": 3.0},
            ]),
        )
        .expect("the work runs");
        for _ in 0..8 {
            file = worked(
                file,
                json!([count("nuc-liquid-1", 600.0), {"kind": "wait", "days": 3.0}]),
            )
            .expect("a count");
        }
        file = worked(
            file,
            json!([{"kind": "fit", "instrument": "geiger_counter", "sample": "nuc-liquid-1",
                    "with_floor": true}]),
        )
        .expect("a fit");
        let v = view(&file);
        assert_eq!(v["bench"]["fit"]["reading"]["unit"], "second");
        let days = v["bench"]["fit"]["reading"]["value"].as_f64().unwrap() / DAY_S;
        assert!((3.0..4.4).contains(&days), "{days}");
        let measured = &v["bench"]["batches"][1]["steps"][0];
        assert!(measured["counts"].as_f64().unwrap() > 0.0);
        assert!(measured["net"].is_number());
        let entries = v["bench"]["exposure"]["entries"].as_array().unwrap();
        assert_eq!(entries[0]["worker"], "experimenter");
        // Nine handlings: the separation and eight counts.
        assert_eq!(file.exposure.entries().len(), 9);
        let text = v.to_string();
        assert!(!text.contains("unmodelled") && !text.contains("\"Ra"));
    }

    #[test]
    fn refusals_leave_as_keys_and_the_bench_is_unchanged() {
        let file = worked(
            BenchFile::default(),
            json!([{"kind": "receive", "stock": "uranium", "mol": 1e-5, "age_years": 1e7}]),
        )
        .expect("a sample");
        let error = worked(file.clone(), json!([count("nuc-uranium-1", 60.0)]))
            .expect_err("no detector yet");
        assert!(
            matches!(&error, Fail::Key(k, _) if k == "measure.not_equipped"),
            "{error:?}"
        );
        let error = worked(
            file.clone(),
            json!([{"kind": "receive", "stock": "uranium", "mol": -1.0, "age_years": 0.0}]),
        )
        .expect_err("a negative amount");
        assert!(
            matches!(&error, Fail::Key(k, Some(d)) if k == "measure.out_of_range" && d == "sample_amount"),
            "{error:?}"
        );
        let error = worked(
            file.clone(),
            json!([{"kind": "fit", "instrument": "geiger_counter", "sample": "nuc-uranium-1"}]),
        )
        .expect_err("no readings");
        assert!(matches!(&error, Fail::Key(k, _) if k == "measure.insufficient_data"));
        assert!(file.exposure.entries().is_empty());
    }
}
