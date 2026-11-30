//! CH1c-1: the sulfuric-acid study on the application's shared M4 notebook.
//!
//! * Laboratory records (bell jar, precipitate check, titration), pilot
//!   records (one day of the lead chamber) and absorber tests are imported
//!   only after a complete `Lab::replay`. The notebook keeps the player's
//!   operations and readings; the backend truth never enters it.
//! * [`SulfuricStudy`] runs the same claim workflow as R1 (shared
//!   `StudyState`): baseline -> prospective prediction -> validation with a
//!   control -> independent reproduction -> prospective pilot prediction ->
//!   pilot record. The stage rules are the notebook's (`assess_claim`).
//! * [`Notebook::predict_lead_chamber`] estimates "硫酸になる割合" and
//!   "硝石の消費" for pilot or plant conditions from the player's pilot
//!   records only (R2 rule): exact measured points or one-axis interpolation,
//!   never the true model.
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, ObservationKind, Operation, Unit,
    sulfuric_acid::{
        self as acid, AbsorberDesign, LeadChamberPilotConditions, NitrousTestConditions,
    },
};
use serde::{Deserialize, Serialize};

use crate::{evidence::Observable, measured_estimate, study::StudyState, *};

/// The bell-jar settings of a laboratory record (SI units, as recorded).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordedBellJar {
    pub sulfur_kg: f64,
    pub nitre_kg: f64,
    pub water_kg: f64,
    pub seconds: f64,
    pub temperature_k: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) enum SulfuricRun {
    BellJar(RecordedBellJar),
    Pilot(LeadChamberPilotConditions),
    Absorber(NitrousTestConditions),
    /// CH1b: one day of a lead-chamber works (pilot-basis conditions and the
    /// works' sulfur rating).
    Factory {
        conditions: LeadChamberPilotConditions,
        sulfur_kg_per_day: f64,
    },
}

/// CH1b: the readings of a lead-chamber works day the host imports (R1's
/// factory rule: actual production days only, never a quote).
pub const FACTORY_CONVERSION: &str = "factory-lead-chamber-conversion";
pub const FACTORY_NITRE: &str = "factory-lead-chamber-nitre";

/// Same absorber test tower (internals and temperature; the blank flag is
/// the test gas, not the tower).
pub fn same_tower(a: &NitrousTestConditions, b: &NitrousTestConditions) -> bool {
    a.contactor == b.contactor && a.stages == b.stages && a.temperature_k == b.temperature_k
}

fn lab_error(e: impl std::fmt::Display) -> ResearchError {
    ResearchError::Invalid(e.to_string())
}

fn recorded_run(steps: &[PlayerOperation]) -> Result<SulfuricRun, ResearchError> {
    let mut runs = Vec::new();
    for op in steps {
        match op {
            PlayerOperation::BurnInBellJar {
                sulfur_kg,
                nitre_kg,
                water_kg,
                seconds,
                temperature_k,
                ..
            } => runs.push(SulfuricRun::BellJar(RecordedBellJar {
                sulfur_kg: *sulfur_kg,
                nitre_kg: *nitre_kg,
                water_kg: *water_kg,
                seconds: *seconds,
                temperature_k: *temperature_k,
            })),
            PlayerOperation::RunLeadChamberPilot { conditions } => {
                runs.push(SulfuricRun::Pilot(*conditions))
            }
            PlayerOperation::TestNitrousAbsorber { conditions } => {
                runs.push(SulfuricRun::Absorber(*conditions))
            }
            PlayerOperation::RecordLeadChamberFactory {
                conditions,
                sulfur_kg_per_day,
            } => runs.push(SulfuricRun::Factory {
                conditions: *conditions,
                sulfur_kg_per_day: *sulfur_kg_per_day,
            }),
            _ => {}
        }
    }
    require(
        runs.len() == 1,
        "a sulfuric-acid record holds exactly one burn, pilot day or absorber test",
    )?;
    let run = runs.remove(0);
    if !matches!(run, SulfuricRun::BellJar(_)) {
        require(steps.len() == 1, "a plant record holds one operation")?;
    }
    Ok(run)
}

