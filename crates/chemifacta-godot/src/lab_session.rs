//! Godot presentation boundary: never serialize Bench or ExperimentRecord here.
use std::collections::BTreeMap;

use chemifacta_lab::Color;
use chemifacta_lab::*;
use chemifacta_research::{PlayerOperation, Procedure, ResearchError};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::scenario::{self, SCENARIO_ID, Scenario};

const MAX_RECORD_BYTES: usize = 8 * 1024 * 1024;
const MAX_STEPS: usize = 5000;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplayFile {
    #[serde(
        default = "chemifacta_core::ledger::current_stamp",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "chemifacta_core::ledger::deserialize_stamp"
    )]
    ledger: Option<chemifacta_core::ledger::LedgerStamp>,
    format: String,
    scenario: String,
    seed: String,
    /// NOTE2d: the highest experiment number this bench has used, written
    /// only when it is above `seed` (a loaded older experiment).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    serial: Option<String>,
    manifest: ModelManifest,
    scenario_fingerprint: String,
    operations: Vec<Operation>,
    reports: Vec<PlayerReport>,
    verification: String,
}

pub(crate) struct Session {
    lab: Lab,
    seed: u64,
    /// NOTE2d: the highest seed this bench has used: a reset or a procedure
    /// run takes the next, so two experiments of it never share a number.
    serial: u64,
    scenario: Scenario,
    transfer_volumes_ml: Vec<Option<f64>>,
    setup_steps: usize,
}

impl Session {
    pub(crate) fn new(id: &str, seed: u64) -> Result<Self, LabError> {
        let scenario = scenario::load(id)?;
        let lab = scenario.laboratory(seed)?;
        let setup_steps = lab.record().steps.len();
        Ok(Self {
            lab,
            seed,
            serial: seed,
            scenario,
            transfer_volumes_ml: Vec::new(),
            setup_steps,
        })
    }

    /// RT1b-3: what a research specimen keeps of this bench, to be shown
    /// again on any bench (`from_specimen`).
    pub(crate) fn host(&self) -> String {
        serde_json::json!({"scenario": self.scenario.id, "seed": self.seed,
            "setup_steps": self.setup_steps, "transfer_volumes_ml": self.transfer_volumes_ml})
        .to_string()
    }

    /// The bench of a research specimen, rebuilt from its record and `host`
    /// (every step re-executed and compared; the transfer volumes the player
    /// sees are measured again for the steps the research work added).
    pub(crate) fn from_specimen(host: &str, record: &ExperimentRecord) -> Result<Self, LabError> {
        #[derive(Deserialize)]
        struct Host {
            scenario: String,
            seed: u64,
            setup_steps: usize,
            transfer_volumes_ml: Vec<Option<f64>>,
        }
        let host: Host =
            serde_json::from_str(host).map_err(|_| LabError::Invalid("specimen host".into()))?;
        let scenario = scenario::load(&host.scenario)?;
        let known = host.setup_steps + host.transfer_volumes_ml.len();
        if known > record.steps.len() || host.seed != record.seed {
            return Err(LabError::Invalid("specimen host".into()));
        }
        let mut session = Self {
            lab: Lab::replay_prefix(record, known)?,
            seed: host.seed,
            serial: host.seed,
            scenario,
            transfer_volumes_ml: host.transfer_volumes_ml,
            setup_steps: host.setup_steps,
        };
        for step in &record.steps[known..] {
            session.execute(step.operation.clone())?;
        }
        if session.lab.record() != *record {
            return Err(LabError::Replay("specimen bench".into()));
        }
        Ok(session)
    }

    fn replay(file: ReplayFile) -> Result<Self, LabError> {
        if file.format != "chemifacta-m5-replay-v1"
            || file.operations.len() > MAX_STEPS
            || file.operations.len() != file.reports.len()
        {
            return Err(LabError::Replay("format".into()));
        }
        let seed = file
            .seed
            .parse()
            .map_err(|_| LabError::Replay("seed".into()))?;
        let mut session = Self::new(&file.scenario, seed)?;
        if let Some(serial) = &file.serial {
            let serial: u64 = serial
                .parse()
                .map_err(|_| LabError::Replay("serial".into()))?;
            session.follow(serial);
        }
        if &file.manifest != session.lab.manifest()
            || file.scenario_fingerprint != fingerprint(&session.scenario.bench())?
        {
            return Err(LabError::Replay("model or scenario".into()));
        }
        for (operation, expected) in file.operations.into_iter().zip(file.reports) {
            if session.execute(operation)?.player_view() != expected {
                return Err(LabError::Replay("observation or measurement".into()));
            }
        }
        // Includes the full hidden final state and RNG-determining operation history.
        // Only a one-way checksum crosses the presentation boundary.
        if fingerprint(&session.lab.record())? != file.verification {
            return Err(LabError::Replay("final state".into()));
        }
        Ok(session)
    }

