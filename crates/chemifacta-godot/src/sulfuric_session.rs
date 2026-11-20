//! CH1c-1 orchestration boundary: the sulfuric-acid bench, pilot and absorber
//! test, and the shared M4 notebook. Returns numbers and codes only; the
//! panel (`game/scripts/sulfuric_panel.gd`) renders the catalog wording.
//! Complete laboratory/pilot artifacts stay in this backend archive and are
//! replay-validated on restore. True model values are never returned.
use std::collections::BTreeMap;

use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, Unit, Warning,
    sulfuric_acid::{
        self as lab, BellJarSetup, LeadChamberPilotConditions, NitrousTestConditions,
        SulfuricEvaluation,
    },
};
use chemifacta_research::{
    GameDateTime, KnowledgeStage, Notebook, RecordId, RecordMetadata,
    sulfuric_acid::{LeadChamberPrediction, LeadChamberQuery, SulfuricStudy},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::notebook_session::NotebookSession;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlantRun {
    day: u64,
    prediction_epoch: u64,
    artifact: ExperimentRecord,
    record: Option<RecordId>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SulfuricFile {
    setup: BellJarSetup,
    pilot_conditions: LeadChamberPilotConditions,
    absorber_conditions: NitrousTestConditions,
    serial: u64,
    prediction_epoch: u64,
    experiment_prediction_epoch: u64,
    record_prediction_epochs: BTreeMap<RecordId, u64>,
    experiment: Option<ExperimentRecord>,
    control: bool,
    /// Reagents (formula -> mol) used since the current bench was set up.
    reagents_used: BTreeMap<String, f64>,
    study: SulfuricStudy,
    last_record: Option<RecordId>,
    pilots: Vec<PlantRun>,
    absorber_tests: Vec<PlantRun>,
}

fn measurement<'a>(
    record: &'a ExperimentRecord,
    instrument: &str,
) -> Option<&'a chemifacta_lab::Measurement> {
    record
        .steps
        .iter()
        .flat_map(|s| &s.result.measurements)
        .rfind(|m| m.instrument == instrument)
}

fn reading(m: Option<&chemifacta_lab::Measurement>) -> Value {
    m.map_or(Value::Null, |m| {
        json!({"value": m.value, "standard_uncertainty": m.standard_uncertainty,
            "maximum_error": m.maximum_error, "resolution": m.resolution})
    })
}

fn observation_code(kind: &ObservationKind) -> Option<&'static str> {
    Some(match kind {
        ObservationKind::BlueFlame => "blue_flame",
        ObservationKind::PungentGasFilled => "pungent_gas_filled",
        ObservationKind::ReddishBrownGas => "reddish_brown_gas",
        ObservationKind::LiquidDropsOnGlass => "liquid_drops_on_glass",
        ObservationKind::WhiteCrystalsOnGlass => "white_crystals_on_glass",
        ObservationKind::PrecipitateDissolvedInAcid => "precipitate_dissolved",
        ObservationKind::PrecipitateRemainedInAcid => "precipitate_remained",
        ObservationKind::ChamberCrystals => "chamber_crystals",
        _ => return None,
    })
}

