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

struct Point {
    conditions: RecoveryConditions,
    value: f64,
    uncertainty: f64,
    bound: f64,
    records: Vec<RecordId>,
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
            .map(|(conditions, readings)| aggregate(conditions, readings))
            .collect();
        if let Some(point) = points
            .iter()
            .find(|p| same_point(&p.conditions, &query.conditions, query.scope))
        {
            return estimate(
                point.value,
                point.uncertainty,
                point.bound,
                point.records.clone(),
            );
        }
        let target = coordinates(&query.conditions, query.scope);
        let mut best: Option<(f64, RecoveryPrediction)> = None;
        for (i, left) in points.iter().enumerate() {
            let a = coordinates(&left.conditions, query.scope);
            for right in &points[i + 1..] {
                let b = coordinates(&right.conditions, query.scope);
                let differences: Vec<_> = (0..a.len()).filter(|&d| !close(a[d], b[d])).collect();
                if differences.len() != 1 {
                    continue;
                }
                let axis = differences[0];
                if (0..a.len()).any(|d| d != axis && !close(a[d], target[d])) {
                    continue;
                }
                let weight = (target[axis] - a[axis]) / (b[axis] - a[axis]);
                if !(0.0..=1.0).contains(&weight) {
                    continue;
                }
                let value = (1.0 - weight) * left.value + weight * right.value;
                // Unmeasured curvature is unresolved. Retain a local allowance
                // largest at the midpoint and zero at the measured endpoints.
                let interpolation = weight * (1.0 - weight) * (right.value - left.value).abs();
                let u = ((1.0 - weight) * left.uncertainty)
                    .hypot(weight * right.uncertainty)
                    .hypot(interpolation);
                let bound = (1.0 - weight) * left.bound + weight * right.bound + interpolation;
                let mut records = left.records.clone();
                records.extend(&right.records);
                records.sort();
                let candidate = estimate(value, u, bound.max(u), records);
                if best.as_ref().is_none_or(|(previous, _)| bound < *previous) {
                    best = Some((bound, candidate));
                }
            }
        }
        best.map(|(_, p)| p).unwrap_or(P::Unsupported)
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

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-10 * a.abs().max(b.abs()).max(1.0)
}
fn is_zero(value: &f64) -> bool {
    *value == 0.0
}
fn same_hardware(
    a: &RecoveryConditions,
    b: &RecoveryConditions,
    scope: RecoveryPredictionScope,
) -> bool {
    a.contactor == b.contactor
        && a.stages == b.stages
        && a.stage_efficiency == b.stage_efficiency
        && (scope == RecoveryPredictionScope::Stripping
            || (a.absorber.contactor == b.absorber.contactor
                && a.absorber.stages == b.absorber.stages
                && a.absorber.stage_efficiency == b.absorber.stage_efficiency))
}
fn coordinates(c: &RecoveryConditions, scope: RecoveryPredictionScope) -> Vec<f64> {
    let mut values = vec![
        c.lime_stoichiometric_ratio,
        c.temperature_k,
        c.steam_ratio_kg_per_kg_water,
        c.contact_time_s,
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
fn aggregate(conditions: RecoveryConditions, readings: Vec<(RecordId, Quantity)>) -> Point {
    let count = readings.len() as f64;
    let value = readings.iter().map(|(_, q)| q.value / count).sum::<f64>();
    let instrument_u = readings
        .iter()
        .map(|(_, q)| (q.standard_uncertainty / count).powi(2))
        .sum::<f64>()
        .sqrt();
    let spread_u = if count > 1.0 {
        (readings
            .iter()
            .map(|(_, q)| (q.value - value).powi(2))
            .sum::<f64>()
            / (count * (count - 1.0)))
            .sqrt()
    } else {
        0.0
    };
    let uncertainty = instrument_u.hypot(spread_u);
    // Averaging does not remove an instrument's systematic/quantization bound.
    let bound = readings
        .iter()
        .map(|(_, q)| q.maximum_error + (q.value - value).abs())
        .fold(uncertainty, f64::max);
    Point {
        conditions,
        value,
        uncertainty,
        bound,
        records: readings.into_iter().map(|(id, _)| id).collect(),
    }
}
fn estimate(
    fraction: f64,
    standard_uncertainty: f64,
    maximum_error: f64,
    records: Vec<RecordId>,
) -> RecoveryPrediction {
    RecoveryPrediction::Estimate {
        fraction,
        standard_uncertainty,
        maximum_error,
        records,
    }
}