/// Readings of one pilot record: (conversion, nitre per 100 S), calibrated.
/// CH1b: a works day's readings count the same way.
fn pilot_readings(record: &NotebookRecord) -> Option<(Quantity, Quantity)> {
    let find = |instruments: [&str; 2]| {
        record
            .steps
            .iter()
            .flat_map(|s| &s.report.measurements)
            .find(|m| {
                instruments.contains(&m.instrument.as_str())
                    && m.unit == Unit::Fraction
                    && m.calibration == Calibration::Calibrated
                    && m.value.is_finite()
                    && m.maximum_error > 0.0
            })
            .map(Quantity::from)
    };
    find([acid::PILOT_CONVERSION, FACTORY_CONVERSION]).zip(find([acid::PILOT_NITRE, FACTORY_NITRE]))
}

/// One pilot record's (record, conversion, nitre per 100 S) readings.
type PilotReading = (RecordId, Quantity, Quantity);

/// Recorded pilot or plant conditions, scale-free (CH1c-2 also uses this).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadChamberQuery {
    pub source: acid::SulfurSource,
    pub air_ratio: f64,
    pub nitre_per_100_sulfur: f64,
    /// Chamber volume per kg sulfur per day (m3 / (kg/day)).
    pub chamber_m3_per_kg_sulfur_per_day: f64,
    pub chamber_temperature_k: f64,
    pub steam_ratio: f64,
    pub glover: bool,
    pub absorber: Option<AbsorberDesign>,
}

impl LeadChamberQuery {
    pub fn pilot(c: &LeadChamberPilotConditions) -> Self {
        Self::plant(c, acid::PILOT_SULFUR_KG_PER_DAY)
    }
    /// A plant of `sulfur_kg_per_day` with the same per-kg conditions;
    /// `c.chamber_volume_m3` is the plant's chamber volume.
    pub fn plant(c: &LeadChamberPilotConditions, sulfur_kg_per_day: f64) -> Self {
        Self {
            source: c.source,
            air_ratio: c.air_ratio,
            nitre_per_100_sulfur: c.nitre_per_100_sulfur,
            chamber_m3_per_kg_sulfur_per_day: c.chamber_volume_m3 / sulfur_kg_per_day,
            chamber_temperature_k: c.chamber_temperature_k,
            steam_ratio: c.steam_ratio,
            glover: c.glover,
            absorber: c.absorber,
        }
    }
    fn coordinates(&self) -> Vec<f64> {
        vec![
            self.air_ratio,
            self.nitre_per_100_sulfur,
            self.chamber_m3_per_kg_sulfur_per_day,
            self.chamber_temperature_k,
            self.steam_ratio,
        ]
    }
    fn same_hardware(&self, other: &Self) -> bool {
        self.source == other.source
            && self.glover == other.glover
            && self.absorber == other.absorber
    }
    fn valid(&self) -> bool {
        self.coordinates()
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0)
            && self.chamber_m3_per_kg_sulfur_per_day > 0.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LeadChamberPrediction {
    /// No pilot record at all: 「この条件で硫酸になる割合は、まだ測っていません。」
    Unmeasured,
    /// Records exist, but none is the same point or brackets it on one axis.
    Unsupported,
    Estimate {
        /// "硫酸になる割合" (fraction of the sulfur fed).
        conversion: f64,
        conversion_standard_uncertainty: f64,
        conversion_maximum_error: f64,
        /// "硝石の消費" (kg NaNO3 per 100 kg sulfur).
        nitre_per_100_sulfur: f64,
        nitre_standard_uncertainty: f64,
        records: Vec<RecordId>,
    },
}

impl Notebook {
    fn insert_sulfuric(
        &mut self,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
        expected: fn(&SulfuricRun) -> bool,
    ) -> Result<RecordId, ResearchError> {
        Lab::replay(source).map_err(lab_error)?;
        let record = NotebookRecord::from_lab(source, metadata)?;
        let run = recorded_run(record.procedure.operations())?;
        require(expected(&run), "unexpected sulfuric-acid record kind")?;
        let id = record.metadata.id;
        let mut next = self.clone();
        next.insert_record(record)?;
        next.sulfuric_runs_mut().insert(id, run);
        next.validate_sulfuric_runs()?;
        *self = next;
        Ok(id)
    }