/// Raw materials of a plant run (formula -> mol): the feed the player chose.
fn plant_reagents(record: &ExperimentRecord) -> BTreeMap<String, f64> {
    let mut used = BTreeMap::new();
    let model = lab::model().ok();
    let molar = |formula: &str| -> Option<f64> {
        let elements = &model?.elements;
        chemifacta_core::formula::Formula::parse(formula, elements)
            .ok()?
            .molar_mass(elements)
            .ok()
            .map(|m| m.0)
    };
    for warning in record.steps.iter().flat_map(|s| &s.result.warnings) {
        let Warning::SulfuricAcid(e) = warning else {
            continue;
        };
        match &**e {
            SulfuricEvaluation::Pilot {
                conditions,
                sulfur_feed_kg_per_day,
                nitre_kg_per_day,
                nitre_pot_acid_kg_per_day,
                steam_water_kg_per_day,
                ..
            } => {
                let days = lab::PILOT_SECONDS / 86_400.0;
                let (feed, per_mol_s) = match conditions.source {
                    lab::SulfurSource::Sulfur => ("S", 1.0),
                    lab::SulfurSource::Pyrite => ("FeS2", 2.0),
                };
                if let Some(m) = molar("S") {
                    *used.entry(feed.to_owned()).or_insert(0.0) +=
                        sulfur_feed_kg_per_day * days / m / per_mol_s;
                }
                if let Some(m) = molar("NaNO3") {
                    *used.entry("NaNO3".to_owned()).or_insert(0.0) += nitre_kg_per_day * days / m;
                }
                if let (Some(model), Some(w)) = (model, molar("H2O")) {
                    // Nitre-pot acid at its declared strength (78 %).
                    let acid_kg = nitre_pot_acid_kg_per_day * days;
                    *used.entry("H2SO4".to_owned()).or_insert(0.0) +=
                        acid_kg * 0.78 / model.acid_molar_kg();
                    *used.entry("H2O".to_owned()).or_insert(0.0) +=
                        acid_kg * 0.22 / w + steam_water_kg_per_day * days / w;
                }
            }
            SulfuricEvaluation::Absorber { .. } => {
                if let (Some(model), Some(w)) = (model, molar("H2O")) {
                    *used.entry("H2SO4".to_owned()).or_insert(0.0) +=
                        lab::TEST_ACID_KG * lab::TEST_ACID_MASS_FRACTION / model.acid_molar_kg();
                    *used.entry("H2O".to_owned()).or_insert(0.0) +=
                        lab::TEST_ACID_KG * (1.0 - lab::TEST_ACID_MASS_FRACTION) / w;
                }
            }
            _ => {}
        }
    }
    used
}

fn used_list(used: &BTreeMap<String, f64>) -> Value {
    Value::Array(
        used.iter()
            .filter(|(_, mol)| **mol > 0.0)
            .map(|(formula, mol)| json!({"formula": formula, "mol": mol}))
            .collect(),
    )
}

