//! T1: the automatic route of a line the player builds (pipeline, wagonway).
//!
//! The line runs over the four-neighbour terrain grid. Each grid step is one
//! M11 link (`Link::derive`: length, grade, terrain factor, capacity and
//! construction cost), so the line's construction cost is the sum of its
//! links' M11 costs and the planner minimizes exactly that sum (integer
//! Dijkstra, ties by cell index, neighbours in a fixed order: deterministic).
//! Steps steeper than the mode's maximum grade are not used. Land modes do
//! not cross lake water (M11's road/rail rule) or the sea; pipelines may run
//! under water (M11). The intermediate points are private nodes of the line:
//! freight enters and leaves only at its two end nodes.
use std::{cmp::Reverse, collections::BinaryHeap};

use crate::{
    Catalog, Link, LinkId, LinkPlan, LogisticsError, Network, Node, NodeId, TracePoint,
    TransportMode, WaterSurface, add, require,
};
use chemifacta_world::{Cell, RegionTruth};

/// A planned line: its grid path and the M11 nodes and links it adds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedLine {
    pub mode: TransportMode,
    /// The one cargo a dedicated line carries (pipelines), else None.
    pub cargo: Option<String>,
    pub from: NodeId,
    pub to: NodeId,
    /// Grid cells from `from` to `to`, four-neighbour steps.
    pub path: Vec<Cell>,
    /// New intermediate nodes, in path order.
    pub nodes: Vec<Node>,
    /// One link per grid step, in path order.
    pub links: Vec<LinkPlan>,
    pub length_mm: u64,
    /// Sum of the links' M11 construction costs (microcredits = µ silver).
    pub construction_microcredits: u64,
    /// Smallest daily capacity (nominal load g/day) of its links.
    pub capacity_grams_per_day: u64,
    pub max_grade_ppm: u32,
    /// BAL7b B2: chosen pipeline bore in mm (`None` for non-pipelines or default).
    pub pipe_diameter_mm: Option<u32>,
}

/// One grid step as an M11 link (derived exactly as `add_link` would).
fn step(
    catalog: &Catalog,
    mode: TransportMode,
    pipe_diameter_mm: Option<u32>,
    points: [(Cell, TracePoint); 2],
) -> Result<Link, LogisticsError> {
    let mut link = Link {
        id: LinkId(0),
        a: NodeId(0),
        b: NodeId(1),
        mode,
        trace: points.iter().map(|(_, p)| p.clone()).collect(),
        length_mm: 0,
        max_grade_ppm: 0,
        capacity_grams_per_day: 0,
        construction_microcredits: 0,
        cargo: None,
        pipe_diameter_mm,
    };
    link.derive(catalog)?;
    Ok(link)
}

/// Plan a line of `mode` between two nodes of `network` (grid points). The
/// new nodes take IDs from `first_node` and the links from `first_link`
/// upward. `NoRoute` when no path within the mode's grade (and, on land,
/// out of the water) joins them.
#[allow(clippy::too_many_arguments)] // Explicit planning inputs.
pub fn plan_line(
    world: &RegionTruth,
    catalog: &Catalog,
    network: &Network,
    mode: TransportMode,
    cargo: Option<&str>,
    from: NodeId,
    to: NodeId,
    first_node: u32,
    first_link: u32,
) -> Result<PlannedLine, LogisticsError> {
    plan_line_with_water(
        world,
        &WaterSurface::of(world)?,
        catalog,
        network,
        mode,
        cargo,
        from,
        to,
        first_node,
        first_link,
    )
}

/// `plan_line` with the water surface of the day given explicitly (T1b: a
/// regional runtime keeps its lake water in the environment, so its world's
/// lakes hold none; the owner passes the lake projection and the sea).
#[allow(clippy::too_many_arguments)] // Explicit planning inputs.
pub fn plan_line_with_water(
    world: &RegionTruth,
    water: &WaterSurface,
    catalog: &Catalog,
    network: &Network,
    mode: TransportMode,
    cargo: Option<&str>,
    from: NodeId,
    to: NodeId,
    first_node: u32,
    first_link: u32,
) -> Result<PlannedLine, LogisticsError> {
    plan_line_with_water_sized(
        world, water, catalog, network, mode, cargo, from, to, first_node, first_link, None,
    )
}

