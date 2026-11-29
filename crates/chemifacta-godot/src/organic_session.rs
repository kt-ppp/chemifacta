//! ORG1c boundary of the organic bench (the screen is ORG1e): pour spirits
//! into a flask; distil retort coal tar into cuts; distil ethanol and water
//! by head temperature; boil at total reflux and take a head sample; take a
//! spirit's strength; work out the still's stages from two readings; look at
//! and weigh lots (docs/core/ORG1c.md).
//!
//! Returns numbers, codes, container IDs, ledger material records and what
//! is seen or read, never a lot's composition or a backend result. The
//! complete laboratory record stays in this backend archive and is
//! replay-validated on restore. Experiments are requested as research work
//! (RT1): `work_now` / `start_work` run a list of steps on a replay copy
//! and return exports before and after each step.
use chemifacta_core::organic_still::{
    binary::{BinaryStillSettings, RefluxSettings, StillKind},
    data,
    tar::{self, TarStillSettings},
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, RecordedStep,
    organic::{self, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::OnceLock;

/// Kelvin at 0 ℃.
const CELSIUS_ZERO_K: f64 = 273.15;
/// The bench works open to the air.
const ATMOSPHERE_PA: f64 = 101_325.0;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OrganicFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// The research notebook's claim the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
}

/// One step of the organic panel's work (the screen sends a JSON array).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// 「量る」 `grams` of a lot into the newest flask (`new_flask`: another).
    Pour {
        from: String,
        grams: f64,
        #[serde(default)]
        new_flask: bool,
    },
    /// 「分留する」 coal tar (`source` or the bench's retort tar).
    DistillTar {
        #[serde(default)]
        source: Option<String>,
        grams: f64,
        cuts_c: Vec<f64>,
    },
    /// 「分留する」 a spirit (`charge` or the newest flask).
    DistillSpirit {
        #[serde(default)]
        charge: Option<String>,
        still: String,
        cuts_c: Vec<f64>,
    },
    /// 「全還流して留出液を取る」.
    RefluxSample {
        #[serde(default)]
        charge: Option<String>,
        still: String,
        grams: f64,
        reflux_minutes: f64,
    },
    /// 「比重で濃さを測る」 (`lot` or the newest flask).
    Strength {
        #[serde(default)]
        lot: Option<String>,
    },
    /// The still's stages from two strength readings (mass fractions).
    Stages {
        pot_fraction: f64,
        distillate_fraction: f64,
    },
    /// 「観察する」.
    Observe {
        #[serde(default)]
        lot: Option<String>,
    },
    /// 「量る」 a whole lot on the balance.
    WeighLot { lot: String },
}

/// A refusal the screen words (`code`), or an internal problem.
#[derive(Debug)]
enum Fail {
    Code(&'static str),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

type Work = crate::background::Background<Result<(String, Vec<String>), Fail>>;

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct OrganicSession {
    file: OrganicFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for OrganicSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: OrganicFile::default(),
            live_lab: None,
            work: None,
            estimates: crate::background::Tickets::default(),
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn elements() -> &'static chemifacta_core::element::ElementTable {
    static E: OnceLock<chemifacta_core::element::ElementTable> = OnceLock::new();
    E.get_or_init(|| chemifacta_core::element::ElementTable::builtin().expect("element table"))
}

/// The screen's code of an organic bench refusal (`None`: an internal
/// problem).
pub(crate) fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&[
            "requested mass exceeds the lot",
            "charge exceeds the tar",
            "container does not exist",
        ]) {
            "short"
        } else if has(&["no high-temperature coal tar"]) {
            "no_tar"
        } else if has(&["not a measured boundary"]) {
            "tar_cut"
        } else if has(&[
            "less of an element than the identified",
            "smaller than its identified",
        ]) {
            "tar_composition"
        } else if has(&["charge outside the bench still"]) {
            "charge"
        } else if has(&["cut temperature outside the still's range"]) {
            "cut_range"
        } else if has(&["cut temperatures must rise", "choose at least one cut"]) {
            "cut_order"
        } else if has(&["ethanol and water only", "only spirits are mixed"]) {
            "not_spirit"
        } else if has(&["above 96 %"]) {
            "above_azeotrope"
        } else if has(&["sample must be a small share"]) {
            "sample"
        } else if has(&["reflux time outside"]) {
            "reflux_time"
        } else if has(&["a reflux check needs a spirit"]) {
            "no_alcohol"
        } else if has(&["no richer than the pot"]) {
            "not_richer"
        } else if has(&["richer than any still"]) {
            "too_rich"
        } else if has(&["too close to the edge"]) {
            "strength_edge"
        } else if has(&["nothing to observe"]) {
            "nothing_to_see"
        } else if has(&[
            "is not empty",
            "another container",
            "different receivers",
            "pour the holdup",
        ]) {
            "occupied"
        } else {
            return None;
        },
    )
}

