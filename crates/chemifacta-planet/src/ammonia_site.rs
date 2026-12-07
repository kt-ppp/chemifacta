//! HP1d (docs/design/hp1-high-pressure.md "HP1d の設計" decision 6 and the
//! added decision 2): the location comparison of synthetic ammonia
//! (「アンモニア（合成）」), its power from steam or a water wheel.
//!
//! At every candidate point of the shown region: a power house and a salt
//! electrolysis works with its chamber on that point (ELEC2d's sizes,
//! anodes, draw-off strengths and finishings), an ammonia works taking all
//! of its hydrogen at 200 atm and 500 C, and its compressor driven by the
//! power house's current or by its own steam engine on coal. The cost of a
//! tonne of ammonia counts the whole electrolysis that gives the hydrogen
//! (salt, quicklime, the current, the pan's coal, anodes, crew, upkeep,
//! construction) and the synthesis (its drive, catalyst, crew, upkeep with
//! the vessels' wear and inspection, construction), and the ammonia's
//! freight to the shown city; the caustic soda and bleaching powder are not
//! sold off (nor hauled). The sources are ELEC2d's.
//!
//! Simplifications: ELEC2d's; the compressor engine's exhaust is not used;
//! the cells' own caustic takes the air's CO2; water is free.
use std::collections::BTreeMap;

use chemifacta_core::{
    electro::{FARADAY_C_PER_MOL, chlor_alkali::AnodeMaterial},
    high_pressure::{
        compression::Drive,
        plant::{self, PlantConditions},
    },
    power::{self, Engine},
};
use chemifacta_economy::regional::works::{
    self, AmmoniaSettings, AmmoniaWorksInput, CausticFinish, ChlorAlkaliInput, ChlorAlkaliSettings,
    CompressorDrive, KilnFuel, PowerHouseInput,
};

use crate::{
    IronSource, PowerMode, RegionNumber, Result, World,
    elec_site::{self, Candidate, Delivered, ElecDesign, ElecLeg, SiteInputs},
    kiln_site::{fuel_unit_cost, invalid},
};

const DAYS_PER_YEAR: f64 = 365.0;
/// Construction spread over 10 years, as the other studies.
const CAPITAL_DAYS: f64 = 3650.0;

