//! ELEC4S: the aluminium works and the alumina works for the screens
//! (docs/design/elec1-electrochemistry.md 「ELEC4 の画面の文言」): the build
//! form, the day's readings and the aluminium location comparison. ELEC4-5S:
//! the anode works and the fluoride works too. Numbers and codes only.
use super::works::{id_arg, position_arg, quote_view, region_arg, works_refusal, works_response};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_core::anode::params::params as anode_params;
use chemifacta_core::bayer::works::{self as bayer_works, Setting};
use chemifacta_core::electro::aluminium::works as alu;
use chemifacta_core::fluoride::params::params as fluoride_params;
use chemifacta_economy::regional::works::{
    self, AdvMake, AluminaSetting, AnodeSetting, FermState, FermWorksSettings, FluorideSetting,
    Works, WorksKind, WorksRefusal, WorksSettings,
};
use chemifacta_planet::{AluminiumComparison, PowerMode, RegionNumber, World};

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}

fn kind_arg(code: &GString) -> Result<WorksKind, MineRefusal> {
    match code.to_string().as_str() {
        "aluminium_works" => Ok(WorksKind::AluminiumWorks),
        "alumina_works" => Ok(WorksKind::AluminaWorks),
        _ => Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    }
}

/// The works' state; the digestion and washing are the alumina works' only.
fn state_arg(
    kind: WorksKind,
    digestion_celsius: i64,
    wash_stages: i64,
) -> Result<FermState, MineRefusal> {
    if kind == WorksKind::AluminiumWorks {
        return Ok(FermState::adv(AdvMake::Aluminium));
    }
    let bad = |_| code_refusal(WorksRefusal::InvalidFermWorks);
    let mut state = FermState::adv(AdvMake::Alumina);
    state.alumina = Some(AluminaSetting {
        digestion_celsius: u16::try_from(digestion_celsius).map_err(bad)?,
        wash_stages: u8::try_from(wash_stages).map_err(bad)?,
    });
    Ok(state)
}

/// ELEC4-5: the anode or fluoride works' state from its form: the make, the
/// paste's pitch (whole percent, anodes only) and the temperature (℃: the
/// anodes' baking, or the aluminium fluoride tubes; cryolite takes neither).
fn pot_state_arg(
    make: &GString,
    binder_percent: i64,
    celsius: i64,
) -> Result<(WorksKind, FermState), MineRefusal> {
    let bad = |_| code_refusal(WorksRefusal::InvalidFermWorks);
    let make = match make.to_string().as_str() {
        "anode_petroleum_coke" => AdvMake::AnodePetroleumCoke,
        "anode_oven_coke" => AdvMake::AnodeOvenCoke,
        "cryolite" => AdvMake::Cryolite,
        "aluminium_fluoride" => AdvMake::AluminiumFluoride,
        _ => return Err(code_refusal(WorksRefusal::InvalidFermWorks)),
    };
    let mut state = FermState::adv(make);
    match make {
        AdvMake::AnodePetroleumCoke | AdvMake::AnodeOvenCoke => {
            state.anode = Some(AnodeSetting {
                binder_percent: u8::try_from(binder_percent).map_err(bad)?,
                baking_celsius: u16::try_from(celsius).map_err(bad)?,
            });
        }
        AdvMake::AluminiumFluoride => {
            state.fluoride = Some(FluorideSetting {
                tube_celsius: u16::try_from(celsius).map_err(bad)?,
            });
        }
        _ => {}
    }
    Ok((make.kind(), state))
}

fn grams_arg(t_per_day: f64) -> Result<u64, MineRefusal> {
    if !(t_per_day.is_finite() && t_per_day > 0.0 && t_per_day < 1e9) {
        return Err(code_refusal(WorksRefusal::InvalidFermRate));
    }
    Ok((t_per_day * 1e6).round() as u64)
}