fn classify(error: LabError) -> Fail {
    match refusal(&error) {
        Some(code) => Fail::Code(code),
        None => Fail::Other(error.to_string()),
    }
}

fn still_kind(code: &str) -> Result<StillKind, Fail> {
    match code {
        "retort" => Ok(StillKind::SimpleRetort),
        "column" => Ok(StillKind::FractionatingColumn),
        _ => Err(Fail::Code("input")),
    }
}

fn steps(file: &OrganicFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// A new container `organic-<tag>-<n>` (`n`: 1-based step index).
fn new_id(file: &OrganicFile, tag: &str) -> String {
    format!("organic-{tag}-{}", steps(file).len() + 1)
}

/// The container's role: standard stocks by name, else `<tag>` in
/// `organic-<tag>-<n>`.
fn tag_of(id: &str) -> &str {
    match id {
        organic::TAR => "retort_tar",
        organic::ETHANOL => "ethanol",
        organic::WATER => "water",
        organic::HOLDUP => "holdup",
        _ => id
            .strip_prefix("organic-")
            .and_then(|rest| rest.split('-').next())
            .unwrap_or("received"),
    }
}

/// The step that made a container (0: a stock).
fn made_in(id: &str) -> usize {
    id.split('-')
        .find_map(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

/// The newest container among the organic lots with one of `tags`.
fn newest(lab: &Lab, tags: &[&str]) -> Option<String> {
    lab.state()
        .organic_lots
        .keys()
        .filter(|id| tags.contains(&tag_of(id)))
        .max_by_key(|id| (made_in(id), (*id).clone()))
        .cloned()
}

fn reading(m: &Measurement) -> Value {
    json!({
        "value": m.value,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
    })
}

fn found(s: &RecordedStep, vessel: &str, instrument: &str) -> Value {
    s.result
        .measurements
        .iter()
        .find(|m| m.vessel == vessel && m.instrument == instrument)
        .map_or(Value::Null, reading)
}

fn celsius(kelvin: f64) -> f64 {
    // Boundaries entered in whole or tenth degrees come back as entered.
    ((kelvin - CELSIUS_ZERO_K) * 1e9).round() / 1e9
}

fn cut_views(s: &RecordedStep, receivers: &[String], uppers_k: &[f64], lab: &Lab) -> Vec<Value> {
    receivers
        .iter()
        .zip(uppers_k)
        .enumerate()
        .map(|(i, (id, upper))| {
            let balance = found(s, id, organic::BALANCE);
            json!({
                "id": id,
                "lower_c": i.checked_sub(1).map(|j| celsius(uppers_k[j])),
                "upper_c": celsius(*upper),
                // Nothing came over in this window: no reading.
                "empty": balance.is_null(),
                "balance": balance,
                "present": lab.state().organic_lots.contains_key(id),
            })
        })
        .collect()
}

/// The last distillation: its receivers and residue with the balance and
/// thermometer readings.
fn run_view(file: &OrganicFile, lab: &Lab) -> Value {
    for s in steps(file).iter().rev() {
        match &s.operation {
            Operation::DistillCoalTar {
                receivers,
                residue,
                settings,
                ..
            } => {
                return json!({
                    "kind": "tar",
                    "cuts": cut_views(s, receivers, &settings.cut_temperatures_k, lab),
                    "residue": {"id": residue, "balance": found(s, residue, organic::BALANCE)},
                    "first_drop": Value::Null,
                    "seconds": s.result.time_s,
                });
            }
            Operation::DistillSpirit {
                receivers,
                residue,
                settings,
                ..
            } => {
                let first = s
                    .result
                    .measurements
                    .iter()
                    .find(|m| m.instrument == organic::THERMOMETER)
                    .map_or(Value::Null, reading);
                return json!({
                    "kind": "spirit",
                    "still": match settings.still {
                        StillKind::SimpleRetort => "retort",
                        StillKind::FractionatingColumn => "column",
                    },
                    "cuts": cut_views(s, receivers, &settings.cut_temperatures_k, lab),
                    "residue": {"id": residue, "balance": found(s, residue, organic::BALANCE)},
                    "first_drop": first,
                    "seconds": s.result.time_s,
                });
            }
            _ => {}
        }
    }
    Value::Null
}

fn reflux_view(file: &OrganicFile) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::SampleAtTotalReflux { charge, sample, .. } = &s.operation {
            return json!({
                "charge": charge,
                "sample": sample,
                "head": found(s, sample, organic::THERMOMETER),
                "balance": found(s, sample, organic::BALANCE),
            });
        }
    }
    Value::Null
}

/// Every strength reading, newest last (the screen compares them).
fn strengths_view(file: &OrganicFile) -> Vec<Value> {
    steps(file)
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match &s.operation {
            Operation::MeasureSpiritStrength { lot } => Some(json!({
                "step": i + 1,
                "id": lot,
                "tag": tag_of(lot),
                "reading": found(s, lot, organic::HYDROMETER),
            })),
            _ => None,
        })
        .collect()
}

