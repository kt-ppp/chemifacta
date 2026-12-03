//! POLY1d-3: the four regenerated-cellulose works (pulp mill, carbon disulfide
//! works, viscose works, cuprammonium works), the carbon disulfide works'
//! safeguards (ACID2e) and the four location comparisons for the screens
//! (docs/design/pet1-petroleum-polymers.md 「POLY1d-3 の文言」). Numbers and
//! codes only, as the other works' (`works.rs`). The size of each works is
//! asked in kg a day, of the pulp, the carbon disulfide or the rayon it makes.
use std::sync::OnceLock;

use super::works::{
    id_arg, position_arg, quote_view, region_arg, works_refusal, works_response, works_view,
};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_core::cellulose::{Cs2Route, PulpMethod, works::ViscoseProduct};
use chemifacta_economy::regional::works::{
    CelluloseRecord, CelluloseWorksSettings, Cs2WorksInput, Cs2WorksState, CuprammoniumState,
    PulpMillState, ViscoseState, Works, WorksKind, WorksQuote, WorksRefusal, WorksSettings,
};
use chemifacta_planet::{
    CelluloseComparison, CelluloseShortage, CelluloseStudyRoute, RegionNumber, World,
};

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}

/// What the form sends of a works' setting (the fields of the works' own
/// kind only).
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Setting {
    /// Pulp mill: `sulfite` or `soda`; carbon disulfide works: `retort` or
    /// `electric`; viscose works: `rayon` or `cellophane`.
    method: String,
    /// Pulp mill: a dissolving pulp (not an unbleached one).
    dissolving: bool,
    /// Cuprammonium works: the extra recovery vats and the wash temperature.
    extra_recovery_vats: bool,
    wash_temp_c: u32,
    /// Carbon disulfide works: the safeguards built with it.
    water_seal_tank: bool,
    ventilation_isolation: bool,
    lightning_conductor: bool,
}

fn setting_arg(input: &GString) -> Result<Setting, MineRefusal> {
    serde_json::from_str(&input.to_string())
        .map_err(|_| code_refusal(WorksRefusal::InvalidCelluloseConditions))
}

fn kind_arg(kind: &GString) -> Result<WorksKind, MineRefusal> {
    WorksKind::from_code(&kind.to_string())
        .filter(|k| k.is_cellulose())
        .ok_or_else(|| code_refusal(WorksRefusal::InvalidCelluloseWorks))
}

fn grams_arg(kg_per_day: f64) -> Result<u64, MineRefusal> {
    if !(kg_per_day.is_finite() && (0.0..1e9).contains(&kg_per_day)) {
        return Err(code_refusal(WorksRefusal::InvalidCelluloseRate));
    }
    Ok((kg_per_day * 1000.0).round() as u64)
}

fn pulp_state(s: &Setting) -> Result<PulpMillState, MineRefusal> {
    let method = match s.method.as_str() {
        "sulfite" => PulpMethod::Sulfite,
        "soda" => PulpMethod::Soda,
        _ => return Err(code_refusal(WorksRefusal::InvalidCelluloseWorks)),
    };
    Ok(PulpMillState {
        method,
        dissolving: s.dissolving,
    })
}

fn cs2_route(s: &Setting) -> Result<Cs2Route, MineRefusal> {
    match s.method.as_str() {
        "retort" => Ok(Cs2Route::Retort),
        "electric" => Ok(Cs2Route::ElectricFurnace),
        _ => Err(code_refusal(WorksRefusal::InvalidCelluloseWorks)),
    }
}

fn viscose_state(s: &Setting) -> Result<ViscoseState, MineRefusal> {
    let product = match s.method.as_str() {
        "rayon" => ViscoseProduct::Rayon,
        "cellophane" => ViscoseProduct::Cellophane,
        _ => return Err(code_refusal(WorksRefusal::InvalidCelluloseWorks)),
    };
    Ok(ViscoseState { product })
}

fn cupra_state(s: &Setting) -> CuprammoniumState {
    CuprammoniumState {
        extra_recovery_vats: s.extra_recovery_vats,
        wash_temp_c: s.wash_temp_c,
    }
}

fn pulp_code(s: PulpMillState) -> Value {
    json!({
        "method": match s.method { PulpMethod::Sulfite => "sulfite", PulpMethod::Soda => "soda" },
        "dissolving": s.dissolving,
    })
}

