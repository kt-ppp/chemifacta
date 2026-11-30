//! R3 (docs/design/r3-preheater.md, docs/core/R3a.md): the free and fixed
//! ammonia of the mother liquor and the still's pre-heater, on the shared M4
//! notebook.
//!
//! * Bench records (lime-free and limed distillations, gas wash, titrations)
//!   and pilot batches are imported only after a complete `Lab::replay`.
//!   The notebook keeps the player's operations and readings only.
//! * [`PreheaterStudy`] runs the R1 claim workflow (shared `StudyState`):
//!   baseline (the free ammonia the player calculated, g/L) -> prospective
//!   prediction -> validation with a control (the ammonium chloride
//!   standard, which has no free ammonia) -> reproduction -> the gas wash as
//!   related evidence -> prospective pilot prediction of the limestone ->
//!   pilot record.
//! * [`Notebook::predict_limestone`] estimates 「製品 1 t あたりの石灰石」 from
//!   the player's pilot records only (R2 rule): the same point or one-axis
//!   interpolation, never the model.
//! * R3c (docs/core/R3c.md): the works' actual limestone (「工場の実績（石灰
//!   石）」, [`Notebook::insert_limestone_factory`]); estimates for a works
//!   ([`Notebook::predict_works_limestone`]: the works' records if they give
//!   one, otherwise the pilots', never mixed); the mother-liquor pilots'
//!   total recovery ([`Notebook::predict_liquor_recovery`], never mixed with
//!   the ammonium chloride standard's records).
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, Measurement, ObservationKind, Unit,
    ammonia_recovery::{ContactorDesign, PILOT_TOTAL_RECOVERY, RecoveryConditions},
    preheater::{self as lab, PreheaterPilotRecord},
};
use serde::{Deserialize, Serialize};

use crate::{
    ammonia_recovery::RecoveryPrediction, evidence::Observable, measured_estimate,
    study::StudyState, *,
};

/// R3c: 「工場の実績（石灰石）」 instrument (kg CaCO3 per t product).
pub const FACTORY_LIMESTONE: &str = "factory-limestone-per-t";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) enum PreheaterRun {
    /// A bench record of the mother liquor (or the standard as control).
    Bench,
    /// One pilot batch (`chemifacta_lab::preheater::run_preheater_pilot`).
    Pilot(RecoveryConditions),
    /// R3c: one production day of an ammonia-route works (its limestone).
    Factory(RecoveryConditions),
}

/// Which records an estimate uses (R3c: never both in one estimate).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Source {
    Pilot,
    Factory,
}

fn lab_error(e: impl std::fmt::Display) -> ResearchError {
    ResearchError::Invalid(e.to_string())
}

fn recorded_run(steps: &[PlayerOperation]) -> Result<PreheaterRun, ResearchError> {
    if let [PlayerOperation::RecordLimestoneFactory { conditions }] = steps {
        return Ok(PreheaterRun::Factory(*conditions));
    }
    require(
        !steps
            .iter()
            .any(|op| matches!(op, PlayerOperation::RecordLimestoneFactory { .. })),
        "a factory limestone record holds one operation",
    )?;
    let pilots: Vec<_> = steps
        .iter()
        .filter_map(|op| match op {
            PlayerOperation::RunPreheaterPilot { conditions, .. } => Some(*conditions),
            _ => None,
        })
        .collect();
    if let [conditions] = pilots[..] {
        require(steps.len() == 1, "a pilot record holds one operation")?;
        return Ok(PreheaterRun::Pilot(conditions));
    }
    require(pilots.is_empty(), "one pilot batch per record")?;
    require(
        steps.iter().any(|op| {
            matches!(
                op,
                PlayerOperation::DistillWithoutLime { .. }
                    | PlayerOperation::DistillWithLime { .. }
            )
        }),
        "a pre-heater bench record distils the sample",
    )?;
    Ok(PreheaterRun::Bench)
}

/// Recorded pilot conditions, scale-free (kg per t of product).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreheaterQuery {
    pub conditions: RecoveryConditions,
}

