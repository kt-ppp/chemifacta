//! HP1d: the ammonia synthesis works for the screens
//! (docs/design/hp1-high-pressure.md 「HP1d の設計」画面). Numbers and codes
//! only, as the other works' (`works.rs`).
use super::works::{
    id_arg, position_arg, quote_view, region_arg, works_refusal, works_response, works_view,
};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_economy::regional::works::{
    self, AmmoniaSettings, AmmoniaWorksInput, CompressorDrive, HydrogenSource, NitrogenSource,
    Works, WorksQuote, WorksRefusal, WorksSettings,
};
use chemifacta_planet::{
    AmmoniaComparison, CoalAmmoniaComparison, CoalSiteShortage, CokeOvenAmmoniaComparison,
    CokeOvenSiteShortage, PowerMode, RIVER_SITE_BASE,
};

/// The form's default size, kg of ammonia a day (about the pilot).
const DEFAULT_KG: f64 = 20.0;

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}
fn grams_arg(kg_per_day: f64) -> Result<u64, MineRefusal> {
    if !(kg_per_day.is_finite() && (0.0..1e12).contains(&kg_per_day)) {
        return Err(code_refusal(WorksRefusal::InvalidAmmoniaRate));
    }
    Ok((kg_per_day * 1000.0).round() as u64)
}
fn input_arg(
    pressure_atm: i64,
    bed_c: i64,
    drive: &GString,
    source: &GString,
    nitrogen_source: &GString,
) -> Result<AmmoniaWorksInput, MineRefusal> {
    let refuse = || code_refusal(WorksRefusal::InvalidAmmoniaConditions);
    Ok(AmmoniaWorksInput {
        pressure_atm: u32::try_from(pressure_atm).map_err(|_| refuse())?,
        bed_c: u32::try_from(bed_c).map_err(|_| refuse())?,
        drive: CompressorDrive::from_code(&drive.to_string()).ok_or_else(refuse)?,
        source: HydrogenSource::from_code(&source.to_string()).ok_or_else(refuse)?,
        // HP1f-2.1 「窒素の出どころ」; an empty code is the default.
        nitrogen_source: if nitrogen_source.is_empty() {
            NitrogenSource::default()
        } else {
            NitrogenSource::from_code(&nitrogen_source.to_string()).ok_or_else(refuse)?
        },
    })
}
fn input_view(input: &AmmoniaWorksInput) -> Value {
    json!({"pressure_atm": input.pressure_atm, "bed_c": input.bed_c, "drive": input.drive.code(),
        "source": input.source.code(), "nitrogen_source": input.nitrogen_source.code()})
}

/// The quote's HP1d form.
pub(super) fn quote_extras(v: &mut Value, q: &WorksQuote) {
    if let Some(input) = &q.ammonia {
        let mut view = input_view(input);
        view["kg_per_day"] = json!(q.grams_per_day as f64 / 1000.0);
        v["ammonia"] = view;
        // The vessels' wear and inspection join the upkeep.
        v["costs"]["upkeep"] = json!(q.upkeep_per_day);
    }
}

/// The last day's HP1d rows.
pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(r) = w.last.as_ref().and_then(|r| r.ammonia.as_ref()) else {
        return;
    };
    v["ammonia"] = json!({
        "ammonia_kg": r.ammonia_kg,
        "hydrogen_kg": r.hydrogen_kg,
        "burnt_hydrogen_kg": r.burnt_hydrogen_kg,
        "drive": r.drive.code(),
        "electric_kwh": r.electric_kwh,
        "steam_t": r.steam_t,
        "coal_t": r.coal_kg / 1000.0,
        "outlet_percent": r.outlet_ammonia_fraction * 100.0,
        "ammonia_water_kg": r.ammonia_water_kg,
        "water_t": r.water_t,
        "limit": r.limit.map(|l| l.code()),
    });
    // HP1f-1.1: a coal synthesis gas works' own rows.
    if let Some(c) = &r.coal_gas {
        v["ammonia"]["coal_gas"] = json!({
            "coke_t": c.coke_kg / 1000.0,
            "steam_coal_t": r.coal_kg / 1000.0,
            "wash_water_t": c.wash_water_kg / 1000.0,
            "copper_makeup_kg": c.copper_makeup_kg,
        });
    }
    // HP1f-2.1: the cryogenic air separation's rows (`air_t` in tonnes,
    // `liquid_oxygen_kg` to the warehouse, `separation_kw` the day's mean).
    if let Some(a) = &r.air_separation {
        v["ammonia"]["air_separation"] = json!({
            "air_t": a.air_kg / 1000.0,
            "liquid_oxygen_kg": a.liquid_oxygen_kg,
            "separation_kw": a.separation_kw,
        });
    }
    // HP1f-2.1: a coke-oven gas works' own rows.
    if let Some(c) = &r.coke_oven_gas {
        v["ammonia"]["coke_oven_gas"] = json!({
            "gas_m3": c.gas_m3,
            "returned_gas_m3": c.returned_gas_m3,
            "ethylene_kg": c.ethylene_kg,
        });
    }
}

