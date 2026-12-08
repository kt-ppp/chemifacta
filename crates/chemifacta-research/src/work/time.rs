//! RT1b-1 duration model (RT1a D5). Existing model times come first; the
//! work around them (preparing, handling, reading instruments, filtering,
//! drying checks, cleaning up) is a provisional work model with its source
//! recorded. Every duration comes from the operation and its conditions,
//! never from whether something was researched before (AGENTS.md 3.2).
use super::{Result, error};
use crate::require;
use chemifacta_lab::{Bench, ModelManifest, Operation, Phase, StepResult};
use serde::{Deserialize, Serialize};

/// Provenance classes of a duration component.
pub const EXISTING_MODEL: &str = "existing_model";
pub const ESTIMATE: &str = "estimate";
pub const PROVISIONAL: &str = "provisional";
pub const UNEVALUATED: &str = "unevaluated";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeConfig {
    pub classification: String,
    pub source: String,
    /// Per job (one sample group on one bench): setting out apparatus and
    /// stocks, labelling.
    pub prepare_seconds: f64,
    /// Per job: washing and putting away.
    pub cleanup_seconds: f64,
    /// Per operation and specimen: one manipulation (pour, weigh out, stir,
    /// set a bath or heater, charge an apparatus).
    pub handling_seconds: f64,
    /// Per instrument reading (balance, pH, thermometer, calibration, and
    /// each reading a run or test produces).
    pub reading_seconds: f64,
    /// Per qualitative check (indicator colour, flame, look).
    pub check_seconds: f64,
    /// Per filtration and specimen: folding the paper, setting the funnel.
    pub filter_setup_seconds: f64,
    /// Liquid passing a paper filter (kg/s).
    pub filter_kg_per_second: f64,
    /// Effective heat delivered by a bench burner or bath (W).
    pub effective_power_w: f64,
    /// After a dry: cooling in the desiccator, weighing, one reheat.
    pub drying_confirmation_seconds: f64,
    pub drying_source: String,
    /// Pilot start-up = coefficient x residence time (first-order response).
    pub pilot_response_coefficient: f64,
    pub pilot_response_source: String,
}

impl TimeConfig {
    pub fn validate(&self) -> Result<()> {
        require(
            !self.classification.is_empty()
                && !self.source.is_empty()
                && !self.drying_source.is_empty()
                && !self.pilot_response_source.is_empty(),
            "time provenance",
        )?;
        for x in [
            self.prepare_seconds,
            self.cleanup_seconds,
            self.handling_seconds,
            self.reading_seconds,
            self.check_seconds,
            self.filter_setup_seconds,
            self.filter_kg_per_second,
            self.effective_power_w,
            self.drying_confirmation_seconds,
            self.pilot_response_coefficient,
        ] {
            require(
                x.is_finite() && x > 0.0 && x <= MAXIMUM_SECONDS,
                "time parameter bounds",
            )?;
        }
        Ok(())
    }
}

/// One year: the longest job the queue accepts.
pub const MAXIMUM_SECONDS: f64 = 31_536_000.0;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeSource {
    pub classification: String,
    pub source: String,
}

/// The job's duration by component (seconds). `physical` is the critical
/// path of the operations themselves (overlapping specimens counted once);
/// `handling` and `analysis` grow with the number of specimens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeBreakdown {
    pub prepare_seconds: f64,
    pub startup_seconds: f64,
    pub physical_seconds: f64,
    pub handling_seconds: f64,
    pub analysis_seconds: f64,
    pub cleanup_seconds: f64,
    pub provenance: Vec<TimeSource>,
}

impl TimeBreakdown {
    pub fn total_seconds(&self) -> f64 {
        self.prepare_seconds
            + self.startup_seconds
            + self.physical_seconds
            + self.handling_seconds
            + self.analysis_seconds
            + self.cleanup_seconds
    }
    /// Whole days from the start day to the day the result is received: the
    /// smallest receipt is the next day boundary (RT1a D1).
    pub fn days(&self) -> u64 {
        days_for(self.total_seconds())
    }
    pub fn validate(&self) -> Result<()> {
        require(
            [
                self.prepare_seconds,
                self.startup_seconds,
                self.physical_seconds,
                self.handling_seconds,
                self.analysis_seconds,
                self.cleanup_seconds,
            ]
            .iter()
            .all(|x| x.is_finite() && *x >= 0.0)
                && self.total_seconds() > 0.0
                && self.total_seconds() <= MAXIMUM_SECONDS
                && !self.provenance.is_empty()
                && self.provenance.len() <= 64
                && self
                    .provenance
                    .iter()
                    .all(|p| !p.source.is_empty() && !p.classification.is_empty()),
            "work timing/provenance",
        )
    }
}

