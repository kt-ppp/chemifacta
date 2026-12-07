//! ELEC4-5S boundary of the bench of the cell's materials (the tab
//! 「電解の材料」 of the electricity screen): calcining coke, kneading and
//! baking anodes, hydrofluoric acid, cryolite, aluminium fluoride, the assays
//! and looking (docs/process/ELEC4-5S.md).
//!
//! Returns readings, codes, container IDs, masses and what is seen, never a
//! lot's composition: that stays in the replay-validated record. Temperatures
//! are °C, masses kg and times hours on the screen's side. The hydrogen fluoride
//! generator and tube run at the works' own settings (the screen has no input
//! for them; the tube's temperature is the player's).

use std::collections::BTreeMap;

use chemifacta_core::anode::{AnodeAppearance, params::params as anode_params};
use chemifacta_core::element::ElementTable;
use chemifacta_core::fluoride::{FluorideAppearance, params::params as fluoride_params};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, RecordedStep,
    Warning,
    electro::ElectroObservation,
    potmaterials::{self as potm, PotMaterialsView},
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
    Calcine {
        lot: String,
        kg: f64,
        celsius: f64,
        hours: f64,
    },
    /// The pitch comes from its stock: `binder_percent` of the paste.
    Mix {
        lot: String,
        kg: f64,
        binder_percent: f64,
    },
    Bake {
        lot: String,
        celsius: f64,
        hours: f64,
    },
    AssayCarbon {
        lot: String,
        kg: f64,
    },
    MakeAcid {
        spar_kg: f64,
        acid_kg: f64,
        water_kg: f64,
    },
    Precipitate {
        lot: String,
        lot_kg: f64,
        alumina_kg: f64,
        soda_kg: f64,
    },
    Fluorinate {
        spar_kg: f64,
        acid_kg: f64,
        alumina_kg: f64,
        celsius: f64,
    },
    AssaySolid {
        lot: String,
        kg: f64,
    },
    AssayAcid {
        lot: String,
        kg: f64,
    },
    Observe {
        target: String,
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

fn kelvin(celsius: f64) -> Result<f64, Fail> {
    if celsius.is_finite() {
        Ok(celsius + CELSIUS_ZERO_K)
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
    format!("potm-{tag}-{n}")
}

const STOCKS: [(&str, &str); 8] = [
    (potm::PETROLEUM_COKE_STOCK, "petroleum_coke"),
    (potm::OVEN_COKE_STOCK, "oven_coke"),
    (potm::PITCH_STOCK, "pitch"),
    (potm::FLUORSPAR_STOCK, "fluorspar"),
    (potm::SULFURIC_STOCK, "sulfuric_acid"),
    (potm::WATER_STOCK, "water"),
    (potm::ALUMINA_STOCK, "alumina"),
    (potm::SODA_STOCK, "soda_ash"),
];

/// A container's tag and number: stocks have no number.
fn named(id: &str) -> (String, Option<u32>) {
    if let Some((_, tag)) = STOCKS.iter().find(|(s, _)| *s == id) {
        return ((*tag).to_string(), None);
    }
    match id.strip_prefix("potm-").and_then(|r| r.rsplit_once('-')) {
        Some((tag, n)) => (tag.to_string(), n.parse().ok()),
        None => (id.to_string(), None),
    }
}

fn named_json(id: &str) -> Value {
    let (tag, number) = named(id);
    json!({"id": id, "tag": tag, "number": number})
}

fn operation(file: &mut BenchFile, step: &Step) -> Result<Operation, Fail> {
    let fp = fluoride_params().map_err(|_| Fail::Other("fluoride data".into()))?;
    Ok(match step {
        Step::Calcine {
            lot,
            kg,
            celsius,
            hours,
        } => Operation::CalcineCoke {
            lot: lot.clone(),
            lot_kg: positive(*kg)?,
            temperature_k: kelvin(*celsius)?,
            duration_s: positive(*hours)? * 3600.0,
            into: new_id(file, "calcined"),
        },
        Step::Mix {
            lot,
            kg,
            binder_percent,
        } => {
            let filler_kg = positive(*kg)?;
            let share = positive(*binder_percent)? / 100.0;
            if share >= 1.0 {
                return Err(invalid());
            }
            Operation::MixAnodePaste {
                filler: lot.clone(),
                filler_kg,
                pitch: potm::PITCH_STOCK.into(),
                pitch_kg: filler_kg * share / (1.0 - share),
                into: new_id(file, "green"),
            }
        }
        Step::Bake {
            lot,
            celsius,
            hours,
        } => Operation::BakeAnode {
            lot: lot.clone(),
            temperature_k: kelvin(*celsius)?,
            duration_s: positive(*hours)? * 3600.0,
            into: new_id(file, "anode"),
        },
        Step::AssayCarbon { lot, kg } => Operation::AssayAnodeCarbon {
            lot: lot.clone(),
            sample_kg: positive(*kg)?,
        },
        Step::MakeAcid {
            spar_kg,
            acid_kg,
            water_kg,
        } => Operation::MakeHydrofluoricAcid {
            spar: potm::FLUORSPAR_STOCK.into(),
            spar_kg: positive(*spar_kg)?,
            acid: potm::SULFURIC_STOCK.into(),
            acid_kg: positive(*acid_kg)?,
            water: potm::WATER_STOCK.into(),
            water_kg: positive(*water_kg)?,
            temperature_k: fp.works.generator_k,
            duration_s: fp.works.generator_s,
            acid_into: new_id(file, "acid"),
            residue_into: new_id(file, "residue"),
        },
        Step::Precipitate {
            lot,
            lot_kg,
            alumina_kg,
            soda_kg,
        } => Operation::PrecipitateCryolite {
            acid: lot.clone(),
            acid_kg: positive(*lot_kg)?,
            alumina: potm::ALUMINA_STOCK.into(),
            alumina_kg: positive(*alumina_kg)?,
            soda: potm::SODA_STOCK.into(),
            soda_kg: positive(*soda_kg)?,
            cryolite_into: new_id(file, "cryolite"),
            liquor_into: new_id(file, "liquor"),
        },
        Step::Fluorinate {
            spar_kg,
            acid_kg,
            alumina_kg,
            celsius,
        } => Operation::FluorinateAlumina {
            spar: potm::FLUORSPAR_STOCK.into(),
            spar_kg: positive(*spar_kg)?,
            acid: potm::SULFURIC_STOCK.into(),
            acid_kg: positive(*acid_kg)?,
            alumina: potm::ALUMINA_STOCK.into(),
            alumina_kg: positive(*alumina_kg)?,
            temperature_k: kelvin(*celsius)?,
            duration_s: fp.works.tube_s,
            solid_into: new_id(file, "fluoride"),
            residue_into: new_id(file, "residue"),
        },
        Step::AssaySolid { lot, kg } => Operation::AssayFluorideSolid {
            lot: lot.clone(),
            sample_kg: positive(*kg)?,
        },
        Step::AssayAcid { lot, kg } => Operation::AssayHydrofluoricAcid {
            lot: lot.clone(),
            sample_kg: positive(*kg)?,
        },
        Step::Observe { target } => Operation::ObserveElectro {
            target: target.clone(),
        },
    })
}

fn kind_of(op: &Operation) -> &'static str {
    match op {
        Operation::CalcineCoke { .. } => "calcine",
        Operation::MixAnodePaste { .. } => "mix",
        Operation::BakeAnode { .. } => "bake",
        Operation::AssayAnodeCarbon { .. } => "assay_carbon",
        Operation::MakeHydrofluoricAcid { .. } => "make_acid",
        Operation::PrecipitateCryolite { .. } => "precipitate",
        Operation::FluorinateAlumina { .. } => "fluorinate",
        Operation::AssayFluorideSolid { .. } => "assay_solid",
        Operation::AssayHydrofluoricAcid { .. } => "assay_acid",
        Operation::ObserveElectro { .. } => "observe",
        _ => "other",
    }
}

/// What the player set, for the result's line.
fn set_view(op: &Operation) -> Value {
    match op {
        Operation::CalcineCoke {
            temperature_k,
            duration_s,
            ..
        } => {
            json!({"celsius": temperature_k - CELSIUS_ZERO_K, "hours": duration_s / 3600.0})
        }
        Operation::BakeAnode {
            temperature_k,
            duration_s,
            ..
        } => {
            json!({"peak_c": temperature_k - CELSIUS_ZERO_K, "hours": duration_s / 3600.0})
        }
        Operation::MixAnodePaste {
            filler_kg,
            pitch_kg,
            ..
        } => json!({"binder_percent": pitch_kg / (filler_kg + pitch_kg) * 100.0}),
        Operation::FluorinateAlumina { temperature_k, .. } => {
            json!({"tube_c": temperature_k - CELSIUS_ZERO_K})
        }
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
        "vessel": named_json(&m.vessel),
    })
}

