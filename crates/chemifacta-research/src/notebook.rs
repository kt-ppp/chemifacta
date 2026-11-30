use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize, de::Error};

use crate::{
    Claim, ClaimId, Evidence, EvidenceId, ExperimentTemplate, NotebookRecord, Prediction, Quantity,
    QuantityUnit, RecordId, ResearchError, SampleId, TemplateDerivation, TemplateId, UnknownSample,
    evidence::RegisteredPrediction, require,
};

const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredRecord {
    pub record: NotebookRecord,
    pub event: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct NotebookData {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    recovery_runs: BTreeMap<RecordId, crate::ammonia_recovery::RecoveryRun>,
    /// CH1c-1 sidecar (bell jar, pilot, absorber test). Omitted when empty,
    /// so older saves keep their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    sulfuric_runs: BTreeMap<RecordId, crate::sulfuric_acid::SulfuricRun>,
    /// R3 sidecar (bench records, pilot batches). Omitted when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    preheater_runs: BTreeMap<RecordId, crate::preheater::PreheaterRun>,
    schema_version: u32,
    next_event: u64,
    records: BTreeMap<RecordId, StoredRecord>,
    templates: BTreeMap<TemplateId, ExperimentTemplate>,
    claims: BTreeMap<ClaimId, Claim>,
    samples: BTreeMap<SampleId, UnknownSample>,
}

/// Serializable player knowledge only; all mutation APIs validate before commit.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Notebook {
    data: NotebookData,
}

impl<'de> Deserialize<'de> for Notebook {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let notebook = Self {
            data: NotebookData::deserialize(deserializer)?,
        };
        notebook.validate().map_err(D::Error::custom)?;
        Ok(notebook)
    }
}

impl Default for Notebook {
    fn default() -> Self {
        Self {
            data: NotebookData {
                recovery_runs: BTreeMap::new(),
                sulfuric_runs: BTreeMap::new(),
                preheater_runs: BTreeMap::new(),
                schema_version: SCHEMA_VERSION,
                next_event: 0,
                records: BTreeMap::new(),
                templates: BTreeMap::new(),
                claims: BTreeMap::new(),
                samples: BTreeMap::new(),
            },
        }
    }
}

impl Notebook {
    pub(crate) fn recovery_runs(
        &self,
    ) -> &BTreeMap<RecordId, crate::ammonia_recovery::RecoveryRun> {
        &self.data.recovery_runs
    }
    pub(crate) fn recovery_runs_mut(
        &mut self,
    ) -> &mut BTreeMap<RecordId, crate::ammonia_recovery::RecoveryRun> {
        &mut self.data.recovery_runs
    }
    pub(crate) fn sulfuric_runs(&self) -> &BTreeMap<RecordId, crate::sulfuric_acid::SulfuricRun> {
        &self.data.sulfuric_runs
    }
    pub(crate) fn sulfuric_runs_mut(
        &mut self,
    ) -> &mut BTreeMap<RecordId, crate::sulfuric_acid::SulfuricRun> {
        &mut self.data.sulfuric_runs
    }
    pub(crate) fn preheater_runs(&self) -> &BTreeMap<RecordId, crate::preheater::PreheaterRun> {
        &self.data.preheater_runs
    }
    pub(crate) fn preheater_runs_mut(
        &mut self,
    ) -> &mut BTreeMap<RecordId, crate::preheater::PreheaterRun> {
        &mut self.data.preheater_runs
    }
    pub fn records(&self) -> impl Iterator<Item = &NotebookRecord> {
        self.data.records.values().map(|r| &r.record)
    }
    pub fn record(&self, id: RecordId) -> Option<&NotebookRecord> {
        self.data.records.get(&id).map(|r| &r.record)
    }
    pub fn template(&self, id: TemplateId) -> Option<&ExperimentTemplate> {
        self.data.templates.get(&id)
    }
    pub fn templates(&self) -> impl Iterator<Item = &ExperimentTemplate> {
        self.data.templates.values()
    }
    pub fn claim(&self, id: ClaimId) -> Option<&Claim> {
        self.data.claims.get(&id)
    }
    pub fn claims(&self) -> impl Iterator<Item = &Claim> {
        self.data.claims.values()
    }
    pub fn samples(&self) -> impl Iterator<Item = &UnknownSample> {
        self.data.samples.values()
    }
    pub fn sample(&self, id: SampleId) -> Option<&UnknownSample> {
        self.data.samples.get(&id)
    }

