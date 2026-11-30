//! ELEC2b orchestration boundary of the salt cell bench: make brine, charge
//! the diaphragm cell, pass current with the gases collected apart, absorb a
//! gas sample, weigh an electrode, take the cell apart, titrate the
//! catholyte, pass chlorine over slaked lime and titrate the bleaching powder
//! (docs/process/ELEC2b.md). The screens are ELEC2c.
//!
//! ELEC2c: the screen's steps may name `auto:<tag>` (the newest container of
//! the kind when the step runs, so one work can run the cell and analyse what
//! it makes), and the state lists the newest works' results in the order they
//! were done. Charges shown are the ammeter reading times the time the
//! current flowed.
//!
//! Returns numbers, codes, container IDs, ledger material records and what is
//! read or seen, never a lot's composition or a backend result. The complete
//! laboratory record stays in this backend archive and is replay-validated on
//! restore. Experiments are requested as research work (RT1): `work_now` /
//! `start_work` run a list of steps on a replay copy and return exports before
//! and after each step.

use std::{collections::BTreeSet, sync::OnceLock};

use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, RecordedStep, Unit,
    Warning,
    chlor_alkali::{self, ChlorAlkaliEvaluation, ChlorAlkaliEvent, operation_seconds},
    electro::{self, ElectroCellSlot, ElectroEvaluation, ElectroObservation, ElectrodeSide},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Kelvin at 0 ℃.
const CELSIUS_ZERO_K: f64 = 273.15;
/// The bench's one salt cell.
const CELL: &str = "ca-cell";
const MAXIMUM_SHOWN_BATCHES: usize = 3;
/// The steps that name a work: the first of them in it, else its first step.
const MAIN_ACTIONS: [&str; 5] = [
    "salt_run",
    "salt_titrate",
    "salt_gas",
    "salt_assay",
    "salt_absorb",
];

/// The steps one requested work added, and the key of its name.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaltCellFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// The research notebook's claim the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
}

/// One step of the salt cell panel (the screen sends a JSON array of these).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// Salt into water (or into brine `from`).
    Brine {
        #[serde(default)]
        from: Option<String>,
        water_g: f64,
        salt_g: f64,
    },
    /// Charge the cell; `anode` and `cathode` are whole electrode lots.
    Assemble {
        anode: String,
        #[serde(default)]
        cathode: Option<String>,
        catholyte: String,
        catholyte_g: f64,
        anolyte: String,
        anolyte_g: f64,
        box_salt_g: f64,
    },
    /// Pass current; both gases are collected unless `vent_hydrogen`.
    Run {
        current_a: f64,
        hours: f64,
        temperature_c: f64,
        #[serde(default)]
        vent_hydrogen: bool,
    },
    AnalyseGas {
        lot: String,
    },
    WeighElectrode {
        side: String,
    },
    /// Look at the cell (no `target`) or a lot.
    Observe {
        #[serde(default)]
        target: Option<String>,
    },
    Disassemble,
    /// NOTE2d: 「空試験も行う」: the blank of an analysis step.
    Blank {
        of: Box<Step>,
    },
    TitrateCatholyte {
        lot: String,
        grams: f64,
    },
    /// The gas of a holder over slaked lime or bleaching powder (`lime`
    /// defaults to the slaked lime stock).
    Absorb {
        gas: String,
        #[serde(default)]
        lime: Option<String>,
        lime_g: f64,
        temperature_c: f64,
        hours: f64,
    },
    AssayBleach {
        lot: String,
        grams: f64,
    },
    WeighLot {
        lot: String,
    },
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

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn elements() -> &'static chemifacta_core::element::ElementTable {
    static E: OnceLock<chemifacta_core::element::ElementTable> = OnceLock::new();
    E.get_or_init(|| chemifacta_core::element::ElementTable::builtin().expect("element table"))
}

/// The screen's code of a salt cell refusal (`None`: an internal problem).
fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let table: &[(&str, &[&str])] = &[
        (
            "short",
            &["requested mass exceeds the lot", "container does not exist"],
        ),
        (
            "current",
            &[
                "current outside the bench supply",
                "current must be positive",
            ],
        ),
        (
            "temperature_range",
            &[
                "temperature outside the conductivity tables",
                "chamber temperature outside the model",
            ],
        ),
        (
            "pressure_range",
            &["pressure outside the diaphragm cell range"],
        ),
        (
            "concentration_range",
            &["a compartment is outside the conductivity tables"],
        ),
        ("activity_range", &["Pitzer activity range"]),
        ("boiling", &["the liquor boils"]),
        ("salt_exhausted", &["the anolyte is out of salt"]),
        ("water_exhausted", &["a compartment is out of water"]),
        ("anode_consumed", &["the anode is consumed"]),
        (
            "unsupported_electrolyte",
            &[
                "only sodium chloride and sodium hydroxide liquors",
                "anode crumbs belong in the anode box",
            ],
        ),
        (
            "invalid_electrode",
            &[
                "anode is carbon or magnetite",
                "cathode is iron",
                "an electrode must be one pure solid",
            ],
        ),
        (
            "not_solid_salt",
            &["topped up with solid salt", "brine is made with solid salt"],
        ),
        ("not_brine", &["brine is made from water or brine and salt"]),
        (
            "not_liquor",
            &[
                "both compartments need liquor",
                "the catholyte titrations need a liquor",
            ],
        ),
        (
            "no_cell",
            &["is not a diaphragm salt cell", "requires catholyte_out"],
        ),
        ("occupied", &["is not empty", "distinct"]),
        ("no_chlorine", &["no chlorine in the gas"]),
        (
            "not_chlorine_gas",
            &["the gas fed to the chamber is the anode gas"],
        ),
        (
            "not_lime",
            &[
                "no lime in the charge",
                "not slaked lime or bleaching powder",
            ],
        ),
        (
            "not_cell_gas",
            &["not a cell gas", "the holder holds no gas"],
        ),
        ("sample_measure", &["sample outside the 1-50 g"]),
        ("sludge_in_sample", &["filter the sample before titrating"]),
        (
            "time",
            &[
                "run duration",
                "exposure time must be nonnegative",
                "mass must be positive",
            ],
        ),
        ("unsolved", &["did not converge"]),
    ];
    table
        .iter()
        .find(|(_, parts)| parts.iter().any(|p| m.contains(p)))
        .map(|(code, _)| *code)
}

