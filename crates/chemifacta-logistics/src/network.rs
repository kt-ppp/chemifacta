use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use crate::routing::RoutingIndex;

use chemifacta_world::{Cell, Position, RegionTruth};
use serde::{Deserialize, Serialize};

use crate::{Catalog, LogisticsError, TransportMode, add, ceil, narrow, require};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LinkId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub position: Position,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkPlan {
    pub id: LinkId,
    pub a: NodeId,
    pub b: NodeId,
    pub mode: TransportMode,
    pub path: Vec<Cell>,
}

/// A sampled terrain profile; generated only from M10's public API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TracePoint {
    pub position: Position,
    pub elevation_mm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub id: LinkId,
    pub a: NodeId,
    pub b: NodeId,
    pub mode: TransportMode,
    pub trace: Vec<TracePoint>,
    pub length_mm: u64,
    pub max_grade_ppm: u32,
    pub capacity_grams_per_day: u64,
    pub construction_microcredits: u64,
}

impl Link {
    pub fn other(&self, node: NodeId) -> Option<NodeId> {
        if node == self.a {
            Some(self.b)
        } else if node == self.b {
            Some(self.a)
        } else {
            None
        }
    }
    pub(crate) fn terrain_factor_ppm(&self, catalog: &Catalog) -> Result<u64, LogisticsError> {
        add(
            1_000_000,
            u64::from(self.max_grade_ppm)
                * u64::from(catalog.mode(self.mode)?.grade_cost_coefficient),
        )
    }
    fn derive(&mut self, catalog: &Catalog) -> Result<(), LogisticsError> {
        require(
            self.a != self.b && self.trace.len() >= 2 && self.trace.len() <= 1_000_000,
            "link endpoints/profile",
        )?;
        let mut length = 0;
        let mut grade = 0;
        for pair in self.trace.windows(2) {
            let dx = u128::from(pair[0].position.x_m.abs_diff(pair[1].position.x_m)) * 1000;
            let dz = u128::from(pair[0].position.z_m.abs_diff(pair[1].position.z_m)) * 1000;
            let dh = u128::from(pair[0].elevation_mm.abs_diff(pair[1].elevation_mm));
            let horizontal = (dx * dx + dz * dz).isqrt();
            require(horizontal > 0, "duplicate profile point")?;
            // Distance is rounded upward by less than one mm per sample.
            let squared = dx * dx + dz * dz + dh * dh;
            let root = squared.isqrt();
            length = add(length, narrow(root + u128::from(root * root != squared))?)?;
            grade = grade.max(ceil(dh * 1_000_000, horizontal)?);
        }
        let mode = catalog.mode(self.mode)?;
        require(
            grade <= u64::from(mode.max_grade_ppm) && length <= 1_000_000_000_000,
            "unsupported link grade/length",
        )?;
        self.length_mm = length;
        self.max_grade_ppm = grade as u32;
        let factor = self.terrain_factor_ppm(catalog)?;
        self.capacity_grams_per_day =
            narrow(u128::from(mode.capacity_grams_per_day) * 1_000_000 / u128::from(factor))?;
        require(self.capacity_grams_per_day > 0, "zero effective capacity")?;
        self.construction_microcredits = ceil(
            u128::from(length)
                * u128::from(mode.construction_microcredits_per_m)
                * u128::from(factor),
            1_000_000_000,
        )?;
        Ok(())
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Network {
    pub(crate) nodes: BTreeMap<NodeId, Node>,
    pub(crate) links: BTreeMap<LinkId, Link>,
    #[serde(skip)]
    adjacency: BTreeMap<NodeId, Vec<LinkId>>,
    #[serde(skip)]
    pub(crate) routing_index: OnceLock<RoutingIndex>,
}

// Derived routing data must not change value equality or serialized state.
impl PartialEq for Network {
    fn eq(&self, other: &Self) -> bool {
        self.nodes == other.nodes && self.links == other.links && self.adjacency == other.adjacency
    }
}
impl Eq for Network {}

impl Network {
    pub fn nodes(&self) -> &BTreeMap<NodeId, Node> {
        &self.nodes
    }
    pub fn links(&self) -> &BTreeMap<LinkId, Link> {
        &self.links
    }
    pub fn add_node(&mut self, node: Node) -> Result<(), LogisticsError> {
        require(!self.nodes.contains_key(&node.id), "duplicate node")?;
        self.routing_index.take();
        self.adjacency.insert(node.id, Vec::new());
        self.nodes.insert(node.id, node);
        Ok(())
    }
    /// Endpoints must be terrain grid positions. Road/rail do not bridge lakes;
    /// waterways follow adjacent river cells or the same lake. River depth,
    /// dredging, towpaths and locks remain explicit scenario assumptions.
    pub fn add_link(
        &mut self,
        world: &RegionTruth,
        catalog: &Catalog,
        plan: LinkPlan,
    ) -> Result<(), LogisticsError> {
        let LinkPlan {
            id,
            a,
            b,
            mode,
            path,
        } = plan;
        require(!self.links.contains_key(&id), "duplicate link")?;
        let terrain = world.terrain();
        let na = self.nodes.get(&a).ok_or(LogisticsError::Missing("node"))?;
        let nb = self.nodes.get(&b).ok_or(LogisticsError::Missing("node"))?;
        require(path.len() >= 2 && path.len() <= 1_000_000, "profile length")?;
        require(
            terrain.position(path[0]) == Some(na.position)
                && terrain.position(path[path.len() - 1]) == Some(nb.position),
            "profile endpoint position",
        )?;
        let lakes = world
            .lakes()
            .iter()
            .map(|l| {
                Ok((
                    l.id,
                    terrain.lake_geometry(l.stock.water)?.surface_elevation_mm,
                    l.stock.water.0 != 0,
                ))
            })
            .collect::<Result<Vec<_>, LogisticsError>>()?;
        let mut trace = Vec::new();
        let mut lake_membership = Vec::new();
        for &cell in &path {
            let position = terrain
                .position(cell)
                .ok_or(LogisticsError::Missing("terrain cell"))?;
            let elevation = terrain
                .elevation_mm(cell)
                .ok_or(LogisticsError::Missing("elevation"))?;
            let lake = lakes
                .iter()
                .find(|(_, level, wet)| *wet && elevation < *level)
                .map(|(id, _, _)| *id);
            if matches!(mode, TransportMode::Road | TransportMode::Rail) {
                require(lake.is_none(), "land route underwater")?;
            }
            let height = if mode == TransportMode::Waterway {
                lakes
                    .iter()
                    .find(|(id, _, _)| Some(*id) == lake)
                    .map_or(elevation, |(_, h, _)| *h)
            } else {
                elevation
            };
            trace.push(TracePoint {
                position,
                elevation_mm: height,
            });
            lake_membership.push(lake);
        }
        for (i, pair) in path.windows(2).enumerate() {
            require(
                pair[0].x.abs_diff(pair[1].x) + pair[0].z.abs_diff(pair[1].z) == 1,
                "profile must sample adjacent grid cells",
            )?;
            if mode == TransportMode::Waterway {
                let lake_connected =
                    lake_membership[i].is_some() && lake_membership[i] == lake_membership[i + 1];
                let river_connected = world.rivers().iter().any(|r| {
                    r.path
                        .windows(2)
                        .any(|p| p == pair || (p[0] == pair[1] && p[1] == pair[0]))
                });
                require(
                    lake_connected || river_connected,
                    "waterway leaves lake/river",
                )?;
            }
        }
        let mut link = Link {
            id,
            a,
            b,
            mode,
            trace,
            length_mm: 0,
            max_grade_ppm: 0,
            capacity_grams_per_day: 0,
            construction_microcredits: 0,
        };
        link.derive(catalog)?;
        self.routing_index.take();
        self.links.insert(id, link);
        for node in [a, b] {
            let edges = self.adjacency.entry(node).or_default();
            edges.push(id);
            edges.sort_unstable();
        }
        Ok(())
    }
    pub(crate) fn rebuild(&mut self, catalog: &Catalog) -> Result<(), LogisticsError> {
        self.routing_index.take();
        self.adjacency = self.nodes.keys().map(|&id| (id, Vec::new())).collect();
        for (&id, node) in &self.nodes {
            require(id == node.id, "node key")?;
        }
        for (&id, link) in &self.links {
            require(id == link.id, "link key")?;
            let a = self
                .nodes
                .get(&link.a)
                .ok_or(LogisticsError::Missing("link node"))?;
            let b = self
                .nodes
                .get(&link.b)
                .ok_or(LogisticsError::Missing("link node"))?;
            require(
                link.trace.first().is_some_and(|p| p.position == a.position)
                    && link.trace.last().is_some_and(|p| p.position == b.position),
                "saved profile endpoints",
            )?;
            let mut derived = link.clone();
            derived.derive(catalog)?;
            require(&derived == link, "altered derived link metrics")?;
            self.adjacency.entry(link.a).or_default().push(id);
            self.adjacency.entry(link.b).or_default().push(id);
        }
        Ok(())
    }
    /// Test/performance fixture covering every above-water terrain grid point.
    /// This constructs hypothetical roads, not pre-existing world infrastructure.
    pub fn regional_roads(world: &RegionTruth, catalog: &Catalog) -> Result<Self, LogisticsError> {
        catalog.mode(TransportMode::Road)?;
        let mut network = Self::default();
        let terrain = world.terrain();
        let mut submerged = BTreeSet::new();
        for lake in world.lakes() {
            if lake.stock.water.0 == 0 {
                continue;
            }
            let level = terrain
                .lake_geometry(lake.stock.water)?
                .surface_elevation_mm;
            submerged.extend(
                terrain
                    .cells()
                    .filter(|&c| terrain.elevation_mm(c).is_some_and(|h| h < level)),
            );
        }
        let id = |c: Cell| NodeId(c.z * terrain.side() + c.x);
        for cell in terrain.cells().filter(|c| !submerged.contains(c)) {
            network.add_node(Node {
                id: id(cell),
                position: terrain
                    .position(cell)
                    .ok_or(LogisticsError::Missing("cell"))?,
            })?;
        }
        // Lakes are fixed during construction. Cache their geometry instead of
        // calling add_link's hydrology scan once per edge.
        let mut next_id = 0_u32;
        for cell in terrain.cells().filter(|c| !submerged.contains(c)) {
            for other in [
                Cell {
                    x: cell.x + 1,
                    z: cell.z,
                },
                Cell {
                    x: cell.x,
                    z: cell.z + 1,
                },
            ] {
                if !network.nodes.contains_key(&id(other))
                    || other.x >= terrain.side()
                    || other.z >= terrain.side()
                {
                    continue;
                }
                let trace = [cell, other]
                    .into_iter()
                    .map(|c| TracePoint {
                        position: terrain.position(c).expect("grid point"),
                        elevation_mm: terrain.elevation_mm(c).expect("grid height"),
                    })
                    .collect();
                let mut link = Link {
                    id: LinkId(next_id),
                    a: id(cell),
                    b: id(other),
                    mode: TransportMode::Road,
                    trace,
                    length_mm: 0,
                    max_grade_ppm: 0,
                    capacity_grams_per_day: 0,
                    construction_microcredits: 0,
                };
                // Steeper cells have no hypothetical road in this fixture.
                if link.derive(catalog).is_err() {
                    continue;
                }
                network.links.insert(link.id, link);
                next_id = next_id.checked_add(1).ok_or(LogisticsError::Overflow)?;
            }
        }
        network.rebuild(catalog)?;
        Ok(network)
    }
}
