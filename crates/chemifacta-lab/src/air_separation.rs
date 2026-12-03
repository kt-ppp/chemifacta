//! HP1f-2a air separation bench: the coal gas bench's holders, caustic soda
//! and gas analysis, with
//! - a small liquefier (Linde valve or Claude engine) whose liquid air goes
//!   into a Dewar flask;
//! - a still that boils part of the liquid in the Dewar off at a chosen
//!   pressure;
//! - a small separation plant (single or double column) that makes gaseous
//!   nitrogen, oxygen and, for the single column, waste gas into holders.
//!
//! Room air is compressed, its carbon dioxide taken by caustic soda (the
//! sodium carbonate and water go into a lot) and its water removed; the
//! chemistry is `chemifacta_core::high_pressure::air_separation`. True
//! compositions go into `Warning::HighPressure` (redacted by `player_view`).
//! Every operation advances the clock by [`operation_seconds`] (RT1). The gas
//! the plant makes is analysed with the bench's Hempel burette (oxygen by
//! pyrogallol). This crate holds no display text.

use std::collections::BTreeMap;

use chemifacta_core::{
    high_pressure::{
        ATM_PA, Gas, GasCharge, Gases, Refusal,
        air_params::{HP1F2_SOURCE, air_params},
        air_separation::{self, LiquefierSettings, PlantSettings, to_gases},
        molar_mass_kg,
    },
    metallurgy::lot::{Component, Lot},
};

use crate::{
    Lab, LabError, coal_gas,
    electro::reading,
    high_pressure::{
        BALANCE, CAUSTIC_SODA, ELECTRICITY_METER, GAS_METER, HighPressureEvaluation, THERMOMETER,
        bench_refusal, distinct, empty, hp, lot_in, refuse, store_gas, take_pure,
    },
    model::*,
};

/// Manifest tag of the air separation bench (replay selects it before the
/// coal gas bench's, whose operations it carries).
pub const MODEL_TAG: &str = "HP1f2-air-PR-ICT3-Greenwood1919";

// Where readings are taken.
pub const LIQUID_AIR: &str = "air-liquid";
pub const LIQUID_TEMPERATURE: &str = "air-liquid-temperature";
pub const GAS_OUT: &str = "air-gas-out";
pub const NITROGEN_OUT: &str = "air-nitrogen-out";
pub const OXYGEN_OUT: &str = "air-oxygen-out";
pub const WASTE_OUT: &str = "air-waste-out";
pub const DRIVE: &str = "air-drive";
pub const STILL_VAPOUR: &str = "air-still-vapour";
pub const STILL_TEMPERATURE: &str = "air-still-temperature";
pub const TOP_TEMPERATURE: &str = "air-column-top";
pub const BOTTOM_TEMPERATURE: &str = "air-column-bottom";

/// Time an air separation operation needs, s (RT1). `None` for other
/// operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &air_params().ok()?.timing;
    match op {
        Operation::AirLiquefy { .. } => Some(t.liquefy_s),
        Operation::AirBoilOff { .. } => Some(t.distill_s),
        Operation::AirRunPlant { .. } => Some(t.separate_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let mut text = HP1F2_SOURCE.to_owned();
    if let Ok(ledger) = chemifacta_core::ledger::Ledger::builtin() {
        for p in ledger.properties().filter(|p| p.id.starts_with("airsep.")) {
            text.push_str(&format!("{}{:?}", p.id, p.values));
        }
    }
    let hash = text.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("HP1f2-data-fnv1a64:{hash:016x}")
}

/// The air bench: the coal gas bench (it has caustic soda and the gas
/// analysis) with nothing more; the Dewar and holders start empty.
pub fn standard_bench() -> Result<Bench, LabError> {
    coal_gas::standard_bench()
}

pub fn air_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_air_separation(standard_bench()?, seed)
}

const GASES: [Gas; 3] = [Gas::Nitrogen, Gas::Oxygen, Gas::Argon];

fn mix_of(lot: &Lot) -> Result<[f64; 3], LabError> {
    let mut m = [0.0; 3];
    for c in &lot.components {
        match c {
            Component::Chemical { formula, mol, .. } => {
                let i = GASES
                    .iter()
                    .position(|g| g.formula() == formula)
                    .ok_or_else(|| bench_refusal("wrong_stock"))?;
                m[i] += mol;
            }
            _ => return Err(bench_refusal("wrong_stock")),
        }
    }
    Ok(m)
}

fn liquid_lot(m: &[f64; 3]) -> Lot {
    let components: Vec<Component> = GASES
        .iter()
        .zip(m)
        .filter(|(_, n)| **n > 0.0)
        .map(|(g, n)| Component::Chemical {
            record: g.record().into(),
            formula: g.formula().into(),
            phase: "l".into(),
            mol: *n,
        })
        .collect();
    Lot::new("species.legacy_054", "", components)
}

