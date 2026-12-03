//! HP1f-2.1 (docs/design/hp1-highpressure.md "HP1f-2b の答えと HP1f-2.1 の方針"):
//! the location comparison of ammonia from coke-oven gas and cryogenic air
//! separation (「アンモニア（コークス炉ガス）」).
//!
//! Candidate points that share a 250 m terrain cell with coke ovens are
//! estimated for a 1 t/day ammonia works (default pressure and bed
//! temperature), taking raw coke-oven gas from the same cell's ovens and
//! drawing power from a power house (steam, or water wheel on a river cell)
//! for both the cryogenic air-separation / coke-oven gas cold box (always
//! electric) and optionally the synthesis compressor. Sites without coke
//! ovens in their cell are unestimated (`NoCokeOvens`).

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{
    high_pressure::{
        STP_MOLAR_VOLUME_M3,
        coke_oven_plant::{self, CokeOvenGasComposition, CokeOvenPlantTemplate},
        compression::Drive,
        params::params,
        plant::PlantConditions,
    },
    power::{self, Engine},
};
use chemifacta_economy::{
    EconomyConfig, Ware, WareSettings,
    regional::{
        FactoryProduct,
        works::{
            self, AmmoniaSettings, AmmoniaWorksInput, CompressorDrive, HydrogenSource, KilnFuel,
            NitrogenSource, PowerHouseInput, WaterWheelSite, WorksKind, power_house::terrain_cell,
        },
    },
};
use chemifacta_world::Position;

use crate::{
    IronSource, PlanetError, PowerMode, RegionNumber, Result, World,
    coal_ammonia_site::{COMPARED_GRAMS_PER_DAY, PerHydroxide, per_hydroxide},
    elec_site::{ElecLeg, FreightTable},
    kiln_site::{FuelKind, Source, collect_kiln_sources, elements, fuel_unit_cost, invalid},
};

/// Site ID prefix for coke-oven positions outside the standard power points.
pub const OVEN_SITE_BASE: u64 = 2 << 40;
const CAPITAL_DAYS: f64 = 3650.0;

