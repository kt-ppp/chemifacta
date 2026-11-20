//! R3a orchestration boundary (docs/core/R3a.md): the mother-liquor bench
//! (two-stage distillation, gas wash, back titrations, weighing), the
//! pre-heater pilot and the shared M4 notebook. Returns numbers and codes
//! only; the R3b panel renders the catalog wording
//! (docs/design/r3-preheater.md). Laboratory/pilot artifacts stay in this
//! backend archive and are replay-validated on restore. True model values
//! (the free/fixed ammonia, the CO2 driven off) are never returned.
use std::collections::BTreeMap;

use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, Unit,
    ammonia_recovery::{BOILER, LIME, RecoveryConditions, TITRANT},
    preheater::{self as lab, PreheaterPilotRecord},
};
use chemifacta_research::{
    GameDateTime, KnowledgeStage, Notebook, NotebookRecord, RecordId, RecordMetadata,
    ammonia_recovery::RecoveryPrediction,
    preheater::{LimestonePrediction, PreheaterQuery, PreheaterStudy},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::notebook_session::NotebookSession;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PilotRun {
    day: u64,
    prediction_epoch: u64,
    artifact: ExperimentRecord,
    record: Option<RecordId>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreheaterFile {
    serial: u64,
    prediction_epoch: u64,
    experiment_prediction_epoch: u64,
    record_prediction_epochs: BTreeMap<RecordId, u64>,
    experiment: Option<ExperimentRecord>,
    /// The bench holds the ammonium chloride standard (the control).
    control: bool,
    study: PreheaterStudy,
    last_record: Option<RecordId>,
    pilots: Vec<PilotRun>,
}

/// "free" (before the lime) or "fixed" (after the lime).
fn bottle(code: &str) -> Result<&'static str, String> {
    match code {
        "free" => Ok(lab::ABSORBER_FREE),
        "fixed" => Ok(lab::ABSORBER_FIXED),
        _ => Err("unknown acid bottle".into()),
    }
}

fn reading(m: Option<&chemifacta_lab::Measurement>) -> Value {
    m.map_or(Value::Null, |m| {
        json!({"value": m.value, "standard_uncertainty": m.standard_uncertainty,
            "maximum_error": m.maximum_error, "resolution": m.resolution})
    })
}

fn last_measurement(
    record: &ExperimentRecord,
    pick: impl Fn(&chemifacta_lab::Measurement) -> bool,
) -> Option<&chemifacta_lab::Measurement> {
    record
        .steps
        .iter()
        .flat_map(|s| &s.result.measurements)
        .rfind(|m| pick(m))
}

fn observation_code(kind: &ObservationKind) -> Option<&'static str> {
    Some(match kind {
        ObservationKind::WhitePrecipitateFormed => "white_precipitate",
        ObservationKind::NoPrecipitateFormed => "no_precipitate",
        ObservationKind::PungentGasEvolving => "pungent_gas",
        ObservationKind::GasEvolutionStopped => "gas_stopped",
        _ => return None,
    })
}

/// Mass (kg) of the mother liquor the pilot batch started with: the pilot's
/// own input, not a model result.
fn liquor_kg(record: &ExperimentRecord) -> Option<f64> {
    static MODEL: std::sync::OnceLock<Option<chemifacta_process::ProcessModel>> =
        std::sync::OnceLock::new();
    let model = MODEL
        .get_or_init(|| chemifacta_process::ProcessModel::soda().ok())
        .as_ref()?;
    let flask = record
        .initial
        .vessels
        .get(chemifacta_lab::ammonia_recovery::FLASK)?;
    let mass: f64 = flask
        .inventory
        .iter()
        .map(|a| model.molar_mass(&a.formula).map(|m| m * a.mol))
        .sum::<Result<f64, _>>()
        .ok()?;
    (mass.is_finite() && mass > 0.0).then_some(mass)
}

/// 「予熱部で追い出した二酸化炭素 {量} g（母液 1 kg あたり）」: the kg/day
/// reading of the batch converted with the batch's own running time and
/// liquor mass (a per-day figure falls when more stages lengthen the run).
fn per_kg_liquor(
    reading: Option<&chemifacta_lab::Measurement>,
    conditions: Option<&RecoveryConditions>,
    record: &ExperimentRecord,
) -> Value {
    let (Some(m), Some(scale)) = (reading, co2_g_per_kg_scale(conditions, record)) else {
        return Value::Null;
    };
    json!({"value": m.value * scale, "standard_uncertainty": m.standard_uncertainty * scale,
        "maximum_error": m.maximum_error * scale, "resolution": m.resolution * scale})
}

/// The factor from the pilot's kg/day reading to g per kg of mother liquor:
/// the batch's running time and the liquor mass it started with (both pilot
/// inputs, never model results).
fn co2_g_per_kg_scale(
    conditions: Option<&RecoveryConditions>,
    record: &ExperimentRecord,
) -> Option<f64> {
    let seconds = conditions?.residence_seconds().ok()?;
    let scale = seconds / 86_400.0 / liquor_kg(record)? * 1000.0;
    scale.is_finite().then_some(scale)
}

fn solvent_ml(inventory: &[chemifacta_lab::ChemicalAmount]) -> f64 {
    inventory
        .iter()
        .filter(|a| a.formula == "H2O" && a.phase == chemifacta_lab::Phase::Liquid)
        .map(|a| a.mol * 0.018015 * 1000.0)
        .sum()
}

