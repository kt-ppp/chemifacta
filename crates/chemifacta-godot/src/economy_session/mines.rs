//! MINE1a: mines at surveyed deposits and the feeds' procurement order, for
//! the screens of MINE1b (docs/design/mines.md). Every function returns
//! numbers and codes only; the screen builds the sentences from its
//! catalog. Refusals are `{"ok": false, "error": {"kind": "mine", "code":
//! …}}` with the codes of `MineRefusal::code` plus `funds` (with
//! `required` silver) and `factory_site` (a region other than 1 without a
//! factory site). The remaining stock of a deposit is never returned (the
//! survey does not tell it, AGENTS.md 3.3): only the ore dug so far.
use super::*;
use crate::planet_view::Refusal;
use chemifacta_economy::raw_sales_data;
use chemifacta_economy::regional::{
    FeedSupply, Mine, MineQuote, MineSettings, OperationSettings, RegionalError, RegionalIndustry,
    mineral_material, mining_method,
};
use chemifacta_planet::{PlanetError, RegionNumber};
use chemifacta_world::{DepositId, Mineral, Position, Region};

pub(crate) enum MineRefusal {
    Code(Value),
    Other(Refusal),
}
impl From<String> for MineRefusal {
    fn from(message: String) -> Self {
        MineRefusal::Other(Refusal::from(message))
    }
}
impl From<Refusal> for MineRefusal {
    fn from(refusal: Refusal) -> Self {
        MineRefusal::Other(refusal)
    }
}
fn mine_refusal(error: PlanetError) -> MineRefusal {
    use chemifacta_economy::EconomyError;
    match error {
        PlanetError::Regional(RegionalError::Mine(r)) => {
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
fn mine_response(result: Result<Value, MineRefusal>) -> VarDictionary {
    match result {
        Ok(v) => dictionary(v),
        Err(MineRefusal::Code(mut code)) => {
            code["kind"] = json!("mine");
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
/// Tonnes a day from the screen to grams of ore a day (whole grams).
fn ore_arg(tonnes_per_day: f64) -> Result<u64, MineRefusal> {
    if !tonnes_per_day.is_finite() || tonnes_per_day <= 0.0 || tonnes_per_day > 1e9 {
        return Err(MineRefusal::Code(json!({"code": "invalid_rate"})));
    }
    Ok((tonnes_per_day * 1e6).round() as u64)
}
/// Stable mineral codes (the screen's catalog keys).
pub(crate) fn mineral_code(mineral: Mineral) -> &'static str {
    match mineral {
        Mineral::Limestone => "limestone",
        Mineral::Coal => "coal",
        Mineral::NativeSulfur => "native_sulfur",
        Mineral::Hematite => "hematite",
        Mineral::Pyrite => "pyrite",
        Mineral::Pumice => "pumice",
        Mineral::Clay => "clay",
        Mineral::RiverSand => "river_sand",
        Mineral::Nitratine => "nitratine",
        Mineral::Borax => "borax",
        Mineral::Atacamite => "atacamite",
        Mineral::Galena => "galena",
        Mineral::Chalcopyrite => "chalcopyrite",
        Mineral::Uraninite => "uraninite",
        Mineral::Monazite => "monazite",
        Mineral::Pyrolusite => "pyrolusite",
        Mineral::Millerite => "millerite",
        Mineral::Bauxite => "bauxite",
        Mineral::Sphalerite => "sphalerite",
        Mineral::Cassiterite => "cassiterite",
        Mineral::CassiteriteSand => "cassiterite_sand",
        Mineral::Cinnabar => "cinnabar",
        Mineral::Acanthite => "acanthite",
        Mineral::Pegmatite => "pegmatite",
    }
}
fn position(p: Position) -> Value {
    json!({"x_m": p.x_m, "z_m": p.z_m})
}
fn quote_view(q: &MineQuote, n: RegionNumber) -> Value {
    json!({
        "region": n,
        "deposit_id": q.deposit.0,
        "mineral": mineral_code(q.mineral),
        "cargo": q.material.map(|m| m.cargo()).unwrap_or_default(),
        "component": q.mineral.principal_component().formula(),
        "method": q.method.code(),
        "depth_m": q.depth_mm as f64 / 1000.0,
        "site": q.site.0,
        "position": position(q.position),
        "warehouse_node": q.warehouse.0,
        "ore_t_per_day": q.ore_grams_per_day as f64 / 1e6,
        "construction_silver": q.construction_silver,
        "crew": q.crew_count,
        "surveyed_grade_percent": q.surveyed_grade_ppm as f64 / 1e4,
        "product_t_per_day": q.product_grams_per_day as f64 / 1e6,
        "daily_silver": q.daily_silver(),
        "costs": {
            "wages": q.wages_per_day,
            "upkeep": q.upkeep_per_day,
            "power": q.power_per_day,
            "freight": q.freight_per_day,
            "disposal": q.disposal_per_day,
        },
        "freight_days": q.freight_days,
    })
}
fn mine_view(m: &Mine, industry: &RegionalIndustry, settings: &MineSettings) -> Value {
    let today = industry.day() + 1;
    let status = m.status(today);
    json!({
        "mine_id": m.id,
        "deposit_id": m.deposit.0,
        "mineral": mineral_code(m.mineral),
        "cargo": m.material().map(|x| x.cargo()).unwrap_or_default(),
        "component": m.mineral.principal_component().formula(),
        "method": m.method.code(),
        "depth_m": m.depth_mm as f64 / 1000.0,
        "site": m.site.0,
        "position": position(m.position),
        "ore_t_per_day": m.ore_grams_per_day as f64 / 1e6,
        "crew": m.crew_count,
        "construction_silver": m.construction_silver,
        "upkeep_per_day": settings.upkeep_per_day(m.construction_silver).unwrap_or(0),
        "start_day": m.start_day,
        "status": status.code(),
        "reason": m.reason.map(|r| r.code()),
        "reassembly_until": m.crew_ready_day.filter(|d| *d > today),
        "rate_change": m.rate_change.map(|c| json!({
            "ore_t_per_day": c.ore_grams_per_day as f64 / 1e6,
            "crew": c.crew_count,
            "from_day": c.from_day,
        })),
        "mined_t": m.mined_grams as f64 / 1e6,
        // MET1c: 「採掘したものの扱い」 and the ore kept at the yard.
        "output": m.output.code(),
        "auto_issue": m.auto_issue,
        "lot_supported": chemifacta_economy::regional::mine::lot_supported(m.mineral),
        // MET1d-2: a hematite mine keeps lots only (no choice shown).
        "lots_only": chemifacta_economy::regional::mine::lots_only(m.mineral),
        "yard_t": industry.mine_yard(m.id).map_or(0.0, |y| {
            y.stock.entries().values().map(|g| g.0 as f64).sum::<f64>() / 1e12
        }) + industry.mine_seam_yard(m.id).map_or(0.0, |seams| {
            seams.values().flat_map(|y| y.stock.entries().values())
                .map(|g| g.0 as f64).sum::<f64>() / 1e12
        }),
        "explosive": m.explosive.code(),
        "missing_explosive": m.missing_explosive,
        "damaged": m.damaged.map(|d| d.code()),
        "repair_silver": industry.mine_repair_cost(m.id).ok().flatten(),
        "explosive_kg_per_day": chemifacta_economy::regional::works::ExplosivesSettings::bundled()
            .ok()
            .map_or(0.0, |s| {
                (m.ore_grams_per_day as f64 / 1e6) * s.blasting_kg_per_t(m.explosive, m.method)
            }),
        // TXT3: on a day with no powder the mine digs at the plain rate (the
        // day's dig), so the rate shown is the plain one then.
        "t_per_person_day": chemifacta_economy::regional::works::ExplosivesSettings::bundled()
            .ok()
            .map_or(settings.t_per_person_day(m.mineral), |s| {
                if m.missing_explosive {
                    settings.t_per_person_day(m.mineral)
                } else {
                    settings.t_per_person_day(m.mineral)
                        * s.productivity_multiplier(m.explosive, m.mineral)
                }
            }),
        "explosive_multiplier": chemifacta_economy::regional::works::ExplosivesSettings::bundled()
            .ok()
            .map_or(1.0, |s| s.productivity_multiplier(m.explosive, m.mineral)),
    })
}
/// MET1c: the whole-ore lots in a region's warehouse and its kept cinder,
/// for the metallurgy panel and the warehouse list: key (`mine:<id>`,
/// MET1d's seam lots `mine:<id>:<seam>` with `seam`, or `cinder`), material
/// record, kg. No composition.
fn warehouse_lots_view(
    industry: &RegionalIndustry,
    region: &chemifacta_world::Region,
    with_works: bool,
) -> Result<Value, String> {
    // MET1d-3.1 (design 「MET1d-3 の文言とデザイン」5): where each lot lies
    // (its mine, or the city), for the lots of the same name.
    let city = industry.warehouse_position(region).ok();
    let kg = |y: &chemifacta_economy::regional::mine::MineYard| {
        y.stock.entries().values().map(|g| g.0 as f64).sum::<f64>() / 1e9
    };
    use chemifacta_economy::regional::works::LotKey;
    // MET1d-3: the lots received from other regions too (`received:<key>`;
    // a coal seam's lot keeps its seam).
    let mut out: Vec<Value> = Vec::new();
    for (key, held) in industry.warehouse_lots() {
        let seam = match &key {
            LotKey::Seam(_, seam) => Some(seam.clone()),
            LotKey::Received(k) => ["main", "pyritic_bench"]
                .into_iter()
                .find(|s| k.ends_with(&format!(":{s}")))
                .map(str::to_owned),
            LotKey::Mine(_) => None,
        };
        let mut row = json!({"key": key.code(), "material": held.lot.material, "kg": kg(held)});
        // ECON5: whether the city's merchant buys it.
        if raw_sales_data()
            .map_err(err)?
            .for_material(&held.lot.material)
            .is_some()
        {
            row["raw_sale"] = json!(true);
        }
        if let Some(at) = held.place.or(city) {
            row["x_m"] = json!(at.x_m);
            row["z_m"] = json!(at.z_m);
        }
        if let Some(seam) = seam {
            row["seam"] = json!(seam);
        }
        out.push(row);
    }
    // MET1d-1.1 (design 「追加 2」9): the bench's list also has the works'
    // wood, charcoal and coke (`works:<item>`, with `item`).
    if with_works {
        for item in chemifacta_economy::regional::works::BENCH_ITEMS {
            if let Some(lot) = industry.works_store().get(item) {
                let kg = industry.works_item_kg(item).map_err(err)?;
                if kg > 0.0 {
                    out.push(
                        json!({"key": format!("works:{item}"), "material": lot.material,
                        "item": item, "kg": kg}),
                    );
                }
            }
        }
    }
    let cinder = industry.cinder_micrograms().map_err(err)?;
    if cinder > 0 {
        out.push(
            json!({"key": "cinder", "material": "material.pyrite_cinder",
            "kg": cinder as f64 / 1e9}),
        );
    }
    Ok(Value::Array(out))
}
fn warehouse_view(industry: &RegionalIndustry) -> Result<Value, String> {
    // ECON5: whether the city's merchant buys a cargo.
    let raw = raw_sales_data().map_err(err)?;
    Ok(Value::Array(
        industry
            .depot()
            .iter()
            .map(|(cargo, stock)| {
                let mut row = json!({
                    "cargo": cargo,
                    "kg": stock.entries().values().map(|m| m.0 as f64 / 1e9).sum::<f64>(),
                    "components": stock.entries().iter().map(|(c, m)| json!({
                        "formula": c.formula(), "kg": m.0 as f64 / 1e9})).collect::<Vec<_>>(),
                });
                if raw.for_cargo(cargo).is_some() {
                    row["raw_sale"] = json!(true);
                }
                row
            })
            .collect(),
    ))
}
/// The supply of each feed (port order) for the screen's procurement line.
pub(crate) fn supplies_view(
    supplies: &[(String, chemifacta_industry::Material, FeedSupply)],
) -> Value {
    Value::Array(
        supplies
            .iter()
            .map(|(port, material, supply)| {
                let mut v = json!({
                    "port": port,
                    "cargo": material.cargo(),
                    "supply": supply.code(),
                });
                if let FeedSupply::Warehouse { factory } = supply {
                    v["factory_id"] = json!(factory);
                }
                v
            })
            .collect(),
    )
}
/// ECON2b-1: the merchant chemical market a feed's material buys from.
fn chemical_of(
    material: chemifacta_industry::Material,
) -> Option<chemifacta_economy::MerchantChemical> {
    use chemifacta_industry::Material as M;
    match material {
        M::SulfuricAcid => Some(chemifacta_economy::MerchantChemical::SulfuricAcid),
        M::Ammonia => Some(chemifacta_economy::MerchantChemical::Ammonia),
        _ => None,
    }
}
/// The bundled price per kg of a feed's material at its source (the same
/// table the economy charges); `None` for a material with no price.
fn merchant_price(
    material: chemifacta_industry::Material,
    costs: &chemifacta_industry::Costs,
) -> Option<f64> {
    use chemifacta_industry::Material as M;
    match material {
        M::Salt => Some(costs.salt_per_kg),
        M::Limestone => Some(costs.limestone_per_kg),
        M::ReducingCarbon | M::FuelCarbon => Some(costs.carbon_per_kg),
        M::Sulfur => Some(costs.sulfur_per_kg),
        M::Ammonia => Some(costs.ammonia_per_kg),
        M::CarbonDioxide => Some(costs.co2_per_kg),
        M::Pyrite => Some(costs.pyrite_per_kg),
        M::Nitre => Some(costs.nitre_per_kg),
        M::SulfuricAcid => Some(costs.sulfuric_acid_per_kg),
        _ => None,
    }
}
fn deposit_view(region: &Region, industry: &RegionalIndustry, deposit: DepositId) -> Value {
    let d = region.truth().deposits().iter().find(|d| d.id == deposit);
    let mineral = d.map(|d| d.mineral);
    json!({
        "deposit_id": deposit.0,
        "mineral": mineral.map(mineral_code),
        "minable": mineral.is_some_and(|m| {
            mineral_material(m).is_some() || chemifacta_economy::regional::mine::lots_only(m)
        }),
        "method": mineral.and_then(mining_method).map(|m| m.code()),
        "mine_id": industry.mines().values().find(|m| m.deposit == deposit).map(|m| m.id),
    })
}

#[godot_api(secondary)]
impl EconomySession {
    /// MINE1 地図の地点を選んだとき: the found deposit at the point (x_m, z_m)
    /// of region `region` (`deposit_id`, `mineral`, `minable`, `method`,
    /// `mine_id` of a mine already there). Refused with `not_surveyed` where
    /// the player has found no deposit (「この地点には、まだ見つけた鉱床が
    /// ありません。…」). Read only.
    #[func]
    fn mine_site_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
    ) -> VarDictionary {
        mine_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            let at = Position {
                x_m: u32::try_from(x_m).map_err(err)?,
                z_m: u32::try_from(z_m).map_err(err)?,
            };
            let deposit = state
                .industry()
                .surveyed_deposit_at(state.region(), at)
                .ok_or_else(|| MineRefusal::Code(json!({"code": "not_surveyed"})))?;
            let mut v = deposit_view(state.region(), state.industry(), deposit);
            v["ok"] = json!(true);
            v["region"] = json!(n);
            Ok(v)
        })())
    }

    /// MINE1 「採掘所を建てる」の見積り (updated on every input):
    /// `construction_silver`, `crew`, `daily_silver` with `costs` (wages,
    /// upkeep, power, freight, disposal), `cargo`/`component` of the
    /// warehouse item and the player's `surveyed_grade_percent`. Read only.
    #[func]
    fn quote_mine_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        deposit: i64,
        ore_t_per_day: f64,
    ) -> VarDictionary {
        mine_response((|| {
            let n = region_arg(region)?;
            let ore = ore_arg(ore_t_per_day)?;
            let deposit = DepositId(u64::try_from(deposit).map_err(err)?);
            let planet = self.assembled(&world)?;
            let quote = planet.quote_mine(n, deposit, ore).map_err(mine_refusal)?;
            let mut v = quote_view(&quote, n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// MINE1 「建設する」: build the quoted mine (ledger original 「建設」;
    /// the engine house's fuel is booked as 「炭」). Returns `mine_id` and the mine for
    /// 「採掘所を建てました（{品目}、1 日 {量} t）。」.
    #[func]
    fn build_mine_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        deposit: i64,
        ore_t_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let ore = ore_arg(ore_t_per_day)?;
            let deposit = DepositId(u64::try_from(deposit).map_err(err)?);
            self.mine_command(world, |planet| {
                let id = planet.build_mine(n, deposit, ore).map_err(mine_refusal)?;
                let industry = planet
                    .region(n)
                    .map_err(crate::planet_view::refusal)?
                    .industry();
                Ok(json!({"mine_id": id, "region": n,
                    "mine": mine_view(&industry.mines()[&id], industry,
                        MineSettings::bundled().map_err(err)?)}))
            })
        })())
    }

    /// MINE1 「1 日に掘る量」を変える: `from_day` is the first day of the new
    /// rate and `days` the crew's re-forming days for
    /// 「班の人数を変えるため、{日数} 日後から新しい量で掘ります。」.
    #[func]
    fn set_mine_rate_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        mine: i64,
        ore_t_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(mine)?;
            let ore = ore_arg(ore_t_per_day)?;
            self.mine_command(world, |planet| {
                let today = planet
                    .region(n)
                    .map_err(crate::planet_view::refusal)?
                    .industry()
                    .day()
                    + 1;
                let from = planet.set_mine_rate(n, id, ore).map_err(mine_refusal)?;
                Ok(json!({"mine_id": id, "region": n, "from_day": from,
                    "days": from.saturating_sub(today)}))
            })
        })())
    }

    /// MINE1 「休止」 (OPS1's rule: upkeep only).
    #[func]
    fn pause_mine_in(&mut self, world: Gd<WorldSession>, region: i64, mine: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(mine)?;
            self.mine_command(world, |planet| {
                planet.pause_mine(n, id).map_err(mine_refusal)?;
                Ok(json!({"mine_id": id, "region": n}))
            })
        })())
    }

    /// MINE1 「再開」: `start_day` is the first day the reassembled crew digs.
    #[func]
    fn resume_mine_in(&mut self, world: Gd<WorldSession>, region: i64, mine: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(mine)?;
            self.mine_command(world, |planet| {
                let start = planet.resume_mine(n, id).map_err(mine_refusal)?;
                Ok(json!({"mine_id": id, "region": n, "start_day": start}))
            })
        })())
    }

    /// MINE1 「撤去」 (「採掘所を撤去します。建設費は戻りません。」).
    #[func]
    fn remove_mine_in(&mut self, world: Gd<WorldSession>, region: i64, mine: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(mine)?;
            self.mine_command(world, |planet| {
                planet.remove_mine(n, id).map_err(mine_refusal)?;
                Ok(json!({"mine_id": id, "region": n}))
            })
        })())
    }

    /// MINE1: every mine of region `region` (state code, reason code, rate,
    /// pending rate change, crew, costs, ore dug so far) and the regional
    /// warehouse (`warehouse`: cargo, kg, components). Read only.
    #[func]
    fn mines_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        mine_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            let settings = MineSettings::bundled().map_err(err)?;
            let industry = state.industry();
            Ok(json!({
                "ok": true,
                "region": n,
                "mines": industry.mines().values()
                    .map(|m| mine_view(m, industry, settings)).collect::<Vec<_>>(),
                "reassembly_days": OperationSettings::bundled().map_err(err)?.crew_reassembly_days,
                "warehouse": warehouse_view(industry)?,
                "warehouse_lots": warehouse_lots_view(industry, state.region(), false)?,
            }))
        })())
    }

    /// ACID2e 「発破の火薬」: `none`, `black_powder`, or `dynamite`.
    #[func]
    fn set_mine_explosive_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        mine: i64,
        explosive: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(mine)?;
            let choice = chemifacta_economy::regional::works::ExplosiveChoice::from_code(
                &explosive.to_string(),
            )
            .ok_or_else(|| MineRefusal::Other(Refusal::from(err("mine explosive"))))?;
            self.mine_command(world, |planet| {
                planet
                    .set_mine_explosive(n, id, choice)
                    .map_err(mine_refusal)?;
                Ok(json!({"mine_id": id, "region": n, "explosive": choice.code()}))
            })
        })())
    }

    /// MET1c 「採掘したものの扱い」: `separated` (分けて倉庫へ入れる) or `lots`
    /// (鉱石のまま置き場に積む). Applies from the next day's digging.
    #[func]
    fn set_mine_output_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        mine: i64,
        output: GString,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(mine)?;
            let output = match output.to_string().as_str() {
                "separated" => chemifacta_economy::regional::mine::MineOutput::Separated,
                "lots" => chemifacta_economy::regional::mine::MineOutput::Lots,
                _ => return Err(MineRefusal::Other(Refusal::from(err("mine output")))),
            };
            self.mine_command(world, |planet| {
                planet
                    .with_region(n, |_, industry, _| {
                        industry.set_mine_output(id, output)?;
                        Ok(())
                    })
                    .map_err(mine_refusal)?;
                Ok(json!({"mine_id": id, "region": n, "output": output.code()}))
            })
        })())
    }

    /// MET1c 「置き場から払い出す」: the mine's whole yard goes to the regional
    /// warehouse as a lot (`moved_kg`).
    #[func]
    fn move_mine_yard_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        mine: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(mine)?;
            self.mine_command(world, |planet| {
                let moved = planet
                    .with_region(
                        n,
                        |_, industry, _| Ok(industry.move_mine_yard_to_depot(id)?),
                    )
                    .map_err(mine_refusal)?;
                Ok(json!({"mine_id": id, "region": n, "moved_kg": moved as f64 / 1e9}))
            })
        })())
    }

    /// MET1c: the whole-ore lots and kept cinder of region `region`'s
    /// warehouse (`warehouse_lots_view`). Read only.
    #[func]
    fn warehouse_lots_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        mine_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            Ok(
                json!({"ok": true, "region": n, "lots": warehouse_lots_view(state.industry(), state.region(), true)?}),
            )
        })())
    }

    /// MET1c 「焼鉱を倉庫に残す」 of a pyrite-fired lead-chamber works.
    #[func]
    fn set_keep_cinder_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        factory: i64,
        keep: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(factory)?;
            self.mine_command(world, |planet| {
                planet
                    .with_region(n, |_, industry, _| {
                        industry.set_keep_cinder(id, keep)?;
                        Ok(())
                    })
                    .map_err(mine_refusal)?;
                Ok(json!({"factory_id": id, "region": n, "keep_cinder": keep}))
            })
        })())
    }

    /// ACID2d-2 「塩酸の吸収塔を付ける（建設費 %s 銀）」 on a Leblanc soda factory.
    #[func]
    fn add_hcl_absorber_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        factory: i64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(factory)?;
            self.mine_command(world, |planet| {
                let silver = planet.add_hcl_absorber(n, id).map_err(mine_refusal)?;
                Ok(json!({"factory_id": id, "region": n, "silver": silver}))
            })
        })())
    }

    /// ACID2d-2 「吸収塔の水 %s t/日」 on a Leblanc factory with an HCl absorber.
    #[func]
    fn set_hcl_absorber_water_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        factory: i64,
        water_t_per_day: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(factory)?;
            if !water_t_per_day.is_finite() {
                return Err(MineRefusal::Other(Refusal::from(err("invalid water rate"))));
            }
            self.mine_command(world, |planet| {
                planet
                    .set_hcl_absorber_water(n, id, water_t_per_day * 1000.0)
                    .map_err(mine_refusal)?;
                Ok(json!({"factory_id": id, "region": n, "water_t_per_day": water_t_per_day}))
            })
        })())
    }

    /// MINE1 the procurement line of factory `factory` in region `region`:
    /// for each feed (`port`, `cargo`) where its next lot comes from
    /// (`supply`: warehouse (with `factory_id`, CH1b's acid works), depot
    /// (the regional warehouse), deposit, merchant, natural (water at its
    /// intake, lake brine)). Read only.
    #[func]
    fn factory_supplies_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        factory: i64,
    ) -> VarDictionary {
        mine_response((|| {
            let n = region_arg(region)?;
            let id = id_arg(factory)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            let industry = state.industry();
            let supplies = industry.factory_feed_supplies(id).map_err(err)?;
            let mut view = supplies_view(&supplies);
            // The merchant's price per kg (the feed's own, else the bundled
            // price of the material) for 「…の商人から買います（{単価} 銀/kg）」.
            if let Some(factory) = industry.factories().get(&id) {
                let costs = chemifacta_industry::Costs::bundled().map_err(err)?;
                for item in view.as_array_mut().into_iter().flatten() {
                    if item["supply"] != "merchant" {
                        continue;
                    }
                    let port = item["port"].as_str().unwrap_or_default();
                    if let Some(feed) = factory.feeds.iter().find(|f| f.port == port) {
                        // ECON2b-1: a market chemical shows what the works
                        // paid on its latest day of buying it.
                        let paid =
                            chemical_of(feed.material).and_then(|c| factory.merchant_price_paid(c));
                        item["silver_per_kg"] = json!(
                            paid.or(feed.silver_per_kg)
                                .or_else(|| merchant_price(feed.material, &costs))
                        );
                    }
                }
            }
            Ok(json!({"ok": true, "region": n, "factory_id": id,
                "supplies": view}))
        })())
    }
}

