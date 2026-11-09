use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerationConfig {
    pub side: u32,
    pub spacing_m: u32,
    pub floor_elevation_mm: u32,
    pub ring_slope_mm: u32,
    pub quadratic_slope_mm: u32,
    pub noise_amplitude_mm: u32,
    pub initial_lake_depth_mm: u32,
    pub mean_temperature_millikelvin: u32,
    pub annual_precipitation_mm: u32,
    pub annual_evaporation_mm: u32,
    pub seasonal_temperature_amplitude_millikelvin: u32,
    pub runoff_per_mille: u32,
    /// Generation rule (W1). Defaults to the original salt-lake basin.
    #[serde(default, skip_serializing_if = "RegionKind::is_salt_lake_basin")]
    pub kind: RegionKind,
    /// Fixed trading-city population; `None` keeps the M10 seeded draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub population: Option<u64>,
    /// Coastal port only: constant sea surface above the model datum (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sea_level_mm: Option<u32>,
    /// Coastal port only: sea-floor depth below sea level at the open edge (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelf_depth_mm: Option<u32>,
}

impl GenerationConfig {
    pub fn bundled() -> Result<Self, WorldError> {
        Self::from_toml(include_str!("../../../data/world/region.toml"))
    }
    pub fn from_toml(text: &str) -> Result<Self, WorldError> {
        let result: Self = toml::from_str(text).map_err(|e| WorldError::Invalid(e.to_string()))?;
        result.validate()?;
        Ok(result)
    }
    pub fn validate(&self) -> Result<(), WorldError> {
        require(
            self.side >= 97 && self.side <= 321 && self.side % 2 == 1,
            "generation side must be odd, 97..321",
        )?;
        require(
            self.spacing_m >= 100 && self.spacing_m <= 1000,
            "generation spacing 100..1000 m",
        )?;
        require(
            self.floor_elevation_mm <= 2_000_000
                && self.ring_slope_mm >= 2000
                && self.ring_slope_mm <= 20_000
                && self.quadratic_slope_mm <= 100,
            "terrain parameters",
        )?;
        require(
            self.noise_amplitude_mm < self.ring_slope_mm
                && self.initial_lake_depth_mm >= 10_000
                && self.initial_lake_depth_mm <= 70_000,
            "noise / lake depth",
        )?;
        require(
            self.mean_temperature_millikelvin >= 270_000
                && self.mean_temperature_millikelvin <= 310_000
                && self.seasonal_temperature_amplitude_millikelvin <= 15_000,
            "climate temperature",
        )?;
        // Humid coasts shed a larger share of rain as runoff than dry basins.
        let max_runoff = if self.kind == RegionKind::CoastalPort {
            600
        } else {
            100
        };
        require(self.runoff_per_mille <= max_runoff, "runoff fraction")?;
        require(
            self.population
                .is_none_or(|p| (1_000..=10_000_000).contains(&p)),
            "city population",
        )?;
        match self.kind {
            RegionKind::SaltLakeBasin | RegionKind::CoalIronHills => {
                require(
                    self.sea_level_mm.is_none() && self.shelf_depth_mm.is_none(),
                    "closed basin has no sea",
                )?;
                require(
                    (50..=500).contains(&self.annual_precipitation_mm)
                        && (800..=2500).contains(&self.annual_evaporation_mm),
                    "dry basin climate",
                )
            }
            RegionKind::CoastalPort => {
                let (Some(level), Some(shelf)) = (self.sea_level_mm, self.shelf_depth_mm) else {
                    return Err(WorldError::Invalid(
                        "coast needs sea level and shelf".into(),
                    ));
                };
                require(
                    (5_000..=200_000).contains(&shelf)
                        && shelf + 1_000 <= level
                        && level <= 500_000,
                    "coastal sea level / shelf depth",
                )?;
                // The in-region sea must lose more water to evaporation than it
                // gains from rain (the catchment check is in generation). The
                // open-ocean boundary then supplies only standard seawater to
                // hold the constant sea level; it never needs an outflow, whose
                // proportional split overflows integer arithmetic at sea volume.
                require(
                    (300..=3000).contains(&self.annual_precipitation_mm)
                        && (200..=2500).contains(&self.annual_evaporation_mm)
                        && self.annual_precipitation_mm < self.annual_evaporation_mm,
                    "coastal sea must be net evaporative",
                )
            }
            kind => Err(WorldError::Unsupported(kind.code())),
        }
    }
}

