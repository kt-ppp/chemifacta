//! POLY1e (docs/design/pet1-petroleum-polymers.md 「POLY1e の質問への答え」):
//! the location comparison of 「ゴム製品（ゴム工場）」, per tonne of rubber
//! goods.
//!
//! At every candidate point of the shown region: a rubber works of the
//! default size and cure. Its crude rubber comes from the port region's city
//! (from another region with the freight between regions and the days on the
//! way, which cost nothing) at the port's price; the coal from the surveyed
//! deposit that delivers it cheapest, at a mine's cost; the sulphur from the
//! shown city's merchants; the cloth and compounding materials as money
//! only; the crew, upkeep, construction over 10 years and the goods' freight
//! to the shown city. The washing water at the site is not priced
//! [simplification, as the other studies].

use std::collections::BTreeMap;

use chemifacta_economy::regional::works::{
    KilnFuel, RubberWorksSettings, WorksSettings, rubber_unit,
};
use chemifacta_world::Position;

use crate::{
    FertilizerLeg, InterRegionNetwork, IronSource, RegionNumber, Result, World,
    fertilizer_site::{CostAccumulator, DeliveryGraph, TaggedSource},
    kiln_site::{collect_kiln_sources, fuel_unit_cost, invalid},
};

/// Construction spread over 10 years, as the other studies.
const CAPITAL_DAYS: f64 = 3650.0;
/// The warehouse item and shipment cargo of the port's crude rubber.
const CRUDE_CARGO: &str = "crude_rubber";

/// Why a rubber comparison has no estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RubberUnestimated {
    /// 「ゴム製品の費用は、生ゴムの港からの道がないため見積もれません。」
    NoPortRoute,
    /// No surveyed coal for the works.
    NoCoal,
}