fn route_code(r: Cs2Route) -> &'static str {
    match r {
        Cs2Route::Retort => "retort",
        Cs2Route::ElectricFurnace => "electric",
    }
}

fn product_code(p: ViscoseProduct) -> &'static str {
    match p {
        ViscoseProduct::Rayon => "rayon",
        ViscoseProduct::Cellophane => "cellophane",
    }
}

fn cs2_state_view(s: &Cs2WorksState) -> Value {
    let silver = CelluloseWorksSettings::bundled()
        .map(|c| c.cs2_safety.clone())
        .ok();
    json!({
        "route": route_code(s.route),
        "water_seal_tank": s.water_seal_tank,
        "ventilation_isolation": s.ventilation_isolation,
        "lightning_conductor": s.lightning_conductor,
        "water_seal_silver": silver.as_ref().map(|c| c.water_seal_tank_silver),
        "ventilation_silver": silver.as_ref().map(|c| c.ventilation_isolation_silver),
        "lightning_silver": silver.as_ref().map(|c| c.lightning_conductor_silver),
    })
}

/// The forms' sizes (kg a day) and the safeguards' prices, worked out once.
pub(super) fn limits() -> Value {
    static LIMITS: OnceLock<Value> = OnceLock::new();
    LIMITS
        .get_or_init(|| {
            let Ok(s) = CelluloseWorksSettings::bundled() else {
                return Value::Null;
            };
            let kg = |g: u64| g as f64 / 1000.0;
            let size = |p: &chemifacta_economy::regional::works::PlantSizeSettings| {
                json!({
                    "min": kg(p.min_grams_per_day),
                    "max": kg(p.max_grams_per_day),
                    "default": kg(p.default_grams_per_day),
                })
            };
            json!({
                "works": {
                    "pulp_mill": size(&s.pulp_mill.size()),
                    "carbon_disulfide_works": size(&s.cs2_works.size(Cs2Route::Retort)),
                    "carbon_disulfide_works_electric": size(&s.cs2_works.size(Cs2Route::ElectricFurnace)),
                    "viscose_works": size(&s.viscose_works.size()),
                    "cuprammonium_works": size(&s.cuprammonium_works.size(false)),
                    "cuprammonium_works_vats": size(&s.cuprammonium_works.size(true)),
                },
                "wash_temp_c": {"min": 15, "max": 90, "default": 45},
                "safeguard_silver": {
                    "water_seal_tank": s.cs2_safety.water_seal_tank_silver,
                    "ventilation_isolation": s.cs2_safety.ventilation_isolation_silver,
                    "lightning_conductor": s.cs2_safety.lightning_conductor_silver,
                },
                "methods": {
                    "pulp_mill": ["sulfite", "soda"],
                    "carbon_disulfide_works": ["retort", "electric"],
                    "viscose_works": ["rayon", "cellophane"],
                },
            })
        })
        .clone()
}

/// The quote's POLY1d form.
pub(super) fn quote_extras(v: &mut Value, q: &WorksQuote) {
    if let Some(s) = q.pulp_mill {
        v["pulp_mill"] = pulp_code(s);
    }
    if let Some(s) = q.cs2_works {
        v["cs2_works"] = json!({
            "route": route_code(s.route),
            "water_seal_tank": s.water_seal_tank,
            "ventilation_isolation": s.ventilation_isolation,
            "lightning_conductor": s.lightning_conductor,
        });
    }
    if let Some(s) = q.viscose {
        v["viscose"] = json!({"product": product_code(s.product)});
    }
    if let Some(s) = q.cuprammonium {
        v["cuprammonium"] = json!({
            "extra_recovery_vats": s.extra_recovery_vats,
            "wash_temp_c": s.wash_temp_c,
        });
    }
}

fn record_view(r: &CelluloseRecord) -> Value {
    json!({
        "feed_kg": r.feed_kg,
        "used_kg": r.used_kg,
        "own_kg": r.own_kg,
        "coal_t": r.coal_kg / 1000.0,
        "electric_kwh": r.electric_kwh,
        "water_t": r.water_t,
        "released_kg": r.released_kg,
        "reagent_silver": r.reagent_silver,
        "cu_recovery_percent": r.cu_recovery_fraction.map(|f| f * 100.0),
        "nh3_recovery_percent": r.nh3_recovery_fraction.map(|f| f * 100.0),
        "limit": r.limit.map(|l| l.code()),
    })
}