/// SplitMix64 with explicit wrapping arithmetic, no platform RNG or floats.
pub(crate) fn mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

struct Random(u64);
impl Random {
    fn below(&mut self, exclusive: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        // All callers use a fixed, nonzero bound.
        mix(self.0) % exclusive
    }
}

/// One finite deposit generation rule. Masses, grades and depths are fictional
/// scenario values unless docs/planet/W1.md cites a source (none do yet).
struct DepositRule {
    mineral: Mineral,
    depth_mm: u32,
    hardness_mpa: u32,
    /// Target in 40 km reference coordinates; the nearest host cell is used.
    reference: (u32, u32),
    mass_min_g: u64,
    mass_span_g: u64,
    grade_min_ppm: u64,
    grade_span_ppm: u64,
}

const fn deposit(
    mineral: Mineral,
    depth_mm: u32,
    hardness_mpa: u32,
    reference: (u32, u32),
    mass: (u64, u64),
    grade: (u64, u64),
) -> DepositRule {
    DepositRule {
        mineral,
        depth_mm,
        hardness_mpa,
        reference,
        mass_min_g: mass.0,
        mass_span_g: mass.1,
        grade_min_ppm: grade.0,
        grade_span_ppm: grade.1,
    }
}

/// M10 salt-lake basin (unchanged): limestone, coal, native sulfur.
const SALT_LAKE_DEPOSITS: [DepositRule; 3] = [
    deposit(
        Mineral::Limestone,
        0,
        75,
        (26500, 23000),
        (1_000_000_000_000, 4_000_000_000_000),
        (850_000, 120_000),
    ),
    deposit(
        Mineral::Coal,
        25_000,
        15,
        (14000, 29000),
        (1_000_000_000_000, 4_000_000_000_000),
        (550_000, 200_000),
    ),
    deposit(
        Mineral::NativeSulfur,
        5000,
        35,
        (26000, 11500),
        (1_000_000_000_000, 4_000_000_000_000),
        (250_000, 300_000),
    ),
];

/// W1 coal-and-iron hills (provisional): thick, shallow coal; hematite ironstone
/// in the northern red sandstones; pyrite in the coal measures.
const COAL_HILLS_DEPOSITS: [DepositRule; 4] = [
    deposit(
        Mineral::Limestone,
        0,
        75,
        (27000, 23000),
        (500_000_000_000, 1_500_000_000_000),
        (800_000, 150_000),
    ),
    deposit(
        Mineral::Coal,
        10_000,
        15,
        (15000, 27000),
        (3_000_000_000_000, 5_000_000_000_000),
        (650_000, 200_000),
    ),
    deposit(
        Mineral::Hematite,
        5_000,
        90,
        (19000, 9000),
        (500_000_000_000, 1_500_000_000_000),
        (350_000, 250_000),
    ),
    deposit(
        Mineral::Pyrite,
        30_000,
        60,
        (11000, 22000),
        (200_000_000_000, 800_000_000_000),
        (150_000, 200_000),
    ),
];

/// W1 coastal port (provisional): limestone cliffs on the eastern coast and a
/// small, thinner inland coal measure.
const COAST_DEPOSITS: [DepositRule; 2] = [
    deposit(
        Mineral::Limestone,
        0,
        70,
        (31000, 25000),
        (1_000_000_000_000, 3_000_000_000_000),
        (880_000, 100_000),
    ),
    deposit(
        Mineral::Coal,
        40_000,
        15,
        (9000, 13000),
        (500_000_000_000, 1_500_000_000_000),
        (500_000, 200_000),
    ),
];

impl RegionKind {
    /// Finite deposit minerals the kind's generation rule places, in deposit
    /// id order; empty for kinds without a generation rule.
    pub fn deposit_minerals(self) -> Vec<Mineral> {
        let rules: &[DepositRule] = match self {
            RegionKind::SaltLakeBasin => &SALT_LAKE_DEPOSITS,
            RegionKind::CoalIronHills => &COAL_HILLS_DEPOSITS,
            RegionKind::CoastalPort => &COAST_DEPOSITS,
            _ => &[],
        };
        rules.iter().map(|r| r.mineral).collect()
    }
}

