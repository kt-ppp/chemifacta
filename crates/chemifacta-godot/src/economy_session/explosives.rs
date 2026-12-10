//! ACID2e: powder magazines, commercial explosive orders, mine blasting
//! productivity, refinery fire safeguards, facility repair, and incident records
//! for the Godot screens (codes & numbers only; UI composes sentences from
//! `game/text/ja.csv`).

use super::works::{
    id_arg, position_arg, quote_view, region_arg, works_refusal, works_response, works_view,
};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_economy::regional::RegionalIndustry;
use chemifacta_economy::regional::works::{
    self, ExplosiveKind, ExplosivesSettings, MagazineInput, MagazineSize, Works, WorksQuote,
    WorksRefusal, WorksSettings,
};
use chemifacta_planet::World;

fn magazine_input_arg(
    size: &GString,
    masonry: bool,
    lightning_conductor: bool,
    earth_mound: bool,
    separate_storage: bool,
) -> Result<MagazineInput, MineRefusal> {
    let size = MagazineSize::from_code(&size.to_string())
        .ok_or_else(|| MineRefusal::Code(json!({"code": WorksRefusal::InvalidMagazine.code()})))?;
    Ok(MagazineInput {
        size,
        masonry,
        lightning_conductor,
        earth_mound,
        separate_storage,
    })
}

pub(super) fn quote_extras(v: &mut Value, q: &WorksQuote) {
    if let Some(m) = q.magazine {
        let cap_kg = ExplosivesSettings::bundled()
            .map(|s| s.magazine_capacity_kg(m.size))
            .unwrap_or(0.0);
        v["magazine"] = json!({
            "size": m.size.code(),
            "capacity_kg": cap_kg,
            "masonry": m.masonry,
            "lightning_conductor": m.lightning_conductor,
            "earth_mound": m.earth_mound,
            "separate_storage": m.separate_storage,
        });
    }
}

pub(super) fn state_extras(v: &mut Value, w: &Works, industry: &RegionalIndustry) {
    v["damaged"] = json!(w.damaged.map(|d| d.code()));
    v["repair_silver"] = json!(industry.works_repair_cost(w.id).ok().flatten());
    if let Some(mag) = &w.magazine {
        let s = ExplosivesSettings::bundled().ok();
        v["magazine"] = json!({
            "size": mag.input.size.code(),
            "capacity_kg": mag.capacity_kg().unwrap_or(0.0),
            "black_powder_kg": mag.kind_kg(ExplosiveKind::BlackPowder),
            "dynamite_kg": mag.kind_kg(ExplosiveKind::Dynamite),
            "free_kg": mag.free_kg().unwrap_or(0.0),
            "masonry": mag.input.masonry,
            "lightning_conductor": mag.input.lightning_conductor,
            "earth_mound": mag.input.earth_mound,
            "separate_storage": mag.input.separate_storage,
            "lightning_silver": s.map_or(0, |st| st.magazine.lightning_conductor_silver),
            "mound_silver": s.map_or(0, |st| st.magazine.earth_mound_silver),
        });
    }
}

pub(super) fn limits() -> Value {
    let Ok(s) = ExplosivesSettings::bundled() else {
        return Value::Null;
    };
    json!({
        "small_kg": s.magazine.small_capacity_kg,
        "standard_kg": s.magazine.standard_capacity_kg,
        "large_kg": s.magazine.large_capacity_kg,
        "min_city_distance_m": s.magazine.min_city_distance_m,
        "min_facility_distance_m": s.magazine.min_facility_distance_m,
        "min_facility_distance_mounded_m": s.magazine.min_facility_distance_mounded_m,
        "min_magazine_distance_m": s.magazine.min_magazine_distance_m,
        "min_magazine_distance_mounded_m": s.magazine.min_magazine_distance_mounded_m,
        "require_safeguard_above_kg": s.magazine.require_safeguard_above_kg,
        "lightning_silver": s.magazine.lightning_conductor_silver,
        "mound_silver": s.magazine.earth_mound_silver,
        "refinery_bund_silver": s.refinery_safeguards.bund_silver,
        "refinery_lightning_silver": s.refinery_safeguards.lightning_conductor_silver,
        "black_powder_price_per_kg": s.trade.black_powder_silver_per_kg,
        "dynamite_price_per_kg": s.trade.dynamite_silver_per_kg,
        "max_order_kg": s.trade.max_order_grams_per_day as f64 / 1000.0,
    })
}

pub(super) fn orders_view(industry: &RegionalIndustry) -> Value {
    let Ok(s) = ExplosivesSettings::bundled() else {
        return Value::Null;
    };
    let one = |kind: ExplosiveKind| {
        let ord = industry.explosive_order(kind);
        json!({
            "kind": kind.code(),
            "kg_per_day": ord.map_or(0.0, |o| o.grams_per_day as f64 / 1000.0),
            "order_price_per_kg": ord.map(|o| o.silver_per_kg),
            "price_per_kg": industry
                .input_prices()
                .map_or(s.price_per_kg(kind), |p| p.explosive(kind)),
            "max_kg": s.trade.max_order_grams_per_day as f64 / 1000.0,
            "stopped_full": ord.is_some_and(|o| o.stopped_full),
            "free_kg": industry.magazine_free_kg().unwrap_or(0.0),
        })
    };
    json!({
        "black_powder": one(ExplosiveKind::BlackPowder),
        "dynamite": one(ExplosiveKind::Dynamite),
    })
}

