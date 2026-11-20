//! RT1 account adapter. Work IDs and cumulative usage are part of the same
//! save/transaction as the work state. No Godot dependency.
use std::collections::BTreeMap;

use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_lab::{Warning, sulfuric_acid::SulfuricEvaluation};
use chemifacta_research::{
    ResearchError,
    work::{JobDraft, JobId, MaterialRun, WorkAccount, WorkConfig, WorkState},
};
use serde::{Deserialize, Serialize};

use crate::{Economy, EconomyError, LedgerCategory, LedgerRegion};

type Result<T> = std::result::Result<T, ResearchError>;
fn error(e: impl std::fmt::Display) -> ResearchError {
    ResearchError::Invalid(e.to_string())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsageMeter {
    /// Keys distinguish trial reagents (mol), bulk inputs (kg), fuel (kg).
    totals: BTreeMap<String, f64>,
}
impl UsageMeter {
    pub fn difference(&self, cumulative: &BTreeMap<String, f64>) -> Result<BTreeMap<String, f64>> {
        if self.totals.keys().any(|k| !cumulative.contains_key(k)) {
            return Err(error("cumulative usage reset requires a new job"));
        }
        let mut delta = BTreeMap::new();
        for (key, &value) in cumulative {
            let previous = self.totals.get(key).copied().unwrap_or(0.0);
            if !value.is_finite() || value < previous || value < 0.0 {
                return Err(error("invalid cumulative usage"));
            }
            if value > previous {
                delta.insert(key.clone(), value - previous);
            }
        }
        Ok(delta)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResearchRuntime {
    schema: u32,
    pub work: WorkState,
    meters: BTreeMap<JobId, UsageMeter>,
}
impl ResearchRuntime {
    pub fn new(day: u64, seed: u64) -> Result<Self> {
        Self::with_config(day, seed, WorkConfig::bundled()?)
    }
    pub fn with_config(day: u64, seed: u64, config: WorkConfig) -> Result<Self> {
        Ok(Self {
            schema: 1,
            work: WorkState::new(day, seed, config)?,
            meters: BTreeMap::new(),
        })
    }
    /// Legacy economic workspaces have no research field. Migration starts an
    /// empty queue at TODAY, never at day 1 and never charges historical wages.
    pub fn migrate(day: u64, seed: u64) -> Result<Self> {
        Self::new(day, seed)
    }
    pub fn enqueue(&mut self, draft: JobDraft, economy: &mut Economy) -> Result<JobId> {
        self.transaction(economy, |work, account| {
            let id = work.enqueue(draft)?;
            work.start_ready(account)?;
            Ok(id)
        })
    }
    pub fn advance_day(&mut self, economy: &mut Economy) -> Result<()> {
        self.transaction(economy, |work, account| {
            work.advance_day(account.economy.day(), account)
        })
    }
    pub fn start_ready(&mut self, economy: &mut Economy) -> Result<()> {
        self.transaction(economy, |work, account| work.start_ready(account))
    }
    pub fn expand(&mut self, lab: u64, economy: &mut Economy) -> Result<u32> {
        self.transaction(economy, |work, account| work.expand(lab, account))
    }
    fn transaction<T>(
        &mut self,
        economy: &mut Economy,
        f: impl FnOnce(&mut WorkState, &mut Account<'_>) -> Result<T>,
    ) -> Result<T> {
        let mut next = self.clone();
        let mut funds = economy.clone();
        let mut account = Account {
            economy: &mut funds,
            meters: &mut next.meters,
            config: next.work.config().clone(),
        };
        let result = f(&mut next.work, &mut account)?;
        // Work command invariants are maintained incrementally; expensive
        // replay validation is reserved for save/load, not every daily tick.
        *self = next;
        *economy = funds;
        Ok(result)
    }
    pub fn validate(&self, day: u64) -> Result<()> {
        if self.schema != 1 || self.work.day() != day {
            return Err(error("research/economy calendar"));
        }
        self.work.validate()?;
        for (id, m) in &self.meters {
            if !self.work.jobs().get(id).is_some_and(|j| j.charged) {
                return Err(error("orphan work charge"));
            }
            for n in m.totals.values() {
                if !n.is_finite() || *n < 0.0 {
                    return Err(error("invalid work charge"));
                }
            }
        }
        for j in self.work.jobs().values() {
            if j.charged && !self.meters.contains_key(&j.id) {
                return Err(error("missing work charge"));
            }
        }
        Ok(())
    }
    pub fn save_json(&self) -> Result<Vec<u8>> {
        self.validate(self.work.day())?;
        let bytes = serde_json::to_vec(self).map_err(error)?;
        if bytes.len() > 32 * 1024 * 1024 {
            return Err(error("research archive limit"));
        }
        Ok(bytes)
    }
    pub fn load_json(bytes: &[u8], day: u64) -> Result<Self> {
        if bytes.len() > 32 * 1024 * 1024 {
            return Err(error("research archive limit"));
        }
        let s: Self = serde_json::from_slice(bytes).map_err(error)?;
        s.validate(day)?;
        Ok(s)
    }
}

struct Account<'a> {
    economy: &'a mut Economy,
    meters: &'a mut BTreeMap<JobId, UsageMeter>,
    config: WorkConfig,
}
fn region(region: u32) -> LedgerRegion {
    if region == 1 {
        LedgerRegion::HOME
    } else {
        LedgerRegion::region(region)
    }
}
impl Account<'_> {
    fn expense(
        &mut self,
        _lab: u64,
        place: u32,
        amount: u64,
        category: LedgerCategory,
    ) -> Result<bool> {
        if amount > self.economy.funds() {
            return Ok(false);
        }
        if amount > 0 {
            let description = if category == LedgerCategory::Labor {
                crate::saved::LEDGER_LABOR
            } else {
                crate::saved::LEDGER_CONSTRUCTION
            };
            self.economy
                .expense_in(category, amount, description, region(place))
                .map_err(error)?;
        }
        Ok(true)
    }
}
impl WorkAccount for Account<'_> {
    fn wages(&mut self, lab: u64, place: u32, amount: u64) -> Result<bool> {
        self.expense(lab, place, amount, LedgerCategory::Labor)
    }
    fn construction(&mut self, lab: u64, place: u32, amount: u64) -> Result<bool> {
        self.expense(lab, place, amount, LedgerCategory::Construction)
    }
    fn materials(&mut self, job: JobId, place: u32, runs: &[MaterialRun<'_>]) -> Result<bool> {
        let usage = material_usage(runs, &self.config)?;
        let meter = self.meters.get(&job).cloned().unwrap_or_default();
        let delta = meter.difference(&usage)?;
        let mut next = self.economy.clone();
        let posted = (|| {
            for (key, quantity) in delta {
                let (kind, item) = key
                    .split_once(':')
                    .ok_or_else(|| EconomyError::Invalid("work charge kind".into()))?;
                let (category, price) = match kind {
                    "reagent" => (
                        LedgerCategory::Reagent,
                        match crate::reagent_price(&next.data.config, item) {
                            Ok(p) => p,
                            Err(EconomyError::UnknownPrice(_)) => *self
                                .config
                                .material_prices
                                .get(item)
                                .ok_or_else(|| EconomyError::UnknownPrice(item.into()))?,
                            Err(e) => return Err(e),
                        },
                    ),
                    "raw" => (
                        LedgerCategory::FuelAndRawMaterial,
                        crate::operating_price(&next.data.config, item)?,
                    ),
                    _ => return Err(EconomyError::Invalid("work charge kind".into())),
                };
                let amount = crate::quantity_cost(quantity, price)?;
                next.expense_in(category, amount, item, region(place))?;
            }
            Ok::<_, EconomyError>(())
        })();
        match posted {
            Err(EconomyError::InsufficientFunds { .. }) => Ok(false),
            Err(e) => Err(error(e)),
            Ok(()) => {
                // Materials and one operator-day must be affordable to start;
                // payroll itself is still booked only by the daily wage boundary.
                if next.funds() < self.config.daily_wage {
                    return Ok(false);
                }
                *self.economy = next;
                self.meters.insert(job, UsageMeter { totals: usage });
                Ok(true)
            }
        }
    }
}

/// Finite reagent stocks are metered by an elemental equivalent in the stock
/// bottle, not by the hidden composition of the unknown sample. Cumulative
/// totals are aggregated per work item before integer-silver rounding.
pub fn material_usage(
    runs: &[MaterialRun<'_>],
    config: &WorkConfig,
) -> Result<BTreeMap<String, f64>> {
    let elements = ElementTable::builtin().map_err(error)?;
    let mut used = BTreeMap::new();
    let mut add = |key: String, n: f64| -> Result<()> {
        if !n.is_finite() || n < 0.0 {
            return Err(error("work material amount"));
        }
        if n > 0.0 {
            *used.entry(key).or_insert(0.0) += n;
        }
        Ok(())
    };
    let stocks = [
        ("water", "H2O", "H", 2.0),
        ("saturated-brine", "NaCl", "Na", 1.0),
        ("sodium-carbonate", "Na2CO3", "Na", 2.0),
        ("sodium-hydroxide", "NaOH", "Na", 1.0),
        ("barium-chloride", "BaCl2", "Ba", 1.0),
        ("silver-nitrate", "AgNO3", "Ag", 1.0),
        ("sulfuric-sulfur", "S", "S", 1.0),
        ("sulfuric-nitre", "NaNO3", "N", 1.0),
        ("sulfuric-water", "H2O", "H", 2.0),
        ("sulfuric-barium-chloride", "BaCl2", "Ba", 1.0),
        ("sulfuric-dilute-hcl", "HCl", "Cl", 1.0),
        ("sulfuric-titrant", "NaOH", "Na", 1.0),
        ("recovery-lime", "Ca(OH)2", "Ca", 1.0),
        ("recovery-boiler", "H2O", "H", 2.0),
        ("recovery-titrant", "NaOH", "Na", 1.0),
        ("recovery-barium", "Ba(OH)2", "Ba", 1.0),
    ];
    for run in runs {
        let mut previous = &run.origin.final_state;
        for next in run.stages {
            for (bottle, formula, element, coefficient) in stocks {
                let amount = |state: &chemifacta_lab::Bench| -> Result<f64> {
                    let Some(v) = state.vessels.get(bottle) else {
                        return Ok(0.0);
                    };
                    v.inventory.iter().try_fold(0.0, |sum, n| {
                        let f = Formula::parse(&n.formula, &elements).map_err(error)?;
                        Ok(sum
                            + n.mol * f64::from(*f.composition().get(element).unwrap_or(&0))
                                / coefficient)
                    })
                };
                add(
                    format!("reagent:{formula}"),
                    (amount(previous)? - amount(next)?).max(0.0),
                )?;
            }
            previous = next;
        }
        let mut heat = 0.0;
        for step in run.artifact.steps.iter().skip(run.origin.steps.len()) {
            let mut step_heat = step.result.heat.heater_j.max(0.0)
                + step.result.heat.external_evaporation_j.max(0.0)
                + step.result.heat.bath_j.max(0.0);
            for warning in &step.result.warnings {
                match warning {
                    // Alternative descriptions of the same heat input, not
                    // two independent fuel purchases.
                    Warning::AmmoniaRecovery(r) => {
                        step_heat = step_heat.max(r.heat_required_j.max(0.0))
                    }
                    Warning::SulfuricAcid(evaluation) => match evaluation.as_ref() {
                        SulfuricEvaluation::Pilot {
                            conditions,
                            sulfur_feed_kg_per_day,
                            nitre_kg_per_day,
                            nitre_pot_acid_kg_per_day,
                            steam_water_kg_per_day,
                            ..
                        } => {
                            let feed = match conditions.source {
                                chemifacta_lab::sulfuric_acid::SulfurSource::Sulfur => "sulfur",
                                chemifacta_lab::sulfuric_acid::SulfurSource::Pyrite => "pyrite",
                            };
                            let ratio = if feed == "pyrite" {
                                Formula::parse("FeS2", &elements)
                                    .map_err(error)?
                                    .molar_mass(&elements)
                                    .map_err(error)?
                                    .0
                                    / (2.0
                                        * Formula::parse("S", &elements)
                                            .map_err(error)?
                                            .molar_mass(&elements)
                                            .map_err(error)?
                                            .0)
                            } else {
                                1.0
                            };
                            add(format!("raw:{feed}"), sulfur_feed_kg_per_day * ratio)?;
                            add("raw:nitre".into(), *nitre_kg_per_day)?;
                            add("raw:sulfuric_acid".into(), nitre_pot_acid_kg_per_day * 0.78)?;
                            add(
                                "raw:water".into(),
                                steam_water_kg_per_day + nitre_pot_acid_kg_per_day * 0.22,
                            )?;
                        }
                        SulfuricEvaluation::Absorber { .. } => {
                            add("raw:sulfuric_acid".into(), 0.78)?;
                            add("raw:water".into(), 0.22)?;
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            heat += step_heat;
        }
        let energy = *config
            .material_prices
            .get("fuel_effective_j_per_kg")
            .ok_or_else(|| error("missing fuel conversion"))?;
        if !energy.is_finite() || energy <= 0.0 {
            return Err(error("fuel conversion"));
        }
        add("raw:fuel".into(), heat / energy)?;
    }
    Ok(used)
}
