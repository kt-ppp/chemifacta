//! T1: transport lines the player builds in a region — pipelines and
//! wagonways (docs/design/transport-infrastructure.md 2). A line joins two
//! nodes of the region's freight network along the cheapest route to build
//! within its mode's grade (`chemifacta_logistics::plan_line`). Construction
//! is paid at once (ledger 「建設（{地域名}）」), the upkeep every day with the
//! factories' (OPS1 rule, ledger 「維持費（{地域名}）」). Every regional
//! freight (factory feeds, water intakes, market and merchant lots) routes
//! over the whole network, built lines included, every day. Removing a line
//! returns nothing and is refused while a lot on its way uses it.
use super::{RegionalError, RegionalIndustry, Result, ensure, error};
use crate::{Economy, LedgerCategory, LedgerRegion};
use chemifacta_industry::public::PublicScenario;
use chemifacta_logistics::{
    CargoState, Catalog, LinkFlow, LinkId, LogisticsError, Network, NodeId, PipelineCatalog,
    PlannedLine, TransportMode, WaterSurface, plan_line_with_water_sized,
};
use chemifacta_world::{Cell, PlayerKnowledge, Position, Region};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// Node and link IDs of built lines start here, above every public ID
/// (public roads < 25,921², intake pipes 10⁹ + < 25,921²).
pub const LINE_ID_BASE: u32 = 3_000_000_000;

/// What the player can build (design 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    /// One liquid, chosen at construction.
    Pipeline,
    /// Horse-drawn wagons on rails: solids and liquids in barrels or jars.
    Wagonway,
}
impl LineKind {
    pub fn mode(self) -> TransportMode {
        match self {
            LineKind::Pipeline => TransportMode::Pipeline,
            LineKind::Wagonway => TransportMode::Wagonway,
        }
    }
    /// The code the screen keys its wording by.
    pub fn code(self) -> &'static str {
        match self {
            LineKind::Pipeline => "pipeline",
            LineKind::Wagonway => "wagonway",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "pipeline" => Some(LineKind::Pipeline),
            "wagonway" => Some(LineKind::Wagonway),
            _ => None,
        }
    }
}

/// A line the player built. Saved with the region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub id: u64,
    pub kind: LineKind,
    /// The M11 cargo a pipeline carries (None for a wagonway).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cargo: Option<String>,
    pub from: NodeId,
    pub to: NodeId,
    /// Grid cells from `from` to `to`.
    pub path: Vec<Cell>,
    /// The line's own intermediate nodes, in path order.
    pub nodes: Vec<NodeId>,
    /// One M11 link per grid step, in path order.
    pub links: Vec<LinkId>,
    pub length_mm: u64,
    /// Smallest daily capacity of its links (nominal load g/day).
    pub capacity_grams_per_day: u64,
    pub construction_silver: u64,
    /// The regional day it was built on (the day the region advances next).
    pub built_day: u64,
    /// BAL7b B2: chosen pipeline bore in mm (`None` for wagonways and legacy saves).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter_mm: Option<u32>,
}

/// The lines of a region and the next line ID. Omitted from the save while
/// no line was ever built, so saves from before T1 keep their bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lines {
    items: BTreeMap<u64, Line>,
    next_id: u64,
}
impl Lines {
    pub(super) fn is_initial(&self) -> bool {
        self.items.is_empty() && self.next_id == 0
    }
    pub fn items(&self) -> &BTreeMap<u64, Line> {
        &self.items
    }
}

