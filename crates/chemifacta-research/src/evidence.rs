use std::collections::{BTreeMap, BTreeSet};

use chemifacta_lab::{Calibration, Color, ObservationKind};
use serde::{Deserialize, Serialize};

use crate::{
    ClaimId, EvidenceId, Notebook, PredictionId, Quantity, RecordId, ResearchError, require,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum KnowledgeStage {
    Unobserved,
    Observed,
    Candidate,
    Verified,
    Reproducible,
    IndustrialEstablished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stance {
    Related,
    Supports,
    Contradicts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DatumRef {
    /// Inlet/outlet based inferred efficiency/HETP from an actual pilot run.
    PilotTowerPerformance,
    /// Explicit model estimate from a replay-validated pilot, not a measurement.
    PilotRecovery,
    Observation(usize),
    Measurement(usize),
    Indicator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceRef {
    pub record: RecordId,
    pub step: usize,
    pub datum: DatumRef,
}

/// Predictions are about observables, never internal composition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ExpectedOutcome {
    Observation(ObservationKind),
    Measurement(Quantity),
    IndicatorColor(Color),
}

impl ExpectedOutcome {
    pub(crate) fn validate(&self) -> Result<(), ResearchError> {
        if let Self::Measurement(q) = self {
            q.validate()?;
        }
        Ok(())
    }

    pub(crate) fn matches(&self, datum: Observable<'_>) -> bool {
        match (self, datum) {
            (Self::Observation(expected), Observable::Observation(actual)) => expected == actual,
            (Self::Measurement(expected), Observable::Measurement(actual)) => {
                expected.overlaps(&Quantity::from(actual))
            }
            (Self::Measurement(expected), Observable::Estimate(actual)) => {
                expected.overlaps(&actual)
            }
            (Self::IndicatorColor(expected), Observable::Indicator(actual)) => *expected == actual,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prediction {
    pub id: PredictionId,
    pub statement: String,
    pub expected: ExpectedOutcome,
}

/// NOTE2c: what a control is. In rule version 2 its expected result follows
/// from the kind; version 1 compares with `expected` and ignores the kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlKind {
    /// A blank of the same run: it reads nothing.
    Blank,
    /// The blank a study screen's 「対照」 run (sulfuric acid, ammonia
    /// recovery, the pre-heater) bound to its validation.
    StudyBlank,
    /// An observation that does not show what the prediction says.
    Negative,
    /// An observation that shows what the prediction says, on another sample.
    Positive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlCheck {
    pub source: EvidenceRef,
    pub expected: ExpectedOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ControlKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IndustrialRunKind {
    Pilot,
    Industrial,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EvidenceRole {
    /// R1 adapter: legacy Industrial remains inert; only an authenticated pilot
    /// with prospective prediction and laboratory prerequisites can promote.
    RecoveryPilot {
        prediction: PredictionId,
        baseline: EvidenceId,
    },
    /// CH1c-1 adapter: a replay-validated pilot *measurement* (a reading with
    /// its uncertainty), after a prospective prediction and the laboratory
    /// validation and reproduction. Same promotion rules as RecoveryPilot.
    Pilot {
        prediction: PredictionId,
        baseline: EvidenceId,
    },
    Observation,
    Validation {
        prediction: PredictionId,
        baseline: EvidenceId,
        control: Option<ControlCheck>,
    },
    /// NOTE2d: a control kept on its own (a negative or positive
    /// observation): it serves any of the claim's validations whose
    /// conditions it meets (rule version 2; version 1 ignores it).
    Control {
        kind: ControlKind,
    },
    Reproduction {
        baseline: EvidenceId,
    },
    /// Reserved transition: M4 cannot authenticate pilot/industrial operation
    /// records and therefore never promotes a claim using this variant.
    Industrial {
        kind: IndustrialRunKind,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    pub id: EvidenceId,
    pub source: EvidenceRef,
    pub stance: Stance,
    pub rationale: String,
    pub role: EvidenceRole,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct RegisteredPrediction {
    pub prediction: Prediction,
    pub event: u64,
}

/// NOTE2c: the rules a claim is judged by. A claim saved before NOTE2c has
/// no field and stays on version 1 (its stage never changes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RuleVersion {
    #[default]
    V1,
    /// docs/design/note2-verification.md.
    V2,
}

impl RuleVersion {
    fn is_v1(&self) -> bool {
        *self == Self::V1
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Claim {
    pub id: ClaimId,
    pub statement: String,
    pub hypothesis: Option<String>,
    pub(crate) evidence: BTreeMap<EvidenceId, Evidence>,
    pub(crate) predictions: BTreeMap<PredictionId, RegisteredPrediction>,
    #[serde(default, skip_serializing_if = "RuleVersion::is_v1")]
    pub rules: RuleVersion,
}

impl Claim {
    pub fn evidence(&self) -> impl Iterator<Item = &Evidence> {
        self.evidence.values()
    }
    pub fn predictions(&self) -> impl Iterator<Item = &Prediction> {
        self.predictions.values().map(|p| &p.prediction)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Contribution {
    PredictedPilotAgreement,
    RelevantObservable,
    SupportsHypothesis,
    ContradictsClaim,
    IndependentPredictedValidation,
    IndependentAgreementWithinUncertainty,
    /// NOTE2c: the same sample measured again and agreeing: its repeatability,
    /// which raises no stage.
    RepeatedSameSample,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvidenceLimitation {
    PilotRecordRequired,
    ReproducibilityRequired,
    NoHypothesis,
    NotSupporting,
    PredictionNotPrior,
    BaselineNotPrior,
    PredictionMismatch,
    NotIndependent,
    SameMethodWithoutValidControl,
    InvalidControl,
    UncalibratedMeasurement,
    BaselineNotSupporting,
    BaselineNotValidated,
    ConditionsDiffer,
    ObservableMismatch,
    QuantitativeComparisonRequired,
    UnitMismatch,
    OutsideUncertainty,
    IndustrialAdapterRequired,
    /// NOTE2c (version 2): not a sample independent of the baseline's.
    SameSample,
    /// The records do not say which sample was read (records made before
    /// NOTE2c).
    LineageUnknown,
    /// A chemical analysis without a blank of the same run.
    MissingBlank,
    /// An observation without a negative or positive control.
    MissingControl,
    /// The prediction allows more than 5 times the instrument's maximum error
    /// and 10 % of the predicted value, whichever is larger.
    PredictionTooWide,
    /// A reading of an instrument the table does not know.
    MeasurandUnknown,
    /// A reproduction made before the validation it repeats.
    NotAfterValidation,
    /// A reproduction on the validation's day.
    SameDay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceExplanation {
    pub evidence: EvidenceId,
    pub source: EvidenceRef,
    /// NOTE2d: the widest tolerance a prediction refused as too wide could
    /// have had, in the prediction's unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widest: Option<f64>,
    pub contributions: Vec<Contribution>,
    pub limitations: Vec<EvidenceLimitation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClaimAssessment {
    pub stage: KnowledgeStage,
    /// Any unresolved contradiction caps the stage at Observed. Reassessing
    /// after unlinking/reinterpreting evidence recomputes the complete result.
    pub contradictions: Vec<EvidenceId>,
    pub explanations: Vec<EvidenceExplanation>,
}

pub(crate) enum Observable<'a> {
    Estimate(Quantity),
    Observation(&'a ObservationKind),
    Measurement(&'a chemifacta_lab::Measurement),
    Indicator(Color),
}

impl Observable<'_> {
    pub(crate) fn calibrated(&self) -> bool {
        match self {
            Self::Estimate(_) => false,
            Self::Measurement(m) => m.calibration == Calibration::Calibrated,
            _ => true,
        }
    }
}

impl Notebook {
    pub(crate) fn observable(&self, source: EvidenceRef) -> Result<Observable<'_>, ResearchError> {
        let record = self
            .record(source.record)
            .ok_or_else(|| ResearchError::Missing(format!("record {:?}", source.record)))?;
        let step = record
            .steps
            .get(source.step)
            .ok_or_else(|| ResearchError::Missing("evidence step".into()))?;
        match source.datum {
            DatumRef::PilotTowerPerformance => {
                if self.recovery_pilot(source.record).is_none() {
                    None
                } else {
                    step.report
                        .measurements
                        .iter()
                        .find(|m| {
                            [
                                chemifacta_lab::ammonia_recovery::TOWER_EFFICIENCY,
                                chemifacta_lab::ammonia_recovery::TOWER_HETP,
                            ]
                            .contains(&m.instrument.as_str())
                        })
                        .map(Observable::Measurement)
                }
            }
            DatumRef::PilotRecovery => self.recovery_pilot(source.record).map(|p| {
                Observable::Estimate(Quantity::exact(
                    p.recovery_fraction,
                    crate::QuantityUnit::Fraction,
                ))
            }),
            DatumRef::Observation(index) => step
                .report
                .observations
                .get(index)
                .map(|o| Observable::Observation(&o.kind)),
            DatumRef::Measurement(index) => step
                .report
                .measurements
                .get(index)
                .map(Observable::Measurement),
            DatumRef::Indicator => step
                .report
                .indicator
                .as_ref()
                .map(|i| Observable::Indicator(i.color)),
        }
        .ok_or_else(|| ResearchError::Missing("observable datum".into()))
    }

    pub(crate) fn check_evidence(&self, claim: &Claim, e: &Evidence) -> Result<(), ResearchError> {
        require(
            !e.rationale.trim().is_empty(),
            "evidence rationale is empty",
        )?;
        self.observable(e.source)?;
        match &e.role {
            EvidenceRole::RecoveryPilot {
                prediction,
                baseline,
            }
            | EvidenceRole::Pilot {
                prediction,
                baseline,
            }
            | EvidenceRole::Validation {
                prediction,
                baseline,
                control: _,
            } => {
                require(
                    claim.predictions.contains_key(prediction),
                    "missing prediction",
                )?;
                require(
                    claim.evidence.contains_key(baseline) && *baseline != e.id,
                    "missing/self baseline",
                )?;
                if let EvidenceRole::Validation {
                    control: Some(control),
                    ..
                } = &e.role
                {
                    self.observable(control.source)?;
                    control.expected.validate()?;
                }
            }
            EvidenceRole::Reproduction { baseline } => {
                require(
                    claim.evidence.contains_key(baseline) && *baseline != e.id,
                    "missing/self baseline",
                )?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Explicit, deterministic rules; no chemistry solver or replay archive is
    /// consulted. Player-declared relevance can support an incorrect conclusion.
    pub fn assess_claim(&self, id: ClaimId) -> Result<ClaimAssessment, ResearchError> {
        let claim = self
            .claim(id)
            .ok_or_else(|| ResearchError::Missing(format!("claim {id:?}")))?;
        let mut explanations = BTreeMap::new();
        let mut validated = BTreeSet::new();
        let mut contradictions = Vec::new();
        let mut supporting = false;
        for evidence in claim.evidence.values() {
            let mut explanation = EvidenceExplanation {
                evidence: evidence.id,
                source: evidence.source,
                widest: None,
                contributions: vec![Contribution::RelevantObservable],
                limitations: Vec::new(),
            };
            if claim.hypothesis.is_none() {
                explanation
                    .limitations
                    .push(EvidenceLimitation::NoHypothesis);
            }
            let own_control = claim.rules == RuleVersion::V2
                && matches!(evidence.role, EvidenceRole::Control { .. });
            match evidence.stance {
                _ if own_control => {
                    if !self.serves_a_validation(claim, evidence)? {
                        explanation
                            .limitations
                            .push(EvidenceLimitation::InvalidControl);
                    }
                }
                Stance::Supports => {
                    supporting = true;
                    explanation
                        .contributions
                        .push(Contribution::SupportsHypothesis);
                }
                Stance::Contradicts => {
                    contradictions.push(evidence.id);
                    explanation
                        .contributions
                        .push(Contribution::ContradictsClaim);
                }
                Stance::Related => {}
            }
            if let EvidenceRole::Validation {
                prediction,
                baseline,
                control,
            } = &evidence.role
            {
                match claim.rules {
                    RuleVersion::V1 => self.validation_limits(
                        claim,
                        evidence,
                        *prediction,
                        *baseline,
                        control.as_ref(),
                        &mut explanation.limitations,
                    )?,
                    RuleVersion::V2 => {
                        self.validation_limits_v2(
                            claim,
                            evidence,
                            *prediction,
                            *baseline,
                            control.as_ref(),
                            &mut explanation.limitations,
                        )?;
                        if self.repeats(claim, evidence, *baseline)? {
                            explanation
                                .contributions
                                .push(Contribution::RepeatedSameSample);
                        }
                        if explanation
                            .limitations
                            .contains(&EvidenceLimitation::PredictionTooWide)
                        {
                            explanation.widest =
                                self.widest_for(claim, *prediction, evidence.source)?;
                        }
                    }
                }
                // NoHypothesis is a gate on the claim, not on the experiment.
                if explanation
                    .limitations
                    .iter()
                    .all(|l| *l == EvidenceLimitation::NoHypothesis)
                {
                    validated.insert(evidence.source.record);
                    explanation
                        .contributions
                        .push(Contribution::IndependentPredictedValidation);
                }
            }
            if matches!(evidence.role, EvidenceRole::Industrial { .. }) {
                explanation
                    .limitations
                    .push(EvidenceLimitation::IndustrialAdapterRequired);
            }
            explanations.insert(evidence.id, explanation);
        }
        let mut reproducible = false;
        let mut reproduced = BTreeMap::<RecordId, u64>::new();
        for evidence in claim.evidence.values() {
            if let EvidenceRole::Reproduction { baseline } = evidence.role {
                let mut limits = Vec::new();
                let mut repeated = false;
                match claim.rules {
                    RuleVersion::V1 => self.reproduction_limits(
                        claim,
                        evidence,
                        baseline,
                        &validated,
                        &mut limits,
                    )?,
                    RuleVersion::V2 => {
                        self.reproduction_limits_v2(
                            claim,
                            evidence,
                            baseline,
                            &validated,
                            &mut limits,
                        )?;
                        repeated = self.repeats(claim, evidence, baseline)?;
                    }
                }
                let entry = explanations
                    .get_mut(&evidence.id)
                    .ok_or_else(|| ResearchError::Missing("assessment entry".into()))?;
                if limits.is_empty() {
                    reproducible = true;
                    if let Some(base) = claim.evidence.get(&baseline) {
                        let event = self.stored_record(evidence.source.record)?.event;
                        reproduced
                            .entry(base.source.record)
                            .and_modify(|e| *e = (*e).min(event))
                            .or_insert(event);
                    }
                    entry
                        .contributions
                        .push(Contribution::IndependentAgreementWithinUncertainty);
                }
                if repeated {
                    entry.contributions.push(Contribution::RepeatedSameSample);
                }
                entry.limitations.extend(limits);
            }
        }
        let mut industrial = false;
        for evidence in claim.evidence.values() {
            if let EvidenceRole::RecoveryPilot {
                prediction,
                baseline,
            }
            | EvidenceRole::Pilot {
                prediction,
                baseline,
            } = evidence.role
            {
                let mut limits = Vec::new();
                self.pilot_limits(
                    claim,
                    evidence,
                    prediction,
                    baseline,
                    &reproduced,
                    &validated,
                    &mut limits,
                )?;
                let entry = explanations
                    .get_mut(&evidence.id)
                    .ok_or_else(|| ResearchError::Missing("assessment entry".into()))?;
                if limits.is_empty() {
                    industrial = true;
                    entry
                        .contributions
                        .push(Contribution::PredictedPilotAgreement);
                }
                entry.limitations.extend(limits);
            }
        }
        let stage = if claim.evidence.is_empty() {
            KnowledgeStage::Unobserved
        } else if claim.hypothesis.is_none() || !supporting || !contradictions.is_empty() {
            KnowledgeStage::Observed
        } else if !validated.is_empty() && reproducible && industrial {
            KnowledgeStage::IndustrialEstablished
        } else if !validated.is_empty() && reproducible {
            KnowledgeStage::Reproducible
        } else if !validated.is_empty() {
            KnowledgeStage::Verified
        } else {
            KnowledgeStage::Candidate
        };
        Ok(ClaimAssessment {
            stage,
            contradictions,
            explanations: explanations.into_values().collect(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn pilot_limits(
        &self,
        claim: &Claim,
        evidence: &Evidence,
        prediction: PredictionId,
        baseline: EvidenceId,
        reproduced: &BTreeMap<RecordId, u64>,
        validated: &BTreeSet<RecordId>,
        limits: &mut Vec<EvidenceLimitation>,
    ) -> Result<(), ResearchError> {
        use EvidenceLimitation as L;
        let predicted = claim
            .predictions
            .get(&prediction)
            .ok_or_else(|| ResearchError::Missing("pilot prediction".into()))?;
        let baseline = claim
            .evidence
            .get(&baseline)
            .ok_or_else(|| ResearchError::Missing("pilot laboratory baseline".into()))?;
        let current = self.stored_record(evidence.source.record)?;
        let original = self.stored_record(baseline.source.record)?;
        if !reproduced
            .get(&baseline.source.record)
            .is_some_and(|event| *event < predicted.event)
        {
            limits.push(L::ReproducibilityRequired);
        }
        if !validated.contains(&baseline.source.record) {
            limits.push(L::BaselineNotValidated);
        }
        if evidence.stance != Stance::Supports {
            limits.push(L::NotSupporting);
        }
        if baseline.stance != Stance::Supports {
            limits.push(L::BaselineNotSupporting);
        }
        if predicted.event >= current.event {
            limits.push(L::PredictionNotPrior);
        }
        if original.event >= predicted.event {
            limits.push(L::BaselineNotPrior);
        }
        if !current.record.independent_of(&original.record) {
            limits.push(L::NotIndependent);
        }
        if matches!(evidence.role, EvidenceRole::Pilot { .. })
            && self.is_preheater_record(evidence.source.record)
        {
            // R3: the pilot's limestone against its own prospective
            // prediction (a bench g/L and a works kg/t are not compared).
            self.preheater_pilot_limits(evidence, limits)?;
            let actual = self.observable(evidence.source)?;
            if !predicted.prediction.expected.matches(actual) {
                limits.push(L::PredictionMismatch);
            }
            return Ok(());
        }
        if matches!(evidence.role, EvidenceRole::Pilot { .. }) {
            self.sulfuric_pilot_record_limits(evidence, baseline, limits)?;
            let actual = self.observable(evidence.source)?;
            if !predicted.prediction.expected.matches(actual) {
                limits.push(L::PredictionMismatch);
            }
            self.sulfuric_pilot_comparison_limits(evidence, baseline, limits)?;
            return Ok(());
        }
        let tower = matches!(self.observable(baseline.source)?, Observable::Measurement(m)
            if [chemifacta_lab::ammonia_recovery::TOWER_EFFICIENCY,
                chemifacta_lab::ammonia_recovery::TOWER_HETP].contains(&m.instrument.as_str()));
        if self.recovery_pilot(evidence.source.record).is_none()
            || evidence.source.datum
                != if tower {
                    DatumRef::PilotTowerPerformance
                } else {
                    DatumRef::PilotRecovery
                }
        {
            limits.push(L::PilotRecordRequired);
        }
        if !self
            .recovery_conditions(evidence.source.record)
            .zip(self.recovery_conditions(baseline.source.record))
            .is_some_and(|(a, b)| {
                crate::ammonia_recovery::same_operating_conditions(a, b)
                    && (!tower || a.stages == b.stages)
            })
        {
            limits.push(L::ConditionsDiffer);
        }
        let actual = self.observable(evidence.source)?;
        if !predicted.prediction.expected.matches(actual) {
            limits.push(L::PredictionMismatch);
        }
        // Hardware stage counts differ between LAB and PILOT. The analytical
        // acid trap establishes stripping behaviour; the pilot prediction
        // tests the different, combined stripping + water-absorption boundary.
        match (
            self.observable(evidence.source)?,
            self.observable(baseline.source)?,
        ) {
            (Observable::Measurement(pilot), Observable::Measurement(measured)) if tower => {
                if pilot.unit != measured.unit {
                    limits.push(L::UnitMismatch);
                }
                if pilot.instrument != measured.instrument {
                    limits.push(L::ObservableMismatch);
                }
                if pilot.calibration != Calibration::Calibrated
                    || measured.calibration != Calibration::Calibrated
                {
                    limits.push(L::UncalibratedMeasurement);
                }
                if !Quantity::from(pilot).overlaps(&Quantity::from(measured)) {
                    limits.push(L::OutsideUncertainty);
                }
            }
            (Observable::Estimate(_), Observable::Measurement(measured)) if !tower => {
                if measured.unit != chemifacta_lab::Unit::Fraction {
                    limits.push(L::UnitMismatch);
                }
            }
            _ => limits.push(L::QuantitativeComparisonRequired),
        }
        Ok(())
    }

    fn validation_limits(
        &self,
        claim: &Claim,
        evidence: &Evidence,
        prediction: PredictionId,
        baseline: EvidenceId,
        control: Option<&ControlCheck>,
        limits: &mut Vec<EvidenceLimitation>,
    ) -> Result<(), ResearchError> {
        use EvidenceLimitation as L;
        let prediction = claim
            .predictions
            .get(&prediction)
            .ok_or_else(|| ResearchError::Missing("prediction".into()))?;
        let baseline = claim
            .evidence
            .get(&baseline)
            .ok_or_else(|| ResearchError::Missing("baseline".into()))?;
        let current = self.stored_record(evidence.source.record)?;
        let original = self.stored_record(baseline.source.record)?;
        if evidence.stance != Stance::Supports {
            limits.push(L::NotSupporting);
        }
        if baseline.stance != Stance::Supports {
            limits.push(L::BaselineNotSupporting);
        }
        if prediction.event >= current.event {
            limits.push(L::PredictionNotPrior);
        }
        if original.event >= prediction.event {
            limits.push(L::BaselineNotPrior);
        }
        let actual = self.observable(evidence.source)?;
        if !actual.calibrated() {
            limits.push(L::UncalibratedMeasurement);
        }
        if let (
            Observable::Measurement(current_reading),
            Observable::Measurement(baseline_reading),
        ) = (
            self.observable(evidence.source)?,
            self.observable(baseline.source)?,
        ) {
            use chemifacta_lab::ammonia_recovery::{ANALYSIS, TOWER_EFFICIENCY, TOWER_HETP};
            use chemifacta_lab::chlor_alkali as salt_lab;
            use chemifacta_lab::coal_gas as coal_lab;
            use chemifacta_lab::high_pressure as hp_lab;
            use chemifacta_lab::organic as organic_lab;
            use chemifacta_lab::rubber as rubber_lab;
            use chemifacta_lab::soap as soap_lab;
            use chemifacta_lab::sulfuric_acid as acid;
            let recovery_metric = |instrument: &str| {
                [
                    ANALYSIS,
                    TOWER_EFFICIENCY,
                    TOWER_HETP,
                    acid::ANALYSIS,
                    acid::ABSORBER_RECOVERY,
                    acid::PILOT_CONVERSION,
                    soap_lab::SAPONIFICATION_VALUE,
                    soap_lab::ACID_VALUE,
                    soap_lab::FREE_ALKALI,
                    organic_lab::STAGES,
                    organic_lab::STRENGTH,
                    organic_lab::HYDROMETER,
                    salt_lab::CURRENT_EFFICIENCY,
                    salt_lab::NAOH_FRACTION,
                    salt_lab::NACL_FRACTION,
                    salt_lab::NAOH_CONCENTRATION,
                    salt_lab::NACL_CONCENTRATION,
                    salt_lab::AVAILABLE_CHLORINE,
                    salt_lab::GAS_CHLORINE_SHARE,
                    salt_lab::GAS_CARBON_DIOXIDE_SHARE,
                    salt_lab::GAS_OXYGEN_SHARE,
                    salt_lab::GAS_RESIDUE_SHARE,
                    hp_lab::AMMONIA_FRACTION,
                    hp_lab::WATER_FRACTION,
                    hp_lab::CARBON_DIOXIDE_FRACTION,
                    hp_lab::OXYGEN_FRACTION,
                    hp_lab::HYDROGEN_FRACTION,
                    hp_lab::RESIDUE_FRACTION,
                    coal_lab::CARBON_MONOXIDE_FRACTION,
                    coal_lab::TRACE_CARBON_MONOXIDE_FRACTION,
                    rubber_lab::SULPHUR_ASSAY,
                    chemifacta_lab::nitric::ACID_FRACTION,
                    chemifacta_lab::nitric::FREE_ACID_FRACTION,
                    chemifacta_lab::nitric::DENSITY_FRACTION,
                    chemifacta_lab::nitric::HYDROMETER,
                ]
                .contains(&instrument)
            };
            // R3: free and fixed ammonia share the analysis; the bottle
            // (before or after the lime) must be the same.
            if (current_reading.instrument == chemifacta_lab::preheater::AMMONIA_ANALYSIS
                || baseline_reading.instrument == chemifacta_lab::preheater::AMMONIA_ANALYSIS)
                && (current_reading.instrument != baseline_reading.instrument
                    || current_reading.vessel != baseline_reading.vessel)
            {
                limits.push(L::ObservableMismatch);
            }
            if recovery_metric(&current_reading.instrument)
                || recovery_metric(&baseline_reading.instrument)
            {
                if current_reading.instrument != baseline_reading.instrument {
                    limits.push(L::ObservableMismatch);
                }
                if baseline_reading.instrument == acid::ABSORBER_RECOVERY
                    && !self
                        .nitrous_test_conditions(evidence.source.record)
                        .zip(self.nitrous_test_conditions(baseline.source.record))
                        .is_some_and(|(a, b)| crate::sulfuric_acid::same_tower(a, b))
                {
                    limits.push(L::ConditionsDiffer);
                }
                if [TOWER_EFFICIENCY, TOWER_HETP].contains(&baseline_reading.instrument.as_str())
                    && !self
                        .recovery_conditions(evidence.source.record)
                        .zip(self.recovery_conditions(baseline.source.record))
                        .is_some_and(|(a, b)| {
                            crate::ammonia_recovery::same_operating_conditions(a, b)
                                && a.stages == b.stages
                        })
                {
                    limits.push(L::ConditionsDiffer);
                }
            }
        }
        if !prediction.prediction.expected.matches(actual) {
            limits.push(L::PredictionMismatch);
        }
        if !current.record.independent_of(&original.record) {
            limits.push(L::NotIndependent);
        }
        let mut valid_control = false;
        if let Some(control) = control {
            let record = self.stored_record(control.source.record)?;
            let actual = self.observable(control.source)?;
            valid_control = control.source.record != evidence.source.record
                && control.source.record != baseline.source.record
                && record.event > prediction.event
                && record.record.metadata.method == current.record.metadata.method
                && actual.calibrated()
                && control.expected.matches(actual);
            if !valid_control {
                limits.push(L::InvalidControl);
            }
        }
        if current.record.metadata.method == original.record.metadata.method && !valid_control {
            limits.push(L::SameMethodWithoutValidControl);
        }
        Ok(())
    }

    /// The absorber test's tower and the recovery tower's stages must have
    /// run alike (version 2; version 1 checks the same within its rules).
    pub(crate) fn study_condition_limits(
        &self,
        current: EvidenceRef,
        baseline: EvidenceRef,
        limits: &mut Vec<EvidenceLimitation>,
    ) -> Result<(), ResearchError> {
        use chemifacta_lab::ammonia_recovery::{TOWER_EFFICIENCY, TOWER_HETP};
        use chemifacta_lab::sulfuric_acid as acid;
        let Observable::Measurement(reading) = self.observable(baseline)? else {
            return Ok(());
        };
        if reading.instrument == acid::ABSORBER_RECOVERY
            && !self
                .nitrous_test_conditions(current.record)
                .zip(self.nitrous_test_conditions(baseline.record))
                .is_some_and(|(a, b)| crate::sulfuric_acid::same_tower(a, b))
        {
            limits.push(EvidenceLimitation::ConditionsDiffer);
        }
        if [TOWER_EFFICIENCY, TOWER_HETP].contains(&reading.instrument.as_str())
            && !self
                .recovery_conditions(current.record)
                .zip(self.recovery_conditions(baseline.record))
                .is_some_and(|(a, b)| {
                    crate::ammonia_recovery::same_operating_conditions(a, b) && a.stages == b.stages
                })
        {
            limits.push(EvidenceLimitation::ConditionsDiffer);
        }
        Ok(())
    }

    fn reproduction_limits(
        &self,
        claim: &Claim,
        evidence: &Evidence,
        baseline: EvidenceId,
        validated: &BTreeSet<RecordId>,
        limits: &mut Vec<EvidenceLimitation>,
    ) -> Result<(), ResearchError> {
        use EvidenceLimitation as L;
        let baseline = claim
            .evidence
            .get(&baseline)
            .ok_or_else(|| ResearchError::Missing("baseline".into()))?;
        let a = self.stored_record(evidence.source.record)?;
        let b = self.stored_record(baseline.source.record)?;
        if evidence.stance != Stance::Supports {
            limits.push(L::NotSupporting);
        }
        if baseline.stance != Stance::Supports {
            limits.push(L::BaselineNotSupporting);
        }
        if !validated.contains(&baseline.source.record) {
            limits.push(L::BaselineNotValidated);
        }
        if !a.record.independent_of(&b.record) {
            limits.push(L::NotIndependent);
        }
        if a.record.procedure != b.record.procedure
            || a.record.metadata.method != b.record.metadata.method
        {
            limits.push(L::ConditionsDiffer);
        }
        if evidence.source.step != baseline.source.step
            || evidence.source.datum != baseline.source.datum
        {
            limits.push(L::ObservableMismatch);
        }
        match (
            self.observable(evidence.source)?,
            self.observable(baseline.source)?,
        ) {
            (Observable::Measurement(a), Observable::Measurement(b)) => {
                if a.vessel != b.vessel || a.instrument != b.instrument {
                    limits.push(L::ObservableMismatch);
                }
                if a.calibration != Calibration::Calibrated
                    || b.calibration != Calibration::Calibrated
                {
                    limits.push(L::UncalibratedMeasurement);
                }
                if a.unit != b.unit {
                    limits.push(L::UnitMismatch);
                } else if !Quantity::from(a).overlaps(&Quantity::from(b)) {
                    limits.push(L::OutsideUncertainty);
                }
            }
            _ => limits.push(L::QuantitativeComparisonRequired),
        }
        Ok(())
    }
}