impl PreheaterQuery {
    fn coordinates(&self) -> Vec<f64> {
        let c = &self.conditions;
        vec![
            c.lime_stoichiometric_ratio,
            c.temperature_k,
            c.steam_ratio_kg_per_kg_water,
            c.contact_time_s,
            c.lime_stage.solids_mass_fraction,
            c.lime_stage.residence_time_s,
            f64::from(c.preheater_stages),
            match c.contactor {
                Some(ContactorDesign::Packed { height_m }) => height_m,
                _ => 0.0,
            },
        ]
    }
    fn same_hardware(&self, other: &Self) -> bool {
        let (a, b) = (&self.conditions, &other.conditions);
        std::mem::discriminant(&a.contactor) == std::mem::discriminant(&b.contactor)
            && match (a.contactor, b.contactor) {
                (Some(x), Some(y)) => {
                    matches!(x, ContactorDesign::Packed { .. })
                        == matches!(y, ContactorDesign::Packed { .. })
                        && (matches!(x, ContactorDesign::Packed { .. }) || x == y)
                }
                _ => true,
            }
            && a.stages == b.stages
            && a.lime_stage.particles == b.lime_stage.particles
            && a.lime_stage.flow == b.lime_stage.flow
            && a.lime_stage.tanks == b.lime_stage.tanks
            && a.absorber == b.absorber
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LimestonePrediction {
    /// No pilot record at all: 「この構成の石灰石の量は、まだ測っていません。」
    Unmeasured,
    /// Records exist, but none is the same point or brackets it on one axis.
    Unsupported,
    Estimate {
        /// 「製品 1 t あたりの石灰石」, kg/t.
        limestone_kg_per_t: f64,
        standard_uncertainty: f64,
        maximum_error: f64,
        records: Vec<RecordId>,
    },
}

/// The calibrated limestone reading of a pilot or a works' day.
fn limestone_reading(record: &NotebookRecord, source: Source) -> Option<Quantity> {
    let instrument = match source {
        Source::Pilot => lab::PILOT_LIMESTONE,
        Source::Factory => FACTORY_LIMESTONE,
    };
    record
        .steps
        .iter()
        .flat_map(|s| &s.report.measurements)
        .find(|m| {
            m.instrument == instrument
                && m.unit == Unit::KilogramPerTonne
                && m.calibration == Calibration::Calibrated
                && m.value.is_finite()
                && m.maximum_error > 0.0
        })
        .map(Quantity::from)
}

/// R3c: the pilot's total recovery, measured from the ammonia readings.
fn recovery_reading(record: &NotebookRecord) -> Option<Quantity> {
    record
        .steps
        .iter()
        .flat_map(|s| &s.report.measurements)
        .find(|m| {
            m.instrument == PILOT_TOTAL_RECOVERY
                && m.unit == Unit::Fraction
                && m.calibration == Calibration::Calibrated
                && (0.0..=1.0).contains(&m.value)
                && m.maximum_error > 0.0
        })
        .map(Quantity::from)
}

fn limestone_prediction(found: (bool, Option<measured_estimate::Estimate>)) -> LimestonePrediction {
    match found {
        (false, _) => LimestonePrediction::Unmeasured,
        (true, None) => LimestonePrediction::Unsupported,
        (true, Some(e)) => LimestonePrediction::Estimate {
            limestone_kg_per_t: e.value,
            standard_uncertainty: e.standard_uncertainty,
            maximum_error: e.maximum_error,
            records: e.records,
        },
    }
}

/// Source of [`Notebook::predict_works_limestone`]'s estimate: works readout
/// (total kiln CaCO3) vs mother-liquor pilot (still CaCO3 only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimestoneBasis {
    Works,
    MotherLiquorPilot,
}

impl Notebook {
    fn insert_preheater(
        &mut self,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
        pilot: bool,
    ) -> Result<RecordId, ResearchError> {
        if pilot {
            PreheaterPilotRecord::from_lab(source.clone()).map_err(lab_error)?;
        } else {
            Lab::replay(source).map_err(lab_error)?;
        }
        let record = NotebookRecord::from_lab(source, metadata)?;
        let run = recorded_run(record.procedure.operations())?;
        require(
            matches!(run, PreheaterRun::Pilot(_)) == pilot,
            "unexpected pre-heater record kind",
        )?;
        let id = record.metadata.id;
        let mut next = self.clone();
        next.insert_record(record)?;
        next.preheater_runs_mut().insert(id, run);
        next.validate_preheater_runs()?;
        *self = next;
        Ok(id)
    }

