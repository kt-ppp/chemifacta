//! HP1b orchestration boundary of the high-pressure bench: wash, deoxidize,
//! burn hydrogen with air, mix, dry, compress, run the synthesis tube,
//! titrate ammonia, read a gas's water by a drying tube, analyse it in the
//! Hempel burette, weigh and look (docs/process/HP1b.md). The screens are
//! HP1c.
//!
//! HP1f-1: `open_coal_bench` makes the session's bench the coal gas bench
//! (the same operations and the coal ones: generators, shift, water wash,
//! copper wash and its regeneration, and the Hempel analysis with CO). The
//! screen is HP1f-1.2.
//!
//! A step may name `auto:<tag>` (the newest container of the kind when the
//! step runs, so one work can prepare a gas and use it); a step without
//! `mol` takes the whole holder. Gas amounts shown are litres at 0 C and
//! 1 atm (a holder's or cylinder's gauge). Made containers are numbered by
//! kind (`hp-<tag>-<step>-<number>`).
//!
//! Returns numbers, codes, container IDs and what is read or seen, never a
//! composition or a backend result. The complete laboratory record stays in
//! this backend archive and is replay-validated on restore. Experiments are
//! requested as research work (RT1): `work_now` / `start_work` run a list
//! of steps on a replay copy and return exports before and after each step.

use std::sync::OnceLock;

use chemifacta_core::high_pressure::{
    ATM_PA, STP_MOLAR_VOLUME_M3,
    air_separation::{Columns, Machine},
    coal_gas::Generator,
    compression::Drive,
    purification::DryingAgent,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, RecordedStep,
    Warning, air_separation, coal_gas, coke_oven,
    high_pressure::{self, HighPressureEvaluation, HighPressureObservation, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CELSIUS_ZERO_K: f64 = 273.15;
const MAXIMUM_SHOWN_BATCHES: usize = 3;
/// The steps that name a work, in order of precedence.
const MAIN_ACTIONS: [&str; 18] = [
    "air_plant",
    "air_liquefy",
    "air_boil_off",
    "coke_separate",
    "coke_ammonia_wash",
    "coke_water_wash",
    "hp_synthesis",
    "hp_titrate",
    "coal_copper",
    "coal_scrub",
    "coal_shift",
    "coal_generate",
    "hp_compress",
    "hp_burn",
    "coal_regenerate",
    "coal_trace",
    "coal_analyse",
    "hp_analyse",
];
/// The coal gas bench's experiments are numbered from here, apart from the
/// high-pressure bench's, so the research notebook never takes a run on one
/// bench for the same sample as a run on the other.
const COAL_SERIAL_BASE: u64 = 1 << 40;
/// HP1f-2.2: the air separation bench's and the coke-oven gas bench's are
/// numbered from their own, so no two benches share an experiment ID.
const AIR_SERIAL_BASE: u64 = 2 << 40;
const COKE_OVEN_SERIAL_BASE: u64 = 3 << 40;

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
struct HighPressureFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
    /// HP1f-1: this session's bench is the coal gas bench.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    coal: bool,
    /// HP1f-2a: this session's bench is the air separation bench (a coal gas
    /// bench with a liquefier, a still and separation plants).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    air: bool,
    /// HP1f-2b: this session's bench is the coke-oven gas cryogenic separation
    /// bench (pressurized water wash, ammonia water wash and cold box).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    coke_oven: bool,
}

/// One step of the bench panel (the screen sends a JSON array of these).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    Wash {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        water_kg: f64,
        water_c: f64,
    },
    Deoxidize {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        bed_c: f64,
    },
    /// Hydrogen (`gas`, default the electrolytic hydrogen) burnt with air.
    Burn {
        #[serde(default)]
        gas: Option<String>,
        hydrogen_mol: f64,
        air_mol: f64,
        cooling_c: f64,
    },
    Mix {
        first: String,
        first_mol: f64,
        second: String,
        second_mol: f64,
    },
    Dry {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        agent: DryingAgent,
        agent_g: f64,
    },
    Compress {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        outlet_atm: f64,
        stages: u32,
        cooling_c: f64,
        drive: Drive,
    },
    /// `catalyst`: `fused` or `reduced`.
    Synthesis {
        gas: String,
        catalyst: String,
        catalyst_g: f64,
        bed_c: f64,
        space_velocity: f64,
        hours: f64,
        condenser_c: f64,
    },
    /// NOTE2d: 「空試験も行う」 (and the empty receiver): the blank of an
    /// analysis step.
    Blank {
        of: Box<Step>,
    },
    Titrate {
        gas: String,
        sample_l: f64,
        acid_ml: f64,
    },
    Water {
        gas: String,
        sample_l: f64,
    },
    Analyse {
        gas: String,
    },
    Weigh {
        lot: String,
    },
    Observe {
        target: String,
    },
    /// HP1f-1: run a generator on coke.
    Generate {
        generator: Generator,
        coke_g: f64,
    },
    Shift {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        steam_ratio: f64,
        inlet_c: f64,
    },
    Scrub {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        pressure_atm: f64,
        water_kg: f64,
        water_c: f64,
    },
    /// `liquor`: a liquor container (default the stock).
    Copper {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        #[serde(default)]
        liquor: Option<String>,
        liquor_l: f64,
        temperature_c: f64,
    },
    Regenerate {
        liquor: String,
        temperature_c: f64,
    },
    /// The Hempel analysis with the cuprous chloride pipette.
    CoalAnalyse {
        gas: String,
    },
    /// HP1f-1.2: a little carbon monoxide by iodine pentoxide.
    CoalTrace {
        gas: String,
        sample_l: f64,
    },
    /// HP1f-2a: compress, purify and liquefy room air (`machine`: `linde` or
    /// `claude`; the engine's share and inlet only for `claude`).
    AirLiquefy {
        machine: Machine,
        air_mol: f64,
        pressure_atm: f64,
        flow_mol_s: f64,
        #[serde(default)]
        engine_fraction: f64,
        #[serde(default)]
        engine_c: f64,
        precool: bool,
    },
    /// HP1f-2a: boil part of the liquid air in a Dewar off.
    AirBoilOff {
        liquid: String,
        fraction: f64,
        pressure_atm: f64,
    },
    /// HP1f-2a: a separation plant on room air (`columns`: `single` or
    /// `double`).
    AirPlant {
        machine: Machine,
        columns: Columns,
        air_mol: f64,
        pressure_atm: f64,
        flow_mol_s: f64,
        stages_first: usize,
        #[serde(default)]
        stages_second: usize,
        #[serde(default)]
        engine_fraction: f64,
        #[serde(default)]
        engine_c: f64,
        precool: bool,
        #[serde(default)]
        boil_up: f64,
    },
    /// HP1f-2b: pressurized water wash of coke-oven gas (`mol`: default all).
    CokeWaterWash {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        pressure_atm: f64,
        water_kg: f64,
        water_c: f64,
    },
    /// HP1f-2b: 3 % ammonia water wash of H2S and residual CO2.
    CokeAmmoniaWash {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        liquor_kg: f64,
        temperature_c: f64,
    },
    /// HP1f-2b: 3-stage cryogenic separation of pretreated coke-oven gas.
    CokeSeparate {
        gas: String,
        #[serde(default)]
        mol: Option<f64>,
        flow_mol_s: f64,
        ethylene_c: f64,
        methane_c: f64,
        liquid_nitrogen_mol: f64,
        wash_c: f64,
        wash_stages: usize,
        expand_hydrogen: bool,
        #[serde(default)]
        precool: bool,
    },
}

