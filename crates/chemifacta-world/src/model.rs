use std::sync::Arc;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Geology {
    Evaporite,
    Alluvium,
    CarbonateHills,
    CoalBearingSediments,
    Sandstone,
    Volcanic,
    /// Granite (GEO1): an acidic plutonic rock. Appended last so the saved codes of the
    /// older kinds stay the same. Only newly generated coastal regions have it.
    Granite,
}

/// Serialized by `crate::archive` (compact columns since W4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terrain {
    pub(crate) side: u32,
    pub(crate) spacing_m: u32,
    pub(crate) elevations_mm: Arc<Vec<u32>>,
    pub(crate) geology: Arc<Vec<Geology>>,
    pub(crate) downstream: Arc<Vec<Option<Cell>>>,
    /// Open-sea boundary (W1 coastal regions): the region's water body is part
    /// of a sea held at this constant surface elevation. Absent for closed basins,
    /// whose spill level is the lowest rim cell (all pre-W1 saves; not saved).
    pub(crate) sea_level_mm: Option<u32>,
    /// Derived geometry cache, rebuilt and checked on load, never authoritative
    /// (not saved).
    pub(crate) sorted_bed_mm: Arc<Vec<u32>>,
    /// Coast only: (height, quadrature weight 1/2/4 quarters) of every cell
    /// below sea level. Sea cells on the open boundary carry half/quarter area,
    /// exactly like the M10 catchment quadrature, so land + sea = extent².
    /// Not saved.
    pub(crate) sorted_bed_q: Arc<Vec<(u32, u8)>>,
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
    /// Constant sea level of a coastal region, `None` for a closed basin.
    pub fn sea_level_mm(&self) -> Option<u32> {
        self.sea_level_mm
    }
    /// Closed basin: lowest rim cell. Coast: the constant sea level, above which
    /// water leaves through the open sea boundary.
    pub fn spill_elevation_mm(&self) -> Result<u32, WorldError> {
        if let Some(level) = self.sea_level_mm {
            return Ok(level);
        }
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
        match self.sea_level_mm {
            // The deepest sea-floor cell may lie on the open sea boundary.
            Some(level) => require(
                self.elevation_mm(minimum).is_some_and(|h| h < level) && level <= 20_000_000,
                "coastal sea floor below sea level",
            )?,
            None => require(
                minimum.x > 0
                    && minimum.z > 0
                    && minimum.x + 1 < self.side
                    && minimum.z + 1 < self.side,
                "closed basin minimum",
            )?,
        }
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
        let mut sorted_bed_mm: Vec<u32> = self
            .elevations_mm
            .iter()
            .copied()
            .filter(|h| *h < spill)
            .collect();
        sorted_bed_mm.sort_unstable();
        self.sorted_bed_mm = Arc::new(sorted_bed_mm);
        let mut sorted_bed_q = Vec::new();
        if self.sea_level_mm.is_some() {
            require(
                (u64::from(self.spacing_m) * u64::from(self.spacing_m)).is_multiple_of(4),
                "coastal spacing must give quarter-cell areas in whole m²",
            )?;
            let last = self.side - 1;
            sorted_bed_q = self
                .cells()
                .filter_map(|c| {
                    let h = self.elevation_mm(c)?;
                    (h < spill).then(|| {
                        let wx = if c.x == 0 || c.x == last { 1 } else { 2 };
                        let wz = if c.z == 0 || c.z == last { 1 } else { 2 };
                        (h, wx * wz)
                    })
                })
                .collect();
            sorted_bed_q.sort_unstable();
        }
        self.sorted_bed_q = Arc::new(sorted_bed_q);
        Ok(())
    }
    /// Quadrature-weighted hypsometry of an open sea (constant sea level).
    fn sea_geometry(&self, water: WaterLiters, spill: u32) -> Result<LakeGeometry, WorldError> {
        let quarter = u128::from(self.spacing_m) * u128::from(self.spacing_m) / 4;
        let floor = self
            .sorted_bed_q
            .first()
            .map(|b| b.0)
            .ok_or(WorldError::Missing("sea bed"))?;
        let capacity = narrow(
            self.sorted_bed_q
                .iter()
                .map(|&(h, w)| u128::from(spill - h) * quarter * u128::from(w))
                .sum(),
        )?;
        require(water.0 <= capacity, "sea exceeds sea-level capacity")?;
        if water.0 == 0 {
            return Ok(LakeGeometry {
                surface_elevation_mm: floor,
                surface_area_m2: 0,
                capacity: WaterLiters(capacity),
                spill_elevation_mm: spill,
            });
        }
        let mut area = 0_u128;
        let mut weighted = 0_u128;
        for &(height, w) in &*self.sorted_bed_q {
            let needed = u128::from(height) * area - weighted;
            if needed >= u128::from(water.0) && area > 0 {
                break;
            }
            let a = quarter * u128::from(w);
            area += a;
            weighted += u128::from(height) * a;
        }
        let level = (u128::from(water.0) + weighted) / area;
        Ok(LakeGeometry {
            surface_elevation_mm: u32::try_from(level.min(u128::from(spill)))
                .map_err(|_| WorldError::Overflow)?,
            surface_area_m2: narrow(area)?,
            capacity: WaterLiters(capacity),
            spill_elevation_mm: spill,
        })
    }
    /// Flat-cell hypsometry; one sample represents spacing² m² below the rim.
    /// Surface level is rounded down to mm, but stored water is never rounded.
    pub fn lake_geometry(&self, water: WaterLiters) -> Result<LakeGeometry, WorldError> {
        let spill = self.spill_elevation_mm()?;
        if self.sea_level_mm.is_some() {
            return self.sea_geometry(water, spill);
        }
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
        for &height in &*self.sorted_bed_mm {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mineral {
    Limestone,
    Coal,
    NativeSulfur,
    /// Hematite ironstone (Fe2O3 + gangue). W1 coal-and-iron hills.
    Hematite,
    /// Pyrite (FeS2 + gangue) in coal-bearing strata. A sulfur source only via
    /// roasting to SO2, which no current process models (docs/planet/W1.md).
    Pyrite,
    /// Rhyolitic pumice (W1.2 volcanic field): oxide-percent composition,
    /// principal component SiO2 (docs/planet/W1_2.md).
    Pumice,
    /// Kaolinitic clay (W1.2 alluvial plain): kaolinite + quartz silt.
    Clay,
    /// Quartz river sand (W1.2 alluvial plain): SiO2 + kaolinite fines.
    RiverSand,
    /// Nitratine (NaNO3) caliche (W1.2 arid plateau).
    Nitratine,
    /// Borax (Na2B4O7·10H2O) playa evaporite (W1.2 arid plateau).
    Borax,
    /// Atacamite (Cu2Cl(OH)3) copper oxide ore (W1.2 arid plateau).
    Atacamite,
    /// Galena (PbS) lead ore of the carbonate hills, with a trace of silver
    /// sulfide (MET3a-2; docs/process/MET3a-2.md).
    Galena,
    /// Chalcopyrite (CuFeS2) copper sulfide ore of the arid plateau, with
    /// pyrite and a trace of silver sulfide (MET2b-2; docs/process/MET2b-2.md).
    Chalcopyrite,
    /// Uraninite (UO2) of a hydrothermal vein in the carbonate hills, low
    /// grade (NUC1d; docs/process/NUC1d.md). Its decay products are not part
    /// of the deposit's mass: they are made when the ore is dug.
    Uraninite,
    /// Monazite heavy sand of the coast, a phosphate of the light rare earths
    /// with thorium as huttonite (NUC1d).
    Monazite,
    /// Pyrolusite (MnO2) bedded in the sandstone of the coal-and-iron hills,
    /// with a little hematite (ADV1f; docs/process/ADV1f.md).
    Pyrolusite,
    /// Nickel sulfide ore (millerite NiS with pyrite) in the volcanic rocks of
    /// the arid plateau (ADV1f; a simplification of a pentlandite-pyrrhotite
    /// ore).
    Millerite,
    /// Karst bauxite of the carbonate hills: gibbsite with a little boehmite,
    /// iron oxide, kaolinite clay and anatase (ELEC4d; docs/process/ELEC4-4.md).
    Bauxite,
    /// Zinc blende (sphalerite ZnS) of the carbonate hills, with a little pyrite
    /// (MET4; docs/process/MET4.md).
    Sphalerite,
    /// Cassiterite (SnO2) lode of the coastal port's hinterland, with arsenopyrite and
    /// hematite. New worlds put it in the granite massif (GEO1b); worlds made before it have it
    /// in sandstone, standing for altered strata around a granite (MET5; docs/process/MET5.md).
    Cassiterite,
    /// Cinnabar (HgS) shallow vein of the volcanic field, with a little pyrite (MET5).
    Cinnabar,
    /// Acanthite (Ag2S) epithermal vein of the volcanic field, with a little chlorargyrite
    /// of the oxidised zone and pyrite (MET6; docs/process/MET6.md).
    Acanthite,
    /// Cassiterite stream tin (SnO2) of the coastal plain below the granite massif: the
    /// placer of the lode's weathered debris, washed down the rivers (GEO1c; Louis 1911 pp.12-13).
    CassiteriteSand,
    /// Pegmatite of the granite massif (GEO1d-4): potash feldspar with some soda feldspar, white
    /// mica and quartz; the raw material of the porcelain body (USGS B2131 rows; docs/process/GEO1d.md).
    Pegmatite,
}

impl Mineral {
    pub fn principal_component(self) -> Substance {
        match self {
            Self::Limestone => Substance::CaCO3,
            Self::Coal => Substance::C,
            Self::NativeSulfur => Substance::S,
            Self::Hematite => Substance::Fe2O3,
            Self::Pyrite => Substance::FeS2,
            Self::Pumice | Self::RiverSand => Substance::SiO2,
            Self::Clay => Substance::Kaolinite,
            Self::Nitratine => Substance::NaNO3,
            Self::Borax => Substance::Borax,
            Self::Atacamite => Substance::Atacamite,
            Self::Galena => Substance::Galena,
            Self::Chalcopyrite => Substance::Chalcopyrite,
            Self::Uraninite => Substance::Uraninite,
            Self::Monazite => Substance::CePO4,
            Self::Pyrolusite => Substance::Pyrolusite,
            Self::Millerite => Substance::Millerite,
            Self::Bauxite => Substance::Gibbsite,
            Self::Sphalerite => Substance::Sphalerite,
            Self::Cassiterite | Self::CassiteriteSand => Substance::Cassiterite,
            Self::Cinnabar => Substance::Cinnabar,
            Self::Acanthite => Substance::SilverSulfide,
            Self::Pegmatite => Substance::Microcline,
        }
    }
    /// Host lithology checked on generation and load (fictional geology rule).
    pub fn host_geology(self) -> Geology {
        match self {
            Self::Limestone | Self::Galena | Self::Uraninite | Self::Bauxite | Self::Sphalerite => {
                Geology::CarbonateHills
            }
            Self::Coal | Self::Pyrite => Geology::CoalBearingSediments,
            Self::NativeSulfur
            | Self::Pumice
            | Self::Atacamite
            | Self::Chalcopyrite
            | Self::Millerite
            | Self::Cinnabar
            | Self::Acanthite => Geology::Volcanic,
            Self::Hematite | Self::Pyrolusite => Geology::Sandstone,
            // GEO1b: a newly generated tin lode lies in the granite massif (vein tin; Louis 1911
            // pp.12-13). The lode of an older save lies in sandstone: see `accepts_host`.
            Self::Cassiterite | Self::Pegmatite => Geology::Granite,
            Self::Clay
            | Self::RiverSand
            | Self::Nitratine
            | Self::Monazite
            | Self::CassiteriteSand => Geology::Alluvium,
            Self::Borax => Geology::Evaporite,
        }
    }
}

impl Mineral {
    /// The rocks a deposit of this mineral may lie in when a world is checked (on load and on
    /// every step): the rock new worlds give it, and for the tin lode also the sandstone of the
    /// worlds made before GEO1 (their lode was a simplification, docs/process/MET5.md).
    pub fn accepts_host(self, geology: Geology) -> bool {
        geology == self.host_geology()
            || (self == Self::Cassiterite && geology == Geology::Sandstone)
    }
}

/// Planet region kinds (docs/design/phase3-planet.md). W1 implemented the
/// first three generation rules, W1.2 the other three (docs/planet/W1_2.md).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionKind {
    #[default]
    SaltLakeBasin,
    CoastalPort,
    CoalIronHills,
    VolcanicField,
    AlluvialPlain,
    AridPlateau,
}

impl RegionKind {
    pub const ALL: [Self; 6] = [
        Self::SaltLakeBasin,
        Self::CoastalPort,
        Self::CoalIronHills,
        Self::VolcanicField,
        Self::AlluvialPlain,
        Self::AridPlateau,
    ];
    /// Whether this build has a generation rule for the kind.
    pub fn generation_implemented(self) -> bool {
        Self::ALL.contains(&self)
    }
    /// Alluvial plain (W1.2): the basin drains out of the region through its
    /// lowest rim cell; the terminal lake is a small, full flow-through lake.
    pub fn has_open_outlet(self) -> bool {
        self == Self::AlluvialPlain
    }
    pub fn is_salt_lake_basin(&self) -> bool {
        *self == Self::SaltLakeBasin
    }
    /// Stable code for keys and saves (no display text).
    pub fn code(self) -> &'static str {
        match self {
            Self::SaltLakeBasin => "salt_lake_basin",
            Self::CoastalPort => "coastal_port",
            Self::CoalIronHills => "coal_iron_hills",
            Self::VolcanicField => "volcanic_field",
            Self::AlluvialPlain => "alluvial_plain",
            Self::AridPlateau => "arid_plateau",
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
    #[serde(with = "crate::archive::path")]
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

/// Hot spring (W1.2 volcanic field). The emergence point is the source cell of
/// its own spring-brook channel `river` (a zero-area display/sampling path whose
/// composition is the spring water). The discharge is groundwater that is part
/// of the catchment runoff of the branch the spring drains to; its solute flux
/// is added to that branch's weathering composition, so no water or salt is
/// counted twice (docs/planet/W1_2.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotSpring {
    pub id: u32,
    pub position: Position,
    pub river: u32,
    /// Provisional discharge, solvent-water litres per day.
    pub discharge_liters_per_day: u64,
    /// Temperature of the cited analysis (not simulated heat).
    pub temperature_millikelvin: u32,
    /// Neutral-salt allocation of the cited analysis, mg per L of solvent water.
    pub mg_per_liter: std::collections::BTreeMap<Substance, u32>,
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
    /// Coast only: standard seawater entering through the open-ocean boundary
    /// to hold the constant sea level against net evaporation (W1).
    #[serde(default, skip_serializing_if = "empty_water")]
    pub ocean_in: WaterParcel,
    /// MET1b-2 forests: dry wood cut and the regrowth realized between cuts
    /// (a boundary inflow), g. Omitted when zero (older saves keep bytes).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wood_harvested_g: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub forest_growth_g: u64,
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionTruth {
    /// Generation rule. Omitted for the original salt-lake basin, so every
    /// pre-W1 save keeps its exact bytes.
    #[serde(default, skip_serializing_if = "RegionKind::is_salt_lake_basin")]
    pub(crate) kind: RegionKind,
    pub(crate) seed: u64,
    pub(crate) day: u64,
    pub(crate) terrain: Terrain,
    pub(crate) climate: Climate,
    pub(crate) lakes: Vec<Lake>,
    pub(crate) rivers: Vec<River>,
    pub(crate) deposits: Vec<Deposit>,
    /// Hot springs (W1.2 volcanic field only). Omitted when empty, so every
    /// earlier save keeps its exact bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) springs: Vec<HotSpring>,
    pub(crate) cities: Vec<City>,
    pub(crate) sites: Vec<Site>,
    pub(crate) facilities: Vec<Facility>,
    pub(crate) ledger: BoundaryLedger,
    /// MET1b-2 forest cuts by cell index (row-major). Omitted when empty, so
    /// every earlier save keeps its exact bytes; absent cells are mature.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) forest_cuts: std::collections::BTreeMap<u32, crate::ForestCut>,
}

impl RegionTruth {
    pub fn kind(&self) -> RegionKind {
        self.kind
    }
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
    pub fn springs(&self) -> &[HotSpring] {
        &self.springs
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