    /// A replay-validated bench record (`chemifacta_lab::preheater`).
    pub fn insert_preheater_lab(
        &mut self,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        self.insert_preheater(source, metadata, false)
    }

    /// A replay-validated pilot batch (`run_preheater_pilot`).
    pub fn insert_preheater_pilot(
        &mut self,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        self.insert_preheater(source, metadata, true)
    }

    /// R3c: one actual production day of an ammonia-route works: its
    /// limestone per t of product (「工場の実績（石灰石）」). The host owns the
    /// instrument provenance and must never call this for a quote or an
    /// idle day. A works' record is a basis of the estimates, never pilot
    /// evidence of a claim (R1 rule).
    pub fn insert_limestone_factory(
        &mut self,
        conditions: RecoveryConditions,
        limestone: Measurement,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        conditions.validate().map_err(lab_error)?;
        require(
            limestone.instrument == FACTORY_LIMESTONE
                && limestone.unit == Unit::KilogramPerTonne
                && limestone.calibration == Calibration::Calibrated
                && limestone.value.is_finite()
                && limestone.value > 0.0
                && limestone.maximum_error > 0.0,
            "a works' limestone is an actual calibrated kg/t reading",
        )?;
        let id = metadata.id;
        let record = NotebookRecord::from_player_steps(
            metadata,
            vec![NotebookStep {
                operation: PlayerOperation::RecordLimestoneFactory { conditions },
                report: chemifacta_lab::PlayerReport {
                    time_s: limestone.time_s,
                    measurements: vec![limestone],
                    indicator: None,
                    observations: vec![],
                    notices: vec![],
                },
            }],
        )?;
        let mut next = self.clone();
        next.insert_record(record)?;
        next.preheater_runs_mut()
            .insert(id, PreheaterRun::Factory(conditions));
        next.validate_preheater_runs()?;
        *self = next;
        Ok(id)
    }

    pub fn preheater_pilot_conditions(&self, record: RecordId) -> Option<&RecoveryConditions> {
        match self.preheater_runs().get(&record)? {
            PreheaterRun::Pilot(c) => Some(c),
            PreheaterRun::Bench | PreheaterRun::Factory(_) => None,
        }
    }

    /// R3c: the works' conditions of a 「工場の実績（石灰石）」 record.
    pub fn limestone_factory_conditions(&self, record: RecordId) -> Option<&RecoveryConditions> {
        match self.preheater_runs().get(&record)? {
            PreheaterRun::Factory(c) => Some(c),
            PreheaterRun::Bench | PreheaterRun::Pilot(_) => None,
        }
    }

    /// Recorded pilot bases (record, query), for screens that list them.
    pub fn preheater_records(&self) -> Vec<(RecordId, PreheaterQuery)> {
        self.preheater_runs()
            .iter()
            .filter_map(|(id, run)| match run {
                PreheaterRun::Pilot(c) => Some((*id, PreheaterQuery { conditions: *c })),
                PreheaterRun::Bench | PreheaterRun::Factory(_) => None,
            })
            .collect()
    }