/// The estimate shown before building (design 3「見積り」).
#[derive(Debug, Clone, PartialEq)]
pub struct LineQuote {
    pub kind: LineKind,
    pub cargo: Option<String>,
    pub from: NodeId,
    pub to: NodeId,
    pub path: Vec<Cell>,
    /// Grid positions of `path` (for drawing the dotted route).
    pub positions: Vec<Position>,
    pub length_mm: u64,
    pub construction_silver: u64,
    /// Daily capacity as nominal load (g/day), shared by both directions.
    pub capacity_grams_per_day: u64,
    /// Daily capacity in cargo mass for the line's cargo (pipeline: its
    /// liquid in its pipe; wagonway: bulk solids). g/day.
    pub cargo_capacity_grams_per_day: u64,
    /// The mode's freight rate and the cart road's (silver per t·km of
    /// nominal load, on level ground).
    pub rate_silver_per_t_km: f64,
    pub road_rate_silver_per_t_km: f64,
    pub upkeep_silver_per_day: u64,
    pub max_grade_ppm: u32,
    /// BAL7b B2: chosen pipeline bore in mm (`None` when using default mode spec).
    pub diameter_mm: Option<u32>,
    planned: PlannedLine,
}

/// Freight that entered a region's links on a day (T1 display; never read
/// by the simulation and never saved). Equality ignores it.
#[derive(Debug, Clone, Default)]
pub(super) struct DayFlows(pub(super) BTreeMap<LinkId, LinkFlow>);
impl PartialEq for DayFlows {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Today's freight on one built line (the largest flow among its links:
/// every lot on a line runs its whole length).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineFlow {
    pub cargo_grams: u64,
    pub load_grams: u64,
}

fn silver(microcredits: u64) -> u64 {
    microcredits.div_ceil(1_000_000)
}

/// Public links (cart roads, intake pipes); the player's lines start at
/// `LINE_ID_BASE`.
fn is_public(id: LinkId) -> bool {
    id.0 < LINE_ID_BASE
}

/// T1b: the water surface of the day: the lake projection (M10's one
/// basin; a regional runtime keeps the lake water in the environment) and
/// the sea.
pub(super) fn water_surface(region: &Region) -> Result<WaterSurface> {
    let terrain = region.truth().terrain();
    let lake = terrain
        .lake_geometry(region.lake_water_projection())?
        .surface_elevation_mm;
    Ok(WaterSurface::new(
        std::iter::once(lake).chain(terrain.sea_level_mm()),
    ))
}

/// The cells below the lake projection, and (T1b.1) those below the lowest
/// factory site of the day: the public map is built on the others
/// (`PublicScenario`), so it changes only when these counts change.
fn flooded_cells(region: &Region) -> Result<(usize, usize)> {
    let terrain = region.truth().terrain();
    let level = terrain
        .lake_geometry(region.lake_water_projection())?
        .surface_elevation_mm;
    let floor = chemifacta_industry::public::site_floor_mm(region).map_err(error)?;
    let (mut flooded, mut low) = (0, 0);
    for h in terrain.cells().filter_map(|c| terrain.elevation_mm(c)) {
        flooded += usize::from(h < level);
        low += usize::from(h < floor);
    }
    Ok((flooded, low))
}

/// Everything today's public map is built from (besides the fixed terrain).
#[derive(Debug, Clone, PartialEq)]
struct PublicKey {
    flooded_cells: (usize, usize),
    /// T1b.1: the factories' points (one left at an earlier shore site
    /// stays on the map).
    plants: Vec<Position>,
    /// T1c: the ends of the built lines (kept on the map the same way).
    line_ends: Vec<Position>,
    knowledge: PlayerKnowledge,
    catalog: Catalog,
}

/// T1b: the cached public map of a region (derived; never saved, ignored by
/// equality).
#[derive(Default)]
pub(super) struct PublicCache(Mutex<Option<(PublicKey, Arc<PublicScenario>)>>);
impl Clone for PublicCache {
    fn clone(&self) -> Self {
        let cached = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        Self(Mutex::new(cached))
    }
}
impl PartialEq for PublicCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl std::fmt::Debug for PublicCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PublicCache")
    }
}

