//! HP1e-2: the nitric acid works, the nitre order, the lead chamber's
//! 「窒素の酸化物」 and the nitric acid sale for the screens
//! (docs/design/hp1e-nitric.md 「HP1e-2」画面). Numbers and codes only, as
//! the other works' (`works.rs`).
use super::works::{
    id_arg, position_arg, quote_view, region_arg, works_refusal, works_response, works_view,
};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_core::nitric::plant::{NitricMethod, plant_params};
use chemifacta_economy::regional::RegionalIndustry;
use chemifacta_economy::regional::works::{
    self, NitricSettings, NitricWorksInput, Works, WorksQuote, WorksRefusal, WorksSettings,
};
use chemifacta_planet::{NitricComparison, RegionNumber};

/// The form's default size, kg of HNO3 a day.
const DEFAULT_KG: f64 = 200.0;

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}
fn grams_arg(kg_per_day: f64) -> Result<u64, MineRefusal> {
    if !(kg_per_day.is_finite() && (0.0..1e12).contains(&kg_per_day)) {
        return Err(code_refusal(WorksRefusal::InvalidNitricRate));
    }
    Ok((kg_per_day * 1000.0).round() as u64)
}
fn input_arg(
    method: &GString,
    towers: i64,
    water_c: i64,
    soda_tower: bool,
) -> Result<NitricWorksInput, MineRefusal> {
    let refuse = || code_refusal(WorksRefusal::InvalidNitricConditions);
    Ok(NitricWorksInput {
        method: NitricMethod::from_code(&method.to_string()).ok_or_else(refuse)?,
        towers: u32::try_from(towers).map_err(|_| refuse())?,
        water_c: u32::try_from(water_c).map_err(|_| refuse())?,
        soda_tower,
    })
}
fn input_view(input: &NitricWorksInput) -> Value {
    json!({
        "method": input.method.code(),
        "towers": input.towers,
        "water_c": input.water_c,
        "soda_tower": input.soda_tower,
    })
}

/// The quote's HP1e-2 form.
pub(super) fn quote_extras(v: &mut Value, q: &WorksQuote) {
    if let Some(input) = &q.nitric {
        let mut view = input_view(input);
        view["kg_per_day"] = json!(q.grams_per_day as f64 / 1000.0);
        v["nitric"] = view;
    }
}

/// The last day's HP1e-2 rows.
pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(r) = w.last.as_ref().and_then(|r| r.nitric.as_ref()) else {
        return;
    };
    v["nitric"] = json!({
        "method": r.method.code(),
        "nitric_kg": r.nitric_acid_kg,
        "strength_percent": r.mass_fraction * 100.0,
        "nitre_kg": r.nitre_kg,
        "sulfuric_acid_kg": r.sulfuric_acid_kg,
        "cake_kg": r.nitre_cake_kg,
        "liquid_ammonia_kg": r.liquid_ammonia_kg,
        "oxides_kg": r.oxides_vented_kg,
        "furnace_coal_t": r.furnace_coal_kg / 1000.0,
        "concentration_coal_t": r.concentration_coal_kg / 1000.0,
        "chiller_coal_t": r.chiller_coal_kg / 1000.0,
        "soda_ash_kg": r.soda_ash_kg,
        "soda_short": r.soda_short,
        "water_t": r.water_t,
        "limit": r.limit.map(|l| l.code()),
    });
}

/// A built works' HP1e-2 settings.
pub(super) fn state_extras(v: &mut Value, w: &Works, gauze_silver: Option<u64>) {
    let Some(st) = &w.nitric else {
        return;
    };
    let Ok(settings) = NitricSettings::bundled() else {
        return;
    };
    let mut view = input_view(&st.input);
    view["kg_per_day"] = json!(w.grams_per_day as f64 / 1000.0);
    view["gauze_days_left"] = json!(st.gauze_days_left);
    view["gauze_new"] = json!(st.gauze_days_left >= settings.gauze_life_days);
    view["replace_silver"] = json!(gauze_silver);
    v["nitric_works"] = view;
}

/// The form's limits.
pub(super) fn limits() -> Value {
    let Ok(s) = NitricSettings::bundled() else {
        return Value::Null;
    };
    let cooling_c = plant_params().map_or(15.0, |p| p.works.cooling_water_k - 273.15);
    json!({
        "min_kg": s.min_grams_per_day as f64 / 1000.0,
        "max_kg": s.max_grams_per_day as f64 / 1000.0,
        "default_kg": DEFAULT_KG,
        "min_towers": 1,
        "max_towers": 8,
        "default_towers": s.default_towers,
        "min_water_c": 1,
        "max_water_c": 40,
        "default_water_c": s.default_water_c,
        "chilled_below_c": cooling_c.round(),
        "max_nitre_order_kg": s.max_nitre_order_grams_per_day as f64 / 1000.0,
    })
}