impl SulfuricFile {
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
            purpose: crate::translation::saved::SULFURIC_PURPOSE.into(),
            method: method.into(),
            aliquot: format!("ch1c1-{}", self.serial),
            conditions: BTreeMap::new(),
            notes: String::new(),
        })
    }

    fn laboratory(&self) -> Result<Lab, String> {
        Lab::replay(self.experiment.as_ref().ok_or("no bell jar")?).map_err(reason)
    }

    fn shelf(&self) -> Value {
        let bench = match &self.experiment {
            Some(record) => record.final_state.clone(),
            None => match lab::sulfuric_lab(0) {
                Ok(fresh) => fresh.state().clone(),
                Err(_) => return Value::Array(Vec::new()),
            },
        };
        let stocks = lab::stock_mol(&bench).unwrap_or_default();
        let model = lab::model().ok();
        let grams = |formula: &str, mol: f64| -> Option<f64> {
            let elements = &model?.elements;
            Some(
                mol * chemifacta_core::formula::Formula::parse(formula, elements)
                    .ok()?
                    .molar_mass(elements)
                    .ok()?
                    .0
                    * 1000.0,
            )
        };
        let mut rows = Vec::new();
        for (id, formula, unit) in [
            (lab::SULFUR, "S", "g"),
            (lab::NITRE, "NaNO3", "g"),
            (lab::TITRANT, "NaOH", "mL"),
            (lab::BARIUM, "BaCl2", "mL"),
            (lab::ACID, "HCl", "mL"),
            (lab::WATER, "H2O", "mL"),
        ] {
            let mol = stocks.get(formula).copied().unwrap_or(0.0);
            let amount = match id {
                lab::SULFUR | lab::NITRE => grams(formula, mol).unwrap_or(0.0),
                _ => bench
                    .vessels
                    .get(id)
                    .map_or(0.0, |v| solvent_ml(&v.inventory)),
            };
            rows.push(json!({"id": id, "amount": amount, "unit": unit, "kind": "reagent"}));
        }
        for id in [lab::JAR, lab::SPOON] {
            rows.push(json!({"id": id, "kind": "apparatus"}));
        }
        Value::Array(rows)
    }

    fn state(&self) -> Value {
        let mut observations = Vec::new();
        let mut ph = None;
        let mut first_volume = None;
        let mut last_volume = None;
        let mut burnt = false;
        let mut tested = false;
        if let Some(record) = &self.experiment {
            for step in &record.steps {
                burnt |= matches!(step.operation, Operation::BurnInBellJar { .. });
                tested |= matches!(step.operation, Operation::TestSulfatePrecipitate { .. });
                for o in &step.result.observations {
                    if let Some(code) = observation_code(&o.kind)
                        && !observations.contains(&code)
                    {
                        observations.push(code);
                    }
                }
                for m in &step.result.measurements {
                    if m.unit == Unit::Ph && m.vessel == lab::DISH {
                        ph = Some(m.value);
                    }
                    if m.unit == Unit::CubicMetre && m.vessel == lab::TITRANT {
                        first_volume.get_or_insert(m.value);
                        last_volume = Some(m.value);
                    }
                }
            }
        }
        let used_ml = first_volume
            .zip(last_volume)
            .map(|(first, last)| (first - last) * 1e6);
        let fraction = self
            .experiment
            .as_ref()
            .and_then(|r| measurement(r, lab::ANALYSIS));
        let pilot = self.pilots.last().map(|run| {
            let r = &run.artifact;
            let crystals = r
                .steps
                .iter()
                .flat_map(|s| &s.result.observations)
                .any(|o| o.kind == ObservationKind::ChamberCrystals);
            json!({"conversion": reading(measurement(r, lab::PILOT_CONVERSION)),
                "acid_strength": reading(measurement(r, lab::PILOT_ACID_STRENGTH)),
                "nitre": reading(measurement(r, lab::PILOT_NITRE)),
                "exit_so2": reading(measurement(r, lab::PILOT_EXIT_SO2)),
                "exit_nox": reading(measurement(r, lab::PILOT_EXIT_NOX)),
                // CH1c-2: the absorber's recovery from its inlet and exit
                // readings (null without an absorber).
                "nox_recovery": reading(measurement(r, lab::PILOT_NOX_RECOVERY)),
                "water_short": crystals, "day": run.day, "recorded": run.record.is_some(),
                "reagents_used": used_list(&plant_reagents(r))})
        });
        let absorber = self.absorber_tests.last().map(|run| {
            let r = &run.artifact;
            json!({"inlet": reading(measurement(r, lab::ABSORBER_INLET)),
                "outlet": reading(measurement(r, lab::ABSORBER_OUTLET)),
                "recovery": reading(measurement(r, lab::ABSORBER_RECOVERY)),
                "recorded": run.record.is_some(),
                "reagents_used": used_list(&plant_reagents(r))})
        });
        json!({"ok": true, "setup": self.setup, "pilot_conditions": self.pilot_conditions,
            "absorber_conditions": self.absorber_conditions, "control": self.control,
            "burnt": burnt, "precipitate_tested": tested, "observations": observations,
            "ph": ph, "used_ml": used_ml, "fraction": reading(fraction),
            "sulfur_basis_mol": sulfur_basis_mol(self.experiment.as_ref()),
            "shelf": self.shelf(), "reagents_used": used_list(&self.reagents_used),
            "pilot": pilot, "absorber": absorber, "pilot_count": self.pilots.len(),
            "last_record": self.last_record})
    }

    fn note_used(&mut self, before: &BTreeMap<String, f64>, after: &BTreeMap<String, f64>) {
        for (formula, mol) in before {
            let used = mol - after.get(formula).copied().unwrap_or(0.0);
            if used > 0.0 {
                *self.reagents_used.entry(formula.clone()).or_insert(0.0) += used;
            }
        }
    }
}

/// The weighed sulfur of the calculation (mol), from the recorded operation.
fn sulfur_basis_mol(record: Option<&ExperimentRecord>) -> Value {
    let basis = record.and_then(|r| {
        r.steps.iter().rev().find_map(|s| match s.operation {
            Operation::CalculateSulfateFraction {
                sulfur_basis_kg, ..
            } => Some(sulfur_basis_kg),
            _ => None,
        })
    });
    match (basis, lab::model()) {
        (Some(kg), Ok(model)) => model
            .molar_mass_kg(&model.species.sulfur)
            .map_or(Value::Null, |m| json!(kg / m)),
        _ => Value::Null,
    }
}

