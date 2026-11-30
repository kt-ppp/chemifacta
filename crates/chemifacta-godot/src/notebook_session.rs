//! Player knowledge only. No replay archive, hidden bench or truth API is exposed.
use std::collections::BTreeMap;

use chemifacta_research::{
    ClaimId, Evidence, EvidenceRef, GraphQuery, Notebook, NotebookRecord, Prediction, PredictionId,
    Quantity, QuantityUnit, RecordId, RecordMetadata, ResearchError, SampleId, TemplateId,
    UnknownSample,
};
use godot::prelude::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

use crate::challenge_session::ChallengeSession;
use crate::lab_session::{LabSession, TemplateContext};
use crate::process_session::ProcessSession;
use chemifacta_challenge::InspectionReport;

const FORMAT: &str = "chemifacta-m52-notebook-v1";
const MAX_JSON_BYTES: usize = 8 * 1024 * 1024;
const MAX_DEPTH: usize = 64;
const MAX_VALUES: usize = 250_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordAssociation {
    sample_id: Option<SampleId>,
    template_id: Option<TemplateId>,
}

#[derive(Deserialize)]
struct MetadataInput {
    #[serde(flatten)]
    metadata: RecordMetadata,
    sample_id: Option<SampleId>,
    template_id: Option<TemplateId>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NotebookFile {
    #[serde(
        default = "chemifacta_core::ledger::current_stamp",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "chemifacta_core::ledger::deserialize_stamp"
    )]
    ledger: Option<chemifacta_core::ledger::LedgerStamp>,
    format: String,
    notebook: Notebook,
    associations: BTreeMap<RecordId, RecordAssociation>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    record_contexts: BTreeMap<RecordId, TemplateContext>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    template_contexts: BTreeMap<TemplateId, TemplateContext>,
}

impl Default for NotebookFile {
    fn default() -> Self {
        Self {
            ledger: Some(chemifacta_core::ledger::LedgerStamp::current()),
            format: FORMAT.into(),
            notebook: Notebook::default(),
            associations: BTreeMap::new(),
            record_contexts: BTreeMap::new(),
            template_contexts: BTreeMap::new(),
        }
    }
}

impl NotebookFile {
    fn validate(&self) -> Result<(), BoundaryError> {
        if self.format != FORMAT {
            return Err(BoundaryError::new(
                "format",
                crate::translation::source("RUST_NOTEBOOK_ERROR_SAVE_FORMAT"),
            ));
        }
        self.notebook.validate()?;
        for (id, association) in &self.associations {
            if id.0 > i64::MAX as u64 || self.notebook.record(*id).is_none() {
                return Err(BoundaryError::association());
            }
            self.validate_association(association)?;
        }
        for (id, context) in &self.record_contexts {
            let record = self
                .notebook
                .record(*id)
                .ok_or_else(BoundaryError::association)?;
            context.validate(&record.procedure)?;
        }
        for (id, context) in &self.template_contexts {
            let template = self
                .notebook
                .template(*id)
                .ok_or_else(BoundaryError::association)?;
            context.validate(&template.procedure)?;
        }
        // Check integer values before Godot conversion, including nested IDs,
        // references and event counters. Never silently coerce them into f64.
        checked_value(self)?;
        Ok(())
    }

    fn validate_association(&self, association: &RecordAssociation) -> Result<(), BoundaryError> {
        if association
            .sample_id
            .is_some_and(|id| self.notebook.sample(id).is_none())
            || association
                .template_id
                .is_some_and(|id| self.notebook.template(id).is_none())
        {
            return Err(BoundaryError::association());
        }
        Ok(())
    }

    fn record_value(&self, record: &NotebookRecord) -> Result<Value, BoundaryError> {
        let association = self.associations.get(&record.metadata.id);
        record_value(record, association)
    }

