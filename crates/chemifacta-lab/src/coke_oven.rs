//! HP1f-2b coke-oven gas cryogenic separation bench:
//! - raw coke-oven gas holder (`usbm-b510-390`), 3 wt% ammonia water stock,
//!   and a Dewar of liquid nitrogen, alongside the air separation bench's
//!   holders, desiccants, catalysts and analyses;
//! - pressurized countercurrent water wash (`CokeWaterWash`);
//! - 3 % ammonia water wash for remaining CO2 and H2S (`CokeAmmoniaWash`);
//! - 3-stage cryogenic cold box (`CokeSeparate`) producing purified hydrogen,
//!   ethylene cut, methane cut and CO-bearing nitrogen tail in holders.
//!
//! Chemistry is `chemifacta_core::high_pressure::coke_oven`; true compositions
//! go into `Warning::HighPressure` (redacted by `player_view`). Every
//! operation advances the clock by [`operation_seconds`] (RT1). This crate
//! holds no display text.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    high_pressure::{
        ATM_PA, GAS_CONSTANT, GasCharge, Gases, Refusal,
        coke_oven::{self, SeparateSettings},
        coke_oven_params::{HP1F2B_SOURCE, coke_oven_params},
        molar_mass_kg,
    },
    metallurgy::lot::{Component, Lot},
};

use crate::{
    Lab, LabError, air_separation,
    electro::reading,
    high_pressure::{
        BALANCE, ELECTRICITY_METER, GAS_METER, HighPressureEvaluation, STEAM_METER, THERMOMETER,
        bench_refusal, distinct, empty, hp, lot_in, refuse, store_gas, take_gas, take_pure,
        water_lot,
    },
    model::*,
};

/// Manifest tag of the coke-oven gas bench (replay selects it before the
/// air separation and coal gas benches).
pub const MODEL_TAG: &str = "HP1f2b-coke-oven-PR-ICT3-TOM25";

// Stocks beside the air separation bench's own.
pub const COKE_OVEN_GAS: &str = "coke-oven-gas";
pub const AMMONIA_WATER: &str = "coke-ammonia-water";
pub const LIQUID_NITROGEN: &str = "coke-liquid-nitrogen";

// Where readings are taken.
pub const WASH_DRIVE: &str = "coke-wash-drive";
pub const AMMONIA_REGENERATOR: &str = "coke-ammonia-regenerator";
pub const ETHYLENE_TEMPERATURE: &str = "coke-ethylene-temperature";
pub const METHANE_TEMPERATURE: &str = "coke-methane-temperature";
pub const WASH_TEMPERATURE: &str = "coke-wash-temperature";
pub const HYDROGEN_OUT: &str = "coke-hydrogen-out";
pub const ETHYLENE_OUT: &str = "coke-ethylene-out";
pub const METHANE_OUT: &str = "coke-methane-out";
pub const TAIL_OUT: &str = "coke-tail-out";
pub const COLD_DRIVE: &str = "coke-cold-drive";

