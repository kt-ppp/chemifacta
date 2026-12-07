//! NUC1S: the radioactive-ore works for the screens
//! (docs/design/nuc1-nuclear.md 「核の画面の文言」): the day's record, the
//! safety settings, the floor contamination, the disposal sites and the
//! location comparison. Numbers and codes only. Activities are the totals the
//! screens name; no nuclide, count rate or composition crosses this boundary.
use super::works::{id_arg, region_arg, works_refusal, works_response};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_core::nuclear::dose::{Shield, ShieldMaterial};
use chemifacta_economy::regional::RegionalIndustry;
use chemifacta_economy::regional::works::{
    self, NucRecord, NucSafeguard, NucStation, Works, WorksRefusal, WorksSettings,
};
use chemifacta_planet::{NucEstimate, NucWorks, RegionNumber, World};

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}

fn record_view(r: &NucRecord) -> Value {
    json!({
        "feed_kg": r.feed_kg,
        "reagent_kg": r.reagent_kg.values().sum::<f64>(),
        "reagent_silver": r.reagent_silver,
        "residue_kg": r.residue_kg,
        "liquor_kg": r.liquor_kg,
        "gas_kg": r.gas_kg,
        "step_hours": r.step_hours,
        "feed_msv_per_h": r.feed_msv_per_h,
        "dose_msv": r.dose_msv,
        "dose_year_msv": r.dose_year_msv,
        "over_limit": r.over_limit,
        "radon_bq_per_m3": r.radon_bq_per_m3,
        "ventilation_per_hour": r.ventilation_per_hour,
        "needed": r.needed,
        "roster": r.roster,
        "floor_msv_per_h": r.floor_msv,
    })
}

pub(super) fn record_extras(v: &mut Value, w: &Works) {
    if let Some(r) = w.last.as_ref().and_then(|last| last.nuc.as_ref()) {
        v["nuc"] = record_view(r);
    }
}

pub(super) fn state_extras(v: &mut Value, w: &Works, industry: &RegionalIndustry) {
    let (Some(state), Ok(settings)) = (&w.nuc, WorksSettings::bundled()) else {
        return;
    };
    let nuc = &settings.nuc1;
    let station = |s: NucStation| {
        let shield = state.shield(s);
        let built = match s {
            NucStation::Feed => nuc.work.feed_distance_m,
            NucStation::Product => nuc.work.product_distance_m,
        };
        json!({
            "material": shield.map(|x| x.material.code()),
            "thickness_cm": shield.map_or(0.0, |x| x.thickness_cm),
            "distance_m": state.distance_m(s, &nuc.work),
            "distance_min_m": built,
        })
    };
    let staffing = state.staffing(w.crew_count, nuc);
    // The totals only: the floor's activity is one number, never by nuclide.
    let floor = industry
        .nuc_contamination()
        .ok()
        .and_then(|all| all.into_iter().find(|c| c.works == w.id))
        .map(|c| {
            json!({
                "x_m": c.position.x_m,
                "z_m": c.position.z_m,
                "kg": c.kg,
                "bq": c.bq.values().sum::<f64>(),
                "dose_msv_per_h": c.dose_msv_per_h,
                "first_day": c.first_day,
                "last_day": c.last_day,
            })
        });
    v["nuc_works"] = json!({
        "ventilation_per_hour": state.ventilation_per_hour,
        "ventilation_min": nuc.work.ventilation_min_per_hour,
        "ventilation_max": nuc.work.ventilation_max_per_hour,
        "feed": station(NucStation::Feed),
        "product": station(NucStation::Product),
        "distance_max_m": nuc.safety.distance_max_m,
        "shield_max_cm": nuc.safety.shield_max_cm,
        "needed": staffing.needed,
        "roster": staffing.roster,
        "roster_max": (staffing.needed as f64 * nuc.safety.roster_max_factor).floor(),
        "drip_tray": state.safety.drip_tray,
        "dust_enclosure": state.safety.dust_enclosure,
        "drip_tray_silver": nuc.safety.drip_tray_silver,
        "dust_enclosure_silver": nuc.safety.dust_enclosure_silver,
        "contamination": floor,
    });
}

/// The radioactive stores waiting in the warehouse and the sites they went to.
pub(super) fn stores_view(planet: &World, industry: &RegionalIndustry, n: RegionNumber) -> Value {
    let kg: f64 = [works::RADIOACTIVE_RESIDUE, works::RADIOACTIVE_LIQUOR]
        .iter()
        .map(|item| industry.works_item_kg(item).unwrap_or(0.0))
        .sum();
    let sites: Vec<Value> = planet
        .radioactive_sites(n)
        .unwrap_or_default()
        .iter()
        .map(|s| {
            json!({
                "x_m": s.position.x_m,
                "z_m": s.position.z_m,
                "kg": s.kg,
                "bq": s.bq.values().sum::<f64>(),
                "dose_msv_per_h": s.dose_msv_per_h,
                "radon_bq_per_s": s.radon_exhalation_bq_per_s,
                "warehouse_distance_m": s.warehouse_distance_m,
                "first_day": s.first_day,
                "last_day": s.last_day,
            })
        })
        .collect();
    json!({"kg": kg, "sites": sites})
}

fn station_arg(code: &GString) -> Result<NucStation, MineRefusal> {
    NucStation::from_code(&code.to_string())
        .ok_or_else(|| code_refusal(WorksRefusal::InvalidNucShield))
}

