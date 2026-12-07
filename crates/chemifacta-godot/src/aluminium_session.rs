//! ELEC4 boundary of the aluminium bench (the tab 「アルミニウム」 of the
//! electricity screen): mixing the cryolite bath, building the cell, heating,
//! passing current, feeding, tapping the metal, sampling and assaying the bath,
//! looking and taking the cell apart (docs/process/NUC1S.md).
//!
//! Returns readings, codes, container IDs and what is seen, never the bath's
//! composition or the cell's voltage breakdown: those stay in the
//! replay-validated record. Temperatures are °C, masses kg and times hours on
//! the screen's side.

use std::collections::BTreeMap;

use chemifacta_core::electro::aluminium::{params::params, view::SmelterLook};
use chemifacta_core::element::ElementTable;
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, RecordedStep,
    aluminium as al,
    electro::{ElectroCellSlot, ElectroObservation},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CELSIUS_ZERO_K: f64 = 273.15;
/// Works whose results the screen shows.
const MAXIMUM_SHOWN_BATCHES: usize = 3;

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
    /// How many containers of each tag were made (their numbers).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    made: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
}

/// One step of a work (the screen sends a JSON array).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// 「浴をつくる」 from the four powders, kg (0 leaves one out).
    PrepareBath {
        cryolite_kg: f64,
        aluminium_fluoride_kg: f64,
        fluorspar_kg: f64,
        alumina_kg: f64,
    },
    /// 「槽を組む」.
    Assemble {
        bath: String,
        bath_kg: f64,
        anode_kg: f64,
        gap_cm: f64,
    },
    Heat {
        cell: String,
        target_c: f64,
    },
    /// 「電気を流す」. The furnace goes on giving what the wall loses at the
    /// temperature the run starts at.
    Run {
        cell: String,
        current_a: f64,
        hours: f64,
    },
    Feed {
        cell: String,
        lot: String,
        kg: f64,
    },
    Tap {
        cell: String,
    },
    Sample {
        cell: String,
        kg: f64,
    },
    /// Either assay button: the analysis reads both values from the sample.
    AssayAlumina {
        lot: String,
    },
    AssayRatio {
        lot: String,
    },
    Observe {
        target: String,
    },
    Disassemble {
        cell: String,
    },
}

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

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&["requested mass exceeds the lot", "does not exist"]) {
            "short"
        } else if has(&["is not empty"]) {
            "occupied"
        } else if has(&["too little dissolved alumina"]) {
            "anode_effect"
        } else if has(&["the bath is not molten"]) {
            "frozen"
        } else if has(&[
            "above the model's temperature range",
            "temperature left the range of the tables",
            "temperature outside the conductivity data",
        ]) {
            "too_hot"
        } else if has(&["the anode is used up"]) {
            "anode_consumed"
        } else if has(&["cryolite ratio left"]) {
            "ratio_range"
        } else if has(&["current outside", "current density"]) {
            "current_limit"
        } else if matches!(error, LabError::Invalid(_)) {
            "invalid_setting"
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

fn invalid() -> Fail {
    Fail::Code("invalid_setting")
}

fn positive(x: f64) -> Result<f64, Fail> {
    if x.is_finite() && x > 0.0 {
        Ok(x)
    } else {
        Err(invalid())
    }
}

fn steps(file: &BenchFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| r.steps.as_slice())
}

fn new_id(file: &mut BenchFile, tag: &str) -> String {
    let n = file.made.entry(tag.to_string()).or_insert(0);
    *n += 1;
    format!("al-{tag}-{n}")
}

/// A container's tag and number: stocks have no number.
fn named(id: &str) -> (String, Option<u32>) {
    let stocks = [
        (al::CRYOLITE_STOCK, "cryolite"),
        (al::ALF3_STOCK, "aluminium_fluoride"),
        (al::FLUORSPAR_STOCK, "fluorspar"),
        (al::ALUMINA_STOCK, "alumina"),
        (al::CARBON_ANODE_STOCK, "carbon_anode"),
    ];
    if let Some((_, tag)) = stocks.iter().find(|(s, _)| *s == id) {
        return ((*tag).to_string(), None);
    }
    match id.strip_prefix("al-").and_then(|r| r.rsplit_once('-')) {
        Some((tag, n)) => (tag.to_string(), n.parse().ok()),
        None => (id.to_string(), None),
    }
}

fn named_json(id: &str) -> Value {
    let (tag, number) = named(id);
    json!({"id": id, "tag": tag, "number": number})
}

