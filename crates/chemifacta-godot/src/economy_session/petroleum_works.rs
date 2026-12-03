//! PET1d: the refinery, the shale retort works and their location
//! comparisons for the screens (docs/design/pet1d-refinery.md 「画面」).
//! Numbers and codes only, as the other works' (`works.rs`). A well and its
//! tank share an id; the screens name them by the well's position.
use super::works::{
    id_arg, position_arg, quote_view, region_arg, works_refusal, works_response, works_view,
};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_economy::regional::RegionalIndustry;
use chemifacta_economy::regional::works::{
    self, CrudeSource, Cut, PetroleumWorksSettings, RefineryInput, ShaleRetortInput, Works,
    WorksQuote, WorksRefusal, WorksSettings,
};
use chemifacta_planet::{PetroleumComparison, PetroleumStudy, RegionNumber, World};
use chemifacta_world::BedKind;

fn code_refusal(r: WorksRefusal) -> MineRefusal {
    MineRefusal::Code(json!({"code": r.code()}))
}

fn grams_arg(t_per_day: f64, refused: WorksRefusal) -> Result<u64, MineRefusal> {
    if !(t_per_day.is_finite() && (0.0..1e9).contains(&t_per_day)) {
        return Err(code_refusal(refused));
    }
    Ok((t_per_day * 1e6).round() as u64)
}

/// The refinery form: `source` `tank` (with the well's id) or `retort_oil`,
/// and `cuts` as comma-separated cut codes.
#[allow(clippy::too_many_arguments)] // The form's inputs.
fn refinery_arg(
    source: &GString,
    tank: i64,
    cuts: &GString,
    blend_percent: i64,
    burn_naphtha: bool,
    press_wax: bool,
    recover_acid: bool,
    cracking: bool,
) -> Result<RefineryInput, MineRefusal> {
    let refuse = || code_refusal(WorksRefusal::InvalidRefinery);
    let source = match source.to_string().as_str() {
        "retort_oil" => CrudeSource::RetortOil,
        "tank" => CrudeSource::Tank(u64::try_from(tank).map_err(|_| refuse())?),
        item => {
            let (origin, family) = works::crude_item_parts(item).ok_or_else(refuse)?;
            CrudeSource::Stored { origin, family }
        }
    };
    let cuts = cuts
        .to_string()
        .split(',')
        .filter(|c| !c.is_empty())
        .map(|c| Cut::parse(c).ok_or_else(refuse))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RefineryInput {
        source,
        cuts,
        naphtha_blend_percent: u32::try_from(blend_percent).map_err(|_| refuse())?,
        burn_naphtha,
        press_wax,
        recover_acid,
        cracking,
    })
}

fn rock_arg(rock: &GString) -> Result<ShaleRetortInput, MineRefusal> {
    let rock = match rock.to_string().as_str() {
        "oil_shale" => BedKind::OilShale,
        "cannel_coal" => BedKind::CannelCoal,
        _ => return Err(code_refusal(WorksRefusal::InvalidRetortWorks)),
    };
    Ok(ShaleRetortInput { rock })
}

fn rock_code(rock: BedKind) -> &'static str {
    match rock {
        BedKind::OilShale => "oil_shale",
        BedKind::CannelCoal => "cannel_coal",
    }
}

fn refinery_view(input: &RefineryInput) -> Value {
    let (source, tank) = match input.source {
        CrudeSource::Tank(id) => ("tank", Some(id)),
        CrudeSource::RetortOil => ("retort_oil", None),
        // A form's input always names an item of the table.
        CrudeSource::Stored { origin, family } => (
            works::crude_item(origin, family).unwrap_or("retort_oil"),
            None,
        ),
    };
    json!({
        "source": source,
        "tank": tank,
        "cuts": input.cuts.iter().map(|c| c.code()).collect::<Vec<_>>(),
        "naphtha_blend_percent": input.naphtha_blend_percent,
        "burn_naphtha": input.burn_naphtha,
        "press_wax": input.press_wax,
        "recover_acid": input.recover_acid,
        "cracking": input.cracking,
    })
}