impl PreheaterFile {
    /// Prefer the retained bench's actual initial flask. The serial/seed and
    /// matching public step prefix bind it to this notebook record even if
    /// more steps or a pilot were run since the record was made.
    fn bench_sample(&self, record: &NotebookRecord) -> Option<&'static str> {
        let serial: u64 = record.metadata.aliquot.strip_prefix("r3a-")?.parse().ok()?;
        if let Some(source) = &self.experiment
            && (source.seed == serial
                || (self.last_record == Some(record.metadata.id) && self.serial == serial))
            && !record.steps.is_empty()
            && NotebookRecord::from_lab(source, record.metadata.clone())
                .is_ok_and(|projected| projected.steps.starts_with(&record.steps))
        {
            return initial_bench_sample(source);
        }
        bench_sample_of(record)
    }

    fn metadata(&self, note: &Notebook, day: u64, method: &str) -> Result<RecordMetadata, String> {
        let id = note
            .records()
            .map(|r| r.metadata.id.0)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("record ID overflow")?;
        Ok(RecordMetadata {
            id: RecordId(id),
            date: GameDateTime {
                day: day.max(1),
                second_of_day: 0,
            },
            purpose: crate::translation::saved::RECOVERY_PURPOSE.into(),
            method: method.into(),
            aliquot: format!("r3a-{}", self.serial),
            conditions: BTreeMap::new(),
            notes: String::new(),
        })
    }

    fn laboratory(&self) -> Result<Lab, String> {
        Lab::replay(self.experiment.as_ref().ok_or("no bench")?).map_err(reason)
    }

    /// The slaked lime still on the shelf (g).
    fn lime_left_g(&self) -> f64 {
        let Some(record) = &self.experiment else {
            return 0.0;
        };
        record.final_state.vessels.get(LIME).map_or(0.0, |v| {
            // The stock holds slaked lime only (74.093 g/mol).
            v.inventory
                .iter()
                .filter(|a| a.phase == chemifacta_lab::Phase::Solid)
                .map(|a| a.mol * 74.093)
                .sum::<f64>()
        })
    }

    /// Finite stocks on the shelf (mL or g), from the bench state.
    fn shelf(&self) -> Value {
        let Some(record) = &self.experiment else {
            return Value::Array(Vec::new());
        };
        let bench = &record.final_state;
        let ml = |id: &str| {
            bench
                .vessels
                .get(id)
                .map_or(0.0, |v| solvent_ml(&v.inventory))
        };
        let lime_g = self.lime_left_g();
        Value::Array(vec![
            json!({"id": LIME, "amount": lime_g, "unit": "g"}),
            json!({"id": BOILER, "amount": ml(BOILER), "unit": "mL"}),
            json!({"id": TITRANT, "amount": ml(TITRANT), "unit": "mL"}),
            json!({"id": lab::BARIUM, "amount": ml(lab::BARIUM), "unit": "mL"}),
        ])
    }

    /// R3c: 「パイロットの記録（母液）：第 {} 日」 and the run's conditions,
    /// for every pilot batch run.
    fn operating_choices(&self) -> Value {
        let choices: Vec<Value> = self
            .pilots
            .iter()
            .filter_map(|run| {
                let conditions = match &run.artifact.steps.first()?.operation {
                    Operation::RunPreheaterPilot { conditions, .. } => *conditions,
                    _ => return None,
                };
                Some(json!({"label": crate::translation::format_source(
                    "RUST_PREHEATER_CONDITIONS_PILOT", &[("{}", run.day.to_string())]),
                    "conditions": conditions}))
            })
            .collect();
        json!({"ok": true, "choices": choices})
    }

    fn state(&self) -> Value {
        let mut observations = Vec::new();
        let mut bottles = serde_json::Map::new();
        let mut without_lime = 0;
        let mut with_lime = 0;
        let mut precipitate = Value::Null;
        if let Some(record) = &self.experiment {
            for step in &record.steps {
                match &step.operation {
                    Operation::DistillWithoutLime { .. } => without_lime += 1,
                    Operation::DistillWithLime { .. } => with_lime += 1,
                    _ => {}
                }
                for o in &step.result.observations {
                    if let Some(code) = observation_code(&o.kind) {
                        observations.push(json!({"step": with_lime + without_lime, "code": code}));
                    }
                }
            }
            for code in ["free", "fixed"] {
                let vessel = bottle(code).unwrap_or_default();
                let ph = last_measurement(record, |m| m.vessel == vessel && m.unit == Unit::Ph);
                // Burette used on this bottle: first reading before its first
                // dose, last after its last dose (the calculation's rule).
                let doses: Vec<usize> = record
                    .steps
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| {
                        matches!(&s.operation, Operation::Transfer { from, to, .. }
                        if from == TITRANT && to == vessel)
                    })
                    .map(|(i, _)| i)
                    .collect();
                let volume = |i: usize| {
                    record.steps[i]
                        .result
                        .measurements
                        .iter()
                        .find(|m| m.vessel == TITRANT && m.unit == Unit::CubicMetre)
                        .map(|m| m.value)
                };
                let used_ml = doses.first().zip(doses.last()).and_then(|(a, b)| {
                    let first = (0..*a).rev().find_map(volume)?;
                    let last = (*b + 1..record.steps.len()).rev().find_map(volume)?;
                    Some((first - last) * 1e6)
                });
                let ammonia = last_measurement(record, |m| {
                    m.instrument == lab::AMMONIA_ANALYSIS && m.vessel == vessel
                });
                bottles.insert(
                    code.into(),
                    json!({"ph": ph.map(|m| m.value), "used_ml": used_ml,
                        "ammonia_g_per_l": reading(ammonia)}),
                );
            }
            precipitate = reading(last_measurement(record, |m| {
                m.vessel == lab::FILTER && m.instrument == lab::BALANCE
            }));
        }
        let pilot = self.pilots.last().map(|run| {
            let r = &run.artifact;
            let read = |id: &str| reading(last_measurement(r, |m| m.instrument == id));
            let pilot_record = PreheaterPilotRecord::from_lab(r.clone()).ok();
            let per_kg = per_kg_liquor(
                last_measurement(r, |m| m.instrument == lab::PILOT_PREHEATER_CO2),
                pilot_record.as_ref().and_then(|p| p.conditions()),
                r,
            );
            json!({"preheater_co2_kg_per_day": read(lab::PILOT_PREHEATER_CO2),
                "preheater_co2_g_per_kg_liquor": per_kg,
                "lime_stage_carbonate_g_per_l": read(lab::PILOT_LIME_STAGE_CARBONATE),
                "limestone_kg_per_t": read(lab::PILOT_LIMESTONE),
                // R3c: 「回収率 %s%（±%s）」, from the ammonia readings (a
                // fraction; none for a pilot run before R3c).
                "recovery": read(chemifacta_lab::ammonia_recovery::PILOT_TOTAL_RECOVERY),
                "conditions": pilot_record.as_ref().and_then(|p| p.conditions().copied()),
                "day": run.day, "recorded": run.record.is_some()})
        });
        json!({"ok": true, "control": self.control, "bench": self.experiment.is_some(),
            "distillations_without_lime": without_lime, "distillations_with_lime": with_lime,
            "observations": observations, "bottles": bottles,
            "precipitate_kg": precipitate, "shelf": self.shelf(),
            "sample_ml": lab::SAMPLE_VOLUME_M3 * 1e6,
            "pilot": pilot, "pilot_count": self.pilots.len(),
            "last_record": self.last_record,
            "lab_lime_unvalidated": self.experiment.as_ref().is_some_and(crate::recovery_session::lime_is_unvalidated),
            "pilot_lime_unvalidated": self.pilots.last().is_some_and(|p| crate::recovery_session::lime_is_unvalidated(&p.artifact))})
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct PreheaterSession {
    file: PreheaterFile,
    live_lab: Option<Lab>,
    /// UI3: an experiment carried out on a copy off the main thread.
    work: Option<crate::background::Background<Result<(String, Vec<String>), Failure>>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for PreheaterSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: PreheaterFile::default(),
            live_lab: None,
            work: None,
            base,
        }
    }
}

