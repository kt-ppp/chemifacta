//! Public client assays and inventory-free, verified submission replay archives.
//! The backend ChallengeSession serde representation never crosses into Godot.
use chemifacta_challenge::{
    ChallengeDefinition, ChallengeError, ChallengeSession as ClientSession, InspectionReport,
};
use chemifacta_research::{ClaimId, Notebook};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::lab_session::{LabSession, Session, dictionary, failure, fingerprint};
use crate::notebook_session::{NotebookSession, checked_value, from_dictionary};

const FORMAT: &str = "chemifacta-m6-challenge-replay-v1";
const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_SUBMISSIONS: usize = 1000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NotebookContext {
    notebook: Notebook,
    claim_id: ClaimId,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmissionReplay {
    lab_replay: String,
    vessel: String,
    notebook: Option<NotebookContext>,
    report: InspectionReport,
}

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
    seed: String,
    definition_fingerprint: String,
    #[serde(rename = "attempts")]
    submissions: Vec<SubmissionReplay>,
    verification: String,
}

struct SessionState {
    client: ClientSession,
    seed: u64,
    definition_fingerprint: String,
    submissions: Vec<SubmissionReplay>,
}

impl SessionState {
    fn new(seed: u64) -> Result<Self, AdapterError> {
        let definition = ChallengeDefinition::builtin_salt_lake()?;
        let definition_fingerprint =
            fingerprint(&definition).map_err(|_| AdapterError::replay())?;
        Ok(Self {
            client: ClientSession::new(definition, seed)?,
            seed,
            definition_fingerprint,
            submissions: Vec::new(),
        })
    }

    fn state(&self) -> Result<Value, AdapterError> {
        // Serialize only the public DTO. Never serialize `client` for display.
        let view = self.client.player_view();
        let mut state = checked_value(&view).map_err(|_| AdapterError::replay())?;
        state["ok"] = json!(true);
        for inspection in state["inspections"].as_array_mut().into_iter().flatten() {
            let attempt = inspection["attempt"]
                .as_u64()
                .ok_or_else(AdapterError::replay)?;
            let report = view
                .inspections
                .iter()
                .find(|report| report.attempt == attempt)
                .ok_or_else(AdapterError::replay)?;
            inspection["failure_messages"] = json!(failure_messages(report, view.conditions));
        }
        Ok(state)
    }

    fn submit(
        &mut self,
        lab: &Session,
        vessel: &str,
        notebook: Option<NotebookContext>,
    ) -> Result<Value, AdapterError> {
        if self.submissions.len() >= MAX_SUBMISSIONS {
            return Err(AdapterError::limit());
        }
        let material = lab.vessel(vessel).ok_or_else(AdapterError::target)?;
        let lab_replay = lab.export().map_err(|_| AdapterError::replay())?;
        // Validate the complete response and archive before committing either
        // history. Bad input/save size must not consume RNG or issue rewards.
        let mut candidate = Self {
            client: self.client.clone(),
            seed: self.seed,
            definition_fingerprint: self.definition_fingerprint.clone(),
            submissions: self.submissions.clone(),
        };
        let report = match &notebook {
            Some(context) => candidate.client.submit_with_notebook(
                material,
                &context.notebook,
                context.claim_id,
            )?,
            None => candidate.client.submit(material)?,
        };
        candidate.submissions.push(SubmissionReplay {
            lab_replay,
            vessel: vessel.into(),
            notebook,
            report: report.clone(),
        });
        candidate.export()?;
        let state = candidate.state()?;
        let failure_messages = failure_messages(&report, candidate.client.player_view().conditions);
        let response = json!({"ok": true, "report": report, "failure_messages": failure_messages, "state": state});
        *self = candidate;
        Ok(response)
    }

    fn export(&self) -> Result<String, AdapterError> {
        let file = ReplayFile {
            ledger: Some(chemifacta_core::ledger::LedgerStamp::current()),
            format: FORMAT.into(),
            seed: self.seed.to_string(),
            definition_fingerprint: self.definition_fingerprint.clone(),
            submissions: self.submissions.clone(),
            // Only this one-way checksum is derived from hidden backend state.
            verification: fingerprint(&self.client).map_err(|_| AdapterError::replay())?,
        };
        let json = serde_json::to_string(&file).map_err(|_| AdapterError::replay())?;
        if json.len() > MAX_BYTES {
            return Err(AdapterError::limit());
        }
        Ok(json)
    }

