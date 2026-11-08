//! This adapter accepts only public notebook records and player reports.
use std::collections::BTreeSet;

use chemifacta_lab::{Calibration, Measurement, PlayerReport, Unit};
use chemifacta_research::{
    ClaimAssessment, ClaimId, Notebook, NotebookRecord, NotebookStep, PlayerOperation, RecordId,
    RecordMetadata,
};
use serde::{Deserialize, Serialize};

use crate::{ChallengeError, InspectionReport};

impl InspectionReport {
    /// Build an insertable M4 record from the public client inspection only.
    /// M4/LAB currently have no fraction measurement unit: the NaCl assay is
    /// retained numerically in notes; only mass enters the quantitative report.
    pub fn to_notebook_record(
        &self,
        mut metadata: RecordMetadata,
    ) -> Result<NotebookRecord, ChallengeError> {
        self.validate()?;
        use crate::saved;
        use chemifacta_core::saved_text::fill;
        let reasons = self
            .reasons
            .iter()
            .map(|reason| match reason {
                crate::FailureReason::MeasuredMassBelowMinimum => saved::REASON_MASS.to_string(),
                crate::FailureReason::MeasuredNaclFractionBelowMinimum => {
                    fill(saved::REASON_PURITY, &[("component", &self.component)])
                }
            })
            .collect::<Vec<_>>()
            .join(saved::REASON_SEPARATOR);
        let mass = &self.mass_kg;
        let fraction = &self.nacl_mass_fraction;
        let summary = fill(
            saved::INSPECTION_SUMMARY,
            &[
                ("attempt", &self.attempt.to_string()),
                ("mass", &mass.value.to_string()),
                ("mass_resolution", &mass.resolution.to_string()),
                ("mass_uncertainty", &mass.standard_uncertainty.to_string()),
                ("mass_error", &mass.maximum_error.to_string()),
                ("component", &self.component),
                ("fraction", &fraction.value.to_string()),
                ("fraction_resolution", &fraction.resolution.to_string()),
                (
                    "fraction_uncertainty",
                    &fraction.standard_uncertainty.to_string(),
                ),
                ("fraction_error", &fraction.maximum_error.to_string()),
                (
                    "result",
                    if self.passed {
                        saved::RESULT_PASS
                    } else {
                        saved::RESULT_FAIL
                    },
                ),
                ("reasons", &reasons),
            ],
        );
        if !metadata.notes.is_empty() {
            metadata.notes.push('\n');
        }
        metadata.notes.push_str(&summary);
        for finding in &self.quality_findings {
            metadata.notes.push('\n');
            metadata.notes.push_str(&fill(
                saved::QUALITY_LINE,
                &[("finding", saved::finding(*finding))],
            ));
        }
        let vessel = metadata.aliquot.clone();
        let instrument = "client-inspection-mass".to_string();
        Ok(NotebookRecord::from_player_steps(
            metadata,
            vec![NotebookStep {
                operation: PlayerOperation::Measure {
                    vessel: vessel.clone(),
                    instrument: instrument.clone(),
                    tare_kg: 0.0,
                },
                report: PlayerReport {
                    time_s: 0.0,
                    measurements: vec![Measurement {
                        vessel,
                        instrument,
                        time_s: 0.0,
                        value: self.mass_kg.value,
                        unit: Unit::Kilogram,
                        resolution: self.mass_kg.resolution,
                        standard_uncertainty: self.mass_kg.standard_uncertainty,
                        maximum_error: self.mass_kg.maximum_error,
                        calibration: Calibration::Calibrated,
                    }],
                    observations: vec![],
                    indicator: None,
                    notices: vec![],
                },
            }],
        )?)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotebookEvidence {
    pub record: RecordId,
    pub reports: Vec<PlayerReport>,
}

/// No ExperimentRecord, vessel, seed, or hidden inventory can enter this adapter.
pub fn notebook_evidence(record: &NotebookRecord) -> Result<NotebookEvidence, ChallengeError> {
    record.validate()?;
    Ok(NotebookEvidence {
        record: record.metadata.id,
        reports: record
            .steps
            .iter()
            .map(|step| step.report.clone())
            .collect(),
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotebookAssessment {
    pub claim: ClaimId,
    pub assessment: ClaimAssessment,
    pub evidence: Vec<NotebookEvidence>,
}

/// Delegates evidence stages to M4; never verifies a player's claim against truth.
/// The application/player chooses the relevant claim. Free-text relevance is not
/// inferred by this adapter.
pub fn assess_notebook(
    notebook: &Notebook,
    claim: ClaimId,
) -> Result<NotebookAssessment, ChallengeError> {
    notebook.validate()?;
    let assessment = notebook.assess_claim(claim)?;
    let mut ids = BTreeSet::new();
    let selected = notebook
        .claim(claim)
        .ok_or_else(|| ChallengeError::Invalid("missing notebook claim".into()))?;
    for evidence in selected.evidence() {
        ids.insert(evidence.source.record);
    }
    let evidence = ids
        .into_iter()
        .map(|id| {
            notebook_evidence(notebook.record(id).ok_or_else(|| {
                ChallengeError::Invalid("missing notebook evidence record".into())
            })?)
        })
        .collect::<Result<_, _>>()?;
    Ok(NotebookAssessment {
        claim,
        assessment,
        evidence,
    })
}
