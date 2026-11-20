//! R1 orchestration boundary: observable laboratory records and shared M4 notes.
//! Complete laboratory/pilot artifacts remain in the backend archive.
use std::collections::BTreeMap;

use chemifacta_core::ammonia_recovery::{ContactorDesign, RecoveryConditions};
use chemifacta_lab::{ExperimentRecord, Lab, Unit, ammonia_recovery as lab};
use chemifacta_research::{
    GameDateTime, KnowledgeStage, Notebook, RecordId, RecordMetadata,
    ammonia_recovery::{
        RecoveryPrediction, RecoveryPredictionQuery, RecoveryPredictionScope, RecoveryStudy,
    },
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::notebook_session::NotebookSession;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pilot {
    day: u64,
    prediction_epoch: u64,
    artifact: lab::RecoveryPilotRecord,
    record: Option<RecordId>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoveryFile {
    conditions: RecoveryConditions,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    efficiency_study: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    hetp_study: bool,
    serial: u64,
    prediction_epoch: u64,
    experiment_prediction_epoch: u64,
    record_prediction_epochs: BTreeMap<RecordId, u64>,
    experiment: Option<ExperimentRecord>,
    blank: bool,
    study: RecoveryStudy,
    last_record: Option<RecordId>,
    record_conditions: BTreeMap<RecordId, RecoveryConditions>,
    pilots: Vec<Pilot>,
}

impl RecoveryFile {
    fn metadata(&self, note: &Notebook, day: u64) -> Result<RecordMetadata, String> {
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
            method: crate::translation::saved::RECOVERY_METHOD_TITRATION.into(),
            aliquot: format!("r1-{}", self.serial),
            conditions: BTreeMap::new(),
            notes: String::new(),
        })
    }

    fn laboratory(&self) -> Result<Lab, String> {
        Lab::replay(self.experiment.as_ref().ok_or("no distillation")?).map_err(reason)
    }

    fn state(&self) -> Value {
        let mut ph = None;
        let mut initial_volume = None;
        let mut last_volume = None;
        let mut recovery = None;
        if let Some(record) = &self.experiment {
            for measurement in record.steps.iter().flat_map(|s| &s.result.measurements) {
                if measurement.unit == Unit::Ph && measurement.vessel == lab::ABSORBER {
                    ph = Some(measurement.value);
                }
                if measurement.unit == Unit::CubicMetre && measurement.vessel == lab::TITRANT {
                    initial_volume.get_or_insert(measurement.value);
                    last_volume = Some(measurement.value);
                }
                if measurement.unit == Unit::Fraction && measurement.instrument == lab::ANALYSIS {
                    recovery = Some(measurement);
                }
            }
        }
        let used_ml = initial_volume
            .zip(last_volume)
            .map(|(first, last)| (first - last) * 1e6);
        let mut lab_text = String::new();
        if self.experiment.is_some() {
            lab_text.push_str(crate::translation::source(
                "RUST_RECOVERY_OBSERVATION_GAS_STOPPED",
            ));
        }
        if let (Some(ph), Some(volume)) = (ph, used_ml) {
            lab_text.push_str(&crate::translation::format_source(
                "RUST_RECOVERY_LAB_ENDPOINT",
                &[
                    ("{ph:.2}", format!("{ph:.2}")),
                    ("{volume:.2}", format!("{volume:.2}")),
                ],
            ));
        }
        if let Some(measured) = recovery {
            lab_text.push_str(&crate::translation::format_source(
                "RUST_RECOVERY_LAB_MEASURED",
                &[
                    (
                        "{:.6}",
                        format!("{:.6}", measured.value * lab::INITIAL_AMMONIUM_MOL),
                    ),
                    ("{:.3}", format!("{:.3}", lab::INITIAL_AMMONIUM_MOL)),
                    ("{:.2}", format!("{:.2}", measured.value * 100.0)),
                ],
            ));
        }
        let pilot_text = self
            .pilots
            .last()
            .and_then(|pilot| {
                let p = pilot.artifact.evaluation().ok()?;
                let seconds = pilot.artifact.run_seconds().max(1.0);
                Some(crate::translation::format_source(
                    "RUST_RECOVERY_PILOT_SUMMARY",
                    &[
                        ("{:.2}", format!("{:.2}", p.recovery_fraction * 100.0)),
                        (
                            "{ammonia_loss}",
                            crate::translation::mass_number(
                                (p.residual_ammonia_mol + p.vent_nh3_mol) * 0.01703052 * 86400.0
                                    / seconds,
                            ),
                        ),
                        (
                            "{vent_loss}",
                            crate::translation::mass_number(
                                p.vent_nh3_mol * 0.01703052 * 86400.0 / seconds,
                            ),
                        ),
                        (
                            "{:.3}",
                            format!("{:.3}", p.heat_required_j / seconds / 1000.0),
                        ),
                    ],
                ))
            })
            .unwrap_or_default();
        let measured = |instrument: &str| {
            self.experiment.as_ref().and_then(|record| {
                record
                    .steps
                    .iter()
                    .flat_map(|s| &s.result.measurements)
                    .find(|m| m.instrument == instrument)
            })
        };
        let inlet = measured(lab::TOWER_INLET_CONCENTRATION);
        let outlet = measured(lab::TOWER_OUTLET_CONCENTRATION);
        let efficiency = measured(lab::TOWER_EFFICIENCY);
        let hetp = measured(lab::TOWER_HETP);
        let mut tower_text = String::new();
        if let (Some(inlet), Some(outlet)) = (inlet, outlet) {
            tower_text = crate::translation::format_source(
                "RUST_RECOVERY_TOWER_CONCENTRATIONS",
                &[
                    ("{:.6}", format!("{:.6}", inlet.value)),
                    ("{:.6}", format!("{:.6}", outlet.value)),
                ],
            );
        }
        if let Some(m) = efficiency {
            tower_text.push_str(&crate::translation::format_source(
                "RUST_RECOVERY_TOWER_EFFICIENCY",
                &[
                    ("{:.4}", format!("{:.4}", m.value)),
                    ("{:.4}", format!("{:.4}", m.standard_uncertainty)),
                ],
            ));
        }
        if let Some(m) = hetp {
            tower_text.push_str(&crate::translation::format_source(
                "RUST_RECOVERY_TOWER_HETP",
                &[
                    ("{:.4}", format!("{:.4}", m.value)),
                    ("{:.4}", format!("{:.4}", m.standard_uncertainty)),
                ],
            ));
        }
        json!({"ok":true,"conditions":self.conditions,"default_conditions":initial_conditions(),
            "lab_text":lab_text,"pilot_text":pilot_text,"ph":ph,"used_ml":used_ml,
            "measured_recovery":recovery.map(|m|m.value),"blank":self.blank,"last_record":self.last_record,
            "pilot_count":self.pilots.len(),"tower_text":tower_text,
            "lab_lime_unvalidated": self.experiment.as_ref().is_some_and(lime_is_unvalidated),
            "pilot_lime_unvalidated": self.pilots.last().is_some_and(|p| lime_is_unvalidated(p.artifact.record())),
            "tower_efficiency":efficiency.map(|m| m.value), "tower_hetp_m":hetp.map(|m|m.value),
            "efficiency_study":self.efficiency_study,"hetp_study":self.hetp_study})
    }
}