/// A refusal the screen words (`code`), or an internal problem.
#[derive(Debug)]
enum Fail {
    Code(String),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

fn code(c: &str) -> Fail {
    Fail::Code(c.into())
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn elements() -> &'static chemifacta_core::element::ElementTable {
    static E: OnceLock<chemifacta_core::element::ElementTable> = OnceLock::new();
    E.get_or_init(|| chemifacta_core::element::ElementTable::builtin().expect("element table"))
}

fn classify(error: LabError) -> Fail {
    // The coal gas bench refuses with the same `hp:` codes.
    if let Some(c) = high_pressure::refusal_code(&error) {
        return Fail::Code(c);
    }
    match error {
        LabError::MissingVessel(_) => code("short"),
        other => Fail::Other(other.to_string()),
    }
}

fn steps(file: &HighPressureFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// The kinds of lots a step leaves behind (never used up on this bench).
const LOT_TAGS: [&str; 15] = [
    "airliquid",
    "airsoda",
    "airrest",
    "cokewater",
    "cokespent",
    "gendrain",
    "ash",
    "shiftwater",
    "scrubwater",
    "washwater",
    "deoxwater",
    "burnwater",
    "spent",
    "drain",
    "liquid",
];

/// The containers a step's operation names for what it makes.
fn outputs(op: &Operation) -> Vec<&str> {
    match op {
        Operation::HpWashGas {
            into, water_into, ..
        }
        | Operation::HpDeoxidizeGas {
            into, water_into, ..
        }
        | Operation::HpBurnHydrogen {
            into, water_into, ..
        }
        | Operation::HpCompressGas {
            into, water_into, ..
        }
        | Operation::CoalShiftGas {
            into, water_into, ..
        }
        | Operation::CoalScrubGas {
            into, water_into, ..
        } => vec![into, water_into],
        Operation::CoalRunGenerator {
            into,
            water_into,
            ash_into,
            ..
        } => vec![into, water_into, ash_into],
        Operation::CoalCopperWash {
            into, spent_into, ..
        } => vec![into, spent_into],
        Operation::CoalRegenerateLiquor {
            gas_into,
            liquor_into,
            ..
        } => vec![gas_into, liquor_into],
        Operation::AirLiquefy {
            liquid_into,
            gas_into,
            carbonate_into,
            ..
        } => vec![liquid_into, gas_into, carbonate_into],
        Operation::AirBoilOff {
            vapour_into,
            liquid_into,
            ..
        } => vec![vapour_into, liquid_into],
        Operation::AirRunPlant {
            nitrogen_into,
            oxygen_into,
            waste_into,
            carbonate_into,
            ..
        } => vec![nitrogen_into, oxygen_into, waste_into, carbonate_into],
        Operation::CokeWaterWash {
            into, water_into, ..
        } => vec![into, water_into],
        Operation::CokeAmmoniaWash {
            into, spent_into, ..
        } => vec![into, spent_into],
        Operation::CokeSeparate {
            hydrogen_into,
            ethylene_into,
            methane_into,
            tail_into,
            ..
        } => vec![hydrogen_into, ethylene_into, methane_into, tail_into],
        Operation::HpMixGases { into, .. } => vec![into],
        Operation::HpDryGas {
            into, spent_into, ..
        } => vec![into, spent_into],
        Operation::HpRunSynthesisTube {
            liquid_into,
            off_gas_into,
            ..
        } => vec![liquid_into, off_gas_into],
        _ => Vec::new(),
    }
}

/// A new container `hp-<tag>-<n>-<k>`, or `cg-...` on the coal gas bench so
/// the research notebook tells its records from the high-pressure bench's
/// (`n`: 1-based step index; `k`: the
/// containers of the kind are numbered in the order they were made, and a
/// used-up one keeps its number, so the screen and the research notebook
/// call them the same). A gas holder is made by every step that names it;
/// a lot only when something goes into it (the bench keeps it).
fn new_id(file: &HighPressureFile, lab: &Lab, tag: &str) -> String {
    let made = if LOT_TAGS.contains(&tag) {
        lab.state()
            .lots
            .keys()
            .filter(|id| tag_of(id) == tag)
            .count()
    } else {
        steps(file)
            .iter()
            .flat_map(|s| outputs(&s.operation))
            .filter(|id| tag_of(id) == tag)
            .count()
    };
    let prefix = if file.coal || file.air || file.coke_oven {
        "cg"
    } else {
        "hp"
    };
    format!("{prefix}-{tag}-{}-{}", steps(file).len() + 1, made + 1)
}

/// `<tag>-<n>-<k>` of a container made on either bench.
fn made_name(id: &str) -> Option<&str> {
    id.strip_prefix("hp-").or_else(|| id.strip_prefix("cg-"))
}

/// The number a made container is called by: `k` of `hp-<tag>-<n>-<k>`.
fn number_of(id: &str) -> Option<u32> {
    made_name(id)?.split('-').nth(2)?.parse().ok()
}

const STOCKS: [(&str, &str); 12] = [
    (coal_gas::COKE, "coke"),
    (coal_gas::COPPER_LIQUOR, "copper_liquor"),
    (coke_oven::COKE_OVEN_GAS, "coke_oven_gas"),
    (coke_oven::AMMONIA_WATER, "ammonia_water"),
    (coke_oven::LIQUID_NITROGEN, "liquid_nitrogen"),
    (
        high_pressure::ELECTROLYTIC_HYDROGEN,
        "electrolytic_hydrogen",
    ),
    (high_pressure::AIR, "air"),
    (high_pressure::WATER, "water"),
    (high_pressure::QUICKLIME, "quicklime"),
    (high_pressure::CAUSTIC_SODA, "caustic_soda"),
    (high_pressure::FUSED_CATALYST, "fused_catalyst"),
    (high_pressure::REDUCED_IRON_CATALYST, "reduced_catalyst"),
];

/// The container's role: stocks by name, else `<tag>` in `hp-<tag>-<n>`.
fn tag_of(id: &str) -> &str {
    if let Some((_, tag)) = STOCKS.iter().find(|(s, _)| *s == id) {
        return tag;
    }
    made_name(id)
        .and_then(|rest| rest.split('-').next())
        .unwrap_or("stock")
}

/// The step that made a container (0: a stock).
fn made_in(id: &str) -> usize {
    id.split('-')
        .find_map(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

/// A chosen container, with `auto:<tag>` the newest of the kind.
fn chosen(lab: &Lab, id: &str) -> Result<String, Fail> {
    match id.strip_prefix("auto:") {
        Some(tag) => lab
            .state()
            .pressure_gases
            .keys()
            .chain(lab.state().lots.keys())
            .filter(|id| tag_of(id) == tag)
            .max_by_key(|id| (made_in(id), (*id).clone()))
            .cloned()
            .ok_or_else(|| code("short")),
        None if id.is_empty() => Err(code("short")),
        None => Ok(id.into()),
    }
}

fn gas_mol(lab: &Lab, id: &str, mol: Option<f64>) -> Result<f64, Fail> {
    let held = lab
        .state()
        .pressure_gases
        .get(id)
        .ok_or_else(|| code("short"))?
        .amounts
        .total();
    match mol {
        None => Ok(held),
        Some(n) if n.is_finite() && n > 0.0 => Ok(n),
        Some(_) => Err(code("input")),
    }
}

fn finite(values: &[f64]) -> Result<(), Fail> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(code("input"))
    }
}

fn operation(file: &HighPressureFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    Ok(match step {
        Step::Blank { of } => Operation::Blank {
            of: Box::new(match of.as_ref() {
                Step::Titrate {
                    gas,
                    sample_l,
                    acid_ml,
                } => {
                    finite(&[*sample_l, *acid_ml])?;
                    Operation::HpTitrateAmmonia {
                        gas: gas.clone(),
                        sample_m3: sample_l * 1e-3,
                        acid_m3: acid_ml * 1e-6,
                    }
                }
                Step::Water { gas, sample_l } => {
                    finite(&[*sample_l])?;
                    Operation::HpMeasureGasWater {
                        gas: gas.clone(),
                        sample_m3: sample_l * 1e-3,
                    }
                }
                Step::Analyse { gas } => Operation::HpAnalyseGas { gas: gas.clone() },
                Step::CoalAnalyse { gas } => Operation::CoalAnalyseGas { gas: gas.clone() },
                Step::CoalTrace { gas, sample_l } => {
                    finite(&[*sample_l])?;
                    Operation::CoalMeasureCarbonMonoxide {
                        gas: gas.clone(),
                        sample_m3: sample_l * 1e-3,
                    }
                }
                _ => return Err(code("input")),
            }),
        },
        Step::Wash {
            gas,
            mol,
            water_kg,
            water_c,
        } => {
            finite(&[*water_kg, *water_c])?;
            let gas = chosen(lab, gas)?;
            Operation::HpWashGas {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                water: high_pressure::WATER.into(),
                water_kg: *water_kg,
                water_temperature_k: water_c + CELSIUS_ZERO_K,
                into: new_id(file, lab, "washed"),
                water_into: new_id(file, lab, "washwater"),
            }
        }
        Step::Deoxidize { gas, mol, bed_c } => {
            finite(&[*bed_c])?;
            let gas = chosen(lab, gas)?;
            Operation::HpDeoxidizeGas {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                bed_temperature_k: bed_c + CELSIUS_ZERO_K,
                into: new_id(file, lab, "deoxidized"),
                water_into: new_id(file, lab, "deoxwater"),
            }
        }
        Step::Burn {
            gas,
            hydrogen_mol,
            air_mol,
            cooling_c,
        } => {
            finite(&[*hydrogen_mol, *air_mol, *cooling_c])?;
            let hydrogen = chosen(
                lab,
                gas.as_deref()
                    .unwrap_or(high_pressure::ELECTROLYTIC_HYDROGEN),
            )?;
            Operation::HpBurnHydrogen {
                hydrogen,
                hydrogen_mol: *hydrogen_mol,
                air: high_pressure::AIR.into(),
                air_mol: *air_mol,
                cooling_temperature_k: cooling_c + CELSIUS_ZERO_K,
                into: new_id(file, lab, "burnt"),
                water_into: new_id(file, lab, "burnwater"),
            }
        }
        Step::Mix {
            first,
            first_mol,
            second,
            second_mol,
        } => {
            finite(&[*first_mol, *second_mol])?;
            Operation::HpMixGases {
                first: chosen(lab, first)?,
                first_mol: *first_mol,
                second: chosen(lab, second)?,
                second_mol: *second_mol,
                into: new_id(file, lab, "mixed"),
            }
        }
        Step::Dry {
            gas,
            mol,
            agent,
            agent_g,
        } => {
            finite(&[*agent_g])?;
            let gas = chosen(lab, gas)?;
            let stock = match agent {
                DryingAgent::Quicklime => high_pressure::QUICKLIME,
                DryingAgent::CausticSoda => high_pressure::CAUSTIC_SODA,
            };
            Operation::HpDryGas {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                agent: *agent,
                stock: stock.into(),
                agent_kg: agent_g * 1e-3,
                into: new_id(file, lab, "dried"),
                spent_into: new_id(file, lab, "spent"),
            }
        }
        Step::Compress {
            gas,
            mol,
            outlet_atm,
            stages,
            cooling_c,
            drive,
        } => {
            finite(&[*outlet_atm, *cooling_c])?;
            let gas = chosen(lab, gas)?;
            Operation::HpCompressGas {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                outlet_pressure_pa: outlet_atm * ATM_PA,
                stages: *stages,
                cooling_temperature_k: cooling_c + CELSIUS_ZERO_K,
                drive: *drive,
                into: new_id(file, lab, "pressed"),
                water_into: new_id(file, lab, "drain"),
            }
        }
        Step::Synthesis {
            gas,
            catalyst,
            catalyst_g,
            bed_c,
            space_velocity,
            hours,
            condenser_c,
        } => {
            finite(&[*catalyst_g, *bed_c, *space_velocity, *hours, *condenser_c])?;
            let catalyst = match catalyst.as_str() {
                "fused" => high_pressure::FUSED_CATALYST,
                "reduced" => high_pressure::REDUCED_IRON_CATALYST,
                _ => return Err(code("input")),
            };
            Operation::HpRunSynthesisTube {
                gas: chosen(lab, gas)?,
                catalyst: catalyst.into(),
                catalyst_kg: catalyst_g * 1e-3,
                bed_temperature_k: bed_c + CELSIUS_ZERO_K,
                space_velocity_per_h: *space_velocity,
                duration_s: hours * 3600.0,
                condenser_temperature_k: condenser_c + CELSIUS_ZERO_K,
                liquid_into: new_id(file, lab, "liquid"),
                off_gas_into: new_id(file, lab, "offgas"),
            }
        }
        Step::Titrate {
            gas,
            sample_l,
            acid_ml,
        } => {
            finite(&[*sample_l, *acid_ml])?;
            Operation::HpTitrateAmmonia {
                gas: chosen(lab, gas)?,
                sample_m3: sample_l * 1e-3,
                acid_m3: acid_ml * 1e-6,
            }
        }
        Step::Water { gas, sample_l } => {
            finite(&[*sample_l])?;
            Operation::HpMeasureGasWater {
                gas: chosen(lab, gas)?,
                sample_m3: sample_l * 1e-3,
            }
        }
        Step::Analyse { gas } => Operation::HpAnalyseGas {
            gas: chosen(lab, gas)?,
        },
        Step::Weigh { lot } => Operation::HpWeighLot {
            lot: chosen(lab, lot)?,
        },
        Step::Observe { target } => Operation::HpObserve {
            target: chosen(lab, target)?,
        },
        Step::Generate { generator, coke_g } => {
            finite(&[*coke_g])?;
            let tag = match generator {
                Generator::WaterGas => "watergas",
                Generator::ProducerGas => "producergas",
            };
            Operation::CoalRunGenerator {
                generator: *generator,
                coke: coal_gas::COKE.into(),
                coke_kg: coke_g * 1e-3,
                water: high_pressure::WATER.into(),
                into: new_id(file, lab, tag),
                water_into: new_id(file, lab, "gendrain"),
                ash_into: new_id(file, lab, "ash"),
            }
        }
        Step::Shift {
            gas,
            mol,
            steam_ratio,
            inlet_c,
        } => {
            finite(&[*steam_ratio, *inlet_c])?;
            let gas = chosen(lab, gas)?;
            Operation::CoalShiftGas {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                water: high_pressure::WATER.into(),
                steam_per_dry_gas: *steam_ratio,
                inlet_temperature_k: inlet_c + CELSIUS_ZERO_K,
                into: new_id(file, lab, "shifted"),
                water_into: new_id(file, lab, "shiftwater"),
            }
        }
        Step::Scrub {
            gas,
            mol,
            pressure_atm,
            water_kg,
            water_c,
        } => {
            finite(&[*pressure_atm, *water_kg, *water_c])?;
            let gas = chosen(lab, gas)?;
            Operation::CoalScrubGas {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                pressure_pa: pressure_atm * ATM_PA,
                water: high_pressure::WATER.into(),
                water_kg: *water_kg,
                water_temperature_k: water_c + CELSIUS_ZERO_K,
                into: new_id(file, lab, "scrubbed"),
                water_into: new_id(file, lab, "scrubwater"),
            }
        }
        Step::Copper {
            gas,
            mol,
            liquor,
            liquor_l,
            temperature_c,
        } => {
            finite(&[*liquor_l, *temperature_c])?;
            let gas = chosen(lab, gas)?;
            let liquor = chosen(lab, liquor.as_deref().unwrap_or(coal_gas::COPPER_LIQUOR))?;
            Operation::CoalCopperWash {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                liquor,
                liquor_l: *liquor_l,
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                into: new_id(file, lab, "coppered"),
                spent_into: new_id(file, lab, "spentliquor"),
            }
        }
        Step::Regenerate {
            liquor,
            temperature_c,
        } => {
            finite(&[*temperature_c])?;
            Operation::CoalRegenerateLiquor {
                liquor: chosen(lab, liquor)?,
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                gas_into: new_id(file, lab, "recovered"),
                liquor_into: new_id(file, lab, "leanliquor"),
            }
        }
        Step::CoalAnalyse { gas } => Operation::CoalAnalyseGas {
            gas: chosen(lab, gas)?,
        },
        Step::CoalTrace { gas, sample_l } => {
            finite(&[*sample_l])?;
            Operation::CoalMeasureCarbonMonoxide {
                gas: chosen(lab, gas)?,
                sample_m3: sample_l * 1e-3,
            }
        }
        Step::AirLiquefy {
            machine,
            air_mol,
            pressure_atm,
            flow_mol_s,
            engine_fraction,
            engine_c,
            precool,
        } => {
            finite(&[
                *air_mol,
                *pressure_atm,
                *flow_mol_s,
                *engine_fraction,
                *engine_c,
            ])?;
            Operation::AirLiquefy {
                machine: *machine,
                air_mol: *air_mol,
                high_pressure_pa: pressure_atm * ATM_PA,
                flow_mol_s: *flow_mol_s,
                engine_fraction: *engine_fraction,
                engine_inlet_k: engine_c + CELSIUS_ZERO_K,
                precool: *precool,
                liquid_into: new_id(file, lab, "airliquid"),
                gas_into: new_id(file, lab, "airgas"),
                carbonate_into: new_id(file, lab, "airsoda"),
            }
        }
        Step::AirBoilOff {
            liquid,
            fraction,
            pressure_atm,
        } => {
            finite(&[*fraction, *pressure_atm])?;
            Operation::AirBoilOff {
                liquid: chosen(lab, liquid)?,
                fraction: *fraction,
                pressure_pa: pressure_atm * ATM_PA,
                vapour_into: new_id(file, lab, "airvapour"),
                liquid_into: new_id(file, lab, "airrest"),
            }
        }
        Step::AirPlant {
            machine,
            columns,
            air_mol,
            pressure_atm,
            flow_mol_s,
            stages_first,
            stages_second,
            engine_fraction,
            engine_c,
            precool,
            boil_up,
        } => {
            finite(&[
                *air_mol,
                *pressure_atm,
                *flow_mol_s,
                *engine_fraction,
                *engine_c,
                *boil_up,
            ])?;
            Operation::AirRunPlant {
                machine: *machine,
                columns: *columns,
                air_mol: *air_mol,
                high_pressure_pa: pressure_atm * ATM_PA,
                flow_mol_s: *flow_mol_s,
                stages_first: *stages_first,
                stages_second: *stages_second,
                engine_fraction: *engine_fraction,
                engine_inlet_k: engine_c + CELSIUS_ZERO_K,
                precool: *precool,
                single_boil_up: *boil_up,
                nitrogen_into: new_id(file, lab, "airn2"),
                oxygen_into: new_id(file, lab, "airo2"),
                waste_into: new_id(file, lab, "airwaste"),
                carbonate_into: new_id(file, lab, "airsoda"),
            }
        }
        Step::CokeWaterWash {
            gas,
            mol,
            pressure_atm,
            water_kg,
            water_c,
        } => {
            finite(&[*pressure_atm, *water_kg, *water_c])?;
            let gas = chosen(lab, gas)?;
            Operation::CokeWaterWash {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                pressure_pa: pressure_atm * ATM_PA,
                water: high_pressure::WATER.into(),
                water_kg: *water_kg,
                water_temperature_k: water_c + CELSIUS_ZERO_K,
                into: new_id(file, lab, "cokewashed"),
                water_into: new_id(file, lab, "cokewater"),
            }
        }
        Step::CokeAmmoniaWash {
            gas,
            mol,
            liquor_kg,
            temperature_c,
        } => {
            finite(&[*liquor_kg, *temperature_c])?;
            let gas = chosen(lab, gas)?;
            Operation::CokeAmmoniaWash {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                liquor: coke_oven::AMMONIA_WATER.into(),
                liquor_kg: *liquor_kg,
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                into: new_id(file, lab, "cokesweet"),
                spent_into: new_id(file, lab, "cokespent"),
            }
        }
        Step::CokeSeparate {
            gas,
            mol,
            flow_mol_s,
            ethylene_c,
            methane_c,
            liquid_nitrogen_mol,
            wash_c,
            wash_stages,
            expand_hydrogen,
            precool,
        } => {
            finite(&[
                *flow_mol_s,
                *ethylene_c,
                *methane_c,
                *liquid_nitrogen_mol,
                *wash_c,
            ])?;
            let gas = chosen(lab, gas)?;
            Operation::CokeSeparate {
                gas_mol: gas_mol(lab, &gas, *mol)?,
                gas,
                flow_mol_s: *flow_mol_s,
                ethylene_k: ethylene_c + CELSIUS_ZERO_K,
                methane_k: methane_c + CELSIUS_ZERO_K,
                liquid_nitrogen: coke_oven::LIQUID_NITROGEN.into(),
                liquid_nitrogen_mol: *liquid_nitrogen_mol,
                wash_k: wash_c + CELSIUS_ZERO_K,
                wash_stages: *wash_stages,
                expand_hydrogen: *expand_hydrogen,
                precool: *precool,
                hydrogen_into: new_id(file, lab, "cokeh2"),
                ethylene_into: new_id(file, lab, "cokec2h4"),
                methane_into: new_id(file, lab, "cokech4"),
                tail_into: new_id(file, lab, "coketail"),
            }
        }
    })
}

fn lab_of<'a>(file: &mut HighPressureFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let from = if file.coke_oven {
                    file.serial.max(COKE_OVEN_SERIAL_BASE)
                } else if file.air {
                    file.serial.max(AIR_SERIAL_BASE)
                } else if file.coal {
                    file.serial.max(COAL_SERIAL_BASE)
                } else {
                    file.serial
                };
                let serial = from
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = if file.coke_oven {
                    coke_oven::coke_oven_lab(serial)
                } else if file.air {
                    air_separation::air_lab(serial)
                } else if file.coal {
                    coal_gas::coal_gas_lab(serial)
                } else {
                    high_pressure::high_pressure_lab(serial)
                }
                .map_err(reason)?;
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

fn run_step(file: &mut HighPressureFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    let lab = lab_of(file, live)?;
    let op = operation(file, lab, step)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    Ok(())
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    if input.len() > 64 * 1024 {
        return Err(code("input"));
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| code("input"))?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(code("input"));
    }
    Ok(steps)
}