    /// The number of the bench's next experiment (a reset or a procedure
    /// run).
    pub(crate) fn next_seed(&self) -> u64 {
        self.serial.max(self.seed).saturating_add(1)
    }

    /// This session follows one that had used numbers up to `serial`.
    pub(crate) fn follow(&mut self, serial: u64) {
        self.serial = self.serial.max(serial);
    }

    pub(crate) fn serial(&self) -> u64 {
        self.serial
    }

    pub(crate) fn execute(&mut self, operation: Operation) -> Result<StepResult, LabError> {
        if matches!(
            PlayerOperation::from(&operation),
            PlayerOperation::ModelConfiguration
        ) {
            return Err(LabError::Invalid("backend configuration".into()));
        }
        // Display-only solvent-level convention, identical to the vessel DTO.
        // Capture before transfer so the notebook retains mL after stock depletion
        // and rebuild it through the same path on replay. Never disclose solutes.
        let volume = match &operation {
            Operation::Transfer {
                from,
                fraction,
                selection: Selection::Liquid | Selection::Suspension,
                ..
            } => self
                .lab
                .state()
                .vessels
                .get(from)
                .map(|vessel| solvent_volume_ml(vessel) * fraction),
            _ => None,
        };
        let result = self.lab.execute(operation)?;
        self.transfer_volumes_ml.push(volume);
        Ok(result)
    }

    pub(crate) fn export(&self) -> Result<String, LabError> {
        let record = self.lab.record();
        let file = ReplayFile {
            ledger: Some(chemifacta_core::ledger::LedgerStamp::current()),
            format: "chemifacta-m5-replay-v1".into(),
            scenario: self.scenario.id.into(),
            seed: self.seed.to_string(),
            serial: (self.serial > self.seed).then(|| self.serial.to_string()),
            manifest: record.manifest.clone(),
            scenario_fingerprint: fingerprint(&self.scenario.bench())?,
            operations: record
                .steps
                .iter()
                .skip(self.setup_steps)
                .map(|step| step.operation.clone())
                .collect(),
            reports: record
                .steps
                .iter()
                .skip(self.setup_steps)
                .map(|step| step.result.player_view())
                .collect(),
            verification: fingerprint(&record)?,
        };
        serde_json::to_string(&file).map_err(|_| LabError::Replay("serialization".into()))
    }