fn classify(error: LabError) -> Fail {
    match (&error, refusal(&error)) {
        (LabError::MissingVessel(_), _) => Fail::Code("short"),
        (_, Some(code)) => Fail::Code(code),
        _ => Fail::Other(error.to_string()),
    }
}

fn steps(file: &SaltCellFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// A new container `ca-<tag>-<n>` (`n`: 1-based step index).
fn new_id(file: &SaltCellFile, tag: &str) -> String {
    format!("ca-{tag}-{}", steps(file).len() + 1)
}

/// The kinds told apart by number (「食塩水 %d」 and the like).
const NUMBERED: [&str; 6] = [
    "brine",
    "anodegas",
    "cathodegas",
    "anolyte",
    "catholyte",
    "powder",
];

/// A new numbered container `ca-<tag>-<n>-<k>`: `k` counts the containers of
/// the kind in the order they were made (a used-up one keeps its number), so
/// the screen and the research notebook call them the same.
fn numbered_id(file: &SaltCellFile, tag: &str) -> String {
    let made: BTreeSet<&str> = steps(file)
        .iter()
        .flat_map(|s| match &s.operation {
            Operation::PrepareSaltBrine { into, .. } | Operation::AbsorbChlorine { into, .. } => {
                [Some(into.as_str()), None]
            }
            Operation::RunDiaphragmCell {
                anode_gas,
                cathode_gas,
                ..
            } => [Some(anode_gas.as_str()), cathode_gas.as_deref()],
            Operation::DisassembleElectroCell {
                anolyte_out,
                catholyte_out,
                ..
            } => [Some(anolyte_out.as_str()), catholyte_out.as_deref()],
            _ => [None, None],
        })
        .flatten()
        .filter(|id| tag_of(id) == tag)
        .collect();
    format!("{}-{}", new_id(file, tag), made.len() + 1)
}

/// The number a brine, gas, liquor or powder is called by: `k` of
/// `ca-<tag>-<n>-<k>`.
fn number_of(id: &str) -> Option<u32> {
    if !NUMBERED.contains(&tag_of(id)) {
        return None;
    }
    id.strip_prefix("ca-")?.split('-').nth(2)?.parse().ok()
}

/// The container's role: stocks by name, else `<tag>` in `ca-<tag>-<n>`
/// (numbered kinds `ca-<tag>-<n>-<k>`).
fn tag_of(id: &str) -> &str {
    match id {
        chlor_alkali::SALT => "salt",
        chlor_alkali::WATER => "water",
        chlor_alkali::SLAKED_LIME => "slaked_lime",
        chlor_alkali::MAGNETITE_ANODE => "magnetite_anode",
        chlor_alkali::CARBON_ANODE => "carbon_anode",
        chlor_alkali::IRON_CATHODE => "iron_cathode",
        _ => id
            .strip_prefix("ca-")
            .and_then(|rest| rest.split('-').next())
            .unwrap_or("stock"),
    }
}

/// The step that made a container (0: a stock).
fn made_in(id: &str) -> usize {
    id.split('-')
        .find_map(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

/// The newest container of a kind.
fn newest(lab: &Lab, tag: &str) -> Option<String> {
    lab.state()
        .lots
        .keys()
        .filter(|id| tag_of(id) == tag && lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
        .max_by_key(|id| (made_in(id), (*id).clone()))
        .cloned()
}

/// A chosen container, with `auto:<tag>` the newest of the kind; `missing`
/// is the refusal when there is none.
fn chosen(lab: &Lab, id: &str, missing: &'static str) -> Result<String, Fail> {
    match id.strip_prefix("auto:") {
        Some(tag) => newest(lab, tag).ok_or(Fail::Code(missing)),
        None if id.is_empty() => Err(Fail::Code(missing)),
        None => Ok(id.into()),
    }
}

fn lot_kg(lab: &Lab, id: &str) -> Option<f64> {
    lab.state().lots.get(id)?.mass_kg(elements()).ok()
}

fn lab_of<'a>(file: &mut SaltCellFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = chlor_alkali::chlor_alkali_lab(serial).map_err(reason)?;
                file.serial = serial;
                file.experiment = Some(lab.record());
                lab
            }
        };
        *live = Some(lab);
    }
    live.as_mut()
        .ok_or_else(|| Fail::Other("no active laboratory".to_string()))
}

fn execute(file: &mut SaltCellFile, live: &mut Option<Lab>, op: Operation) -> Result<(), Fail> {
    let lab = lab_of(file, live)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    Ok(())
}

/// Grams of a lot as kg, refusing more than it holds.
fn grams_of(lab: &Lab, id: &str, grams: f64) -> Result<f64, Fail> {
    if !(grams.is_finite() && grams > 0.0) {
        return Err(Fail::Code("input"));
    }
    let available = lot_kg(lab, id).ok_or(Fail::Code("short"))?;
    let kg = grams * 1e-3;
    if kg > available * (1.0 + 1e-9) {
        return Err(Fail::Code("short"));
    }
    Ok(kg.min(available))
}

fn finite(values: &[f64]) -> Result<(), Fail> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(Fail::Code("input"))
    }
}

/// The sample a blank is worked for, as the analysis would take it.
fn blank_kg(grams: f64) -> Result<f64, Fail> {
    if grams.is_finite() && grams > 0.0 {
        Ok(grams * 1e-3)
    } else {
        Err(Fail::Code("input"))
    }
}

