//! ORG1c/ORG1e boundary of the organic bench (screen 「有機の実験」): pour
//! spirits into a flask; distil retort coal tar into cuts; distil ethanol and
//! water by head temperature; boil at total reflux and take a head sample;
//! take a spirit's strength by its specific gravity; work out the still's
//! stages from the latest reflux's two readings; look at containers. Results
//! come grouped by work, the newest three (docs/core/ORG1c.md,
//! docs/godot/ORG1e.md).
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
    Calibration, ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation,
    RecordedStep, Warning,
    organic::{self, OrganicEvaluation, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

/// Kelvin at 0 ℃.
const CELSIUS_ZERO_K: f64 = 273.15;
/// The bench works open to the air.
const ATMOSPHERE_PA: f64 = 101_325.0;
/// Receivers one run may fill.
const MAXIMUM_CUTS: usize = 8;
/// Works whose results the screen shows.
const MAXIMUM_SHOWN_BATCHES: usize = 3;

/// One delivered or immediate work: the record's steps `start..end` and its
/// name's key (the screen shows the newest three, each under its heading).
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OrganicFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// The research notebook's claim the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
}

/// One step of the organic panel's work (the screen sends a JSON array).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// 「量る」 `grams` of a lot into the flask (a new one when the bench has
    /// none).
    Pour { from: String, grams: f64 },
    /// 「分留する」 coal tar (`source` or the bench's retort tar).
    DistillTar {
        #[serde(default)]
        source: Option<String>,
        still: String,
        grams: f64,
        cuts_c: Vec<f64>,
    },
    /// 「分留する」 a spirit (`charge` or the flask).
    DistillSpirit {
        #[serde(default)]
        charge: Option<String>,
        still: String,
        cuts_c: Vec<f64>,
    },
    /// 「全還流して少し取る」 from the flask (or `charge`).
    RefluxSample {
        #[serde(default)]
        charge: Option<String>,
        still: String,
        grams: f64,
        reflux_minutes: f64,
    },
    /// 「比重で濃さを測る」: a container, or `auto:flask` / `auto:sample`
    /// (the newest, also one made earlier in the same work).
    Strength { target: String },
    /// 「段数を計算する」 from the gravity readings of the latest total
    /// reflux: its flask before it and its sample after it.
    Stages,
    /// 「観察する」: a container, or `auto:flask` / `auto:sample`.
    Observe { target: String },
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
        } else if has(&["too close to the edge", "gravity reading outside the table"]) {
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

/// TXT1: the receivers or still residues made by every distillation so far
/// (a receiver that took nothing and an emptied vessel count too).
fn made_by_stills(file: &OrganicFile, tag: &str) -> usize {
    steps(file)
        .iter()
        .map(|s| match &s.operation {
            Operation::DistillCoalTar { receivers, .. }
            | Operation::DistillSpirit { receivers, .. } => {
                if tag == "cut" {
                    receivers.len()
                } else {
                    1
                }
            }
            _ => 0,
        })
        .sum()
}

/// The container's role: standard stocks by name, else `<tag>` in
/// `organic-<tag>-<n>` (receivers, residues, flasks and samples
/// `organic-<tag>-<n>-<k>`).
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

/// The number a receiver, still residue, flask or sample is called by: `k`
/// of `organic-<tag>-<n>-<k>` (none for a residue saved before TXT1).
fn number_of(id: &str) -> Option<u32> {
    if !matches!(tag_of(id), "cut" | "residue" | "flask" | "sample") {
        return None;
    }
    id.strip_prefix("organic-")?.split('-').nth(2)?.parse().ok()
}

/// A new flask or sample. `k` counts the containers of the kind in the order
/// they were made (an emptied one keeps its number), so the screen and the
/// research notebook call them the same.
fn numbered_id(file: &OrganicFile, tag: &str) -> String {
    let made: BTreeSet<&str> = steps(file)
        .iter()
        .filter_map(|s| match &s.operation {
            Operation::PourOrganic { to, .. } => Some(to.as_str()),
            Operation::SampleAtTotalReflux { sample, .. } => Some(sample.as_str()),
            _ => None,
        })
        .filter(|id| tag_of(id) == tag)
        .collect();
    format!("{}-{}", new_id(file, tag), made.len() + 1)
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
        "calibrated": m.calibration == Calibration::Calibrated,
    })
}

