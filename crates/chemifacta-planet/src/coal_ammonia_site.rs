//! HP1f-1.1 (docs/design/hp1-high-pressure.md "HP1f の方針" and the
//! HP1f-1.1 answers): the location comparison of ammonia from coal synthesis
//! gas (「アンモニア（石炭）」).
//!
//! At every candidate point of the shown region: a works of one tonne of
//! ammonia a day at 200 atm and 500 C, its compression driven by its own
//! engine on coal or by a power house's current (steam, or a water wheel on
//! a river cell). The cost of a tonne counts the coke (its coal dug and the
//! coke ovens' day for it, at the coal's place) and its haul, the boiler
//! coal for the process steam (and the engine, and a steam power house), the
//! soda ash and quicklime causticized for the last CO2, the works' and the
//! power house's crew, upkeep (with the vessels, the copper and both
//! catalysts) and construction, and the ammonia's freight to the shown city.
//! The cheapest coke, coal and drive at each point are taken.
//!
//! Only what the player knows enters: coal of a surveyed deposit; coke only
//! of a coal the player has carbonized (the laboratory's retort or coke
//! ovens), as the ironmaking comparison's; soda ash from the player's soda
//! factories or the shown city's market, quicklime from the player's lime
//! kilns or the city. A point whose river cannot give a day's water is left
//! unestimated.
//!
//! Simplifications: ELEC2d's; the coke ovens' by-products are not credited;
//! water is free. BUG2: the soda ash and quicklime are weighed by their
//! Na2CO3 and free CaO, and each lime source's quicklime sets the
//! causticizing, as in the works (`reagent_estimate`).

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{
    high_pressure::{
        coal_gas::CokeCharge,
        coal_plant::{self, CoalPlantTemplate, CokeComposition},
        compression::Drive,
        plant::PlantConditions,
    },
    metallurgy::lot::Lot,
    power::{self, Engine},
    soap,
};
use chemifacta_economy::{
    EconomyConfig, Ware, WareSettings,
    regional::{
        FactoryProduct,
        works::{
            self, AmmoniaSettings, AmmoniaWorksInput, CompressorDrive, HydrogenSource, KilnFuel,
            PowerHouseInput, WaterWheelSite, WorksKind,
        },
    },
};
use chemifacta_world::{Position, Substance};

use crate::{
    IronSource, PlanetError, PowerMode, RegionNumber, Result, World,
    elec_site::{ElecLeg, FreightTable},
    kiln_site::{FuelKind, Source, collect_kiln_sources, elements, fuel_unit_cost, invalid},
    reagent_estimate::EstimateQuicklime,
};

/// The size compared, g of ammonia a day [provisional].
pub const COMPARED_GRAMS_PER_DAY: u64 = 1_000_000;
/// Construction spread over 10 years, as the other studies.
const CAPITAL_DAYS: f64 = 3650.0;

#[derive(Debug, Clone, PartialEq)]
pub struct CoalAmmoniaEstimate {
    /// Silver per tonne of ammonia.
    pub total_cost_per_t: f64,
    /// `raw:coke`, `raw:soda_ash`, `raw:quicklime`, `fuel:coal`,
    /// `transport:<material>`, `wages`, `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    pub works: AmmoniaWorksInput,
    pub grams_per_day: u64,
    /// The power house of an electric drive.
    pub power: Option<PowerHouseInput>,
    pub head_m: Option<f64>,
    pub coke_t_per_t: f64,
    /// All the coal burnt (the works' boiler and a steam power house's).
    pub coal_t_per_t: f64,
    /// River water drawn.
    pub water_t_per_t: f64,
    pub dc_mwh_per_t: f64,
    pub legs: Vec<ElecLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalAmmoniaSite {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<CoalAmmoniaEstimate>,
    /// Why this point alone has no estimate, when a coke is known.
    pub shortage: Option<CoalSiteShortage>,
}

/// What a point lacks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CoalSiteShortage {
    /// 「この地点では、1 日に要る川の水（%s t）が足りません。」: the least
    /// river water a day of the cokes and drives that have their roads, t.
    RiverWater { need_t_per_day: f64 },
    /// 「この地点には、原料を運ぶ道がありません。」: no coke has all its
    /// hauls (coke, coal, soda ash, quicklime and the ammonia's to the city).
    Road,
    /// 「この地点には、工場を建てられません。」: a point on water and, with
    /// the water wheel, a point where no wheel can be set.
    NoPlace,
}