impl PreheaterSession {
    fn bench_step<E: Into<Failure>>(
        &mut self,
        step: impl FnOnce(&mut Lab) -> Result<(), E>,
    ) -> Result<Value, Failure> {
        bench_step(&mut self.file, &mut self.live_lab, step)
    }
}

/// One step on the bench of `file` (the panel's, or a copy of it off the
/// main thread, UI3, whose bench is replayed from its record: the same
/// state).
fn bench_step<E: Into<Failure>>(
    file: &mut PreheaterFile,
    live_lab: &mut Option<Lab>,
    step: impl FnOnce(&mut Lab) -> Result<(), E>,
) -> Result<Value, Failure> {
    if live_lab.is_none() {
        *live_lab = Some(file.laboratory()?);
    }
    let experiment = live_lab.as_mut().ok_or("no active laboratory")?;
    if let Err(error) = step(experiment) {
        let failure: Failure = error.into();
        // A refused step leaves the bench as it was, so the shelf is the
        // stock the player still has.
        return Err(match failure {
            Failure::Stock { stock, .. } => Failure::Stock {
                stock,
                lime_left_g: file.lime_left_g(),
            },
            other => other,
        });
    }
    file.experiment = Some(experiment.record());
    Ok(file.state())
}

fn distill_without_lime_on(
    file: &mut PreheaterFile,
    live_lab: &mut Option<Lab>,
    conditions_json: &str,
    bottle_code: &str,
    gas_wash: bool,
) -> Result<Value, Failure> {
    let c = crate::recovery_session::parse_conditions(conditions_json)?;
    let vessel = bottle(bottle_code)?;
    bench_step(file, live_lab, |l| {
        lab::distill_without_lime(l, vessel, gas_wash, &c).map(|_| ())
    })
}

fn distill_with_lime_on(
    file: &mut PreheaterFile,
    live_lab: &mut Option<Lab>,
    conditions_json: &str,
    bottle_code: &str,
    gas_wash: bool,
    lime_g: f64,
) -> Result<Value, Failure> {
    let c = crate::recovery_session::parse_conditions(conditions_json)?;
    let vessel = bottle(bottle_code)?;
    bench_step(file, live_lab, |l| {
        lab::distill_with_lime(l, vessel, gas_wash, lime_g / 1000.0, &c).map(|_| ())
    })
}

fn weigh_precipitate_on(
    file: &mut PreheaterFile,
    live_lab: &mut Option<Lab>,
) -> Result<Value, Failure> {
    bench_step(file, live_lab, |l| {
        l.execute(Operation::Filter {
            from: lab::BARIUM.into(),
            filtrate: lab::FILTRATE.into(),
            paper: lab::FILTER.into(),
        })
        .map_err(reason)?;
        let tare = l
            .state()
            .vessels
            .get(lab::FILTER)
            .ok_or("filter missing")?
            .spec
            .tare_kg;
        l.execute(Operation::Measure {
            vessel: lab::FILTER.into(),
            instrument: lab::BALANCE.into(),
            tare_kg: tare,
        })
        .map(|_| ())
        .map_err(reason)
    })
}

fn pilot_on(file: &mut PreheaterFile, conditions_json: &str, day: i64) -> Result<Value, Failure> {
    let c = crate::recovery_session::parse_conditions(conditions_json)?;
    let day = u64::try_from(day).map_err(reason)?;
    let serial = file.serial.checked_add(1).ok_or("pilot ID overflow")?;
    let artifact = lab::run_preheater_pilot(&c, 100.0, serial).map_err(reason)?;
    file.pilots.push(PilotRun {
        day,
        prediction_epoch: file.prediction_epoch,
        artifact: artifact.record().clone(),
        record: None,
    });
    file.serial = serial;
    Ok(file.state())
}

type BenchMaker = fn(u64) -> Result<Lab, chemifacta_lab::LabError>;

/// UI1.1: whether `record`'s operations, replayed on `bench`, give the
/// readings the record holds at every step.
fn replays_on(record: &NotebookRecord, mut lab: Lab) -> bool {
    !record.steps.is_empty()
        && record.steps.iter().all(|step| {
            step.operation
                .to_lab()
                .ok()
                .and_then(|operation| lab.execute(operation).ok())
                .is_some_and(|result| result.player_view() == step.report)
        })
}

/// UI1.1: name the starting flask, never the calculated ammonia. The two
/// panel benches differ in their initial contents: only the mother liquor
/// contains sodium and carbonate. No composition is returned to Godot.
fn initial_bench_sample(record: &ExperimentRecord) -> Option<&'static str> {
    let flask = record
        .initial
        .vessels
        .get(chemifacta_lab::ammonia_recovery::FLASK)?;
    let contains = |formula| {
        flask
            .inventory
            .iter()
            .any(|a| a.formula == formula && a.mol > 0.0)
    };
    // Lab initialization normalizes formulas to Hill order and explicit charge.
    if contains("Na^1+") && ["CO2", "CHO3^1-", "CO3^2-"].into_iter().any(contains) {
        Some("liquor")
    } else if !contains("Na^1+") && contains("H4N^1+") && contains("Cl^1-") {
        Some("standard")
    } else {
        None
    }
}

/// The notebook saves only player-visible steps, not the starting bench.
/// Reconstruct the two supported initial states with the saved serial/seed,
/// retaining only the one whose complete replay matches the saved reports.
/// Then read its initial flask, without adding anything to the save format.
/// Ambiguous or unreproducible records stay unnamed.
fn bench_sample_of(record: &NotebookRecord) -> Option<&'static str> {
    let serial: u64 = record.metadata.aliquot.strip_prefix("r3a-")?.parse().ok()?;
    let candidates: [BenchMaker; 2] = [lab::standard_sample_lab, lab::mother_liquor_lab];
    let mut found = candidates.iter().filter_map(|make| {
        let bench = make(serial).ok()?;
        let sample = initial_bench_sample(&bench.record())?;
        replays_on(record, bench).then_some(sample)
    });
    match (found.next(), found.next()) {
        (Some(code), None) => Some(code),
        _ => None,
    }
}

