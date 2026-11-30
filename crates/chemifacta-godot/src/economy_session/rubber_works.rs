//! POLY1e: the rubber works, the port's crude rubber order and the location
//! comparison for the screens (docs/design/pet1-petroleum-polymers.md
//! 「POLY1e の質問への答えと文言」). Numbers and codes only, as the other
//! works' (`works.rs`). Rates are kg of crude rubber a day, as the screens
//! ask them.
use std::sync::OnceLock;

use super::works::{
    id_arg, position_arg, quote_view, region_arg, works_refusal, works_response, works_view,
};
use super::*;
use crate::economy_session::mines::MineRefusal;
use crate::planet_view::Refusal;
use chemifacta_core::rubber::works::{self as chemistry, Cure};
use chemifacta_economy::regional::works::{
    RubberWorksSettings, Works, WorksQuote, WorksRefusal, WorksSettings, rubber_unit,
};
use chemifacta_planet::{RegionNumber, RubberComparison, World};

const CRUDE_RUBBER: &str = chemifacta_economy::regional::works::CRUDE_RUBBER;

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}

fn grams_arg(kg_per_day: f64) -> Result<u64, MineRefusal> {
    if !(kg_per_day.is_finite() && (0.0..1e9).contains(&kg_per_day)) {
        return Err(code_refusal(WorksRefusal::InvalidRubberRate));
    }
    Ok((kg_per_day * 1000.0).round() as u64)
}

fn cure_arg(parts: i64, temperature_c: i64, minutes: i64) -> Result<Cure, MineRefusal> {
    let field =
        |v: i64| u32::try_from(v).map_err(|_| code_refusal(WorksRefusal::InvalidRubberWorks));
    Ok(Cure {
        sulphur_parts: field(parts)?,
        temperature_c: field(temperature_c)?,
        minutes: field(minutes)?,
    })
}

fn cure_view(cure: Cure) -> Value {
    json!({
        "sulphur_parts": cure.sulphur_parts,
        "temperature_c": cure.temperature_c,
        "minutes": cure.minutes,
    })
}

/// The forms' sizes and the measured cures with what each makes (worked out
/// once).
pub(super) fn limits() -> Value {
    static LIMITS: OnceLock<Value> = OnceLock::new();
    LIMITS
        .get_or_init(|| {
            let (Ok(settings), Ok(options), Ok(defaults)) = (
                RubberWorksSettings::bundled(),
                chemistry::options(),
                chemistry::settings(),
            ) else {
                return Value::Null;
            };
            let size = &settings.rubber_works;
            let cures: Vec<Value> = options
                .into_iter()
                .filter_map(|c| {
                    let unit = rubber_unit(c).ok()?;
                    let mut v = cure_view(c);
                    v["grade"] = json!(unit.grade.code());
                    Some(v)
                })
                .collect();
            json!({
                "min_kg_per_day": size.min_grams_per_day as f64 / 1000.0,
                "max_kg_per_day": size.max_grams_per_day as f64 / 1000.0,
                "default_kg_per_day": size.default_grams_per_day as f64 / 1000.0,
                "default_cure": cure_view(defaults.default_cure),
                "cures": cures,
            })
        })
        .clone()
}

/// The port's crude rubber as the warehouse screen's order row reads it
/// (`port`: whether region `n` is where it is ordered).
pub(super) fn import_view(planet: &World, n: RegionNumber) -> Value {
    let Some(import) = planet.economy().rubber_import() else {
        return json!({"started": false});
    };
    let s = &import.settings;
    json!({
        "started": true,
        "port": n == s.port_region,
        "port_region": s.port_region,
        "crude_rubber_price_per_kg": s.crude_rubber_silver_per_kg,
        "crude_rubber_annual_cap_t": s.cap_kg_per_year / 1000.0,
        "crude_rubber_available_t": import.pool_kg / 1000.0,
        "crude_rubber_order_t_per_day": import.order_kg_per_day / 1000.0,
    })
}

/// The quote's POLY1e form.
pub(super) fn quote_extras(v: &mut Value, q: &WorksQuote) {
    if let Some(cure) = q.rubber {
        v["rubber_works"] = cure_view(cure);
    }
}

/// The last day's rubber rows.
pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(r) = w.last.as_ref().and_then(|last| last.rubber.as_ref()) else {
        return;
    };
    v["rubber"] = json!({
        "crude_kg": r.crude_kg,
        "sulphur_kg": r.sulphur_kg,
        "coal_t": r.coal_kg / 1000.0,
        "water_t": r.water_t,
        "loss_kg": r.loss_kg,
        "goods_kg": r.goods_kg,
        "ebonite_kg": r.ebonite_kg,
        "off_standard_kg": r.off_standard_kg,
        "combined_percent": r.combined_percent,
        "coefficient": r.coefficient,
        "materials_silver": r.materials_silver,
        "limit": r.limit.map(|l| l.code()),
    });
}

/// A rubber works' settings.
pub(super) fn state_extras(v: &mut Value, w: &Works) {
    if let Some(state) = &w.rubber {
        v["rubber_works"] = cure_view(state.cure);
    }
}

fn stage_view(c: &RubberComparison) -> Value {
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
                    "transit_days": e.transit_days,
                    "rubber": {"kg_per_day": e.grams_per_day as f64 / 1000.0},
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
    json!({
        "sites": sites,
        "unestimated_reason": c.unestimated.map(|u| u.code()),
    })
}

fn built_view(planet: &World, n: RegionNumber, id: u64) -> Result<Value, MineRefusal> {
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
    /// POLY1e 「見積もる」 for a rubber works. Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_rubber_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kg_per_day: f64,
        sulphur_parts: i64,
        temperature_c: i64,
        minutes: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let cure = cure_arg(sulphur_parts, temperature_c, minutes)?;
            let grams = grams_arg(kg_per_day)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_rubber_works(n, at, grams, cure)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// POLY1e 「建設する」 of a rubber works.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_rubber_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kg_per_day: f64,
        sulphur_parts: i64,
        temperature_c: i64,
        minutes: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let cure = cure_arg(sulphur_parts, temperature_c, minutes)?;
            let grams = grams_arg(kg_per_day)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_rubber_works(n, at, grams, cure)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// POLY1e: a rubber works' cure (from the next day).
    #[func]
    fn set_rubber_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        sulphur_parts: i64,
        temperature_c: i64,
        minutes: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let cure = cure_arg(sulphur_parts, temperature_c, minutes)?;
            self.mine_command(world, |planet| {
                planet
                    .set_rubber_works(n, id, cure)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// POLY1e: the port's daily crude rubber order, t (0 stops).
    #[func]
    fn set_rubber_order_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        feedstock: GString,
        tonnes_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            if feedstock != CRUDE_RUBBER
                || !(tonnes_per_day.is_finite() && (0.0..1e6).contains(&tonnes_per_day))
            {
                return Err(MineRefusal::Other(Refusal::from(err(
                    "invalid feedstock rate",
                ))));
            }
            self.mine_command(world, |planet| {
                planet
                    .set_rubber_order(n, tonnes_per_day * 1000.0)
                    .map_err(works_refusal)?;
                Ok(json!({
                    "region": n,
                    "feedstock": CRUDE_RUBBER,
                    "tonnes_per_day": tonnes_per_day,
                }))
            })
        })())
    }

    /// POLY1e 「ゴム製品（ゴム工場）」: the location comparison off the main
    /// thread (nothing changes between before and after research).
    #[func]
    fn start_compare_rubber_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet.compare_rubber_sites(n).map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "rubber_goods",
                    "unestimated": c.unestimated.is_some(),
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("rubber", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