/// The last day's cellulose rows.
pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(r) = w.last.as_ref().and_then(|last| last.cellulose.as_ref()) else {
        return;
    };
    v["cellulose"] = record_view(r);
}

/// A cellulose works' settings and, for the carbon disulfide works, the
/// price of each safeguard it lacks.
pub(super) fn state_extras(v: &mut Value, w: &Works) {
    if let Some(s) = w.pulp_mill {
        v["pulp_mill"] = pulp_code(s);
    }
    if let Some(s) = &w.cs2_works {
        v["cs2_works"] = cs2_state_view(s);
    }
    if let Some(s) = w.viscose {
        v["viscose"] = json!({"product": product_code(s.product)});
    }
    if let Some(s) = w.cuprammonium {
        let vats_silver = CelluloseWorksSettings::bundled()
            .ok()
            .and_then(|c| c.cuprammonium_works.extra_vat_silver(w.grams_per_day).ok());
        v["cuprammonium"] = json!({
            "extra_recovery_vats": s.extra_recovery_vats,
            "wash_temp_c": s.wash_temp_c,
            "recovery_vats_silver": vats_silver,
        });
    }
    if w.kind.is_cellulose() {
        v["kg_per_day"] = json!(w.grams_per_day as f64 / 1000.0);
    }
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

fn study_route(code: &str) -> Option<CelluloseStudyRoute> {
    Some(match code {
        "viscose_sulfite" => CelluloseStudyRoute::ViscoseSulfite,
        "viscose_soda" => CelluloseStudyRoute::ViscoseSoda,
        "cuprammonium_plain" => CelluloseStudyRoute::Cuprammonium {
            extra_recovery_vats: false,
        },
        "cuprammonium_vats" => CelluloseStudyRoute::Cuprammonium {
            extra_recovery_vats: true,
        },
        _ => return None,
    })
}

fn stage_view(c: &CelluloseComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => {
                let (shortage, water_t) = match s.shortage {
                    Some(CelluloseShortage::RiverWater { need_t_per_day }) => {
                        ("water", need_t_per_day)
                    }
                    Some(CelluloseShortage::Road) => ("road", 0.0),
                    Some(CelluloseShortage::NoPlace) => ("no_place", 0.0),
                    None => ("", 0.0),
                };
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "unestimated": true,
                    "shortage": shortage,
                    "water_t_per_day": water_t,
                })
            }
            Some(e) => {
                let group = |prefixes: &[&str]| -> f64 {
                    e.costs
                        .iter()
                        .filter(|(k, _)| prefixes.contains(&k.split(':').next().unwrap_or("")))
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
                    // The chart's rows: the works' power is counted with its
                    // fuel, the water's treatment is its own row.
                    "iron_groups": {
                        "raw": group(&["raw"]),
                        "fuel": group(&["fuel", "power"]),
                        "water_treatment": group(&["water_treatment"]),
                        "transport": group(&["transport"]),
                        "wages": group(&["wages"]),
                        "upkeep": group(&["upkeep"]),
                        "capital": group(&["capital"]),
                    },
                    "transit_days": 0,
                    "cellulose": {
                        "kg_per_day": e.grams_per_day as f64 / 1000.0,
                        "product_kg_per_day": e.rayon_kg_per_day,
                        "water_t_per_day": e.water_t_per_day,
                        "uses_water_wheel": e.uses_water_wheel,
                        "cs2_route": e.cs2_route.map(route_code),
                        "wood_broadleaf": e.wood_broadleaf,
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

#[godot_api(secondary)]
impl EconomySession {
    /// POLY1d-3 「見積もる」 for a cellulose works. Read only. `setting_json`
    /// holds the form's setting (`method`, `dissolving`, the cuprammonium
    /// works' `extra_recovery_vats` and `wash_temp_c`, the safeguards).
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_cellulose_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: GString,
        kg_per_day: f64,
        setting_json: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let kind = kind_arg(&kind)?;
            let s = setting_arg(&setting_json)?;
            let grams = grams_arg(kg_per_day)?;
            let planet = self.assembled(&world)?;
            let quote = match kind {
                WorksKind::PulpMill => planet.quote_pulp_mill(n, at, grams, pulp_state(&s)?),
                WorksKind::CarbonDisulfideWorks => planet.quote_cs2_works(
                    n,
                    at,
                    grams,
                    Cs2WorksInput {
                        route: cs2_route(&s)?,
                        water_seal_tank: s.water_seal_tank,
                        ventilation_isolation: s.ventilation_isolation,
                        lightning_conductor: s.lightning_conductor,
                    },
                ),
                WorksKind::ViscoseWorks => {
                    planet.quote_viscose_works(n, at, grams, viscose_state(&s)?)
                }
                _ => planet.quote_cuprammonium_works(n, at, grams, cupra_state(&s)),
            }
            .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// POLY1d-3 「建設する」 of a cellulose works.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_cellulose_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: GString,
        kg_per_day: f64,
        setting_json: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let kind = kind_arg(&kind)?;
            let s = setting_arg(&setting_json)?;
            let grams = grams_arg(kg_per_day)?;
            self.mine_command(world, |planet| {
                let id = match kind {
                    WorksKind::PulpMill => planet.build_pulp_mill(n, at, grams, pulp_state(&s)?),
                    WorksKind::CarbonDisulfideWorks => planet.build_cs2_works(
                        n,
                        at,
                        grams,
                        Cs2WorksInput {
                            route: cs2_route(&s)?,
                            water_seal_tank: s.water_seal_tank,
                            ventilation_isolation: s.ventilation_isolation,
                            lightning_conductor: s.lightning_conductor,
                        },
                    ),
                    WorksKind::ViscoseWorks => {
                        planet.build_viscose_works(n, at, grams, viscose_state(&s)?)
                    }
                    _ => planet.build_cuprammonium_works(n, at, grams, cupra_state(&s)),
                }
                .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// POLY1d-3: a built works' setting (from the next day): the pulp mill's
    /// method and pulp, the viscose works' product, the cuprammonium works'
    /// wash temperature.
    #[func]
    fn set_cellulose_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        setting_json: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let s = setting_arg(&setting_json)?;
            self.mine_command(world, |planet| {
                let kind = planet
                    .region(n)
                    .map_err(crate::planet_view::refusal)?
                    .industry()
                    .works()
                    .get(&id)
                    .map(|w| w.kind)
                    .ok_or_else(|| code_refusal(WorksRefusal::InvalidCelluloseWorks))?;
                match kind {
                    WorksKind::PulpMill => planet.set_pulp_mill(n, id, pulp_state(&s)?),
                    WorksKind::ViscoseWorks => planet.set_viscose_works(n, id, viscose_state(&s)?),
                    WorksKind::CuprammoniumWorks => {
                        planet.set_cuprammonium_works(n, id, s.wash_temp_c)
                    }
                    _ => return Err(code_refusal(WorksRefusal::InvalidCelluloseWorks)),
                }
                .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// POLY1d-3 ACID2e 「水封の貯蔵槽」「換気と火気の隔離」「避雷針」 on a
    /// built carbon disulfide works (`which`: `water_seal_tank`,
    /// `ventilation_isolation`, `lightning_conductor`) and 「回収の槽を足す」
    /// on a cuprammonium works (`recovery_vats`). Returns the silver paid.
    #[func]
    fn add_cellulose_safeguard_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        which: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let which = which.to_string();
            self.mine_command(world, |planet| {
                let silver = match which.as_str() {
                    "water_seal_tank" => planet.add_cs2_water_seal(n, id),
                    "ventilation_isolation" => planet.add_cs2_ventilation(n, id),
                    "lightning_conductor" => planet.add_cs2_lightning(n, id),
                    "recovery_vats" => planet.add_cuprammonium_recovery_vats(n, id),
                    _ => {
                        return Err(code_refusal(WorksRefusal::InvalidCelluloseSafeguard));
                    }
                }
                .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// POLY1d-3 「レーヨン（ビスコース・亜硫酸法）」 and the other three
    /// location comparisons off the main thread (`route` is
    /// `viscose_sulfite`, `viscose_soda`, `cuprammonium_plain` or
    /// `cuprammonium_vats`; nothing changes between before and after).
    #[func]
    fn start_compare_cellulose_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        route: GString,
    ) -> VarDictionary {
        let route = route.to_string();
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let study = study_route(&route).ok_or_else(|| err("cellulose route"))?;
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet
                    .compare_cellulose_sites(n, study)
                    .map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": format!("cellulose_{route}"),
                    "unestimated": c.unestimated.is_some(),
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("cellulose", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