/// The sizes and the alumina circuit's range, for the forms.
pub(super) fn limits() -> Value {
    let (Ok(settings), Ok(standard)) = (FermWorksSettings::bundled(), Setting::standard()) else {
        return Value::Null;
    };
    let size = |kind| {
        settings.plant(kind).map(|p| {
            json!({
                "min": p.size.min_grams_per_day as f64 / 1e6,
                "max": p.size.max_grams_per_day as f64 / 1e6,
                "default": p.size.default_grams_per_day as f64 / 1e6,
            })
        })
    };
    // The range the model takes, found by asking it (whole degrees and stages).
    let celsius: Vec<i64> = (0..=400)
        .filter(|c| {
            Setting {
                digestion_k: f64::from(*c) + 273.15,
                ..standard
            }
            .check()
            .is_ok()
        })
        .map(i64::from)
        .collect();
    let stages = (1..=u8::MAX)
        .take_while(|s| {
            Setting {
                wash_stages: *s,
                ..standard
            }
            .check()
            .is_ok()
        })
        .last();
    let (Ok(anode), Ok(fluoride)) = (anode_params(), fluoride_params()) else {
        return Value::Null;
    };
    let celsius_of = |k: f64| (k - 273.15).round();
    json!({
        "aluminium_works": size(WorksKind::AluminiumWorks),
        "alumina_works": size(WorksKind::AluminaWorks),
        "anode_works": size(WorksKind::AnodeWorks),
        "fluoride_works": size(WorksKind::FluorideWorks),
        "binder_min_percent": (anode.validity.binder_min * 100.0).round(),
        "binder_max_percent": (anode.works.binder_max * 100.0).round(),
        "binder_default_percent": (anode.works.binder * 100.0).round(),
        "baking_min_c": celsius_of(anode.works.baking_min_k),
        "baking_max_c": celsius_of(anode.works.baking_max_k),
        "baking_default_c": celsius_of(anode.works.baking_k),
        "tube_min_c": celsius_of(fluoride.works.tube_min_k),
        "tube_max_c": celsius_of(fluoride.works.tube_max_k),
        "tube_default_c": celsius_of(fluoride.works.tube_k),
        "digestion_min_c": celsius.first(),
        "digestion_max_c": celsius.last(),
        "digestion_default_c": (standard.digestion_k - 273.15).round(),
        "wash_stages_max": stages,
        "wash_stages_default": standard.wash_stages,
    })
}

pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(last) = w.last.as_ref() else {
        return;
    };
    let Some(r) = last.ferm.as_ref() else {
        return;
    };
    let used = |code: &str| {
        r.used_kg.get(code).copied().unwrap_or(0.0) + r.own_kg.get(code).copied().unwrap_or(0.0)
    };
    let out = |item: &str| last.outputs_kg.get(item).copied().unwrap_or(0.0);
    match w.kind {
        WorksKind::AluminiumWorks => {
            v["aluminium"] = json!({
                "metal_t": out(works::ALUMINIUM) / 1000.0,
                "dc_kwh": r.electric_kwh,
                "alumina_t": used(alu::ALUMINA_CODE) / 1000.0,
                "anode_t": used(alu::CARBON_ANODE_CODE) / 1000.0,
                "fume_kg": r.released_kg.get("potroom-fume").copied().unwrap_or(0.0),
                "sludge_kg": r.released_kg.get(alu::SLUDGE_PORT).copied().unwrap_or(0.0),
            });
        }
        WorksKind::AluminaWorks => {
            v["alumina_day"] = json!({
                "alumina_t": out(works::ALUMINA) / 1000.0,
                "soda_t": used(bayer_works::SODA_CODE) / 1000.0,
                "red_mud_t": r.released_kg.get(bayer_works::MUD_PORT).copied().unwrap_or(0.0) / 1000.0,
            });
        }
        _ => {}
    }
}

pub(super) fn state_extras(v: &mut Value, w: &Works) {
    if matches!(w.kind, WorksKind::AnodeWorks | WorksKind::FluorideWorks) {
        let Some(state) = w.ferm.as_ref() else {
            return;
        };
        let limits = limits();
        v["pot_setting"] = json!({
            "make": state.adv.map(AdvMake::code),
            "binder_percent": state.anode.map_or(limits["binder_default_percent"].clone(), |s| json!(s.binder_percent)),
            "baking_c": state.anode.map_or(limits["baking_default_c"].clone(), |s| json!(s.baking_celsius)),
            "tube_c": state.fluoride.map_or(limits["tube_default_c"].clone(), |s| json!(s.tube_celsius)),
        });
        return;
    }
    if w.kind != WorksKind::AluminaWorks {
        return;
    }
    let Ok(standard) = Setting::standard() else {
        return;
    };
    let setting = w.ferm.as_ref().and_then(|state| state.alumina);
    v["alumina_setting"] = json!({
        "digestion_c": setting.map_or((standard.digestion_k - 273.15).round(), |s| f64::from(s.digestion_celsius)),
        "wash_stages": setting.map_or(standard.wash_stages, |s| s.wash_stages),
    });
}

