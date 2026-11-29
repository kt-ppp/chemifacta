//! PET1b (docs/process/PET1b.md): boreholes, oil wells and pits on beds of
//! oil shale and cannel coal. The ground itself (what a borehole strikes, how
//! a well declines, what is left) is the world crate's
//! `chemifacta_world::petroleum`; here are the player's works: their costs,
//! crews, tanks and yards, the brine that comes up with the oil, and the
//! account that ties what left the ground to what is held. Values are in
//! data/world/petroleum.toml (all provisional); upkeep, reassembly and the
//! pit labour rate follow the mines (data/economy/mines.toml, operation.toml).
//!
//! Which structure a well draws from is truth the player never sees: no view
//! of these works may carry it.
use super::{
    Chemical, LedgerCategory, Material, MineSettings, OperationSettings, Phase, Position,
    RateChange, RegionalError, RegionalIndustry, Result, Stock, ensure, error, merge,
};
use chemifacta_core::metallurgy::lot::Lot;
use chemifacta_environment::{Emission, Micrograms};
use chemifacta_world::{
    BedKind, HoleResult, PetroleumData, Region, RegionPetroleum, bed_lot, crude_lot,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Petroleum works ids live apart from factory, mine and works ids:
/// environmental releases are keyed by id.
pub const PETROLEUM_ID_BASE: u64 = 4_000_000_000;

/// Why a rig, well or pit did nothing on its last day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetroleumReason {
    /// The well's rate has fallen below the smallest worth pumping, or the
    /// reservoir or bed is empty.
    Exhausted,
    /// The silver left today did not cover the day's wages and costs.
    OperatingFunds,
}

/// The state shown for a rig, well or pit (OPS1's states).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetroleumStatus {
    Running,
    Paused,
    Reassembling,
    Stopped(PetroleumReason),
}
impl PetroleumStatus {
    pub fn code(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Reassembling => "reassembling",
            Self::Stopped(PetroleumReason::OperatingFunds) => "stopped_funds",
            Self::Stopped(PetroleumReason::Exhausted) => "exhausted",
        }
    }
}

fn status(
    enabled: bool,
    crew_ready_day: Option<u64>,
    reason: Option<PetroleumReason>,
    today: u64,
) -> PetroleumStatus {
    if !enabled {
        PetroleumStatus::Paused
    } else if crew_ready_day.is_some_and(|d| today < d) {
        PetroleumStatus::Reassembling
    } else if let Some(reason) = reason {
        PetroleumStatus::Stopped(reason)
    } else {
        PetroleumStatus::Running
    }
}

/// A cable-tool rig drilling a borehole of the region's record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rig {
    pub id: u64,
    /// The borehole in the region's petroleum record.
    pub hole: u32,
    pub start_day: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<PetroleumReason>,
}
impl Rig {
    pub fn status(&self, today: u64) -> PetroleumStatus {
        status(true, None, self.reason, today)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OilWell {
    pub id: u64,
    pub hole: u32,
    /// The structure it draws from (truth: never shown).
    pub structure: u32,
    pub position: Position,
    pub construction_silver: u64,
    pub start_day: u64,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crew_ready_day: Option<u64>,
    /// Oil and water pumped on the last day it pumped, g.
    pub last_oil_g: u64,
    pub last_water_g: u64,
    /// Totals since this well was built, g.
    pub produced_oil_g: u64,
    pub produced_water_g: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<PetroleumReason>,
}
impl OilWell {
    pub fn status(&self, today: u64) -> PetroleumStatus {
        status(self.enabled, self.crew_ready_day, self.reason, today)
    }
}

/// A pit on a bed of oil shale or cannel coal; the rock stays at the pit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BedPit {
    pub id: u64,
    pub bed: u32,
    pub kind: BedKind,
    pub position: Position,
    pub rock_grams_per_day: u64,
    pub crew_count: u64,
    pub construction_silver: u64,
    pub start_day: u64,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crew_ready_day: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_change: Option<RateChange>,
    /// Rock dug by this pit, g.
    pub mined_grams: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<PetroleumReason>,
}
impl BedPit {
    pub fn status(&self, today: u64) -> PetroleumStatus {
        status(self.enabled, self.crew_ready_day, self.reason, today)
    }
}

/// Crude oil held in tanks at a well (kept when the well is removed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OilTank {
    pub structure: u32,
    pub position: Position,
    pub grams: u64,
}