    fn state(&self) -> Result<Value, BoundaryError> {
        let records = self
            .notebook
            .records()
            .map(|record| self.record_value(record))
            .collect::<Result<Vec<_>, _>>()?;
        let mut assessments = Vec::new();
        for claim in self.notebook.claims() {
            assessments.push(json!({
                "claim_id": claim.id,
                "assessment": self.notebook.assess_claim(claim.id)?,
            }));
        }
        checked_value(&json!({
            "ok": true,
            "records": records,
            "templates": self.notebook.templates().collect::<Vec<_>>(),
            "claims": self.notebook.claims().collect::<Vec<_>>(),
            "samples": self.notebook.samples().collect::<Vec<_>>(),
            "assessments": assessments,
        }))
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct NotebookSession {
    file: NotebookFile,
    base: Base<RefCounted>,
}

impl NotebookSession {
    pub(crate) fn recovery_notebook(&self) -> &Notebook {
        &self.file.notebook
    }

    pub(crate) fn commit_recovery_notebook(&mut self, notebook: Notebook) {
        self.file.notebook = notebook;
    }
}

#[godot_api]
impl IRefCounted for NotebookSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: NotebookFile::default(),
            base,
        }
    }
}

#[godot_api]
impl NotebookSession {
    /// RT1b-2: a template's procedure as bench operations (the sandbox
    /// bench turns it into a draft instead of carrying it out).
    #[func]
    fn template_operations(&self, id: i64) -> VarDictionary {
        match self.template_execution(id) {
            Ok((operations, _)) => match serde_json::to_value(&operations) {
                Ok(value) => crate::lab_session::dictionary(
                    serde_json::json!({"ok": true, "operations": value}),
                ),
                Err(_) => crate::lab_session::failure(
                    "notebook",
                    crate::translation::source("RUST_COMMON_ERROR_DATA"),
                ),
            },
            Err(error) => crate::lab_session::failure("notebook", error.message),
        }
    }

    /// Public calculated notes only; never fabricate calibrated measurements or
    /// automatically promote an industrial claim from a deterministic solve.
    #[func]
    fn insert_process_record(
        &mut self,
        process: Gd<ProcessSession>,
        metadata: VarDictionary,
    ) -> VarDictionary {
        response((|| {
            let input: MetadataInput = from_dictionary(metadata)?;
            let association = RecordAssociation {
                sample_id: input.sample_id,
                template_id: input.template_id,
            };
            self.file.validate_association(&association)?;
            let record = process
                .bind()
                .notebook_record(input.metadata)
                .map_err(|_| {
                    BoundaryError::new(
                        "process",
                        crate::translation::source("RUST_NOTEBOOK_ERROR_PROCESS_RECORD"),
                    )
                })?;
            let id = record.metadata.id;
            let value = record_value(&record, Some(&association))?;
            self.file.notebook.insert_record(record)?;
            self.file.associations.insert(id, association);
            Ok(json!({"ok": true, "record": value}))
        })())
    }

    #[func]
    fn insert_record(&mut self, lab: Gd<LabSession>, metadata: VarDictionary) -> VarDictionary {
        response((|| {
            let input: MetadataInput = from_dictionary(metadata)?;
            let association = RecordAssociation {
                sample_id: input.sample_id,
                template_id: input.template_id,
            };
            self.file.validate_association(&association)?;
            let source = lab.bind().live_record().ok_or_else(|| {
                BoundaryError::new(
                    "session",
                    crate::translation::source("RUST_LAB_ERROR_SCENARIO_MISSING"),
                )
            })?;
            let record = NotebookRecord::from_lab(&source, input.metadata)?;
            let id = record.metadata.id;
            let value = record_value(&record, Some(&association))?;
            self.file.notebook.insert_record(record)?;
            self.file.associations.insert(id, association);
            if let Some(context) = lab.bind().template_context() {
                self.file.record_contexts.insert(id, context);
            }
            Ok(json!({"ok": true, "record": value}))
        })())
    }

    #[func]
    fn insert_challenge_record(
        &mut self,
        challenge: Gd<ChallengeSession>,
        attempt: i64,
        metadata: VarDictionary,
    ) -> VarDictionary {
        let Some(report) = challenge.bind().inspection(attempt) else {
            return BoundaryError::new(
                "missing",
                crate::translation::source("RUST_CHALLENGE_ERROR_INSPECTION_MISSING"),
            )
            .dictionary();
        };
        self.insert_inspection(&report, metadata)
    }