fn look_code(view: PotMaterialsView) -> &'static str {
    match view {
        PotMaterialsView::Carbon(a) => match a {
            AnodeAppearance::RawCoke => "raw_coke",
            AnodeAppearance::CalcinedCoke => "calcined_coke",
            AnodeAppearance::Pitch => "pitch",
            AnodeAppearance::GreenBlock => "green_block",
            AnodeAppearance::UnderbakedBlock => "underbaked_block",
            AnodeAppearance::Anode => "anode",
        },
        PotMaterialsView::Fluoride(f) => match f {
            FluorideAppearance::Fluorspar => "fluorspar",
            FluorideAppearance::SulfuricAcid => "sulfuric_acid",
            FluorideAppearance::HydrofluoricAcid => "hydrofluoric_acid",
            FluorideAppearance::Residue => "residue",
            FluorideAppearance::Liquor => "liquor",
            FluorideAppearance::Cryolite => "cryolite",
            FluorideAppearance::AluminiumFluoride => "aluminium_fluoride",
        },
    }
}

fn step_view(s: &RecordedStep) -> Value {
    let looks: Vec<Value> = s
        .result
        .observations
        .iter()
        .filter_map(|o| match &o.kind {
            ObservationKind::Electro(ElectroObservation::PotMaterialsLot(seen)) => {
                Some(json!({"vessel": named_json(&o.vessel), "code": look_code(*seen)}))
            }
            _ => None,
        })
        .collect();
    json!({
        "kind": kind_of(&s.operation),
        "set": set_view(&s.operation),
        "readings": s.result.measurements.iter().map(reading).collect::<Vec<_>>(),
        "seen": looks,
        "hazard": s.result.warnings.iter().any(|w| matches!(w, Warning::HydrofluoricAcidHazard)),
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

/// The ranges and the opening values of the inputs.
fn limits() -> Value {
    let (Ok(a), Ok(f)) = (anode_params(), fluoride_params()) else {
        return Value::Null;
    };
    let c = |k: f64| (k - CELSIUS_ZERO_K).round();
    let v = &a.validity;
    json!({
        "calcine_c": [c(v.calcination_min_k), c(v.calcination_max_k), c(a.works.calcination_k)],
        "calcine_hours": [v.calcination_min_s / 3600.0, v.calcination_max_s / 3600.0, a.works.calcination_s / 3600.0],
        "binder_percent": [v.binder_min * 100.0, v.binder_max * 100.0, a.works.binder * 100.0],
        "bake_c": [c(v.baking_min_k), c(v.baking_max_k), c(a.works.baking_k)],
        "bake_hours": [v.baking_min_s / 3600.0, v.baking_max_s / 3600.0, a.works.baking_s / 3600.0],
        "tube_c": [c(f.validity.tube_min_k), c(f.validity.tube_max_k), c(f.works.tube_k)],
        "sample_kg": [f.assay.minimum_sample_kg, f.assay.maximum_sample_kg],
    })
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
            json!({
                "elapsed_s": lab.state().elapsed_s,
                "lots": lots,
                "batches": batches_view(file),
            })
        }
    };
    json!({"ok": true, "bench": bench, "claim": file.claim, "limits": limits()})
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
                let lab = potm::potmaterials_lab(serial).map_err(reason)?;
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
            Step::Calcine { .. } => "potm_calcine",
            Step::Mix { .. } => "potm_mix",
            Step::Bake { .. } => "potm_bake",
            Step::AssayCarbon { .. } => "potm_assay_carbon",
            Step::MakeAcid { .. } => "potm_make_acid",
            Step::Precipitate { .. } => "potm_precipitate",
            Step::Fluorinate { .. } => "potm_fluorinate",
            Step::AssaySolid { .. } => "potm_assay_solid",
            Step::AssayAcid { .. } => "potm_assay_acid",
            Step::Observe { .. } => "potm_observe",
        })
        .min_by_key(|a| u8::from(*a == "potm_observe"))
        .unwrap_or("potm_observe")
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
pub(crate) struct PotMaterialsSession {
    file: BenchFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for PotMaterialsSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: BenchFile::default(),
            live_lab: None,
            work: None,
            base,
        }
    }
}

