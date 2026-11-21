//! CER1b-1 orchestration boundary: the glass bench (weigh a batch of sand,
//! soda ash, limestone and cullet; melt it in a crucible; form; anneal or
//! air-cool; observe; docs/process/CER1b-1.md). Forming outside the
//! viscosity data is refused (`viscosity_outside`). Returns numbers, codes
//! and
//! container IDs only, and for every operation the time it needs (for the
//! RT1 research time model). No panel uses it yet (CER1c). The complete
//! laboratory record stays in this backend archive and is replay-validated
//! on restore; lot compositions and model results are never returned.
use chemifacta_core::glass::model::{Cooling, MeltSettings};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Operation,
    glass::{self, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Kelvin at 0 ℃.
const CELSIUS_ZERO_K: f64 = 273.15;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GlassFile {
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
pub(crate) struct GlassSession {
    file: GlassFile,
    live_lab: Option<Lab>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for GlassSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: GlassFile::default(),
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
    } else if has(&["not fully melted"]) {
        "not_melted"
    } else if has(&["outside the liquidus data"]) {
        "not_judged"
    } else if has(&["viscosity outside the data"]) {
        "viscosity_outside"
    } else if has(&["outside the glass thermochemistry range"]) {
        "furnace_range"
    } else if has(&["forming above the furnace temperature"]) {
        "above_furnace"
    } else if has(&["already been worked"]) {
        "already_worked"
    } else if has(&["already cooled"]) {
        "already_cooled"
    } else if has(&["annealing hold between room and working temperature"]) {
        "anneal_range"
    } else if has(&["component outside the glass model"]) {
        "unsupported"
    } else if has(&["not a melt"]) {
        "not_a_melt"
    } else if has(&["weigh into an unfired batch", "is not empty"]) {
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

impl GlassSession {
    fn fresh_bench(&mut self) -> Result<(), Fail> {
        let serial = self
            .file
            .serial
            .checked_add(1)
            .ok_or_else(|| "experiment ID overflow".to_string())?;
        let lab = glass::glass_lab(serial).map_err(reason)?;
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

#[godot_api]
impl GlassSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(public_state(self.live_lab.as_ref()))
    }

    /// Start a fresh standard glass bench (a new experiment record).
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

    /// 「配合を量る」: `grams` of a stock (sand, soda ash, limestone, cullet)
    /// into the batch container `batch`.
    #[func]
    fn add_to_batch(&mut self, from: GString, batch: GString, grams: f64) -> VarDictionary {
        respond(self.step(Operation::AddToBatch {
            from: from.to_string(),
            batch: batch.to_string(),
            mass_kg: grams * 1e-3,
        }))
    }

    /// 「るつぼで溶かす」: the batch at `temperature_c` for `hold_minutes`.
    #[func]
    fn melt(
        &mut self,
        batch: GString,
        melt: GString,
        temperature_c: f64,
        hold_minutes: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::MeltBatch {
            batch: batch.to_string(),
            melt: melt.to_string(),
            settings: MeltSettings {
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                hold_s: hold_minutes * 60.0,
            },
        }))
    }

    /// 「成形する」: work the melt at `temperature_c`.
    #[func]
    fn form(&mut self, melt: GString, piece: GString, temperature_c: f64) -> VarDictionary {
        respond(self.step(Operation::FormGlass {
            melt: melt.to_string(),
            piece: piece.to_string(),
            temperature_k: temperature_c + CELSIUS_ZERO_K,
        }))
    }

    /// 「徐冷する」: hold at `hold_c` for `hold_minutes`, then cool slowly.
    #[func]
    fn anneal(&mut self, piece: GString, hold_c: f64, hold_minutes: f64) -> VarDictionary {
        respond(self.step(Operation::AnnealGlass {
            piece: piece.to_string(),
            cooling: Cooling::Annealed {
                hold_k: hold_c + CELSIUS_ZERO_K,
                hold_s: hold_minutes * 60.0,
            },
        }))
    }

    /// Let the piece cool in the open air (a quench).
    #[func]
    fn cool_in_air(&mut self, piece: GString) -> VarDictionary {
        respond(self.step(Operation::AnnealGlass {
            piece: piece.to_string(),
            cooling: Cooling::InAir,
        }))
    }

    /// 「観察する」: the appearance of a melt or piece (codes only).
    #[func]
    fn observe(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::ObserveGlass {
            lot: lot.to_string(),
        }))
    }

    /// Weigh a whole lot on the balance.
    #[func]
    fn weigh(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::WeighLot {
            lot: lot.to_string(),
            instrument: glass::BALANCE.into(),
        }))
    }

    /// A survey's land sample (its report arrived; e.g. river sand) onto the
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
                return Err("glass archive too large".to_string().into());
            }
            let file: GlassFile = serde_json::from_str(&input).map_err(reason)?;
            if file.serial > i64::MAX as u64 {
                return Err("invalid glass archive".to_string().into());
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

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(code)) => dictionary(json!({"ok": false, "error": {"kind": "glass",
            "code": code,
            "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}})),
        Err(Fail::Other(error)) => {
            godot_warn!("CER1b-1 diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Glass",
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

    fn run(lab: &mut Lab, op: Operation) {
        lab.execute(op).unwrap();
    }

    #[test]
    fn public_state_holds_no_composition_restores_and_codes_refusals() {
        let mut lab = glass::glass_lab(1).unwrap();
        for (from, grams) in [
            (glass::SAND, 77.0),
            (glass::SODA_ASH, 22.2),
            (glass::LIMESTONE, 24.4),
        ] {
            run(
                &mut lab,
                Operation::AddToBatch {
                    from: from.into(),
                    batch: glass::BATCH.into(),
                    mass_kg: grams * 1e-3,
                },
            );
        }
        let melt = Operation::MeltBatch {
            batch: glass::BATCH.into(),
            melt: glass::MELT.into(),
            settings: MeltSettings {
                temperature_k: 1273.15,
                hold_s: 3600.0,
            },
        };
        let seconds = operation_seconds(&melt).unwrap();
        run(&mut lab, melt);
        let state = public_state(Some(&lab)).to_string();
        for secret in ["Quartz", "Na2O", "SiO2", "mol", "liquidus", "Calcite"] {
            assert!(!state.contains(secret), "{secret}");
        }
        // Forming a partly melted batch: the screen's code, bench unchanged.
        let before = lab.state().clone();
        let err = lab
            .execute(Operation::FormGlass {
                melt: glass::MELT.into(),
                piece: glass::PIECE.into(),
                temperature_k: 1223.15,
            })
            .unwrap_err();
        assert!(matches!(classify(err), Fail::Code("not_melted")));
        assert_eq!(lab.state(), &before);
        // CER1b-1.2: a melted glass of the game is formed at 1000 C; below
        // the data's temperatures forming gives the screen's code.
        for (from, grams) in [
            (glass::SAND, 77.0),
            (glass::SODA_ASH, 22.2),
            (glass::LIMESTONE, 24.4),
        ] {
            run(
                &mut lab,
                Operation::AddToBatch {
                    from: from.into(),
                    batch: "cer-batch-2".into(),
                    mass_kg: grams * 1e-3,
                },
            );
        }
        run(
            &mut lab,
            Operation::MeltBatch {
                batch: "cer-batch-2".into(),
                melt: "cer-melt-2".into(),
                settings: MeltSettings {
                    temperature_k: 1723.15,
                    hold_s: 3600.0,
                },
            },
        );
        let err = lab
            .execute(Operation::FormGlass {
                melt: "cer-melt-2".into(),
                piece: glass::PIECE.into(),
                temperature_k: 773.15,
            })
            .unwrap_err();
        assert!(matches!(classify(err), Fail::Code("viscosity_outside")));
        run(
            &mut lab,
            Operation::FormGlass {
                melt: "cer-melt-2".into(),
                piece: glass::PIECE.into(),
                temperature_k: 1273.15,
            },
        );
        // The archive replays; the operation's time parses from JSON.
        let file = GlassFile {
            serial: 1,
            experiment: Some(lab.record()),
        };
        let text = serde_json::to_string(&file).unwrap();
        let back: GlassFile = serde_json::from_str(&text).unwrap();
        let replayed = Lab::replay(back.experiment.as_ref().unwrap()).unwrap();
        assert_eq!(replayed.state(), lab.state());
        let op = Operation::ObserveGlass {
            lot: glass::MELT.into(),
        };
        let json = serde_json::to_string(&op).unwrap();
        let parsed: Operation = serde_json::from_str(&json).unwrap();
        assert_eq!(operation_seconds(&parsed), Some(300.0));
        assert_eq!(seconds, 1800.0 + 3600.0);
    }
}