    #[func]
    fn get_state(&self) -> VarDictionary {
        response(self.file.state())
    }

    #[func]
    fn graph_series(&self, record_ids: Array<i64>, query: VarDictionary) -> VarDictionary {
        response((|| {
            let ids = record_ids
                .iter_shared()
                .map(|id| identifier(id).map(RecordId))
                .collect::<Result<Vec<_>, _>>()?;
            let query: GraphQuery = from_dictionary(query)?;
            let series = self.file.notebook.graph_series(&ids, &query)?;
            Ok(json!({"ok": true, "series": series}))
        })())
    }

    #[func]
    fn save_template(&mut self, id: i64, record_id: i64, title: GString) -> VarDictionary {
        response((|| {
            self.file.notebook.save_template(
                TemplateId(identifier(id)?),
                RecordId(identifier(record_id)?),
                title.to_string(),
            )?;
            if let Some(context) = self
                .file
                .record_contexts
                .get(&RecordId(identifier(record_id)?))
            {
                self.file
                    .template_contexts
                    .insert(TemplateId(identifier(id)?), context.clone());
            }
            Ok(json!({"ok": true}))
        })())
    }

    #[func]
    fn derive_template(
        &mut self,
        id: i64,
        parent: i64,
        title: GString,
        condition: GString,
        quantity: VarDictionary,
    ) -> VarDictionary {
        response((|| {
            let quantity: Quantity = from_dictionary(quantity)?;
            let derived_context = self
                .file
                .template_contexts
                .get(&TemplateId(identifier(parent)?))
                .map(|context| {
                    let parent = self
                        .file
                        .notebook
                        .template(TemplateId(identifier(parent)?))
                        .ok_or_else(BoundaryError::association)?;
                    let (procedure, _) = parent
                        .procedure
                        .with_condition(&condition.to_string(), quantity)?;
                    Ok::<_, BoundaryError>(context.derive(&procedure)?)
                })
                .transpose()?;
            self.file.notebook.derive_template(
                TemplateId(identifier(id)?),
                TemplateId(identifier(parent)?),
                title.to_string(),
                &condition.to_string(),
                quantity,
            )?;
            if let Some(context) = derived_context {
                self.file
                    .template_contexts
                    .insert(TemplateId(identifier(id)?), context);
            }
            Ok(json!({"ok": true}))
        })())
    }

    #[func]
    fn run_template(&self, id: i64, mut lab: Gd<LabSession>) -> VarDictionary {
        let operations = self.template_execution(id);
        match operations {
            Ok((operations, context)) => lab
                .bind_mut()
                .replay_template_operations(operations, context),
            Err(error) => error.dictionary(),
        }
    }

    #[func]
    fn add_claim(&mut self, id: i64, statement: GString) -> VarDictionary {
        response((|| {
            self.file
                .notebook
                .add_claim(ClaimId(identifier(id)?), statement.to_string())?;
            Ok(json!({"ok": true}))
        })())
    }
    #[func]
    fn set_hypothesis(&mut self, id: i64, text: GString) -> VarDictionary {
        response((|| {
            let text = text.to_string();
            let hypothesis = if text.trim().is_empty() {
                None
            } else {
                Some(text)
            };
            self.file
                .notebook
                .set_hypothesis(ClaimId(identifier(id)?), hypothesis)?;
            Ok(json!({"ok": true}))
        })())
    }

    #[func]
    fn register_prediction(&mut self, claim_id: i64, prediction: VarDictionary) -> VarDictionary {
        response((|| {
            let prediction: Prediction = from_dictionary(prediction)?;
            self.file
                .notebook
                .register_prediction(ClaimId(identifier(claim_id)?), prediction)?;
            Ok(json!({"ok": true}))
        })())
    }

    #[func]
    fn link_evidence(&mut self, claim_id: i64, evidence: VarDictionary) -> VarDictionary {
        response((|| {
            let evidence: Evidence = from_dictionary(evidence)?;
            self.file
                .notebook
                .link_evidence(ClaimId(identifier(claim_id)?), evidence)?;
            Ok(json!({"ok": true}))
        })())
    }

