//! Production topology: only public geography and retained survey positions.
use crate::{Material, Origin, SiteRules, Terminal};
use chemifacta_logistics::{
    CargoDefinition, CargoState, Catalog, LinkId, LinkPlan, LogisticsError, Network, Node, NodeId,
    TransportMode,
};
use chemifacta_world::{
    Cell, PlayerKnowledge, Property, Region, SiteKind, Substance, SurveyTarget, Terrain,
};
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
    /// whether or not the lake is surveyed (OPS1 water intakes). It is at
    /// the water's edge: not a factory site.
    pub shores: BTreeMap<chemifacta_world::LakeId, NodeId>,
    /// T1b.1: the factory site of every lake shore: the terrain point
    /// nearest the shore point that stands `SiteRules::min_freeboard_mm`
    /// above the day's water (ties: the lower cell). One of `candidates`.
    pub shore_sites: BTreeMap<chemifacta_world::LakeId, NodeId>,
}

/// T1b.1: the lowest elevation (mm) a factory may stand at in `region` on
/// its day: the day's lake (the sea in a coastal region) and sea level plus
/// the bundled freeboard.
pub fn site_floor_mm(region: &Region) -> Result<u32, String> {
    let water = lake_level(region)?.max(region.truth().terrain().sea_level_mm().unwrap_or(0));
    Ok(SiteRules::bundled().map_err(reason)?.floor_mm(water))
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
            // CH1b: lead-chamber raw materials (M11 rules: ore in bulk,
            // nitre in sacks).
            ("pyrite", CargoState::BulkSolid, false),
            ("sodium_nitrate", CargoState::BaggedSolid, false),
            // FAT1d: tallow and coconut oil in liquid barrels; soap in sacks.
            ("tallow", CargoState::Liquid, false),
            ("coconut_oil", CargoState::Liquid, false),
            ("soap", CargoState::BaggedSolid, false),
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
    /// CH1b: `catalog` with every process cargo of `catalog()` it lacks
    /// (definitions only: no transport coefficient changes). A runtime saved
    /// before the lead-chamber cargo adopts them when it first needs them.
    pub fn with_process_cargo(catalog: &Catalog) -> Result<Catalog, String> {
        let mut extended = catalog.clone();
        for cargo in Self::catalog()?.cargo {
            if !extended.cargo.iter().any(|c| c.id == cargo.id) {
                extended.cargo.push(cargo);
            }
        }
        extended.canonical().map_err(reason)
    }
    /// `build` with an explicit catalogue (T1): a regional runtime keeps the
    /// catalogue it was saved with (M11), and its public links must be derived
    /// with the same coefficients.
    pub fn build_with_catalog(
        region: &Region,
        knowledge: &PlayerKnowledge,
        catalog: Catalog,
    ) -> Result<Self, String> {
        Self::build_keeping(region, knowledge, catalog, &[])
    }
    /// `build_with_catalog` that also keeps `kept` on the map (T1c: the ends
    /// of the lines the player built). A kept point the day's map does not
    /// have (an old shore point the water has left or covered) hangs off
    /// the day's nearest shore point by one cart road, as a factory left at
    /// an earlier shore site does (T1b.1).
    pub fn build_keeping(
        region: &Region,
        knowledge: &PlayerKnowledge,
        catalog: Catalog,
        kept: &[chemifacta_world::Position],
    ) -> Result<Self, String> {
        let world = region.truth();
        let terrain = world.terrain();
        let level = lake_level(region)?;
        // CH1b: a runtime saved before the lead-chamber cargo has no pyrite
        // or nitre terminal (its map stays as it was) until it adopts them
        // (`with_process_cargo`).
        let lead_chamber_cargo = catalog.cargo(Material::Pyrite.cargo()).is_ok()
            && catalog.cargo(Material::Nitre.cargo()).is_ok();
        let dry = |cell| terrain.elevation_mm(cell).is_some_and(|h| h >= level);
        // T1b.1: a factory site stands the freeboard above the day's water.
        let floor = site_floor_mm(region)?;
        let site = |cell| terrain.elevation_mm(cell).is_some_and(|h| h >= floor);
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
        let mut candidates: BTreeSet<_> = grid
            .iter()
            .filter(|&(_, &cell)| site(cell))
            .map(|(&id, _)| id)
            .collect();
        let mut terminals = Vec::new();
        let mut shores = BTreeMap::new();
        let mut shore_sites = BTreeMap::new();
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
            shores.insert(lake.id, shore);
            // T1b.1: the intake stays at the water's edge; the factory site
            // moves to the nearest point high enough above the water.
            let at = terrain.position(shore).ok_or("invalid shore position")?;
            let shore_site = terrain
                .cells()
                .filter(|&c| site(c))
                .min_by_key(|&c| (distance2(terrain.position(c).unwrap(), at), c))
                .ok_or("lake has no factory site above the water")?;
            cells.insert(node_id(shore_site), shore_site);
            candidates.insert(node_id(shore_site));
            shore_sites.insert(lake.id, node_id(shore_site));
        }
        for city in world.cities() {
            let cell = terrain
                .cell_at(city.position)
                .ok_or("invalid city position")?;
            if !dry(cell) {
                continue;
            }
            cells.insert(node_id(cell), cell);
            if site(cell) {
                candidates.insert(node_id(cell));
            }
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
            // SALT1b-2 (decision 2): the city merchant sells traditional
            // salt (its composition and price: the regional economy).
            terminals.push(Terminal {
                material: Material::Salt,
                node: node_id(cell),
                origin: Origin::Public,
            });
            // CH1b: the city merchant sells imported nitre.
            if lead_chamber_cargo {
                terminals.push(Terminal {
                    material: Material::Nitre,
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
        // T1b.1: a factory built at a lake shore's site stays on the map
        // after the shore point moves (the water rose or fell): its point
        // hangs off the day's nearest shore point by one cart road. T1c: so
        // does a kept point (a line's end).
        let mut plants = BTreeMap::new();
        for at in world
            .sites()
            .iter()
            .filter(|s| s.kind == SiteKind::IndustrialPlant)
            .map(|s| s.position)
            .chain(kept.iter().copied())
        {
            let cell = terrain.cell_at(at).ok_or("invalid factory position")?;
            if cells.contains_key(&node_id(cell)) {
                continue;
            }
            if let Some(&shore) = shores
                .values()
                .min_by_key(|&&c| (distance2(terrain.position(c).unwrap(), at), c))
            {
                cells.insert(node_id(cell), cell);
                plants.insert(cell, shore);
            }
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
                    let lead_chamber: &[(Substance, &[Material])] = if lead_chamber_cargo {
                        &[
                            (Substance::FeS2, &[Material::Pyrite][..]),
                            (Substance::NaNO3, &[Material::Nitre][..]),
                        ]
                    } else {
                        &[]
                    };
                    for &(substance, materials) in [
                        (Substance::CaCO3, &[Material::Limestone][..]),
                        (
                            Substance::C,
                            &[Material::FuelCarbon, Material::ReducingCarbon][..],
                        ),
                        (Substance::S, &[Material::Sulfur][..]),
                    ]
                    .iter()
                    .chain(lead_chamber)
                    {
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
                        // SALT1b-2: no pure salt at the shore any more (the
                        // complete-separation approximation is gone); salt
                        // is the city merchant's or a saltworks'.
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
        // T1b.1: a lake shore's factory site (and a factory left at an earlier
        // one) hangs off the day's shore point (the intake) by one cart road,
        // so it opens no new way between other points; only if that road
        // cannot be built does it join the grid.
        let mut leaves = leaf_sites(&shores, &shore_sites, &cells, &grid, &terminals);
        leaves.extend(plants);
        for (&id, &cell) in &public_cells {
            if !grid.contains_key(&id) && !leaves.contains_key(&cell) {
                connect_to_grid(terrain, cell, &grid, &mut public_pairs);
            }
        }
        // Keep the public link IDs stable when observations change.
        add_roads(region, &catalog, &mut network, &public_pairs, level)?;
        connect_leaves(region, &catalog, &mut network, &leaves, &grid, level)?;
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
            shore_sites,
        })
    }
}

impl PublicScenario {
    /// MET1d-3 (decision Q1 B): `network` (a public map of `region`, with the
    /// lines built) with each of `points` hung off the public grid by cart
    /// roads to its two nearest grid points, as a surveyed resource point is
    /// joined to the grid. A point whose cell is already a node keeps that
    /// node. Returns the network and each point's node (None: the point is
    /// under the day's water or off the map). A point whose roads cannot be
    /// built keeps its node without links (no route) [provisional: the cart
    /// road model's grade limit].
    pub fn hang_points(
        region: &Region,
        catalog: &Catalog,
        network: &Network,
        points: &[chemifacta_world::Position],
    ) -> Result<(Network, Vec<Option<NodeId>>), String> {
        let terrain = region.truth().terrain();
        let level = lake_level(region)?;
        let node_id = |cell: Cell| NodeId(cell.z * terrain.side() + cell.x);
        let mut grid = BTreeMap::new();
        for z in (0..terrain.side()).step_by(STRIDE as usize) {
            for x in (0..terrain.side()).step_by(STRIDE as usize) {
                let cell = Cell { x, z };
                if network.nodes().contains_key(&node_id(cell)) {
                    grid.insert(node_id(cell), cell);
                }
            }
        }
        let mut out = network.clone();
        let mut nodes = Vec::with_capacity(points.len());
        let mut pairs = BTreeSet::new();
        for &at in points {
            let Some(cell) = terrain.cell_at(at) else {
                nodes.push(None);
                continue;
            };
            if !terrain.elevation_mm(cell).is_some_and(|h| h >= level) {
                nodes.push(None);
                continue;
            }
            let id = node_id(cell);
            if !out.nodes().contains_key(&id) {
                out.add_node(Node {
                    id,
                    position: terrain.position(cell).ok_or("invalid route position")?,
                })
                .map_err(reason)?;
                if !grid.is_empty() {
                    connect_to_grid(terrain, cell, &grid, &mut pairs);
                }
            }
            nodes.push(Some(id));
        }
        add_roads(region, catalog, &mut out, &pairs, level)?;
        Ok((out, nodes))
    }
}

/// T1b.1: the shore sites (site cell -> its shore cell) that are a point of
/// their own: not the shore itself, not a grid point and not a city or an
/// intake.
fn leaf_sites(
    shores: &BTreeMap<chemifacta_world::LakeId, Cell>,
    shore_sites: &BTreeMap<chemifacta_world::LakeId, NodeId>,
    cells: &BTreeMap<NodeId, Cell>,
    grid: &BTreeMap<NodeId, Cell>,
    terminals: &[Terminal],
) -> BTreeMap<Cell, Cell> {
    shore_sites
        .iter()
        .filter(|&(lake, id)| {
            cells[id] != shores[lake]
                && !grid.contains_key(id)
                && !terminals.iter().any(|t| {
                    t.node == *id
                        && matches!(t.origin, Origin::Public)
                        && !matches!(t.material, Material::SolidWaste | Material::LiquidWaste)
                })
        })
        .map(|(lake, id)| (cells[id], shores[lake]))
        .collect()
}

/// The cart road of each leaf site to its shore; a site whose road cannot
/// be built joins the grid as other public points do.
fn connect_leaves(
    region: &Region,
    catalog: &Catalog,
    network: &mut Network,
    leaves: &BTreeMap<Cell, Cell>,
    grid: &BTreeMap<NodeId, Cell>,
    level: u32,
) -> Result<(), String> {
    let terrain = region.truth().terrain();
    let pairs: BTreeSet<_> = leaves
        .iter()
        .map(|(&site, &shore)| (site.min(shore), site.max(shore)))
        .collect();
    add_roads(region, catalog, network, &pairs, level)?;
    let mut fallback = BTreeSet::new();
    for &(a, b) in &pairs {
        if !network.links().contains_key(&road_id(terrain, a, b)) {
            let site = if leaves.contains_key(&a) { a } else { b };
            connect_to_grid(terrain, site, grid, &mut fallback);
        }
    }
    add_roads(region, catalog, network, &fallback, level)
}

fn road_id(terrain: &Terrain, a: Cell, b: Cell) -> LinkId {
    let id = |c: Cell| c.z * terrain.side() + c.x;
    LinkId(id(a).min(id(b)) * terrain.side() * terrain.side() + id(a).max(id(b)))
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
                    id: road_id(terrain, a, b),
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