    /// The records of one source, grouped at their operating point (same
    /// internals; independent records only), then the exact point or a
    /// one-axis interpolation. Returns whether any record of the source has
    /// a reading, and the estimate.
    fn preheater_estimate(
        &self,
        query: &PreheaterQuery,
        source: Source,
        reading: impl Fn(&NotebookRecord) -> Option<Quantity>,
    ) -> (bool, Option<measured_estimate::Estimate>) {
        if query.conditions.validate().is_err() {
            return (true, None);
        }
        let mut any = false;
        let mut groups: Vec<(PreheaterQuery, Vec<(RecordId, Quantity)>)> = Vec::new();
        for (id, run) in self.preheater_runs() {
            let basis = match (run, source) {
                (PreheaterRun::Pilot(c), Source::Pilot)
                | (PreheaterRun::Factory(c), Source::Factory) => PreheaterQuery { conditions: *c },
                _ => continue,
            };
            let Some(record) = self.record(*id) else {
                continue;
            };
            let Some(value) = reading(record) else {
                continue;
            };
            any = true;
            if !basis.same_hardware(query) {
                continue;
            }
            let position = groups.iter().position(|(q, _)| {
                measured_estimate::same_coordinates(&q.coordinates(), &basis.coordinates())
            });
            let group = if let Some(position) = position {
                &mut groups[position].1
            } else {
                groups.push((basis, Vec::new()));
                &mut groups.last_mut().expect("inserted group").1
            };
            if group.iter().all(|(previous, _)| {
                self.record(*previous)
                    .is_some_and(|p| record.independent_of(p))
            }) {
                group.push((*id, value));
            }
        }
        let points: Vec<_> = groups
            .iter()
            .map(|(q, readings)| measured_estimate::aggregate(q.coordinates(), readings.clone()))
            .collect();
        (
            any,
            measured_estimate::estimate(&points, &query.coordinates()),
        )
    }

    pub(crate) fn validate_preheater_runs(&self) -> Result<(), ResearchError> {
        for (id, run) in self.preheater_runs() {
            let record = self
                .record(*id)
                .ok_or_else(|| ResearchError::Missing("pre-heater record".into()))?;
            require(
                !self.recovery_runs().contains_key(id) && !self.sulfuric_runs().contains_key(id),
                "record belongs to two studies",
            )?;
            require(
                recorded_run(record.procedure.operations())? == *run,
                "pre-heater sidecar disagrees with the recorded operation",
            )?;
            if let PreheaterRun::Pilot(c) | PreheaterRun::Factory(c) = run {
                c.validate().map_err(lab_error)?;
            }
            if let PreheaterRun::Factory(_) = run {
                require(
                    record.steps.len() == 1
                        && record.steps[0].report.measurements.len() == 1
                        && limestone_reading(record, Source::Factory).is_some(),
                    "invalid factory limestone reading",
                )?;
            }
        }
        Ok(())
    }

    /// Knowledge-only estimate of 「製品 1 t あたりの石灰石」 for a still's
    /// conditions from the pilot records: same internals as a recorded
    /// pilot; lime ratio, temperature, steam, time, pre-heater trays (and
    /// packing height) matched exactly or interpolated along one axis.
    pub fn predict_limestone(&self, query: &PreheaterQuery) -> LimestonePrediction {
        limestone_prediction(self.predict_limestone_found(query))
    }

    /// R3c: the limestone of a works with these conditions: the works'
    /// actual days (「工場の実績（石灰石）」) when they give an estimate,
    /// otherwise the pilots' (the two are never mixed: the works meters its
    /// lime and wets it differently from the pilot batch).
    pub fn predict_works_limestone(&self, query: &PreheaterQuery) -> LimestonePrediction {
        self.predict_works_limestone_with_basis(query).0
    }

    /// LOC2: [`Self::predict_works_limestone`] together with whether the
    /// estimate came from the works' total CaCO3 readouts or from
    /// mother-liquor pilots (still CaCO3 only).
    pub fn predict_works_limestone_with_basis(
        &self,
        query: &PreheaterQuery,
    ) -> (LimestonePrediction, Option<LimestoneBasis>) {
        let factory = self.preheater_estimate(query, Source::Factory, |r| {
            limestone_reading(r, Source::Factory)
        });
        if factory.1.is_some() {
            return (limestone_prediction(factory), Some(LimestoneBasis::Works));
        }
        match limestone_prediction(self.predict_limestone_found(query)) {
            LimestonePrediction::Unmeasured if factory.0 => {
                (LimestonePrediction::Unsupported, None)
            }
            estimate @ LimestonePrediction::Estimate { .. } => {
                (estimate, Some(LimestoneBasis::MotherLiquorPilot))
            }
            other => (other, None),
        }
    }

