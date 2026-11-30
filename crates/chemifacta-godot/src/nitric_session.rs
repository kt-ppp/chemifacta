//! HP1e orchestration boundary of the nitric acid bench: the nitre retort,
//! ammonia oxidation over platinum gauze, wash bottles, the soda bottle,
//! titration (with its blank), the hydrometer, pouring, venting, weighing
//! and looking (docs/process/HP1e.md; the screen is HP1e-3's nitric_view.gd).
//!
//! A step may name `auto:<tag>` (the newest container of the kind when the
//! step runs, so one work can make a gas or acid and use it). Gas amounts
//! shown are litres at 0 C and 1 atm. Made containers are numbered by kind
//! (`nitric-<tag>-<step>-<number>`).
//!
//! Returns numbers, codes, container IDs and what is read or seen, never a
//! composition or a backend result. The complete laboratory record stays in
//! this backend archive and is replay-validated on restore. Experiments are
//! requested as research work (RT1): `work_now` / `start_work` run a list
//! of steps on a replay copy and return exports before and after each step.

use std::sync::OnceLock;

use chemifacta_core::{
    high_pressure::STP_MOLAR_VOLUME_M3, nitric::oxidation::Heating as CoreHeating,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, RecordedStep,
    nitric::{self, NitricObservation, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CELSIUS_ZERO_K: f64 = 273.15;
const MAXIMUM_SHOWN_BATCHES: usize = 3;
/// The steps that name a work, in order of precedence.
const MAIN_ACTIONS: [&str; 6] = [
    "nitric_oxidize",
    "nitric_retort",
    "nitric_absorb",
    "nitric_soda",
    "nitric_titrate",
    "nitric_hydrometer",
];

/// The steps one requested work added, and the key of its name.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NitricFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
}

/// How the ammonia mixture or the gauze is heated.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Heating {
    Unheated,
    Preheated,
    Electric,
}

/// One step of the bench panel (the screen sends a JSON array of these).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    Retort {
        nitre_g: f64,
        acid_g: f64,
        pot_c: f64,
        condenser_c: f64,
    },
    /// `heating_c`: the preheated mixture's or the electric gauze's
    /// temperature.
    Oxidize {
        ammonia_mol: f64,
        air_mol: f64,
        heating: Heating,
        #[serde(default)]
        heating_c: Option<f64>,
        cooled_c: f64,
    },
    /// `absorbent`: the water (default) or a nitric acid lot; `absorbent_g`
    /// omitted takes the whole lot.
    Absorb {
        gas: String,
        bottles: u32,
        #[serde(default)]
        absorbent: Option<String>,
        #[serde(default)]
        absorbent_g: Option<f64>,
        water_c: f64,
        air_mol: f64,
    },
    Soda {
        gas: String,
        soda_g: f64,
        water_g: f64,
        temperature_c: f64,
    },
    Titrate {
        lot: String,
        sample_g: f64,
    },
    Hydrometer {
        lot: String,
        temperature_c: f64,
    },
    Vent {
        gas: String,
    },
    Weigh {
        lot: String,
    },
    Observe {
        target: String,
    },
    /// HP1e-3: pour a nitric acid lot into another.
    Pour {
        from: String,
        into: String,
    },
    /// NOTE2d: 「空試験も行う」: the blank of the titration before it.
    Blank {
        of: Box<Step>,
    },
}

