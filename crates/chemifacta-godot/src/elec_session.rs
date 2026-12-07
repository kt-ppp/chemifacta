//! ELEC1b / ELEC1c electrochemistry Godot orchestration boundary
//! (`ElecSession`) for the screen 「電気の実験」:
//! - Dissolve blue or white vitriol into water or an electrolyte (「液をつくる」);
//! - Assemble Daniell cells (`Zn | ZnSO4 || CuSO4 | Cu`) and electrolysis /
//!   copper deposition cells;
//! - Measure the open-circuit voltage of the newest Daniell cell, discharge it
//!   across a resistor, drive the newest electrolysis cell from the newest
//!   Daniell cells (in series or in parallel) or from the bench power supply
//!   (constant current), always collecting the gases;
//! - Weigh both electrodes, measure both collected gases over water, calibrate
//!   an instrument, observe qualitatively and take a cell apart;
//! - Draft step execution (`work_now`, `start_work`, `poll_work`,
//!   `start_estimate`, `poll_estimate`, `discard_estimate`) and notebook claim
//!   binding, as the other experiment panels.
//!
//! Returns readings, refusal codes, qualitative observation enums and
//! container IDs only, plus the operation duration (`seconds`) for RT1.
//! Backend evaluations, formulas and exact compositions stay in the
//! replay-validated archive and are never exposed.

use std::sync::OnceLock;

use chemifacta_core::{
    electro::{
        ATMOSPHERIC_PRESSURE_PA,
        cell::{BatteryLoadMode, ElectrolysisDriveMode, ThermalMode},
        params::params,
    },
    element::ElementTable,
};
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation,
    RecordedStep, Unit,
    electro::{self, ElectroCellSlot, ElectroObservation, ElectrodeSide, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::background::{Background, Tickets};

mod copper;

type Work = Background<Result<(String, Vec<String>), Fail>>;

const PREFIX: &str = "elec";
/// Lead resistance of the bench wiring, ohm (the cells' own diaphragm and
/// contact resistances are in ELEC1b's cell defaults).
const WIRING_OHM: f64 = 0.0;
/// Most Daniell cells one battery may join.
const MAXIMUM_BATTERY_CELLS: u32 = 12;

fn elements() -> &'static ElementTable {
    static TABLE: OnceLock<ElementTable> = OnceLock::new();
    TABLE.get_or_init(|| ElementTable::builtin().expect("bundled element table"))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    #[serde(default)]
    action: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ElecFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    #[serde(default)]
    claim: Option<u64>,
    #[serde(default)]
    works: Vec<WorkBatch>,
}

/// One step in an ELEC1c draft (`work_now`, `start_work`, `start_estimate`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// 「液をつくる」: `salt_grams` of a crystal into `solvent_grams` of water
    /// or an electrolyte.
    PrepareSolution {
        solvent: String,
        solvent_grams: f64,
        salt: String,
        salt_grams: f64,
    },
    /// 「ダニエル電池を組む」.
    AssembleDaniell {
        zinc: String,
        zinc_grams: f64,
        copper: String,
        copper_grams: f64,
        anolyte: String,
        anolyte_grams: f64,
        catholyte: String,
        catholyte_grams: f64,
    },
    /// 「電気分解の槽を組む」.
    AssembleElectrolysis {
        anode: String,
        anode_grams: f64,
        cathode: String,
        cathode_grams: f64,
        bath: String,
        bath_grams: f64,
    },
    /// 「電池の電圧を測る」 (the newest Daniell cell, circuit open).
    MeasureVoltage,
    /// 「電池で電流を流す」 (the newest Daniell cell across a resistor).
    Discharge {
        minutes: f64,
        resistance_ohm: f64,
    },
    /// 「電池で電気分解する」 (the newest `cells` Daniell cells).
    ElectrolyzeBattery {
        cells: u32,
        series: bool,
        minutes: f64,
    },
    /// 「電源で電気分解する」 (constant current).
    ElectrolyzeSupply {
        current_a: f64,
        minutes: f64,
    },
    /// 「電極を量る」: both electrodes of the newest cell (`auto:battery`,
    /// `auto:electrolysis`).
    WeighElectrodes {
        cell: String,
    },
    /// 「気体の量を測る」: the newest collected gases, over water.
    MeasureGas,
    /// 「槽をばらす」: the newest cell (`auto:battery`, `auto:electrolysis`).
    Disassemble {
        cell: String,
    },
    /// 「観察する」: the newest cell (`auto:…`) or a lot.
    Observe {
        target: String,
    },
    /// 「校正する」.
    Calibrate {
        instrument: String,
    },
    /// MET2S-1 「浸出と置換の槽に入れる」: solids (the ore, the scrap iron) and
    /// liquids (water, oil of vitriol, a liquor), each `(stock or lot, grams)`.
    WetCharge {
        solids: Vec<(String, f64)>,
        liquids: Vec<(String, f64)>,
    },
    /// 「足す」: one more stock into the newest tank.
    WetAdd {
        stock: String,
        grams: f64,
    },
    /// 「かき混ぜて置く」: the newest tank open to the air for `hours`.
    WetRun {
        hours: f64,
    },
    /// 「液と固体を分ける」.
    WetSeparate,
    /// 「液を分析する」 / 「固体を分析する」: a sample (grams) of a lot.
    WetAssayLiquor {
        lot: String,
        grams: f64,
    },
    WetAssaySolid {
        lot: String,
        grams: f64,
    },
    /// MET2S-1 「炉床に入れる」: a metal stock and the flux sand (grams), the
    /// hearth at `temperature_c`.
    FireCharge {
        stock: String,
        grams: f64,
        sand_grams: f64,
        temperature_c: f64,
    },
    /// 「足す」.
    FireAdd {
        stock: String,
        grams: f64,
    },
    /// 「空気を吹き込む」 (`air`) / 「そのまま保つ」.
    FireBlow {
        minutes: f64,
        air: bool,
    },
    /// 「さおを入れる」: wood pole (grams).
    FirePole {
        grams: f64,
    },
    /// 「スラグをすくう」.
    FireSkim,
    /// 「金属を採る」 (grams).
    FireSample {
        grams: f64,
    },
    /// 「陽極に鋳る」.
    FireCast,
    /// 「試料を分析する」.
    FireAssay {
        lot: String,
        grams: f64,
    },
    /// MET2S-1 「浴をつくる」: copper and free acid in g/L.
    BathPrepare {
        copper_g_per_l: f64,
        acid_g_per_l: f64,
    },
    /// 「槽を組む」: an anode (grams of a stock or a lot), the starter sheet
    /// and the newest bath, the plates `gap_cm` apart.
    CellAssemble {
        anode: String,
        anode_grams: f64,
        gap_cm: f64,
    },
    /// 「電気を流す」: current density (A/m²), hours, bath temperature (℃).
    CellRun {
        density_a_per_m2: f64,
        hours: f64,
        temperature_c: f64,
    },
    /// 「槽をばらす」 for the refining cell (the slime is weighed).
    CellDisassemble,
    /// 「浴を分析する」 / 「固体を分析する」.
    BathAssay {
        lot: String,
        grams: f64,
    },
    CellSolidAssay {
        lot: String,
        grams: f64,
    },
}

