//! R1's workflow sidecar operates on the application's shared M4 notebook.
//! Laboratory evidence is an analytical reading; pilot evidence is explicitly
//! a model estimate authenticated by a backend replay, never a measurement.
use crate::*;
use chemifacta_lab::{
    ExperimentRecord, Lab, Operation, Unit,
    ammonia_recovery::{ANALYSIS, RecoveryConditions, RecoveryPilotRecord},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecoveryPilotSummary {
    pub stripping_fraction: f64,
    pub feed_water_kg: f64,
    pub run_seconds: f64,
    pub vent_nh3_mol: f64,
    pub recovery_fraction: f64,
    pub heat_required_j: f64,
    pub steam_kg: f64,
    pub energy_residual_j: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct RecoveryRun {
    pub conditions: RecoveryConditions,
    pub pilot: Option<RecoveryPilotSummary>,
}

impl Notebook {
    pub fn recovery_conditions(&self, record: RecordId) -> Option<&RecoveryConditions> {
        self.recovery_runs().get(&record).map(|r| &r.conditions)
    }
    pub fn recovery_pilot(&self, record: RecordId) -> Option<&RecoveryPilotSummary> {
        self.recovery_runs()
            .get(&record)
            .and_then(|r| r.pilot.as_ref())
    }

    /// Imports only known conditions and public analytical reports. Replay
    /// authentication remains outside the public notebook's serialized data.
    pub fn insert_recovery_lab(
        &mut self,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        Lab::replay(source).map_err(lab_error)?;
        let conditions = recorded_conditions(source)?;
        analytical_source(source, metadata.id)?;
        let id = metadata.id;
        let record = NotebookRecord::from_lab(source, metadata)?;
        self.insert_record(record)?;
        self.recovery_runs_mut().insert(
            id,
            RecoveryRun {
                conditions,
                pilot: None,
            },
        );
        Ok(id)
    }

    pub fn insert_recovery_pilot(
        &mut self,
        source: &RecoveryPilotRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        source.validate().map_err(lab_error)?;
        let evaluation = source.evaluation().map_err(lab_error)?;
        require(
            evaluation.energy_residual_j.abs() <= 1e-5 + evaluation.heat_required_j.abs() * 1e-10,
            "pilot energy ledger does not close",
        )?;
        let id = metadata.id;
        let feed_water_kg = source.feed_water_kg().map_err(lab_error)?;
        let run_seconds = source.run_seconds();
        self.insert_record(NotebookRecord::from_lab(source.record(), metadata)?)?;
        self.recovery_runs_mut().insert(
            id,
            RecoveryRun {
                conditions: evaluation.conditions,
                pilot: Some(RecoveryPilotSummary {
                    stripping_fraction: evaluation.stripping_fraction,
                    feed_water_kg,
                    run_seconds,
                    vent_nh3_mol: evaluation.vent_nh3_mol,
                    recovery_fraction: evaluation.recovery_fraction,
                    heat_required_j: evaluation.heat_required_j,
                    steam_kg: evaluation.steam_kg,
                    energy_residual_j: evaluation.energy_residual_j,
                    warnings: evaluation.warnings.clone(),
                }),
            },
        );
        Ok(id)
    }

    pub(crate) fn validate_recovery_runs(&self) -> Result<(), ResearchError> {
        for (id, run) in self.recovery_runs() {
            let record = self
                .record(*id)
                .ok_or_else(|| ResearchError::Missing("recovery record".into()))?;
            run.conditions.validate().map_err(lab_error)?;
            let conditions: Vec<_> = record
                .steps
                .iter()
                .filter_map(|s| {
                    if let PlayerOperation::DistillAmmonia { conditions, .. }
                    | PlayerOperation::RecoverAmmoniaPilot { conditions, .. } = s.operation
                    {
                        Some(conditions)
                    } else {
                        None
                    }
                })
                .collect();
            require(
                conditions == vec![run.conditions],
                "recovery conditions disagree with recorded operation",
            )?;
            if let Some(pilot) = &run.pilot {
                require(
                    matches!(
                        record.steps.first().map(|s| &s.operation),
                        Some(PlayerOperation::RecoverAmmoniaPilot { .. })
                    ),
                    "pilot summary requires an actual pilot operation",
                )?;
                require(
                    (0.0..=1.0).contains(&pilot.recovery_fraction)
                        && (0.0..=1.0).contains(&pilot.stripping_fraction)
                        && pilot.recovery_fraction <= pilot.stripping_fraction + 1e-12
                        && pilot.feed_water_kg.is_finite()
                        && pilot.feed_water_kg >= 10.0 - 1e-10
                        && pilot.run_seconds.is_finite()
                        && pilot.run_seconds > 0.0
                        && pilot.run_seconds
                            == run.conditions.contact_time_s * f64::from(run.conditions.stages)
                        && pilot.vent_nh3_mol.is_finite()
                        && pilot.vent_nh3_mol >= 0.0
                        && pilot.heat_required_j.is_finite()
                        && pilot.heat_required_j >= 0.0
                        && pilot.steam_kg.is_finite()
                        && pilot.steam_kg >= 0.0
                        && pilot.energy_residual_j.is_finite()
                        && pilot.energy_residual_j.abs() <= 1e-5 + pilot.heat_required_j * 1e-10,
                    "invalid pilot summary",
                )?;
            }
        }
        Ok(())
    }
}

/// Comparable chemical operating conditions, with stage count and absorber
/// design kept explicit as different LAB/PILOT hardware boundaries.
pub(crate) fn same_operating_conditions(a: &RecoveryConditions, b: &RecoveryConditions) -> bool {
    a.lime_stoichiometric_ratio == b.lime_stoichiometric_ratio
        && a.temperature_k == b.temperature_k
        && a.stage_efficiency == b.stage_efficiency
        && a.steam_ratio_kg_per_kg_water == b.steam_ratio_kg_per_kg_water
        && a.contact_time_s == b.contact_time_s
}

/// Serializable IDs only; the shared Notebook and backend Lab archive remain
/// owned by the application. Every mutation commits atomically.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RecoveryStudy {
    claim: Option<ClaimId>,
    prediction: Option<PredictionId>,
    baseline: Option<EvidenceId>,
    validation: Option<EvidenceId>,
    control: Option<RecordId>,
    latest: Option<RecordId>,
    readings: BTreeMap<RecordId, EvidenceRef>,
}

impl RecoveryStudy {
    pub fn validate_state(&self, notebook: &Notebook) -> Result<(), ResearchError> {
        notebook.validate()?;
        for (id, source) in &self.readings {
            require(
                *id == source.record && notebook.recovery_conditions(*id).is_some(),
                "invalid recovery sidecar record",
            )?;
            match notebook.observable(*source)? {
                crate::evidence::Observable::Measurement(m) => require(
                    m.unit == Unit::Fraction && m.instrument == ANALYSIS,
                    "invalid analytical reading association",
                )?,
                _ => {
                    return Err(ResearchError::Invalid(
                        "recovery sidecar requires an analytical reading".into(),
                    ));
                }
            }
        }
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
    pub fn claim_id(&self) -> Option<ClaimId> {
        self.claim
    }
    pub fn latest_record(&self) -> Option<RecordId> {
        self.latest
    }
    pub fn record_lab(
        &mut self,
        notebook: &mut Notebook,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
        is_blank: bool,
    ) -> Result<RecordId, ResearchError> {
        let reading = analytical_source(source, metadata.id)?;
        if is_blank {
            // A declared control still needs an actual calibrated analytical
            // result compatible with zero; no label manufactures a blank.
            let DatumRef::Measurement(index) = reading.datum else {
                return Err(ResearchError::Invalid(
                    "blank requires measured data".into(),
                ));
            };
            let m = &source.steps[reading.step].result.measurements[index];
            require(
                m.value.abs() <= m.maximum_error
                    && m.calibration == chemifacta_lab::Calibration::Calibrated,
                "control reading is not a calibrated blank",
            )?;
        }
        let id = notebook.insert_recovery_lab(source, metadata)?;
        self.readings.insert(id, reading);
        if is_blank {
            self.control = Some(id);
        } else {
            self.latest = Some(id);
        }
        Ok(id)
    }

    pub fn add_claim(
        &mut self,
        notebook: &mut Notebook,
        statement: String,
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
                rationale: "吸収液を逆滴定して回収率を測った".into(),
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

    pub fn predict(
        &mut self,
        notebook: &mut Notebook,
        low: f64,
        high: f64,
    ) -> Result<PredictionId, ResearchError> {
        require(
            low.is_finite() && high.is_finite() && 0.0 <= low && low <= high && high <= 1.0,
            "prediction interval must be within 0..1",
        )?;
        let claim = self.claim()?;
        let c = notebook
            .claim(claim)
            .ok_or_else(|| ResearchError::Missing("claim".into()))?;
        let id = PredictionId(next_id(c.predictions().map(|p| p.id.0))?);
        notebook.register_prediction(
            claim,
            Prediction {
                id,
                statement: "選んだ運転条件での回収率を、測る前に予測した".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: 0.5 * (low + high),
                    unit: QuantityUnit::Fraction,
                    standard_uncertainty: 0.0,
                    maximum_error: 0.5 * (high - low),
                }),
            },
        )?;
        self.prediction = Some(id);
        Ok(id)
    }

    pub fn validate(
        &mut self,
        notebook: &mut Notebook,
        record: RecordId,
    ) -> Result<(), ResearchError> {
        let claim = self.claim()?;
        let prediction = self
            .prediction
            .ok_or_else(|| ResearchError::Missing("prospective prediction".into()))?;
        let control = self
            .control
            .map(|id| {
                self.reading(id).map(|source| ControlCheck {
                    source,
                    expected: ExpectedOutcome::Measurement(Quantity {
                        value: 0.0,
                        unit: QuantityUnit::Fraction,
                        standard_uncertainty: 0.0,
                        maximum_error: 0.005,
                    }),
                })
            })
            .transpose()?;
        let id = self.next_evidence(notebook)?;
        notebook.link_evidence(
            claim,
            Evidence {
                id,
                source: self.reading(record)?,
                stance: Stance::Supports,
                rationale: "事前の予測と、別の試料で測った値を比べた".into(),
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

    pub fn reproduce(
        &mut self,
        notebook: &mut Notebook,
        record: RecordId,
    ) -> Result<(), ResearchError> {
        let id = self.next_evidence(notebook)?;
        notebook.link_evidence(
            self.claim()?,
            Evidence {
                id,
                source: self.reading(record)?,
                stance: Stance::Supports,
                rationale: "同じ条件で独立に行った再実験と比べた".into(),
                role: EvidenceRole::Reproduction {
                    baseline: self
                        .validation
                        .ok_or_else(|| ResearchError::Missing("validation evidence".into()))?,
                },
            },
        )
    }

    pub fn record_pilot(
        &mut self,
        notebook: &mut Notebook,
        source: &RecoveryPilotRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        let claim = self.claim()?;
        let prediction = self
            .prediction
            .ok_or_else(|| ResearchError::Missing("prospective pilot prediction".into()))?;
        let baseline = self
            .validation
            .ok_or_else(|| ResearchError::Missing("laboratory validation".into()))?;
        let id = self.next_evidence(notebook)?;
        let mut next = notebook.clone();
        let record = next.insert_recovery_pilot(source, metadata)?;
        next.link_evidence(
            claim,
            Evidence {
                id,
                source: EvidenceRef {
                    record,
                    step: 0,
                    datum: DatumRef::PilotRecovery,
                },
                stance: Stance::Supports,
                rationale: "物質と熱の収支を確かめたパイロット運転と、研究室の記録を比べた".into(),
                role: EvidenceRole::RecoveryPilot {
                    prediction,
                    baseline,
                },
            },
        )?;
        *notebook = next;
        Ok(record)
    }

    pub fn assessment(&self, notebook: &Notebook) -> Result<ClaimAssessment, ResearchError> {
        notebook.assess_claim(self.claim()?)
    }
    fn claim(&self) -> Result<ClaimId, ResearchError> {
        self.claim
            .ok_or_else(|| ResearchError::Missing("recovery claim".into()))
    }
    fn reading(&self, record: RecordId) -> Result<EvidenceRef, ResearchError> {
        self.readings
            .get(&record)
            .copied()
            .ok_or_else(|| ResearchError::Missing("recorded back titration".into()))
    }
    fn next_evidence(&self, notebook: &Notebook) -> Result<EvidenceId, ResearchError> {
        let c = notebook
            .claim(self.claim()?)
            .ok_or_else(|| ResearchError::Missing("claim".into()))?;
        next_id(c.evidence().map(|e| e.id.0)).map(EvidenceId)
    }
}

fn next_id(ids: impl Iterator<Item = u64>) -> Result<u64, ResearchError> {
    ids.max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| ResearchError::Invalid("ID counter exhausted".into()))
}
fn lab_error(e: impl std::fmt::Display) -> ResearchError {
    ResearchError::Invalid(e.to_string())
}
fn recorded_conditions(source: &ExperimentRecord) -> Result<RecoveryConditions, ResearchError> {
    let conditions: Vec<_> = source
        .steps
        .iter()
        .filter_map(|s| {
            if let Operation::DistillAmmonia { conditions, .. } = s.operation {
                Some(conditions)
            } else {
                None
            }
        })
        .collect();
    require(
        conditions.len() == 1,
        "record requires exactly one distillation",
    )?;
    Ok(conditions[0])
}
fn analytical_source(
    source: &ExperimentRecord,
    id: RecordId,
) -> Result<EvidenceRef, ResearchError> {
    source
        .steps
        .iter()
        .enumerate()
        .rev()
        .find_map(|(step, s)| {
            if matches!(s.operation, Operation::CalculateAmmoniaRecovery { .. }) {
                s.result
                    .measurements
                    .iter()
                    .enumerate()
                    .find(|(_, m)| m.instrument == ANALYSIS && m.unit == Unit::Fraction)
                    .map(|(index, _)| EvidenceRef {
                        record: id,
                        step,
                        datum: DatumRef::Measurement(index),
                    })
            } else {
                None
            }
        })
        .ok_or_else(|| ResearchError::Missing("actual calculated back titration reading".into()))
}