/// Standard seawater (data/world/seawater.toml), mg per kg of solvent water.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seawater {
    classification: String,
    reference_salinity_mg_per_kg_solution: u64,
    mg_per_kg_water: BTreeMap<String, u64>,
}

/// Standard seawater major salts as neutral salts, mg per kg of solvent water
/// (data/world/seawater.toml; Millero et al. 2008 reference composition).
pub fn seawater_mg_per_kg_water() -> Result<BTreeMap<Substance, u64>, WorldError> {
    let data: Seawater = toml::from_str(include_str!("../../../data/world/seawater.toml"))
        .map_err(|e| WorldError::Invalid(e.to_string()))?;
    require(
        !data.classification.is_empty() && data.reference_salinity_mg_per_kg_solution > 0,
        "seawater provenance",
    )?;
    let mut result = BTreeMap::new();
    for (formula, mg) in data.mg_per_kg_water {
        let substance = Substance::ALL
            .into_iter()
            .find(|s| s.formula() == formula && s.is_salt())
            .ok_or(WorldError::Invalid("seawater salt".into()))?;
        require(mg > 0 && mg < 400_000, "seawater concentration")?;
        result.insert(substance, mg);
    }
    require(result.len() == 5, "seawater major salts")?;
    Ok(result)
}

pub(crate) fn generate(seed: u64, config: &GenerationConfig) -> Result<RegionTruth, WorldError> {
    config.validate()?;
    if !config.kind.generation_implemented() {
        return Err(WorldError::Unsupported(config.kind.code()));
    }
    let coast = config.kind == RegionKind::CoastalPort;
    let mut rng = Random(seed);
    let center = Cell {
        x: config.side / 2 - (config.side - 1) / 40 + rng.below(9) as u32 * (config.side - 1) / 160,
        z: config.side / 2 - (config.side - 1) / 40 + rng.below(9) as u32 * (config.side - 1) / 160,
    };
    // A coast drains to its deepest sea-floor cell on the open southern edge.
    let center = if coast {
        Cell {
            x: center.x,
            z: config.side - 1,
        }
    } else {
        center
    };
    let mut terrain = Terrain {
        side: config.side,
        spacing_m: config.spacing_m,
        elevations_mm: Vec::new(),
        geology: Vec::new(),
        downstream: Vec::new(),
        sea_level_mm: if coast { config.sea_level_mm } else { None },
        sorted_bed_mm: Vec::new(),
        sorted_bed_q: Vec::new(),
    };
    // 1. Fault ranges, piedmont fans, terraces and deterministic erosion.
    if coast {
        crate::landscape::sculpt_coast(&mut terrain, center, seed, config);
    } else {
        crate::landscape::sculpt(&mut terrain, center, seed, config);
    }
    let floor = terrain
        .elevation_mm(center)
        .ok_or(WorldError::Missing("basin minimum"))?;
    let scale = (config.side - 1) / 160;
    let scale = scale.max(1);
    let sea = config.sea_level_mm.unwrap_or(0);
    // 3. Fictional lithology follows low depositional basin, east sedimentary
    // hills, southwest buried coal basin, and northern volcanic highlands.
    for cell in terrain.cells().collect::<Vec<_>>() {
        let height = terrain
            .elevation_mm(cell)
            .ok_or(WorldError::Missing("terrain cell"))?;
        let geology = if config.kind == RegionKind::CoalIronHills {
            coal_hills_geology(cell, height, floor, center, scale)
        } else if coast {
            coast_geology(cell, height, sea, center, scale, config.side)
        } else if height < floor + 50_000 {
            Geology::Evaporite
        } else if height < floor + 110_000 {
            Geology::Alluvium
        } else if cell.z + 25 * scale < center.z {
            Geology::Volcanic
        } else if cell.x > center.x + 18 * scale
            && cell.z + 12 * scale > center.z
            && cell.z < center.z + 35 * scale
        {
            Geology::CarbonateHills
        } else if cell.x + 12 * scale < center.x && cell.z > center.z + 14 * scale {
            Geology::CoalBearingSediments
        } else {
            Geology::Sandstone
        };
        terrain.geology.push(geology);
    }
    terrain.rebuild()?;
    let (initial_level, stock) = if coast {
        coast_sea(&terrain, sea)?
    } else {
        basin_lake(&terrain, config, floor)?
    };
    let water = stock.water;
    let lake_area = terrain.lake_geometry(water)?.surface_area_m2;
    let catchment_area = u64::from(terrain.extent_m())
        .pow(2)
        .checked_sub(lake_area)
        .ok_or(WorldError::Overflow)?;
    if coast {
        // Annual sea budget: evaporation must exceed rain on the sea plus all
        // catchment runoff, so the ocean boundary is a pure inflow (see above).
        let sea_loss = u128::from(lake_area)
            * u128::from(config.annual_evaporation_mm - config.annual_precipitation_mm)
            * 1000;
        let runoff = u128::from(catchment_area)
            * u128::from(config.annual_precipitation_mm)
            * u128::from(config.runoff_per_mille);
        require(
            sea_loss > runoff,
            "coastal runoff exceeds sea evaporation deficit",
        )?;
    }
    let lake = Lake {
        id: LakeId(1),
        minimum: center,
        initial_stock: stock.clone(),
        stock,
        precipitation_remainder: 0,
        evaporation_remainder: 0,
    };
    finish(
        seed,
        config,
        rng,
        terrain,
        center,
        floor,
        initial_level,
        lake,
        catchment_area,
    )
}