#[derive(Debug)]
enum Fail {
    Code(&'static str),
    /// A refusal that names a window of ℃ (`low_c`, `high_c`).
    Window(&'static str, f64, f64),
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
    work: Option<Work>,
    estimates: Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for ElecSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: ElecFile::default(),
            live_lab: None,
            work: None,
            estimates: Tickets::default(),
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
    if let Some(copper) = copper::refusal(&error) {
        return copper;
    }
    match refusal(&error) {
        Some(code) => Fail::Code(code),
        None => Fail::Other(error.to_string()),
    }
}

fn ensure_lab<'a>(file: &mut ElecFile, live_lab: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live_lab.is_none() {
        let lab = match &file.experiment {
            Some(record) => Lab::replay(record).map_err(reason)?,
            None => {
                let lab = chemifacta_lab::copper_panel::panel_lab(1).map_err(reason)?;
                file.experiment = Some(lab.record());
                lab
            }
        };
        *live_lab = Some(lab);
    }
    live_lab
        .as_mut()
        .ok_or_else(|| Fail::Other("no electricity bench".into()))
}

/// Execute `op`; the IDs it names were made with `file.serial + 1`, which
/// becomes the file's serial.
fn execute_on(file: &mut ElecFile, live_lab: &mut Option<Lab>, op: Operation) -> Result<(), Fail> {
    let lab = ensure_lab(file, live_lab)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    file.serial += 1;
    Ok(())
}

fn new_id(file: &ElecFile, tag: &str) -> String {
    format!("{PREFIX}-{tag}-{}", file.serial + 1)
}

fn steps(file: &ElecFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps)
}

fn lot_kg(lab: &Lab, id: &str) -> Option<f64> {
    lab.state().lots.get(id)?.mass_kg(elements()).ok()
}

/// Tag of a bench container ID (`elec-zinc-plate` -> `"zinc_plate"`,
/// `elec-prepared-5` -> `"prepared"`).
fn tag_of(id: &str) -> &str {
    match id {
        electro::ZINC_PLATE => "zinc_plate",
        electro::COPPER_PLATE => "copper_plate",
        electro::PLATINUM_STRIP => "platinum_strip",
        electro::GRAPHITE_ROD => "graphite_rod",
        electro::CUSO4_1M => "cuso4_1m",
        electro::CUSO4_05M => "cuso4_05m",
        electro::CUSO4_005M => "cuso4_005m",
        electro::ZNSO4_1M => "znso4_1m",
        electro::H2SO4_1M => "h2so4_1m",
        electro::NA2SO4_05M => "na2so4_05m",
        electro::K2SO4_05M => "k2so4_05m",
        electro::KCL_1M => "kcl_1m",
        electro::WATER => "water",
        electro::CHALCANTHITE => "chalcanthite",
        electro::GOSLARITE => "goslarite",
        // MET2S-1: the copper benches' stocks are named by their own IDs.
        _ if id.starts_with("cw-") || id.starts_with("cf-") || id.starts_with("cr-") => id,
        _ => {
            let mut parts = id.split('-');
            if parts.next() == Some(PREFIX) {
                parts.next().unwrap_or("")
            } else {
                ""
            }
        }
    }
}

fn serial_of(id: &str) -> u64 {
    id.rsplit('-')
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
}

fn cell_kind(slot: &ElectroCellSlot) -> &'static str {
    match slot {
        ElectroCellSlot::Daniell(_) => "battery",
        ElectroCellSlot::Electrolysis(_) => "electrolysis",
        // The ELEC2b salt cell is not part of this panel's bench.
        ElectroCellSlot::Diaphragm(_) => "diaphragm",
        // MET2S-1: the copper cells are the copper tab's.
        ElectroCellSlot::Refining(_) => "refining",
        // The MET2a wet copper tank is not part of this panel's bench either.
        ElectroCellSlot::WetCopper(_) => "wet-copper",
        // The MET2b fire-refining hearth is not part of this panel's bench either.
        ElectroCellSlot::CopperFire(_) => "copper-fire",
        // The ADV1b lead-acid cell is not part of this panel's bench (its panel is later).
        ElectroCellSlot::Accumulator(_) => "accumulator",
        // The ELEC4b aluminium cell is not part of this panel's bench either (its panel is later).
        ElectroCellSlot::Smelter(_) => "smelter",
        // The ADV1c photographic bench has no panel yet (its screens are later).
        ElectroCellSlot::Photo(_) => "photo",
        // The ADV1f dry cell has no panel yet (its screens are later).
        ElectroCellSlot::DryCell(_) => "dry-cell",
        ElectroCellSlot::NickelIron(_) => "nickel-iron",
        // The ADV1f-3 emulsion has no panel yet either.
        ElectroCellSlot::Emulsion(_) => "emulsion",
    }
}

/// The bench's cells of `kind` (`battery`, `electrolysis`), newest first.
fn cells_of(lab: &Lab, kind: &str) -> Vec<String> {
    let mut ids: Vec<&String> = lab
        .state()
        .electro_cells
        .iter()
        .filter(|(_, slot)| cell_kind(slot) == kind)
        .map(|(id, _)| id)
        .collect();
    ids.sort_by_key(|id| std::cmp::Reverse((serial_of(id), (*id).clone())));
    ids.into_iter().cloned().collect()
}

/// The newest cell named by `auto:battery` / `auto:electrolysis`.
fn resolve_cell(lab: &Lab, target: &str) -> Result<String, Fail> {
    let kind = target
        .strip_prefix("auto:")
        .filter(|k| {
            [
                "battery",
                "electrolysis",
                "refining",
                "wet-copper",
                "copper-fire",
            ]
            .contains(k)
        })
        .ok_or(Fail::Code("unknown_mode"))?;
    cells_of(lab, kind)
        .into_iter()
        .next()
        .ok_or(Fail::Code("invalid_circuit"))
}

