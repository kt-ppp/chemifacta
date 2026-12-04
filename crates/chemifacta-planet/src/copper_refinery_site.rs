//! ELEC3d (docs/process/ELEC3.md 14.6): the location comparison of refined copper,
//! 「精製銅（電解精錬）」. For every candidate point of the shown region: the cost of one tonne
//! of refined copper from an electrolytic refinery of the comparison's size (10 t of anode copper
//! a day) with its steam power house or water wheel on that point, its blister bought from the
//! merchants at the shown city (the price of `BlisterTerms` and the road freight to the point),
//! the cathode copper carried back to the city, the make-up acid at the city market, and the
//! works' and the power house's wages, upkeep and capital. The slime's silver and gold are a
//! credit at the merchant's price. The point of the study: the direct current of the refining is
//! about 0.3 MWh per tonne, so what the cheap power saves is a small part of the cost beside the
//! blister's freight; `dc_cost_share` gives it per site.
//!
//! Simplifications: the blister is bought at the shown city (not from the player's smelters);
//! the freight to the city is taken as the same as from it; the fire refinery is not in the
//! comparison; the bath and the starter sheets are the works' own start and are not priced.
use std::collections::BTreeMap;

use chemifacta_core::{
    electro::copper_refining::AnodeGradeName,
    power::{self, Engine},
};
use chemifacta_economy::{
    BlisterTerms, SlimeSaleSettings,
    regional::works::{
        self, KilnFuel, PowerHouseInput, WorksKind, electrolytic_reference, power_house_silver,
    },
};
use chemifacta_world::Position;

use crate::{
    IronSource, PlanetError, RegionNumber, Result, World,
    elec_site::{Delivered, FreightTable, PowerMode},
    kiln_site::{FuelKind, Source, collect_kiln_sources, fuel_unit_cost, invalid},
};

/// The comparison's plant size: anode copper a day, g [暫定].
pub const REFINERY_GRAMS_PER_DAY: u64 = 10_000_000;
/// The note printed with the comparison: a text key (the wording is the coordinator's, in
/// `game/text/ja.csv`).
pub const REFINERY_NOTE: &str = "location_study.copper_refinery.note";
const CAPITAL_DAYS: f64 = 3650.0;
/// MET2b-3: why a water-wheel site cannot be estimated (text keys; the screen's words are in
/// docs/process/MET2b-3.md section 10). The wheel's site model works (a river cell with a fall
/// and a flow gives a power), but a wheel on the home region's rivers gives a few kilowatts
/// while the refinery's direct current is over a hundred: `wheel_too_weak`. A point that is no
/// river cell with a fall and a flow has `no_wheel_site`; one the roads do not reach,
/// `no_road`.
pub const REFINERY_REASON_WHEEL_TOO_WEAK: &str = "location_study.copper_refinery.wheel_too_weak";
pub const REFINERY_REASON_NO_WHEEL_SITE: &str = "location_study.copper_refinery.no_wheel_site";
pub const REFINERY_REASON_NO_ROAD: &str = "location_study.copper_refinery.no_road";

