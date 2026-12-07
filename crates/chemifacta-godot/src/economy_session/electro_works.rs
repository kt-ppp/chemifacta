//! ELEC2d: the power houses and salt electrolysis works for the screens
//! (docs/design/elec2-chloralkali.md 「ELEC2d の設計」画面). Numbers and
//! codes only, as the other works' (`works.rs`).
use super::works::{
    KILN_FUEL_ERROR, id_arg, kiln_fuel_arg, position_arg, quote_view, region_arg, works_refusal,
    works_response, works_view,
};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_core::{
    electro::chlor_alkali::AnodeMaterial,
    power::{self, Engine},
};
use chemifacta_economy::regional::{
    RegionalIndustry,
    works::{
        self, CausticFinish, ChlorAlkaliInput, ChlorAlkaliSettings, PowerHouseInput, Works,
        WorksQuote, WorksRefusal, WorksSettings,
    },
};
use chemifacta_planet::{ElecComparison, PowerMode, RIVER_SITE_BASE};

/// The form's default strength, mol/L.
const DEFAULT_DRAW: f64 = 1.5;
const DEFAULT_CELLS: u32 = 27;

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}
/// ELEC2d.1: a range refusal with the numbers its sentence names.
fn ranged(refusal: MineRefusal, code: WorksRefusal, low: u64, high: u64) -> MineRefusal {
    match refusal {
        MineRefusal::Code(mut v) if v["code"] == code.code() => {
            v["min"] = json!(low);
            v["max"] = json!(high);
            MineRefusal::Code(v)
        }
        other => other,
    }
}
fn power_ranged(refusal: MineRefusal, engine: Engine) -> MineRefusal {
    let (low, high) = power::settings().map_or((0, 0), |s| s.rating_range(engine));
    ranged(refusal, WorksRefusal::InvalidPower, low, high)
}
fn cells_ranged(refusal: MineRefusal) -> MineRefusal {
    let high = ChlorAlkaliSettings::bundled().map_or(0, |s| s.cell.maximum_cells);
    ranged(refusal, WorksRefusal::InvalidCells, 1, u64::from(high))
}
fn chamber_ranged(refusal: MineRefusal) -> MineRefusal {
    let high = ChlorAlkaliSettings::bundled().map_or(0, |s| s.chamber.maximum_floor_m2);
    ranged(refusal, WorksRefusal::InvalidChamber, 1, u64::from(high))
}
fn engine_arg(engine: &GString) -> Result<Engine, MineRefusal> {
    Engine::from_code(&engine.to_string()).ok_or_else(|| code_refusal(WorksRefusal::InvalidPower))
}
fn anode_code(anode: AnodeMaterial) -> &'static str {
    match anode {
        AnodeMaterial::Magnetite => "magnetite",
        AnodeMaterial::Carbon => "carbon",
    }
}
fn anode_arg(anode: &GString) -> Result<AnodeMaterial, MineRefusal> {
    match anode.to_string().as_str() {
        "magnetite" => Ok(AnodeMaterial::Magnetite),
        "carbon" => Ok(AnodeMaterial::Carbon),
        _ => Err(code_refusal(WorksRefusal::InvalidChlorAlkali)),
    }
}
fn finish_arg(finish: &GString) -> Result<CausticFinish, MineRefusal> {
    CausticFinish::from_code(&finish.to_string())
        .ok_or_else(|| code_refusal(WorksRefusal::InvalidChlorAlkali))
}
fn centimolar(draw_mol_per_l: f64) -> Result<u32, MineRefusal> {
    if !draw_mol_per_l.is_finite() || !(0.0..=100.0).contains(&draw_mol_per_l) {
        return Err(code_refusal(WorksRefusal::InvalidDraw));
    }
    Ok((draw_mol_per_l * 100.0).round() as u32)
}
fn power_arg(
    engine: &GString,
    rated_kw: i64,
    fuel: &GString,
) -> Result<PowerHouseInput, MineRefusal> {
    let engine = engine_arg(engine)?;
    Ok(PowerHouseInput {
        engine,
        rated_kw: u32::try_from(rated_kw)
            .map_err(|_| power_ranged(code_refusal(WorksRefusal::InvalidPower), engine))?,
        fuel: kiln_fuel_arg(fuel)
            .map_err(|_| MineRefusal::Code(json!({"code": KILN_FUEL_ERROR})))?,
    })
}
fn cells_arg(
    cells: i64,
    anode: &GString,
    draw_mol_per_l: f64,
    finish: &GString,
) -> Result<ChlorAlkaliInput, MineRefusal> {
    Ok(ChlorAlkaliInput {
        cells: u32::try_from(cells)
            .map_err(|_| cells_ranged(code_refusal(WorksRefusal::InvalidCells)))?,
        anode: anode_arg(anode)?,
        draw_centimol_per_l: centimolar(draw_mol_per_l)?,
        finish: finish_arg(finish)?,
    })
}

