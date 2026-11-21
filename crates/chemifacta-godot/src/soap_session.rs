//! FAT1b orchestration boundary: the soap bench (weigh into a pot or
//! kettle; causticize; saponify; salt out; take the soap out; try a water
//! with a soap solution a dose at a time; titrate; observe;
//! docs/process/FAT1b.md). Returns numbers, codes and container IDs only,
//! and for every operation the time it needs for the RT1 research time
//! model. No panel uses it yet (FAT1c). The complete laboratory record stays
//! in this backend archive and is replay-validated on restore; lot
//! compositions and model results are never returned.
use chemifacta_core::soap::{
    analysis::Method, causticize::CausticizeSettings, kettle::SaltSettings,
    kettle::SaponifySettings,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Operation,
    soap::{self, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Kelvin at 0 ℃.
const CELSIUS_ZERO_K: f64 = 273.15;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SoapFile {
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
pub(crate) struct SoapSession {
    file: SoapFile,
    live_lab: Option<Lab>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for SoapSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: SoapFile::default(),
            live_lab: None,
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The screen's code of a soap bench refusal (`None`: an internal problem;
/// the screen's sentences are FAT1c's).
pub(crate) fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&["requested mass exceeds the lot", "container does not exist"]) {
            "short"
        } else if has(&["causticizing outside the lime equilibrium data"]) {
            "causticize_temperature"
        } else if has(&["lye outside the aqueous equilibrium data"]) {
            "lye_too_strong"
        } else if has(&["the lye's equilibrium did not converge"]) {
            "lye_unsolved"
        } else if has(&["not a causticizing charge"]) {
            "not_causticizing_charge"
        } else if has(&["causticize in water", "not enough water to slake the lime"]) {
            "no_water"
        } else if has(&["kettle temperature outside the liquid lye"]) {
            "kettle_temperature"
        } else if has(&["salt out with common salt"]) {
            "not_salt"
        } else if has(&["nothing to salt out"]) {
            "nothing_to_salt_out"
        } else if has(&["no soap in the kettle"]) {
            "no_soap"
        } else if has(&["water in the bottle outside the test's measure"]) {
            "bottle_measure"
        } else if has(&["dose a soap solution"]) {
            "not_soap_solution"
        } else if has(&["sample outside the titration's measure"]) {
            "sample_measure"
        } else if has(&[
            "stirring time must be nonnegative",
            "hold must be nonnegative",
            "rest must be nonnegative",
        ]) {
            "time"
        } else if has(&["component outside the soap model"]) {
            "unsupported"
        } else if has(&["is not empty", "another container", "other containers"]) {
            "occupied"
        } else {
            return None;
        },
    )
}

fn classify(error: LabError) -> Fail {
    match refusal(&error) {
        Some(code) => Fail::Code(code),
        None => Fail::Other(error.to_string()),
    }
}

/// 「けん化価」「酸価」「遊離アルカリ」 by the screen's keys.
pub(crate) fn method(code: &str) -> Option<Method> {
    match code {
        "saponification" => Some(Method::Saponification),
        "acid" => Some(Method::Acid),
        "free_alkali" => Some(Method::FreeAlkali),
        _ => None,
    }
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

impl SoapSession {
    fn fresh_bench(&mut self) -> Result<(), Fail> {
        let serial = self
            .file
            .serial
            .checked_add(1)
            .ok_or_else(|| "experiment ID overflow".to_string())?;
        let lab = soap::soap_lab(serial).map_err(reason)?;
        self.file.serial = serial;
        self.file.experiment = Some(lab.record());
        self.live_lab = Some(lab);
        Ok(())
    }

    fn step(&mut self, op: Operation) -> Result<Value, Fail> {
        if self.live_lab.is_none() {
            self.fresh_bench()?;
        }
        let lab = self
            .live_lab
            .as_mut()
            .ok_or_else(|| "no active laboratory".to_string())?;
        let out = step(lab, op)?;
        self.file.experiment = Some(lab.record());
        Ok(out)
    }
}

/// Run one operation: the public state, the time it took, the readings,
/// notices and observations (no composition).
fn step(lab: &mut Lab, op: Operation) -> Result<Value, Fail> {
    let seconds = operation_seconds(&op);
    let result = lab.execute(op).map_err(classify)?;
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
    let mut out = public_state(Some(lab));
    out["seconds"] = json!(seconds);
    out["measurements"] = json!(measurements);
    out["notices"] = json!(view.notices);
    out["observations"] = json!(view.observations);
    Ok(out)
}

#[godot_api]
impl SoapSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(public_state(self.live_lab.as_ref()))
    }

    /// Start a fresh standard soap bench (a new experiment record).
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

    /// 「量る」: `grams` of a lot into a pot, kettle, bottle or flask.
    #[func]
    fn weigh_into(&mut self, from: GString, to: GString, grams: f64) -> VarDictionary {
        respond(self.step(Operation::AddToSoapPot {
            from: from.to_string(),
            pot: to.to_string(),
            mass_kg: grams * 1e-3,
        }))
    }

    /// 「苛性化する」: stir the pot at `temperature_c` for `stir_minutes`,
    /// let it settle, draw off the lye into `lye` and leave the mud in `mud`.
    #[func]
    fn causticize(
        &mut self,
        pot: GString,
        lye: GString,
        mud: GString,
        temperature_c: f64,
        stir_minutes: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::CausticizeLye {
            pot: pot.to_string(),
            lye: lye.to_string(),
            mud: mud.to_string(),
            settings: CausticizeSettings {
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                stir_s: stir_minutes * 60.0,
            },
        }))
    }

    /// 「けん化する」: boil the kettle at `temperature_c` for `hold_minutes`.
    #[func]
    fn saponify(
        &mut self,
        kettle: GString,
        temperature_c: f64,
        hold_minutes: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::SaponifyKettle {
            kettle: kettle.to_string(),
            settings: SaponifySettings {
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                hold_s: hold_minutes * 60.0,
            },
        }))
    }

    /// 「塩析する」: `salt_grams` of salt from `salt` into the kettle, boiled,
    /// then rested `rest_hours`.
    #[func]
    fn salt_out(
        &mut self,
        kettle: GString,
        salt: GString,
        salt_grams: f64,
        rest_hours: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::SaltOutSoap {
            kettle: kettle.to_string(),
            salt: salt.to_string(),
            salt_kg: salt_grams * 1e-3,
            settings: SaltSettings {
                rest_s: rest_hours * 3600.0,
            },
        }))
    }

    /// 「石けんを取り出す」: the soap into `soap`, the lye under a grained
    /// curd into `spent_lye`.
    #[func]
    fn take_out(&mut self, kettle: GString, soap_to: GString, spent_lye: GString) -> VarDictionary {
        respond(self.step(Operation::TakeOutSoap {
            kettle: kettle.to_string(),
            soap: soap_to.to_string(),
            spent_lye: spent_lye.to_string(),
        }))
    }

    /// 「硬水で試す」: `millilitres` of a soap solution into the test bottle,
    /// shaken (the lather is in the observations).
    #[func]
    fn dose(&mut self, bottle: GString, solution: GString, millilitres: f64) -> VarDictionary {
        respond(self.step(Operation::DoseSoapSolution {
            bottle: bottle.to_string(),
            solution: solution.to_string(),
            mass_kg: millilitres * 1e-6 * soap::SOLUTION_DENSITY_KG_PER_M3,
        }))
    }

    /// 「滴定する」: `grams` of a lot by `method_code` (`saponification`,
    /// `acid`, `free_alkali`); refusal `unknown_method`.
    #[func]
    fn titrate(&mut self, lot: GString, grams: f64, method_code: GString) -> VarDictionary {
        respond((|| {
            let method = method(&method_code.to_string()).ok_or(Fail::Code("unknown_method"))?;
            self.step(Operation::TitrateLot {
                lot: lot.to_string(),
                sample_kg: grams * 1e-3,
                method,
            })
        })())
    }

    /// 「観察する」 (codes only).
    #[func]
    fn observe(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::ObserveSoap {
            lot: lot.to_string(),
        }))
    }

    /// Weigh a whole lot on the balance.
    #[func]
    fn weigh(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::WeighLot {
            lot: lot.to_string(),
            instrument: soap::BALANCE.into(),
        }))
    }

    #[func]
    fn export_json(&self) -> GString {
        GString::from(&serde_json::to_string(&self.file).unwrap_or_default())
    }

    #[func]
    fn restore_json(&mut self, input: GString) -> VarDictionary {
        respond(self.restore(&input.to_string()))
    }
}