/// A refusal the screen words (`code`), or an internal problem.
#[derive(Debug)]
enum Fail {
    Code(String),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

fn code(c: &str) -> Fail {
    Fail::Code(c.into())
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn elements() -> &'static chemifacta_core::element::ElementTable {
    static E: OnceLock<chemifacta_core::element::ElementTable> = OnceLock::new();
    E.get_or_init(|| chemifacta_core::element::ElementTable::builtin().expect("element table"))
}

fn classify(error: LabError) -> Fail {
    if let Some(c) = nitric::refusal_code(&error) {
        return Fail::Code(c);
    }
    match error {
        LabError::MissingVessel(_) => code("short"),
        other => Fail::Other(other.to_string()),
    }
}

fn steps(file: &NitricFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// The containers a step's operation names for what it makes.
fn outputs(op: &Operation) -> Vec<&str> {
    match op {
        Operation::NitricRetort {
            distillate_into,
            cake_into,
            gas_into,
            ..
        } => vec![distillate_into, cake_into, gas_into],
        Operation::NitricOxidizeAmmonia {
            gas_into,
            water_into,
            ..
        } => vec![gas_into, water_into],
        Operation::NitricAbsorbGas {
            acid_into,
            tail_into,
            ..
        } => vec![acid_into, tail_into],
        Operation::NitricSodaBottle {
            liquor_into,
            gas_into,
            ..
        } => vec![liquor_into, gas_into],
        _ => Vec::new(),
    }
}

/// A new container `nitric-<tag>-<n>-<k>` (`n`: 1-based step index; `k`:
/// the containers of the kind are numbered in the order they were made, and
/// a used-up one keeps its number). Every step on this bench makes all the
/// containers it names.
fn new_id(file: &NitricFile, tag: &str) -> String {
    let made = steps(file)
        .iter()
        .flat_map(|s| outputs(&s.operation))
        .filter(|id| tag_of(id) == tag)
        .count();
    format!("nitric-{tag}-{}-{}", steps(file).len() + 1, made + 1)
}

/// The number a made container is called by: `k` of
/// `nitric-<tag>-<n>-<k>`.
fn number_of(id: &str) -> Option<u32> {
    id.strip_prefix("nitric-")?.split('-').nth(2)?.parse().ok()
}

const STOCKS: [(&str, &str); 5] = [
    (nitric::DRIED_SODA_NITRE, "nitre"),
    (nitric::SULFURIC_ACID, "sulfuric"),
    (nitric::WATER, "water"),
    (nitric::SODA_ASH, "soda_ash"),
    (nitric::AMMONIA, "ammonia"),
];

/// The container's role: stocks by name, else `<tag>` in
/// `nitric-<tag>-<n>`.
fn tag_of(id: &str) -> &str {
    if let Some((_, tag)) = STOCKS.iter().find(|(s, _)| *s == id) {
        return tag;
    }
    id.strip_prefix("nitric-")
        .and_then(|rest| rest.split('-').next())
        .unwrap_or("stock")
}

/// The step that made a container (0: a stock).
fn made_in(id: &str) -> usize {
    id.split('-')
        .find_map(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

/// A chosen container, with `auto:<tag>` the newest of the kind.
fn chosen(lab: &Lab, id: &str) -> Result<String, Fail> {
    match id.strip_prefix("auto:") {
        Some(tag) => lab
            .state()
            .nitric_gases
            .keys()
            .chain(lab.state().lots.keys())
            .filter(|id| tag_of(id) == tag)
            .max_by_key(|id| (made_in(id), (*id).clone()))
            .cloned()
            .ok_or_else(|| code("short")),
        None if id.is_empty() => Err(code("short")),
        None => Ok(id.into()),
    }
}

fn lot_kg(lab: &Lab, id: &str) -> Result<f64, Fail> {
    lab.state()
        .lots
        .get(id)
        .ok_or_else(|| code("short"))?
        .mass_kg(elements())
        .map_err(|e| Fail::Other(e.to_string()))
}

fn finite(values: &[f64]) -> Result<(), Fail> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(code("input"))
    }
}

fn operation(file: &NitricFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    Ok(match step {
        Step::Retort {
            nitre_g,
            acid_g,
            pot_c,
            condenser_c,
        } => {
            finite(&[*nitre_g, *acid_g, *pot_c, *condenser_c])?;
            Operation::NitricRetort {
                nitre: nitric::DRIED_SODA_NITRE.into(),
                nitre_kg: nitre_g * 1e-3,
                acid: nitric::SULFURIC_ACID.into(),
                acid_kg: acid_g * 1e-3,
                pot_temperature_k: pot_c + CELSIUS_ZERO_K,
                condenser_temperature_k: condenser_c + CELSIUS_ZERO_K,
                distillate_into: new_id(file, "distillate"),
                cake_into: new_id(file, "cake"),
                gas_into: new_id(file, "fumes"),
            }
        }
        Step::Oxidize {
            ammonia_mol,
            air_mol,
            heating,
            heating_c,
            cooled_c,
        } => {
            finite(&[*ammonia_mol, *air_mol, *cooled_c])?;
            let heated_k = || -> Result<f64, Fail> {
                let c = heating_c.ok_or_else(|| code("input"))?;
                finite(&[c])?;
                Ok(c + CELSIUS_ZERO_K)
            };
            let heating = match heating {
                Heating::Unheated => CoreHeating::Unheated,
                Heating::Preheated => CoreHeating::Preheated {
                    feed_k: heated_k()?,
                },
                Heating::Electric => CoreHeating::Electric {
                    gauze_k: heated_k()?,
                },
            };
            Operation::NitricOxidizeAmmonia {
                ammonia: nitric::AMMONIA.into(),
                ammonia_mol: *ammonia_mol,
                air_mol: *air_mol,
                heating,
                cooled_temperature_k: cooled_c + CELSIUS_ZERO_K,
                gas_into: new_id(file, "oxgas"),
                water_into: new_id(file, "condensate"),
            }
        }
        Step::Absorb {
            gas,
            bottles,
            absorbent,
            absorbent_g,
            water_c,
            air_mol,
        } => {
            finite(&[*water_c, *air_mol])?;
            let absorbent = chosen(lab, absorbent.as_deref().unwrap_or(nitric::WATER))?;
            let absorbent_kg = match absorbent_g {
                Some(g) => {
                    finite(&[*g])?;
                    g * 1e-3
                }
                // The whole of a lot of weak acid; the water stock is
                // measured out.
                None if absorbent != nitric::WATER => lot_kg(lab, &absorbent)?,
                None => return Err(code("input")),
            };
            Operation::NitricAbsorbGas {
                gas: chosen(lab, gas)?,
                air_mol: *air_mol,
                bottles: *bottles,
                absorbent,
                absorbent_kg,
                water_temperature_k: water_c + CELSIUS_ZERO_K,
                acid_into: new_id(file, "toweracid"),
                tail_into: new_id(file, "tail"),
            }
        }
        Step::Soda {
            gas,
            soda_g,
            water_g,
            temperature_c,
        } => {
            finite(&[*soda_g, *water_g, *temperature_c])?;
            Operation::NitricSodaBottle {
                gas: chosen(lab, gas)?,
                soda: nitric::SODA_ASH.into(),
                soda_kg: soda_g * 1e-3,
                water: nitric::WATER.into(),
                water_kg: water_g * 1e-3,
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                liquor_into: new_id(file, "liquor"),
                gas_into: new_id(file, "washed"),
            }
        }
        Step::Titrate { lot, sample_g } => {
            finite(&[*sample_g])?;
            Operation::NitricTitrate {
                lot: chosen(lab, lot)?,
                sample_kg: sample_g * 1e-3,
            }
        }
        Step::Hydrometer { lot, temperature_c } => {
            finite(&[*temperature_c])?;
            Operation::NitricHydrometer {
                lot: chosen(lab, lot)?,
                temperature_k: temperature_c + CELSIUS_ZERO_K,
            }
        }
        Step::Vent { gas } => Operation::NitricVentGas {
            gas: chosen(lab, gas)?,
        },
        Step::Weigh { lot } => Operation::NitricWeighLot {
            lot: chosen(lab, lot)?,
        },
        Step::Observe { target } => Operation::NitricObserve {
            target: chosen(lab, target)?,
        },
        Step::Pour { from, into } => Operation::NitricPour {
            from: chosen(lab, from)?,
            into: chosen(lab, into)?,
        },
        Step::Blank { of } => Operation::Blank {
            of: Box::new(blank_of(file, lab, of)?),
        },
    })
}

/// A titration's blank: of the titration just run (the same sample, also
/// one it used up), else of the sample chosen.
fn blank_of(file: &NitricFile, lab: &Lab, of: &Step) -> Result<Operation, Fail> {
    let Step::Titrate { lot, sample_g } = of else {
        return Err(code("input"));
    };
    finite(&[*sample_g])?;
    if let Some(Operation::NitricTitrate {
        lot: titrated,
        sample_kg,
    }) = steps(file).last().map(|s| &s.operation)
        && *sample_kg == sample_g * 1e-3
    {
        return Ok(Operation::NitricTitrate {
            lot: titrated.clone(),
            sample_kg: *sample_kg,
        });
    }
    Ok(Operation::NitricTitrate {
        lot: chosen(lab, lot)?,
        sample_kg: sample_g * 1e-3,
    })
}

fn lab_of<'a>(file: &mut NitricFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = nitric::nitric_lab(serial).map_err(reason)?;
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

fn run_step(file: &mut NitricFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    let lab = lab_of(file, live)?;
    let op = operation(file, lab, step)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    Ok(())
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    if input.len() > 64 * 1024 {
        return Err(code("input"));
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| code("input"))?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(code("input"));
    }
    Ok(steps)
}

fn step_action(step: &Step) -> &'static str {
    match step {
        Step::Retort { .. } => "nitric_retort",
        Step::Oxidize { .. } => "nitric_oxidize",
        Step::Absorb { .. } => "nitric_absorb",
        Step::Soda { .. } => "nitric_soda",
        Step::Titrate { .. } => "nitric_titrate",
        Step::Hydrometer { .. } => "nitric_hydrometer",
        Step::Vent { .. } => "nitric_vent",
        Step::Weigh { .. } => "nitric_weigh",
        Step::Observe { .. } => "nitric_observe",
        Step::Pour { .. } => "nitric_pour",
        Step::Blank { of } => step_action(of),
    }
}