/// The standing nitre order and today's price at region `n`'s city.
pub(super) fn nitre_order_view(
    planet: &chemifacta_planet::World,
    industry: &RegionalIndustry,
    n: RegionNumber,
) -> Value {
    json!({
        "kg_per_day": industry.nitre_order().map_or(0.0, |o| o.grams_per_day as f64 / 1000.0),
        "order_price_per_kg": industry.nitre_order().map(|o| o.silver_per_kg),
        "price_per_kg": planet.nitre_price(n).ok(),
        "max_kg": NitricSettings::bundled()
            .map_or(0.0, |s| s.max_nitre_order_grams_per_day as f64 / 1000.0),
    })
}

/// The location study's sites.
fn stage_view(c: &NitricComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({
                "candidate_id": s.site,
                "x_m": s.position.x_m,
                "z_m": s.position.z_m,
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
                let mut nitric = input_view(&e.design.works);
                nitric["kg_per_day"] = json!(e.design.grams_per_day as f64 / 1000.0);
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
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
                    "nitric": nitric,
                    "strength_percent": e.mass_fraction * 100.0,
                    "fuel_t_per_t": e.coal_t_per_t,
                    "product_t_per_day": e.design.grams_per_day as f64 / 1e6,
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
    n: RegionNumber,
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
    /// HP1e-2 「見積もる」 for a nitric acid works. Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_nitric_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kg_per_day: f64,
        method: GString,
        towers: i64,
        water_c: i64,
        soda_tower: bool,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = input_arg(&method, towers, water_c, soda_tower)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_nitric_works(n, at, grams_arg(kg_per_day)?, input)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// HP1e-2 「建設する」 of a nitric acid works.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_nitric_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kg_per_day: f64,
        method: GString,
        towers: i64,
        water_c: i64,
        soda_tower: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = input_arg(&method, towers, water_c, soda_tower)?;
            let grams = grams_arg(kg_per_day)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_nitric_works(n, at, grams, input)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// HP1e-2: the towers, their water and the soda tower, from the next day.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn set_nitric_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        method: GString,
        towers: i64,
        water_c: i64,
        soda_tower: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let input = input_arg(&method, towers, water_c, soda_tower)?;
            self.mine_command(world, |planet| {
                planet
                    .set_nitric_works(n, id, input)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// HP1e-2 「網を入れ替える」: `silver` paid.
    #[func]
    fn replace_nitric_gauze_in(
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
                let silver = planet.replace_nitric_gauze(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// HP1e-2 「硝石（都市の商人から買う）」: the standing order, kg a day
    /// (0 stops it).
    #[func]
    fn set_nitre_order_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kg_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                planet
                    .set_nitre_order(n, kg_per_day)
                    .map_err(works_refusal)?;
                Ok(json!({"region": n, "kg_per_day": kg_per_day}))
            })
        })())
    }

    /// HP1e-2 「窒素の酸化物」 of a lead chamber: `ammonia` or its nitre pot.
    #[func]
    fn set_lead_chamber_ammonia_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        factory: i64,
        ammonia: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(factory)?;
            self.mine_command(world, |planet| {
                planet
                    .set_lead_chamber_ammonia(n, id, ammonia)
                    .map_err(works_refusal)?;
                Ok(json!({"factory_id": id, "region": n, "ammonia": ammonia}))
            })
        })())
    }

    /// HP1e-2 「市場で売る」 of the warehouse's nitric acid (all of it): the
    /// quote. Read only.
    #[func]
    fn quote_nitric_sale_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let quote = planet.quote_nitric_sale(n).map_err(works_refusal)?;
            let freight = planet.nitric_sale_freight(n).map_err(works_refusal)?;
            let lot_kg = planet
                .region(n)
                .map_err(crate::planet_view::refusal)?
                .industry()
                .works_item_kg(works::NITRIC_ACID)
                .map_err(err)?;
            Ok(json!({"ok": true, "region": n,
                "mass_kg": lot_kg,
                "hno3_kg": quote.mass_kg.value,
                "amount": quote.amount,
                "freight_silver": freight,
                "price_per_kg": quote.base_price_per_kg * quote.demand_price_coefficient}))
        })())
    }

    /// HP1e-2: sell the region's nitric acid.
    #[func]
    fn sell_nitric_acid_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let sale = planet.sell_nitric_acid(n).map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "hno3_kg": sale.quote.mass_kg.value,
                    "amount": sale.quote.amount,
                    "settlement_day": sale.settlement_day,
                }))
            })
        })())
    }

    /// HP1e-2 「硝酸（硝石のレトルト）」「硝酸（アンモニアの酸化）」: the
    /// location comparison off the main thread (`method`: `retort` or
    /// `oxidation`).
    #[func]
    fn start_compare_nitric_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        method: GString,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let method = NitricMethod::from_code(&method.to_string())
                .ok_or_else(|| format!("unknown method: {method}"))?;
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet
                    .compare_nitric_sites(n, method)
                    .map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": format!("nitric_{}", method.code()),
                    "unestimated": c.unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("nitric", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
