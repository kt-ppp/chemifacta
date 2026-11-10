//! Knowledge-only estimates shared by R2 (recovery) and CH1c-1 (lead
//! chamber): the player's measured points, aggregated per operating point,
//! and either an exact measured point or a conservative one-axis linear
//! interpolation between two measured points. No physical model is called
//! and nothing is extrapolated. The hardware match (format, scale, feed) is
//! the caller's: every point passed here must already share it.
use crate::{Quantity, RecordId};

pub(crate) struct MeasuredPoint {
    pub coordinates: Vec<f64>,
    pub value: f64,
    pub uncertainty: f64,
    pub bound: f64,
    pub records: Vec<RecordId>,
}

pub(crate) struct Estimate {
    pub value: f64,
    pub standard_uncertainty: f64,
    /// Conservative comparison allowance, not a confidence interval.
    pub maximum_error: f64,
    pub records: Vec<RecordId>,
}

pub(crate) fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-10 * a.abs().max(b.abs()).max(1.0)
}

pub(crate) fn same_coordinates(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(*a, *b))
}

/// Mean of independent readings at one point. Averaging does not remove an
/// instrument's systematic/quantization bound.
pub(crate) fn aggregate(
    coordinates: Vec<f64>,
    readings: Vec<(RecordId, Quantity)>,
) -> MeasuredPoint {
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
    let bound = readings
        .iter()
        .map(|(_, q)| q.maximum_error + (q.value - value).abs())
        .fold(uncertainty, f64::max);
    MeasuredPoint {
        coordinates,
        value,
        uncertainty,
        bound,
        records: readings.into_iter().map(|(id, _)| id).collect(),
    }
}

/// Exact measured point, or the tightest one-axis interpolation whose two
/// ends differ only on that axis and bracket the target. A bounding box is
/// deliberately insufficient: an unmeasured corner gets None.
pub(crate) fn estimate(points: &[MeasuredPoint], target: &[f64]) -> Option<Estimate> {
    if let Some(point) = points
        .iter()
        .find(|p| same_coordinates(&p.coordinates, target))
    {
        return Some(Estimate {
            value: point.value,
            standard_uncertainty: point.uncertainty,
            maximum_error: point.bound,
            records: point.records.clone(),
        });
    }
    let mut best: Option<(f64, Estimate)> = None;
    for (i, left) in points.iter().enumerate() {
        let a = &left.coordinates;
        for right in &points[i + 1..] {
            let b = &right.coordinates;
            if a.len() != target.len() || b.len() != target.len() {
                continue;
            }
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
            let candidate = Estimate {
                value,
                standard_uncertainty: u,
                maximum_error: bound.max(u),
                records,
            };
            if best.as_ref().is_none_or(|(previous, _)| bound < *previous) {
                best = Some((bound, candidate));
            }
        }
    }
    best.map(|(_, e)| e)
}