impl RubberUnestimated {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoPortRoute => "no_port_route",
            Self::NoCoal => "no_coal",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RubberEstimate {
    /// Silver per tonne of rubber goods.
    pub total_cost_per_t: f64,
    /// `raw:crude_rubber`, `raw:sulfur`, `raw:cloth_and_compounds`,
    /// `fuel:coal`, `transport:<material>`, `wages`, `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    /// The compared works' size, g of crude rubber a day.
    pub grams_per_day: u64,
    /// Days the crude rubber spends between regions (0 in the port region).
    pub transit_days: u64,
    pub legs: Vec<FertilizerLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RubberSiteEstimate {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<RubberEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RubberComparison {
    pub unestimated: Option<RubberUnestimated>,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<RubberSiteEstimate>,
}

impl World {
    /// POLY1e 「ゴム製品（ゴム工場）」.
    pub fn compare_rubber_sites(&self, number: RegionNumber) -> Result<RubberComparison> {
        let shown = self.region(number)?;
        let candidates = shown.industry().site_candidates(shown.region())?;
        let unestimated = |why| RubberComparison {
            unestimated: Some(why),
            sites: candidates
                .iter()
                .map(|&(id, position)| RubberSiteEstimate {
                    site: u64::from(id.0),
                    position,
                    estimate: None,
                })
                .collect(),
        };
        let settings = RubberWorksSettings::bundled()?;
        let import = &settings.import;
        let port = import.port_region;
        let Some(port_city) = self
            .regions()
            .get(&port)
            .and_then(|s| s.region().truth().cities().first())
            .map(|c| c.position)
        else {
            return Ok(unestimated(RubberUnestimated::NoPortRoute));
        };
        let transit_days = if port == number {
            0
        } else {
            match InterRegionNetwork::cargo_freight(
                self.config(),
                shown.industry().logistics().catalog(),
                port,
                number,
                CRUDE_CARGO,
            ) {
                Ok(f) => f.days,
                Err(crate::PlanetError::Unreachable(_)) => {
                    return Ok(unestimated(RubberUnestimated::NoPortRoute));
                }
                Err(e) => return Err(e),
            }
        };
        let collected = collect_kiln_sources(self, false, &Default::default())?;
        let coals: Vec<_> = collected
            .fuels
            .iter()
            .filter(|f| {
                f.fuel
                    .is_some_and(|k| collected.kinds[k].kind == KilnFuel::Coal)
            })
            .collect();
        if coals.is_empty() {
            return Ok(unestimated(RubberUnestimated::NoCoal));
        }

        let size = &settings.rubber_works;
        let grams = size.default_grams_per_day;
        let cure = chemifacta_core::rubber::works::settings()
            .map_err(invalid)?
            .default_cure;
        let unit = rubber_unit(cure)?;
        let crude_kg_a_day = grams as f64 / 1000.0;
        let goods_kg_a_day = unit.product_kg * crude_kg_a_day;
        let per_t = 1000.0 / goods_kg_a_day;
        let inputs = &settings.inputs;
        let sulphur_kg = unit.sulphur_kg * crude_kg_a_day;
        let coal_kg = inputs.coal_kg_per_kg * crude_kg_a_day;

        let mut graph = DeliveryGraph::build(self, number)?;
        let city = IronSource {
            region: number,
            position: graph.shown_city,
            deposit: None,
        };
        let mut sources: Vec<(IronSource, &'static str)> = vec![
            (
                IronSource {
                    region: port,
                    position: port_city,
                    deposit: None,
                },
                CRUDE_CARGO,
            ),
            (city.clone(), "sulfur"),
        ];
        let coal_from = sources.len();
        sources.extend(coals.iter().map(|c| (c.source.clone(), "coal")));
        let tagged: Vec<TaggedSource<'_>> = sources
            .iter()
            .map(|(source, cargo)| TaggedSource { source, cargo })
            .collect();
        let (_, delivered, product_rates) = graph.resolve(self, number, &candidates, &tagged)?;

        let economy = self.economy();
        let construction = size.construction_silver(grams)?;
        let wages = economy.labor_quote(size.crew(grams))? as f64;
        let upkeep = WorksSettings::bundled()?.upkeep_per_day(construction)? as f64;
        let depot_sulfur = shown
            .industry()
            .depot_sulfur_kg()
            .unwrap_or(0.0)
            .min(sulphur_kg);
        let deposit_sulfur_price = chemifacta_economy::bundled_deposit_sulfur_price_per_kg()?;
        let effective_sulfur_silver = depot_sulfur * deposit_sulfur_price
            + (sulphur_kg - depot_sulfur).max(0.0) * shown.industry().input_prices()?.rubber_sulfur;
        // Each deposit's coal, at its own mine's cost a kg.
        let mut coal_unit = Vec::with_capacity(coals.len());
        for c in &coals {
            let kind = &collected.kinds[c.fuel.ok_or_else(|| invalid("coal kind"))?];
            coal_unit.push(fuel_unit_cost(self, economy, &c.source, kind, coal_kg)?);
        }

        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, &(id, position)) in candidates.iter().enumerate() {
            let rates = &delivered[ci];
            let coal = (0..coals.len())
                .filter_map(|j| {
                    let rate = rates[coal_from + j]?;
                    Some((coal_kg * (coal_unit[j] + rate.0), coal_from + j, rate))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let estimate = (|| {
                let crude_rate = rates[0]?;
                let sulphur_rate = rates[1]?;
                let (coal_cost, coal_source, coal_rate) = coal?;
                let mut acc = CostAccumulator::default();
                acc.costs.insert(
                    "raw:crude_rubber".into(),
                    crude_kg_a_day * import.crude_rubber_silver_per_kg * per_t,
                );
                acc.add_leg(
                    CRUDE_CARGO,
                    crude_kg_a_day,
                    crude_rate,
                    &sources[0].0,
                    per_t,
                    false,
                );
                acc.costs
                    .insert("raw:sulfur".into(), effective_sulfur_silver * per_t);
                acc.add_leg("sulfur", sulphur_kg, sulphur_rate, &city, per_t, false);
                acc.costs.insert(
                    "raw:cloth_and_compounds".into(),
                    crude_kg_a_day * inputs.other_materials_silver_per_kg * per_t,
                );
                acc.costs.insert(
                    "fuel:coal".into(),
                    (coal_cost - coal_kg * coal_rate.0) * per_t,
                );
                acc.add_leg(
                    "coal",
                    coal_kg,
                    coal_rate,
                    &sources[coal_source].0,
                    per_t,
                    false,
                );
                acc.add_leg(
                    "rubber_goods",
                    goods_kg_a_day,
                    product_rates[ci]?,
                    &city,
                    per_t,
                    true,
                );
                acc.costs.insert("wages".into(), wages * per_t);
                acc.costs.insert("upkeep".into(), upkeep * per_t);
                acc.costs
                    .insert("capital".into(), construction as f64 / CAPITAL_DAYS * per_t);
                let total: f64 = acc.costs.values().sum();
                total.is_finite().then_some(RubberEstimate {
                    total_cost_per_t: total,
                    costs: acc.costs,
                    grams_per_day: grams,
                    transit_days,
                    legs: acc.legs,
                })
            })();
            sites.push(RubberSiteEstimate {
                site: u64::from(id.0),
                position,
                estimate,
            });
        }
        sites.sort_by(|a, b| {
            let cost = |s: &RubberSiteEstimate| {
                s.estimate
                    .as_ref()
                    .map_or(f64::INFINITY, |e| e.total_cost_per_t)
            };
            cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
        });
        let unestimated = sites
            .iter()
            .all(|s| s.estimate.is_none())
            .then_some(RubberUnestimated::NoPortRoute);
        Ok(RubberComparison { unestimated, sites })
    }
}