impl EconomySession {
    /// MET1c: issue `micrograms` of the warehouse lot `key` (`mine:<id>` or
    /// `cinder`) of region `region` and hand it to `take` (the metallurgy
    /// bench). The world changes only if `take` succeeds.
    pub(crate) fn issue_warehouse_lot(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        key: &str,
        micrograms: u128,
        take: impl FnOnce(chemifacta_core::metallurgy::lot::Lot) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.advancing.is_some() {
            return Err(crate::translation::source("RUST_ECONOMY_ERROR_ADVANCING").into());
        }
        let n = region_arg(region)?;
        // `mine:<id>`, MET1d's `mine:<id>:<seam>`, `works:<item>` or `cinder`.
        if let Some(item) = key.strip_prefix("works:") {
            let item = item.to_owned();
            return self
                .planet_command(world, |planet| {
                    let lot = planet
                        .with_region(n, |_, industry, _| {
                            Ok(industry.issue_works_item(&item, micrograms)?)
                        })
                        .map_err(crate::planet_view::refusal)?;
                    take(lot).map_err(Refusal::from)?;
                    Ok(json!({}))
                })
                .map(|_| ())
                .map_err(|r| match r {
                    Refusal::Player(m) | Refusal::Internal(m) => m,
                });
        }
        // MET1d-3: `received:<key>` too (lots from other regions).
        let lot_key = match key {
            "cinder" => None,
            other => Some(
                chemifacta_economy::regional::works::LotKey::from_code(other)
                    .ok_or_else(|| err("warehouse lot"))?,
            ),
        };
        self.planet_command(world, |planet| {
            let lot = planet
                .with_region(n, |_, industry, _| {
                    Ok(match &lot_key {
                        Some(k) => industry.issue_warehouse_lot(k, micrograms)?,
                        None => industry.issue_cinder_micrograms(micrograms)?,
                    })
                })
                .map_err(crate::planet_view::refusal)?;
            take(lot).map_err(Refusal::from)?;
            Ok(json!({}))
        })
        .map(|_| ())
        .map_err(|r| match r {
            Refusal::Player(m) | Refusal::Internal(m) => m,
        })
    }

