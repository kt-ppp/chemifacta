//! NOTE2c: rule version 2 (docs/design/note2-verification.md). A
//! validation needs a prior prediction, a sample independent of the
//! baseline's (決定 2) and the check its technique asks for (V3), unless a
//! different technique measured the same quantity; a reproduction needs one
//! more independent sample made the same way, on another day (決定 3). Only
//! what the notebook holds is read.

use chemifacta_lab::{Calibration, ObservationKind};

use super::{Check, Measurand, SampleLineage, Technique, instrument_facts, measurand};
use crate::{
    Claim, ClaimId, ControlCheck, ControlKind, DatumRef, Evidence, EvidenceId,
    EvidenceLimitation as L, EvidenceRef, EvidenceRole, ExpectedOutcome, Notebook, PredictionId,
    Quantity, QuantityUnit, RecordId, ResearchError, RuleVersion, Stance, evidence::Observable,
    require,
};

/// 決定 6 [provisional]: a prediction is too wide beyond 5 times the
/// instrument's maximum error and 10 % of the predicted value, whichever is
/// larger (10 % alone without an instrument's error).
pub const WIDEST_IN_ERRORS: f64 = 5.0;
pub const WIDEST_IN_VALUE: f64 = 0.1;

fn missing(what: &str) -> ResearchError {
    ResearchError::Missing(what.into())
}

/// A looked-at control's kind: whether it shows what was predicted.
fn shown_kind(predicted: &ExpectedOutcome, actual: Observable<'_>) -> ControlKind {
    if predicted.matches(actual) {
        ControlKind::Positive
    } else {
        ControlKind::Negative
    }
}

impl Notebook {
    fn sample_of(&self, source: EvidenceRef) -> Result<Option<&SampleLineage>, ResearchError> {
        Ok(self
            .stored_record(source.record)?
            .record
            .lineage
            .as_ref()
            .and_then(|l| l.steps.get(&source.step)))
    }

    fn measurand_of(
        &self,
        source: EvidenceRef,
    ) -> Result<Option<(Measurand, Technique)>, ResearchError> {
        Ok(measurand(
            &self.stored_record(source.record)?.record,
            source.step,
            source.datum,
        ))
    }

    /// A burette read as the titre of a direct titration.
    fn titre(&self, source: EvidenceRef) -> Result<bool, ResearchError> {
        let record = &self.stored_record(source.record)?.record;
        let Observable::Measurement(m) = self.observable(source)? else {
            return Ok(false);
        };
        Ok(record
            .steps
            .get(source.step)
            .is_some_and(|s| super::titration(&m.instrument, &s.operation).is_some()))
    }

    /// Both records came from one study screen (its 「対照」 binds blanks).
    fn same_study(&self, a: RecordId, b: RecordId) -> bool {
        let in_both = |has: &dyn Fn(RecordId) -> bool| has(a) && has(b);
        in_both(&|id| self.recovery_runs().contains_key(&id))
            || in_both(&|id| self.sulfuric_runs().contains_key(&id))
            || in_both(&|id| self.preheater_runs().contains_key(&id))
    }

    /// The control a player picks for `claim`'s `prediction`. In rule
    /// version 2 its kind follows from what it read, and so does what it is
    /// expected to read: a measurement is a blank that should read nothing,
    /// an observation is a positive control if it shows the prediction and a
    /// negative one if not. Version 1 expects the prediction's own result.
    pub fn picked_control(
        &self,
        claim: ClaimId,
        prediction: PredictionId,
        source: EvidenceRef,
    ) -> Result<ControlCheck, ResearchError> {
        let claim = self.claim(claim).ok_or_else(|| missing("claim"))?;
        let predicted = &claim
            .predictions
            .get(&prediction)
            .ok_or_else(|| missing("prediction"))?
            .prediction
            .expected;
        let actual = self.observable(source)?;
        let (expected, kind) = match (claim.rules, actual) {
            (RuleVersion::V2, Observable::Measurement(m)) => (
                ExpectedOutcome::Measurement(Quantity {
                    value: 0.0,
                    ..Quantity::from(m)
                }),
                Some(ControlKind::Blank),
            ),
            (RuleVersion::V2, Observable::Observation(seen)) => (
                ExpectedOutcome::Observation(seen.clone()),
                Some(shown_kind(predicted, Observable::Observation(seen))),
            ),
            (RuleVersion::V2, Observable::Indicator(color)) => (
                ExpectedOutcome::IndicatorColor(color),
                Some(shown_kind(predicted, Observable::Indicator(color))),
            ),
            _ => (predicted.clone(), None),
        };
        Ok(ControlCheck {
            source,
            expected,
            kind,
        })
    }