/// One coke and drive at one point.
enum Attempt {
    Costed(Box<CoalAmmoniaEstimate>),
    Short(CoalSiteShortage),
    /// The drive's power house cannot carry it, or the sum is not finite.
    Unpowered,
}

/// The shortage a point reports of two attempts': river water, the least
/// over the attempts that reached the river, else the road.
fn worse_off(known: Option<CoalSiteShortage>, found: CoalSiteShortage) -> CoalSiteShortage {
    use CoalSiteShortage::RiverWater;
    match (known, found) {
        (Some(RiverWater { need_t_per_day: a }), RiverWater { need_t_per_day: b }) => RiverWater {
            need_t_per_day: a.min(b),
        },
        (Some(water @ RiverWater { .. }), _) => water,
        (_, found) => found,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalAmmoniaComparison {
    pub mode: PowerMode,
    /// No point has an estimate.
    pub unestimated: bool,
    /// 「アンモニアの費用は、コークスの出どころを調べるまで見積もれません。」:
    /// no coke of a surveyed, carbonized coal is known.
    pub coke_unknown: bool,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<CoalAmmoniaSite>,
}

/// A coke the player knows: where its coal lies, the coal dug and charged
/// per kg of it, and its template.
struct CokeKind {
    source: IronSource,
    dug_per_kg: f64,
    charged_per_kg: f64,
    template: std::sync::Arc<CoalPlantTemplate>,
}

/// Na2CO3 (kg) and quicklime (kg as held) causticized for 1 mol of
/// hydroxide, and the water (kg).
#[derive(Debug, Clone, Copy)]
pub(crate) struct PerHydroxide {
    pub(crate) soda_kg: f64,
    pub(crate) lime_kg: f64,
    pub(crate) water_kg: f64,
}

/// With one source's quicklime, at the soap works' proportions of Na2CO3 and
/// free CaO.
pub(crate) fn per_hydroxide(quicklime: &EstimateQuicklime) -> Result<PerHydroxide> {
    let e = elements()?;
    let f = &soap::works::works_settings().map_err(invalid)?.formulation;
    let cao_per_na2co3 = f.quicklime_per_fat_kg / f.soda_ash_per_fat_kg;
    let water_per_na2co3 = f.causticize_water_per_fat_kg / f.soda_ash_per_fat_kg;
    let soda = soap::lots::soda_ash(1.0, "estimate", e).map_err(invalid)?;
    let (lime, lime_per_na2co3) = quicklime.holding(cao_per_na2co3);
    let water = soap::lots::water(water_per_na2co3, "estimate", e).map_err(invalid)?;
    let (oh, _) = soap::works::full_charge_lye(&soda, &lime, &water, e).map_err(invalid)?;
    if oh <= 0.0 {
        return Err(PlanetError::Missing("causticizing"));
    }
    Ok(PerHydroxide {
        soda_kg: 1.0 / oh,
        lime_kg: lime_per_na2co3 / oh,
        water_kg: water_per_na2co3 / oh,
    })
}

/// What is the same at every point.
struct Study<'a> {
    cokes: Vec<CokeKind>,
    coals: Vec<(IronSource, &'a FuelKind)>,
    /// By soda source: its Na2CO3 share.
    soda_shares: Vec<f64>,
    /// By lime source: the causticizing with its quicklime.
    per_hydroxide: Vec<PerHydroxide>,
    soda_price: f64,
    lime_price: f64,
    /// (cargo, source) of every haul: cokes, coals, sodas, limes.
    first_coal: usize,
    first_soda: usize,
    first_lime: usize,
    city: IronSource,
}

/// One point's hauls.
struct At<'a> {
    delivered: &'a [Option<(f64, f64)>],
    sources: &'a [(&'static str, IronSource)],
    product_rate: Option<(f64, f64)>,
    wheel: Option<(WaterWheelSite, f64)>,
    river_kg: f64,
}