fn measured<'a>(s: &'a RecordedStep, vessel: &str, instrument: &str) -> Option<&'a Measurement> {
    s.result
        .measurements
        .iter()
        .find(|m| m.vessel == vessel && m.instrument == instrument)
}

fn found(s: &RecordedStep, vessel: &str, instrument: &str) -> Value {
    measured(s, vessel, instrument).map_or(Value::Null, reading)
}

fn celsius(kelvin: f64) -> f64 {
    // Boundaries entered in whole or tenth degrees come back as entered.
    ((kelvin - CELSIUS_ZERO_K) * 1e9).round() / 1e9
}

fn still_code(still: StillKind) -> &'static str {
    match still {
        StillKind::SimpleRetort => "retort",
        StillKind::FractionatingColumn => "column",
    }
}

fn evaluation(s: &RecordedStep) -> Option<&OrganicEvaluation> {
    s.result.warnings.iter().find_map(|w| match w {
        Warning::Organic(e) => Some(&**e),
        _ => None,
    })
}

/// A distillation: each receiver (its material name and balance reading), the
/// still residue, the burner's heat and, for a spirit, the head thermometer at
/// the first drop.
fn run_view(s: &RecordedStep, receivers: &[String], residue: &str, still: StillKind) -> Value {
    let Some(run) = evaluation(s).and_then(|e| match e {
        OrganicEvaluation::CoalTar { run, .. } | OrganicEvaluation::Spirit { run, .. } => Some(run),
        _ => None,
    }) else {
        return Value::Null;
    };
    let cuts: Vec<Value> = run
        .receivers
        .iter()
        .zip(receivers)
        .enumerate()
        .map(|(i, (cut, id))| {
            json!({
                "id": id,
                "index": i + 1,
                "lower_c": cut.lower_k.map(celsius),
                "upper_c": celsius(cut.upper_k),
                "material": cut.lot.as_ref().map(|l| l.material.clone()),
                // Nothing came over in this window: no reading.
                "empty": cut.lot.is_none(),
                "balance": found(s, id, organic::BALANCE),
            })
        })
        .collect();
    let first_drop = s
        .result
        .measurements
        .iter()
        .find(|m| m.instrument == organic::THERMOMETER)
        .map_or(Value::Null, reading);
    json!({
        "still": still_code(still),
        "cuts": cuts,
        "residue": {
            "id": residue,
            "number": number_of(residue),
            "material": run.residue.as_ref().map(|l| l.material.clone()),
            "balance": found(s, residue, organic::BALANCE),
        },
        "first_drop": first_drop,
        "heat_kj": run.energy.heat_in_j / 1e3,
    })
}

fn material_of(lab: &Lab, id: &str) -> Value {
    lab.state()
        .organic_lots
        .get(id)
        .map(|l| l.material.clone())
        .or_else(|| lab.state().lots.get(id).map(|l| l.material.clone()))
        .map_or(Value::Null, Value::from)
}

