//! ORG1f: the tar distillery, the alizarin works and the dye paste's way to
//! the dyeing bench, for the screens of ORG1f-2 (docs/design/org1-organic.md
//! 「ORG1f の質問への答え」). Numbers and codes only, as the other works'
//! (`works.rs`): the works are quoted and built here; their sizes change
//! with `set_works_rate_in`, and the paste is sold with the ware commands
//! (`dye`). ORG1f-2: and the location comparison, off the main thread.
use super::works::{
    id_arg, position_arg, quote_view, region_arg, works_refusal, works_response, works_view,
};
use super::*;
use crate::{dyeing_session::DyeingSession, economy_session::mines::MineRefusal};
use chemifacta_economy::regional::works::{
    DyestuffWorksSettings, Works, WorksKind, WorksRefusal, WorksSettings,
};
use chemifacta_planet::{DyestuffComparison, DyestuffShortage};

/// The screen's size to grams a day: `per_unit` grams in the screen's unit.
fn size_arg(value: f64, per_unit: f64, refused: WorksRefusal) -> Result<u64, MineRefusal> {
    let grams = value * per_unit;
    if !(grams.is_finite() && (1.0..1e12).contains(&grams)) {
        return Err(MineRefusal::Code(json!({"code": refused.code()})));
    }
    Ok(grams.round() as u64)
}

/// The sizes (the tar distillery in t of tar a day, the alizarin works in kg
/// of dye a day) and the merchants' prices.
pub(super) fn limits() -> Value {
    let Ok(s) = DyestuffWorksSettings::bundled() else {
        return Value::Null;
    };
    let (tar, dye) = (&s.tar_distillery, &s.alizarin_works);
    json!({
        "tar_distillery": {
            "min_t_per_day": tar.min_grams_per_day as f64 / 1e6,
            "max_t_per_day": tar.max_grams_per_day as f64 / 1e6,
            "default_t_per_day": tar.default_grams_per_day as f64 / 1e6,
        },
        "alizarin_works": {
            "min_kg_per_day": dye.min_grams_per_day as f64 / 1e3,
            "max_kg_per_day": dye.max_grams_per_day as f64 / 1e3,
            "default_kg_per_day": dye.default_grams_per_day as f64 / 1e3,
        },
        "potassium_dichromate_silver_per_kg": s.merchant.potassium_dichromate_silver_per_kg,
        "fuming_sulfuric_acid_silver_per_kg": s.merchant.fuming_sulfuric_acid_silver_per_kg,
        "potassium_chlorate_silver_per_kg": s.merchant.potassium_chlorate_silver_per_kg,
    })
}

/// The two works' days in a works' last record.
pub(super) fn record_extras(v: &mut Value, w: &Works) {
    let Some(last) = &w.last else {
        return;
    };
    if let Some(r) = &last.tar_distillery {
        v["tar_distillery"] = json!({
            "tar_t": r.tar_kg / 1000.0,
            "crude_anthracene_kg": r.crude_anthracene_kg,
            "mother_liquor_kg": r.mother_liquor_kg,
            "light_oil_kg": r.light_oil_kg,
            "middle_oil_kg": r.middle_oil_kg,
            "heavy_oil_kg": r.heavy_oil_kg,
            "pitch_t": r.pitch_kg / 1000.0,
            "own_fuel_kg": r.own_fuel_kg,
            "coal_t": r.coal_kg / 1000.0,
            "water_t": r.water_t,
            "limit": r.limit.map(|l| l.code()),
        });
    }
    if let Some(r) = &last.alizarin {
        v["alizarin"] = json!({
            "crude_anthracene_kg": r.crude_anthracene_kg,
            "dichromate_kg": r.dichromate_kg,
            "acid_kg": r.acid_kg,
            "acid_h2so4_kg": r.acid_h2so4_kg,
            "oleum_kg": r.oleum_kg,
            "naoh_kg": r.naoh_kg,
            "caustic_kg": r.caustic_kg,
            "causticizing_soda_ash_kg": r.causticizing_soda_ash_kg,
            "quicklime_kg": r.quicklime_kg,
            "causticizing_mud_kg": r.causticizing_mud_kg,
            "neutralizing_soda_ash_kg": r.neutralizing_soda_ash_kg,
            "limestone_kg": r.limestone_kg,
            "chlorate_kg": r.chlorate_kg,
            "alizarin_kg": r.alizarin_kg,
            "paste_kg": r.paste_kg,
            "chrome_liquor_kg": r.chrome_liquor_kg,
            "chromium_kg": r.chromium_kg,
            "liquor_kg": r.liquor_kg,
            "mud_kg": r.mud_kg,
            "residue_burned_kg": r.residue_burned_kg,
            "coal_t": r.coal_kg / 1000.0,
            "water_t": r.water_t,
            "reagent_silver": r.reagent_silver(),
            "limit": r.limit.map(|l| l.code()),
        });
    }
}

