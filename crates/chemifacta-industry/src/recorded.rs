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

/// The root of `eval(x) = target` on the bracket `[low, high]` to `tol`.
/// When `increasing` is true (`f(low) <= target <= f(high)`) the bracket's
/// end kept on the target's side has `f >= target`; when false
/// (`f(low) >= target >= f(high)`) it has `f <= target`. Returns a point
/// whose `|f - target| <= tol * max(|target|, 1)`, else that end once the
/// bracket is at most `tol` wide.
///
/// PERF3c (c) [numerical method]: Brent's method (inverse quadratic or
/// secant steps inside the bracket, a bisection when they do not shrink it
/// fast enough, and steps of at least `tol` near the root so the bracket
/// closes) in place of the earlier Illinois iteration: the same stopping
/// rules in fewer evaluations of the still.
fn refine_monotone_bracket(
    (low, f_low): (f64, f64),
    (high, f_high): (f64, f64),
    target: f64,
    increasing: bool,
    tol: f64,
    mut eval: impl FnMut(f64) -> Result<f64, IndustryError>,
) -> Result<f64, IndustryError> {
    let ftol = tol * target.abs().max(1.0);
    let target_side = |g: f64| if increasing { g >= 0.0 } else { g <= 0.0 };
    // Brent–Dekker: `b` the best estimate, `c` the other end of the bracket.
    let (mut a, mut fa) = (low, f_low - target);
    let (mut b, mut fb) = (high, f_high - target);
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a;
    let mut e = d;
    for _ in 0..BISECTION_STEPS {
        if (fb > 0.0 && fc > 0.0) || (fb < 0.0 && fc < 0.0) {
            (c, fc) = (a, fa);
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            (a, fa) = (b, fb);
            (b, fb) = (c, fc);
            (c, fc) = (a, fa);
        }
        let tol1 = 2.0 * f64::EPSILON * b.abs() + 0.5 * tol;
        let xm = 0.5 * (c - b);
        if xm.abs() <= tol1 || fb == 0.0 {
            break;
        }
        if e.abs() >= tol1 && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q) = if a == c {
                (2.0 * xm * s, 1.0 - s)
            } else {
                let q = fa / fc;
                let r = fb / fc;
                (
                    s * (2.0 * xm * q * (q - r) - (b - a) * (r - 1.0)),
                    (q - 1.0) * (r - 1.0) * (s - 1.0),
                )
            };
            if p > 0.0 {
                q = -q;
            } else {
                p = -p;
            }
            if 2.0 * p < (3.0 * xm * q - (tol1 * q).abs()).min((e * q).abs()) {
                e = d;
                d = p / q;
            } else {
                d = xm;
                e = d;
            }
        } else {
            d = xm;
            e = d;
        }
        (a, fa) = (b, fb);
        b += if d.abs() > tol1 { d } else { tol1.copysign(xm) };
        fb = eval(b)? - target;
        if fb.abs() <= ftol {
            return Ok(b);
        }
    }
    Ok(if fb == 0.0 || target_side(fb) { b } else { c })
}