/// What one work produced, newest of each kind first (strengths and things
/// seen: one per container).
fn batch_view(slice: &[RecordedStep], lab: &Lab) -> Value {
    let (mut tar, mut spirit, mut reflux, mut stages) =
        (Value::Null, Value::Null, Value::Null, Value::Null);
    let mut strengths: Vec<Value> = Vec::new();
    let mut seen: Vec<Value> = Vec::new();
    let mut pours: Vec<Value> = Vec::new();
    // `at` is the step's place in the work: the screen shows what was done in
    // the order it was done.
    for (at, s) in slice.iter().enumerate().rev() {
        match &s.operation {
            Operation::DistillCoalTar {
                receivers,
                residue,
                settings,
                ..
            } if tar.is_null() => {
                tar = run_view(s, receivers, residue, settings.still);
                tar["at"] = json!(at);
            }
            Operation::DistillSpirit {
                receivers,
                residue,
                settings,
                ..
            } if spirit.is_null() => {
                spirit = run_view(s, receivers, residue, settings.still);
                spirit["at"] = json!(at);
            }
            Operation::SampleAtTotalReflux {
                charge,
                sample,
                settings,
            } if reflux.is_null() => {
                let heat_kj = match evaluation(s) {
                    Some(OrganicEvaluation::Reflux { run, .. }) => {
                        json!(run.energy.heat_in_j / 1e3)
                    }
                    _ => Value::Null,
                };
                reflux = json!({
                    "at": at,
                    "charge": charge,
                    "sample": sample,
                    "number": number_of(sample),
                    "still": still_code(settings.still),
                    "head": found(s, sample, organic::THERMOMETER),
                    "balance": found(s, sample, organic::BALANCE),
                    "heat_kj": heat_kj,
                });
            }
            Operation::MeasureSpiritStrength { lot } => {
                if !strengths.iter().any(|v| v["id"] == json!(lot)) {
                    strengths.push(json!({
                        "at": at,
                        "id": lot,
                        "tag": tag_of(lot),
                        "number": number_of(lot),
                        "material": material_of(lab, lot),
                        "gravity": found(s, lot, organic::HYDROMETER),
                        "fraction": found(s, lot, organic::STRENGTH),
                        "temperature_c": data::density().map(|d| d.temperature_c).ok(),
                    }));
                }
            }
            Operation::CalculateStillStages { .. } if stages.is_null() => {
                stages = found(s, organic::CALCULATION, organic::STAGES);
                if !stages.is_null() {
                    stages["at"] = json!(at);
                }
            }
            Operation::ObserveOrganic { lot } => {
                if !seen.iter().any(|v| v["id"] == json!(lot))
                    && let Some(ObservationKind::Organic(view)) =
                        s.result.observations.first().map(|o| &o.kind)
                {
                    seen.push(json!({
                        "at": at,
                        "id": lot,
                        "tag": tag_of(lot),
                        "number": number_of(lot),
                        "material": material_of(lab, lot),
                        "kind": view,
                    }));
                }
            }
            // The balance weighs what is poured, so every pour is listed
            // with the container it came from.
            Operation::PourOrganic { from, to, .. } => {
                pours.push(json!({
                    "at": at,
                    "id": to,
                    "tag": tag_of(to),
                    "from": {
                        "id": from,
                        "tag": tag_of(from),
                        "number": number_of(from),
                        "material": material_of(lab, from),
                    },
                    "balance": found(s, to, organic::BALANCE),
                }));
            }
            _ => {}
        }
    }
    // Newest last in time order within the work, as the player ran them.
    strengths.reverse();
    seen.reverse();
    pours.reverse();
    json!({
        "tar": tar,
        "spirit": spirit,
        "reflux": reflux,
        "strengths": strengths,
        "stages": stages,
        "seen": seen,
        "pours": pours,
    })
}

/// The newest works' results, newest first.
fn batches_view(file: &OrganicFile, lab: &Lab) -> Vec<Value> {
    let all = steps(file);
    file.works
        .iter()
        .enumerate()
        .rev()
        .take(MAXIMUM_SHOWN_BATCHES)
        .map(|(index, w)| {
            let start = w.start.min(all.len());
            let end = w.end.clamp(start, all.len());
            let mut view = batch_view(&all[start..end], lab);
            view["batch_index"] = json!(index);
            view["batch_count"] = json!(file.works.len());
            view["action"] = json!(w.action);
            view
        })
        .collect()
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
            json!({"id": id, "tag": tag_of(id), "number": number_of(id), "kg": kg, "material": lot.material})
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
                "sample": newest(lab, &["sample"]),
                "batches": batches_view(file, lab),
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

/// A container by ID, or the newest flask / sample (`auto:…`).
fn target(lab: &Lab, id: &str) -> Result<String, Fail> {
    let auto = |tag: &str| newest(lab, &[tag]).ok_or(Fail::Code("short"));
    match id {
        "auto:flask" => auto("flask"),
        "auto:sample" => auto("sample"),
        "" => Err(Fail::Code("short")),
        _ => Ok(id.to_owned()),
    }
}

/// The two gravity readings for the stages: the latest total reflux's flask
/// (read before it, with nothing poured in since) and its sample (read after
/// it). Missing readings are an input the player has still to make.
fn stage_strengths(file: &OrganicFile) -> Result<(f64, f64), Fail> {
    let all = steps(file);
    let (at, charge, sample) = all
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, s)| match &s.operation {
            Operation::SampleAtTotalReflux { charge, sample, .. } => {
                Some((i, charge.as_str(), sample.as_str()))
            }
            _ => None,
        })
        .ok_or(Fail::Code("stage_readings"))?;
    let strength_of =
        |s: &RecordedStep, lot: &str| measured(s, lot, organic::STRENGTH).map(|m| m.value);
    let changed = |s: &RecordedStep, lot: &str| matches!(&s.operation, Operation::PourOrganic { to, .. } if to == lot);
    let pot = all[..at]
        .iter()
        .rev()
        .take_while(|s| !changed(s, charge))
        .find_map(|s| match &s.operation {
            Operation::MeasureSpiritStrength { lot } if lot == charge => strength_of(s, lot),
            _ => None,
        })
        .ok_or(Fail::Code("stage_readings"))?;
    let after = &all[at + 1..];
    let until = after
        .iter()
        .position(|s| changed(s, sample))
        .unwrap_or(after.len());
    let head = after[..until]
        .iter()
        .rev()
        .find_map(|s| match &s.operation {
            Operation::MeasureSpiritStrength { lot } if lot == sample => strength_of(s, lot),
            _ => None,
        })
        .ok_or(Fail::Code("stage_readings"))?;
    Ok((pot, head))
}