/// Rock piled at a pit (kept when the pit is removed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RockPile {
    pub bed: u32,
    pub kind: BedKind,
    pub position: Position,
    pub grams: u64,
}

/// A region's petroleum works and what they hold.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PetroleumWorks {
    /// The last id given (ids are never reused).
    last_id: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    rigs: BTreeMap<u64, Rig>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    wells: BTreeMap<u64, OilWell>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pits: BTreeMap<u64, BedPit>,
    /// By the id of the well that filled them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    tanks: BTreeMap<u64, OilTank>,
    /// By the id of the pit that piled them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    piles: BTreeMap<u64, RockPile>,
    /// Crude given out as lots, by structure, g.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    issued_oil_g: BTreeMap<u32, u64>,
    /// Rock given out as lots, by bed, g.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    issued_rock_g: BTreeMap<u32, u64>,
    /// Produced brine released into the environment: water from the
    /// reservoirs, a boundary input of the regional mass account.
    #[serde(default, skip_serializing_if = "stock_is_empty")]
    pub(super) brine_released: Stock,
}
fn stock_is_empty(stock: &Stock) -> bool {
    stock.items_slice().is_empty()
}
impl PetroleumWorks {
    pub fn is_unused(&self) -> bool {
        *self == Self::default()
    }
    pub fn rigs(&self) -> &BTreeMap<u64, Rig> {
        &self.rigs
    }
    pub fn wells(&self) -> &BTreeMap<u64, OilWell> {
        &self.wells
    }
    pub fn pits(&self) -> &BTreeMap<u64, BedPit> {
        &self.pits
    }
    pub fn tanks(&self) -> &BTreeMap<u64, OilTank> {
        &self.tanks
    }
    pub fn piles(&self) -> &BTreeMap<u64, RockPile> {
        &self.piles
    }
    pub fn brine_released(&self) -> &Stock {
        &self.brine_released
    }
    fn is_idle(&self) -> bool {
        self.rigs.is_empty() && self.wells.is_empty() && self.pits.is_empty()
    }
    fn next_id(&mut self) -> Result<u64> {
        self.last_id = self
            .last_id
            .max(PETROLEUM_ID_BASE)
            .checked_add(1)
            .ok_or_else(|| error("petroleum id overflow"))?;
        Ok(self.last_id)
    }
}

/// Why a petroleum work cannot be started or changed (codes for the screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetroleumRefusal {
    /// The point is under water or outside the region.
    NotOnLand,
    /// The depth is zero or beyond the equipment's reach.
    InvalidDepth,
    /// The bed has not been found (observed or mapped, with results in).
    NotDiscovered,
    /// The borehole's results are not in yet.
    ResultsPending,
    /// The borehole struck no oil.
    NoOil,
    /// A well already stands on the borehole, or a pit on the bed.
    AlreadyWorking,
    InvalidRate,
    UnknownFacility,
}
impl PetroleumRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotOnLand => "not_on_land",
            Self::InvalidDepth => "invalid_depth",
            Self::NotDiscovered => "not_discovered",
            Self::ResultsPending => "results_pending",
            Self::NoOil => "no_oil",
            Self::AlreadyWorking => "already_working",
            Self::InvalidRate => "invalid_rate",
            Self::UnknownFacility => "unknown_facility",
        }
    }
}
fn refusal(r: PetroleumRefusal) -> RegionalError {
    RegionalError::Petroleum(r)
}

