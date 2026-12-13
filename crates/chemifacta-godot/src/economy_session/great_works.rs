//! PH1b: the entry points of the great works (docs/design/ph1-phases.md). The
//! screens come with PH1d; they word phases, works, goods and refusals by the
//! keys returned here.
use super::*;
use crate::planet_view::{Refusal, refusal};
use chemifacta_planet::GreatWorkShipment;

const UG_PER_KG: f64 = 1e9;

fn kg(micrograms: u64) -> f64 {
    micrograms as f64 / UG_PER_KG
}

fn shipment_value(s: &GreatWorkShipment) -> Value {
    json!({"work": s.work, "item": s.item, "kg": kg(s.micrograms),
        "freight": s.freight_silver, "departure_day": s.departure_day,
        "arrival_day": s.arrival_day})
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
                "reward": w.reward, "unlocked": w.unlocked, "selected": w.selected,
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
    }))
}

#[godot_api(secondary)]
impl EconomySession {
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
