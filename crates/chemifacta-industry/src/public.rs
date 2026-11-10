//! Production topology: only public geography and retained survey positions.
use crate::{Material, Origin, Terminal};
use chemifacta_logistics::{
    CargoDefinition, CargoState, Catalog, LinkId, LinkPlan, LogisticsError, Network, Node, NodeId,
    TransportMode,
};
use chemifacta_world::{Cell, PlayerKnowledge, Property, Region, Substance, SurveyTarget, Terrain};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
const STRIDE: u32 = 40;
fn reason(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn ensure(ok: bool, message: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(message.into()) }
}
fn distance2(a: chemifacta_world::Position, b: chemifacta_world::Position) -> u64 {
    u64::from(a.x_m.abs_diff(b.x_m)).pow(2) + u64::from(a.z_m.abs_diff(b.z_m)).pow(2)
}
fn lake_level(region: &Region) -> Result<u32, String> {
    region
        .truth()
        .terrain()
        .lake_geometry(region.lake_water_projection())
        .map(|g| g.surface_elevation_mm)
        .map_err(reason)
}
pub struct PublicScenario {
    pub network: Network,
    pub catalog: Catalog,
    pub terminals: Vec<Terminal>,
    pub candidates: Vec<NodeId>,
    /// The mapped shore point of every lake (the sea in a coastal region),
    /// whether or not the lake is surveyed (OPS1 water intakes).
    pub shores: BTreeMap<chemifacta_world::LakeId, NodeId>,
}

