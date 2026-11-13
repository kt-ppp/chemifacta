//! R2 knowledge-only estimates. No physical recovery model is called here.
use crate::{ammonia_recovery::*, *};
use chemifacta_lab::{
    Calibration, Measurement, PlayerReport, Unit, ammonia_recovery::RecoveryConditions,
};
use serde::{Deserialize, Serialize};

pub const FACTORY_RECOVERY: &str = "factory-total-ammonia-recovery";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecoveryPredictionScope {
    Stripping,
    Total,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RecoveryPredictionQuery {
    pub conditions: RecoveryConditions,
    pub scope: RecoveryPredictionScope,
    /// Actual finite batch/campaign basis, not nominal factory capacity.
    pub feed_water_kg: f64,
    pub feed_ammonia_mol_per_kg_water: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RecoveryPrediction {
    Unmeasured,
    Unsupported,
    Estimate {
        fraction: f64,
        standard_uncertainty: f64,
        /// Conservative comparison allowance, not a confidence interval.
        maximum_error: f64,
        records: Vec<RecordId>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct RecoveryFeed {
    pub water_kg: f64,
    pub ammonia_mol_per_kg_water: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ammonia_maximum_error: f64,
}
impl RecoveryFeed {
    pub(crate) fn validate(&self) -> Result<(), ResearchError> {
        require(
            self.water_kg.is_finite()
                && self.water_kg > 0.0
                && self.ammonia_mol_per_kg_water.is_finite()
                && self.ammonia_mol_per_kg_water >= 0.0,
            "invalid observed recovery feed basis",
        )?;
        require(
            self.ammonia_maximum_error.is_finite() && self.ammonia_maximum_error >= 0.0,
            "invalid feed concentration uncertainty",
        )
    }
}

impl Notebook {
    /// Public recorded bases for a UI that does not know an unoperated plant's
    /// hidden mother-liquor composition. The UI must label this recorded basis.
    pub fn recovery_prediction_queries(
        &self,
        scope: RecoveryPredictionScope,
    ) -> Vec<RecoveryPredictionQuery> {
        self.recovery_runs()
            .iter()
            .filter_map(|(id, run)| {
                let feed = run.feed?;
                self.recovery_reading(*id, scope)?;
                Some(RecoveryPredictionQuery {
                    conditions: run.conditions,
                    scope,
                    feed_water_kg: feed.water_kg,
                    feed_ammonia_mol_per_kg_water: feed.ammonia_mol_per_kg_water,
                })
            })
            .collect()
    }

    /// Exact measured point or conservative one-axis linear interpolation.
    /// Stages/packing height, format, feed composition and scale must match.
    /// A bounding box is deliberately insufficient: an unmeasured corner or
    /// a multidimensional extrapolation receives Unsupported.
    pub fn predict_recovery(&self, query: &RecoveryPredictionQuery) -> RecoveryPrediction {
        use RecoveryPrediction as P;
        let feed = RecoveryFeed {
            water_kg: query.feed_water_kg,
            ammonia_mol_per_kg_water: query.feed_ammonia_mol_per_kg_water,
            ammonia_maximum_error: 0.0,
        };
        if feed.validate().is_err() || query.conditions.validate().is_err() {
            return P::Unsupported;
        }
        let mut any = false;
        let mut groups: Vec<(RecoveryConditions, Vec<(RecordId, Quantity)>)> = Vec::new();
        for (id, run) in self.recovery_runs() {
            let Some(reading) = self.recovery_reading(*id, query.scope) else {
                continue;
            };
            any = true;
            let Some(basis) = run.feed else { continue };
            if !close(basis.water_kg, feed.water_kg)
                || (basis.ammonia_mol_per_kg_water - feed.ammonia_mol_per_kg_water).abs()
                    > basis.ammonia_maximum_error + 1e-10
                || !same_hardware(&run.conditions, &query.conditions, query.scope)
            {
                continue;
            }
            let position = groups
                .iter()
                .position(|(c, _)| same_point(c, &run.conditions, query.scope));
            let group = if let Some(position) = position {
                &mut groups[position].1
            } else {
                groups.push((run.conditions, Vec::new()));
                &mut groups.last_mut().expect("inserted group").1
            };
            // Re-imported readings from the same campaign/aliquot do not gain
            // precision by receiving another record ID.
            let current = self.record(*id).expect("recovery run has record");
            if group.iter().all(|(previous, _)| {
                current.independent_of(self.record(*previous).expect("group record"))
            }) {
                group.push((*id, reading));
            }
        }
        if !any {
            return P::Unmeasured;
        }
        let points: Vec<_> = groups
            .into_iter()
            .map(|(conditions, readings)| {
                measured_estimate::aggregate(coordinates(&conditions, query.scope), readings)
            })
            .collect();
        measured_estimate::estimate(&points, &coordinates(&query.conditions, query.scope))
            .map(|e| RecoveryPrediction::Estimate {
                fraction: e.value,
                standard_uncertainty: e.standard_uncertainty,
                maximum_error: e.maximum_error,
                records: e.records,
            })
            .unwrap_or(P::Unsupported)
    }

    /// Host adapter for an actual, measured factory campaign. The host owns
    /// instrument provenance and must never call this with an unoperated quote.
    /// This import cannot promote a scientific claim to IndustrialEstablished.
    pub fn insert_recovery_factory(
        &mut self,
        conditions: RecoveryConditions,
        feed_water_kg: f64,
        feed_ammonia_mol_per_kg_water: f64,
        recovery: Measurement,
        metadata: RecordMetadata,
    ) -> Result<RecordId, ResearchError> {
        conditions
            .validate()
            .map_err(|e| ResearchError::Invalid(e.to_string()))?;
        let feed = RecoveryFeed {
            water_kg: feed_water_kg,
            ammonia_mol_per_kg_water: feed_ammonia_mol_per_kg_water,
            ammonia_maximum_error: 0.0,
        };
        feed.validate()?;
        require(
            recovery.instrument == FACTORY_RECOVERY
                && recovery.unit == Unit::Fraction
                && recovery.calibration == Calibration::Calibrated
                && (0.0..=1.0).contains(&recovery.value)
                && recovery.maximum_error > 0.0,
            "factory requires an actual uncertain calibrated total recovery reading",
        )?;
        let id = metadata.id;
        let record = NotebookRecord::from_player_steps(
            metadata,
            vec![NotebookStep {
                operation: PlayerOperation::RecordAmmoniaFactory {
                    conditions,
                    feed_water_kg,
                    feed_ammonia_mol_per_kg_water,
                },
                report: PlayerReport {
                    time_s: recovery.time_s,
                    measurements: vec![recovery],
                    indicator: None,
                    observations: vec![],
                    notices: vec![],
                },
            }],
        )?;
        self.insert_record(record)?;
        self.recovery_runs_mut().insert(
            id,
            RecoveryRun {
                conditions,
                pilot: None,
                feed: Some(feed),
            },
        );
        Ok(id)
    }

    fn recovery_reading(&self, id: RecordId, scope: RecoveryPredictionScope) -> Option<Quantity> {
        let record = self.record(id)?;
        let run = self.recovery_runs().get(&id)?;
        let factory = record
            .steps
            .iter()
            .any(|s| matches!(s.operation, PlayerOperation::RecordAmmoniaFactory { .. }));
        let total = factory || run.pilot.is_some();
        if total != (scope == RecoveryPredictionScope::Total) {
            return None;
        }
        let instruments: &[&str] = if factory {
            &[FACTORY_RECOVERY]
        } else if total {
            &[chemifacta_lab::ammonia_recovery::PILOT_TOTAL_RECOVERY]
        } else {
            &[
                chemifacta_lab::ammonia_recovery::TOWER_STRIPPING_RECOVERY,
                chemifacta_lab::ammonia_recovery::ANALYSIS,
            ]
        };
        record
            .steps
            .iter()
            .rev()
            .flat_map(|s| s.report.measurements.iter())
            .find(|m| {
                instruments.contains(&m.instrument.as_str())
                    && m.unit == Unit::Fraction
                    && m.calibration == Calibration::Calibrated
                    && (0.0..=1.0).contains(&m.value)
                    && m.maximum_error > 0.0
            })
            .map(Quantity::from)
    }
}

use crate::measured_estimate::{self, close};
fn is_zero(value: &f64) -> bool {
    *value == 0.0
}
fn same_hardware(
    a: &RecoveryConditions,
    b: &RecoveryConditions,
    scope: RecoveryPredictionScope,
) -> bool {
    a.contactor == b.contactor
        && a.lime_stage.particles == b.lime_stage.particles
        && a.lime_stage.flow == b.lime_stage.flow
        && a.lime_stage.tanks == b.lime_stage.tanks
        && a.stages == b.stages
        && a.stage_efficiency == b.stage_efficiency
        && (scope == RecoveryPredictionScope::Stripping
            || (a.absorber.contactor == b.absorber.contactor
                && a.absorber.stages == b.absorber.stages
                && a.absorber.stage_efficiency == b.absorber.stage_efficiency))
}
fn coordinates(c: &RecoveryConditions, scope: RecoveryPredictionScope) -> Vec<f64> {
    // R3c: the pre-heater trays are an operating axis (0 in every record
    // made before R3 and in every standard-sample record).
    let mut values = vec![
        c.lime_stoichiometric_ratio,
        c.temperature_k,
        c.steam_ratio_kg_per_kg_water,
        c.contact_time_s,
        c.lime_stage.solids_mass_fraction,
        c.lime_stage.residence_time_s,
        f64::from(c.preheater_stages),
    ];
    if scope == RecoveryPredictionScope::Total {
        values.extend([
            c.absorber.temperature_k,
            c.absorber.water_ratio_kg_per_kg_feed_water,
        ]);
    }
    values
}
fn same_point(
    a: &RecoveryConditions,
    b: &RecoveryConditions,
    scope: RecoveryPredictionScope,
) -> bool {
    same_hardware(a, b, scope)
        && coordinates(a, scope)
            .iter()
            .zip(coordinates(b, scope))
            .all(|(a, b)| close(*a, b))
}