impl RegionalIndustry {
    /// Lines built in this region.
    pub fn lines(&self) -> &BTreeMap<u64, Line> {
        &self.lines.items
    }
    /// The public map of the region with this runtime's catalogue, for
    /// today's water and the player's survey reports (cached: rebuilt only
    /// when the cells under the lake, the reports or the catalogue change).
    pub(super) fn public_topology(&self, region: &Region) -> Result<Arc<PublicScenario>> {
        let key = PublicKey {
            flooded_cells: flooded_cells(region)?,
            plants: region
                .truth()
                .sites()
                .iter()
                .filter(|s| s.kind == chemifacta_world::SiteKind::IndustrialPlant)
                .map(|s| s.position)
                .collect(),
            line_ends: self.line_ends(),
            knowledge: region.knowledge().clone(),
            catalog: self.logistics.catalog().clone(),
        };
        let mut cache = self
            .public_cache
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached, topology)) = cache.as_ref()
            && *cached == key
        {
            return Ok(Arc::clone(topology));
        }
        let topology = Arc::new(
            PublicScenario::build_keeping(
                region,
                region.knowledge(),
                key.catalog.clone(),
                &key.line_ends,
            )
            .map_err(error)?,
        );
        *cache = Some((key, Arc::clone(&topology)));
        Ok(topology)
    }
    /// T1b: bring the saved network to today's public map (new links added;
    /// changed public links replaced and vanished cart roads removed unless a
    /// lot on its way uses them; vanished public pipes stay, as pipes run
    /// under water) and return the links freight cannot take today: land
    /// links under today's water, and the public links kept in their saved
    /// form for lots on their way. Run every day before the factories order,
    /// and when a factory or line is built.
    pub(super) fn refresh_public(&mut self, region: &Region) -> Result<BTreeSet<LinkId>> {
        let topology = self.public_topology(region)?;
        let mut closed = self.logistics.refresh_links(&topology.network, is_public)?;
        closed.extend(
            self.logistics
                .network()
                .submerged_links(&water_surface(region)?),
        );
        Ok(closed)
    }
    /// T1c: the positions of the built lines' ends that are public map
    /// points (a line may also start on another line's own node, which
    /// stays with that line).
    fn line_ends(&self) -> Vec<Position> {
        let nodes = self.logistics.network().nodes();
        let ends: BTreeSet<NodeId> = self
            .lines
            .items
            .values()
            .flat_map(|l| [l.from, l.to])
            .filter(|id| id.0 < LINE_ID_BASE)
            .collect();
        ends.into_iter()
            .filter_map(|id| nodes.get(&id).map(|n| n.position))
            .collect()
    }
    /// T1c: where a feed of lake or sea water itself (salt, brine, sea
    /// water: `Origin::Lake`) is taken today, for a factory at `site`. The
    /// water's edge moves with the day's level, so the intake follows it:
    /// the day's shore point of that water body (the public map's salt
    /// terminal). A brine feed may also be drawn at the end of a pipeline
    /// that lies at the water today: under it, or within one terrain step
    /// (250 m) of a cell under it (pipes run under water, M11); when the
    /// water has fallen further from such an end, the brine reaches it from
    /// the shore point over the network like any other lot. Of these points
    /// the one with the cheapest open route to `site` is used (ties: the
    /// lower node). Nothing is saved: the rule is applied every day, so
    /// saves from before T1c follow it from the next day. Fresh-water
    /// intakes (T1b.1/OPS1) and every other feed keep their saved start.
    pub(super) fn shore_feed_start(
        &self,
        region: &Region,
        network: &Network,
        site: NodeId,
        feed: &super::Feed,
        closed: &BTreeSet<LinkId>,
    ) -> Result<NodeId> {
        use chemifacta_industry::{Material, Origin};
        let saved = feed.route.request.from;
        let Origin::Lake(lake) = feed.source.origin else {
            return Ok(saved);
        };
        if !matches!(feed.material, Material::Salt | Material::Brine) {
            return Ok(saved);
        }
        let topology = self.public_topology(region)?;
        let Some(&shore) = topology.shores.get(&lake) else {
            return Ok(saved);
        };
        let mut starts = BTreeSet::from([shore]);
        if feed.material == Material::Brine {
            let terrain = region.truth().terrain();
            let water = water_surface(region)?;
            let side = i64::from(terrain.side());
            let at_water = |position: Position| {
                let Some(cell) = terrain.cell_at(position) else {
                    return false;
                };
                [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)]
                    .into_iter()
                    .any(|(dx, dz)| {
                        let (x, z) = (i64::from(cell.x) + dx, i64::from(cell.z) + dz);
                        (0..side).contains(&x)
                            && (0..side).contains(&z)
                            && terrain
                                .elevation_mm(Cell {
                                    x: x as u32,
                                    z: z as u32,
                                })
                                .is_some_and(|h| water.wet(h))
                    })
            };
            let cargo = feed.material.cargo();
            for line in self
                .lines
                .items
                .values()
                .filter(|l| l.kind == LineKind::Pipeline && l.cargo.as_deref() == Some(cargo))
            {
                for end in [line.from, line.to] {
                    if network
                        .nodes()
                        .get(&end)
                        .is_some_and(|n| at_water(n.position))
                    {
                        starts.insert(end);
                    }
                }
            }
        }
        if starts.contains(&site) {
            return Ok(site);
        }
        if starts.len() == 1 {
            return Ok(shore);
        }
        let mut best: Option<(u64, NodeId)> = None;
        for from in starts {
            let mut request = feed.route.request.clone();
            request.from = from;
            match network.route_avoiding(
                self.logistics.catalog(),
                &request,
                &BTreeMap::new(),
                closed,
            ) {
                Ok(q) => {
                    if best.is_none_or(|b| (q.cost_microcredits, from) < b) {
                        best = Some((q.cost_microcredits, from));
                    }
                }
                Err(LogisticsError::NoRoute) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(best.map_or(shore, |(_, from)| from))
    }
    /// T1c: where the next day's lot of `port` of `factory` leaves (read
    /// only): the saved start, or for a feed of lake or sea water itself the
    /// day's water's edge (`shore_feed_start`) on the network the next day
    /// routes over.
    pub fn feed_start(&self, region: &Region, factory: u64, port: &str) -> Result<NodeId> {
        self.check_region(region)?;
        let f = self
            .factories
            .get(&factory)
            .ok_or_else(|| error("missing factory"))?;
        let feed = f
            .feeds
            .iter()
            .find(|feed| feed.port == port)
            .ok_or_else(|| error("missing factory input"))?;
        let topology = self.public_topology(region)?;
        let mut logistics = self.logistics.clone();
        let mut closed = logistics.refresh_links(&topology.network, is_public)?;
        closed.extend(logistics.network().submerged_links(&water_surface(region)?));
        self.shore_feed_start(region, logistics.network(), f.site, feed, &closed)
    }
    /// The network the next day's freight routes over, without changing
    /// anything: the saved network refreshed to today's map (as
    /// `refresh_public` will do), less the links closed today.
    fn open_network(&self, region: &Region) -> Result<(Arc<PublicScenario>, Network)> {
        let topology = self.public_topology(region)?;
        let mut logistics = self.logistics.clone();
        let mut closed = logistics.refresh_links(&topology.network, is_public)?;
        closed.extend(logistics.network().submerged_links(&water_surface(region)?));
        let network = logistics
            .network()
            .without_links(&closed, logistics.catalog())?;
        Ok((topology, network))
    }
    /// T1b: the network a factory planned now would route over: today's
    /// public map (and the public pipes of earlier maps) plus the lines the
    /// player built, less the links closed today. It is exactly the network
    /// the next day's freight routes over, so a new factory and an old one at
    /// the same place pay the same.
    pub(super) fn planning_topology(&self, region: &Region) -> Result<PublicScenario> {
        let (topology, network) = self.open_network(region)?;
        Ok(PublicScenario {
            network,
            catalog: topology.catalog.clone(),
            terminals: topology.terminals.clone(),
            candidates: topology.candidates.clone(),
            shores: topology.shores.clone(),
            shore_sites: topology.shore_sites.clone(),
        })
    }
    /// T1b: the freight network of the region for a lot sent now (market and
    /// merchant lots): the open network of `planning_topology`.
    pub fn freight_network(&self, region: &Region) -> Result<Network> {
        self.check_region(region)?;
        Ok(self.open_network(region)?.1)
    }
    /// The network after refreshing it to today's map (what `refresh_public`
    /// builds), without changing anything: the line ends and IDs are taken
    /// from it.
    fn merged_network(&self, region: &Region) -> Result<Network> {
        let topology = self.public_topology(region)?;
        let mut logistics = self.logistics.clone();
        logistics.refresh_links(&topology.network, is_public)?;
        Ok(logistics.network().clone())
    }
    fn check_line_cargo(&self, kind: LineKind, cargo: Option<&str>) -> Result<()> {
        let catalog = self.logistics.catalog();
        match (kind, cargo) {
            (LineKind::Wagonway, None) => Ok(()),
            (LineKind::Pipeline, Some(id)) => {
                let definition = catalog.cargo(id)?;
                ensure(
                    matches!(
                        definition.state,
                        CargoState::Liquid | CargoState::CorrosiveLiquid
                    ),
                    "a pipeline carries one liquid",
                )?;
                if catalog
                    .incompatibility(definition, TransportMode::Pipeline)
                    .is_some()
                {
                    return Err(RegionalError::NoPipe(id.into()));
                }
                Ok(())
            }
            _ => Err(error(
                "a pipeline carries one liquid; a wagonway carries no chosen cargo",
            )),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn plan(
        &self,
        region: &Region,
        network: &Network,
        kind: LineKind,
        cargo: Option<&str>,
        from: NodeId,
        to: NodeId,
        diameter_mm: Option<u32>,
    ) -> Result<PlannedLine> {
        self.check_line_cargo(kind, cargo)?;
        if diameter_mm.is_some() {
            ensure(
                kind == LineKind::Pipeline,
                "only pipelines have a bore diameter",
            )?;
        }
        let next = |ids: Vec<u32>| -> Result<u32> {
            Ok(match ids.into_iter().filter(|&i| i >= LINE_ID_BASE).max() {
                Some(i) => i.checked_add(1).ok_or_else(|| error("line id overflow"))?,
                None => LINE_ID_BASE,
            })
        };
        let first_node = next(network.nodes().keys().map(|n| n.0).collect())?;
        let first_link = next(network.links().keys().map(|l| l.0).collect())?;
        match plan_line_with_water_sized(
            region.truth(),
            &water_surface(region)?,
            self.logistics.catalog(),
            network,
            kind.mode(),
            cargo,
            from,
            to,
            first_node,
            first_link,
            diameter_mm,
        ) {
            Ok(plan) => Ok(plan),
            Err(LogisticsError::NoRoute) => Err(RegionalError::NoLineRoute),
            Err(e) => Err(e.into()),
        }
    }
    /// Estimate a line between two nodes of the region's freight network
    /// (design 2「建設の規則」). Read only. Errors: `NoLineRoute` (no path
    /// within the grade, or water between), `NoPipe` (no pipe can carry the
    /// liquid).
    pub fn quote_line(
        &self,
        region: &Region,
        kind: LineKind,
        cargo: Option<&str>,
        from: NodeId,
        to: NodeId,
    ) -> Result<LineQuote> {
        self.quote_line_sized(region, kind, cargo, from, to, None)
    }

    /// Estimate a line, optionally specifying a pipeline bore in mm (BAL7b B2).
    pub fn quote_line_sized(
        &self,
        region: &Region,
        kind: LineKind,
        cargo: Option<&str>,
        from: NodeId,
        to: NodeId,
        diameter_mm: Option<u32>,
    ) -> Result<LineQuote> {
        self.check_region(region)?;
        let network = self.merged_network(region)?;
        let planned = self.plan(region, &network, kind, cargo, from, to, diameter_mm)?;
        let catalog = self.logistics.catalog();
        let mode = catalog.mode(kind.mode())?;
        let cost_rate = match diameter_mm {
            Some(d) if kind == LineKind::Pipeline => {
                PipelineCatalog::bundled()?
                    .spec(d)?
                    .cost_microcredits_per_kg_km
            }
            Some(_) => return Err(error("only pipelines have a bore diameter")),
            None => mode.cost_microcredits_per_kg_km,
        };
        let road = catalog.mode(TransportMode::Road)?;
        // Load factor of the cheapest container the line takes for its cargo.
        let load_factor = match cargo {
            Some(id) => catalog
                .compatible_rules(catalog.cargo(id)?, kind.mode())
                .map(|r| r.load_factor_ppm)
                .max()
                .unwrap_or(1_000_000),
            None => 1_000_000,
        };
        let construction_silver = silver(planned.construction_microcredits);
        let terrain = region.truth().terrain();
        Ok(LineQuote {
            kind,
            cargo: cargo.map(Into::into),
            from,
            to,
            positions: planned
                .path
                .iter()
                .map(|&c| terrain.position(c).ok_or_else(|| error("line cell")))
                .collect::<Result<_>>()?,
            path: planned.path.clone(),
            length_mm: planned.length_mm,
            construction_silver,
            capacity_grams_per_day: planned.capacity_grams_per_day,
            cargo_capacity_grams_per_day: (u128::from(planned.capacity_grams_per_day)
                * u128::from(load_factor)
                / 1_000_000) as u64,
            rate_silver_per_t_km: cost_rate as f64 / 1000.0,
            road_rate_silver_per_t_km: road.cost_microcredits_per_kg_km as f64 / 1000.0,
            upkeep_silver_per_day: super::OperationSettings::bundled()?
                .upkeep_per_day(construction_silver),
            max_grade_ppm: planned.max_grade_ppm,
            diameter_mm,
            planned,
        })
    }

    /// Daily cargo mass (g/day) demanded by built factories between `from` and
    /// `to` for `cargo`, or at those endpoints when no direct feed yet links
    /// them (BAL7b B2).
    pub fn suggested_pipeline_flow_grams_per_day(
        &self,
        cargo: &str,
        from: NodeId,
        to: NodeId,
    ) -> u64 {
        let mut exact = 0u64;
        let mut endpoint = 0u64;
        for factory in self.factories.values() {
            if factory.site != from && factory.site != to {
                continue;
            }
            for feed in &factory.feeds {
                if feed.route.request.cargo != cargo {
                    continue;
                }
                let amount = feed.route.request.amount.0;
                endpoint = endpoint.saturating_add(amount);
                let opposite = feed.source.node == from || feed.source.node == to;
                if opposite && feed.source.node != factory.site {
                    exact = exact.saturating_add(amount);
                }
            }
        }
        if exact > 0 { exact } else { endpoint }
    }

    /// Estimate the smallest pipeline bore (25..=300 mm) whose slope-adjusted
    /// capacity covers `daily_grams`, falling back to the largest bore if larger.
    pub fn quote_pipeline_for_flow(
        &self,
        region: &Region,
        cargo: &str,
        from: NodeId,
        to: NodeId,
        daily_grams: u64,
    ) -> Result<LineQuote> {
        let catalog = self.logistics.catalog();
        self.check_line_cargo(LineKind::Pipeline, Some(cargo))?;
        let load_factor = catalog
            .compatible_rules(catalog.cargo(cargo)?, TransportMode::Pipeline)
            .map(|r| r.load_factor_ppm)
            .max()
            .unwrap_or(1_000_000);
        let pipes = PipelineCatalog::bundled()?;
        let start = pipes
            .for_nominal_flow(daily_grams, u64::from(load_factor))
            .diameter_mm;
        let mut last = None;
        for spec in pipes.specs().iter().filter(|s| s.diameter_mm >= start) {
            let quote = self.quote_line_sized(
                region,
                LineKind::Pipeline,
                Some(cargo),
                from,
                to,
                Some(spec.diameter_mm),
            )?;
            if quote.cargo_capacity_grams_per_day >= daily_grams {
                return Ok(quote);
            }
            last = Some(quote);
        }
        Ok(last.expect("non-empty pipeline specs"))
    }

    /// Build a pipeline sized to `daily_grams` (BAL7b B2). Atomic.
    #[allow(clippy::too_many_arguments)]
    pub fn build_pipeline_for_flow(
        &mut self,
        region: &Region,
        cargo: &str,
        from: NodeId,
        to: NodeId,
        daily_grams: u64,
        economy: &mut Economy,
        ledger_region: LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_pipeline_for_flow(region, cargo, from, to, daily_grams)?;
        self.build_line_sized(
            region,
            LineKind::Pipeline,
            Some(cargo),
            from,
            to,
            quote.diameter_mm,
            economy,
            ledger_region,
        )
    }

    /// Build the quoted line, paying its construction from the funds (ledger
    /// 「建設（{地域名}）」 of `ledger_region`). Atomic. Returns its ID.
    #[allow(clippy::too_many_arguments)] // The quote inputs plus the account.
    pub fn build_line(
        &mut self,
        region: &Region,
        kind: LineKind,
        cargo: Option<&str>,
        from: NodeId,
        to: NodeId,
        economy: &mut Economy,
        ledger_region: LedgerRegion,
    ) -> Result<u64> {
        self.build_line_sized(region, kind, cargo, from, to, None, economy, ledger_region)
    }

    /// Build a line, optionally specifying a pipeline bore in mm (BAL7b B2).
    #[allow(clippy::too_many_arguments)]
    pub fn build_line_sized(
        &mut self,
        region: &Region,
        kind: LineKind,
        cargo: Option<&str>,
        from: NodeId,
        to: NodeId,
        diameter_mm: Option<u32>,
        economy: &mut Economy,
        ledger_region: LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_line_sized(region, kind, cargo, from, to, diameter_mm)?;
        let mut next = self.clone();
        let mut account = economy.clone();
        next.refresh_public(region)?;
        let planned = next.plan(
            region,
            next.logistics.network(),
            kind,
            cargo,
            from,
            to,
            diameter_mm,
        )?;
        ensure(
            planned == quote.planned,
            "line plan changed since the quote",
        )?;
        next.logistics.add_line_sized(
            region.truth(),
            &planned.nodes,
            &planned.links,
            cargo,
            diameter_mm,
        )?;
        account.expense_in(
            LedgerCategory::Construction,
            quote.construction_silver,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        let id = next.lines.next_id.max(1);
        next.lines.items.insert(
            id,
            Line {
                id,
                kind,
                cargo: cargo.map(Into::into),
                from,
                to,
                path: planned.path.clone(),
                nodes: planned.nodes.iter().map(|n| n.id).collect(),
                links: planned.links.iter().map(|l| l.id).collect(),
                length_mm: planned.length_mm,
                capacity_grams_per_day: planned.capacity_grams_per_day,
                construction_silver: quote.construction_silver,
                built_day: next.day + 1,
                diameter_mm,
            },
        );
        next.lines.next_id = id + 1;
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(id)
    }
    /// Remove a line. The construction cost is not returned. Refused
    /// (`LineInUse`) while a lot on its way uses it.
    pub fn remove_line(&mut self, id: u64) -> Result<()> {
        let line = self
            .lines
            .items
            .get(&id)
            .ok_or_else(|| error("missing line"))?
            .clone();
        let mut logistics = self.logistics.clone();
        match logistics.remove_line(&line.links, &line.nodes) {
            Ok(()) => {}
            Err(LogisticsError::InUse) => return Err(RegionalError::LineInUse),
            Err(e) => return Err(e.into()),
        }
        self.logistics = logistics;
        self.lines.items.remove(&id);
        Ok(())
    }
    /// Daily upkeep of every line (OPS1 rule, each rounded down).
    pub(super) fn line_upkeep(&self, settings: &super::OperationSettings) -> Result<u64> {
        self.lines.items.values().try_fold(0u64, |sum, line| {
            sum.checked_add(settings.upkeep_per_day(line.construction_silver))
                .ok_or_else(|| error("upkeep overflow"))
        })
    }
    /// Freight that entered each link of the region on the last advanced day
    /// (cargo and nominal load). Display only: empty after loading a save,
    /// until the next day.
    pub fn day_flows(&self) -> &BTreeMap<LinkId, LinkFlow> {
        &self.day_flows.0
    }
    /// The same flows per built line.
    pub fn line_flows(&self) -> BTreeMap<u64, LineFlow> {
        self.lines
            .items
            .iter()
            .map(|(&id, line)| {
                let mut flow = LineFlow::default();
                for link in &line.links {
                    if let Some(f) = self.day_flows.0.get(link) {
                        flow.cargo_grams = flow.cargo_grams.max(f.cargo_grams);
                        flow.load_grams = flow.load_grams.max(f.load_grams);
                    }
                }
                (id, flow)
            })
            .collect()
    }
    /// Check the saved lines against the saved network and the terrain.
    pub(super) fn validate_lines(&self, region: &Region) -> Result<()> {
        let network = self.logistics.network();
        let terrain = region.truth().terrain();
        let mut seen_nodes = BTreeSet::new();
        let mut seen_links = BTreeSet::new();
        for (&id, line) in &self.lines.items {
            ensure(
                id == line.id && id > 0 && id < self.lines.next_id,
                "line id",
            )?;
            self.check_line_cargo(line.kind, line.cargo.as_deref())?;
            ensure(
                line.path.len() == line.links.len() + 1
                    && line.nodes.len() + 1 == line.links.len()
                    && line
                        .nodes
                        .iter()
                        .all(|n| n.0 >= LINE_ID_BASE && seen_nodes.insert(*n))
                    && line
                        .links
                        .iter()
                        .all(|l| l.0 >= LINE_ID_BASE && seen_links.insert(*l)),
                "line parts",
            )?;
            let mut ends = vec![line.from];
            ends.extend(line.nodes.iter().copied());
            ends.push(line.to);
            let (mut length, mut construction, mut capacity) = (0u64, 0u64, u64::MAX);
            for (k, link_id) in line.links.iter().enumerate() {
                let link = network
                    .links()
                    .get(link_id)
                    .ok_or_else(|| error("line link"))?;
                let a = network
                    .nodes()
                    .get(&ends[k])
                    .ok_or_else(|| error("line node"))?;
                let b = network
                    .nodes()
                    .get(&ends[k + 1])
                    .ok_or_else(|| error("line node"))?;
                ensure(
                    link.mode == line.kind.mode()
                        && link.cargo == line.cargo
                        && link.a == ends[k]
                        && link.b == ends[k + 1]
                        && link.trace.len() == 2
                        && link.trace[0].position == a.position
                        && link.trace[1].position == b.position
                        && terrain.position(line.path[k]) == Some(a.position)
                        && terrain.position(line.path[k + 1]) == Some(b.position)
                        && link.pipe_diameter_mm == line.diameter_mm,
                    "line link",
                )?;
                length = length
                    .checked_add(link.length_mm)
                    .ok_or_else(|| error("line length"))?;
                construction = construction
                    .checked_add(link.construction_microcredits)
                    .ok_or_else(|| error("line cost"))?;
                capacity = capacity.min(link.capacity_grams_per_day);
            }
            ensure(
                length == line.length_mm
                    && silver(construction) == line.construction_silver
                    && capacity == line.capacity_grams_per_day,
                "line metrics",
            )?;
        }
        Ok(())
    }
}
