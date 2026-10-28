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
            self.side >= 97 && self.side <= 257 && self.side % 2 == 1,
            "generation side must be odd, 97..257",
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
        require(
            (50..=500).contains(&self.annual_precipitation_mm)
                && (800..=2500).contains(&self.annual_evaporation_mm),
            "dry basin climate",
        )?;
        require(self.runoff_per_mille <= 100, "runoff fraction")
    }
}

/// SplitMix64 with explicit wrapping arithmetic, no platform RNG or floats.
fn mix(mut value: u64) -> u64 {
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

fn smooth_noise(seed: u64, x: u32, z: u32, amplitude: u32) -> u32 {
    let sample = |gx: u32, gz: u32| {
        mix(seed ^ (u64::from(gx) << 32) ^ u64::from(gz)) % (u64::from(amplitude) + 1)
    };
    let x0 = x / 8;
    let z0 = z / 8;
    let rx = u64::from(x % 8);
    let rz = u64::from(z % 8);
    ((sample(x0, z0) * (8 - rx) * (8 - rz)
        + sample(x0 + 1, z0) * rx * (8 - rz)
        + sample(x0, z0 + 1) * (8 - rx) * rz
        + sample(x0 + 1, z0 + 1) * rx * rz)
        / 64) as u32
}

pub(crate) fn generate(seed: u64, config: &GenerationConfig) -> Result<RegionTruth, WorldError> {
    config.validate()?;
    let mut rng = Random(seed);
    let center = Cell {
        x: config.side / 2 - 4 + rng.below(9) as u32,
        z: config.side / 2 - 4 + rng.below(9) as u32,
    };
    let mut terrain = Terrain {
        side: config.side,
        spacing_m: config.spacing_m,
        elevations_mm: Vec::new(),
        geology: Vec::new(),
        downstream: Vec::new(),
        sorted_bed_mm: Vec::new(),
    };
    // 1. Terrain. A noisy radial bowl; positive radial slope dominates noise.
    for cell in terrain.cells().collect::<Vec<_>>() {
        let dx = cell.x.abs_diff(center.x);
        let dz = cell.z.abs_diff(center.z);
        let east_spur = cell.x.saturating_sub(center.x + 12) * 2000;
        let north_range = center.z.saturating_sub(cell.z + 25) * 9000;
        let height = config.floor_elevation_mm
            + (dx + dz) * config.ring_slope_mm
            + (dx * dx + dz * dz) * config.quadratic_slope_mm
            + east_spur
            + north_range
            + smooth_noise(seed, cell.x, cell.z, config.noise_amplitude_mm);
        terrain.elevations_mm.push(height);
    }
    // 2. Drainage: steepest of four lower neighbours, stable cell order on ties.
    for cell in terrain.cells().collect::<Vec<_>>() {
        let candidates = [
            cell.x.checked_sub(1).map(|x| Cell { x, z: cell.z }),
            cell.z.checked_sub(1).map(|z| Cell { x: cell.x, z }),
            cell.x.checked_add(1).map(|x| Cell { x, z: cell.z }),
            cell.z.checked_add(1).map(|z| Cell { x: cell.x, z }),
        ];
        let next = candidates
            .into_iter()
            .flatten()
            .filter(|&c| {
                terrain
                    .elevation_mm(c)
                    .is_some_and(|h| Some(h) < terrain.elevation_mm(cell))
            })
            .min_by_key(|&c| (terrain.elevation_mm(c), c));
        terrain.downstream.push(next);
    }
    let floor = terrain
        .elevation_mm(center)
        .ok_or(WorldError::Missing("basin minimum"))?;
    // 3. Fictional lithology follows low depositional basin, east sedimentary
    // hills, southwest buried coal basin, and northern volcanic highlands.
    for cell in terrain.cells().collect::<Vec<_>>() {
        let height = terrain
            .elevation_mm(cell)
            .ok_or(WorldError::Missing("terrain cell"))?;
        let geology = if height < floor + 20_000 {
            Geology::Evaporite
        } else if height < floor + 70_000 {
            Geology::Alluvium
        } else if cell.z + 25 < center.z {
            Geology::Volcanic
        } else if cell.x > center.x + 18 && cell.z + 12 > center.z && cell.z < center.z + 35 {
            Geology::CarbonateHills
        } else if cell.x + 12 < center.x && cell.z > center.z + 14 {
            Geology::CoalBearingSediments
        } else {
            Geology::Sandstone
        };
        terrain.geology.push(geology);
    }
    terrain.rebuild()?;
    let initial_level = floor + config.initial_lake_depth_mm;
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
    let lake_area = terrain.lake_geometry(water)?.surface_area_m2;
    let catchment_area = u64::from(terrain.extent_m())
        .pow(2)
        .checked_sub(lake_area)
        .ok_or(WorldError::Overflow)?;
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
    let concentration_factor =
        u64::from(config.annual_evaporation_mm) * 200 / u64::from(config.annual_precipitation_mm);
    let salts = MassInventory::new(
        weathering
            .iter()
            .map(|(&s, &mg)| {
                Ok((
                    s,
                    Grams(narrow(
                        u128::from(water.0) * u128::from(mg) * u128::from(concentration_factor)
                            / 1000,
                    )?),
                ))
            })
            .collect::<Result<Vec<_>, WorldError>>()?,
    )?;
    let stock = WaterParcel { water, salts };
    stock.validate()?;
    let lake = Lake {
        id: LakeId(1),
        minimum: center,
        initial_stock: stock.clone(),
        stock,
        precipitation_remainder: 0,
        evaporation_remainder: 0,
    };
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
    // 4. Resources are pre-existing finite stocks, not spawned by surveying.
    let mut deposits = Vec::new();
    for (i, (host, mineral, depth, hardness)) in [
        (Geology::CarbonateHills, Mineral::Limestone, 0, 75),
        (Geology::CoalBearingSediments, Mineral::Coal, 25_000, 15),
        (Geology::Volcanic, Mineral::NativeSulfur, 5000, 35),
    ]
    .into_iter()
    .enumerate()
    {
        let candidates: Vec<_> = terrain
            .cells()
            .filter(|&c| terrain.geology_at(c) == Some(host))
            .collect();
        require(!candidates.is_empty(), "missing mineral host")?;
        let cell = candidates[rng.below(candidates.len() as u64) as usize];
        let mass = 1_000_000_000_000 + rng.below(4_000_000_000_001);
        let ppm = match mineral {
            Mineral::Limestone => 850_000 + rng.below(120_001),
            Mineral::Coal => 550_000 + rng.below(200_001),
            Mineral::NativeSulfur => 250_000 + rng.below(300_001),
        };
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
            depth_mm: depth,
            model_uncertainty_ppm: 100_000 + rng.below(200_001) as u32,
            overburden_mm: depth,
            hardness_mpa: hardness,
        });
    }
    let city_cell = rivers
        .first()
        .and_then(|r| r.path.get(r.path.len() / 3))
        .copied()
        .ok_or(WorldError::Missing("city river"))?;
    let city_position = terrain
        .position(city_cell)
        .ok_or(WorldError::Missing("city position"))?;
    let population = 15_000 + rng.below(35_001);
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
        sites: vec![Site {
            id: SiteId(1),
            position: city_position,
            kind: SiteKind::CentralLaboratory,
            facility_ids: Vec::new(),
        }],
        facilities: Vec::new(),
        ledger: BoundaryLedger::default(),
    })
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