/// The estimate shown before drilling. It depends only on the depth asked
/// for, never on what is below.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrillQuote {
    pub position: Position,
    pub target_depth_mm: u32,
    /// Days to reach the full depth.
    pub days: u64,
    pub setup_silver: u64,
    /// Silver for the metres down to the full depth.
    pub metres_silver: u64,
    pub crew_count: u64,
    pub wages_per_day: u64,
    pub fuel_per_day: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WellQuote {
    pub hole: u32,
    pub construction_silver: u64,
    pub crew_count: u64,
    pub wages_per_day: u64,
    pub upkeep_per_day: u64,
    pub fuel_per_day: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitQuote {
    pub bed: u32,
    pub kind: BedKind,
    pub position: Position,
    pub rock_grams_per_day: u64,
    pub construction_silver: u64,
    pub crew_count: u64,
    pub wages_per_day: u64,
    pub upkeep_per_day: u64,
}

/// Silver for drilling from `from_mm` to `to_mm` (the parts of whole silver
/// are carried, so the days add up to the quote).
fn metres_silver(from_mm: u32, to_mm: u32, per_metre: u64) -> u64 {
    u64::from(to_mm) * per_metre / 1000 - u64::from(from_mm) * per_metre / 1000
}

fn pit_crew(rock_grams_per_day: u64) -> Result<u64> {
    // The open quarry's labour rate [provisional: by analogy].
    MineSettings::bundled()?.crew(chemifacta_world::Mineral::Limestone, rock_grams_per_day)
}

fn pit_construction(rock_grams_per_day: u64) -> Result<u64> {
    MineSettings::bundled()?.construction_silver(super::MiningMethod::Open, 0, rock_grams_per_day)
}

impl RegionalIndustry {
    pub fn petroleum_works(&self) -> &PetroleumWorks {
        &self.petroleum
    }

    /// 試掘の見積り (read only).
    pub fn quote_drill(
        &self,
        region: &Region,
        economy: &crate::Economy,
        position: Position,
        target_depth_mm: u32,
    ) -> Result<DrillQuote> {
        self.check_region(region)?;
        let rules = &PetroleumData::bundled()?.drilling;
        if !region.petroleum_land(position) {
            return Err(refusal(PetroleumRefusal::NotOnLand));
        }
        if target_depth_mm == 0 || u64::from(target_depth_mm) > rules.max_depth_m * 1000 {
            return Err(refusal(PetroleumRefusal::InvalidDepth));
        }
        Ok(DrillQuote {
            position,
            target_depth_mm,
            days: u64::from(target_depth_mm).div_ceil(rules.millimetres_per_day),
            setup_silver: rules.setup_silver,
            metres_silver: metres_silver(0, target_depth_mm, rules.silver_per_metre),
            crew_count: rules.crew,
            wages_per_day: economy.labor_quote(rules.crew)?,
            fuel_per_day: rules.fuel_silver_per_day,
        })
    }

    /// 試掘を始める: the rig is set up (booked now) and drills from the next
    /// day. `analysis_days` is how long its samples take to be analysed.
    #[allow(clippy::too_many_arguments)] // The region, its money and the hole.
    pub fn start_drill_in(
        &mut self,
        region: &mut Region,
        system: &RegionPetroleum,
        position: Position,
        target_depth_mm: u32,
        analysis_days: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_drill(region, economy, position, target_depth_mm)?;
        let mut world = region.clone();
        let mut account = economy.clone();
        let mut next = self.clone();
        account.expense_in(
            LedgerCategory::Construction,
            quote.setup_silver,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        let hole = world.start_borehole(system, position, target_depth_mm, analysis_days)?;
        let id = next.petroleum.next_id()?;
        next.petroleum.rigs.insert(
            id,
            Rig {
                id,
                hole,
                start_day: account.day(),
                reason: None,
            },
        );
        next.validate_petroleum(&world)?;
        *self = next;
        *region = world;
        *economy = account;
        Ok(id)
    }

    /// 試掘をやめる: the borehole is given up where it stands.
    pub fn cancel_drill(&mut self, region: &mut Region, id: u64) -> Result<()> {
        let hole = self
            .petroleum
            .rigs
            .get(&id)
            .ok_or_else(|| refusal(PetroleumRefusal::UnknownFacility))?
            .hole;
        region.abandon_borehole(hole)?;
        self.petroleum.rigs.remove(&id);
        Ok(())
    }

    /// The oil strike of borehole `hole` the player knows of.
    fn known_strike(&self, region: &Region, hole: u32) -> Result<(u32, Position)> {
        let record = region
            .petroleum()
            .ok_or_else(|| refusal(PetroleumRefusal::UnknownFacility))?;
        let hole = record
            .hole(hole)
            .ok_or_else(|| refusal(PetroleumRefusal::UnknownFacility))?;
        let Some(outcome) = hole
            .outcome
            .as_ref()
            .filter(|o| o.due_day <= region.truth().day())
        else {
            return Err(refusal(if hole.abandoned {
                PetroleumRefusal::NoOil
            } else {
                PetroleumRefusal::ResultsPending
            }));
        };
        match (outcome.result, outcome.well) {
            (HoleResult::Oil, Some(well)) => Ok((well.structure, hole.position)),
            _ => Err(refusal(PetroleumRefusal::NoOil)),
        }
    }

    /// 井戸の見積り (read only).
    pub fn quote_well(
        &self,
        region: &Region,
        economy: &crate::Economy,
        hole: u32,
    ) -> Result<WellQuote> {
        self.check_region(region)?;
        self.known_strike(region, hole)?;
        if self.petroleum.wells.values().any(|w| w.hole == hole) {
            return Err(refusal(PetroleumRefusal::AlreadyWorking));
        }
        let rules = &PetroleumData::bundled()?.well_operation;
        Ok(WellQuote {
            hole,
            construction_silver: rules.construction_silver,
            crew_count: rules.crew,
            wages_per_day: economy.labor_quote(rules.crew)?,
            upkeep_per_day: MineSettings::bundled()?.upkeep_per_day(rules.construction_silver)?,
            fuel_per_day: rules.pump_fuel_silver_per_day,
        })
    }

    /// 井戸を設ける on an oil strike (booked now; pumps from the next day).
    pub fn build_well_in(
        &mut self,
        region: &Region,
        hole: u32,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_well(region, economy, hole)?;
        let (structure, position) = self.known_strike(region, hole)?;
        let mut account = economy.clone();
        let mut next = self.clone();
        account.expense_in(
            LedgerCategory::Construction,
            quote.construction_silver,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        let id = next.petroleum.next_id()?;
        next.petroleum.wells.insert(
            id,
            OilWell {
                id,
                hole,
                structure,
                position,
                construction_silver: quote.construction_silver,
                start_day: account.day(),
                enabled: true,
                crew_ready_day: None,
                last_oil_g: 0,
                last_water_g: 0,
                produced_oil_g: 0,
                produced_water_g: 0,
                reason: None,
            },
        );
        next.validate_petroleum(region)?;
        *self = next;
        *economy = account;
        Ok(id)
    }

    fn well_mut(&mut self, id: u64) -> Result<&mut OilWell> {
        self.petroleum
            .wells
            .get_mut(&id)
            .ok_or_else(|| refusal(PetroleumRefusal::UnknownFacility))
    }
    fn pit_mut(&mut self, id: u64) -> Result<&mut BedPit> {
        self.petroleum
            .pits
            .get_mut(&id)
            .ok_or_else(|| refusal(PetroleumRefusal::UnknownFacility))
    }

    pub fn pause_well(&mut self, id: u64) -> Result<()> {
        let well = self.well_mut(id)?;
        well.enabled = false;
        well.crew_ready_day = None;
        well.reason = None;
        Ok(())
    }
    /// 再開 (OPS1): returns the first day it pumps.
    pub fn resume_well(&mut self, id: u64) -> Result<u64> {
        let today = self.day + 1;
        let days = OperationSettings::bundled()?.crew_reassembly_days;
        let well = self.well_mut(id)?;
        if well.enabled {
            return Ok(well.crew_ready_day.unwrap_or(today).max(today));
        }
        let ready = today + days;
        well.enabled = true;
        well.reason = None;
        well.crew_ready_day = (days > 0).then_some(ready);
        Ok(ready)
    }
    /// 撤去: the tank's oil stays where it is.
    pub fn remove_well(&mut self, id: u64) -> Result<()> {
        self.petroleum
            .wells
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| refusal(PetroleumRefusal::UnknownFacility))
    }

    /// 採掘場の見積り (read only).
    pub fn quote_pit(
        &self,
        region: &Region,
        economy: &crate::Economy,
        bed: u32,
        rock_grams_per_day: u64,
    ) -> Result<PitQuote> {
        self.check_region(region)?;
        let record = region
            .petroleum()
            .ok_or_else(|| refusal(PetroleumRefusal::NotDiscovered))?;
        let position = *record
            .discovered_beds(region.truth().day())
            .get(&bed)
            .ok_or_else(|| refusal(PetroleumRefusal::NotDiscovered))?;
        let kind = record
            .system
            .bed(bed)
            .ok_or_else(|| refusal(PetroleumRefusal::NotDiscovered))?
            .kind;
        if self.petroleum.pits.values().any(|p| p.bed == bed) {
            return Err(refusal(PetroleumRefusal::AlreadyWorking));
        }
        if rock_grams_per_day == 0
            || rock_grams_per_day > MineSettings::bundled()?.max_ore_grams_per_day
        {
            return Err(refusal(PetroleumRefusal::InvalidRate));
        }
        let crew = pit_crew(rock_grams_per_day)?;
        let construction = pit_construction(rock_grams_per_day)?;
        Ok(PitQuote {
            bed,
            kind,
            position,
            rock_grams_per_day,
            construction_silver: construction,
            crew_count: crew,
            wages_per_day: economy.labor_quote(crew)?,
            upkeep_per_day: MineSettings::bundled()?.upkeep_per_day(construction)?,
        })
    }

    /// 採掘場を建てる.
    pub fn build_pit_in(
        &mut self,
        region: &Region,
        bed: u32,
        rock_grams_per_day: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_pit(region, economy, bed, rock_grams_per_day)?;
        let mut account = economy.clone();
        let mut next = self.clone();
        account.expense_in(
            LedgerCategory::Construction,
            quote.construction_silver,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        let id = next.petroleum.next_id()?;
        next.petroleum.pits.insert(
            id,
            BedPit {
                id,
                bed,
                kind: quote.kind,
                position: quote.position,
                rock_grams_per_day,
                crew_count: quote.crew_count,
                construction_silver: quote.construction_silver,
                start_day: account.day(),
                enabled: true,
                crew_ready_day: None,
                rate_change: None,
                mined_grams: 0,
                reason: None,
            },
        );
        next.validate_petroleum(region)?;
        *self = next;
        *economy = account;
        Ok(id)
    }

    /// As a mine's: the crew is re-formed before the new rate. Returns its
    /// first day.
    pub fn set_pit_rate(&mut self, id: u64, rock_grams_per_day: u64) -> Result<u64> {
        if rock_grams_per_day == 0
            || rock_grams_per_day > MineSettings::bundled()?.max_ore_grams_per_day
        {
            return Err(refusal(PetroleumRefusal::InvalidRate));
        }
        let today = self.day + 1;
        let from_day = today + OperationSettings::bundled()?.crew_reassembly_days;
        let crew = pit_crew(rock_grams_per_day)?;
        let pit = self.pit_mut(id)?;
        if rock_grams_per_day == pit.rock_grams_per_day {
            pit.rate_change = None;
            return Ok(today);
        }
        pit.rate_change = Some(RateChange {
            ore_grams_per_day: rock_grams_per_day,
            crew_count: crew,
            from_day,
        });
        Ok(from_day)
    }
    pub fn pause_pit(&mut self, id: u64) -> Result<()> {
        let pit = self.pit_mut(id)?;
        pit.enabled = false;
        pit.crew_ready_day = None;
        pit.reason = None;
        Ok(())
    }
    pub fn resume_pit(&mut self, id: u64) -> Result<u64> {
        let today = self.day + 1;
        let days = OperationSettings::bundled()?.crew_reassembly_days;
        let pit = self.pit_mut(id)?;
        if pit.enabled {
            return Ok(pit.crew_ready_day.unwrap_or(today).max(today));
        }
        let ready = today + days;
        pit.enabled = true;
        pit.reason = None;
        pit.crew_ready_day = (days > 0).then_some(ready);
        Ok(ready)
    }
    pub fn remove_pit(&mut self, id: u64) -> Result<()> {
        self.petroleum
            .pits
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| refusal(PetroleumRefusal::UnknownFacility))
    }

    /// Give out `grams` of the crude in the tank filled by well `id` as a
    /// lot (it leaves the account as issued).
    pub fn issue_crude(&mut self, region: &Region, id: u64, grams: u64) -> Result<Lot> {
        let record = region
            .petroleum()
            .ok_or_else(|| error("no petroleum record"))?;
        let tank = self
            .petroleum
            .tanks
            .get_mut(&id)
            .ok_or_else(|| refusal(PetroleumRefusal::UnknownFacility))?;
        ensure(grams > 0 && grams <= tank.grams, "issue exceeds the tank")?;
        let lot = crude_lot(&record.system, tank.structure, grams)?;
        tank.grams -= grams;
        let structure = tank.structure;
        if tank.grams == 0 {
            self.petroleum.tanks.remove(&id);
        }
        *self.petroleum.issued_oil_g.entry(structure).or_default() += grams;
        Ok(lot)
    }

    /// Give out `grams` of the rock piled by pit `id` as a lot.
    pub fn issue_bed_rock(&mut self, region: &Region, id: u64, grams: u64) -> Result<Lot> {
        let record = region
            .petroleum()
            .ok_or_else(|| error("no petroleum record"))?;
        let pile = self
            .petroleum
            .piles
            .get_mut(&id)
            .ok_or_else(|| refusal(PetroleumRefusal::UnknownFacility))?;
        ensure(grams > 0 && grams <= pile.grams, "issue exceeds the pile")?;
        let lot = bed_lot(&record.system, pile.bed, grams)?;
        pile.grams -= grams;
        let bed = pile.bed;
        if pile.grams == 0 {
            self.petroleum.piles.remove(&id);
        }
        *self.petroleum.issued_rock_g.entry(bed).or_default() += grams;
        Ok(lot)
    }

    /// The upkeep of every well and pit today.
    pub(super) fn petroleum_upkeep(&self) -> Result<u64> {
        if self.petroleum.is_idle() {
            return Ok(0);
        }
        let settings = MineSettings::bundled()?;
        self.petroleum
            .wells
            .values()
            .map(|w| w.construction_silver)
            .chain(self.petroleum.pits.values().map(|p| p.construction_silver))
            .try_fold(0u64, |sum, construction| {
                sum.checked_add(settings.upkeep_per_day(construction)?)
                    .ok_or_else(|| error("upkeep overflow"))
            })
    }

    /// One day of the rigs, then the wells, then the pits, each in id order,
    /// after the mines and works (the shared budget).
    #[allow(clippy::too_many_arguments)] // One day's shared accounts.
    pub(super) fn run_petroleum(
        &mut self,
        region: &mut Region,
        next_day: u64,
        labor_rate: u64,
        funds: &mut u64,
        charges: &mut Vec<(LedgerCategory, u64, String)>,
        emissions: &mut Vec<Emission>,
        crews: &mut u64,
    ) -> Result<()> {
        if self.petroleum.is_idle() {
            return Ok(());
        }
        let data = PetroleumData::bundled()?;
        let wages = |crew: u64| {
            crew.checked_mul(labor_rate)
                .ok_or_else(|| error("labor overflow"))
        };
        let fuel = |charges: &mut Vec<(LedgerCategory, u64, String)>, value: u64| {
            if value > 0 {
                charges.push((
                    LedgerCategory::FuelAndRawMaterial,
                    value,
                    crate::saved::material(Material::FuelCarbon).into(),
                ));
            }
        };

        let rigs: Vec<u64> = self.petroleum.rigs.keys().copied().collect();
        for id in rigs {
            let mut rig = self.petroleum.rigs[&id].clone();
            let rules = &data.drilling;
            let hole = region
                .petroleum()
                .and_then(|r| r.hole(rig.hole))
                .ok_or_else(|| error("rig borehole"))?;
            let drilled = hole.drilled_mm;
            let step = region.borehole_next_mm(rig.hole, rules.millimetres_per_day)?;
            let metres = metres_silver(drilled, drilled + step, rules.silver_per_metre);
            let pay = wages(rules.crew)?;
            let total = pay
                .saturating_add(metres)
                .saturating_add(rules.fuel_silver_per_day);
            if total > *funds {
                rig.reason = Some(PetroleumReason::OperatingFunds);
                self.petroleum.rigs.insert(id, rig);
                continue;
            }
            *funds -= total;
            *crews += rules.crew;
            fuel(charges, rules.fuel_silver_per_day);
            if metres > 0 {
                charges.push((
                    LedgerCategory::Construction,
                    metres,
                    crate::saved::LEDGER_CONSTRUCTION.into(),
                ));
            }
            if region.drill_borehole(rig.hole, rules.millimetres_per_day, next_day)? {
                self.petroleum.rigs.remove(&id);
            } else {
                rig.reason = None;
                self.petroleum.rigs.insert(id, rig);
            }
        }

        let wells: Vec<u64> = self.petroleum.wells.keys().copied().collect();
        for id in wells {
            let mut well = self.petroleum.wells[&id].clone();
            let rules = &data.well_operation;
            let reassembling = well.crew_ready_day.is_some_and(|d| next_day < d);
            if !reassembling {
                well.crew_ready_day = None;
            }
            well.last_oil_g = 0;
            well.last_water_g = 0;
            let pay = wages(rules.crew)?;
            if !well.enabled {
                well.reason = None;
            } else if reassembling {
                if pay <= *funds {
                    *funds -= pay;
                    *crews += rules.crew;
                    well.reason = None;
                } else {
                    well.reason = Some(PetroleumReason::OperatingFunds);
                }
            } else if region.well_next_oil_g(well.hole)? == 0 {
                well.reason = Some(PetroleumReason::Exhausted);
            } else {
                let total = pay.saturating_add(rules.pump_fuel_silver_per_day);
                if total > *funds {
                    well.reason = Some(PetroleumReason::OperatingFunds);
                } else {
                    *funds -= total;
                    *crews += rules.crew;
                    fuel(charges, rules.pump_fuel_silver_per_day);
                    let (oil, water) = region.pump_well_day(well.hole)?;
                    well.reason = None;
                    well.last_oil_g = oil;
                    well.last_water_g = water;
                    well.produced_oil_g = well
                        .produced_oil_g
                        .checked_add(oil)
                        .ok_or_else(|| error("well output overflow"))?;
                    well.produced_water_g = well
                        .produced_water_g
                        .checked_add(water)
                        .ok_or_else(|| error("well output overflow"))?;
                    let tank = self.petroleum.tanks.entry(id).or_insert(OilTank {
                        structure: well.structure,
                        position: well.position,
                        grams: 0,
                    });
                    tank.grams = tank
                        .grams
                        .checked_add(oil)
                        .ok_or_else(|| error("tank overflow"))?;
                    if water > 0 {
                        let brine = produced_brine(water, data)?;
                        merge(&mut self.petroleum.brine_released, &brine)?;
                        emissions.push(self.emission_at(
                            id,
                            well.position,
                            "produced-water",
                            brine,
                            next_day,
                        )?);
                    }
                }
            }
            self.petroleum.wells.insert(id, well);
        }

        let pits: Vec<u64> = self.petroleum.pits.keys().copied().collect();
        for id in pits {
            let mut pit = self.petroleum.pits[&id].clone();
            if let Some(change) = pit.rate_change
                && next_day >= change.from_day
            {
                pit.rock_grams_per_day = change.ore_grams_per_day;
                pit.crew_count = change.crew_count;
                pit.rate_change = None;
            }
            let reassembling = pit.crew_ready_day.is_some_and(|d| next_day < d);
            if !reassembling {
                pit.crew_ready_day = None;
            }
            let pay = wages(pit.crew_count)?;
            let remaining = region
                .petroleum()
                .ok_or_else(|| error("pit record"))?
                .bed_remaining_g(pit.bed);
            if !pit.enabled {
                pit.reason = None;
            } else if !reassembling && remaining == 0 {
                pit.reason = Some(PetroleumReason::Exhausted);
            } else if pay > *funds {
                pit.reason = Some(PetroleumReason::OperatingFunds);
            } else {
                *funds -= pay;
                *crews += pit.crew_count;
                pit.reason = None;
                if !reassembling {
                    let dug = region.quarry_bed(pit.bed, pit.rock_grams_per_day)?;
                    pit.mined_grams = pit
                        .mined_grams
                        .checked_add(dug)
                        .ok_or_else(|| error("pit overflow"))?;
                    let pile = self.petroleum.piles.entry(id).or_insert(RockPile {
                        bed: pit.bed,
                        kind: pit.kind,
                        position: pit.position,
                        grams: 0,
                    });
                    pile.grams = pile
                        .grams
                        .checked_add(dug)
                        .ok_or_else(|| error("pile overflow"))?;
                }
            }
            self.petroleum.pits.insert(id, pit);
        }
        Ok(())
    }

    /// Everything taken from the ground is in a tank or pile or has been
    /// given out, and all produced water has been released.
    pub fn petroleum_balanced(&self, region: &Region) -> bool {
        let works = &self.petroleum;
        let Some(record) = region.petroleum() else {
            return works.is_unused();
        };
        let held = |issued: &BTreeMap<u32, u64>, parts: Vec<(u32, u64)>| {
            let mut total: BTreeMap<u32, u128> =
                issued.iter().map(|(&k, &v)| (k, u128::from(v))).collect();
            for (key, grams) in parts {
                *total.entry(key).or_default() += u128::from(grams);
            }
            total.retain(|_, v| *v > 0);
            total
        };
        let taken = |ground: &BTreeMap<u32, u64>| -> BTreeMap<u32, u128> {
            ground
                .iter()
                .filter(|(_, v)| **v > 0)
                .map(|(&k, &v)| (k, u128::from(v)))
                .collect()
        };
        let oil = held(
            &works.issued_oil_g,
            works
                .tanks
                .values()
                .map(|t| (t.structure, t.grams))
                .collect(),
        );
        let rock = held(
            &works.issued_rock_g,
            works.piles.values().map(|p| (p.bed, p.grams)).collect(),
        );
        let water: u128 = record
            .produced_water_g
            .values()
            .map(|&g| u128::from(g))
            .sum();
        let released = Chemical::new("H2O", Phase::Liquid).map(|c| works.brine_released.mass(&c).0);
        oil == taken(&record.produced_oil_g)
            && rock == taken(&record.quarried_g)
            && released.is_ok_and(|r| r == water * 1_000_000)
    }

    /// The petroleum works agree with the region's record.
    pub(super) fn validate_petroleum(&self, region: &Region) -> Result<()> {
        let works = &self.petroleum;
        if works.is_unused() {
            // The record may exist (observed, mapped, or a hole given up).
            return ensure(
                self.petroleum_balanced_unworked(region),
                "petroleum account",
            );
        }
        let record = region
            .petroleum()
            .ok_or_else(|| error("petroleum works without a record"))?;
        let valid_id = |id: u64| id > PETROLEUM_ID_BASE && id <= works.last_id;
        let mut holes = std::collections::BTreeSet::new();
        for (&id, rig) in &works.rigs {
            ensure(
                rig.id == id
                    && valid_id(id)
                    && holes.insert(rig.hole)
                    && record.hole(rig.hole).is_some_and(|h| h.is_open()),
                "rig state",
            )?;
        }
        let mut pumped = std::collections::BTreeSet::new();
        for (&id, well) in &works.wells {
            ensure(
                well.id == id
                    && valid_id(id)
                    && pumped.insert(well.hole)
                    && record.hole(well.hole).is_some_and(|h| {
                        h.position == well.position
                            && h.outcome
                                .as_ref()
                                .and_then(|o| o.well)
                                .is_some_and(|w| w.structure == well.structure)
                    }),
                "well state",
            )?;
        }
        let mut beds = std::collections::BTreeSet::new();
        for (&id, pit) in &works.pits {
            let crew_ok = |rate: u64, crew: u64| -> Result<bool> {
                Ok(rate > 0
                    && rate <= MineSettings::bundled()?.max_ore_grams_per_day
                    && pit_crew(rate)? == crew)
            };
            let change_ok = match pit.rate_change {
                Some(c) => crew_ok(c.ore_grams_per_day, c.crew_count)?,
                None => true,
            };
            ensure(
                pit.id == id
                    && valid_id(id)
                    && beds.insert(pit.bed)
                    && record
                        .system
                        .bed(pit.bed)
                        .is_some_and(|b| b.kind == pit.kind)
                    && crew_ok(pit.rock_grams_per_day, pit.crew_count)?
                    && change_ok,
                "pit state",
            )?;
        }
        ensure(
            works.tanks.iter().all(|(&id, t)| {
                valid_id(id) && t.grams > 0 && record.system.structure(t.structure).is_some()
            }) && works
                .piles
                .iter()
                .all(|(&id, p)| valid_id(id) && p.grams > 0 && record.system.bed(p.bed).is_some()),
            "petroleum stores",
        )?;
        ensure(self.petroleum_balanced(region), "petroleum account")
    }

    /// With no works at all, nothing may have been taken from the ground.
    fn petroleum_balanced_unworked(&self, region: &Region) -> bool {
        region.petroleum().is_none_or(|r| {
            r.produced_oil_g.is_empty() && r.produced_water_g.is_empty() && r.quarried_g.is_empty()
        })
    }
}

/// `water_g` of produced water as brine of NaCl.
fn produced_brine(water_g: u64, data: &PetroleumData) -> Result<Stock> {
    let water = u128::from(water_g);
    Ok(Stock::new([
        (
            Chemical::new("H2O", Phase::Liquid)?,
            Micrograms(water * 1_000_000),
        ),
        (
            Chemical::new("NaCl", Phase::Aqueous)?,
            Micrograms(water * u128::from(data.wells.brine_nacl_mg_per_kg_water)),
        ),
    ])?)
}
