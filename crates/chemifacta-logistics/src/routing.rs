use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};

use crate::{
    Catalog, Container, Grams, LinkId, LogisticsError, Network, NodeId, TransportMode,
    TransportRule, add, ceil, require,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouteMetric {
    Distance,
    Time,
    #[default]
    Cost,
    Energy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreightRequest {
    pub from: NodeId,
    pub to: NodeId,
    pub cargo: String,
    pub amount: Grams,
    pub metric: RouteMetric,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteLeg {
    pub link: LinkId,
    pub from: NodeId,
    pub to: NodeId,
    pub container: Container,
    /// Nominal infrastructure load: cargo mass / container load factor.
    pub load_grams: u64,
    pub length_mm: u64,
    pub duration_seconds: u64,
    pub cost_microcredits: u64,
    pub energy_joules: u64,
    pub energy_source: String,
    pub handling_residue_grams: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteQuote {
    pub request: FreightRequest,
    pub legs: Vec<RouteLeg>,
    pub length_mm: u64,
    pub duration_seconds: u64,
    pub cost_microcredits: u64,
    pub energy_joules: u64,
    pub energy_by_source_joules: BTreeMap<String, u64>,
    pub handling_residue_grams: u64,
}

impl RouteQuote {
    fn from_legs(request: FreightRequest, legs: Vec<RouteLeg>) -> Result<Self, LogisticsError> {
        let mut result = Self {
            request,
            legs,
            length_mm: 0,
            duration_seconds: 0,
            cost_microcredits: 0,
            energy_joules: 0,
            energy_by_source_joules: BTreeMap::new(),
            handling_residue_grams: 0,
        };
        for leg in &result.legs {
            result.length_mm = add(result.length_mm, leg.length_mm)?;
            result.duration_seconds = add(result.duration_seconds, leg.duration_seconds)?;
            result.cost_microcredits = add(result.cost_microcredits, leg.cost_microcredits)?;
            result.energy_joules = add(result.energy_joules, leg.energy_joules)?;
            let total = result
                .energy_by_source_joules
                .entry(leg.energy_source.clone())
                .or_default();
            *total = add(*total, leg.energy_joules)?;
            result.handling_residue_grams =
                add(result.handling_residue_grams, leg.handling_residue_grams)?
                    .min(result.request.amount.0);
        }
        Ok(result)
    }
}

#[derive(Debug, Clone, Copy)]
struct LegValues {
    container: Container,
    load_grams: u64,
    duration_seconds: u64,
    cost_microcredits: u64,
    energy_joules: u64,
    handling_residue_grams: u64,
}
impl LegValues {
    fn weight(self, metric: RouteMetric, length_mm: u64) -> u64 {
        match metric {
            RouteMetric::Distance => length_mm,
            RouteMetric::Time => self.duration_seconds,
            RouteMetric::Cost => self.cost_microcredits,
            RouteMetric::Energy => self.energy_joules,
        }
    }
    fn materialize(
        self,
        link: &IndexedLink,
        from: NodeId,
        to: NodeId,
        catalog: &Catalog,
    ) -> Result<RouteLeg, LogisticsError> {
        Ok(RouteLeg {
            link: link.id,
            from,
            to,
            container: self.container,
            load_grams: self.load_grams,
            length_mm: link.length_mm,
            duration_seconds: self.duration_seconds,
            cost_microcredits: self.cost_microcredits,
            energy_joules: self.energy_joules,
            energy_source: catalog.mode(link.mode)?.energy_source.clone(),
            handling_residue_grams: self.handling_residue_grams,
        })
    }
}

fn quote_values(
    link: &IndexedLink,
    amount: Grams,
    rule: &TransportRule,
    catalog: &Catalog,
) -> Result<LegValues, LogisticsError> {
    let mode = catalog.mode(link.mode)?;
    let rates = crate::effective_link_rates(mode, link.pipe_diameter_mm)?;
    let factor = u128::from(add(
        1_000_000,
        u64::from(link.max_grade_ppm) * u64::from(mode.grade_cost_coefficient),
    )?);
    let load = rule.nominal_load(amount)?.0;
    // A mass in g times a distance in mm gives kg km after division by 1e9.
    let work = u128::from(load)
        .checked_mul(u128::from(link.length_mm))
        .and_then(|n| n.checked_mul(factor))
        .ok_or(LogisticsError::Overflow)?;
    Ok(LegValues {
        container: rule.container,
        load_grams: load,
        duration_seconds: ceil(
            u128::from(link.length_mm) * 3600 * factor,
            u128::from(mode.speed_m_per_hour) * 1_000_000_000,
        )?,
        cost_microcredits: ceil(
            work.checked_mul(u128::from(rates.cost_microcredits_per_kg_km))
                .ok_or(LogisticsError::Overflow)?,
            1_000_000_000_000_000,
        )?,
        energy_joules: ceil(
            work.checked_mul(u128::from(rates.energy_joules_per_kg_km))
                .ok_or(LogisticsError::Overflow)?,
            1_000_000_000_000_000,
        )?,
        handling_residue_grams: rule.handling_residue(amount, link.length_mm)?.0,
    })
}

// Bounded memoization of numerical edge quotes, never of route/capacity choices.
// A catalog value snapshot is necessary because its public fields can be edited.
const COST_CACHE_ENTRIES: usize = 4;
#[derive(Debug, Default)]
struct CostCache(Mutex<VecDeque<Arc<PreparedCosts>>>);
impl Clone for CostCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}
#[derive(Debug)]
struct PreparedCosts {
    catalog: Catalog,
    cargo: String,
    amount: Grams,
    offsets: Vec<usize>,
    values: Vec<LegValues>,
    errors: BTreeMap<usize, LogisticsError>,
}
impl PreparedCosts {
    fn new(index: &RoutingIndex, catalog: &Catalog, request: &FreightRequest) -> Self {
        let cargo = catalog.cargo(&request.cargo).expect("validated cargo");
        let compatible: [Vec<_>; 5] =
            TransportMode::ALL.map(|mode| catalog.compatible_rules(cargo, mode).collect());
        let mut result = Self {
            catalog: catalog.clone(),
            cargo: request.cargo.clone(),
            amount: request.amount,
            offsets: Vec::with_capacity(index.links.len() + 1),
            values: Vec::with_capacity(index.links.len()),
            errors: BTreeMap::new(),
        };
        for (i, link) in index.links.iter().enumerate() {
            result.offsets.push(result.values.len());
            // T1: a dedicated line carries no other cargo (no candidate).
            if !link.carries(&request.cargo) {
                continue;
            }
            for rule in &compatible[link.mode as usize] {
                match quote_values(link, request.amount, rule, catalog) {
                    Ok(values) => result.values.push(values),
                    Err(error) => {
                        result.errors.insert(i, error);
                        break;
                    }
                }
            }
        }
        result.offsets.push(result.values.len());
        result
    }
}

#[derive(Debug, Clone)]
struct IndexedLink {
    id: LinkId,
    mode: TransportMode,
    length_mm: u64,
    max_grade_ppm: u32,
    capacity_grams_per_day: u64,
    cargo: Option<String>,
    pipe_diameter_mm: Option<u32>,
}
impl IndexedLink {
    fn new(link: &crate::Link) -> Self {
        Self {
            id: link.id,
            mode: link.mode,
            length_mm: link.length_mm,
            max_grade_ppm: link.max_grade_ppm,
            capacity_grams_per_day: link.capacity_grams_per_day,
            cargo: link.cargo.clone(),
            pipe_diameter_mm: link.pipe_diameter_mm,
        }
    }
    fn carries(&self, cargo: &str) -> bool {
        self.cargo.as_deref().is_none_or(|c| c == cargo)
    }
}

/// Compact, catalog-independent topology. Node and link indices are sorted by
/// stable public IDs, preserving the original heap and adjacency tie order.
#[derive(Debug, Clone)]
pub(crate) struct RoutingIndex {
    node_ids: Vec<NodeId>,
    links: Vec<IndexedLink>,
    offsets: Vec<usize>,
    edges: Vec<(usize, usize)>, // (link index, destination node index)
    costs: CostCache,
}
impl RoutingIndex {
    fn new(network: &Network) -> Self {
        let node_ids: Vec<_> = network.nodes.keys().copied().collect();
        let indices: BTreeMap<_, _> = node_ids
            .iter()
            .enumerate()
            .map(|(i, &id)| (id, i))
            .collect();
        let links: Vec<_> = network.links.values().map(IndexedLink::new).collect();
        let mut offsets = vec![0; node_ids.len() + 1];
        for link in network.links.values() {
            offsets[indices[&link.a] + 1] += 1;
            offsets[indices[&link.b] + 1] += 1;
        }
        for i in 1..offsets.len() {
            offsets[i] += offsets[i - 1];
        }
        let mut edges = vec![(0, 0); links.len() * 2];
        let mut next = offsets.clone();
        // LinkId order, exactly like the original BTreeMap adjacency.
        for (i, link) in network.links.values().enumerate() {
            let a = indices[&link.a];
            let b = indices[&link.b];
            for (from, to) in [(a, b), (b, a)] {
                edges[next[from]] = (i, to);
                next[from] += 1;
            }
        }
        Self {
            node_ids,
            links,
            offsets,
            edges,
            costs: CostCache::default(),
        }
    }
    fn costs(&self, catalog: &Catalog, request: &FreightRequest) -> Arc<PreparedCosts> {
        let mut cache = self
            .costs
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = cache.iter().position(|c| {
            c.amount == request.amount && c.cargo == request.cargo && &c.catalog == catalog
        }) {
            let costs = cache.remove(i).expect("cache index");
            cache.push_front(Arc::clone(&costs));
            return costs;
        }
        let costs = Arc::new(PreparedCosts::new(self, catalog, request));
        if cache.len() == COST_CACHE_ENTRIES {
            cache.pop_back();
        }
        cache.push_front(Arc::clone(&costs));
        costs
    }
}

impl Network {
    pub fn route(
        &self,
        catalog: &Catalog,
        request: &FreightRequest,
    ) -> Result<RouteQuote, LogisticsError> {
        self.route_with_usage(catalog, request, &BTreeMap::new())
    }
    /// Deterministic Dijkstra: integer weights, increasing NodeId at equal
    /// weight, increasing LinkId for outgoing edges; retain first equal path.
    /// Usage is a shared daily nominal-load budget (both directions).
    pub fn route_with_usage(
        &self,
        catalog: &Catalog,
        request: &FreightRequest,
        usage: &BTreeMap<LinkId, Grams>,
    ) -> Result<RouteQuote, LogisticsError> {
        self.route_avoiding(catalog, request, usage, &BTreeSet::new())
    }
    /// `route_with_usage` without the `closed` links (T1b: land links under
    /// the water of the day, and saved links the day's map no longer has).
    pub fn route_avoiding(
        &self,
        catalog: &Catalog,
        request: &FreightRequest,
        usage: &BTreeMap<LinkId, Grams>,
        closed: &BTreeSet<LinkId>,
    ) -> Result<RouteQuote, LogisticsError> {
        require(
            request.amount.0 > 0 && request.amount.0 <= 1_000_000_000_000_000,
            "shipment mass range",
        )?;
        require(
            self.nodes.contains_key(&request.from) && self.nodes.contains_key(&request.to),
            "route endpoints",
        )?;
        catalog.cargo(&request.cargo)?;
        if request.from == request.to {
            return RouteQuote::from_legs(request.clone(), Vec::new());
        }
        let index = self.routing_index.get_or_init(|| RoutingIndex::new(self));
        let from = index
            .node_ids
            .binary_search(&request.from)
            .expect("validated node");
        let to = index
            .node_ids
            .binary_search(&request.to)
            .expect("validated node");
        let mut best = vec![u64::MAX; index.node_ids.len()];
        let mut reached = vec![false; index.node_ids.len()];
        best[from] = 0;
        reached[from] = true;
        // Indices fit u32: public IDs are u32 and unique. Quote offsets remain
        // usize because several compatible containers may exist per link.
        let mut previous = vec![(0_u32, 0_u32, 0_usize); index.node_ids.len()];
        let costs = index.costs(catalog, request);
        let mut queue = BinaryHeap::from([Reverse((0_u64, from))]);
        while let Some(Reverse((weight, node))) = queue.pop() {
            if best[node] != weight {
                continue;
            }
            if node == to {
                break;
            }
            for &(link_index, destination) in
                &index.edges[index.offsets[node]..index.offsets[node + 1]]
            {
                let link = &index.links[link_index];
                if !closed.is_empty() && closed.contains(&link.id) {
                    continue;
                }
                // Delay a cached edge error until the same edge is visited by
                // Dijkstra. Unreachable/unused overflow must not fail a route.
                if let Some(error) = costs.errors.get(&link_index) {
                    return Err(error.clone());
                }
                let used = usage.get(&link.id).copied().unwrap_or_default().0;
                let mut chosen: Option<usize> = None;
                for i in costs.offsets[link_index]..costs.offsets[link_index + 1] {
                    let leg = costs.values[i];
                    if u128::from(used) + u128::from(leg.load_grams)
                        > u128::from(link.capacity_grams_per_day)
                    {
                        continue;
                    }
                    if chosen.is_none_or(|old| {
                        (leg.weight(request.metric, link.length_mm), leg.container)
                            < (
                                costs.values[old].weight(request.metric, link.length_mm),
                                costs.values[old].container,
                            )
                    }) {
                        chosen = Some(i);
                    }
                }
                let Some(chosen) = chosen else {
                    continue;
                };
                let total = add(
                    weight,
                    costs.values[chosen].weight(request.metric, link.length_mm),
                )?;
                if !reached[destination] || total < best[destination] {
                    best[destination] = total;
                    reached[destination] = true;
                    queue.push(Reverse((total, destination)));
                    previous[destination] = (node as u32, link_index as u32, chosen);
                }
            }
        }
        if !reached[to] {
            return Err(LogisticsError::NoRoute);
        }
        let mut cursor = to;
        let mut legs = Vec::new();
        while cursor != from {
            let (parent, link_index, values) = previous[cursor];
            let parent = parent as usize;
            let link_index = link_index as usize;
            legs.push(costs.values[values].materialize(
                &index.links[link_index],
                index.node_ids[parent],
                index.node_ids[cursor],
                catalog,
            )?);
            cursor = parent;
        }
        legs.reverse();
        RouteQuote::from_legs(request.clone(), legs)
    }
    /// MET1d-3: the cost (µcredits) of `amount` of `cargo` from `from` to
    /// every node it reaches, and the length (mm) of that cheapest way, by
    /// the weights `route` uses with `RouteMetric::Cost` (no link usage, no
    /// closed links): the cost `route` quotes for each pair. For comparisons
    /// that need one point's freight to many points.
    pub fn costs_from(
        &self,
        catalog: &Catalog,
        from: NodeId,
        cargo: &str,
        amount: Grams,
    ) -> Result<BTreeMap<NodeId, (u64, u64)>, LogisticsError> {
        require(
            amount.0 > 0 && amount.0 <= 1_000_000_000_000_000,
            "shipment mass range",
        )?;
        require(self.nodes.contains_key(&from), "route endpoints")?;
        catalog.cargo(cargo)?;
        let request = FreightRequest {
            from,
            to: from,
            cargo: cargo.into(),
            amount,
            metric: RouteMetric::Cost,
        };
        let index = self.routing_index.get_or_init(|| RoutingIndex::new(self));
        let start = index.node_ids.binary_search(&from).expect("validated node");
        let mut best = vec![u64::MAX; index.node_ids.len()];
        let mut length = vec![0_u64; index.node_ids.len()];
        let mut reached = vec![false; index.node_ids.len()];
        best[start] = 0;
        reached[start] = true;
        let costs = index.costs(catalog, &request);
        let mut queue = BinaryHeap::from([Reverse((0_u64, start))]);
        while let Some(Reverse((weight, node))) = queue.pop() {
            if best[node] != weight {
                continue;
            }
            for &(link_index, destination) in
                &index.edges[index.offsets[node]..index.offsets[node + 1]]
            {
                let link = &index.links[link_index];
                if let Some(error) = costs.errors.get(&link_index) {
                    return Err(error.clone());
                }
                let mut chosen: Option<u64> = None;
                for i in costs.offsets[link_index]..costs.offsets[link_index + 1] {
                    let leg = costs.values[i];
                    if u128::from(leg.load_grams) > u128::from(link.capacity_grams_per_day) {
                        continue;
                    }
                    let w = leg.weight(RouteMetric::Cost, link.length_mm);
                    if chosen.is_none_or(|old| w < old) {
                        chosen = Some(w);
                    }
                }
                let Some(w) = chosen else {
                    continue;
                };
                let total = add(weight, w)?;
                if !reached[destination] || total < best[destination] {
                    best[destination] = total;
                    length[destination] = add(length[node], link.length_mm)?;
                    reached[destination] = true;
                    queue.push(Reverse((total, destination)));
                }
            }
        }
        Ok(index
            .node_ids
            .iter()
            .enumerate()
            .filter(|(i, _)| reached[*i])
            .map(|(i, id)| (*id, (best[i], length[i])))
            .collect())
    }
    /// T1: the quote of `request` along exactly these legs (link, from, to,
    /// container), with M11's per-leg values. Used to check saved shipments,
    /// whose route may be a detour around a full link rather than the
    /// cheapest route. Refuses legs that do not join `request.from` to
    /// `request.to` through existing links that may carry the cargo in that
    /// container.
    pub fn quote_legs(
        &self,
        catalog: &Catalog,
        request: &FreightRequest,
        legs: &[(LinkId, NodeId, NodeId, Container)],
    ) -> Result<RouteQuote, LogisticsError> {
        require(
            request.amount.0 > 0 && request.amount.0 <= 1_000_000_000_000_000,
            "shipment mass range",
        )?;
        let cargo = catalog.cargo(&request.cargo)?;
        let mut at = request.from;
        let mut result = Vec::with_capacity(legs.len());
        for &(id, from, to, container) in legs {
            let link = self
                .links
                .get(&id)
                .ok_or(LogisticsError::Missing("route link"))?;
            require(
                from == at && link.other(from) == Some(to) && link.carries(&request.cargo),
                "route legs do not join",
            )?;
            let rule = catalog
                .compatible_rules(cargo, link.mode)
                .find(|r| r.container == container)
                .ok_or(LogisticsError::Invalid("route container".into()))?;
            let indexed = IndexedLink::new(link);
            result.push(
                quote_values(&indexed, request.amount, rule, catalog)?
                    .materialize(&indexed, from, to, catalog)?,
            );
            at = to;
        }
        require(at == request.to, "route legs do not reach the destination")?;
        RouteQuote::from_legs(request.clone(), result)
    }
}