/// A built works' HP1d settings, with its whole upkeep.
pub(super) fn state_extras(v: &mut Value, w: &Works, industry_catalyst_silver: Option<u64>) {
    let Some(st) = &w.ammonia else {
        return;
    };
    let Ok(settings) = AmmoniaSettings::bundled() else {
        return;
    };
    let mut view = input_view(&st.input);
    view["kg_per_day"] = json!(w.grams_per_day as f64 / 1000.0);
    view["catalyst_days_left"] = json!(st.catalyst_days_left);
    view["catalyst_new"] = json!(st.catalyst_days_left >= settings.catalyst_life_days);
    view["replace_silver"] = json!(industry_catalyst_silver);
    v["ammonia_works"] = view;
    let works_upkeep = v["upkeep_per_day"].as_u64().unwrap_or(0);
    v["upkeep_per_day"] =
        json!(works_upkeep + settings.vessel_silver_per_day(w.construction_silver));
}

/// The form's limits.
pub(super) fn limits() -> Value {
    let Ok(s) = AmmoniaSettings::bundled() else {
        return Value::Null;
    };
    let p = chemifacta_core::high_pressure::plant::plant_params().ok();
    json!({
        "min_kg": s.min_grams_per_day as f64 / 1000.0,
        "max_kg": s.max_grams_per_day as f64 / 1000.0,
        "default_kg": DEFAULT_KG,
        "min_atm": p.map_or(100, |p| p.minimum_pressure_atm),
        "max_atm": p.map_or(300, |p| p.maximum_pressure_atm),
        "default_atm": s.default_pressure_atm,
        "min_c": p.map_or(450, |p| p.minimum_bed_c),
        "max_c": p.map_or(550, |p| p.maximum_bed_c),
        "default_c": s.default_bed_c,
    })
}

/// HP1f-1.1: the coal comparison's sites.
fn coal_stage_view(c: &CoalAmmoniaComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => {
                let (shortage, water_t) = match s.shortage {
                    Some(CoalSiteShortage::RiverWater { need_t_per_day }) => {
                        ("water", need_t_per_day)
                    }
                    Some(CoalSiteShortage::Road) => ("road", 0.0),
                    Some(CoalSiteShortage::NoPlace) => ("no_place", 0.0),
                    None => ("", 0.0),
                };
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "river_cell": s.site >= RIVER_SITE_BASE,
                    "unestimated": true,
                    "shortage": shortage,
                    "water_t_per_day": water_t,
                })
            }
            Some(e) => {
                let group = |prefix: &str| -> f64 {
                    e.costs
                        .iter()
                        .filter(|(k, _)| k.split(':').next() == Some(prefix))
                        .map(|(_, v)| *v)
                        .sum()
                };
                let flow = e.head_m.zip(e.power).and_then(|(h, p)| {
                    chemifacta_core::power::water_flow_m3_s(f64::from(p.rated_kw), h).ok()
                });
                let per_day = |per_t: f64| per_t * e.grams_per_day as f64 / 1e6;
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "river_cell": s.site >= RIVER_SITE_BASE,
                    "unestimated": false,
                    "total_cost_per_t": e.total_cost_per_t,
                    "costs": e.costs,
                    "iron_groups": {
                        "raw": group("raw"),
                        "fuel": group("fuel"),
                        "waste": 0.0,
                        "transport": group("transport"),
                        "wages": group("wages"),
                        "upkeep": group("upkeep"),
                        "capital": group("capital"),
                    },
                    "power": e.power.map(|p| super::electro_works::power_input_view(&p)),
                    "ammonia": {
                        "pressure_atm": e.works.pressure_atm,
                        "bed_c": e.works.bed_c,
                        "drive": e.works.drive.code(),
                        "source": e.works.source.code(),
                        "kg_per_day": e.grams_per_day as f64 / 1000.0,
                        "coke_t_per_day": per_day(e.coke_t_per_t),
                        "steam_coal_t_per_day": per_day(e.coal_t_per_t),
                    },
                    "dc_mwh_per_t": e.dc_mwh_per_t,
                    "dc_kwh_per_day": per_day(e.dc_mwh_per_t) * 1000.0,
                    "fuel_t_per_t": e.coal_t_per_t,
                    "product_t_per_day": e.grams_per_day as f64 / 1e6,
                    "head_m": e.head_m,
                    "flow_m3_s": flow,
                    "transport": e.legs.iter().map(|l| json!({
                        "material": l.material,
                        "kg_per_t": l.kg_per_t,
                        "distance_km": l.km,
                        "cost_per_t": l.cost_per_t,
                        "outgoing": l.outgoing,
                        "source_region": l.source.region,
                        "source_x_m": l.source.position.x_m,
                        "source_z_m": l.source.position.z_m,
                    })).collect::<Vec<_>>(),
                })
            }
        })
        .collect();
    json!({"sites": sites, "unestimated_reason": if c.coke_unknown { "coke" } else { "" }})
}