/// `plan_line_with_water` for a specific pipeline bore (`Some(mm)`) or default
/// (`None`). Non-pipeline modes must pass `None`.
#[allow(clippy::too_many_arguments)] // Explicit planning inputs.
pub fn plan_line_with_water_sized(
    world: &RegionTruth,
    water: &WaterSurface,
    catalog: &Catalog,
    network: &Network,
    mode: TransportMode,
    cargo: Option<&str>,
    from: NodeId,
    to: NodeId,
    first_node: u32,
    first_link: u32,
    pipe_diameter_mm: Option<u32>,
) -> Result<PlannedLine, LogisticsError> {
    require(
        matches!(mode, TransportMode::Pipeline | TransportMode::Wagonway),
        "only pipelines and wagonways are built",
    )?;
    if let Some(diameter) = pipe_diameter_mm {
        require(
            mode == TransportMode::Pipeline,
            "pipe diameter requires a pipeline mode",
        )?;
        crate::PipelineCatalog::bundled()?.spec(diameter)?;
    }
    catalog.mode(mode)?;
    if let Some(c) = cargo {
        catalog.cargo(c)?;
    }
    require(from != to, "a line needs two different ends")?;
    let terrain = world.terrain();
    let cell_of = |id: NodeId| -> Result<Cell, LogisticsError> {
        let position = network
            .nodes()
            .get(&id)
            .ok_or(LogisticsError::Missing("node"))?
            .position;
        let cell = terrain
            .cell_at(position)
            .ok_or(LogisticsError::Missing("terrain cell"))?;
        require(
            terrain.position(cell) == Some(position),
            "line ends must be grid points",
        )?;
        Ok(cell)
    };
    let (start, goal) = (cell_of(from)?, cell_of(to)?);
    require(start != goal, "a line needs two different ends")?;
    let side = terrain.side();
    let count = (side as usize) * (side as usize);
    let index = |c: Cell| (c.z * side + c.x) as usize;
    // M11's underwater rule (add_link): below the surface of a lake that
    // holds water, or of the sea, on the day the line is planned.
    let mut points = Vec::with_capacity(count);
    let mut open = Vec::with_capacity(count);
    for z in 0..side {
        for x in 0..side {
            let cell = Cell { x, z };
            let position = terrain
                .position(cell)
                .ok_or(LogisticsError::Missing("terrain cell"))?;
            let elevation = terrain
                .elevation_mm(cell)
                .ok_or(LogisticsError::Missing("elevation"))?;
            open.push(!mode.is_land() || !water.wet(elevation));
            points.push(TracePoint {
                position,
                elevation_mm: elevation,
            });
        }
    }
    require(
        open[index(start)] && open[index(goal)],
        "line end under water",
    )
    .map_err(|_| LogisticsError::NoRoute)?;
    let mut best = vec![u64::MAX; count];
    let mut previous = vec![u32::MAX; count];
    best[index(start)] = 0;
    let mut queue = BinaryHeap::from([Reverse((0_u64, index(start) as u32))]);
    while let Some(Reverse((cost, at))) = queue.pop() {
        let at = at as usize;
        if best[at] != cost {
            continue;
        }
        if at == index(goal) {
            break;
        }
        let here = Cell {
            x: (at as u32) % side,
            z: (at as u32) / side,
        };
        for (dx, dz) in [(-1_i64, 0_i64), (0, -1), (0, 1), (1, 0)] {
            let (x, z) = (i64::from(here.x) + dx, i64::from(here.z) + dz);
            if x < 0 || z < 0 || x >= i64::from(side) || z >= i64::from(side) {
                continue;
            }
            let next = Cell {
                x: x as u32,
                z: z as u32,
            };
            let n = index(next);
            if !open[n] {
                continue;
            }
            // A step steeper than the mode allows is not a candidate.
            let Ok(link) = step(
                catalog,
                mode,
                pipe_diameter_mm,
                [(here, points[at].clone()), (next, points[n].clone())],
            ) else {
                continue;
            };
            let total = add(cost, link.construction_microcredits)?;
            if total < best[n] {
                best[n] = total;
                previous[n] = at as u32;
                queue.push(Reverse((total, n as u32)));
            }
        }
    }
    if best[index(goal)] == u64::MAX {
        return Err(LogisticsError::NoRoute);
    }
    let mut path = vec![goal];
    while *path.last().expect("path") != start {
        let p = previous[index(*path.last().expect("path"))] as usize;
        path.push(Cell {
            x: (p as u32) % side,
            z: (p as u32) / side,
        });
    }
    path.reverse();
    let mut nodes = Vec::new();
    let mut ids = vec![from];
    for (k, &cell) in path[1..path.len() - 1].iter().enumerate() {
        let id = NodeId(
            first_node
                .checked_add(u32::try_from(k).map_err(|_| LogisticsError::Overflow)?)
                .ok_or(LogisticsError::Overflow)?,
        );
        nodes.push(Node {
            id,
            position: points[index(cell)].position,
        });
        ids.push(id);
    }
    ids.push(to);
    let mut links = Vec::new();
    let mut length_mm = 0;
    let mut construction = 0;
    let mut capacity = u64::MAX;
    let mut grade = 0;
    for (k, pair) in path.windows(2).enumerate() {
        let link = step(
            catalog,
            mode,
            pipe_diameter_mm,
            [
                (pair[0], points[index(pair[0])].clone()),
                (pair[1], points[index(pair[1])].clone()),
            ],
        )?;
        length_mm = add(length_mm, link.length_mm)?;
        construction = add(construction, link.construction_microcredits)?;
        capacity = capacity.min(link.capacity_grams_per_day);
        grade = grade.max(link.max_grade_ppm);
        links.push(LinkPlan {
            id: LinkId(
                first_link
                    .checked_add(u32::try_from(k).map_err(|_| LogisticsError::Overflow)?)
                    .ok_or(LogisticsError::Overflow)?,
            ),
            a: ids[k],
            b: ids[k + 1],
            mode,
            path: pair.to_vec(),
        });
    }
    require(
        construction == best[index(goal)],
        "planned cost differs from its links",
    )?;
    Ok(PlannedLine {
        mode,
        cargo: cargo.map(Into::into),
        from,
        to,
        path,
        nodes,
        links,
        length_mm,
        construction_microcredits: construction,
        capacity_grams_per_day: capacity,
        max_grade_ppm: grade,
        pipe_diameter_mm,
    })
}