impl World {
    /// HP1f-1.1: the coal ammonia location comparison of region `number`.
    pub fn compare_coal_ammonia_sites(
        &self,
        number: RegionNumber,
        mode: PowerMode,
        lab_carbonized: &BTreeSet<String>,
    ) -> Result<CoalAmmoniaComparison> {
        let shown = self.region(number)?;
        let region = shown.region();
        let env = shown.industry().environment();
        let grid = env.world_grid().ok_or(PlanetError::Missing("water grid"))?;
        let points = self.power_points(number, mode)?;
        let settings = AmmoniaSettings::bundled()?;
        let conditions = PlantConditions {
            pressure_atm: settings.default_pressure_atm,
            bed_c: settings.default_bed_c,
        };

        let mut carbonized = lab_carbonized.clone();
        for s in self.regions().values() {
            carbonized.extend(s.industry().carbonized().iter().cloned());
        }
        let mut cokes = Vec::new();
        for (&n, s) in self.regions() {
            let r = s.region();
            for d in r.truth().deposits() {
                let target = chemifacta_world::SurveyTarget::Deposit(d.id);
                let property = chemifacta_world::Property::MassFractionPpm(Substance::C);
                let Some(at) = r
                    .knowledge()
                    .reports()
                    .iter()
                    .rev()
                    .find(|x| {
                        x.target == target && x.measurements.iter().any(|m| m.property == property)
                    })
                    .map(|x| x.area.center)
                else {
                    continue;
                };
                let Some((coke, dug, charged, sample)) =
                    works::coke_estimate(r, d.id).map_err(invalid)?
                else {
                    continue;
                };
                if !carbonized.contains(&format!("coal:{sample}")) {
                    continue;
                }
                cokes.push(CokeKind {
                    source: IronSource {
                        region: n,
                        position: at,
                        deposit: Some(d.id),
                    },
                    dug_per_kg: dug,
                    charged_per_kg: charged,
                    template: coal_template(conditions, &coke)?,
                });
            }
        }
        let collected = collect_kiln_sources(self, false, &BTreeSet::new())?;
        let kinds = collected.kinds;
        let coals: Vec<(IronSource, &FuelKind)> = collected
            .fuels
            .into_iter()
            .filter_map(|f: Source| {
                let k = &kinds[f.fuel?];
                (k.kind == KilnFuel::Coal).then_some((f.source, k))
            })
            .collect();
        if cokes.is_empty() || coals.is_empty() {
            return Ok(CoalAmmoniaComparison {
                mode,
                unestimated: true,
                coke_unknown: true,
                sites: points
                    .into_iter()
                    .map(|(site, position)| CoalAmmoniaSite {
                        site,
                        position,
                        estimate: None,
                        shortage: None,
                    })
                    .collect(),
            });
        }

        let eco_cfg = EconomyConfig::bundled()?;
        let soda_price = eco_cfg
            .market_prices
            .iter()
            .find(|p| p.component == "Na2CO3")
            .map(|p| p.silver_per_kg)
            .ok_or(PlanetError::Missing("soda-ash price"))?;
        let lime_price = WareSettings::bundled(Ware::Lime)?.reference_price_per_kg;
        let city_position = shown.industry().warehouse_position(region)?;
        let city = IronSource {
            region: number,
            position: city_position,
            deposit: None,
        };
        let mut sodas = vec![city.clone()];
        let mut soda_shares = vec![1.0];
        let mut limes = vec![city.clone()];
        let mut per_hydroxides = vec![per_hydroxide(&self.estimate_quicklime(number)?)?];
        for (&n, s) in self.regions() {
            for (&id, f) in s.industry().factories() {
                if f.product() == FactoryProduct::SodaAsh {
                    sodas.push(IronSource {
                        region: n,
                        position: f.position,
                        deposit: None,
                    });
                    soda_shares.push(self.estimate_soda_share(n, id)?);
                }
            }
            let mut kiln_lime = None;
            for w in s.industry().works().values() {
                if w.kind == WorksKind::LimeKiln {
                    limes.push(IronSource {
                        region: n,
                        position: w.position,
                        deposit: None,
                    });
                    // One region's kilns give the same quicklime.
                    let per = match kiln_lime {
                        Some(per) => per,
                        None => per_hydroxide(&self.estimate_quicklime(n)?)?,
                    };
                    kiln_lime = Some(per);
                    per_hydroxides.push(per);
                }
            }
        }
        let mut all: Vec<(&'static str, IronSource)> = Vec::new();
        all.extend(cokes.iter().map(|c| ("coke", c.source.clone())));
        let first_coal = all.len();
        all.extend(coals.iter().map(|c| ("coal", c.0.clone())));
        let first_soda = all.len();
        all.extend(sodas.iter().map(|s| ("soda_ash", s.clone())));
        let first_lime = all.len();
        all.extend(limes.iter().map(|s| ("quicklime", s.clone())));
        let study = Study {
            cokes,
            coals,
            soda_shares,
            per_hydroxide: per_hydroxides,
            soda_price,
            lime_price,
            first_coal,
            first_soda,
            first_lime,
            city,
        };
        let mut freight = FreightTable::new(self, number, all, city_position)?;
        let mut unit: BTreeMap<(usize, u64), f64> = BTreeMap::new();
        let mut sites = Vec::with_capacity(points.len());
        for (site, position) in points {
            let wheel = if mode == PowerMode::Water {
                self.wheel_at(number, position)?
            } else {
                None
            };
            let node = grid.water_node_at(position);
            let land = grid.land_cell_at(position).is_some() && node.is_some();
            if !land || (mode == PowerMode::Water && wheel.is_none()) {
                sites.push(CoalAmmoniaSite {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CoalSiteShortage::NoPlace),
                });
                continue;
            }
            let (delivered, product_rate) = freight.at(region, position)?;
            let river_kg = node
                .and_then(|n| env.water_node_stock(n))
                .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
            let at = At {
                delivered: &delivered,
                sources: &freight.all,
                product_rate,
                wheel,
                river_kg,
            };
            let mut best: Option<CoalAmmoniaEstimate> = None;
            let mut shortage = None;
            for i in 0..study.cokes.len() {
                for drive in CompressorDrive::ALL {
                    match self.coal_ammonia_estimate(&study, i, drive, mode, &at, &mut unit)? {
                        Attempt::Costed(est) => {
                            if best
                                .as_ref()
                                .is_none_or(|b| est.total_cost_per_t < b.total_cost_per_t)
                            {
                                best = Some(*est);
                            }
                        }
                        Attempt::Short(found) => shortage = Some(worse_off(shortage, found)),
                        Attempt::Unpowered => {}
                    }
                }
            }
            sites.push(CoalAmmoniaSite {
                site,
                position,
                shortage: shortage.filter(|_| best.is_none()),
                estimate: best,
            });
        }
        sites.sort_by(|a, b| {
            let cost = |s: &CoalAmmoniaSite| {
                s.estimate
                    .as_ref()
                    .map_or(f64::INFINITY, |e| e.total_cost_per_t)
            };
            cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
        });
        Ok(CoalAmmoniaComparison {
            mode,
            unestimated: sites.iter().all(|s| s.estimate.is_none()),
            coke_unknown: false,
            sites,
        })
    }