    /// A replay-validated bench record (bell jar and its analyses).
    pub fn insert_sulfuric_lab(
        &mut self,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        self.insert_sulfuric(source, metadata, |r| matches!(r, SulfuricRun::BellJar(_)))
    }

    /// A replay-validated pilot day (`chemifacta_lab::sulfuric_acid::run_pilot`).
    pub fn insert_sulfuric_pilot(
        &mut self,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        self.insert_sulfuric(source, metadata, |r| matches!(r, SulfuricRun::Pilot(_)))
    }

    /// A replay-validated absorber test.
    pub fn insert_nitrous_test(
        &mut self,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        self.insert_sulfuric(source, metadata, |r| matches!(r, SulfuricRun::Absorber(_)))
    }

    pub fn sulfuric_bell_jar(&self, record: RecordId) -> Option<RecordedBellJar> {
        match self.sulfuric_runs().get(&record)? {
            SulfuricRun::BellJar(b) => Some(*b),
            _ => None,
        }
    }
    pub fn sulfuric_pilot_conditions(
        &self,
        record: RecordId,
    ) -> Option<&LeadChamberPilotConditions> {
        match self.sulfuric_runs().get(&record)? {
            SulfuricRun::Pilot(c) => Some(c),
            _ => None,
        }
    }
    pub fn nitrous_test_conditions(&self, record: RecordId) -> Option<&NitrousTestConditions> {
        match self.sulfuric_runs().get(&record)? {
            SulfuricRun::Absorber(c) => Some(c),
            _ => None,
        }
    }

    /// Recorded pilot bases (record, query), for screens that list them.
    /// CH1b: works days imported by the host are bases too (their pilot-basis
    /// conditions are scale-free like the pilot's).
    pub fn lead_chamber_records(&self) -> Vec<(RecordId, LeadChamberQuery)> {
        self.sulfuric_runs()
            .iter()
            .filter_map(|(id, run)| match run {
                SulfuricRun::Pilot(c) | SulfuricRun::Factory { conditions: c, .. } => {
                    Some((*id, LeadChamberQuery::pilot(c)))
                }
                _ => None,
            })
            .collect()
    }
    /// CH1b: the works (pilot-basis conditions, sulfur rating) of a recorded
    /// works day.
    pub fn lead_chamber_factory(
        &self,
        record: RecordId,
    ) -> Option<(&LeadChamberPilotConditions, f64)> {
        match self.sulfuric_runs().get(&record)? {
            SulfuricRun::Factory {
                conditions,
                sulfur_kg_per_day,
            } => Some((conditions, *sulfur_kg_per_day)),
            _ => None,
        }
    }
    /// CH1b (CH1c1.md §11, R1's `insert_recovery_factory`): one actual day of
    /// a lead-chamber works, read by the host's calibrated instruments
    /// (「硫酸になった割合」 and the nitre per 100 sulfur, fractions). It is a
    /// basis of `predict_lead_chamber` like a pilot record; it is never pilot
    /// evidence of a claim. The host must never import a quote or a day the
    /// works did not produce.
    pub fn insert_lead_chamber_factory(
        &mut self,
        conditions: LeadChamberPilotConditions,
        sulfur_kg_per_day: f64,
        conversion: chemifacta_lab::Measurement,
        nitre: chemifacta_lab::Measurement,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        conditions.validate().map_err(lab_error)?;
        require(
            sulfur_kg_per_day.is_finite() && sulfur_kg_per_day > 0.0,
            "works sulfur rating",
        )?;
        for (m, instrument) in [(&conversion, FACTORY_CONVERSION), (&nitre, FACTORY_NITRE)] {
            require(
                m.instrument == instrument
                    && m.unit == Unit::Fraction
                    && m.calibration == Calibration::Calibrated
                    && m.value.is_finite()
                    && m.value >= 0.0
                    && m.maximum_error > 0.0,
                "a works day needs calibrated uncertain readings",
            )?;
        }
        let id = metadata.id;
        let record = NotebookRecord::from_player_steps(
            metadata,
            vec![NotebookStep {
                operation: PlayerOperation::RecordLeadChamberFactory {
                    conditions,
                    sulfur_kg_per_day,
                },
                report: chemifacta_lab::PlayerReport {
                    time_s: conversion.time_s,
                    measurements: vec![conversion, nitre],
                    indicator: None,
                    observations: vec![],
                    notices: vec![],
                },
            }],
        )?;
        let mut next = self.clone();
        next.insert_record(record)?;
        next.sulfuric_runs_mut().insert(
            id,
            SulfuricRun::Factory {
                conditions,
                sulfur_kg_per_day,
            },
        );
        next.validate_sulfuric_runs()?;
        *self = next;
        Ok(id)
    }

