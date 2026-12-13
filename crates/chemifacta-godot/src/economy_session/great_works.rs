//! PH1b/PH1d: the entry points of the great works
//! (docs/design/ph1-phases.md, ph1d-screens.md). The screens word phases,
//! works, goods, the next thing to do and refusals by the keys returned here.
use super::*;
use crate::planet_view::{Refusal, refusal};
use chemifacta_planet::{GreatWorkDay, GreatWorkShipment};

const UG_PER_KG: f64 = 1e9;

fn kg(micrograms: u64) -> f64 {
    micrograms as f64 / UG_PER_KG
}

fn shipment_value(s: &GreatWorkShipment) -> Value {
    json!({"work": s.work, "item": s.item, "kg": kg(s.micrograms),
        "freight": s.freight_silver, "departure_day": s.departure_day,
        "arrival_day": s.arrival_day})
}

/// The catalog key of region `number`'s name.
fn region_key(planet: &World, number: chemifacta_planet::RegionNumber) -> Option<String> {
    Some(planet.config().slot(number).ok()?.name_key.clone())
}

/// PH1d: the guidance card of the chosen work (null: none).
fn guidance(planet: &World) -> Result<Value, Refusal> {
    let Some(card) = planet.great_work_guidance().map_err(refusal)? else {
        return Ok(Value::Null);
    };
    let goods: Vec<Value> = card
        .goods
        .iter()
        .map(|g| json!({"item": g.item, "kg_per_day": g.kg_per_day, "days_left": g.days_left}))
        .collect();
    let step = card.step.map_or(Value::Null, |s| {
        json!({"code": s.code.code(), "item": s.item, "facility": s.facility,
            "resource": s.resource, "region": s.region,
            "need": s.need, "supplier": s.supplier.map(|(code, _)| code),
            "supplier_build": s.supplier.map(|(_, build)| build),
            "hardness_mg_l": s.hardness_mg_l,
            "from_key": region_key(planet, s.region),
            "to": s.to, "to_key": s.to.and_then(|n| region_key(planet, n)),
            "x_m": s.position.map(|p| p.x_m), "z_m": s.position.map(|p| p.z_m)})
    });
    Ok(json!({"work": card.work, "goods": goods, "step": step, "surplus": card.surplus}))
}

/// What the day did for the great works (None: nothing), for the notices and
/// the card of the next phase.
pub(super) fn day_value(day: &GreatWorkDay) -> Option<Value> {
    if day.arrived.is_empty()
        && day.completed.is_empty()
        && day.phase.is_none()
        && day.rejected.is_empty()
    {
        return None;
    }
    let completed: Vec<Value> = day
        .completed
        .iter()
        .map(|key| {
            // PH2b: the notice names what was paid last, the rest of the reward.
            let reward = day
                .payments
                .iter()
                .find(|p| p.completion && &p.work == key)
                .map_or(0, |p| p.silver);
            json!({"key": key, "reward": reward})
        })
        .collect();
    let installments: Vec<Value> = day
        .payments
        .iter()
        .filter(|p| !p.completion)
        .map(|p| json!({"work": p.work, "silver": p.silver}))
        .collect();
    let rejected: Vec<Value> = day
        .rejected
        .iter()
        .map(|(work, item, min)| json!({"work": work, "item": item, "min_fraction": min}))
        .collect();
    Some(json!({
        "arrived": day.arrived.iter().map(shipment_value).collect::<Vec<_>>(),
        "installments": installments,
        "completed": completed,
        "phase": day.phase,
        "rejected": rejected,
    }))
}

/// The phase, the chosen work and every great work with its progress.
fn view(planet: &World) -> Result<Value, Refusal> {
    let works: Vec<Value> = planet
        .great_work_statuses()
        .map_err(refusal)?
        .iter()
        .map(|w| {
            let goods: Vec<Value> = w
                .goods
                .iter()
                .map(|g| {
                    json!({"item": g.item, "required_kg": kg(g.required_ug),
                        "delivered_kg": kg(g.delivered_ug),
                        "in_transit_kg": kg(g.in_transit_ug),
                        "held_kg": kg(g.stock.held_ug),
                        "passing_kg": kg(g.stock.passing_ug),
                        "best_fraction": g.stock.best_fraction,
                        "min_fraction": g.min_fraction})
                })
                .collect();
            json!({"key": w.key, "phase": w.phase, "region": w.region,
                "reward": w.reward, "paid": w.paid, "unlocked": w.unlocked, "selected": w.selected,
                "city_open": w.city_open, "completed_day": w.completed_day,
                "goods": goods})
        })
        .collect();
    Ok(json!({
        "ok": true,
        "phase": planet.great_work_phase(),
        "selected": planet.great_works().and_then(|g| g.selected.clone()),
        "daily": planet.great_works().is_some_and(|g| g.daily),
        "works": works,
        "phases": planet.great_work_data().phases.iter().map(|p| {
            json!({"number": p.number, "survey_regions": p.survey_regions,
                "researcher_limit": p.researcher_limit,
                "order_multiplier": p.order_multiplier})
        }).collect::<Vec<_>>(),
        "guidance": guidance(planet)?,
        "region_name_keys": planet.config().slots.iter()
            .map(|s| (s.number.to_string(), json!(s.name_key)))
            .collect::<serde_json::Map<_, _>>(),
    }))
}