/// Time a coke-oven gas operation needs, s (RT1). `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &coke_oven_params().ok()?.timing;
    match op {
        Operation::CokeWaterWash { .. } => Some(t.water_wash_s),
        Operation::CokeAmmoniaWash { .. } => Some(t.ammonia_wash_s),
        Operation::CokeSeparate { .. } => Some(t.separate_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let mut text = HP1F2B_SOURCE.to_owned();
    if let Ok(ledger) = chemifacta_core::ledger::Ledger::builtin() {
        for p in ledger
            .properties()
            .filter(|p| p.id.starts_with("cokeoven."))
        {
            text.push_str(&format!("{}{:?}", p.id, p.values));
        }
    }
    let hash = text.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("HP1f2b-data-fnv1a64:{hash:016x}")
}

fn ammonia_water_lot(kg: f64, e: &ElementTable) -> Result<Lot, LabError> {
    let f_nh3 = coke_oven_params()
        .map_err(hp)?
        .ammonia_wash
        .solution_ammonia_mass_fraction;
    let nh3_mol = kg * f_nh3 / molar_mass_kg("NH3", e).map_err(hp)?;
    let h2o_mol = kg * (1.0 - f_nh3) / molar_mass_kg("H2O", e).map_err(hp)?;
    Ok(Lot::new(
        "species.legacy_032",
        "",
        vec![
            Component::Chemical {
                record: "species.legacy_001".into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: h2o_mol,
            },
            Component::Chemical {
                record: "species.legacy_032".into(),
                formula: "NH3".into(),
                phase: "aq".into(),
                mol: nh3_mol,
            },
        ],
    ))
}

fn liquid_nitrogen_lot(mol: f64) -> Lot {
    Lot::new(
        "species.legacy_054",
        "",
        vec![Component::Chemical {
            record: "species.legacy_054".into(),
            formula: "N2".into(),
            phase: "l".into(),
            mol,
        }],
    )
}

fn spent_ammonia_lot(w: &coke_oven::AmmoniaWashed) -> Lot {
    let mut components = vec![
        Component::Chemical {
            record: "species.legacy_001".into(),
            formula: "H2O".into(),
            phase: "l".into(),
            mol: w.water_out_mol,
        },
        Component::Chemical {
            record: "species.legacy_032".into(),
            formula: "NH3".into(),
            phase: "aq".into(),
            mol: w.ammonia_out_mol,
        },
    ];
    if w.carbon_dioxide_taken_mol > 0.0 {
        components.push(Component::Chemical {
            record: "species.legacy_015".into(),
            formula: "CO2".into(),
            phase: "aq".into(),
            mol: w.carbon_dioxide_taken_mol,
        });
    }
    if w.hydrogen_sulfide_taken_mol > 0.0 {
        components.push(Component::Chemical {
            record: "substance.hydrogen_sulfide".into(),
            formula: "H2S".into(),
            phase: "aq".into(),
            mol: w.hydrogen_sulfide_taken_mol,
        });
    }
    Lot::new("species.legacy_032", "", components)
}

fn take_ammonia_water(b: &mut Bench, id: &str, kg: f64, e: &ElementTable) -> Result<(), LabError> {
    if !(kg.is_finite() && kg > 0.0) {
        return Err(refuse(Refusal::Input));
    }
    let lot = lot_in(b, id)?;
    let has_nh3 = lot
        .components
        .iter()
        .any(|c| matches!(c, Component::Chemical { formula, .. } if formula == "NH3"));
    let has_h2o = lot
        .components
        .iter()
        .any(|c| matches!(c, Component::Chemical { formula, .. } if formula == "H2O"));
    if !(has_nh3 && has_h2o && lot.components.len() == 2) {
        return Err(bench_refusal("wrong_stock"));
    }
    let available = lot
        .mass_kg(e)
        .map_err(|err| LabError::Chemistry(err.to_string()))?;
    if kg > available * (1.0 + 1e-9) {
        return Err(bench_refusal("short"));
    }
    if kg >= available * (1.0 - 1e-12) {
        b.lots.remove(id);
        return Ok(());
    }
    let (_, rest) = lot
        .split(kg / available)
        .map_err(|err| LabError::Chemistry(err.to_string()))?;
    b.lots.insert(id.into(), rest);
    Ok(())
}

fn add_elements(
    gas: &Gases,
    sign: f64,
    into: &mut BTreeMap<String, f64>,
    e: &ElementTable,
) -> Result<(), LabError> {
    for (element, n) in gas.element_mol(e).map_err(hp)? {
        *into.entry(element).or_insert(0.0) += sign * n;
    }
    Ok(())
}

fn store_ambient(b: &mut Bench, id: &str, amounts: Gases) -> Result<(), LabError> {
    if amounts.total() <= 1e-12 {
        return Ok(());
    }
    let charge = GasCharge::new(amounts, ATM_PA, b.ambient_temperature_k).map_err(hp)?;
    store_gas(b, id, charge)
}

fn volume_m3(gas: &Gases, t: f64) -> f64 {
    gas.total() * GAS_CONSTANT * t / ATM_PA
}

/// The coke-oven gas bench: the air separation bench with raw coke-oven gas,
/// 3 % ammonia water and liquid nitrogen stocks.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = ElementTable::builtin().map_err(|err| LabError::Chemistry(err.to_string()))?;
    let mut bench = air_separation::standard_bench()?;
    let b = &coke_oven_params().map_err(hp)?.bench;
    bench.pressure_gases.insert(
        COKE_OVEN_GAS.into(),
        coke_oven::raw_coke_oven_gas(b.coke_oven_gas_mol, bench.ambient_temperature_k)
            .map_err(hp)?,
    );
    bench.lots.insert(
        AMMONIA_WATER.into(),
        ammonia_water_lot(b.ammonia_water_kg, &e)?,
    );
    bench.lots.insert(
        LIQUID_NITROGEN.into(),
        liquid_nitrogen_lot(b.liquid_nitrogen_mol),
    );
    Ok(bench)
}