    pub(crate) fn player_state(&self) -> Result<Value, LabError> {
        // Observe is evaluated by LAB in a disposable state copy. It does not
        // advance the live clock, consume its RNG, or add hidden UI operations.
        let mut observer = if matches!(
            self.scenario.id,
            scenario::SALT_LAKE_ID | scenario::SANDBOX_LAB_ID
        ) {
            Lab::new_brine(self.lab.state().clone(), 0)?
        } else {
            Lab::new(self.lab.state().clone(), 0)?
        };
        let mut colors: BTreeMap<String, Color> = BTreeMap::new();
        let record = self.lab.record();
        let mut log = Vec::new();
        for (index, step) in record.steps.iter().skip(self.setup_steps).enumerate() {
            if matches!(&step.operation, Operation::Transfer { to, .. } if to == "__delivered__") {
                continue;
            }
            if !matches!(
                step.operation,
                Operation::Measure { .. }
                    | Operation::Observe { .. }
                    | Operation::Indicate { .. }
                    | Operation::Calibrate { .. }
                    | Operation::FlameTest { .. }
            ) {
                // A color probe is an instantaneous observation, not persistent dye.
                colors.clear();
            }
            if let Some(indicator) = &step.result.player_view().indicator {
                colors.insert(indicator.vessel.clone(), indicator.color);
            }
            log.push(
                json!({"operation": PlayerOperation::from(&step.operation), "report": step.result.player_view(),
                "transfer_volume_ml": self.transfer_volumes_ml[index]}),
            );
        }
        let mut vessels = Vec::new();
        for definition in &self.scenario.containers {
            let vessel = &self.lab.state().vessels[definition.id];
            let observation = observer.execute(Operation::Observe {
                vessel: definition.id.into(),
            })?;
            let (appearance, appearance_color, appearance_kind) =
                observation.observations.first().map_or(
                    (
                        crate::translation::source("RUST_LAB_APPEARANCE_UNOBSERVED"),
                        "Unspecified",
                        "Unobserved",
                    ),
                    |observation| match observation.kind {
                        ObservationKind::Turbid { color } => (
                            crate::translation::source("RUST_LAB_APPEARANCE_TURBID"),
                            color_name(color),
                            "Turbid",
                        ),
                        ObservationKind::SolidPresent { color } => (
                            crate::translation::source("RUST_LAB_APPEARANCE_SOLID"),
                            color_name(color),
                            "SolidPresent",
                        ),
                        ObservationKind::NoVisibleChange => (
                            crate::translation::source("RUST_LAB_APPEARANCE_NO_SOLID"),
                            "Unspecified",
                            "NoVisibleChange",
                        ),
                        _ => (
                            crate::translation::source("RUST_LAB_APPEARANCE_CHANGED"),
                            "Unspecified",
                            "Other",
                        ),
                    },
                );
            // This is the LAB solvent-level convention (1 kg/L), not a new
            // volume model or a composition disclosure. Precision is UI-only.
            let volume_ml = solvent_volume_ml(vessel);
            let heater_w: f64 = self
                .lab
                .state()
                .heaters
                .values()
                .filter(|heater| heater.vessel.as_deref() == Some(definition.id))
                .map(|heater| heater.power_w)
                .sum::<f64>()
                .max(0.0);
            vessels.push(json!({
                "id": definition.id, "label": definition.label, "role": definition.role,
                "capacity_ml": vessel.spec.capacity_m3 * 1e6,
                "volume_ml": volume_ml, "temperature_k": vessel.temperature_k,
                "bath_k": vessel.bath_k, "heater_w": heater_w,
                "appearance": appearance, "appearance_color": appearance_color,
                "appearance_kind": appearance_kind,
                "indicator_color": colors.get(definition.id).map(|color| color_name(*color)),
            }));
        }
        let instruments: Vec<_> = self
            .scenario
            .instruments
            .iter()
            .map(|(id, label, _)| json!({"id": id, "label": label}))
            .collect();
        let heaters: Vec<_> = self
            .scenario
            .heaters
            .iter()
            .map(|(id, heater)| json!({"id": id, "maximum_power_w": heater.maximum_power_w}))
            .collect();
        Ok(
            json!({"ok": true, "scenario": self.scenario.id, "elapsed_s": self.lab.state().elapsed_s,
            "vessels": vessels, "instruments": instruments,
            "heaters": heaters,
            "indicators": [
                {"id": "Phenolphthalein", "label": crate::translation::source("RUST_LAB_INDICATOR_PHENOLPHTHALEIN")},
                {"id": "MethylOrange", "label": crate::translation::source("RUST_LAB_INDICATOR_METHYL_ORANGE")},
                {"id": "BromothymolBlue", "label": "BTB"}], "log": log}),
        )
    }

    pub(crate) fn from_json(input: &str) -> Result<Self, LabError> {
        if input.len() > MAX_RECORD_BYTES {
            return Err(LabError::Replay("record limit".into()));
        }
        let file = serde_json::from_str(input).map_err(|_| LabError::Replay("record".into()))?;
        Self::replay(file)
    }

    pub(crate) fn vessel(&self, id: &str) -> Option<&Vessel> {
        if id.starts_with("__") {
            None
        } else {
            self.lab.state().vessels.get(id)
        }
    }

    pub(crate) fn delivery_candidate(&self, vessel: &str) -> Result<Self, LabError> {
        if self.vessel(vessel).is_none() {
            return Err(LabError::Invalid("delivery vessel".into()));
        }
        let mut candidate = Self::from_json(&self.export()?)?;
        candidate.execute(Operation::Mix {
            vessel: vessel.into(),
        })?;
        candidate.execute(Operation::Transfer {
            from: vessel.into(),
            to: "__delivered__".into(),
            fraction: 1.0,
            selection: Selection::Suspension,
        })?;
        Ok(candidate)
    }

    fn player_record(&self) -> ExperimentRecord {
        let mut record = self.lab.record();
        record.steps.drain(..self.setup_steps);
        record.steps.retain(|step| !matches!(&step.operation, Operation::Transfer { to, .. } if to == "__delivered__"));
        record
    }
}

