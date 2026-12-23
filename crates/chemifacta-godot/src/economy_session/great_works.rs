//! PH1b/PH1d: the entry points of the great works
//! (docs/design/ph1-phases.md, ph1d-screens.md). The screens word phases,
//! works, goods, the next thing to do and refusals by the keys returned here.
use super::*;
use crate::notebook_session::NotebookSession;
use crate::planet_view::{Refusal, refusal};
use chemifacta_core::material_sources::{
    FUEL_PAGE, FUELS, MaterialSources, Source, derive, material_pages, sources_of,
};
use chemifacta_core::routes::{
    Card, CardItem, RouteBook, RouteStep, StepProgress, band_keys, card_amount,
};
use chemifacta_planet::{GreatWorkDay, GreatWorkShipment, RegionNumber};
use chemifacta_research::route_study::{ResultRow, RouteStudies, route_studies};

const UG_PER_KG: f64 = 1e9;

fn kg(micrograms: u64) -> f64 {
    micrograms as f64 / UG_PER_KG
}

fn shipment_value(s: &GreatWorkShipment) -> Value {
    json!({"work": s.work, "item": s.item, "kg": kg(s.micrograms),
        "freight": s.freight_silver, "departure_day": s.departure_day,
        "arrival_day": s.arrival_day})
}

/// PH3c: what the research notebook says of the routes' steps.
fn studies(notebook: Option<&Gd<NotebookSession>>) -> RouteStudies {
    notebook.map_or_else(RouteStudies::default, |n| {
        route_studies(n.bind().recovery_notebook(), RouteBook::bundled())
    })
}

/// A step of a route as the screens word it.
fn step_value(step: &RouteStep) -> Value {
    json!({"key": step.key, "inputs": step.inputs, "outputs": step.outputs,
        "screen": step.screen, "tab": step.tab, "kind": step.facility.kind})
}

/// The states of a step, the least advanced first.
const STEP_STATES: [&str; 4] = ["untried", "bench", "pilot", "factory"];

/// PH3e/PH3f: a band of the recipe: item keys and written tonnes a day (null:
/// the name only). Estimates of the data, not the player's records.
fn card_value(card: &Card) -> Value {
    let items = |list: &[CardItem]| {
        list.iter()
            .map(|i| json!({"key": i.key, "amount": i.amount.map(card_amount)}))
            .collect::<Vec<_>>()
    };
    json!({"inputs": items(&card.inputs), "fuel": items(&card.fuel),
        "fuel_choice": card.fuel_choice,
        "targets": items(&card.targets), "byproducts": items(&card.byproducts)})
}

/// The catalog key of region `number`'s name.
fn region_key(planet: &World, number: RegionNumber) -> Option<String> {
    Some(planet.config().slot(number).ok()?.name_key.clone())
}

