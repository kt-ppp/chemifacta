use serde::{Deserialize, Serialize};

use crate::{
    DepositId, Grams, LakeId, MassInventory, SiteId, Substance, WaterLiters, WaterParcel,
    WorldError, narrow, require,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Cell {
    pub x: u32,
    pub z: u32,
}

/// Region-local horizontal metres, independent of any camera/render origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub x_m: u32,
    pub z_m: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Geology {
    Evaporite,
    Alluvium,
    CarbonateHills,
    CoalBearingSediments,
    Sandstone,
    Volcanic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terrain {
    pub(crate) side: u32,
    pub(crate) spacing_m: u32,
    pub(crate) elevations_mm: Vec<u32>,
    pub(crate) geology: Vec<Geology>,
    pub(crate) downstream: Vec<Option<Cell>>,
    /// Derived geometry cache, rebuilt and checked on load, never authoritative.
    #[serde(skip)]
    pub(crate) sorted_bed_mm: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LakeGeometry {
    pub surface_elevation_mm: u32,
    pub surface_area_m2: u64,
    pub capacity: WaterLiters,
    pub spill_elevation_mm: u32,
}

impl Terrain {
    pub fn side(&self) -> u32 {
        self.side
    }
    pub fn spacing_m(&self) -> u32 {
        self.spacing_m
    }
    pub fn extent_m(&self) -> u32 {
        self.side.saturating_sub(1).saturating_mul(self.spacing_m)
    }
    pub fn elevations_mm(&self) -> &[u32] {
        &self.elevations_mm
    }
    pub fn geology_grid(&self) -> &[Geology] {
        &self.geology
    }
    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        (0..self.side).flat_map(|z| (0..self.side).map(move |x| Cell { x, z }))
    }
    pub(crate) fn index(&self, cell: Cell) -> Option<usize> {
        if cell.x >= self.side || cell.z >= self.side {
            return None;
        }
        usize::try_from(u64::from(cell.z) * u64::from(self.side) + u64::from(cell.x)).ok()
    }
    pub fn elevation_mm(&self, cell: Cell) -> Option<u32> {
        self.index(cell)
            .and_then(|i| self.elevations_mm.get(i).copied())
    }
    pub fn geology_at(&self, cell: Cell) -> Option<Geology> {
        self.index(cell).and_then(|i| self.geology.get(i).copied())
    }
    pub fn downstream(&self, cell: Cell) -> Option<Cell> {
        self.index(cell)
            .and_then(|i| self.downstream.get(i).copied().flatten())
    }
    pub fn position(&self, cell: Cell) -> Option<Position> {
        self.index(cell)?;
        Some(Position {
            x_m: cell.x.checked_mul(self.spacing_m)?,
            z_m: cell.z.checked_mul(self.spacing_m)?,
        })
    }
    pub fn cell_at(&self, position: Position) -> Option<Cell> {
        if self.spacing_m == 0 || position.x_m > self.extent_m() || position.z_m > self.extent_m() {
            return None;
        }
        Some(Cell {
            x: position.x_m / self.spacing_m,
            z: position.z_m / self.spacing_m,
        })
    }
    pub fn minimum(&self) -> Result<Cell, WorldError> {
        self.cells()
            .min_by_key(|&cell| self.elevation_mm(cell))
            .ok_or(WorldError::Missing("terrain"))
    }
    pub fn spill_elevation_mm(&self) -> Result<u32, WorldError> {
        let last = self.side.saturating_sub(1);
        (0..self.side)
            .flat_map(|i| {
                [
                    Cell { x: i, z: 0 },
                    Cell { x: i, z: last },
                    Cell { x: 0, z: i },
                    Cell { x: last, z: i },
                ]
            })
            .filter_map(|c| self.elevation_mm(c))
            .min()
            .ok_or(WorldError::Missing("basin rim"))
    }
    pub(crate) fn rebuild(&mut self) -> Result<(), WorldError> {
        require(
            self.side >= 3 && self.side <= 513 && self.spacing_m > 0 && self.spacing_m <= 10_000,
            "grid dimensions",
        )?;
        let len = u64::from(self.side) * u64::from(self.side);
        require(
            self.elevations_mm.len() as u64 == len
                && self.geology.len() as u64 == len
                && self.downstream.len() as u64 == len,
            "grid lengths",
        )?;
        require(
            self.elevations_mm.iter().all(|&h| h <= 20_000_000),
            "terrain height",
        )?;
        let minimum = self.minimum()?;
        require(
            minimum.x > 0
                && minimum.z > 0
                && minimum.x + 1 < self.side
                && minimum.z + 1 < self.side,
            "closed basin minimum",
        )?;
        for cell in self.cells() {
            match self.downstream(cell) {
                Some(next) => {
                    require(
                        u64::from(cell.x.abs_diff(next.x)) + u64::from(cell.z.abs_diff(next.z))
                            == 1,
                        "nonadjacent downstream",
                    )?;
                    require(
                        self.elevation_mm(next)
                            .is_some_and(|h| Some(h) < self.elevation_mm(cell)),
                        "uphill drainage",
                    )?;
                }
                None => require(cell == minimum, "unrouted local sink")?,
            }
        }
        let spill = self.spill_elevation_mm()?;
        self.sorted_bed_mm = self
            .elevations_mm
            .iter()
            .copied()
            .filter(|h| *h < spill)
            .collect();
        self.sorted_bed_mm.sort_unstable();
        Ok(())
    }
    /// Flat-cell hypsometry; one sample represents spacing² m² below the rim.
    /// Surface level is rounded down to mm, but stored water is never rounded.
    pub fn lake_geometry(&self, water: WaterLiters) -> Result<LakeGeometry, WorldError> {
        let spill = self.spill_elevation_mm()?;
        let floor = self
            .sorted_bed_mm
            .first()
            .copied()
            .ok_or(WorldError::Missing("lake bed"))?;
        let cell_area = u128::from(self.spacing_m) * u128::from(self.spacing_m);
        let capacity = narrow(
            self.sorted_bed_mm
                .iter()
                .map(|h| u128::from(spill - h) * cell_area)
                .sum(),
        )?;
        require(water.0 <= capacity, "lake exceeds basin capacity")?;
        if water.0 == 0 {
            return Ok(LakeGeometry {
                surface_elevation_mm: floor,
                surface_area_m2: 0,
                capacity: WaterLiters(capacity),
                spill_elevation_mm: spill,
            });
        }
        let mut count = 0_u128;
        let mut bed_sum = 0_u128;
        for &height in &self.sorted_bed_mm {
            let needed = (u128::from(height) * count - bed_sum) * cell_area;
            if needed >= u128::from(water.0) && count > 0 {
                break;
            }
            count += 1;
            bed_sum += u128::from(height);
        }
        require(count > 0, "empty wetted basin")?;
        let level = (u128::from(water.0) / cell_area + bed_sum) / count;
        Ok(LakeGeometry {
            surface_elevation_mm: u32::try_from(level).map_err(|_| WorldError::Overflow)?,
            surface_area_m2: narrow(count * cell_area)?,
            capacity: WaterLiters(capacity),
            spill_elevation_mm: spill,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mineral {
    Limestone,
    Coal,
    NativeSulfur,
}

impl Mineral {
    pub fn principal_component(self) -> Substance {
        match self {
            Self::Limestone => Substance::CaCO3,
            Self::Coal => Substance::C,
            Self::NativeSulfur => Substance::S,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deposit {
    pub id: DepositId,
    pub position: Position,
    pub mineral: Mineral,
    pub stock: MassInventory,
    pub initial_stock: MassInventory,
    pub depth_mm: u32,
    /// Geological model uncertainty, not information automatically given to a player.
    pub model_uncertainty_ppm: u32,
    /// Provisional engineering inputs, not a fixed location efficiency bonus.
    pub overburden_mm: u32,
    pub hardness_mpa: u32,
    /// Fictional circular surface indication footprint, not a measured reserve
    /// boundary. Old v2 saves retain the former 125 m sampling reach.
    #[serde(
        default = "default_surface_radius_m",
        skip_serializing_if = "is_default_surface_radius_m"
    )]
    pub surface_radius_m: u32,
}

pub(crate) fn default_surface_radius_m() -> u32 {
    125
}

fn is_default_surface_radius_m(radius: &u32) -> bool {
    *radius == default_surface_radius_m()
}

fn empty_mass(inventory: &MassInventory) -> bool {
    inventory.components().is_empty()
}

fn empty_water(parcel: &WaterParcel) -> bool {
    parcel.water.0 == 0 && empty_mass(&parcel.salts)
}

impl Deposit {
    pub fn contains_surface(&self, position: Position) -> bool {
        u128::from(self.position.x_m.abs_diff(position.x_m)).pow(2)
            + u128::from(self.position.z_m.abs_diff(position.z_m)).pow(2)
            <= u128::from(self.surface_radius_m).pow(2)
    }
    pub fn remaining(&self) -> Result<Grams, WorldError> {
        self.stock.total()
    }
    pub fn grade_ppm(&self) -> Result<u32, WorldError> {
        self.stock.fraction_ppm(self.mineral.principal_component())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Climate {
    pub mean_temperature_millikelvin: u32,
    pub annual_precipitation_mm: u32,
    pub annual_evaporation_mm: u32,
    pub seasonal_temperature_amplitude_millikelvin: u32,
}

impl Climate {
    /// Provisional 364-day triangular temperature cycle; hydrology uses annual
    /// mean rates / 365 with retained division remainders, not this cycle.
    pub fn temperature_millikelvin(&self, day: u64) -> u32 {
        let phase = (day % 364) as i64;
        let triangle = if phase < 182 {
            phase * 2 - 182
        } else {
            546 - phase * 2
        };
        (i64::from(self.mean_temperature_millikelvin)
            + i64::from(self.seasonal_temperature_amplitude_millikelvin) * triangle / 182)
            as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lake {
    pub id: LakeId,
    pub minimum: Cell,
    pub stock: WaterParcel,
    pub initial_stock: WaterParcel,
    pub(crate) precipitation_remainder: u64,
    pub(crate) evaporation_remainder: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct River {
    pub id: u32,
    pub path: Vec<Cell>,
    pub destination: LakeId,
    /// Last cell before the basin minimum. Several channel paths can share
    /// this outlet; only the path owning the catchment budget reports discharge.
    pub catchment_outlet: Cell,
    /// Disjoint runoff budget. Zero means an additional merging channel whose
    /// area/flow is already counted by another river with the same outlet.
    pub catchment_area_m2: u64,
    pub runoff_per_mille: u32,
    /// Fictional weathering flux, mg neutral salts per litre of runoff.
    pub weathering_mg_per_liter: std::collections::BTreeMap<Substance, u32>,
    pub last_daily_flow: WaterParcel,
    pub(crate) runoff_remainder: u64,
    pub(crate) solute_remainders: std::collections::BTreeMap<Substance, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct City {
    pub id: u32,
    pub position: Position,
    pub population: u64,
    /// Provisional demand in grams/day; no market/economy is simulated yet.
    pub demand_grams_per_day: std::collections::BTreeMap<Substance, Grams>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteKind {
    CentralLaboratory,
    FieldStation,
    PilotPlant,
    IndustrialPlant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    pub id: SiteId,
    pub position: Position,
    pub kind: SiteKind,
    pub facility_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facility {
    pub id: u64,
    pub site: SiteId,
    pub position: Position,
}

/// Cumulative accounting totals, not additional physical inventories.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundaryLedger {
    pub water_in: WaterLiters,
    pub water_evaporated: WaterLiters,
    pub water_extracted: WaterLiters,
    pub water_spilled: WaterLiters,
    pub salts_in: MassInventory,
    pub salts_extracted: MassInventory,
    pub salts_spilled: MassInventory,
    pub ore_extracted: MassInventory,
    /// Background rock/soil is outside the finite deposit model. Sampling
    /// imports a small aliquot and immediately transfers it to the caller.
    #[serde(default, skip_serializing_if = "empty_mass")]
    pub surface_solids_in: MassInventory,
    #[serde(default, skip_serializing_if = "empty_mass")]
    pub surface_solids_extracted: MassInventory,
    /// Standalone-world river water is a throughflow, not a second stored lake.
    /// These matched boundaries account for aliquots taken from that throughflow.
    #[serde(default, skip_serializing_if = "empty_water")]
    pub river_samples_in: WaterParcel,
    #[serde(default, skip_serializing_if = "empty_water")]
    pub river_samples_extracted: WaterParcel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionTruth {
    pub(crate) seed: u64,
    pub(crate) day: u64,
    pub(crate) terrain: Terrain,
    pub(crate) climate: Climate,
    pub(crate) lakes: Vec<Lake>,
    pub(crate) rivers: Vec<River>,
    pub(crate) deposits: Vec<Deposit>,
    pub(crate) cities: Vec<City>,
    pub(crate) sites: Vec<Site>,
    pub(crate) facilities: Vec<Facility>,
    pub(crate) ledger: BoundaryLedger,
}

impl RegionTruth {
    pub fn seed(&self) -> u64 {
        self.seed
    }
    pub fn day(&self) -> u64 {
        self.day
    }
    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }
    pub fn climate(&self) -> &Climate {
        &self.climate
    }
    pub fn lakes(&self) -> &[Lake] {
        &self.lakes
    }
    pub fn rivers(&self) -> &[River] {
        &self.rivers
    }
    pub fn deposits(&self) -> &[Deposit] {
        &self.deposits
    }
    pub fn cities(&self) -> &[City] {
        &self.cities
    }
    pub fn sites(&self) -> &[Site] {
        &self.sites
    }
    pub fn facilities(&self) -> &[Facility] {
        &self.facilities
    }
    pub fn ledger(&self) -> &BoundaryLedger {
        &self.ledger
    }
}