/// The operation a step asks for on the bench as it is now.
fn operation(file: &OrganicFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    let finite = |v: &f64| v.is_finite();
    let chosen = |id: &Option<String>| id.clone().filter(|s| !s.is_empty());
    let kelvin = |cuts: &[f64]| -> Result<Vec<f64>, Fail> {
        if cuts.is_empty() {
            return Err(Fail::Code("cut_order"));
        }
        if cuts.len() > MAXIMUM_CUTS || !cuts.iter().all(finite) {
            return Err(Fail::Code("input"));
        }
        Ok(cuts.iter().map(|c| c + CELSIUS_ZERO_K).collect())
    };
    // TXT1: receivers and residues are numbered through every distillation,
    // in the order they were made.
    let receivers = |n: usize| -> Vec<String> {
        let made = made_by_stills(file, "cut");
        (1..=n)
            .map(|k| format!("{}-{}", new_id(file, "cut"), made + k))
            .collect()
    };
    let residue = || {
        format!(
            "{}-{}",
            new_id(file, "residue"),
            made_by_stills(file, "residue") + 1
        )
    };
    let flask = || newest(lab, &["flask"]).ok_or(Fail::Code("short"));
    Ok(match step {
        Step::Pour { from, grams } => {
            if !(grams.is_finite() && *grams > 0.0) {
                return Err(Fail::Code("input"));
            }
            let to = match newest(lab, &["flask"]) {
                Some(id) if id != *from => id,
                _ => numbered_id(file, "flask"),
            };
            Operation::PourOrganic {
                from: from.clone(),
                to,
                mass_kg: grams * 1e-3,
            }
        }
        Step::DistillTar {
            source,
            still,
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
                residue: residue(),
                settings: TarStillSettings {
                    still: still_kind(still)?,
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
                residue: residue(),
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
                sample: numbered_id(file, "sample"),
                settings: RefluxSettings {
                    still: still_kind(still)?,
                    sample_kg: grams * 1e-3,
                    reflux_s: reflux_minutes * 60.0,
                    pressure_pa: ATMOSPHERE_PA,
                },
            }
        }
        Step::Strength { target: id } => Operation::MeasureSpiritStrength {
            lot: target(lab, id)?,
        },
        Step::Stages => {
            let (pot_fraction, distillate_fraction) = stage_strengths(file)?;
            Operation::CalculateStillStages {
                pot_fraction,
                distillate_fraction,
            }
        }
        Step::Observe { target: id } => Operation::ObserveOrganic {
            lot: target(lab, id)?,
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

/// The name key of a work: its main step (a distillation, else the stages,
/// the total reflux, a strength, a pour, looking).
fn work_action(steps: &[Step]) -> &'static str {
    let rank = |step: &Step| match step {
        Step::DistillTar { .. } | Step::DistillSpirit { .. } => (0, "organic_distill"),
        Step::Stages => (1, "organic_stages"),
        Step::RefluxSample { .. } => (2, "organic_reflux"),
        Step::Strength { .. } => (3, "organic_strength"),
        Step::Pour { .. } => (4, "organic_pour"),
        Step::Observe { .. } => (5, "organic_observe"),
    };
    steps
        .iter()
        .map(rank)
        .min_by_key(|(r, _)| *r)
        .map_or("organic_observe", |(_, key)| key)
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
    lab_of(&mut file, &mut live)?;
    let start = self::steps(&file).len();
    let batch = file.works.len();
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        let end = self::steps(&file).len();
        match file.works.get_mut(batch) {
            Some(work) => work.end = end,
            None => file.works.push(WorkBatch {
                start,
                end,
                action: work_action(steps).to_owned(),
            }),
        }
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

        let tar = |grams: f64, cuts: Value| json!({"kind": "distill_tar", "still": "retort", "grams": grams, "cuts_c": cuts});
        let spirit = |charge: &str, cuts: Value| json!({"kind": "distill_spirit", "charge": charge, "still": "retort", "cuts_c": cuts});
        let reflux = |charge: &str, still: &str| json!({"kind": "reflux_sample", "charge": charge, "still": still, "grams": 10.0, "reflux_minutes": 30.0});
        for (value, code) in [
            (json!([tar(500.0, json!([200.0]))]), "tar_cut"),
            (json!([tar(500.0, json!([230.0, 170.0]))]), "cut_order"),
            (json!([tar(5e5, json!([170.0]))]), "short"),
            (
                json!([{"kind": "distill_tar", "source": "organic-ethanol", "still": "retort", "grams": 500.0, "cuts_c": [170.0]}]),
                "short",
            ),
            (
                json!([spirit("organic-water", json!([101.0]))]),
                "cut_range",
            ),
            (
                json!([spirit("organic-ethanol", json!([90.0]))]),
                "above_azeotrope",
            ),
            // No flask yet.
            (
                json!([{"kind": "distill_spirit", "still": "retort", "cuts_c": [90.0]}]),
                "short",
            ),
            (json!([reflux("organic-water", "retort")]), "no_alcohol"),
            (json!([reflux("organic-water", "pot")]), "input"),
            // The stages need a total reflux and the gravities of both liquids.
            (json!([{"kind": "stages"}]), "stage_readings"),
        ] {
            assert_eq!(refused(&file, value.clone()), code, "{value}");
        }

        // Tar into the four works cuts, then look at the first.
        let file = worked(
            file,
            json!([
                tar(1500.0, json!([170.0, 230.0, 270.0, 360.0])),
                {"kind": "observe", "target": "organic-cut-1-1"}
            ]),
        );
        let st = state(&file);
        let batch = &st["bench"]["batches"][0];
        assert_eq!(batch["action"], "organic_distill");
        let run = &batch["tar"];
        assert_eq!(run["still"], "retort");
        assert_eq!(run["cuts"].as_array().unwrap().len(), 4);
        assert_eq!(run["cuts"][0]["lower_c"], Value::Null);
        assert_eq!(run["cuts"][1]["lower_c"], json!(170.0));
        assert_eq!(run["cuts"][0]["material"], "material.tar_light_oil");
        assert_eq!(run["residue"]["material"], "material.pitch");
        assert!(run["cuts"][0]["balance"]["value"].as_f64().unwrap() > 0.02);
        assert!(run["heat_kj"].as_f64().unwrap() > 500.0);
        assert_eq!(batch["seen"][0]["kind"]["appearance"], "tar_oil");
        assert_eq!(batch["seen"][0]["kind"]["floats_on_water"], true);
        assert_eq!(batch["seen"][0]["number"], 1);

        // A 5 % wash; the stages cannot be worked out without both readings.
        let file = worked(
            file,
            json!([
                {"kind": "pour", "from": organic::ETHANOL, "grams": 50.0},
                {"kind": "pour", "from": organic::WATER, "grams": 950.0}
            ]),
        );
        assert_eq!(
            state(&file)["bench"]["batches"][0]["action"],
            "organic_pour"
        );
        assert_eq!(
            refused(
                &file,
                json!([reflux("", "column"), {"kind": "strength", "target": "auto:sample"}, {"kind": "stages"}]),
            ),
            "stage_readings"
        );
        // One work: the pot's gravity, the total reflux, the sample's
        // gravity and the stages.
        let file = worked(
            file,
            json!([
                {"kind": "strength", "target": "auto:flask"},
                {"kind": "reflux_sample", "still": "column", "grams": 10.0, "reflux_minutes": 30.0},
                {"kind": "strength", "target": "auto:sample"},
                {"kind": "stages"}
            ]),
        );
        let st = state(&file);
        let batch = &st["bench"]["batches"][0];
        assert_eq!(batch["action"], "organic_stages");
        let strengths = batch["strengths"].as_array().unwrap();
        assert_eq!(strengths.len(), 2);
        let pot = &strengths[0];
        assert_eq!(pot["tag"], "flask");
        assert_eq!(pot["temperature_c"], json!(15.0));
        let gravity = pot["gravity"]["value"].as_f64().unwrap();
        assert!((gravity - 0.9912).abs() < 0.001, "{gravity}");
        assert!((pot["fraction"]["value"].as_f64().unwrap() - 0.05).abs() < 0.003);
        assert!(batch["reflux"]["head"]["value"].as_f64().unwrap() > 351.0);
        assert!(batch["reflux"]["heat_kj"].as_f64().unwrap() > 900.0);
        let n = batch["stages"]["value"].as_f64().unwrap();
        assert!((n - 3.0).abs() < 0.8, "{n}");

        assert_eq!(pot["number"], 1);
        assert_eq!(batch["reflux"]["number"], 1);

        let file = worked(
            file,
            json!([{"kind": "distill_spirit", "still": "column", "cuts_c": [82.0, 95.0]}]),
        );
        let st = state(&file);
        // Newest first, at most three works.
        let batches = st["bench"]["batches"].as_array().unwrap();
        assert_eq!(batches.len(), 3);
        assert_eq!(batches[0]["action"], "organic_distill");
        assert!(batches[0]["tar"].is_null());
        assert_eq!(batches[1]["action"], "organic_stages");
        assert_eq!(batches[2]["action"], "organic_pour");
        let run = &batches[0]["spirit"];
        assert_eq!(run["still"], "column");
        assert!(run["first_drop"]["value"].as_f64().unwrap() > 350.0);
        // TXT1: receivers and residues go on from the tar's (4 receivers and
        // one residue).
        assert_eq!(run["residue"]["number"], 2);
        for (k, cut) in run["cuts"].as_array().unwrap().iter().enumerate() {
            let id = cut["id"].as_str().unwrap();
            assert_eq!(id.rsplit('-').next(), Some(&*(5 + k).to_string()), "{id}");
        }
        let lots = st["bench"]["lots"].as_array().unwrap();
        let numbers = |tag: &str| {
            let mut n: Vec<u64> = lots
                .iter()
                .filter(|l| l["tag"] == tag)
                .map(|l| l["number"].as_u64().unwrap())
                .collect();
            n.sort_unstable();
            n
        };
        assert_eq!(numbers("residue"), vec![1, 2], "{lots:?}");
        let cuts = numbers("cut");
        assert!(cuts.contains(&1) && cuts.contains(&5), "{cuts:?}");
        let mut unique = cuts.clone();
        unique.dedup();
        assert_eq!(unique, cuts);

        // The distillation emptied flask 1: the next one is the second.
        let next = worked(
            file.clone(),
            json!([{"kind": "pour", "from": organic::WATER, "grams": 100.0}]),
        );
        let lots = state(&next)["bench"]["lots"].clone();
        assert!(
            lots.as_array()
                .unwrap()
                .iter()
                .any(|l| l["tag"] == "flask" && l["number"] == 2),
            "{lots}"
        );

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
        assert_eq!(public_state(&back, Some(&lab)), state(&file));
        let step: Step = serde_json::from_value(
            json!({"kind": "distill_tar", "still": "column", "grams": 200.0, "cuts_c": [230.0]}),
        )
        .unwrap();
        let op = operation(&back, &lab, &step).unwrap();
        assert!(operation_seconds(lab.state(), &op).unwrap() > 900.0);
    }
}
