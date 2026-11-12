//! LOC1: an ammonia-route plan at a recovery the caller supplies (the
//! player's recorded estimate), instead of the recovery the true model gives
//! for the chosen conditions.
//!
//! In the R1 model every recovery-dependent quantity of the flowsheet (the
//! ammonia makeup, the CaCl2 liquor, the vent, the stripper heat and so the
//! fuel) depends on the stripper's internals only through the amount of NH3
//! it strips. The lime charge, the stripper temperature, the total steam and
//! the absorber are operating inputs the player chooses. So the plan is
//! solved with the player's lime, temperature, steam and absorber, and with
//! *equivalent* stripping internals (128 cross-current trays at a long contact
//! time, whose tray efficiency is found by bisection) that reproduce the
//! supplied recovery. The result depends on the conditions' operating inputs
//! and the supplied recovery only: it carries no information about the
//! recovery the player's actual internals would give.
use crate::{IndustryError, ProcessPlan, require};
use chemifacta_core::ammonia_recovery::{AmmoniaRecoveryModel, RecoveryConditions};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};

/// Software stage limit of the R1 model: the equivalent internals.
const EQUIVALENT_STAGES: u32 = 128;
/// Long enough that the finite-time factor is 1 to double precision.
const EQUIVALENT_CONTACT_TIME_S: f64 = 30_000.0;
/// Bisection steps on the tray efficiency (2^-60 of the interval).
const BISECTION_STEPS: usize = 60;

/// How the supplied recovery was reproduced.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RecordedRecovery {
    /// The plan's recovery equals the supplied one (to the bisection
    /// tolerance).
    Reproduced,
    /// The supplied recovery is above what the chosen lime, temperature,
    /// steam and absorber allow even with the equivalent internals at full
    /// tray efficiency: the plan is at that limit (`plan.metrics`' recovery).
    AboveOperatingLimit,
    /// The chosen conditions strip nothing (no stages or no contact time):
    /// the plan is the conditions' own, whose recovery is zero.
    NoStripping,
}

fn invalid(e: impl std::fmt::Display) -> IndustryError {
    IndustryError::Invalid(e.to_string())
}

impl ProcessPlan {
    /// LOC1: the ammonia-route plan for `settings` (which must carry
    /// operating conditions) at `recovery` (0..1, the total recovery after
    /// the absorber). The returned plan keeps `settings` as given (the
    /// conditions the factory would be built with); its metrics, demands and
    /// balance are those of the equivalent internals (module docs).
    pub fn solve_at_recovery(
        model: &ProcessModel,
        settings: SodaSettings,
        recovery: f64,
    ) -> Result<(Self, RecordedRecovery), IndustryError> {
        require(
            recovery.is_finite() && (0.0..=1.0).contains(&recovery),
            "recorded recovery must be 0..1",
        )?;
        let conditions = settings
            .ammonia_recovery_conditions
            .ok_or_else(|| invalid("a recorded recovery needs operating conditions"))?;
        conditions.validate().map_err(invalid)?;
        if conditions.contact_time_s == 0.0
            || (conditions.stages == 0
                && !matches!(
                    conditions.contactor,
                    Some(chemifacta_core::ammonia_recovery::ContactorDesign::Packed { .. })
                ))
        {
            let plan = Self::solve(model, SodaRoute::Solvay, settings)?;
            return Ok((plan, RecordedRecovery::NoStripping));
        }
        // The stripper's feed does not depend on its internals (the makeup
        // tops the circulating NH3 up to a fixed target).
        let (_, state, _) = settings.solve(model, SodaRoute::Solvay)?;
        let feed = &state
            .streams
            .get("recovery-feed")
            .ok_or_else(|| invalid("ammonia-route flowsheet without a recovery feed"))?
            .rates;
        let recovery_model = AmmoniaRecoveryModel::builtin()
            .map_err(invalid)?
            .with_lime_chemistry(settings.lime_chemistry());
        let equivalent = |efficiency: f64| RecoveryConditions {
            contactor: None,
            stages: EQUIVALENT_STAGES,
            stage_efficiency: efficiency,
            contact_time_s: EQUIVALENT_CONTACT_TIME_S,
            ..conditions
        };
        let recovered = |efficiency: f64| -> Result<f64, IndustryError> {
            Ok(recovery_model
                .recover(feed, &equivalent(efficiency))
                .map_err(invalid)?
                .recovery_fraction)
        };
        let (efficiency, outcome) = if recovered(1.0)? <= recovery {
            (1.0, RecordedRecovery::AboveOperatingLimit)
        } else {
            // recovered(0+) is 0 <= recovery < recovered(1).
            let (mut low, mut high) = (0.0_f64, 1.0_f64);
            for _ in 0..BISECTION_STEPS {
                let middle = 0.5 * (low + high);
                if middle > 0.0 && recovered(middle)? < recovery {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            (high, RecordedRecovery::Reproduced)
        };
        let solved = SodaSettings {
            ammonia_recovery_conditions: Some(equivalent(efficiency)),
            ..settings.clone()
        };
        let mut plan = Self::solve(model, SodaRoute::Solvay, solved)?;
        plan.settings = settings;
        Ok((plan, outcome))
    }
}