/// The newest non-empty lot of `tag`.
fn newest_lot(lab: &Lab, tag: &str) -> Option<String> {
    lab.state()
        .lots
        .keys()
        .filter(|id| tag_of(id) == tag && lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
        .max_by_key(|id| serial_of(id))
        .cloned()
}

fn positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

fn require_lot_kg(lab: &Lab, id: &str, grams: f64) -> Result<f64, Fail> {
    if !positive(grams) {
        return Err(Fail::Code("invalid_setting"));
    }
    let available = lot_kg(lab, id).ok_or(Fail::Code("short"))?;
    let kg = grams * 1e-3;
    if kg > available * (1.0 + 1e-9) {
        return Err(Fail::Code("short"));
    }
    Ok(kg.min(available))
}

fn seconds_of(minutes: f64) -> Result<f64, Fail> {
    if minutes.is_finite() && minutes > 0.0 && minutes <= 24.0 * 60.0 {
        Ok(minutes * 60.0)
    } else {
        Err(Fail::Code("invalid_setting"))
    }
}

fn run_step(file: &mut ElecFile, live_lab: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    if copper::is_copper(step) {
        return copper::run(file, live_lab, step);
    }
    let d = params().map_err(reason)?.cell_defaults.clone();
    let lab = ensure_lab(file, live_lab)?;
    let op = match step {
        Step::PrepareSolution {
            solvent,
            solvent_grams,
            salt,
            salt_grams,
        } => Operation::PrepareElectroSolution {
            solvent: solvent.clone(),
            solvent_kg: require_lot_kg(lab, solvent, *solvent_grams)?,
            salt: salt.clone(),
            salt_kg: require_lot_kg(lab, salt, *salt_grams)?,
            into: new_id(file, "prepared"),
        },
        Step::AssembleDaniell {
            zinc,
            zinc_grams,
            copper,
            copper_grams,
            anolyte,
            anolyte_grams,
            catholyte,
            catholyte_grams,
        } => Operation::AssembleDaniellCell {
            id: new_id(file, "daniell"),
            zinc_stock: zinc.clone(),
            zinc_kg: require_lot_kg(lab, zinc, *zinc_grams)?,
            copper_stock: copper.clone(),
            copper_kg: require_lot_kg(lab, copper, *copper_grams)?,
            anolyte_stock: anolyte.clone(),
            anolyte_kg: require_lot_kg(lab, anolyte, *anolyte_grams)?,
            catholyte_stock: catholyte.clone(),
            catholyte_kg: require_lot_kg(lab, catholyte, *catholyte_grams)?,
            area_m2: d.daniell_area_m2,
            gap_m: d.daniell_gap_m,
            diaphragm_ohm: d.daniell_diaphragm_ohm,
            thermal_mode: ThermalMode::Isothermal,
        },
        Step::AssembleElectrolysis {
            anode,
            anode_grams,
            cathode,
            cathode_grams,
            bath,
            bath_grams,
        } => Operation::AssembleElectrolysisCell {
            id: new_id(file, "cell"),
            anode_stock: anode.clone(),
            anode_kg: require_lot_kg(lab, anode, *anode_grams)?,
            cathode_stock: cathode.clone(),
            cathode_kg: require_lot_kg(lab, cathode, *cathode_grams)?,
            bath_stock: bath.clone(),
            bath_kg: require_lot_kg(lab, bath, *bath_grams)?,
            area_m2: d.electrolysis_area_m2,
            gap_m: d.electrolysis_gap_m,
            stirred: false,
            thermal_mode: ThermalMode::Isothermal,
        },
        Step::MeasureVoltage => Operation::MeasureOpenCircuitVoltage {
            strings: vec![vec![resolve_cell(lab, "auto:battery")?]],
            wiring_ohm: WIRING_OHM,
        },
        Step::Discharge {
            minutes,
            resistance_ohm,
        } => {
            if !(resistance_ohm.is_finite() && *resistance_ohm >= 0.0) {
                return Err(Fail::Code("invalid_setting"));
            }
            Operation::DischargeDaniellBattery {
                strings: vec![vec![resolve_cell(lab, "auto:battery")?]],
                wiring_ohm: WIRING_OHM,
                load_mode: BatteryLoadMode::ExternalResistor {
                    resistance_ohm: *resistance_ohm,
                },
                duration_s: seconds_of(*minutes)?,
            }
        }
        Step::ElectrolyzeBattery {
            cells,
            series,
            minutes,
        } => {
            if *cells == 0 || *cells > MAXIMUM_BATTERY_CELLS {
                return Err(Fail::Code("invalid_setting"));
            }
            let cell = resolve_cell(lab, "auto:electrolysis")?;
            let battery: Vec<String> = cells_of(lab, "battery")
                .into_iter()
                .take(*cells as usize)
                .collect();
            if battery.len() < *cells as usize {
                return Err(Fail::Code("invalid_circuit"));
            }
            let strings = if *series {
                vec![battery]
            } else {
                battery.into_iter().map(|id| vec![id]).collect()
            };
            Operation::ElectrolyzeWithBattery {
                cell,
                strings,
                wiring_ohm: WIRING_OHM,
                duration_s: seconds_of(*minutes)?,
                h2_collector: Some(new_id(file, "cathode_gas")),
                o2_collector: Some(new_id(file, "anode_gas")),
            }
        }
        Step::ElectrolyzeSupply { current_a, minutes } => {
            if !positive(*current_a) {
                return Err(Fail::Code("invalid_setting"));
            }
            Operation::ElectrolyzeWithPowerSupply {
                cell: resolve_cell(lab, "auto:electrolysis")?,
                drive: ElectrolysisDriveMode::ConstantCurrent {
                    current_a: *current_a,
                },
                duration_s: seconds_of(*minutes)?,
                h2_collector: Some(new_id(file, "cathode_gas")),
                o2_collector: Some(new_id(file, "anode_gas")),
            }
        }
        Step::WeighElectrodes { cell } => {
            let cell = resolve_cell(lab, cell)?;
            for side in [ElectrodeSide::Cathode, ElectrodeSide::Anode] {
                execute_on(
                    file,
                    live_lab,
                    Operation::WeighElectroElectrode {
                        cell: cell.clone(),
                        side,
                    },
                )?;
            }
            if cell.contains("-refcell-") {
                copper::record_refining_readings(file, live_lab)?;
            }
            return Ok(());
        }
        Step::MeasureGas => {
            let gases: Vec<String> = ["cathode_gas", "anode_gas"]
                .iter()
                .filter_map(|tag| newest_lot(lab, tag))
                .collect();
            if gases.is_empty() {
                return Err(Fail::Code("short"));
            }
            for gas_lot in gases {
                execute_on(
                    file,
                    live_lab,
                    Operation::MeasureElectroGasVolume {
                        gas_lot,
                        wet_over_water: true,
                    },
                )?;
            }
            return Ok(());
        }
        Step::Disassemble { cell } => {
            let id = resolve_cell(lab, cell)?;
            let daniell = cell.as_str() == "auto:battery";
            Operation::DisassembleElectroCell {
                cell: id,
                anode_out: new_id(file, "used_anode"),
                cathode_out: new_id(file, "used_cathode"),
                anolyte_out: new_id(file, "used_anolyte"),
                catholyte_out: daniell.then(|| new_id(file, "used_catholyte")),
            }
        }
        Step::Observe { target } => {
            let target = if target.starts_with("auto:") {
                resolve_cell(lab, target)?
            } else if lot_kg(lab, target).is_some_and(|kg| kg > 0.0) {
                target.clone()
            } else {
                return Err(Fail::Code("short"));
            };
            Operation::ObserveElectro { target }
        }
        Step::Calibrate { instrument } => {
            if !lab.state().instruments.contains_key(instrument) {
                return Err(Fail::Code("unknown_mode"));
            }
            Operation::Calibrate {
                instrument: instrument.clone(),
                systematic_bias: 0.0,
            }
        }
        // The copper items are run above.
        _ => return Err(Fail::Code("unknown_mode")),
    };
    execute_on(file, live_lab, op)
}

fn reading_json(m: &Measurement) -> Value {
    json!({
        "value": m.value,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
        "calibrated": m.calibration == Calibration::Calibrated,
    })
}

fn find(s: &RecordedStep, unit: Unit) -> Option<&Measurement> {
    s.result.measurements.iter().find(|m| m.unit == unit)
}

fn lots_view(lab: &Lab) -> Vec<Value> {
    lab.state()
        .lots
        .iter()
        .filter(|(id, _)| lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
        .map(|(id, lot)| {
            json!({
                "id": id,
                "tag": tag_of(id),
                "kg": lot_kg(lab, id),
                "material": lot.material,
            })
        })
        .collect()
}

fn cells_view(lab: &Lab) -> Vec<Value> {
    let mut out = Vec::new();
    for kind in [
        "battery",
        "electrolysis",
        "wet-copper",
        "copper-fire",
        "refining",
    ] {
        for id in cells_of(lab, kind) {
            out.push(json!({"id": id, "kind": kind}));
        }
    }
    out
}

/// Whether an electrical run logged the high-concentration divalent viscosity
/// approximation warning (`Warning::Electro` inner report warnings).
fn has_viscosity_warning(s: &RecordedStep) -> bool {
    s.result.warnings.iter().any(|w| match w {
        chemifacta_lab::Warning::Electro(e) => match e.as_ref() {
            electro::ElectroEvaluation::DischargeBattery { report, .. } => {
                !report.warnings.is_empty()
            }
            electro::ElectroEvaluation::ElectrolyzeWithBattery {
                report, battery, ..
            } => !report.warnings.is_empty() || !battery.warnings.is_empty(),
            electro::ElectroEvaluation::ElectrolyzeWithPowerSupply { report, .. } => {
                !report.warnings.is_empty()
            }
            _ => false,
        },
        _ => false,
    })
}

/// Readings of a run (voltage, current, charge from the current reading and
/// the time, liquid temperature).
fn run_view(s: &RecordedStep, duration_s: f64) -> Value {
    let current = find(s, Unit::Ampere);
    json!({
        "voltage": find(s, Unit::Volt).map(reading_json),
        "current": current.map(reading_json),
        "charge_c": current.map(|m| m.value * duration_s),
        "temperature": find(s, Unit::Kelvin).map(reading_json),
        "minutes": duration_s / 60.0,
        "viscosity_warning": has_viscosity_warning(s),
    })
}

fn step_action(step: &Step) -> &'static str {
    match step {
        Step::PrepareSolution { .. } => "prepare_solution",
        Step::AssembleDaniell { .. } => "assemble_daniell",
        Step::AssembleElectrolysis { .. } => "assemble_electrolysis",
        Step::MeasureVoltage => "measure_voltage",
        Step::Discharge { .. } => "discharge",
        Step::ElectrolyzeBattery { .. } => "electrolyze_battery",
        Step::ElectrolyzeSupply { .. } => "electrolyze_supply",
        Step::WeighElectrodes { .. } => "weigh_electrodes",
        Step::MeasureGas => "measure_gas",
        Step::Disassemble { .. } => "disassemble",
        Step::Observe { .. } => "observe",
        Step::Calibrate { .. } => "calibrate",
        other => copper::action(other).unwrap_or("prepare_solution"),
    }
}

/// The actions that name a draft (the first of them; else the first step).
const MAIN_ACTIONS: [&str; 16] = [
    "electrolyze_battery",
    "electrolyze_supply",
    "discharge",
    "measure_voltage",
    "weigh_electrodes",
    "measure_gas",
    // MET2S-1: the copper items.
    "wet_run",
    "wet_assay_liquor",
    "wet_assay_solid",
    "fire_blow",
    "fire_hold",
    "fire_pole",
    "fire_assay",
    "cell_run",
    "bath_assay",
    "cell_solid_assay",
];

fn draft_action(steps: &[Step]) -> &'static str {
    for step in steps {
        let action = step_action(step);
        if MAIN_ACTIONS.contains(&action) {
            return action;
        }
    }
    steps.first().map_or("prepare_solution", step_action)
}

