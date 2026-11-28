//! ELEC1b electrochemistry bench Godot orchestration boundary (`ElecSession`):
//! - Dissolve sulfate salts into aqueous electrolyte lots;
//! - Assemble Daniell cells (`Zn | ZnSO4 || CuSO4 | Cu`) and electrolysis /
//!   copper coulometer cells;
//! - Measure open-circuit voltage of single, series, or parallel Daniell banks;
//! - Discharge Daniell banks under constant current or resistor load;
//! - Drive water electrolysis or copper deposition from a Daniell battery bank
//!   or laboratory DC power supply, with optional H2/O2 gas collection;
//! - Weigh cell electrodes, measure gas burette volume, calibrate meters,
//!   observe qualitatively, and disassemble cells back into bench lots.
//!
//! Returns numbers, refusal codes, qualitative observation enums, and container
//! IDs only, plus operation duration (`seconds`) for RT1. Backend evaluations,
//! formulas, and exact internal compositions stay in the replay-validated
//! archive and are never exposed.

use chemifacta_core::electro::cell::{BatteryLoadMode, ElectrolysisDriveMode, ThermalMode};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Operation,
    electro::{self, ElectroCellSlot, ElectrodeSide, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ElecFile {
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
pub(crate) struct ElecSession {
    file: ElecFile,
    live_lab: Option<Lab>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for ElecSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: ElecFile::default(),
            live_lab: None,
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Map a bench `LabError` to a stable refusal code for ELEC1c screens
/// (`None`: internal error).
pub(crate) fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&["requested mass exceeds the lot", "does not exist"]) {
            "short"
        } else if has(&[
            "temperature outside the aqueous electrochemical cell range",
            "temperature out of",
        ]) {
            "temperature_range"
        } else if has(&["pressure outside the laboratory gas/electrolyte range"]) {
            "pressure_range"
        } else if has(&["exceeds the conductivity/activity model range"]) {
            "concentration_range"
        } else if has(&["chloride-bearing electrolytes"]) {
            "unsupported_chloride"
        } else if has(&[
            "Daniell cell anode must be metallic zinc",
            "Daniell cell cathode must be metallic copper",
            "zinc anode electrolysis is not configured",
            "single pure solid electrode material",
        ]) {
            "invalid_electrode"
        } else if has(&[
            "electrolyte lot contains",
            "dissolution solvent must contain liquid water",
            "dissolution solute must contain",
            "not electrically neutral",
            "unsupported electrolyte solution",
            "component outside the electrochemistry model",
        ]) {
            "invalid_electrolyte"
        } else if has(&[
            "duplicate cell",
            "battery bank requires",
            "not a Daniell battery cell",
            "must be an electrolysis cell",
        ]) {
            "invalid_circuit"
        } else if has(&[
            "exceeds Daniell battery short-circuit",
            "exceeds battery limit",
            "target current density",
        ]) {
            "current_limit"
        } else if has(&[
            "gas collector lot",
            "distinct gas collectors",
            "distinct destination containers",
            "is not empty",
        ]) {
            "occupied_or_collector"
        } else if has(&[
            "electrode area and gap must be positive",
            "resistance must be nonnegative",
            "duration must be",
            "nonnegative",
            "finite",
        ]) {
            "invalid_setting"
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

pub(crate) fn parse_thermal_mode(code: &str) -> Option<ThermalMode> {
    match code {
        "isothermal" => Some(ThermalMode::Isothermal),
        "adiabatic" => Some(ThermalMode::Adiabatic),
        _ => None,
    }
}

pub(crate) fn parse_electrode_side(code: &str) -> Option<ElectrodeSide> {
    match code {
        "anode" => Some(ElectrodeSide::Anode),
        "cathode" => Some(ElectrodeSide::Cathode),
        _ => None,
    }
}

fn parse_battery_topology_json(json_str: &str) -> Result<Vec<Vec<String>>, Fail> {
    serde_json::from_str::<Vec<Vec<String>>>(json_str).map_err(|_| Fail::Code("invalid_circuit"))
}

/// Containers and assembled cells on the bench: IDs and public tags/modes
/// only (never compositions, internal amounts, or concentrations).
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
    let cells: Vec<Value> = state
        .electro_cells
        .iter()
        .map(|(id, slot)| match slot {
            ElectroCellSlot::Daniell(c) => json!({
                "id": id,
                "kind": "daniell",
                "area_m2": c.area_m2,
                "gap_m": c.gap_m,
                "thermal_mode": c.thermal_mode,
            }),
            ElectroCellSlot::Electrolysis(c) => json!({
                "id": id,
                "kind": "electrolysis",
                "area_m2": c.area_m2,
                "gap_m": c.gap_m,
                "stirred": c.stirred,
                "thermal_mode": c.thermal_mode,
            }),
        })
        .collect();
    json!({
        "ok": true,
        "bench": {
            "elapsed_s": state.elapsed_s,
            "lots": lots,
            "cells": cells
        }
    })
}

impl ElecSession {
    fn fresh_bench(&mut self) -> Result<(), Fail> {
        let serial = self
            .file
            .serial
            .checked_add(1)
            .ok_or_else(|| "experiment ID overflow".to_string())?;
        let lab = electro::electro_lab(serial).map_err(reason)?;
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
            json!({
                "container": m.vessel,
                "instrument": m.instrument,
                "value": m.value,
                "unit": m.unit,
                "standard_uncertainty": m.standard_uncertainty,
                "maximum_error": m.maximum_error,
                "resolution": m.resolution,
                "calibration": m.calibration
            })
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
impl ElecSession {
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

    #[func]
    fn prepare_solution(
        &mut self,
        solvent: GString,
        solvent_grams: f64,
        salt: GString,
        salt_grams: f64,
        into: GString,
    ) -> VarDictionary {
        respond(self.step(Operation::PrepareElectroSolution {
            solvent: solvent.to_string(),
            solvent_kg: solvent_grams * 1e-3,
            salt: salt.to_string(),
            salt_kg: salt_grams * 1e-3,
            into: into.to_string(),
        }))
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn assemble_daniell_cell(
        &mut self,
        id: GString,
        zinc_stock: GString,
        zinc_grams: f64,
        copper_stock: GString,
        copper_grams: f64,
        anolyte_stock: GString,
        anolyte_grams: f64,
        catholyte_stock: GString,
        catholyte_grams: f64,
        area_cm2: f64,
        gap_cm: f64,
        diaphragm_ohm: f64,
        thermal_mode_code: GString,
    ) -> VarDictionary {
        respond((|| {
            let thermal_mode = parse_thermal_mode(&thermal_mode_code.to_string())
                .ok_or(Fail::Code("unknown_mode"))?;
            self.step(Operation::AssembleDaniellCell {
                id: id.to_string(),
                zinc_stock: zinc_stock.to_string(),
                zinc_kg: zinc_grams * 1e-3,
                copper_stock: copper_stock.to_string(),
                copper_kg: copper_grams * 1e-3,
                anolyte_stock: anolyte_stock.to_string(),
                anolyte_kg: anolyte_grams * 1e-3,
                catholyte_stock: catholyte_stock.to_string(),
                catholyte_kg: catholyte_grams * 1e-3,
                area_m2: area_cm2 * 1e-4,
                gap_m: gap_cm * 1e-2,
                diaphragm_ohm,
                thermal_mode,
            })
        })())
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn assemble_electrolysis_cell(
        &mut self,
        id: GString,
        anode_stock: GString,
        anode_grams: f64,
        cathode_stock: GString,
        cathode_grams: f64,
        bath_stock: GString,
        bath_grams: f64,
        area_cm2: f64,
        gap_cm: f64,
        stirred: bool,
        thermal_mode_code: GString,
    ) -> VarDictionary {
        respond((|| {
            let thermal_mode = parse_thermal_mode(&thermal_mode_code.to_string())
                .ok_or(Fail::Code("unknown_mode"))?;
            self.step(Operation::AssembleElectrolysisCell {
                id: id.to_string(),
                anode_stock: anode_stock.to_string(),
                anode_kg: anode_grams * 1e-3,
                cathode_stock: cathode_stock.to_string(),
                cathode_kg: cathode_grams * 1e-3,
                bath_stock: bath_stock.to_string(),
                bath_kg: bath_grams * 1e-3,
                area_m2: area_cm2 * 1e-4,
                gap_m: gap_cm * 1e-2,
                stirred,
                thermal_mode,
            })
        })())
    }

    #[func]
    fn measure_open_circuit_voltage(
        &mut self,
        strings_json: GString,
        wiring_ohm: f64,
    ) -> VarDictionary {
        respond((|| {
            let strings = parse_battery_topology_json(&strings_json.to_string())?;
            self.step(Operation::MeasureOpenCircuitVoltage {
                strings,
                wiring_ohm,
            })
        })())
    }

    #[func]
    fn discharge_battery_resistor(
        &mut self,
        strings_json: GString,
        wiring_ohm: f64,
        resistance_ohm: f64,
        duration_s: f64,
    ) -> VarDictionary {
        respond((|| {
            let strings = parse_battery_topology_json(&strings_json.to_string())?;
            self.step(Operation::DischargeDaniellBattery {
                strings,
                wiring_ohm,
                load_mode: BatteryLoadMode::ExternalResistor { resistance_ohm },
                duration_s,
            })
        })())
    }

    #[func]
    fn discharge_battery_current(
        &mut self,
        strings_json: GString,
        wiring_ohm: f64,
        current_a: f64,
        duration_s: f64,
    ) -> VarDictionary {
        respond((|| {
            let strings = parse_battery_topology_json(&strings_json.to_string())?;
            self.step(Operation::DischargeDaniellBattery {
                strings,
                wiring_ohm,
                load_mode: BatteryLoadMode::ConstantCurrent { current_a },
                duration_s,
            })
        })())
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn electrolyze_with_battery(
        &mut self,
        cell: GString,
        strings_json: GString,
        wiring_ohm: f64,
        duration_s: f64,
        h2_collector: GString,
        o2_collector: GString,
    ) -> VarDictionary {
        respond((|| {
            let strings = parse_battery_topology_json(&strings_json.to_string())?;
            let opt = |s: GString| {
                let st = s.to_string();
                if st.is_empty() { None } else { Some(st) }
            };
            self.step(Operation::ElectrolyzeWithBattery {
                cell: cell.to_string(),
                strings,
                wiring_ohm,
                duration_s,
                h2_collector: opt(h2_collector),
                o2_collector: opt(o2_collector),
            })
        })())
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn electrolyze_constant_voltage(
        &mut self,
        cell: GString,
        voltage_v: f64,
        duration_s: f64,
        h2_collector: GString,
        o2_collector: GString,
    ) -> VarDictionary {
        let opt = |s: GString| {
            let st = s.to_string();
            if st.is_empty() { None } else { Some(st) }
        };
        respond(self.step(Operation::ElectrolyzeWithPowerSupply {
            cell: cell.to_string(),
            drive: ElectrolysisDriveMode::ConstantVoltage { voltage_v },
            duration_s,
            h2_collector: opt(h2_collector),
            o2_collector: opt(o2_collector),
        }))
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn electrolyze_constant_current(
        &mut self,
        cell: GString,
        current_a: f64,
        duration_s: f64,
        h2_collector: GString,
        o2_collector: GString,
    ) -> VarDictionary {
        let opt = |s: GString| {
            let st = s.to_string();
            if st.is_empty() { None } else { Some(st) }
        };
        respond(self.step(Operation::ElectrolyzeWithPowerSupply {
            cell: cell.to_string(),
            drive: ElectrolysisDriveMode::ConstantCurrent { current_a },
            duration_s,
            h2_collector: opt(h2_collector),
            o2_collector: opt(o2_collector),
        }))
    }

    #[func]
    fn weigh_electrode(&mut self, cell: GString, side_code: GString) -> VarDictionary {
        respond((|| {
            let side =
                parse_electrode_side(&side_code.to_string()).ok_or(Fail::Code("unknown_mode"))?;
            self.step(Operation::WeighElectroElectrode {
                cell: cell.to_string(),
                side,
            })
        })())
    }

    #[func]
    fn measure_gas_volume(&mut self, gas_lot: GString, wet_over_water: bool) -> VarDictionary {
        respond(self.step(Operation::MeasureElectroGasVolume {
            gas_lot: gas_lot.to_string(),
            wet_over_water,
        }))
    }

    #[func]
    fn disassemble_cell(
        &mut self,
        cell: GString,
        anode_out: GString,
        cathode_out: GString,
        anolyte_out: GString,
        catholyte_out: GString,
    ) -> VarDictionary {
        let cath_opt = {
            let s = catholyte_out.to_string();
            if s.is_empty() { None } else { Some(s) }
        };
        respond(self.step(Operation::DisassembleElectroCell {
            cell: cell.to_string(),
            anode_out: anode_out.to_string(),
            cathode_out: cathode_out.to_string(),
            anolyte_out: anolyte_out.to_string(),
            catholyte_out: cath_opt,
        }))
    }

    #[func]
    fn observe(&mut self, target: GString) -> VarDictionary {
        respond(self.step(Operation::ObserveElectro {
            target: target.to_string(),
        }))
    }

    #[func]
    fn calibrate_meter(&mut self, instrument: GString, systematic_bias: f64) -> VarDictionary {
        respond(self.step(Operation::Calibrate {
            instrument: instrument.to_string(),
            systematic_bias,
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

impl ElecSession {
    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.live_lab = lab;
        self.file = file;
        Ok(public_state(self.live_lab.as_ref()))
    }
}

fn restore(input: &str) -> Result<(ElecFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("electro archive too large".to_string().into());
    }
    let file: ElecFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid electro archive".to_string().into());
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
        Err(Fail::Code(code)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "electro",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("ELEC1b diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "Electro",
                    "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")
                }
            }))
        }
    }
}

fn dictionary(value: Value) -> VarDictionary {
    crate::lab_session::dictionary(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_core::electro::params::params;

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
    fn public_state_codes_refusals_without_leaks_and_restores_via_replay() {
        let mut lab = electro::electro_lab(17).unwrap();
        let d = &params().unwrap().cell_defaults;

        // Chloride electrolyte rejected in ELEC1b cell with clean code & untouched state
        assert_eq!(
            code(
                &mut lab,
                Operation::AssembleElectrolysisCell {
                    id: "bad-kcl".into(),
                    anode_stock: electro::PLATINUM_STRIP.into(),
                    anode_kg: 0.01,
                    cathode_stock: electro::PLATINUM_STRIP.into(),
                    cathode_kg: 0.01,
                    bath_stock: electro::KCL_1M.into(),
                    bath_kg: 0.1,
                    area_m2: d.electrolysis_area_m2,
                    gap_m: d.electrolysis_gap_m,
                    stirred: false,
                    thermal_mode: ThermalMode::Isothermal,
                },
            ),
            "unsupported_chloride"
        );

        // Wrong electrode polarity for Daniell cell
        assert_eq!(
            code(
                &mut lab,
                Operation::AssembleDaniellCell {
                    id: "bad-dan".into(),
                    zinc_stock: electro::COPPER_PLATE.into(),
                    zinc_kg: 0.02,
                    copper_stock: electro::COPPER_PLATE.into(),
                    copper_kg: 0.02,
                    anolyte_stock: electro::ZNSO4_1M.into(),
                    anolyte_kg: 0.1,
                    catholyte_stock: electro::CUSO4_1M.into(),
                    catholyte_kg: 0.1,
                    area_m2: d.daniell_area_m2,
                    gap_m: d.daniell_gap_m,
                    diaphragm_ohm: d.daniell_diaphragm_ohm,
                    thermal_mode: ThermalMode::Isothermal,
                },
            ),
            "invalid_electrode"
        );

        // Build two Daniell cells & drive a Pt water electrolysis cell
        for id in ["d1", "d2"] {
            run(
                &mut lab,
                Operation::AssembleDaniellCell {
                    id: id.into(),
                    zinc_stock: electro::ZINC_PLATE.into(),
                    zinc_kg: 0.04,
                    copper_stock: electro::COPPER_PLATE.into(),
                    copper_kg: 0.04,
                    anolyte_stock: electro::ZNSO4_1M.into(),
                    anolyte_kg: 0.2,
                    catholyte_stock: electro::CUSO4_1M.into(),
                    catholyte_kg: 0.2,
                    area_m2: d.daniell_area_m2,
                    gap_m: d.daniell_gap_m,
                    diaphragm_ohm: d.daniell_diaphragm_ohm,
                    thermal_mode: ThermalMode::Isothermal,
                },
            );
        }
        // Duplicate cell in circuit rejected cleanly
        assert_eq!(
            code(
                &mut lab,
                Operation::MeasureOpenCircuitVoltage {
                    strings: vec![vec!["d1".into(), "d1".into()]],
                    wiring_ohm: 0.0,
                },
            ),
            "invalid_circuit"
        );

        run(
            &mut lab,
            Operation::AssembleElectrolysisCell {
                id: "h2o".into(),
                anode_stock: electro::PLATINUM_STRIP.into(),
                anode_kg: 0.015,
                cathode_stock: electro::PLATINUM_STRIP.into(),
                cathode_kg: 0.015,
                bath_stock: electro::H2SO4_1M.into(),
                bath_kg: 0.2,
                area_m2: d.electrolysis_area_m2,
                gap_m: d.electrolysis_gap_m,
                stirred: false,
                thermal_mode: ThermalMode::Adiabatic,
            },
        );
        let run_out = run(
            &mut lab,
            Operation::ElectrolyzeWithBattery {
                cell: "h2o".into(),
                strings: vec![vec!["d1".into(), "d2".into()]],
                wiring_ohm: 0.02,
                duration_s: 90.0,
                h2_collector: Some("coll-h2".into()),
                o2_collector: Some("coll-o2".into()),
            },
        );
        let text = serde_json::to_string(&run_out).unwrap();
        for forbidden in ["Cu^2+", "Zn^2+", "SO4^2-", "H2SO4", "kappa_s_per_m"] {
            assert!(!text.contains(forbidden), "leaked {forbidden}: {text}");
        }

        // Archive export & replay validation on restore
        let file = ElecFile {
            serial: 1,
            experiment: Some(lab.record()),
        };
        let encoded = serde_json::to_string(&file).unwrap();
        let (_, restored) = restore(&encoded).unwrap();
        assert_eq!(restored.unwrap().state(), lab.state());
    }
}
