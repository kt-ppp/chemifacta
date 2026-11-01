use crate::{
    CandidateEvaluation, EvaluationSet, Evaluator, IndustryError, Material, ProcessPlan, require,
};
use chemifacta_core::ammonia_recovery::RecoveryConditions;
use chemifacta_logistics::NodeId;
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct ResearchStage {
    pub ammonia_recovery: f64,
    pub leblanc: EvaluationSet,
    pub solvay: EvaluationSet,
}
impl ResearchStage {
    /// If costs tie exactly, retain Leblanc; each set resolves site ties by ID.
    pub fn best(&self) -> Option<&CandidateEvaluation> {
        match (self.leblanc.best(), self.solvay.best()) {
            (Some(a), Some(b)) => Some(if b.total_cost_per_t < a.total_cost_per_t {
                b
            } else {
                a
            }),
            (a, b) => a.or(b),
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct TransportChange {
    pub material: Material,
    pub before_kg_per_t: f64,
    pub after_kg_per_t: f64,
    pub before_distance_km: Option<f64>,
    pub after_distance_km: Option<f64>,
    /// Positive means the selected after-solution spends more on this flow.
    pub cost_change_per_t: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct LocationChange {
    pub from: NodeId,
    pub to: NodeId,
    pub cost_change_per_t: f64,
    /// after - before; summing all entries exactly explains the total delta.
    pub cost_changes: BTreeMap<String, f64>,
    pub transport_changes: Vec<TransportChange>,
    pub explanation: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct BreakEven {
    pub recovery: f64,
    pub ammonia_kg_per_t: f64,
    /// Solvay's minimum cost excluding NH3 purchase (freight still included).
    pub solvay_cost_without_ammonia: f64,
    pub leblanc_cost_per_t: f64,
    /// Solvay cheaper below this price, Leblanc above it; negative means
    /// Solvay already loses at zero price. None means zero NH3 use.
    pub ammonia_price_per_kg: Option<f64>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ResearchComparison {
    pub before: ResearchStage,
    pub after: ResearchStage,
    pub movement: Option<LocationChange>,
    pub break_even: Vec<BreakEven>,
    /// Purchased-acid Leblanc, onsite-acid Leblanc, before Solvay, after Solvay.
    pub plans: Vec<ProcessPlan>,
}

/// Legacy numerical-recovery comparison for frozen M12c/BAL2 fixtures only.
/// New gameplay must use `compare_operating_conditions`.
pub fn compare_recovery(
    evaluator: &Evaluator<'_>,
    model: &ProcessModel,
    candidates: &[NodeId],
    settings: &SodaSettings,
    before_recovery: f64,
    after_recovery: f64,
) -> Result<ResearchComparison, IndustryError> {
    require(
        [before_recovery, after_recovery]
            .into_iter()
            .all(|r| r.is_finite() && (0.0..=1.0).contains(&r)),
        "recovery range",
    )?;
    require(
        settings.ammonia_recovery_conditions.is_none(),
        "legacy comparison requires legacy settings",
    )?;
    let mut before = settings.clone();
    before.ammonia_recovery = before_recovery;
    let mut after = settings.clone();
    after.ammonia_recovery = after_recovery;
    compare_settings(evaluator, model, candidates, settings, [before, after])
}

/// Evaluate finite operating conditions through the shared chemical model.
/// Knowledge/evidence is deliberately absent: identical inputs work before
/// research too. Both routes and all wet boundaries are reevaluated.
pub fn compare_operating_conditions(
    evaluator: &Evaluator<'_>,
    model: &ProcessModel,
    candidates: &[NodeId],
    settings: &SodaSettings,
    before_conditions: &RecoveryConditions,
    after_conditions: &RecoveryConditions,
) -> Result<ResearchComparison, IndustryError> {
    let mut before = settings.clone();
    before.ammonia_recovery_conditions = Some(*before_conditions);
    let mut after = settings.clone();
    after.ammonia_recovery_conditions = Some(*after_conditions);
    compare_settings(evaluator, model, candidates, settings, [before, after])
}

fn compare_settings(
    evaluator: &Evaluator<'_>,
    model: &ProcessModel,
    candidates: &[NodeId],
    settings: &SodaSettings,
    solvay_settings: [SodaSettings; 2],
) -> Result<ResearchComparison, IndustryError> {
    let leblanc = ProcessPlan::solve(model, SodaRoute::Leblanc, settings.clone())?;
    let local_acid = leblanc.clone().with_onsite_acid(model)?;
    let purchased = evaluator.evaluate(&leblanc, candidates)?;
    let local = evaluator.evaluate(&local_acid, candidates)?;
    let old = least_cost_acid_supply(purchased, local);
    let mut stages = Vec::new();
    let mut plans = vec![leblanc, local_acid];
    let mut break_even = Vec::new();
    for s in solvay_settings {
        let plan = ProcessPlan::solve(model, SodaRoute::Solvay, s)?;
        let recovery = if plan.settings.ammonia_recovery_conditions.is_some() {
            plan.metrics.ammonia_recovery_fraction.ok_or_else(|| {
                IndustryError::Invalid("missing operating-condition recovery result".into())
            })?
        } else {
            plan.settings.ammonia_recovery
        };
        let solvay = evaluator.evaluate(&plan, candidates)?;
        if let (Some(a), Some(b)) = (old.best(), solvay.best()) {
            let nh3 = plan.metrics.raw_materials_kg_per_t["NH3-makeup"];
            let intercept = b.total_cost_per_t - nh3 * evaluator.costs.ammonia_per_kg;
            break_even.push(BreakEven {
                recovery,
                ammonia_kg_per_t: nh3,
                solvay_cost_without_ammonia: intercept,
                leblanc_cost_per_t: a.total_cost_per_t,
                ammonia_price_per_kg: (nh3 > 1e-8).then(|| (a.total_cost_per_t - intercept) / nh3),
            });
        }
        stages.push(ResearchStage {
            ammonia_recovery: recovery,
            leblanc: old.clone(),
            solvay,
        });
        plans.push(plan);
    }
    let after = stages.pop().unwrap();
    let before = stages.pop().unwrap();
    let mut movement = before.best().zip(after.best()).map(|(a, b)| explain(a, b));
    if let Some(change) = &mut movement {
        change.explanation = format!(
            "NH3回収率 {:.3} → {:.3} により、改良製法の補給量 {:.3} → {:.3} kg/t、補給購入費 {:.3} → {:.3}/t。{}",
            before.ammonia_recovery,
            after.ammonia_recovery,
            plans[2].metrics.raw_materials_kg_per_t["NH3-makeup"],
            plans[3].metrics.raw_materials_kg_per_t["NH3-makeup"],
            plans[2].metrics.raw_materials_kg_per_t["NH3-makeup"] * evaluator.costs.ammonia_per_kg,
            plans[3].metrics.raw_materials_kg_per_t["NH3-makeup"] * evaluator.costs.ammonia_per_kg,
            change.explanation
        );
        if plans[2].settings.ammonia_recovery_conditions.is_some() {
            change.explanation = format!(
                "運転条件から求めたモデル回収率 {:.3} → {:.3}。必要な石灰・水蒸気・燃料と全湿潤境界を再計算した比較。{}",
                before.ammonia_recovery, after.ammonia_recovery, change.explanation
            );
        }
    }
    Ok(ResearchComparison {
        before,
        after,
        movement,
        break_even,
        plans,
    })
}
fn explain(a: &CandidateEvaluation, b: &CandidateEvaluation) -> LocationChange {
    let keys: BTreeSet<_> = a.costs.keys().chain(b.costs.keys()).cloned().collect();
    let cost_changes = keys
        .into_iter()
        .map(|key| {
            let delta = b.costs.get(&key).copied().unwrap_or(0.0)
                - a.costs.get(&key).copied().unwrap_or(0.0);
            (key, delta)
        })
        .collect();
    let materials: BTreeSet<_> = a
        .transport
        .iter()
        .chain(&b.transport)
        .map(|t| t.demand.material)
        .collect();
    let mut transport_changes = Vec::new();
    for material in materials {
        let left = a.transport.iter().find(|t| t.demand.material == material);
        let right = b.transport.iter().find(|t| t.demand.material == material);
        transport_changes.push(TransportChange {
            material,
            before_kg_per_t: left.map_or(0.0, |t| t.demand.mass_kg_per_t),
            after_kg_per_t: right.map_or(0.0, |t| t.demand.mass_kg_per_t),
            before_distance_km: left.map(|t| t.distance_km),
            after_distance_km: right.map(|t| t.distance_km),
            cost_change_per_t: right.map_or(0.0, |t| t.cost_per_t)
                - left.map_or(0.0, |t| t.cost_per_t),
        });
    }
    let explanation = format!(
        "{:?} ({}, {} m) → {:?} ({}, {} m)。費用 {:.3} → {:.3}/t、燃料 {:.3} → {:.3} GJ/t。アンモニア購入費 {:.3} → {:.3}/t、湿潤境界の実輸送費 {:.3} → {:.3}/t。各原料・補給・廃棄・製品出荷の輸送量と経路が立地差を生む。",
        a.route,
        a.position.x_m,
        a.position.z_m,
        b.route,
        b.position.x_m,
        b.position.z_m,
        a.total_cost_per_t,
        b.total_cost_per_t,
        a.fuel_energy_gj_per_t,
        b.fuel_energy_gj_per_t,
        a.costs["makeup:ammonia"],
        b.costs["makeup:ammonia"],
        a.transport.iter().map(|t| t.cost_per_t).sum::<f64>(),
        b.transport.iter().map(|t| t.cost_per_t).sum::<f64>()
    );
    LocationChange {
        from: a.site,
        to: b.site,
        cost_change_per_t: b.total_cost_per_t - a.total_cost_per_t,
        cost_changes,
        transport_changes,
        explanation,
    }
}

/// A distinct upstream purchase/production choice, resolved separately per site.
fn least_cost_acid_supply(mut purchased: EvaluationSet, local: EvaluationSet) -> EvaluationSet {
    let mut by_site: BTreeMap<_, _> = purchased
        .candidates
        .drain(..)
        .map(|e| (e.site, e))
        .collect();
    for e in local.candidates {
        if by_site
            .get(&e.site)
            .is_none_or(|old| e.total_cost_per_t < old.total_cost_per_t)
        {
            by_site.insert(e.site, e);
        }
    }
    purchased
        .rejected
        .retain(|r| !by_site.contains_key(&r.site));
    purchased.candidates = by_site.into_values().collect();
    purchased.candidates.sort_by(|a, b| {
        a.total_cost_per_t
            .total_cmp(&b.total_cost_per_t)
            .then(a.site.cmp(&b.site))
    });
    purchased
}
