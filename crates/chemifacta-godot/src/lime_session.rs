//! CER1b-2 orchestration boundary: the lime bench (take a sample; burn it
//! in a crucible; slake; weigh slaked lime, sand and water into a mortar;
//! mould specimens; cure them in room air, a moist cabinet, sealed or under
//! water for days; observe; test their strength; docs/process/CER1b-2.md).
//! Returns numbers, codes and container IDs only, and for every operation
//! the time it needs (curing: its days) for the RT1 research time model. A
//! strength outside the series is returned as `unevaluated` with its reason
//! code, never as zero. No panel uses it yet (CER1c). The complete
//! laboratory record stays in this backend archive and is replay-validated
//! on restore; lot compositions and model results are never returned.
use chemifacta_core::lime::{
    calcine::{CalcineSettings, Ventilation},
    mortar::{Curing, Shape},
    slake::SlakeSettings,
    strength::StrengthMode,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Operation,
    lime::{self, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Kelvin at 0 ℃.
const CELSIUS_ZERO_K: f64 = 273.15;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LimeFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
}

/// A refusal the screen words (`code`), or an internal problem.
#[derive(Debug)]
enum Fail {
    Code(&'static str),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct LimeSession {
    file: LimeFile,
    live_lab: Option<Lab>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for LimeSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: LimeFile::default(),
            live_lab: None,
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The codes of the bench's refusals (the screen's sentences are CER1c's).
fn classify(error: LabError) -> Fail {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    let code = if has(&["requested mass exceeds the lot", "container does not exist"]) {
        "short"
    } else if has(&["outside the lime thermochemistry range"]) {
        "furnace_range"
    } else if has(&["siliceous charge above the hydraulic-phase data"]) {
        "siliceous_too_hot"
    } else if has(&["burn a dry, unslaked charge"]) {
        "not_dry"
    } else if has(&["not a burnt lime", "no free lime to slake"]) {
        "not_quicklime"
    } else if has(&["slake with water"]) {
        "not_water"
    } else if has(&["slake the lime first"]) {
        "slake_first"
    } else if has(&["not a mortar ingredient", "weigh something into the mortar"]) {
        "not_ingredient"
    } else if has(&["the mortar has no binder"]) {
        "no_binder"
    } else if has(&["mould a fresh mortar", "weigh into an unmoulded mortar"]) {
        "not_mortar"
    } else if has(&[
        "specimen size outside the bench's moulds",
        "number of specimens outside the bench's moulds",
        "a slab is exposed on one or two faces",
    ]) {
        "mould_size"
    } else if has(&["not enough mortar for the specimens"]) {
        "not_enough_mortar"
    } else if has(&["curing conditions outside the hardening data"]) {
        "curing_range"
    } else if has(&["already broken"]) {
        "broken"
    } else if has(&["still in its mould"]) {
        "in_mould"
    } else if has(&["not a specimen", "choose the specimens"]) {
        "not_specimen"
    } else if has(&["nothing to observe"]) {
        "nothing_to_observe"
    } else if has(&["component outside the lime model"]) {
        "unsupported"
    } else if has(&["is not empty", "another container"]) {
        "occupied"
    } else {
        return Fail::Other(m);
    };
    Fail::Code(code)
}

/// Containers on the bench: IDs and materials only (no amounts or
/// compositions; the player weighs).
fn public_state(lab: Option<&Lab>) -> Value {
    let Some(lab) = lab else {
        return json!({"ok": true, "bench": null});
    };
    let state = lab.state();
    let lots: Vec<Value> = state
        .lots
        .iter()
        .map(|(id, lot)| json!({"id": id, "material": lot.material}))
        .collect();
    json!({"ok": true, "bench": {"elapsed_s": state.elapsed_s, "lots": lots}})
}

impl LimeSession {
    fn fresh_bench(&mut self) -> Result<(), Fail> {
        let serial = self
            .file
            .serial
            .checked_add(1)
            .ok_or_else(|| "experiment ID overflow".to_string())?;
        let lab = lime::lime_lab(serial).map_err(reason)?;
        self.file.serial = serial;
        self.file.experiment = Some(lab.record());
        self.live_lab = Some(lab);
        Ok(())
    }

    fn step(&mut self, op: Operation) -> Result<Value, Fail> {
        if self.live_lab.is_none() {
            self.fresh_bench()?;
        }
        let seconds = operation_seconds(&op);
        let lab = self
            .live_lab
            .as_mut()
            .ok_or_else(|| "no active laboratory".to_string())?;
        let result = lab.execute(op).map_err(classify)?;
        self.file.experiment = Some(lab.record());
        let view = result.player_view();
        let measurements: Vec<Value> = view
            .measurements
            .iter()
            .map(|m| {
                json!({"container": m.vessel, "instrument": m.instrument, "value": m.value,
                    "unit": m.unit, "standard_uncertainty": m.standard_uncertainty,
                    "maximum_error": m.maximum_error, "resolution": m.resolution})
            })
            .collect();
        let mut out = public_state(self.live_lab.as_ref());
        out["seconds"] = json!(seconds);
        out["measurements"] = json!(measurements);
        out["notices"] = json!(view.notices);
        out["observations"] = json!(view.observations);
        Ok(out)
    }
}

fn place(code: &str) -> Result<Curing, Fail> {
    Ok(match code {
        "air" => Curing::room().map_err(reason)?,
        "moist" => Curing::Moist,
        "sealed" => Curing::Sealed,
        "water" => Curing::Water,
        _ => return Err(Fail::Code("unknown_place")),
    })
}

fn mode(code: &str) -> Result<StrengthMode, Fail> {
    Ok(match code {
        "tension" => StrengthMode::Tension,
        "compression" => StrengthMode::Compression,
        _ => return Err(Fail::Code("unknown_test")),
    })
}

#[godot_api]
impl LimeSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(public_state(self.live_lab.as_ref()))
    }

    /// Start a fresh standard lime bench (a new experiment record).
    #[func]
    fn new_bench(&mut self) -> VarDictionary {
        respond(
            self.fresh_bench()
                .map(|()| public_state(self.live_lab.as_ref())),
        )
    }

    /// Time an operation needs, s, without running it (operation as JSON).
    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        respond((|| {
            let op: Operation = serde_json::from_str(&operation.to_string()).map_err(reason)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(&op)}))
        })())
    }

    /// 「試料を量り取る」: `grams` of a stock into container `to`.
    #[func]
    fn sample(&mut self, from: GString, to: GString, grams: f64) -> VarDictionary {
        respond(self.step(Operation::SampleLot {
            from: from.to_string(),
            to: to.to_string(),
            mass_kg: grams * 1e-3,
        }))
    }

    /// 「焼く」: the charge at `temperature_c` for `hold_minutes`, open to
    /// the furnace air or under a lid (`covered`).
    #[func]
    fn calcine(
        &mut self,
        charge: GString,
        product: GString,
        temperature_c: f64,
        hold_minutes: f64,
        covered: bool,
    ) -> VarDictionary {
        respond(self.step(Operation::CalcineLot {
            charge: charge.to_string(),
            product: product.to_string(),
            settings: CalcineSettings {
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                hold_s: hold_minutes * 60.0,
                ventilation: if covered {
                    Ventilation::Covered
                } else {
                    Ventilation::FurnaceAir
                },
            },
        }))
    }

    /// 「消化する」: `water_grams` of water from `water` onto the lime, then
    /// wait `wait_minutes`.
    #[func]
    fn slake(
        &mut self,
        lime: GString,
        water: GString,
        water_grams: f64,
        product: GString,
        wait_minutes: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::SlakeLime {
            lime: lime.to_string(),
            water: water.to_string(),
            water_kg: water_grams * 1e-3,
            product: product.to_string(),
            settings: SlakeSettings {
                wait_s: wait_minutes * 60.0,
            },
        }))
    }

    /// 「練る」: `grams` of a lot (slaked lime, sand, water) into `mortar`.
    #[func]
    fn add_to_mortar(&mut self, from: GString, mortar: GString, grams: f64) -> VarDictionary {
        respond(self.step(Operation::AddToMortar {
            from: from.to_string(),
            mortar: mortar.to_string(),
            mass_kg: grams * 1e-3,
        }))
    }

    /// 「成形する」: `count` standard tensile briquettes, demoulded after
    /// `demould_hours`; IDs `<prefix>-1`, ...
    #[func]
    fn mould_briquettes(
        &mut self,
        mortar: GString,
        count: i64,
        demould_hours: f64,
        prefix: GString,
    ) -> VarDictionary {
        respond(self.mould(mortar, Shape::Briquette, count, demould_hours, prefix))
    }

    /// 「成形する」: prisms of `a_mm` x `b_mm` x `c_mm`.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn mould_prisms(
        &mut self,
        mortar: GString,
        a_mm: f64,
        b_mm: f64,
        c_mm: f64,
        count: i64,
        demould_hours: f64,
        prefix: GString,
    ) -> VarDictionary {
        let shape = Shape::Prism {
            a_m: a_mm * 1e-3,
            b_m: b_mm * 1e-3,
            c_m: c_mm * 1e-3,
        };
        respond(self.mould(mortar, shape, count, demould_hours, prefix))
    }

    /// 「成形する」: cylinders of `diameter_mm` and `height_mm`.
    #[func]
    fn mould_cylinders(
        &mut self,
        mortar: GString,
        diameter_mm: f64,
        height_mm: f64,
        count: i64,
        demould_hours: f64,
        prefix: GString,
    ) -> VarDictionary {
        let shape = Shape::Cylinder {
            diameter_m: diameter_mm * 1e-3,
            height_m: height_mm * 1e-3,
        };
        respond(self.mould(mortar, shape, count, demould_hours, prefix))
    }

    /// 「成形する」: square slabs `thickness_mm` thick, `side_mm` wide,
    /// exposed on one or two faces.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn mould_slabs(
        &mut self,
        mortar: GString,
        thickness_mm: f64,
        side_mm: f64,
        faces: i64,
        count: i64,
        demould_hours: f64,
        prefix: GString,
    ) -> VarDictionary {
        let Ok(faces) = u8::try_from(faces) else {
            return respond(Err(Fail::Code("mould_size")));
        };
        let shape = Shape::Slab {
            thickness_m: thickness_mm * 1e-3,
            side_m: side_mm * 1e-3,
            faces,
        };
        respond(self.mould(mortar, shape, count, demould_hours, prefix))
    }

    /// 「養生する」: keep the specimens at `place` (`air`: the room, `moist`,
    /// `sealed`, `water`) and let `days` pass (0: only move them).
    #[func]
    fn cure(
        &mut self,
        specimens: PackedStringArray,
        place_code: GString,
        days: f64,
    ) -> VarDictionary {
        respond((|| {
            let curing = place(&place_code.to_string())?;
            self.step(Operation::CureSpecimens {
                specimens: specimens.as_slice().iter().map(|s| s.to_string()).collect(),
                curing,
                days,
            })
        })())
    }

    /// 「観察する」: a burnt lot, a slaked lime or a specimen (codes only).
    #[func]
    fn observe(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::ObserveLime {
            lot: lot.to_string(),
        }))
    }

    /// 「強度を試す」: break a specimen (`tension` or `compression`).
    #[func]
    fn test_strength(&mut self, specimen: GString, test: GString) -> VarDictionary {
        respond((|| {
            let mode = mode(&test.to_string())?;
            self.step(Operation::TestStrength {
                specimen: specimen.to_string(),
                mode,
            })
        })())
    }

    /// Weigh a whole lot on the balance.
    #[func]
    fn weigh(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::WeighLot {
            lot: lot.to_string(),
            instrument: lime::BALANCE.into(),
        }))
    }

    /// A survey's land sample (its report arrived; e.g. limestone) onto the
    /// bench as container `to`. Refusals: `not_reported`,
    /// `already_received`, `water`, `unsupported`.
    #[func]
    fn receive_survey_sample(
        &mut self,
        mut world: Gd<crate::world_session::WorldSession>,
        survey_id: i64,
        to: GString,
    ) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(survey_id).map_err(|_| Fail::Code("not_reported"))?;
            let lot = world.bind().bench_sample_lot(id).map_err(Fail::Code)?;
            let out = self.step(Operation::ReceiveLot {
                to: to.to_string(),
                lot,
            })?;
            world.bind_mut().mark_sample_transferred(id)?;
            Ok(out)
        })())
    }

    #[func]
    fn export_json(&self) -> GString {
        GString::from(&serde_json::to_string(&self.file).unwrap_or_default())
    }

    #[func]
    fn restore_json(&mut self, input: GString) -> VarDictionary {
        respond((|| {
            let input = input.to_string();
            if input.len() > 8 * 1024 * 1024 {
                return Err("lime archive too large".to_string().into());
            }
            let file: LimeFile = serde_json::from_str(&input).map_err(reason)?;
            if file.serial > i64::MAX as u64 {
                return Err("invalid lime archive".to_string().into());
            }
            self.live_lab = file
                .experiment
                .as_ref()
                .map(Lab::replay)
                .transpose()
                .map_err(reason)?;
            self.file = file;
            Ok(public_state(self.live_lab.as_ref()))
        })())
    }
}

