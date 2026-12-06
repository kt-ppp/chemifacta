//! MET2S-2: the copper works' screens (docs/design/met2-copper.md 「MET2S-2 銅の工場・市場・
//! 立地の画面の文言」): the location comparisons, the settings of the dry smelter and the
//! electrolytic refinery, and the sales of the cement copper, blister copper and anode
//! slime. Numbers, codes and text keys only; the screen words them from the catalog.
use super::works::{region_arg, works_refusal, works_response};
use super::*;
use crate::economy_session::mines::MineRefusal;
use chemifacta_economy::regional::works::{
    CopperSmelterRecord, ElectrolyticRecord, FireRefineryRecord, GasFate, GasRoute, IronFlux,
    RoastAir, WetCopperRecord,
};
use chemifacta_planet::{
    CopperComparison, PowerMode, RefineryComparison, RegionNumber, SmelterComparison,
    SmelterIronFlux,
};
use std::collections::BTreeMap;

/// The cost groups of the band: raw materials (credits taken off), fuel and power,
/// transport, wages, upkeep, capital.
fn groups(costs: &BTreeMap<String, f64>) -> Value {
    let mut g = [0.0_f64; 6];
    for (k, v) in costs {
        let head = k.split(':').next().unwrap_or("");
        let i = match (head, k.as_str()) {
            // TXT5: the smelter's coal is fuel (`raw:coal`), not a raw material.
            ("fuel" | "power", _) | (_, "power" | "raw:coal") => 1,
            ("raw" | "credit", _) => 0,
            ("transport", _) => 2,
            (_, "wages") => 3,
            (_, "upkeep") => 4,
            _ => 5,
        };
        g[i] += *v;
    }
    json!({"raw": g[0], "fuel": g[1], "waste": 0.0, "transport": g[2],
        "wages": g[3], "upkeep": g[4], "capital": g[5]})
}

fn wet_view(c: &CopperComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({"candidate_id": s.site, "x_m": s.position.x_m, "z_m": s.position.z_m,
                "unestimated": true, "reason": "location_study.copper.no_road"}),
            Some(e) => json!({"candidate_id": s.site, "x_m": s.position.x_m,
                "z_m": s.position.z_m, "unestimated": false,
                "total_cost_per_t": e.total_cost_per_t, "costs": e.costs,
                "iron_groups": groups(&e.costs),
                "copper": {"ore_kg_per_t": e.ore_kg_per_t, "acid_kg_per_t": e.acid_kg_per_t,
                    "iron_kg_per_t": e.iron_kg_per_t, "recovery": e.recovery,
                    "copper_share": e.copper_share, "cement_t_per_day": e.cement_t_per_day,
                    "notes": Vec::<String>::new()}}),
        })
        .collect();
    json!({"sites": sites, "note": c.note, "unestimated": c.unestimated})
}

fn refinery_view(c: &RefineryComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({"candidate_id": s.site, "x_m": s.position.x_m, "z_m": s.position.z_m,
                "unestimated": true, "reason": s.reason}),
            Some(e) => json!({"candidate_id": s.site, "x_m": s.position.x_m,
                "z_m": s.position.z_m, "unestimated": false,
                "total_cost_per_t": e.total_cost_per_t, "costs": e.costs,
                "iron_groups": groups(&e.costs),
                "copper": {"dc_mwh_per_t": e.dc_mwh_per_t, "coal_kg_per_t": e.coal_kg_per_t,
                    "refined_t_per_day": e.refined_t_per_day, "rated_kw": e.rated_kw,
                    "power_cost_share": e.power_cost_share, "head_m": e.head_m,
                    "notes": Vec::<String>::new()}}),
        })
        .collect();
    json!({"sites": sites, "note": c.note, "unestimated": c.unestimated,
        "power_mode": c.mode.code()})
}