pub(super) fn days_for(seconds: f64) -> u64 {
    (seconds / 86_400.0).ceil().max(1.0) as u64
}

/// One operation on one specimen.
pub(super) struct OperationTime {
    pub physical_seconds: f64,
    pub handling_seconds: f64,
    pub analysis_seconds: f64,
    /// The part of `physical_seconds` that depends on what the player cannot
    /// know before the work (the specimen's true water and liquid: drying,
    /// evaporating, bath heating, filtering). Estimates leave it out (RT1c).
    pub hidden_seconds: f64,
    /// Residence time of a pilot apparatus (its start-up is counted once per
    /// job, before the first pilot operation).
    pub pilot_residence_seconds: Option<f64>,
    pub sources: Vec<TimeSource>,
}

fn source(classification: &str, text: &str) -> TimeSource {
    TimeSource {
        classification: classification.into(),
        source: text.into(),
    }
}

pub(super) fn operation_time(
    op: &Operation,
    before: &Bench,
    manifest: &ModelManifest,
    result: &StepResult,
    c: &TimeConfig,
) -> Result<OperationTime> {
    let provisional = || source(&c.classification, &c.source);
    // The model's own clock (Advance, timed evaporation, distillation and
    // contact times, bell jar, settling, the one-day pilot): counted as is,
    // never a second time below.
    let clock = result.time_s - before.elapsed_s;
    require(clock.is_finite() && clock >= 0.0, "operation clock")?;
    let mut t = OperationTime {
        physical_seconds: clock,
        handling_seconds: 0.0,
        analysis_seconds: 0.0,
        hidden_seconds: 0.0,
        pilot_residence_seconds: None,
        sources: Vec::new(),
    };
    if clock > 0.0 {
        t.sources
            .push(source(EXISTING_MODEL, &manifest.model_version));
    }
    let readings = result.measurements.len() as f64;
    match op {
        // FIX5: carrying a lot to another bench is its own clock.
        Operation::Advance { .. } | Operation::HandOverLot { .. } => {}
        // Calculations from readings already recorded: no new bench work.
        Operation::CalculateAmmoniaAmount { .. }
        | Operation::CalculateAmmoniaRecovery { .. }
        | Operation::CalculateSulfateFraction { .. }
        | Operation::CalculateStillStages { .. }
        | Operation::CalculateNuclearNet { .. }
        | Operation::FitNuclearHalfLife { .. } => {}
        Operation::Evaporate { .. } | Operation::Dry { .. } => {
            t.handling_seconds = c.handling_seconds;
            t.sources.push(provisional());
            // Lower bound: delivered heat / effective power. Heat and mass
            // transfer limits are not modelled, so this is not a time to
            // constant weight.
            let heat = result.heat.external_evaporation_j.max(0.0) / c.effective_power_w;
            t.physical_seconds += heat;
            t.hidden_seconds += heat;
            t.sources.push(source(
                ESTIMATE,
                "LAB heat ledger / effective burner power; heat and mass transfer limits not modelled",
            ));
            if matches!(op, Operation::Dry { .. }) {
                t.analysis_seconds += c.drying_confirmation_seconds;
                t.sources.push(source(PROVISIONAL, &c.drying_source));
            }
        }
        Operation::SetBath { .. } => {
            t.handling_seconds = c.handling_seconds;
            let heat = result.heat.bath_j.abs() / c.effective_power_w;
            t.physical_seconds += heat;
            t.hidden_seconds += heat;
            t.sources.push(provisional());
            t.sources.push(source(
                ESTIMATE,
                "LAB bath heat / effective power; vessel heat-up only",
            ));
        }
        Operation::Filter { from, .. } | Operation::FilterWet { from, .. } => {
            let v = before
                .vessels
                .get(from)
                .ok_or_else(|| error("missing filtration vessel"))?;
            let liquid = liquid_kg(&v.inventory)?;
            t.handling_seconds = c.handling_seconds + c.filter_setup_seconds;
            t.physical_seconds += liquid / c.filter_kg_per_second;
            t.hidden_seconds += liquid / c.filter_kg_per_second;
            t.sources.push(provisional());
        }
        Operation::WashCrystals { wash_water_kg, .. } => {
            t.handling_seconds = c.handling_seconds;
            t.physical_seconds += wash_water_kg.max(0.0) / c.filter_kg_per_second;
            t.sources.push(provisional());
        }
        Operation::Measure { .. } | Operation::Calibrate { .. } => {
            t.handling_seconds = c.handling_seconds;
            t.analysis_seconds += c.reading_seconds;
            t.sources.push(provisional());
        }
        Operation::Indicate { .. } | Operation::FlameTest { .. } | Operation::Observe { .. } => {
            t.handling_seconds = c.handling_seconds;
            t.analysis_seconds += c.check_seconds;
            t.sources.push(provisional());
        }
        Operation::RecoverAmmoniaPilot { conditions, .. }
        | Operation::RunPreheaterPilot { conditions, .. } => {
            t.handling_seconds = c.handling_seconds;
            t.analysis_seconds += c.reading_seconds * readings;
            t.pilot_residence_seconds = Some(conditions.residence_seconds().map_err(error)?);
            t.sources.push(provisional());
        }
        Operation::RunLeadChamberPilot { .. } => {
            t.handling_seconds = c.handling_seconds;
            t.analysis_seconds += c.reading_seconds * readings;
            // No residence-time model of the chamber gas yet: start-up is
            // unevaluated (0 s), not assumed (RT1a D5; H4 is a works report).
            t.pilot_residence_seconds = Some(0.0);
            t.sources.push(provisional());
            t.sources.push(source(
                UNEVALUATED,
                "lead-chamber pilot start-up: no chamber residence model (RT1b-1)",
            ));
        }
        _ => {
            // Manipulations and runs that take readings as they go.
            t.handling_seconds = c.handling_seconds;
            t.analysis_seconds += c.reading_seconds * readings;
            t.sources.push(provisional());
        }
    }
    require(
        [t.physical_seconds, t.handling_seconds, t.analysis_seconds]
            .iter()
            .all(|x| x.is_finite() && *x >= 0.0 && *x <= MAXIMUM_SECONDS),
        "operation duration",
    )?;
    Ok(t)
}