/// ORG1f-2: the dye comparison's sites, per kg of alizarin.
fn stage_view(c: &DyestuffComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => {
                let (shortage, water_t) = match s.shortage {
                    Some(DyestuffShortage::RiverWater { need_t_per_day }) => {
                        ("water", need_t_per_day)
                    }
                    Some(DyestuffShortage::Road) => ("road", 0.0),
                    Some(DyestuffShortage::NoPlace) => ("no_place", 0.0),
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
                    "total_cost_per_kg": e.total_cost_per_kg,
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
                    "kg_per_day": e.grams_per_day as f64 / 1000.0,
                    "crude_region": e.crude_region,
                    "water_t_per_day": e.water_t_per_day,
                    "transport": e.legs.iter().map(|l| json!({
                        "material": l.material,
                        "kg_per_kg": l.kg_per_kg,
                        "distance_km": l.km,
                        "cost_per_kg": l.cost_per_kg,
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
        "unestimated_reason": if c.no_tar_source { "no_tar_source" } else { "" },
    })
}

fn built_view(
    planet: &chemifacta_planet::World,
    n: chemifacta_planet::RegionNumber,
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

impl EconomySession {
    fn quote_dyestuff(
        &self,
        world: &Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: WorksKind,
        grams: Result<u64, MineRefusal>,
    ) -> Result<Value, MineRefusal> {
        let n = region_arg(region)?;
        let at = position_arg(x_m, z_m)?;
        let planet = self.assembled(world)?;
        let quote = planet
            .quote_dyestuff_works(n, kind, at, grams?)
            .map_err(works_refusal)?;
        let mut v = quote_view(&quote, n);
        v["ok"] = json!(true);
        Ok(v)
    }

    fn build_dyestuff(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kind: WorksKind,
        grams: Result<u64, MineRefusal>,
    ) -> Result<Value, MineRefusal> {
        let n = region_arg(region)?;
        let at = position_arg(x_m, z_m)?;
        let grams = grams?;
        self.mine_command(world, |planet| {
            let id = planet
                .build_dyestuff_works(n, kind, at, grams)
                .map_err(works_refusal)?;
            built_view(planet, n, id)
        })
    }
}

#[godot_api(secondary)]
impl EconomySession {
    /// ORG1f-2 「染料（合成アリザリン）」: the comparison off the main thread.
    #[func]
    fn start_compare_dyestuff_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n = region_number(region)?;
            let planet = self.assembled(&world)?;
            Ok(Box::new(move || {
                let c = planet.compare_alizarin_sites(n).map_err(planet_error)?;
                let stage = stage_view(&c);
                Ok(json!({
                    "ok": true,
                    "region": n,
                    "route": "dyestuff",
                    "unestimated": c.unestimated,
                    "before": stage.clone(),
                    "after": stage,
                }))
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("dyestuff", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }

    /// 「タール蒸留所」「見積もる」 at `t_per_day` of tar. Read only.
    #[func]
    fn quote_tar_distillery_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
    ) -> VarDictionary {
        let grams = size_arg(t_per_day, 1e6, WorksRefusal::InvalidTarDistillery);
        works_response(self.quote_dyestuff(
            &world,
            region,
            x_m,
            z_m,
            WorksKind::TarDistillery,
            grams,
        ))
    }

    /// 「タール蒸留所」「建設する」.
    #[func]
    fn build_tar_distillery_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        let grams = size_arg(t_per_day, 1e6, WorksRefusal::InvalidTarDistillery);
        works_response(self.build_dyestuff(
            world,
            region,
            x_m,
            z_m,
            WorksKind::TarDistillery,
            grams,
        ))
    }

    /// 「アリザリン工場」「見積もる」 at `kg_per_day` of dye. Read only.
    #[func]
    fn quote_alizarin_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kg_per_day: f64,
    ) -> VarDictionary {
        let grams = size_arg(kg_per_day, 1e3, WorksRefusal::InvalidAlizarinWorks);
        works_response(self.quote_dyestuff(
            &world,
            region,
            x_m,
            z_m,
            WorksKind::AlizarinWorks,
            grams,
        ))
    }

    /// 「アリザリン工場」「建設する」.
    #[func]
    fn build_alizarin_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        kg_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        let grams = size_arg(kg_per_day, 1e3, WorksRefusal::InvalidAlizarinWorks);
        works_response(self.build_dyestuff(
            world,
            region,
            x_m,
            z_m,
            WorksKind::AlizarinWorks,
            grams,
        ))
    }

    /// 「実験台へ送る」: `grams` of the region's alizarin paste (20 %) to the
    /// dyeing bench. The paste leaves the warehouse only if the bench takes
    /// it.
    #[func]
    fn send_alizarin_paste_to_bench_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        grams: i64,
        mut bench: Gd<DyeingSession>,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let grams = id_arg(grams)?;
            self.mine_command(world, |planet| {
                let (alizarin_mol, water_mol) = planet
                    .issue_alizarin_paste(n, grams)
                    .map_err(works_refusal)?;
                bench
                    .bind_mut()
                    .receive_paste(alizarin_mol, water_mol)
                    .map_err(|reason| {
                        MineRefusal::Code(json!({"code": "bench", "reason": reason}))
                    })?;
                Ok(json!({"region": n, "grams": grams}))
            })
        })())
    }
}