    pub(crate) fn stored_record(&self, id: RecordId) -> Result<&StoredRecord, ResearchError> {
        self.data
            .records
            .get(&id)
            .ok_or_else(|| ResearchError::Missing(format!("record {id:?}")))
    }

    pub fn insert_record(&mut self, record: NotebookRecord) -> Result<(), ResearchError> {
        record.validate()?;
        let id = record.metadata.id;
        require_absent(&self.data.records, &id, "record")?;
        let next = self.next_event()?;
        self.data.records.insert(
            id,
            StoredRecord {
                record,
                event: self.data.next_event,
            },
        );
        self.data.next_event = next;
        Ok(())
    }

    /// RT1b-2: keep the event of an observation that starts now and is
    /// recorded later (research work in progress). A prediction registered
    /// in between gets a later event, so it never counts as made before.
    pub fn reserve_event(&mut self) -> Result<u64, ResearchError> {
        let event = self.data.next_event;
        self.data.next_event = self.next_event()?;
        Ok(event)
    }

    /// Insert a record at an event reserved with `reserve_event`.
    pub fn insert_record_at(
        &mut self,
        record: NotebookRecord,
        event: u64,
    ) -> Result<(), ResearchError> {
        record.validate()?;
        let id = record.metadata.id;
        require_absent(&self.data.records, &id, "record")?;
        require(
            event < self.data.next_event
                && !self.data.records.values().any(|r| r.event == event)
                && !self
                    .data
                    .claims
                    .values()
                    .any(|c| c.predictions.values().any(|p| p.event == event)),
            "reserved record event",
        )?;
        self.data.records.insert(id, StoredRecord { record, event });
        Ok(())
    }

    pub fn set_sample(&mut self, sample: UnknownSample) -> Result<(), ResearchError> {
        require(!sample.label.trim().is_empty(), "sample label is empty")?;
        require(
            sample
                .identification_candidates
                .iter()
                .all(|s| !s.trim().is_empty()),
            "empty identification candidate",
        )?;
        self.data.samples.insert(sample.id, sample);
        Ok(())
    }

    pub fn save_template(
        &mut self,
        id: TemplateId,
        record: RecordId,
        title: String,
    ) -> Result<(), ResearchError> {
        require_absent(&self.data.templates, &id, "template")?;
        require(!title.trim().is_empty(), "template title is empty")?;
        let procedure = self.stored_record(record)?.record.procedure.clone();
        self.data.templates.insert(
            id,
            ExperimentTemplate {
                id,
                title,
                procedure,
                derivation: None,
            },
        );
        Ok(())
    }

    pub fn derive_template(
        &mut self,
        id: TemplateId,
        parent: TemplateId,
        title: String,
        condition: &str,
        value: Quantity,
    ) -> Result<(), ResearchError> {
        require_absent(&self.data.templates, &id, "template")?;
        require(!title.trim().is_empty(), "template title is empty")?;
        let base = self
            .template(parent)
            .ok_or_else(|| ResearchError::Missing("parent template".into()))?;
        let (procedure, change) = base.procedure.with_condition(condition, value)?;
        self.data.templates.insert(
            id,
            ExperimentTemplate {
                id,
                title,
                procedure,
                derivation: Some(TemplateDerivation { parent, change }),
            },
        );
        Ok(())
    }

    /// A new claim, judged by the current rules (version 2, NOTE2c).
    pub fn add_claim(&mut self, id: ClaimId, statement: String) -> Result<(), ResearchError> {
        self.add_claim_under(id, statement, crate::RuleVersion::V2)
    }

    /// A claim judged by `rules`: version 1 is what claims saved before
    /// NOTE2c keep.
    pub fn add_claim_under(
        &mut self,
        id: ClaimId,
        statement: String,
        rules: crate::RuleVersion,
    ) -> Result<(), ResearchError> {
        require_absent(&self.data.claims, &id, "claim")?;
        require(!statement.trim().is_empty(), "claim statement is empty")?;
        self.data.claims.insert(
            id,
            Claim {
                id,
                statement,
                hypothesis: None,
                evidence: BTreeMap::new(),
                predictions: BTreeMap::new(),
                rules,
            },
        );
        Ok(())
    }