/// The name key of a work: the first of [`MAIN_ACTIONS`] among its steps,
/// else its first step's (the screen names its draft the same way).
fn work_action(steps: &[Step]) -> &'static str {
    MAIN_ACTIONS
        .into_iter()
        .find(|a| steps.iter().any(|s| step_action(s) == *a))
        .or_else(|| steps.first().map(step_action))
        .unwrap_or("nitric_observe")
}

fn work_on(mut file: NitricFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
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
                action: work_action(steps).into(),
            }),
        }
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

/// The container a reading or look names, if it is one.
fn container(id: &str) -> Value {
    if STOCKS.iter().any(|(s, _)| *s == id) || number_of(id).is_some() {
        json!({"id": id, "tag": tag_of(id), "number": number_of(id)})
    } else {
        Value::Null
    }
}

fn reading(m: &Measurement) -> Value {
    json!({
        "at": m.vessel,
        "container": container(&m.vessel),
        "instrument": m.instrument,
        "value": m.value,
        "unit": m.unit,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
    })
}

fn kind_of(op: &Operation) -> Option<&'static str> {
    Some(match op {
        Operation::NitricRetort { .. } => "retort",
        Operation::NitricOxidizeAmmonia { .. } => "oxidize",
        Operation::NitricAbsorbGas { .. } => "absorb",
        Operation::NitricSodaBottle { .. } => "soda",
        Operation::NitricTitrate { .. } => "titrate",
        Operation::NitricHydrometer { .. } => "hydrometer",
        Operation::NitricVentGas { .. } => "vent",
        Operation::NitricWeighLot { .. } => "weigh",
        Operation::NitricObserve { .. } => "observe",
        Operation::NitricPour { .. } => "pour",
        Operation::Blank { of } => return kind_of(of),
        _ => return None,
    })
}

