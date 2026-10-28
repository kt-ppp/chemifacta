use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
};

use serde::{Deserialize, Serialize};

use crate::{
    Catalog, Container, Grams, Link, LinkId, LogisticsError, Network, NodeId, TransportRule, add,
    ceil, require,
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
impl RouteLeg {
    fn weight(&self, metric: RouteMetric) -> u64 {
        match metric {
            RouteMetric::Distance => self.length_mm,
            RouteMetric::Time => self.duration_seconds,
            RouteMetric::Cost => self.cost_microcredits,
            RouteMetric::Energy => self.energy_joules,
        }
    }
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

pub(crate) fn quote_leg(
    link: &Link,
    from: NodeId,
    amount: Grams,
    rule: &TransportRule,
    catalog: &Catalog,
) -> Result<RouteLeg, LogisticsError> {
    let mode = catalog.mode(link.mode)?;
    let factor = u128::from(link.terrain_factor_ppm(catalog)?);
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
        require(
            request.amount.0 > 0 && request.amount.0 <= 1_000_000_000_000_000,
            "shipment mass range",
        )?;
        require(
            self.nodes.contains_key(&request.from) && self.nodes.contains_key(&request.to),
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
                let link = &self.links[id];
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
                        (leg.weight(request.metric), leg.container)
                            < (old.weight(request.metric), old.container)
                    }) {
                        chosen = Some(leg);
                    }
                }
                let Some(leg) = chosen else {
                    continue;
                };
                let total = add(weight, leg.weight(request.metric))?;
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
        RouteQuote::from_legs(request.clone(), legs)
    }
}