    fn restore(input: &str) -> Result<Self, AdapterError> {
        if input.len() > MAX_BYTES {
            return Err(AdapterError::limit());
        }
        let file: ReplayFile = serde_json::from_str(input).map_err(|_| AdapterError::replay())?;
        if file.format != FORMAT || file.submissions.len() > MAX_SUBMISSIONS {
            return Err(AdapterError::replay());
        }
        let seed = file.seed.parse().map_err(|_| AdapterError::replay())?;
        let mut session = Self::new(seed)?;
        if file.definition_fingerprint != session.definition_fingerprint {
            return Err(AdapterError::replay());
        }
        for entry in file.submissions {
            let lab = Session::from_json(&entry.lab_replay).map_err(|_| AdapterError::replay())?;
            let material = lab.vessel(&entry.vessel).ok_or_else(AdapterError::target)?;
            let report = match &entry.notebook {
                Some(context) => session.client.submit_with_notebook(
                    material,
                    &context.notebook,
                    context.claim_id,
                )?,
                None => session.client.submit(material)?,
            };
            if report != entry.report {
                return Err(AdapterError::replay());
            }
            session.submissions.push(entry);
        }
        if fingerprint(&session.client).map_err(|_| AdapterError::replay())? != file.verification {
            return Err(AdapterError::replay());
        }
        session.state()?;
        Ok(session)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimContext {
    claim_id: u64,
}

/// Player-facing explanations of a failed inspection, from the reported
/// values and the public limits only. Mass fractions are shown as percent.
pub(crate) fn failure_messages(
    report: &chemifacta_challenge::InspectionReport,
    conditions: chemifacta_challenge::AcceptanceConditions,
) -> Vec<String> {
    use crate::translation::format_source;
    use chemifacta_challenge::FailureReason;
    let percent = |fraction: f64| format!("{:.1}", fraction * 100.0);
    report
        .reasons
        .iter()
        .map(|reason| match reason {
            FailureReason::MeasuredMassBelowMinimum => format_source(
                "RUST_CHALLENGE_FAILURE_MASS",
                &[
                    ("{}", report.mass_kg.value.to_string()),
                    ("{}", report.mass_kg.maximum_error.to_string()),
                    ("{}", conditions.minimum_mass_kg.to_string()),
                ],
            ),
            FailureReason::MeasuredNaclFractionBelowMinimum => format_source(
                "RUST_CHALLENGE_FAILURE_PURITY",
                &[
                    ("{}", report.component.clone()),
                    ("{:.1}", percent(report.nacl_mass_fraction.value)),
                    ("{:.1}", percent(report.nacl_mass_fraction.maximum_error)),
                    ("{:.1}", percent(conditions.minimum_nacl_mass_fraction)),
                ],
            ),
        })
        .collect()
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct ChallengeSession {
    session: Option<SessionState>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for ChallengeSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            session: None,
            base,
        }
    }
}

#[godot_api]
impl ChallengeSession {
    #[func]
    fn start(&mut self, seed: i64) -> VarDictionary {
        let Ok(seed) = u64::try_from(seed) else {
            return failure(
                "seed",
                crate::translation::source("RUST_CHALLENGE_ERROR_SEED"),
            );
        };
        response((|| {
            let session = SessionState::new(seed)?;
            let state = session.state()?;
            self.session = Some(session);
            Ok(json!({"ok": true, "state": state}))
        })())
    }

    #[func]
    fn get_player_state(&self) -> VarDictionary {
        response(
            self.session
                .as_ref()
                .ok_or_else(AdapterError::session)
                .and_then(SessionState::state),
        )
    }

    #[func]
    fn submit(&mut self, lab: Gd<LabSession>, vessel: GString) -> VarDictionary {
        response((|| {
            let session = self.session.as_mut().ok_or_else(AdapterError::session)?;
            let lab = lab.bind();
            let lab = lab.live_session().ok_or_else(AdapterError::lab)?;
            session.submit(lab, &vessel.to_string(), None)
        })())
    }

    /// Accept `{claim_id: int}` or an integer claim ID for GDScript callers.
    #[func]
    fn submit_with_notebook(
        &mut self,
        lab: Gd<LabSession>,
        vessel: GString,
        notebook: Gd<NotebookSession>,
        context: Variant,
    ) -> VarDictionary {
        let claim_id = if context.get_type() == VariantType::INT {
            match context
                .try_to::<i64>()
                .ok()
                .and_then(|id| u64::try_from(id).ok())
            {
                Some(id) => id,
                None => {
                    return failure(
                        "id",
                        crate::translation::source("RUST_CHALLENGE_ERROR_CLAIM_ID"),
                    );
                }
            }
        } else {
            let Ok(context) = context.try_to::<VarDictionary>() else {
                return failure(
                    "input",
                    crate::translation::source("RUST_CHALLENGE_ERROR_CLAIM_INPUT"),
                );
            };
            match from_dictionary::<ClaimContext>(context) {
                Ok(context) => context.claim_id,
                Err(error) => return error.dictionary(),
            }
        };
        response((|| {
            let session = self.session.as_mut().ok_or_else(AdapterError::session)?;
            let lab = lab.bind();
            let lab = lab.live_session().ok_or_else(AdapterError::lab)?;
            let notebook = NotebookContext {
                notebook: notebook.bind().notebook().clone(),
                claim_id: ClaimId(claim_id),
            };
            session.submit(lab, &vessel.to_string(), Some(notebook))
        })())
    }