fn conditions(text: &GString) -> Result<RecoveryConditions, String> {
    crate::recovery_session::parse_conditions(&text.to_string())
}

#[godot_api]
impl PreheaterSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.file.state())
    }

    /// A fresh bench: 10 mL of 「母液（炭酸化塔から）」, or (control) the
    /// ammonium chloride standard, with fresh acid bottles and stocks.
    #[func]
    fn new_bench(&mut self, control: bool) -> VarDictionary {
        response((|| {
            let serial = self
                .file
                .serial
                .checked_add(1)
                .ok_or("experiment ID overflow")?;
            let experiment = if control {
                lab::standard_sample_lab(serial)
            } else {
                lab::mother_liquor_lab(serial)
            }
            .map_err(reason)?;
            self.file.serial = serial;
            self.file.control = control;
            self.file.experiment = Some(experiment.record());
            self.live_lab = Some(experiment);
            self.file.experiment_prediction_epoch = self.file.prediction_epoch;
            Ok(self.file.state())
        })())
    }

    /// 「石灰を入れずに蒸留する」 into the "free"/"fixed" bottle;
    /// `gas_wash`: 「気体を水酸化バリウム水溶液に通す」.
    #[func]
    fn distill_without_lime(
        &mut self,
        conditions_json: GString,
        bottle_code: GString,
        gas_wash: bool,
    ) -> VarDictionary {
        response(distill_without_lime_on(
            &mut self.file,
            &mut self.live_lab,
            &conditions_json.to_string(),
            &bottle_code.to_string(),
            gas_wash,
        ))
    }

    /// 「石灰を加えて蒸留を続ける」 (`lime_g` of slaked lime, may be 0 to
    /// continue).
    #[func]
    fn distill_with_lime(
        &mut self,
        conditions_json: GString,
        bottle_code: GString,
        gas_wash: bool,
        lime_g: f64,
    ) -> VarDictionary {
        response(distill_with_lime_on(
            &mut self.file,
            &mut self.live_lab,
            &conditions_json.to_string(),
            &bottle_code.to_string(),
            gas_wash,
            lime_g,
        ))
    }

    #[func]
    fn titrate(&mut self, bottle_code: GString, dose_ml: f64) -> VarDictionary {
        response((|| {
            let vessel = bottle(&bottle_code.to_string())?;
            self.bench_step(|l| {
                lab::titrate_bottle(l, vessel, dose_ml / 1e6)
                    .map(|_| ())
                    .map_err(reason)
            })
        })())
    }

    /// The ammonia of one bottle (g/L of the sample) from the entered end
    /// point only.
    #[func]
    fn calculate(&mut self, bottle_code: GString, endpoint_ml: f64) -> VarDictionary {
        response((|| {
            let vessel = bottle(&bottle_code.to_string())?;
            self.bench_step(|l| {
                lab::calculate_ammonia(l, vessel, endpoint_ml / 1e6)
                    .map(|_| ())
                    .map_err(reason)
            })
        })())
    }

    /// Filter the barium hydroxide bottle and weigh the precipitate (the
    /// existing filter and balance).
    #[func]
    fn weigh_precipitate(&mut self) -> VarDictionary {
        response(weigh_precipitate_on(&mut self.file, &mut self.live_lab))
    }

    #[func]
    fn pilot_co2_scale(&self, record_id: i64) -> VarDictionary {
        response((|| {
            let id = u64::try_from(record_id).map_err(reason)?;
            let run = self
                .file
                .pilots
                .iter()
                .find(|run| run.record == Some(RecordId(id)))
                .ok_or("no pilot under this record")?;
            // The record was authenticated by a replay when it was loaded.
            let conditions = match run.artifact.steps.first().map(|step| &step.operation) {
                Some(Operation::RunPreheaterPilot { conditions, .. }) => Some(conditions),
                _ => None,
            };
            let scale = co2_g_per_kg_scale(conditions, &run.artifact)
                .ok_or("the record lacks the running time or the liquor mass")?;
            Ok(json!({"ok": true, "scale": scale}))
        })())
    }

    #[func]
    fn record_lab(&mut self, mut notebook: Gd<NotebookSession>, day: i64) -> VarDictionary {
        response((|| {
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let metadata = file.metadata(
                &note,
                u64::try_from(day).map_err(reason)?,
                crate::translation::saved::RECOVERY_METHOD_TITRATION,
            )?;
            let experiment = file.experiment.as_ref().ok_or("no laboratory record")?;
            let id = file
                .study
                .record_lab(&mut note, experiment, metadata, file.control)
                .map_err(reason)?;
            file.last_record = Some(id);
            file.record_prediction_epochs
                .insert(id, file.experiment_prediction_epoch);
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok": true, "record_id": id}))
        })())
    }

    #[func]
    fn create_claim(
        &mut self,
        mut notebook: Gd<NotebookSession>,
        statement: GString,
    ) -> VarDictionary {
        response((|| {
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let id = file
                .study
                .add_claim(&mut note, statement.to_string())
                .map_err(reason)?;
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok": true, "claim_id": id}))
        })())
    }

    /// Prospective prediction of the next calculated ammonia (g/L), or of
    /// the pilot's limestone (`pilot`, kg/t): expected ± tolerance.
    #[func]
    fn predict(
        &mut self,
        mut notebook: Gd<NotebookSession>,
        expected: f64,
        tolerance: f64,
        pilot: bool,
    ) -> VarDictionary {
        response((|| {
            if !tolerance.is_finite() || tolerance <= 0.0 {
                return Err("invalid prediction interval".into());
            }
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let (low, high) = ((expected - tolerance).max(0.0), expected + tolerance);
            let id = if pilot {
                file.study.predict_pilot(&mut note, low, high)
            } else {
                file.study.predict(&mut note, low, high)
            }
            .map_err(reason)?;
            file.prediction_epoch = file
                .prediction_epoch
                .checked_add(1)
                .ok_or("prediction ID overflow")?;
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok": true, "prediction_id": id}))
        })())
    }

    /// "validation", "reproduction" or "gas_wash" on the last record.
    #[func]
    fn link_evidence(&mut self, mut notebook: Gd<NotebookSession>, role: GString) -> VarDictionary {
        response((|| {
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let id = file.last_record.ok_or("no recorded observation")?;
            match role.to_string().as_str() {
                "validation" => {
                    if file.prediction_epoch == 0
                        || file.record_prediction_epochs.get(&id) != Some(&file.prediction_epoch)
                    {
                        return Err(
                            "prediction must precede the actual laboratory experiment".into()
                        );
                    }
                    file.study.validate(&mut note, id).map_err(reason)?;
                }
                "reproduction" => file.study.reproduce(&mut note, id).map_err(reason)?,
                "gas_wash" => file.study.link_gas_wash(&mut note, id).map_err(reason)?,
                _ => return Err("invalid evidence role".into()),
            }
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok": true}))
        })())
    }

    /// One pilot batch (10 kg of mother liquor water) of the still with the
    /// chosen conditions (`preheater_stages` included).
    #[func]
    fn run_pilot(&mut self, conditions_json: GString, day: i64) -> VarDictionary {
        response(pilot_on(&mut self.file, &conditions_json.to_string(), day))
    }

    /// UI3: the panel's experiment (`distill_without_lime`,
    /// `distill_with_lime`, `weigh_precipitate`, `run_pilot` with their
    /// arguments in `args`) carried out `days` times on a copy of the panel
    /// off the main thread (its bench replayed from its record); the panel
    /// is unchanged. `poll_work` returns `{"before", "stages"}` or the first
    /// failure, exactly as the synchronous call returns it.
    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, days: i64) -> VarDictionary {
        if self.work.is_some() {
            return response(Err(Failure::Other(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into(),
            )));
        }
        let before = serde_json::to_string(&self.file).unwrap_or_default();
        let (mut file, mut live) = (self.file.clone(), None::<Lab>);
        let action = action.to_string();
        let work = match crate::background::Arguments::read(&args) {
            Ok(args) => crate::background::Background::spawn("panel", move || {
                crate::background::panel_runs(days, || {
                    match action.as_str() {
                        "distill_without_lime" => distill_without_lime_on(
                            &mut file,
                            &mut live,
                            &args.text(0)?,
                            &args.text(1)?,
                            args.flag(2)?,
                        ),
                        "distill_with_lime" => distill_with_lime_on(
                            &mut file,
                            &mut live,
                            &args.text(0)?,
                            &args.text(1)?,
                            args.flag(2)?,
                            args.number(3)?,
                        ),
                        "weigh_precipitate" => weigh_precipitate_on(&mut file, &mut live),
                        "run_pilot" => pilot_on(&mut file, &args.text(0)?, args.whole(1)?),
                        _ => Err(Failure::Other(
                            crate::translation::source("RUST_COMMON_ERROR_INPUT").into(),
                        )),
                    }?;
                    Ok(serde_json::to_string(&file).unwrap_or_default())
                })
                .map(|stages| (before, stages))
            }),
            Err(e) => Ok(crate::background::Background::ready(Err(Failure::Other(e)))),
        };
        match work {
            Ok(work) => {
                self.work = Some(work);
                dictionary(json!({"ok": true}))
            }
            Err(e) => response(Err(Failure::Other(e))),
        }
    }

    #[func]
    fn poll_work(&mut self) -> VarDictionary {
        let Some(work) = self.work.as_mut() else {
            return response(Err(Failure::Other(
                crate::translation::source("RUST_PROCESS_ERROR_WORKER_MISSING").into(),
            )));
        };
        match work.poll() {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                self.work = None;
                response(result.map_err(Failure::Other).and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    /// 「この運転を研究ノートに記録」: pilot evidence when it followed the
    /// current prospective prediction, otherwise a record for the estimates.
    #[func]
    fn record_pilot(&mut self, mut notebook: Gd<NotebookSession>) -> VarDictionary {
        response((|| {
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let pilot = file.pilots.last().ok_or("no pilot run")?.clone();
            if pilot.record.is_some() {
                return Err("pilot already recorded".into());
            }
            let metadata = file.metadata(
                &note,
                pilot.day,
                crate::translation::saved::RECOVERY_PURPOSE,
            )?;
            let prospective =
                pilot.prediction_epoch != 0 && pilot.prediction_epoch == file.prediction_epoch;
            let (id, evidence) = match prospective.then(|| {
                file.study
                    .record_pilot(&mut note, &pilot.artifact, metadata.clone())
            }) {
                Some(Ok(id)) => (id, true),
                _ => (
                    file.study
                        .record_pilot_run(&mut note, &pilot.artifact, metadata)
                        .map_err(reason)?,
                    false,
                ),
            };
            file.pilots.last_mut().ok_or("no pilot run")?.record = Some(id);
            file.last_record = Some(id);
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok": true, "record_id": id, "evidence": evidence}))
        })())
    }

    /// 「あなたの記録からの推定：製品 1 t あたりの石灰石」 for pilot or plant
    /// conditions (kg/t, scale-free), or "unmeasured"/"unsupported".
    #[func]
    fn prediction_view(
        &self,
        notebook: Gd<NotebookSession>,
        conditions_json: GString,
    ) -> VarDictionary {
        response((|| {
            let c = conditions(&conditions_json)?;
            let note = notebook.bind();
            Ok(prediction_value(
                note.recovery_notebook()
                    .predict_limestone(&PreheaterQuery { conditions: c }),
            ))
        })())
    }

    /// R3c.1: 「あなたの記録からの推定：回収率 {:.2}%（±{:.2}%）」 for the pilot's
    /// conditions, from the mother-liquor pilots only
    /// (`predict_liquor_recovery`), or why there is none (R1's sentences).
    #[func]
    fn recovery_prediction_view(
        &self,
        notebook: Gd<NotebookSession>,
        conditions_json: GString,
    ) -> VarDictionary {
        response((|| {
            let c = conditions(&conditions_json)?;
            let note = notebook.bind();
            Ok(recovery_prediction_value(
                note.recovery_notebook()
                    .predict_liquor_recovery(&PreheaterQuery { conditions: c }),
            ))
        })())
    }

    /// R3c: 「あなたの記録からの推定：製品 1 t あたりの石灰石」 for a works
    /// (the location study and the construction): the works' own days when
    /// they give an estimate, otherwise the pilots' (never mixed). The value
    /// the works' costs use.
    #[func]
    fn works_prediction_view(
        &self,
        notebook: Gd<NotebookSession>,
        conditions_json: GString,
    ) -> VarDictionary {
        response((|| {
            let c = conditions(&conditions_json)?;
            let note = notebook.bind();
            Ok(prediction_value(
                note.recovery_notebook()
                    .predict_works_limestone(&PreheaterQuery { conditions: c }),
            ))
        })())
    }

    /// R3c: the location study's operating choices from the mother-liquor
    /// pilots run (「パイロットの記録（母液）：第 {} 日」), with their
    /// pre-heater trays.
    #[func]
    fn operating_choices(&self) -> VarDictionary {
        dictionary(self.file.operating_choices())
    }

    /// UI1.1: the sample a recorded bench started with, 「standard」 (the
    /// ammonium chloride standard) or 「liquor」 (the mother liquor); empty when
    /// the record does not tell (or is not a bench record). Read only: use
    /// the retained experiment's initial flask when it matches this record;
    /// otherwise replay both supported starting benches and use the initial
    /// contents of the uniquely matching one. Nothing is stored.
    #[func]
    fn bench_sample(&self, notebook: Gd<NotebookSession>, record_id: i64) -> GString {
        let note = notebook.bind();
        let sample = u64::try_from(record_id)
            .ok()
            .and_then(|id| note.recovery_notebook().record(RecordId(id)))
            .and_then(|record| self.file.bench_sample(record));
        GString::from(sample.unwrap_or(""))
    }

    #[func]
    fn study_state(&self, notebook: Gd<NotebookSession>) -> VarDictionary {
        let note = notebook.bind();
        let stage = self
            .file
            .study
            .assessment(note.recovery_notebook())
            .map(|a| a.stage)
            .unwrap_or(KnowledgeStage::Unobserved);
        dictionary(json!({"ok": true, "stage": stage, "text": stage_name(stage)}))
    }

    #[func]
    fn export_json(&self) -> GString {
        GString::from(&serde_json::to_string(&self.file).unwrap_or_default())
    }

    #[func]
    fn restore_json(&mut self, input: GString, notebook: Gd<NotebookSession>) -> VarDictionary {
        response((|| {
            let input = input.to_string();
            if input.len() > 8 * 1024 * 1024 {
                return Err("pre-heater archive too large".into());
            }
            let file: PreheaterFile = serde_json::from_str(&input).map_err(reason)?;
            let note = notebook.bind();
            let note = note.recovery_notebook();
            note.validate().map_err(reason)?;
            file.study.validate_state(note).map_err(reason)?;
            if file.experiment_prediction_epoch > file.prediction_epoch {
                return Err("invalid experiment prediction order".into());
            }
            for (id, epoch) in &file.record_prediction_epochs {
                if *epoch > file.prediction_epoch || note.record(*id).is_none() {
                    return Err("invalid recorded prediction order".into());
                }
            }
            if file.pilots.len() > 10000 || file.serial > i64::MAX as u64 {
                return Err("invalid pre-heater archive limits".into());
            }
            if let Some(id) = file.last_record
                && note.record(id).is_none()
            {
                return Err("missing last pre-heater record".into());
            }
            for run in &file.pilots {
                if run.prediction_epoch > file.prediction_epoch {
                    return Err("invalid pilot prediction order".into());
                }
                PreheaterPilotRecord::from_lab(run.artifact.clone()).map_err(reason)?;
                if let Some(id) = run.record {
                    let stored = note.record(id).ok_or("missing pilot record")?;
                    let public = chemifacta_research::NotebookRecord::from_lab(
                        &run.artifact,
                        stored.metadata.clone(),
                    )
                    .map_err(reason)?;
                    if public != *stored {
                        return Err("pilot record differs from authenticated replay".into());
                    }
                }
            }
            self.live_lab = file
                .experiment
                .as_ref()
                .map(Lab::replay)
                .transpose()
                .map_err(reason)?;
            self.file = file;
            Ok(self.file.state())
        })())
    }
}

pub(crate) fn prediction_value(prediction: LimestonePrediction) -> Value {
    match prediction {
        LimestonePrediction::Unmeasured => json!({"ok": true, "status": "unmeasured"}),
        LimestonePrediction::Unsupported => json!({"ok": true, "status": "unsupported"}),
        LimestonePrediction::Estimate {
            limestone_kg_per_t,
            standard_uncertainty,
            maximum_error,
            records,
        } => json!({"ok": true, "status": "estimate",
            "limestone_kg_per_t": limestone_kg_per_t,
            "standard_uncertainty": standard_uncertainty,
            "maximum_error": maximum_error, "records": records}),
    }
}

/// R3c.1: the pilot's recovery estimate with R1's sentences.
fn recovery_prediction_value(prediction: RecoveryPrediction) -> Value {
    match prediction {
        RecoveryPrediction::Unmeasured => json!({"ok": true, "status": "unmeasured",
            "text": crate::translation::source("RUST_RECOVERY_PREDICTION_UNMEASURED")}),
        RecoveryPrediction::Unsupported => json!({"ok": true, "status": "unsupported",
            "text": crate::translation::source("RUST_RECOVERY_PREDICTION_UNSUPPORTED")}),
        RecoveryPrediction::Estimate {
            fraction,
            standard_uncertainty,
            maximum_error,
            records,
        } => json!({"ok": true, "status": "estimate", "fraction": fraction,
            "standard_uncertainty": standard_uncertainty, "maximum_error": maximum_error,
            "records": records,
            "text": crate::translation::format_source("RUST_RECOVERY_PREDICTION_ESTIMATE", &[
                ("{:.2}", format!("{:.2}", fraction * 100.0)),
                ("{:.2}", crate::translation::uncertainty_number(standard_uncertainty * 100.0))])}),
    }
}

fn stage_name(stage: KnowledgeStage) -> &'static str {
    match stage {
        KnowledgeStage::Unobserved => crate::translation::source("RUST_NOTEBOOK_STAGE_UNOBSERVED"),
        KnowledgeStage::Observed => crate::translation::source("RUST_NOTEBOOK_STAGE_OBSERVED"),
        KnowledgeStage::Candidate => crate::translation::source("RUST_NOTEBOOK_STAGE_CANDIDATE"),
        KnowledgeStage::Verified => crate::translation::source("RUST_NOTEBOOK_STAGE_VERIFIED"),
        KnowledgeStage::Reproducible => {
            crate::translation::source("RUST_NOTEBOOK_STAGE_REPRODUCIBLE")
        }
        KnowledgeStage::IndustrialEstablished => {
            crate::translation::source("RUST_NOTEBOOK_STAGE_INDUSTRIAL")
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Why a call was refused. A finite stock running out (R3b.1) is told apart
/// by the lab's error type, not by its message; the screen words it.
enum Failure {
    Other(String),
    Stock {
        stock: chemifacta_lab::Stock,
        lime_left_g: f64,
    },
}

impl From<String> for Failure {
    fn from(text: String) -> Self {
        Failure::Other(text)
    }
}

impl From<&str> for Failure {
    fn from(text: &str) -> Self {
        Failure::Other(text.into())
    }
}

impl From<chemifacta_lab::LabError> for Failure {
    fn from(error: chemifacta_lab::LabError) -> Self {
        match error {
            chemifacta_lab::LabError::InsufficientStock(stock) => Failure::Stock {
                stock,
                lime_left_g: 0.0,
            },
            other => Failure::Other(other.to_string()),
        }
    }
}

fn response(value: Result<Value, Failure>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Failure::Stock { stock, lime_left_g }) => {
            godot_warn!("R3b.1 diagnostic: finite {stock} stock insufficient");
            // `stock` is a code for the screen; `lime_left_g` is the lime
            // still on the shelf (a reading of the bench, not a model value).
            dictionary(json!({"ok": false, "error": {"kind": "Stock",
                "stock": match stock {
                    chemifacta_lab::Stock::Lime => "lime",
                    chemifacta_lab::Stock::BoilerWater => "boiler_water",
                },
                "lime_left_g": lime_left_g,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}}))
        }
        Err(Failure::Other(error)) => {
            godot_warn!("R3a diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Preheater",
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}}))
        }
    }
}