fn step_action(step: &Step) -> &'static str {
    match step {
        Step::Blank { of } => step_action(of),
        Step::Wash { .. } => "hp_wash",
        Step::Deoxidize { .. } => "hp_deoxidize",
        Step::Burn { .. } => "hp_burn",
        Step::Mix { .. } => "hp_mix",
        Step::Dry { .. } => "hp_dry",
        Step::Compress { .. } => "hp_compress",
        Step::Synthesis { .. } => "hp_synthesis",
        Step::Titrate { .. } => "hp_titrate",
        Step::Water { .. } => "hp_water",
        Step::Analyse { .. } => "hp_analyse",
        Step::Weigh { .. } => "hp_weigh",
        Step::Observe { .. } => "hp_observe",
        Step::Generate { .. } => "coal_generate",
        Step::Shift { .. } => "coal_shift",
        Step::Scrub { .. } => "coal_scrub",
        Step::Copper { .. } => "coal_copper",
        Step::Regenerate { .. } => "coal_regenerate",
        Step::CoalAnalyse { .. } => "coal_analyse",
        Step::CoalTrace { .. } => "coal_trace",
        Step::AirLiquefy { .. } => "air_liquefy",
        Step::AirBoilOff { .. } => "air_boil_off",
        Step::AirPlant { .. } => "air_plant",
        Step::CokeWaterWash { .. } => "coke_water_wash",
        Step::CokeAmmoniaWash { .. } => "coke_ammonia_wash",
        Step::CokeSeparate { .. } => "coke_separate",
    }
}