fn solvent_ml(inventory: &[chemifacta_lab::ChemicalAmount]) -> f64 {
    inventory
        .iter()
        .filter(|a| a.formula == "H2O" && a.phase == chemifacta_lab::Phase::Liquid)
        .map(|a| a.mol * 0.018015 * 1000.0)
        .sum()
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct SulfuricSession {
    file: SulfuricFile,
    live_lab: Option<Lab>,
    /// UI3: an experiment carried out on a copy off the main thread.
    work: Option<crate::background::Background<Result<(String, Vec<String>), String>>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for SulfuricSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: SulfuricFile::default(),
            live_lab: None,
            work: None,
            base,
        }
    }
}

impl SulfuricSession {
    fn bench_step(
        &mut self,
        step: impl FnOnce(&mut Lab) -> Result<(), String>,
    ) -> Result<Value, String> {
        bench_step(&mut self.file, &mut self.live_lab, step)
    }
}

/// One step on the bell jar of `file` (the panel's, or a copy of it off the
/// main thread, UI3, whose jar is replayed from its record: the same state).
fn bench_step(
    file: &mut SulfuricFile,
    live_lab: &mut Option<Lab>,
    step: impl FnOnce(&mut Lab) -> Result<(), String>,
) -> Result<Value, String> {
    if live_lab.is_none() {
        *live_lab = Some(file.laboratory()?);
    }
    let experiment = live_lab.as_mut().ok_or("no active laboratory")?;
    let before = lab::stock_mol(experiment.state()).map_err(reason)?;
    step(experiment)?;
    let after = lab::stock_mol(experiment.state()).map_err(reason)?;
    file.experiment = Some(experiment.record());
    file.note_used(&before, &after);
    Ok(file.state())
}

fn burn_on(
    file: &mut SulfuricFile,
    live_lab: &mut Option<Lab>,
    setup: &str,
    control: bool,
) -> Result<Value, String> {
    let setup: BellJarSetup = serde_json::from_str(setup).map_err(reason)?;
    let serial = file.serial.checked_add(1).ok_or("experiment ID overflow")?;
    let mut experiment = lab::sulfuric_lab(serial).map_err(reason)?;
    let before = lab::stock_mol(experiment.state()).map_err(reason)?;
    lab::burn(&mut experiment, &setup).map_err(reason)?;
    let after = lab::stock_mol(experiment.state()).map_err(reason)?;
    file.serial = serial;
    file.setup = setup;
    file.control = control;
    file.reagents_used.clear();
    file.note_used(&before, &after);
    file.experiment = Some(experiment.record());
    *live_lab = Some(experiment);
    file.experiment_prediction_epoch = file.prediction_epoch;
    Ok(file.state())
}

fn test_precipitate_on(
    file: &mut SulfuricFile,
    live_lab: &mut Option<Lab>,
) -> Result<Value, String> {
    bench_step(file, live_lab, |l| {
        lab::test_precipitate(l).map(|_| ()).map_err(reason)
    })
}

fn pilot_on(file: &mut SulfuricFile, conditions: &str, day: i64) -> Result<Value, String> {
    let conditions: LeadChamberPilotConditions =
        serde_json::from_str(conditions).map_err(reason)?;
    let day = u64::try_from(day).map_err(reason)?;
    let serial = file.serial.checked_add(1).ok_or("pilot ID overflow")?;
    let artifact = lab::run_pilot(&conditions, serial).map_err(reason)?;
    file.pilots.push(PlantRun {
        day,
        prediction_epoch: file.prediction_epoch,
        artifact,
        record: None,
    });
    file.serial = serial;
    file.pilot_conditions = conditions;
    Ok(file.state())
}

fn absorber_test_on(file: &mut SulfuricFile, conditions: &str, day: i64) -> Result<Value, String> {
    let conditions: NitrousTestConditions = serde_json::from_str(conditions).map_err(reason)?;
    let day = u64::try_from(day).map_err(reason)?;
    let serial = file.serial.checked_add(1).ok_or("test ID overflow")?;
    let artifact = lab::run_absorber_test(&conditions, serial).map_err(reason)?;
    file.absorber_tests.push(PlantRun {
        day,
        prediction_epoch: file.prediction_epoch,
        artifact,
        record: None,
    });
    file.serial = serial;
    file.absorber_conditions = conditions;
    Ok(file.state())
}

