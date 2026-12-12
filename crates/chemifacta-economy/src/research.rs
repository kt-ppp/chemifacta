//! RT1b-1 economy adapter for the research work queue: researchers' wages,
//! bench apparatus and job materials are booked in the institution ledger,
//! each command all or nothing together with the work state. No Godot
//! dependency.
use chemifacta_research::{
    ResearchError,
    work::{
        Estimate, JobDraft, JobId, LaboratoryId, Materials, PanelWork, Peer, WorkAccount,
        WorkConfig, WorkState,
    },
};
use serde::{Deserialize, Serialize};

use crate::{Economy, EconomyError, LedgerCategory, LedgerRegion};

type Result<T> = std::result::Result<T, ResearchError>;
fn error(e: impl std::fmt::Display) -> ResearchError {
    ResearchError::Invalid(e.to_string())
}

/// The research work state as the institution saves it (its own versioned
/// field beside the economy; the ledger stamp of the save header is not
/// touched).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResearchRuntime {
    schema: u32,
    pub work: WorkState,
}

impl ResearchRuntime {
    pub fn new(day: u64) -> Result<Self> {
        Self::with_config(day, WorkConfig::bundled()?)
    }
    pub fn with_config(day: u64, config: WorkConfig) -> Result<Self> {
        Ok(Self {
            schema: 1,
            work: WorkState::new(day, config)?,
        })
    }
    /// A save from before RT1 has no research field: the institute starts
    /// today with its initial central laboratory and an empty queue. No wage
    /// is charged for the days already played.
    pub fn migrate(day: u64) -> Result<Self> {
        Self::new(day)
    }
    /// Queue a job and start it at once if its bench is free.
    pub fn enqueue(&mut self, draft: JobDraft, economy: &mut Economy) -> Result<JobId> {
        self.transaction(economy, |work, account| {
            let id = work.enqueue(draft)?;
            work.start_ready_with(Some(id), account)?;
            Ok(id)
        })
    }
    /// The research part of the day boundary; call after the economy's day
    /// (the economy is already on the new day).
    pub fn advance_day(&mut self, economy: &mut Economy) -> Result<()> {
        self.transaction(economy, |work, account| {
            work.advance_day(account.economy.day(), account)
        })
    }
    pub fn start_ready(&mut self, economy: &mut Economy) -> Result<()> {
        self.transaction(economy, |work, account| work.start_ready(account))
    }
    /// RT2: end today the running work of an older save that is now done on
    /// the spot (nothing is bought or paid: that was done at its start).
    pub fn finish_same_day(&mut self) -> Result<usize> {
        let mut work = self.work.clone();
        let finished = work.finish_same_day()?;
        if finished > 0 {
            work.validate()?;
            self.work = work;
        }
        Ok(finished)
    }
    pub fn expand(&mut self, lab: LaboratoryId, economy: &mut Economy) -> Result<u32> {
        self.transaction(economy, |work, account| work.expand(lab, account))
    }
    /// Any command on the work state (hire, cancel, reorder, ...), followed
    /// by starting what can start, all or nothing.
    pub fn command<T>(
        &mut self,
        economy: &mut Economy,
        f: impl FnOnce(&mut WorkState) -> Result<T>,
    ) -> Result<T> {
        self.transaction(economy, |work, account| {
            let value = f(work)?;
            work.start_ready(account)?;
            Ok(value)
        })
    }
    /// Queue panel work (see the research crate's PanelWork) and
    /// start it at once if a bench is free.
    pub fn enqueue_panel(
        &mut self,
        laboratory: LaboratoryId,
        work: PanelWork,
        economy: &mut Economy,
    ) -> Result<JobId> {
        self.transaction(economy, |state, account| {
            let id = state.enqueue_panel(laboratory, work, String::new())?;
            state.start_ready_with(Some(id), account)?;
            Ok(id)
        })
    }
    /// RES3b: queue an analysis of a water sample (research work like panel
    /// work that does not keep the panel waiting).
    pub fn enqueue_analysis(
        &mut self,
        laboratory: LaboratoryId,
        work: PanelWork,
        economy: &mut Economy,
    ) -> Result<JobId> {
        self.transaction(economy, |state, account| {
            let id = state.enqueue_analysis(laboratory, work, String::new())?;
            state.start_ready_with(Some(id), account)?;
            Ok(id)
        })
    }
    /// FIX5: carry a lot from one bench screen to another, both of which wait
    /// for it.
    pub fn enqueue_transfer(
        &mut self,
        laboratory: LaboratoryId,
        work: PanelWork,
        peer: Peer,
        economy: &mut Economy,
    ) -> Result<JobId> {
        self.transaction(economy, |state, account| {
            let id = state.enqueue_transfer(laboratory, work, peer, String::new())?;
            state.start_ready_with(Some(id), account)?;
            Ok(id)
        })
    }
    /// What panel work would take and cost if it started now.
    pub fn estimate_panel(
        &self,
        laboratory: LaboratoryId,
        work: &PanelWork,
        economy: &Economy,
    ) -> Result<(Estimate, u64)> {
        let estimate = self.work.estimate_panel(laboratory, work)?;
        let cost = quote(economy, &self.work, &estimate.purchase)?;
        Ok((estimate, cost))
    }
    /// What a draft would take and cost if it started now.
    pub fn estimate(&self, draft: &JobDraft, economy: &Economy) -> Result<(Estimate, u64)> {
        let estimate = self.work.estimate(draft)?;
        let cost = quote(economy, &self.work, &estimate.purchase)?;
        Ok((estimate, cost))
    }
    fn transaction<T>(
        &mut self,
        economy: &mut Economy,
        f: impl FnOnce(&mut WorkState, &mut Account<'_>) -> Result<T>,
    ) -> Result<T> {
        let mut work = self.work.clone();
        let mut funds = economy.clone();
        let config = work.config().clone();
        let mut account = Account {
            economy: &mut funds,
            config: &config,
        };
        let value = f(&mut work, &mut account)?;
        work.validate()?;
        self.work = work;
        *economy = funds;
        Ok(value)
    }
    /// Structural checks against the economy's calendar.
    pub fn validate(&self, day: u64) -> Result<()> {
        if self.schema != 1 || self.work.day() != day {
            return Err(error("research/economy calendar"));
        }
        self.work.validate()
    }
    /// Also replays every specimen and running job (on loading a save).
    pub fn validate_deep(&self, day: u64) -> Result<()> {
        self.validate(day)?;
        self.work.validate_deep()
    }
}

struct Account<'a> {
    economy: &'a mut Economy,
    config: &'a WorkConfig,
}

