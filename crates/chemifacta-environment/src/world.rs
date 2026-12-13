use crate::{
    AirModel, Chemical, Environment, Error, Intake, LandCell, Phase, Point, Result, Stock, Surface,
    SurfaceTarget, WaterKind, WaterNode, ensure,
};
use chemifacta_world::{Cell, Position, RegionTruth};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Stable initial shoreline and drainage mapping, stored with Environment.
/// Water/land geometry does not follow a moving shoreline in this first model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldGrid {
    pub(crate) side: u32,
    pub(crate) spacing_m: u32,
    #[serde(with = "crate::shared")]
    pub(crate) water_nodes: Arc<Vec<u32>>,
    #[serde(with = "crate::shared")]
    pub(crate) land_cells: Arc<Vec<Option<u32>>>,
}
impl WorldGrid {
    pub fn side(&self) -> u32 {
        self.side
    }
    pub fn spacing_m(&self) -> u32 {
        self.spacing_m
    }
    pub fn water_node_at(&self, position: Position) -> Option<u32> {
        self.index(position)
            .and_then(|i| self.water_nodes.get(i).copied())
    }
    pub fn land_cell_at(&self, position: Position) -> Option<u32> {
        self.index(position)
            .and_then(|i| self.land_cells.get(i).copied().flatten())
    }
    fn index(&self, p: Position) -> Option<usize> {
        let extent = self.side.checked_sub(1)?.checked_mul(self.spacing_m)?;
        if p.x_m > extent || p.z_m > extent {
            return None;
        }
        Some((p.z_m / self.spacing_m * self.side + p.x_m / self.spacing_m) as usize)
    }
    pub(crate) fn validate(&self, env: &Environment) -> Result<()> {
        ensure(
            (3..=513).contains(&self.side)
                && self.spacing_m > 0
                && self.spacing_m <= 10000
                && self.water_nodes.len() == self.side as usize * self.side as usize
                && self.land_cells.len() == self.water_nodes.len(),
            "world grid shape",
        )?;
        ensure(
            self.water_nodes
                .iter()
                .all(|&id| env.contains_water_node(id))
                && self
                    .land_cells
                    .iter()
                    .flatten()
                    .all(|&id| env.contains_land_cell(id)),
            "world grid references",
        )
    }
}

/// RES3b: the bicarbonates a limestone catchment gives a river (the
/// temporary hardness of a water). Rock weathering with the carbon dioxide of
/// the soil is an external source, like the neutral salts of `RegionTruth`
/// (not a reaction of the environment). Absent: no bicarbonate (every game
/// begun before RES3b). Values are [暫定]: Ca(HCO3)2 of rivers is some 30 mg/L
/// on igneous ground and 150-300 mg/L on limestone (Livingstone 1963 gives
/// 58 mg/L of HCO3- for the mean river of the world).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HardWater {
    /// mg of Ca(HCO3)2 per litre of runoff on ground without carbonate rock.
    pub base_mg_per_liter: u32,
    /// Added at full cover of carbonate hills (mg/L), scaled by the share of
    /// the region's cells that are carbonate hills.
    pub carbonate_mg_per_liter: u32,
    /// Mg(HCO3)2 per mille of the Ca(HCO3)2 (dolomitic limestone).
    pub magnesium_per_mille: u32,
}

impl HardWater {
    /// (Ca(HCO3)2, Mg(HCO3)2) mg per litre of runoff of a region whose
    /// `carbonate_cells` of `cells` are carbonate hills.
    pub fn concentrations(&self, carbonate_cells: u64, cells: u64) -> (u32, u32) {
        let cells = cells.max(1);
        let ca = u64::from(self.base_mg_per_liter)
            + u64::from(self.carbonate_mg_per_liter) * carbonate_cells / cells;
        let mg = ca * u64::from(self.magnesium_per_mille) / 1000;
        (ca as u32, mg as u32)
    }
}