/// PH1d: the guidance card of the chosen work (null: none).
fn guidance(planet: &World, progress: &StepProgress) -> Result<Value, Refusal> {
    let Some(card) = planet.great_work_guidance(progress).map_err(refusal)? else {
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
            "default_route": s.default_route,
            "route_step": s.route_step.and_then(|k| RouteBook::bundled().step(k)).map(step_value),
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

/// One record's row of the table of conditions and results.
fn row_value(step: &str, row: &ResultRow) -> Value {
    json!({"step": step, "record": row.record.0, "temperature_k": row.temperature_k,
        "ratio": row.ratio, "yield_fraction": row.yield_fraction,
        "yield_per_kg": row.yield_per_kg, "purity": row.purity})
}

/// PH3c: the screen 「製法」: every good with its routes, the state of their
/// steps and the player's best records. Only the notebook and what the
/// facility screens show go out.
fn routes_view(planet: &World, studies: &RouteStudies) -> Result<Value, Refusal> {
    let book = RouteBook::bundled();
    let data = planet.great_work_data();
    let phase = planet.great_work_phase();
    let state = planet.great_works();
    let selected = state.and_then(|g| g.selected.as_deref());
    let done = |key: &str| state.is_some_and(|g| g.completed_day(key).is_some());
    // The goods of the great works, the chosen work's first, then by phase.
    let mut works: Vec<_> = data.works.iter().collect();
    works.sort_by_key(|w| (Some(w.key.as_str()) != selected, w.phase));
    let mut goods: Vec<(&str, Option<&str>)> = Vec::new();
    for work in &works {
        for good in &work.goods {
            // The great work a choice is kept for: one of this phase or an
            // earlier one, unfinished first.
            let open = (work.phase <= phase && !done(&work.key)).then_some(work.key.as_str());
            match goods.iter_mut().find(|(item, _)| *item == good.item) {
                Some((_, kept)) => *kept = kept.or(open),
                None => goods.push((&good.item, open)),
            }
        }
    }
    let great_goods = goods.len();
    for route in &book.routes {
        if !goods.iter().any(|(item, _)| *item == route.product) {
            goods.push((&route.product, None));
        }
    }
    let home = selected
        .and_then(|key| data.work(key))
        .map_or(chemifacta_planet::HOME_REGION, |w| w.region);
    // PH3i: the ways to get a good, the raw materials and the fuel.
    let written = MaterialSources::bundled();
    let derived = derive(book);
    let price = merchant_price_per_t(planet, home);
    let ways = |item: &str, own: bool| -> Vec<Value> {
        sources_of(book, written, &derived, item)
            .into_iter()
            // A good's own page already shows the facility that makes it.
            .filter(|source| !(own && matches!(source, Source::Make { .. })))
            .map(|source| source_value(planet, home, item, &source, price))
            .collect()
    };
    let mut listed = Vec::new();
    for (index, (item, work)) in goods.iter().enumerate() {
        let mut routes = Vec::new();
        for route in book.routes_of(item) {
            let chosen = work.and_then(|w| planet.great_work_route(w, item));
            let mut steps = Vec::new();
            let mut rows = Vec::new();
            let mut states = BTreeMap::new();
            for step in book.steps_of(route) {
                let study = studies.steps.get(&step.key);
                let facility = planet
                    .route_step_facility(&step.key, home)
                    .map_err(refusal)?;
                let working = facility.is_some_and(|f| f.working);
                let step_state = if working {
                    "factory"
                } else if study.is_some_and(|s| s.piloted) {
                    "pilot"
                } else if study.is_some_and(|s| s.experimented) {
                    "bench"
                } else {
                    "untried"
                };
                let mut value = step_value(step);
                value["state"] = json!(step_state);
                states.insert(
                    step.key.as_str(),
                    STEP_STATES
                        .iter()
                        .position(|s| *s == step_state)
                        .unwrap_or(0),
                );
                if let Some(f) = facility {
                    value["facility"] = json!({"code": f.facility, "region": f.region,
                        "x_m": f.position.x_m, "z_m": f.position.z_m});
                }
                steps.push(value);
                let best = study.and_then(|s| s.best.as_ref());
                rows.push(best.map_or_else(
                    || json!({"step": step.key}),
                    |row| row_value(&step.key, row),
                ));
                if let Some(f) = facility.filter(|f| f.working) {
                    rows.push(json!({"step": step.key, "factory": true,
                        "temperature_k": f.temperature_c.map(|c| f64::from(c) + 273.15),
                        "yield_per_kg": f.yield_per_kg}));
                }
            }
            // PH3f: a band for each facility, at the state of its least
            // advanced step (which its state box opens). A route without a
            // facility has one band, of its materials.
            let mut bands: Vec<Value> = book
                .bands(route)
                .iter()
                .enumerate()
                .map(|(index, band)| {
                    let (state, step) = band
                        .iter()
                        .map(|s| (states[s.key.as_str()], s.key.as_str()))
                        .min_by_key(|(state, _)| *state)
                        .unwrap_or_default();
                    // PH3g: a card for each raw material the facility takes
                    // (the first is the default one).
                    let cards: Vec<Value> =
                        book.cards(route, index).iter().map(card_value).collect();
                    json!({"steps": band_keys(band), "kind": band[0].facility.kind,
                        "state": STEP_STATES[state], "step": step,
                        "card": cards[0].clone(), "cards": cards})
                })
                .collect();
            if !route.available {
                let cards: Vec<Value> = book.cards(route, 0).iter().map(card_value).collect();
                bands.push(json!({"steps": [], "card": cards[0].clone(), "cards": cards}));
            }
            routes.push(json!({"key": route.key, "available": route.available,
                "unverified": route.unverified, "reactions": route.reactions,
                "chosen": chosen.is_some_and(|c| c.key == route.key),
                "steps": steps, "bands": bands, "rows": rows}));
        }
        listed.push(
            json!({"item": item, "work": work, "great_work": index < great_goods,
            "group": if index < great_goods { "great" } else { "other" },
            "routes": routes, "sources": ways(item, true)}),
        );
    }
    let goods_keys: Vec<&str> = goods.iter().map(|(item, _)| *item).collect();
    for item in material_pages(book) {
        if goods_keys.contains(&item.as_str()) {
            continue;
        }
        listed.push(json!({"item": item, "work": null, "great_work": false,
            "group": "material", "routes": [], "sources": ways(&item, false)}));
    }
    listed.push(json!({"item": FUEL_PAGE, "work": null, "great_work": false,
        "group": "material", "routes": [], "sources": [], "fuels": FUELS}));
    Ok(json!({"ok": true, "goods": listed}))
}

/// What the city's merchant asks for a tonne of sulfuric acid now (null: not sold).
fn merchant_price_per_t(planet: &World, region: RegionNumber) -> Option<f64> {
    let book = planet.merchant_prices(region).ok()?.market?;
    let lot = book
        .quote(chemifacta_economy::MerchantChemical::SulfuricAcid, 0.0)
        .ok()?;
    lot.silver_per_kg
        .is_finite()
        .then_some(lot.silver_per_kg * 1000.0)
}

/// The code of the merchant's price the works read for a good they buy
/// themselves (PH3i.1). Goods whose price comes from another table (the resin
/// works' own, the alizarin works') are said without a price.
fn auto_price_code(item: &str, works: &str) -> Option<&'static str> {
    match (item, works) {
        ("caustic_soda", "alumina_works") => Some("sodium_hydroxide"),
        ("hydrochloric_acid", "glue_works") => Some("hydrochloric_acid"),
        ("fluorspar", "fluoride_works") => Some("fluorspar"),
        ("aluminium_fluoride", "aluminium_works") => Some("aluminium_fluoride"),
        _ => None,
    }
}

/// A way to get a good as the screen words it (`price` is the merchant's now
/// for sulfuric acid).
fn source_value(
    planet: &World,
    home: RegionNumber,
    item: &str,
    source: &Source,
    price: Option<f64>,
) -> Value {
    match source {
        Source::Buy { chemical } => {
            json!({"kind": "buy", "chemical": chemical, "price_per_t": price, "by": "works"})
        }
        Source::Auto { works } => {
            let per_t = auto_price_code(item, works)
                .and_then(|code| planet.works_merchant_price_per_kg(home, code))
                .map(|per_kg| per_kg * 1000.0);
            json!({"kind": "auto", "works": works, "price_per_t": per_t})
        }
        other => serde_json::to_value(other).unwrap_or(Value::Null),
    }
}

/// The phase, the chosen work and every great work with its progress.
/// `progress`: the guidance card is filled in (null without it: the answers of
/// commands, after which the screens read again).
fn view(planet: &World, progress: Option<&StepProgress>) -> Result<Value, Refusal> {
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
        "guidance": progress.map_or(Ok(Value::Null), |p| guidance(planet, p))?,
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
            view(planet, None)
        }))
    }
    /// The great works (read only; before any choice too). The research
    /// notebook says what the player has tried (PH3c).
    #[func]
    fn great_works(
        &self,
        world: Gd<WorldSession>,
        notebook: Option<Gd<NotebookSession>>,
    ) -> VarDictionary {
        planet_response((|| {
            let progress = studies(notebook.as_ref()).progress();
            view(&self.assembled(&world)?, Some(&progress))
        })())
    }
    /// PH3c: the screen 「製法」 (read only).
    #[func]
    fn great_work_routes(
        &self,
        world: Gd<WorldSession>,
        notebook: Option<Gd<NotebookSession>>,
    ) -> VarDictionary {
        planet_response((|| {
            let studies = studies(notebook.as_ref());
            routes_view(&self.assembled(&world)?, &studies)
        })())
    }
    /// PH3c 「この製法で進める」.
    #[func]
    fn select_great_work_route(
        &mut self,
        world: Gd<WorldSession>,
        key: GString,
        item: GString,
        route: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        planet_response(self.planet_command(world, |planet| {
            planet
                .select_great_work_route(&key.to_string(), &item.to_string(), &route.to_string())
                .map_err(refusal)?;
            Ok(json!({"ok": true}))
        }))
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
            view(planet, None)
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
            view(planet, None)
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
            view(planet, None)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// PH3c: 「製法」 sends no condition or result the player has not recorded:
    /// with an empty notebook and nothing built, a row names its step only.
    #[test]
    fn an_empty_notebook_sends_no_condition_or_result() {
        let planet = World::new(
            chemifacta_planet::PlanetConfig::bundled().unwrap(),
            8141,
            chemifacta_economy::Economy::new(12).unwrap(),
        )
        .unwrap();
        let view = routes_view(&planet, &RouteStudies::default()).unwrap();
        let only = |value: &Value, keys: &[&str]| {
            for key in value.as_object().unwrap().keys() {
                assert!(keys.contains(&key.as_str()), "{key}: {value}");
            }
        };
        let goods = view["goods"].as_array().unwrap();
        assert!(goods.len() > 20);
        let mut rows = 0;
        for good in goods {
            only(
                good,
                &[
                    "item",
                    "work",
                    "great_work",
                    "group",
                    "routes",
                    "sources",
                    "fuels",
                ],
            );
            for route in good["routes"].as_array().unwrap() {
                only(
                    route,
                    &[
                        "key",
                        "available",
                        "unverified",
                        "reactions",
                        "chosen",
                        "steps",
                        "rows",
                        "bands",
                    ],
                );
                for band in route["bands"].as_array().unwrap() {
                    only(band, &["steps", "kind", "state", "step", "card", "cards"]);
                }
                for step in route["steps"].as_array().unwrap() {
                    only(
                        step,
                        &["key", "inputs", "outputs", "screen", "tab", "kind", "state"],
                    );
                    assert_eq!(step["state"], "untried", "{step}");
                }
                for row in route["rows"].as_array().unwrap() {
                    only(row, &["step"]);
                    rows += 1;
                }
            }
        }
        assert!(rows > 40);
    }
}