impl PublicScenario {
    pub fn build(region: &Region, knowledge: &PlayerKnowledge) -> Result<Self, String> {
        Self::build_with_catalog(region, knowledge, Self::catalog()?)
    }
    /// The bundled M11 catalogue plus the process cargo of the factories
    /// (the catalogue a new regional runtime starts with).
    pub fn catalog() -> Result<Catalog, String> {
        let mut catalog = Catalog::bundled().map_err(reason)?;
        for (id, state, corrosive) in [
            (
                "recovered_hydrochloric_acid",
                CargoState::CorrosiveLiquid,
                true,
            ),
            ("soda_residue", CargoState::BulkSolid, false),
            ("soda_effluent", CargoState::CorrosiveLiquid, true),
        ] {
            catalog.cargo.push(CargoDefinition {
                id: id.into(),
                state,
                corrosive,
                temperature_mk: 298150,
                pressure_pa: 101325,
            });
        }
        Ok(catalog)
    }
    /// `build` with an explicit catalogue (T1): a regional runtime keeps the
    /// catalogue it was saved with (M11), and its public links must be derived
    /// with the same coefficients.
    pub fn build_with_catalog(
        region: &Region,
        knowledge: &PlayerKnowledge,
        catalog: Catalog,
    ) -> Result<Self, String> {
        let world = region.truth();
        let terrain = world.terrain();
        let level = lake_level(region)?;
        let dry = |cell| terrain.elevation_mm(cell).is_some_and(|h| h >= level);
        let node_id = |cell: Cell| NodeId(cell.z * terrain.side() + cell.x);
        let mut cells = BTreeMap::new();
        for z in (0..terrain.side()).step_by(STRIDE as usize) {
            for x in (0..terrain.side()).step_by(STRIDE as usize) {
                let cell = Cell { x, z };
                if dry(cell) {
                    cells.insert(node_id(cell), cell);
                }
            }
        }
        let grid = cells.clone();
        ensure(!grid.is_empty(), "public map has no candidate points")?;
        let mut candidates: BTreeSet<_> = grid.keys().copied().collect();
        let mut terminals = Vec::new();
        let mut shores = BTreeMap::new();
        // A mapped shoreline is public whether its NaCl composition is known.
        for lake in world.lakes() {
            let center = terrain
                .position(lake.minimum)
                .ok_or("invalid lake position")?;
            let shore = terrain
                .cells()
                .filter(|&c| dry(c))
                .min_by_key(|&c| (distance2(terrain.position(c).unwrap(), center), c))
                .ok_or("lake has no shore")?;
            cells.insert(node_id(shore), shore);
            candidates.insert(node_id(shore));
            shores.insert(lake.id, shore);
        }
        for city in world.cities() {
            let cell = terrain
                .cell_at(city.position)
                .ok_or("invalid city position")?;
            if !dry(cell) {
                continue;
            }
            cells.insert(node_id(cell), cell);
            candidates.insert(node_id(cell));
            for material in [
                Material::Product,
                Material::Ammonia,
                Material::SulfuricAcid,
                Material::CarbonDioxide,
                Material::RecoveredAcid,
            ] {
                terminals.push(Terminal {
                    material,
                    node: node_id(cell),
                    origin: Origin::Public,
                });
            }
        }
        let river_cells: BTreeSet<_> = world
            .rivers()
            .iter()
            .flat_map(|r| r.path.iter().copied())
            .filter(|&c| dry(c))
            .collect();
        let intakes: BTreeSet<_> = grid
            .values()
            .filter_map(|&cell| {
                river_cells
                    .iter()
                    .min_by_key(|&&c| {
                        (
                            distance2(
                                terrain.position(c).unwrap(),
                                terrain.position(cell).unwrap(),
                            ),
                            c,
                        )
                    })
                    .copied()
            })
            .collect();
        for cell in intakes {
            cells.insert(node_id(cell), cell);
            terminals.push(Terminal {
                material: Material::Water,
                node: node_id(cell),
                origin: Origin::Public,
            });
        }
        let public_cells = cells.clone();
        let mut pipes = BTreeSet::new();
        let mut latest = BTreeMap::new();
        for report in knowledge.reports() {
            latest.insert(report.target, report);
        }
        for (&target, report) in &latest {
            let cell = terrain
                .cell_at(report.area.center)
                .ok_or("survey position outside the region")?;
            match target {
                SurveyTarget::Deposit(id) if dry(cell) => {
                    for (substance, materials) in [
                        (Substance::CaCO3, &[Material::Limestone][..]),
                        (
                            Substance::C,
                            &[Material::FuelCarbon, Material::ReducingCarbon][..],
                        ),
                        (Substance::S, &[Material::Sulfur][..]),
                    ] {
                        if knowledge
                            .estimate(target, Property::MassFractionPpm(substance))
                            .is_some_and(|e| e.value > 0)
                        {
                            for &material in materials {
                                cells.insert(node_id(cell), cell);
                                terminals.push(Terminal {
                                    material,
                                    node: node_id(cell),
                                    origin: Origin::Deposit(id),
                                });
                            }
                        }
                    }
                }
                SurveyTarget::Lake(id) => {
                    let known = knowledge
                        .estimate(target, Property::MassFractionPpm(Substance::NaCl))
                        .is_some_and(|e| e.value > 0)
                        && knowledge
                            .estimate(target, Property::BulkSaltMgPerWaterLiter)
                            .is_some_and(|e| e.value > 0);
                    if !known {
                        continue;
                    }
                    if let Some(&shore) = shores.get(&id) {
                        cells.insert(node_id(cell), cell);
                        terminals.push(Terminal {
                            material: Material::Brine,
                            node: node_id(cell),
                            origin: Origin::Lake(id),
                        });
                        terminals.push(Terminal {
                            material: Material::Salt,
                            node: node_id(shore),
                            origin: Origin::Lake(id),
                        });
                        if cell != shore && !dry(cell) {
                            pipes.insert((cell, shore));
                        }
                    }
                }
                _ => {}
            }
        }

        for &node in &candidates {
            for material in [Material::SolidWaste, Material::LiquidWaste] {
                terminals.push(Terminal {
                    material,
                    node,
                    origin: Origin::Public,
                });
            }
        }

        let mut network = Network::default();
        for (&id, &cell) in &cells {
            network
                .add_node(Node {
                    id,
                    position: terrain.position(cell).ok_or("invalid route position")?,
                })
                .map_err(reason)?;
        }
        let mut public_pairs = BTreeSet::new();
        for &cell in grid.values() {
            for other in [
                Cell {
                    x: cell.x + STRIDE,
                    z: cell.z,
                },
                Cell {
                    x: cell.x,
                    z: cell.z + STRIDE,
                },
            ] {
                if other.x < terrain.side()
                    && other.z < terrain.side()
                    && grid.contains_key(&node_id(other))
                {
                    public_pairs.insert((cell, other));
                }
            }
        }
        for (&id, &cell) in &public_cells {
            if !grid.contains_key(&id) {
                connect_to_grid(terrain, cell, &grid, &mut public_pairs);
            }
        }
        // Keep the public link IDs stable when observations change.
        add_roads(region, &catalog, &mut network, &public_pairs, level)?;
        let mut resource_pairs = BTreeSet::new();
        for (&id, &cell) in &cells {
            if !public_cells.contains_key(&id) && dry(cell) {
                connect_to_grid(terrain, cell, &grid, &mut resource_pairs);
            }
        }
        add_roads(region, &catalog, &mut network, &resource_pairs, level)?;
        for (a, b) in pipes {
            let path = land_path(terrain.side(), a, b, |_| true)
                .ok_or("cannot build the intake pipeline")?;
            network
                .add_link(
                    world,
                    &catalog,
                    LinkPlan {
                        id: LinkId(
                            1_000_000_000
                                + node_id(a).0.min(node_id(b).0) * terrain.side() * terrain.side()
                                + node_id(a).0.max(node_id(b).0),
                        ),
                        a: node_id(a),
                        b: node_id(b),
                        mode: TransportMode::Pipeline,
                        path,
                    },
                )
                .map_err(reason)?;
        }
        Ok(Self {
            network,
            catalog,
            terminals,
            candidates: candidates.into_iter().collect(),
            shores: shores
                .into_iter()
                .map(|(id, cell)| (id, node_id(cell)))
                .collect(),
        })
    }
}