fn operation(file: &mut SaltCellFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    Ok(match step {
        Step::Brine {
            from,
            water_g,
            salt_g,
        } => {
            let solvent = from
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| chlor_alkali::WATER.into());
            Operation::PrepareSaltBrine {
                solvent_kg: grams_of(lab, &solvent, *water_g)?,
                solvent,
                salt_kg: grams_of(lab, chlor_alkali::SALT, *salt_g)?,
                salt: chlor_alkali::SALT.into(),
                into: numbered_id(file, "brine"),
            }
        }
        Step::Assemble {
            anode,
            cathode,
            catholyte,
            catholyte_g,
            anolyte,
            anolyte_g,
            box_salt_g,
        } => {
            if lab.state().electro_cells.contains_key(CELL) {
                return Err(Fail::Code("occupied"));
            }
            let cathode = cathode
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| chlor_alkali::IRON_CATHODE.into());
            let anode = chosen(lab, anode, "invalid_electrode")?;
            let catholyte = chosen(lab, catholyte, "not_brine")?;
            let anolyte = chosen(lab, anolyte, "not_brine")?;
            finite(&[*box_salt_g])?;
            let box_salt_kg = if *box_salt_g == 0.0 {
                0.0
            } else {
                grams_of(lab, chlor_alkali::SALT, *box_salt_g)?
            };
            Operation::AssembleDiaphragmCell {
                cell: CELL.into(),
                anode_kg: lot_kg(lab, &anode).ok_or(Fail::Code("short"))?,
                anode,
                cathode_kg: lot_kg(lab, &cathode).ok_or(Fail::Code("short"))?,
                cathode,
                catholyte_kg: grams_of(lab, &catholyte, *catholyte_g)?,
                catholyte,
                anolyte_kg: grams_of(lab, &anolyte, *anolyte_g)?,
                anolyte,
                box_salt: chlor_alkali::SALT.into(),
                box_salt_kg,
            }
        }
        Step::Run {
            current_a,
            hours,
            temperature_c,
            vent_hydrogen,
        } => {
            finite(&[*current_a, *hours, *temperature_c])?;
            if !lab.state().electro_cells.contains_key(CELL) {
                return Err(Fail::Code("no_cell"));
            }
            Operation::RunDiaphragmCell {
                cell: CELL.into(),
                current_a: *current_a,
                duration_s: hours * 3600.0,
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                anode_gas: numbered_id(file, "anodegas"),
                cathode_gas: (!vent_hydrogen).then(|| numbered_id(file, "cathodegas")),
            }
        }
        Step::Blank { of } => Operation::Blank {
            of: Box::new(match of.as_ref() {
                Step::TitrateCatholyte { lot, grams } => Operation::TitrateCatholyte {
                    lot: lot.clone(),
                    sample_kg: blank_kg(*grams)?,
                },
                Step::AssayBleach { lot, grams } => Operation::AssayAvailableChlorine {
                    lot: lot.clone(),
                    sample_kg: blank_kg(*grams)?,
                },
                Step::AnalyseGas { lot } => Operation::AnalyseCellGas {
                    gas_lot: lot.clone(),
                },
                _ => return Err(Fail::Code("input")),
            }),
        },
        Step::AnalyseGas { lot } => Operation::AnalyseCellGas {
            gas_lot: chosen(lab, lot, "not_cell_gas")?,
        },
        Step::WeighElectrode { side } => {
            if !lab.state().electro_cells.contains_key(CELL) {
                return Err(Fail::Code("no_cell"));
            }
            Operation::WeighElectroElectrode {
                cell: CELL.into(),
                side: match side.as_str() {
                    "anode" => ElectrodeSide::Anode,
                    "cathode" => ElectrodeSide::Cathode,
                    _ => return Err(Fail::Code("input")),
                },
            }
        }
        Step::Observe { target } => {
            let target = target.as_deref().unwrap_or_default();
            if target.is_empty() || target == CELL {
                if !lab.state().electro_cells.contains_key(CELL) {
                    return Err(Fail::Code("no_cell"));
                }
                Operation::ObserveElectro {
                    target: CELL.into(),
                }
            } else {
                Operation::ObserveElectro {
                    target: chosen(lab, target, "short")?,
                }
            }
        }
        Step::Disassemble => {
            if !lab.state().electro_cells.contains_key(CELL) {
                return Err(Fail::Code("no_cell"));
            }
            Operation::DisassembleElectroCell {
                cell: CELL.into(),
                anode_out: new_id(file, "anode"),
                cathode_out: new_id(file, "cathode"),
                anolyte_out: numbered_id(file, "anolyte"),
                catholyte_out: Some(numbered_id(file, "catholyte")),
            }
        }
        Step::TitrateCatholyte { lot, grams } => {
            let lot = chosen(lab, lot, "not_liquor")?;
            Operation::TitrateCatholyte {
                sample_kg: grams_of(lab, &lot, *grams)?,
                lot,
            }
        }
        Step::Absorb {
            gas,
            lime,
            lime_g,
            temperature_c,
            hours,
        } => {
            finite(&[*temperature_c, *hours])?;
            let lime = lime
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| chlor_alkali::SLAKED_LIME.into());
            let lime = chosen(lab, &lime, "not_lime")?;
            let gas = chosen(lab, gas, "no_chlorine")?;
            Operation::AbsorbChlorine {
                lime_kg: grams_of(lab, &lime, *lime_g)?,
                lime,
                gas,
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                exposure_s: hours * 3600.0,
                into: numbered_id(file, "powder"),
                off_gas: new_id(file, "offgas"),
            }
        }
        Step::AssayBleach { lot, grams } => {
            let lot = chosen(lab, lot, "not_lime")?;
            Operation::AssayAvailableChlorine {
                sample_kg: grams_of(lab, &lot, *grams)?,
                lot,
            }
        }
        Step::WeighLot { lot } => Operation::WeighLot {
            lot: lot.clone(),
            instrument: electro::BALANCE.into(),
        },
    })
}