fn liquid_kg(inventory: &[chemifacta_lab::ChemicalAmount]) -> Result<f64> {
    let elements = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
    let mut kg = 0.0;
    for n in inventory
        .iter()
        .filter(|n| matches!(n.phase, Phase::Liquid | Phase::Aqueous))
    {
        kg += n.mol
            * chemifacta_core::formula::Formula::parse(&n.formula, &elements)
                .map_err(error)?
                .molar_mass(&elements)
                .map_err(error)?
                .0;
    }
    Ok(kg)
}

/// The schedule of one job: per-operation end times from the job's start
/// (the same for every specimen of the batch) and the breakdown.
pub(super) struct Schedule {
    pub ends: Vec<f64>,
    /// When each operation begins (after any pilot start-up before it).
    pub starts: Vec<f64>,
    pub timing: TimeBreakdown,
    /// The same without the hidden parts (what an estimate may show).
    pub known: TimeBreakdown,
    /// Some hidden part was left out of `known`.
    pub hidden: bool,
}

/// `samples[s][k]` = operation k on specimen s. Specimens share the bench:
/// the physical part of an operation overlaps (counted once, the longest),
/// handling and analysis are done specimen by specimen.
pub(super) fn schedule(samples: &[Vec<OperationTime>], c: &TimeConfig) -> Result<Schedule> {
    let (ends, starts, timing) = schedule_with(samples, c, false)?;
    let (_, _, known) = schedule_with(samples, c, true)?;
    let hidden = samples.iter().flatten().any(|o| o.hidden_seconds > 0.0);
    Ok(Schedule {
        ends,
        starts,
        timing,
        known,
        hidden,
    })
}

type Timeline = (Vec<f64>, Vec<f64>, TimeBreakdown);