#[godot_api]
impl SulfuricSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.file.state())
    }

    /// 「ガラス鐘の中で燃やす」 on a fresh bench (one jar per experiment).
    #[func]
    fn burn(&mut self, setup: GString, control: bool) -> VarDictionary {
        response(burn_on(
            &mut self.file,
            &mut self.live_lab,
            &setup.to_string(),
            control,
        ))
    }

    /// 沈殿の確認：「希塩酸を加える」 (barium chloride, then dilute HCl).
    #[func]
    fn test_precipitate(&mut self) -> VarDictionary {
        response(test_precipitate_on(&mut self.file, &mut self.live_lab))
    }

    /// UI3: the panel's experiment (`burn`, `test_precipitate`,
    /// `run_pilot`, `run_absorber_test` with their arguments in `args`)
    /// carried out `days` times on a copy of the panel off the main thread
    /// (its jar replayed from its record); the panel is unchanged.
    /// `poll_work` returns `{"before", "stages"}` or the first failure,
    /// exactly as the synchronous call returns it.
    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, days: i64) -> VarDictionary {
        if self.work.is_some() {
            return response(Err(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into()
            ));
        }
        let before = serde_json::to_string(&self.file).unwrap_or_default();
        let (mut file, mut live) = (self.file.clone(), None::<Lab>);
        let action = action.to_string();
        let work = match crate::background::Arguments::read(&args) {
            Ok(args) => crate::background::Background::spawn("panel", move || {
                crate::background::panel_runs(days, || {
                    match action.as_str() {
                        "burn" => burn_on(&mut file, &mut live, &args.text(0)?, args.flag(1)?),
                        "test_precipitate" => test_precipitate_on(&mut file, &mut live),
                        "run_pilot" => pilot_on(&mut file, &args.text(0)?, args.whole(1)?),
                        "run_absorber_test" => {
                            absorber_test_on(&mut file, &args.text(0)?, args.whole(1)?)
                        }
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
    fn titrate(&mut self, dose_ml: f64) -> VarDictionary {
        response(self.bench_step(|l| lab::titrate(l, dose_ml / 1e6).map(|_| ()).map_err(reason)))
    }

    /// 「硫酸になった割合を計算する」 from the entered end point only.
    #[func]
    fn calculate(&mut self, endpoint_ml: f64, sulfur_basis_g: f64) -> VarDictionary {
        response(self.bench_step(|l| {
            lab::calculate_fraction(l, endpoint_ml / 1e6, sulfur_basis_g)
                .map(|_| ())
                .map_err(reason)
        }))
    }

    #[func]
    fn record_lab(&mut self, mut notebook: Gd<NotebookSession>, day: i64) -> VarDictionary {
        response((|| {
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let metadata = file.metadata(
                &note,
                u64::try_from(day).map_err(reason)?,
                crate::translation::saved::SULFURIC_METHOD_BELL_JAR,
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

    /// Prospective prediction of the next measured fraction: expected ± tolerance.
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
                    (expected + tolerance).min(1.0),
                )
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
                "observation" => file.study.link_precipitate(&mut note, id).map_err(reason)?,
                _ => return Err("invalid evidence role".into()),
            }
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok": true}))
        })())
    }

    /// 「パイロット運転を実行」: one pilot day under the chosen conditions.
    #[func]
    fn run_pilot(&mut self, conditions: GString, day: i64) -> VarDictionary {
        response(pilot_on(&mut self.file, &conditions.to_string(), day))
    }

    /// 「この運転を研究ノートに記録」. A pilot that followed the current
    /// prospective prediction, after a validated laboratory claim, becomes
    /// pilot evidence; otherwise it is kept as a record (for the estimates).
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
                crate::translation::saved::SULFURIC_METHOD_PILOT,
            )?;
            let prospective =
                pilot.prediction_epoch != 0 && pilot.prediction_epoch == file.prediction_epoch;
            // record_pilot commits atomically: on refusal the notebook is
            // unchanged and the run is kept as a plain record.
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

    /// 「回収塔の試験」: known test gas through the chosen internals.
    #[func]
    fn run_absorber_test(&mut self, conditions: GString, day: i64) -> VarDictionary {
        response(absorber_test_on(
            &mut self.file,
            &conditions.to_string(),
            day,
        ))
    }

    #[func]
    fn record_absorber_test(&mut self, mut notebook: Gd<NotebookSession>) -> VarDictionary {
        response((|| {
            let mut file = self.file.clone();
            let mut note = notebook.bind().recovery_notebook().clone();
            let test = file
                .absorber_tests
                .last()
                .ok_or("no absorber test")?
                .clone();
            if test.record.is_some() {
                return Err("test already recorded".into());
            }
            let metadata = file.metadata(
                &note,
                test.day,
                crate::translation::saved::SULFURIC_METHOD_ABSORBER,
            )?;
            let id = file
                .study
                .record_absorber_test(&mut note, &test.artifact, metadata)
                .map_err(reason)?;
            file.absorber_tests
                .last_mut()
                .ok_or("no absorber test")?
                .record = Some(id);
            file.last_record = Some(id);
            file.record_prediction_epochs
                .insert(id, test.prediction_epoch);
            notebook.bind_mut().commit_recovery_notebook(note);
            self.file = file;
            Ok(json!({"ok": true, "record_id": id}))
        })())
    }

    /// CH1c-2: the operating conditions the siting and construction screens
    /// offer for a lead-chamber works (R1's rule): the default conditions,
    /// the pilot conditions of each verified claim, and each recorded pilot
    /// day. All are pilot-basis conditions (chamber per 10 kg sulfur a day).
    #[func]
    fn operating_choices(&self, notebook: Gd<NotebookSession>) -> VarDictionary {
        let note = notebook.bind();
        let note = note.recovery_notebook();
        let mut choices = vec![json!({"kind": "default",
            "label": crate::translation::source("RUST_RECOVERY_CONDITIONS_DEFAULT"),
            "conditions": LeadChamberPilotConditions::default()})];
        for claim in note.claims() {
            if !matches!(
                note.assess_claim(claim.id).map(|a| a.stage),
                Ok(KnowledgeStage::Verified
                    | KnowledgeStage::Reproducible
                    | KnowledgeStage::IndustrialEstablished)
            ) {
                continue;
            }
            if let Some(conditions) = claim
                .evidence()
                .find_map(|e| note.sulfuric_pilot_conditions(e.source.record))
            {
                choices.push(json!({"kind": "notebook",
                    "label": crate::translation::format_source(
                        "RUST_RECOVERY_CONDITIONS_NOTEBOOK",
                        &[("{}", claim.statement.to_string())]),
                    "conditions": conditions}));
            }
        }
        for pilot in &self.file.pilots {
            if let Some(conditions) = pilot
                .record
                .and_then(|id| note.sulfuric_pilot_conditions(id))
            {
                choices.push(json!({"kind": "pilot", "day": pilot.day,
                    "label": crate::translation::format_source(
                        "RUST_RECOVERY_CONDITIONS_PILOT", &[("{}", pilot.day.to_string())]),
                    "conditions": conditions}));
            }
        }
        dictionary(json!({"ok": true, "choices": choices}))
    }

    /// Estimate for pilot conditions from the player's records only.
    #[func]
    fn prediction_view(&self, notebook: Gd<NotebookSession>, conditions: GString) -> VarDictionary {
        response((|| {
            let conditions: LeadChamberPilotConditions =
                serde_json::from_str(&conditions.to_string()).map_err(reason)?;
            let note = notebook.bind();
            Ok(prediction_value(
                note.recovery_notebook()
                    .predict_lead_chamber(&LeadChamberQuery::pilot(&conditions)),
            ))
        })())
    }

    /// The same estimate for a plant of `sulfur_kg_per_day` whose chamber is
    /// `conditions.chamber_volume_m3` (CH1c-2: siting and construction).
    #[func]
    fn plant_prediction_view(
        &self,
        notebook: Gd<NotebookSession>,
        conditions: GString,
        sulfur_kg_per_day: f64,
    ) -> VarDictionary {
        response((|| {
            let conditions: LeadChamberPilotConditions =
                serde_json::from_str(&conditions.to_string()).map_err(reason)?;
            if !sulfur_kg_per_day.is_finite() || sulfur_kg_per_day <= 0.0 {
                return Err("plant sulfur rate must be positive".into());
            }
            let note = notebook.bind();
            Ok(prediction_value(
                note.recovery_notebook()
                    .predict_lead_chamber(&LeadChamberQuery::plant(&conditions, sulfur_kg_per_day)),
            ))
        })())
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
                return Err("sulfuric archive too large".into());
            }
            let file: SulfuricFile = serde_json::from_str(&input).map_err(reason)?;
            file.pilot_conditions.validate().map_err(reason)?;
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
            if file.pilots.len() > 10000
                || file.absorber_tests.len() > 10000
                || file.serial > i64::MAX as u64
            {
                return Err("invalid sulfuric archive limits".into());
            }
            if let Some(id) = file.last_record
                && note.record(id).is_none()
            {
                return Err("missing last sulfuric record".into());
            }
            for run in file.pilots.iter().chain(&file.absorber_tests) {
                if run.prediction_epoch > file.prediction_epoch {
                    return Err("invalid plant prediction order".into());
                }
                Lab::replay(&run.artifact).map_err(reason)?;
                if let Some(id) = run.record {
                    let stored = note.record(id).ok_or("missing plant record")?;
                    let public = chemifacta_research::NotebookRecord::from_lab(
                        &run.artifact,
                        stored.metadata.clone(),
                    )
                    .map_err(reason)?;
                    if public != *stored {
                        return Err("plant record differs from authenticated replay".into());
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

fn prediction_value(prediction: LeadChamberPrediction) -> Value {
    match prediction {
        LeadChamberPrediction::Unmeasured => json!({"ok": true, "status": "unmeasured"}),
        LeadChamberPrediction::Unsupported => json!({"ok": true, "status": "unsupported"}),
        LeadChamberPrediction::Estimate {
            conversion,
            conversion_standard_uncertainty,
            conversion_maximum_error,
            nitre_per_100_sulfur,
            records,
            ..
        } => json!({"ok": true, "status": "estimate", "conversion": conversion,
            "standard_uncertainty": conversion_standard_uncertainty,
            "maximum_error": conversion_maximum_error,
            "nitre_per_100_sulfur": nitre_per_100_sulfur, "records": records}),
    }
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
            godot_warn!("CH1c-1 diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Sulfuric",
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

    #[test]
    fn public_state_holds_no_model_truth() {
        let mut file = SulfuricFile::default();
        let mut experiment = lab::sulfuric_lab(1).unwrap();
        lab::burn(
            &mut experiment,
            &BellJarSetup {
                nitre_g: 0.2,
                ..BellJarSetup::default()
            },
        )
        .unwrap();
        file.experiment = Some(experiment.record());
        file.pilots.push(PlantRun {
            day: 1,
            prediction_epoch: 0,
            artifact: lab::run_pilot(&LeadChamberPilotConditions::default(), 2).unwrap(),
            record: None,
        });
        let public = file.state().to_string();
        for secret in [
            "sulfur_to_sulfate",
            "sulfur_to_acid_fraction",
            "recovery_fraction",
            "sulfur_iv",
            "atmosphere_exchange",
            "BaSO",
        ] {
            assert!(!public.contains(secret), "{secret} in {public}");
        }
        assert!(file.state()["fraction"].is_null());
        assert_eq!(file.state()["observations"][0], "blue_flame");
    }

    #[test]
    fn predictions_are_never_filled_with_model_values() {
        for (prediction, status) in [
            (LeadChamberPrediction::Unmeasured, "unmeasured"),
            (LeadChamberPrediction::Unsupported, "unsupported"),
        ] {
            let public = prediction_value(prediction);
            assert_eq!(public["status"], status);
            assert!(public.get("conversion").is_none());
            assert!(public.get("nitre_per_100_sulfur").is_none());
        }
        // A fresh notebook has no records: nothing is estimated.
        let note = Notebook::default();
        assert_eq!(
            prediction_value(note.predict_lead_chamber(&LeadChamberQuery::pilot(
                &LeadChamberPilotConditions::default()
            )))["status"],
            "unmeasured"
        );
    }
}