fn run_step(file: &mut SaltCellFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    let lab = lab_of(file, live)?;
    let op = operation(file, lab, step)?;
    execute(file, live, op)
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    let refused = || Fail::Code("input");
    if input.len() > 64 * 1024 {
        return Err(refused());
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| refused())?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(refused());
    }
    Ok(steps)
}

fn step_action(step: &Step) -> &'static str {
    match step {
        Step::Blank { of } => step_action(of),
        Step::Brine { .. } => "salt_brine",
        Step::Assemble { .. } => "salt_assemble",
        Step::Run { .. } => "salt_run",
        Step::AnalyseGas { .. } => "salt_gas",
        Step::WeighElectrode { .. } => "salt_weigh",
        Step::Observe { .. } => "salt_observe",
        Step::Disassemble => "salt_disassemble",
        Step::TitrateCatholyte { .. } => "salt_titrate",
        Step::Absorb { .. } => "salt_absorb",
        Step::AssayBleach { .. } => "salt_assay",
        Step::WeighLot { .. } => "salt_weigh",
    }
}

/// The name key of a work (the screen names its draft the same way).
fn work_action(steps: &[Step]) -> &'static str {
    steps
        .iter()
        .map(step_action)
        .find(|a| MAIN_ACTIONS.contains(a))
        .or_else(|| steps.first().map(step_action))
        .unwrap_or("salt_observe")
}