    /// Whether a control counts for a validation, by its kind.
    fn control_counts(
        &self,
        validation: EvidenceRef,
        prediction_event: u64,
        expected_of_prediction: &ExpectedOutcome,
        control: &ControlCheck,
    ) -> Result<bool, ResearchError> {
        let record = self.stored_record(control.source.record)?;
        let actual = self.observable(control.source)?;
        let Some(kind) = control.kind else {
            return Ok(false);
        };
        if record.event <= prediction_event || !actual.calibrated() || control.source == validation
        {
            return Ok(false);
        }
        // Not the sample the validation read (the study screens' blanks run
        // on apparatus of their own).
        if kind != ControlKind::StudyBlank {
            match (self.sample_of(control.source)?, self.sample_of(validation)?) {
                (Some(c), Some(v)) if !c.same_sample(v) => {}
                _ => return Ok(false),
            }
        }
        match kind {
            ControlKind::Blank | ControlKind::StudyBlank => {
                let same_run = match kind {
                    ControlKind::Blank => control.source.record == validation.record,
                    _ => self.same_study(control.source.record, validation.record),
                };
                if !same_run {
                    return Ok(false);
                }
                match actual {
                    Observable::Measurement(blank) => {
                        let Observable::Measurement(read) = self.observable(validation)? else {
                            return Ok(false);
                        };
                        let Some(facts) = instrument_facts(&read.instrument) else {
                            return Ok(false);
                        };
                        let titre = kind == ControlKind::Blank
                            && blank.instrument == read.instrument
                            && self.titre(validation)?
                            && self.measurand_of(control.source)?
                                == self.measurand_of(validation)?;
                        if !titre && !facts.blanks.contains(&blank.instrument.as_str()) {
                            return Ok(false);
                        }
                        // The same treatment (an extraction's solvent).
                        let treatments = |s: EvidenceRef| -> Result<_, ResearchError> {
                            Ok(self.sample_of(s)?.map(|l| l.treatments.clone()))
                        };
                        if kind == ControlKind::Blank
                            && treatments(control.source)? != treatments(validation)?
                        {
                            return Ok(false);
                        }
                        Ok(match kind {
                            // A blank reads nothing, within its own error.
                            ControlKind::Blank => {
                                blank.value.abs() <= blank.maximum_error * (1.0 + 1e-9)
                            }
                            // The study derives the blank's zero and its
                            // tolerance; it must expect nothing.
                            _ => {
                                matches!(&control.expected, ExpectedOutcome::Measurement(q) if q.value == 0.0)
                                    && control.expected.matches(Observable::Measurement(blank))
                            }
                        })
                    }
                    // The sulfuric study's blank without nitre: its
                    // precipitate dissolves in acid.
                    Observable::Observation(seen) => Ok(kind == ControlKind::StudyBlank
                        && control.expected
                            == ExpectedOutcome::Observation(
                                ObservationKind::PrecipitateDissolvedInAcid,
                            )
                        && *seen == ObservationKind::PrecipitateDissolvedInAcid),
                    _ => Ok(false),
                }
            }
            ControlKind::Negative | ControlKind::Positive => {
                let (Some((c, _)), Some((v, _))) = (
                    self.measurand_of(control.source)?,
                    self.measurand_of(validation)?,
                ) else {
                    return Ok(false);
                };
                if c != v {
                    return Ok(false);
                }
                let shows = expected_of_prediction.matches(actual);
                Ok(match kind {
                    ControlKind::Positive => shows,
                    _ => !shows,
                })
            }
        }
    }