/// The name key of a work: the first of [`MAIN_ACTIONS`] among its steps,
/// else its first step's (the screen names its draft the same way).
fn work_action(steps: &[Step]) -> &'static str {
    MAIN_ACTIONS
        .into_iter()
        .find(|a| steps.iter().any(|s| step_action(s) == *a))
        .or_else(|| steps.first().map(step_action))
        .unwrap_or("hp_observe")
}

fn work_on(mut file: HighPressureFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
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

/// The container a reading or look names, if it is one.
fn container(id: &str) -> Value {
    if STOCKS.iter().any(|(s, _)| *s == id) || number_of(id).is_some() {
        json!({"id": id, "tag": tag_of(id), "number": number_of(id)})
    } else {
        Value::Null
    }
}

fn reading(m: &Measurement) -> Value {
    json!({
        "at": m.vessel,
        "container": container(&m.vessel),
        "instrument": m.instrument,
        "value": m.value,
        "unit": m.unit,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
    })
}

fn kind_of(op: &Operation) -> Option<&'static str> {
    Some(match op {
        Operation::Blank { of } => return kind_of(of),
        Operation::HpWashGas { .. } => "wash",
        Operation::HpDeoxidizeGas { .. } => "deoxidize",
        Operation::HpBurnHydrogen { .. } => "burn",
        Operation::HpMixGases { .. } => "mix",
        Operation::HpDryGas { .. } => "dry",
        Operation::HpCompressGas { .. } => "compress",
        Operation::HpRunSynthesisTube { .. } => "synthesis",
        Operation::HpTitrateAmmonia { .. } => "titrate",
        Operation::HpMeasureGasWater { .. } => "water",
        Operation::HpAnalyseGas { .. } => "analyse",
        Operation::HpWeighLot { .. } => "weigh",
        Operation::HpObserve { .. } => "observe",
        Operation::CoalRunGenerator { .. } => "generate",
        Operation::CoalShiftGas { .. } => "shift",
        Operation::CoalScrubGas { .. } => "scrub",
        Operation::CoalCopperWash { .. } => "copper",
        Operation::CoalRegenerateLiquor { .. } => "regenerate",
        Operation::CoalAnalyseGas { .. } => "coal_analyse",
        Operation::CoalMeasureCarbonMonoxide { .. } => "coal_trace",
        Operation::AirLiquefy { .. } => "air_liquefy",
        Operation::AirBoilOff { .. } => "air_boil_off",
        Operation::AirRunPlant { .. } => "air_plant",
        Operation::CokeWaterWash { .. } => "coke_water_wash",
        Operation::CokeAmmoniaWash { .. } => "coke_ammonia_wash",
        Operation::CokeSeparate { .. } => "coke_separate",
        _ => return None,
    })
}