#[derive(Debug, Clone, PartialEq)]
pub struct RefineryEstimate {
    /// Silver per tonne of refined copper (the slime's credit taken off).
    pub total_cost_per_t: f64,
    /// `raw:blister`, `transport:blister`, `transport:refined_copper`, `raw:sulfuric_acid`,
    /// `fuel:coal`, `transport:coal`, `wages`, `upkeep`, `capital`, `credit:slime` (negative).
    pub costs: BTreeMap<String, f64>,
    pub engine: Engine,
    pub rated_kw: u32,
    /// Direct current, MWh per tonne of refined copper.
    pub dc_mwh_per_t: f64,
    pub coal_kg_per_t: f64,
    pub refined_t_per_day: f64,
    /// The share of the total that the power is (the fuel with its freight, the power house's
    /// wages, upkeep and capital).
    pub power_cost_share: f64,
    /// The water wheel's head, m.
    pub head_m: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RefinerySite {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<RefineryEstimate>,
    /// MET2b-3: why a water-wheel site has no estimate (text keys, `REFINERY_REASON_*`); None
    /// for a site that has one, and for the steam power.
    pub reason: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RefineryComparison {
    pub mode: PowerMode,
    /// No coal found for steam power (a wheel needs only a river with a fall).
    pub unestimated: bool,
    pub note: &'static str,
    /// Cheapest first, then by site; the sites without an estimate last.
    pub sites: Vec<RefinerySite>,
}

impl World {
    /// ELEC3d: the electrolytic copper refinery location comparison of region `number`.
    pub fn compare_refinery_sites(
        &self,
        number: RegionNumber,
        mode: PowerMode,
    ) -> Result<RefineryComparison> {
        let shown = self.region(number)?;
        let region = shown.region();
        let economy = self.economy();
        let points = self.power_points(number, mode)?;
        // Coal of the surveyed deposits (the steam power's fuel).
        let carbonized = std::collections::BTreeSet::new();
        let collected = collect_kiln_sources(self, false, &carbonized)?;
        let kinds = collected.kinds;
        let coals: Vec<Source> = collected
            .fuels
            .into_iter()
            .filter(|f| f.fuel.is_some_and(|k| kinds[k].kind == KilnFuel::Coal))
            .collect();
        let unestimated = mode == PowerMode::Steam && coals.is_empty();
        let empty = |points: Vec<(u64, Position)>| {
            points
                .into_iter()
                .map(|(site, position)| RefinerySite {
                    site,
                    position,
                    estimate: None,
                    reason: None,
                })
                .collect::<Vec<_>>()
        };
        if unestimated {
            return Ok(RefineryComparison {
                mode,
                unestimated,
                note: REFINERY_NOTE,
                sites: empty(points),
            });
        }
        let reference = electrolytic_reference(AnodeGradeName::Blister).map_err(invalid)?;
        let terms = BlisterTerms::bundled().map_err(invalid)?;
        let slime = SlimeSaleSettings::bundled().map_err(invalid)?;
        let rate_kg = REFINERY_GRAMS_PER_DAY as f64 / 1000.0;
        let refined_day_kg = rate_kg / reference.anode_kg_per_kg;
        let per_t = 1000.0 / refined_day_kg;
        // Per tonne of refined copper.
        let anode_kg_per_t = 1000.0 * reference.anode_kg_per_kg;
        let blister_price = terms.price(
            1.0,
            reference.anode_copper,
            reference.anode_silver,
            reference.anode_gold,
        );
        let blister_per_t = anode_kg_per_t * blister_price;
        let slime_credit_per_t = -1000.0
            * slime.payout
            * (reference.silver_kg_per_kg * slime.silver_per_kg_silver
                + reference.gold_kg_per_kg * slime.gold_per_kg_gold);
        let dc_kwh_day = reference.kwh_per_kg * refined_day_kg;
        let acid_kg_day = 0.0005 * refined_day_kg;
        let acid_price = self.quoted_acid_price(number, acid_kg_day.max(1.0))?;
        let refinery_cost = works::works_day_cost(
            economy,
            WorksKind::ElectrolyticRefinery,
            REFINERY_GRAMS_PER_DAY,
            false,
        )
        .map_err(invalid)?;
        let city_position = shown.industry().warehouse_position(region)?;
        let city = IronSource {
            region: number,
            position: city_position,
            deposit: None,
        };
        let mut sources: Vec<(&'static str, IronSource)> = Vec::new();
        sources.push(("blister_copper", city.clone()));
        for f in &coals {
            sources.push(("coal", f.source.clone()));
        }
        let mut freight = FreightTable::new(self, number, sources, city_position)?;
        let grid = shown
            .industry()
            .environment()
            .world_grid()
            .ok_or(PlanetError::Missing("water grid"))?;
        let settings = power::settings().map_err(invalid)?;
        let mut sites = Vec::with_capacity(points.len());
        for (site, at) in points {
            let wheel = if mode == PowerMode::Water {
                self.wheel_at(number, at)?
            } else {
                None
            };
            let land = grid.land_cell_at(at).is_some() && grid.water_node_at(at).is_some();
            if !land || (mode == PowerMode::Water && wheel.is_none()) {
                sites.push(RefinerySite {
                    site,
                    position: at,
                    estimate: None,
                    reason: (mode == PowerMode::Water).then_some(REFINERY_REASON_NO_WHEEL_SITE),
                });
                continue;
            }
            let (delivered, product_rate) = freight.at(region, at)?;
            let (Some(blister_rate), Some(product_rate)) = (delivered[0], product_rate) else {
                sites.push(RefinerySite {
                    site,
                    position: at,
                    estimate: None,
                    reason: (mode == PowerMode::Water).then_some(REFINERY_REASON_NO_ROAD),
                });
                continue;
            };
            let engines: &[Engine] = match mode {
                PowerMode::Steam => &[Engine::SingleExhaust, Engine::Corliss, Engine::Compound],
                PowerMode::Water => &[Engine::WaterWheel],
            };
            let mut best: Option<RefineryEstimate> = None;
            for &engine in engines {
                let load = dc_kwh_day / 24.0;
                let (low, high) = settings.rating_range(engine);
                if load > high as f64 {
                    continue;
                }
                let rated_kw = (load.ceil() as u64).clamp(low, high) as u32;
                let wheel_site = match engine {
                    Engine::WaterWheel => {
                        let Some((s, kw)) = wheel else { continue };
                        if load > kw + 1e-9 {
                            continue;
                        }
                        Some(s)
                    }
                    _ => None,
                };
                let power_input = PowerHouseInput {
                    engine,
                    rated_kw,
                    fuel: KilnFuel::Coal,
                };
                let power_silver = power_house_silver(power_input, wheel_site).map_err(invalid)?;
                let power_day = chemifacta_economy::regional::works::WorksSettings::bundled()
                    .map_err(invalid)?;
                let power_upkeep = power_day.upkeep_per_day(power_silver).map_err(invalid)? as f64;
                let power_wages = economy
                    .labor_quote(settings.crew(engine))
                    .map_err(invalid)? as f64;
                let power_capital = power_silver as f64 / CAPITAL_DAYS;
                // Coal for the boiler.
                let mut coal_kg = 0.0;
                let mut fuel_cost = 0.0;
                let mut coal_freight = 0.0;
                if let Some(s) = settings.engine(engine) {
                    let steam = power::steam_kg(s, f64::from(rated_kw), dc_kwh_day, 24.0)
                        .map_err(invalid)?;
                    let boiler_j = power::boiler_heat_j(steam).map_err(invalid)?;
                    let mut pick: Option<(f64, f64, f64, f64)> = None;
                    for (i, f) in coals.iter().enumerate() {
                        let Some(rate) = delivered[i + 1] else {
                            continue;
                        };
                        let kind: &FuelKind = &kinds[f.fuel.ok_or(PlanetError::Missing("fuel"))?];
                        let kg = boiler_j / kind.heat.combustion_j_per_kg;
                        let unit = fuel_unit_cost(
                            self,
                            economy,
                            &Delivered {
                                source: f.source.clone(),
                                rate,
                            }
                            .source,
                            kind,
                            kg,
                        )?;
                        let cost = kg * (unit + rate.0);
                        if pick.is_none_or(|p| cost < p.0) {
                            pick = Some((cost, kg, kg * unit, kg * rate.0));
                        }
                    }
                    let Some((_, kg, fuel, haul)) = pick else {
                        continue;
                    };
                    coal_kg = kg;
                    fuel_cost = fuel;
                    coal_freight = haul;
                }
                let mut costs = BTreeMap::new();
                costs.insert("raw:blister".to_owned(), blister_per_t);
                costs.insert(
                    "transport:blister".to_owned(),
                    anode_kg_per_t * blister_rate.0,
                );
                costs.insert(
                    "transport:refined_copper".to_owned(),
                    1000.0 * product_rate.0,
                );
                costs.insert(
                    "raw:sulfuric_acid".to_owned(),
                    acid_kg_day * acid_price * per_t,
                );
                costs.insert("fuel:coal".to_owned(), fuel_cost * per_t);
                costs.insert("transport:coal".to_owned(), coal_freight * per_t);
                costs.insert(
                    "wages".to_owned(),
                    (refinery_cost.wages + power_wages) * per_t,
                );
                costs.insert(
                    "upkeep".to_owned(),
                    (refinery_cost.upkeep + power_upkeep) * per_t,
                );
                costs.insert(
                    "capital".to_owned(),
                    (refinery_cost.capital + power_capital) * per_t,
                );
                costs.insert("credit:slime".to_owned(), slime_credit_per_t);
                let total: f64 = costs.values().sum();
                if !total.is_finite() {
                    continue;
                }
                let power_cost =
                    (fuel_cost + coal_freight + power_wages + power_upkeep + power_capital) * per_t;
                let estimate = RefineryEstimate {
                    total_cost_per_t: total,
                    costs,
                    engine,
                    rated_kw,
                    dc_mwh_per_t: reference.kwh_per_kg,
                    coal_kg_per_t: coal_kg * per_t,
                    refined_t_per_day: refined_day_kg / 1000.0,
                    power_cost_share: power_cost / total,
                    head_m: wheel_site.map(|s| s.head_m),
                };
                if best
                    .as_ref()
                    .is_none_or(|b| estimate.total_cost_per_t < b.total_cost_per_t)
                {
                    best = Some(estimate);
                }
            }
            // A wheel that cannot carry the refinery's load is the reason of a water site
            // without an estimate.
            let reason = if best.is_none() && mode == PowerMode::Water {
                Some(REFINERY_REASON_WHEEL_TOO_WEAK)
            } else {
                None
            };
            sites.push(RefinerySite {
                site,
                position: at,
                estimate: best,
                reason,
            });
        }
        sites.sort_by(|a, b| match (&a.estimate, &b.estimate) {
            (Some(x), Some(y)) => x
                .total_cost_per_t
                .total_cmp(&y.total_cost_per_t)
                .then(a.site.cmp(&b.site)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.site.cmp(&b.site),
        });
        Ok(RefineryComparison {
            mode,
            unestimated: sites.iter().all(|s| s.estimate.is_none()),
            note: REFINERY_NOTE,
            sites,
        })
    }
}
