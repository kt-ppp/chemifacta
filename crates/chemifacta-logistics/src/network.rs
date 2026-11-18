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
    /// T1: the only cargo a dedicated line carries (a player pipeline is
    /// built for one liquid). None: every compatible cargo. Omitted when
    /// None, so links saved before T1 keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cargo: Option<String>,
    /// BAL7b B2: selected nominal bore in mm for a flow-sized pipeline; `None`
    /// keeps legacy saves and the default 150 mm catalog benchmark verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pipe_diameter_mm: Option<u32>,
}

impl Link {
    /// Whether this link may carry `cargo` at all (its dedication only; the
    /// container rules are checked separately).
    pub fn carries(&self, cargo: &str) -> bool {
        self.cargo.as_deref().is_none_or(|c| c == cargo)
    }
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
    pub(crate) fn derive(&mut self, catalog: &Catalog) -> Result<(), LogisticsError> {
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
        let rates = crate::effective_link_rates(mode, self.pipe_diameter_mm)?;
        require(
            grade <= u64::from(mode.max_grade_ppm) && length <= 1_000_000_000_000,
            "unsupported link grade/length",
        )?;
        self.length_mm = length;
        self.max_grade_ppm = grade as u32;
        let factor = self.terrain_factor_ppm(catalog)?;
        self.capacity_grams_per_day =
            narrow(u128::from(rates.capacity_grams_per_day) * 1_000_000 / u128::from(factor))?;
        require(self.capacity_grams_per_day > 0, "zero effective capacity")?;
        // T1: construction has its own grade coefficient (BAL4); equal to
        // the haulage one for every M11 mode, so their links do not change.
        let construction_factor = add(
            1_000_000,
            u64::from(self.max_grade_ppm) * u64::from(mode.construction_grade_coefficient()),
        )?;
        self.construction_microcredits = ceil(
            u128::from(length)
                * u128::from(rates.construction_microcredits_per_m)
                * u128::from(construction_factor),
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
        self.add_dedicated_link(world, catalog, plan, None)
    }
    /// `add_link` for a line that carries only `cargo` (T1: a player
    /// pipeline built for one liquid). None is `add_link`.
    pub fn add_dedicated_link(
        &mut self,
        world: &RegionTruth,
        catalog: &Catalog,
        plan: LinkPlan,
        cargo: Option<String>,
    ) -> Result<(), LogisticsError> {
        self.add_dedicated_link_sized(world, catalog, plan, cargo, None)
    }

    /// `add_dedicated_link` with an optional nominal pipeline diameter in mm
    /// (BAL7b B2). `None` preserves default `Catalog` rates.
    pub fn add_dedicated_link_sized(
        &mut self,
        world: &RegionTruth,
        catalog: &Catalog,
        plan: LinkPlan,
        cargo: Option<String>,
        pipe_diameter_mm: Option<u32>,
    ) -> Result<(), LogisticsError> {
        if let Some(c) = &cargo {
            catalog.cargo(c)?;
        }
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
            if mode.is_land() {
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
            cargo,
            pipe_diameter_mm,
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
    /// T1: remove links (a demolished line). Refused for an unknown link.
    /// Callers check first that no shipment uses them (`LogisticsState`).
    pub(crate) fn remove_links(&mut self, links: &[LinkId]) -> Result<(), LogisticsError> {
        for id in links {
            let link = self
                .links
                .remove(id)
                .ok_or(LogisticsError::Missing("link"))?;
            for node in [link.a, link.b] {
                if let Some(edges) = self.adjacency.get_mut(&node) {
                    edges.retain(|e| e != id);
                }
            }
        }
        self.routing_index.take();
        Ok(())
    }
    /// T1: remove nodes that no link touches any more.
    pub(crate) fn remove_nodes(&mut self, nodes: &[NodeId]) -> Result<(), LogisticsError> {
        for id in nodes {
            require(
                self.adjacency.get(id).is_none_or(|e| e.is_empty()),
                "node still has links",
            )?;
            self.nodes
                .remove(id)
                .ok_or(LogisticsError::Missing("node"))?;
            self.adjacency.remove(id);
        }
        self.routing_index.take();
        Ok(())
    }
    /// This network plus the given nodes and links of `other` (T1: the public
    /// map plus the lines the player built), every derived link value
    /// checked against `catalog`. Entries of `other` replace equal IDs.
    pub fn with_parts_of(
        &self,
        other: &Network,
        nodes: impl IntoIterator<Item = NodeId>,
        links: impl IntoIterator<Item = LinkId>,
        catalog: &Catalog,
    ) -> Result<Network, LogisticsError> {
        let mut result = Network {
            nodes: self.nodes.clone(),
            links: self.links.clone(),
            ..Default::default()
        };
        for id in nodes {
            let node = other
                .nodes
                .get(&id)
                .ok_or(LogisticsError::Missing("node"))?;
            result.nodes.insert(id, node.clone());
        }
        for id in links {
            let link = other
                .links
                .get(&id)
                .ok_or(LogisticsError::Missing("link"))?;
            result.links.insert(id, link.clone());
        }
        result.rebuild(catalog)?;
        Ok(result)
    }
    /// T1b: this network without `links` (the open network of a day, see
    /// `submerged_links`). Nodes stay.
    pub fn without_links(
        &self,
        links: &BTreeSet<LinkId>,
        catalog: &Catalog,
    ) -> Result<Network, LogisticsError> {
        let mut result = Network {
            nodes: self.nodes.clone(),
            links: self
                .links
                .iter()
                .filter(|(id, _)| !links.contains(id))
                .map(|(id, link)| (*id, link.clone()))
                .collect(),
            ..Default::default()
        };
        result.rebuild(catalog)?;
        Ok(result)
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
                    cargo: None,
                    pipe_diameter_mm: None,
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
