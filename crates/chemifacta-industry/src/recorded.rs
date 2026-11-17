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
//!
//! R3c (docs/core/R3c.md): with a pre-heater the limestone (and so the kiln
//! fuel, the CO2 the pre-heater returns and its desorption heat) depends on
//! the pre-heater trays' efficiency, which the player has not measured
//! unless a limestone is recorded. [`ProcessPlan::solve_at_estimates`]
//! keeps the player's number of pre-heater trays, replaces their efficiency
//! by the one (bisection) that gives the recorded limestone, then fits the
//! lime section's equivalent internals to the recorded recovery as above.
//! No apparatus correlation of the player's still is ever evaluated.
use crate::{IndustryError, ProcessPlan, require};
use chemifacta_core::{
    ammonia_recovery::{AmmoniaRecoveryModel, ContactorDesign, RecoveryConditions},
    species::Phase,
};
use chemifacta_process::{
    ProcessModel, Unit,
    chemical_unit::ChemicalUnit,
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

/// R3c: how the recorded limestone was reproduced.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RecordedLimestone {
    /// The plan's limestone equals the recorded one (to the bisection
    /// tolerance).
    Reproduced,
    /// The recorded limestone lies outside what the chosen pre-heater trays
    /// give between tray efficiency 0 (no effect) and 1: the plan is at that
    /// end of the range (「推定の石灰石の量が、この構成で計算できる範囲の外
    /// です。範囲の端の値で計算しています。」).
    OutsidePreheaterRange,
}

fn invalid(e: impl std::fmt::Display) -> IndustryError {
    IndustryError::Invalid(e.to_string())
}

/// LOC2: Which limestone quantity a recorded `limestone_kg_per_t` measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimestoneBasis {
    /// Total kiln CaCO3 including brine purification lime (works readout).
    TotalPlant,
    /// Ammonia-still CaCO3 only, excluding brine purification lime
    /// (mother-liquor pilot; purification lime is added on top).
    StillOnly,
}

/// The kiln's limestone meter (`limestone-intake`) of a solved flowsheet,
/// with the pre-heater trays at `efficiency`: kg CaCO3 per t product. Its
/// inputs (the tower's mother liquor, the calciner CO2) depend on no
/// internals of the still.
struct LimestoneMeter {
    unit: ChemicalUnit,
    inputs: Vec<chemifacta_process::Stream>,
    caco3: chemifacta_core::species::Species,
    caco3_kg_per_mol: f64,
    product_kg_s: f64,
}
impl LimestoneMeter {
    fn kg_per_t(&self, model: &ProcessModel, efficiency: f64) -> Result<f64, IndustryError> {
        let mut unit = self.unit.clone();
        if let ChemicalUnit::LimestoneCharge {
            preheater_efficiency,
            ..
        } = &mut unit
        {
            *preheater_efficiency = Some(efficiency);
        }
        let result = unit.evaluate(model, &self.inputs)?;
        let limestone = result
            .outputs
            .get(2)
            .ok_or_else(|| invalid("limestone meter without a limestone outlet"))?
            .rates
            .amount(&self.caco3)
            .0;
        Ok(limestone * self.caco3_kg_per_mol / self.product_kg_s * 1000.0)
    }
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
        // R3c: the pre-heater's performance is unmeasured without a
        // recorded limestone (`solve_at_estimates`).
        require(
            conditions.preheater_stages == 0,
            "a still with a pre-heater needs a recorded limestone (solve_at_estimates)",
        )?;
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

impl ProcessPlan {
    /// R3c: the ammonia-route plan for `settings` with a pre-heater
    /// (`preheater_stages > 0`) at the recorded `recovery` (0..1, after the
    /// absorber) and the recorded `limestone_kg_per_t` (kg CaCO3 per t
    /// product). The player's lime, temperature, steam, absorber and number
    /// of pre-heater trays are kept; the pre-heater trays' efficiency is the
    /// one that gives the recorded limestone, and the lime section has the
    /// LOC1 equivalent internals at the recorded recovery. The returned plan
    /// keeps `settings` as given.
    pub fn solve_at_estimates(
        model: &ProcessModel,
        settings: SodaSettings,
        recovery: f64,
        limestone_kg_per_t: f64,
    ) -> Result<(Self, RecordedRecovery, RecordedLimestone), IndustryError> {
        Self::solve_at_estimates_with_basis(
            model,
            settings,
            recovery,
            limestone_kg_per_t,
            LimestoneBasis::TotalPlant,
        )
    }