    fn predict_limestone_found(
        &self,
        query: &PreheaterQuery,
    ) -> (bool, Option<measured_estimate::Estimate>) {
        self.preheater_estimate(query, Source::Pilot, |r| {
            limestone_reading(r, Source::Pilot)
        })
    }

    /// R3c: the total recovery of the mother liquor in a still with these
    /// conditions, from the mother-liquor pilots' readings only (never the
    /// ammonium chloride standard's records: another liquor). Same matching
    /// as [`Self::predict_limestone`]; `Unmeasured` without any such reading.
    pub fn predict_liquor_recovery(&self, query: &PreheaterQuery) -> RecoveryPrediction {
        match self.preheater_estimate(query, Source::Pilot, recovery_reading) {
            (false, _) => RecoveryPrediction::Unmeasured,
            (true, None) => RecoveryPrediction::Unsupported,
            (true, Some(e)) => RecoveryPrediction::Estimate {
                fraction: e.value,
                standard_uncertainty: e.standard_uncertainty,
                maximum_error: e.maximum_error,
                records: e.records,
            },
        }
    }

    /// Pilot evidence of a pre-heater claim: the pilot's calibrated
    /// limestone reading, from a batch with a pre-heater.
    pub(crate) fn preheater_pilot_limits(
        &self,
        evidence: &Evidence,
        limits: &mut Vec<EvidenceLimitation>,
    ) -> Result<(), ResearchError> {
        use EvidenceLimitation as L;
        let reading = matches!(self.observable(evidence.source)?,
            Observable::Measurement(m) if m.instrument == lab::PILOT_LIMESTONE);
        match self.preheater_pilot_conditions(evidence.source.record) {
            Some(c) if reading => {
                if c.preheater_stages == 0 {
                    limits.push(L::ConditionsDiffer);
                }
            }
            _ => limits.push(L::PilotRecordRequired),
        }
        if !self.observable(evidence.source)?.calibrated() {
            limits.push(L::UncalibratedMeasurement);
        }
        Ok(())
    }

    pub(crate) fn is_preheater_record(&self, record: RecordId) -> bool {
        self.preheater_runs().contains_key(&record)
    }
}

fn measurement_reading(
    source: &ExperimentRecord,
    id: RecordId,
    find: impl Fn(&chemifacta_lab::Measurement) -> bool,
) -> Option<EvidenceRef> {
    source.steps.iter().enumerate().rev().find_map(|(step, s)| {
        s.result
            .measurements
            .iter()
            .position(&find)
            .map(|index| EvidenceRef {
                record: id,
                step,
                datum: DatumRef::Measurement(index),
            })
    })
}

/// The free ammonia the player calculated (first acid bottle), else the
/// fixed ammonia.
fn ammonia_reading(source: &ExperimentRecord, id: RecordId) -> Option<EvidenceRef> {
    let analysis = |vessel: &'static str| {
        move |m: &chemifacta_lab::Measurement| {
            m.instrument == lab::AMMONIA_ANALYSIS && m.vessel == vessel
        }
    };
    measurement_reading(source, id, analysis(lab::ABSORBER_FREE))
        .or_else(|| measurement_reading(source, id, analysis(lab::ABSORBER_FIXED)))
}

/// Serializable IDs only, on the shared notebook (R1 pattern). Every
/// mutation commits atomically.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct PreheaterStudy {
    state: StudyState,
}