fn work_on(mut file: SaltCellFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live = None;
    lab_of(&mut file, &mut live)?;
    let start = self::steps(&file).len();
    let batch = file.works.len();
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        let end = self::steps(&file).len();
        match file.works.get_mut(batch) {
            Some(work) => work.end = end,
            None => file.works.push(WorkBatch {
                start,
                end,
                action: work_action(steps).into(),
            }),
        }
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

fn reading(m: &Measurement) -> Value {
    json!({
        "value": m.value,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
    })
}

/// The reading taken at `vessel` by `instrument` (any instrument when empty).
fn read_at(step: &RecordedStep, vessel: &str, instrument: &str) -> Value {
    step.result
        .measurements
        .iter()
        .find(|m| {
            (vessel.is_empty() || m.vessel == vessel)
                && (instrument.is_empty() || m.instrument == instrument)
        })
        .map_or(Value::Null, reading)
}

/// The event seen during a step, if any.
fn events(step: &RecordedStep) -> Vec<ChlorAlkaliEvent> {
    step.result
        .observations
        .iter()
        .filter_map(|o| match &o.kind {
            ObservationKind::Electro(ElectroObservation::SaltEvent(e)) => Some(*e),
            _ => None,
        })
        .collect()
}

fn last_step(file: &SaltCellFile, keep: impl Fn(&Operation) -> bool) -> Option<&RecordedStep> {
    steps(file).iter().rev().find(|s| keep(&s.operation))
}

fn salt_evaluation(step: &RecordedStep) -> Option<&ChlorAlkaliEvaluation> {
    step.result.warnings.iter().find_map(|w| match w {
        Warning::Electro(e) => match e.as_ref() {
            ElectroEvaluation::ChlorAlkali(e) => Some(e.as_ref()),
            _ => None,
        },
        _ => None,
    })
}

/// The charge a run passed, C: the ammeter reading times the time the current
/// flowed.
fn run_charge(step: &RecordedStep) -> Option<f64> {
    let ammeter = step
        .result
        .measurements
        .iter()
        .find(|m| m.unit == Unit::Ampere)?;
    match salt_evaluation(step) {
        Some(ChlorAlkaliEvaluation::Run { report, .. }) => Some(ammeter.value * report.run_s),
        _ => None,
    }
}

fn run_of(s: &RecordedStep) -> Value {
    let Operation::RunDiaphragmCell {
        duration_s,
        anode_gas,
        cathode_gas,
        ..
    } = &s.operation
    else {
        return Value::Null;
    };
    let by_unit = |unit: Unit| -> Vec<Value> {
        s.result
            .measurements
            .iter()
            .filter(|m| m.unit == unit)
            .map(reading)
            .collect()
    };
    let volts = by_unit(Unit::Volt);
    let stopped = events(s).into_iter().find_map(|e| match e {
        ChlorAlkaliEvent::SupplyStopped(reason) => Some(json!(reason)),
        _ => None,
    });
    json!({
        "hours": duration_s / 3600.0,
        "voltage_start": volts.first(),
        "voltage_end": volts.get(1),
        "current": by_unit(Unit::Ampere).first(),
        "temperature_k": by_unit(Unit::Kelvin).first(),
        "charge_c": run_charge(s),
        "stopped": stopped,
        "anode_gas": anode_gas,
        "cathode_gas": cathode_gas,
    })
}

fn gas_of(s: &RecordedStep) -> Value {
    let Operation::AnalyseCellGas { gas_lot } = &s.operation else {
        return Value::Null;
    };
    let burns = events(s).into_iter().find_map(|e| match e {
        ChlorAlkaliEvent::GasResidue { burns } => Some(burns),
        _ => None,
    });
    let at = |v: &str| read_at(s, v, electro::GAS_BURETTE);
    let result = |name: &str| read_at(s, chlor_alkali::GAS_SAMPLE, name);
    json!({
        "lot": gas_lot,
        "tag": tag_of(gas_lot),
        "number": number_of(gas_lot),
        "holder": at(chlor_alkali::GAS_HOLDER),
        "sample": at(chlor_alkali::GAS_SAMPLE),
        "after_chlorine": at(chlor_alkali::GAS_AFTER_CHLORINE),
        "after_carbon_dioxide": at(chlor_alkali::GAS_AFTER_CARBON_DIOXIDE),
        "after_oxygen": at(chlor_alkali::GAS_AFTER_OXYGEN),
        "chlorine_share": result(chlor_alkali::GAS_CHLORINE_SHARE),
        "carbon_dioxide_share": result(chlor_alkali::GAS_CARBON_DIOXIDE_SHARE),
        "oxygen_share": result(chlor_alkali::GAS_OXYGEN_SHARE),
        "residue_share": result(chlor_alkali::GAS_RESIDUE_SHARE),
        "residue_burns": burns,
    })
}

fn catholyte_of(s: &RecordedStep) -> Value {
    let Operation::TitrateCatholyte { lot, .. } = &s.operation else {
        return Value::Null;
    };
    json!({
        "lot": lot,
        "tag": tag_of(lot),
        "number": number_of(lot),
        "balance": read_at(s, lot, electro::BALANCE),
        "whole": read_at(s, chlor_alkali::CATHOLYTE_WHOLE, electro::BALANCE),
        "acid_burette": read_at(s, chlor_alkali::ALKALI_TITRATION, chlor_alkali::BURETTE),
        "silver_burette": read_at(s, chlor_alkali::CHLORIDE_TITRATION, chlor_alkali::BURETTE),
        "naoh_fraction": read_at(s, "", chlor_alkali::NAOH_FRACTION),
        "nacl_fraction": read_at(s, "", chlor_alkali::NACL_FRACTION),
        "naoh_concentration": read_at(s, "", chlor_alkali::NAOH_CONCENTRATION),
        "nacl_concentration": read_at(s, "", chlor_alkali::NACL_CONCENTRATION),
        "current_efficiency": read_at(s, "", chlor_alkali::CURRENT_EFFICIENCY),
        "titrated_at_once": events(s).contains(&ChlorAlkaliEvent::TitratedAtOnce),
    })
}

fn absorb_of(s: &RecordedStep) -> Value {
    let Operation::AbsorbChlorine {
        lime,
        into,
        off_gas,
        exposure_s,
        ..
    } = &s.operation
    else {
        return Value::Null;
    };
    json!({
        "lime": lime,
        "lime_balance": read_at(s, lime, electro::BALANCE),
        "product": into,
        "product_number": number_of(into),
        "product_balance": read_at(s, into, electro::BALANCE),
        "temperature_k": read_at(s, into, electro::THERMOMETER),
        "hours": exposure_s / 3600.0,
        "off_gas": off_gas,
    })
}

fn assay_of(s: &RecordedStep) -> Value {
    let Operation::AssayAvailableChlorine { lot, .. } = &s.operation else {
        return Value::Null;
    };
    json!({
        "lot": lot,
        "tag": tag_of(lot),
        "number": number_of(lot),
        "balance": read_at(s, lot, electro::BALANCE),
        "burette": read_at(s, chlor_alkali::BLEACH_TITRATION, chlor_alkali::BURETTE),
        "available_chlorine": read_at(s, "", chlor_alkali::AVAILABLE_CHLORINE),
        "titrated_at_once": events(s).contains(&ChlorAlkaliEvent::TitratedAtOnce),
    })
}

fn weighed_of(s: &RecordedStep) -> Value {
    let target = match &s.operation {
        Operation::WeighLot { lot, .. } => {
            json!({"id": lot, "tag": tag_of(lot), "number": number_of(lot)})
        }
        Operation::WeighElectroElectrode { side, .. } => json!({
            "side": match side {
                ElectrodeSide::Anode => "anode",
                ElectrodeSide::Cathode => "cathode",
            }
        }),
        _ => return Value::Null,
    };
    json!({"target": target, "reading": read_at(s, "", electro::BALANCE)})
}

/// What a look saw; of the cell also the charge passed since it was charged
/// (from the ammeter readings and the clock).
fn seen_of(all: &[RecordedStep], index: usize) -> Value {
    let Some(s) = all.get(index) else {
        return Value::Null;
    };
    s.result.observations.first().map_or(Value::Null, |o| {
        let seen = match &o.kind {
            ObservationKind::Electro(e) => json!(e),
            _ => Value::Null,
        };
        let charge = (o.vessel == CELL).then(|| {
            all[..index]
                .iter()
                .rev()
                .take_while(|s| !matches!(s.operation, Operation::AssembleDiaphragmCell { .. }))
                .filter_map(run_charge)
                .sum::<f64>()
        });
        json!({
            "id": o.vessel,
            "tag": tag_of(&o.vessel),
            "number": number_of(&o.vessel),
            "seen": seen,
            "charge_c": charge,
        })
    })
}

fn latest(
    file: &SaltCellFile,
    keep: impl Fn(&Operation) -> bool,
    view: fn(&RecordedStep) -> Value,
) -> Value {
    last_step(file, keep).map_or(Value::Null, view)
}

fn seen_view(file: &SaltCellFile) -> Value {
    let all = steps(file);
    all.iter()
        .rposition(|s| matches!(s.operation, Operation::ObserveElectro { .. }))
        .map_or(Value::Null, |i| seen_of(all, i))
}

/// A blank test's step as its analysis would show it.
fn as_analysis(s: &RecordedStep) -> Option<RecordedStep> {
    match &s.operation {
        Operation::Blank { of } => Some(RecordedStep {
            operation: (**of).clone(),
            result: s.result.clone(),
        }),
        _ => None,
    }
}

/// One work's results, in the order it was done.
fn entries(all: &[RecordedStep], work: &WorkBatch) -> Vec<Value> {
    let mut out = Vec::new();
    for index in work.start..work.end.min(all.len()) {
        let blank = as_analysis(&all[index]);
        let s = blank.as_ref().unwrap_or(&all[index]);
        let (kind, data) = match &s.operation {
            Operation::PrepareSaltBrine { into, .. } => (
                "brine",
                json!({
                    "lot": into,
                    "number": number_of(into),
                    "balance": read_at(s, into, electro::BALANCE),
                }),
            ),
            Operation::RunDiaphragmCell { .. } => ("run", run_of(s)),
            Operation::AnalyseCellGas { .. } => ("gas", gas_of(s)),
            Operation::TitrateCatholyte { .. } => ("catholyte", catholyte_of(s)),
            Operation::AbsorbChlorine { .. } => ("absorb", absorb_of(s)),
            Operation::AssayAvailableChlorine { .. } => ("assay", assay_of(s)),
            Operation::WeighLot { .. } | Operation::WeighElectroElectrode { .. } => {
                ("weigh", weighed_of(s))
            }
            Operation::ObserveElectro { .. } => ("seen", seen_of(all, index)),
            _ => continue,
        };
        out.push(json!({"at": index - work.start, "kind": kind, "data": data,
            "blank": blank.is_some()}));
    }
    out
}

/// The newest works' results, newest first.
fn batches_view(file: &SaltCellFile) -> Vec<Value> {
    let all = steps(file);
    file.works
        .iter()
        .enumerate()
        .rev()
        .take(MAXIMUM_SHOWN_BATCHES)
        .map(|(index, w)| {
            json!({
                "action": w.action,
                "batch_index": index,
                "batch_count": file.works.len(),
                "entries": entries(all, w),
            })
        })
        .collect()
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
                "number": number_of(id),
                "kg": lot_kg(lab, id),
                "material": lot.material,
            })
        })
        .collect()
}