fn stages_view(file: &OrganicFile) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::CalculateStillStages {
            pot_fraction,
            distillate_fraction,
        } = &s.operation
        {
            return json!({
                "pot_fraction": pot_fraction,
                "distillate_fraction": distillate_fraction,
                "reading": found(s, organic::CALCULATION, organic::STAGES),
            });
        }
    }
    Value::Null
}

fn seen_view(file: &OrganicFile) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::ObserveOrganic { lot } = &s.operation
            && let Some(o) = s.result.observations.first()
            && let ObservationKind::Organic(view) = &o.kind
        {
            return json!({"id": lot, "tag": tag_of(lot), "kind": view});
        }
    }
    Value::Null
}

fn weighed_view(file: &OrganicFile) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::WeighLot { lot, .. } = &s.operation
            && let Some(m) = s.result.measurements.first()
        {
            return json!({"id": lot, "tag": tag_of(lot), "reading": reading(m)});
        }
    }
    Value::Null
}

/// Containers: organic lots and retort tar vessels (with the tar they hold).
fn lots_view(lab: &Lab) -> (Vec<Value>, Vec<Value>) {
    let ledger = chemifacta_core::ledger::Ledger::builtin().ok();
    let organic_lots = lab
        .state()
        .organic_lots
        .iter()
        .map(|(id, lot)| {
            let kg = ledger
                .as_ref()
                .and_then(|l| lot.mass_kg(l, elements()).ok());
            json!({"id": id, "tag": tag_of(id), "kg": kg, "material": lot.material})
        })
        .collect();
    let tars = lab
        .state()
        .lots
        .iter()
        .filter(|(_, lot)| tar::tar_mass_kg(lot) > 0.0)
        .map(|(id, lot)| {
            json!({
                "id": id,
                "tag": tag_of(id),
                "tar_kg": tar::tar_mass_kg(lot),
                "material": lot.material,
            })
        })
        .collect();
    (organic_lots, tars)
}