fn lot_kg(m: &[f64; 3], e: &chemifacta_core::element::ElementTable) -> Result<f64, LabError> {
    let mut kg = 0.0;
    for (g, n) in GASES.iter().zip(m) {
        kg += n * molar_mass_kg(g.formula(), e).map_err(hp)?;
    }
    Ok(kg)
}

fn carbonate_lot(co2_mol: f64) -> Lot {
    Lot::new(
        "species.legacy_027",
        "",
        vec![
            Component::Chemical {
                record: "species.legacy_027".into(),
                formula: "Na2CO3".into(),
                phase: "s".into(),
                mol: co2_mol,
            },
            Component::Chemical {
                record: "species.legacy_001".into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: co2_mol,
            },
        ],
    )
}

fn add_elements(
    gas: &Gases,
    sign: f64,
    into: &mut BTreeMap<String, f64>,
    e: &chemifacta_core::element::ElementTable,
) -> Result<(), LabError> {
    for (element, n) in gas.element_mol(e).map_err(hp)? {
        *into.entry(element).or_insert(0.0) += sign * n;
    }
    Ok(())
}

fn room_air(pt: &air_separation::Pretreated) -> Gases {
    Gases::of(&[
        (Gas::Nitrogen, pt.air[0]),
        (Gas::Oxygen, pt.air[1]),
        (Gas::Argon, pt.air[2]),
        (Gas::CarbonDioxide, pt.carbon_dioxide_mol),
    ])
}

/// Stores a product gas (1 atm, room temperature) unless there is none.
fn store_product(b: &mut Bench, id: &str, m: &[f64; 3]) -> Result<(), LabError> {
    if m.iter().sum::<f64>() <= 1e-12 {
        return Ok(());
    }
    let gas = GasCharge::new(to_gases(m), ATM_PA, b.ambient_temperature_k).map_err(hp)?;
    store_gas(b, id, gas)
}

fn volume_m3(m: &[f64; 3], t: f64) -> f64 {
    m.iter().sum::<f64>() * chemifacta_core::high_pressure::GAS_CONSTANT * t / ATM_PA
}

fn check_air_amount(air_mol: f64) -> Result<(), LabError> {
    let p = air_params().map_err(hp)?;
    if !(air_mol.is_finite() && air_mol > 0.0) {
        return Err(refuse(Refusal::Input));
    }
    if air_mol > p.bench.maximum_air_mol * (1.0 + 1e-9) {
        return Err(bench_refusal("air_charge"));
    }
    Ok(())
}