fn cell_view(lab: &Lab) -> Value {
    match lab.state().electro_cells.get(CELL) {
        Some(ElectroCellSlot::Diaphragm(c)) => json!({
            "id": CELL,
            "anode": c.anode_material,
            // The ammeter and the clock know the charge passed.
            "charge_c": c.cumulative_charge_c,
        }),
        _ => Value::Null,
    }
}

fn public_state(file: &SaltCellFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "lots": lots_view(lab),
            "cell": cell_view(lab),
            "run": latest(file, |o| matches!(o, Operation::RunDiaphragmCell { .. }), run_of),
            "gas": latest(file, |o| matches!(o, Operation::AnalyseCellGas { .. }), gas_of),
            "catholyte": latest(file, |o| matches!(o, Operation::TitrateCatholyte { .. }), catholyte_of),
            "absorb": latest(file, |o| matches!(o, Operation::AbsorbChlorine { .. }), absorb_of),
            "assay": latest(file, |o| matches!(o, Operation::AssayAvailableChlorine { .. }), assay_of),
            "weighed": latest(file, |o| matches!(o, Operation::WeighLot { .. } | Operation::WeighElectroElectrode { .. }), weighed_of),
            "seen": seen_view(file),
            "batches": batches_view(file),
        }),
    };
    json!({"ok": true, "bench": bench, "claim": file.claim})
}

/// Read an archive: the record is replayed step by step.
fn restore(input: &str) -> Result<(SaltCellFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("salt cell archive too large".to_string().into());
    }
    let file: SaltCellFile = serde_json::from_str(input).map_err(reason)?;
    let recorded = steps(&file).len();
    if file.serial > i64::MAX as u64
        || file
            .works
            .iter()
            .any(|w| w.start > w.end || w.end > recorded)
    {
        return Err("invalid salt cell archive".to_string().into());
    }
    let lab = file
        .experiment
        .as_ref()
        .map(Lab::replay)
        .transpose()
        .map_err(reason)?;
    Ok((file, lab))
}

type Work = crate::background::Background<Result<(String, Vec<String>), Fail>>;

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct ChlorAlkaliSession {
    file: SaltCellFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for ChlorAlkaliSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: SaltCellFile::default(),
            live_lab: None,
            work: None,
            estimates: crate::background::Tickets::default(),
            base,
        }
    }
}

impl ChlorAlkaliSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn state_value(&self) -> Value {
        public_state(&self.file, self.live_lab.as_ref())
    }

    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.live_lab = lab;
        self.file = file;
        Ok(self.state_value())
    }
}

