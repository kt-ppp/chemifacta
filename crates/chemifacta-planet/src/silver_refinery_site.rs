//! MET3b-2 (docs/process/MET3b-2.md section 6): the location comparison of silver bullion,
//! 「銀地金」. For every candidate point of the shown region: the cost of one tonne of raw lead
//! (bullion with silver in it) refined by a silver refinery of the comparison's size (10 t of raw
//! lead a day) with the default chain (`SilverRefineryState::default`) on that point: the raw lead
//! at the shown city's lead price and its road freight to the point; the coal from the cheapest
//! delivered surveyed carbonized coal deposit; the works' wages, upkeep and capital; the poor
//! lead, the litharge and the silver bullion carried back to the city, the poor lead and the
//! litharge credited at the city's market reference prices and the silver at the mint's parity.
//!
//! The silver content of the raw lead is the player's assay (`silver_g_per_t`); without an assay
//! the comparison does not credit any silver (`assayed: false`) and says what content the lead
//! would have to hold for the point to cover its cost (`break_even_g_per_t`), which needs none.
//!
//! Simplifications: the raw lead is valued at the city's lead price (the player's lead works are
//! not searched for); the slime's boil is not in the comparison; the silver is sold at the
//! mint's parity without its daily cap.
use std::collections::BTreeMap;

use chemifacta_economy::{
    MintSettings, Ware, WareSettings,
    regional::works::{self, KilnFuel, SilverRefineryState, WorksKind, silver_refinery_reference},
};
use chemifacta_world::Position;

use crate::{
    IronSource, PlanetError, RegionNumber, Result, World,
    elec_site::FreightTable,
    kiln_site::{FuelKind, Source, collect_kiln_sources, fuel_unit_cost, invalid},
};

/// The comparison's plant size: raw lead a day, g [暫定].
pub const SILVER_GRAMS_PER_DAY: u64 = 10_000_000;
/// The note printed with the comparison: a text key (the wording is the coordinator's).
pub const SILVER_NOTE: &str = "location_study.silver_bullion.note";
/// Why no silver is credited: the lead has not been assayed (text key; the wording is TODO).
pub const SILVER_NOT_ASSAYED: &str = "location_study.silver_bullion.not_assayed";