/// The quote's PET1d forms.
pub(super) fn quote_extras(v: &mut Value, q: &WorksQuote) {
    if let Some(input) = &q.refinery {
        v["refinery"] = refinery_view(input);
    }
    if let Some(input) = &q.shale_retort {
        v["shale_retort"] = json!({"rock": rock_code(input.rock)});
    }
}

/// The last day's PET1d rows.
pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(last) = &w.last else {
        return;
    };
    if let Some(r) = &last.refinery {
        v["refinery"] = json!({
            "crude_t": r.crude_kg / 1000.0,
            "lamp_oil_kg": r.lamp_oil_kg,
            "burning_point_c": r.burning_point_k.map(|k| k - 273.15),
            "lamp_passes": r.lamp_passes,
            "wax_kg": r.wax_kg,
            "naphtha_kg": r.naphtha_kg,
            "heavy_kg": r.heavy_kg,
            "coke_kg": r.coke_kg,
            "acid_kg": r.acid_kg,
            "caustic_kg": r.caustic_kg,
            "soda_ash_kg": r.soda_ash_kg,
            "quicklime_kg": r.quicklime_kg,
            "sludge_kg": r.sludge_kg,
            "recovered_acid_kg": r.recovered_acid_kg,
            "recovered_acid_percent": r.recovered_acid_fraction * 100.0,
            "spent_soda_kg": r.spent_soda_kg,
            "own_fuel_t": r.own_fuel_kg / 1000.0,
            "off_spec_burnt_kg": r.off_spec_burnt_kg,
            "cracked": r.cracked,
            "no_cracking_record": r.no_cracking_record,
            "cracked_gas_burnt_kg": r.cracked_gas_burnt_kg,
            "cracked_gas_flared_kg": r.cracked_gas_flared_kg,
            "coal_t": r.coal_kg / 1000.0,
            "chiller_coal_t": r.chiller_coal_kg / 1000.0,
            "water_t": r.water_t,
            "limit": r.limit.map(|l| l.code()),
        });
    }
    if let Some(r) = &last.shale_retort {
        v["shale_retort"] = json!({
            "rock_t": r.rock_kg / 1000.0,
            "oil_kg": r.oil_kg,
            "liquor_kg": r.liquor_kg,
            "spent_t": r.spent_kg / 1000.0,
            "gas_burnt_kg": r.gas_burnt_kg,
            "gas_flared_kg": r.gas_flared_kg,
            "coal_t": r.coal_kg / 1000.0,
            "water_t": r.water_t,
            "limit": r.limit.map(|l| l.code()),
        });
    }
}

/// A built works' PET1d settings; a refinery also reads the strength of
/// the region's acid (「倉庫の硫酸の濃さ」), whether it runs or waits.
pub(super) fn state_extras(v: &mut Value, w: &Works, industry: &RegionalIndustry) {
    if let Some(st) = &w.refinery {
        let mut rv = refinery_view(&st.input);
        let ex = works::ExplosivesSettings::bundled().ok();
        rv["bund"] = json!(st.bund);
        rv["lightning_conductor"] = json!(st.lightning_conductor);
        rv["bund_silver"] = json!(ex.as_ref().map_or(0, |s| s.refinery_safeguards.bund_silver));
        rv["lightning_silver"] = json!(
            ex.as_ref()
                .map_or(0, |s| s.refinery_safeguards.lightning_conductor_silver)
        );
        v["refinery_works"] = rv;
        v["wash_acid_percent"] = json!(
            industry
                .strongest_acid_fraction()
                .ok()
                .flatten()
                .map(|f| f * 100.0)
        );
    }
    if let Some(st) = &w.shale_retort {
        v["shale_retort_works"] = json!({"rock": rock_code(st.input.rock)});
    }
}