    /// NOTE2c: the control picked for a validation, with the kind and the
    /// expected reading the claim's rules give it.
    #[func]
    fn picked_control(
        &self,
        claim_id: i64,
        prediction_id: i64,
        source: VarDictionary,
    ) -> VarDictionary {
        response((|| {
            let source: EvidenceRef = from_dictionary(source)?;
            let control = self.file.notebook.picked_control(
                ClaimId(identifier(claim_id)?),
                PredictionId(identifier(prediction_id)?),
                source,
            )?;
            Ok(json!({"ok": true, "control": control}))
        })())
    }

    /// NOTE2d: the controls a validation reading `source` could take.
    #[func]
    fn control_candidates(
        &self,
        claim_id: i64,
        prediction_id: i64,
        source: VarDictionary,
    ) -> VarDictionary {
        response((|| {
            let source: EvidenceRef = from_dictionary(source)?;
            let controls = self.file.notebook.control_candidates(
                ClaimId(identifier(claim_id)?),
                PredictionId(identifier(prediction_id)?),
                source,
            )?;
            Ok(json!({"ok": true, "controls": controls}))
        })())
    }

    /// NOTE2d: the widest tolerance a prediction of `value` may have,
    /// compared with a reading like `source` (empty: none yet).
    #[func]
    fn prediction_limit(&self, value: f64, unit: GString, source: VarDictionary) -> VarDictionary {
        response((|| {
            let source = if source.is_empty() {
                None
            } else {
                Some(from_dictionary::<EvidenceRef>(source)?)
            };
            let unit = unit.to_string();
            let unit = if unit.is_empty() {
                None
            } else {
                Some(
                    serde_json::from_value::<QuantityUnit>(json!(unit))
                        .map_err(|e| ResearchError::Invalid(format!("prediction unit: {e}")))?,
                )
            };
            let limit = self.file.notebook.widest_prediction(value, unit, source)?;
            Ok(json!({"ok": true, "limit": limit}))
        })())
    }

    #[func]
    fn assess_claim(&self, id: i64) -> VarDictionary {
        response((|| {
            let assessment = self.file.notebook.assess_claim(ClaimId(identifier(id)?))?;
            Ok(json!({"ok": true, "assessment": assessment}))
        })())
    }

    #[func]
    fn set_sample(&mut self, sample: VarDictionary) -> VarDictionary {
        response((|| {
            let sample: UnknownSample = from_dictionary(sample)?;
            self.file.notebook.set_sample(sample)?;
            Ok(json!({"ok": true}))
        })())
    }

    #[func]
    fn export_json(&self) -> VarDictionary {
        response((|| {
            let json =
                serde_json::to_string(&self.file).map_err(|_| BoundaryError::serialization())?;
            if json.len() > MAX_JSON_BYTES {
                return Err(BoundaryError::limit());
            }
            Ok(json!({"ok": true, "json": json}))
        })())
    }

    #[func]
    fn restore_json(&mut self, json: GString) -> VarDictionary {
        response((|| {
            let json = json.to_string();
            if json.len() > MAX_JSON_BYTES {
                return Err(BoundaryError::limit());
            }
            let file: NotebookFile = serde_json::from_str(&json).map_err(|_| {
                BoundaryError::new(
                    "restore",
                    crate::translation::source("RUST_NOTEBOOK_ERROR_READ"),
                )
            })?;
            file.validate()?;
            let state = file.state()?;
            self.file = file;
            Ok(json!({"ok": true, "state": state}))
        })())
    }
}

impl NotebookSession {
    pub(crate) fn template_execution(
        &self,
        id: i64,
    ) -> Result<(Vec<chemifacta_lab::Operation>, Option<&TemplateContext>), BoundaryError> {
        let template = self
            .file
            .notebook
            .template(TemplateId(identifier(id)?))
            .ok_or_else(|| {
                BoundaryError::new(
                    "missing",
                    crate::translation::source("RUST_NOTEBOOK_ERROR_PROCEDURE_MISSING"),
                )
            })?;
        let context = self.file.template_contexts.get(&template.id);
        let operations = match context {
            Some(context) => context.operations_for(&template.procedure)?,
            None => template.procedure.lab_operations()?,
        };
        Ok((operations, context))
    }
    pub(crate) fn notebook(&self) -> &Notebook {
        &self.file.notebook
    }