/// The configuration an estimate is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmmoniaDesign {
    /// The power house and cells (as ELEC2d's).
    pub electrolysis: ElecDesign,
    /// The ammonia works' size (the most it makes a day) and conditions.
    pub grams_per_day: u64,
    pub works: AmmoniaWorksInput,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmmoniaEstimate {
    /// Silver per tonne of ammonia.
    pub total_cost_per_t: f64,
    /// `raw:salt`, `raw:quicklime`, `fuel:coal`, `transport:<material>`,
    /// `anodes`, `wages`, `upkeep` (with the vessels and the catalyst),
    /// `capital`.
    pub costs: BTreeMap<String, f64>,
    pub design: AmmoniaDesign,
    pub ammonia_t_per_day: f64,
    /// Direct current (cells, and the compressor if electric), MWh/t.
    pub dc_mwh_per_t: f64,
    pub coal_t_per_t: f64,
    /// Caustic soda made beside it, t NaOH per t of ammonia (not sold).
    pub naoh_t_per_t: f64,
    pub head_m: Option<f64>,
    pub legs: Vec<ElecLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmmoniaSite {
    pub site: u64,
    pub position: chemifacta_world::Position,
    pub estimate: Option<AmmoniaEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmmoniaComparison {
    pub mode: PowerMode,
    /// 「アンモニアの費用は、食塩と石炭（水車なら川）を調べるまで見積もれ
    /// ません。」
    pub unestimated: bool,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<AmmoniaSite>,
}

impl World {
    /// HP1d: the synthetic ammonia location comparison of region `number`.
    pub fn compare_ammonia_sites(
        &self,
        number: RegionNumber,
        mode: PowerMode,
    ) -> Result<AmmoniaComparison> {
        let mut options = Vec::new();
        for &(engine, cells) in mode.sizes() {
            for anode in [AnodeMaterial::Magnetite, AnodeMaterial::Carbon] {
                for draw_centimol in [100, 150, 200] {
                    for finish in CausticFinish::ALL {
                        options.push(Candidate {
                            engine,
                            cells,
                            anode,
                            draw_centimol,
                            finish,
                            plan: works::cell_house_plan(
                                anode,
                                f64::from(draw_centimol) / 100.0,
                                finish,
                            )?,
                        });
                    }
                }
            }
        }
        let mut coal_unit: BTreeMap<(usize, u64), f64> = BTreeMap::new();
        let (unestimated, estimates, _) = self.power_site_estimates(number, mode, |inputs| {
            let mut best: Option<AmmoniaEstimate> = None;
            for o in &options {
                for drive in CompressorDrive::ALL {
                    if let Some(est) = self.ammonia_estimate(o, drive, inputs, &mut coal_unit)?
                        && best
                            .as_ref()
                            .is_none_or(|b| est.total_cost_per_t < b.total_cost_per_t)
                    {
                        best = Some(est);
                    }
                }
            }
            Ok(best)
        })?;
        let mut sites: Vec<AmmoniaSite> = estimates
            .into_iter()
            .map(|(site, position, estimate)| AmmoniaSite {
                site,
                position,
                estimate,
            })
            .collect();
        if !unestimated {
            sites.sort_by(|a, b| {
                let cost = |s: &AmmoniaSite| {
                    s.estimate
                        .as_ref()
                        .map_or(f64::INFINITY, |e| e.total_cost_per_t)
                };
                cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
            });
        }
        Ok(AmmoniaComparison {
            mode,
            unestimated: unestimated || sites.iter().all(|s| s.estimate.is_none()),
            sites,
        })
    }

    /// One electrolysis option and drive at one site.
    fn ammonia_estimate(
        &self,
        o: &Candidate,
        drive: CompressorDrive,
        at: &SiteInputs<'_>,
        coal_unit: &mut BTreeMap<(usize, u64), f64>,
    ) -> Result<Option<AmmoniaEstimate>> {
        let settings = AmmoniaSettings::bundled()?;
        let works_input = AmmoniaWorksInput {
            pressure_atm: settings.default_pressure_atm,
            bed_c: settings.default_bed_c,
            drive,
            source: Default::default(),
            nitrogen_source: Default::default(),
        };
        let conditions = PlantConditions {
            pressure_atm: works_input.pressure_atm,
            bed_c: works_input.bed_c,
        };
        let template = plant::template(conditions).map_err(invalid)?;
        let current =
            chemifacta_core::electro::chlor_alkali::works::cell_current_a().map_err(invalid)?;
        let faradays = f64::from(o.cells) * current * 86_400.0 / FARADAY_C_PER_MOL;
        let hydrogen_mol = o.plan.template.per_faraday.h2 * faradays;
        let ammonia_kg = template
            .ammonia_kg_per_mol(crate::kiln_site::elements()?)
            .map_err(invalid)?
            * hydrogen_mol;
        // The smallest works the hydrogen fills (20 kg a day at least).
        let grams = ((ammonia_kg * 1000.0).ceil() as u64).max(settings.min_grams_per_day);
        if grams > settings.max_grams_per_day {
            return Ok(None);
        }
        let energy = template
            .drive_energy(match drive {
                CompressorDrive::Steam => Drive::Steam,
                CompressorDrive::Electric => Drive::Electric,
            })
            .map_err(invalid)?;
        let electric_kwh = energy.electric_j * hydrogen_mol / 3.6e6;
        let Some(f) = elec_site::flows(o, None, electric_kwh)? else {
            return Ok(None);
        };
        let power_input = PowerHouseInput {
            engine: o.engine,
            rated_kw: f.rated_kw,
            fuel: KilnFuel::Coal,
        };
        let wheel_site = match o.engine {
            Engine::WaterWheel => {
                let Some((site, kw)) = at.wheel else {
                    return Ok(None);
                };
                if (f.dc_kwh + electric_kwh) / 24.0 > kw + 1e-9 {
                    return Ok(None);
                }
                Some(site)
            }
            _ => None,
        };
        let cells_settings = ChlorAlkaliSettings::bundled()?;
        let cells = ChlorAlkaliInput {
            cells: o.cells,
            anode: o.anode,
            draw_centimol_per_l: o.draw_centimol,
            finish: o.finish,
        };
        let floor = (f.bleach_kg / 1000.0 * cells_settings.chamber.floor_m2_per_t_bleach_per_day)
            .ceil()
            .max(1.0) as u32;
        let catalyst_silver =
            settings.catalyst_silver(works::ammonia::catalyst_kg(conditions, grams)?)?;
        let ammonia_construction = settings.plant_silver(grams)? + catalyst_silver;
        let electrolysis_construction = works::power_house_silver(power_input, wheel_site)?
            + cells_settings.construction_silver(cells)?
            + cells_settings.chamber_silver(floor);
        let construction = electrolysis_construction + ammonia_construction;
        let crew = power::settings().map_err(invalid)?.crew(o.engine)
            + cells_settings.crew(o.cells, Some(floor))
            + settings.crew(grams);
        let economy = self.economy();
        let works_settings = works::WorksSettings::bundled()?;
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
        let Some((salt, salt_price)) = &at.salt else {
            return Ok(None);
        };
        costs.insert("raw:salt".into(), f.salt_kg * salt_price * per_t);
        leg(
            &mut costs,
            "salt",
            f.salt_kg,
            salt.rate,
            &salt.source,
            false,
        );
        let quicklime_kg = f.lime_cao_kg / at.lime_free_share;
        costs.insert("raw:quicklime".into(), quicklime_kg * at.lime_price * per_t);
        leg(
            &mut costs,
            "quicklime",
            quicklime_kg,
            at.lime.rate,
            &at.lime.source,
            false,
        );
        // Coal: the power house's boiler, the pan and a steam compressor.
        let boiler_j =
            power::boiler_heat_j(f.steam_kg + energy.steam_kg * hydrogen_mol).map_err(invalid)?;
        let pan = &cells_settings.pan;
        let pan_j =
            f.pan_coal_water_kg * pan.reference_coal_j_per_kg / pan.water_kg_per_kg_reference_coal;
        let mut coal_kg = 0.0;
        if boiler_j + pan_j > 0.0 {
            let mut best: Option<(f64, f64, &Delivered)> = None;
            for (i, (delivered, kind)) in at.coal.iter().enumerate() {
                let kg = (boiler_j + pan_j) / kind.heat.combustion_j_per_kg;
                let key = (i, (kg * 1000.0).round() as u64);
                let unit = match coal_unit.get(&key) {
                    Some(u) => *u,
                    None => {
                        let u = fuel_unit_cost(self, economy, &delivered.source, kind, kg)?;
                        coal_unit.insert(key, u);
                        u
                    }
                };
                let cost = kg * (unit + delivered.rate.0);
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, kg, delivered));
                }
            }
            let Some((cost, kg, delivered)) = best else {
                return Ok(None);
            };
            coal_kg = kg;
            costs.insert("fuel:coal".into(), (cost - kg * delivered.rate.0) * per_t);
            leg(
                &mut costs,
                "coal",
                kg,
                delivered.rate,
                &delivered.source,
                false,
            );
        }
        let Some(rate) = at.product_rate else {
            return Ok(None);
        };
        leg(
            &mut costs,
            "liquid_ammonia",
            ammonia_kg,
            rate,
            &at.city,
            true,
        );
        let life_years = match o.anode {
            AnodeMaterial::Magnetite => cells_settings.cell.magnetite_life_years,
            AnodeMaterial::Carbon => cells_settings.cell.carbon_life_years,
        };
        let anodes_a_day =
            cells_settings.anode_replacement_silver(cells) as f64 / (life_years * DAYS_PER_YEAR);
        costs.insert("anodes".into(), anodes_a_day * per_t);
        costs.insert("wages".into(), economy.labor_quote(crew)? as f64 * per_t);
        let upkeep = works_settings.upkeep_per_day(construction)? as f64
            + settings.vessel_silver_per_day(ammonia_construction) as f64
            + catalyst_silver as f64 / f64::from(settings.catalyst_life_days);
        costs.insert("upkeep".into(), upkeep * per_t);
        costs.insert("capital".into(), construction as f64 / CAPITAL_DAYS * per_t);
        let total: f64 = costs.values().sum();
        if !total.is_finite() {
            return Ok(None);
        }
        Ok(Some(AmmoniaEstimate {
            total_cost_per_t: total,
            costs,
            design: AmmoniaDesign {
                electrolysis: ElecDesign {
                    power: power_input,
                    cells,
                    chamber_floor_m2: floor,
                },
                grams_per_day: grams,
                works: works_input,
            },
            ammonia_t_per_day: ammonia_kg / 1000.0,
            dc_mwh_per_t: (f.dc_kwh + electric_kwh) / ammonia_kg,
            coal_t_per_t: coal_kg / ammonia_kg,
            naoh_t_per_t: f.naoh_kg / ammonia_kg,
            head_m: wheel_site.map(|s| s.head_m),
            legs,
        }))
    }
}
