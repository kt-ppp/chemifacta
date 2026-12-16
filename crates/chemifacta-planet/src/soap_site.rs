//! FAT1d (docs/design/fat1-soap.md): location comparison of the soap works
//! (「石けん」) and water-body analysis lookup for city & candidate intakes.
//! BUG2: the soda ash and quicklime are weighed by their Na2CO3 and free CaO,
//! as in the works (`reagent_estimate`).
use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{
    metallurgy::lot::Lot,
    soap::{
        lots,
        works::{SoapBatchInput, extra_salt_to_grain, run_batch, works_settings},
    },
};
use chemifacta_economy::{
    EconomyConfig, SoapMarketSettings, Ware, WareSettings,
    regional::{
        FactoryProduct,
        haul::Haul,
        works::{self, KilnFuel, WorksKind, slag_price_per_kg, soap::river_water_parts},
    },
};
use chemifacta_environment::{Environment, Stock};
use chemifacta_logistics::NodeId;
use chemifacta_world::{Position, Property, Region, Substance, SurveyTarget};

use crate::{
    HOME_REGION, InterRegionNetwork, IronSource, PlanetError, RegionNumber, Result, World,
    kiln_site::{collect_kiln_sources, elements, fuel_unit_cost, invalid},
};

/// Default soap works batch fat input on the build form, g (1.36 t / 4-day batch).
pub const SOAP_BATCH_FAT_GRAMS: u64 = 1_360_000;

