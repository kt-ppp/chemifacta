use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
};

use chemifacta_logistics::{
    Catalog, FreightRequest, Grams, Link, LinkId, LogisticsError, Network, NodeId, RouteLeg,
    RouteMetric, RouteQuote, TransportRule,
};

fn from_legs(request: FreightRequest, legs: Vec<RouteLeg>) -> Result<RouteQuote, LogisticsError> {
    let mut result = RouteQuote {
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

pub(crate) fn quote_leg(
    link: &Link,
    from: NodeId,
    amount: Grams,
    rule: &TransportRule,
    catalog: &Catalog,
) -> Result<RouteLeg, LogisticsError> {
    let mode = catalog.mode(link.mode)?;
    let factor = u128::from(add(
        1_000_000,
        u64::from(link.max_grade_ppm) * u64::from(catalog.mode(link.mode)?.grade_cost_coefficient),
    )?);
    let load = ceil(
        u128::from(amount.0) * 1_000_000,
        u128::from(rule.load_factor_ppm),
    )?;
    // A mass in g times a distance in mm gives kg km after division by 1e9.
    let work = u128::from(load)
        .checked_mul(u128::from(link.length_mm))
        .and_then(|n| n.checked_mul(factor))
        .ok_or(LogisticsError::Overflow)?;
    Ok(RouteLeg {
        link: link.id,
        from,
        to: link
            .other(from)
            .ok_or(LogisticsError::Missing("leg endpoint"))?,
        container: rule.container,
        load_grams: load,
        length_mm: link.length_mm,
        duration_seconds: ceil(
            u128::from(link.length_mm) * 3600 * factor,
            u128::from(mode.speed_m_per_hour) * 1_000_000_000,
        )?,
        cost_microcredits: ceil(
            work.checked_mul(u128::from(mode.cost_microcredits_per_kg_km))
                .ok_or(LogisticsError::Overflow)?,
            1_000_000_000_000_000,
        )?,
        energy_joules: ceil(
            work.checked_mul(u128::from(mode.energy_joules_per_kg_km))
                .ok_or(LogisticsError::Overflow)?,
            1_000_000_000_000_000,
        )?,
        energy_source: mode.energy_source.clone(),
        handling_residue_grams: ceil(
            u128::from(amount.0) * u128::from(link.length_mm) * u128::from(rule.loss_ppm_per_km),
            1_000_000_000_000,
        )?
        .min(amount.0),
    })
}

// Frozen M11 implementation, captured before M11.1 optimization. Do not port
// optimizations here: this is the independent differential-test oracle.
pub struct LegacyNetwork<'a> {
    network: &'a Network,
    adjacency: BTreeMap<NodeId, Vec<LinkId>>,
}
impl<'a> LegacyNetwork<'a> {
    pub fn new(network: &'a Network) -> Self {
        let mut adjacency: BTreeMap<NodeId, Vec<LinkId>> = BTreeMap::new();
        for (&id, link) in network.links() {
            adjacency.entry(link.a).or_default().push(id);
            adjacency.entry(link.b).or_default().push(id);
        }
        Self { network, adjacency }
    }
    fn outgoing(&self, node: NodeId) -> &[LinkId] {
        self.adjacency.get(&node).map_or(&[], Vec::as_slice)
    }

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
        require(
            request.amount.0 > 0 && request.amount.0 <= 1_000_000_000_000_000,
            "shipment mass range",
        )?;
        require(
            self.network.nodes().contains_key(&request.from)
                && self.network.nodes().contains_key(&request.to),
            "route endpoints",
        )?;
        let cargo = catalog.cargo(&request.cargo)?;
        let mut best = BTreeMap::from([(request.from, 0_u64)]);
        let mut previous: BTreeMap<NodeId, RouteLeg> = BTreeMap::new();
        let mut queue = BinaryHeap::from([Reverse((0_u64, request.from))]);
        while let Some(Reverse((weight, node))) = queue.pop() {
            if best.get(&node) != Some(&weight) {
                continue;
            }
            if node == request.to {
                break;
            }
            for id in self.outgoing(node) {
                let link = &self.network.links()[id];
                let mut chosen: Option<RouteLeg> = None;
                for rule in catalog.compatible_rules(cargo, link.mode) {
                    let leg = quote_leg(link, node, request.amount, rule, catalog)?;
                    if u128::from(usage.get(id).copied().unwrap_or_default().0)
                        + u128::from(leg.load_grams)
                        > u128::from(link.capacity_grams_per_day)
                    {
                        continue;
                    }
                    if chosen.as_ref().is_none_or(|old| {
                        (weight_of(&leg, request.metric), leg.container)
                            < (weight_of(old, request.metric), old.container)
                    }) {
                        chosen = Some(leg);
                    }
                }
                let Some(leg) = chosen else {
                    continue;
                };
                let total = add(weight, weight_of(&leg, request.metric))?;
                if best.get(&leg.to).is_none_or(|&old| total < old) {
                    best.insert(leg.to, total);
                    queue.push(Reverse((total, leg.to)));
                    previous.insert(leg.to, leg);
                }
            }
        }
        if !best.contains_key(&request.to) {
            return Err(LogisticsError::NoRoute);
        }
        let mut cursor = request.to;
        let mut legs = Vec::new();
        while cursor != request.from {
            let leg = previous
                .remove(&cursor)
                .ok_or(LogisticsError::Missing("route predecessor"))?;
            cursor = leg.from;
            legs.push(leg);
        }
        legs.reverse();
        from_legs(request.clone(), legs)
    }
}

