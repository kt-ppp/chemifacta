use super::{Result, error};
use crate::require;
use chemifacta_lab::{Bench, ModelManifest, Operation, StepResult};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeConfig {
    pub classification: String,
    pub source: String,
    pub prepare_seconds: f64,
    pub cleanup_seconds: f64,
    pub handling_seconds: f64,
    pub analysis_seconds: f64,
    pub filter_setup_seconds: f64,
    pub filter_kg_per_second: f64,
    pub effective_power_w: f64,
    pub drying_confirmation_seconds: f64,
    pub pilot_response_coefficient: f64,
    pub pilot_response_source: String,
}
impl TimeConfig {
    pub fn validate(&self) -> Result<()> {
        require(
            !self.classification.is_empty()
                && !self.source.is_empty()
                && !self.pilot_response_source.is_empty(),
            "time provenance",
        )?;
        for x in [
            self.prepare_seconds,
            self.cleanup_seconds,
            self.handling_seconds,
            self.analysis_seconds,
            self.filter_setup_seconds,
            self.filter_kg_per_second,
            self.effective_power_w,
            self.drying_confirmation_seconds,
            self.pilot_response_coefficient,
        ] {
            require(
                x.is_finite() && x > 0.0 && x <= 31_536_000.0,
                "time parameter bounds",
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeSource {
    pub classification: String,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeBreakdown {
    pub prepare_seconds: f64,
    pub physical_seconds: f64,
    pub analysis_seconds: f64,
    pub handling_seconds: f64,
    pub cleanup_seconds: f64,
    pub startup_seconds: f64,
    pub provenance: Vec<TimeSource>,
}
impl TimeBreakdown {
    pub fn total_seconds(&self) -> f64 {
        self.prepare_seconds
            + self.physical_seconds
            + self.analysis_seconds
            + self.handling_seconds
            + self.cleanup_seconds
            + self.startup_seconds
    }
    pub fn validate(&self) -> Result<()> {
        require(
            [
                self.prepare_seconds,
                self.physical_seconds,
                self.analysis_seconds,
                self.handling_seconds,
                self.cleanup_seconds,
                self.startup_seconds,
            ]
            .iter()
            .all(|x| x.is_finite() && *x >= 0.0)
                && self.total_seconds() <= 31_536_000.0
                && !self.provenance.is_empty()
                && self
                    .provenance
                    .iter()
                    .all(|p| !p.source.is_empty() && !p.classification.is_empty()),
            "work timing/provenance",
        )
    }
}
pub(super) struct OperationTime {
    pub physical_seconds: f64,
    pub handling_seconds: f64,
    pub analysis_seconds: f64,
    pub sources: Vec<TimeSource>,
}
pub(super) fn operation_time(
    op: &Operation,
    before: &Bench,
    manifest: &ModelManifest,
    result: &StepResult,
    c: &TimeConfig,
) -> Result<OperationTime> {
    let mut t = OperationTime {
        physical_seconds: (result.time_s - before.elapsed_s).max(0.0),
        handling_seconds: c.handling_seconds,
        analysis_seconds: 0.0,
        sources: vec![TimeSource {
            classification: c.classification.clone(),
            source: c.source.clone(),
        }],
    };
    if t.physical_seconds > 0.0 {
        t.sources.push(TimeSource {
            classification: "existing_model".into(),
            source: manifest.model_version.clone(),
        });
    }
    match op {
        Operation::Evaporate { .. } | Operation::Dry { .. } => {
            t.physical_seconds += result.heat.external_evaporation_j.max(0.0) / c.effective_power_w;
            t.sources.push(TimeSource{classification:"estimate".into(),source:"LAB heat ledger / provisional effective heater power; excludes mass-transfer limitations".into()});
            if matches!(op, Operation::Dry { .. }) {
                t.physical_seconds += c.drying_confirmation_seconds;
            }
        }
        Operation::SetBath { .. } => {
            t.physical_seconds += result.heat.bath_j.abs() / c.effective_power_w;
            t.sources.push(TimeSource {
                classification: "estimate".into(),
                source: "LAB bath heat / provisional effective power".into(),
            });
        }
        Operation::Filter { from, .. } | Operation::FilterWet { from, .. } => {
            let v = before
                .vessels
                .get(from)
                .ok_or_else(|| error("missing filtration vessel"))?;
            let elements = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
            let mut mass = 0.0;
            for n in &v.inventory {
                mass += n.mol
                    * chemifacta_core::formula::Formula::parse(&n.formula, &elements)
                        .map_err(error)?
                        .molar_mass(&elements)
                        .map_err(error)?
                        .0;
            }
            t.physical_seconds += mass / c.filter_kg_per_second;
            t.handling_seconds += c.filter_setup_seconds;
        }
        Operation::Measure { .. }
        | Operation::FlameTest { .. }
        | Operation::CalculateAmmoniaAmount { .. }
        | Operation::CalculateAmmoniaRecovery { .. }
        | Operation::CalculateSulfateFraction { .. } => t.analysis_seconds += c.analysis_seconds,
        _ => {}
    }
    require(
        t.physical_seconds.is_finite() && t.physical_seconds >= 0.0,
        "operation duration",
    )?;
    Ok(t)
}
pub(super) fn batch_time(
    samples: &[Vec<OperationTime>],
    residence: Option<f64>,
    c: &TimeConfig,
) -> Result<TimeBreakdown> {
    let mut t = TimeBreakdown {
        prepare_seconds: c.prepare_seconds * samples.len() as f64,
        physical_seconds: 0.0,
        analysis_seconds: 0.0,
        handling_seconds: 0.0,
        cleanup_seconds: c.cleanup_seconds * samples.len() as f64,
        startup_seconds: 0.0,
        provenance: Vec::new(),
    };
    for step in 0..samples[0].len() {
        t.physical_seconds += samples
            .iter()
            .map(|s| s[step].physical_seconds)
            .fold(0.0_f64, f64::max);
        for sample in samples {
            t.analysis_seconds += sample[step].analysis_seconds;
            t.handling_seconds += sample[step].handling_seconds;
            for source in &sample[step].sources {
                if !t.provenance.contains(source) {
                    t.provenance.push(source.clone());
                }
            }
        }
    }
    if let Some(r) = residence {
        t.startup_seconds = r * c.pilot_response_coefficient;
        t.provenance.push(TimeSource {
            classification: "estimate".into(),
            source: c.pilot_response_source.clone(),
        });
    }
    t.validate()?;
    Ok(t)
}
