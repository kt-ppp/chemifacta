//! PET1b (docs/process/PET1b.md): the planet's petroleum systems and the
//! player's commands on them. The planet rules decide which regions hold a
//! surface bed or a conventional field (every planet gets at least one of
//! each); the world crate places them on a region's terrain; the economy
//! crate runs the rigs, wells and pits.
//!
//! [`World::petroleum_system`] and [`World::petroleum_plans`] are ground
//! truth for the simulation and its tests; screens use
//! [`World::petroleum_signs`] and `Region::petroleum_known`.
use std::collections::BTreeMap;

use chemifacta_economy::{
    LedgerCategory,
    regional::{DrillQuote, PitQuote, WellQuote},
};
use chemifacta_world::{PetroleumData, Position, RegionPetroleum, RegionPlan, petroleum_plan};

use crate::{KnowledgeStage, RegionNumber, Result, World, ledger_region};

impl World {
    /// Ground truth: what the planet rules give each region.
    pub fn petroleum_plans(&self) -> Result<BTreeMap<RegionNumber, RegionPlan>> {
        let slots: Vec<_> = self
            .config()
            .slots
            .iter()
            .map(|s| (s.number, s.kind))
            .collect();
        Ok(petroleum_plan(self.seed(), &slots)?)
    }

    fn plan_of(&self, number: RegionNumber) -> Result<RegionPlan> {
        self.config().slot(number)?;
        Ok(self.petroleum_plans()?.remove(&number).unwrap_or_default())
    }

    /// Ground truth: the petroleum system of an established region (the saved
    /// copy once it has been observed, mapped or drilled).
    pub fn petroleum_system(&self, number: RegionNumber) -> Result<RegionPetroleum> {
        let state = self.region(number)?;
        Ok(state
            .region()
            .petroleum_system(self.seed(), number, &self.plan_of(number)?)?)
    }

    /// Whether an expedition would have noticed signs of oil at the surface
    /// (an outcrop or a seep): all that is said of a region before the player
    /// looks. False until the region has been surveyed.
    pub fn petroleum_signs(&self, number: RegionNumber) -> Result<bool> {
        if self.knowledge().region(number)?.stage < KnowledgeStage::Surveyed {
            return Ok(false);
        }
        if let Some(record) = self
            .regions()
            .get(&number)
            .and_then(|s| s.region().petroleum())
        {
            return Ok(!record.system.beds.is_empty() || !record.system.seeps.is_empty());
        }
        Ok(self.plan_of(number)?.has_surface_signs())
    }

    /// 地表の観察: look at one point and have the samples analysed. Charged
    /// as a survey; the results arrive after `analysis_days`.
    pub fn observe_petroleum(
        &mut self,
        number: RegionNumber,
        position: Position,
        analysis_days: u64,
    ) -> Result<u32> {
        let system = self.petroleum_system(number)?;
        self.with_region(number, |region, _, economy| {
            let note = region.observe_petroleum(&system, position, analysis_days)?;
            economy.charge_survey_in(ledger_region(number))?;
            Ok(note)
        })
    }

    /// 地質の調査: map the anticlines and outcrops around `center`. The map
    /// is ready after the field work and `analysis_days`.
    pub fn map_petroleum(
        &mut self,
        number: RegionNumber,
        center: Position,
        analysis_days: u64,
    ) -> Result<u32> {
        let system = self.petroleum_system(number)?;
        let rules = &PetroleumData::bundled()?.mapping;
        let (days, silver) = (rules.days.saturating_add(analysis_days), rules.silver);
        self.with_region(number, |region, _, economy| {
            let map = region.map_petroleum(&system, center, days)?;
            economy.expense_in(
                LedgerCategory::Survey,
                silver,
                chemifacta_economy::saved::LEDGER_SURVEY,
                ledger_region(number),
            )?;
            Ok(map)
        })
    }

    pub fn quote_drill(
        &self,
        number: RegionNumber,
        position: Position,
        target_depth_mm: u32,
    ) -> Result<DrillQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state.industry().quote_drill(
            state.region(),
            self.economy(),
            position,
            target_depth_mm,
        )?)
    }

    /// 試掘を始める. Returns the rig's id.
    pub fn start_drill(
        &mut self,
        number: RegionNumber,
        position: Position,
        target_depth_mm: u32,
        analysis_days: u64,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        let system = self.petroleum_system(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.start_drill_in(
                region,
                &system,
                position,
                target_depth_mm,
                analysis_days,
                economy,
                ledger_region(number),
            )?)
        })
    }

    pub fn cancel_drill(&mut self, number: RegionNumber, rig: u64) -> Result<()> {
        self.with_region(number, |region, industry, _| {
            Ok(industry.cancel_drill(region, rig)?)
        })
    }

    pub fn quote_well(&self, number: RegionNumber, hole: u32) -> Result<WellQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry()
            .quote_well(state.region(), self.economy(), hole)?)
    }

    pub fn build_well(&mut self, number: RegionNumber, hole: u32) -> Result<u64> {
        self.factory_allowed(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_well_in(region, hole, economy, ledger_region(number))?)
        })
    }
    pub fn pause_well(&mut self, number: RegionNumber, well: u64) -> Result<()> {
        self.with_region(number, |_, industry, _| Ok(industry.pause_well(well)?))
    }
    pub fn resume_well(&mut self, number: RegionNumber, well: u64) -> Result<u64> {
        self.with_region(number, |_, industry, _| Ok(industry.resume_well(well)?))
    }
    pub fn remove_well(&mut self, number: RegionNumber, well: u64) -> Result<()> {
        self.with_region(number, |_, industry, _| Ok(industry.remove_well(well)?))
    }

    pub fn quote_pit(
        &self,
        number: RegionNumber,
        bed: u32,
        rock_grams_per_day: u64,
    ) -> Result<PitQuote> {
        self.factory_allowed(number)?;
        let state = self.region(number)?;
        Ok(state
            .industry()
            .quote_pit(state.region(), self.economy(), bed, rock_grams_per_day)?)
    }

    pub fn build_pit(
        &mut self,
        number: RegionNumber,
        bed: u32,
        rock_grams_per_day: u64,
    ) -> Result<u64> {
        self.factory_allowed(number)?;
        self.with_region(number, |region, industry, economy| {
            Ok(industry.build_pit_in(
                region,
                bed,
                rock_grams_per_day,
                economy,
                ledger_region(number),
            )?)
        })
    }
    /// Returns the first day of the new rate.
    pub fn set_pit_rate(
        &mut self,
        number: RegionNumber,
        pit: u64,
        rock_grams_per_day: u64,
    ) -> Result<u64> {
        self.with_region(number, |_, industry, _| {
            Ok(industry.set_pit_rate(pit, rock_grams_per_day)?)
        })
    }
    pub fn pause_pit(&mut self, number: RegionNumber, pit: u64) -> Result<()> {
        self.with_region(number, |_, industry, _| Ok(industry.pause_pit(pit)?))
    }
    pub fn resume_pit(&mut self, number: RegionNumber, pit: u64) -> Result<u64> {
        self.with_region(number, |_, industry, _| Ok(industry.resume_pit(pit)?))
    }
    pub fn remove_pit(&mut self, number: RegionNumber, pit: u64) -> Result<()> {
        self.with_region(number, |_, industry, _| Ok(industry.remove_pit(pit)?))
    }
}
