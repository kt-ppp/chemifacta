//! CER1b-2: the carbonation front of an air-lime mortar in room air
//! (data/lime/lime-carbonation.toml, Oliveira et al. 2021, CC BY 4.0).
//!
//! The measured depths at 10, 21 and 90 days (3 days sealed, then 20 C,
//! RH 60 %, ambient CO2) are joined linearly in the square root of the
//! time in air, through zero at demoulding, and linearly in the specimen
//! size between the measured diameters (clamped at their ends). At 10 days
//! the smaller cylinders carbonated faster (they dried faster); at 21 and
//! 90 days the depths no longer depend on the size. Beyond 87 days in air
//! the front goes on as the square root of time [provisional]. The size of
//! a specimen is twice its geometric maximum depth (a cylinder's diameter).

use std::sync::OnceLock;

use serde::Deserialize;

use super::Error;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    source: String,
    locator: String,
    sealed_days: f64,
    points: Vec<Point>,
    carbonated_share_behind_front: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    age_days: f64,
    diameter_mm: f64,
    depth_mm: f64,
}

/// The series, validated once.
#[derive(Debug, Clone)]
pub struct Carbonation {
    pub source: String,
    pub locator: String,
    pub sealed_days: f64,
    /// (age in days, [(diameter mm, depth mm)] by diameter), by age.
    pub ages: Vec<(f64, Vec<(f64, f64)>)>,
    pub carbonated_share_behind_front: f64,
}

pub const SOURCE: &str = include_str!("../../../../data/lime/lime-carbonation.toml");

pub fn carbonation() -> Result<&'static Carbonation, Error> {
    static C: OnceLock<Result<Carbonation, Error>> = OnceLock::new();
    C.get_or_init(|| {
        let f: File = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let bad = |what: &str| Error::Data(format!("carbonation data: {what}"));
        if f.schema_version != 1 {
            return Err(bad("header"));
        }
        if !super::source_cleared(&f.source)? {
            return Err(bad("source not cleared"));
        }
        let mut ages: Vec<(f64, Vec<(f64, f64)>)> = Vec::new();
        for p in &f.points {
            if !(p.age_days > f.sealed_days && p.diameter_mm > 0.0 && p.depth_mm > 0.0) {
                return Err(bad("point"));
            }
            match ages.iter_mut().find(|(a, _)| *a == p.age_days) {
                Some((_, v)) => v.push((p.diameter_mm, p.depth_mm)),
                None => ages.push((p.age_days, vec![(p.diameter_mm, p.depth_mm)])),
            }
        }
        ages.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, v) in &mut ages {
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            if v.windows(2).any(|w| w[0].0 >= w[1].0) {
                return Err(bad("diameters"));
            }
        }
        if ages.len() < 2 || ages.windows(2).any(|w| w[0].1.is_empty()) {
            return Err(bad("ages"));
        }
        let s = f.carbonated_share_behind_front;
        if !(s.is_finite() && s > 0.0 && s <= 1.0) {
            return Err(bad("share"));
        }
        Ok(Carbonation {
            source: f.source,
            locator: f.locator,
            sealed_days: f.sealed_days,
            ages,
            carbonated_share_behind_front: s,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn interpolate(points: &[(f64, f64)], x: f64) -> f64 {
    let n = points.len();
    if x <= points[0].0 {
        return points[0].1;
    }
    if x >= points[n - 1].0 {
        return points[n - 1].1;
    }
    let i = points.partition_point(|p| p.0 < x);
    let (a, b) = (points[i - 1], points[i]);
    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
}

/// The front after `air_days` in room air for a specimen of `size_mm`:
/// (depth in mm, whether inside the measured ages and sizes).
pub fn front_mm(air_days: f64, size_mm: f64) -> Result<(f64, bool), Error> {
    let c = carbonation()?;
    if !(air_days.is_finite() && air_days >= 0.0 && size_mm.is_finite() && size_mm > 0.0) {
        return Err(Error::Input("front: time and size must be finite"));
    }
    // (sqrt of days in air, depth) nodes for this size.
    let mut nodes = vec![(0.0, 0.0)];
    for (age, by_size) in &c.ages {
        nodes.push(((age - c.sealed_days).sqrt(), interpolate(by_size, size_mm)));
    }
    let u = air_days.sqrt();
    let (last_u, last_d) = nodes[nodes.len() - 1];
    let depth = if u >= last_u {
        last_d * u / last_u
    } else {
        interpolate(&nodes, u)
    };
    // Inside the data: up to the last age, the size between the smallest
    // diameter measured and the largest measured at every age that brackets
    // the time (the 10-day series stops at 86 mm).
    let i = nodes.partition_point(|p| p.0 < u).min(nodes.len() - 1);
    let smallest = c
        .ages
        .iter()
        .map(|(_, v)| v[0].0)
        .fold(f64::INFINITY, f64::min);
    let largest = [i.saturating_sub(1), i]
        .into_iter()
        .filter(|k| *k >= 1)
        .map(|k| {
            let v = &c.ages[k - 1].1;
            v[v.len() - 1].0
        })
        .fold(f64::INFINITY, f64::min);
    let within = u <= last_u && size_mm >= smallest && size_mm <= largest;
    Ok((depth, within))
}