fn seen_code(o: NitricObservation) -> &'static str {
    match o {
        NitricObservation::Gas { brown: true } => "gas_brown",
        NitricObservation::Gas { brown: false } => "gas_colourless",
        NitricObservation::Acid { fumes: true } => "acid_fumes",
        NitricObservation::Acid { fumes: false } => "acid_no_fumes",
        NitricObservation::Solid => "solid",
        NitricObservation::Liquid => "liquid",
    }
}

/// What a step was asked to do and what was read or seen.
fn entry(step: &RecordedStep) -> Option<Value> {
    let kind = kind_of(&step.operation)?;
    let seen = step.result.observations.iter().find_map(|o| match &o.kind {
        ObservationKind::Nitric(s) => Some(seen_code(*s)),
        _ => None,
    });
    let mut out = json!({
        "kind": kind,
        "request": serde_json::to_value(&step.operation).ok()?,
        "time_s": step.result.time_s,
        "readings": step.result.measurements.iter().map(reading).collect::<Vec<_>>(),
        "seen": seen,
        "blank": matches!(step.operation, Operation::Blank { .. }),
    });
    let target = step.result.observations.first().map(|o| o.vessel.as_str());
    if let Some(target) = target {
        out["target"] = container(target);
    }
    Some(out)
}

/// The newest works' results, newest first.
fn batches_view(file: &NitricFile) -> Vec<Value> {
    let all = steps(file);
    file.works
        .iter()
        .enumerate()
        .rev()
        .take(MAXIMUM_SHOWN_BATCHES)
        .map(|(index, w)| {
            let entries: Vec<Value> = (w.start..w.end.min(all.len()))
                .filter_map(|i| entry(&all[i]))
                .collect();
            json!({
                "action": w.action,
                "batch_index": index,
                "batch_count": file.works.len(),
                "entries": entries,
            })
        })
        .collect()
}