    /// LOC2: Variant of [`Self::solve_at_estimates`] that fits either the total
    /// plant limestone (`TotalPlant`, works readouts) or the still-side limestone
    /// only (`StillOnly`, mother-liquor pilots, leaving brine purification lime
    /// additive on top of the still demand).
    pub fn solve_at_estimates_with_basis(
        model: &ProcessModel,
        settings: SodaSettings,
        recovery: f64,
        limestone_kg_per_t: f64,
        basis: LimestoneBasis,
    ) -> Result<(Self, RecordedRecovery, RecordedLimestone), IndustryError> {
        require(
            recovery.is_finite() && (0.0..=1.0).contains(&recovery),
            "recorded recovery must be 0..1",
        )?;
        require(
            limestone_kg_per_t.is_finite() && limestone_kg_per_t > 0.0,
            "recorded limestone must be positive",
        )?;
        require(
            settings.equivalent_preheater_efficiency.is_none(),
            "the player's settings carry no equivalent internals",
        )?;
        let conditions = settings
            .ammonia_recovery_conditions
            .ok_or_else(|| invalid("a recorded recovery needs operating conditions"))?;
        conditions.validate().map_err(invalid)?;
        require(
            conditions.preheater_stages > 0,
            "a still without a pre-heater: solve_at_recovery",
        )?;
        let packed = matches!(conditions.contactor, Some(ContactorDesign::Packed { .. }));
        // A still whose lime section has no stages or no contact time drives
        // nothing off, and its vapour never reaches the pre-heater: the plan
        // is the conditions' own (nothing in it depends on an efficiency).
        if conditions.contact_time_s == 0.0 || (conditions.stages == 0 && !packed) {
            let plan = Self::solve(model, SodaRoute::Solvay, settings.clone())?;
            let reproduced = match basis {
                LimestoneBasis::TotalPlant => plan
                    .metrics
                    .raw_materials_kg_per_t
                    .get("CaCO3")
                    .is_some_and(|&kg| (kg - limestone_kg_per_t).abs() <= 1e-9 * kg.max(1.0)),
                LimestoneBasis::StillOnly => {
                    let mut still_settings = settings;
                    still_settings.brine_purification = None;
                    let still_plan = Self::solve(model, SodaRoute::Solvay, still_settings)?;
                    still_plan
                        .metrics
                        .raw_materials_kg_per_t
                        .get("CaCO3")
                        .is_some_and(|&kg| (kg - limestone_kg_per_t).abs() <= 1e-9 * kg.max(1.0))
                }
            };
            return Ok((
                plan,
                RecordedRecovery::NoStripping,
                if reproduced {
                    RecordedLimestone::Reproduced
                } else {
                    RecordedLimestone::OutsidePreheaterRange
                },
            ));
        }
        let equivalent = |efficiency: f64| RecoveryConditions {
            contactor: None,
            stages: EQUIVALENT_STAGES,
            stage_efficiency: efficiency,
            contact_time_s: EQUIVALENT_CONTACT_TIME_S,
            ..conditions
        };
        let with = |lime_section: f64, preheater: f64| SodaSettings {
            ammonia_recovery_conditions: Some(equivalent(lime_section)),
            equivalent_preheater_efficiency: Some(preheater),
            ..settings.clone()
        };
        // 1. The tower's liquor and the calciner CO2 (no internals of the
        //    still enter them: the makeup and the limestone meter hold the
        //    tower's NH3 and CO2 at their targets), solved with equivalent
        //    internals only.
        let (graph, state, metrics) = with(1.0, 0.5).solve(model, SodaRoute::Solvay)?;
        let node = graph
            .nodes
            .iter()
            .find(|n| n.id == "limestone-intake")
            .ok_or_else(|| invalid("a pre-heater works without a limestone meter"))?;
        let Unit::Chemical(mut unit @ ChemicalUnit::LimestoneCharge { .. }) = node.unit.clone()
        else {
            return Err(invalid("the limestone meter is not a limestone charge"));
        };
        if basis == LimestoneBasis::StillOnly
            && let ChemicalUnit::LimestoneCharge {
                additional_lime_mol_s,
                ..
            } = &mut unit
        {
            // Mother-liquor pilot readings exclude brine-purification lime.
            *additional_lime_mol_s = 0.0;
        }
        let product_kg_s = if basis == LimestoneBasis::StillOnly
            && let Some(gross) = state.streams.get("gross-product")
        {
            // Mother-liquor pilots express still CaCO3 per t gross tower Na2CO3
            // (before internal diversion of Na2CO3 to brine purification).
            let na2co3 = model.species("Na2CO3", Phase::Solid)?;
            let flow = gross.rates.amount(&na2co3).0 * model.molar_mass("Na2CO3")?;
            if flow > 0.0 {
                flow
            } else {
                metrics.product_kg_s
            }
        } else {
            metrics.product_kg_s
        };
        let caco3 = model.species("CaCO3", Phase::Solid)?;
        let meter = LimestoneMeter {
            unit,
            inputs: node
                .inputs
                .iter()
                .map(|id| {
                    state
                        .streams
                        .get(id)
                        .cloned()
                        .ok_or_else(|| invalid("limestone meter input missing"))
                })
                .collect::<Result<_, _>>()?,
            caco3_kg_per_mol: model.molar_mass("CaCO3")?,
            caco3,
            product_kg_s,
        };
        // 2. The pre-heater trays' efficiency: the limestone falls as the
        //    trays drive off more CO2 and free ammonia.
        let (preheater, limestone_outcome) = {
            let none = meter.kg_per_t(model, 0.0)?;
            let full = meter.kg_per_t(model, 1.0)?;
            if limestone_kg_per_t >= none {
                (0.0, none == limestone_kg_per_t)
            } else if limestone_kg_per_t <= full {
                (1.0, full == limestone_kg_per_t)
            } else {
                // none > limestone > full.
                let (mut low, mut high) = (0.0_f64, 1.0_f64);
                for _ in 0..BISECTION_STEPS {
                    let middle = 0.5 * (low + high);
                    if meter.kg_per_t(model, middle)? > limestone_kg_per_t {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                (high, true)
            }
        };
        let limestone_outcome = if limestone_outcome {
            RecordedLimestone::Reproduced
        } else {
            RecordedLimestone::OutsidePreheaterRange
        };
        // 3. The still's feeds with that pre-heater: the liquor and the lime
        //    milk (whose lime follows the metered limestone).
        let (_, state, _) = with(1.0, preheater).solve(model, SodaRoute::Solvay)?;
        let stream = |id: &str| {
            state
                .streams
                .get(id)
                .map(|s| s.rates.clone())
                .ok_or_else(|| invalid("ammonia-route flowsheet without the still's feeds"))
        };
        let (liquor, lime_milk) = (stream("recovery-feed")?, stream("slaked-lime")?);
        let recovery_model = AmmoniaRecoveryModel::builtin()
            .map_err(invalid)?
            .with_lime_chemistry(settings.lime_chemistry())
            .with_equivalent_preheater(Some(preheater))
            .map_err(invalid)?;
        let recovered = |efficiency: f64| -> Result<f64, IndustryError> {
            Ok(recovery_model
                .recover_with_lime_milk(&liquor, &lime_milk, &equivalent(efficiency))
                .map_err(invalid)?
                .recovery_fraction)
        };
        // 4. The lime section's equivalent internals (LOC1).
        let (efficiency, outcome) = if recovered(1.0)? <= recovery {
            (1.0, RecordedRecovery::AboveOperatingLimit)
        } else {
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
        let mut plan = Self::solve(model, SodaRoute::Solvay, with(efficiency, preheater))?;
        plan.settings = settings;
        Ok((plan, outcome, limestone_outcome))
    }
}