    pub fn set_hypothesis(
        &mut self,
        id: ClaimId,
        hypothesis: Option<String>,
    ) -> Result<(), ResearchError> {
        require(
            hypothesis.as_ref().is_none_or(|h| !h.trim().is_empty()),
            "hypothesis is empty",
        )?;
        let claim = self
            .data
            .claims
            .get_mut(&id)
            .ok_or_else(|| ResearchError::Missing("claim".into()))?;
        claim.hypothesis = hypothesis;
        Ok(())
    }

    /// Register before importing the experiment and control records. The event
    /// sequence prevents a previously imported outcome being called a prediction.
    pub fn register_prediction(
        &mut self,
        id: ClaimId,
        prediction: Prediction,
    ) -> Result<(), ResearchError> {
        prediction.expected.validate()?;
        require(
            !prediction.statement.trim().is_empty(),
            "prediction statement is empty",
        )?;
        let next = self.next_event()?;
        let claim = self
            .data
            .claims
            .get_mut(&id)
            .ok_or_else(|| ResearchError::Missing("claim".into()))?;
        require_absent(&claim.predictions, &prediction.id, "prediction")?;
        claim.predictions.insert(
            prediction.id,
            RegisteredPrediction {
                prediction,
                event: self.data.next_event,
            },
        );
        self.data.next_event = next;
        Ok(())
    }

    pub fn link_evidence(&mut self, id: ClaimId, evidence: Evidence) -> Result<(), ResearchError> {
        let claim = self
            .claim(id)
            .ok_or_else(|| ResearchError::Missing("claim".into()))?;
        require_absent(&claim.evidence, &evidence.id, "evidence")?;
        self.check_evidence(claim, &evidence)?;
        let claim = self
            .data
            .claims
            .get_mut(&id)
            .ok_or_else(|| ResearchError::Missing("claim".into()))?;
        claim.evidence.insert(evidence.id, evidence);
        Ok(())
    }

    /// Remove a mistaken interpretation only if no validation/reproduction uses
    /// it as a baseline. Historical experiment records themselves remain intact.
    pub fn unlink_evidence(
        &mut self,
        id: ClaimId,
        evidence: EvidenceId,
    ) -> Result<(), ResearchError> {
        let claim = self
            .data
            .claims
            .get_mut(&id)
            .ok_or_else(|| ResearchError::Missing("claim".into()))?;
        require(
            !claim.evidence.values().any(|e| match e.role {
                crate::EvidenceRole::Validation { baseline, .. }
                | crate::EvidenceRole::RecoveryPilot { baseline, .. }
                | crate::EvidenceRole::Reproduction { baseline } => baseline == evidence,
                _ => false,
            }),
            "evidence is a referenced baseline",
        )?;
        claim
            .evidence
            .remove(&evidence)
            .ok_or_else(|| ResearchError::Missing("evidence".into()))?;
        Ok(())
    }

    fn next_event(&self) -> Result<u64, ResearchError> {
        self.data
            .next_event
            .checked_add(1)
            .ok_or_else(|| ResearchError::Invalid("event counter exhausted".into()))
    }

