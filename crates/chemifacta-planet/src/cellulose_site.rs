//! POLY1d-2 (docs/design/pet1-petroleum-polymers.md 「POLY1d の方針」,
//! docs/process/POLY1d.md Q6 Option A): the location comparison of regenerated
//! cellulose fibers (`rayon_fiber`) across the shown region's candidate sites:
//!
//! - **`ViscoseSulfite`**: sulfite pulp mill (conifer-favoring, sulfur + limestone)
//!   -> dissolving pulp -> CS2 (`Retort` vs `ElectricFurnace` on steam or waterwheel)
//!   -> viscose rayon.
//! - **`ViscoseSoda`**: soda pulp mill (broadleaf-favoring, 90% black-liquor NaOH recovery)
//!   -> dissolving pulp -> CS2 (`Retort` vs `ElectricFurnace` on steam or waterwheel)
//!   -> viscose rayon.
//! - **`Cuprammonium { extra_recovery_vats }`**: cheaper regional dissolving pulp route
//!   -> cuprammonium rayon (no CS2, high wash water demand, optional equipment
//!   recovery vats).
//!
//! Only surveyed deposits, regional forest samples, and built factories are read
//! (no hidden truth). Water draw is checked against each candidate site's river
//! node stock and priced at `location_study.water_treatment_silver_per_t`.

use std::collections::BTreeMap;

use chemifacta_core::{
    cellulose::{
        Cs2Route, PulpMethod, Tables,
        works::{self as plant, ViscoseProduct},
    },
    metallurgy::lot::Lot,
    power::{self, Engine},
    resin::works::BROADLEAF_FOREST_SAMPLE,
};
use chemifacta_economy::regional::{
    FactoryProduct,
    works::{self, CelluloseWorksSettings, KilnFuel, PowerHouseInput, WorksKind, WorksSettings},
};
use chemifacta_world::{Mineral, Position, Substance};

use crate::{
    FertilizerLeg, IronSource, PlanetError, RegionNumber, Result, World,
    fertilizer_site::{CostAccumulator, DeliveryGraph, TaggedSource, acid_sources},
    kiln_site::{
        collect_kiln_sources, elements, fuel_unit_cost, invalid, mine_unit_cost, surveyed,
    },
};

const CAPITAL_DAYS: f64 = 3650.0;
const CHARCOAL_KILN_TEMP_C: u32 = 400;
const CHARCOAL_BATCH_G: u64 = 4_000_000;