/// PERF3c (b): the exact inputs of a plan at recorded estimates. The plans
/// are pure functions of these (their internal caches are exact-input
/// memos too), so a hit returns what a recomputation would; shared by
/// threads behind a mutex. The settings are compared as their `Debug` text,
/// which also matches a NaN legacy scalar (as the flowsheet cache does).
#[derive(Clone, PartialEq)]
struct RecordedKey {
    model: chemifacta_process::model::ModelKey,
    settings: String,
    recovery: u64,
    limestone: Option<(u64, LimestoneBasis)>,
}
type RecordedValue = (ProcessPlan, RecordedRecovery, Option<RecordedLimestone>);
static RECORDED_MEMO: std::sync::Mutex<std::collections::VecDeque<(RecordedKey, RecordedValue)>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());
impl RecordedKey {
    fn new(
        model: &ProcessModel,
        settings: &SodaSettings,
        recovery: f64,
        limestone: Option<(f64, LimestoneBasis)>,
    ) -> Self {
        Self {
            model: model.cache_key(),
            settings: format!("{settings:?}"),
            recovery: recovery.to_bits(),
            limestone: limestone.map(|(kg, basis)| (kg.to_bits(), basis)),
        }
    }
    fn hit(key: &Self) -> Option<RecordedValue> {
        let memo = RECORDED_MEMO.lock().ok()?;
        memo.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    }
    fn store(key: Self, value: RecordedValue) {
        if let Ok(mut memo) = RECORDED_MEMO.lock() {
            memo.push_front((key, value));
            memo.truncate(16);
        }
    }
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
    fn kg_per_t(
        &self,
        model: &ProcessModel,
        preheater_eff: f64,
        lime_section_eff: f64,
        equivalent_conditions: impl Fn(f64) -> RecoveryConditions,
    ) -> Result<f64, IndustryError> {
        let mut unit = self.unit.clone();
        if let ChemicalUnit::LimestoneCharge {
            preheater,
            preheater_efficiency,
            ..
        } = &mut unit
        {
            *preheater = Some(Box::new(equivalent_conditions(lime_section_eff)));
            *preheater_efficiency = Some(preheater_eff);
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
        let key = RecordedKey::new(model, &settings, recovery, None);
        if let Some((plan, recorded, _)) = RecordedKey::hit(&key) {
            return Ok((plan, recorded));
        }
        let (plan, recorded) = Self::solve_at_recovery_uncached(model, settings, recovery)?;
        RecordedKey::store(key, (plan.clone(), recorded, None));
        Ok((plan, recorded))
    }

    fn solve_at_recovery_uncached(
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
        let f_hi = recovered(1.0)?;
        let (efficiency, outcome) = if f_hi <= recovery {
            (1.0, RecordedRecovery::AboveOperatingLimit)
        } else {
            // recovered(0+) is 0 <= recovery < recovered(1).
            let eff =
                refine_monotone_bracket((0.0, 0.0), (1.0, f_hi), recovery, true, 1e-12, recovered)?;
            (eff, RecordedRecovery::Reproduced)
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
        let key = RecordedKey::new(
            model,
            &settings,
            recovery,
            Some((limestone_kg_per_t, basis)),
        );
        if let Some((plan, recorded, Some(limestone))) = RecordedKey::hit(&key) {
            return Ok((plan, recorded, limestone));
        }
        let (plan, recorded, limestone) = Self::solve_at_estimates_uncached(
            model,
            settings,
            recovery,
            limestone_kg_per_t,
            basis,
        )?;
        RecordedKey::store(key, (plan.clone(), recorded, Some(limestone)));
        Ok((plan, recorded, limestone))
    }

    fn solve_at_estimates_uncached(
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
        //    tower's NH3 and CO2 at their targets), so an 8-stage probe
        //    gives the exact limestone-meter inputs cleanly.
        let probe = SodaSettings {
            ammonia_recovery_conditions: Some(RecoveryConditions {
                stages: 8,
                ..equivalent(1.0)
            }),
            equivalent_preheater_efficiency: Some(0.5),
            ..settings.clone()
        };
        let (graph, state, metrics) = probe.solve(model, SodaRoute::Solvay)?;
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
        // 2-4. R3d: pre-heater and lime stripping section are coupled by the
        // countercurrent vapour; alternate bisections on (preheater, lime_section)
        // until both match the recorded limestone and recovery simultaneously.
        let mut preheater = 0.5_f64;
        let mut efficiency = 1.0_f64;
        let mut limestone_outcome = RecordedLimestone::Reproduced;
        let mut outcome = RecordedRecovery::Reproduced;
        let base_recovery_model = AmmoniaRecoveryModel::builtin()
            .map_err(invalid)?
            .with_lime_chemistry(settings.lime_chemistry());

        type FeedPair = (
            chemifacta_core::mixture::Mixture,
            chemifacta_core::mixture::Mixture,
        );
        let mut last_flow_pre = f64::NAN;
        let mut cached_feeds: Option<FeedPair> = None;
        for pass in 0..5 {
            let pass_tol = if pass == 0 { 1e-4 } else { 1e-11 };
            let delta = if pass == 1 { 2e-3 } else { 5e-5 };
            let prev_pre = preheater;
            let prev_eff = efficiency;
            let (next_pre, l_ok) = {
                let mut cur_ok = None;
                let mut cur_val = None;
                if pass > 0 {
                    let cur_v = meter.kg_per_t(model, preheater, efficiency, equivalent)?;
                    if (cur_v - limestone_kg_per_t).abs() <= 1e-11 * limestone_kg_per_t.max(1.0) {
                        cur_ok = Some((preheater, true));
                    } else if preheater == 0.0 && cur_v <= limestone_kg_per_t {
                        cur_ok = Some((0.0, false));
                    } else if preheater == 1.0 && cur_v >= limestone_kg_per_t {
                        cur_ok = Some((1.0, false));
                    } else {
                        cur_val = Some(cur_v);
                    }
                }
                if let Some(done) = cur_ok {
                    done
                } else {
                    let mut low = 0.0_f64;
                    let mut high = 1.0_f64;
                    let mut f_lo = None;
                    let mut f_hi = None;
                    if let Some(cur_v) = cur_val {
                        if cur_v > limestone_kg_per_t {
                            low = preheater;
                            f_lo = Some(cur_v);
                            let mut step = delta;
                            for _ in 0..2 {
                                let hi_try = (preheater + step).min(1.0);
                                if hi_try > preheater {
                                    let vhi =
                                        meter.kg_per_t(model, hi_try, efficiency, equivalent)?;
                                    if vhi < limestone_kg_per_t {
                                        high = hi_try;
                                        f_hi = Some(vhi);
                                        break;
                                    } else {
                                        low = hi_try;
                                        f_lo = Some(vhi);
                                    }
                                }
                                if step >= 0.05 || hi_try >= 1.0 {
                                    break;
                                }
                                step = 0.05;
                            }
                        } else {
                            high = preheater;
                            f_hi = Some(cur_v);
                            let mut step = delta;
                            for _ in 0..2 {
                                let lo_try = (preheater - step).max(0.0);
                                if lo_try < preheater {
                                    let vlo =
                                        meter.kg_per_t(model, lo_try, efficiency, equivalent)?;
                                    if vlo > limestone_kg_per_t {
                                        low = lo_try;
                                        f_lo = Some(vlo);
                                        break;
                                    } else {
                                        high = lo_try;
                                        f_hi = Some(vlo);
                                    }
                                }
                                if step >= 0.05 || lo_try <= 0.0 {
                                    break;
                                }
                                step = 0.05;
                            }
                        }
                    }
                    let none = match f_lo {
                        Some(v) => v,
                        None => meter.kg_per_t(model, low, efficiency, equivalent)?,
                    };
                    let full = match f_hi {
                        Some(v) => v,
                        None => meter.kg_per_t(model, high, efficiency, equivalent)?,
                    };
                    if low == 0.0 && limestone_kg_per_t >= none {
                        (0.0, none == limestone_kg_per_t)
                    } else if high == 1.0 && limestone_kg_per_t <= full {
                        (1.0, full == limestone_kg_per_t)
                    } else {
                        let solved_pre = refine_monotone_bracket(
                            (low, none),
                            (high, full),
                            limestone_kg_per_t,
                            false,
                            pass_tol,
                            |m| meter.kg_per_t(model, m, efficiency, equivalent),
                        )?;
                        (solved_pre, true)
                    }
                }
            };
            preheater = next_pre;
            limestone_outcome = if l_ok {
                RecordedLimestone::Reproduced
            } else {
                RecordedLimestone::OutsidePreheaterRange
            };

            if cached_feeds.is_none() || (preheater - last_flow_pre).abs() > 1e-8 {
                let (_, state, _) = with(efficiency, preheater).solve(model, SodaRoute::Solvay)?;
                let stream = |id: &str| {
                    state
                        .streams
                        .get(id)
                        .map(|s| s.rates.clone())
                        .ok_or_else(|| invalid("ammonia-route flowsheet without the still's feeds"))
                };
                cached_feeds = Some((stream("recovery-feed")?, stream("slaked-lime")?));
                last_flow_pre = preheater;
            }
            let (liquor, lime_milk) = cached_feeds
                .as_ref()
                .expect("cached_feeds initialized on pass 0");
            let recovery_model = base_recovery_model
                .clone()
                .with_equivalent_preheater(Some(preheater))
                .map_err(invalid)?;
            let recovered = |eff: f64| -> Result<f64, IndustryError> {
                Ok(recovery_model
                    .recover_with_lime_milk(liquor, lime_milk, &equivalent(eff))
                    .map_err(invalid)?
                    .recovery_fraction)
            };
            let (next_eff, r_out) = {
                if pass > 0 {
                    let cur_r = recovered(efficiency)?;
                    if efficiency == 1.0 && cur_r <= recovery {
                        (1.0, RecordedRecovery::AboveOperatingLimit)
                    } else if outcome == RecordedRecovery::Reproduced
                        && (cur_r - recovery).abs() <= 1e-10
                    {
                        (efficiency, RecordedRecovery::Reproduced)
                    } else if cur_r < recovery {
                        let mut low = efficiency;
                        let mut f_lo = cur_r;
                        let mut bracket: Option<(f64, f64)> = None;
                        let mut above = false;
                        let mut step = delta;
                        loop {
                            let hi_try = (efficiency + step).min(1.0);
                            if hi_try <= efficiency {
                                above = true;
                                break;
                            }
                            let vhi = recovered(hi_try)?;
                            if vhi >= recovery {
                                bracket = Some((hi_try, vhi));
                                break;
                            }
                            low = hi_try;
                            f_lo = vhi;
                            if hi_try >= 1.0 {
                                above = true;
                                break;
                            }
                            step = if step < 0.05 { 0.05 } else { 1.0 };
                        }
                        if above {
                            (1.0, RecordedRecovery::AboveOperatingLimit)
                        } else if let Some((high, f_hi)) = bracket {
                            let solved_eff = refine_monotone_bracket(
                                (low, f_lo),
                                (high, f_hi),
                                recovery,
                                true,
                                pass_tol,
                                recovered,
                            )?;
                            (solved_eff, RecordedRecovery::Reproduced)
                        } else {
                            let r_hi = recovered(1.0)?;
                            if r_hi <= recovery {
                                (1.0, RecordedRecovery::AboveOperatingLimit)
                            } else {
                                let solved_eff = refine_monotone_bracket(
                                    (low, f_lo),
                                    (1.0, r_hi),
                                    recovery,
                                    true,
                                    pass_tol,
                                    recovered,
                                )?;
                                (solved_eff, RecordedRecovery::Reproduced)
                            }
                        }
                    } else {
                        let mut high = efficiency;
                        let mut f_hi = cur_r;
                        let mut low = 0.0_f64;
                        let mut f_lo = 0.0_f64;
                        let mut step = delta;
                        for _ in 0..2 {
                            let lo_try = (efficiency - step).max(0.0);
                            if lo_try > 0.0 && lo_try < efficiency {
                                let vlo = recovered(lo_try)?;
                                if vlo < recovery {
                                    low = lo_try;
                                    f_lo = vlo;
                                    break;
                                } else {
                                    high = lo_try;
                                    f_hi = vlo;
                                }
                            }
                            if step >= 0.05 || lo_try <= 0.0 {
                                break;
                            }
                            step = 0.05;
                        }
                        let solved_eff = refine_monotone_bracket(
                            (low, f_lo),
                            (high, f_hi),
                            recovery,
                            true,
                            pass_tol,
                            recovered,
                        )?;
                        (solved_eff, RecordedRecovery::Reproduced)
                    }
                } else {
                    let r_hi = recovered(1.0)?;
                    if r_hi <= recovery {
                        (1.0, RecordedRecovery::AboveOperatingLimit)
                    } else {
                        let solved_eff = refine_monotone_bracket(
                            (0.0, 0.0),
                            (1.0, r_hi),
                            recovery,
                            true,
                            pass_tol,
                            recovered,
                        )?;
                        (solved_eff, RecordedRecovery::Reproduced)
                    }
                }
            };
            efficiency = next_eff;
            outcome = r_out;
            if pass > 0
                && (preheater - prev_pre).abs() <= 1e-8
                && (efficiency - prev_eff).abs() <= 1e-9
            {
                break;
            }
        }
        let mut plan = Self::solve(model, SodaRoute::Solvay, with(efficiency, preheater))?;
        plan.settings = settings;
        Ok((plan, outcome, limestone_outcome))
    }
}
