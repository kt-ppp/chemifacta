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
        let reasons = self
            .reasons
            .iter()
            .map(|reason| match reason {
                crate::FailureReason::MeasuredMassBelowMinimum => "提出量不足".to_string(),
                crate::FailureReason::MeasuredNaclFractionBelowMinimum => {
                    format!("{}純度不足", self.component)
                }
            })
            .collect::<Vec<_>>()
            .join("、");
        let summary = format!(
            "依頼主検査 #{}: 提出質量 {} kg（分解能 {} kg、標準不確かさ {} kg、最大誤差 ±{} kg）。{}測定質量分率 {}（分解能 {}、標準不確かさ {}、最大誤差 ±{}）。判定: {}。不合格理由: {}。",
            self.attempt,
            self.mass_kg.value,
            self.mass_kg.resolution,
            self.mass_kg.standard_uncertainty,
            self.mass_kg.maximum_error,
            self.component,
            self.nacl_mass_fraction.value,
            self.nacl_mass_fraction.resolution,
            self.nacl_mass_fraction.standard_uncertainty,
            self.nacl_mass_fraction.maximum_error,
            if self.passed { "合格" } else { "不合格" },
            reasons,
        );
        if !metadata.notes.is_empty() {
            metadata.notes.push('\n');
        }
        metadata.notes.push_str(&summary);
        for component in &self.components {
            let m = component.mass_fraction;
            metadata.notes.push_str(&format!(
                "\n依頼主成分分析 {}: 質量分率 {}（分解能 {}、標準不確かさの保守的評価 {}、最大誤差 ±{}）。",
                component.analyte.label(), m.value, m.resolution, m.standard_uncertainty, m.maximum_error,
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