/// HP1f-2.1: the coke-oven gas comparison's sites.
fn coke_oven_stage_view(c: &CokeOvenAmmoniaComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => {
                let (shortage, water_t) = match s.shortage {
                    Some(CokeOvenSiteShortage::RiverWater { need_t_per_day }) => {
                        ("water", need_t_per_day)
                    }
                    Some(CokeOvenSiteShortage::Road) => ("road", 0.0),
                    Some(CokeOvenSiteShortage::NoPlace) => ("no_place", 0.0),
                    Some(CokeOvenSiteShortage::NoCokeOvens) => ("no_coke_ovens", 0.0),
                    None => ("", 0.0),
                };
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "river_cell": s.site >= RIVER_SITE_BASE,
                    "unestimated": true,
                    "shortage": shortage,
                    "water_t_per_day": water_t,
                })
            }
            Some(e) => {
                let group = |prefix: &str| -> f64 {
                    e.costs
                        .iter()
                        .filter(|(k, _)| k.split(':').next() == Some(prefix))
                        .map(|(_, v)| *v)
                        .sum()
                };
                let flow = e.head_m.zip(e.power).and_then(|(h, p)| {
                    chemifacta_core::power::water_flow_m3_s(f64::from(p.rated_kw), h).ok()
                });
                let per_day = |per_t: f64| per_t * e.grams_per_day as f64 / 1e6;
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "river_cell": s.site >= RIVER_SITE_BASE,
                    "unestimated": false,
                    "total_cost_per_t": e.total_cost_per_t,
                    "costs": e.costs,
                    "iron_groups": {
                        "raw": group("raw"),
                        "fuel": group("fuel"),
                        "waste": 0.0,
                        "transport": group("transport"),
                        "wages": group("wages"),
                        "upkeep": group("upkeep"),
                        "capital": group("capital"),
                    },
                    "power": e.power.map(|p| super::electro_works::power_input_view(&p)),
                    "ammonia": {
                        "pressure_atm": e.works.pressure_atm,
                        "bed_c": e.works.bed_c,
                        "drive": e.works.drive.code(),
                        "source": e.works.source.code(),
                        "nitrogen_source": e.works.nitrogen_source.code(),
                        "kg_per_day": e.grams_per_day as f64 / 1000.0,
                        "steam_coal_t_per_day": per_day(e.coal_t_per_t),
                        "gas_m3_per_day": per_day(e.gas_m3_per_t) * 1000.0,
                        "returned_gas_m3_per_day": per_day(e.returned_gas_m3_per_t) * 1000.0,
                        "liquid_oxygen_kg_per_day": per_day(e.liquid_oxygen_kg_per_t) * 1000.0,
                        "ethylene_kg_per_day": per_day(e.ethylene_kg_per_t) * 1000.0,
                        "separation_kw": e.separation_kw,
                    },
                    "dc_mwh_per_t": e.dc_mwh_per_t,
                    "dc_kwh_per_day": per_day(e.dc_mwh_per_t) * 1000.0,
                    "fuel_t_per_t": e.coal_t_per_t,
                    "product_t_per_day": e.grams_per_day as f64 / 1e6,
                    "head_m": e.head_m,
                    "flow_m3_s": flow,
                    "transport": e.legs.iter().map(|l| json!({
                        "material": l.material,
                        "kg_per_t": l.kg_per_t,
                        "distance_km": l.km,
                        "cost_per_t": l.cost_per_t,
                        "outgoing": l.outgoing,
                        "source_region": l.source.region,
                        "source_x_m": l.source.position.x_m,
                        "source_z_m": l.source.position.z_m,
                    })).collect::<Vec<_>>(),
                })
            }
        })
        .collect();
    json!({"sites": sites,
        "unestimated_reason": if c.coke_ovens_missing { "no_coke_ovens" } else { "" }})
}