/// Replay-only apparatus context, stored separately from public notebook records.
/// Contains player inputs and model coefficients, never inventories or solver data.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TemplateContext {
    scenario: String,
    operations: Vec<Operation>,
}

impl TemplateContext {
    pub(crate) fn derive(&self, procedure: &Procedure) -> Result<Self, ResearchError> {
        Ok(Self {
            scenario: self.scenario.clone(),
            operations: self.operations_for(procedure)?,
        })
    }

    pub(crate) fn validate(&self, procedure: &Procedure) -> Result<(), ResearchError> {
        if scenario::load(&self.scenario).is_err()
            || self.operations.len() > MAX_STEPS
            || self
                .operations
                .iter()
                .map(PlayerOperation::from)
                .collect::<Vec<_>>()
                != procedure.operations()
        {
            return Err(ResearchError::Invalid("template apparatus context".into()));
        }
        self.operations_for(procedure).map(|_| ())
    }

    pub(crate) fn operations_for(
        &self,
        procedure: &Procedure,
    ) -> Result<Vec<Operation>, ResearchError> {
        if self.operations.len() != procedure.operations().len() {
            return Err(ResearchError::Invalid("template apparatus steps".into()));
        }
        procedure
            .operations()
            .iter()
            .zip(&self.operations)
            .map(|(public, source)| match (public, source) {
                (
                    PlayerOperation::FilterWet { .. },
                    Operation::FilterWet {
                        retained_liquid_fraction,
                        ..
                    },
                ) => public.to_lab_with_separation_model(*retained_liquid_fraction, 0.0),
                (
                    PlayerOperation::WashCrystals { .. },
                    Operation::WashCrystals {
                        displacement_fraction,
                        ..
                    },
                ) => public.to_lab_with_separation_model(0.0, *displacement_fraction),
                _ => public.to_lab(),
            })
            .collect()
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct LabSession {
    session: Option<Session>,
    /// RT1b-2: the specimen (research custody) this session mirrors for the
    /// screen. A mirror is never executed, delivered or saved as material.
    view_of: Option<u64>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for LabSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            session: None,
            view_of: None,
            base,
        }
    }
}

#[godot_api]
impl LabSession {
    #[func]
    fn load_scenario(&mut self, id: GString, seed: i64) -> VarDictionary {
        if !matches!(
            id.to_string().as_str(),
            SCENARIO_ID | scenario::SALT_LAKE_ID | scenario::SANDBOX_LAB_ID
        ) || seed < 0
        {
            return failure(
                "scenario",
                crate::translation::source("RUST_LAB_ERROR_SCENARIO_SEED"),
            );
        }
        match Session::new(&id.to_string(), seed as u64) {
            Ok(session) => {
                self.replace_session(session);
                self.view_of = None;
                self.state_response()
            }
            Err(error) => lab_failure(&error),
        }
    }

    /// NOTE2d: 「初期化」: the scenario afresh as the bench's next
    /// experiment (`first` for a bench with none).
    #[func]
    fn reset_scenario(&mut self, id: GString, first: i64) -> VarDictionary {
        let seed = self
            .session
            .as_ref()
            .map_or(first, |s| i64::try_from(s.next_seed()).unwrap_or(first));
        self.load_scenario(id, seed)
    }

    /// RT1b-2: the research specimen this session mirrors (0: live material).
    #[func]
    fn research_specimen(&self) -> i64 {
        self.view_of.map_or(0, |id| i64::try_from(id).unwrap_or(0))
    }

    #[func]
    fn get_player_state(&self) -> VarDictionary {
        match &self.session {
            Some(session) => match session.player_state() {
                Ok(value) => dictionary(value),
                Err(error) => lab_failure(&error),
            },
            None => no_session(),
        }
    }