fn cell_temperature_k(lab: &Lab, cell: &str) -> Result<f64, Fail> {
    match lab.state().electro_cells.get(cell) {
        Some(ElectroCellSlot::Smelter(c)) => Ok(c.temperature_k),
        _ => Err(Fail::Code("short")),
    }
}

/// The furnace power that holds the bath where it is, W.
fn holding_w(temperature_k: f64) -> Result<f64, Fail> {
    let t = &params().map_err(reason)?.thermal;
    Ok((t.wall_conductance_w_per_k * (temperature_k - t.ambient_k)).clamp(0.0, t.furnace_max_w))
}

fn operation(file: &mut BenchFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    Ok(match step {
        Step::PrepareBath {
            cryolite_kg,
            aluminium_fluoride_kg,
            fluorspar_kg,
            alumina_kg,
        } => {
            let mut parts = Vec::new();
            for (stock, kg) in [
                (al::CRYOLITE_STOCK, *cryolite_kg),
                (al::ALF3_STOCK, *aluminium_fluoride_kg),
                (al::FLUORSPAR_STOCK, *fluorspar_kg),
                (al::ALUMINA_STOCK, *alumina_kg),
            ] {
                if !(kg.is_finite() && kg >= 0.0) {
                    return Err(invalid());
                }
                if kg > 0.0 {
                    parts.push((stock.to_string(), kg));
                }
            }
            Operation::PrepareSmelterBath {
                parts,
                into: new_id(file, "bath"),
            }
        }
        Step::Assemble {
            bath,
            bath_kg,
            anode_kg,
            gap_cm,
        } => Operation::AssembleSmelter {
            cell: new_id(file, "cell"),
            bath: bath.clone(),
            bath_kg: positive(*bath_kg)?,
            anode: al::CARBON_ANODE_STOCK.into(),
            anode_kg: positive(*anode_kg)?,
            gap_m: positive(*gap_cm)? / 100.0,
        },
        Step::Heat { cell, target_c } => Operation::HeatSmelter {
            cell: cell.clone(),
            target_k: target_c + CELSIUS_ZERO_K,
        },
        Step::Run {
            cell,
            current_a,
            hours,
        } => Operation::RunSmelter {
            cell: cell.clone(),
            current_a: *current_a,
            duration_s: positive(*hours)? * 3600.0,
            furnace_w: holding_w(cell_temperature_k(lab, cell)?)?,
        },
        Step::Feed { cell, lot, kg } => Operation::FeedSmelter {
            cell: cell.clone(),
            lot: lot.clone(),
            lot_kg: positive(*kg)?,
        },
        Step::Tap { cell } => Operation::TapSmelterMetal {
            cell: cell.clone(),
            into: new_id(file, "metal"),
        },
        Step::Sample { cell, kg } => Operation::SampleSmelterBath {
            cell: cell.clone(),
            sample_kg: positive(*kg)?,
            into: new_id(file, "sample"),
        },
        Step::AssayAlumina { lot } | Step::AssayRatio { lot } => {
            let elements = ElementTable::builtin().map_err(reason)?;
            let kg = lab
                .state()
                .lots
                .get(lot)
                .ok_or(Fail::Code("short"))?
                .mass_kg(&elements)
                .map_err(reason)?;
            Operation::AssaySmelterBath {
                lot: lot.clone(),
                sample_kg: positive(kg)?,
            }
        }
        Step::Observe { target } => Operation::ObserveElectro {
            target: target.clone(),
        },
        Step::Disassemble { cell } => Operation::DisassembleElectroCell {
            cell: cell.clone(),
            anode_out: new_id(file, "used_anode"),
            cathode_out: new_id(file, "metal"),
            anolyte_out: new_id(file, "bath"),
            catholyte_out: None,
        },
    })
}

fn kind_of(op: &Operation) -> &'static str {
    match op {
        Operation::PrepareSmelterBath { .. } => "prepare_bath",
        Operation::AssembleSmelter { .. } => "assemble",
        Operation::HeatSmelter { .. } => "heat",
        Operation::RunSmelter { .. } => "run",
        Operation::FeedSmelter { .. } => "feed",
        Operation::TapSmelterMetal { .. } => "tap",
        Operation::SampleSmelterBath { .. } => "sample",
        Operation::AssaySmelterBath { .. } => "assay",
        Operation::ObserveElectro { .. } => "observe",
        Operation::DisassembleElectroCell { .. } => "disassemble",
        _ => "other",
    }
}