pub(super) fn power_input_view(p: &PowerHouseInput) -> Value {
    json!({"engine": p.engine.code(), "rated_kw": p.rated_kw, "fuel": p.fuel.code()})
}
pub(super) fn cells_view(c: &ChlorAlkaliInput) -> Value {
    json!({
        "cells": c.cells,
        "anode": anode_code(c.anode),
        "draw_mol_per_l": c.draw_mol_per_l(),
        "finish": c.finish.code(),
    })
}

/// The quote's ELEC2d form.
pub(super) fn quote_extras(v: &mut Value, q: &WorksQuote) {
    if let Some((input, site)) = &q.power {
        let mut p = power_input_view(input);
        p["head_m"] = json!(site.map(|s| s.head_m));
        v["power"] = p;
    }
    if let Some(c) = &q.chlor_alkali {
        v["chlor_alkali"] = cells_view(c);
    }
}

/// The last day's ELEC2d rows.
pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(r) = &w.last else {
        return;
    };
    if let (Some(p), Some(state)) = (&r.power, &w.power) {
        let exhaust = power::settings()
            .ok()
            .and_then(|s| s.engine(state.input.engine).map(|e| e.exhaust_heat))
            .unwrap_or(false);
        v["power"] = json!({
            "kw": p.power_kw,
            "rated_kw": state.input.rated_kw,
            "capacity_kw": p.capacity_kw,
            "kwh": p.kwh,
            "fuel_t": p.fuel_kg / 1000.0,
            "fuel_kg_per_kwh": if p.kwh > 0.0 { json!(p.fuel_kg / p.kwh) } else { Value::Null },
            "water_t": p.water_t,
            "exhaust_gj": if exhaust { json!(p.exhaust_gj) } else { Value::Null },
            "head_m": p.head_m,
            "flow_m3_s": p.flow_m3_s,
            "limit": p.limit.map(|l| l.code()),
        });
    }
    if let Some(c) = &r.chlor_alkali {
        v["chlor_alkali"] = json!({
            "hours": c.hours,
            "naoh_t": c.naoh_kg / 1000.0,
            "product_t": c.product_kg / 1000.0,
            "finish": c.finish.code(),
            "bleach_t": c.bleach_kg / 1000.0,
            "chlorine_t": c.chlorine_kg / 1000.0,
            "salt_t": c.salt_kg / 1000.0,
            "quicklime_t": c.quicklime_kg / 1000.0,
            "dc_kwh": c.dc_kwh,
            "dc_mwh_per_t": if c.naoh_kg > 0.0 { json!(c.dc_kwh / c.naoh_kg) } else { Value::Null },
            "current_efficiency_percent": c.current_efficiency * 100.0,
            "limit": c.limit.map(|l| l.code()),
        });
    }
}

/// The chamber floor that takes a full day's bleaching powder, m2.
fn suggested_floor_m2(c: &ChlorAlkaliInput) -> u32 {
    let floor = || -> Option<f64> {
        let plan = works::cell_house_plan(c.anode, c.draw_mol_per_l(), c.finish).ok()?;
        let current = chemifacta_core::electro::chlor_alkali::works::cell_current_a().ok()?;
        let faradays =
            f64::from(c.cells) * current * 86_400.0 / chemifacta_core::electro::FARADAY_C_PER_MOL;
        let per_t = ChlorAlkaliSettings::bundled()
            .ok()?
            .chamber
            .floor_m2_per_t_bleach_per_day;
        Some(plan.bleach_kg * faradays / 1000.0 * per_t)
    };
    floor().map_or(1, |f| f.ceil().max(1.0) as u32)
}