#[godot_api]
impl ChlorAlkaliSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the salt cell bench.
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// Time an operation needs, s, without running it (operation as JSON).
    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        respond((|| {
            let op: Operation = serde_json::from_str(&operation.to_string()).map_err(reason)?;
            let seconds = operation_seconds(&op).or_else(|| electro::operation_seconds(&op));
            Ok(json!({"ok": true, "seconds": seconds}))
        })())
    }

    /// RT1: carry out `steps_json` on a replay copy of the bench.
    #[func]
    fn work_now(&mut self, steps_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let steps = parse_steps(&steps_json.to_string())?;
            let (before, stages) = work_on(self.file.clone(), &steps)?;
            Ok(json!({"ok": true, "before": before, "stages": stages}))
        })())
    }

    /// UI3: `work_now` off the main thread (`action` is `steps`).
    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, _days: i64) -> VarDictionary {
        if self.work.is_some() {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into(),
            )));
        }
        let steps = (|| {
            if action != "steps" {
                return Err(Fail::Code("input"));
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
        match Work::spawn("panel", move || work_on(file, &steps)) {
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

    /// RT1: `work_now` for an estimate, off the main thread.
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
        match Work::spawn("estimate", move || work_on(file, &steps)) {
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

    /// The notebook claim the 「研究ノート」 column works on (`0`: none).
    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| Fail::Code("input"))?;
            self.file.claim = (id > 0).then_some(id);
            Ok(self.state_value())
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

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(code)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "salt_cell",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("ELEC2b diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "SaltCell",
                    "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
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

    fn steps_of(value: Value) -> Vec<Step> {
        parse_steps(&value.to_string()).unwrap()
    }

    fn brine_ids(file: &SaltCellFile) -> Vec<String> {
        steps(file)
            .iter()
            .filter_map(|s| match &s.operation {
                Operation::PrepareSaltBrine { into, .. } => Some(into.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn bench_work_shows_readings_only_and_restores() {
        let mut file = SaltCellFile::default();
        let mut live = None;
        for step in steps_of(json!([
            {"kind": "brine", "water_g": 550.0, "salt_g": 104.5},
            {"kind": "brine", "water_g": 400.0, "salt_g": 200.0},
        ])) {
            run_step(&mut file, &mut live, &step).unwrap();
        }
        let brines = brine_ids(&file);
        let mass = |live: &Option<Lab>, id: &str| lot_kg(live.as_ref().unwrap(), id).unwrap() * 1e3;
        let assemble = steps_of(json!([{
            "kind": "assemble", "anode": chlor_alkali::CARBON_ANODE,
            "catholyte": brines[0], "catholyte_g": mass(&live, &brines[0]),
            "anolyte": brines[1], "anolyte_g": mass(&live, &brines[1]),
            "box_salt_g": 400.0,
        }]));
        run_step(&mut file, &mut live, &assemble[0]).unwrap();
        let (_, stages) = work_on(
            file.clone(),
            &steps_of(json!([
                {"kind": "run", "current_a": 1.5, "hours": 20.0, "temperature_c": 85.0},
                {"kind": "observe"},
            ])),
        )
        .unwrap();
        let (mut file, mut live) = restore(stages.last().unwrap()).unwrap();
        let state = public_state(&file, live.as_ref());
        let run = &state["bench"]["run"];
        assert!(run["voltage_end"]["value"].as_f64().unwrap() > 2.4);
        assert!(run["stopped"].is_null());
        let anode_gas = run["anode_gas"].as_str().unwrap().to_owned();
        for step in steps_of(json!([
            {"kind": "analyse_gas", "lot": anode_gas},
            {"kind": "disassemble"},
        ])) {
            run_step(&mut file, &mut live, &step).unwrap();
        }
        let catholyte = steps(&file)
            .iter()
            .rev()
            .find_map(|s| match &s.operation {
                Operation::DisassembleElectroCell { catholyte_out, .. } => catholyte_out.clone(),
                _ => None,
            })
            .unwrap();
        for step in steps_of(json!([
            {"kind": "titrate_catholyte", "lot": catholyte, "grams": 10.0},
            {"kind": "absorb", "gas": anode_gas, "lime_g": 40.0,
             "temperature_c": 35.0, "hours": 4.0},
        ])) {
            run_step(&mut file, &mut live, &step).unwrap();
        }
        let powder = public_state(&file, live.as_ref())["bench"]["absorb"]["product"]
            .as_str()
            .unwrap()
            .to_owned();
        run_step(
            &mut file,
            &mut live,
            &steps_of(json!([{"kind": "assay_bleach", "lot": powder, "grams": 5.0}]))[0],
        )
        .unwrap();
        let state = public_state(&file, live.as_ref());
        let bench = &state["bench"];
        assert!(bench["gas"]["chlorine_share"]["value"].as_f64().unwrap() > 0.5);
        assert!(
            bench["catholyte"]["naoh_fraction"]["value"]
                .as_f64()
                .unwrap()
                > 0.01
        );
        assert!(
            bench["assay"]["available_chlorine"]["value"]
                .as_f64()
                .unwrap()
                > 0.2
        );
        // No composition or backend truth reaches the screen.
        let text = state.to_string();
        for hidden in [
            "na_mol",
            "Evaluation",
            "report",
            "components",
            "hypochlorite",
        ] {
            assert!(!text.contains(hidden), "{hidden}: {text}");
        }
        // The export restores to the same state.
        let exported = serde_json::to_string(&file).unwrap();
        let (again, lab) = restore(&exported).unwrap();
        assert_eq!(public_state(&again, lab.as_ref()), state);
    }

    #[test]
    fn refusals_have_codes() {
        let mut file = SaltCellFile::default();
        let mut live = None;
        let mut code = |v: Value| match run_step(&mut file, &mut live, &steps_of(json!([v]))[0]) {
            Err(Fail::Code(c)) => c,
            Err(Fail::Other(e)) => panic!("{e}"),
            Ok(()) => panic!("accepted {v}"),
        };
        assert_eq!(
            code(json!({"kind": "run", "current_a": 1.0, "hours": 1.0, "temperature_c": 85.0})),
            "no_cell"
        );
        assert_eq!(
            code(json!({"kind": "brine", "water_g": 99999.0, "salt_g": 1.0})),
            "short"
        );
        assert_eq!(
            code(json!({"kind": "titrate_catholyte", "lot": "nothing", "grams": 5.0})),
            "short"
        );
        assert_eq!(
            code(json!({"kind": "assay_bleach",
                "lot": chlor_alkali::SALT, "grams": 5.0})),
            "not_lime"
        );
        assert_eq!(
            code(json!({"kind": "assemble", "anode": chlor_alkali::SALT,
                "catholyte": chlor_alkali::WATER, "catholyte_g": 500.0,
                "anolyte": chlor_alkali::SLAKED_LIME, "anolyte_g": 100.0, "box_salt_g": 0.0})),
            "invalid_electrode"
        );
        assert!(matches!(parse_steps("[]"), Err(Fail::Code("input"))));
        // ELEC2c: nothing of the named kind is on the bench yet.
        for (value, expected) in [
            (
                json!({"kind": "analyse_gas", "lot": "auto:anodegas"}),
                "not_cell_gas",
            ),
            (
                json!({"kind": "titrate_catholyte", "lot": "auto:catholyte", "grams": 10.0}),
                "not_liquor",
            ),
            (
                json!({"kind": "absorb", "gas": "auto:anodegas", "lime_g": 10.0,
                    "temperature_c": 35.0, "hours": 1.0}),
                "no_chlorine",
            ),
            (
                json!({"kind": "assay_bleach", "lot": "auto:powder", "grams": 5.0}),
                "not_lime",
            ),
            (
                json!({"kind": "assemble", "anode": chlor_alkali::CARBON_ANODE,
                    "catholyte": "", "catholyte_g": 500.0, "anolyte": "",
                    "anolyte_g": 100.0, "box_salt_g": 0.0}),
                "not_brine",
            ),
            (json!({"kind": "observe"}), "no_cell"),
            (
                json!({"kind": "weigh_electrode", "side": "anode"}),
                "no_cell",
            ),
        ] {
            assert_eq!(code(value.clone()), expected, "{value}");
        }
    }

    /// ELEC2c: one work can charge, run, take apart and analyse what the run
    /// made; its results come back in the order they were done.
    #[test]
    fn one_work_runs_and_analyses_its_own_products() {
        let mut file = SaltCellFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        let (_, stages) = work_on(
            file,
            &steps_of(json!([
                {"kind": "brine", "water_g": 550.0, "salt_g": 104.5},
                {"kind": "brine", "water_g": 400.0, "salt_g": 200.0},
            ])),
        )
        .unwrap();
        let (file, live) = restore(stages.last().unwrap()).unwrap();
        assert_eq!(
            public_state(&file, live.as_ref())["bench"]["batches"][0]["action"],
            "salt_brine"
        );
        let brines = brine_ids(&file);
        let grams = |id: &str| lot_kg(live.as_ref().unwrap(), id).unwrap() * 1e3;
        let (_, stages) = work_on(
            file.clone(),
            &steps_of(json!([
                {"kind": "assemble", "anode": chlor_alkali::MAGNETITE_ANODE,
                    "catholyte": brines[0], "catholyte_g": grams(&brines[0]),
                    "anolyte": brines[1], "anolyte_g": grams(&brines[1]),
                    "box_salt_g": 400.0},
                {"kind": "run", "current_a": 1.5, "hours": 20.0, "temperature_c": 85.0},
                {"kind": "analyse_gas", "lot": "auto:anodegas"},
                {"kind": "analyse_gas", "lot": "auto:cathodegas"},
                {"kind": "weigh_electrode", "side": "anode"},
                {"kind": "observe"},
                {"kind": "disassemble"},
                {"kind": "titrate_catholyte", "lot": "auto:catholyte", "grams": 10.0},
                {"kind": "absorb", "gas": "auto:anodegas", "lime_g": 40.0,
                    "temperature_c": 35.0, "hours": 4.0},
                {"kind": "assay_bleach", "lot": "auto:powder", "grams": 5.0},
                {"kind": "observe", "target": "auto:powder"},
            ])),
        )
        .unwrap();
        let (file, live) = restore(stages.last().unwrap()).unwrap();
        let state = public_state(&file, live.as_ref());
        let batch = &state["bench"]["batches"][0];
        assert_eq!(batch["action"], "salt_run");
        assert_eq!(
            (&batch["batch_index"], &batch["batch_count"]),
            (&json!(1), &json!(2))
        );
        let entries = batch["entries"].as_array().unwrap();
        let kinds: Vec<&str> = entries
            .iter()
            .map(|e| e["kind"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            [
                "run",
                "gas",
                "gas",
                "weigh",
                "seen",
                "catholyte",
                "absorb",
                "assay",
                "seen"
            ]
        );
        let run = &entries[0]["data"];
        let charge = run["charge_c"].as_f64().unwrap();
        let ammeter = run["current"]["value"].as_f64().unwrap();
        assert!((charge - ammeter * 72_000.0).abs() < 1e-6, "{charge}");
        assert_eq!(entries[1]["data"]["tag"], "anodegas");
        assert_eq!(entries[2]["data"]["residue_burns"], true);
        assert_eq!(entries[4]["data"]["tag"], "cell");
        assert_eq!(entries[4]["data"]["charge_c"].as_f64().unwrap(), charge);
        let catholyte = &entries[5]["data"];
        let efficiency = catholyte["current_efficiency"]["value"].as_f64().unwrap();
        assert!((0.5..0.9).contains(&efficiency), "{efficiency}");
        assert!(catholyte["whole"]["value"].as_f64().unwrap() > 0.4);
        assert!(catholyte["naoh_concentration"]["value"].as_f64().unwrap() > 1.0);
        assert!(catholyte["nacl_concentration"]["value"].as_f64().unwrap() > 50.0);
        assert!(
            entries[7]["data"]["available_chlorine"]["value"]
                .as_f64()
                .unwrap()
                > 0.2
        );
        assert!(entries[8]["data"]["seen"]["SaltLot"].is_object());
        // ELEC2c.1: same-name containers are numbered in the order made.
        assert!(
            brines[0].ends_with("-1") && brines[1].ends_with("-2"),
            "{brines:?}"
        );
        let before = &state["bench"]["batches"][1]["entries"];
        assert_eq!(
            (&before[0]["data"]["number"], &before[1]["data"]["number"]),
            (&json!(1), &json!(2))
        );
        assert_eq!(entries[1]["data"]["number"], 1);
        assert_eq!(catholyte["number"], 1);
        assert_eq!(entries[6]["data"]["product_number"], 1);
        assert_eq!(entries[8]["data"]["number"], 1);
        let (_, stages) = work_on(
            file.clone(),
            &steps_of(json!([{"kind": "brine", "water_g": 100.0, "salt_g": 10.0}])),
        )
        .unwrap();
        let (next, lab) = restore(stages.last().unwrap()).unwrap();
        let next = public_state(&next, lab.as_ref());
        // The first two brines went into the cell; the next is the third.
        assert_eq!(
            next["bench"]["batches"][0]["entries"][0]["data"]["number"],
            3
        );
        let numbered: Vec<(String, u64)> = next["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|l| Some((l["tag"].as_str()?.to_owned(), l["number"].as_u64()?)))
            .collect();
        for tag in ["brine", "cathodegas", "anolyte", "catholyte", "powder"] {
            assert!(numbered.iter().any(|(t, _)| t == tag), "{tag} {numbered:?}");
        }
        for hidden in [
            "na_mol",
            "Evaluation",
            "report",
            "components",
            "hypochlorite",
            "catholyte_kg",
            "caustic",
        ] {
            assert!(!state.to_string().contains(hidden), "{hidden}");
        }
        let exported = serde_json::to_string(&file).unwrap();
        let (again, lab) = restore(&exported).unwrap();
        assert_eq!(public_state(&again, lab.as_ref()), state);
    }
}