/// M10 closed-basin lake: P * runoff * (region area - lake area) = (E - P) *
/// lake area, with inherited salts. Unchanged arithmetic from M10.1.
fn basin_lake(
    terrain: &Terrain,
    config: &GenerationConfig,
    floor: u32,
) -> Result<(u32, WaterParcel), WorldError> {
    // P * runoff * (region area - lake area) = (E - P) * lake area.
    // Pick the nearest discrete hypsometric area below the requested depth cap.
    let effective_rain =
        u64::from(config.annual_precipitation_mm) * u64::from(config.runoff_per_mille);
    let target_area = u64::from(terrain.extent_m()).pow(2) * effective_rain
        / (u64::from(config.annual_evaporation_mm - config.annual_precipitation_mm) * 1000
            + effective_rain)
            .max(1);
    let wet_cells = (target_area / u64::from(config.spacing_m).pow(2)).max(1) as usize;
    let shore = terrain.sorted_bed_mm[wet_cells.min(terrain.sorted_bed_mm.len() - 1)];
    let initial_level = (floor + config.initial_lake_depth_mm)
        .min(shore)
        .max(floor + 1);
    require(
        initial_level < terrain.spill_elevation_mm()?,
        "initial lake below basin rim",
    )?;
    let cell_area = u64::from(config.spacing_m).pow(2);
    let water = WaterLiters(
        terrain
            .elevations_mm
            .iter()
            .map(|&h| u64::from(initial_level.saturating_sub(h)) * cell_area)
            .sum(),
    );
    let geology_count = |g| terrain.geology.iter().filter(|&&v| v == g).count() as u64;
    let grid_count = terrain.geology.len() as u64;
    // Weathering source concentrations are scenario assumptions, not measured
    // solubilities. Evaporation concentrates the inherited closed-basin stock.
    let weathering = BTreeMap::from([
        (
            Substance::NaCl,
            20 + (geology_count(Geology::Evaporite) + geology_count(Geology::Sandstone)) * 120
                / grid_count,
        ),
        (
            Substance::MgCl2,
            5 + geology_count(Geology::Volcanic) * 60 / grid_count,
        ),
        (
            Substance::CaCl2,
            5 + geology_count(Geology::CarbonateHills) * 100 / grid_count,
        ),
        (
            Substance::Na2SO4,
            5 + geology_count(Geology::Evaporite) * 100 / grid_count,
        ),
    ]);
    // Inherited salt inventory is referenced to the standard hydrological
    // footprint, independently of today's wetted area. Climate changes water
    // and concentration, without removing inherited salts during evaporation.
    let reference_cells =
        (u64::from(terrain.extent_m()).pow(2) * 2240 / 972240 / cell_area).max(1) as usize;
    let reference_level = terrain.sorted_bed_mm
        [reference_cells.min(terrain.sorted_bed_mm.len() - 1)]
    .min(floor + config.initial_lake_depth_mm)
    .max(floor + 1);
    let reference_water: u64 = terrain
        .elevations_mm
        .iter()
        .map(|&h| u64::from(reference_level.saturating_sub(h)) * cell_area)
        .sum();
    let concentration_factor =
        u64::from(config.annual_evaporation_mm) * 200 / u64::from(config.annual_precipitation_mm);
    let salts = MassInventory::new(
        weathering
            .iter()
            .map(|(&s, &mg)| {
                Ok((
                    s,
                    Grams(narrow(
                        u128::from(reference_water)
                            * u128::from(mg)
                            * u128::from(concentration_factor)
                            / 1000,
                    )?),
                ))
            })
            .collect::<Result<Vec<_>, WorldError>>()?,
    )?;
    let stock = WaterParcel { water, salts };
    stock.validate()?;
    Ok((initial_level, stock))
}

