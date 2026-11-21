//! MET1d-1: logging camps, charcoal kilns and coke ovens for the screens
//! (docs/design/met1d-iron-industry.md 「画面（MET1d-1）」). Every function
//! returns numbers and codes only; the screen builds the sentences from its
//! catalog. Refusals are `{"ok": false, "error": {"kind": "works", "code":
//! …}}` with the codes of `WorksRefusal::code` plus `funds` (with
//! `required` silver) and `factory_site` (a region other than 1 without a
//! factory site).
use super::*;
use crate::economy_session::mines::MineRefusal;
use crate::planet_view::Refusal;
use chemifacta_economy::regional::{
    OperationSettings, RegionalError, RegionalIndustry,
    works::{self, Works, WorksKind, WorksQuote, WorksSettings},
};
use chemifacta_planet::{PlanetError, RegionNumber};
use chemifacta_world::{Position, Region};

fn works_refusal(error: PlanetError) -> MineRefusal {
    use chemifacta_economy::EconomyError;
    match error {
        PlanetError::Regional(RegionalError::Works(r)) => {
            MineRefusal::Code(json!({"code": r.code()}))
        }
        PlanetError::Regional(RegionalError::Economy(EconomyError::InsufficientFunds {
            required,
            ..
        }))
        | PlanetError::InsufficientFunds { required, .. } => {
            MineRefusal::Code(json!({"code": "funds", "required": required}))
        }
        PlanetError::Stage { .. } => MineRefusal::Code(json!({"code": "factory_site"})),
        other => MineRefusal::Other(crate::planet_view::refusal(other)),
    }
}
fn works_response(result: Result<Value, MineRefusal>) -> VarDictionary {
    match result {
        Ok(v) => dictionary(v),
        Err(MineRefusal::Code(mut code)) => {
            code["kind"] = json!("works");
            dictionary(json!({"ok": false, "error": code}))
        }
        Err(MineRefusal::Other(refusal)) => planet_response(Err(refusal)),
    }
}
fn region_arg(region: i64) -> Result<RegionNumber, String> {
    region_number(region)
}
fn id_arg(id: i64) -> Result<u64, String> {
    u64::try_from(id).map_err(err)
}
fn kind_arg(kind: &GString) -> Result<WorksKind, MineRefusal> {
    WorksKind::from_code(&kind.to_string())
        .ok_or_else(|| MineRefusal::Other(Refusal::from(err("works kind"))))
}
/// Tonnes a day from the screen to grams a day (whole grams).
fn grams_arg(tonnes_per_day: f64) -> Result<u64, MineRefusal> {
    if !tonnes_per_day.is_finite() || tonnes_per_day <= 0.0 || tonnes_per_day > 1e9 {
        return Err(MineRefusal::Code(json!({"code": "invalid_rate"})));
    }
    Ok((tonnes_per_day * 1e6).round() as u64)
}
fn position_arg(x_m: i64, z_m: i64) -> Result<Position, String> {
    Ok(Position {
        x_m: u32::try_from(x_m).map_err(err)?,
        z_m: u32::try_from(z_m).map_err(err)?,
    })
}
fn temperature_arg(temperature_c: i64) -> Option<u32> {
    u32::try_from(temperature_c).ok()
}
fn quote_view(q: &WorksQuote, n: RegionNumber) -> Value {
    json!({
        "region": n,
        "kind": q.kind.code(),
        "t_per_day": q.grams_per_day as f64 / 1e6,
        "temperature_c": q.temperature_c,
        "construction_silver": q.construction_silver,
        "crew": q.crew_count,
        "daily_silver": q.daily_silver(),
        "costs": {"wages": q.wages_per_day, "upkeep": q.upkeep_per_day},
    })
}
fn record_view(w: &Works) -> Value {
    let Some(r) = &w.last else {
        return Value::Null;
    };
    let outputs: serde_json::Map<String, Value> = r
        .outputs_kg
        .iter()
        .map(|(item, kg)| (item.clone(), json!(kg / 1000.0)))
        .collect();
    let charcoal = r.outputs_kg.get(works::CHARCOAL).copied().unwrap_or(0.0);
    json!({
        "day": r.day,
        "input_t": r.input_kg / 1000.0,
        "outputs_t": outputs,
        "gas_m3": r.gas_m3,
        "heating_gas_m3": r.heating_gas_m3,
        // 「炭の収率 %.1f%%」: charcoal over the wood taken (burned wood included).
        "yield_percent": if r.input_kg > 0.0 && w.kind == WorksKind::CharcoalKiln {
            json!(charcoal / r.input_kg * 100.0)
        } else {
            Value::Null
        },
    })
}
fn works_view(
    w: &Works,
    industry: &RegionalIndustry,
    region: &Region,
    settings: &WorksSettings,
) -> Value {
    let today = industry.day() + 1;
    let mut v = json!({
        "works_id": w.id,
        "kind": w.kind.code(),
        "x_m": w.position.x_m,
        "z_m": w.position.z_m,
        "t_per_day": w.grams_per_day as f64 / 1e6,
        "temperature_c": w.temperature_c,
        "crew": w.crew_count,
        "construction_silver": w.construction_silver,
        "upkeep_per_day": settings.upkeep_per_day(w.construction_silver).unwrap_or(0),
        "start_day": w.start_day,
        "status": w.status(today).code(),
        "reason": w.reason.map(|r| r.code()),
        "reassembly_until": w.crew_ready_day.filter(|d| *d > today),
        "rate_change": w.rate_change.map(|c| json!({
            "t_per_day": c.grams_per_day as f64 / 1e6,
            "crew": c.crew_count,
            "from_day": c.from_day,
        })),
        "processed_t": w.processed_grams as f64 / 1e6,
        "last": record_view(w),
    });
    // 「森林の残り %s t」「年の成長 %s t」 of a camp's cell (today).
    if let Some(cell) = w.cell
        && let Ok(f) = region.forest_cell(cell)
    {
        v["forest_stock_t"] = json!(f.stock_g as f64 / 1e6);
        v["forest_growth_t_per_year"] = json!(f.growth_g_per_year as f64 / 1e6);
    }
    if w.kind == WorksKind::CharcoalKiln {
        v["temperatures"] = json!(
            region
                .forest_wood_sample()
                .ok()
                .and_then(|s| works::kiln_temperatures(&s).ok())
                .unwrap_or_default()
        );
    }
    v
}
/// The works' items in the warehouse (wood, charcoal, coke, tar, ammonia
/// liquor; screen order), kg.
fn store_view(industry: &RegionalIndustry) -> Result<Value, String> {
    let mut out = Vec::new();
    for item in works::ITEMS {
        let kg = industry.works_item_kg(item).map_err(err)?;
        if kg > 0.0 {
            out.push(json!({"item": item, "kg": kg}));
        }
    }
    Ok(Value::Array(out))
}