/// What a step was asked to do and what was read or seen.
fn entry(step: &RecordedStep) -> Option<Value> {
    let kind = kind_of(&step.operation)?;
    let seen = step.result.observations.iter().find_map(|o| match &o.kind {
        ObservationKind::HighPressure(s) => Some(match s {
            HighPressureObservation::Gas {
                smells_of_ammonia: true,
            } => "gas_ammonia_smell",
            HighPressureObservation::Gas {
                smells_of_ammonia: false,
            } => "gas_no_smell",
            HighPressureObservation::Liquid { boils_off: true } => "liquid_boils_off",
            // HP1f-1: the copper liquor does not boil away.
            HighPressureObservation::Liquid { boils_off: false } => "liquid",
            HighPressureObservation::Solid => "solid",
            HighPressureObservation::DrainWater => "drain_water",
        }),
        _ => None,
    });
    let mut out = json!({
        "kind": kind,
        "request": serde_json::to_value(&step.operation).ok()?,
        "time_s": step.result.time_s,
        "readings": step.result.measurements.iter().map(reading).collect::<Vec<_>>(),
        "seen": seen,
        "blank": matches!(step.operation, Operation::Blank { .. }),
    });
    let target = step.result.observations.first().map(|o| o.vessel.as_str());
    if let Some(target) = target {
        out["target"] = container(target);
    }
    // The cylinder's pressure the tube ran at (its gauge), and whether the
    // rate law was used outside 20-300 atm there (a property of that
    // pressure alone).
    if let Some((pressure_atm, extrapolated)) = synthesis_conditions(step) {
        out["pressure_atm"] = json!(pressure_atm);
        out["extrapolated"] = json!(extrapolated);
    }
    Some(out)
}