impl PreheaterStudy {
    pub fn validate_state(&self, notebook: &Notebook) -> Result<(), ResearchError> {
        notebook.validate()?;
        for (id, source) in &self.state.readings {
            require(
                *id == source.record && notebook.is_preheater_record(*id),
                "invalid pre-heater sidecar record",
            )?;
            require(
                matches!(notebook.observable(*source)?,
                    Observable::Measurement(m) if m.instrument == lab::AMMONIA_ANALYSIS
                        && m.unit == Unit::KilogramPerCubicMetre),
                "invalid pre-heater reading association",
            )?;
        }
        self.state.validate_links(notebook)
    }
    pub fn claim_id(&self) -> Option<ClaimId> {
        self.state.claim
    }
    pub fn latest_record(&self) -> Option<RecordId> {
        self.state.latest
    }
    pub fn reading(&self, record: RecordId) -> Result<EvidenceRef, ResearchError> {
        self.state.reading(record)
    }

    /// A bench record; the reading is the ammonia the player calculated
    /// (the free ammonia if calculated). A control (the ammonium chloride
    /// standard distilled without lime) must read zero within its error.
    pub fn record_lab(
        &mut self,
        notebook: &mut Notebook,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
        control: bool,
    ) -> Result<RecordId, ResearchError> {
        let id = metadata.id;
        let reading = ammonia_reading(source, id)
            .ok_or_else(|| ResearchError::Missing("a calculated ammonia amount".into()))?;
        if control {
            let DatumRef::Measurement(index) = reading.datum else {
                return Err(ResearchError::Invalid("control requires a reading".into()));
            };
            let m = &source.steps[reading.step].result.measurements[index];
            require(
                m.value.abs() <= m.maximum_error && m.calibration == Calibration::Calibrated,
                "control reading is not a calibrated zero",
            )?;
        }
        let mut next = notebook.clone();
        next.insert_preheater_lab(source, metadata)?;
        *notebook = next;
        self.state.remember(id, reading, control);
        Ok(id)
    }

    pub fn add_claim(
        &mut self,
        notebook: &mut Notebook,
        statement: String,
    ) -> Result<ClaimId, ResearchError> {
        self.state
            .add_claim(notebook, statement, crate::saved::RATIONALE_FREE_AND_FIXED)
    }

    /// The prospective prediction of the next calculated ammonia, g/L.
    pub fn predict(
        &mut self,
        notebook: &mut Notebook,
        low: f64,
        high: f64,
    ) -> Result<PredictionId, ResearchError> {
        require(
            low.is_finite() && high.is_finite() && 0.0 <= low && low <= high,
            "invalid prediction interval",
        )?;
        self.state.register_prediction(
            notebook,
            crate::saved::interval_prediction(crate::saved::PREDICTION_FREE_AMMONIA, low, high, 2),
            ExpectedOutcome::Measurement(Quantity {
                value: 0.5 * (low + high),
                unit: QuantityUnit::KilogramPerCubicMetre,
                standard_uncertainty: 0.0,
                maximum_error: 0.5 * (high - low),
            }),
        )
    }

    pub fn validate(
        &mut self,
        notebook: &mut Notebook,
        record: RecordId,
    ) -> Result<(), ResearchError> {
        let control = self
            .state
            .control
            .map(|id| {
                let source = self.state.reading(id)?;
                Ok::<_, ResearchError>(ControlCheck {
                    source,
                    kind: Some(crate::ControlKind::StudyBlank),
                    expected: match notebook.observable(source)? {
                        Observable::Measurement(m) => ExpectedOutcome::Measurement(Quantity {
                            value: 0.0,
                            unit: m.unit.into(),
                            standard_uncertainty: 0.0,
                            maximum_error: m.maximum_error,
                        }),
                        _ => {
                            return Err(ResearchError::Invalid(
                                "the control is a measured zero".into(),
                            ));
                        }
                    },
                })
            })
            .transpose()?;
        self.state.link_validation(
            notebook,
            record,
            crate::saved::RATIONALE_INDEPENDENT_SAMPLE,
            control,
        )
    }

    pub fn reproduce(
        &mut self,
        notebook: &mut Notebook,
        record: RecordId,
    ) -> Result<(), ResearchError> {
        self.state
            .link_reproduction(notebook, record, crate::saved::RATIONALE_REPLICATION)
    }