/// W1 coast: the region's part of the sea is full to the constant sea level,
/// with standard seawater composition (Millero et al. 2008, see seawater.toml).
fn coast_sea(terrain: &Terrain, sea: u32) -> Result<(u32, WaterParcel), WorldError> {
    let water = terrain.lake_geometry(WaterLiters(0))?.capacity;
    require(
        terrain.lake_geometry(water)?.surface_elevation_mm == sea,
        "sea filled to sea level",
    )?;
    // 1 L of solvent water = 1 kg in this hydrology model.
    let stock = crate::seawater(water)?;
    Ok((sea, stock))
}

#[allow(clippy::too_many_arguments)] // One generation pipeline; split only for the water body.
fn finish(
    seed: u64,
    config: &GenerationConfig,
    mut rng: Random,
    terrain: Terrain,
    center: Cell,
    floor: u32,
    initial_level: u32,
    lake: Lake,
    catchment_area: u64,
) -> Result<RegionTruth, WorldError> {
    let coast = config.kind == RegionKind::CoastalPort;
    let cell_area = u64::from(config.spacing_m).pow(2);
    // Partition the actual drainage tree by the last tributary cell before
    // the minimum. Boundary nodes have half/quarter quadrature area, so total
    // catchment area is exactly extent² minus the initial lake footprint.
    let mut outlets: Vec<_> = terrain
        .cells()
        .filter(|&c| terrain.downstream(c) == Some(center))
        .collect();
    outlets.sort_unstable();
    require(!outlets.is_empty(), "basin tributaries")?;
    let mut order: Vec<_> = terrain.cells().collect();
    order.sort_unstable_by_key(|&c| (terrain.elevation_mm(c), c));
    let mut branches = vec![usize::MAX; terrain.elevations_mm.len()];
    let mut areas_quarters = vec![0_u64; outlets.len()];
    let mut sources = outlets.clone();
    let mut host_counts = vec![[0_u64; 6]; outlets.len()];
    for cell in order {
        let Some(next) = terrain.downstream(cell) else {
            continue;
        };
        let branch = if next == center {
            outlets
                .iter()
                .position(|&c| c == cell)
                .ok_or(WorldError::Missing("tributary outlet"))?
        } else {
            *branches
                .get(
                    terrain
                        .index(next)
                        .ok_or(WorldError::Missing("drainage cell"))?,
                )
                .ok_or(WorldError::Missing("drainage branch"))?
        };
        require(branch < outlets.len(), "ordered drainage tree")?;
        let index = terrain
            .index(cell)
            .ok_or(WorldError::Missing("catchment cell"))?;
        branches[index] = branch;
        if terrain.elevation_mm(cell) >= Some(initial_level) {
            let x_weight = if cell.x == 0 || cell.x + 1 == terrain.side {
                1
            } else {
                2
            };
            let z_weight = if cell.z == 0 || cell.z + 1 == terrain.side {
                1
            } else {
                2
            };
            let weight = cell_area * x_weight * z_weight;
            areas_quarters[branch] += weight;
            host_counts[branch][geology_index(
                terrain
                    .geology_at(cell)
                    .ok_or(WorldError::Missing("catchment geology"))?,
            )] += weight;
        }
        if terrain.elevation_mm(cell) > terrain.elevation_mm(sources[branch]) {
            sources[branch] = cell;
        }
    }
    let mut areas: Vec<_> = areas_quarters.iter().map(|a| a / 4).collect();
    let deficit = catchment_area
        .checked_sub(areas.iter().sum())
        .ok_or(WorldError::Invalid("catchment quadrature".into()))?;
    require(deficit <= areas.len() as u64, "catchment area rounding")?;
    for area in areas.iter_mut().take(deficit as usize) {
        *area += 1;
    }
    let mut rivers = Vec::new();
    for (i, source) in sources.into_iter().enumerate() {
        let mut path = vec![source];
        let mut cursor = source;
        while let Some(next) = terrain.downstream(cursor) {
            path.push(next);
            cursor = next;
        }
        require(cursor == center, "river must reach salt lake")?;
        rivers.push(River {
            id: i as u32 + 1,
            path,
            destination: lake.id,
            catchment_outlet: outlets[i],
            catchment_area_m2: areas[i],
            runoff_per_mille: config.runoff_per_mille,
            weathering_mg_per_liter: weathering_composition(&host_counts[i]),
            last_daily_flow: WaterParcel::default(),
            runoff_remainder: 0,
            solute_remainders: BTreeMap::new(),
        });
    }
    // Additional channel heads selected from the post-erosion drainage tree.
    // They share the terminal branch's hydrological budget (zero extra area),
    // avoiding duplicate runoff when several paths merge into a single trunk.
    let mut accumulation = vec![1_u64; terrain.elevations_mm.len()];
    let mut descending: Vec<_> = terrain.cells().collect();
    descending.sort_unstable_by_key(|&c| std::cmp::Reverse((terrain.elevation_mm(c), c)));
    for &cell in &descending {
        if let Some(next) = terrain.downstream(cell) {
            accumulation[terrain.index(next).unwrap()] +=
                accumulation[terrain.index(cell).unwrap()];
        }
    }
    let mut covered: std::collections::BTreeSet<_> =
        rivers.iter().flat_map(|r| r.path.iter().copied()).collect();
    let threshold = (1_500_000 / cell_area).max(4);
    let mut heads: Vec<_> = descending
        .into_iter()
        .filter(|&cell| accumulation[terrain.index(cell).unwrap()] >= threshold)
        .collect();
    heads.sort_unstable_by_key(|&cell| std::cmp::Reverse((terrain.elevation_mm(cell), cell)));
    for source in heads {
        if covered.contains(&source) {
            continue;
        }
        let mut path = vec![source];
        let mut cursor = source;
        let mut fresh = 0;
        while let Some(next) = terrain.downstream(cursor) {
            if !covered.contains(&cursor) {
                fresh += 1;
            }
            path.push(next);
            cursor = next;
        }
        if fresh * config.spacing_m < 1800 {
            continue;
        }
        let outlet = path[path.len() - 2];
        covered.extend(path.iter().copied());
        rivers.push(River {
            id: rivers.len() as u32 + 1,
            path,
            destination: lake.id,
            catchment_outlet: outlet,
            catchment_area_m2: 0,
            runoff_per_mille: config.runoff_per_mille,
            weathering_mg_per_liter: weathering_composition(&[0; 6]),
            last_daily_flow: WaterParcel::default(),
            runoff_remainder: 0,
            solute_remainders: BTreeMap::new(),
        });
        if rivers.len() >= 40 {
            break;
        }
    }
    // 4. Resources are pre-existing finite stocks, not spawned by surveying.
    let rules: &[DepositRule] = match config.kind {
        RegionKind::CoalIronHills => &COAL_HILLS_DEPOSITS,
        RegionKind::CoastalPort => &COAST_DEPOSITS,
        _ => &SALT_LAKE_DEPOSITS,
    };
    let mut deposits = Vec::new();
    for (i, rule) in rules.iter().enumerate() {
        let mineral = rule.mineral;
        let host = mineral.host_geology();
        // M10 kept every host cell; new kinds additionally require dry land
        // well above the water surface (no submerged or shoreline deposits).
        let candidates: Vec<_> = terrain
            .cells()
            .filter(|&c| terrain.geology_at(c) == Some(host))
            .filter(|&c| {
                config.kind.is_salt_lake_basin()
                    || terrain
                        .elevation_mm(c)
                        .is_some_and(|h| h > initial_level + 10_000)
            })
            .collect();
        require(!candidates.is_empty(), "missing mineral host")?;
        let reference = rule.reference;
        let target = Position {
            x_m: ((reference.0 + rng.below(2001) as u32) as u64 * u64::from(terrain.extent_m())
                / 40000) as u32,
            z_m: ((reference.1 + rng.below(2001) as u32) as u64 * u64::from(terrain.extent_m())
                / 40000) as u32,
        };
        let cell = *candidates
            .iter()
            .min_by_key(|&&cell| {
                let p = terrain.position(cell).unwrap();
                u64::from(p.x_m.abs_diff(target.x_m)).pow(2)
                    + u64::from(p.z_m.abs_diff(target.z_m)).pow(2)
            })
            .unwrap();
        let mass = rule.mass_min_g + rng.below(rule.mass_span_g + 1);
        let ppm = rule.grade_min_ppm + rng.below(rule.grade_span_ppm + 1);
        let principal = mass * ppm / 1_000_000;
        let stock = MassInventory::new([
            (mineral.principal_component(), Grams(principal)),
            (Substance::SiO2, Grams(mass - principal)),
        ])?;
        deposits.push(Deposit {
            id: DepositId(i as u64 + 1),
            position: terrain
                .position(cell)
                .ok_or(WorldError::Missing("deposit position"))?,
            mineral,
            initial_stock: stock.clone(),
            stock,
            depth_mm: rule.depth_mm,
            model_uncertainty_ppm: 100_000 + rng.below(200_001) as u32,
            overburden_mm: rule.depth_mm,
            hardness_mpa: rule.hardness_mpa,
            surface_radius_m: crate::model::default_surface_radius_m(),
        });
    }
    // A port town sits on a river terrace close to the bay head, a few metres
    // above the sea; inland basins keep the M10.1 southern lowland rule.
    let (low, high, target) = if coast {
        (
            initial_level + 4_000,
            initial_level + 60_000,
            ((config.side - 1) * 175 / 320, (config.side - 1) * 180 / 320),
        )
    } else {
        (
            initial_level + 20_000,
            floor + 230_000,
            ((config.side - 1) / 2, (config.side - 1) * 3 / 4),
        )
    };
    let city_river = terrain
        .cells()
        .filter(|&cell| accumulation[terrain.index(cell).unwrap()] >= (500_000 / cell_area).max(4))
        .filter(|&cell| {
            terrain
                .elevation_mm(cell)
                .is_some_and(|h| h > low && h < high)
        })
        .min_by_key(|cell| {
            let (target_x, target_z) = target;
            (
                cell.x.abs_diff(target_x).pow(2) + cell.z.abs_diff(target_z).pow(2),
                *cell,
            )
        })
        .ok_or(WorldError::Missing("city river"))?;
    // The urban centre can be inland from its riverfront (the settlement is
    // spatially aggregated). Keep the quarter-region trade anchor only when a
    // real drainage channel is within 1.5 km and the centre is dry lowland.
    let anchor = Cell {
        x: target.0,
        z: target.1,
    };
    let near_channel = u64::from(anchor.x.abs_diff(city_river.x)).pow(2)
        + u64::from(anchor.z.abs_diff(city_river.z)).pow(2);
    let city_cell = if near_channel * u64::from(config.spacing_m).pow(2) <= 1500 * 1500
        && terrain
            .elevation_mm(anchor)
            .is_some_and(|h| h > low && h < high)
    {
        anchor
    } else {
        city_river
    };
    if !covered.contains(&city_river) {
        let mut path = vec![city_river];
        let mut cursor = city_river;
        while let Some(next) = terrain.downstream(cursor) {
            path.push(next);
            cursor = next;
        }
        rivers.push(River {
            id: rivers.len() as u32 + 1,
            catchment_outlet: path[path.len() - 2],
            path,
            destination: lake.id,
            catchment_area_m2: 0,
            runoff_per_mille: config.runoff_per_mille,
            weathering_mg_per_liter: weathering_composition(&[0; 6]),
            last_daily_flow: WaterParcel::default(),
            runoff_remainder: 0,
            solute_remainders: BTreeMap::new(),
        });
    }
    let city_position = terrain
        .position(city_cell)
        .ok_or(WorldError::Missing("city position"))?;
    let population = match config.population {
        Some(population) => population,
        None => 15_000 + rng.below(35_001),
    };
    let city = City {
        id: 1,
        position: city_position,
        population,
        demand_grams_per_day: BTreeMap::from([
            (Substance::NaCl, Grams(population * 20)),
            (Substance::CaCO3, Grams(population * 100)),
        ]),
    };
    Ok(RegionTruth {
        kind: config.kind,
        seed,
        day: 0,
        terrain,
        climate: Climate {
            mean_temperature_millikelvin: config.mean_temperature_millikelvin,
            annual_precipitation_mm: config.annual_precipitation_mm,
            annual_evaporation_mm: config.annual_evaporation_mm,
            seasonal_temperature_amplitude_millikelvin: config
                .seasonal_temperature_amplitude_millikelvin,
        },
        lakes: vec![lake],
        rivers,
        deposits,
        cities: vec![city],
        // The founding salt-lake region hosts the central laboratory (M10).
        // Regions of other kinds start without a player site: the planet layer
        // places a base when the player establishes one (W1).
        sites: if config.kind.is_salt_lake_basin() {
            vec![Site {
                id: SiteId(1),
                position: city_position,
                kind: SiteKind::CentralLaboratory,
                facility_ids: Vec::new(),
            }]
        } else {
            Vec::new()
        },
        facilities: Vec::new(),
        ledger: BoundaryLedger::default(),
    })
}