    /// One coke and drive at one point.
    fn coal_ammonia_estimate(
        &self,
        study: &Study<'_>,
        coke_index: usize,
        drive: CompressorDrive,
        mode: PowerMode,
        at: &At<'_>,
        unit: &mut BTreeMap<(usize, u64), f64>,
    ) -> Result<Attempt> {
        let settings = AmmoniaSettings::bundled()?;
        let works_settings = works::WorksSettings::bundled()?;
        let power_settings = power::settings().map_err(invalid)?;
        let economy = self.economy();
        let coke = &study.cokes[coke_index];
        let t = &coke.template;
        let e = elements()?;
        let ammonia_kg = COMPARED_GRAMS_PER_DAY as f64 / 1000.0;
        let coke_kg = ammonia_kg / t.ammonia_kg_per_kg_coke(e).map_err(invalid)?;
        // The roads first: only a point they reach is short of river water.
        let road = Ok(Attempt::Short(CoalSiteShortage::Road));
        let Some(coke_rate) = at.delivered[coke_index] else {
            return road;
        };
        let reaches = |from: usize, to: usize| (from..to).any(|j| at.delivered[j].is_some());
        if !reaches(study.first_coal, study.first_soda)
            || !reaches(study.first_soda, study.first_lime)
            || !reaches(study.first_lime, at.sources.len())
        {
            return road;
        }
        let Some(product_rate) = at.product_rate else {
            return road;
        };
        let energy = t
            .drive_energy(match drive {
                CompressorDrive::Steam => Drive::Steam,
                CompressorDrive::Electric => Drive::Electric,
            })
            .map_err(invalid)?;
        let engine_steam_kg = energy.steam_kg * coke_kg;
        let dc_kwh = energy.electric_j * coke_kg / 3.6e6;
        // The power house of an electric drive: the cheapest engine that
        // carries it (steam), or the river's wheel.
        let mut power_house: Option<(PowerHouseInput, Option<WaterWheelSite>, f64)> = None;
        if drive == CompressorDrive::Electric {
            let load = dc_kwh / 24.0;
            let engines: &[Engine] = match mode {
                PowerMode::Steam => &[Engine::Compound, Engine::Corliss, Engine::SingleExhaust],
                PowerMode::Water => &[Engine::WaterWheel],
            };
            for &engine in engines {
                let (low, high) = power_settings.rating_range(engine);
                if load > high as f64 {
                    continue;
                }
                let rated_kw = (load.ceil() as u64).clamp(low, high) as u32;
                let wheel = match engine {
                    Engine::WaterWheel => {
                        let Some((site, kw)) = at.wheel else {
                            return Ok(Attempt::Unpowered);
                        };
                        if load > kw + 1e-9 {
                            return Ok(Attempt::Unpowered);
                        }
                        Some(site)
                    }
                    _ => None,
                };
                let steam_kg = match power_settings.engine(engine) {
                    Some(s) => {
                        power::steam_kg(s, f64::from(rated_kw), dc_kwh, 24.0).map_err(invalid)?
                    }
                    None => 0.0,
                };
                power_house = Some((
                    PowerHouseInput {
                        engine,
                        rated_kw,
                        fuel: KilnFuel::Coal,
                    },
                    wheel,
                    steam_kg,
                ));
                break;
            }
            if power_house.is_none() {
                return Ok(Attempt::Unpowered);
            }
        }
        let power_steam_kg = power_house.map_or(0.0, |p| p.2);
        let process_steam_kg = t.process_steam_kg(e).map_err(invalid)? * coke_kg;
        let boiler_steam_kg = process_steam_kg + engine_steam_kg;
        let oh = 2.0 * t.caustic_co2_mol * coke_kg;
        // The cheapest quicklime for the causticizing it gives (its price,
        // its haul and the soda ash it needs), and the cheapest soda ash by
        // its Na2CO3.
        let lime_cost = |(j, rate): (usize, (f64, f64))| {
            let per = study.per_hydroxide[j - study.first_lime];
            per.lime_kg * (study.lime_price + rate.0) + per.soda_kg * study.soda_price
        };
        let soda_cost =
            |(j, rate): (usize, (f64, f64))| rate.0 / study.soda_shares[j - study.first_soda];
        let delivered =
            |from: usize, to: usize| (from..to).filter_map(|j| at.delivered[j].map(|r| (j, r)));
        let (Some((soda_i, soda_rate)), Some((lime_i, lime_rate))) = (
            delivered(study.first_soda, study.first_lime)
                .min_by(|&a, &b| soda_cost(a).total_cmp(&soda_cost(b)).then(a.0.cmp(&b.0))),
            delivered(study.first_lime, at.sources.len())
                .min_by(|&a, &b| lime_cost(a).total_cmp(&lime_cost(b)).then(a.0.cmp(&b.0))),
        ) else {
            return road;
        };
        let per = study.per_hydroxide[lime_i - study.first_lime];
        let soda_kg = oh * per.soda_kg;
        let soda_haul_kg = soda_kg / study.soda_shares[soda_i - study.first_soda];
        let lime_kg = oh * per.lime_kg;
        // River water: the works' boiler feed, washes and causticizing.
        let water_molar = crate::elec_site::molar("H2O")?;
        let water_kg = boiler_steam_kg * (1.0 + power_settings.boiler.blowdown_share)
            + (t.scrub_water_mol + t.purge_scrub_water_mol) * coke_kg * water_molar
            + oh * per.water_kg;
        if water_kg > at.river_kg {
            return Ok(Attempt::Short(CoalSiteShortage::RiverWater {
                need_t_per_day: water_kg / 1000.0,
            }));
        }

        let per_t = 1000.0 / ammonia_kg;
        let mut costs: BTreeMap<String, f64> = BTreeMap::new();
        let mut legs = Vec::new();
        let mut leg = |costs: &mut BTreeMap<String, f64>,
                       material: &'static str,
                       kg: f64,
                       rate: (f64, f64),
                       source: &IronSource,
                       outgoing: bool| {
            let cost = kg * rate.0 * per_t;
            *costs.entry(format!("transport:{material}")).or_insert(0.0) += cost;
            legs.push(ElecLeg {
                material,
                kg_per_t: kg * per_t,
                km: rate.1,
                cost_per_t: cost,
                source: source.clone(),
                outgoing,
            });
        };
        // The coke at its coal's place: the coal dug and the ovens' day.
        let coke_cost = {
            let s = self.region(coke.source.region)?;
            let deposit = coke.source.deposit.ok_or(PlanetError::Missing("deposit"))?;
            let grams = |kg: f64| ((kg * 1000.0).round() as u64).max(1);
            s.industry()
                .mine_day_cost(
                    s.region(),
                    economy,
                    deposit,
                    grams(coke_kg * coke.dug_per_kg),
                )
                .map_err(invalid)?
                .total()
                + works::works_day_cost(
                    economy,
                    WorksKind::CokeOvens,
                    grams(coke_kg * coke.charged_per_kg),
                    false,
                )
                .map_err(invalid)?
                .total()
        };
        costs.insert("raw:coke".into(), coke_cost * per_t);
        leg(&mut costs, "coke", coke_kg, coke_rate, &coke.source, false);
        // The cheapest coal for the boilers.
        let heat_j = power::boiler_heat_j(boiler_steam_kg + power_steam_kg).map_err(invalid)?;
        let mut coal: Option<(f64, f64, usize)> = None;
        for (i, (source, kind)) in study.coals.iter().enumerate() {
            let Some(rate) = at.delivered[study.first_coal + i] else {
                continue;
            };
            let kg = heat_j / kind.heat.combustion_j_per_kg;
            let key = (i, (kg * 1000.0).round() as u64);
            let price = match unit.get(&key) {
                Some(u) => *u,
                None => {
                    let u = fuel_unit_cost(self, economy, source, kind, kg)?;
                    unit.insert(key, u);
                    u
                }
            };
            let cost = kg * (price + rate.0);
            if coal.is_none_or(|c| cost < c.0) {
                coal = Some((cost, kg, i));
            }
        }
        let Some((cost, coal_kg, i)) = coal else {
            return road;
        };
        let rate = at.delivered[study.first_coal + i].ok_or(PlanetError::Missing("coal rate"))?;
        costs.insert("fuel:coal".into(), (cost - coal_kg * rate.0) * per_t);
        leg(&mut costs, "coal", coal_kg, rate, &study.coals[i].0, false);
        costs.insert("raw:soda_ash".into(), soda_kg * study.soda_price * per_t);
        leg(
            &mut costs,
            "soda_ash",
            soda_haul_kg,
            soda_rate,
            &at.sources[soda_i].1,
            false,
        );
        costs.insert("raw:quicklime".into(), lime_kg * study.lime_price * per_t);
        leg(
            &mut costs,
            "quicklime",
            lime_kg,
            lime_rate,
            &at.sources[lime_i].1,
            false,
        );
        leg(
            &mut costs,
            "liquid_ammonia",
            ammonia_kg,
            product_rate,
            &study.city,
            true,
        );

        let works_input = AmmoniaWorksInput {
            pressure_atm: t.conditions.pressure_atm,
            bed_c: t.conditions.bed_c,
            drive,
            source: HydrogenSource::Coal,
            nitrogen_source: Default::default(),
        };
        let catalyst_silver = settings.catalyst_silver(works::ammonia::coal_catalyst_kg(
            t.conditions,
            COMPARED_GRAMS_PER_DAY,
        )?)?;
        let ammonia_construction = settings
            .plant_silver_for(HydrogenSource::Coal, COMPARED_GRAMS_PER_DAY)?
            + catalyst_silver;
        let (power_construction, power_crew) = match power_house {
            Some((input, wheel, _)) => (
                works::power_house_silver(input, wheel)?,
                power_settings.crew(input.engine),
            ),
            None => (0, 0),
        };
        let construction = ammonia_construction + power_construction;
        let crew = settings.crew(COMPARED_GRAMS_PER_DAY) + power_crew;
        costs.insert("wages".into(), economy.labor_quote(crew)? as f64 * per_t);
        let shift = settings.shift_catalyst_silver(HydrogenSource::Coal, ammonia_construction);
        let upkeep = works_settings.upkeep_per_day(construction)? as f64
            + (settings.vessel_silver_per_day(ammonia_construction)
                + settings.copper_silver_per_day(HydrogenSource::Coal, ammonia_construction))
                as f64
            + (catalyst_silver + shift) as f64 / f64::from(settings.catalyst_life_days);
        costs.insert("upkeep".into(), upkeep * per_t);
        costs.insert("capital".into(), construction as f64 / CAPITAL_DAYS * per_t);
        let total: f64 = costs.values().sum();
        if !total.is_finite() {
            return Ok(Attempt::Unpowered);
        }
        Ok(Attempt::Costed(Box::new(CoalAmmoniaEstimate {
            total_cost_per_t: total,
            costs,
            works: works_input,
            grams_per_day: COMPARED_GRAMS_PER_DAY,
            power: power_house.map(|p| p.0),
            head_m: power_house.and_then(|p| p.1.map(|w| w.head_m)),
            coke_t_per_t: coke_kg / ammonia_kg,
            coal_t_per_t: coal_kg / ammonia_kg,
            water_t_per_t: water_kg / ammonia_kg,
            dc_mwh_per_t: dc_kwh / ammonia_kg,
            legs,
        })))
    }
}

fn coal_template(
    conditions: PlantConditions,
    coke: &Lot,
) -> Result<std::sync::Arc<CoalPlantTemplate>> {
    let e = elements()?;
    let charge = CokeCharge::from_lot(coke, e).map_err(invalid)?;
    let kg = coke.mass_kg(e).map_err(invalid)?;
    let composition = CokeComposition::of(&charge, kg).map_err(invalid)?;
    coal_plant::template(conditions, composition).map_err(invalid)
}