fn smelter_view(c: &SmelterComparison) -> Value {
    let sites: Vec<Value> = c
        .sites
        .iter()
        .map(|s| match &s.estimate {
            None => json!({"candidate_id": s.site, "x_m": s.position.x_m, "z_m": s.position.z_m,
                "unestimated": true, "reason": s.reason.or(c.unestimated_reason)}),
            Some(e) => {
                let (flux, cinder_at) = match e.iron_flux {
                    SmelterIronFlux::IronOre => ("iron_ore", None),
                    SmelterIronFlux::Cinder { position, .. } => {
                        ("cinder", Some((position.x_m, position.z_m)))
                    }
                };
                json!({"candidate_id": s.site, "x_m": s.position.x_m, "z_m": s.position.z_m,
                    "unestimated": false, "total_cost_per_t": e.total_cost_per_t,
                    "costs": e.costs, "iron_groups": groups(&e.costs),
                    "copper": {"roast_air_ratio": e.roast_air_ratio, "ore_kg_per_t": e.ore_kg_per_t,
                        "iron_flux": flux, "iron_ore_kg_per_t": e.iron_ore_kg_per_t,
                        "cinder_kg_per_t": e.cinder_kg_per_t, "sand_kg_per_t": e.sand_kg_per_t,
                        "limestone_kg_per_t": e.limestone_kg_per_t, "coal_kg_per_t": e.coal_kg_per_t,
                        "blister_t_per_day": e.blister_t_per_day, "notes": e.notes,
                        "cinder_x_m": cinder_at.map(|c| c.0), "cinder_z_m": cinder_at.map(|c| c.1)}})
            }
        })
        .collect();
    json!({"sites": sites, "note": c.note, "unestimated": c.unestimated,
        "unestimated_reason": c.unestimated_reason})
}

/// The works' last day (numbers; the screen words them).
pub(super) fn record_extras(v: &mut Value, r: &chemifacta_economy::regional::works::WorksRecord) {
    if let Some(c) = &r.wet_copper {
        v["wet_copper"] = wet_record(c);
    }
    if let Some(c) = &r.fire_refinery {
        v["fire_refinery"] = fire_record(c);
    }
    if let Some(c) = &r.electrolytic {
        v["electrolytic"] = electrolytic_record(c);
    }
    if let Some(c) = &r.copper_smelter {
        v["copper_smelter"] = smelter_record(c);
    }
}

fn wet_record(c: &WetCopperRecord) -> Value {
    json!({"ore_t": c.ore_kg / 1000.0, "cement_t": c.cement_kg / 1000.0,
        "cement_copper_percent": if c.cement_kg > 0.0 { c.copper_in_cement_kg / c.cement_kg * 100.0 } else { 0.0 },
        "acid_t": c.h2so4_kg / 1000.0, "iron_t": (c.pig_iron_kg + c.iron_kg) / 1000.0,
        "copper_to_river_kg": c.copper_to_river_kg})
}

fn fire_record(c: &FireRefineryRecord) -> Value {
    json!({"charge_t": c.charge_kg / 1000.0, "anode_t": c.anode_kg / 1000.0,
        "slag_t": c.slag_kg / 1000.0, "copper_in_slag_kg": c.copper_in_slag_kg,
        "coal_t": (c.coal_kg + c.charcoal_kg) / 1000.0})
}

fn electrolytic_record(c: &ElectrolyticRecord) -> Value {
    json!({"refined_t": c.refined_kg / 1000.0, "slime_kg": c.slime_kg,
        "bluestone_kg": c.bluestone_kg, "kwh": c.kwh, "voltage_v": c.voltage_v,
        "blister_t": c.blister_kg / 1000.0, "limit": c.limit.map(|l| l.code())})
}

fn gas_code(g: GasFate) -> &'static str {
    match g {
        GasFate::ToAir => "to_air",
        GasFate::TooLean => "too_lean",
        GasFate::NoChamber => "no_chamber",
        GasFate::Sent => "sent",
    }
}

fn smelter_record(c: &CopperSmelterRecord) -> Value {
    json!({"ore_t": c.ore_kg / 1000.0, "blister_t": c.blister_kg / 1000.0,
        "matte_t": c.matte_kg / 1000.0, "matte_grade_percent": c.matte_grade * 100.0,
        "slag_t": (c.furnace_slag_kg + c.converter_slag_kg) / 1000.0,
        "coal_t": (c.roast_coal_kg + c.furnace_coal_kg) / 1000.0,
        "so2_t": c.so2_kg / 1000.0, "so2_sent_t": c.so2_sent_kg / 1000.0,
        "so2_air_t": c.so2_air_kg / 1000.0,
        "roaster_so2_percent": c.roaster_so2_fraction * 100.0,
        "converter_so2_percent": c.converter_so2_fraction * 100.0,
        "roaster_gas": gas_code(c.roaster_gas), "converter_gas": gas_code(c.converter_gas),
        "roast_air_ratio": c.roast_air_ratio,
        "iron_flux_kind": match c.iron_flux_kind { IronFlux::IronOre => "iron_ore", IronFlux::Cinder => "cinder" },
        "slag": c.slag_checks.iter().map(|k| json!({"oxide": k.oxide, "percent": k.fraction * 100.0,
            "min_percent": k.min * 100.0, "max_percent": k.max * 100.0, "within": k.within})).collect::<Vec<_>>()})
}