/// W1 coal-and-iron hills (fictional lithology): a small evaporitic lake floor,
/// alluvial valley floors, eastern carbonate hills, northern red sandstone
/// uplands (hematite ironstone host) and broad coal measures elsewhere.
fn coal_hills_geology(cell: Cell, height: u32, floor: u32, center: Cell, scale: u32) -> Geology {
    if height < floor + 25_000 {
        Geology::Evaporite
    } else if height < floor + 80_000 {
        Geology::Alluvium
    } else if cell.x > center.x + 18 * scale
        && cell.z + 12 * scale > center.z
        && cell.z < center.z + 35 * scale
    {
        Geology::CarbonateHills
    } else if cell.z + 25 * scale < center.z {
        Geology::Sandstone
    } else {
        Geology::CoalBearingSediments
    }
}

/// W1 coastal port (fictional lithology) in 125 m reference units: marine
/// sediment below sea level and a low coastal plain, an eastern limestone
/// plateau ending in sea cliffs, inland western coal measures, sandstone hills.
fn coast_geology(
    cell: Cell,
    height: u32,
    sea: u32,
    _center: Cell,
    _scale: u32,
    side: u32,
) -> Geology {
    let x = cell.x * 320 / (side - 1);
    let z = cell.z * 320 / (side - 1);
    if height < sea + 20_000 {
        Geology::Alluvium
    } else if x > 220 && z > 120 {
        Geology::CarbonateHills
    } else if x < 125 && z > 40 && z < 160 {
        Geology::CoalBearingSediments
    } else {
        Geology::Sandstone
    }
}

fn geology_index(geology: Geology) -> usize {
    match geology {
        Geology::Evaporite => 0,
        Geology::Alluvium => 1,
        Geology::CarbonateHills => 2,
        Geology::CoalBearingSediments => 3,
        Geology::Sandstone => 4,
        Geology::Volcanic => 5,
    }
}

fn weathering_composition(counts: &[u64; 6]) -> BTreeMap<Substance, u32> {
    let total = counts.iter().sum::<u64>().max(1);
    BTreeMap::from([
        (
            Substance::NaCl,
            (20 + (counts[0] + counts[4]) * 120 / total) as u32,
        ),
        (Substance::MgCl2, (5 + counts[5] * 60 / total) as u32),
        (Substance::CaCl2, (5 + counts[2] * 100 / total) as u32),
        (Substance::Na2SO4, (5 + counts[0] * 100 / total) as u32),
    ])
}