    #[func]
    fn execute_json(&mut self, input: GString) -> VarDictionary {
        if self.view_of.is_some() {
            return failure(
                "lab",
                crate::translation::source("RUST_ECONOMY_ERROR_LAB_CONNECTION"),
            );
        }
        let Some(session) = &mut self.session else {
            return no_session();
        };
        if session.transfer_volumes_ml.len() >= MAX_STEPS {
            return failure(
                "limit",
                crate::translation::source("RUST_LAB_ERROR_RECORD_LIMIT"),
            );
        }
        let input = input.to_string();
        if input.len() > 16384 {
            return failure(
                "operation",
                crate::translation::source("RUST_LAB_ERROR_OPERATION_LENGTH"),
            );
        }
        let operation = match serde_json::from_str::<Operation>(&input) {
            Ok(operation) => operation,
            Err(_) => {
                return failure(
                    "operation",
                    crate::translation::source("RUST_LAB_ERROR_OPERATION_INPUT"),
                );
            }
        };
        // External custody is a one-way boundary owned by the economy adapter.
        if input.contains("__delivered__") {
            return failure(
                "operation",
                crate::translation::source("RUST_LAB_ERROR_ALREADY_DELIVERED"),
            );
        }
        match session.execute(operation) {
            Ok(result) => match session.player_state() {
                Ok(state) => {
                    dictionary(json!({"ok": true, "report": result.player_view(), "state": state}))
                }
                Err(error) => lab_failure(&error),
            },
            Err(error) => lab_failure(&error),
        }
    }

    #[func]
    fn export_record_json(&self) -> VarDictionary {
        let Some(session) = &self.session else {
            return no_session();
        };
        match session.export() {
            Ok(json) => dictionary(json!({"ok": true, "json": json})),
            Err(error) => lab_failure(&error),
        }
    }

    #[func]
    fn replay_record_json(&mut self, input: GString) -> VarDictionary {
        let input = input.to_string();
        if input.len() > MAX_RECORD_BYTES {
            return failure(
                "record",
                crate::translation::source("RUST_LAB_ERROR_FILE_LIMIT"),
            );
        }
        let file = match serde_json::from_str::<ReplayFile>(&input) {
            Ok(file) => file,
            Err(_) => {
                return failure(
                    "record",
                    crate::translation::source("RUST_LAB_ERROR_RECORD_JSON"),
                );
            }
        };
        match Session::replay(file) {
            Ok(session) => {
                self.replace_session(session);
                self.view_of = None;
                self.state_response()
            }
            Err(error) => lab_failure(&error),
        }
    }
}

impl LabSession {
    /// Backend-only handoff to NotebookRecord::from_lab; never a Godot method.
    pub(crate) fn live_record(&self) -> Option<ExperimentRecord> {
        self.session.as_ref().map(Session::player_record)
    }

    /// Unlike the notebook projection, physical custody requires the complete
    /// replay, including setup and delivered-material conservation accounts.
    pub(crate) fn research_record(&self) -> Option<ExperimentRecord> {
        if self.view_of.is_some() {
            return None;
        }
        self.session.as_ref().map(|session| session.lab.record())
    }

    /// Move physical custody to RT1 after its complete candidate validates:
    /// the session stays only as the screen's mirror of the specimen.
    /// The session's description of its bench, for research custody.
    pub(crate) fn research_host(&self) -> Option<String> {
        self.session.as_ref().map(Session::host)
    }

    /// Show a research specimen's bench (a read-only copy).
    pub(crate) fn show_specimen(&mut self, specimen: u64, session: Session) {
        self.session = Some(session);
        self.view_of = Some(specimen);
    }

    pub(crate) fn release_to_research(&mut self, specimen: u64) {
        self.view_of = Some(specimen);
    }

    pub(crate) fn view_of(&self) -> Option<u64> {
        self.view_of
    }

    /// The specimen came back from research custody (its record must be
    /// this mirror's): the session is live material again.
    pub(crate) fn take_back(&mut self) {
        self.view_of = None;
    }

    /// The mirror's complete record (to compare with the specimen).
    pub(crate) fn mirror_record(&self) -> Option<ExperimentRecord> {
        self.session.as_ref().map(|session| session.lab.record())
    }

    /// Bring the mirror up to the specimen's state by carrying out the
    /// operations the research work did (the same replay, so the same
    /// readings; checked against the specimen's record).
    pub(crate) fn advance_mirror(&mut self, record: &ExperimentRecord) -> Result<(), String> {
        let session = self.session.as_mut().ok_or("no mirror")?;
        let done = session.lab.record().steps.len();
        if record.steps.len() < done || record.steps[..done] != session.lab.record().steps[..] {
            return Err("mirror and specimen differ".into());
        }
        let mut next_session = Session {
            lab: Lab::replay(&session.lab.record()).map_err(|e| e.to_string())?,
            seed: session.seed,
            serial: session.serial,
            scenario: session.scenario.clone(),
            transfer_volumes_ml: session.transfer_volumes_ml.clone(),
            setup_steps: session.setup_steps,
        };
        for step in &record.steps[done..] {
            next_session
                .execute(step.operation.clone())
                .map_err(|e| e.to_string())?;
        }
        if &next_session.lab.record() != record {
            return Err("mirror and specimen differ".into());
        }
        *session = next_session;
        Ok(())
    }