    fn own_control_counts(
        &self,
        claim: &Claim,
        validation: &Evidence,
        prediction: &crate::evidence::RegisteredPrediction,
        control: &Evidence,
        kind: ControlKind,
    ) -> Result<bool, ResearchError> {
        let check = ControlCheck {
            kind: Some(kind),
            ..self.picked_control(claim.id, prediction.prediction.id, control.source)?
        };
        self.control_counts(
            validation.source,
            prediction.event,
            &prediction.prediction.expected,
            &check,
        )
    }

    /// Whether a control kept on its own counts for some validation of the
    /// claim (before there is any validation it only waits for one).
    pub(crate) fn serves_a_validation(
        &self,
        claim: &Claim,
        control: &Evidence,
    ) -> Result<bool, ResearchError> {
        let EvidenceRole::Control { kind } = control.role else {
            return Ok(false);
        };
        let mut validations = 0;
        for evidence in claim.evidence.values() {
            let EvidenceRole::Validation { prediction, .. } = evidence.role else {
                continue;
            };
            validations += 1;
            let prediction = claim
                .predictions
                .get(&prediction)
                .ok_or_else(|| missing("prediction"))?;
            if self.own_control_counts(claim, evidence, prediction, control, kind)? {
                return Ok(true);
            }
        }
        Ok(validations == 0)
    }

    /// The controls a validation reading `source` under `prediction` could
    /// take (rule version 2): blanks of its own record, then observations
    /// anywhere that count as negative or positive controls, newest first.
    pub fn control_candidates(
        &self,
        claim: ClaimId,
        prediction: PredictionId,
        source: EvidenceRef,
    ) -> Result<Vec<ControlCheck>, ResearchError> {
        let owner = self.claim(claim).ok_or_else(|| missing("claim"))?;
        if owner.rules != RuleVersion::V2 {
            return Ok(Vec::new());
        }
        let predicted = owner
            .predictions
            .get(&prediction)
            .ok_or_else(|| missing("prediction"))?;
        let looked = !matches!(self.observable(source)?, Observable::Measurement(_));
        let mut found = Vec::new();
        let ids: Vec<RecordId> = self.records().map(|r| r.metadata.id).collect();
        for id in ids {
            let record = self.record(id).ok_or_else(|| missing("record"))?;
            for (step, entry) in record.steps.iter().enumerate() {
                let mut data = Vec::new();
                if id == source.record && !looked {
                    data.extend((0..entry.report.measurements.len()).map(DatumRef::Measurement));
                }
                if looked {
                    data.extend((0..entry.report.observations.len()).map(DatumRef::Observation));
                    if entry.report.indicator.is_some() {
                        data.push(DatumRef::Indicator);
                    }
                }
                for datum in data {
                    let candidate = EvidenceRef {
                        record: id,
                        step,
                        datum,
                    };
                    if candidate == source {
                        continue;
                    }
                    let check = self.picked_control(claim, prediction, candidate)?;
                    if self.control_counts(
                        source,
                        predicted.event,
                        &predicted.prediction.expected,
                        &check,
                    )? {
                        found.push(check);
                    }
                }
            }
        }
        found.sort_by_key(|c| {
            (
                c.kind != Some(ControlKind::Blank),
                std::cmp::Reverse((c.source.record, c.source.step)),
            )
        });
        Ok(found)
    }

    /// 決定 6: the widest tolerance a prediction of `value` may have and
    /// still count, compared with a reading like `source` (the claim's
    /// baseline before there is a validation): 10 % of the value (for a
    /// temperature, of its value in degrees Celsius, as the screens show it),
    /// or 5 times the reading's maximum error, whichever is larger.
    pub fn widest_prediction(
        &self,
        value: f64,
        unit: Option<QuantityUnit>,
        source: Option<EvidenceRef>,
    ) -> Result<f64, ResearchError> {
        require(value.is_finite(), "prediction value")?;
        let error = match source {
            Some(source) => match self.observable(source)? {
                Observable::Measurement(m) => m.maximum_error,
                _ => 0.0,
            },
            None => 0.0,
        };
        Ok(widest(value, unit, error))
    }

    /// The limit a refused prediction of a validation had.
    pub(crate) fn widest_for(
        &self,
        claim: &Claim,
        prediction: PredictionId,
        source: EvidenceRef,
    ) -> Result<Option<f64>, ResearchError> {
        let prediction = claim
            .predictions
            .get(&prediction)
            .ok_or_else(|| missing("prediction"))?;
        let ExpectedOutcome::Measurement(expected) = &prediction.prediction.expected else {
            return Ok(None);
        };
        self.widest_prediction(expected.value, Some(expected.unit), Some(source))
            .map(Some)
    }