/// The location study's sites.
fn stage_view(c: &AmmoniaComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({
                "candidate_id": s.site,
                "x_m": s.position.x_m,
                "z_m": s.position.z_m,
                "river_cell": s.site >= RIVER_SITE_BASE,
                "unestimated": true,
            }),
            Some(e) => {
                let group = |prefix: &str| -> f64 {
                    e.costs
                        .iter()
                        .filter(|(k, _)| k.split(':').next() == Some(prefix))
                        .map(|(_, v)| *v)
                        .sum()
                };
                let flow = e.head_m.and_then(|h| {
                    chemifacta_core::power::water_flow_m3_s(
                        f64::from(e.design.electrolysis.power.rated_kw),
                        h,
                    )
                    .ok()
                });
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "river_cell": s.site >= RIVER_SITE_BASE,
                    "unestimated": false,
                    "total_cost_per_t": e.total_cost_per_t,
                    "costs": e.costs,
                    "iron_groups": {
                        "raw": group("raw"),
                        "fuel": group("fuel"),
                        "waste": 0.0,
                        "transport": group("transport"),
                        "wages": group("wages"),
                        "upkeep": group("upkeep"),
                        "anodes": group("anodes"),
                        "capital": group("capital"),
                    },
                    "power": super::electro_works::power_input_view(&e.design.electrolysis.power),
                    "cells": super::electro_works::cells_view(&e.design.electrolysis.cells),
                    "chamber_floor_m2": e.design.electrolysis.chamber_floor_m2,
                    "ammonia": {
                        "pressure_atm": e.design.works.pressure_atm,
                        "bed_c": e.design.works.bed_c,
                        "drive": e.design.works.drive.code(),
                        "kg_per_day": e.design.grams_per_day as f64 / 1000.0,
                    },
                    "dc_mwh_per_t": e.dc_mwh_per_t,
                    "dc_kwh_per_day": e.dc_mwh_per_t * e.ammonia_t_per_day * 1000.0,
                    "fuel_t_per_t": e.coal_t_per_t,
                    "product_t_per_day": e.ammonia_t_per_day,
                    "naoh_t_per_t": e.naoh_t_per_t,
                    "head_m": e.head_m,
                    "flow_m3_s": flow,
                    "transport": e.legs.iter().map(|l| json!({
                        "material": l.material,
                        "kg_per_t": l.kg_per_t,
                        "distance_km": l.km,
                        "cost_per_t": l.cost_per_t,
                        "outgoing": l.outgoing,
                        "source_region": l.source.region,
                        "source_x_m": l.source.position.x_m,
                        "source_z_m": l.source.position.z_m,
                    })).collect::<Vec<_>>(),
                })
            }
        })
        .collect();
    json!({"sites": sites})
}

fn built_view(
    planet: &chemifacta_planet::World,
    n: chemifacta_planet::RegionNumber,
    id: u64,
) -> Result<Value, MineRefusal> {
    let state = planet.region(n).map_err(crate::planet_view::refusal)?;
    let industry = state.industry();
    Ok(json!({
        "works_id": id,
        "region": n,
        "works": works_view(
            &industry.works()[&id],
            industry,
            state.region(),
            WorksSettings::bundled().map_err(err)?,
        ),
    }))
}