impl LimeSession {
    fn mould(
        &mut self,
        mortar: GString,
        shape: Shape,
        count: i64,
        demould_hours: f64,
        prefix: GString,
    ) -> Result<Value, Fail> {
        let count = u32::try_from(count).map_err(|_| Fail::Code("mould_size"))?;
        self.step(Operation::MouldSpecimens {
            mortar: mortar.to_string(),
            shape,
            count,
            demould_s: demould_hours * 3600.0,
            prefix: prefix.to_string(),
        })
    }
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(code)) => dictionary(json!({"ok": false, "error": {"kind": "lime",
            "code": code,
            "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}})),
        Err(Fail::Other(error)) => {
            godot_warn!("CER1b-2 diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Lime",
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}}))
        }
    }
}

fn dictionary(value: Value) -> VarDictionary {
    crate::lab_session::dictionary(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_S: f64 = 86_400.0;

    fn run(lab: &mut Lab, op: Operation) {
        lab.execute(op).unwrap();
    }

    #[test]
    fn public_state_holds_no_composition_restores_and_codes_refusals() {
        let mut lab = lime::lime_lab(1).unwrap();
        run(
            &mut lab,
            Operation::SampleLot {
                from: lime::CLAYEY_LIMESTONE.into(),
                to: lime::CHARGE.into(),
                mass_kg: 0.05,
            },
        );
        // A siliceous charge above 1200 C: the screen's code, bench unchanged.
        let before = lab.state().clone();
        let err = lab
            .execute(Operation::CalcineLot {
                charge: lime::CHARGE.into(),
                product: lime::BURNT.into(),
                settings: CalcineSettings {
                    temperature_k: 1250.0 + CELSIUS_ZERO_K,
                    hold_s: 3600.0,
                    ventilation: Ventilation::Covered,
                },
            })
            .unwrap_err();
        assert!(matches!(classify(err), Fail::Code("siliceous_too_hot")));
        assert_eq!(lab.state(), &before);
        let burn = Operation::CalcineLot {
            charge: lime::CHARGE.into(),
            product: lime::BURNT.into(),
            settings: CalcineSettings {
                temperature_k: 1000.0 + CELSIUS_ZERO_K,
                hold_s: 3.0 * 3600.0,
                ventilation: Ventilation::Covered,
            },
        };
        let seconds = operation_seconds(&burn).unwrap();
        assert_eq!(seconds, 1800.0 + 3.0 * 3600.0 + 1800.0);
        run(&mut lab, burn);
        let state = public_state(Some(&lab)).to_string();
        for secret in ["Calcite", "Ca2SiO4", "larnite", "mol", "Lime", "CaO"] {
            assert!(!state.contains(secret), "{secret}");
        }
        // Quicklime into a mortar: slake it first.
        let err = lab
            .execute(Operation::AddToMortar {
                from: lime::QUICKLIME.into(),
                mortar: lime::MORTAR.into(),
                mass_kg: 0.01,
            })
            .unwrap_err();
        assert!(matches!(classify(err), Fail::Code("slake_first")));
        // A dry-hydrate mortar, briquettes; accelerated air is refused;
        // compression is not evaluated (a code in the observation, not 0).
        for (from, kg) in [
            (lime::HYDRATE, 0.03),
            (lime::SAND, 0.17),
            (lime::WATER, 0.03),
        ] {
            run(
                &mut lab,
                Operation::AddToMortar {
                    from: from.into(),
                    mortar: lime::MORTAR.into(),
                    mass_kg: kg,
                },
            );
        }
        run(
            &mut lab,
            Operation::MouldSpecimens {
                mortar: lime::MORTAR.into(),
                shape: Shape::Briquette,
                count: 2,
                demould_s: DAY_S,
                prefix: lime::SPECIMEN.into(),
            },
        );
        let err = lab
            .execute(Operation::CureSpecimens {
                specimens: vec![format!("{}-1", lime::SPECIMEN)],
                curing: Curing::Air {
                    temperature_k: 293.15,
                    relative_humidity: 0.6,
                    co2_fraction: 0.04,
                },
                days: 7.0,
            })
            .unwrap_err();
        assert!(matches!(classify(err), Fail::Code("curing_range")));
        let cure = Operation::CureSpecimens {
            specimens: vec![format!("{}-1", lime::SPECIMEN)],
            curing: place("air").unwrap(),
            days: 7.0,
        };
        assert_eq!(operation_seconds(&cure), Some(7.0 * DAY_S));
        run(&mut lab, cure);
        let r = lab
            .execute(Operation::TestStrength {
                specimen: format!("{}-1", lime::SPECIMEN),
                mode: mode("compression").unwrap(),
            })
            .unwrap();
        let text = serde_json::to_string(&r.player_view().observations).unwrap();
        assert!(text.contains("NoSeries"), "{text}");
        let err = lab
            .execute(Operation::TestStrength {
                specimen: format!("{}-1", lime::SPECIMEN),
                mode: StrengthMode::Tension,
            })
            .unwrap_err();
        assert!(matches!(classify(err), Fail::Code("broken")));
        assert!(matches!(place("oven"), Err(Fail::Code("unknown_place"))));
        // The archive replays; the operation's time parses from JSON.
        let file = LimeFile {
            serial: 1,
            experiment: Some(lab.record()),
        };
        let text = serde_json::to_string(&file).unwrap();
        let back: LimeFile = serde_json::from_str(&text).unwrap();
        let replayed = Lab::replay(back.experiment.as_ref().unwrap()).unwrap();
        assert_eq!(replayed.state(), lab.state());
        let op = Operation::ObserveLime {
            lot: lime::BURNT.into(),
        };
        let json = serde_json::to_string(&op).unwrap();
        let parsed: Operation = serde_json::from_str(&json).unwrap();
        assert_eq!(operation_seconds(&parsed), Some(300.0));
    }
}