    pub(crate) fn validation_limits_v2(
        &self,
        claim: &Claim,
        evidence: &Evidence,
        prediction: PredictionId,
        baseline: EvidenceId,
        control: Option<&ControlCheck>,
        limits: &mut Vec<L>,
    ) -> Result<(), ResearchError> {
        let prediction = claim
            .predictions
            .get(&prediction)
            .ok_or_else(|| missing("prediction"))?;
        let baseline = claim
            .evidence
            .get(&baseline)
            .ok_or_else(|| missing("baseline"))?;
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
        // What was measured, and which sample.
        let read = self.measurand_of(evidence.source)?;
        let base = self.measurand_of(baseline.source)?;
        match (&read, &base) {
            (Some((a, _)), Some((b, _))) => {
                if a != b {
                    limits.push(L::ObservableMismatch);
                }
            }
            _ => limits.push(L::MeasurandUnknown),
        }
        match (
            self.sample_of(baseline.source)?,
            self.sample_of(evidence.source)?,
        ) {
            (Some(b), Some(v)) => {
                if baseline.source.record == evidence.source.record || !b.independent(v) {
                    limits.push(L::SameSample);
                }
            }
            _ => limits.push(L::LineageUnknown),
        }
        self.study_condition_limits(evidence.source, baseline.source, limits)?;
        if !prediction
            .prediction
            .expected
            .matches(self.observable(evidence.source)?)
        {
            limits.push(L::PredictionMismatch);
        }
        if let ExpectedOutcome::Measurement(expected) = &prediction.prediction.expected
            && too_wide(expected, &self.observable(evidence.source)?)
        {
            limits.push(L::PredictionTooWide);
        }
        // The check of the technique (V3).
        let mut counted = match control {
            Some(control) => {
                let counts = self.control_counts(
                    evidence.source,
                    prediction.event,
                    &prediction.prediction.expected,
                    control,
                )?;
                if !counts {
                    limits.push(L::InvalidControl);
                }
                counts.then_some(control.kind).flatten()
            }
            None => None,
        };
        // A control kept on its own serves the check it fits.
        if let Some((_, technique)) = read {
            let fits = |kind: ControlKind| match technique.check() {
                Check::SameRunBlank => {
                    matches!(kind, ControlKind::Blank | ControlKind::StudyBlank)
                }
                Check::Control => kind != ControlKind::Blank,
                Check::Calibration | Check::BuiltInBlank => true,
            };
            if !counted.is_some_and(fits) {
                for other in claim.evidence.values() {
                    if let EvidenceRole::Control { kind } = other.role
                        && fits(kind)
                        && self.own_control_counts(claim, evidence, prediction, other, kind)?
                    {
                        counted = Some(kind);
                        break;
                    }
                }
            }
        }
        if let Some((_, technique)) = read {
            // Another technique confirming the same quantity needs no check.
            let orthogonal = base.as_ref().is_some_and(|(_, t)| *t != technique);
            if !orthogonal {
                match technique.check() {
                    Check::Calibration | Check::BuiltInBlank => {}
                    Check::SameRunBlank => {
                        if !matches!(counted, Some(ControlKind::Blank | ControlKind::StudyBlank)) {
                            limits.push(L::MissingBlank);
                        }
                    }
                    Check::Control => {
                        if !matches!(
                            counted,
                            Some(
                                ControlKind::Negative
                                    | ControlKind::Positive
                                    | ControlKind::StudyBlank
                            )
                        ) {
                            limits.push(L::MissingControl);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn reproduction_limits_v2(
        &self,
        claim: &Claim,
        evidence: &Evidence,
        baseline: EvidenceId,
        validated: &std::collections::BTreeSet<RecordId>,
        limits: &mut Vec<L>,
    ) -> Result<(), ResearchError> {
        let baseline = claim
            .evidence
            .get(&baseline)
            .ok_or_else(|| missing("baseline"))?;
        let again = self.stored_record(evidence.source.record)?;
        let first = self.stored_record(baseline.source.record)?;
        if evidence.stance != Stance::Supports {
            limits.push(L::NotSupporting);
        }
        if baseline.stance != Stance::Supports {
            limits.push(L::BaselineNotSupporting);
        }
        if !validated.contains(&baseline.source.record) {
            limits.push(L::BaselineNotValidated);
        }
        if again.event <= first.event {
            limits.push(L::NotAfterValidation);
        }
        if again.record.metadata.date.day == first.record.metadata.date.day {
            limits.push(L::SameDay);
        }
        let (a, b) = (
            self.measurand_of(evidence.source)?,
            self.measurand_of(baseline.source)?,
        );
        match (&a, &b) {
            (Some(a), Some(b)) => {
                if a != b {
                    limits.push(L::ObservableMismatch);
                }
            }
            _ => limits.push(L::MeasurandUnknown),
        }
        // Independent of the validation's sample and of the sample the claim
        // started from; made the same way.
        let claim_baselines: Vec<EvidenceRef> = claim
            .evidence
            .values()
            .filter(|e| e.source.record == baseline.source.record)
            .filter_map(|e| match e.role {
                EvidenceRole::Validation { baseline, .. } => {
                    claim.evidence.get(&baseline).map(|b| b.source)
                }
                _ => None,
            })
            .collect();
        match (
            self.sample_of(evidence.source)?,
            self.sample_of(baseline.source)?,
        ) {
            (Some(sample), Some(validation)) => {
                let mut independent = validation.independent(sample);
                for source in claim_baselines {
                    match self.sample_of(source)? {
                        Some(origin) => independent &= origin.independent(sample),
                        None => limits.push(L::LineageUnknown),
                    }
                }
                if !independent {
                    limits.push(L::SameSample);
                }
                if sample.conditions != validation.conditions {
                    limits.push(L::ConditionsDiffer);
                }
            }
            _ => limits.push(L::LineageUnknown),
        }
        match (
            self.observable(evidence.source)?,
            self.observable(baseline.source)?,
        ) {
            (Observable::Measurement(a), Observable::Measurement(b)) => {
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

    /// The same sample measured again, agreeing within uncertainty: its
    /// repeatability.
    pub(crate) fn repeats(
        &self,
        claim: &Claim,
        evidence: &Evidence,
        baseline: EvidenceId,
    ) -> Result<bool, ResearchError> {
        let Some(baseline) = claim.evidence.get(&baseline) else {
            return Ok(false);
        };
        if evidence.source == baseline.source {
            return Ok(false);
        }
        let (Some(a), Some(b)) = (
            self.sample_of(evidence.source)?,
            self.sample_of(baseline.source)?,
        ) else {
            return Ok(false);
        };
        if !a.same_sample(b)
            || self.measurand_of(evidence.source)? != self.measurand_of(baseline.source)?
        {
            return Ok(false);
        }
        Ok(
            match (
                self.observable(evidence.source)?,
                self.observable(baseline.source)?,
            ) {
                (Observable::Measurement(a), Observable::Measurement(b)) => {
                    Quantity::from(a).overlaps(&Quantity::from(b))
                }
                (Observable::Observation(a), Observable::Observation(b)) => a == b,
                _ => false,
            },
        )
    }
}

/// 0 degrees Celsius, K.
const CELSIUS_ZERO_K: f64 = 273.15;

fn widest(value: f64, unit: Option<QuantityUnit>, instrument_error: f64) -> f64 {
    let shown = match unit {
        Some(QuantityUnit::Kelvin) => value - CELSIUS_ZERO_K,
        _ => value,
    };
    (WIDEST_IN_VALUE * shown.abs()).max(WIDEST_IN_ERRORS * instrument_error)
}

fn too_wide(expected: &Quantity, actual: &Observable<'_>) -> bool {
    let error = match actual {
        Observable::Measurement(m) => m.maximum_error,
        _ => 0.0,
    };
    expected.maximum_error > widest(expected.value, Some(expected.unit), error) * (1.0 + 1e-9)
}

/// A datum's kind, for the central notebook's control candidates.
pub fn is_observation(datum: DatumRef) -> bool {
    matches!(datum, DatumRef::Observation(_) | DatumRef::Indicator)
}