/// The forms' limits.
pub(super) fn limits() -> Value {
    let Ok(s) = PetroleumWorksSettings::bundled() else {
        return Value::Null;
    };
    let size = |p: &works::PlantSizeSettings| {
        json!({
            "min_t": p.min_grams_per_day as f64 / 1e6,
            "max_t": p.max_grams_per_day as f64 / 1e6,
            "default_t": p.default_grams_per_day as f64 / 1e6,
        })
    };
    json!({
        "refinery": size(&s.refinery),
        "shale_retort": size(&s.shale_retort),
        "cuts": ["naphtha", "kerosene", "middle", "heavy"],
        "default_cuts": ["naphtha", "kerosene", "heavy"],
    })
}

/// The region's crude sources: its wells and tanks (by well id, at the
/// well's position, with the crude held), the retort oil held and the crude
/// brought from other regions (PET1d-2), with the names of every region's
/// crude (PET1d-2.1; a refinery may keep one it has used up).
pub(super) fn sources_view(planet: &World, industry: &RegionalIndustry) -> Result<Value, String> {
    let works = industry.petroleum_works();
    let mut tanks: std::collections::BTreeMap<u64, (u32, u32, u64)> = works
        .wells()
        .iter()
        .map(|(&id, w)| (id, (w.position.x_m, w.position.z_m, 0)))
        .collect();
    for (&id, t) in works.tanks() {
        tanks.insert(id, (t.position.x_m, t.position.z_m, t.grams));
    }
    let mut stored = Vec::new();
    let mut names = serde_json::Map::new();
    for (origin, family, item) in works::CRUDE_ITEMS {
        let kg = industry.works_item_kg(item).map_err(err)?;
        if kg <= 0.0 && !planet.regions().contains_key(&origin) {
            continue;
        }
        let Some(name) = crate::planet_view::crude_name(planet, origin, family) else {
            continue;
        };
        if kg > 0.0 {
            stored.push(json!({"item": item, "kg": kg}));
        }
        names.insert(item.to_owned(), json!(name));
    }
    Ok(json!({
        "stored_crude": stored,
        "crude_names": names,
        "tanks": tanks.into_iter().map(|(id, (x_m, z_m, grams))| json!({
            "tank": id, "x_m": x_m, "z_m": z_m, "kg": grams as f64 / 1000.0,
        })).collect::<Vec<_>>(),
        "retort_oil_kg": industry.works_item_kg(works::SHALE_CRUDE).map_err(err)?,
    }))
}