fn schedule_with(
    samples: &[Vec<OperationTime>],
    c: &TimeConfig,
    known_only: bool,
) -> Result<Timeline> {
    let n = samples.first().map_or(0, Vec::len);
    require(
        n > 0 && samples.iter().all(|s| s.len() == n),
        "work schedule shape",
    )?;
    let mut timing = TimeBreakdown {
        prepare_seconds: c.prepare_seconds,
        startup_seconds: 0.0,
        physical_seconds: 0.0,
        handling_seconds: 0.0,
        analysis_seconds: 0.0,
        cleanup_seconds: c.cleanup_seconds,
        provenance: vec![source(&c.classification, &c.source)],
    };
    let add_source = |timing: &mut TimeBreakdown, s: &TimeSource| {
        if !timing.provenance.contains(s) {
            timing.provenance.push(s.clone());
        }
    };
    let mut t = c.prepare_seconds;
    let mut started_up = false;
    let mut starts = Vec::with_capacity(n);
    let mut ends = Vec::with_capacity(n);
    require(
        samples.iter().flatten().all(|o| {
            [o.physical_seconds, o.handling_seconds, o.analysis_seconds]
                .iter()
                .chain(o.pilot_residence_seconds.iter())
                .chain(std::iter::once(&o.hidden_seconds))
                .all(|x| x.is_finite() && *x >= 0.0)
        }),
        "operation duration",
    )?;
    for k in 0..n {
        let residence = samples
            .iter()
            .filter_map(|s| s[k].pilot_residence_seconds)
            .fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.max(r))));
        if let Some(r) = residence
            && !started_up
        {
            // Once per job: more run days repeat the run, not the start-up.
            started_up = true;
            timing.startup_seconds = r * c.pilot_response_coefficient;
            t += timing.startup_seconds;
            add_source(&mut timing, &source(ESTIMATE, &c.pilot_response_source));
        }
        starts.push(t);
        let physical = samples
            .iter()
            .map(|s| {
                if known_only {
                    (s[k].physical_seconds - s[k].hidden_seconds).max(0.0)
                } else {
                    s[k].physical_seconds
                }
            })
            .fold(0.0_f64, f64::max);
        let handling: f64 = samples.iter().map(|s| s[k].handling_seconds).sum();
        let analysis: f64 = samples.iter().map(|s| s[k].analysis_seconds).sum();
        timing.physical_seconds += physical;
        timing.handling_seconds += handling;
        timing.analysis_seconds += analysis;
        t += physical + handling + analysis;
        require(t.is_finite() && t <= MAXIMUM_SECONDS, "work too long")?;
        ends.push(t);
        for s in samples {
            for p in &s[k].sources {
                add_source(&mut timing, p);
            }
        }
    }
    timing.validate()?;
    Ok((ends, starts, timing))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> TimeConfig {
        crate::work::WorkConfig::bundled().unwrap().time
    }
    fn op(physical: f64, residence: Option<f64>) -> OperationTime {
        OperationTime {
            physical_seconds: physical,
            handling_seconds: 60.0,
            analysis_seconds: 0.0,
            hidden_seconds: 0.0,
            pilot_residence_seconds: residence,
            sources: Vec::new(),
        }
    }

    #[test]
    fn pilot_start_up_is_counted_once_before_the_first_run() {
        let c = config();
        // Charge the still, then three run days of a 1 h residence still.
        let ops = vec![
            op(0.0, None),
            op(86_400.0, Some(3600.0)),
            op(86_400.0, Some(3600.0)),
            op(86_400.0, Some(3600.0)),
        ];
        let s = schedule(&[ops], &c).unwrap();
        assert_eq!(s.timing.startup_seconds, 3.0 * 3600.0);
        assert_eq!(s.timing.physical_seconds, 3.0 * 86_400.0);
        // The start-up sits before the first run, after the charging.
        assert_eq!(s.starts[1], s.ends[0] + 3.0 * 3600.0);
        assert_eq!(s.starts[2], s.ends[1]);
        assert!(
            s.timing
                .provenance
                .iter()
                .any(|p| p.source == c.pilot_response_source)
        );
        // No pilot operation: no start-up.
        let plain = schedule(&[vec![op(10.0, None)]], &c).unwrap();
        assert_eq!(plain.timing.startup_seconds, 0.0);
    }

    #[test]
    fn specimens_share_the_physical_time_and_add_their_handling() {
        let c = config();
        let s = schedule(&[vec![op(100.0, None)], vec![op(300.0, None)]], &c).unwrap();
        assert_eq!(s.timing.physical_seconds, 300.0);
        assert_eq!(s.timing.handling_seconds, 120.0);
        assert_eq!(s.ends[0], c.prepare_seconds + 300.0 + 120.0);
        assert!(schedule(&[vec![op(1.0, None)], vec![]], &c).is_err());
        assert!(schedule(&[vec![op(f64::NAN, None)]], &c).is_err());
    }
}