    /// Also called by Deserialize: dangling references, forged differences,
    /// incompatible schema versions and invalid floats fail restoration.
    pub fn validate(&self) -> Result<(), ResearchError> {
        self.validate_recovery_runs()?;
        self.validate_sulfuric_runs()?;
        self.validate_preheater_runs()?;
        require(
            self.data.schema_version == SCHEMA_VERSION,
            "unsupported notebook schema",
        )?;
        let mut events = BTreeSet::new();
        for (id, r) in &self.data.records {
            require(*id == r.record.metadata.id, "record ID mismatch")?;
            r.record.validate()?;
            require(
                r.event < self.data.next_event && events.insert(r.event),
                "invalid record event",
            )?;
        }
        for (id, template) in &self.data.templates {
            require(
                *id == template.id && !template.title.trim().is_empty(),
                "invalid template",
            )?;
            template.procedure.validate()?;
            if let Some(d) = &template.derivation {
                require(d.parent != *id, "self-derived template")?;
                let parent = self
                    .template(d.parent)
                    .ok_or_else(|| ResearchError::Missing("parent template".into()))?;
                let (procedure, change) = parent
                    .procedure
                    .with_condition(&d.change.name, d.change.after)?;
                require(
                    procedure == template.procedure && change == d.change,
                    "forged template difference",
                )?;
            }
            let mut parents = BTreeSet::new();
            let mut current = Some(template);
            while let Some(t) = current {
                require(parents.insert(t.id), "template ancestry cycle")?;
                current = t.derivation.as_ref().and_then(|d| self.template(d.parent));
            }
        }
        for (id, claim) in &self.data.claims {
            require(
                *id == claim.id && !claim.statement.trim().is_empty(),
                "invalid claim",
            )?;
            require(
                claim
                    .hypothesis
                    .as_ref()
                    .is_none_or(|h| !h.trim().is_empty()),
                "invalid hypothesis",
            )?;
            for (id, p) in &claim.predictions {
                require(
                    *id == p.prediction.id && !p.prediction.statement.trim().is_empty(),
                    "invalid prediction",
                )?;
                p.prediction.expected.validate()?;
                require(
                    p.event < self.data.next_event && events.insert(p.event),
                    "invalid prediction event",
                )?;
            }
            for (id, e) in &claim.evidence {
                require(*id == e.id, "evidence ID mismatch")?;
                self.check_evidence(claim, e)?;
            }
        }
        for (id, sample) in &self.data.samples {
            require(
                *id == sample.id && !sample.label.trim().is_empty(),
                "invalid sample",
            )?;
            require(
                sample
                    .identification_candidates
                    .iter()
                    .all(|s| !s.trim().is_empty()),
                "invalid identification candidate",
            )?;
        }
        Ok(())
    }

    /// Every matching reading is returned, retaining record/step provenance.
    /// Input record order and step order are preserved; no extrapolation, unit
    /// conversion, hidden-volume reconstruction, or missing-data interpolation.
    pub fn graph_series(
        &self,
        records: &[RecordId],
        query: &GraphQuery,
    ) -> Result<GraphSeries, ResearchError> {
        let mut points = Vec::new();
        let mut x_unit = None;
        let mut y_unit = None;
        let mut seen = BTreeSet::new();
        for id in records {
            require(seen.insert(*id), "duplicate graph record")?;
            let record = &self.stored_record(*id)?.record;
            let x = record
                .procedure
                .conditions()
                .get(&query.condition)
                .ok_or_else(|| {
                    ResearchError::Missing(format!("condition {} in {id:?}", query.condition))
                })?
                .quantity;
            for (step, s) in record.steps.iter().enumerate() {
                for (index, measurement) in s.report.measurements.iter().enumerate() {
                    if query
                        .measurement
                        .vessel
                        .as_ref()
                        .is_some_and(|v| *v != measurement.vessel)
                        || query
                            .measurement
                            .instrument
                            .as_ref()
                            .is_some_and(|i| *i != measurement.instrument)
                    {
                        continue;
                    }
                    let y = Quantity::from(measurement);
                    check_unit(&mut x_unit, x.unit, "condition")?;
                    check_unit(&mut y_unit, y.unit, "measurement")?;
                    points.push(GraphPoint {
                        record: *id,
                        step,
                        measurement: index,
                        x,
                        y,
                    });
                }
            }
        }
        Ok(GraphSeries {
            x_unit: x_unit.ok_or(ResearchError::NoMeasurements)?,
            y_unit: y_unit.ok_or(ResearchError::NoMeasurements)?,
            points,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MeasurementSelector {
    pub vessel: Option<String>,
    pub instrument: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphQuery {
    pub condition: String,
    pub measurement: MeasurementSelector,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphPoint {
    pub record: RecordId,
    pub step: usize,
    pub measurement: usize,
    pub x: Quantity,
    pub y: Quantity,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphSeries {
    pub x_unit: QuantityUnit,
    pub y_unit: QuantityUnit,
    pub points: Vec<GraphPoint>,
}

fn check_unit(
    previous: &mut Option<QuantityUnit>,
    unit: QuantityUnit,
    axis: &'static str,
) -> Result<(), ResearchError> {
    if previous.is_some_and(|p| p != unit) {
        return Err(ResearchError::MixedUnits(axis));
    }
    *previous = Some(unit);
    Ok(())
}

fn require_absent<K: Ord, V>(
    map: &BTreeMap<K, V>,
    key: &K,
    name: &str,
) -> Result<(), ResearchError> {
    if map.contains_key(key) {
        Err(ResearchError::Duplicate(name.into()))
    } else {
        Ok(())
    }
}