    pub(crate) fn insert_inspection(
        &mut self,
        report: &InspectionReport,
        metadata: VarDictionary,
    ) -> VarDictionary {
        response((|| {
            let input: MetadataInput = from_dictionary(metadata)?;
            let association = RecordAssociation {
                sample_id: input.sample_id,
                template_id: input.template_id,
            };
            self.file.validate_association(&association)?;
            let record = report
                .to_notebook_record(input.metadata)
                .map_err(|_| BoundaryError::input())?;
            let id = record.metadata.id;
            let value = record_value(&record, Some(&association))?;
            self.file.notebook.insert_record(record)?;
            self.file.associations.insert(id, association);
            Ok(json!({"ok": true, "record": value}))
        })())
    }
}

fn record_value(
    record: &NotebookRecord,
    association: Option<&RecordAssociation>,
) -> Result<Value, BoundaryError> {
    let mut value = checked_value(record)?;
    if let Some(association) = association {
        if let Some(id) = association.sample_id {
            value["metadata"]["sample_id"] = json!(id);
        }
        if let Some(id) = association.template_id {
            value["metadata"]["template_id"] = json!(id);
        }
    }
    Ok(value)
}

fn identifier(id: i64) -> Result<u64, BoundaryError> {
    u64::try_from(id)
        .map_err(|_| BoundaryError::new("id", crate::translation::source("RUST_NOTEBOOK_ERROR_ID")))
}

pub(crate) struct BoundaryError {
    kind: &'static str,
    message: &'static str,
}

impl BoundaryError {
    fn new(kind: &'static str, message: &'static str) -> Self {
        Self { kind, message }
    }
    fn input() -> Self {
        Self::new(
            "input",
            crate::translation::source("RUST_NOTEBOOK_ERROR_INPUT"),
        )
    }
    fn limit() -> Self {
        Self::new(
            "limit",
            crate::translation::source("RUST_NOTEBOOK_ERROR_LIMIT"),
        )
    }
    fn association() -> Self {
        Self::new(
            "association",
            crate::translation::source("RUST_NOTEBOOK_ERROR_ASSOCIATION"),
        )
    }
    fn serialization() -> Self {
        Self::new(
            "serialization",
            crate::translation::source("RUST_NOTEBOOK_ERROR_CONVERSION"),
        )
    }
    pub(crate) fn dictionary(self) -> VarDictionary {
        dictionary(json!({"ok": false, "error": {"kind": self.kind, "message": self.message}}))
    }
}

impl From<ResearchError> for BoundaryError {
    fn from(error: ResearchError) -> Self {
        match error {
            ResearchError::Invalid(_) => Self::new(
                "invalid",
                crate::translation::source("RUST_NOTEBOOK_ERROR_DATA"),
            ),
            ResearchError::Missing(_) => Self::new(
                "missing",
                crate::translation::source("RUST_NOTEBOOK_ERROR_ITEM_MISSING"),
            ),
            ResearchError::Duplicate(_) => Self::new(
                "duplicate",
                crate::translation::source("RUST_NOTEBOOK_ERROR_DUPLICATE_ID"),
            ),
            ResearchError::MixedUnits(_) => Self::new(
                "mixed_units",
                crate::translation::source("RUST_NOTEBOOK_ERROR_UNITS"),
            ),
            ResearchError::NoMeasurements => Self::new(
                "no_measurements",
                crate::translation::source("RUST_NOTEBOOK_ERROR_MEASUREMENT_MISSING"),
            ),
        }
    }
}

fn response(value: Result<Value, BoundaryError>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(error) => error.dictionary(),
    }
}

pub(crate) fn from_dictionary<T: DeserializeOwned>(
    input: VarDictionary,
) -> Result<T, BoundaryError> {
    let mut remaining = MAX_VALUES;
    let value = input_value(&input.to_variant(), 0, &mut remaining)?;
    if serde_json::to_vec(&value)
        .map_err(|_| BoundaryError::input())?
        .len()
        > MAX_JSON_BYTES
    {
        return Err(BoundaryError::limit());
    }
    serde_json::from_value(value).map_err(|_| BoundaryError::input())
}