    pub(crate) fn validate_sulfuric_runs(&self) -> Result<(), ResearchError> {
        for (id, run) in self.sulfuric_runs() {
            let record = self
                .record(*id)
                .ok_or_else(|| ResearchError::Missing("sulfuric-acid record".into()))?;
            require(
                !self.recovery_runs().contains_key(id),
                "record belongs to two studies",
            )?;
            require(
                recorded_run(record.procedure.operations())? == *run,
                "sulfuric-acid sidecar disagrees with the recorded operation",
            )?;
            if let SulfuricRun::Pilot(c) | SulfuricRun::Factory { conditions: c, .. } = run {
                c.validate().map_err(lab_error)?;
            }
        }
        Ok(())
    }

    /// Knowledge-only estimate for pilot or plant conditions. Source, towers
    /// and tower internals must match a recorded pilot; the five operating
    /// coordinates are matched exactly or interpolated along one axis.
    pub fn predict_lead_chamber(&self, query: &LeadChamberQuery) -> LeadChamberPrediction {
        use LeadChamberPrediction as P;
        if !query.valid() {
            return P::Unsupported;
        }
        let mut any = false;
        let mut groups: Vec<(LeadChamberQuery, Vec<PilotReading>)> = Vec::new();
        for (id, basis) in self.lead_chamber_records() {
            let Some(record) = self.record(id) else {
                continue;
            };
            let Some((conversion, nitre)) = pilot_readings(record) else {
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
            // Re-imported readings of one run do not gain precision.
            if group.iter().all(|(previous, _, _)| {
                self.record(*previous)
                    .is_some_and(|p| record.independent_of(p))
            }) {
                group.push((id, conversion, nitre));
            }
        }
        if !any {
            return P::Unmeasured;
        }
        let points = |pick: fn(&PilotReading) -> Quantity| {
            groups
                .iter()
                .map(|(q, readings)| {
                    measured_estimate::aggregate(
                        q.coordinates(),
                        readings.iter().map(|r| (r.0, pick(r))).collect(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let target = query.coordinates();
        let conversion = measured_estimate::estimate(&points(|r| r.1), &target);
        let nitre = measured_estimate::estimate(&points(|r| r.2), &target);
        match (conversion, nitre) {
            (Some(c), Some(n)) => P::Estimate {
                conversion: c.value.clamp(0.0, 1.0),
                conversion_standard_uncertainty: c.standard_uncertainty,
                conversion_maximum_error: c.maximum_error,
                nitre_per_100_sulfur: n.value * 100.0,
                nitre_standard_uncertainty: n.standard_uncertainty * 100.0,
                records: c.records,
            },
            _ => P::Unsupported,
        }
    }

    pub(crate) fn sulfuric_pilot_record_limits(
        &self,
        evidence: &Evidence,
        baseline: &Evidence,
        limits: &mut Vec<EvidenceLimitation>,
    ) -> Result<(), ResearchError> {
        use EvidenceLimitation as L;
        // CH1c-2: a claim on the absorber test is checked at the pilot by the
        // pilot's own absorber recovery (from its inlet and exit readings).
        let absorber_claim = self.is_absorber_baseline(baseline)?;
        let expected = if absorber_claim {
            acid::PILOT_NOX_RECOVERY
        } else {
            acid::PILOT_CONVERSION
        };
        let is_reading = matches!(self.observable(evidence.source)?,
            Observable::Measurement(m) if m.instrument == expected);
        let pilot = self.sulfuric_pilot_conditions(evidence.source.record);
        if pilot.is_none() || !is_reading {
            limits.push(L::PilotRecordRequired);
        }
        let same = if absorber_claim {
            // The same internals as the test tower (the pilot's absorber
            // runs at its own gas and acid).
            pilot
                .and_then(|p| p.absorber)
                .zip(self.nitrous_test_conditions(baseline.source.record))
                .is_some_and(|(a, t)| {
                    a.contactor == t.contactor
                        && (matches!(
                            a.contactor,
                            chemifacta_lab::sulfuric_acid::ContactorDesign::Packed { .. }
                        ) || a.stages == t.stages)
                })
        } else {
            // The claim is about burning with nitre: the pilot must be run
            // the same way (with or without nitre) as the laboratory baseline.
            pilot
                .zip(self.sulfuric_bell_jar(baseline.source.record))
                .is_some_and(|(p, b)| (p.nitre_per_100_sulfur > 0.0) == (b.nitre_kg > 0.0))
        };
        if !same {
            limits.push(L::ConditionsDiffer);
        }
        Ok(())
    }

    /// The claim's laboratory baseline is an absorber test's recovery.
    fn is_absorber_baseline(&self, baseline: &Evidence) -> Result<bool, ResearchError> {
        Ok(matches!(self.observable(baseline.source)?,
            Observable::Measurement(m) if m.instrument == acid::ABSORBER_RECOVERY))
    }

    pub(crate) fn sulfuric_pilot_comparison_limits(
        &self,
        evidence: &Evidence,
        baseline: &Evidence,
        limits: &mut Vec<EvidenceLimitation>,
    ) -> Result<(), ResearchError> {
        use EvidenceLimitation as L;
        // A closed bell jar and a flow chamber differ: the pilot is compared
        // with its own prospective prediction, not with the jar's value.
        match (
            self.observable(evidence.source)?,
            self.observable(baseline.source)?,
        ) {
            (Observable::Measurement(pilot), Observable::Measurement(measured)) => {
                if pilot.unit != Unit::Fraction || measured.unit != Unit::Fraction {
                    limits.push(L::UnitMismatch);
                }
                let laboratory = if pilot.instrument == acid::PILOT_NOX_RECOVERY {
                    acid::ABSORBER_RECOVERY
                } else {
                    acid::ANALYSIS
                };
                if measured.instrument != laboratory {
                    limits.push(L::ObservableMismatch);
                }
                if pilot.calibration != Calibration::Calibrated
                    || measured.calibration != Calibration::Calibrated
                {
                    limits.push(L::UncalibratedMeasurement);
                }
            }
            _ => limits.push(L::QuantitativeComparisonRequired),
        }
        Ok(())
    }
}

fn reading_in(
    source: &ExperimentRecord,
    id: RecordId,
    find: impl Fn(usize, &chemifacta_lab::RecordedStep) -> Option<DatumRef>,
) -> Option<EvidenceRef> {
    source.steps.iter().enumerate().rev().find_map(|(step, s)| {
        find(step, s).map(|datum| EvidenceRef {
            record: id,
            step,
            datum,
        })
    })
}

fn measurement_reading(
    source: &ExperimentRecord,
    id: RecordId,
    instrument: &str,
) -> Option<EvidenceRef> {
    reading_in(source, id, |_, s| {
        s.result
            .measurements
            .iter()
            .position(|m| m.instrument == instrument)
            .map(DatumRef::Measurement)
    })
}

fn precipitate_reading(source: &ExperimentRecord, id: RecordId) -> Option<EvidenceRef> {
    reading_in(source, id, |_, s| {
        if !matches!(s.operation, Operation::TestSulfatePrecipitate { .. }) {
            return None;
        }
        s.result
            .observations
            .iter()
            .position(|o| {
                matches!(
                    o.kind,
                    ObservationKind::PrecipitateDissolvedInAcid
                        | ObservationKind::PrecipitateRemainedInAcid
                )
            })
            .map(DatumRef::Observation)
    })
}

/// Serializable IDs only, on the shared notebook (R1 pattern). Every
/// mutation commits atomically.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct SulfuricStudy {
    state: StudyState,
}

impl SulfuricStudy {
    pub fn validate_state(&self, notebook: &Notebook) -> Result<(), ResearchError> {
        notebook.validate()?;
        for (id, source) in &self.state.readings {
            require(
                *id == source.record && notebook.sulfuric_runs().contains_key(id),
                "invalid sulfuric-acid sidecar record",
            )?;
            let ok = match notebook.observable(*source)? {
                Observable::Measurement(m) => {
                    m.unit == Unit::Fraction
                        && [
                            acid::ANALYSIS,
                            acid::ABSORBER_RECOVERY,
                            acid::ABSORBER_INLET,
                        ]
                        .contains(&m.instrument.as_str())
                }
                Observable::Observation(kind) => matches!(
                    kind,
                    ObservationKind::PrecipitateDissolvedInAcid
                        | ObservationKind::PrecipitateRemainedInAcid
                ),
                _ => false,
            };
            require(ok, "invalid sulfuric-acid reading association")?;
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

    /// A bench record. The reading is the calculated fraction if the player
    /// calculated it, otherwise the precipitate outcome. A control (e.g.
    /// sulfur burnt without nitre) is read by its precipitate outcome.
    pub fn record_lab(
        &mut self,
        notebook: &mut Notebook,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
        control: bool,
    ) -> Result<RecordId, ResearchError> {
        let id = metadata.id;
        let reading = if control {
            precipitate_reading(source, id)
        } else {
            measurement_reading(source, id, acid::ANALYSIS)
                .or_else(|| precipitate_reading(source, id))
        }
        .ok_or_else(|| ResearchError::Missing("an observed result to record".into()))?;
        let mut next = notebook.clone();
        next.insert_sulfuric_lab(source, metadata)?;
        *notebook = next;
        self.state.remember(id, reading, control);
        Ok(id)
    }

    /// An absorber test. A blank test gas is the control (inlet reading
    /// compatible with zero); otherwise the reading is the derived recovery.
    pub fn record_absorber_test(
        &mut self,
        notebook: &mut Notebook,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        let id = metadata.id;
        let blank = source.steps.iter().any(|s| {
            matches!(&s.operation, Operation::TestNitrousAbsorber { conditions } if conditions.blank)
        });
        let reading = if blank {
            let reading = measurement_reading(source, id, acid::ABSORBER_INLET)
                .ok_or_else(|| ResearchError::Missing("inlet reading".into()))?;
            let DatumRef::Measurement(index) = reading.datum else {
                return Err(ResearchError::Invalid("blank requires a reading".into()));
            };
            let m = &source.steps[reading.step].result.measurements[index];
            require(
                m.value.abs() <= m.maximum_error && m.calibration == Calibration::Calibrated,
                "control reading is not a calibrated blank",
            )?;
            reading
        } else {
            measurement_reading(source, id, acid::ABSORBER_RECOVERY)
                .ok_or_else(|| ResearchError::Missing("recovery from the readings".into()))?
        };
        let mut next = notebook.clone();
        next.insert_nitrous_test(source, metadata)?;
        *notebook = next;
        self.state.remember(id, reading, blank);
        Ok(id)
    }

    pub fn add_claim(
        &mut self,
        notebook: &mut Notebook,
        statement: String,
    ) -> Result<ClaimId, ResearchError> {
        let record = self.state.latest.ok_or_else(|| {
            ResearchError::Missing("record a laboratory result before the claim".into())
        })?;
        let rationale = match notebook.observable(self.state.reading(record)?)? {
            Observable::Measurement(m) if m.instrument == acid::ABSORBER_RECOVERY => {
                crate::saved::RATIONALE_NITROUS_ABSORBER
            }
            Observable::Measurement(_) => crate::saved::RATIONALE_BELL_JAR,
            _ => crate::saved::RATIONALE_PRECIPITATE,
        };
        self.state.add_claim(notebook, statement, rationale)
    }

    /// The prospective prediction of the next measured fraction (bench
    /// analysis, absorber recovery or pilot conversion): [low, high].
    pub fn predict(
        &mut self,
        notebook: &mut Notebook,
        low: f64,
        high: f64,
    ) -> Result<PredictionId, ResearchError> {
        require(
            low.is_finite() && high.is_finite() && 0.0 <= low && low <= high && high <= 1.0,
            "invalid fraction prediction interval",
        )?;
        let claim = self.state.claim()?;
        let baseline = self
            .state
            .baseline
            .and_then(|b| {
                notebook
                    .claim(claim)?
                    .evidence()
                    .find(|e| e.id == b)
                    .map(|e| e.source)
            })
            .ok_or_else(|| ResearchError::Missing("baseline".into()))?;
        let statement = match notebook.observable(baseline)? {
            Observable::Measurement(m) if m.instrument == acid::ABSORBER_RECOVERY => {
                crate::saved::PREDICTION_RECOVERY
            }
            Observable::Measurement(_) => crate::saved::PREDICTION_SULFATE,
            _ => {
                return Err(ResearchError::Invalid(
                    "a quantitative prediction needs a measured baseline".into(),
                ));
            }
        };
        self.state.register_prediction(
            notebook,
            statement.into(),
            ExpectedOutcome::Measurement(Quantity {
                value: 0.5 * (low + high),
                unit: QuantityUnit::Fraction,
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
                        // Without nitre the barium precipitate is sulfite:
                        // it dissolves in dilute hydrochloric acid.
                        _ => ExpectedOutcome::Observation(
                            ObservationKind::PrecipitateDissolvedInAcid,
                        ),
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

    /// 「観察・測定」: the precipitate outcome of a recorded bench experiment,
    /// linked as related evidence (it does not promote the claim by itself).
    pub fn link_precipitate(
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
            .rev()
            .find_map(|(step, s)| {
                if !matches!(s.operation, PlayerOperation::TestSulfatePrecipitate { .. }) {
                    return None;
                }
                s.report
                    .observations
                    .iter()
                    .position(|o| {
                        matches!(
                            o.kind,
                            ObservationKind::PrecipitateDissolvedInAcid
                                | ObservationKind::PrecipitateRemainedInAcid
                        )
                    })
                    .map(|index| EvidenceRef {
                        record,
                        step,
                        datum: DatumRef::Observation(index),
                    })
            })
            .ok_or_else(|| ResearchError::Missing("precipitate check".into()))?;
        let id = self.state.next_evidence(notebook)?;
        notebook.link_evidence(
            claim,
            Evidence {
                id,
                source,
                stance: Stance::Related,
                rationale: crate::saved::RATIONALE_PRECIPITATE.into(),
                role: EvidenceRole::Observation,
            },
        )
    }

    /// Imports a replay-validated pilot day and links its measured
    /// conversion as pilot evidence (after the prospective pilot prediction).
    pub fn record_pilot(
        &mut self,
        notebook: &mut Notebook,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        let (claim, prediction, baseline) = self.state.pilot_prerequisites()?;
        let id = self.state.next_evidence(notebook)?;
        let record = metadata.id;
        // CH1c-2: an absorber claim reads the pilot's absorber recovery.
        let base = notebook
            .claim(claim)
            .and_then(|c| c.evidence().find(|e| e.id == baseline))
            .map(|e| e.source)
            .ok_or_else(|| ResearchError::Missing("baseline".into()))?;
        let instrument = match notebook.observable(base)? {
            Observable::Measurement(m) if m.instrument == acid::ABSORBER_RECOVERY => {
                acid::PILOT_NOX_RECOVERY
            }
            _ => acid::PILOT_CONVERSION,
        };
        let datum = measurement_reading(source, record, instrument)
            .ok_or_else(|| ResearchError::Missing("pilot reading".into()))?;
        let mut next = notebook.clone();
        next.insert_sulfuric_pilot(source, metadata)?;
        next.link_evidence(
            claim,
            Evidence {
                id,
                source: datum,
                stance: Stance::Supports,
                rationale: crate::saved::RATIONALE_LEAD_CHAMBER_PILOT.into(),
                role: EvidenceRole::Pilot {
                    prediction,
                    baseline,
                },
            },
        )?;
        *notebook = next;
        Ok(record)
    }

    /// A pilot day kept in the notebook as a record only (no claim needed):
    /// it feeds `predict_lead_chamber`.
    pub fn record_pilot_run(
        &mut self,
        notebook: &mut Notebook,
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        notebook.insert_sulfuric_pilot(source, metadata)
    }

    pub fn assessment(&self, notebook: &Notebook) -> Result<ClaimAssessment, ResearchError> {
        notebook.assess_claim(self.state.claim()?)
    }
}