/// One input (or the soap product) leg for a candidate site, per tonne of soap.
#[derive(Debug, Clone, PartialEq)]
pub struct SoapLeg {
    /// `tallow`, `coconut_oil`, `soda_ash`, `quicklime`, `salt`, `coal`, `wood`,
    /// `charcoal`, or outgoing `soap`.
    pub material: &'static str,
    pub kg_per_t: f64,
    pub km: f64,
    pub cost_per_t: f64,
    pub source: IronSource,
    pub outgoing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoapEstimate {
    /// Silver per tonne of soap.
    pub total_cost_per_t: f64,
    /// `raw:<mat>`, `fuel:<fuel>`, `waste:mud_scum`, `transport:<mat>`,
    /// `wages`, `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    pub tallow_percent: u8,
    pub fuel: KilnFuel,
    pub fuel_t_per_t: f64,
    pub soap_t_per_batch: f64,
    pub soap_t_per_day: f64,
    pub water_hardness_mg_l: f64,
    pub hardness_loss_kg_per_batch: f64,
    pub active_fraction: f64,
    pub legs: Vec<SoapLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoapSite {
    pub site: NodeId,
    pub position: Position,
    pub water_analyzed: bool,
    pub estimate: Option<SoapEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoapComparison {
    /// True when no candidate site could be estimated.
    pub unestimated: bool,
    /// True when no candidate site's water body has been analyzed yet.
    pub unestimated_water: bool,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<SoapSite>,
}

/// The survey targets (rivers and the lake) that sit directly on a water node.
fn direct_water_targets(
    region: &Region,
    env: &Environment,
) -> Result<BTreeMap<u32, Vec<SurveyTarget>>> {
    let grid = env.world_grid().ok_or(PlanetError::Missing("water grid"))?;
    let terrain = region.truth().terrain();
    let mut direct: BTreeMap<u32, Vec<SurveyTarget>> = BTreeMap::new();
    for river in region.truth().rivers() {
        let target = SurveyTarget::River(river.id);
        for &cell in &river.path {
            if let Some(pos) = terrain.position(cell)
                && let Some(node) = grid.water_node_at(pos)
            {
                let list = direct.entry(node).or_default();
                if !list.contains(&target) {
                    list.push(target);
                }
            }
        }
    }
    if let Some(lake_node) = env.lake_node()
        && let Some(lake) = region.truth().lakes().first()
    {
        direct.insert(lake_node, vec![SurveyTarget::Lake(lake.id)]);
    }
    Ok(direct)
}

/// The targets of the first water node on `start`'s way downstream that has
/// any (`start` itself included); `None` when the water never reaches one.
fn resolve_water_targets(
    env: &Environment,
    direct: &BTreeMap<u32, Vec<SurveyTarget>>,
    start: u32,
    max_hops: usize,
) -> Option<Vec<SurveyTarget>> {
    let mut cur = start;
    for _ in 0..=max_hops {
        if let Some(targets) = direct.get(&cur) {
            return Some(targets.clone());
        }
        // PERF4: the node's own record; `water_nodes()` builds a map of every node.
        let next = env.water_node_downstream(cur).flatten()?;
        cur = next;
    }
    None
}

/// Map every water node in `env` to the river/lake survey target(s) it sits on
/// or drains downstream into.
pub(crate) fn water_targets_by_node(
    region: &Region,
    env: &Environment,
) -> Result<BTreeMap<u32, Vec<SurveyTarget>>> {
    let direct = direct_water_targets(region, env)?;
    let max_hops = env.water_node_count();
    let mut resolved = BTreeMap::new();
    for &start in env.water_nodes().keys() {
        if let Some(targets) = resolve_water_targets(env, &direct, start, max_hops) {
            resolved.insert(start, targets);
        }
    }
    Ok(resolved)
}

/// `water_targets_by_node(region, env)[node]` without resolving the other
/// nodes (PERF4: the city's intake only).
pub(crate) fn water_targets_at(
    region: &Region,
    env: &Environment,
    node: u32,
) -> Result<Option<Vec<SurveyTarget>>> {
    let direct = direct_water_targets(region, env)?;
    Ok(resolve_water_targets(
        env,
        &direct,
        node,
        env.water_node_count(),
    ))
}

/// Surveyed lake and river targets that have both `CaCl2` and `MgCl2`
/// dissolved-salt analyses recorded in `region.knowledge()`.
pub(crate) fn analyzed_water_targets(region: &Region) -> BTreeSet<SurveyTarget> {
    region
        .knowledge()
        .reports()
        .iter()
        .filter(|r| matches!(r.target, SurveyTarget::River(_) | SurveyTarget::Lake(_)))
        .filter(|r| {
            let has = |sub| {
                r.measurements
                    .iter()
                    .any(|m| m.property == Property::DissolvedComponentMgPerWaterLiter(sub))
            };
            has(Substance::CaCl2) && has(Substance::MgCl2)
        })
        .map(|r| r.target)
        .collect()
}

/// Live river intake water hardness (`mg/L` as `CaCO3`) and node ID for a
/// generated region and its `Environment`.
pub(crate) fn region_city_intake_hardness(
    region: &Region,
    env: &Environment,
) -> Result<(u32, f64)> {
    let intake = region
        .truth()
        .cities()
        .first()
        .and_then(|city| env.intakes().iter().find(|i| i.city_id == city.id))
        .or_else(|| env.intakes().first())
        .ok_or(PlanetError::Missing("city water intake"))?;
    let stock = env
        .water_node_stock(intake.water_node)
        .ok_or(PlanetError::Missing("city intake water node"))?;
    let hardness = chemifacta_environment::water_hardness_caco3_mg_l(stock)?.unwrap_or(0.0);
    Ok((intake.water_node, hardness))
}

#[derive(Clone)]
struct TypedSource {
    cargo: &'static str,
    source: IronSource,
}

impl World {
    /// FAT1d: soapworks location comparison for established region `number`.
    pub fn compare_soap_sites(
        &self,
        number: RegionNumber,
        lab_carbonized: &BTreeSet<String>,
    ) -> Result<SoapComparison> {
        let e = elements()?;
        let shown = self.region(number)?;
        let env = shown.industry().environment();
        let grid = env.world_grid().ok_or(PlanetError::Missing("water grid"))?;
        let node_targets = water_targets_by_node(shown.region(), env)?;
        let analyzed = analyzed_water_targets(shown.region());
        let candidates = shown.industry().site_candidates(shown.region())?;

        let site_analyzed = |pos: Position| -> bool {
            grid.water_node_at(pos)
                .and_then(|nid| node_targets.get(&nid))
                .is_some_and(|targets| targets.iter().any(|t| analyzed.contains(t)))
        };
        let unestimated_water = !candidates.iter().any(|&(_, at)| site_analyzed(at));

        let mut carbonized: BTreeSet<String> = lab_carbonized.clone();
        for s in self.regions().values() {
            carbonized.extend(s.industry().carbonized().iter().cloned());
        }
        let collected = collect_kiln_sources(self, false, &carbonized)?;
        let fuels = collected.fuels;
        let kinds = collected.kinds;

        let soap_mkt = SoapMarketSettings::bundled()?;
        let eco_cfg = EconomyConfig::bundled()?;
        let soda_price = eco_cfg
            .market_prices
            .iter()
            .find(|p| p.component == "Na2CO3")
            .map(|p| p.silver_per_kg)
            .ok_or(PlanetError::Missing("soda-ash price"))?;
        let home_salt_price = eco_cfg
            .market_prices
            .iter()
            .find(|p| p.component == "NaCl")
            .map(|p| p.silver_per_kg)
            .ok_or(PlanetError::Missing("salt price"))?;
        let salt_price = if number == HOME_REGION {
            home_salt_price
        } else {
            self.city_market_settings(number)?
                .salt_price_per_kg
                .unwrap_or(home_salt_price)
        };
        let lime_price = WareSettings::bundled(Ware::Lime)?.reference_price_per_kg;
        let waste_price = slag_price_per_kg()?;

        let mut tallows: Vec<IronSource> = Vec::new();
        for (&n, s) in self.regions() {
            let pop = s
                .region()
                .truth()
                .cities()
                .first()
                .map_or(0, |c| c.population) as f64;
            let cap = soap_mkt.tallow_cap_kg_per_person_year * pop;
            let inc_use = soap_mkt.kg_per_person_year
                * pop
                * soap_mkt.incumbent_fat_kg_per_soap_kg
                * soap_mkt.incumbent_tallow_share;
            if cap > inc_use + 1.0 {
                tallows.push(IronSource {
                    region: n,
                    position: s.industry().warehouse_position(s.region())?,
                    deposit: None,
                });
            }
        }
        let mut coconuts: Vec<IronSource> = Vec::new();
        let coco_port = soap_mkt.coconut_oil_port_region;
        if let Some(ps) = self.regions().get(&coco_port) {
            coconuts.push(IronSource {
                region: coco_port,
                position: ps.industry().warehouse_position(ps.region())?,
                deposit: None,
            });
        }

        if unestimated_water || fuels.is_empty() || (tallows.is_empty() && coconuts.is_empty()) {
            let sites = candidates
                .iter()
                .map(|&(id, at)| SoapSite {
                    site: id,
                    position: at,
                    water_analyzed: site_analyzed(at),
                    estimate: None,
                })
                .collect();
            return Ok(SoapComparison {
                unestimated: true,
                unestimated_water,
                sites,
            });
        }

        let city_position = shown.industry().warehouse_position(shown.region())?;
        let mut sodas = vec![IronSource {
            region: number,
            position: city_position,
            deposit: None,
        }];
        // BUG2: each soda source's Na2CO3 share (the merchants' pure).
        let mut soda_shares = vec![1.0];
        for (&id, f) in shown.industry().factories() {
            if f.product() == FactoryProduct::SodaAsh {
                sodas.push(IronSource {
                    region: number,
                    position: f.position,
                    deposit: None,
                });
                soda_shares.push(self.estimate_soda_share(number, id)?);
            }
        }

        let mut limes = vec![IronSource {
            region: number,
            position: city_position,
            deposit: None,
        }];
        // BUG2: and each lime source's quicklime.
        let mut quicklimes = vec![self.estimate_quicklime(number)?];
        for (&n, s) in self.regions() {
            for w in s.industry().works().values() {
                if w.kind == WorksKind::LimeKiln {
                    limes.push(IronSource {
                        region: n,
                        position: w.position,
                        deposit: None,
                    });
                    quicklimes.push(self.estimate_quicklime(n)?);
                }
            }
        }

        let mut salts = vec![IronSource {
            region: number,
            position: city_position,
            deposit: None,
        }];
        for f in shown.industry().factories().values() {
            if f.product() == FactoryProduct::Salt {
                salts.push(IronSource {
                    region: number,
                    position: f.position,
                    deposit: None,
                });
            }
        }

        let mut all: Vec<TypedSource> = Vec::new();
        let i_tallow = 0;
        for s in &tallows {
            all.push(TypedSource {
                cargo: "tallow",
                source: s.clone(),
            });
        }
        let i_coco = all.len();
        for s in &coconuts {
            all.push(TypedSource {
                cargo: "coconut_oil",
                source: s.clone(),
            });
        }
        let i_soda = all.len();
        for s in &sodas {
            all.push(TypedSource {
                cargo: "soda_ash",
                source: s.clone(),
            });
        }
        let i_lime = all.len();
        for s in &limes {
            all.push(TypedSource {
                cargo: "quicklime",
                source: s.clone(),
            });
        }
        let i_salt = all.len();
        for s in &salts {
            all.push(TypedSource {
                cargo: "salt",
                source: s.clone(),
            });
        }
        let i_fuel = all.len();
        for f in &fuels {
            let cargo = match kinds[f.fuel.unwrap()].kind {
                KilnFuel::Coal => "coal",
                KilnFuel::Wood => "wood",
                KilnFuel::Charcoal => "charcoal",
            };
            all.push(TypedSource {
                cargo,
                source: f.source.clone(),
            });
        }

        let mut roads: BTreeMap<RegionNumber, Haul> = BTreeMap::new();
        for (&n, s) in self.regions() {
            roads.insert(n, s.industry().haul(s.region())?);
        }
        let mut to_city: Vec<Option<(f64, f64)>> = Vec::with_capacity(all.len());
        for entry in &all {
            let n = entry.source.region;
            if n == number {
                to_city.push(Some((0.0, 0.0)));
                continue;
            }
            let road = roads
                .get_mut(&n)
                .ok_or(PlanetError::Missing("region road"))?;
            let city = road.city;
            let region = self.region(n)?.region();
            to_city.push(road.rates_from(region, entry.source.position, &[city])?[0]);
        }

        let catalog = shown.industry().logistics().catalog();
        let mut between: BTreeMap<(RegionNumber, &'static str), Option<(f64, f64)>> =
            BTreeMap::new();
        for entry in &all {
            let n = entry.source.region;
            if n != number {
                between.entry((n, entry.cargo)).or_insert_with(|| {
                    InterRegionNetwork::cargo_freight(
                        self.config(),
                        catalog,
                        n,
                        number,
                        entry.cargo,
                    )
                    .ok()
                    .map(|f| (f.freight_per_kg, f.distance_km as f64))
                });
            }
        }

        let core_soap = works_settings().map_err(invalid)?;
        let form = &core_soap.formulation;
        let fat_kg = SOAP_BATCH_FAT_GRAMS as f64 / 1000.0;
        let soda_kg = fat_kg * form.soda_ash_per_fat_kg;
        let lime_kg = fat_kg * form.quicklime_per_fat_kg;
        let salt_kg = fat_kg * form.salt_per_fat_kg;
        let caust_w = fat_kg * form.causticize_water_per_fat_kg;
        let kettle_w = fat_kg * form.kettle_water_per_fat_kg;
        let total_w = caust_w + kettle_w;
        let caust_share = caust_w / total_w;
        let need_water_ug = (total_w.round() as u128) * 1_000_000_000;
        let batch_days = core_soap.works.batch_days as f64;

        let soda_lot = lots::soda_ash(soda_kg, "soap-site", e).map_err(invalid)?;
        let salt_lot = lots::salt(salt_kg, "soap-site", e).map_err(invalid)?;
        let salt_sample = lots::salt(1.0, "soap-site", e).map_err(invalid)?;

        let blends: Vec<(u8, Lot)> = [100u8, 60, 0]
            .into_iter()
            .filter(|&pct| {
                (pct == 0 || !tallows.is_empty()) && (pct == 100 || !coconuts.is_empty())
            })
            .map(|pct| {
                let t_kg = fat_kg * f64::from(pct) / 100.0;
                let c_kg = fat_kg - t_kg;
                let mut comps = Vec::new();
                if t_kg > 0.0 {
                    comps.extend(
                        lots::fat("tallow", t_kg, 0.0, "soap-site", e)
                            .map_err(invalid)?
                            .0
                            .components,
                    );
                }
                if c_kg > 0.0 {
                    comps.extend(
                        lots::fat("coconut_oil", c_kg, 0.0, "soap-site", e)
                            .map_err(invalid)?
                            .0
                            .components,
                    );
                }
                Ok((
                    pct,
                    Lot::new(chemifacta_core::soap::MATERIAL_MIX, "soap-site", comps),
                ))
            })
            .collect::<Result<Vec<_>>>()?;

        let economy = self.economy();
        let day_cost = works::works_day_cost(
            economy,
            WorksKind::SoapWorks,
            SOAP_BATCH_FAT_GRAMS / 4,
            false,
        )
        .map_err(invalid)?;
        let batch_wages = day_cost.wages * batch_days;
        let batch_upkeep = day_cost.upkeep * batch_days;
        let batch_capital = day_cost.capital * batch_days;

        let shown_road = roads
            .get_mut(&number)
            .ok_or(PlanetError::Missing("region road"))?;
        let city = shown_road.city;
        let mut points: Vec<Position> = all
            .iter()
            .map(|entry| {
                if entry.source.region == number {
                    entry.source.position
                } else {
                    city
                }
            })
            .collect();
        points.push(city);
        let city_source = IronSource {
            region: number,
            position: city,
            deposit: None,
        };

        let mut sites = Vec::with_capacity(candidates.len());
        for &(id, at) in &candidates {
            let w_ok = site_analyzed(at);
            if !w_ok {
                sites.push(SoapSite {
                    site: id,
                    position: at,
                    water_analyzed: false,
                    estimate: None,
                });
                continue;
            }
            let Some(water_node) = grid.water_node_at(at) else {
                sites.push(SoapSite {
                    site: id,
                    position: at,
                    water_analyzed: true,
                    estimate: None,
                });
                continue;
            };
            let Some(node) = env.water_nodes().get(&water_node) else {
                sites.push(SoapSite {
                    site: id,
                    position: at,
                    water_analyzed: true,
                    estimate: None,
                });
                continue;
            };
            let avail_w = node.stock.water_mass().0;
            if avail_w < need_water_ug {
                sites.push(SoapSite {
                    site: id,
                    position: at,
                    water_analyzed: true,
                    estimate: None,
                });
                continue;
            }
            let w_parcel = river_portion(&node.stock, need_water_ug, avail_w)?;
            let (w_caust, w_kettle, _) =
                river_water_parts(&w_parcel, caust_share, e).map_err(invalid)?;
            let hardness =
                chemifacta_environment::water_hardness_caco3_mg_l(&node.stock)?.unwrap_or(0.0);

            let rates = shown_road.rates_from(shown.region(), at, &points)?;
            let delivered: Vec<Option<(f64, f64)>> = all
                .iter()
                .enumerate()
                .map(|(i, entry)| {
                    let here = rates[i]?;
                    if entry.source.region == number {
                        return Some(here);
                    }
                    let (c1, k1) = to_city[i]?;
                    let (c2, k2) = between
                        .get(&(entry.source.region, entry.cargo))
                        .copied()
                        .flatten()?;
                    Some((c1 + c2 + here.0, k1 + k2 + here.1))
                })
                .collect();
            let product_rate = rates[all.len()];

            let cheapest = |start: usize, end: usize| -> Option<(usize, (f64, f64))> {
                (start..end)
                    .filter_map(|i| delivered[i].map(|r| (i, r)))
                    .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)))
            };
            let tallow_src = cheapest(i_tallow, i_coco);
            let coco_src = cheapest(i_coco, i_soda);
            // BUG2: the cheapest soda ash and quicklime by their Na2CO3 and
            // free lime.
            let soda_src = (i_soda..i_lime)
                .filter_map(|i| delivered[i].map(|r| (i, r)))
                .min_by(|a, b| {
                    let per = |x: &(usize, (f64, f64))| x.1.0 / soda_shares[x.0 - i_soda];
                    per(a).total_cmp(&per(b)).then(a.0.cmp(&b.0))
                });
            let Some((soda_i, soda_rate)) = soda_src else {
                sites.push(SoapSite {
                    site: id,
                    position: at,
                    water_analyzed: true,
                    estimate: None,
                });
                continue;
            };
            let lime_src = (i_lime..i_salt)
                .filter_map(|i| delivered[i].map(|r| (i, r)))
                .min_by(|a, b| {
                    let per = |x: &(usize, (f64, f64))| {
                        (lime_price + x.1.0) / quicklimes[x.0 - i_lime].free_share
                    };
                    per(a).total_cmp(&per(b)).then(a.0.cmp(&b.0))
                });
            let Some((lime_i, lime_rate)) = lime_src else {
                sites.push(SoapSite {
                    site: id,
                    position: at,
                    water_analyzed: true,
                    estimate: None,
                });
                continue;
            };
            let Some((salt_i, salt_rate)) = cheapest(i_salt, i_fuel) else {
                sites.push(SoapSite {
                    site: id,
                    position: at,
                    water_analyzed: true,
                    estimate: None,
                });
                continue;
            };

            let soda_haul_kg = soda_kg / soda_shares[soda_i - i_soda];
            let (lime_lot, quicklime_kg) = quicklimes[lime_i - i_lime].holding(lime_kg);

            let mut best: Option<SoapEstimate> = None;
            for (tallow_pct, fat_lot) in &blends {
                let t_kg = fat_kg * f64::from(*tallow_pct) / 100.0;
                let c_kg = fat_kg - t_kg;
                if t_kg > 0.0 && tallow_src.is_none() {
                    continue;
                }
                if c_kg > 0.0 && coco_src.is_none() {
                    continue;
                }
                let base_input = SoapBatchInput {
                    fat: fat_lot,
                    soda_ash: &soda_lot,
                    quicklime: &lime_lot,
                    salt: &salt_lot,
                    water_causticize: &w_caust,
                    water_kettle: &w_kettle,
                    caustic: None,
                };
                let mut batch_salt_kg = salt_kg;
                let out = match run_batch(base_input, e) {
                    Ok(o) if o.grained => o,
                    Ok(o) => match extra_salt_to_grain(base_input, &salt_sample, e) {
                        Ok(Some(extra)) if extra > 0.0 => {
                            batch_salt_kg = salt_kg + extra;
                            let grain_salt =
                                lots::salt(batch_salt_kg, "soap-site", e).map_err(invalid)?;
                            match run_batch(
                                SoapBatchInput {
                                    salt: &grain_salt,
                                    ..base_input
                                },
                                e,
                            ) {
                                Ok(go) => go,
                                Err(_) => continue,
                            }
                        }
                        _ => o,
                    },
                    Err(_) => continue,
                };
                let soap_kg = out.soap.mass_kg(e).map_err(invalid)?;
                if soap_kg <= 0.0 {
                    continue;
                }
                let mud_kg = out.mud_scum.mass_kg(e).map_err(invalid)?;
                let per_t = 1000.0 / soap_kg;

                for (fi, fuel) in fuels.iter().enumerate() {
                    let Some(fuel_rate) = delivered[i_fuel + fi] else {
                        continue;
                    };
                    let ki = fuel.fuel.ok_or(PlanetError::Missing("fuel kind"))?;
                    let kind = &kinds[ki];
                    let Ok(fuel_kg) = out.heat.fuel_kg(&kind.heat) else {
                        continue;
                    };
                    if fuel_kg <= 0.0 || !fuel_kg.is_finite() {
                        continue;
                    }
                    let fuel_unit = fuel_unit_cost(self, economy, &fuel.source, kind, fuel_kg)?;

                    let mut c: BTreeMap<String, f64> = BTreeMap::new();
                    let mut legs = Vec::new();
                    let mut add_leg = |c: &mut BTreeMap<String, f64>,
                                       material: &'static str,
                                       kg: f64,
                                       rate: (f64, f64),
                                       source: &IronSource,
                                       outgoing: bool| {
                        let cost = kg * rate.0 * per_t;
                        *c.entry(format!("transport:{material}")).or_insert(0.0) += cost;
                        legs.push(SoapLeg {
                            material,
                            kg_per_t: kg * per_t,
                            km: rate.1,
                            cost_per_t: cost,
                            source: source.clone(),
                            outgoing,
                        });
                    };

                    if t_kg > 0.0
                        && let Some((ti, trate)) = tallow_src
                    {
                        c.insert(
                            "raw:tallow".into(),
                            t_kg * soap_mkt.tallow_price_per_kg * per_t,
                        );
                        add_leg(&mut c, "tallow", t_kg, trate, &all[ti].source, false);
                    }
                    if c_kg > 0.0
                        && let Some((ci, crate_r)) = coco_src
                    {
                        c.insert(
                            "raw:coconut_oil".into(),
                            c_kg * soap_mkt.coconut_oil_price_per_kg * per_t,
                        );
                        add_leg(&mut c, "coconut_oil", c_kg, crate_r, &all[ci].source, false);
                    }
                    c.insert("raw:soda_ash".into(), soda_kg * soda_price * per_t);
                    add_leg(
                        &mut c,
                        "soda_ash",
                        soda_haul_kg,
                        soda_rate,
                        &all[soda_i].source,
                        false,
                    );
                    c.insert("raw:quicklime".into(), quicklime_kg * lime_price * per_t);
                    add_leg(
                        &mut c,
                        "quicklime",
                        quicklime_kg,
                        lime_rate,
                        &all[lime_i].source,
                        false,
                    );
                    c.insert("raw:salt".into(), batch_salt_kg * salt_price * per_t);
                    add_leg(
                        &mut c,
                        "salt",
                        batch_salt_kg,
                        salt_rate,
                        &all[salt_i].source,
                        false,
                    );

                    let fuel_name = kind.kind.code();
                    c.insert(format!("fuel:{fuel_name}"), fuel_kg * fuel_unit * per_t);
                    let fuel_material: &'static str = match kind.kind {
                        KilnFuel::Coal => "coal",
                        KilnFuel::Wood => "wood",
                        KilnFuel::Charcoal => "charcoal",
                    };
                    add_leg(
                        &mut c,
                        fuel_material,
                        fuel_kg,
                        fuel_rate,
                        &fuel.source,
                        false,
                    );

                    if mud_kg > 0.0 {
                        c.insert("waste:mud_scum".into(), mud_kg * waste_price * per_t);
                    }
                    if let Some(rate) = product_rate {
                        add_leg(&mut c, "soap", soap_kg, rate, &city_source, true);
                    }
                    c.insert("wages".into(), batch_wages * per_t);
                    c.insert("upkeep".into(), batch_upkeep * per_t);
                    c.insert("capital".into(), batch_capital * per_t);

                    let total: f64 = c.values().sum();
                    if !total.is_finite() {
                        continue;
                    }
                    if best.as_ref().is_none_or(|b| total < b.total_cost_per_t) {
                        best = Some(SoapEstimate {
                            total_cost_per_t: total,
                            costs: c,
                            tallow_percent: *tallow_pct,
                            fuel: kind.kind,
                            fuel_t_per_t: fuel_kg * per_t / 1000.0,
                            soap_t_per_batch: soap_kg / 1000.0,
                            soap_t_per_day: soap_kg / 1000.0 / batch_days,
                            water_hardness_mg_l: hardness,
                            hardness_loss_kg_per_batch: out.hardness_loss_soap_kg,
                            active_fraction: out.active_fraction,
                            legs,
                        });
                    }
                }
            }
            sites.push(SoapSite {
                site: id,
                position: at,
                water_analyzed: true,
                estimate: best,
            });
        }

        sites.sort_by(|a, b| {
            let ca = a
                .estimate
                .as_ref()
                .map_or(f64::INFINITY, |e| e.total_cost_per_t);
            let cb = b
                .estimate
                .as_ref()
                .map_or(f64::INFINITY, |e| e.total_cost_per_t);
            ca.total_cmp(&cb).then(a.site.cmp(&b.site))
        });
        let unestimated = sites.iter().all(|s| s.estimate.is_none());
        Ok(SoapComparison {
            unestimated,
            unestimated_water,
            sites,
        })
    }
}

fn river_portion(stock: &Stock, need_water_ug: u128, avail_water_ug: u128) -> Result<Stock> {
    if need_water_ug == avail_water_ug {
        return Ok(stock.clone());
    }
    let entries = stock
        .entries()
        .iter()
        .map(|(c, m)| {
            let scaled =
                m.0.checked_mul(need_water_ug)
                    .ok_or(PlanetError::Overflow)?
                    / avail_water_ug;
            Ok((c.clone(), chemifacta_environment::Micrograms(scaled)))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Stock::new(entries)?)
}
