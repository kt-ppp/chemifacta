use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    Catalog, FreightRequest, Grams, LinkId, LogisticsError, Network, NodeId, RouteMetric,
    RouteQuote, add, require,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlowDirection {
    Procurement,
    Shipment,
}

/// Amount moved per day. Use actual process input/output mass, including water,
/// impurities and byproducts; this API has no technology/location bonuses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyFlow {
    pub id: String,
    pub counterparty: NodeId,
    pub direction: FlowDirection,
    pub cargo: String,
    pub grams_per_day: Grams,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteEvaluation {
    pub site: NodeId,
    pub cost_microcredits_per_day: u64,
    pub energy_joules_per_day: u64,
    pub energy_by_source_joules_per_day: BTreeMap<String, u64>,
    pub routes: BTreeMap<String, RouteQuote>,
    pub link_load_grams_per_day: BTreeMap<LinkId, Grams>,
}

impl Network {
    /// Greedy daily steady-state allocation in ascending flow-ID order.
    /// Shared capacity applies across procurement AND shipments. Returns
    /// NoRoute when a whole flow will not fit; no fractional fulfillment.
    /// This is not a global multi-commodity network optimum.
    pub fn evaluate_site(
        &self,
        catalog: &Catalog,
        site: NodeId,
        flows: &[DailyFlow],
    ) -> Result<SiteEvaluation, LogisticsError> {
        require(self.nodes().contains_key(&site), "evaluation site")?;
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
            self.nodes().contains_key(&flow.counterparty),
            "zero flow endpoint",
        )
    }
}