fn built_view(planet: &World, n: RegionNumber, id: u64) -> Result<Value, MineRefusal> {
    let state = planet.region(n).map_err(crate::planet_view::refusal)?;
    let industry = state.industry();
    let settings = WorksSettings::bundled().map_err(err)?;
    let w = industry
        .works()
        .get(&id)
        .ok_or_else(|| code_refusal(WorksRefusal::InvalidFermWorks))?;
    Ok(json!({
        "region": n,
        "works": super::works::works_view(w, industry, state.region(), settings),
    }))
}

fn stage_view(c: &AluminiumComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({
                "candidate_id": s.site,
                "x_m": s.position.x_m,
                "z_m": s.position.z_m,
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
                json!({
                    "candidate_id": s.site,
                    "x_m": s.position.x_m,
                    "z_m": s.position.z_m,
                    "unestimated": false,
                    "total_cost_per_t": e.total_cost_per_t,
                    "costs": e.costs,
                    "iron_groups": {
                        "raw": group("merchants"),
                        "fuel": group("fuel"),
                        "waste": 0.0,
                        "transport": group("transport"),
                        "wages": group("wages"),
                        "upkeep": group("upkeep"),
                        "capital": group("capital"),
                    },
                    "transit_days": 0,
                    "aluminium": {
                        "metal_t_per_day": e.metal_t_per_day,
                        "dc_kwh_per_day": e.dc_mwh_per_t * e.metal_t_per_day * 1000.0,
                        // FIX8: kg a year beyond the city's merchants, by code (no text yet).
                        "own_kg_per_year": e.own_kg_per_year,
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
    json!({"sites": sites})
}

#[godot_api(secondary)]
impl EconomySession {
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_aluminium_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: GString,
        t_per_day: f64,
        digestion_celsius: i64,
        wash_stages: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let kind = kind_arg(&kind)?;
            let state = state_arg(kind, digestion_celsius, wash_stages)?;
            let grams = grams_arg(t_per_day)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_ferm_works(n, kind, at, grams, state)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_aluminium_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: GString,
        t_per_day: f64,
        digestion_celsius: i64,
        wash_stages: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let kind = kind_arg(&kind)?;
            let state = state_arg(kind, digestion_celsius, wash_stages)?;
            let grams = grams_arg(t_per_day)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_ferm_works(n, kind, at, grams, state)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// The alumina works' digestion and washing, from the next day.
    #[func]
    fn set_alumina_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        digestion_celsius: i64,
        wash_stages: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let state = state_arg(WorksKind::AluminaWorks, digestion_celsius, wash_stages)?;
            self.mine_command(world, |planet| {
                planet.set_ferm_works(n, id, state).map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_pot_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        make: GString,
        binder_percent: i64,
        celsius: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let (kind, state) = pot_state_arg(&make, binder_percent, celsius)?;
            let grams = grams_arg(t_per_day)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_ferm_works(n, kind, at, grams, state)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_pot_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        make: GString,
        binder_percent: i64,
        celsius: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let (kind, state) = pot_state_arg(&make, binder_percent, celsius)?;
            let grams = grams_arg(t_per_day)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_ferm_works(n, kind, at, grams, state)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// ELEC4-5: the anode or fluoride works' make and setting, from the next day.
    #[func]
    fn set_pot_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        make: GString,
        binder_percent: i64,
        celsius: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let (_, state) = pot_state_arg(&make, binder_percent, celsius)?;
            self.mine_command(world, |planet| {
                planet.set_ferm_works(n, id, state).map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// ELEC4-3's aluminium location comparison (`mode`: steam or water).
    #[func]
    fn start_compare_aluminium_in(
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
                    .compare_aluminium_sites(n, mode)
                    .map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "aluminium",
                    "power_mode": mode.code(),
                    "unestimated": c.unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("aluminium", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
