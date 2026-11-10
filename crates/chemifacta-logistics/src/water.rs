//! T1b: land routes under the water of the day.
//!
//! A lake's level changes from day to day. A road or wagonway link whose
//! trace has a point below the water surface of that day cannot be used that
//! day (M11's underwater rule for land modes, applied every day instead of
//! only when the link is built). Pipelines run under water (M11). Nothing is
//! demolished or repaired: the link opens again when the water falls.
//!
//! A region's public map (cart roads, intake pipes) is rebuilt by its owner
//! for the water of the day; `LogisticsState::refresh_links` brings the
//! saved network to that map, keeping the saved form of every link a lot on
//! its way uses (its route, schedule and cost were fixed at dispatch).
use std::collections::BTreeSet;

use crate::{LinkId, LogisticsError, LogisticsState, Network, require};
use chemifacta_world::RegionTruth;

/// The water surfaces of a region on one day (mm): the level of every lake
/// holding water and the sea level. A point lower than one of them is under
/// water (M11: `elevation < level`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WaterSurface {
    levels_mm: Vec<u32>,
}

impl WaterSurface {
    pub fn new(levels_mm: impl IntoIterator<Item = u32>) -> Self {
        let mut levels_mm: Vec<u32> = levels_mm.into_iter().collect();
        levels_mm.sort_unstable();
        levels_mm.dedup();
        Self { levels_mm }
    }
    /// M11's rule from the world's own lakes (those holding water) and sea.
    /// A region whose lake water is delegated to the environment (a regional
    /// runtime) keeps no water in its lakes: its owner builds the surface
    /// from the lake projection instead.
    pub fn of(world: &RegionTruth) -> Result<Self, LogisticsError> {
        let terrain = world.terrain();
        let mut levels = Vec::new();
        for lake in world.lakes() {
            if lake.stock.water.0 != 0 {
                levels.push(
                    terrain
                        .lake_geometry(lake.stock.water)?
                        .surface_elevation_mm,
                );
            }
        }
        levels.extend(terrain.sea_level_mm());
        Ok(Self::new(levels))
    }
    pub fn levels_mm(&self) -> &[u32] {
        &self.levels_mm
    }
    /// The highest surface: every point below it is under some water.
    fn top(&self) -> Option<u32> {
        self.levels_mm.last().copied()
    }
    pub fn wet(&self, elevation_mm: u32) -> bool {
        self.top().is_some_and(|level| elevation_mm < level)
    }
}

impl Network {
    /// Land links (road, rail, wagonway) with a trace point under `water`:
    /// closed for new freight that day. Pipelines and waterways stay open.
    pub fn submerged_links(&self, water: &WaterSurface) -> BTreeSet<LinkId> {
        self.links
            .values()
            .filter(|l| l.mode.is_land() && l.trace.iter().any(|p| water.wet(p.elevation_mm)))
            .map(|l| l.id)
            .collect()
    }
}

impl LogisticsState {
    /// Links a lot on its way (or a booked day) uses.
    pub fn links_in_use(&self) -> BTreeSet<LinkId> {
        let mut used: BTreeSet<LinkId> = self
            .shipments()
            .values()
            .flat_map(|s| s.quote.legs.iter().map(|l| l.link))
            .collect();
        used.extend(self.reservations().values().flat_map(|d| d.keys().copied()));
        used
    }
    /// T1b: bring the saved network to `current`, a fresh map of the links
    /// for which `public(id)` holds (derived with this state's catalogue).
    /// Its new nodes and links are added; a saved public link whose form
    /// differs is replaced, and a land link `current` lacks is removed,
    /// unless a lot on its way uses it. Returns those kept in their saved
    /// form: the owner closes them to new freight. A public pipeline
    /// `current` lacks stays open (pipes run under water). Nodes are never
    /// removed (stock, residue and factory feeds name them). Other links
    /// (the player's lines) are not touched. Atomic.
    pub fn refresh_links(
        &mut self,
        current: &Network,
        public: impl Fn(LinkId) -> bool,
    ) -> Result<BTreeSet<LinkId>, LogisticsError> {
        require(
            current.links.keys().all(|&id| public(id)),
            "refreshed links must be public",
        )?;
        let used = self.links_in_use();
        let mut network = self.network().clone();
        let mut changed = false;
        for (id, node) in &current.nodes {
            match network.nodes.get(id) {
                Some(saved) => require(saved == node, "refreshed node moved")?,
                None => {
                    network.nodes.insert(*id, node.clone());
                    changed = true;
                }
            }
        }
        let mut kept = BTreeSet::new();
        for (id, link) in &current.links {
            match network.links.get(id) {
                Some(saved) if saved == link => {}
                Some(_) if used.contains(id) => {
                    kept.insert(*id);
                }
                _ => {
                    network.links.insert(*id, link.clone());
                    changed = true;
                }
            }
        }
        // A public pipeline the day's map no longer has (an intake pipe to a
        // shore point the lake has moved past) stays: the water does not
        // close a pipe (M11) and nothing is demolished. Land links follow
        // the map.
        let stale: Vec<LinkId> = network
            .links
            .values()
            .filter(|l| public(l.id) && l.mode.is_land() && !current.links.contains_key(&l.id))
            .map(|l| l.id)
            .collect();
        for id in stale {
            if used.contains(&id) {
                kept.insert(id);
            } else {
                network.links.remove(&id);
                changed = true;
            }
        }
        if changed {
            network.rebuild(self.catalog())?;
            self.replace_network(network);
        }
        Ok(kept)
    }
}