/// A built works' ELEC2d settings.
pub(super) fn state_extras(v: &mut Value, w: &Works) {
    if let Some(st) = &w.power {
        let mut p = power_input_view(&st.input);
        p["head_m"] = json!(st.wheel.map(|s| s.head_m));
        v["power_house"] = p;
    }
    if let Some(st) = &w.chlor_alkali {
        let Ok(settings) = ChlorAlkaliSettings::bundled() else {
            return;
        };
        let life = settings.anode_life_c(st.input.anode).unwrap_or(1.0);
        let mut c = cells_view(&st.input);
        c["chamber_floor_m2"] = json!(st.chamber_floor_m2);
        c["anode_left_percent"] = json!((st.anode_charge_left_c / life * 100.0).clamp(0.0, 100.0));
        c["anodes_new"] = json!(st.anode_charge_left_c >= life);
        c["replace_silver"] = json!(settings.anode_replacement_silver(st.input));
        c["chamber_silver_per_m2"] = json!(settings.chamber.construction_silver_per_m2);
        c["max_floor_m2"] = json!(settings.chamber.maximum_floor_m2);
        c["suggested_floor_m2"] = json!(suggested_floor_m2(&st.input));
        v["chlor_alkali"] = c;
    }
}

/// The two forms' limits.
pub(super) fn limits() -> Value {
    let engines: serde_json::Map<String, Value> = power::settings()
        .ok()
        .map(|s| {
            Engine::ALL
                .iter()
                .map(|e| {
                    let (low, high) = s.rating_range(*e);
                    let default = match e {
                        Engine::SingleExhaust | Engine::WaterWheel => 15,
                        Engine::Corliss => 65,
                        Engine::Compound => 130,
                    };
                    (
                        e.code().to_owned(),
                        json!({"min_kw": low, "max_kw": high, "default_kw": default}),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let draw = chemifacta_core::electro::chlor_alkali::works::settings().ok();
    json!({
        "engines": engines,
        "min_draw": draw.map_or(1.0, |d| d.minimum_draw_mol_per_l),
        "max_draw": draw.map_or(2.0, |d| d.maximum_draw_mol_per_l),
        "default_draw": DEFAULT_DRAW,
        "max_cells": ChlorAlkaliSettings::bundled().map_or(1000, |s| s.cell.maximum_cells),
        "default_cells": DEFAULT_CELLS,
    })
}

/// The location study's sites.
fn elec_stage_view(c: &ElecComparison) -> Value {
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
                "low_water": c.low_water || s.low_water,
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
                    power::water_flow_m3_s(f64::from(e.design.power.rated_kw), h).ok()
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
                        // ELEC2d.1 「陽極の取り替え」, apart from the upkeep.
                        "anodes": group("anodes"),
                        "capital": group("capital"),
                    },
                    "power": power_input_view(&e.design.power),
                    "cells": cells_view(&e.design.cells),
                    "chamber_floor_m2": e.design.chamber_floor_m2,
                    "dc_mwh_per_t": e.dc_mwh_per_t,
                    "dc_kwh_per_day": e.dc_mwh_per_t * e.naoh_t_per_day * 1000.0,
                    "fuel_t_per_t": e.coal_t_per_t,
                    "naoh_t_per_day": e.naoh_t_per_day,
                    "product_t_per_day": e.naoh_t_per_day,
                    "bleach_t_per_day": e.bleach_t_per_t * e.naoh_t_per_day,
                    "head_m": e.head_m,
                    "flow_m3_s": flow,
                    "historical_low_per_t": e.historical_low_per_t,
                    "historical_high_per_t": e.historical_high_per_t,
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
    let industry: &RegionalIndustry = state.industry();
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
    /// ELEC2d 「見積もる」 for a power house (`engine`: `single_exhaust`,
    /// `corliss`, `compound`, `water_wheel`). Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_power_house_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        engine: GString,
        rated_kw: i64,
        fuel: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = power_arg(&engine, rated_kw, &fuel)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_power_house(n, at, input)
                .map_err(|e| power_ranged(works_refusal(e), input.engine))?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// ELEC2d 「建設する」 of a power house.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_power_house_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        engine: GString,
        rated_kw: i64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = power_arg(&engine, rated_kw, &fuel)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_power_house(n, at, input)
                    .map_err(|e| power_ranged(works_refusal(e), input.engine))?;
                built_view(planet, n, id)
            })
        })())
    }

    /// ELEC2d: a power house's fuel, from the next day.
    #[func]
    fn set_power_house_fuel_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        fuel: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let fuel = kiln_fuel_arg(&fuel)?;
            self.mine_command(world, |planet| {
                planet
                    .set_power_house_fuel(n, id, fuel)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// ELEC2d 「見積もる」 for a salt electrolysis works (without its
    /// chamber). Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_chlor_alkali_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        cells: i64,
        anode: GString,
        draw_mol_per_l: f64,
        finish: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = cells_arg(cells, &anode, draw_mol_per_l, &finish)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_chlor_alkali_works(n, at, input)
                .map_err(|e| cells_ranged(works_refusal(e)))?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// ELEC2d 「建設する」 of a salt electrolysis works.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_chlor_alkali_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        cells: i64,
        anode: GString,
        draw_mol_per_l: f64,
        finish: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = cells_arg(cells, &anode, draw_mol_per_l, &finish)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_chlor_alkali_works(n, at, input)
                    .map_err(|e| cells_ranged(works_refusal(e)))?;
                built_view(planet, n, id)
            })
        })())
    }

    /// ELEC2d: the draw-off strength and finishing, from the next day.
    #[func]
    fn set_chlor_alkali_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        draw_mol_per_l: f64,
        finish: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let draw = centimolar(draw_mol_per_l)?;
            let finish = finish_arg(&finish)?;
            self.mine_command(world, |planet| {
                planet
                    .set_chlor_alkali(n, id, draw, finish)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// ELEC2d 「さらし粉の室を付ける」: `silver` paid.
    #[func]
    fn add_bleach_chamber_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        floor_m2: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let floor = u32::try_from(floor_m2)
                .map_err(|_| chamber_ranged(code_refusal(WorksRefusal::InvalidChamber)))?;
            self.mine_command(world, |planet| {
                let silver = planet
                    .add_bleach_chamber(n, id, floor)
                    .map_err(|e| chamber_ranged(works_refusal(e)))?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ELEC2d 「陽極を取り替える」: `silver` paid.
    #[func]
    fn replace_anodes_in(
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
                let silver = planet.replace_anodes(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ELEC2d 「市場で売る」 of caustic soda (`item`: `caustic_soda` or
    /// `caustic_liquor`) by its pure NaOH: the quote. Read only.
    #[func]
    fn quote_caustic_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        item: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let item = caustic_item(&item)?;
            let planet = self.assembled(&world)?;
            let quote = planet.quote_caustic(n, item).map_err(works_refusal)?;
            let freight = planet
                .caustic_sale_freight(n, item)
                .map_err(works_refusal)?;
            let lot_kg = planet
                .region(n)
                .map_err(crate::planet_view::refusal)?
                .industry()
                .works_item_kg(item)
                .map_err(err)?;
            Ok(json!({"ok": true, "region": n, "item": item,
                "mass_kg": lot_kg,
                "naoh_kg": quote.mass_kg.value,
                "amount": quote.amount,
                "freight_silver": freight,
                "price_per_kg": quote.base_price_per_kg * quote.demand_price_coefficient}))
        })())
    }

    /// ELEC2d: sell the region's caustic soda or cell liquor.
    #[func]
    fn sell_caustic_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        item: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let item = caustic_item(&item)?;
            self.mine_command(world, |planet| {
                let sale = planet.sell_caustic(n, item).map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "item": item,
                    "mass_kg": sale.quote.mass_kg.value,
                    "amount": sale.quote.amount,
                    "settlement_day": sale.settlement_day,
                }))
            })
        })())
    }

    /// ELEC2d 「苛性ソーダ（食塩の電気分解）」: the location comparison off
    /// the main thread (`mode`: `steam` or `water`).
    #[func]
    fn start_compare_elec_in(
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
                let c = planet.compare_elec_sites(n, mode).map_err(planet_error)?;
                let stage = elec_stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "caustic_soda",
                    "power_mode": mode.code(),
                    "unestimated": c.unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("elec", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}

fn caustic_item(item: &GString) -> Result<&'static str, MineRefusal> {
    match item.to_string().as_str() {
        "caustic_soda" => Ok(works::CAUSTIC_SODA),
        "caustic_liquor" => Ok(works::CAUSTIC_LIQUOR),
        _ => Err(code_refusal(WorksRefusal::NoCaustic)),
    }
}