fn weight_of(leg: &RouteLeg, metric: RouteMetric) -> u64 {
    match metric {
        RouteMetric::Distance => leg.length_mm,
        RouteMetric::Time => leg.duration_seconds,
        RouteMetric::Cost => leg.cost_microcredits,
        RouteMetric::Energy => leg.energy_joules,
    }
}
fn add(a: u64, b: u64) -> Result<u64, LogisticsError> {
    a.checked_add(b).ok_or(LogisticsError::Overflow)
}
fn ceil(n: u128, d: u128) -> Result<u64, LogisticsError> {
    require(d != 0, "zero divisor")?;
    u64::try_from(n.div_ceil(d)).map_err(|_| LogisticsError::Overflow)
}
fn require(ok: bool, message: &str) -> Result<(), LogisticsError> {
    if ok {
        Ok(())
    } else {
        Err(LogisticsError::Invalid(message.into()))
    }
}

use chemifacta_logistics::{DailyFlow, FlowDirection, SiteEvaluation};
impl LegacyNetwork<'_> {
    pub fn evaluate_site(
        &self,
        catalog: &Catalog,
        site: NodeId,
        flows: &[DailyFlow],
    ) -> Result<SiteEvaluation, LogisticsError> {
        require(self.network.nodes().contains_key(&site), "evaluation site")?;
        let mut ordered: Vec<_> = flows.iter().collect();
        ordered.sort_by(|a, b| a.id.cmp(&b.id));
        require(
            ordered.windows(2).all(|w| w[0].id != w[1].id),
            "duplicate flow id",
        )?;
        let mut result = SiteEvaluation {
            site,
            cost_microcredits_per_day: 0,
            energy_joules_per_day: 0,
            energy_by_source_joules_per_day: BTreeMap::new(),
            routes: BTreeMap::new(),
            link_load_grams_per_day: BTreeMap::new(),
        };
        for flow in ordered {
            require(!flow.id.is_empty(), "empty flow id")?;
            if flow.grams_per_day.0 == 0 {
                self.catalog_check_zero_flow(catalog, flow)?;
                continue;
            }
            let (from, to) = match flow.direction {
                FlowDirection::Procurement => (flow.counterparty, site),
                FlowDirection::Shipment => (site, flow.counterparty),
            };
            let quote = self.route_with_usage(
                catalog,
                &FreightRequest {
                    from,
                    to,
                    cargo: flow.cargo.clone(),
                    amount: flow.grams_per_day,
                    metric: RouteMetric::Cost,
                },
                &result.link_load_grams_per_day,
            )?;
            result.cost_microcredits_per_day =
                add(result.cost_microcredits_per_day, quote.cost_microcredits)?;
            result.energy_joules_per_day = add(result.energy_joules_per_day, quote.energy_joules)?;
            for (source, energy) in &quote.energy_by_source_joules {
                let used = result
                    .energy_by_source_joules_per_day
                    .entry(source.clone())
                    .or_default();
                *used = add(*used, *energy)?;
            }
            for leg in &quote.legs {
                let used = result.link_load_grams_per_day.entry(leg.link).or_default();
                used.0 = add(used.0, leg.load_grams)?;
            }
            result.routes.insert(flow.id.clone(), quote);
        }
        Ok(result)
    }
    fn catalog_check_zero_flow(
        &self,
        catalog: &Catalog,
        flow: &DailyFlow,
    ) -> Result<(), LogisticsError> {
        catalog.cargo(&flow.cargo)?;
        require(
            self.network.nodes().contains_key(&flow.counterparty),
            "zero flow endpoint",
        )
    }
}