impl Lab {
    /// HP1f-2a: the air separation bench (the coal gas bench's operations
    /// too).
    pub fn new_air_separation(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_coal_gas(bench, seed)?;
        lab.air_mode = true;
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    /// Runs an air separation operation (`apply` sends them here).
    pub(crate) fn apply_air_separation(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.air_mode {
            return Err(LabError::Invalid(
                "use Lab::new_air_separation for the air separation bench".into(),
            ));
        }
        let duration_s = operation_seconds(op).ok_or_else(|| refuse(Refusal::Input))?;
        let e = &self.chemistry.elements;
        let ambient = b.ambient_temperature_k;
        match op {
            Operation::AirLiquefy {
                machine,
                air_mol,
                high_pressure_pa,
                flow_mol_s,
                engine_fraction,
                engine_inlet_k,
                precool,
                liquid_into,
                gas_into,
                carbonate_into,
            } => {
                distinct(&[liquid_into, gas_into, carbonate_into])?;
                check_air_amount(*air_mol)?;
                let liquefied = air_separation::liquefy(&LiquefierSettings {
                    machine: *machine,
                    air_mol: *air_mol,
                    high_pressure_pa: *high_pressure_pa,
                    ambient_k: ambient,
                    flow_mol_s: *flow_mol_s,
                    engine_fraction: *engine_fraction,
                    engine_inlet_k: *engine_inlet_k,
                    precool: *precool,
                })
                .map_err(hp)?;
                let held: f64 = liquefied.liquid.iter().sum();
                let p = air_params().map_err(hp)?;
                if held > p.bench.dewar_l * p.bench.liquid_mol_per_l * (1.0 + 1e-9) {
                    return Err(bench_refusal("dewar_full"));
                }
                empty(b, liquid_into)?;
                empty(b, gas_into)?;
                empty(b, carbonate_into)?;
                let mut exchange = BTreeMap::new();
                add_elements(&room_air(&liquefied.pretreated), 1.0, &mut exchange, e)?;
                take_pure(b, CAUSTIC_SODA, "NaOH", liquefied.pretreated.caustic_mol)?;
                b.lots.insert(
                    carbonate_into.clone(),
                    carbonate_lot(liquefied.pretreated.carbon_dioxide_mol),
                );
                if held > 0.0 {
                    b.lots
                        .insert(liquid_into.clone(), liquid_lot(&liquefied.liquid));
                }
                store_product(b, gas_into, &liquefied.gas_out)?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    lot_kg(&liquefied.liquid, e)?,
                    Unit::Kilogram,
                    liquid_into,
                    BALANCE,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    liquefied.liquid_k,
                    Unit::Kelvin,
                    LIQUID_TEMPERATURE,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    volume_m3(&liquefied.gas_out, ambient),
                    Unit::CubicMetre,
                    GAS_OUT,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    liquefied.electric_j / 3.6e6,
                    Unit::KilowattHour,
                    DRIVE,
                    ELECTRICITY_METER,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::AirLiquefied {
                        liquefied: Box::new(liquefied),
                        exchange_mol: exchange,
                        duration_s,
                    },
                );
            }
            Operation::AirBoilOff {
                liquid,
                fraction,
                pressure_pa,
                vapour_into,
                liquid_into,
            } => {
                distinct(&[liquid, vapour_into, liquid_into])?;
                let held = mix_of(lot_in(b, liquid)?)?;
                let boiled = air_separation::boil_off(
                    &held,
                    *pressure_pa,
                    *fraction,
                    air_params().map_err(hp)?.bench.still_steps,
                )
                .map_err(hp)?;
                empty(b, vapour_into)?;
                empty(b, liquid_into)?;
                b.lots.remove(liquid.as_str());
                b.lots
                    .insert(liquid_into.clone(), liquid_lot(&boiled.liquid));
                store_product(b, vapour_into, &boiled.vapour)?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    volume_m3(&boiled.vapour, ambient),
                    Unit::CubicMetre,
                    STILL_VAPOUR,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    boiled.end_k,
                    Unit::Kelvin,
                    STILL_TEMPERATURE,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    lot_kg(&boiled.liquid, e)?,
                    Unit::Kilogram,
                    liquid_into,
                    BALANCE,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::AirBoiledOff {
                        boiled: Box::new(boiled),
                        duration_s,
                    },
                );
            }
            Operation::AirRunPlant {
                machine,
                columns,
                air_mol,
                high_pressure_pa,
                flow_mol_s,
                stages_first,
                stages_second,
                engine_fraction,
                engine_inlet_k,
                precool,
                single_boil_up,
                nitrogen_into,
                oxygen_into,
                waste_into,
                carbonate_into,
            } => {
                distinct(&[nitrogen_into, oxygen_into, waste_into, carbonate_into])?;
                check_air_amount(*air_mol)?;
                let plant = air_separation::separate(&PlantSettings {
                    machine: *machine,
                    columns: *columns,
                    air_mol: *air_mol,
                    high_pressure_pa: *high_pressure_pa,
                    ambient_k: ambient,
                    flow_mol_s: *flow_mol_s,
                    stages_first: *stages_first,
                    stages_second: *stages_second,
                    engine_fraction: *engine_fraction,
                    engine_inlet_k: *engine_inlet_k,
                    precool: *precool,
                    single_boil_up: *single_boil_up,
                })
                .map_err(hp)?;
                for id in [nitrogen_into, oxygen_into, carbonate_into] {
                    empty(b, id)?;
                }
                if plant.waste.iter().sum::<f64>() > 1e-12 {
                    empty(b, waste_into)?;
                }
                let mut exchange = BTreeMap::new();
                add_elements(&room_air(&plant.pretreated), 1.0, &mut exchange, e)?;
                take_pure(b, CAUSTIC_SODA, "NaOH", plant.pretreated.caustic_mol)?;
                b.lots.insert(
                    carbonate_into.clone(),
                    carbonate_lot(plant.pretreated.carbon_dioxide_mol),
                );
                store_product(b, nitrogen_into, &plant.nitrogen)?;
                store_product(b, oxygen_into, &plant.oxygen)?;
                store_product(b, waste_into, &plant.waste)?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    volume_m3(&plant.nitrogen, ambient),
                    Unit::CubicMetre,
                    NITROGEN_OUT,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    volume_m3(&plant.oxygen, ambient),
                    Unit::CubicMetre,
                    OXYGEN_OUT,
                    GAS_METER,
                    r,
                    rng,
                )?;
                if plant.waste.iter().sum::<f64>() > 1e-12 {
                    reading(
                        b,
                        volume_m3(&plant.waste, ambient),
                        Unit::CubicMetre,
                        WASTE_OUT,
                        GAS_METER,
                        r,
                        rng,
                    )?;
                }
                reading(
                    b,
                    plant.top_k,
                    Unit::Kelvin,
                    TOP_TEMPERATURE,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    plant.bottom_k,
                    Unit::Kelvin,
                    BOTTOM_TEMPERATURE,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    plant.electric_j / 3.6e6,
                    Unit::KilowattHour,
                    DRIVE,
                    ELECTRICITY_METER,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::AirPlant {
                        plant: Box::new(plant),
                        exchange_mol: exchange,
                        duration_s,
                    },
                );
            }
            _ => return Err(refuse(Refusal::Input)),
        }
        Ok(())
    }
}