fn limits() -> Value {
    let measured: Vec<f64> = tar::measured_cut_temperatures_k()
        .unwrap_or_default()
        .into_iter()
        .map(celsius)
        .collect();
    match data::settings() {
        Ok(s) => json!({
            "tar_cuts_c": measured,
            "spirit_low_c": celsius(s.binary.minimum_cut_temperature_k),
            "spirit_high_c": celsius(s.binary.maximum_cut_temperature_k),
            "tar_charge_g": [s.tar.minimum_charge_kg * 1e3, s.tar.maximum_charge_kg * 1e3],
            "spirit_charge_g": [s.binary.minimum_charge_kg * 1e3, s.binary.maximum_charge_kg * 1e3],
            "sample_fraction": s.reflux.maximum_sample_fraction,
            "reflux_minutes": [s.reflux.minimum_reflux_s / 60.0, s.reflux.maximum_reflux_s / 60.0],
        }),
        Err(_) => Value::Null,
    }
}

fn public_state(file: &OrganicFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => {
            let (lots, tars) = lots_view(lab);
            json!({
                "elapsed_s": lab.state().elapsed_s,
                "lots": lots,
                "tars": tars,
                "flask": newest(lab, &["flask"]),
                "run": run_view(file, lab),
                "reflux": reflux_view(file),
                "strengths": strengths_view(file),
                "stages": stages_view(file),
                "seen": seen_view(file),
                "weighed": weighed_view(file),
            })
        }
    };
    json!({"ok": true, "bench": bench, "limits": limits(), "claim": file.claim})
}

fn lab_of<'a>(file: &mut OrganicFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = organic::organic_lab(serial).map_err(reason)?;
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

fn execute(file: &mut OrganicFile, live: &mut Option<Lab>, op: Operation) -> Result<(), Fail> {
    let lab = lab_of(file, live)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    Ok(())
}

/// The operation a step asks for on the bench as it is now.
fn operation(file: &OrganicFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    let finite = |v: &f64| v.is_finite();
    let chosen = |id: &Option<String>| id.clone().filter(|s| !s.is_empty());
    let kelvin = |cuts: &[f64]| -> Result<Vec<f64>, Fail> {
        if cuts.is_empty() {
            return Err(Fail::Code("cut_order"));
        }
        if cuts.len() > 8 || !cuts.iter().all(finite) {
            return Err(Fail::Code("input"));
        }
        Ok(cuts.iter().map(|c| c + CELSIUS_ZERO_K).collect())
    };
    let receivers = |n: usize| -> Vec<String> {
        (1..=n)
            .map(|k| format!("{}-{k}", new_id(file, "cut")))
            .collect()
    };
    let flask = || newest(lab, &["flask"]).ok_or(Fail::Code("short"));
    Ok(match step {
        Step::Pour {
            from,
            grams,
            new_flask,
        } => {
            if !(grams.is_finite() && *grams > 0.0) {
                return Err(Fail::Code("input"));
            }
            let to = match newest(lab, &["flask"]) {
                Some(id) if !*new_flask && id != *from => id,
                _ => new_id(file, "flask"),
            };
            Operation::PourOrganic {
                from: from.clone(),
                to,
                mass_kg: grams * 1e-3,
            }
        }
        Step::DistillTar {
            source,
            grams,
            cuts_c,
        } => {
            if !(grams.is_finite() && *grams > 0.0) {
                return Err(Fail::Code("input"));
            }
            let cut_temperatures_k = kelvin(cuts_c)?;
            Operation::DistillCoalTar {
                source: chosen(source).unwrap_or_else(|| organic::TAR.into()),
                charge_kg: grams * 1e-3,
                receivers: receivers(cut_temperatures_k.len()),
                residue: new_id(file, "residue"),
                settings: TarStillSettings {
                    cut_temperatures_k,
                    pressure_pa: ATMOSPHERE_PA,
                },
            }
        }
        Step::DistillSpirit {
            charge,
            still,
            cuts_c,
        } => {
            let cut_temperatures_k = kelvin(cuts_c)?;
            Operation::DistillSpirit {
                charge: match chosen(charge) {
                    Some(id) => id,
                    None => flask()?,
                },
                receivers: receivers(cut_temperatures_k.len()),
                residue: new_id(file, "residue"),
                settings: BinaryStillSettings {
                    still: still_kind(still)?,
                    cut_temperatures_k,
                    pressure_pa: ATMOSPHERE_PA,
                },
            }
        }
        Step::RefluxSample {
            charge,
            still,
            grams,
            reflux_minutes,
        } => {
            if !(grams.is_finite() && reflux_minutes.is_finite()) {
                return Err(Fail::Code("input"));
            }
            Operation::SampleAtTotalReflux {
                charge: match chosen(charge) {
                    Some(id) => id,
                    None => flask()?,
                },
                sample: new_id(file, "sample"),
                settings: RefluxSettings {
                    still: still_kind(still)?,
                    sample_kg: grams * 1e-3,
                    reflux_s: reflux_minutes * 60.0,
                    pressure_pa: ATMOSPHERE_PA,
                },
            }
        }
        Step::Strength { lot } => Operation::MeasureSpiritStrength {
            lot: match chosen(lot) {
                Some(id) => id,
                None => flask()?,
            },
        },
        Step::Stages {
            pot_fraction,
            distillate_fraction,
        } => {
            if !(pot_fraction.is_finite() && distillate_fraction.is_finite()) {
                return Err(Fail::Code("input"));
            }
            Operation::CalculateStillStages {
                pot_fraction: *pot_fraction,
                distillate_fraction: *distillate_fraction,
            }
        }
        Step::Observe { lot } => Operation::ObserveOrganic {
            lot: chosen(lot)
                .or_else(|| newest(lab, &["cut", "residue", "sample", "flask"]))
                .unwrap_or_else(|| organic::TAR.into()),
        },
        Step::WeighLot { lot } => Operation::WeighLot {
            lot: lot.clone(),
            instrument: organic::BALANCE.into(),
        },
    })
}