pub fn coke_oven_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_coke_oven(standard_bench()?, seed)
}

impl Lab {
    /// HP1f-2b: the coke-oven gas bench (air separation, coal gas and
    /// high-pressure bench operations too).
    pub fn new_coke_oven(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_air_separation(bench, seed)?;
        lab.coke_oven_mode = true;
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    /// Runs a coke-oven gas operation (`apply` sends them here).
    pub(crate) fn apply_coke_oven(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.coke_oven_mode {
            return Err(LabError::Invalid(
                "use Lab::new_coke_oven for the coke-oven gas bench".into(),
            ));
        }
        let duration_s = operation_seconds(op).ok_or_else(|| refuse(Refusal::Input))?;
        let e = &self.chemistry.elements;
        let ambient = b.ambient_temperature_k;
        let water_kg = molar_mass_kg("H2O", e).map_err(hp)?;
        match op {
            Operation::CokeWaterWash {
                gas,
                gas_mol,
                pressure_pa,
                water,
                water_kg: charge_kg,
                water_temperature_k,
                into,
                water_into,
            } => {
                distinct(&[gas, water, into, water_into])?;
                if *pressure_pa
                    > chemifacta_core::high_pressure::params::params()
                        .map_err(hp)?
                        .bench
                        .maximum_rig_pressure_pa
                        * (1.0 + 1e-9)
                {
                    return Err(bench_refusal("rig_pressure"));
                }
                let feed = take_gas(b, gas, *gas_mol)?;
                let charge_mol = charge_kg / water_kg;
                take_pure(b, water, "H2O", charge_mol)?;
                let washed =
                    coke_oven::water_wash(&feed, *pressure_pa, *water_temperature_k, charge_mol)
                        .map_err(hp)?;
                empty(b, water_into)?;
                b.lots.insert(
                    water_into.clone(),
                    water_lot(washed.water_out_mol + washed.condensate_water_mol),
                );
                store_gas(b, into, washed.gas.clone())?;
                let mut exchange = BTreeMap::new();
                add_elements(&washed.released, -1.0, &mut exchange, e)?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    volume_m3(&washed.gas.amounts, ambient),
                    Unit::CubicMetre,
                    into,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    (washed.water_out_mol + washed.condensate_water_mol) * water_kg,
                    Unit::Kilogram,
                    water_into,
                    BALANCE,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    washed.net_electric_j() / 3.6e6,
                    Unit::KilowattHour,
                    WASH_DRIVE,
                    ELECTRICITY_METER,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::CokeWaterWash {
                        washed: Box::new(washed),
                        exchange_mol: exchange,
                        duration_s,
                    },
                );
            }
            Operation::CokeAmmoniaWash {
                gas,
                gas_mol,
                liquor,
                liquor_kg,
                temperature_k,
                into,
                spent_into,
            } => {
                distinct(&[gas, liquor, into, spent_into])?;
                let feed = take_gas(b, gas, *gas_mol)?;
                take_ammonia_water(b, liquor, *liquor_kg, e)?;
                let washed =
                    coke_oven::ammonia_wash(&feed, *liquor_kg, *temperature_k).map_err(hp)?;
                empty(b, spent_into)?;
                let spent = spent_ammonia_lot(&washed);
                let spent_kg = spent
                    .mass_kg(e)
                    .map_err(|err| LabError::Chemistry(err.to_string()))?;
                b.lots.insert(spent_into.clone(), spent);
                store_gas(b, into, washed.gas.clone())?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    volume_m3(&washed.gas.amounts, ambient),
                    Unit::CubicMetre,
                    into,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(b, spent_kg, Unit::Kilogram, spent_into, BALANCE, r, rng)?;
                reading(
                    b,
                    washed.regeneration_steam_kg,
                    Unit::Kilogram,
                    AMMONIA_REGENERATOR,
                    STEAM_METER,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::CokeAmmoniaWash {
                        washed: Box::new(washed),
                        duration_s,
                    },
                );
            }
            Operation::CokeSeparate {
                gas,
                gas_mol,
                flow_mol_s,
                ethylene_k,
                methane_k,
                liquid_nitrogen,
                liquid_nitrogen_mol,
                wash_k,
                wash_stages,
                expand_hydrogen,
                precool,
                hydrogen_into,
                ethylene_into,
                methane_into,
                tail_into,
            } => {
                distinct(&[
                    gas,
                    liquid_nitrogen,
                    hydrogen_into,
                    ethylene_into,
                    methane_into,
                    tail_into,
                ])?;
                for id in [hydrogen_into, ethylene_into, methane_into, tail_into] {
                    empty(b, id)?;
                }
                let feed = take_gas(b, gas, *gas_mol)?;
                take_pure(b, liquid_nitrogen, "N2", *liquid_nitrogen_mol)?;
                let separated = coke_oven::separate(
                    &feed,
                    &SeparateSettings {
                        flow_mol_s: *flow_mol_s,
                        ethylene_k: *ethylene_k,
                        methane_k: *methane_k,
                        wash_k: *wash_k,
                        wash_stages: *wash_stages,
                        liquid_nitrogen_mol: *liquid_nitrogen_mol,
                        expand_hydrogen: *expand_hydrogen,
                        precool: *precool,
                    },
                )
                .map_err(hp)?;
                store_ambient(b, hydrogen_into, separated.hydrogen.amounts)?;
                store_ambient(b, ethylene_into, separated.ethylene_cut.amounts)?;
                store_ambient(b, methane_into, separated.methane_cut.amounts)?;
                store_ambient(b, tail_into, separated.wash_tail.amounts)?;
                let mut exchange = BTreeMap::new();
                add_elements(&separated.trapped_impurities, -1.0, &mut exchange, e)?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    separated.ethylene_k,
                    Unit::Kelvin,
                    ETHYLENE_TEMPERATURE,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    separated.methane_k,
                    Unit::Kelvin,
                    METHANE_TEMPERATURE,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    separated.wash_k,
                    Unit::Kelvin,
                    WASH_TEMPERATURE,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    volume_m3(&separated.hydrogen.amounts, ambient),
                    Unit::CubicMetre,
                    HYDROGEN_OUT,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    volume_m3(&separated.ethylene_cut.amounts, ambient),
                    Unit::CubicMetre,
                    ETHYLENE_OUT,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    volume_m3(&separated.methane_cut.amounts, ambient),
                    Unit::CubicMetre,
                    METHANE_OUT,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    volume_m3(&separated.wash_tail.amounts, ambient),
                    Unit::CubicMetre,
                    TAIL_OUT,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    separated.precool_electric_j / 3.6e6,
                    Unit::KilowattHour,
                    COLD_DRIVE,
                    ELECTRICITY_METER,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::CokeSeparate {
                        separated: Box::new(separated),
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