fn ledger_region(region: u32) -> LedgerRegion {
    LedgerRegion::region(region)
}

impl Account<'_> {
    fn expense(&mut self, region: u32, amount: u64, category: LedgerCategory) -> Result<bool> {
        if amount > self.economy.funds() {
            return Ok(false);
        }
        if amount > 0 {
            let description = if category == LedgerCategory::Labor {
                crate::saved::LEDGER_RESEARCHER_WAGES
            } else {
                crate::saved::LEDGER_BENCH_APPARATUS
            };
            self.economy
                .expense_in(category, amount, description, ledger_region(region))
                .map_err(error)?;
        }
        Ok(true)
    }
}

/// One ledger line per material: (category, description, silver).
fn priced(
    economy: &Economy,
    config: &WorkConfig,
    items: &Materials,
) -> Result<Vec<(LedgerCategory, String, u64)>> {
    let mut lines = Vec::new();
    for (key, &quantity) in items {
        if quantity <= 0.0 {
            continue;
        }
        let (kind, item) = key
            .split_once(':')
            .ok_or_else(|| error("work material key"))?;
        let (category, price) = match kind {
            "reagent" => (
                LedgerCategory::Reagent,
                match crate::reagent_price(&economy.data, item) {
                    Ok(p) => p,
                    // A save keeps the prices it began with: a reagent that
                    // came after (RES3b: the soap solution) takes the bundled
                    // one.
                    Err(EconomyError::UnknownPrice(_)) => config
                        .materials
                        .reagent_prices
                        .get(item)
                        .copied()
                        .or_else(|| {
                            WorkConfig::bundled()
                                .ok()
                                .and_then(|b| b.materials.reagent_prices.get(item).copied())
                        })
                        .ok_or_else(|| error(format!("no price for {item}")))?,
                    Err(e) => return Err(error(e)),
                },
            ),
            "raw" => (
                LedgerCategory::FuelAndRawMaterial,
                crate::operating_price(&economy.data, item).map_err(error)?,
            ),
            _ => return Err(error("work material kind")),
        };
        // Whole silver per material and job, rounded up once (not per
        // operation): small doses of one job are not each rounded to 1.
        lines.push((
            category,
            item.to_string(),
            crate::quantity_cost(quantity, price).map_err(error)?,
        ));
    }
    Ok(lines)
}

fn quote(economy: &Economy, work: &WorkState, items: &Materials) -> Result<u64> {
    priced(economy, work.config(), items)?
        .iter()
        .try_fold(0u64, |sum, (_, _, amount)| sum.checked_add(*amount))
        .ok_or_else(|| error("cost overflow"))
}

impl WorkAccount for Account<'_> {
    fn wages(&mut self, _lab: LaboratoryId, region: u32, amount: u64) -> Result<bool> {
        self.expense(region, amount, LedgerCategory::Labor)
    }
    fn construction(&mut self, _lab: LaboratoryId, region: u32, amount: u64) -> Result<bool> {
        self.expense(region, amount, LedgerCategory::Construction)
    }
    fn purchase(&mut self, _job: JobId, region: u32, items: &Materials) -> Result<Option<u64>> {
        let lines = priced(self.economy, self.config, items)?;
        let mut next = self.economy.clone();
        let mut paid = 0u64;
        for (category, item, amount) in lines {
            match next.expense_in(category, amount, &item, ledger_region(region)) {
                Ok(_) => paid = paid.checked_add(amount).ok_or_else(|| error("cost"))?,
                Err(EconomyError::InsufficientFunds { .. }) => return Ok(None),
                Err(e) => return Err(error(e)),
            }
        }
        *self.economy = next;
        Ok(Some(paid))
    }
}