fn run_step(file: &mut OrganicFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    lab_of(file, live)?;
    let lab = live
        .as_ref()
        .ok_or_else(|| Fail::Other("no active laboratory".to_string()))?;
    let op = operation(file, lab, step)?;
    execute(file, live, op)
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    let refused = || Fail::Code("input");
    if input.len() > 64 * 1024 {
        return Err(refused());
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| refused())?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(refused());
    }
    Ok(steps)
}

fn work_on(mut file: OrganicFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live = None;
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

impl OrganicSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn state_value(&self) -> Value {
        public_state(&self.file, self.live_lab.as_ref())
    }

    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.live_lab = lab;
        self.file = file;
        Ok(self.state_value())
    }
}

#[godot_api]
impl OrganicSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the standard organic bench.
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// Time one step needs on the bench as it is, s, without running it.
    #[func]
    fn step_seconds(&mut self, step_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let step: Step =
                serde_json::from_str(&step_json.to_string()).map_err(|_| Fail::Code("input"))?;
            let lab = self
                .live_lab
                .as_ref()
                .ok_or_else(|| Fail::Other("no active laboratory".to_string()))?;
            let op = operation(&self.file, lab, &step)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(lab.state(), &op)}))
        })())
    }

    /// RT1: carry out `steps_json` on a replay copy of the bench.
    #[func]
    fn work_now(&mut self, steps_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let steps = parse_steps(&steps_json.to_string())?;
            let (before, stages) = work_on(self.file.clone(), &steps)?;
            Ok(json!({"ok": true, "before": before, "stages": stages}))
        })())
    }

    /// UI3: `work_now` off the main thread (`action` is `steps`).
    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, _days: i64) -> VarDictionary {
        if self.work.is_some() {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into(),
            )));
        }
        let steps = (|| {
            if action != "steps" {
                return Err(Fail::Code("input"));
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

    /// UI3: `work_now` for an estimate, off the main thread.
    #[func]
    fn start_estimate(&mut self, steps_json: GString) -> VarDictionary {
        let steps = match self
            .ensure()
            .and_then(|()| parse_steps(&steps_json.to_string()))
        {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let file = self.file.clone();
        match Work::spawn("estimate", move || work_on(file, &steps)) {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.estimates.insert(work)})),
            Err(e) => respond(Err(Fail::Other(e))),
        }
    }

    #[func]
    fn poll_estimate(&mut self, ticket: i64) -> VarDictionary {
        match self.estimates.poll(ticket) {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                respond(result.map_err(Fail::Other).and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    #[func]
    fn discard_estimate(&mut self, ticket: i64) {
        self.estimates.discard(ticket);
    }

    /// The notebook claim the 「研究ノート」 column works on (`0`: none).
    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| Fail::Code("input"))?;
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
        respond(self.restore(&input.to_string()))
    }
}

/// Read an archive: the record is replayed step by step.
fn restore(input: &str) -> Result<(OrganicFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("organic archive too large".to_string().into());
    }
    let file: OrganicFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid organic archive".to_string().into());
    }
    let lab = file
        .experiment
        .as_ref()
        .map(Lab::replay)
        .transpose()
        .map_err(reason)?;
    Ok((file, lab))
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(code)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "organic",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("ORG1c diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "Organic",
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

    fn steps_of(value: Value) -> Vec<Step> {
        parse_steps(&value.to_string()).unwrap()
    }

    fn worked(file: OrganicFile, value: Value) -> OrganicFile {
        let (_, stages) = work_on(file, &steps_of(value)).unwrap();
        serde_json::from_str(stages.last().unwrap()).unwrap()
    }

    fn live_of(file: &OrganicFile) -> Option<Lab> {
        file.experiment.as_ref().map(|r| Lab::replay(r).unwrap())
    }

    fn state(file: &OrganicFile) -> Value {
        let live = live_of(file);
        public_state(file, live.as_ref())
    }

    fn refused(file: &OrganicFile, value: Value) -> &'static str {
        let before = serde_json::to_string(file).unwrap();
        match work_on(file.clone(), &steps_of(value.clone())) {
            Err(Fail::Code(code)) => {
                assert_eq!(serde_json::to_string(file).unwrap(), before);
                code
            }
            Err(Fail::Other(m)) => panic!("internal error: {m}"),
            Ok(_) => panic!("unexpectedly succeeded: {value}"),
        }
    }

    fn open_file() -> OrganicFile {
        let mut file = OrganicFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        file
    }

    #[test]
    fn organic_work_cuts_calibration_refusals_and_restore() {
        let file = open_file();
        let st = state(&file);
        assert_eq!(
            st["limits"]["tar_cuts_c"],
            json!([170.0, 230.0, 270.0, 360.0])
        );
        assert!(st["bench"]["tars"][0]["tar_kg"].as_f64().unwrap() > 1.5);

        for (value, code) in [
            (
                json!([{"kind": "distill_tar", "grams": 500.0, "cuts_c": [200.0]}]),
                "tar_cut",
            ),
            (
                json!([{"kind": "distill_tar", "grams": 500.0, "cuts_c": [230.0, 170.0]}]),
                "cut_order",
            ),
            (
                json!([{"kind": "distill_tar", "grams": 5e5, "cuts_c": [170.0]}]),
                "short",
            ),
            (
                json!([{"kind": "distill_tar", "source": "organic-ethanol", "grams": 500.0, "cuts_c": [170.0]}]),
                "short",
            ),
            (
                json!([{"kind": "distill_spirit", "charge": "organic-water", "still": "retort", "cuts_c": [101.0]}]),
                "cut_range",
            ),
            (
                json!([{"kind": "distill_spirit", "charge": "organic-ethanol", "still": "retort", "cuts_c": [90.0]}]),
                "above_azeotrope",
            ),
            (
                json!([{"kind": "distill_spirit", "still": "retort", "cuts_c": [90.0]}]),
                "short",
            ),
            (
                json!([{"kind": "reflux_sample", "charge": "organic-water", "still": "retort", "grams": 10.0, "reflux_minutes": 30.0}]),
                "no_alcohol",
            ),
            (
                json!([{"kind": "reflux_sample", "charge": "organic-water", "still": "pot", "grams": 10.0, "reflux_minutes": 30.0}]),
                "input",
            ),
            (
                json!([{"kind": "stages", "pot_fraction": 0.3, "distillate_fraction": 0.2}]),
                "not_richer",
            ),
        ] {
            assert_eq!(refused(&file, value.clone()), code, "{value}");
        }

        // Tar into the four works cuts, then look at the first.
        let file = worked(
            file,
            json!([
                {"kind": "distill_tar", "grams": 1500.0, "cuts_c": [170.0, 230.0, 270.0, 360.0]},
                {"kind": "observe", "lot": "organic-cut-1-1"}
            ]),
        );
        let st = state(&file);
        let run = &st["bench"]["run"];
        assert_eq!(run["kind"], "tar");
        assert_eq!(run["cuts"].as_array().unwrap().len(), 4);
        assert_eq!(run["cuts"][0]["lower_c"], Value::Null);
        assert_eq!(run["cuts"][1]["lower_c"], json!(170.0));
        assert!(run["cuts"][0]["balance"]["value"].as_f64().unwrap() > 0.02);
        assert_eq!(st["bench"]["seen"]["kind"]["appearance"], "tar_oil");
        assert_eq!(st["bench"]["seen"]["kind"]["floats_on_water"], true);

        // A 5 % wash, measured, calibrated at total reflux and distilled.
        let file = worked(
            file,
            json!([
                {"kind": "pour", "from": organic::ETHANOL, "grams": 50.0},
                {"kind": "pour", "from": organic::WATER, "grams": 950.0},
                {"kind": "strength"},
                {"kind": "reflux_sample", "still": "column", "grams": 10.0, "reflux_minutes": 30.0}
            ]),
        );
        let st = state(&file);
        let sample = st["bench"]["reflux"]["sample"].as_str().unwrap().to_owned();
        let file = worked(file, json!([{"kind": "strength", "lot": sample}]));
        let st = state(&file);
        let readings = st["bench"]["strengths"].as_array().unwrap();
        let pot = readings[0]["reading"]["value"].as_f64().unwrap();
        let head = readings[1]["reading"]["value"].as_f64().unwrap();
        let file = worked(
            file,
            json!([
                {"kind": "stages", "pot_fraction": pot, "distillate_fraction": head},
                {"kind": "distill_spirit", "still": "column", "cuts_c": [82.0, 95.0]}
            ]),
        );
        let st = state(&file);
        let n = st["bench"]["stages"]["reading"]["value"].as_f64().unwrap();
        assert!((n - 3.0).abs() < 0.8, "{n}");
        let run = &st["bench"]["run"];
        assert_eq!(run["still"], "column");
        assert!(run["first_drop"]["value"].as_f64().unwrap() > 350.0);

        // No compositions on the screen.
        let text = st.to_string();
        for secret in [
            "substance.benzene",
            "substance.toluene",
            "substance.phenol",
            "substance.naphthalene",
            "substance.anthracene",
            "unidentified",
            "element_mol",
            "\"mol\"",
        ] {
            assert!(!text.contains(secret), "{secret} in {text}");
        }

        // Round-trip save and replay restore; a step's time is known first.
        let exported = serde_json::to_string(&file).unwrap();
        let (back, restored) = restore(&exported).unwrap();
        assert_eq!(back.serial, file.serial);
        let lab = restored.unwrap();
        assert_eq!(lab.state(), live_of(&file).unwrap().state());
        let step: Step = serde_json::from_value(
            json!({"kind": "distill_tar", "grams": 200.0, "cuts_c": [230.0]}),
        )
        .unwrap();
        let op = operation(&back, &lab, &step).unwrap();
        assert!(operation_seconds(lab.state(), &op).unwrap() > 900.0);
    }
}
