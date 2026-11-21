//! ACID2b Godot orchestration boundary (`FertilizerSession`):
//! - Generate HCl off-gas from salt and sulfuric acid and absorb it in a
//!   water absorption tower;
//! - Mix bone ash or phosphate rock with sulfuric acid and cure the resulting
//!   superphosphate;
//! - Combine ammonia liquor / mother liquor and crystallize ammonium sulfate;
//! - Run gravimetric phosphorus analysis (water extract, citrate extract or
//!   acid digestion -> magnesia-mixture precipitation -> ignition to
//!   `Mg2P2O7` -> calculation from balance readings only) and acid titration;
//! - Observe physical state and weigh lots.
//!
//! Returns numbers, codes and container IDs only, plus the operation duration
//! (`seconds`) for the RT1 research-time model. No UI display text is added
//! here (deferred to ACID2c). The complete laboratory record stays in the
//! backend archive and is replay-validated on restore; lot compositions and
//! backend evaluations are never returned.

use chemifacta_core::fertilizer::{
    ammonium_sulfate::AmmoniumSulfateSettings,
    analysis::ExtractionMode,
    hcl::{HclAbsorptionSettings, HclGeneratorSettings},
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Operation,
    fertilizer::{self, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CELSIUS_ZERO_K: f64 = 273.15;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FertilizerFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
}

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
pub(crate) struct FertilizerSession {
    file: FertilizerFile,
    live_lab: Option<Lab>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for FertilizerSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: FertilizerFile::default(),
            live_lab: None,
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Map a bench `LabError` to a stable refusal code for ACID2c screens
/// (`None`: internal error).
pub(crate) fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&["requested mass exceeds the lot", "container does not exist"]) {
            "short"
        } else if has(&["outside the salt-cake pan/roaster range"]) {
            "generator_temperature"
        } else if has(&["requires a salt lot with NaCl"]) {
            "not_salt"
        } else if has(&[
            "requires a sulfuric acid lot",
            "sulfuric acid lot contains no H2SO4",
            "neutralization requires a sulfuric acid lot",
        ]) {
            "not_sulfuric_acid"
        } else if has(&["absorber inlet temperature outside the liquid water range"]) {
            "absorber_temperature"
        } else if has(&["feed gas contains no HCl(g)"]) {
            "no_hcl_gas"
        } else if has(&[
            "absorbent must be water or dilute hydrochloric acid",
            "absorbent must contain liquid water",
        ]) {
            "not_absorbent"
        } else if has(&["positive NTU", "contact NTU must be positive"]) {
            "invalid_ntu"
        } else if has(&[
            "superphosphate requires bone ash or phosphate rock",
            "phosphate feed contains no calcium phosphate",
        ]) {
            "not_phosphate_feed"
        } else if has(&["only a superphosphate lot can be cured"]) {
            "not_superphosphate"
        } else if has(&["superphosphate curing days must lie in (0, 365]"]) {
            "curing_days"
        } else if has(&[
            "only ammonia liquor and ammonium sulfate mother liquor",
            "feed must be ammonia liquor",
            "liquor contains no ammonia or ammonium",
        ]) {
            "not_ammonia_liquor"
        } else if has(&["water evaporation share outside the allowed range"]) {
            "evaporate_range"
        } else if has(&["crystallization temperature outside the liquid water range"]) {
            "crystallize_temperature"
        } else if has(&[
            "sample mass outside the analytical assay measure",
            "sample mass outside the titration's measure",
        ]) {
            "sample_measure"
        } else if has(&[
            "precipitate from a phosphate analytical extract lot",
            "analytical extract contains no dissolved phosphorus",
        ]) {
            "not_phosphate_extract"
        } else if has(&[
            "ignite a magnesium ammonium phosphate precipitate lot",
            "precipitate lot contains no MgNH4PO4",
        ]) {
            "not_precipitate"
        } else if has(&["ignition temperature outside the Mg2P2O7 gravimetric ignition range"]) {
            "ignition_temperature"
        } else if has(&[
            "exceeds 1; check the weighings",
            "exceeds 1; check the readings",
        ]) {
            "reading_overflow"
        } else if has(&["component outside the acid and fertilizer model"]) {
            "unsupported"
        } else if has(&["is not empty", "choose distinct containers"]) {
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

/// Parse an extraction mode code (`water`, `citrate`, `acid`).
pub(crate) fn extraction_mode(code: &str, acid_h_mol: f64) -> Option<ExtractionMode> {
    match code {
        "water" => Some(ExtractionMode::Water),
        "citrate" => Some(ExtractionMode::Citrate),
        "acid" => Some(ExtractionMode::AcidDigestion { acid_h_mol }),
        _ => None,
    }
}

/// Containers on the bench: IDs and material records only (never amounts or
/// compositions).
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

impl FertilizerSession {
    fn fresh_bench(&mut self) -> Result<(), Fail> {
        let serial = self
            .file
            .serial
            .checked_add(1)
            .ok_or_else(|| "experiment ID overflow".to_string())?;
        let lab = fertilizer::fertilizer_lab(serial).map_err(reason)?;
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
impl FertilizerSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(public_state(self.live_lab.as_ref()))
    }

    #[func]
    fn new_bench(&mut self) -> VarDictionary {
        respond(
            self.fresh_bench()
                .map(|()| public_state(self.live_lab.as_ref())),
        )
    }

    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        respond((|| {
            let op: Operation = serde_json::from_str(&operation.to_string()).map_err(reason)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(&op)}))
        })())
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn generate_hcl_gas(
        &mut self,
        salt: GString,
        salt_grams: f64,
        acid: GString,
        acid_grams: f64,
        residue: GString,
        off_gas: GString,
        temperature_c: f64,
        hold_minutes: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::GenerateHclGas {
            salt: salt.to_string(),
            salt_kg: salt_grams * 1e-3,
            acid: acid.to_string(),
            acid_kg: acid_grams * 1e-3,
            residue: residue.to_string(),
            off_gas: off_gas.to_string(),
            settings: HclGeneratorSettings {
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                hold_s: hold_minutes * 60.0,
            },
        }))
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn absorb_hcl_gas(
        &mut self,
        gas: GString,
        absorbent: GString,
        absorbent_grams: f64,
        recovered_acid: GString,
        residual_gas: GString,
        inlet_temperature_c: f64,
        cooling_conductance_w_per_k: f64,
        contact_ntu: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::AbsorbHclGas {
            gas: gas.to_string(),
            absorbent: absorbent.to_string(),
            absorbent_kg: absorbent_grams * 1e-3,
            recovered_acid: recovered_acid.to_string(),
            residual_gas: residual_gas.to_string(),
            settings: HclAbsorptionSettings {
                inlet_temperature_k: inlet_temperature_c + CELSIUS_ZERO_K,
                cooling_conductance_w_per_k,
                contact_ntu,
            },
        }))
    }

    #[func]
    fn mix_superphosphate(
        &mut self,
        phosphate: GString,
        phosphate_grams: f64,
        acid: GString,
        acid_grams: f64,
        product: GString,
    ) -> VarDictionary {
        respond(self.step(Operation::MixSuperphosphate {
            phosphate: phosphate.to_string(),
            phosphate_kg: phosphate_grams * 1e-3,
            acid: acid.to_string(),
            acid_kg: acid_grams * 1e-3,
            product: product.to_string(),
        }))
    }

    #[func]
    fn cure_superphosphate(&mut self, lot: GString, days: f64) -> VarDictionary {
        respond(self.step(Operation::CureSuperphosphate {
            lot: lot.to_string(),
            days,
        }))
    }

    #[func]
    fn combine_ammonia_feeds(&mut self, from: GString, into: GString, grams: f64) -> VarDictionary {
        respond(self.step(Operation::CombineAmmoniaFeeds {
            from: from.to_string(),
            into: into.to_string(),
            mass_kg: grams * 1e-3,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn crystallize_ammonium_sulfate(
        &mut self,
        liquor: GString,
        liquor_grams: f64,
        acid: GString,
        acid_grams: f64,
        crystals: GString,
        mother_liquor: GString,
        evaporate_water_share: f64,
        crystallization_temperature_c: f64,
        contact_ntu: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::CrystallizeAmmoniumSulfate {
            liquor: liquor.to_string(),
            liquor_kg: liquor_grams * 1e-3,
            acid: acid.to_string(),
            acid_kg: acid_grams * 1e-3,
            crystals: crystals.to_string(),
            mother_liquor: mother_liquor.to_string(),
            settings: AmmoniumSulfateSettings {
                evaporate_water_share,
                crystallization_temperature_k: crystallization_temperature_c + CELSIUS_ZERO_K,
                contact_ntu,
            },
        }))
    }

    #[func]
    fn extract_phosphorus(
        &mut self,
        sample: GString,
        sample_grams: f64,
        extract: GString,
        mode_code: GString,
        acid_h_mol: f64,
    ) -> VarDictionary {
        respond((|| {
            let mode = extraction_mode(&mode_code.to_string(), acid_h_mol)
                .ok_or(Fail::Code("unknown_mode"))?;
            self.step(Operation::ExtractPhosphorus {
                sample: sample.to_string(),
                sample_kg: sample_grams * 1e-3,
                extract: extract.to_string(),
                mode,
            })
        })())
    }

    #[func]
    fn precipitate_phosphorus(
        &mut self,
        extract: GString,
        precipitate: GString,
        magnesia_mg_mol: f64,
        ammonia_nh3_mol: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::PrecipitatePhosphorus {
            extract: extract.to_string(),
            precipitate: precipitate.to_string(),
            magnesia_mg_mol,
            ammonia_nh3_mol,
        }))
    }

    #[func]
    fn ignite_pyrophosphate(
        &mut self,
        precipitate: GString,
        ignited: GString,
        temperature_c: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::IgnitePyrophosphate {
            precipitate: precipitate.to_string(),
            ignited: ignited.to_string(),
            temperature_k: temperature_c + CELSIUS_ZERO_K,
        }))
    }

    #[func]
    fn calculate_phosphorus_fraction(
        &mut self,
        pyrophosphate_grams: f64,
        sample_grams: f64,
        as_p2o5: bool,
    ) -> VarDictionary {
        respond(self.step(Operation::CalculatePhosphorusFraction {
            pyrophosphate_kg: pyrophosphate_grams * 1e-3,
            sample_kg: sample_grams * 1e-3,
            as_p2o5,
        }))
    }

    #[func]
    fn titrate_acid(&mut self, lot: GString, sample_grams: f64) -> VarDictionary {
        respond(self.step(Operation::TitrateFertilizerAcid {
            lot: lot.to_string(),
            sample_kg: sample_grams * 1e-3,
        }))
    }

    #[func]
    fn observe(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::ObserveFertilizer {
            lot: lot.to_string(),
        }))
    }

    #[func]
    fn weigh(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::WeighLot {
            lot: lot.to_string(),
            instrument: fertilizer::BALANCE.into(),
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

impl FertilizerSession {
    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.live_lab = lab;
        self.file = file;
        Ok(public_state(self.live_lab.as_ref()))
    }
}

fn restore(input: &str) -> Result<(FertilizerFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("fertilizer archive too large".to_string().into());
    }
    let file: FertilizerFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid fertilizer archive".to_string().into());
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
        Err(Fail::Code(code)) => dictionary(json!({"ok": false, "error": {"kind": "fertilizer",
            "code": code,
            "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}})),
        Err(Fail::Other(error)) => {
            godot_warn!("ACID2b diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Fertilizer",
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
                assert_eq!(lab.state(), &before, "a refusal leaves the bench unchanged");
                c
            }
            Err(Fail::Other(m)) => panic!("internal: {m}"),
            Ok(v) => panic!("unexpectedly succeeded: {v}"),
        }
    }

    #[test]
    fn public_state_holds_no_composition_codes_refusals_and_restores() {
        let mut lab = fertilizer::fertilizer_lab(11).unwrap();

        // Out-of-range generator temperature -> refusal code, bench unchanged.
        assert_eq!(
            code(
                &mut lab,
                Operation::GenerateHclGas {
                    salt: fertilizer::SALT.into(),
                    salt_kg: 0.10,
                    acid: fertilizer::CHAMBER_ACID.into(),
                    acid_kg: 0.14,
                    residue: fertilizer::SALT_CAKE.into(),
                    off_gas: fertilizer::HCL_GAS.into(),
                    settings: HclGeneratorSettings {
                        temperature_k: 25.0 + CELSIUS_ZERO_K,
                        hold_s: 1800.0,
                    },
                },
            ),
            "generator_temperature"
        );

        // Run valid HCl generation and absorption.
        run(
            &mut lab,
            Operation::GenerateHclGas {
                salt: fertilizer::SALT.into(),
                salt_kg: 0.10,
                acid: fertilizer::CHAMBER_ACID.into(),
                acid_kg: 0.14,
                residue: fertilizer::SALT_CAKE.into(),
                off_gas: fertilizer::HCL_GAS.into(),
                settings: HclGeneratorSettings {
                    temperature_k: 550.0 + CELSIUS_ZERO_K,
                    hold_s: 3600.0,
                },
            },
        );
        let abs_out = run(
            &mut lab,
            Operation::AbsorbHclGas {
                gas: fertilizer::HCL_GAS.into(),
                absorbent: fertilizer::WATER.into(),
                absorbent_kg: 0.15,
                recovered_acid: fertilizer::HYDROCHLORIC_ACID.into(),
                residual_gas: fertilizer::TAIL_GAS.into(),
                settings: HclAbsorptionSettings {
                    inlet_temperature_k: 20.0 + CELSIUS_ZERO_K,
                    cooling_conductance_w_per_k: 50.0,
                    contact_ntu: 4.0,
                },
            },
        );
        let state_text = serde_json::to_string(&abs_out).unwrap();
        // Public output never discloses chemical formulas or true compositions.
        for forbidden in ["Ca5(PO4)3F", "H2SO4", "Na2SO4", "(NH4)2SO4", "Mg2P2O7"] {
            assert!(
                !state_text.contains(forbidden),
                "leaked {forbidden}: {state_text}"
            );
        }

        // Superphosphate mixing and curing refusal vs success.
        assert_eq!(
            code(
                &mut lab,
                Operation::MixSuperphosphate {
                    phosphate: fertilizer::SALT.into(),
                    phosphate_kg: 0.10,
                    acid: fertilizer::CHAMBER_ACID.into(),
                    acid_kg: 0.10,
                    product: fertilizer::SUPERPHOSPHATE.into(),
                },
            ),
            "not_phosphate_feed"
        );
        run(
            &mut lab,
            Operation::MixSuperphosphate {
                phosphate: fertilizer::FL_PHOSPHATE_ROCK.into(),
                phosphate_kg: 0.20,
                acid: fertilizer::CHAMBER_ACID.into(),
                acid_kg: 0.20,
                product: fertilizer::SUPERPHOSPHATE.into(),
            },
        );
        assert_eq!(
            code(
                &mut lab,
                Operation::CureSuperphosphate {
                    lot: fertilizer::SUPERPHOSPHATE.into(),
                    days: 0.0,
                },
            ),
            "curing_days"
        );
        run(
            &mut lab,
            Operation::CureSuperphosphate {
                lot: fertilizer::SUPERPHOSPHATE.into(),
                days: 14.0,
            },
        );

        // Gravimetric phosphorus analysis and ignition temperature check.
        run(
            &mut lab,
            Operation::ExtractPhosphorus {
                sample: fertilizer::SUPERPHOSPHATE.into(),
                sample_kg: 0.010,
                extract: fertilizer::EXTRACT.into(),
                mode: ExtractionMode::Citrate,
            },
        );
        run(
            &mut lab,
            Operation::PrecipitatePhosphorus {
                extract: fertilizer::EXTRACT.into(),
                precipitate: fertilizer::PRECIPITATE.into(),
                magnesia_mg_mol: 0.10,
                ammonia_nh3_mol: 0.20,
            },
        );
        assert_eq!(
            code(
                &mut lab,
                Operation::IgnitePyrophosphate {
                    precipitate: fertilizer::PRECIPITATE.into(),
                    ignited: fertilizer::IGNITED.into(),
                    temperature_k: 400.0 + CELSIUS_ZERO_K,
                },
            ),
            "ignition_temperature"
        );
        run(
            &mut lab,
            Operation::IgnitePyrophosphate {
                precipitate: fertilizer::PRECIPITATE.into(),
                ignited: fertilizer::IGNITED.into(),
                temperature_k: 700.0 + CELSIUS_ZERO_K,
            },
        );

        // Archive round-trip and replay verification.
        let file = FertilizerFile {
            serial: 1,
            experiment: Some(lab.record()),
        };
        let encoded = serde_json::to_string(&file).unwrap();
        let (_, restored) = restore(&encoded).unwrap();
        assert_eq!(restored.unwrap().state(), lab.state());
    }
}