#[derive(Debug, Clone, PartialEq)]
pub struct SilverEstimate {
    /// Silver (the currency) per tonne of raw lead, the credits taken off.
    pub total_cost_per_t: f64,
    /// `raw:lead_bullion`, `transport:lead_bullion`, `fuel:coal`, `transport:coal`, `wages`,
    /// `upkeep`, `capital`, `transport:products`, `credit:poor_lead`, `credit:litharge`,
    /// `credit:silver` (negative; none without an assay).
    pub costs: BTreeMap<String, f64>,
    pub assayed: bool,
    /// The silver content of the raw lead (g/t) at which the total is zero.
    pub break_even_g_per_t: Option<f64>,
    /// Per tonne of raw lead.
    pub coal_kg_per_t: f64,
    pub person_days_per_t: f64,
    pub silver_kg_per_t: f64,
    pub poor_lead_kg_per_t: f64,
    pub litharge_kg_per_t: f64,
    pub steps_run: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SilverSite {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<SilverEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SilverComparison {
    /// No surveyed coal to burn.
    pub unestimated: bool,
    pub assayed: bool,
    pub note: &'static str,
    /// Cheapest first, then by site; the sites without an estimate last.
    pub sites: Vec<SilverSite>,
}

/// Prices of the comparison's goods at the shown city.
struct Prices {
    lead: f64,
    litharge: f64,
    silver: f64,
}

impl World {
    /// MET3b-2: the silver bullion location comparison of region `number`. `silver_g_per_t` is the
    /// assayed silver content of the raw lead, g per tonne (None: not assayed).
    pub fn compare_silver_sites(
        &self,
        number: RegionNumber,
        silver_g_per_t: Option<f64>,
    ) -> Result<SilverComparison> {
        let shown = self.region(number)?;
        let region = shown.region();
        let economy = self.economy();
        let state = SilverRefineryState::default();
        let points: Vec<(u64, Position)> = shown
            .industry()
            .site_candidates(region)?
            .iter()
            .map(|&(id, p)| (u64::from(id.0), p))
            .collect();
        let carbonized = std::collections::BTreeSet::new();
        let collected = collect_kiln_sources(self, false, &carbonized)?;
        let kinds = collected.kinds;
        let coals: Vec<Source> = collected
            .fuels
            .into_iter()
            .filter(|f| f.fuel.is_some_and(|k| kinds[k].kind == KilnFuel::Coal))
            .collect();
        let assayed = silver_g_per_t.is_some();
        if coals.is_empty() {
            return Ok(SilverComparison {
                unestimated: true,
                assayed,
                note: SILVER_NOTE,
                sites: points
                    .into_iter()
                    .map(|(site, position)| SilverSite {
                        site,
                        position,
                        estimate: None,
                    })
                    .collect(),
            });
        }
        let lead = WareSettings::bundled(Ware::Lead).map_err(invalid)?;
        let litharge = WareSettings::bundled(Ware::Litharge).map_err(invalid)?;
        let mint = MintSettings::bundled().map_err(invalid)?;
        let prices = Prices {
            lead: lead.reference_price_per_kg,
            litharge: litharge.reference_price_per_kg,
            silver: mint.silver_per_kg_silver,
        };
        let rate_kg = SILVER_GRAMS_PER_DAY as f64 / 1000.0;
        let per_t = 1000.0 / rate_kg;
        let works_cost = works::works_day_cost(
            economy,
            WorksKind::SilverRefinery,
            SILVER_GRAMS_PER_DAY,
            false,
        )
        .map_err(invalid)?;
        let city_position = shown.industry().warehouse_position(region)?;
        let city = IronSource {
            region: number,
            position: city_position,
            deposit: None,
        };
        let mut sources: Vec<(&'static str, IronSource)> = vec![("lead_bullion", city)];
        for f in &coals {
            sources.push(("coal", f.source.clone()));
        }
        let mut freight = FreightTable::new(self, number, sources, city_position)?;
        let content = silver_g_per_t.unwrap_or(0.0);
        let reference = silver_refinery_reference(content, &state).map_err(invalid)?;
        // Per tonne of raw lead.
        let coal_kg = reference.coal_kg;
        let mut sites = Vec::with_capacity(points.len());
        for (site, at) in points {
            let (delivered, product_rate) = freight.at(region, at)?;
            let (Some(lead_rate), Some(product_rate)) = (delivered[0], product_rate) else {
                sites.push(SilverSite {
                    site,
                    position: at,
                    estimate: None,
                });
                continue;
            };
            // The coal: the cheapest delivered source.
            let mut pick: Option<(f64, f64, f64)> = None;
            for (i, f) in coals.iter().enumerate() {
                let Some(rate) = delivered[i + 1] else {
                    continue;
                };
                let kind: &FuelKind = &kinds[f.fuel.ok_or(PlanetError::Missing("fuel"))?];
                let kg = coal_kg * rate_kg / 1000.0;
                let unit = fuel_unit_cost(self, economy, &f.source, kind, kg.max(1.0))?;
                let cost = coal_kg * (unit + rate.0);
                if pick.is_none_or(|p| cost < p.0) {
                    pick = Some((cost, coal_kg * unit, coal_kg * rate.0));
                }
            }
            let Some((_, fuel, coal_freight)) = pick else {
                sites.push(SilverSite {
                    site,
                    position: at,
                    estimate: None,
                });
                continue;
            };
            let make = |g_per_t: f64| -> Result<(BTreeMap<String, f64>, f64)> {
                let r = silver_refinery_reference(g_per_t, &state).map_err(invalid)?;
                let mut costs = BTreeMap::new();
                costs.insert("raw:lead_bullion".to_owned(), 1000.0 * prices.lead);
                costs.insert("transport:lead_bullion".to_owned(), 1000.0 * lead_rate.0);
                costs.insert(
                    "fuel:coal".to_owned(),
                    r.coal_kg * fuel / coal_kg.max(1e-12),
                );
                costs.insert(
                    "transport:coal".to_owned(),
                    r.coal_kg * coal_freight / coal_kg.max(1e-12),
                );
                costs.insert("wages".to_owned(), works_cost.wages * per_t);
                costs.insert("upkeep".to_owned(), works_cost.upkeep * per_t);
                costs.insert("capital".to_owned(), works_cost.capital * per_t);
                costs.insert(
                    "transport:products".to_owned(),
                    (r.poor_kg + r.litharge_kg + r.silver_in_bullion_kg) * product_rate.0,
                );
                costs.insert("credit:poor_lead".to_owned(), -r.poor_kg * prices.lead);
                costs.insert(
                    "credit:litharge".to_owned(),
                    -r.litharge_kg * prices.litharge,
                );
                Ok((costs, r.silver_in_bullion_kg))
            };
            let (mut costs, silver_kg) = make(content)?;
            if assayed {
                costs.insert("credit:silver".to_owned(), -silver_kg * prices.silver);
            }
            let total: f64 = costs.values().sum();
            // The content at which the silver's credit covers the rest (bisection; the cost of
            // the chain depends on the content only through the steps).
            let net = |g: f64| -> Result<f64> {
                let (c, s) = make(g)?;
                Ok(c.values().sum::<f64>() - s * prices.silver)
            };
            let break_even = {
                let (mut lo, mut hi) = (0.0_f64, 20_000.0_f64);
                if net(hi)? > 0.0 {
                    None
                } else {
                    for _ in 0..40 {
                        let mid = 0.5 * (lo + hi);
                        if net(mid)? > 0.0 {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    Some(hi)
                }
            };
            if !total.is_finite() {
                sites.push(SilverSite {
                    site,
                    position: at,
                    estimate: None,
                });
                continue;
            }
            sites.push(SilverSite {
                site,
                position: at,
                estimate: Some(SilverEstimate {
                    total_cost_per_t: total,
                    costs,
                    assayed,
                    break_even_g_per_t: break_even,
                    coal_kg_per_t: reference.coal_kg,
                    person_days_per_t: reference.person_days,
                    silver_kg_per_t: silver_kg,
                    poor_lead_kg_per_t: reference.poor_kg,
                    litharge_kg_per_t: reference.litharge_kg,
                    steps_run: reference.steps_run,
                }),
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
        Ok(SilverComparison {
            unestimated: sites.iter().all(|s| s.estimate.is_none()),
            assayed,
            note: SILVER_NOTE,
            sites,
        })
    }
}