fn jars_view(lab: &Lab) -> Vec<Value> {
    lab.state()
        .nitric_gases
        .iter()
        .map(|(id, gas)| {
            json!({
                "id": id,
                "tag": tag_of(id),
                "number": number_of(id),
                "temperature_c": gas.temperature_k - CELSIUS_ZERO_K,
                "litres_stp": gas.amounts.total() * STP_MOLAR_VOLUME_M3 * 1e3,
                "mol": gas.amounts.total(),
            })
        })
        .collect()
}

fn lots_view(lab: &Lab) -> Vec<Value> {
    lab.state()
        .lots
        .iter()
        .map(|(id, lot)| {
            json!({
                "id": id,
                "tag": tag_of(id),
                "number": number_of(id),
                "kg": lot.mass_kg(elements()).ok(),
                "material": lot.material,
            })
        })
        .collect()
}

fn public_state(file: &NitricFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "jars": jars_view(lab),
            "lots": lots_view(lab),
            "batches": batches_view(file),
        }),
    };
    json!({"ok": true, "bench": bench, "claim": file.claim})
}

/// Read an archive: the record is replayed step by step.
fn restore(input: &str) -> Result<(NitricFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("nitric acid archive too large".to_string().into());
    }
    let file: NitricFile = serde_json::from_str(input).map_err(reason)?;
    let recorded = steps(&file).len();
    if file.serial > i64::MAX as u64
        || file
            .works
            .iter()
            .any(|w| w.start > w.end || w.end > recorded)
    {
        return Err("invalid nitric acid archive".to_string().into());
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
pub(crate) struct NitricSession {
    file: NitricFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for NitricSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: NitricFile::default(),
            live_lab: None,
            work: None,
            estimates: crate::background::Tickets::default(),
            base,
        }
    }
}

impl NitricSession {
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
impl NitricSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the nitric acid bench.
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// Time an operation needs, s, without running it (operation as JSON).
    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        respond((|| {
            let op: Operation = serde_json::from_str(&operation.to_string()).map_err(reason)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(&op)}))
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
                return Err(code("input"));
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