    pub(crate) fn live_session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub(crate) fn live_session_mut(&mut self) -> Option<&mut Session> {
        if self.view_of.is_some() {
            return None;
        }
        self.session.as_mut()
    }

    pub(crate) fn replace_session(&mut self, mut session: Session) {
        if let Some(previous) = &self.session {
            session.follow(previous.serial());
        }
        self.session = Some(session);
    }

    pub(crate) fn template_context(&self) -> Option<TemplateContext> {
        self.session.as_ref().map(|session| TemplateContext {
            scenario: session.scenario.id.into(),
            operations: session
                .player_record()
                .steps
                .into_iter()
                .map(|step| step.operation)
                .collect(),
        })
    }

    pub(crate) fn fresh_for_template(
        &self,
        context: Option<&TemplateContext>,
    ) -> Result<Session, LabError> {
        if self.view_of.is_some() {
            return Err(LabError::Invalid(
                "the bench shows a specimen in research".into(),
            ));
        }
        // NOTE2d: a procedure run is an experiment of its own.
        let seed = self.session.as_ref().map_or(0, Session::next_seed);
        let scenario = context.map_or_else(
            || self.session.as_ref().map_or(SCENARIO_ID, |s| s.scenario.id),
            |c| c.scenario.as_str(),
        );
        Session::new(scenario, seed)
    }

    /// Reuse replay's scenario/execute path in isolation, committing only after
    /// every operation and the complete player-state projection succeeds.
    pub(crate) fn replay_template_operations(
        &mut self,
        operations: Vec<Operation>,
        context: Option<&TemplateContext>,
    ) -> VarDictionary {
        if operations.len() > MAX_STEPS {
            return failure(
                "limit",
                crate::translation::source("RUST_LAB_ERROR_PROCEDURE_LIMIT"),
            );
        }
        // NOTE2d: a procedure run is an experiment of its own.
        let seed = self.session.as_ref().map_or(0, Session::next_seed);
        let scenario = context.map_or_else(
            || self.session.as_ref().map_or(SCENARIO_ID, |s| s.scenario.id),
            |context| context.scenario.as_str(),
        );
        let result = (|| {
            let mut session = Session::new(scenario, seed)?;
            for operation in operations {
                session.execute(operation)?;
            }
            let state = session.player_state()?;
            Ok::<_, LabError>((session, state))
        })();
        match result {
            Ok((session, state)) => {
                let response = dictionary(json!({"ok": true, "state": state}));
                self.replace_session(session);
                response
            }
            Err(error) => lab_failure(&error),
        }
    }

    fn state_response(&self) -> VarDictionary {
        let state = self.get_player_state();
        if state.get("ok").is_some_and(|value| value.booleanize()) {
            let mut result = VarDictionary::new();
            result.set("ok", true);
            result.set("state", &state);
            result
        } else {
            state
        }
    }
}

fn no_session() -> VarDictionary {
    failure(
        "session",
        crate::translation::source("RUST_LAB_ERROR_SCENARIO_MISSING"),
    )
}

pub(crate) fn failure(kind: &str, message: &str) -> VarDictionary {
    dictionary(json!({"ok": false, "error": {"kind": kind, "message": message}}))
}

/// Solver diagnostics can contain hidden formulas. Return only classified errors.
fn lab_failure(error: &LabError) -> VarDictionary {
    let (kind, message) = match error {
        LabError::Capacity { .. } => (
            "capacity",
            crate::translation::source("RUST_LAB_ERROR_CAPACITY"),
        ),
        LabError::Temperature { .. } => (
            "temperature",
            crate::translation::source("RUST_LAB_ERROR_TEMPERATURE_RANGE"),
        ),
        LabError::MissingVessel(_) | LabError::MissingEquipment(_) => (
            "target",
            crate::translation::source("RUST_LAB_ERROR_TARGET_MISSING"),
        ),
        LabError::Invalid(_) | LabError::InsufficientStock(_) => (
            "input",
            crate::translation::source("RUST_LAB_ERROR_OPERATION_CONDITIONS"),
        ),
        LabError::Replay(_) => (
            "replay",
            crate::translation::source("RUST_LAB_ERROR_REPLAY"),
        ),
        LabError::Chemistry(_) => ("model", crate::translation::source("RUST_LAB_ERROR_MODEL")),
        LabError::Conservation(_) => (
            "conservation",
            crate::translation::source("RUST_LAB_ERROR_CONSERVATION"),
        ),
    };
    failure(kind, message)
}