/// The location study's sites of region `shown`; `wells`: the well on each
/// of its boreholes, whose tank a refinery built from a lamp oil estimate
/// takes. An estimate from another region's crude gives that crude's item,
/// which a refinery built from it takes once brought.
fn stage_view(
    c: &PetroleumComparison,
    shown: RegionNumber,
    wells: &std::collections::BTreeMap<u32, u64>,
) -> Value {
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
                    "source": e.source,
                    "source_region": e.source_region,
                    "transit_days": e.transit_days,
                    "tank": (c.study != PetroleumStudy::ShaleOil && e.source_region == shown)
                        .then(|| wells.get(&e.source))
                        .flatten(),
                    "stored": (e.source_region != shown)
                        .then(|| e.family.and_then(|f| works::crude_item(e.source_region, f)))
                        .flatten(),
                    "petroleum": {"t_per_day": e.grams_per_day as f64 / 1e6},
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
        "other_regions": c.other_regions,
        "unestimated_reason": c.unestimated.map(|u| u.code()),
    })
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
    /// PET1d 「見積もる」 for a refinery. Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_refinery_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        source: GString,
        tank: i64,
        cuts: GString,
        blend_percent: i64,
        burn_naphtha: bool,
        press_wax: bool,
        recover_acid: bool,
        cracking: bool,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = refinery_arg(
                &source,
                tank,
                &cuts,
                blend_percent,
                burn_naphtha,
                press_wax,
                recover_acid,
                cracking,
            )?;
            let grams = grams_arg(t_per_day, WorksRefusal::InvalidRefineryRate)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_refinery(n, at, grams, &input)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// PET1d 「建設する」 of a refinery.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_refinery_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        source: GString,
        tank: i64,
        cuts: GString,
        blend_percent: i64,
        burn_naphtha: bool,
        press_wax: bool,
        recover_acid: bool,
        cracking: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = refinery_arg(
                &source,
                tank,
                &cuts,
                blend_percent,
                burn_naphtha,
                press_wax,
                recover_acid,
                cracking,
            )?;
            let grams = grams_arg(t_per_day, WorksRefusal::InvalidRefineryRate)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_refinery(n, at, grams, &input)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// PET1d: a refinery's settings, from the next day.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn set_refinery_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        source: GString,
        tank: i64,
        cuts: GString,
        blend_percent: i64,
        burn_naphtha: bool,
        press_wax: bool,
        recover_acid: bool,
        cracking: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let input = refinery_arg(
                &source,
                tank,
                &cuts,
                blend_percent,
                burn_naphtha,
                press_wax,
                recover_acid,
                cracking,
            )?;
            self.mine_command(world, |planet| {
                planet.set_refinery(n, id, &input).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// PET1d 「見積もる」 for a shale retort works (`rock`: `oil_shale` or
    /// `cannel_coal`). Read only.
    #[func]
    fn quote_shale_retort_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        rock: GString,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = rock_arg(&rock)?;
            let grams = grams_arg(t_per_day, WorksRefusal::InvalidRetortRate)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_shale_retort(n, at, grams, input)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// PET1d 「建設する」 of a shale retort works.
    #[func]
    fn build_shale_retort_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        rock: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = rock_arg(&rock)?;
            let grams = grams_arg(t_per_day, WorksRefusal::InvalidRetortRate)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_shale_retort(n, at, grams, input)
                    .map_err(works_refusal)?;
                built_view(planet, n, id)
            })
        })())
    }

    /// PET1d: a shale retort works' rock, from the next day.
    #[func]
    fn set_shale_retort_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        rock: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let input = rock_arg(&rock)?;
            self.mine_command(world, |planet| {
                planet
                    .set_shale_retort(n, id, input)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// PET1d 「灯りの油（製油所）」「乾留の粗油（頁岩）」 and PET1e 「灯りの油
    /// （製油所・分解）」: the location comparison off the main thread (`study`:
    /// `lamp_oil`, `lamp_oil_cracking` or `shale_oil`).
    #[func]
    fn start_compare_petroleum_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        study: GString,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let study = match study.to_string().as_str() {
                "lamp_oil" => PetroleumStudy::LampOil,
                "lamp_oil_cracking" => PetroleumStudy::LampOilCracking,
                "shale_oil" => PetroleumStudy::ShaleOil,
                other => return Err(format!("unknown study: {other}")),
            };
            let planet = self.assembled(&world)?;
            let wells: std::collections::BTreeMap<u32, u64> = planet
                .region(n)
                .map_err(planet_error)?
                .industry()
                .petroleum_works()
                .wells()
                .iter()
                .map(|(&id, w)| (w.hole, id))
                .collect();
            Ok(Box::new(move || {
                let c = match study {
                    PetroleumStudy::LampOil => planet.compare_lamp_oil_sites(n),
                    PetroleumStudy::LampOilCracking => planet.compare_cracked_lamp_oil_sites(n),
                    PetroleumStudy::ShaleOil => planet.compare_shale_oil_sites(n),
                }
                .map_err(planet_error)?;
                let stage = stage_view(&c, n, &wells);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": format!("petroleum_{}", study.code()),
                    "unestimated": c.unestimated.is_some(),
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("petroleum", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }
}