/// Do not use Godot JSON: integer IDs must survive beyond f64's exact range.
/// A depth/node limit also rejects cyclic Godot arrays and dictionaries safely.
fn input_value(
    input: &Variant,
    depth: usize,
    remaining: &mut usize,
) -> Result<Value, BoundaryError> {
    if depth > MAX_DEPTH || *remaining == 0 {
        return Err(BoundaryError::limit());
    }
    *remaining -= 1;
    match input.get_type() {
        VariantType::NIL => Ok(Value::Null),
        VariantType::BOOL => Ok(json!(
            input.try_to::<bool>().map_err(|_| BoundaryError::input())?
        )),
        VariantType::INT => Ok(json!(
            input.try_to::<i64>().map_err(|_| BoundaryError::input())?
        )),
        VariantType::FLOAT => {
            let number = input.try_to::<f64>().map_err(|_| BoundaryError::input())?;
            serde_json::Number::from_f64(number)
                .map(Value::Number)
                .ok_or_else(BoundaryError::input)
        }
        VariantType::STRING => Ok(Value::String(
            input
                .try_to::<GString>()
                .map_err(|_| BoundaryError::input())?
                .to_string(),
        )),
        VariantType::ARRAY => {
            let array = input
                .try_to::<VarArray>()
                .map_err(|_| BoundaryError::input())?;
            let values = array
                .iter_shared()
                .map(|value| input_value(&value, depth + 1, remaining))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::Array(values))
        }
        VariantType::DICTIONARY => {
            let dictionary = input
                .try_to::<VarDictionary>()
                .map_err(|_| BoundaryError::input())?;
            let mut object = Map::new();
            for (key, value) in dictionary.iter_shared() {
                if key.get_type() != VariantType::STRING {
                    return Err(BoundaryError::input());
                }
                let key = key
                    .try_to::<GString>()
                    .map_err(|_| BoundaryError::input())?
                    .to_string();
                object.insert(key, input_value(&value, depth + 1, remaining)?);
            }
            Ok(Value::Object(object))
        }
        _ => Err(BoundaryError::input()),
    }
}

pub(crate) fn checked_value<T: Serialize>(input: &T) -> Result<Value, BoundaryError> {
    let value = serde_json::to_value(input).map_err(|_| BoundaryError::serialization())?;
    check_integers(&value)?;
    Ok(value)
}

fn check_integers(value: &Value) -> Result<(), BoundaryError> {
    match value {
        Value::Number(number) if number.as_u64().is_some_and(|n| n > i64::MAX as u64) => {
            Err(BoundaryError::new(
                "id",
                crate::translation::source("RUST_NOTEBOOK_ERROR_INTEGER_RANGE"),
            ))
        }
        Value::Array(values) => values.iter().try_for_each(check_integers),
        Value::Object(object) => object.values().try_for_each(check_integers),
        _ => Ok(()),
    }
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
                    .map_or_else(Variant::nil, |value| value.to_variant())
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
mod ledger_metadata_tests {
    use super::*;
    #[test]
    fn old_documents_receive_current_metadata_and_only_unsupported_schemas_are_rejected() {
        let file = NotebookFile::default();
        let mut json = serde_json::to_value(file).unwrap();
        json.as_object_mut().unwrap().remove("ledger");
        let restored: NotebookFile = serde_json::from_value(json.clone()).unwrap();
        let saved = serde_json::to_value(restored).unwrap();
        assert_eq!(saved["ledger"]["version"], "ledger-1");
        json["ledger"] = serde_json::json!({"version":"ledger-1","content_hash":"wrong"});
        let restored: NotebookFile = serde_json::from_value(json.clone()).unwrap();
        let upgraded = serde_json::to_value(restored).unwrap();
        assert_eq!(upgraded, saved);
        json["ledger"]["version"] = "ledger-2".into();
        assert!(serde_json::from_value::<NotebookFile>(json).is_err());
    }
}