impl SoapSession {
    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.live_lab = lab;
        self.file = file;
        Ok(public_state(self.live_lab.as_ref()))
    }
}

/// Read an archive: the record is replayed step by step.
fn restore(input: &str) -> Result<(SoapFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("soap archive too large".to_string().into());
    }
    let file: SoapFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid soap archive".to_string().into());
    }
    let lab = file
        .experiment
        .as_ref()
        .map(Lab::replay)
        .transpose()
        .map_err(reason)?;
    Ok((file, lab))
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(code)) => dictionary(json!({"ok": false, "error": {"kind": "soap",
            "code": code,
            "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}})),
        Err(Fail::Other(error)) => {
            godot_warn!("FAT1b diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Soap",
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

    fn run(lab: &mut Lab, op: Operation) -> Value {
        step(lab, op).unwrap()
    }

    fn code(lab: &mut Lab, op: Operation) -> &'static str {
        let before = lab.state().clone();
        match step(lab, op) {
            Err(Fail::Code(c)) => {
                assert_eq!(lab.state(), &before, "a refusal leaves the bench");
                c
            }
            Err(Fail::Other(m)) => panic!("internal: {m}"),
            Ok(v) => panic!("ran: {v}"),
        }
    }

    #[test]
    fn public_state_holds_no_composition_codes_refusals_and_restores() {
        let mut lab = soap::soap_lab(7).unwrap();
        for (from, to, g) in [
            (soap::SODA_ASH, soap::POT, 40.0),
            (soap::SLAKED_LIME, soap::POT, 32.0),
            (soap::WATER, soap::POT, 400.0),
        ] {
            run(
                &mut lab,
                Operation::AddToSoapPot {
                    from: from.into(),
                    pot: to.into(),
                    mass_kg: g * 1e-3,
                },
            );
        }
        // Above boiling is outside the equilibrium data (FAT1b.1: to 100 C).
        assert_eq!(
            code(
                &mut lab,
                Operation::CausticizeLye {
                    pot: soap::POT.into(),
                    lye: soap::LYE.into(),
                    mud: soap::MUD.into(),
                    settings: CausticizeSettings {
                        temperature_k: 110.0 + CELSIUS_ZERO_K,
                        stir_s: 3600.0,
                    },
                },
            ),
            "causticize_temperature"
        );
        let out = run(
            &mut lab,
            Operation::CausticizeLye {
                pot: soap::POT.into(),
                lye: soap::LYE.into(),
                mud: soap::MUD.into(),
                settings: CausticizeSettings {
                    temperature_k: 25.0 + CELSIUS_ZERO_K,
                    stir_s: 3600.0,
                },
            },
        );
        let text = out.to_string();
        for secret in ["C18H", "Na+", "OH-", "mol", "CaCO3", "formula"] {
            assert!(!text.contains(secret), "{secret} in {text}");
        }
        assert_eq!(out["seconds"], json!(3600.0 + 3600.0));
        // Fat into the pot of lye is fine; fat in a causticizing pot is not.
        run(
            &mut lab,
            Operation::AddToSoapPot {
                from: soap::TALLOW.into(),
                pot: soap::KETTLE.into(),
                mass_kg: 0.08,
            },
        );
        run(
            &mut lab,
            Operation::AddToSoapPot {
                from: soap::LYE.into(),
                pot: soap::KETTLE.into(),
                mass_kg: 0.2,
            },
        );
        assert_eq!(
            code(
                &mut lab,
                Operation::CausticizeLye {
                    pot: soap::KETTLE.into(),
                    lye: "soap-lye-2".into(),
                    mud: "soap-mud-2".into(),
                    settings: CausticizeSettings {
                        temperature_k: 298.15,
                        stir_s: 0.0,
                    },
                },
            ),
            "not_causticizing_charge"
        );
        assert_eq!(
            code(
                &mut lab,
                Operation::SaponifyKettle {
                    kettle: soap::KETTLE.into(),
                    settings: SaponifySettings {
                        temperature_k: 150.0 + CELSIUS_ZERO_K,
                        hold_s: 0.0,
                    },
                },
            ),
            "kettle_temperature"
        );
        assert_eq!(
            code(
                &mut lab,
                Operation::TakeOutSoap {
                    kettle: soap::KETTLE.into(),
                    soap: soap::SOAP.into(),
                    spent_lye: soap::SPENT_LYE.into(),
                },
            ),
            "no_soap"
        );
        assert_eq!(
            code(
                &mut lab,
                Operation::SaltOutSoap {
                    kettle: soap::KETTLE.into(),
                    salt: soap::SODA_ASH.into(),
                    salt_kg: 0.001,
                    settings: SaltSettings { rest_s: 0.0 },
                },
            ),
            "not_salt"
        );
        let out = run(
            &mut lab,
            Operation::SaponifyKettle {
                kettle: soap::KETTLE.into(),
                settings: SaponifySettings {
                    temperature_k: 100.0 + CELSIUS_ZERO_K,
                    hold_s: 7200.0,
                },
            },
        );
        assert_eq!(out["seconds"], json!(1800.0 + 7200.0));
        assert_eq!(
            code(
                &mut lab,
                Operation::TitrateLot {
                    lot: soap::KETTLE.into(),
                    sample_kg: 0.05,
                    method: Method::Saponification,
                },
            ),
            "sample_measure"
        );
        assert_eq!(
            code(
                &mut lab,
                Operation::DoseSoapSolution {
                    bottle: soap::KETTLE.into(),
                    solution: soap::WATER.into(),
                    mass_kg: 0.001,
                },
            ),
            "not_soap_solution"
        );
        assert!(method("iodine").is_none() && method("acid") == Some(Method::Acid));
        // The archive restores by replay.
        let file = SoapFile {
            serial: 7,
            experiment: Some(lab.record()),
        };
        let (back, restored) = restore(&serde_json::to_string(&file).unwrap()).unwrap();
        assert_eq!(back.serial, 7);
        assert_eq!(restored.unwrap().state(), lab.state());
    }
}