#[godot_api(secondary)]
impl EconomySession {
    /// HP1d 「見積もる」 for an ammonia works. Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_ammonia_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kg_per_day: f64,
        pressure_atm: i64,
        bed_c: i64,
        drive: GString,
        source: GString,
        nitrogen_source: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = input_arg(pressure_atm, bed_c, &drive, &source, &nitrogen_source)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_ammonia_works(n, at, grams_arg(kg_per_day)?, input)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// HP1d 「建設する」 of an ammonia works.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_ammonia_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kg_per_day: f64,
        pressure_atm: i64,
        bed_c: i64,
        drive: GString,
        source: GString,
        nitrogen_source: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = input_arg(pressure_atm, bed_c, &drive, &source, &nitrogen_source)?;
            let grams = grams_arg(kg_per_day)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_ammonia_works(n, at, grams, input)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// HP1d: the pressure, bed temperature and drive, from the next day.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn set_ammonia_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        pressure_atm: i64,
        bed_c: i64,
        drive: GString,
        source: GString,
        nitrogen_source: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let input = input_arg(pressure_atm, bed_c, &drive, &source, &nitrogen_source)?;
            self.mine_command(world, |planet| {
                planet
                    .set_ammonia_works(n, id, input)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// HP1d 「触媒を入れ替える」: `silver` paid.
    #[func]
    fn replace_ammonia_catalyst_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet
                    .replace_ammonia_catalyst(n, id)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// HP1d 「市場で売る」 of the warehouse's liquid ammonia (all of it):
    /// the quote. Read only.
    #[func]
    fn quote_ammonia_sale_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let quote = planet.quote_ammonia_sale(n).map_err(works_refusal)?;
            let freight = planet.ammonia_sale_freight(n).map_err(works_refusal)?;
            let lot_kg = planet
                .region(n)
                .map_err(crate::planet_view::refusal)?
                .industry()
                .works_item_kg(works::LIQUID_AMMONIA)
                .map_err(err)?;
            Ok(json!({"ok": true, "region": n,
                "mass_kg": lot_kg,
                "nh3_kg": quote.mass_kg.value,
                "amount": quote.amount,
                "freight_silver": freight,
                "price_per_kg": quote.base_price_per_kg * quote.demand_price_coefficient}))
        })())
    }

    /// HP1d: sell the region's liquid ammonia.
    #[func]
    fn sell_ammonia_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let sale = planet.sell_ammonia(n).map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "nh3_kg": sale.quote.mass_kg.value,
                    "amount": sale.quote.amount,
                    "settlement_day": sale.settlement_day,
                }))
            })
        })())
    }

    /// HP1f-1.1 「アンモニア（石炭）」: the coal comparison off the main
    /// thread. `lab_samples`: the coals the laboratory retort carbonized.
    #[func]
    fn start_compare_coal_ammonia_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        mode: GString,
        lab_samples: PackedStringArray,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let mode = PowerMode::from_code(&mode.to_string())
                .ok_or_else(|| format!("unknown power: {mode}"))?;
            let lab: std::collections::BTreeSet<String> = lab_samples
                .as_slice()
                .iter()
                .map(|s| s.to_string())
                .collect();
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet
                    .compare_coal_ammonia_sites(n, mode, &lab)
                    .map_err(planet_error)?;
                let stage = coal_stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "ammonia_coal",
                    "power_mode": mode.code(),
                    "unestimated": c.unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("ammonia", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }

    /// HP1f-2.1 「アンモニア（コークス炉ガス）」: the coke-oven gas
    /// comparison off the main thread.
    #[func]
    fn start_compare_coke_oven_ammonia_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        mode: GString,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let mode = PowerMode::from_code(&mode.to_string())
                .ok_or_else(|| format!("unknown power: {mode}"))?;
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet
                    .compare_coke_oven_ammonia_sites(n, mode)
                    .map_err(planet_error)?;
                let stage = coke_oven_stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "ammonia_coke_oven",
                    "power_mode": mode.code(),
                    "unestimated": c.unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("ammonia", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }

    /// HP1d 「アンモニア（合成）」: the location comparison off the main thread
    /// (`mode`: `steam` or `water`).
    #[func]
    fn start_compare_ammonia_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        mode: GString,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let mode = PowerMode::from_code(&mode.to_string())
                .ok_or_else(|| format!("unknown power: {mode}"))?;
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet
                    .compare_ammonia_sites(n, mode)
                    .map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "ammonia_synthesis",
                    "power_mode": mode.code(),
                    "unestimated": c.unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("ammonia", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