/// The works' settings (what the screen lets the player change).
pub(super) fn settings_extras(v: &mut Value, w: &chemifacta_economy::regional::works::Works) {
    if let Some(e) = &w.electrolytic {
        v["electrolytic"] = json!({"buy_blister": e.buy_blister});
    }
    if let Some(s) = &w.copper_smelter {
        v["copper_smelter"] = json!({
            "iron_flux": match s.iron_flux { IronFlux::IronOre => "iron_ore", IronFlux::Cinder => "cinder" },
            "roast_air": match s.roast_air {
                RoastAir::Richest => json!({"mode": "calculated"}),
                RoastAir::Fixed(a) => json!({"mode": "fixed", "ratio": a}),
            },
            "gas_route": {"roaster": s.gas_route.roaster, "converter": s.gas_route.converter},
            "last_slag": s.last_slag.iter().map(|k| json!({"oxide": k.oxide,
                "percent": k.fraction * 100.0, "min_percent": k.min * 100.0,
                "max_percent": k.max * 100.0, "within": k.within})).collect::<Vec<_>>(),
        });
    }
}

#[godot_api(secondary)]
impl EconomySession {
    /// MET2S-2 「セメント銅（湿式）」「精製した銅（電解精錬）」「粗銅（乾式）」: the location
    /// comparison (`works`: `wet_copper_works`, `electrolytic_refinery` or
    /// `copper_smelter_works`; `mode`: `steam` or `water` for the refinery) off the main thread.
    #[func]
    fn start_compare_copper_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works: GString,
        mode: GString,
    ) -> VarDictionary {
        let job = (|| -> Result<super::background::Job, String> {
            let n: RegionNumber = region_number(region)?;
            let works = works.to_string();
            let mode = PowerMode::from_code(&mode.to_string()).unwrap_or(PowerMode::Steam);
            let planet = self.assembled(&world)?;
            if ![
                "wet_copper_works",
                "electrolytic_refinery",
                "copper_smelter_works",
            ]
            .contains(&works.as_str())
            {
                return Err(format!("unknown copper works {works}"));
            }
            Ok(Box::new(move || {
                let (stage, unestimated) = match works.as_str() {
                    "wet_copper_works" => {
                        let c = planet.compare_copper_sites(n).map_err(planet_error)?;
                        (wet_view(&c), c.unestimated)
                    }
                    "electrolytic_refinery" => {
                        let c = planet
                            .compare_refinery_sites(n, mode)
                            .map_err(planet_error)?;
                        (refinery_view(&c), c.unestimated)
                    }
                    _ => {
                        let c = planet.compare_smelter_sites(n).map_err(planet_error)?;
                        (smelter_view(&c), c.unestimated)
                    }
                };
                Ok(
                    json!({"ok": true, "region": n, "route": works, "unestimated": unestimated,
                    "before": stage.clone(), "after": stage}),
                )
            }))
        })();
        let work = match job {
            Ok(job) => crate::background::Background::spawn("copper", job),
            Err(e) => Ok(crate::background::Background::ready(Err(e))),
        };
        match work {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.quotes.insert(work)})),
            Err(e) => response(Err(e)),
        }
    }

    /// MET2S-2: an electrolytic refinery buys blister copper when the anode copper is short
    /// (from the next day).
    #[func]
    fn set_electrolytic_blister_purchase_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        buy: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = super::works::id_arg(works_id)?;
            self.mine_command(world, |planet| {
                planet
                    .set_electrolytic_blister_purchase(n, id, buy)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// MET2S-2: a dry copper smelter's iron flux (`iron_ore`, `cinder`), roast air (`mode`
    /// `calculated`, or `fixed` with `ratio`) and gas route (the roaster's and the
    /// converter's gas to the acid works), from the next day.
    #[func]
    #[allow(clippy::too_many_arguments)] // The form's inputs.
    fn set_copper_smelter_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        works_id: i64,
        iron_flux: GString,
        mode: GString,
        ratio: f64,
        roaster_gas: bool,
        converter_gas: bool,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let id = super::works::id_arg(works_id)?;
            let flux = match iron_flux.to_string().as_str() {
                "iron_ore" => IronFlux::IronOre,
                "cinder" => IronFlux::Cinder,
                _ => return Err(MineRefusal::Code(json!({"code": "invalid_flux"}))),
            };
            let air = match mode.to_string().as_str() {
                "calculated" => RoastAir::Richest,
                "fixed" => RoastAir::Fixed(ratio),
                _ => return Err(MineRefusal::Code(json!({"code": "invalid_flux"}))),
            };
            let route = GasRoute {
                roaster: roaster_gas,
                converter: converter_gas,
            };
            self.mine_command(world, |planet| {
                // The gas route first: it is refused when no acid works stands on the cell,
                // and then nothing changes.
                planet
                    .set_copper_smelter_gas_route(n, id, route)
                    .map_err(works_refusal)?;
                planet
                    .set_copper_smelter_flux(n, id, flux, air)
                    .map_err(works_refusal)?;
                Ok(json!({"works_id": id, "region": n}))
            })
        })())
    }

    /// Test only: `amount` silver paid into the ledger (a sale), so a screen test can build
    /// all four works, which cost more than the loans give.
    #[func]
    fn fixture_credit_in(&mut self, world: Gd<WorldSession>, amount: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let amount = u64::try_from(amount)
                .map_err(|_| MineRefusal::Code(json!({"code": "invalid_rate"})))?;
            self.mine_command(world, |planet| {
                planet
                    .economy_mut()
                    .credit(
                        chemifacta_economy::LedgerCategory::Sale,
                        amount,
                        "MET2S-2 screen test",
                    )
                    .map_err(|e| {
                        MineRefusal::Code(json!({"code": "invalid_rate", "message": e.to_string()}))
                    })?;
                Ok(json!({"amount": amount}))
            })
        })())
    }

    /// Test only: every deposit of the region surveyed and analysed (each ore component to
    /// 1000 ppm), as `met2b3_smelter_site.rs` does; `rich_iron` also gives the region's
    /// hematite the analysis of a rich ironstone (60 % Fe2O3, 35.2 % quartz, 4.8 % kaolinite).
    /// A comparison with a cost can be shown without weeks of sampling.
    #[func]
    fn fixture_survey_all_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        rich_iron: bool,
    ) -> VarDictionary {
        use chemifacta_world::{
            Estimate, Measurement, Mineral, Property, Substance, SurveyArea, SurveyId,
            SurveyMethod, SurveyReport, SurveyTarget,
        };
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            self.mine_command(world, |planet| {
                let fresh = planet
                    .config()
                    .generate_region(planet.seed(), n)
                    .map_err(|e| {
                        MineRefusal::Code(json!({"code": "invalid_rate", "message": e.to_string()}))
                    })?;
                let knowledge = chemifacta_industry::scenario::fully_surveyed_knowledge(&fresh)
                    .map_err(|e| {
                        MineRefusal::Code(json!({"code": "invalid_rate", "message": e.to_string()}))
                    })?;
                let day = planet.day();
                let deposits = planet
                    .region(n)
                    .map_err(|e| {
                        MineRefusal::Code(json!({"code": "invalid_rate", "message": e.to_string()}))
                    })?
                    .region()
                    .truth()
                    .deposits()
                    .to_vec();
                let known = planet
                    .region(n)
                    .map_err(|e| {
                        MineRefusal::Code(json!({"code": "invalid_rate", "message": e.to_string()}))
                    })?
                    .region()
                    .knowledge()
                    .reports()
                    .iter()
                    .map(|r| r.id.0)
                    .max();
                // A region that already holds reports keeps them: only the analyses are added.
                let mut reports: Vec<SurveyReport> = if known.is_some() {
                    Vec::new()
                } else {
                    knowledge.reports().to_vec()
                };
                let next = reports
                    .iter()
                    .map(|r| r.id.0)
                    .max()
                    .unwrap_or(0)
                    .max(known.unwrap_or(0))
                    + 1;
                for (offset, d) in (0_u64..).zip(&deposits) {
                    let measurements = if rich_iron && d.mineral == Mineral::Hematite {
                        let one = |substance, ppm: u64| Measurement {
                            property: Property::MassFractionPpm(substance),
                            estimate: Estimate {
                                value: ppm,
                                absolute_uncertainty: 501,
                            },
                        };
                        vec![
                            one(Substance::Fe2O3, 600_000),
                            one(Substance::SiO2, 352_000),
                            one(Substance::Kaolinite, 48_000),
                        ]
                    } else {
                        d.initial_stock
                            .components()
                            .keys()
                            .map(|substance| {
                                let ppm = u64::from(
                                    d.initial_stock.fraction_ppm(*substance).unwrap_or(0),
                                );
                                Measurement {
                                    property: Property::MassFractionPpm(*substance),
                                    estimate: Estimate {
                                        value: (ppm / 1000 * 1000 + 500).min(1_000_000),
                                        absolute_uncertainty: 501,
                                    },
                                }
                            })
                            .collect()
                    };
                    reports.push(SurveyReport {
                        id: SurveyId(next + offset),
                        target: SurveyTarget::Deposit(d.id),
                        area: SurveyArea {
                            center: d.position,
                            radius_m: 0,
                        },
                        day,
                        method: SurveyMethod::SampleAnalysis,
                        surface: None,
                        measurements,
                    });
                }
                planet
                    .with_region(n, |r, industry, _| {
                        for report in reports {
                            industry.apply_survey(r, report)?;
                        }
                        Ok(())
                    })
                    .map_err(works_refusal)?;
                Ok(json!({"region": n}))
            })
        })())
    }

    /// Test only (as `start_comparison_surveyed`): `kg` of `cement_copper`, `blister_copper`
    /// or `anode_copper` arrives in the region's warehouse as an item from another region
    /// (the works' received account takes it), so the sale and the refineries' screens can be
    /// tried without the acid, iron and ore trade that would make it.
    #[func]
    fn fixture_receive_copper_item_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        item: GString,
        kg: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let which = item.to_string();
            let e = chemifacta_core::element::ElementTable::builtin().map_err(err)?;
            let lot = match which.as_str() {
                "cement_copper" => chemifacta_core::copper_fire::lots::cement_copper(kg, &e),
                "blister_copper" => chemifacta_core::copper_fire::lots::blister(kg, &e),
                "anode_copper" => chemifacta_core::electro::copper_refining::lots::crude_anode(
                    chemifacta_core::electro::copper_refining::AnodeGradeName::FireRefined,
                    kg,
                    &e,
                ),
                _ => return Err(MineRefusal::Code(json!({"code": "invalid_rate"}))),
            }
            .map_err(err)?;
            self.mine_command(world, |planet| {
                planet
                    .with_region(n, |_, industry, _| {
                        Ok(industry.receive_works_item(&which, &lot)?)
                    })
                    .map_err(works_refusal)?;
                Ok(json!({"region": n, "item": which, "kg": kg}))
            })
        })())
    }

    /// MET2S-2: the quote of selling `kg` of the warehouse's `cement_copper`, `blister_copper`
    /// or `anode_slime` to the outside buyer (read only).
    #[func]
    fn quote_copper_sale_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        item: GString,
        kg: f64,
    ) -> VarDictionary {
        works_response((|| {
            let n = region_arg(region)?;
            let planet = self.assembled(&world)?;
            let q = planet
                .quote_copper_trade(n, &item.to_string(), kg)
                .map_err(works_refusal)?;
            Ok(json!({"ok": true, "region": n, "item": item.to_string(),
                "held_kg": q.held_kg, "room_kg": q.room_kg, "mass_kg": q.sell_kg,
                "amount": q.amount, "freight_silver": q.freight,
                "price_per_kg": if q.sell_kg > 0.0 { q.amount as f64 / q.sell_kg } else { 0.0 }}))
        })())
    }

    /// MET2S-2: sell `kg` of the warehouse's `cement_copper`, `blister_copper` or `anode_slime`
    /// (as much as the day's cap allows).
    #[func]
    fn sell_copper_item_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        item: GString,
        kg: f64,
    ) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        works_response((|| {
            let n = region_arg(region)?;
            let which = item.to_string();
            self.mine_command(world, |planet| {
                let sale = match which.as_str() {
                    "cement_copper" => planet.sell_cement_copper(n, kg),
                    "blister_copper" => planet.sell_blister_copper(n, kg),
                    "anode_slime" => planet.sell_anode_slime(n, kg),
                    _ => return Err(MineRefusal::Code(json!({"code": "invalid_rate"}))),
                }
                .map_err(works_refusal)?;
                Ok(
                    json!({"region": n, "item": which, "mass_kg": sale.quote.mass_kg.value,
                    "amount": sale.quote.amount, "settlement_day": sale.settlement_day}),
                )
            })
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_economy::regional::works::WorksRecord;

    fn record(name: &str) -> Option<WorksRecord> {
        let dir = std::env::var("MET2S2_RECORDS").ok()?;
        let text = std::fs::read_to_string(format!("{dir}/{name}.json")).ok()?;
        Some(serde_json::from_str(&text).unwrap())
    }

    /// The real days of the four works (dumped by the economy crate's tests with
    /// `MET2S2_DUMP`) in the screen's view: numbers and codes, in the units of the
    /// settings text (t/day, kg/day), with the copper of the day accounted for.
    /// With `MET2S2_VIEWS` set to a path, writes them as the screens' fixture.
    #[test]
    fn the_records_of_real_days_are_viewed_in_the_screens_units() {
        let mut out = serde_json::Map::new();
        for name in [
            "wet_copper",
            "fire_refinery",
            "electrolytic",
            "copper_smelter",
            "copper_smelter_gas",
        ] {
            let Some(r) = record(name) else { continue };
            let mut v = json!({});
            record_extras(&mut v, &r);
            let key = name.trim_end_matches("_gas");
            let view = v[key].clone();
            assert!(view.is_object(), "{name}: {v}");
            match name {
                "wet_copper" => {
                    let c = r.wet_copper.as_ref().unwrap();
                    assert!(
                        (view["cement_t"].as_f64().unwrap() - c.cement_kg / 1000.0).abs() < 1e-12
                    );
                    let share = c.copper_in_cement_kg / c.cement_kg * 100.0;
                    assert!((view["cement_copper_percent"].as_f64().unwrap() - share).abs() < 1e-9);
                }
                "electrolytic" => {
                    let c = r.electrolytic.as_ref().unwrap();
                    assert!(
                        (view["refined_t"].as_f64().unwrap() * 1000.0 - c.refined_kg).abs() < 1e-9
                    );
                    assert_eq!(view["slime_kg"], json!(c.slime_kg));
                }
                "copper_smelter_gas" => {
                    assert_eq!(view["roaster_gas"], "sent");
                    assert_eq!(view["converter_gas"], "sent");
                    let sent = view["so2_sent_t"].as_f64().unwrap();
                    let air = view["so2_air_t"].as_f64().unwrap();
                    assert!((sent + air - view["so2_t"].as_f64().unwrap()).abs() < 1e-9);
                }
                "copper_smelter" => {
                    assert_eq!(view["roaster_gas"], "to_air");
                    assert!(
                        view["slag"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .all(|k| k["within"] == true)
                    );
                }
                _ => {}
            }
            let mut view = view;
            view["wages_silver"] = json!(r.wages_silver);
            view["haul_silver"] = json!(r.haul_silver);
            out.insert(name.to_string(), view);
        }
        if let Ok(path) = std::env::var("MET2S2_VIEWS") {
            std::fs::write(path, serde_json::to_string_pretty(&out).unwrap()).unwrap();
        }
    }

    /// TXT5: the smelter's coal (`raw:coal`) is fuel; its freight is transport.
    #[test]
    fn smelter_coal_is_fuel() {
        let costs: BTreeMap<String, f64> = [
            ("raw:ore", 50.0),
            ("raw:coal", 8.0),
            ("transport:coal", 2.0),
            ("power", 1.0),
        ]
        .iter()
        .map(|(k, v)| ((*k).to_owned(), *v))
        .collect();
        let g = groups(&costs);
        assert_eq!(g["raw"], 50.0);
        assert_eq!(g["fuel"], 9.0);
        assert_eq!(g["transport"], 2.0);
    }
}