/// FIX14 (docs/process/FIX14.md): how large a river a town draws its water
/// from. A town keeps a channel node whose daily flow is at least
/// `flow_ratio` times its daily demand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TownWater {
    /// Daily demand per inhabitant, litres. 45 = Rankine, A Manual of Civil
    /// Engineering (1862), Art. 490 p. 731: average domestic use of towns,
    /// 10 imperial gallons.
    pub liters_per_person_day: u32,
    /// Daily flow at the intake over the daily demand (provisional).
    pub flow_ratio: u32,
}

impl Environment {
    /// FIX14: move each city's intake to the channel node nearest the city
    /// whose daily flow (the node's water, one day of runoff at the start)
    /// covers `rule`; where no channel is that large, to the largest (ties:
    /// nearest, then node id). The lake is not a candidate. Only the intake
    /// changes: no water or salt moves.
    pub fn with_town_water(mut self, truth: &RegionTruth, rule: &TownWater) -> Result<Self> {
        let side = truth.terrain().side();
        let channel: BTreeSet<u32> = truth
            .rivers()
            .iter()
            .flat_map(|r| r.path.iter().map(|c| c.z * side + c.x))
            .collect();
        let lake = self.lake_node();
        let mut intakes = Vec::new();
        for city in truth.cities() {
            let need_ug = u128::from(city.population)
                * u128::from(rule.liters_per_person_day)
                * u128::from(rule.flow_ratio)
                * 1_000_000_000;
            // (flow counted up to the need, squared distance, node)
            let mut best: Option<(u128, i128, u32)> = None;
            for &id in &channel {
                let (false, Some(stock), Some(at)) = (
                    lake == Some(id),
                    self.water_node_stock(id),
                    self.water_node_position(id),
                ) else {
                    continue;
                };
                let flow = stock.water_mass().0.min(need_ug);
                let dx = i128::from(at.x_m) - i128::from(city.position.x_m);
                let dz = i128::from(at.z_m) - i128::from(city.position.z_m);
                let distance = dx * dx + dz * dz;
                if best.is_none_or(|(f, d, n)| (f, -d, Reverse(n)) < (flow, -distance, Reverse(id)))
                {
                    best = Some((flow, distance, id));
                }
            }
            let (_, _, water_node) =
                best.ok_or_else(|| Error::Invalid("city has no river intake candidate".into()))?;
            intakes.push(Intake {
                city_id: city.id,
                water_node,
            });
        }
        intakes.sort_by_key(|i| i.city_id);
        self.intakes = Arc::new(intakes);
        Ok(self)
    }
    /// One-time transfer/snapshot of a single M10 closed basin. This object
    /// subsequently owns its lake, channel and land inventories; do not also
    /// advance/extract the same physical water in a separate world simulation.
    /// Does not mutate world, use hidden resource deposits, or apply surveys.
    pub fn from_region(truth: &RegionTruth) -> Result<Self> {
        Self::from_region_with_air(truth, AirModel::bundled()?)
    }
    pub fn from_region_with_air(truth: &RegionTruth, air: AirModel) -> Result<Self> {
        Self::from_region_with(truth, air, None)
    }
    /// `from_region_with_air` with the bicarbonates of RES3b (`None`: none).
    pub fn from_region_with(
        truth: &RegionTruth,
        air: AirModel,
        hard_water: Option<&HardWater>,
    ) -> Result<Self> {
        ensure(
            truth.lakes().len() == 1,
            "adapter supports one closed basin lake",
        )?;
        let terrain = truth.terrain();
        let side = terrain.side();
        let len = side as usize * side as usize;
        let lake_id = u32::try_from(len).map_err(|_| Error::Overflow)?;
        let lake = &truth.lakes()[0];
        let geometry = terrain
            .lake_geometry(lake.stock.water)
            .map_err(|e| Error::Invalid(e.to_string()))?;
        let index = |c: Cell| c.z * side + c.x;
        let cell = |i: u32| Cell {
            x: i % side,
            z: i / side,
        };
        let point = |c: Cell| {
            let p = terrain.position(c).expect("terrain cell");
            Point {
                x_m: i64::from(p.x_m),
                z_m: i64::from(p.z_m),
            }
        };
        let wet = |i: u32| {
            terrain.elevation_mm(cell(i)).expect("cell height") <= geometry.surface_elevation_mm
                || cell(i) == lake.minimum
        };
        let mut sorted: Vec<u32> = (0..lake_id).collect();
        sorted.sort_by_key(|i| (terrain.elevation_mm(cell(*i)), *i));
        let mut owners = vec![None; len];
        let budgets: BTreeMap<u32, _> = truth
            .rivers()
            .iter()
            .filter(|r| r.catchment_area_m2 > 0)
            .map(|r| (index(r.catchment_outlet), r))
            .collect();
        for i in &sorted {
            owners[*i as usize] = if budgets.contains_key(i) {
                Some(*i)
            } else {
                terrain
                    .downstream(cell(*i))
                    .and_then(|d| owners[index(d) as usize])
            };
        }
        // Match each DISJOINT M10 catchment budget. Additional displayed river
        // paths with area=0 never create another input. Partition by cell area.
        let quarter_area = |i: u32| -> u128 {
            let c = cell(i);
            let x = if c.x == 0 || c.x + 1 == side { 1 } else { 2 };
            let z = if c.z == 0 || c.z + 1 == side { 1 } else { 2 };
            u128::from(terrain.spacing_m()).pow(2) * x * z
        };
        let mut area_totals: BTreeMap<u32, u128> = BTreeMap::new();
        for i in 0..lake_id {
            if !wet(i)
                && let Some(owner) = owners[i as usize]
            {
                *area_totals.entry(owner).or_default() += quarter_area(i);
            }
        }
        let mut annual_inputs: BTreeMap<u32, Stock> = BTreeMap::new();
        for (owner, river) in budgets {
            let area = area_totals.get(&owner).copied().unwrap_or(0);
            ensure(area > 0, "empty world catchment")?;
            let total_water = u128::from(river.catchment_area_m2)
                * u128::from(truth.climate().annual_precipitation_mm)
                * u128::from(river.runoff_per_mille)
                * 1_000_000;
            let mut annual = Stock::default();
            annual.add_one(Chemical::water(), total_water)?;
            for (substance, mg_l) in &river.weathering_mg_per_liter {
                annual.add_one(
                    Chemical::new(substance.formula(), Phase::Aqueous)?,
                    total_water
                        .checked_mul(u128::from(*mg_l))
                        .ok_or(Error::Overflow)?
                        / 1_000_000,
                )?;
            }
            if let Some(rule) = hard_water {
                let carbonate = terrain
                    .geology_grid()
                    .iter()
                    .filter(|g| **g == chemifacta_world::Geology::CarbonateHills)
                    .count() as u64;
                let (ca, mg) = rule.concentrations(carbonate, terrain.geology_grid().len() as u64);
                for (formula, mg_l) in [("Ca(HCO3)2", ca), ("Mg(HCO3)2", mg)] {
                    if mg_l > 0 {
                        annual.add_one(
                            Chemical::new(formula, Phase::Aqueous)?,
                            total_water
                                .checked_mul(u128::from(mg_l))
                                .ok_or(Error::Overflow)?
                                / 1_000_000,
                        )?;
                    }
                }
            }
            let members: Vec<u32> = (0..lake_id)
                .filter(|i| !wet(*i) && owners[*i as usize] == Some(owner))
                .collect();
            let mut allocated = Stock::default();
            for i in &members {
                let stock = annual_inputs.entry(*i).or_default();
                for (c, m) in annual.iter() {
                    let share = m.0.checked_mul(quarter_area(*i)).ok_or(Error::Overflow)? / area;
                    stock.add_one(c.clone(), share)?;
                    allocated.add_one(c.clone(), share)?;
                }
            }
            // Assign the small integer partition residual to a fixed cell.
            let first = annual_inputs.entry(members[0]).or_default();
            for (c, m) in annual.iter() {
                first.add_one(c.clone(), m.0 - allocated.mass(c).0)?;
            }
        }
        let mut accumulated: Vec<Stock> = vec![Stock::default(); len];
        for (id, stock) in &annual_inputs {
            accumulated[*id as usize] = stock.clone();
        }
        for i in sorted.iter().rev() {
            if !wet(*i)
                && let Some(next) = terrain.downstream(cell(*i))
            {
                let upstream = accumulated[*i as usize].clone();
                accumulated[index(next) as usize].add(&upstream)?;
            }
        }
        let channel: BTreeSet<u32> = truth
            .rivers()
            .iter()
            .flat_map(|r| r.path.iter().copied())
            .map(index)
            .collect();
        let mut nodes = Vec::new();
        let mut land = Vec::new();
        let mut surfaces = Vec::new();
        let mut grid = WorldGrid {
            side,
            spacing_m: terrain.spacing_m(),
            water_nodes: Arc::new(Vec::with_capacity(len)),
            land_cells: Arc::new(Vec::with_capacity(len)),
        };
        for i in 0..lake_id {
            let position = point(cell(i));
            let area_m2 = u64::try_from(quarter_area(i) / 4).map_err(|_| Error::Overflow)?;
            if wet(i) {
                Arc::make_mut(&mut grid.water_nodes).push(lake_id);
                Arc::make_mut(&mut grid.land_cells).push(None);
                surfaces.push(Surface {
                    position,
                    area_m2: area_m2.max(1),
                    wet: true,
                    target: SurfaceTarget::Water(lake_id),
                });
                continue;
            }
            Arc::make_mut(&mut grid.water_nodes).push(i);
            Arc::make_mut(&mut grid.land_cells).push(Some(i));
            let mut stock = Stock::default();
            // Provisional one-day mixed channel/overland storage, initialized
            // with the same background composition as the contributing runoff.
            // This is explicit additional INITIAL stock, not copied lake water.
            for (chemical, mass) in accumulated[i as usize].iter() {
                stock.add_one(chemical.clone(), mass.0 / 365)?;
            }
            let next = terrain
                .downstream(cell(i))
                .ok_or_else(|| Error::Invalid("unrouted dry cell".into()))?;
            nodes.push(WaterNode {
                id: i,
                position,
                downstream: Some(if wet(index(next)) {
                    lake_id
                } else {
                    index(next)
                }),
                kind: WaterKind::Reach,
                stock,
                annual_input: annual_inputs.remove(&i).unwrap_or_default(),
            });
            land.push(LandCell {
                id: i,
                position,
                stock: Stock::default(),
            });
            surfaces.push(Surface {
                position,
                area_m2: area_m2.max(1),
                wet: channel.contains(&i),
                target: if channel.contains(&i) {
                    SurfaceTarget::Water(i)
                } else {
                    SurfaceTarget::Land(i)
                },
            });
        }
        let mut lake_stock = Stock::water(lake.stock.water.0);
        for (s, m) in lake.stock.salts.components() {
            lake_stock.add_one(
                Chemical::new(s.formula(), Phase::Aqueous)?,
                u128::from(m.0) * 1_000_000,
            )?;
        }
        nodes.push(WaterNode {
            id: lake_id,
            position: point(lake.minimum),
            downstream: None,
            kind: WaterKind::Lake {
                area_m2: geometry.surface_area_m2.max(1),
                annual_rain_mm: truth.climate().annual_precipitation_mm,
                annual_evaporation_mm: truth.climate().annual_evaporation_mm,
                capacity_liters: geometry.capacity.0,
            },
            stock: lake_stock,
            annual_input: Stock::default(),
        });
        let mut intakes = Vec::new();
        for city in truth.cities() {
            let nearest = nodes
                .iter()
                .filter(|n| channel.contains(&n.id) && n.id != lake_id)
                .min_by_key(|n| {
                    let dx = i128::from(n.position.x_m) - i128::from(city.position.x_m);
                    let dz = i128::from(n.position.z_m) - i128::from(city.position.z_m);
                    (dx * dx + dz * dz, n.id)
                })
                .ok_or_else(|| Error::Invalid("city has no river intake candidate".into()))?;
            intakes.push(Intake {
                city_id: city.id,
                water_node: nearest.id,
            });
        }
        let mut env = Self::new(truth.day(), nodes, land, surfaces, intakes, air)?;
        env.world_grid = Some(grid);
        env.validate()?;
        Ok(env)
    }
}