#[godot_api(secondary)]
impl EconomySession {
    /// MET1d-1 地図の地点を選んだとき: the forest of the cell at (x_m, z_m) of
    /// region `region` (`forest`: whether the cell has woodland, today's
    /// `stock_t` and `growth_t_per_year`), whether the point is land, and the
    /// kiln temperatures of the region's wood. Read only.
    #[func]
    fn works_site_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let at = position_arg(x_m, z_m)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            let region = state.region();
            let cell = region.truth().terrain().cell_at(at);
            let forest = cell.and_then(|c| region.forest_cell(c).ok());
            let land = state
                .industry()
                .environment()
                .world_grid()
                .and_then(|g| g.land_cell_at(at))
                .is_some();
            Ok(json!({
                "ok": true,
                "region": n,
                "forest": forest.is_some_and(|f| f.woodland_m2 > 0),
                "stock_t": forest.map_or(0.0, |f| f.stock_g as f64 / 1e6),
                "growth_t_per_year": forest.map_or(0.0, |f| f.growth_g_per_year as f64 / 1e6),
                "land": land,
                "temperatures": region.forest_wood_sample().ok()
                    .and_then(|s| works::kiln_temperatures(&s).ok()).unwrap_or_default(),
            }))
        })())
    }

    /// MET1d-1 「施設を建てる」の見積り (updated on every input): `kind`
    /// (`logging_camp`, `charcoal_kiln`, `coke_ovens`) at (x_m, z_m),
    /// `t_per_day` and a kiln's `temperature_c` (-1 for none). Read only.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn quote_works_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        temperature_c: i64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let kind = kind_arg(&kind)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            let planet = self.assembled(&world)?;
            let quote = planet
                .quote_works(n, kind, at, grams, temperature_arg(temperature_c), None)
                .map_err(works_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// MET1d-1 「建設する」 (ledger original 「建設」). Returns `works_id`
    /// and the works.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn build_works_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
        x_m: i64,
        z_m: i64,
        t_per_day: f64,
        temperature_c: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let kind = kind_arg(&kind)?;
            let grams = grams_arg(t_per_day)?;
            let at = position_arg(x_m, z_m)?;
            self.mine_command(world, |planet| {
                let id = planet
                    .build_works(n, kind, at, grams, temperature_arg(temperature_c), None)
                    .map_err(works_refusal)?;
                let state = planet.region(n).map_err(crate::planet_view::refusal)?;
                let industry = state.industry();
                Ok(json!({"works_id": id, "region": n,
                    "works": works_view(&industry.works()[&id], industry, state.region(),
                        WorksSettings::bundled().map_err(err)?)}))
            })
        })())
    }

    /// MET1d-1: change a works' daily amount (伐る量, 1 日に焼く木の量, 1 日に
    /// 乾留する原炭の量): `from_day` and the crew's re-forming `days`.
    #[func]
    fn set_works_rate_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        t_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let grams = grams_arg(t_per_day)?;
            self.mine_command(world, |planet| {
                let today = planet
                    .region(n)
                    .map_err(crate::planet_view::refusal)?
                    .industry()
                    .day()
                    + 1;
                let from = planet.set_works_rate(n, id, grams).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "from_day": from,
                    "days": from.saturating_sub(today)}))
            })
        })())
    }

    /// MET1d-1 「最終の温度 %d ℃」 of a kiln (from the next day).
    #[func]
    fn set_kiln_temperature_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        temperature_c: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(works_id)?;
            let t = temperature_arg(temperature_c)
                .ok_or_else(|| MineRefusal::Code(json!({"code": "invalid_temperature"})))?;
            self.mine_command(world, |planet| {
                planet
                    .set_kiln_temperature(n, id, t)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "temperature_c": t}))
            })
        })())
    }

    /// MET1d-1 「休止」 of a works (upkeep only).
    #[func]
    fn pause_works_in(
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
                planet.pause_works(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// MET1d-1 「再開」: `start_day` is the first working day.
    #[func]
    fn resume_works_in(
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
                let start = planet.resume_works(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n, "start_day": start}))
            })
        })())
    }

    /// MET1d-1.1 「撤去する」 (「%sを撤去します。建設費は戻りません。…」).
    #[func]
    fn remove_works_in(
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
                planet.remove_works(n, id).map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// MET1d-1 「副産物を処分する（%s 銀）」: `silver` paid (ledger original
    /// 「廃棄物の処分」).
    #[func]
    fn dispose_byproducts_in(&mut self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let silver = planet.dispose_works_byproducts(n).map_err(works_refusal)?;
                Ok(json!({"region": n, "silver": silver}))
            })
        })())
    }

    /// MET1d-1: every works of region `region` (state and reason codes,
    /// daily amount, pending change, crew, the last day's products, a camp's
    /// forest, a kiln's temperatures), the works' items in the warehouse
    /// (`store`), the byproducts' disposal cost (`disposal_silver`) and the
    /// crew's re-forming days. Read only.
    #[func]
    fn works_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            let settings = WorksSettings::bundled().map_err(err)?;
            let industry = state.industry();
            Ok(json!({
                "ok": true,
                "region": n,
                "works": industry.works().values()
                    .map(|w| works_view(w, industry, state.region(), settings))
                    .collect::<Vec<_>>(),
                "store": store_view(industry)?,
                "disposal_silver": industry.byproduct_disposal_silver().map_err(err)?,
                "byproducts_kg": works::BYPRODUCTS.iter()
                    .map(|i| industry.works_item_kg(i).unwrap_or(0.0)).sum::<f64>(),
                "reassembly_days": OperationSettings::bundled().map_err(err)?.crew_reassembly_days,
            }))
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_world::Region;

    #[test]
    fn works_views_are_numbers_and_codes() {
        let mut region = Region::generate(0x4348454d).unwrap();
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = chemifacta_economy::Economy::new(3).unwrap();
        economy
            .credit(
                chemifacta_economy::LedgerCategory::Sale,
                50_000_000,
                "test capital",
            )
            .unwrap();
        let cell = region
            .forest_cells()
            .unwrap()
            .into_iter()
            .max_by_key(|c| (c.capacity_g, c.cell))
            .unwrap()
            .cell;
        let at = region.truth().terrain().position(cell).unwrap();
        let quote = runtime
            .quote_works(
                &region,
                &economy,
                WorksKind::LoggingCamp,
                at,
                1_000_000,
                None,
                None,
            )
            .unwrap();
        let v = quote_view(&quote, 1);
        assert_eq!(v["kind"], "logging_camp");
        assert_eq!(v["crew"], 1);
        assert_eq!(v["daily_silver"], quote.daily_silver());
        let camp = runtime
            .build_works_in(
                &region,
                WorksKind::LoggingCamp,
                at,
                1_000_000,
                None,
                None,
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        let kiln = runtime
            .build_works_in(
                &region,
                WorksKind::CharcoalKiln,
                at,
                1_000_000,
                Some(400),
                None,
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        runtime.advance_day(&mut region, &mut economy).unwrap();
        let settings = WorksSettings::bundled().unwrap();
        let v = works_view(&runtime.works()[&camp], &runtime, &region, settings);
        assert_eq!(v["status"], "running");
        assert_eq!(v["reason"], Value::Null);
        assert_eq!(v["last"]["outputs_t"]["wood"], 1.0);
        assert!(v["forest_stock_t"].as_f64().unwrap() > 0.0);
        let v = works_view(&runtime.works()[&kiln], &runtime, &region, settings);
        // Region 1's wood is pine: 0.8 x 22.5 % at 400 C.
        assert!((v["last"]["yield_percent"].as_f64().unwrap() - 18.0).abs() < 1e-9);
        assert_eq!(v["temperatures"], json!([250, 300, 350, 400, 500]));
        // The kiln took the camp's wood: the store holds the charcoal.
        let store = store_view(&runtime).unwrap();
        assert_eq!(store[0]["item"], "charcoal");
        // The view never carries element amounts or analyses.
        assert!(!v.to_string().contains("element") && !v.to_string().contains("analysis"));
    }
}