fn synthesis_conditions(step: &RecordedStep) -> Option<(f64, bool)> {
    step.result.warnings.iter().find_map(|w| match w {
        Warning::HighPressure(e) => match e.as_ref() {
            HighPressureEvaluation::Synthesis {
                feed, converted, ..
            } => Some((feed.pressure_pa / ATM_PA, converted.pressure_extrapolated)),
            _ => None,
        },
        _ => None,
    })
}

/// The newest works' results, newest first.
fn batches_view(file: &HighPressureFile) -> Vec<Value> {
    let all = steps(file);
    file.works
        .iter()
        .enumerate()
        .rev()
        .take(MAXIMUM_SHOWN_BATCHES)
        .map(|(index, w)| {
            let entries: Vec<Value> = (w.start..w.end.min(all.len()))
                .filter_map(|i| entry(&all[i]))
                .collect();
            json!({
                "action": w.action,
                "batch_index": index,
                "batch_count": file.works.len(),
                "entries": entries,
            })
        })
        .collect()
}

fn holders_view(lab: &Lab) -> Vec<Value> {
    lab.state()
        .pressure_gases
        .iter()
        .map(|(id, gas)| {
            json!({
                "id": id,
                "tag": tag_of(id),
                "number": number_of(id),
                "pressure_atm": gas.pressure_pa / ATM_PA,
                "temperature_c": gas.temperature_k - CELSIUS_ZERO_K,
                "litres_stp": gas.amounts.total() * STP_MOLAR_VOLUME_M3 * 1e3,
                "mol": gas.amounts.total(),
            })
        })
        .collect()
}

fn lots_view(lab: &Lab) -> Vec<Value> {
    lab.state()
        .lots
        .iter()
        .map(|(id, lot)| {
            json!({
                "id": id,
                "tag": tag_of(id),
                "number": number_of(id),
                "kg": lot.mass_kg(elements()).ok(),
                "material": lot.material,
            })
        })
        .collect()
}

fn public_state(file: &HighPressureFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "holders": holders_view(lab),
            "lots": lots_view(lab),
            "batches": batches_view(file),
        }),
    };
    json!({"ok": true, "bench": bench, "claim": file.claim, "coal": file.coal || file.air || file.coke_oven, "air": file.air, "coke_oven": file.coke_oven})
}

/// Read an archive: the record is replayed step by step.
fn restore(input: &str) -> Result<(HighPressureFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("high-pressure archive too large".to_string().into());
    }
    let file: HighPressureFile = serde_json::from_str(input).map_err(reason)?;
    let recorded = steps(&file).len();
    if file.serial > i64::MAX as u64
        || file
            .works
            .iter()
            .any(|w| w.start > w.end || w.end > recorded)
    {
        return Err("invalid high-pressure archive".to_string().into());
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
pub(crate) struct HighPressureSession {
    file: HighPressureFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for HighPressureSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: HighPressureFile::default(),
            live_lab: None,
            work: None,
            estimates: crate::background::Tickets::default(),
            base,
        }
    }
}