// LAB may add observation colors independently of this presentation layer.
#[allow(unreachable_patterns)]
fn color_name(color: Color) -> &'static str {
    match color {
        Color::White => "White",
        Color::Unspecified => "Unspecified",
        Color::Colorless => "Colorless",
        Color::Red => "Red",
        Color::Orange => "Orange",
        Color::YellowOrange => "YellowOrange",
        Color::Yellow => "Yellow",
        Color::Green => "Green",
        Color::Blue => "Blue",
        Color::RedViolet => "RedViolet",
        _ => "Unspecified",
    }
}

fn solvent_volume_ml(vessel: &Vessel) -> f64 {
    vessel
        .inventory
        .iter()
        .filter(|amount| amount.formula == "H2O" && amount.phase == Phase::Liquid)
        .map(|amount| amount.mol * 0.018015 * 1000.0)
        .sum::<f64>()
        .max(0.0)
}

pub(crate) fn fingerprint<T: Serialize>(value: &T) -> Result<String, LabError> {
    let bytes = serde_json::to_vec(value).map_err(|_| LabError::Replay("serialization".into()))?;
    let hash = bytes
        .into_iter()
        .fold(0xcbf29ce484222325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    Ok(format!("{hash:016x}"))
}

pub(crate) fn dictionary(value: Value) -> VarDictionary {
    let mut result = VarDictionary::new();
    if let Value::Object(object) = value {
        for (key, value) in object {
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
            || {
                value
                    .as_f64()
                    .map_or_else(Variant::nil, |number| number.to_variant())
            },
            |value| value.to_variant(),
        ),
        Value::Array(values) => {
            let mut array = VarArray::new();
            for value in values {
                array.push(&variant(value));
            }
            array.to_variant()
        }
        Value::Object(_) => dictionary(value).to_variant(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use chemifacta_research::{
        GameDateTime, NotebookRecord, Quantity, QuantityUnit, RecordId, RecordMetadata,
    };

    pub(crate) fn metadata(id: u64) -> RecordMetadata {
        RecordMetadata {
            id: RecordId(id),
            date: GameDateTime {
                day: 1,
                second_of_day: 0,
            },
            purpose: "検証".into(),
            method: "分別".into(),
            aliquot: "paper".into(),
            conditions: BTreeMap::new(),
            notes: String::new(),
        }
    }

    pub(crate) fn salt_lake_product() -> Session {
        let mut session = Session::new(scenario::SALT_LAKE_ID, 2).unwrap();
        session
            .execute(Operation::FlameTest {
                vessel: "unknown-a".into(),
            })
            .unwrap();
        session
            .execute(Operation::Mix {
                vessel: "unknown-a".into(),
            })
            .unwrap();
        evaporate_to(&mut session, "unknown-a", 0.095);
        session
            .execute(Operation::Filter {
                from: "unknown-a".into(),
                filtrate: "filtrate".into(),
                paper: "gypsum-paper".into(),
            })
            .unwrap();
        evaporate_to(&mut session, "filtrate", 0.075);
        session
            .execute(Operation::FilterWet {
                from: "filtrate".into(),
                filtrate: "beaker".into(),
                paper: "paper".into(),
                retained_liquid_fraction: 0.05,
            })
            .unwrap();
        session
            .execute(Operation::WashCrystals {
                paper: "paper".into(),
                wash: "saturated-brine".into(),
                waste: "waste".into(),
                wash_water_kg: 0.004,
                displacement_fraction: 0.98,
            })
            .unwrap();
        session
            .execute(Operation::Dry {
                vessel: "paper".into(),
            })
            .unwrap();
        session
            .execute(Operation::EvaporateFor {
                vessel: "waste".into(),
                seconds: 0.1,
                power_w: 100.0,
            })
            .unwrap();
        session
    }

    fn evaporate_to(session: &mut Session, vessel: &str, water_kg: f64) {
        let current = solvent_volume_ml(session.vessel(vessel).unwrap()) / 1000.0;
        session
            .execute(Operation::Evaporate {
                vessel: vessel.into(),
                water_kg: current - water_kg,
            })
            .unwrap();
    }

    #[test]
    fn initial_salt_lake_state_is_public_and_setup_free() {
        let session = Session::new(scenario::SALT_LAKE_ID, 2).unwrap();
        let state = session.player_state().unwrap();
        assert!(state["log"].as_array().unwrap().is_empty());
        assert_eq!(state["scenario"], scenario::SALT_LAKE_ID);
        assert_eq!(state["vessels"].as_array().unwrap().len(), 15);
        assert_eq!(state["heaters"][0]["maximum_power_w"], 1000.0);
        for forbidden in [
            "inventory",
            "equilibrium_ph",
            "enabled_solids",
            "Na+",
            "Mg^2+",
        ] {
            assert!(!state.to_string().contains(forbidden), "leaked {forbidden}");
            assert!(
                !session.export().unwrap().contains(forbidden),
                "archive leaked {forbidden}"
            );
        }
    }

    #[test]
    fn salt_lake_new_operations_and_measurement_rng_replay_exactly() {
        let mut session = salt_lake_product();
        let state = session.player_state().unwrap();
        for forbidden in [
            "retained_liquid_fraction",
            "displacement_fraction",
            "enabled_solids",
            "inventory",
        ] {
            assert!(!state.to_string().contains(forbidden), "leaked {forbidden}");
        }
        let saved = session.export().unwrap();
        let mut restored = Session::from_json(&saved).unwrap();
        assert_eq!(restored.player_state().unwrap(), state);
        assert_eq!(restored.export().unwrap(), saved);
        let measure = Operation::Measure {
            vessel: "paper".into(),
            instrument: "balance".into(),
            tare_kg: 0.0,
        };
        assert_eq!(
            restored.execute(measure.clone()).unwrap().player_view(),
            session.execute(measure).unwrap().player_view()
        );
    }

    #[test]
    fn template_context_keeps_each_separation_model_and_derived_condition() {
        let session = salt_lake_product();
        let source = session.player_record();
        let record = NotebookRecord::from_lab(&source, metadata(1)).unwrap();
        let context = TemplateContext {
            scenario: session.scenario.id.into(),
            operations: source
                .steps
                .iter()
                .map(|step| step.operation.clone())
                .collect(),
        };
        context.validate(&record.procedure).unwrap();
        assert!(
            !record
                .steps
                .iter()
                .any(|step| matches!(step.operation, PlayerOperation::ModelConfiguration))
        );
        let (derived, _) = record
            .procedure
            .with_condition(
                "step.6.wash_water_kg",
                Quantity::exact(0.005, QuantityUnit::Kilogram),
            )
            .unwrap();
        let derived_context = context.derive(&derived).unwrap();
        derived_context.validate(&derived).unwrap();
        let operations = derived_context.operations_for(&derived).unwrap();
        assert!(matches!(
            operations[5],
            Operation::FilterWet {
                retained_liquid_fraction: 0.05,
                ..
            }
        ));
        assert!(matches!(
            operations[6],
            Operation::WashCrystals {
                displacement_fraction: 0.98,
                wash_water_kg: 0.005,
                ..
            }
        ));
        let mut replay = Session::new(&derived_context.scenario, session.seed).unwrap();
        for operation in operations {
            replay.execute(operation).unwrap();
        }
        let serialized = serde_json::to_string(&derived_context).unwrap();
        serde_json::from_str::<TemplateContext>(&serialized)
            .unwrap()
            .validate(&derived)
            .unwrap();
        assert_eq!(replay.scenario.id, scenario::SALT_LAKE_ID);
    }

    #[test]
    fn free_bench_replay_stays_compatible_and_backend_configuration_is_rejected() {
        let mut session = Session::new(SCENARIO_ID, 10).unwrap();
        session
            .execute(Operation::Transfer {
                from: "water".into(),
                to: "beaker-1".into(),
                fraction: 0.02,
                selection: Selection::Liquid,
            })
            .unwrap();
        let before = session.export().unwrap();
        assert!(
            session
                .execute(Operation::ConfigureEquilibrium {
                    vessel: "beaker-1".into(),
                    settings: Default::default()
                })
                .is_err()
        );
        assert_eq!(session.export().unwrap(), before);
        assert_eq!(
            Session::from_json(&before).unwrap().player_state().unwrap(),
            session.player_state().unwrap()
        );
        let mut tampered: Value = serde_json::from_str(&before).unwrap();
        tampered["scenario"] = json!(scenario::SALT_LAKE_ID);
        assert!(Session::from_json(&tampered.to_string()).is_err());
    }
}
