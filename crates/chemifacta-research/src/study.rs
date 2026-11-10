//! Shared claim workflow of the study sidecars (R1 ammonia recovery, CH1c-1
//! sulfuric acid): one active claim, its baseline reading, the prospective
//! prediction, validation, reproduction and pilot evidence. The sidecar holds
//! IDs only; the application's shared M4 [`Notebook`] holds the evidence and
//! the stage rules (`assess_claim`). Field names and order are part of the
//! saved R1 format (`RecoveryStudy` is transparent over this struct).
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub(crate) struct StudyState {
    pub(crate) claim: Option<ClaimId>,
    pub(crate) prediction: Option<PredictionId>,
    pub(crate) baseline: Option<EvidenceId>,
    pub(crate) validation: Option<EvidenceId>,
    pub(crate) control: Option<RecordId>,
    pub(crate) latest: Option<RecordId>,
    pub(crate) readings: BTreeMap<RecordId, EvidenceRef>,
}

impl StudyState {
    /// Links between the sidecar and the notebook (the domain checks the
    /// readings themselves).
    pub(crate) fn validate_links(&self, notebook: &Notebook) -> Result<(), ResearchError> {
        for id in [self.latest, self.control].into_iter().flatten() {
            self.reading(id)?;
        }
        if let Some(id) = self.claim {
            let c = notebook
                .claim(id)
                .ok_or_else(|| ResearchError::Missing("sidecar claim".into()))?;
            for evidence in [self.baseline, self.validation].into_iter().flatten() {
                require(
                    c.evidence().any(|e| e.id == evidence),
                    "sidecar evidence missing",
                )?;
            }
            if let Some(prediction) = self.prediction {
                require(
                    c.predictions().any(|p| p.id == prediction),
                    "sidecar prediction missing",
                )?;
            }
        } else {
            require(
                self.baseline.is_none() && self.validation.is_none() && self.prediction.is_none(),
                "sidecar evidence without a claim",
            )?;
        }
        Ok(())
    }

    pub(crate) fn remember(&mut self, id: RecordId, reading: EvidenceRef, control: bool) {
        self.readings.insert(id, reading);
        if control {
            self.control = Some(id);
        } else {
            self.latest = Some(id);
        }
    }

    /// The player's claim, supported by the latest recorded reading.
    pub(crate) fn add_claim(
        &mut self,
        notebook: &mut Notebook,
        statement: String,
        rationale: &str,
    ) -> Result<ClaimId, ResearchError> {
        let record = self.latest.ok_or_else(|| {
            ResearchError::Missing("record a laboratory result before the claim".into())
        })?;
        let source = self.reading(record)?;
        let id = ClaimId(next_id(notebook.claims().map(|c| c.id.0))?);
        let mut next = notebook.clone();
        next.add_claim(id, statement.clone())?;
        next.set_hypothesis(id, Some(statement))?;
        let evidence = EvidenceId(1);
        next.link_evidence(
            id,
            Evidence {
                id: evidence,
                source,
                stance: Stance::Supports,
                rationale: rationale.into(),
                role: EvidenceRole::Observation,
            },
        )?;
        *notebook = next;
        self.claim = Some(id);
        self.baseline = Some(evidence);
        self.validation = None;
        self.prediction = None;
        Ok(id)
    }

    pub(crate) fn register_prediction(
        &mut self,
        notebook: &mut Notebook,
        statement: String,
        expected: ExpectedOutcome,
    ) -> Result<PredictionId, ResearchError> {
        let claim = self.claim()?;
        let c = notebook
            .claim(claim)
            .ok_or_else(|| ResearchError::Missing("claim".into()))?;
        let id = PredictionId(next_id(c.predictions().map(|p| p.id.0))?);
        notebook.register_prediction(
            claim,
            Prediction {
                id,
                statement,
                expected,
            },
        )?;
        self.prediction = Some(id);
        Ok(id)
    }

    pub(crate) fn link_validation(
        &mut self,
        notebook: &mut Notebook,
        record: RecordId,
        rationale: &str,
        control: Option<ControlCheck>,
    ) -> Result<(), ResearchError> {
        let claim = self.claim()?;
        let prediction = self
            .prediction
            .ok_or_else(|| ResearchError::Missing("prospective prediction".into()))?;
        let id = self.next_evidence(notebook)?;
        notebook.link_evidence(
            claim,
            Evidence {
                id,
                source: self.reading(record)?,
                stance: Stance::Supports,
                rationale: rationale.into(),
                role: EvidenceRole::Validation {
                    prediction,
                    baseline: self
                        .baseline
                        .ok_or_else(|| ResearchError::Missing("baseline".into()))?,
                    control,
                },
            },
        )?;
        self.validation = Some(id);
        Ok(())
    }

    pub(crate) fn link_reproduction(
        &mut self,
        notebook: &mut Notebook,
        record: RecordId,
        rationale: &str,
    ) -> Result<(), ResearchError> {
        let id = self.next_evidence(notebook)?;
        notebook.link_evidence(
            self.claim()?,
            Evidence {
                id,
                source: self.reading(record)?,
                stance: Stance::Supports,
                rationale: rationale.into(),
                role: EvidenceRole::Reproduction {
                    baseline: self
                        .validation
                        .ok_or_else(|| ResearchError::Missing("validation evidence".into()))?,
                },
            },
        )
    }

    /// The prediction and laboratory validation a pilot record must follow.
    pub(crate) fn pilot_prerequisites(
        &self,
    ) -> Result<(ClaimId, PredictionId, EvidenceId), ResearchError> {
        Ok((
            self.claim()?,
            self.prediction
                .ok_or_else(|| ResearchError::Missing("prospective pilot prediction".into()))?,
            self.validation
                .ok_or_else(|| ResearchError::Missing("laboratory validation".into()))?,
        ))
    }

    pub(crate) fn claim(&self) -> Result<ClaimId, ResearchError> {
        self.claim
            .ok_or_else(|| ResearchError::Missing("study claim".into()))
    }

    pub(crate) fn reading(&self, record: RecordId) -> Result<EvidenceRef, ResearchError> {
        self.readings
            .get(&record)
            .copied()
            .ok_or_else(|| ResearchError::Missing("recorded analytical reading".into()))
    }

    pub(crate) fn next_evidence(&self, notebook: &Notebook) -> Result<EvidenceId, ResearchError> {
        let c = notebook
            .claim(self.claim()?)
            .ok_or_else(|| ResearchError::Missing("claim".into()))?;
        next_id(c.evidence().map(|e| e.id.0)).map(EvidenceId)
    }
}

pub(crate) fn next_id(ids: impl Iterator<Item = u64>) -> Result<u64, ResearchError> {
    ids.max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| ResearchError::Invalid("ID counter exhausted".into()))
}
