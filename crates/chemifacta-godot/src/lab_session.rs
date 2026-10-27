//! Godot presentation boundary: never serialize Bench or ExperimentRecord here.
use std::collections::BTreeMap;

use chemifacta_lab::Color;
use chemifacta_lab::*;
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::scenario::{SCENARIO_ID, Scenario, free_bench};

const MAX_RECORD_BYTES: usize = 8 * 1024 * 1024;
const MAX_STEPS: usize = 5000;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplayFile {
    format: String,
    scenario: String,
    seed: String,
    manifest: ModelManifest,
    scenario_fingerprint: String,
    operations: Vec<Operation>,
    reports: Vec<PlayerReport>,
    verification: String,
}

struct Session {
    lab: Lab,
    seed: u64,
    scenario: Scenario,
    transfer_volumes_ml: Vec<Option<f64>>,
}

impl Session {
    fn new(seed: u64) -> Result<Self, LabError> {
        let scenario = free_bench();
        let lab = Lab::new(scenario.bench(), seed)?;
        Ok(Self {
            lab,
            seed,
            scenario,
            transfer_volumes_ml: Vec::new(),
        })
    }

    fn replay(file: ReplayFile) -> Result<Self, LabError> {
        if file.format != "chemifacta-m5-replay-v1"
            || file.scenario != SCENARIO_ID
            || file.operations.len() > MAX_STEPS
            || file.operations.len() != file.reports.len()
        {
            return Err(LabError::Replay("format".into()));
        }
        let seed = file
            .seed
            .parse()
            .map_err(|_| LabError::Replay("seed".into()))?;
        let mut session = Self::new(seed)?;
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

    fn execute(&mut self, operation: Operation) -> Result<StepResult, LabError> {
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

    fn export(&self) -> Result<String, LabError> {
        let record = self.lab.record();
        let file = ReplayFile {
            format: "chemifacta-m5-replay-v1".into(),
            scenario: SCENARIO_ID.into(),
            seed: self.seed.to_string(),
            manifest: record.manifest.clone(),
            scenario_fingerprint: fingerprint(&self.scenario.bench())?,
            operations: record
                .steps
                .iter()
                .map(|step| step.operation.clone())
                .collect(),
            reports: record
                .steps
                .iter()
                .map(|step| step.result.player_view())
                .collect(),
            verification: fingerprint(&record)?,
        };
        serde_json::to_string(&file).map_err(|_| LabError::Replay("serialization".into()))
    }

    fn player_state(&self) -> Result<Value, LabError> {
        // Observe is evaluated by LAB in a disposable state copy. It does not
        // advance the live clock, consume its RNG, or add hidden UI operations.
        let mut observer = Lab::new(self.lab.state().clone(), 0)?;
        let mut colors: BTreeMap<String, Color> = BTreeMap::new();
        let record = self.lab.record();
        let mut log = Vec::new();
        for (index, step) in record.steps.iter().enumerate() {
            if !matches!(
                step.operation,
                Operation::Measure { .. }
                    | Operation::Observe { .. }
                    | Operation::Indicate { .. }
                    | Operation::Calibrate { .. }
            ) {
                // A color probe is an instantaneous observation, not persistent dye.
                colors.clear();
            }
            if let Some(indicator) = &step.result.player_view().indicator {
                colors.insert(indicator.vessel.clone(), indicator.color);
            }
            log.push(
                json!({"operation": step.operation, "report": step.result.player_view(),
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
                    ("未観察", "Unspecified", "Unobserved"),
                    |observation| match observation.kind {
                        ObservationKind::Turbid { color } => {
                            ("濁り・固体あり", color_name(color), "Turbid")
                        }
                        ObservationKind::SolidPresent { color } => {
                            ("固体あり", color_name(color), "SolidPresent")
                        }
                        ObservationKind::NoVisibleChange => {
                            ("目視できる固体なし", "Unspecified", "NoVisibleChange")
                        }
                        _ => ("外観に変化", "Unspecified", "Other"),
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
        Ok(
            json!({"ok": true, "scenario": SCENARIO_ID, "elapsed_s": self.lab.state().elapsed_s,
            "vessels": vessels, "instruments": instruments,
            "indicators": [
                {"id": "Phenolphthalein", "label": "フェノールフタレイン"},
                {"id": "MethylOrange", "label": "メチルオレンジ"},
                {"id": "BromothymolBlue", "label": "BTB"}], "log": log}),
        )
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct LabSession {
    session: Option<Session>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for LabSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            session: None,
            base,
        }
    }
}

#[godot_api]
impl LabSession {
    #[func]
    fn load_scenario(&mut self, id: GString, seed: i64) -> VarDictionary {
        if id != SCENARIO_ID || seed < 0 {
            return failure(
                "scenario",
                "シナリオ ID または乱数シードを確認してください。",
            );
        }
        match Session::new(seed as u64) {
            Ok(session) => {
                self.session = Some(session);
                self.state_response()
            }
            Err(error) => lab_failure(&error),
        }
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
        let Some(session) = &mut self.session else {
            return no_session();
        };
        if session.lab.record().steps.len() >= MAX_STEPS {
            return failure(
                "limit",
                "操作記録が上限に達しました。実験を保存して新しい実験を開始してください。",
            );
        }
        let input = input.to_string();
        if input.len() > 16384 {
            return failure("operation", "操作の入力が長すぎます。");
        }
        let operation = match serde_json::from_str::<Operation>(&input) {
            Ok(operation) => operation,
            Err(_) => return failure("operation", "操作の形式・値・対象を確認してください。"),
        };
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
            return failure("record", "記録ファイルが大きすぎます。");
        }
        let file = match serde_json::from_str::<ReplayFile>(&input) {
            Ok(file) => file,
            Err(_) => {
                return failure(
                    "record",
                    "記録 JSON を読み取れません。現在の実験は維持されています。",
                );
            }
        };
        match Session::replay(file) {
            Ok(session) => {
                self.session = Some(session);
                self.state_response()
            }
            Err(error) => lab_failure(&error),
        }
    }
}

impl LabSession {
    /// Backend-only handoff to NotebookRecord::from_lab; never a Godot method.
    pub(crate) fn live_record(&self) -> Option<ExperimentRecord> {
        self.session.as_ref().map(|session| session.lab.record())
    }

    /// Reuse replay's scenario/execute path in isolation, committing only after
    /// every operation and the complete player-state projection succeeds.
    pub(crate) fn replay_template_operations(
        &mut self,
        operations: Vec<Operation>,
    ) -> VarDictionary {
        if operations.len() > MAX_STEPS {
            return failure("limit", "手順の操作数が上限を超えています。");
        }
        let seed = self.session.as_ref().map_or(0, |session| session.seed);
        let result = (|| {
            let mut session = Session::new(seed)?;
            for operation in operations {
                session.execute(operation)?;
            }
            let state = session.player_state()?;
            Ok::<_, LabError>((session, state))
        })();
        match result {
            Ok((session, state)) => {
                let response = dictionary(json!({"ok": true, "state": state}));
                self.session = Some(session);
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
    failure("session", "実験シナリオを先に読み込んでください。")
}

fn failure(kind: &str, message: &str) -> VarDictionary {
    dictionary(json!({"ok": false, "error": {"kind": kind, "message": message}}))
}

/// Solver diagnostics can contain hidden formulas. Return only classified errors.
fn lab_failure(error: &LabError) -> VarDictionary {
    let (kind, message) = match error {
        LabError::Capacity { .. } => (
            "capacity",
            "容器の容量を超えます。加える体積または質量を減らしてください。",
        ),
        LabError::Temperature { .. } => (
            "temperature",
            "温度が熱モデルの範囲（15〜35 ℃）を外れます。出力や時間を減らしてください。",
        ),
        LabError::MissingVessel(_) | LabError::MissingEquipment(_) => {
            ("target", "選択した容器・器具が見つかりません。")
        }
        LabError::Invalid(_) => (
            "input",
            "操作条件を確認してください。量は在庫以内、出力は 0〜100 W です。懸濁液は先に撹拌し、移送先は別の容器を選んでください。",
        ),
        LabError::Replay(_) => (
            "replay",
            "記録と現在のシナリオ・モデル・計算結果が一致しません。現在の実験は維持されています。",
        ),
        LabError::Chemistry(_) => (
            "model",
            "この操作は現在の化学モデル・データで評価できません。条件を変更してください。",
        ),
        LabError::Conservation(_) => (
            "conservation",
            "保存則の検証に失敗したため操作を取り消しました。",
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

fn fingerprint<T: Serialize>(value: &T) -> Result<String, LabError> {
    let bytes = serde_json::to_vec(value).map_err(|_| LabError::Replay("serialization".into()))?;
    let hash = bytes
        .into_iter()
        .fold(0xcbf29ce484222325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    Ok(format!("{hash:016x}"))
}

fn dictionary(value: Value) -> VarDictionary {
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