impl HighPressureSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn ensure_coal(&mut self) -> Result<(), Fail> {
        if !self.file.coal {
            if self.file.experiment.is_some() {
                return Err(code("input"));
            }
            self.file.coal = true;
        }
        self.ensure()
    }

    fn ensure_air(&mut self) -> Result<(), Fail> {
        if !self.file.air {
            if self.file.experiment.is_some() {
                return Err(code("input"));
            }
            self.file.air = true;
        }
        self.ensure()
    }

    fn ensure_coke(&mut self) -> Result<(), Fail> {
        if !self.file.coke_oven {
            if self.file.experiment.is_some() {
                return Err(code("input"));
            }
            self.file.coke_oven = true;
        }
        self.ensure()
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
impl HighPressureSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the high-pressure bench.
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// HP1f-1: open (or create) the coal gas bench. Refused when the
    /// session already holds a high-pressure bench without coal.
    #[func]
    fn open_coal_bench(&mut self) -> VarDictionary {
        respond(self.ensure_coal().map(|()| self.state_value()))
    }

    /// HP1f-2a: open (or create) the air separation bench. Refused when the
    /// session already holds another bench.
    #[func]
    fn open_air_bench(&mut self) -> VarDictionary {
        respond(self.ensure_air().map(|()| self.state_value()))
    }

    /// HP1f-2b: open (or create) the coke-oven gas cryogenic separation bench.
    /// Refused when the session already holds another bench.
    #[func]
    fn open_coke_bench(&mut self) -> VarDictionary {
        respond(self.ensure_coke().map(|()| self.state_value()))
    }

    /// Time an operation needs, s, without running it (operation as JSON).
    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        respond((|| {
            let op: Operation = serde_json::from_str(&operation.to_string()).map_err(reason)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(&op)}))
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
                return Err(code("input"));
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

    /// The notebook claim the research-note column works on (`0`: none).
    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| code("input"))?;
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
        // TODO(HP1c): the screen words each code; until then the common
        // input message.
        Err(Fail::Code(code)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "high_pressure",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("HP1b diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "HighPressure",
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

    fn flow() -> Vec<Step> {
        steps_of(json!([
            {"kind": "burn", "hydrogen_mol": 34.4, "air_mol": 12.0, "cooling_c": 15.0},
            {"kind": "dry", "gas": "auto:burnt", "agent": "caustic_soda", "agent_g": 200.0},
            {"kind": "compress", "gas": "auto:dried", "outlet_atm": 100.0, "stages": 5,
             "cooling_c": 20.0, "drive": "electric"},
            {"kind": "dry", "gas": "auto:pressed", "agent": "quicklime", "agent_g": 50.0},
            {"kind": "synthesis", "gas": "auto:dried", "catalyst": "fused", "catalyst_g": 20.0,
             "bed_c": 450.0, "space_velocity": 5000.0, "hours": 3.0, "condenser_c": -20.0},
            {"kind": "titrate", "gas": "auto:offgas", "sample_l": 3.0, "acid_ml": 10.0},
            {"kind": "observe", "target": "auto:liquid"},
            {"kind": "weigh", "lot": "auto:liquid"},
        ]))
    }

    #[test]
    fn bench_work_shows_readings_only_and_restores() {
        let (before, stages) = work_on(HighPressureFile::default(), &flow()).unwrap();
        assert!(!before.is_empty());
        assert_eq!(stages.len(), 8);
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        let state = public_state(&file, lab.as_ref());
        let batch = &state["bench"]["batches"][0];
        assert_eq!(batch["action"], "hp_synthesis");
        assert_eq!(batch["entries"].as_array().unwrap().len(), 8);
        let text = state.to_string();
        // No composition or backend result reaches the screen.
        for word in [
            "\"amounts\"",
            "\"nitrogen\"",
            "\"argon\"",
            "converted",
            "extent",
            "poison",
            "equilibrium",
            "indicated_j",
        ] {
            assert!(!text.contains(word), "{word}");
        }
        assert!(text.contains("hp-ammonia-fraction"));
        assert!(text.contains("liquid_boils_off"));
        // The same steps give the same archive.
        let (_, again) = work_on(HighPressureFile::default(), &flow()).unwrap();
        assert_eq!(again.last(), stages.last());
        // The restored bench goes on.
        let more = steps_of(json!([{"kind": "observe", "target": "auto:offgas"}]));
        work_on(file, &more).unwrap();
    }

    #[test]
    fn containers_are_numbered_and_results_say_where() {
        let (_, stages) = work_on(HighPressureFile::default(), &flow()).unwrap();
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        let state = public_state(&file, lab.as_ref());
        let bench = &state["bench"];
        let ids: Vec<&str> = bench["holders"]
            .as_array()
            .unwrap()
            .iter()
            .chain(bench["lots"].as_array().unwrap())
            .filter_map(|c| c["id"].as_str())
            .collect();
        // The second drying's dried gas and the spent lime keep numbers
        // after the first drying's.
        assert!(ids.contains(&"hp-dried-4-2"), "{ids:?}");
        assert!(ids.contains(&"hp-spent-4-2"), "{ids:?}");
        assert!(ids.contains(&"hp-liquid-5-1"), "{ids:?}");
        let dried = bench["holders"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == "hp-dried-4-2")
            .unwrap();
        assert_eq!(dried["number"], 2);
        let entries = bench["batches"][0]["entries"].as_array().unwrap();
        let synthesis = entries.iter().find(|e| e["kind"] == "synthesis").unwrap();
        assert!((synthesis["pressure_atm"].as_f64().unwrap() - 100.0).abs() < 1e-6);
        assert_eq!(synthesis["extrapolated"], false);
        let observe = entries.iter().find(|e| e["kind"] == "observe").unwrap();
        assert_eq!(observe["target"]["tag"], "liquid");
        assert_eq!(observe["target"]["number"], 1);
        // A lot that was never made takes no number: compressing dry gas
        // drains nothing.
        let again = steps_of(json!([
            {"kind": "compress", "gas": "hp-dried-4-2", "mol": 1.0, "outlet_atm": 150.0,
             "stages": 1, "cooling_c": 20.0, "drive": "steam"},
        ]));
        let (_, stages) = work_on(file, &again).unwrap();
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        let state = public_state(&file, lab.as_ref());
        let compress = &state["bench"]["batches"][0]["entries"][0];
        let meter = compress["readings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["instrument"] == "hp-steam-meter")
            .unwrap();
        assert_eq!(meter["unit"], "Kilogram");
    }

    #[test]
    fn the_air_bench_liquefies_boils_off_and_separates_and_restores() {
        let file = HighPressureFile {
            air: true,
            ..HighPressureFile::default()
        };
        let first = steps_of(json!([
            {"kind": "air_liquefy", "machine": "linde", "air_mol": 100.0,
             "pressure_atm": 200.0, "flow_mol_s": 1.2, "precool": true},
            {"kind": "air_boil_off", "liquid": "auto:airliquid", "fraction": 0.5,
             "pressure_atm": 1.0},
            {"kind": "air_plant", "machine": "linde", "columns": "double",
             "air_mol": 100.0, "pressure_atm": 80.0, "flow_mol_s": 1.2,
             "stages_first": 20, "stages_second": 30, "precool": true},
            {"kind": "analyse", "gas": "auto:airo2"},
        ]));
        let (_, stages) = work_on(file, &first).unwrap();
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        assert!(file.air);
        let lab = lab.unwrap();
        assert!(
            lab.state()
                .lots
                .keys()
                .any(|id| id.starts_with("cg-airrest-2-"))
        );
        assert!(
            lab.state()
                .pressure_gases
                .keys()
                .any(|id| id.starts_with("cg-airo2-3-"))
        );
        let state = public_state(&file, Some(&lab));
        assert_eq!(state["air"], true);
        assert_eq!(state["bench"]["batches"][0]["action"], "air_plant");
        // The record replays to the same state.
        let again = restore(stages.last().unwrap()).unwrap().0;
        assert_eq!(
            serde_json::to_string(&again.experiment).unwrap(),
            serde_json::to_string(&file.experiment).unwrap()
        );
        // A plain high-pressure session cannot take air steps.
        let plain = steps_of(json!([
            {"kind": "air_liquefy", "machine": "linde", "air_mol": 100.0,
             "pressure_atm": 200.0, "flow_mol_s": 1.2, "precool": true},
        ]));
        assert!(work_on(HighPressureFile::default(), &plain).is_err());
    }

    #[test]
    fn the_coal_bench_goes_from_coke_to_ammonia_and_restores() {
        let file = HighPressureFile {
            coal: true,
            ..HighPressureFile::default()
        };
        let first = steps_of(json!([
            {"kind": "generate", "generator": "water_gas", "coke_g": 400.0},
            {"kind": "generate", "generator": "producer_gas", "coke_g": 240.0},
        ]));
        let (_, stages) = work_on(file, &first).unwrap();
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        let lab = lab.unwrap();
        let held = |tag: &str| {
            lab.state()
                .pressure_gases
                .iter()
                .find(|(id, _)| tag_of(id) == tag)
                .map(|(id, g)| (id.clone(), g.amounts.total()))
                .unwrap()
        };
        let (water, water_mol) = held("watergas");
        let (producer, producer_mol) = held("producergas");
        let flow = steps_of(json!([
            {"kind": "mix", "first": water, "first_mol": water_mol,
             "second": producer, "second_mol": producer_mol},
            {"kind": "shift", "gas": "auto:mixed", "steam_ratio": 3.0, "inlet_c": 450.0},
            {"kind": "coal_analyse", "gas": "auto:shifted"},
            {"kind": "scrub", "gas": "auto:shifted", "pressure_atm": 25.0, "water_kg": 150.0,
             "water_c": 15.0},
            {"kind": "compress", "gas": "auto:scrubbed", "outlet_atm": 200.0, "stages": 3,
             "cooling_c": 15.0, "drive": "electric"},
            {"kind": "copper", "gas": "auto:pressed", "liquor_l": 3.0, "temperature_c": 10.0},
            {"kind": "coal_trace", "gas": "auto:coppered", "sample_l": 1.0},
            {"kind": "blank", "of": {"kind": "coal_trace", "gas": "auto:coppered", "sample_l": 1.0}},
            {"kind": "dry", "gas": "auto:coppered", "agent": "caustic_soda", "agent_g": 100.0},
            {"kind": "synthesis", "gas": "auto:dried", "catalyst": "fused", "catalyst_g": 10.0,
             "bed_c": 500.0, "space_velocity": 20000.0, "hours": 1.0, "condenser_c": -20.0},
            {"kind": "regenerate", "liquor": "auto:spentliquor", "temperature_c": 70.0},
            {"kind": "blank", "of": {"kind": "coal_analyse", "gas": "auto:recovered"}},
        ]));
        let (_, stages) = work_on(file, &flow).unwrap();
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        assert!(file.coal);
        let state = public_state(&file, lab.as_ref());
        let batch = &state["bench"]["batches"][0];
        assert_eq!(batch["action"], "hp_synthesis");
        let kinds: Vec<&str> = batch["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["kind"].as_str())
            .collect();
        assert_eq!(
            kinds,
            [
                "mix",
                "shift",
                "coal_analyse",
                "scrub",
                "compress",
                "copper",
                "coal_trace",
                "coal_trace",
                "dry",
                "synthesis",
                "regenerate",
                "coal_analyse",
            ]
        );
        assert_eq!(state["bench"]["batches"][1]["action"], "coal_generate");
        let text = state.to_string();
        for word in [
            "\"amounts\"",
            "\"nitrogen\"",
            "carbon_monoxide\":",
            "\"methane\"",
            "outlet_k",
            "converted",
            "poison",
            "exchange_mol",
        ] {
            assert!(!text.contains(word), "{word}");
        }
        assert!(text.contains("coal-carbon-monoxide-fraction"));
        assert!(text.contains("coal-trace-carbon-monoxide-fraction"));
        assert!(text.contains("\"coal-baryta\"") && text.contains("\"coal-back-acid\""));
        assert!(file.serial > COAL_SERIAL_BASE);
        assert!(text.contains("\"coal-shift-bed\""));
        // A plain high-pressure session cannot take coal steps.
        let steps = steps_of(json!([{"kind": "generate", "generator": "water_gas",
                                     "coke_g": 100.0}]));
        assert!(work_on(HighPressureFile::default(), &steps).is_err());
    }

    #[test]
    fn refusals_have_codes() {
        for (steps, expected) in [
            (
                json!([{"kind": "mix", "first": "hp-electrolytic-hydrogen", "first_mol": 5.0,
                        "second": "hp-air", "second_mol": 5.0}]),
                "explosive_mixture",
            ),
            (
                json!([{"kind": "compress", "gas": "hp-electrolytic-hydrogen", "outlet_atm": 60.0,
                        "stages": 1, "cooling_c": 20.0, "drive": "steam"}]),
                "discharge_too_hot",
            ),
            (
                json!([{"kind": "synthesis", "gas": "hp-electrolytic-hydrogen",
                        "catalyst": "gold", "catalyst_g": 1.0, "bed_c": 450.0,
                        "space_velocity": 5000.0, "hours": 1.0, "condenser_c": -20.0}]),
                "input",
            ),
            (json!([{"kind": "analyse", "gas": "auto:offgas"}]), "short"),
        ] {
            let steps = steps_of(steps.clone());
            match work_on(HighPressureFile::default(), &steps) {
                Err(Fail::Code(c)) => assert_eq!(c, expected),
                other => panic!("{expected}: {other:?}"),
            }
        }
        assert!(parse_steps("[{\"kind\":\"melt\"}]").is_err());
        assert!(parse_steps("[]").is_err());
    }

    #[test]
    fn the_coke_bench_washes_separates_and_restores() {
        let file = HighPressureFile {
            coke_oven: true,
            ..HighPressureFile::default()
        };
        let flow = steps_of(json!([
            {"kind": "coke_water_wash", "gas": coke_oven::COKE_OVEN_GAS,
             "mol": 80.0, "pressure_atm": 25.0, "water_kg": 180.0, "water_c": 15.0},
            {"kind": "coke_ammonia_wash", "gas": "auto:cokewashed",
             "liquor_kg": 4.0, "temperature_c": 20.0},
            {"kind": "dry", "gas": "auto:cokesweet",
             "agent": "caustic_soda", "agent_g": 200.0},
            {"kind": "coke_separate", "gas": "auto:dried",
             "flow_mol_s": 10.0, "ethylene_c": -110.0, "methane_c": -180.0,
             "liquid_nitrogen_mol": 4.0, "wash_c": -205.0, "wash_stages": 8,
             "expand_hydrogen": true, "precool": false},
            {"kind": "coal_trace", "gas": "auto:cokeh2", "sample_l": 1.0},
            {"kind": "coal_analyse", "gas": "auto:cokec2h4"},
        ]));
        let (_, stages) = work_on(file, &flow).unwrap();
        let (file, lab) = restore(stages.last().unwrap()).unwrap();
        assert!(file.coke_oven);
        let lab = lab.unwrap();
        assert!(
            lab.state()
                .pressure_gases
                .keys()
                .any(|id| id.starts_with("cg-cokeh2-4-"))
        );
        assert!(
            lab.state()
                .pressure_gases
                .keys()
                .any(|id| id.starts_with("cg-cokec2h4-4-"))
        );
        assert!(
            lab.state()
                .lots
                .keys()
                .any(|id| id.starts_with("cg-cokespent-2-"))
        );
        let state = public_state(&file, Some(&lab));
        assert_eq!(state["coke_oven"], true);
        assert_eq!(state["bench"]["batches"][0]["action"], "coke_separate");
        let text = state.to_string();
        for secret in [
            "\"amounts\"",
            "\"hydrogen\"",
            "\"methane\"",
            "\"ethylene\"",
            "\"hydrogen_sulfide\"",
            "exchange_mol",
        ] {
            assert!(!text.contains(secret), "{secret}");
        }
        assert!(text.contains("coke-wash-drive"));
        assert!(text.contains("coke-ammonia-regenerator"));
        assert!(text.contains("coke-cold-drive"));
        let again = restore(stages.last().unwrap()).unwrap().0;
        assert_eq!(
            serde_json::to_string(&again.experiment).unwrap(),
            serde_json::to_string(&file.experiment).unwrap()
        );
        // A plain high-pressure session cannot take coke-oven separation steps.
        let plain = steps_of(json!([
            {"kind": "coke_water_wash", "gas": coke_oven::COKE_OVEN_GAS,
             "mol": 20.0, "pressure_atm": 25.0, "water_kg": 40.0, "water_c": 15.0},
        ]));
        assert!(work_on(HighPressureFile::default(), &plain).is_err());
    }
}