fn estimate_view(
    candidate: u64,
    x_m: u32,
    z_m: u32,
    works: NucWorks,
    at_city: bool,
    e: Option<&NucEstimate>,
) -> Value {
    let kind = match works {
        NucWorks::Uranium => "uranium_works",
        NucWorks::Monazite => "monazite_works",
        NucWorks::Radium => "radium_room",
    };
    let mut v = json!({
        "candidate_id": candidate,
        "x_m": x_m,
        "z_m": z_m,
        "works": kind,
        "at_city": at_city,
        "unestimated": e.is_none(),
    });
    // The design's band is 「原料 1 t あたり」; the estimate is per tonne of the
    // product, so it is divided by the feed a tonne of product takes.
    if let Some(e) = e.filter(|e| e.feed_kg_per_t > 0.0) {
        let per_feed_t = 1000.0 / e.feed_kg_per_t;
        let costs: serde_json::Map<String, Value> = e
            .costs
            .iter()
            .map(|(k, c)| (k.clone(), json!(c * per_feed_t)))
            .collect();
        v["total_cost_per_t"] = json!(e.total_cost_per_t * per_feed_t);
        v["costs"] = Value::Object(costs);
    } else {
        v["unestimated"] = json!(true);
    }
    v
}

#[godot_api(secondary)]
impl EconomySession {
    /// NUC1S 「放射線の安全」: the room's air changes an hour.
    #[func]
    fn set_nuc_ventilation_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        per_hour: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                planet
                    .set_nuc_ventilation(n, id, per_hour)
                    .map_err(works_refusal)?;
                Ok(json!({"region": n}))
            })
        })())
    }

    /// A station's shield; a thickness of 0 takes it away. Silver paid.
    #[func]
    fn set_nuc_shield_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        station: GString,
        material: GString,
        thickness_cm: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let station = station_arg(&station)?;
            let shield = if thickness_cm == 0.0 {
                None
            } else {
                Some(Shield {
                    material: ShieldMaterial::from_code(&material.to_string())
                        .ok_or_else(|| code_refusal(WorksRefusal::InvalidNucShield))?,
                    thickness_cm,
                })
            };
            self.mine_command(world, |planet| {
                let silver = planet
                    .set_nuc_shield(n, id, station, shield)
                    .map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    #[func]
    fn set_nuc_distance_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        station: GString,
        metres: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let station = station_arg(&station)?;
            self.mine_command(world, |planet| {
                planet
                    .set_nuc_distance(n, id, station, metres)
                    .map_err(works_refusal)?;
                Ok(json!({"region": n}))
            })
        })())
    }

    /// 「作業者の名簿 %d 人」: the people on the roster.
    #[func]
    fn set_nuc_roster_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        people: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let settings = WorksSettings::bundled().map_err(err)?;
            let bad = || code_refusal(WorksRefusal::InvalidNucRoster);
            self.mine_command(world, |planet| {
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let w = state.industry().works().get(&id).ok_or_else(bad)?;
                let needed = w
                    .nuc
                    .as_ref()
                    .ok_or_else(bad)?
                    .staffing(w.crew_count, &settings.nuc1)
                    .needed;
                if needed == 0 || people < 0 {
                    return Err(bad());
                }
                planet
                    .set_nuc_roster(n, id, people as f64 / needed as f64)
                    .map_err(works_refusal)?;
                Ok(json!({"region": n}))
            })
        })())
    }

    /// 「受け皿」「粉じんの囲い」. Silver paid.
    #[func]
    fn add_nuc_safeguard_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        safeguard: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let safeguard = NucSafeguard::from_code(&safeguard.to_string())
                .ok_or_else(|| code_refusal(WorksRefusal::InvalidNucSafeguard))?;
            self.mine_command(world, |planet| {
                let silver = planet
                    .add_nuc_safeguard(n, id, safeguard)
                    .map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    /// 「汚染を片づける」. Silver paid.
    #[func]
    fn clean_nuc_floor_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| -> Result<Value, MineRefusal> {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.clean_nuc_floor(n, id).map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    /// NUC1e's location comparison, for one works: every deposit's two
    /// placements (at the deposit, at the city), cheapest first.
    #[func]
    fn start_compare_nuc_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
    ) -> VarDictionary {
        let kind = kind.to_string();
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let wanted = match kind.as_str() {
                "uranium_works" => NucWorks::Uranium,
                "monazite_works" => NucWorks::Monazite,
                "radium_room" => NucWorks::Radium,
                _ => return Err(err("nuclear route")),
            };
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet.compare_nuc_sites(n).map_err(planet_error)?;
                let state = planet.region(n).map_err(planet_error)?;
                let city = state.industry().haul(state.region()).map_err(err)?.city;
                let mut sites = Vec::new();
                for s in c.sites.iter().filter(|s| s.works == wanted) {
                    let id = s.deposit * 2;
                    sites.push(estimate_view(
                        id,
                        s.position.x_m,
                        s.position.z_m,
                        s.works,
                        false,
                        s.at_deposit.as_ref(),
                    ));
                    sites.push(estimate_view(
                        id + 1,
                        city.x_m,
                        city.z_m,
                        s.works,
                        true,
                        s.at_city.as_ref(),
                    ));
                }
                sites.sort_by(|a, b| {
                    let cost = |v: &Value| v["total_cost_per_t"].as_f64().unwrap_or(f64::MAX);
                    cost(a).total_cmp(&cost(b))
                });
                let unestimated = sites.iter().all(|s| s["unestimated"] == json!(true));
                let stage = json!({"sites": sites});
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": format!("nuc_{kind}"),
                    "unestimated": unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("nuc", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
