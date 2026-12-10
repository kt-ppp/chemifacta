//! RES3a orchestration boundary: the water analysis bench (「水の分析台」).
//! A water sample of the field (region 1, or a remote region once it has
//! arrived at the central laboratory) is taken onto the bench as a lot, and
//! the analyses of `chemifacta_core::water_analysis` are done on aliquots of
//! it. docs/process/RES3.md.
//!
//! The composition of a lot never reaches the screen: an analysis returns the
//! value, its uncertainty and the detection limit, from the readings of the
//! instruments only. An analysis takes days (the work of the method,
//! `duration_seconds`); its result is told on its ready day. The readings are
//! drawn when it is started from a seed of the lot, the method and the number
//! of the analysis of that method (same bench, same analyses, same results).
use chemifacta_core::water_analysis::{
    self as water, Assay, Composition, Error as AnalysisError, Method, Readings,
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::world_session::WaterLot;

/// Most lots and analyses the bench keeps.
const MAX_LOTS: usize = 64;
const MAX_ASSAYS_PER_LOT: usize = 200;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bench {
    #[serde(default)]
    lots: Vec<Lot>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lot {
    id: u64,
    /// The region the sample was taken in, the survey number there.
    region: u32,
    survey: u64,
    taken_day: u64,
    received_day: u64,
    /// The water left, mL.
    remaining_ml: f64,
    /// Backend only: the true composition of the water.
    composition: Composition,
    coarse: bool,
    assays: Vec<AssayRecord>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AssayRecord {
    method: Method,
    aliquot_ml: f64,
    started_day: u64,
    ready_day: u64,
    /// `None` when the method could not be done with this aliquot.
    readings: Option<Readings>,
    refused: Option<AnalysisError>,
}

fn seed_of(lot: u64, method: Method, index: usize) -> u64 {
    // FNV-1a over the three numbers: stable and independent of the order of
    // the benches' other work.
    let mut h = 0xcbf29ce484222325_u64;
    for byte in lot
        .to_le_bytes()
        .into_iter()
        .chain((method as u64).to_le_bytes())
        .chain((index as u64).to_le_bytes())
    {
        h = (h ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    h
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct WaterBenchSession {
    bench: Bench,
}

#[godot_api]
impl IRefCounted for WaterBenchSession {
    fn init(_base: Base<RefCounted>) -> Self {
        Self {
            bench: Bench::default(),
        }
    }
}

fn fail(code: &str) -> VarDictionary {
    crate::lab_session::dictionary(json!({"ok": false, "error": {
        "kind": "water_bench", "code": code,
        "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}}))
}

fn ok(value: Value) -> VarDictionary {
    crate::lab_session::dictionary(value)
}

impl WaterBenchSession {
    fn take(&mut self, region: u32, survey: u64, today: u64, lot: WaterLot) -> Result<u64, String> {
        if self.bench.lots.len() >= MAX_LOTS {
            return Err("full".into());
        }
        let id = self.bench.lots.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        self.bench.lots.push(Lot {
            id,
            region,
            survey,
            taken_day: lot.taken_day,
            received_day: today,
            remaining_ml: lot.liters * 1000.0,
            composition: lot.composition,
            coarse: lot.coarse,
            assays: Vec::new(),
        });
        Ok(id)
    }

    /// What the screen is told on `today`: the lots with the assays that are
    /// ready, and the days of those that are not. Nothing of a composition.
    fn view(&self, today: u64) -> Value {
        let lots: Vec<Value> = self
            .bench
            .lots
            .iter()
            .map(|lot| {
                let assays: Vec<Value> = lot.assays.iter().map(|a| assay_view(a, today)).collect();
                json!({"id": lot.id, "region": lot.region, "survey": lot.survey,
                    "taken_day": lot.taken_day, "received_day": lot.received_day,
                    "remaining_ml": lot.remaining_ml, "coarse": lot.coarse,
                    "age_days": today.saturating_sub(lot.taken_day),
                    "assays": assays})
            })
            .collect();
        let methods: Vec<Value> = water::METHODS
            .iter()
            .map(|m| {
                let (low, high) = m.aliquot_range_ml();
                json!({"method": m.code(), "unit": m.unit(),
                    "min_ml": low, "max_ml": high})
            })
            .collect();
        json!({"ok": true, "lots": lots, "methods": methods})
    }
}

fn assay_view(a: &AssayRecord, today: u64) -> Value {
    let mut out = json!({"method": a.method.code(), "aliquot_ml": a.aliquot_ml,
        "started_day": a.started_day, "ready_day": a.ready_day, "ready": a.ready_day <= today});
    if a.ready_day > today {
        return out;
    }
    match (&a.readings, a.refused) {
        (_, Some(error)) => out["refused"] = json!(error.code()),
        (Some(readings), None) => {
            let assay: Assay = water::evaluate(readings);
            out["reading"] = json!(assay.reading);
            out["value"] = json!(assay.value);
            out["uncertainty"] = json!(assay.uncertainty);
            out["detection_limit"] = json!(assay.detection_limit);
            out["unit"] = json!(a.method.unit());
            if let Some(clark) = assay.clark_degrees {
                out["clark_degrees"] = json!(clark);
            }
            out["flags"] = json!(assay.flags.iter().map(|f| f.code()).collect::<Vec<_>>());
        }
        _ => {}
    }
    out
}

#[godot_api]
impl WaterBenchSession {
    /// The bench as the screen sees it on day `today`.
    #[func]
    fn state(&self, today: i64) -> VarDictionary {
        ok(self.view(u64::try_from(today).unwrap_or(0)))
    }

    /// Take the water sample `survey_id` of region 1 onto the bench. Refusals
    /// (codes): `not_reported`, `already_received`, `land`.
    #[func]
    fn receive_survey_sample(
        &mut self,
        mut world: Gd<crate::world_session::WorldSession>,
        survey_id: i64,
        today: i64,
    ) -> VarDictionary {
        let (Ok(id), Ok(today)) = (u64::try_from(survey_id), u64::try_from(today)) else {
            return fail("not_reported");
        };
        let lot = match world.bind().bench_water_lot(id) {
            Ok(lot) => lot,
            Err(code) => return fail(code),
        };
        let made = match self.take(1, id, today, lot) {
            Ok(made) => made,
            Err(code) => return fail(&code),
        };
        if let Err(error) = world.bind_mut().mark_sample_transferred(id) {
            godot_warn!("RES3a diagnostic: {error}");
            self.bench.lots.pop();
            return fail("input");
        }
        let mut out = self.view(today);
        out["lot"] = json!(made);
        ok(out)
    }

    /// Take the water sample `survey_id` of region `region` (2..) that has
    /// reached the central laboratory. Refusals as the other benches' plus
    /// `at_station` and `in_transit`.
    #[func]
    fn receive_remote_sample(
        &mut self,
        mut economy: Gd<crate::economy_session::EconomySession>,
        region: i64,
        survey_id: i64,
        today: i64,
    ) -> VarDictionary {
        let (Ok(id), Ok(today), Ok(number)) = (
            u64::try_from(survey_id),
            u64::try_from(today),
            u32::try_from(region),
        ) else {
            return fail("not_reported");
        };
        let lot = match economy.bind().remote_water_lot(region, survey_id) {
            Ok(lot) => lot,
            Err(code) => return fail(code),
        };
        let made = match self.take(number, id, today, lot) {
            Ok(made) => made,
            Err(code) => return fail(&code),
        };
        if let Err(error) = economy
            .bind_mut()
            .mark_remote_sample_transferred(region, survey_id)
        {
            godot_warn!("RES3a diagnostic: {error}");
            self.bench.lots.pop();
            return fail("input");
        }
        let mut out = self.view(today);
        out["lot"] = json!(made);
        ok(out)
    }

    /// Start the analysis `method` (a code) on `aliquot_ml` of the lot on day
    /// `today`. The aliquot leaves the lot; the result is told from its ready
    /// day. A method that cannot be done with the aliquot (the titration runs
    /// out of the burette) is still a spent aliquot and a told refusal.
    /// Refusals (codes): `lot`, `method`, `aliquot_range`, `short`, `full`.
    #[func]
    fn analyze(&mut self, lot: i64, method: GString, aliquot_ml: f64, today: i64) -> VarDictionary {
        let Ok(today) = u64::try_from(today) else {
            return fail("input");
        };
        let Some(method) = Method::from_code(&method.to_string()) else {
            return fail("method");
        };
        let Some(entry) = self
            .bench
            .lots
            .iter_mut()
            .find(|l| i64::try_from(l.id).is_ok_and(|id| id == lot))
        else {
            return fail("lot");
        };
        let (low, high) = method.aliquot_range_ml();
        if !(aliquot_ml.is_finite() && aliquot_ml >= low && aliquot_ml <= high) {
            return fail(AnalysisError::AliquotRange.code());
        }
        if entry.assays.len() >= MAX_ASSAYS_PER_LOT {
            return fail("full");
        }
        if aliquot_ml > entry.remaining_ml {
            return fail("short");
        }
        let index = entry.assays.iter().filter(|a| a.method == method).count();
        let seed = seed_of(entry.id, method, index);
        let (readings, refused) = match water::read(&entry.composition, method, aliquot_ml, seed) {
            Ok(r) => (Some(r), None),
            Err(error) => (None, Some(error)),
        };
        let days = if refused.is_some() {
            0
        } else {
            water::duration_days(method, aliquot_ml)
        };
        entry.remaining_ml -= aliquot_ml;
        entry.assays.push(AssayRecord {
            method,
            aliquot_ml,
            started_day: today,
            ready_day: today + days,
            readings,
            refused,
        });
        ok(self.view(today))
    }

    /// Whether the bench holds a lot (an empty bench is not saved, so every
    /// earlier save keeps its bytes).
    #[func]
    fn has_data(&self) -> bool {
        !self.bench.lots.is_empty()
    }

    /// The whole bench as JSON (saved with the workspace).
    #[func]
    fn export_json(&self) -> GString {
        serde_json::to_string(&self.bench)
            .map(|s| s.as_str().into())
            .unwrap_or_default()
    }

    /// Replace the bench by a saved one. An empty text is an empty bench.
    #[func]
    fn restore_json(&mut self, input: GString) -> VarDictionary {
        let text = input.to_string();
        let bench: Bench = if text.is_empty() {
            Bench::default()
        } else {
            match serde_json::from_str(&text) {
                Ok(bench) => bench,
                Err(_) => return fail("input"),
            }
        };
        let ids_ok = bench.lots.windows(2).all(|w| w[0].id < w[1].id)
            && bench.lots.len() <= MAX_LOTS
            && bench.lots.iter().all(|l| {
                l.remaining_ml.is_finite()
                    && l.remaining_ml >= 0.0
                    && l.assays.len() <= MAX_ASSAYS_PER_LOT
                    && l.assays
                        .iter()
                        .all(|a| a.aliquot_ml.is_finite() && a.ready_day >= a.started_day)
            });
        if !ids_ok {
            return fail("input");
        }
        self.bench = bench;
        ok(json!({"ok": true}))
    }

    #[func]
    fn new_bench(&mut self) -> VarDictionary {
        self.bench = Bench::default();
        ok(json!({"ok": true}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_core::water_analysis::Salt;
    use std::collections::BTreeMap;

    fn lot_of(mg_nacl: f64) -> Lot {
        Lot {
            id: 1,
            region: 1,
            survey: 1,
            taken_day: 3,
            received_day: 5,
            remaining_ml: 10_000.0,
            composition: Composition {
                salts_mg_per_l: BTreeMap::from([(Salt::NaCl, mg_nacl)]),
                other_mg_per_l: 0.0,
            },
            coarse: false,
            assays: Vec::new(),
        }
    }

    fn bench_with(lot: Lot) -> WaterBenchSession {
        WaterBenchSession {
            bench: Bench { lots: vec![lot] },
        }
    }

    /// The same analyses on two benches give the same readings, and the view
    /// never holds the composition.
    #[test]
    fn the_view_does_not_carry_the_composition_and_results_come_on_their_day() {
        let mut a = bench_with(lot_of(500.0));
        let seed = seed_of(1, Method::Chloride, 0);
        let readings =
            water::read(&a.bench.lots[0].composition, Method::Chloride, 10.0, seed).unwrap();
        a.bench.lots[0].assays.push(AssayRecord {
            method: Method::Chloride,
            aliquot_ml: 10.0,
            started_day: 5,
            ready_day: 6,
            readings: Some(readings),
            refused: None,
        });
        let before = a.view(5);
        assert_eq!(before["lots"][0]["assays"][0]["ready"], false);
        assert!(before["lots"][0]["assays"][0].get("value").is_none());
        let after = a.view(6);
        assert!(after["lots"][0]["assays"][0]["value"].is_number());
        let text = after.to_string();
        assert!(!text.contains("salts_mg_per_l") && !text.contains("composition"));
    }

    #[test]
    fn a_saved_bench_restores_to_the_same_bytes() {
        let mut a = bench_with(lot_of(1_000.0));
        let readings = water::read(&a.bench.lots[0].composition, Method::Residue, 100.0, 4).ok();
        a.bench.lots[0].assays.push(AssayRecord {
            method: Method::Residue,
            aliquot_ml: 100.0,
            started_day: 5,
            ready_day: 6,
            readings,
            refused: None,
        });
        let saved = serde_json::to_string(&a.bench).unwrap();
        let back: Bench = serde_json::from_str(&saved).unwrap();
        assert_eq!(saved, serde_json::to_string(&back).unwrap());
    }

    #[test]
    fn the_seed_depends_on_the_lot_the_method_and_the_count() {
        let a = seed_of(1, Method::Chloride, 0);
        assert_eq!(a, seed_of(1, Method::Chloride, 0));
        assert_ne!(a, seed_of(1, Method::Chloride, 1));
        assert_ne!(a, seed_of(1, Method::Hardness, 0));
        assert_ne!(a, seed_of(2, Method::Chloride, 0));
    }
}