/// What the player set, for the result's line.
fn set_view(op: &Operation) -> Value {
    match op {
        Operation::AssembleSmelter { gap_m, .. } => json!({"gap_cm": gap_m * 100.0}),
        Operation::HeatSmelter { target_k, .. } => json!({"target_c": target_k - CELSIUS_ZERO_K}),
        Operation::RunSmelter {
            current_a,
            duration_s,
            ..
        } => json!({"current_a": current_a, "hours": duration_s / 3600.0}),
        _ => Value::Null,
    }
}

fn reading(m: &Measurement) -> Value {
    json!({
        "instrument": m.instrument,
        "unit": m.unit,
        "value": m.value,
        "standard_uncertainty": m.standard_uncertainty,
        "resolution": m.resolution,
    })
}

fn look_code(look: SmelterLook) -> &'static str {
    match look {
        SmelterLook::WhitePowder => "white_powder",
        SmelterLook::PaleGlassyGrains => "pale_glassy_grains",
        SmelterLook::BlackCarbonBlock => "black_carbon_block",
        SmelterLook::GreyWhiteHeap => "grey_white_heap",
        SmelterLook::GlowingMolten => "glowing_molten",
        SmelterLook::SilverMetal => "silver_metal",
    }
}

fn step_view(s: &RecordedStep) -> Value {
    let mut looks: Vec<Value> = Vec::new();
    let mut stop = Value::Null;
    for o in &s.result.observations {
        let ObservationKind::Electro(seen) = &o.kind else {
            continue;
        };
        match seen {
            ElectroObservation::SmelterLot(l) => {
                looks.push(json!({"vessel": named_json(&o.vessel), "codes": [look_code(l.look)]}));
            }
            ElectroObservation::SmelterCell(c) => {
                let mut codes = vec![look_code(c.bath)];
                if c.metal_pad {
                    codes.push("silver_metal");
                }
                if c.bubbling {
                    codes.push("bubbling");
                }
                if c.fuming {
                    codes.push("fuming");
                }
                if c.sparking {
                    codes.push("sparking");
                }
                looks.push(json!({"vessel": named_json(&o.vessel), "codes": codes}));
            }
            ElectroObservation::SmelterEvent(al::SmelterEvent::RunStopped(why)) => {
                use chemifacta_core::electro::aluminium::SmelterStop as S;
                stop = json!(match why {
                    S::AnodeEffect => "anode_effect",
                    S::Frozen => "frozen",
                    S::TooHot => "too_hot",
                    S::AnodeConsumed => "anode_consumed",
                    S::RatioRange => "ratio_range",
                });
            }
            _ => {}
        }
    }
    json!({
        "kind": kind_of(&s.operation),
        "set": set_view(&s.operation),
        "readings": s.result.measurements.iter().map(reading).collect::<Vec<_>>(),
        "seen": looks,
        "stop": stop,
    })
}

fn batches_view(file: &BenchFile) -> Vec<Value> {
    let all = steps(file);
    file.works
        .iter()
        .enumerate()
        .rev()
        .take(MAXIMUM_SHOWN_BATCHES)
        .map(|(index, work)| {
            let slice = all.get(work.start..work.end).unwrap_or(&[]);
            json!({
                "action": work.action,
                "batch_index": index,
                "batch_count": file.works.len(),
                "steps": slice.iter().map(step_view).collect::<Vec<_>>(),
            })
        })
        .collect()
}

fn public_state(file: &BenchFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => {
            let elements = ElementTable::builtin().ok();
            let lots: Vec<Value> = lab
                .state()
                .lots
                .iter()
                .filter_map(|(id, lot)| {
                    let kg = lot.mass_kg(elements.as_ref()?).ok()?;
                    (kg > 1e-9).then(|| {
                        let (tag, number) = named(id);
                        json!({"id": id, "tag": tag, "number": number, "kg": kg})
                    })
                })
                .collect();
            let cells: Vec<Value> = lab
                .state()
                .electro_cells
                .iter()
                .filter(|(_, c)| matches!(c, ElectroCellSlot::Smelter(_)))
                .map(|(id, _)| named_json(id))
                .collect();
            json!({
                "elapsed_s": lab.state().elapsed_s,
                "lots": lots,
                "cells": cells,
                "batches": batches_view(file),
            })
        }
    };
    let limits = match params() {
        Ok(p) => json!({
            "gap_cm": [p.bench.minimum_gap_m * 100.0, p.bench.maximum_gap_m * 100.0, p.bench.default_gap_m * 100.0],
            "current_a": p.validity.max_current_a,
            "hours": p.validity.max_run_s / 3600.0,
            "target_c": p.validity.maximum_k - CELSIUS_ZERO_K,
            "sample_kg": [p.assay.minimum_sample_kg, p.assay.maximum_sample_kg],
        }),
        Err(_) => Value::Null,
    };
    json!({"ok": true, "bench": bench, "claim": file.claim, "limits": limits})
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
                let lab = al::aluminium_lab(serial).map_err(reason)?;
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
    let op = {
        let lab = lab_of(file, live)?;
        operation(&mut numbered, lab, step)?
    };
    let lab = lab_of(file, live)?;
    lab.execute(op).map_err(classify)?;
    // The numbers of the new containers count only once the step has run.
    file.made = numbered.made;
    file.experiment = Some(lab.record());
    Ok(())
}