fn charcoal_estimate_data(sample: &str) -> Result<(Lot, f64)> {
    Ok(works::charcoal_estimate(sample, CHARCOAL_KILN_TEMP_C)?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CelluloseStudyRoute {
    ViscoseSulfite,
    ViscoseSoda,
    Cuprammonium { extra_recovery_vats: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CelluloseUnestimated {
    NoWood,
    NoCoal,
}

impl CelluloseUnestimated {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoWood => "no_wood",
            Self::NoCoal => "no_coal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CelluloseShortage {
    RiverWater { need_t_per_day: f64 },
    Road,
    NoPlace,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CelluloseEstimate {
    /// Silver per tonne of `rayon_fiber`.
    pub total_cost_per_t: f64,
    /// Cost breakdown (`raw:*`, `fuel:coal`, `power`, `water_treatment`,
    /// `transport:*`, `wages`, `upkeep`, `capital`), silver / t rayon.
    pub costs: BTreeMap<String, f64>,
    pub cs2_route: Option<Cs2Route>,
    pub uses_water_wheel: bool,
    pub wood_broadleaf: bool,
    pub water_t_per_day: f64,
    pub grams_per_day: u64,
    pub rayon_kg_per_day: f64,
    pub legs: Vec<FertilizerLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CelluloseSiteEstimate {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<CelluloseEstimate>,
    pub shortage: Option<CelluloseShortage>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CelluloseComparison {
    pub route: CelluloseStudyRoute,
    pub unestimated: Option<CelluloseUnestimated>,
    pub sites: Vec<CelluloseSiteEstimate>,
}

#[derive(Clone)]
struct PricedInput {
    cargo: &'static str,
    material: &'static str,
    cost_key: &'static str,
    kg: f64,
    sources: Vec<(IronSource, f64)>,
}

fn site_costs(world: &World, construction: u64, crew: u64) -> Result<(f64, f64, f64)> {
    let base = WorksSettings::bundled()?;
    Ok((
        world.economy().labor_quote(crew)? as f64,
        base.upkeep_per_day(construction)? as f64,
        construction as f64 / CAPITAL_DAYS,
    ))
}

fn charcoal_unit_silver(
    wood_sources: &[(IronSource, f64)],
    sample: &str,
    world: &World,
) -> Result<f64> {
    let base = WorksSettings::bundled()?;
    let (_, wood_per_kg) = charcoal_estimate_data(sample)?;
    let min_wood = wood_sources
        .iter()
        .map(|(_, p)| *p)
        .fold(f64::INFINITY, f64::min);
    let con = base.construction_silver(WorksKind::CharcoalKiln, CHARCOAL_BATCH_G)?;
    let crew = base.crew(WorksKind::CharcoalKiln, CHARCOAL_BATCH_G)?;
    let (wages, upkeep, capital) = site_costs(world, con, crew)?;
    let daily_charcoal_kg = (CHARCOAL_BATCH_G as f64 / 1000.0) / wood_per_kg;
    Ok(min_wood * wood_per_kg + (wages + upkeep + capital) / daily_charcoal_kg.max(1e-6))
}

impl World {
    pub fn compare_cellulose_sites(
        &self,
        number: RegionNumber,
        route: CelluloseStudyRoute,
    ) -> Result<CelluloseComparison> {
        let shown = self.region(number)?;
        let region = shown.region();
        let env = shown.industry().environment();
        let grid = env.world_grid().ok_or(PlanetError::Missing("water grid"))?;
        let candidates = shown.industry().site_candidates(region)?;
        let blank = |why| CelluloseComparison {
            route,
            unestimated: Some(why),
            sites: candidates
                .iter()
                .map(|&(id, position)| CelluloseSiteEstimate {
                    site: u64::from(id.0),
                    position,
                    estimate: None,
                    shortage: None,
                })
                .collect(),
        };

        let settings = CelluloseWorksSettings::bundled()?;
        let t = Tables::builtin().map_err(invalid)?;
        let e = elements()?;
        let economy = self.economy();
        let collected = collect_kiln_sources(self, true, &Default::default())?;
        let kinds = collected.kinds;

        let mut wood_sources = Vec::new();
        let mut coal_sources = Vec::new();
        for f in &collected.fuels {
            let Some(k_idx) = f.fuel else { continue };
            let k = &kinds[k_idx];
            match k.kind {
                KilnFuel::Wood if f.source.region == number => {
                    let unit = fuel_unit_cost(self, economy, &f.source, k, 1000.0)?;
                    wood_sources.push((f.source.clone(), unit));
                }
                KilnFuel::Coal => {
                    let unit = fuel_unit_cost(self, economy, &f.source, k, 1000.0)?;
                    coal_sources.push((f.source.clone(), unit, k.heat.combustion_j_per_kg));
                }
                _ => {}
            }
        }
        if wood_sources.is_empty() {
            return Ok(blank(CelluloseUnestimated::NoWood));
        }
        if coal_sources.is_empty() {
            return Ok(blank(CelluloseUnestimated::NoCoal));
        }

        let sample = region.forest_wood_sample().map_err(invalid)?;
        let broadleaf = sample == BROADLEAF_FOREST_SAMPLE;
        let analysis = chemifacta_world::wood_analysis(&sample).map_err(invalid)?;
        let city_pos = shown.industry().warehouse_position(region)?;
        let city = IronSource {
            region: number,
            position: city_pos,
            deposit: None,
        };

        // Surveyed native sulfur deposits across the known regions.
        let mut sulfur_sources: Vec<(IronSource, f64)> = Vec::new();
        for (&n, s) in self.regions() {
            let r = s.region();
            for d in r.truth().deposits() {
                if d.mineral == Mineral::NativeSulfur
                    && let Some((ppm, pos)) = surveyed(r, d.id, Substance::S)
                {
                    let share = (ppm as f64 / 1e6).max(0.01);
                    let src = IronSource {
                        region: n,
                        position: pos,
                        deposit: Some(d.id),
                    };
                    let unit = mine_unit_cost(self, economy, &src, 500.0 / share)? / share;
                    sulfur_sources.push((src, unit));
                }
            }
        }
        sulfur_sources.push((
            city.clone(),
            shown.industry().input_prices()?.cellulose_sulfur,
        ));

        // Surveyed limestone + merchant limestone.
        let mut lime_sources: Vec<(IronSource, f64)> = Vec::new();
        for l in &collected.limes {
            let share = (l.grade_ppm as f64 / 1e6).max(0.05);
            let unit = mine_unit_cost(self, economy, &l.source, 500.0 / share)? / share;
            lime_sources.push((l.source.clone(), unit));
        }
        lime_sources.push((city.clone(), settings.merchant.limestone_silver_per_kg));

        let caustic_price = World::caustic_soda_price()?;
        let mut caustic_sources = vec![(city.clone(), caustic_price)];
        for f in shown.industry().works().values() {
            if f.kind == WorksKind::ChlorAlkaliWorks {
                // Electrolytic caustic produced in-region avoids merchant markup.
                caustic_sources.push((
                    IronSource {
                        region: number,
                        position: f.position,
                        deposit: None,
                    },
                    caustic_price * 0.45,
                ));
            }
        }
        for (&n, s) in self.regions() {
            for f in s.industry().factories().values() {
                if f.product() == FactoryProduct::SodaAsh {
                    caustic_sources.push((
                        IronSource {
                            region: n,
                            position: f.position,
                            deposit: None,
                        },
                        caustic_price * 0.65,
                    ));
                }
            }
        }

        let target_pulp_kg = match route {
            CelluloseStudyRoute::ViscoseSulfite | CelluloseStudyRoute::ViscoseSoda => {
                settings.viscose_works.default_grams_per_day as f64 / 1000.0
            }
            CelluloseStudyRoute::Cuprammonium { .. } => {
                settings.cuprammonium_works.default_grams_per_day as f64 / 1000.0
            }
        };
        let pulp_grams = (target_pulp_kg * 1000.0).round() as u64;

        // Build representative pulp batch for the chosen (or cheaper) pulping method.
        let build_pulp = |method: PulpMethod| -> Result<_> {
            let preq = plant::pulp_mill_requirements(broadleaf, target_pulp_kg, method, true, &t)
                .map_err(invalid)?;
            let wlot = Lot::wood(&analysis, preq.dry_wood_kg, e).map_err(invalid)?;
            let pbatch = plant::run_pulp_mill(
                &wlot,
                method,
                true,
                preq.sulfur_kg,
                preq.limestone_caco3_kg,
                preq.naoh_kg,
                preq.bleach_powder_kg,
                &t,
            )
            .map_err(invalid)?;
            Ok((preq, pbatch))
        };

        let (pulp_method, pulp_req, pulp_batch) = match route {
            CelluloseStudyRoute::ViscoseSulfite => {
                let (r, b) = build_pulp(PulpMethod::Sulfite)?;
                (PulpMethod::Sulfite, r, b)
            }
            CelluloseStudyRoute::ViscoseSoda => {
                let (r, b) = build_pulp(PulpMethod::Soda)?;
                (PulpMethod::Soda, r, b)
            }
            CelluloseStudyRoute::Cuprammonium { .. } => {
                let (rs, bs) = build_pulp(PulpMethod::Sulfite)?;
                let (ra, ba) = build_pulp(PulpMethod::Soda)?;
                let min_s = sulfur_sources
                    .iter()
                    .map(|s| s.1)
                    .fold(f64::INFINITY, f64::min);
                let min_l = lime_sources
                    .iter()
                    .map(|l| l.1)
                    .fold(f64::INFINITY, f64::min);
                let min_w = wood_sources
                    .iter()
                    .map(|w| w.1)
                    .fold(f64::INFINITY, f64::min);
                let cost_s = rs.dry_wood_kg * min_w
                    + rs.sulfur_kg * min_s
                    + rs.limestone_caco3_kg * min_l
                    + rs.naoh_kg * caustic_price;
                let cost_a = ra.dry_wood_kg * min_w + ra.naoh_kg * caustic_price;
                if cost_s <= cost_a {
                    (PulpMethod::Sulfite, rs, bs)
                } else {
                    (PulpMethod::Soda, ra, ba)
                }
            }
        };

        let pulp_con = settings.pulp_mill.size().construction_silver(pulp_grams)?;
        let pulp_crew = settings.pulp_mill.size().crew(pulp_grams);
        let (pulp_wages, pulp_upkeep, pulp_capital) = site_costs(self, pulp_con, pulp_crew)?;

        let mut inputs: Vec<PricedInput> = vec![PricedInput {
            cargo: "wood",
            material: "wood",
            cost_key: "raw:wood",
            kg: pulp_req.dry_wood_kg,
            sources: wood_sources.clone(),
        }];
        if pulp_req.sulfur_kg > 0.0 {
            inputs.push(PricedInput {
                cargo: "coal",
                material: "sulfur",
                cost_key: "raw:sulfur",
                kg: pulp_req.sulfur_kg,
                sources: sulfur_sources.clone(),
            });
        }
        if pulp_req.limestone_caco3_kg > 0.0 {
            inputs.push(PricedInput {
                cargo: "coal",
                material: "limestone",
                cost_key: "raw:limestone",
                kg: pulp_req.limestone_caco3_kg,
                sources: lime_sources.clone(),
            });
        }

        let m = &settings.merchant;
        let input_prices = shown.industry().input_prices()?;
        let pulp_water_kg =
            pulp_req.water_kg + settings.pulp_mill.water_kg_per_kg_dissolving * pulp_batch.pulp_kg;

        // Route-specific chemistry, reagents, energy, water and capital.
        let mut flat: Vec<TaggedSource<'_>> = Vec::new();
        let mut graph = DeliveryGraph::build(self, number)?;

        let charcoal_price = charcoal_unit_silver(&wood_sources, &sample, self)?;
        let acid_srcs = acid_sources(self, number, city_pos);
        let acid_price = self.quoted_acid_price(number, target_pulp_kg * 1.5)?;

        let (
            rayon_kg,
            grams_per_day,
            base_water_kg,
            fixed_reagent_silver,
            base_wages,
            base_upkeep,
            base_capital,
            base_coal_j,
            cs2_retort_plan,
            cs2_elec_plan,
            naoh_total_kg,
            h2so4_total_kg,
            cs2_sulfur_kg,
            charcoal_kg,
            bleach_kg,
        ) = match route {
            CelluloseStudyRoute::ViscoseSulfite | CelluloseStudyRoute::ViscoseSoda => {
                let vreq =
                    plant::viscose_works_requirements(&pulp_batch.pulp, ViscoseProduct::Rayon, &t)
                        .map_err(invalid)?;
                let cs2_grams = (vreq.cs2_kg * 1000.0).round().max(1.0) as u64;
                let (char_1kg, _) = charcoal_estimate_data(&sample)?;
                let char_lot = char_1kg.scaled(vreq.cs2_kg);
                let cs2_r_req =
                    plant::cs2_works_requirements(&char_lot, vreq.cs2_kg, Cs2Route::Retort, &t)
                        .map_err(invalid)?;
                let cs2_charcoal = char_1kg.scaled(cs2_r_req.charcoal_kg);
                let cs2_r_batch =
                    plant::run_cs2_works(&cs2_charcoal, cs2_r_req.sulfur_kg, Cs2Route::Retort, &t)
                        .map_err(invalid)?;
                let cs2_e_batch = plant::run_cs2_works(
                    &cs2_charcoal,
                    cs2_r_req.sulfur_kg,
                    Cs2Route::ElectricFurnace,
                    &t,
                )
                .map_err(invalid)?;
                let visc_batch = plant::run_viscose_works(
                    &pulp_batch.pulp,
                    &cs2_r_batch.cs2,
                    ViscoseProduct::Rayon,
                    &t,
                )
                .map_err(invalid)?;

                let r_con = settings
                    .cs2_works
                    .size(Cs2Route::Retort)
                    .construction_silver(cs2_grams)?;
                let r_crew = settings.cs2_works.size(Cs2Route::Retort).crew(cs2_grams);
                let r_costs = site_costs(self, r_con, r_crew)?;
                let e_con = settings
                    .cs2_works
                    .size(Cs2Route::ElectricFurnace)
                    .construction_silver(cs2_grams)?;
                let e_crew = settings
                    .cs2_works
                    .size(Cs2Route::ElectricFurnace)
                    .crew(cs2_grams);
                let e_costs = site_costs(self, e_con, e_crew)?;

                let v_grams = settings.viscose_works.default_grams_per_day;
                let v_con = settings.viscose_works.size().construction_silver(v_grams)?;
                let v_crew = settings.viscose_works.size().crew(v_grams);
                let (vw, vu, vc) = site_costs(self, v_con, v_crew)?;

                let price = |code| input_prices.cellulose_price(settings, code);
                let extra = vreq.znso4_kg * price(works::ZNSO4_REAGENT)
                    + vreq.glucose_kg * price(works::GLUCOSE_REAGENT)
                    + vreq.na2s_kg * m.na2s_silver_per_kg
                    + pulp_req.bleach_powder_kg * price("bleaching_powder");
                let water = pulp_water_kg
                    + cs2_r_batch.cs2_kg * settings.cs2_works.water_kg_per_kg
                    + target_pulp_kg * settings.viscose_works.water_kg_per_kg
                    + visc_batch.kept_water_kg;
                (
                    visc_batch.product_kg,
                    v_grams,
                    water,
                    extra,
                    pulp_wages + vw,
                    pulp_upkeep + vu,
                    pulp_capital + vc,
                    pulp_batch.fuel_heat_j + visc_batch.fuel_heat_j,
                    Some((r_costs, cs2_r_batch.fuel_heat_j)),
                    Some((e_costs, cs2_e_batch.electric_kwh)),
                    pulp_req.naoh_kg + vreq.naoh_kg,
                    vreq.h2so4_kg,
                    cs2_r_req.sulfur_kg,
                    cs2_r_req.charcoal_kg,
                    pulp_req.bleach_powder_kg,
                )
            }
            CelluloseStudyRoute::Cuprammonium {
                extra_recovery_vats,
            } => {
                let creq = plant::cuprammonium_works_requirements(
                    &pulp_batch.pulp,
                    extra_recovery_vats,
                    293.15,
                    &t,
                )
                .map_err(invalid)?;
                let cbatch = plant::run_cuprammonium_works(
                    &pulp_batch.pulp,
                    extra_recovery_vats,
                    293.15,
                    &t,
                )
                .map_err(invalid)?;
                let c_grams = settings.cuprammonium_works.default_grams_per_day;
                let c_con = settings
                    .cuprammonium_works
                    .size(extra_recovery_vats)
                    .construction_silver(c_grams)?;
                let c_crew = settings
                    .cuprammonium_works
                    .size(extra_recovery_vats)
                    .crew(c_grams);
                let (cw, cu, cc) = site_costs(self, c_con, c_crew)?;
                let extra = creq.cuso4_5h2o_kg * input_prices.cellulose_cuso4
                    + creq.nh3_kg * m.ammonia_silver_per_kg
                    + pulp_req.bleach_powder_kg
                        * input_prices.cellulose_price(settings, "bleaching_powder");
                let water = pulp_water_kg
                    + target_pulp_kg * settings.cuprammonium_works.water_kg_per_kg
                    + cbatch.kept_water_kg;
                (
                    cbatch.rayon_kg,
                    c_grams,
                    water,
                    extra,
                    pulp_wages + cw,
                    pulp_upkeep + cu,
                    pulp_capital + cc,
                    pulp_batch.fuel_heat_j + cbatch.fuel_heat_j,
                    None,
                    None,
                    pulp_req.naoh_kg + creq.naoh_kg,
                    creq.h2so4_kg,
                    0.0,
                    0.0,
                    pulp_req.bleach_powder_kg,
                )
            }
        };

        if cs2_sulfur_kg > 0.0 {
            inputs.push(PricedInput {
                cargo: "coal",
                material: "cs2_sulfur",
                cost_key: "raw:sulfur",
                kg: cs2_sulfur_kg,
                sources: sulfur_sources,
            });
        }
        if naoh_total_kg > 0.0 {
            inputs.push(PricedInput {
                cargo: "caustic_soda",
                material: "caustic_soda",
                cost_key: "raw:caustic_soda",
                kg: naoh_total_kg,
                sources: caustic_sources,
            });
        }
        if h2so4_total_kg > 0.0 {
            let acid_sources_priced: Vec<(IronSource, f64)> =
                acid_srcs.into_iter().map(|src| (src, acid_price)).collect();
            inputs.push(PricedInput {
                cargo: "sulfuric_acid",
                material: "sulfuric_acid",
                cost_key: "raw:sulfuric_acid",
                kg: h2so4_total_kg,
                sources: acid_sources_priced,
            });
        }

        let coal_input = PricedInput {
            cargo: "coal",
            material: "coal",
            cost_key: "fuel:coal",
            kg: 1.0,
            sources: coal_sources
                .iter()
                .map(|(s, u, h)| (s.clone(), u / h.max(1.0)))
                .collect(),
        };

        let mut first_idx = Vec::with_capacity(inputs.len() + 2);
        for inp in &inputs {
            first_idx.push(flat.len());
            for (src, _) in &inp.sources {
                flat.push(TaggedSource {
                    source: src,
                    cargo: inp.cargo,
                });
            }
        }
        let coal_start = flat.len();
        for (src, _) in &coal_input.sources {
            flat.push(TaggedSource {
                source: src,
                cargo: "coal",
            });
        }
        let city_idx = flat.len();
        flat.push(TaggedSource {
            source: &city,
            cargo: "soda_ash",
        });

        let (_, delivered, product_rates) = graph.resolve(self, number, &candidates, &flat)?;
        let per_t = 1000.0 / rayon_kg;
        let p_settings = power::settings().map_err(invalid)?;

        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, &(id, position)) in candidates.iter().enumerate() {
            let site = u64::from(id.0);
            let Some(water_node) = grid.water_node_at(position) else {
                sites.push(CelluloseSiteEstimate {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CelluloseShortage::NoPlace),
                });
                continue;
            };
            let river_kg = env
                .water_node_stock(water_node)
                .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);

            // Evaluate optional CS2 electric furnace (waterwheel vs steam) or coal retort.
            struct Cs2SitePlan {
                route: Cs2Route,
                uses_wheel: bool,
                wages: f64,
                upkeep: f64,
                capital: f64,
                add_heat_j: f64,
            }
            let mut cs2_choice: Option<Cs2SitePlan> = None;
            if let (Some((r_costs, r_heat_j)), Some((e_costs, e_kwh))) =
                (cs2_retort_plan, cs2_elec_plan)
            {
                let mut best_coal_j_cost = f64::INFINITY;
                for (j, (_, price_per_j)) in coal_input.sources.iter().enumerate() {
                    if let Some(rate) = delivered[ci][coal_start + j] {
                        let (_, _, comb) = coal_sources[j];
                        best_coal_j_cost = best_coal_j_cost.min(price_per_j + rate.0 / comb);
                    }
                }
                if best_coal_j_cost.is_finite() {
                    let retort_total =
                        r_costs.0 + r_costs.1 + r_costs.2 + r_heat_j * best_coal_j_cost;
                    cs2_choice = Some(Cs2SitePlan {
                        route: Cs2Route::Retort,
                        uses_wheel: false,
                        wages: r_costs.0,
                        upkeep: r_costs.1,
                        capital: r_costs.2,
                        add_heat_j: r_heat_j,
                    });

                    // Check electric furnace option: waterwheel on this river cell or steam engine.
                    let need_kw = e_kwh / 24.0;
                    if let Ok(wheel_site) = works::water_wheel_site(region, position) {
                        let wheel_spec = &p_settings.water_wheel;
                        let flow = (river_kg / 86_400_000.0) * wheel_spec.intake_share;
                        let cap_kw = flow
                            * wheel_site.head_m
                            * 9.80665
                            * wheel_spec.turbine_efficiency
                            * wheel_spec.generator_efficiency;
                        if cap_kw >= need_kw && (need_kw.ceil() as u64) <= wheel_spec.maximum_kw {
                            let ph_in = PowerHouseInput {
                                engine: Engine::WaterWheel,
                                rated_kw: (need_kw.ceil() as u64).max(wheel_spec.minimum_kw) as u32,
                                fuel: KilnFuel::Coal,
                            };
                            if let Ok(ph_quote) = shown
                                .industry()
                                .quote_power_house(region, economy, position, ph_in)
                            {
                                let ph_c = site_costs(
                                    self,
                                    ph_quote.construction_silver,
                                    ph_quote.crew_count,
                                )?;
                                let elec_total =
                                    e_costs.0 + e_costs.1 + e_costs.2 + ph_c.0 + ph_c.1 + ph_c.2;
                                if elec_total < retort_total {
                                    cs2_choice = Some(Cs2SitePlan {
                                        route: Cs2Route::ElectricFurnace,
                                        uses_wheel: true,
                                        wages: e_costs.0 + ph_c.0,
                                        upkeep: e_costs.1 + ph_c.1,
                                        capital: e_costs.2 + ph_c.2,
                                        add_heat_j: 0.0,
                                    });
                                }
                            }
                        }
                    } else if let Some(eng) = p_settings.engine(Engine::Corliss)
                        && (need_kw.ceil() as u64) <= eng.maximum_kw
                    {
                        let steam_kg = e_kwh * eng.steam_kg_per_kwh;
                        let boiler_j = power::boiler_heat_j(steam_kg).map_err(invalid)?;
                        let ph_in = PowerHouseInput {
                            engine: Engine::Corliss,
                            rated_kw: (need_kw.ceil() as u64).max(eng.minimum_kw) as u32,
                            fuel: KilnFuel::Coal,
                        };
                        if let Ok(ph_quote) = shown
                            .industry()
                            .quote_power_house(region, economy, position, ph_in)
                        {
                            let ph_c = site_costs(
                                self,
                                ph_quote.construction_silver,
                                ph_quote.crew_count,
                            )?;
                            let elec_total = e_costs.0
                                + e_costs.1
                                + e_costs.2
                                + ph_c.0
                                + ph_c.1
                                + ph_c.2
                                + boiler_j * best_coal_j_cost;
                            if elec_total < retort_total {
                                cs2_choice = Some(Cs2SitePlan {
                                    route: Cs2Route::ElectricFurnace,
                                    uses_wheel: false,
                                    wages: e_costs.0 + ph_c.0,
                                    upkeep: e_costs.1 + ph_c.1,
                                    capital: e_costs.2 + ph_c.2,
                                    add_heat_j: boiler_j,
                                });
                            }
                        }
                    }
                }
            }

            let need_water_t = base_water_kg / 1000.0;
            if base_water_kg + 1.0 > river_kg {
                sites.push(CelluloseSiteEstimate {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CelluloseShortage::RiverWater {
                        need_t_per_day: need_water_t,
                    }),
                });
                continue;
            }

            let mut acc = CostAccumulator::default();
            let mut missing_road = false;
            for (ii, inp) in inputs.iter().enumerate() {
                let start = first_idx[ii];
                let best = inp
                    .sources
                    .iter()
                    .enumerate()
                    .filter_map(|(j, (_, unit))| {
                        let rate = delivered[ci][start + j]?;
                        Some((inp.kg * (unit + rate.0), j, rate))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                let Some((_, j, rate)) = best else {
                    missing_road = true;
                    break;
                };
                let (src, unit) = &inp.sources[j];
                *acc.costs.entry(inp.cost_key.to_owned()).or_default() += inp.kg * unit * per_t;
                acc.add_leg(inp.material, inp.kg, rate, src, per_t, false);
            }
            if missing_road {
                sites.push(CelluloseSiteEstimate {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CelluloseShortage::Road),
                });
                continue;
            }

            let mut total_coal_j = base_coal_j;
            let (mut wages, mut upkeep, mut capital) = (base_wages, base_upkeep, base_capital);
            let mut cs2_route = None;
            let mut uses_water_wheel = false;
            if let Some(plan) = cs2_choice {
                cs2_route = Some(plan.route);
                uses_water_wheel = plan.uses_wheel;
                wages += plan.wages;
                upkeep += plan.upkeep;
                capital += plan.capital;
                total_coal_j += plan.add_heat_j;
            }
            if matches!(
                route,
                CelluloseStudyRoute::ViscoseSulfite | CelluloseStudyRoute::ViscoseSoda
            ) && cs2_route.is_none()
            {
                sites.push(CelluloseSiteEstimate {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CelluloseShortage::Road),
                });
                continue;
            }

            // Coal (boilers + retort)
            let best_coal = coal_input
                .sources
                .iter()
                .enumerate()
                .filter_map(|(j, (_, price_per_j))| {
                    let rate = delivered[ci][coal_start + j]?;
                    let (_, _, comb) = coal_sources[j];
                    let kg = total_coal_j / comb;
                    Some((total_coal_j * price_per_j + kg * rate.0, j, kg, rate))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let Some((_, j, coal_kg, coal_rate)) = best_coal else {
                sites.push(CelluloseSiteEstimate {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CelluloseShortage::Road),
                });
                continue;
            };
            let (coal_src, price_per_j) = &coal_input.sources[j];
            acc.costs
                .insert("fuel:coal".into(), total_coal_j * price_per_j * per_t);
            acc.add_leg("coal", coal_kg, coal_rate, coal_src, per_t, false);

            // Merchant/local auxiliary reagents & charcoal.
            let Some(city_rate) = delivered[ci][city_idx] else {
                sites.push(CelluloseSiteEstimate {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CelluloseShortage::Road),
                });
                continue;
            };
            if charcoal_kg > 0.0 {
                acc.costs
                    .insert("raw:charcoal".into(), charcoal_kg * charcoal_price * per_t);
            }
            if fixed_reagent_silver > 0.0 {
                acc.costs
                    .insert("raw:auxiliaries".into(), fixed_reagent_silver * per_t);
                let _ = bleach_kg;
                acc.add_leg("auxiliaries", 1.0, city_rate, &city, per_t, false);
            }
            let water_cost = need_water_t * settings.location_study.water_treatment_silver_per_t;
            if water_cost > 0.0 {
                acc.costs
                    .insert("water_treatment".into(), water_cost * per_t);
            }
            let Some(product_rate) = product_rates[ci] else {
                sites.push(CelluloseSiteEstimate {
                    site,
                    position,
                    estimate: None,
                    shortage: Some(CelluloseShortage::Road),
                });
                continue;
            };
            acc.add_leg("rayon_fiber", rayon_kg, product_rate, &city, per_t, true);
            acc.costs.insert("wages".into(), wages * per_t);
            acc.costs.insert("upkeep".into(), upkeep * per_t);
            acc.costs.insert("capital".into(), capital * per_t);
            let _ = pulp_method;
            let total: f64 = acc.costs.values().sum();
            sites.push(CelluloseSiteEstimate {
                site,
                position,
                estimate: total.is_finite().then_some(CelluloseEstimate {
                    total_cost_per_t: total,
                    costs: acc.costs,
                    cs2_route,
                    uses_water_wheel,
                    wood_broadleaf: broadleaf,
                    water_t_per_day: need_water_t,
                    grams_per_day,
                    rayon_kg_per_day: rayon_kg,
                    legs: acc.legs,
                }),
                shortage: None,
            });
        }
        sites.sort_by(|a, b| {
            let cost = |s: &CelluloseSiteEstimate| {
                s.estimate
                    .as_ref()
                    .map_or(f64::INFINITY, |e| e.total_cost_per_t)
            };
            cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
        });
        Ok(CelluloseComparison {
            route,
            unestimated: None,
            sites,
        })
    }
}