    /// RT1: `work_now` for an estimate, off the main thread.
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

    /// The notebook claim the research-note column works on (`0`: none).
    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| code("input"))?;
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

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        // The screen words each code (nitric_view.gd); the message is the
        // common input one for other callers.
        Err(Fail::Code(code)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "nitric",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("HP1e diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "Nitric",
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

    fn flow() -> Vec<Step> {
        steps_of(json!([
            {"kind": "retort", "nitre_g": 200.0, "acid_g": 206.0, "pot_c": 250.0,
             "condenser_c": 15.0},
            {"kind": "hydrometer", "lot": "auto:distillate", "temperature_c": 15.0},
            {"kind": "titrate", "lot": "auto:cake", "sample_g": 4.0},
            {"kind": "oxidize", "ammonia_mol": 0.1, "air_mol": 0.9, "heating": "electric",
             "heating_c": 800.0, "cooled_c": 25.0},
            {"kind": "absorb", "gas": "auto:oxgas", "bottles": 3, "absorbent_g": 12.0,
             "water_c": 20.0, "air_mol": 0.2},
            {"kind": "soda", "gas": "auto:tail", "soda_g": 5.0, "water_g": 30.0,
             "temperature_c": 20.0},
            {"kind": "observe", "target": "auto:washed"},
            {"kind": "vent", "gas": "auto:washed"},
            {"kind": "titrate", "lot": "auto:toweracid", "sample_g": 1.5},
            {"kind": "observe", "target": "auto:fumes"},
        ]))
    }

    #[test]
    fn bench_work_shows_readings_only_and_restores() {
        let (before, stages) = work_on(NitricFile::default(), &flow()).unwrap();
        assert!(!before.is_empty());
        assert_eq!(stages.len(), 10);
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        let state = public_state(&file, lab.as_ref());
        let batch = &state["bench"]["batches"][0];
        assert_eq!(batch["action"], "nitric_oxidize");
        let entries = batch["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 10);
        let text = state.to_string();
        // No composition or backend result reaches the screen.
        for word in [
            "\"amounts\"",
            "nitric_oxide",
            "nitrogen_dioxide",
            "second_stage",
            "decomposed",
            "yield",
            "mass_fraction",
            "drawn_mol",
            "drained_mol",
            "sodium_nitrite",
        ] {
            assert!(!text.contains(word), "{word}");
        }
        for word in [
            "nitric-density-fraction",
            "nitric-free-acid-fraction",
            "nitric-acid-fraction",
            "gas_colourless",
            "gas_brown",
        ] {
            assert!(text.contains(word), "{word}");
        }
        // The same steps give the same archive.
        let (_, again) = work_on(NitricFile::default(), &flow()).unwrap();
        assert_eq!(again.last(), stages.last());
        // The restored bench goes on: the tower acid back in a bottle.
        let more = steps_of(json!([
            {"kind": "oxidize", "ammonia_mol": 0.05, "air_mol": 0.45, "heating": "preheated",
             "heating_c": 150.0, "cooled_c": 25.0},
            {"kind": "absorb", "gas": "auto:oxgas", "bottles": 1, "absorbent": "auto:toweracid",
             "water_c": 10.0, "air_mol": 0.1},
        ]));
        let (_, stages) = work_on(file, &more).unwrap();
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        let state = public_state(&file, lab.as_ref());
        let ids: Vec<&str> = state["bench"]["jars"]
            .as_array()
            .unwrap()
            .iter()
            .chain(state["bench"]["lots"].as_array().unwrap())
            .filter_map(|c| c["id"].as_str())
            .collect();
        // The second tower acid and its tail are the second of their kinds;
        // the first tower acid went into the bottle.
        assert!(ids.contains(&"nitric-toweracid-12-2"), "{ids:?}");
        assert!(ids.contains(&"nitric-tail-12-2"), "{ids:?}");
        assert!(!ids.iter().any(|id| id.starts_with("nitric-toweracid-5-")));
    }

    #[test]
    fn pouring_collects_acid_and_a_blank_follows_its_titration() {
        let steps = steps_of(json!([
            {"kind": "retort", "nitre_g": 200.0, "acid_g": 206.0, "pot_c": 250.0,
             "condenser_c": 15.0},
            {"kind": "retort", "nitre_g": 100.0, "acid_g": 103.0, "pot_c": 250.0,
             "condenser_c": 15.0},
            {"kind": "pour", "from": "auto:distillate", "into": "nitric-distillate-1-1"},
            {"kind": "hydrometer", "lot": "nitric-distillate-1-1", "temperature_c": 15.0},
            {"kind": "titrate", "lot": "nitric-distillate-1-1", "sample_g": 1.0},
            {"kind": "blank", "of": {"kind": "titrate", "lot": "auto:distillate",
                                      "sample_g": 1.0}},
        ]));
        let (_, stages) = work_on(NitricFile::default(), &steps).unwrap();
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        let state = public_state(&file, lab.as_ref());
        let ids: Vec<&str> = state["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["id"].as_str())
            .collect();
        assert!(ids.contains(&"nitric-distillate-1-1"), "{ids:?}");
        assert!(!ids.contains(&"nitric-distillate-2-2"), "{ids:?}");
        let entries = state["bench"]["batches"][0]["entries"].as_array().unwrap();
        assert_eq!(entries[2]["kind"], "pour");
        assert_eq!(entries[5]["kind"], "titrate");
        assert_eq!(entries[5]["blank"], true);
        let blank: Vec<&str> = entries[5]["readings"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r["instrument"].as_str())
            .collect();
        assert_eq!(blank, ["nitric-burette", "nitric-acid-fraction"]);
        assert_eq!(state["bench"]["batches"][0]["action"], "nitric_retort");
    }

    #[test]
    fn refusals_have_codes() {
        for (steps, expected) in [
            (
                json!([{"kind": "oxidize", "ammonia_mol": 0.2, "air_mol": 0.8,
                        "heating": "unheated", "cooled_c": 25.0}]),
                "explosive_mixture",
            ),
            (
                json!([{"kind": "oxidize", "ammonia_mol": 0.1, "air_mol": 0.9,
                        "heating": "electric", "cooled_c": 25.0}]),
                "input",
            ),
            (
                json!([{"kind": "retort", "nitre_g": 200.0, "acid_g": 206.0,
                        "pot_c": 300.0, "condenser_c": 15.0}]),
                "temperature_range",
            ),
            (
                json!([{"kind": "absorb", "gas": "nitric-ammonia", "bottles": 3,
                        "water_c": 20.0, "air_mol": 0.2}]),
                "input",
            ),
            (
                json!([{"kind": "titrate", "lot": "nitric-water", "sample_g": 1.0}]),
                "not_titratable",
            ),
            (
                json!([{"kind": "observe", "target": "auto:distillate"}]),
                "short",
            ),
            (
                json!([{"kind": "pour", "from": "nitric-water", "into": "nitric-sulfuric-acid"}]),
                "not_nitric_acid",
            ),
            (
                json!([{"kind": "pour", "from": "nitric-water", "into": "nitric-water"}]),
                "occupied",
            ),
            (
                json!([{"kind": "blank", "of": {"kind": "weigh", "lot": "nitric-water"}}]),
                "input",
            ),
        ] {
            let steps = steps_of(steps.clone());
            match work_on(NitricFile::default(), &steps) {
                Err(Fail::Code(c)) => assert_eq!(c, expected),
                other => panic!("{expected}: {other:?}"),
            }
        }
        assert!(parse_steps("[{\"kind\":\"nitrate\"}]").is_err());
        assert!(parse_steps("[]").is_err());
    }
}