pub(super) fn incidents_view(planet: &World) -> Value {
    // A region's industry counts days from its own start; the screens show the
    // planet's day. The offset is the same for every record of a region.
    let mut rows: Vec<(u64, u32, &works::IncidentRecord, Vec<works::IncidentAdvice>)> = Vec::new();
    for (&n, state) in planet.regions() {
        let offset = planet.today().saturating_sub(state.industry().day());
        for rec in state.industry().incidents() {
            rows.push((
                rec.day + offset,
                n,
                rec,
                state.industry().outstanding_advice(rec),
            ));
        }
    }
    rows.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.facility_id.cmp(&b.2.facility_id))
    });
    let out: Vec<Value> = rows
        .into_iter()
        .map(|(day, region, rec, advice)| {
            let mut row = json!({
                "day": day,
                "region": region,
                "kind": rec.kind.code(),
                "facility_id": rec.facility_id,
                "mineral": rec.mineral.map(super::mines::mineral_code),
                "cause": rec.cause.code(),
                "lost_kg": rec.lost_kg,
                "damage": rec.damage.code(),
                "nearby_damaged": rec.nearby_damaged,
                "city_compensation_silver": rec.city_compensation_silver,
                "air_emitted_kg": rec.air_emitted_kg,
                "land_emitted_kg": rec.land_emitted_kg,
                "river_emitted_kg": rec.river_emitted_kg,
                "advice": advice.iter().map(|a| a.code()).collect::<Vec<_>>(),
            });
            // ENV2S: only a leak record has the downwind city's concentration (null: no city downwind).
            if matches!(rec.kind.code(), "chlorosilane_leak" | "fluoride_leak") {
                row["ground_ug_m3"] = json!(rec.ground_ug_m3);
            }
            row
        })
        .collect();
    Value::Array(out)
}

#[godot_api(secondary)]
impl EconomySession {
    /// ACID2e 「火薬庫」 quote.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn quote_powder_magazine_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        size: GString,
        masonry: bool,
        lightning_conductor: bool,
        earth_mound: bool,
        separate_storage: bool,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = magazine_input_arg(
                &size,
                masonry,
                lightning_conductor,
                earth_mound,
                separate_storage,
            )?;
            let planet = self.assembled(&world)?;
            let quote = planet.quote_magazine(n, at, input).map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// ACID2e 「火薬庫」 build.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn build_powder_magazine_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        size: GString,
        masonry: bool,
        lightning_conductor: bool,
        earth_mound: bool,
        separate_storage: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let input = magazine_input_arg(
                &size,
                masonry,
                lightning_conductor,
                earth_mound,
                separate_storage,
            )?;
            self.mine_command(world, |planet| {
                let id = planet.build_magazine(n, at, input).map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({
                    "works_id": id,
                    "region": n,
                    "works": works_view(&industry.works()[&id], industry, state.region(),
                        WorksSettings::bundled().map_err(err)?),
                }))
            })
        })())
    }

    /// ACID2e 「避雷針を付ける」 on a built powder magazine.
    #[func]
    fn add_magazine_lightning_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet
                    .add_magazine_lightning(n, id)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2e 「土堤を築く」 on a built powder magazine.
    #[func]
    fn add_magazine_mound_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.add_magazine_mound(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2e 「防油堤を築く」 on a refinery.
    #[func]
    fn add_refinery_bund_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.add_refinery_bund(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2e 「避雷針を付ける」 on a refinery.
    #[func]
    fn add_refinery_lightning_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet
                    .add_refinery_lightning(n, id)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2e configure standing merchant order for `black_powder` or `dynamite`.
    #[func]
    fn set_explosive_order_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
        kg_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let kind = ExplosiveKind::from_code(&kind.to_string()).ok_or_else(|| {
                MineRefusal::Code(json!({"code": WorksRefusal::InvalidExplosiveOrder.code()}))
            })?;
            if !(kg_per_day.is_finite() && (0.0..=1e9).contains(&kg_per_day)) {
                return Err(MineRefusal::Code(
                    json!({"code": WorksRefusal::InvalidExplosiveOrder.code()}),
                ));
            }
            self.mine_command(world, |planet| {
                planet
                    .set_explosive_order(n, kind, kg_per_day)
                    .map_err(works_refusal)?;
                let industry = planet
                    .region(n)
                    .map_err(crate::planet_view::refusal)?
                    .industry();
                Ok(json!({
                    "region": n,
                    "explosive_orders": orders_view(industry),
                }))
            })
        })())
    }

    /// ACID2e 「修理する」 for a works (magazine, refinery, etc.).
    #[func]
    fn repair_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.repair_works(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2e 「修理する」 for a factory.
    #[func]
    fn repair_factory_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        factory_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(factory_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.repair_factory(n, id).map_err(works_refusal)?;
                Ok(json!({"factory_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2e 「修理する」 for a mine.
    #[func]
    fn repair_mine_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        mine_id: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(mine_id)?;
            self.mine_command(world, |planet| {
                let silver = planet.repair_mine(n, id).map_err(works_refusal)?;
                Ok(json!({"mine_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2e read recorded incidents across all established regions (for research notebook).
    #[func]
    fn incidents_in(&self, world: Gd<WorldSession>) -> VarDictionary {
        works_response((|| {
            let planet = self.assembled(&world)?;
            Ok(json!({
                "ok": true,
                "incidents": incidents_view(&planet),
            }))
        })())
    }
}