impl PotMaterialsSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn state_value(&self) -> Value {
        public_state(&self.file, self.live_lab.as_ref())
    }
}

#[godot_api]
impl PotMaterialsSession {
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
                "kind": "pot_materials",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("pot materials bench diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "PotMaterials",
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
    fn anode_to_assay_replays_without_composition() {
        let file = worked(
            BenchFile::default(),
            json!([
                {"kind": "calcine", "lot": "potm-oven-coke", "kg": 1.0, "celsius": 1200.0, "hours": 4.0},
                {"kind": "mix", "lot": "potm-calcined-1", "kg": 0.5, "binder_percent": 15.0},
                {"kind": "bake", "lot": "potm-green-1", "celsius": 600.0, "hours": 24.0},
                {"kind": "observe", "target": "potm-anode-1"},
                {"kind": "assay_carbon", "lot": "potm-anode-1", "kg": 0.01},
            ]),
        )
        .expect("the work runs");
        let v = view(&file);
        let steps = v["bench"]["batches"][0]["steps"].as_array().unwrap();
        assert_eq!(steps[3]["seen"][0]["code"], "underbaked_block");
        assert_eq!(steps[4]["readings"].as_array().unwrap().len(), 4);
        assert!(!v.to_string().contains("truth"));
    }

    #[test]
    fn hydrogen_fluoride_steps_carry_the_hazard() {
        let file = worked(
            BenchFile::default(),
            json!([
                {"kind": "make_acid", "spar_kg": 0.5, "acid_kg": 1.0, "water_kg": 1.5},
                {"kind": "precipitate", "lot": "potm-acid-1", "lot_kg": 1.0, "alumina_kg": 0.1, "soda_kg": 0.3},
                {"kind": "assay_acid", "lot": "potm-acid-1", "kg": 0.01},
                {"kind": "fluorinate", "spar_kg": 0.5, "acid_kg": 1.0, "alumina_kg": 0.2, "celsius": 600.0},
                {"kind": "assay_solid", "lot": "potm-fluoride-1", "kg": 0.01},
            ]),
        )
        .expect("the work runs");
        let v = view(&file);
        let steps = v["bench"]["batches"][0]["steps"].as_array().unwrap();
        let hazards: Vec<bool> = steps.iter().map(|s| s["hazard"] == true).collect();
        assert_eq!(hazards, [true, true, true, true, false]);
    }

    #[test]
    fn a_refused_step_comes_back_as_its_code() {
        let error = worked(
            BenchFile::default(),
            json!([{"kind": "calcine", "lot": "potm-oven-coke", "kg": 500.0, "celsius": 1200.0, "hours": 4.0}]),
        )
        .expect_err("more than the stock");
        assert!(matches!(error, Fail::Code("short")), "{error:?}");
    }
}