/// The work's name: its first step that is not a plain look.
fn work_action(steps: &[Step]) -> &'static str {
    steps
        .iter()
        .map(|step| match step {
            Step::PrepareBath { .. } => "al_prepare_bath",
            Step::Assemble { .. } => "al_assemble",
            Step::Heat { .. } => "al_heat",
            Step::Run { .. } => "al_run",
            Step::Feed { .. } => "al_feed",
            Step::Tap { .. } => "al_tap",
            Step::Sample { .. } => "al_sample",
            Step::AssayAlumina { .. } => "al_assay_alumina",
            Step::AssayRatio { .. } => "al_assay_ratio",
            Step::Observe { .. } => "al_observe",
            Step::Disassemble { .. } => "al_disassemble",
        })
        .min_by_key(|a| u8::from(*a == "al_observe"))
        .unwrap_or("al_observe")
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
pub(crate) struct AluminiumSession {
    file: BenchFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for AluminiumSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: BenchFile::default(),
            live_lab: None,
            work: None,
            base,
        }
    }
}

impl AluminiumSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn state_value(&self) -> Value {
        public_state(&self.file, self.live_lab.as_ref())
    }
}

#[godot_api]
impl AluminiumSession {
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
        Err(Fail::Code(code)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "aluminium",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("aluminium bench diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "Aluminium",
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

    fn view(file: &BenchFile) -> Value {
        let (_, lab) = restore(&serde_json::to_string(file).unwrap()).unwrap();
        public_state(file, lab.as_ref())
    }

    #[test]
    fn bath_to_metal_and_assay_replay_without_composition() {
        let file = worked(
            BenchFile::default(),
            json!([
                {"kind": "prepare_bath", "cryolite_kg": 5.0, "aluminium_fluoride_kg": 0.62,
                 "fluorspar_kg": 0.35, "alumina_kg": 0.25},
                {"kind": "assemble", "bath": "al-bath-1", "bath_kg": 6.2, "anode_kg": 2.0,
                 "gap_cm": 2.5},
                {"kind": "heat", "cell": "al-cell-1", "target_c": 967.0},
                {"kind": "run", "cell": "al-cell-1", "current_a": 40.0, "hours": 1.0},
                {"kind": "tap", "cell": "al-cell-1"},
                {"kind": "sample", "cell": "al-cell-1", "kg": 0.02},
                {"kind": "assay_alumina", "lot": "al-sample-1"},
                {"kind": "observe", "target": "al-cell-1"},
            ]),
        )
        .expect("the work runs");
        let v = view(&file);
        let steps = v["bench"]["batches"][0]["steps"].as_array().unwrap();
        assert_eq!(steps.len(), 8);
        assert!(steps[3]["readings"].as_array().unwrap().len() >= 3);
        assert_eq!(steps[6]["readings"].as_array().unwrap().len(), 3);
        let codes = steps[7]["seen"][0]["codes"].to_string();
        assert!(codes.contains("silver_metal") || codes.contains("glowing_molten"));
        let text = v.to_string();
        assert!(!text.contains("cryolite_ratio") && !text.contains("temperature_k"));
    }

    #[test]
    fn a_refused_step_comes_back_as_its_code() {
        let error = worked(
            BenchFile::default(),
            json!([{"kind": "prepare_bath", "cryolite_kg": 500.0, "aluminium_fluoride_kg": 0.0,
                    "fluorspar_kg": 0.0, "alumina_kg": 0.0}]),
        )
        .expect_err("more than the stock");
        assert!(matches!(error, Fail::Code("short")), "{error:?}");
    }
}