    #[func]
    fn record_inspection(
        &self,
        mut notebook: Gd<NotebookSession>,
        attempt: i64,
        metadata: VarDictionary,
    ) -> VarDictionary {
        let Some(report) = self.inspection(attempt) else {
            return failure(
                "missing",
                crate::translation::source("RUST_CHALLENGE_ERROR_INSPECTION_MISSING"),
            );
        };
        notebook.bind_mut().insert_inspection(&report, metadata)
    }

    #[func]
    fn export_json(&self) -> VarDictionary {
        response((|| {
            let session = self.session.as_ref().ok_or_else(AdapterError::session)?;
            Ok(json!({"ok": true, "json": session.export()?}))
        })())
    }

    #[func]
    fn restore_json(&mut self, json: GString) -> VarDictionary {
        response((|| {
            let session = SessionState::restore(&json.to_string())?;
            let state = session.state()?;
            self.session = Some(session);
            Ok(json!({"ok": true, "state": state}))
        })())
    }
}

impl ChallengeSession {
    pub(crate) fn inspection(&self, attempt: i64) -> Option<InspectionReport> {
        let attempt = u64::try_from(attempt).ok()?;
        self.session
            .as_ref()?
            .client
            .player_view()
            .inspections
            .into_iter()
            .find(|report| report.attempt == attempt)
    }
}

#[derive(Debug)]
struct AdapterError {
    kind: &'static str,
    message: &'static str,
}

impl AdapterError {
    fn session() -> Self {
        Self {
            kind: "session",
            message: crate::translation::source("RUST_CHALLENGE_ERROR_NOT_STARTED"),
        }
    }
    fn lab() -> Self {
        Self {
            kind: "session",
            message: crate::translation::source("RUST_LAB_ERROR_SCENARIO_MISSING"),
        }
    }
    fn target() -> Self {
        Self {
            kind: "target",
            message: crate::translation::source("RUST_CHALLENGE_ERROR_VESSEL_MISSING"),
        }
    }
    fn limit() -> Self {
        Self {
            kind: "limit",
            message: crate::translation::source("RUST_CHALLENGE_ERROR_LIMIT"),
        }
    }
    fn replay() -> Self {
        Self {
            kind: "replay",
            message: crate::translation::source("RUST_CHALLENGE_ERROR_REPLAY"),
        }
    }
}

impl From<ChallengeError> for AdapterError {
    fn from(error: ChallengeError) -> Self {
        // Never forward backend diagnostics, which may contain hidden formulas.
        match error {
            ChallengeError::NotDrySolid => Self {
                kind: "not_dry",
                message: crate::translation::source("RUST_CHALLENGE_ERROR_WET_SAMPLE"),
            },
            ChallengeError::EmptySubmission => Self {
                kind: "empty",
                message: crate::translation::source("RUST_CHALLENGE_ERROR_EMPTY_SAMPLE"),
            },
            ChallengeError::Research(_) => Self {
                kind: "notebook",
                message: crate::translation::source("RUST_CHALLENGE_ERROR_EVIDENCE"),
            },
            ChallengeError::Invalid(_) | ChallengeError::Toml(_) => Self {
                kind: "input",
                message: crate::translation::source("RUST_CHALLENGE_ERROR_MODEL"),
            },
        }
    }
}

fn response(result: Result<Value, AdapterError>) -> VarDictionary {
    match result {
        Ok(value) => dictionary(value),
        Err(error) => failure(error.kind, error.message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab_session::tests::{metadata, salt_lake_product};
    use chemifacta_lab::Operation;

    fn assert_no_component_breakdown(value: &Value) {
        let visible = value.to_string();
        for hidden in [
            "\"components\"",
            "\"analyte\"",
            "calcium",
            "magnesium",
            "potassium",
            "sulfate",
            "依頼主成分分析",
            "MgCl2",
            "CaCl2",
            "CaSO4",
        ] {
            assert!(
                !visible.contains(hidden),
                "component breakdown leaked: {hidden}"
            );
        }
    }

    #[test]
    fn invalid_submissions_preserve_rng_rewards_and_archive() {
        let mut session = SessionState::new(123).unwrap();
        let lab = Session::new(crate::scenario::SALT_LAKE_ID, 2).unwrap();
        let before = session.export().unwrap();
        assert_eq!(
            session.submit(&lab, "unknown-a", None).unwrap_err().kind,
            "not_dry"
        );
        assert_eq!(
            session.submit(&lab, "test-a", None).unwrap_err().kind,
            "empty"
        );
        assert_eq!(
            session.submit(&lab, "missing", None).unwrap_err().kind,
            "target"
        );
        assert_eq!(session.export().unwrap(), before);
    }

    #[test]
    fn assays_roundtrip_notebook_rewards_and_next_rng_without_inventory() {
        let lab = salt_lake_product();
        let mut session = SessionState::new(123).unwrap();
        let result = session.submit(&lab, "paper", None).unwrap();
        assert_eq!(result["report"]["passed"], true);
        assert_no_component_breakdown(&result);
        let report = session.client.player_view().inspections[0].clone();
        let record = report.to_notebook_record(metadata(1)).unwrap();
        assert_no_component_breakdown(&serde_json::to_value(&record).unwrap());
        let mut notebook = Notebook::default();
        notebook.insert_record(record).unwrap();
        notebook
            .add_claim(ClaimId(3), "再結晶条件の仮説".into())
            .unwrap();
        session
            .submit(
                &lab,
                "paper",
                Some(NotebookContext {
                    notebook,
                    claim_id: ClaimId(3),
                }),
            )
            .unwrap();
        let saved = session.export().unwrap();
        assert_no_component_breakdown(&serde_json::from_str(&saved).unwrap());
        for forbidden in [
            "inventory",
            "rng_state",
            "final_state",
            "equilibrium_ph",
            "\"mol\"",
            "enabled_solids",
        ] {
            assert!(!saved.contains(forbidden), "leaked {forbidden}");
        }
        let mut restored = SessionState::restore(&saved).unwrap();
        assert_eq!(restored.state().unwrap(), session.state().unwrap());
        assert_eq!(restored.export().unwrap(), saved);
        assert_eq!(
            restored.submit(&lab, "paper", None).unwrap(),
            session.submit(&lab, "paper", None).unwrap()
        );
        assert_eq!(
            session.client.player_view().total_funds,
            report.reward.total_funds
        );
    }

    #[test]
    fn whole_dried_sample_fails_and_tampered_assay_is_rejected() {
        let mut lab = Session::new(crate::scenario::SALT_LAKE_ID, 2).unwrap();
        lab.execute(Operation::Mix {
            vessel: "unknown-a".into(),
        })
        .unwrap();
        lab.execute(Operation::Dry {
            vessel: "unknown-a".into(),
        })
        .unwrap();
        let mut session = SessionState::new(123).unwrap();
        let result = session.submit(&lab, "unknown-a", None).unwrap();
        assert_eq!(result["report"]["passed"], false);
        assert_no_component_breakdown(&result);
        let findings = result["report"]["quality_findings"].as_array().unwrap();
        assert!(findings.contains(&json!("bitter")));
        assert!(findings.contains(&json!("hygroscopic")));
        assert!(findings.contains(&json!("cloudy_when_dissolved")));
        let report = session.client.player_view().inspections[0].clone();
        let record = report.to_notebook_record(metadata(1)).unwrap();
        assert_no_component_breakdown(&serde_json::to_value(&record).unwrap());
        // The notes keep each finding's stored original (shown through saved_text.gd).
        for finding in [
            chemifacta_challenge::QualityFinding::Bitter,
            chemifacta_challenge::QualityFinding::Hygroscopic,
            chemifacta_challenge::QualityFinding::CloudyWhenDissolved,
        ] {
            assert!(
                record
                    .metadata
                    .notes
                    .contains(chemifacta_challenge::saved::finding(finding))
            );
        }
        assert!(!result["failure_messages"].as_array().unwrap().is_empty());
        let saved = session.export().unwrap();
        let mut tampered: Value = serde_json::from_str(&saved).unwrap();
        tampered["attempts"][0]["report"]["nacl_mass_fraction"]["value"] = json!(1.0);
        assert!(SessionState::restore(&tampered.to_string()).is_err());
        let mut tampered: Value = serde_json::from_str(&saved).unwrap();
        tampered["verification"] = json!("wrong");
        assert!(SessionState::restore(&tampered.to_string()).is_err());
        assert_eq!(session.export().unwrap(), saved);
    }
}
