//! POLY1c-3: the six resin works, the dairy supply's milk order and the three
//! location comparisons for the screens (docs/design/pet1-petroleum-polymers.md
//! 「POLY1c-3 の文言」). Numbers and codes only, as the other works'
//! (`works.rs`). The size of a wood distillery is asked in t a day, the others'
//! in kg a day (of the feed the works takes: methanol, middle oil, benzene, or of
//! the resin and the casein plastic it makes).
use std::sync::OnceLock;

use super::works::{
    id_arg, position_arg, quote_view, region_arg, works_refusal, works_response, works_view,
};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_core::resin::works::PhenolicMethod;
use chemifacta_economy::regional::works::{
    PhenolicSetting, ResinRecord, ResinState, ResinWorksSettings, Works, WorksKind, WorksQuote,
    WorksRefusal, WorksSettings,
};
use chemifacta_economy::{FeedBuyOutcome, MilkRegionView};
use chemifacta_planet::{RegionNumber, ResinComparison, World};

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}

/// The works' size in the unit its screen asks (`t` for the wood distillery,
/// `kg` for the rest) as whole grams a day.
fn grams_arg(kind: WorksKind, amount: f64) -> Result<u64, MineRefusal> {
    let per_unit = if kind == WorksKind::WoodDistillery {
        1e6
    } else {
        1e3
    };
    if !(amount.is_finite() && (0.0..1e9).contains(&amount)) {
        return Err(code_refusal(WorksRefusal::InvalidResinRate));
    }
    Ok((amount * per_unit).round() as u64)
}

fn kind_arg(kind: &GString) -> Result<WorksKind, MineRefusal> {
    WorksKind::from_code(&kind.to_string())
        .filter(|k| k.is_resin())
        .ok_or_else(|| code_refusal(WorksRefusal::InvalidResinWorks))
}

/// The phenolic resin works' setting from the screen (`resol` or
/// `novolak_hexa`, filled with wood flour or not); the other works have none.
fn state_arg(kind: WorksKind, method: &GString, filled: bool) -> Result<ResinState, MineRefusal> {
    if kind != WorksKind::PhenolicResinWorks {
        return Ok(ResinState { phenolic: None });
    }
    let method = PhenolicMethod::ALL
        .into_iter()
        .find(|m| *method == m.code())
        .ok_or_else(|| code_refusal(WorksRefusal::InvalidResinWorks))?;
    Ok(ResinState {
        phenolic: Some(PhenolicSetting { method, filled }),
    })
}

fn state_view(state: &ResinState) -> Value {
    match state.phenolic {
        Some(p) => json!({"method": p.method.code(), "filled": p.filled}),
        None => Value::Null,
    }
}

/// The forms' sizes (in each works' own unit) and the phenolic resin works'
/// methods, worked out once.
pub(super) fn limits() -> Value {
    static LIMITS: OnceLock<Value> = OnceLock::new();
    LIMITS
        .get_or_init(|| {
            let Ok(settings) = ResinWorksSettings::bundled() else {
                return Value::Null;
            };
            let mut works = serde_json::Map::new();
            for kind in WorksKind::RESIN {
                let Some(plant) = settings.plant(kind) else {
                    continue;
                };
                let per_unit = if kind == WorksKind::WoodDistillery {
                    1e6
                } else {
                    1e3
                };
                works.insert(
                    kind.code().to_owned(),
                    json!({
                        "unit": if kind == WorksKind::WoodDistillery { "t" } else { "kg" },
                        "min": plant.size.min_grams_per_day as f64 / per_unit,
                        "max": plant.size.max_grams_per_day as f64 / per_unit,
                        "default": plant.size.default_grams_per_day as f64 / per_unit,
                    }),
                );
            }
            json!({
                "works": works,
                "phenolic_methods": PhenolicMethod::ALL.map(|m| m.code()),
            })
        })
        .clone()
}

/// The quote's POLY1c form.
pub(super) fn quote_extras(v: &mut Value, q: &WorksQuote) {
    if let Some(state) = &q.resin {
        v["resin_works"] = state_view(state);
    }
}

fn record_view(r: &ResinRecord) -> Value {
    json!({
        "feed_kg": r.feed_kg,
        "used_kg": r.used_kg,
        "own_kg": r.own_kg,
        "coal_t": r.coal_kg / 1000.0,
        "water_t": r.water_t,
        "released_kg": r.released_kg,
        "reagent_silver": r.reagent_silver,
        "limit": r.limit.map(|l| l.code()),
    })
}

/// The last day's resin rows.
pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(r) = w.last.as_ref().and_then(|last| last.resin.as_ref()) else {
        return;
    };
    v["resin"] = record_view(r);
}