fn op_action(op: &Operation) -> &'static str {
    match op {
        Operation::ElectrolyzeWithBattery { .. } => "electrolyze_battery",
        Operation::ElectrolyzeWithPowerSupply { .. } => "electrolyze_supply",
        Operation::DischargeDaniellBattery { .. } => "discharge",
        Operation::MeasureOpenCircuitVoltage { .. } => "measure_voltage",
        Operation::WeighElectroElectrode { .. } => "weigh_electrodes",
        Operation::MeasureElectroGasVolume { .. } => "measure_gas",
        Operation::AssembleDaniellCell { .. } => "assemble_daniell",
        Operation::AssembleElectrolysisCell { .. } => "assemble_electrolysis",
        Operation::PrepareElectroSolution { .. } => "prepare_solution",
        Operation::DisassembleElectroCell { .. } => "disassemble",
        Operation::ObserveElectro { .. } => "observe",
        Operation::Calibrate { .. } => "calibrate",
        other => copper::op_action(other).unwrap_or("prepare_solution"),
    }
}

fn infer_slice_action(slice: &[RecordedStep]) -> &'static str {
    for s in slice {
        let action = op_action(&s.operation);
        if MAIN_ACTIONS.contains(&action) {
            return action;
        }
    }
    slice
        .first()
        .map_or("prepare_solution", |s| op_action(&s.operation))
}

fn slice_readings(slice: &[RecordedStep], lab: &Lab) -> Value {
    let mut voltage = Value::Null;
    let mut discharge = Value::Null;
    let mut electrolysis = Value::Null;
    let mut weighed: Vec<Value> = Vec::new();
    let mut gas: Vec<Value> = Vec::new();
    let mut seen: Vec<Value> = Vec::new();
    let mut calibrated: Vec<String> = Vec::new();
    let kind_of = |id: &str| -> &'static str {
        match tag_of(id) {
            "daniell" => "battery",
            "cell" => "electrolysis",
            "refcell" => "refining",
            _ => "",
        }
    };
    for s in slice.iter().rev() {
        match &s.operation {
            Operation::MeasureOpenCircuitVoltage { .. } if voltage.is_null() => {
                voltage = find(s, Unit::Volt).map_or(Value::Null, reading_json);
            }
            Operation::DischargeDaniellBattery { duration_s, .. } if discharge.is_null() => {
                discharge = run_view(s, *duration_s);
            }
            Operation::ElectrolyzeWithBattery { duration_s, .. } if electrolysis.is_null() => {
                electrolysis = run_view(s, *duration_s);
                electrolysis["source"] = json!("battery");
            }
            Operation::ElectrolyzeWithPowerSupply { duration_s, .. } if electrolysis.is_null() => {
                electrolysis = run_view(s, *duration_s);
                electrolysis["source"] = json!("supply");
            }
            Operation::WeighElectroElectrode { cell, side } => {
                let kind = kind_of(cell);
                let side = match side {
                    ElectrodeSide::Anode => "anode",
                    ElectrodeSide::Cathode => "cathode",
                };
                if !weighed
                    .iter()
                    .any(|v| v["kind"] == kind && v["side"] == side)
                    && let Some(m) = find(s, Unit::Kilogram)
                {
                    weighed.push(json!({"kind": kind, "side": side, "reading": reading_json(m)}));
                }
            }
            Operation::MeasureElectroGasVolume { gas_lot, .. } => {
                let tag = tag_of(gas_lot);
                if !gas.iter().any(|v| v["tag"] == tag)
                    && let Some(m) = find(s, Unit::CubicMetre)
                {
                    gas.push(json!({
                        "tag": tag,
                        "volume": reading_json(m),
                        "temperature": find(s, Unit::Kelvin).map(reading_json),
                        "pressure_kpa": ATMOSPHERIC_PRESSURE_PA / 1000.0,
                    }));
                }
            }
            Operation::ObserveElectro { target } => {
                let key = if kind_of(target).is_empty() {
                    tag_of(target)
                } else {
                    kind_of(target)
                };
                if seen
                    .iter()
                    .any(|v| v["key"] == key && v["target"] == *target)
                {
                    continue;
                }
                for o in &s.result.observations {
                    if let ObservationKind::Electro(view) = &o.kind {
                        let view = match view {
                            ElectroObservation::Cell(c) => json!({"cell": c}),
                            ElectroObservation::Lot(l) => json!({"lot": l}),
                            // The ELEC2b salt cell is not part of this panel.
                            ElectroObservation::DiaphragmCell(c) => json!({"salt_cell": c}),
                            ElectroObservation::SaltLot(l) => json!({"salt_lot": l}),
                            ElectroObservation::SaltEvent(e) => json!({"salt_event": e}),
                            // The ELEC3b refining cell is not part of this panel.
                            ElectroObservation::RefiningCell(c) => json!({"refining_cell": c}),
                            ElectroObservation::RefiningLot(l) => json!({"refining_lot": l}),
                            ElectroObservation::RefiningEvent(e) => json!({"refining_event": e}),
                            // The MET2a wet copper tank is not part of this panel.
                            ElectroObservation::WetCopperTank(c) => json!({"wet_copper_tank": c}),
                            ElectroObservation::WetCopperLot(l) => json!({"wet_copper_lot": l}),
                            ElectroObservation::WetCopperEvent(e) => json!({"wet_copper_event": e}),
                            // The MET2b fire-refining hearth is not part of this panel.
                            ElectroObservation::CopperFireHearth(c) => {
                                json!({"copper_fire_hearth": c})
                            }
                            // The ADV1b lead-acid cell is not part of this panel.
                            ElectroObservation::AccumulatorCell(c) => {
                                json!({"accumulator_cell": c})
                            }
                            ElectroObservation::AccumulatorLot(l) => json!({"accumulator_lot": l}),
                            ElectroObservation::AccumulatorEvent(e) => {
                                json!({"accumulator_event": e})
                            }
                            // The ELEC4b aluminium cell is not part of this panel.
                            ElectroObservation::SmelterCell(c) => json!({"smelter_cell": c}),
                            ElectroObservation::SmelterLot(l) => json!({"smelter_lot": l}),
                            ElectroObservation::SmelterEvent(e) => json!({"smelter_event": e}),
                            // The ELEC4d Bayer bench is not part of this panel.
                            ElectroObservation::BayerLot(l) => json!({"bayer_lot": l}),
                            // The ELEC4e anode and fluoride bench is not part of this panel.
                            ElectroObservation::PotMaterialsLot(l) => {
                                json!({"pot_materials_lot": l})
                            }
                            // The ADV1c photographic bench is not part of this panel.
                            ElectroObservation::PhotoSheet(c) => json!({"photo_sheet": c}),
                            ElectroObservation::PhotoLot(l) => json!({"photo_lot": l}),
                            ElectroObservation::PhotoEvent(e) => json!({"photo_event": e}),
                            // The ADV1d silicon bench is not part of this panel either.
                            ElectroObservation::SiliconLot(l) => json!({"silicon_lot": l}),
                            ElectroObservation::SiliconEvent(e) => json!({"silicon_event": e}),
                            // The ADV1f dry cell is not part of this panel either.
                            ElectroObservation::DryCell(c) => json!({"dry_cell": c}),
                            ElectroObservation::DryCellLot(l) => json!({"dry_cell_lot": l}),
                            ElectroObservation::DryCellEvent(e) => json!({"dry_cell_event": e}),
                            ElectroObservation::NickelIron(c) => json!({"nickel_iron": c}),
                            ElectroObservation::NickelLot(l) => json!({"nickel_lot": l}),
                            ElectroObservation::NickelEvent(e) => json!({"nickel_event": e}),
                            ElectroObservation::Emulsion(c) => json!({"emulsion": c}),
                            ElectroObservation::DryPlateLot(l) => json!({"dry_plate_lot": l}),
                            ElectroObservation::CuprousLot(l) => json!({"cuprous_lot": l}),
                            ElectroObservation::CopperTest(t) => json!({"copper_test": t}),
                            // The FERM3 provisions bench has no panel yet.
                            ElectroObservation::ProvisionLot(l) => json!({"provision_lot": l}),
                            ElectroObservation::ProvisionSign(s) => json!({"provision_sign": s}),
                        };
                        let material = lab.state().lots.get(target).map(|l| l.material.clone());
                        seen.push(json!({"key": key, "target": target, "material": material, "view": view}));
                    }
                }
            }
            Operation::Calibrate { instrument, .. }
                if !calibrated.iter().any(|x| x == instrument) =>
            {
                calibrated.push(instrument.clone());
            }
            _ => {}
        }
    }
    calibrated.reverse();
    let viscosity_warning = discharge["viscosity_warning"].as_bool().unwrap_or(false)
        || electrolysis["viscosity_warning"].as_bool().unwrap_or(false);
    json!({
        "voltage": voltage,
        "discharge": discharge,
        "electrolysis": electrolysis,
        "weighed": weighed,
        "gas": gas,
        "seen": seen,
        "calibrated": calibrated,
        "viscosity_warning": viscosity_warning,
        "copper": copper::slice_view(slice),
    })
}