fn dictionary(value: Value) -> VarDictionary {
    crate::lab_session::dictionary(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bench_conditions() -> RecoveryConditions {
        RecoveryConditions {
            temperature_k: 373.15,
            steam_ratio_kg_per_kg_water: 1.0,
            contact_time_s: 1800.0,
            ..Default::default()
        }
    }

    /// UI1.1: a notebook record of `lab`'s steps with the panel's aliquot name.
    fn bench_record(lab: &Lab, serial: u64) -> NotebookRecord {
        NotebookRecord::from_lab(
            &lab.record(),
            RecordMetadata {
                id: RecordId(1),
                date: GameDateTime {
                    day: 1,
                    second_of_day: 0,
                },
                purpose: crate::translation::saved::RECOVERY_PURPOSE.into(),
                method: crate::translation::saved::RECOVERY_METHOD_TITRATION.into(),
                aliquot: format!("r3a-{serial}"),
                conditions: BTreeMap::new(),
                notes: String::new(),
            },
        )
        .unwrap()
    }

    #[test]
    fn bench_samples_are_named_before_any_calculation() {
        // Before any calculation: the standard and the mother liquor, one
        // distillation with the gas through barium hydroxide.
        let mut standard = lab::standard_sample_lab(5).unwrap();
        lab::distill_without_lime(&mut standard, lab::ABSORBER_FREE, true, &bench_conditions())
            .unwrap();
        let mut liquor = lab::mother_liquor_lab(7).unwrap();
        lab::distill_without_lime(&mut liquor, lab::ABSORBER_FREE, true, &bench_conditions())
            .unwrap();
        assert_eq!(
            bench_sample_of(&bench_record(&standard, 5)),
            Some("standard")
        );
        assert_eq!(bench_sample_of(&bench_record(&liquor, 7)), Some("liquor"));
        // Not a panel's aliquot name: unknown.
        let mut other = bench_record(&liquor, 7);
        other.metadata.aliquot = "sample-7".into();
        assert_eq!(bench_sample_of(&other), None);
    }

    fn bench_with_zero_ammonia(
        make: BenchMaker,
        serial: u64,
        gas_wash: bool,
    ) -> (PreheaterFile, NotebookRecord) {
        let mut bench = make(serial).unwrap();
        // The free bottle receives the distillate; the fixed bottle still
        // holds acid. With a gas wash the public reports distinguish samples.
        lab::distill_without_lime(
            &mut bench,
            lab::ABSORBER_FREE,
            gas_wash,
            &bench_conditions(),
        )
        .unwrap();
        // The empty fixed bottle gives a calculated zero within the burette
        // error, even though the flask can contain the mother liquor.
        lab::titrate_bottle(&mut bench, lab::ABSORBER_FIXED, 99.99e-6).unwrap();
        lab::calculate_ammonia(&mut bench, lab::ABSORBER_FIXED, 100.0e-6).unwrap();
        let record = bench_record(&bench, serial);
        let value = &record.steps.last().unwrap().report.measurements[0];
        assert!(value.value.abs() <= value.maximum_error);
        let file = PreheaterFile {
            serial,
            experiment: Some(bench.record()),
            last_record: Some(record.metadata.id),
            ..Default::default()
        };
        (file, record)
    }

    #[test]
    fn mother_liquor_is_named_from_the_initial_flask_even_when_ammonia_is_zero() {
        let (file, record) = bench_with_zero_ammonia(lab::mother_liquor_lab, 11, true);
        let saved = serde_json::to_string(&(&file, &record)).unwrap();
        assert_eq!(file.bench_sample(&record), Some("liquor"));
        assert_eq!(bench_sample_of(&record), Some("liquor"));
        assert_eq!(serde_json::to_string(&(&file, &record)).unwrap(), saved);
    }

    #[test]
    fn standard_is_named_from_the_initial_flask_after_calculation() {
        let (file, record) = bench_with_zero_ammonia(lab::standard_sample_lab, 12, true);
        assert_eq!(file.bench_sample(&record), Some("standard"));
        assert_eq!(bench_sample_of(&record), Some("standard"));
    }

    #[test]
    fn identical_public_reports_need_the_retained_initial_flask_or_stay_unnamed() {
        let (mut liquor, record) = bench_with_zero_ammonia(lab::mother_liquor_lab, 13, false);
        let (standard, standard_record) =
            bench_with_zero_ammonia(lab::standard_sample_lab, 13, false);
        assert_eq!(record.steps, standard_record.steps);
        assert_eq!(liquor.bench_sample(&record), Some("liquor"));
        assert_eq!(standard.bench_sample(&standard_record), Some("standard"));
        assert_eq!(bench_sample_of(&record), None);
        assert_eq!(bench_sample_of(&standard_record), None);

        // Running a pilot advances the shared serial before this bench is
        // recorded again; the retained last_record ID still binds its source.
        liquor.serial = 14;
        let mut recorded_after_pilot = record.clone();
        recorded_after_pilot.metadata.aliquot = "r3a-14".into();
        assert_eq!(liquor.bench_sample(&recorded_after_pilot), Some("liquor"));

        // A new bench no longer supplies this record's starting flask, even
        // if the still-retained last_record ID is the same.
        liquor.serial = 15;
        liquor.experiment = Some(lab::standard_sample_lab(15).unwrap().record());
        assert_eq!(liquor.bench_sample(&record), None);
        assert_eq!(liquor.bench_sample(&recorded_after_pilot), None);
    }

    #[test]
    fn public_state_holds_no_model_truth() {
        let mut file = PreheaterFile::default();
        let mut experiment = lab::mother_liquor_lab(1).unwrap();
        lab::distill_without_lime(
            &mut experiment,
            lab::ABSORBER_FREE,
            true,
            &bench_conditions(),
        )
        .unwrap();
        file.experiment = Some(experiment.record());
        let pilot = lab::run_preheater_pilot(
            &RecoveryConditions {
                preheater_stages: 2,
                ..RecoveryConditions::improved()
            },
            100.0,
            2,
        )
        .unwrap();
        file.pilots.push(PilotRun {
            day: 1,
            prediction_epoch: 0,
            artifact: pilot.record().clone(),
            record: None,
        });
        let state = file.state();
        let public = state.to_string();
        for secret in [
            "preheater_co2_mol",
            "preheater_nh3_mol",
            "lime_stage_carbonate_mol",
            "recovered_nh3",
            "recovery_fraction",
            "BaCO",
        ] {
            assert!(!public.contains(secret), "{secret} in {public}");
        }
        assert_eq!(state["observations"][0]["code"], "white_precipitate");
        assert!(state["bottles"]["free"]["ammonia_g_per_l"].is_null());
        assert!(state["pilot"]["limestone_kg_per_t"]["value"].is_number());
        assert_eq!(state["pilot"]["conditions"]["preheater_stages"], 2);
        // 「母液 1 kg あたり」: the day reading converted with the batch's own
        // running time and the liquor it started with (both pilot inputs).
        let per_day = state["pilot"]["preheater_co2_kg_per_day"]["value"]
            .as_f64()
            .unwrap();
        let per_kg = state["pilot"]["preheater_co2_g_per_kg_liquor"]["value"]
            .as_f64()
            .unwrap();
        let record = &file.pilots[0].artifact;
        let seconds = PreheaterPilotRecord::from_lab(record.clone())
            .unwrap()
            .conditions()
            .unwrap()
            .residence_seconds()
            .unwrap();
        let liquor = liquor_kg(record).unwrap();
        assert!(liquor > 10.0, "the batch holds 10 kg of water: {liquor}");
        assert!((per_kg - per_day * seconds / 86_400.0 / liquor * 1000.0).abs() < 1e-9);
        assert!(
            per_kg > 0.0,
            "two stages drive carbon dioxide off: {per_kg}"
        );
        // R3c: 「回収率 %s%（±%s）」 is the pilot's reading from the ammonia
        // readings (never the model's value).
        let reading = PreheaterPilotRecord::from_lab(record.clone())
            .unwrap()
            .readings()
            .iter()
            .find(|m| m.instrument == chemifacta_lab::ammonia_recovery::PILOT_TOTAL_RECOVERY)
            .unwrap()
            .clone();
        assert_eq!(state["pilot"]["recovery"]["value"], reading.value);
        assert_eq!(
            state["pilot"]["recovery"]["standard_uncertainty"],
            reading.standard_uncertainty
        );
        // R3c: the location study's choice of this pilot's conditions.
        let choices = file.operating_choices();
        assert_eq!(
            choices["choices"][0]["label"],
            crate::translation::format_source(
                "RUST_PREHEATER_CONDITIONS_PILOT",
                &[("{}", "1".into())]
            )
        );
        assert_eq!(choices["choices"][0]["conditions"]["preheater_stages"], 2);
    }

    #[test]
    fn a_short_stock_is_told_by_the_error_type_not_the_message() {
        use chemifacta_lab::{LabError, Stock};
        assert!(matches!(
            Failure::from(LabError::InsufficientStock(Stock::Lime)),
            Failure::Stock {
                stock: Stock::Lime,
                ..
            }
        ));
        // The same words in another error do not count as a short stock.
        assert!(matches!(
            Failure::from(LabError::Invalid("finite lime stock insufficient".into())),
            Failure::Other(_)
        ));
        assert!(matches!(Failure::from("text"), Failure::Other(_)));
    }

    #[test]
    fn the_pilot_recovery_estimate_uses_r1_sentences() {
        assert_eq!(
            recovery_prediction_value(RecoveryPrediction::Unmeasured)["text"],
            crate::translation::source("RUST_RECOVERY_PREDICTION_UNMEASURED")
        );
        assert_eq!(
            recovery_prediction_value(RecoveryPrediction::Unsupported)["text"],
            crate::translation::source("RUST_RECOVERY_PREDICTION_UNSUPPORTED")
        );
        let estimate = recovery_prediction_value(RecoveryPrediction::Estimate {
            fraction: 0.90591,
            standard_uncertainty: 0.000025,
            maximum_error: 0.00004,
            records: vec![RecordId(3)],
        });
        assert_eq!(
            estimate["text"],
            crate::translation::format_source(
                "RUST_RECOVERY_PREDICTION_ESTIMATE",
                &[("{:.2}", "90.59".into()), ("{:.2}", "0.003".into())]
            )
        );
        assert_eq!(estimate["fraction"], 0.90591);
    }

    #[test]
    fn predictions_are_never_filled_with_model_values() {
        assert_eq!(
            prediction_value(LimestonePrediction::Unmeasured)["status"],
            "unmeasured"
        );
        assert_eq!(
            prediction_value(LimestonePrediction::Unsupported)["status"],
            "unsupported"
        );
        let note = Notebook::default();
        assert_eq!(
            note.predict_limestone(&PreheaterQuery {
                conditions: RecoveryConditions::improved()
            }),
            LimestonePrediction::Unmeasured
        );
    }
}