    /// 「出てくる気体を水酸化バリウム水溶液に通し、二酸化炭素を確かめた」: the
    /// gas-wash outcome of a recorded bench experiment, linked as related
    /// evidence (it does not promote the claim by itself).
    pub fn link_gas_wash(
        &mut self,
        notebook: &mut Notebook,
        record: RecordId,
    ) -> Result<(), ResearchError> {
        let claim = self.state.claim()?;
        let stored = notebook
            .record(record)
            .ok_or_else(|| ResearchError::Missing("record".into()))?;
        let source = stored
            .steps
            .iter()
            .enumerate()
            .find_map(|(step, s)| {
                let washed = matches!(
                    &s.operation,
                    PlayerOperation::DistillWithoutLime {
                        gas_wash: Some(_),
                        ..
                    } | PlayerOperation::DistillWithLime {
                        gas_wash: Some(_),
                        ..
                    }
                );
                if !washed {
                    return None;
                }
                s.report
                    .observations
                    .iter()
                    .position(|o| {
                        matches!(
                            o.kind,
                            ObservationKind::WhitePrecipitateFormed
                                | ObservationKind::NoPrecipitateFormed
                        )
                    })
                    .map(|index| EvidenceRef {
                        record,
                        step,
                        datum: DatumRef::Observation(index),
                    })
            })
            .ok_or_else(|| ResearchError::Missing("gas through barium hydroxide".into()))?;
        let id = self.state.next_evidence(notebook)?;
        notebook.link_evidence(
            claim,
            Evidence {
                id,
                source,
                stance: Stance::Related,
                rationale: crate::saved::RATIONALE_GAS_WASH.into(),
                role: EvidenceRole::Observation,
            },
        )
    }

    /// The prospective prediction of the pilot's limestone, kg/t product.
    pub fn predict_pilot(
        &mut self,
        notebook: &mut Notebook,
        low: f64,
        high: f64,
    ) -> Result<PredictionId, ResearchError> {
        require(
            low.is_finite() && high.is_finite() && 0.0 <= low && low <= high,
            "invalid prediction interval",
        )?;
        self.state.register_prediction(
            notebook,
            crate::saved::interval_prediction(crate::saved::PREDICTION_LIMESTONE, low, high, 1),
            ExpectedOutcome::Measurement(Quantity {
                value: 0.5 * (low + high),
                unit: QuantityUnit::KilogramPerTonne,
                standard_uncertainty: 0.0,
                maximum_error: 0.5 * (high - low),
            }),
        )
    }

    /// Imports a replay-validated pilot batch and links its limestone
    /// reading as pilot evidence (after the prospective pilot prediction).
    pub fn record_pilot(
        &mut self,
        notebook: &mut Notebook,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        let (claim, prediction, baseline) = self.state.pilot_prerequisites()?;
        let id = self.state.next_evidence(notebook)?;
        let record = metadata.id;
        let datum = measurement_reading(source, record, |m| m.instrument == lab::PILOT_LIMESTONE)
            .ok_or_else(|| ResearchError::Missing("pilot reading".into()))?;
        let mut next = notebook.clone();
        next.insert_preheater_pilot(source, metadata)?;
        next.link_evidence(
            claim,
            Evidence {
                id,
                source: datum,
                stance: Stance::Supports,
                rationale: crate::saved::RATIONALE_PREHEATER_PILOT.into(),
                role: EvidenceRole::Pilot {
                    prediction,
                    baseline,
                },
            },
        )?;
        *notebook = next;
        Ok(record)
    }

    /// A pilot batch kept as a record only (no claim needed): it feeds
    /// `predict_limestone`.
    pub fn record_pilot_run(
        &mut self,
        notebook: &mut Notebook,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        notebook.insert_preheater_pilot(source, metadata)
    }

    pub fn assessment(&self, notebook: &Notebook) -> Result<ClaimAssessment, ResearchError> {
        notebook.assess_claim(self.state.claim()?)
    }
}