/// A batch's readings, with the refining cell's summary worked from the
/// weighings up to the end of the batch when the batch touched it.
fn batch_readings(all: &[RecordedStep], start: usize, end: usize, lab: &Lab) -> Value {
    let mut item = slice_readings(&all[start..end], lab);
    if copper::touches_refining(&all[start..end]) {
        item["refining"] = copper::refining_summary(&all[..end]);
    }
    item
}

fn readings_view(file: &ElecFile, lab: &Lab) -> Value {
    const MAX_SHOWN_BATCHES: usize = 3;
    let all_steps = steps(file);
    let mut out = slice_readings(all_steps, lab);
    let mut batches = Vec::new();
    if file.works.is_empty() {
        if !all_steps.is_empty() {
            let mut item = batch_readings(all_steps, 0, all_steps.len(), lab);
            item["batch_index"] = json!(0);
            item["batch_count"] = json!(1);
            item["action"] = json!(infer_slice_action(all_steps));
            batches.push(item);
        }
    } else {
        let total = file.works.len();
        for (idx, w) in file.works.iter().enumerate().rev().take(MAX_SHOWN_BATCHES) {
            let start = w.start.min(all_steps.len());
            let end = w.end.min(all_steps.len());
            if start >= end {
                continue;
            }
            let slice = &all_steps[start..end];
            let mut item = batch_readings(all_steps, start, end, lab);
            let action = w
                .action
                .as_deref()
                .unwrap_or_else(|| infer_slice_action(slice));
            item["batch_index"] = json!(idx);
            item["batch_count"] = json!(total);
            item["action"] = json!(action);
            batches.push(item);
        }
    }
    out["batches"] = Value::Array(batches);
    out
}

/// Containers and cells on the bench (IDs, tags and materials; amounts of
/// lots as the balance shows them), plus the latest readings and
/// observations. Never compositions or concentrations.
fn public_state(file: &ElecFile, lab: Option<&Lab>) -> Value {
    let Some(lab) = lab else {
        return json!({"ok": true, "bench": null, "claim": file.claim});
    };
    let state = lab.state();
    let calibrated: serde_json::Map<String, Value> = state
        .instruments
        .iter()
        .map(|(id, i)| (id.clone(), json!(i.calibration == Calibration::Calibrated)))
        .collect();
    let mut bench = readings_view(file, lab);
    bench["elapsed_s"] = json!(state.elapsed_s);
    bench["lots"] = json!(lots_view(lab));
    bench["cells"] = json!(cells_view(lab));
    bench["calibrated"] = Value::Object(calibrated);
    json!({"ok": true, "claim": file.claim, "bench": bench})
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    if input.len() > 64 * 1024 {
        return Err(Fail::Code("invalid_setting"));
    }
    let parsed: Vec<Step> =
        serde_json::from_str(input).map_err(|_| Fail::Code("invalid_setting"))?;
    if parsed.is_empty() || parsed.len() > 32 {
        return Err(Fail::Code("invalid_setting"));
    }
    Ok(parsed)
}

fn work_on(
    mut file: ElecFile,
    mut live_lab: Option<Lab>,
    steps: &[Step],
) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let start = self::steps(&file).len();
    let action = Some(draft_action(steps).to_owned());
    let batch_index = file.works.len();
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live_lab, step)?;
        let end = self::steps(&file).len();
        if file.works.len() == batch_index {
            file.works.push(WorkBatch {
                start,
                end,
                action: action.clone(),
            });
        } else {
            file.works[batch_index].end = end;
        }
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

impl ElecSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        ensure_lab(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn fresh_bench(&mut self) -> Result<(), Fail> {
        let serial = self
            .file
            .serial
            .checked_add(1)
            .ok_or_else(|| "experiment ID overflow".to_string())?;
        let lab = chemifacta_lab::copper_panel::panel_lab(serial).map_err(reason)?;
        self.file.serial = serial;
        self.file.experiment = Some(lab.record());
        self.file.works.clear();
        self.live_lab = Some(lab);
        Ok(())
    }

    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.work = None;
        self.estimates = Tickets::default();
        self.live_lab = lab;
        self.file = file;
        Ok(public_state(&self.file, self.live_lab.as_ref()))
    }
}