fn connect_to_grid(
    terrain: &Terrain,
    cell: Cell,
    grid: &BTreeMap<NodeId, Cell>,
    pairs: &mut BTreeSet<(Cell, Cell)>,
) {
    let mut nearest: Vec<_> = grid.values().copied().collect();
    nearest.sort_by_key(|&c| {
        (
            distance2(
                terrain.position(c).unwrap(),
                terrain.position(cell).unwrap(),
            ),
            c,
        )
    });
    for other in nearest.into_iter().take(2) {
        if cell != other {
            pairs.insert((cell.min(other), cell.max(other)));
        }
    }
}

fn add_roads(
    region: &Region,
    catalog: &Catalog,
    network: &mut Network,
    pairs: &BTreeSet<(Cell, Cell)>,
    level: u32,
) -> Result<(), String> {
    let world = region.truth();
    let terrain = world.terrain();
    for &(a, b) in pairs {
        if let Some(path) = land_path(terrain.side(), a, b, |c| {
            terrain.elevation_mm(c).is_some_and(|h| h >= level)
        }) {
            let id = |c: Cell| NodeId(c.z * terrain.side() + c.x);
            match network.add_link(
                world,
                catalog,
                LinkPlan {
                    id: LinkId(
                        id(a).0.min(id(b).0) * terrain.side() * terrain.side()
                            + id(a).0.max(id(b).0),
                    ),
                    a: id(a),
                    b: id(b),
                    mode: TransportMode::Road,
                    path,
                },
            ) {
                Ok(()) => {}
                // A terrain grade outside the provisional road model leaves no
                // fabricated straight-line fallback. Evaluator may reject it.
                Err(LogisticsError::Invalid(_)) => {}
                Err(e) => return Err(reason(e)),
            }
        }
    }
    Ok(())
}

fn land_path(side: u32, from: Cell, to: Cell, allowed: impl Fn(Cell) -> bool) -> Option<Vec<Cell>> {
    if !allowed(from) || !allowed(to) {
        return None;
    }
    let index = |c: Cell| (c.z * side + c.x) as usize;
    let mut previous = vec![None; (side * side) as usize];
    previous[index(from)] = Some(from);
    let mut queue = VecDeque::from([from]);
    while let Some(c) = queue.pop_front() {
        if c == to {
            break;
        }
        for (dx, dz) in [(-1, 0), (0, -1), (0, 1), (1, 0)] {
            let (x, z) = (i64::from(c.x) + dx, i64::from(c.z) + dz);
            if x < 0 || z < 0 || x >= i64::from(side) || z >= i64::from(side) {
                continue;
            }
            let n = Cell {
                x: x as u32,
                z: z as u32,
            };
            if previous[index(n)].is_none() && allowed(n) {
                previous[index(n)] = Some(c);
                queue.push_back(n);
            }
        }
    }
    previous[index(to)]?;
    let mut path = vec![to];
    while *path.last()? != from {
        path.push(previous[index(*path.last()?)]?);
    }
    path.reverse();
    Some(path)
}