#[derive(Debug, Clone, PartialEq)]
pub struct CokeOvenAmmoniaEstimate {
    /// Silver per tonne of ammonia.
    pub total_cost_per_t: f64,
    /// `raw:soda_ash`, `raw:quicklime`, `fuel:coal`,
    /// `transport:<material>`, `wages`, `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    pub works: AmmoniaWorksInput,
    pub grams_per_day: u64,
    /// Power house carrying cryogenic separation (and electric synth drive if chosen).
    pub power: Option<PowerHouseInput>,
    pub head_m: Option<f64>,
    pub gas_m3_per_t: f64,
    pub returned_gas_m3_per_t: f64,
    pub liquid_oxygen_kg_per_t: f64,
    pub ethylene_kg_per_t: f64,
    /// Boiler coal burned (process steam + optional steam drive + steam power house).
    pub coal_t_per_t: f64,
    /// River water drawn.
    pub water_t_per_t: f64,
    pub separation_kw: f64,
    pub dc_mwh_per_t: f64,
    pub legs: Vec<ElecLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CokeOvenAmmoniaSite {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<CokeOvenAmmoniaEstimate>,
    pub shortage: Option<CokeOvenSiteShortage>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CokeOvenSiteShortage {
    /// 「アンモニアの費用は、同じ地点のコークス炉がないため見積もれません。」
    NoCokeOvens,
    /// 「この地点では、1 日に要る川の水（%s t）が足りません。」
    RiverWater { need_t_per_day: f64 },
    /// 「この地点には、原料を運ぶ道がありません。」
    Road,
    /// 「この地点には、工場を建てられません。」
    NoPlace,
}

enum Attempt {
    Costed(Box<CokeOvenAmmoniaEstimate>),
    Short(CokeOvenSiteShortage),
    Unpowered,
}

fn worse_off(
    known: Option<CokeOvenSiteShortage>,
    found: CokeOvenSiteShortage,
) -> CokeOvenSiteShortage {
    use CokeOvenSiteShortage::RiverWater;
    match (known, found) {
        (Some(RiverWater { need_t_per_day: a }), RiverWater { need_t_per_day: b }) => RiverWater {
            need_t_per_day: a.min(b),
        },
        (Some(water @ RiverWater { .. }), _) => water,
        (_, found) => found,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CokeOvenAmmoniaComparison {
    pub mode: PowerMode,
    pub unestimated: bool,
    /// No coke ovens stand anywhere in the shown region.
    pub coke_ovens_missing: bool,
    pub sites: Vec<CokeOvenAmmoniaSite>,
}

struct Study<'a> {
    template: std::sync::Arc<CokeOvenPlantTemplate>,
    coals: Vec<(IronSource, &'a FuelKind)>,
    soda_shares: Vec<f64>,
    per_hydroxide: Vec<PerHydroxide>,
    soda_price: f64,
    lime_price: f64,
    first_soda: usize,
    first_lime: usize,
    city: IronSource,
}

struct At<'a> {
    delivered: &'a [Option<(f64, f64)>],
    sources: &'a [(&'static str, IronSource)],
    product_rate: Option<(f64, f64)>,
    wheel: Option<(WaterWheelSite, f64)>,
    river_kg: f64,
}

impl World {
    /// HP1f-2.1: location comparison for 「アンモニア（コークス炉ガス）」 in `number`.
    pub fn compare_coke_oven_ammonia_sites(
        &self,
        number: RegionNumber,
        mode: PowerMode,
    ) -> Result<CokeOvenAmmoniaComparison> {
        let shown = self.region(number)?;
        let region = shown.region();
        let env = shown.industry().environment();
        let grid = env.world_grid().ok_or(PlanetError::Missing("water grid"))?;
        let mut points = self.power_points(number, mode)?;

        // Identify all 250 m cells in this region containing coke ovens, and add
        // their works positions to the candidate points if not already covered.
        let mut oven_cells = BTreeSet::new();
        let mut point_cells = BTreeSet::new();
        for &(_, pos) in &points {
            point_cells.insert(terrain_cell(region, pos)?);
        }
        for w in shown.industry().works().values() {
            if w.kind == WorksKind::CokeOvens {
                let cell = terrain_cell(region, w.position)?;
                oven_cells.insert(cell);
                if point_cells.insert(cell) {
                    points.push((OVEN_SITE_BASE + w.id, w.position));
                }
            }
        }
        if oven_cells.is_empty() {
            return Ok(CokeOvenAmmoniaComparison {
                mode,
                unestimated: true,
                coke_ovens_missing: true,
                sites: points
                    .into_iter()
                    .map(|(site, position)| CokeOvenAmmoniaSite {
                        site,
                        position,
                        estimate: None,
                        shortage: Some(CokeOvenSiteShortage::NoCokeOvens),
                    })
                    .collect(),
            });
        }

        let settings = AmmoniaSettings::bundled()?;
        let conditions = PlantConditions {
            pressure_atm: settings.default_pressure_atm,
            bed_c: settings.default_bed_c,
        };
        let gas_comp = CokeOvenGasComposition::reference().map_err(invalid)?;
        let template = coke_oven_plant::template(conditions, gas_comp).map_err(invalid)?;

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
        if coals.is_empty() {
            return Ok(CokeOvenAmmoniaComparison {
                mode,
                unestimated: true,
                coke_ovens_missing: false,
                sites: points
                    .into_iter()
                    .map(|(site, position)| CokeOvenAmmoniaSite {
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
        all.extend(coals.iter().map(|c| ("coal", c.0.clone())));
        let first_soda = all.len();
        all.extend(sodas.iter().map(|s| ("soda_ash", s.clone())));
        let first_lime = all.len();
        all.extend(limes.iter().map(|s| ("quicklime", s.clone())));
        let study = Study {
            template,
            coals,
            soda_shares,
            per_hydroxide: per_hydroxides,
            soda_price,
            lime_price,
            first_soda,
            first_lime,
            city,
        };
        let mut freight = FreightTable::new(self, number, all, city_position)?;
        let mut unit: BTreeMap<(usize, u64), f64> = BTreeMap::new();
        let mut sites = Vec::with_capacity(points.len());
        for (site, position) in points {
            let cell = terrain_cell(region, position)?;
            if !oven_cells.contains(&cell) {
                sites.push(CokeOvenAmmoniaSite {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CokeOvenSiteShortage::NoCokeOvens),
                });
                continue;
            }
            let wheel = if mode == PowerMode::Water {
                self.wheel_at(number, position)?
            } else {
                None
            };
            let node = grid.water_node_at(position);
            let land = grid.land_cell_at(position).is_some() && node.is_some();
            if !land || (mode == PowerMode::Water && wheel.is_none()) {
                sites.push(CokeOvenAmmoniaSite {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CokeOvenSiteShortage::NoPlace),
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
            let mut best: Option<CokeOvenAmmoniaEstimate> = None;
            let mut shortage = None;
            for drive in CompressorDrive::ALL {
                match self.coke_oven_ammonia_estimate(&study, drive, mode, &at, &mut unit)? {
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
            sites.push(CokeOvenAmmoniaSite {
                site,
                position,
                shortage: shortage.filter(|_| best.is_none()),
                estimate: best,
            });
        }
        sites.sort_by(|a, b| {
            let cost = |s: &CokeOvenAmmoniaSite| {
                s.estimate
                    .as_ref()
                    .map_or(f64::INFINITY, |e| e.total_cost_per_t)
            };
            cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
        });
        Ok(CokeOvenAmmoniaComparison {
            mode,
            unestimated: sites.iter().all(|s| s.estimate.is_none()),
            coke_ovens_missing: false,
            sites,
        })
    }

    fn coke_oven_ammonia_estimate(
        &self,
        study: &Study<'_>,
        drive: CompressorDrive,
        mode: PowerMode,
        at: &At<'_>,
        unit: &mut BTreeMap<(usize, u64), f64>,
    ) -> Result<Attempt> {
        let settings = AmmoniaSettings::bundled()?;
        let works_settings = works::WorksSettings::bundled()?;
        let power_settings = power::settings().map_err(invalid)?;
        let economy = self.economy();
        let t = &study.template;
        let e = elements()?;
        let ammonia_kg = COMPARED_GRAMS_PER_DAY as f64 / 1000.0;
        let per = t.ammonia_kg_per_mol_gas(e).map_err(invalid)?;
        let gas_mol = ammonia_kg / per;

        let road = Ok(Attempt::Short(CokeOvenSiteShortage::Road));
        let reaches = |from: usize, to: usize| (from..to).any(|j| at.delivered[j].is_some());
        if !reaches(0, study.first_soda)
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
        let engine_steam_kg = energy.steam_kg * gas_mol;
        let separation_kw = t.separation_electric_j * gas_mol / 3.6e6 / 24.0;
        let synth_kw = if drive == CompressorDrive::Electric {
            energy.electric_j * gas_mol / 3.6e6 / 24.0
        } else {
            0.0
        };
        let total_kw = separation_kw + synth_kw;
        let dc_kwh = total_kw * 24.0;

        // Separation power is always electric, so a power house is always sized.
        let mut power_house: Option<(PowerHouseInput, Option<WaterWheelSite>, f64)> = None;
        let engines: &[Engine] = match mode {
            PowerMode::Steam => &[Engine::Compound, Engine::Corliss, Engine::SingleExhaust],
            PowerMode::Water => &[Engine::WaterWheel],
        };
        for &engine in engines {
            let (low, high) = power_settings.rating_range(engine);
            if total_kw > high as f64 {
                continue;
            }
            let rated_kw = (total_kw.ceil() as u64).clamp(low, high) as u32;
            let wheel = match engine {
                Engine::WaterWheel => {
                    let Some((site, kw)) = at.wheel else {
                        return Ok(Attempt::Unpowered);
                    };
                    if total_kw > kw + 1e-9 {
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
        let Some((power_input, power_wheel, power_steam_kg)) = power_house else {
            return Ok(Attempt::Unpowered);
        };

        let boiler_steam_kg = engine_steam_kg + t.regeneration_steam_kg * gas_mol;
        let per_oh = params()
            .map_err(invalid)?
            .desiccant
            .caustic_soda_water_per_hydroxide;
        let oh = (2.0 * t.caustic_co2_mol + t.caustic_water_mol / per_oh * 1.1) * gas_mol;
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
        let per_l = study.per_hydroxide[lime_i - study.first_lime];
        let soda_kg = oh * per_l.soda_kg;
        let soda_haul_kg = soda_kg / study.soda_shares[soda_i - study.first_soda];
        let lime_kg = oh * per_l.lime_kg;

        let water_molar = crate::elec_site::molar("H2O")?;
        let water_kg = boiler_steam_kg * (1.0 + power_settings.boiler.blowdown_share)
            + (t.scrub_water_mol + t.purge_scrub_water_mol) * gas_mol * water_molar
            + oh * per_l.water_kg;
        if water_kg > at.river_kg {
            return Ok(Attempt::Short(CokeOvenSiteShortage::RiverWater {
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

        let heat_j = power::boiler_heat_j(boiler_steam_kg + power_steam_kg).map_err(invalid)?;
        let mut coal: Option<(f64, f64, usize)> = None;
        for (i, (source, kind)) in study.coals.iter().enumerate() {
            let Some(rate) = at.delivered[i] else {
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
        let rate = at.delivered[i].ok_or(PlanetError::Missing("coal rate"))?;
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
            source: HydrogenSource::CokeOvenGas,
            nitrogen_source: NitrogenSource::AirSeparation,
        };
        let catalyst_silver = settings.catalyst_silver(works::ammonia::coke_oven_catalyst_kg(
            t.conditions,
            COMPARED_GRAMS_PER_DAY,
        )?)?;
        let ammonia_construction = settings
            .plant_silver_for_input(&works_input, COMPARED_GRAMS_PER_DAY)?
            + catalyst_silver;
        let power_construction = works::power_house_silver(power_input, power_wheel)?;
        let power_crew = power_settings.crew(power_input.engine);
        let construction = ammonia_construction + power_construction;
        let crew = settings.crew(COMPARED_GRAMS_PER_DAY) + power_crew;
        costs.insert("wages".into(), economy.labor_quote(crew)? as f64 * per_t);
        let shift =
            settings.shift_catalyst_silver(HydrogenSource::CokeOvenGas, ammonia_construction);
        let upkeep = works_settings.upkeep_per_day(construction)? as f64
            + (settings.vessel_silver_per_day(ammonia_construction)
                + settings.copper_silver_per_day(HydrogenSource::CokeOvenGas, ammonia_construction))
                as f64
            + (catalyst_silver + shift) as f64 / f64::from(settings.catalyst_life_days);
        costs.insert("upkeep".into(), upkeep * per_t);
        costs.insert("capital".into(), construction as f64 / CAPITAL_DAYS * per_t);
        let total: f64 = costs.values().sum();
        if !total.is_finite() {
            return Ok(Attempt::Unpowered);
        }

        let o2_kg = t.oxygen_lot(gas_mol).mass_kg(e).map_err(invalid)?;
        let eth_kg = t.ethylene_cut_lot(gas_mol).mass_kg(e).map_err(invalid)?;
        Ok(Attempt::Costed(Box::new(CokeOvenAmmoniaEstimate {
            total_cost_per_t: total,
            costs,
            works: works_input,
            grams_per_day: COMPARED_GRAMS_PER_DAY,
            power: Some(power_input),
            head_m: power_wheel.map(|w| w.head_m),
            gas_m3_per_t: gas_mol * STP_MOLAR_VOLUME_M3 * per_t,
            returned_gas_m3_per_t: t.returned_gas.total() * gas_mol * STP_MOLAR_VOLUME_M3 * per_t,
            liquid_oxygen_kg_per_t: o2_kg * per_t,
            ethylene_kg_per_t: eth_kg * per_t,
            coal_t_per_t: coal_kg / ammonia_kg,
            water_t_per_t: water_kg / ammonia_kg,
            separation_kw,
            dc_mwh_per_t: dc_kwh / 1000.0 * per_t,
            legs,
        })))
    }
}