    /// `planet_command` keeping the mine refusal codes.
    pub(super) fn mine_command(
        &mut self,
        world: Gd<WorldSession>,
        f: impl FnOnce(&mut World) -> Result<Value, MineRefusal>,
    ) -> Result<Value, MineRefusal> {
        let mut code = None;
        let result = self.planet_command(world, |planet| match f(planet) {
            Ok(v) => Ok(v),
            Err(MineRefusal::Code(c)) => {
                code = Some(c);
                Err(Refusal::Internal(String::new()))
            }
            Err(MineRefusal::Other(r)) => Err(r),
        });
        match (result, code) {
            (Ok(v), _) => Ok(v),
            (Err(_), Some(c)) => Err(MineRefusal::Code(c)),
            (Err(r), None) => Err(MineRefusal::Other(r)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_industry::scenario::fully_surveyed_knowledge;

    #[test]
    fn mine_views_are_numbers_and_codes() {
        let mut region = Region::generate(0x4348454d).unwrap();
        for report in fully_surveyed_knowledge(&region).unwrap().reports() {
            region.apply_survey(report.clone()).unwrap();
        }
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut economy = Economy::new(3).unwrap();
        economy
            .credit(
                chemifacta_economy::LedgerCategory::Sale,
                50_000_000,
                "test capital",
            )
            .unwrap();
        let coal = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.mineral == Mineral::Coal)
            .unwrap()
            .clone();
        // The point of the found deposit gives its id; elsewhere nothing.
        assert_eq!(
            runtime.surveyed_deposit_at(&region, coal.position),
            Some(coal.id)
        );
        let quote = runtime
            .quote_mine(&region, &economy, coal.id, 2_000_000)
            .unwrap();
        let v = quote_view(&quote, 1);
        assert_eq!(v["mineral"], "coal");
        assert_eq!(v["cargo"], "coal");
        assert_eq!(v["component"], "C");
        assert_eq!(v["method"], "underground");
        assert_eq!(v["depth_m"], 25.0);
        assert_eq!(v["crew"], 3);
        assert_eq!(v["daily_silver"], quote.daily_silver());
        let id = runtime
            .build_mine_in(
                &region,
                coal.id,
                2_000_000,
                &mut economy,
                chemifacta_economy::LedgerRegion::HOME,
            )
            .unwrap();
        runtime.advance_day(&mut region, &mut economy).unwrap();
        let settings = MineSettings::bundled().unwrap();
        let v = mine_view(&runtime.mines()[&id], &runtime, settings);
        assert_eq!(v["status"], "running");
        assert_eq!(v["reason"], Value::Null);
        assert_eq!(v["mined_t"], 2.0);
        // The remaining stock of the deposit is never shown.
        assert!(v.get("remaining_t").is_none());
        let refused = mine_refusal(PlanetError::Regional(RegionalError::Mine(
            chemifacta_economy::regional::MineRefusal::AlreadyMined,
        )));
        let MineRefusal::Code(code) = refused else {
            panic!("not a code")
        };
        assert_eq!(code["code"], "already_mined");
        let supplies = supplies_view(&[(
            "acid".into(),
            chemifacta_industry::Material::SulfuricAcid,
            FeedSupply::Warehouse { factory: 4 },
        )]);
        assert_eq!(supplies[0]["supply"], "warehouse");
        assert_eq!(supplies[0]["factory_id"], 4);
    }
}