/// Public model-scope marker only; never exposes kinetic constants or residue.
pub(crate) fn lime_is_unvalidated(record: &ExperimentRecord) -> bool {
    record.steps.iter().rev().flat_map(|s| s.result.warnings.iter().rev()).find_map(|w| {
        if let chemifacta_lab::Warning::AmmoniaRecovery(e) = w {
            Some(e.lime_model_quality == Some(chemifacta_core::ammonia_recovery::LimeModelQuality::UnvalidatedElectrolyteExtrapolation))
        } else { None }
    }).unwrap_or(false)
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct RecoverySession {
    file: RecoveryFile,
    live_lab: Option<Lab>,
    /// UI3: an experiment carried out on a copy off the main thread.
    work: Option<crate::background::Background<Result<(String, Vec<String>), String>>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for RecoverySession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: RecoveryFile {
                conditions: initial_conditions(),
                ..Default::default()
            },
            live_lab: None,
            work: None,
            base,
        }
    }
}

#[godot_api]
impl RecoverySession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.file.state())
    }

    #[func]
    fn improved_conditions(&self) -> GString {
        GString::from(&serde_json::to_string(&RecoveryConditions::improved()).unwrap_or_default())
    }

    #[func]
    fn set_conditions(&mut self, input: GString) -> VarDictionary {
        response((|| {
            self.file.conditions = parse_conditions(&input.to_string())?;
            Ok(self.file.state())
        })())
    }

    #[func]
    fn distill(&mut self, input: GString, blank: bool, solution_ml: f64) -> VarDictionary {
        response(distill_on(
            &mut self.file,
            &mut self.live_lab,
            &input.to_string(),
            blank,
            solution_ml,
        ))
    }

    #[func]
    fn run_test_tower(&mut self, input: GString, blank: bool) -> VarDictionary {
        response(test_tower_on(
            &mut self.file,
            &mut self.live_lab,
            &input.to_string(),
            blank,
        ))
    }

    #[func]
    fn prediction_view(
        &self,
        notebook: Gd<NotebookSession>,
        input: GString,
        total: bool,
    ) -> VarDictionary {
        response((|| {
            let conditions = parse_conditions(&input.to_string())?;
            let query = RecoveryPredictionQuery {
                conditions,
                scope: if total {
                    RecoveryPredictionScope::Total
                } else {
                    RecoveryPredictionScope::Stripping
                },
                feed_water_kg: if total { 10.0 } else { 0.1 },
                feed_ammonia_mol_per_kg_water: 0.1,
            };
            let prediction = notebook.bind().recovery_notebook().predict_recovery(&query);
            Ok(prediction_value(prediction))
        })())
    }

    #[func]
    fn titrate(&mut self, dose_ml: f64) -> VarDictionary {
        response((|| {
            if self.live_lab.is_none() {
                self.live_lab = Some(self.file.laboratory()?);
            }
            let experiment = self.live_lab.as_mut().ok_or("no active laboratory")?;
            lab::titrate(experiment, dose_ml / 1e6).map_err(reason)?;
            self.file.experiment = Some(experiment.record());
            Ok(self.file.state())
        })())
    }

    #[func]
    fn calculate_recovery(&mut self, endpoint_ml: f64) -> VarDictionary {
        response((|| {
            if self.live_lab.is_none() {
                self.live_lab = Some(self.file.laboratory()?);
            }
            let experiment = self.live_lab.as_mut().ok_or("no active laboratory")?;
            lab::calculate_recovery(experiment, endpoint_ml / 1e6).map_err(reason)?;
            self.file.experiment = Some(experiment.record());
            Ok(self.file.state())
        })())
    }

    #[func]
    fn record_lab(&mut self, mut notebook: Gd<NotebookSession>, day: i64) -> VarDictionary {
        response((|| {
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let mut metadata = file.metadata(&note, u64::try_from(day).map_err(reason)?)?;
            if file.experiment.as_ref().is_some_and(|r| {
                r.steps.iter().any(|s| {
                    matches!(
                        s.operation,
                        chemifacta_lab::Operation::RunAmmoniaTestTower { .. }
                    )
                })
            }) {
                metadata.method = crate::translation::saved::RECOVERY_METHOD_TEST_TOWER.into();
            }
            let experiment = file.experiment.as_ref().ok_or("no laboratory record")?;
            let id = file
                .study
                .record_lab(&mut note, experiment, metadata, file.blank)
                .map_err(reason)?;
            if !file.blank {
                let recorded = *note
                    .recovery_conditions(id)
                    .ok_or("missing recorded conditions")?;
                file.record_conditions.insert(id, recorded);
            }
            file.last_record = Some(id);
            file.record_prediction_epochs
                .insert(id, file.experiment_prediction_epoch);
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok":true,"record_id":id}))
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
            file.efficiency_study = file
                .study
                .latest_record()
                .and_then(|record| file.study.reading(record).ok())
                .and_then(|source| {
                    note.record(source.record)
                        .and_then(|r| r.steps.get(source.step))
                })
                .is_some_and(|step| {
                    step.report.measurements.iter().any(|m| {
                        m.instrument == lab::TOWER_EFFICIENCY || m.instrument == lab::TOWER_HETP
                    })
                });
            file.hetp_study = file
                .study
                .latest_record()
                .and_then(|record| file.study.reading(record).ok())
                .and_then(|source| {
                    note.record(source.record)
                        .and_then(|r| r.steps.get(source.step))
                })
                .is_some_and(|step| {
                    step.report
                        .measurements
                        .iter()
                        .any(|m| m.instrument == lab::TOWER_HETP)
                });
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok":true,"claim_id":id}))
        })())
    }

    #[func]
    fn predict(
        &mut self,
        mut notebook: Gd<NotebookSession>,
        expected: f64,
        tolerance: f64,
    ) -> VarDictionary {
        response((|| {
            if !tolerance.is_finite() || tolerance <= 0.0 {
                return Err("invalid prediction interval".into());
            }
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let id = file
                .study
                .predict(
                    &mut note,
                    (expected - tolerance).max(0.0),
                    if file.hetp_study {
                        expected + tolerance
                    } else {
                        (expected + tolerance).min(1.0)
                    },
                )
                .map_err(reason)?;
            file.prediction_epoch = file
                .prediction_epoch
                .checked_add(1)
                .ok_or("prediction ID overflow")?;
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok":true,"prediction_id":id}))
        })())
    }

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
                "observation" => {}
                _ => return Err("invalid evidence role".into()),
            }
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok":true}))
        })())
    }

    #[func]
    fn run_pilot(&mut self, input: GString, day: i64) -> VarDictionary {
        response(pilot_on(&mut self.file, &input.to_string(), day))
    }

    /// UI3: the panel's experiment (`distill`, `run_test_tower`,
    /// `run_pilot` with their arguments in `args`) carried out `days` times on
    /// a copy of the panel off the main thread; the panel is unchanged.
    /// `poll_work` returns `{"before", "stages"}` (the exports before and after
    /// each run, as the synchronous request reads them) or the first
    /// failure, exactly as the synchronous call returns it.
    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, days: i64) -> VarDictionary {
        if self.work.is_some() {
            return response(Err(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into()
            ));
        }
        let before = serde_json::to_string(&self.file).unwrap_or_default();
        // These experiments build a fresh apparatus and never read the live
        // laboratory (they only replace it), so the copy needs none.
        let (mut file, mut live) = (self.file.clone(), None::<Lab>);
        let action = action.to_string();
        let work = match crate::background::Arguments::read(&args) {
            Ok(args) => crate::background::Background::spawn("panel", move || {
                crate::background::panel_runs(days, || {
                    match action.as_str() {
                        "distill" => distill_on(
                            &mut file,
                            &mut live,
                            &args.text(0)?,
                            args.flag(1)?,
                            args.number(2)?,
                        ),
                        "run_test_tower" => {
                            test_tower_on(&mut file, &mut live, &args.text(0)?, args.flag(1)?)
                        }
                        "run_pilot" => pilot_on(&mut file, &args.text(0)?, args.whole(1)?),
                        _ => Err(crate::translation::source("RUST_COMMON_ERROR_INPUT").into()),
                    }?;
                    Ok(serde_json::to_string(&file).unwrap_or_default())
                })
                .map(|stages| (before, stages))
            }),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => {
                self.work = Some(work);
                dictionary(json!({"ok": true}))
            }
            Err(e) => response(Err(e)),
        }
    }

    #[func]
    fn poll_work(&mut self) -> VarDictionary {
        let Some(work) = self.work.as_mut() else {
            return response(Err(crate::translation::source(
                "RUST_PROCESS_ERROR_WORKER_MISSING",
            )
            .into()));
        };
        match work.poll() {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                self.work = None;
                response(result.and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    #[func]
    fn record_pilot(&mut self, mut notebook: Gd<NotebookSession>) -> VarDictionary {
        response((|| {
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let pilot = file.pilots.last().ok_or("no pilot run")?.clone();
            if pilot.record.is_some() {
                return Err("pilot already recorded".into());
            }
            if pilot.prediction_epoch == 0 || pilot.prediction_epoch != file.prediction_epoch {
                return Err("prediction must precede the actual pilot run".into());
            }
            let mut metadata = file.metadata(&note, pilot.day)?;
            metadata.method = crate::translation::saved::RECOVERY_PURPOSE.into();
            let id = file
                .study
                .record_pilot(&mut note, &pilot.artifact, metadata)
                .map_err(reason)?;
            file.pilots.last_mut().ok_or("no pilot run")?.record = Some(id);
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok":true,"record_id":id}))
        })())
    }

    #[func]
    fn study_state(&self, notebook: Gd<NotebookSession>) -> VarDictionary {
        let note = notebook.bind();
        let assessment = self.file.study.assessment(note.recovery_notebook()).ok();
        let stage = assessment
            .as_ref()
            .map(|a| a.stage)
            .unwrap_or(KnowledgeStage::Unobserved);
        dictionary(
            json!({"ok":true,"stage":stage,"text":stage_name(stage),"assessment":assessment}),
        )
    }

    #[func]
    fn operating_choices(&self, notebook: Gd<NotebookSession>) -> VarDictionary {
        let note = notebook.bind();
        let note = note.recovery_notebook();
        let mut choices = vec![
            json!({"label":crate::translation::source("RUST_RECOVERY_CONDITIONS_DEFAULT"),"conditions":initial_conditions()}),
        ];
        for claim in note.claims() {
            if !matches!(
                note.assess_claim(claim.id).map(|a| a.stage),
                Ok(KnowledgeStage::Verified
                    | KnowledgeStage::Reproducible
                    | KnowledgeStage::IndustrialEstablished)
            ) {
                continue;
            }
            for evidence in claim.evidence() {
                if let Some(conditions) = self.file.record_conditions.get(&evidence.source.record) {
                    choices.push(json!({"label":crate::translation::format_source("RUST_RECOVERY_CONDITIONS_NOTEBOOK", &[("{}", claim.statement.to_string())]),"conditions":RecoveryConditions { absorber: Default::default(), ..*conditions }}));
                    break;
                }
            }
        }
        for pilot in &self.file.pilots {
            if let Ok(evaluation) = pilot.artifact.evaluation() {
                choices.push(json!({"label":crate::translation::format_source("RUST_RECOVERY_CONDITIONS_PILOT", &[("{}", format!("{}", pilot.day))]),"conditions":evaluation.conditions}));
            }
        }
        dictionary(json!({"ok":true,"choices":choices}))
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
                return Err("recovery archive too large".into());
            }
            let file: RecoveryFile = serde_json::from_str(&input).map_err(reason)?;
            file.conditions.validate().map_err(reason)?;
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
            if let Some(record) = &file.experiment {
                Lab::replay(record).map_err(reason)?;
            }
            for (id, conditions) in &file.record_conditions {
                conditions.validate().map_err(reason)?;
                if note.recovery_conditions(*id) != Some(conditions) {
                    return Err("recovery record conditions mismatch".into());
                }
            }
            if file.pilots.len() > 10000 || file.serial > i64::MAX as u64 {
                return Err("invalid recovery archive limits".into());
            }
            if let Some(id) = file.last_record
                && note.record(id).is_none()
            {
                return Err("missing last recovery record".into());
            }
            for pilot in &file.pilots {
                if pilot.prediction_epoch > file.prediction_epoch {
                    return Err("invalid pilot prediction order".into());
                }
                pilot.artifact.validate().map_err(reason)?;
                if let Some(id) = pilot.record {
                    let summary = note
                        .recovery_pilot(id)
                        .ok_or("missing pilot notebook summary")?;
                    let evaluation = pilot.artifact.evaluation().map_err(reason)?;
                    if note.recovery_conditions(id) != Some(&evaluation.conditions)
                        || summary.recovery_fraction != evaluation.recovery_fraction
                        || summary.stripping_fraction != evaluation.stripping_fraction
                        || summary.heat_required_j != evaluation.heat_required_j
                        || summary.steam_kg != evaluation.steam_kg
                        || summary.vent_nh3_mol != evaluation.vent_nh3_mol
                        || summary.run_seconds != pilot.artifact.run_seconds()
                        || summary.feed_water_kg
                            != pilot.artifact.feed_water_kg().map_err(reason)?
                        || summary.energy_residual_j != evaluation.energy_residual_j
                        || summary.warnings != evaluation.warnings
                    {
                        return Err("pilot summary differs from authenticated replay".into());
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

fn initial_conditions() -> RecoveryConditions {
    RecoveryConditions {
        contactor: Some(ContactorDesign::SieveTray),
        absorber: chemifacta_core::ammonia_recovery::AbsorberConditions {
            contactor: Some(ContactorDesign::SieveTray),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(crate) fn parse_conditions(input: &str) -> Result<RecoveryConditions, String> {
    let mut value: Value = serde_json::from_str(input).map_err(reason)?;
    // Godot's JSON parser represents even integral JSON numbers as f64.
    // Normalize exactly integral, bounded counts, including optional new
    // apparatus fields; older documents omit these and receive defaults.
    for (path, required) in [
        ("/stages", true),
        ("/absorber/stages", true),
        ("/preheater_stages", false),
        ("/lime_stage/tanks", false),
    ] {
        let Some(field) = value.pointer_mut(path) else {
            if required {
                return Err("missing stage count".into());
            }
            continue;
        };
        let n = field.as_f64().ok_or("stage count must be a number")?;
        if !n.is_finite() || !(0.0..=128.0).contains(&n) || n.fract() != 0.0 {
            return Err("stage count must be an integer within 0..128".into());
        }
        *field = json!(n as u32);
    }
    let conditions: RecoveryConditions = serde_json::from_value(value).map_err(reason)?;
    conditions.validate().map_err(reason)?;
    Ok(conditions)
}
fn prediction_value(prediction: RecoveryPrediction) -> Value {
    match prediction {
        RecoveryPrediction::Unmeasured => {
            json!({"ok":true,"status":"unmeasured","text":crate::translation::source("RUST_RECOVERY_PREDICTION_UNMEASURED")})
        }
        RecoveryPrediction::Unsupported => {
            json!({"ok":true,"status":"unsupported","text":crate::translation::source("RUST_RECOVERY_PREDICTION_UNSUPPORTED")})
        }
        RecoveryPrediction::Estimate {
            fraction,
            standard_uncertainty,
            maximum_error,
            records,
        } => json!({
            "ok":true,"status":"estimate","fraction":fraction,"standard_uncertainty":standard_uncertainty,
            "maximum_error":maximum_error,"records":records,
            "text":crate::translation::format_source("RUST_RECOVERY_PREDICTION_ESTIMATE", &[("{:.2}", format!("{:.2}", fraction*100.0)), ("{:.2}", crate::translation::uncertainty_number(standard_uncertainty*100.0))])
        }),
    }
}
/// 「蒸留」 on `file` (the panel's or a copy of it, UI3).
fn distill_on(
    file: &mut RecoveryFile,
    live_lab: &mut Option<Lab>,
    input: &str,
    blank: bool,
    solution_ml: f64,
) -> Result<Value, String> {
    let conditions = parse_conditions(input)?;
    let serial = file.serial.checked_add(1).ok_or("experiment ID overflow")?;
    let mut experiment = lab::recovery_lab_with_trap(
        serial,
        blank,
        conditions.absorber.temperature_k,
        solution_ml,
    )
    .map_err(reason)?;
    lab::distill(&mut experiment, &conditions).map_err(reason)?;
    file.conditions = experiment
        .record()
        .steps
        .iter()
        .flat_map(|s| &s.result.warnings)
        .find_map(|w| {
            if let chemifacta_lab::Warning::AmmoniaRecovery(e) = w {
                Some(e.conditions)
            } else {
                None
            }
        })
        .ok_or("missing recorded recovery conditions")?;
    file.serial = serial;
    file.experiment = Some(experiment.record());
    *live_lab = Some(experiment);
    file.blank = blank;
    file.experiment_prediction_epoch = file.prediction_epoch;
    Ok(file.state())
}

/// 「試験塔」 on `file`.
fn test_tower_on(
    file: &mut RecoveryFile,
    live_lab: &mut Option<Lab>,
    input: &str,
    blank: bool,
) -> Result<Value, String> {
    let conditions = parse_conditions(input)?;
    let serial = file.serial.checked_add(1).ok_or("experiment ID overflow")?;
    let mut experiment =
        lab::recovery_lab_with_trap(serial, blank, conditions.absorber.temperature_k, 100.0)
            .map_err(reason)?;
    lab::run_test_tower(&mut experiment, &conditions).map_err(reason)?;
    file.serial = serial;
    file.conditions = conditions;
    file.experiment = Some(experiment.record());
    *live_lab = Some(experiment);
    file.blank = blank;
    file.experiment_prediction_epoch = file.prediction_epoch;
    Ok(file.state())
}

/// One pilot day on `file`.
fn pilot_on(file: &mut RecoveryFile, input: &str, day: i64) -> Result<Value, String> {
    let conditions = parse_conditions(input)?;
    let day = u64::try_from(day).map_err(reason)?;
    let serial = file.serial.checked_add(1).ok_or("pilot ID overflow")?;
    let artifact = lab::run_pilot(&conditions, 100.0, serial).map_err(reason)?;
    let actual = artifact.evaluation().map_err(reason)?.conditions;
    file.pilots.push(Pilot {
        day,
        prediction_epoch: file.prediction_epoch,
        artifact,
        record: None,
    });
    file.serial = serial;
    file.conditions = actual;
    Ok(file.state())
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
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
fn response(value: Result<Value, String>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(error) => {
            if error.contains("R2 ") {
                let message = crate::translation::source("RUST_RECOVERY_PREDICTION_UNSUPPORTED");
                return dictionary(
                    json!({"ok":false,"status":"unsupported","text":message,"error":{"kind":"Recovery","message":message}}),
                );
            }
            godot_warn!("R1 diagnostic: {error}");
            dictionary(
                json!({"ok":false,"error":{"kind":"Recovery","message":crate::translation::source("RUST_COMMON_ERROR_INPUT")}}),
            )
        }
    }
}
fn dictionary(value: Value) -> VarDictionary {
    let mut result = VarDictionary::new();
    if let Value::Object(values) = value {
        for (key, value) in values {
            result.set(key.as_str(), &variant(value));
        }
    }
    result
}
fn variant(value: Value) -> Variant {
    match value {
        Value::Null => Variant::nil(),
        Value::Bool(value) => value.to_variant(),
        Value::String(value) => value.to_variant(),
        Value::Number(value) => value.as_i64().map_or_else(
            || value.as_f64().unwrap_or(0.0).to_variant(),
            |n| n.to_variant(),
        ),
        Value::Object(_) => dictionary(value).to_variant(),
        Value::Array(values) => {
            let mut result = VarArray::new();
            for value in values {
                result.push(&variant(value));
            }
            result.to_variant()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lime_scope_marker_uses_the_recorded_classification_only() {
        let pilot = lab::run_pilot(&initial_conditions(), 100.0, 17).unwrap();
        let mut record = pilot.record().clone();
        assert!(lime_is_unvalidated(&record));
        for warning in record.steps.iter_mut().flat_map(|s| &mut s.result.warnings) {
            if let chemifacta_lab::Warning::AmmoniaRecovery(e) = warning {
                e.lime_model_quality = None;
            }
        }
        assert!(!lime_is_unvalidated(&record));
        let file = RecoveryFile {
            pilots: vec![Pilot {
                day: 1,
                prediction_epoch: 0,
                artifact: pilot,
                record: None,
            }],
            ..Default::default()
        };
        let shown = file.state();
        assert_eq!(shown["pilot_lime_unvalidated"], true);
        assert_eq!(shown["lab_lime_unvalidated"], false);
        let text = shown.to_string();
        for hidden in [
            "lime_consumed_mol",
            "surface_flux",
            "lime_kinetic_scales",
            "unreacted_lime",
        ] {
            assert!(!text.contains(hidden), "{hidden}");
        }
    }

    #[test]
    fn new_game_uses_physical_internals_while_legacy_defaults_remain_compatible() {
        let initial = initial_conditions();
        assert_eq!(initial.contactor, Some(ContactorDesign::SieveTray));
        assert_eq!(initial.absorber.contactor, Some(ContactorDesign::SieveTray));
        assert_eq!(RecoveryConditions::default().contactor, None);
        assert_eq!(RecoveryConditions::default().absorber.contactor, None);
        initial.validate().unwrap();
    }

    #[test]
    fn prediction_projection_never_fills_missing_measurements_with_model_values() {
        for (prediction, status) in [
            (RecoveryPrediction::Unmeasured, "unmeasured"),
            (RecoveryPrediction::Unsupported, "unsupported"),
        ] {
            let public = prediction_value(prediction);
            assert_eq!(public["status"], status);
            assert!(public.get("fraction").is_none());
            assert!(public.get("standard_uncertainty").is_none());
            assert!(public.get("maximum_error").is_none());
        }
        let public = prediction_value(RecoveryPrediction::Estimate {
            fraction: 0.123,
            standard_uncertainty: 0.002,
            maximum_error: 0.005,
            records: vec![RecordId(17)],
        });
        assert_eq!(public["fraction"], 0.123);
        assert_eq!(public["records"], json!([17]));
        assert!(public["text"].as_str().unwrap().contains("12.30%"));
    }

    #[test]
    fn selected_hardware_without_an_assay_exposes_no_measured_performance() {
        let file = RecoveryFile {
            conditions: RecoveryConditions {
                contactor: Some(chemifacta_core::ammonia_recovery::ContactorDesign::BubbleCapTray),
                ..Default::default()
            },
            ..Default::default()
        };
        let public = file.state();
        assert!(public["tower_efficiency"].is_null());
        assert!(public["tower_hetp_m"].is_null());
        assert!(public["measured_recovery"].is_null());
        assert_eq!(public["tower_text"], "");
        assert_eq!(public["pilot_text"], "");
    }

    #[test]
    fn godot_json_integer_representation_preserves_operating_conditions() {
        let expected = RecoveryConditions {
            preheater_stages: 4,
            ..RecoveryConditions::improved()
        };
        let mut value = serde_json::to_value(expected).unwrap();
        value["stages"] = json!(32.0);
        value["absorber"]["stages"] = json!(32.0);
        value["preheater_stages"] = json!(4.0);
        value["lime_stage"]["tanks"] = json!(3.0);
        assert_eq!(parse_conditions(&value.to_string()).unwrap(), expected);
        let mut old = value.clone();
        old.as_object_mut().unwrap().remove("lime_stage");
        assert_eq!(parse_conditions(&old.to_string()).unwrap(), expected);
        value["lime_stage"]["tanks"] = json!(3.5);
        assert!(parse_conditions(&value.to_string()).is_err());
        value["lime_stage"]["tanks"] = json!(3.0);
        value["stages"] = json!(1.5);
        assert!(parse_conditions(&value.to_string()).is_err());
        value["stages"] = json!(129);
        assert!(parse_conditions(&value.to_string()).is_err());
        value["stages"] = json!(32);
        value["research_bonus"] = json!(1.0);
        assert!(parse_conditions(&value.to_string()).is_err());
    }
}