/// The phase and how far the chosen work is, from the planet's own state (no
/// region is assembled): the top bar's badge and the building on the map.
fn summary(planet: Option<&World>) -> Value {
    let phase = planet.map_or(1, World::great_work_phase);
    let mut value = json!({"ok": true, "phase": phase, "selected": null});
    let Some(planet) = planet else {
        return value;
    };
    value["today"] = json!(planet.today());
    let Some(state) = planet.great_works() else {
        return value;
    };
    let Some(work) = state
        .selected
        .as_deref()
        .and_then(|key| planet.great_work_data().work(key))
    else {
        return value;
    };
    let completed = state.completed_day(&work.key);
    let shares: Vec<f64> = work
        .goods
        .iter()
        .map(|g| {
            let delivered = state.delivered_ug(&work.key, &g.item) as f64;
            (delivered / g.required_ug().max(1) as f64).min(1.0)
        })
        .collect();
    value["selected"] = json!(work.key);
    value["region"] = json!(work.region);
    value["completed_day"] = json!(completed);
    value["progress"] = json!(if completed.is_some() {
        1.0
    } else {
        shares.iter().sum::<f64>() / shares.len().max(1) as f64
    });
    value
}

#[godot_api(secondary)]
impl EconomySession {
    #[func]
    fn great_work_summary(&self) -> VarDictionary {
        planet_response(Ok(summary(self.planet.as_ref())))
    }
    /// PH1c: a new game turns on what the phases open in the society (the
    /// regions a survey party may go to, the institute's researchers, the
    /// size of special orders). Never called for a loaded game.
    #[func]
    fn start_society_limits(&mut self, world: Gd<WorldSession>) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            planet.start_society_limits().map_err(refusal)?;
            view(planet)
        }))
    }
    /// The great works (read only; before any choice too).
    #[func]
    fn great_works(&self, world: Gd<WorldSession>) -> VarDictionary {
        planet_response((|| view(&self.assembled(&world)?))())
    }
    #[func]
    fn select_great_work(&mut self, world: Gd<WorldSession>, key: GString) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            planet
                .select_great_work(&key.to_string())
                .map_err(refusal)?;
            view(planet)
        }))
    }
    /// 「毎日、倉庫にある分を送る」 for the chosen great work.
    #[func]
    fn set_great_work_daily(&mut self, world: Gd<WorldSession>, on: bool) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            planet.set_great_work_daily(on).map_err(refusal)?;
            view(planet)
        }))
    }
    /// What delivering up to `kg` would send today (read only).
    #[func]
    fn quote_great_work_delivery(
        &self,
        world: Gd<WorldSession>,
        key: GString,
        item: GString,
        kg: f64,
    ) -> VarDictionary {
        planet_response((|| {
            let shipment = self
                .assembled(&world)?
                .quote_great_work_delivery(&key.to_string(), &item.to_string(), kg)
                .map_err(refusal)?;
            let mut value = shipment_value(&shipment);
            value["ok"] = json!(true);
            Ok(value)
        })())
    }
    /// Test only (as the other `fixture_` entry points): the goods great work
    /// `key` asks for, as JSON `[{"item", "kg", "min_fraction"}]`, so a screen
    /// test can complete one in a few days. Not saved (the data is bundled).
    #[func]
    fn fixture_great_work_goods(
        &mut self,
        world: Gd<WorldSession>,
        key: GString,
        goods: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            let goods = serde_json::from_str(&goods.to_string()).map_err(|e| e.to_string())?;
            let mut data = planet.great_work_data().clone();
            data.works
                .iter_mut()
                .find(|w| w.key == key.to_string())
                .ok_or_else(|| {
                    Refusal::Player(crate::translation::source("RUST_COMMON_ERROR_INPUT").into())
                })?
                .goods = goods;
            planet.set_great_work_data(data).map_err(refusal)?;
            view(planet)
        }))
    }
    #[func]
    fn deliver_great_work(
        &mut self,
        world: Gd<WorldSession>,
        key: GString,
        item: GString,
        kg: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            let shipment = planet
                .deliver_great_work(&key.to_string(), &item.to_string(), kg)
                .map_err(refusal)?;
            Ok(shipment_value(&shipment))
        }))
    }
}