#[godot_api]
impl ElecSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(public_state(&self.file, self.live_lab.as_ref()))
    }

    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(
            self.ensure()
                .map(|()| public_state(&self.file, self.live_lab.as_ref())),
        )
    }

    #[func]
    fn new_bench(&mut self) -> VarDictionary {
        respond(
            self.fresh_bench()
                .map(|()| public_state(&self.file, self.live_lab.as_ref())),
        )
    }

    /// RT1: carry out `steps_json` on a copy of the bench: `{"before", "stages"}`
    /// for the research queue, or the first refusal. The bench itself is unchanged.
    #[func]
    fn work_now(&mut self, steps_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let steps = parse_steps(&steps_json.to_string())?;
            let (before, stages) = work_on(self.file.clone(), self.live_lab.clone(), &steps)?;
            Ok(json!({"ok": true, "before": before, "stages": stages}))
        })())
    }

    /// UI3: `work_now` off the main thread (`action` is `steps`, `args` the
    /// steps' JSON). `poll_work` returns what `work_now` returns.
    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, _days: i64) -> VarDictionary {
        if self.work.is_some() {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into(),
            )));
        }
        let steps = (|| {
            if action != "steps" {
                return Err(Fail::Code("unknown_mode"));
            }
            self.ensure()?;
            let args = crate::background::Arguments::read(&args)?;
            parse_steps(&args.text(0)?)
        })();
        let steps = match steps {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let file = self.file.clone();
        let live_lab = self.live_lab.clone();
        match Work::spawn("panel", move || work_on(file, live_lab, &steps)) {
            Ok(work) => {
                self.work = Some(work);
                dictionary(json!({"ok": true}))
            }
            Err(e) => respond(Err(Fail::Other(e))),
        }
    }

    #[func]
    fn poll_work(&mut self) -> VarDictionary {
        let Some(work) = self.work.as_mut() else {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_WORKER_MISSING").into(),
            )));
        };
        match work.poll() {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                self.work = None;
                respond(result.map_err(Fail::Other).and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    /// `work_now` for an estimate, off the main thread.
    #[func]
    fn start_estimate(&mut self, steps_json: GString) -> VarDictionary {
        let steps = match self
            .ensure()
            .and_then(|()| parse_steps(&steps_json.to_string()))
        {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let file = self.file.clone();
        let live_lab = self.live_lab.clone();
        match Work::spawn("estimate", move || work_on(file, live_lab, &steps)) {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.estimates.insert(work)})),
            Err(e) => respond(Err(Fail::Other(e))),
        }
    }

    #[func]
    fn poll_estimate(&mut self, ticket: i64) -> VarDictionary {
        match self.estimates.poll(ticket) {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                respond(result.map_err(Fail::Other).and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    #[func]
    fn discard_estimate(&mut self, ticket: i64) {
        self.estimates.discard(ticket);
    }

    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| Fail::Code("invalid_setting"))?;
            self.file.claim = (id > 0).then_some(id);
            Ok(public_state(&self.file, self.live_lab.as_ref()))
        })())
    }

    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        respond((|| {
            let op: Operation = serde_json::from_str(&operation.to_string()).map_err(reason)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(&op)}))
        })())
    }

    #[func]
    fn export_json(&self) -> GString {
        GString::from(&serde_json::to_string(&self.file).unwrap_or_default())
    }

    #[func]
    fn restore_json(
        &mut self,
        input: GString,
        _notebook: Gd<crate::notebook_session::NotebookSession>,
    ) -> VarDictionary {
        respond(self.restore(&input.to_string()))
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
        Err(Fail::Window(code, low_c, high_c)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "electro",
                "code": code,
                "low_c": low_c,
                "high_c": high_c,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("ELEC1c diagnostic: {error}");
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

    fn run(file: &mut ElecFile, lab: &mut Option<Lab>, step: Step) {
        run_step(file, lab, &step).unwrap_or_else(|e| panic!("{step:?}: {e:?}"));
    }

    /// The refusal code of `step`; the bench (file) is left as it was.
    fn code(file: &mut ElecFile, lab: &mut Option<Lab>, step: Step) -> &'static str {
        ensure_lab(file, lab).unwrap();
        let before = serde_json::to_string(&*file).unwrap();
        let mut copy = file.clone();
        let mut live = None;
        let out = match run_step(&mut copy, &mut live, &step) {
            Err(Fail::Code(c)) => c,
            Err(Fail::Window(c, _, _)) => c,
            Err(Fail::Other(m)) => panic!("internal: {m}"),
            Ok(()) => panic!("unexpectedly succeeded: {step:?}"),
        };
        assert_eq!(serde_json::to_string(&copy).unwrap(), before);
        out
    }

    fn daniell() -> Step {
        Step::AssembleDaniell {
            zinc: electro::ZINC_PLATE.into(),
            zinc_grams: 40.0,
            copper: electro::COPPER_PLATE.into(),
            copper_grams: 40.0,
            anolyte: electro::ZNSO4_1M.into(),
            anolyte_grams: 200.0,
            catholyte: electro::CUSO4_1M.into(),
            catholyte_grams: 200.0,
        }
    }

    fn bench(file: &ElecFile, lab: &Option<Lab>) -> Value {
        public_state(file, lab.as_ref())["bench"].clone()
    }

    #[test]
    fn draft_steps_battery_electrolysis_gas_calibration_and_restore() {
        let mut file = ElecFile::default();
        let mut lab = None;
        // Uncalibrated meters until 「校正する」.
        run(&mut file, &mut lab, daniell());
        run(&mut file, &mut lab, Step::MeasureVoltage);
        let b = bench(&file, &lab);
        assert_eq!(b["calibrated"][electro::VOLTMETER], json!(false));
        let uncalibrated = b["voltage"]["value"].as_f64().unwrap();
        assert!(uncalibrated > 1.15, "{uncalibrated}");
        assert_eq!(b["voltage"]["calibrated"], json!(false));
        run(
            &mut file,
            &mut lab,
            Step::Calibrate {
                instrument: electro::VOLTMETER.into(),
            },
        );
        run(&mut file, &mut lab, Step::MeasureVoltage);
        let b = bench(&file, &lab);
        let emf = b["voltage"]["value"].as_f64().unwrap();
        assert!((emf - 1.10).abs() < 0.02, "{emf}");
        assert_eq!(b["voltage"]["calibrated"], json!(true));
        // Discharge through 10 ohm: current, charge from the reading and time.
        run(
            &mut file,
            &mut lab,
            Step::Discharge {
                minutes: 5.0,
                resistance_ohm: 10.0,
            },
        );
        let b = bench(&file, &lab);
        let i = b["discharge"]["current"]["value"].as_f64().unwrap();
        let q = b["discharge"]["charge_c"].as_f64().unwrap();
        assert!(i > 0.0 && (q - i * 300.0).abs() < 1e-9);
        assert_eq!(b["discharge"]["viscosity_warning"], json!(true));
        assert_eq!(b["viscosity_warning"], json!(true));
        // Three cells in series electrolyze acidified water: 2:1 gas.
        run(&mut file, &mut lab, daniell());
        run(&mut file, &mut lab, daniell());
        run(
            &mut file,
            &mut lab,
            Step::AssembleElectrolysis {
                anode: electro::PLATINUM_STRIP.into(),
                anode_grams: 15.0,
                cathode: electro::PLATINUM_STRIP.into(),
                cathode_grams: 15.0,
                bath: electro::H2SO4_1M.into(),
                bath_grams: 200.0,
            },
        );
        run(
            &mut file,
            &mut lab,
            Step::ElectrolyzeBattery {
                cells: 3,
                series: true,
                minutes: 30.0,
            },
        );
        run(&mut file, &mut lab, Step::MeasureGas);
        let b = bench(&file, &lab);
        assert_eq!(b["electrolysis"]["source"], json!("battery"));
        let volume = |tag: &str| {
            b["gas"]
                .as_array()
                .unwrap()
                .iter()
                .find(|g| g["tag"] == tag)
                .unwrap()["volume"]["value"]
                .as_f64()
                .unwrap()
        };
        let ratio = volume("cathode_gas") / volume("anode_gas");
        assert!((ratio - 2.0).abs() < 0.1, "{ratio}");
        // Power supply: copper on a copper cathode; both electrodes weighed.
        run(
            &mut file,
            &mut lab,
            Step::Disassemble {
                cell: "auto:electrolysis".into(),
            },
        );
        run(
            &mut file,
            &mut lab,
            Step::AssembleElectrolysis {
                anode: electro::COPPER_PLATE.into(),
                anode_grams: 20.0,
                cathode: electro::COPPER_PLATE.into(),
                cathode_grams: 20.0,
                bath: electro::CUSO4_1M.into(),
                bath_grams: 200.0,
            },
        );
        run(
            &mut file,
            &mut lab,
            Step::ElectrolyzeSupply {
                current_a: 0.1,
                minutes: 30.0,
            },
        );
        run(
            &mut file,
            &mut lab,
            Step::WeighElectrodes {
                cell: "auto:electrolysis".into(),
            },
        );
        run(
            &mut file,
            &mut lab,
            Step::Observe {
                target: "auto:electrolysis".into(),
            },
        );
        let b = bench(&file, &lab);
        let side = |s: &str| {
            b["weighed"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["kind"] == "electrolysis" && w["side"] == s)
                .unwrap()["reading"]["value"]
                .as_f64()
                .unwrap()
        };
        // Faraday: 0.1 A x 1800 s / 2F x 63.546 g/mol = 0.0593 g of copper.
        assert!(((side("cathode") - 0.020) * 1e3 - 0.0593).abs() < 0.003);
        assert!(((0.020 - side("anode")) * 1e3 - 0.0593).abs() < 0.003);
        assert_eq!(b["electrolysis"]["source"], json!("supply"));
        assert!(
            b["seen"][0]["view"]["cell"]["fresh_copper_deposit"]
                .as_bool()
                .unwrap()
        );
        let text = serde_json::to_string(&public_state(&file, lab.as_ref())).unwrap();
        for forbidden in ["Cu^2+", "Zn^2+", "SO4^2-", "H2SO4", "mol_per_kg"] {
            assert!(!text.contains(forbidden), "leaked {forbidden}");
        }
        // Prepared solution and taken-apart cells keep their tags.
        run(
            &mut file,
            &mut lab,
            Step::PrepareSolution {
                solvent: electro::WATER.into(),
                solvent_grams: 100.0,
                salt: electro::CHALCANTHITE.into(),
                salt_grams: 10.0,
            },
        );
        run(
            &mut file,
            &mut lab,
            Step::Disassemble {
                cell: "auto:battery".into(),
            },
        );
        let tags: Vec<String> = bench(&file, &lab)["lots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["tag"].as_str().unwrap().to_owned())
            .collect();
        for tag in [
            "prepared",
            "used_anode",
            "used_cathode",
            "used_anolyte",
            "used_catholyte",
            "cathode_gas",
            "anode_gas",
        ] {
            assert!(tags.iter().any(|t| t == tag), "{tag}: {tags:?}");
        }
        // Export and replay.
        let encoded = serde_json::to_string(&file).unwrap();
        let (restored, restored_lab) = restore(&encoded).unwrap();
        assert_eq!(restored_lab.unwrap().state(), lab.unwrap().state());
        assert_eq!(restored.serial, file.serial);
    }

    fn apply_work(file: &mut ElecFile, lab: &mut Option<Lab>, steps: &[Step]) {
        let (_, stages) = work_on(file.clone(), lab.clone(), steps)
            .unwrap_or_else(|e| panic!("{steps:?}: {e:?}"));
        let (next_file, next_lab) = restore(stages.last().unwrap()).unwrap();
        *file = next_file;
        *lab = next_lab;
    }

    #[test]
    fn copper_coulometer_faraday_and_work_batches() {
        let mut file = ElecFile::default();
        let mut lab = None;
        ensure_lab(&mut file, &mut lab).unwrap();
        // 1. Calibrate instruments & assemble 3 Daniell cells across separate batches.
        apply_work(
            &mut file,
            &mut lab,
            &[Step::Calibrate {
                instrument: electro::AMMETER.into(),
            }],
        );
        apply_work(&mut file, &mut lab, &[daniell(), daniell(), daniell()]);
        // 2. Assemble Cu/Cu/CuSO4(1M) coulometer and weigh BEFORE electrolysis.
        apply_work(
            &mut file,
            &mut lab,
            &[
                Step::AssembleElectrolysis {
                    anode: electro::COPPER_PLATE.into(),
                    anode_grams: 20.0,
                    cathode: electro::COPPER_PLATE.into(),
                    cathode_grams: 20.0,
                    bath: electro::CUSO4_1M.into(),
                    bath_grams: 200.0,
                },
                Step::WeighElectrodes {
                    cell: "auto:electrolysis".into(),
                },
            ],
        );
        let side_kg = |batch: &Value, s: &str| {
            batch["weighed"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["side"] == s)
                .unwrap()["reading"]["value"]
                .as_f64()
                .unwrap()
        };
        let b_pre = bench(&file, &lab);
        let pre_batch = &b_pre["batches"][0];
        assert_eq!(pre_batch["action"], json!("weigh_electrodes"));
        let pre_cathode = side_kg(pre_batch, "cathode");
        let pre_anode = side_kg(pre_batch, "anode");
        assert!((pre_cathode - 0.020).abs() < 1e-6);
        assert!((pre_anode - 0.020).abs() < 1e-6);

        // 3. Electrolyze at 0.25 A for 1.0 min (15.0 C) and weigh AFTER electrolysis.
        apply_work(
            &mut file,
            &mut lab,
            &[
                Step::ElectrolyzeSupply {
                    current_a: 0.25,
                    minutes: 1.0,
                },
                Step::WeighElectrodes {
                    cell: "auto:electrolysis".into(),
                },
                Step::Observe {
                    target: "auto:electrolysis".into(),
                },
            ],
        );
        let b_cu = bench(&file, &lab);
        let cu_batch = &b_cu["batches"][0];
        assert_eq!(cu_batch["action"], json!("electrolyze_supply"));
        assert_eq!(cu_batch["viscosity_warning"], json!(true));
        let charge_c = cu_batch["electrolysis"]["charge_c"].as_f64().unwrap();
        let dm_cathode = side_kg(cu_batch, "cathode") - pre_cathode;
        let dm_anode = side_kg(cu_batch, "anode") - pre_anode;
        let expected_kg = charge_c * 63.546e-3 / (2.0 * 96485.33212);
        assert!(dm_cathode > 0.0 && dm_anode < 0.0);
        assert!(
            (dm_cathode - expected_kg).abs() < 1e-6,
            "{dm_cathode} vs {expected_kg}"
        );
        assert!(
            (dm_anode + expected_kg).abs() < 1e-6,
            "{dm_anode} vs -{expected_kg}"
        );

        // 4. Water electrolysis (H2SO4) then gas measurement: at most 3 batches, newest first, no bleed.
        apply_work(
            &mut file,
            &mut lab,
            &[
                Step::Disassemble {
                    cell: "auto:electrolysis".into(),
                },
                Step::AssembleElectrolysis {
                    anode: electro::PLATINUM_STRIP.into(),
                    anode_grams: 15.0,
                    cathode: electro::PLATINUM_STRIP.into(),
                    cathode_grams: 15.0,
                    bath: electro::H2SO4_1M.into(),
                    bath_grams: 200.0,
                },
                Step::ElectrolyzeBattery {
                    cells: 3,
                    series: true,
                    minutes: 2.0,
                },
                Step::Observe {
                    target: "auto:electrolysis".into(),
                },
            ],
        );
        apply_work(&mut file, &mut lab, &[Step::MeasureGas]);
        let b_gas = bench(&file, &lab);
        let batches = b_gas["batches"].as_array().unwrap();
        assert_eq!(batches.len(), 3);
        assert_eq!(batches[0]["action"], json!("measure_gas"));
        assert_eq!(batches[0]["gas"].as_array().unwrap().len(), 2);
        assert!(batches[0]["weighed"].as_array().unwrap().is_empty());
        assert_eq!(batches[0]["viscosity_warning"], json!(false));
        assert_eq!(batches[1]["action"], json!("electrolyze_battery"));
        assert!(batches[1]["weighed"].as_array().unwrap().is_empty());
        assert!(batches[1]["gas"].as_array().unwrap().is_empty());
        assert_eq!(batches[2]["action"], json!("electrolyze_supply"));
        assert_eq!(batches[2]["weighed"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn refusals_leave_the_bench_unchanged() {
        let mut file = ElecFile::default();
        let mut lab = None;
        assert_eq!(
            code(&mut file, &mut lab, Step::MeasureVoltage),
            "invalid_circuit"
        );
        assert_eq!(
            code(
                &mut file,
                &mut lab,
                Step::AssembleElectrolysis {
                    anode: electro::PLATINUM_STRIP.into(),
                    anode_grams: 10.0,
                    cathode: electro::PLATINUM_STRIP.into(),
                    cathode_grams: 10.0,
                    bath: electro::KCL_1M.into(),
                    bath_grams: 100.0,
                },
            ),
            "unsupported_chloride"
        );
        assert_eq!(
            code(
                &mut file,
                &mut lab,
                Step::AssembleDaniell {
                    zinc: electro::COPPER_PLATE.into(),
                    zinc_grams: 20.0,
                    copper: electro::COPPER_PLATE.into(),
                    copper_grams: 20.0,
                    anolyte: electro::ZNSO4_1M.into(),
                    anolyte_grams: 100.0,
                    catholyte: electro::CUSO4_1M.into(),
                    catholyte_grams: 100.0,
                },
            ),
            "invalid_electrode"
        );
        assert_eq!(
            code(
                &mut file,
                &mut lab,
                Step::PrepareSolution {
                    solvent: electro::WATER.into(),
                    solvent_grams: 1.0e9,
                    salt: electro::CHALCANTHITE.into(),
                    salt_grams: 1.0,
                },
            ),
            "short"
        );
        assert_eq!(
            code(
                &mut file,
                &mut lab,
                Step::Calibrate {
                    instrument: "elec-nothing".into(),
                },
            ),
            "unknown_mode"
        );
        run(&mut file, &mut lab, daniell());
        assert_eq!(
            code(
                &mut file,
                &mut lab,
                Step::ElectrolyzeBattery {
                    cells: 1,
                    series: true,
                    minutes: 1.0,
                },
            ),
            "invalid_circuit"
        );
        assert_eq!(
            code(
                &mut file,
                &mut lab,
                Step::Discharge {
                    minutes: -1.0,
                    resistance_ohm: 10.0,
                },
            ),
            "invalid_setting"
        );
        assert_eq!(code(&mut file, &mut lab, Step::MeasureGas), "short");
        assert!(parse_steps("[{\"kind\": \"melt\"}]").is_err());
    }
    /// MET2S-1: the copper items on the electricity bench as steps: the
    /// leaching tank and its analyses, the fire-refining hearth, the
    /// refining cell with its readings, a replay of the whole record, the
    /// codes the screen words and no composition in the view.
    #[test]
    fn met2s_copper_items_run_read_and_refuse() {
        let (mut file, mut lab) = (ElecFile::default(), None);
        ensure_lab(&mut file, &mut lab).unwrap();
        let leach: Vec<Step> = serde_json::from_str(
            r#"[{"kind":"wet_charge","solids":[["cw-ore-picked-ground",500]],
                 "liquids":[["cw-water",3000],["cw-oil-of-vitriol",300]]},
                {"kind":"wet_run","hours":6},
                {"kind":"wet_separate"}]"#,
        )
        .unwrap();
        for step in &leach {
            run_step(&mut file, &mut lab, step).unwrap();
        }
        let lab_ref = lab.as_ref().unwrap();
        let liquor = newest_lot(lab_ref, "liquor").unwrap();
        run_step(
            &mut file,
            &mut lab,
            &Step::WetAssayLiquor {
                lot: liquor,
                grams: 20.0,
            },
        )
        .unwrap();
        let view = readings_view(&file, lab.as_ref().unwrap()).to_string();
        for secret in ["WetCopper", "mol", "mass_fractions", "Atacamite", "truth"] {
            assert!(!view.contains(secret), "{secret}");
        }
        let assays = copper::slice_view(steps(&file))["assays"].clone();
        assert_eq!(assays[0]["bench"], "wet_liquor");
        assert!(assays[0]["readings"].as_array().unwrap().len() >= 5);
        // The fire hearth: a blister charge, a blow, a skim, a sample and a cast.
        for step in [
            Step::FireCharge {
                stock: "cf-blister".into(),
                grams: 1000.0,
                sand_grams: 100.0,
                temperature_c: 1200.0,
            },
            Step::FireBlow {
                minutes: 20.0,
                air: true,
            },
            Step::FireSkim,
            Step::FireSample { grams: 5.0 },
        ] {
            run_step(&mut file, &mut lab, &step).unwrap();
        }
        assert_eq!(
            code(
                &mut file,
                &mut lab,
                Step::FireCharge {
                    stock: "cf-blister".into(),
                    grams: 10.0,
                    sand_grams: 0.0,
                    temperature_c: 500.0,
                },
            ),
            "temperature_range"
        );
        run_step(&mut file, &mut lab, &Step::FireCast).unwrap();
        // The refining cell on the stocks' fire-refined anode.
        for step in [
            Step::BathPrepare {
                copper_g_per_l: 40.0,
                acid_g_per_l: 50.0,
            },
            Step::CellAssemble {
                anode: "cr-anode-fire-refined".into(),
                anode_grams: 200.0,
                gap_cm: 4.0,
            },
            Step::WeighElectrodes {
                cell: "auto:refining".into(),
            },
            Step::CellRun {
                density_a_per_m2: 150.0,
                hours: 4.0,
                temperature_c: 45.0,
            },
            Step::WeighElectrodes {
                cell: "auto:refining".into(),
            },
        ] {
            run_step(&mut file, &mut lab, &step).unwrap();
        }
        let summary = copper::refining_summary(steps(&file));
        let loss = summary["anode_loss_g"].as_f64().unwrap();
        let gain = summary["cathode_gain_g"].as_f64().unwrap();
        let eff = summary["efficiency_percent"].as_f64().unwrap();
        assert!(loss > 0.0 && gain > 0.0, "{summary}");
        assert!((70.0..=105.0).contains(&eff), "{summary}");
        // The cell is taken apart: the slime is weighed.
        run_step(&mut file, &mut lab, &Step::CellDisassemble).unwrap();
        // A saved record replays.
        let text = serde_json::to_string(&file).unwrap();
        let (back, _) = restore(&text).unwrap();
        assert_eq!(steps(&back).len(), steps(&file).len());
        // The refining refusals: no cell, a bath outside the stocks.
        assert_eq!(
            code(
                &mut file,
                &mut lab,
                Step::CellRun {
                    density_a_per_m2: 100.0,
                    hours: 1.0,
                    temperature_c: 45.0,
                },
            ),
            "no_cell"
        );
        assert_eq!(
            code(
                &mut file,
                &mut lab,
                Step::BathPrepare {
                    copper_g_per_l: 100.0,
                    acid_g_per_l: 50.0,
                },
            ),
            "short"
        );
    }
}