/// A resin works' settings.
pub(super) fn state_extras(v: &mut Value, w: &Works) {
    if let Some(state) = &w.resin {
        v["resin_works"] = state_view(state);
    }
}

pub(super) fn outcome_view(outcome: &Option<FeedBuyOutcome>) -> Value {
    match outcome {
        None => Value::Null,
        Some(FeedBuyOutcome::Bought {
            ordered_kg,
            bought_kg,
            spent_silver,
        }) => {
            json!({"kind": "bought", "ordered_kg": ordered_kg, "bought_kg": bought_kg, "spent_silver": spent_silver})
        }
        Some(FeedBuyOutcome::ShortSupply {
            ordered_kg,
            bought_kg,
            spent_silver,
        }) => {
            json!({"kind": "short_supply", "ordered_kg": ordered_kg, "bought_kg": bought_kg, "spent_silver": spent_silver})
        }
        Some(FeedBuyOutcome::InsufficientFunds { ordered_kg }) => {
            json!({"kind": "insufficient_funds", "ordered_kg": ordered_kg})
        }
    }
}

fn milk_json(view: &MilkRegionView) -> Value {
    json!({
        "available": true,
        "started": view.started,
        "climate_zone": view.climate_zone,
        "price_per_kg": view.price_silver_per_kg,
        "daily_cap_kg": view.daily_cap_kg,
        "available_today_kg": view.available_today_kg,
        "order_kg_per_day": view.order_kg_per_day,
        "last_buy": outcome_view(&view.last_buy),
    })
}

/// The region's dairy skim milk supply as the order panel reads it: its
/// price, the day's cap and what is left of it, the climate class and the
/// last buy.
pub(super) fn milk_view(planet: &World, n: RegionNumber) -> Value {
    let hint = planet.milk_profile(n).ok().map(|p| p.climate_zone);
    match planet
        .economy()
        .milk_supply_view(n, hint.as_deref())
        .ok()
        .flatten()
    {
        Some(view) => milk_json(&view),
        None => json!({"available": false}),
    }
}

pub(super) fn stage_view(c: &ResinComparison) -> Value {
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
                    "transit_days": 0,
                    "resin": {
                        "kg_per_day": e.grams_per_day as f64 / 1000.0,
                        "product_kg_per_day": e.product_kg_per_day,
                    },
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
    /// POLY1c-3 「見積もる」 for a resin works. Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_resin_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: GString,
        amount: f64,
        method: GString,
        filled: bool,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let kind = kind_arg(&kind)?;
            let state = state_arg(kind, &method, filled)?;
            let grams = grams_arg(kind, amount)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_resin_works(n, kind, at, grams, state)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// POLY1c-3 「建設する」 of a resin works.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_resin_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: GString,
        amount: f64,
        method: GString,
        filled: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let kind = kind_arg(&kind)?;
            let state = state_arg(kind, &method, filled)?;
            let grams = grams_arg(kind, amount)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_resin_works(n, kind, at, grams, state)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// POLY1c-3: a phenolic resin works' method and filling (from the next day).
    #[func]
    fn set_resin_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        method: GString,
        filled: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let state = state_arg(WorksKind::PhenolicResinWorks, &method, filled)?;
            let Some(setting) = state.phenolic else {
                return Err(code_refusal(WorksRefusal::InvalidResinWorks));
            };
            self.mine_command(world, |planet| {
                planet
                    .set_phenolic_resin_works(n, id, setting)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// POLY1c-3: a region's daily standing order of skim milk, kg (0 stops).
    #[func]
    fn set_milk_order_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kg_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            if !(kg_per_day.is_finite() && (0.0..1e9).contains(&kg_per_day)) {
                return Err(code_refusal(WorksRefusal::InvalidResinRate));
            }
            self.mine_command(world, |planet| {
                planet
                    .set_milk_order(n, kg_per_day)
                    .map_err(works_refusal)?;
                Ok(json!({"region": n, "kg_per_day": kg_per_day, "milk": milk_view(planet, n)}))
            })
        })())
    }

    /// POLY1c-3 「メタノール（木材乾留所）」「フェノール（合成）」「カゼイン樹脂の
    /// 製品」: a location comparison off the main thread (`route` is `methanol`,
    /// `phenol` or `casein`; nothing changes between before and after research).
    #[func]
    fn start_compare_resin_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        route: GString,
    ) -> VarDictionary {
        let route = route.to_string();
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            if !["methanol", "phenol", "casein"].contains(&route.as_str()) {
                return Err(err("resin route"));
            }
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = match route.as_str() {
                    "methanol" => planet.compare_wood_distillery_sites(n),
                    "phenol" => planet.compare_phenol_sites(n),
                    _ => planet.compare_casein_sites(n),
                }
                .map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": format!("resin_{route}"),
                    "unestimated": c.unestimated.is_some(),
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("resin", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
