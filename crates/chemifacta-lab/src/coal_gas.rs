//! HP1f-1 coal synthesis gas bench: the high-pressure bench with
//! - a small blow-and-run generator for water gas and producer gas from coke,
//!   its gas washed and metered into a holder;
//! - a heated shift tube over an iron-chromium catalyst with steam, the
//!   water condensed after it;
//! - a water wash for carbon dioxide under pressure with its gas compressor,
//!   water pump and water wheel, metered by electricity;
//! - a copper liquor wash under the holder's pressure and the warmed vessel
//!   that regenerates the liquor;
//! - a Hempel burette with a cuprous chloride pipette for carbon monoxide.
//!
//! The synthesis gas goes on to the HP1b compressor, caustic soda dryer and
//! synthesis tube. Chemistry is `chemifacta_core::high_pressure::coal_gas`;
//! true compositions go into `Warning::HighPressure` (redacted by
//! `player_view`). Air for the generator comes from the room; its blow gas,
//! the gas let off the wash water and the analysed samples go to the room.
//! Every operation advances the clock by [`operation_seconds`] (RT1). This
//! crate holds no display text.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    high_pressure::{
        ATM_PA, GAS_CONSTANT, Gas, GasCharge, HpError, Refusal,
        coal_gas::{self, CokeCharge, CopperLiquor, HP1F_SOURCE, params},
        molar_mass_kg,
    },
    metallurgy::lot::{Component, Lot},
};

use crate::{
    Lab, LabError,
    chlor_alkali::derived,
    electro::reading,
    high_pressure::{
        self, BALANCE, BURETTE, ELECTRICITY_METER, GAS_METER, HighPressureEvaluation, STEAM_METER,
        THERMOMETER, bench_refusal, distinct, empty, gas_in, hp, lot_in, refuse, store_gas,
        take_gas, take_pure, volume_at, water_lot, water_vapour_pa,
    },
    model::*,
};

/// Manifest tag of the coal gas bench (replay selects it; the bench also
/// carries the HP1b tags).
pub const MODEL_TAG: &str = "HP1f-coal-gas-NASA-ICT3-Greenwood1919";

// Stocks beside the high-pressure bench's own.
pub const COKE: &str = "coal-coke";
pub const COPPER_LIQUOR: &str = "coal-copper-liquor";

// Where readings are taken.
pub const COKE_CHARGE: &str = "coal-coke-charge";
pub const STEAM_WATER: &str = "coal-steam-water";
pub const GENERATOR_GAS: &str = "coal-generator-gas";
pub const SHIFT_INLET: &str = "coal-shift-inlet";
pub const SHIFT_BED: &str = "coal-shift-bed";
pub const SHIFT_GAS: &str = "coal-shift-gas";
pub const SCRUB_WATER: &str = "coal-scrub-water";
pub const SCRUB_GAS: &str = "coal-scrub-gas";
pub const SCRUB_DRIVE: &str = "coal-scrub-drive";
pub const COPPER_TOWER: &str = "coal-copper-tower";
pub const COPPER_GAS: &str = "coal-copper-gas";
pub const REGENERATOR: &str = "coal-regenerator";
pub const RECOVERED_GAS: &str = "coal-recovered-gas";
/// The Hempel burette after the cuprous chloride pipette.
pub const HEMPEL_AFTER_CUPROUS: &str = "coal-hempel-after-cuprous";

/// Derived value: carbon monoxide, mole fraction of the dry gas.
pub const CARBON_MONOXIDE_FRACTION: &str = "coal-carbon-monoxide-fraction";

/// Hempel burette sample, m^3.
const HEMPEL_M3: f64 = 100.0e-6;

/// Time a coal gas operation needs, s (RT1). `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    match op {
        Operation::CoalRunGenerator { generator, .. } => Some(match generator {
            coal_gas::Generator::WaterGas => t.water_gas_s,
            coal_gas::Generator::ProducerGas => t.producer_gas_s,
        }),
        Operation::CoalShiftGas { .. } => Some(t.shift_s),
        Operation::CoalScrubGas { .. } => Some(t.scrub_s),
        Operation::CoalCopperWash { .. } => Some(t.copper_wash_s),
        Operation::CoalRegenerateLiquor { .. } => Some(t.regenerate_s),
        Operation::CoalAnalyseGas { .. } => Some(t.coal_analysis_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let mut text = HP1F_SOURCE.to_owned();
    if let Ok(ledger) = chemifacta_core::ledger::Ledger::builtin() {
        for p in ledger.properties().filter(|p| p.id.starts_with("coalgas.")) {
            text.push_str(&format!("{}{:?}", p.id, p.values));
        }
    }
    let hash = text.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("HP1f-data-fnv1a64:{hash:016x}")
}

fn lab_error(e: chemifacta_core::metallurgy::Error) -> LabError {
    LabError::Chemistry(e.to_string())
}

/// The bench's coke: its burnable matter as a matrix and its ash.
fn coke_lot(kg: f64) -> Result<Lot, LabError> {
    let b = params().map_err(hp)?.bench;
    let shares = [
        ("C", b.coke_carbon),
        ("H", b.coke_hydrogen),
        ("O", b.coke_oxygen),
        ("N", b.coke_nitrogen),
        ("S", b.coke_sulfur),
    ];
    let burns: f64 = shares.iter().map(|(_, s)| s).sum();
    let mass_fractions = shares
        .iter()
        .map(|(e, s)| ((*e).to_owned(), s / burns))
        .collect::<BTreeMap<_, _>>();
    Ok(Lot::new(
        coal_gas::COKE_RECORD,
        "",
        vec![
            Component::Matrix {
                record: coal_gas::COKE_RECORD.into(),
                mass_kg: kg * burns / (burns + b.coke_ash),
                mass_fractions,
            },
            Component::Unresolved {
                record: coal_gas::COAL_ASH_RECORD.into(),
                mass_kg: kg * b.coke_ash / (burns + b.coke_ash),
            },
        ],
    ))
}

/// The coal gas bench: the high-pressure bench with more water and caustic
/// soda, coke and a lean copper liquor.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = ElementTable::builtin().map_err(|e| LabError::Chemistry(e.to_string()))?;
    let p = params().map_err(hp)?;
    let mut bench = high_pressure::standard_bench()?;
    let water_mol = p.bench.water_kg / molar_mass_kg("H2O", &e).map_err(hp)?;
    bench
        .lots
        .insert(high_pressure::WATER.into(), water_lot(water_mol));
    bench.lots.insert(
        high_pressure::CAUSTIC_SODA.into(),
        high_pressure::pure_solid(
            "substance.sodium_hydroxide",
            "NaOH",
            p.bench.caustic_soda_kg,
            &e,
        )?,
    );
    bench.lots.insert(COKE.into(), coke_lot(p.bench.coke_kg)?);
    let liquor = CopperLiquor::lean(
        p.bench.copper_liquor_l,
        0.5 * (p.copper.minimum_regeneration_k + p.copper.maximum_regeneration_k),
    )
    .map_err(hp)?;
    bench
        .lots
        .insert(COPPER_LIQUOR.into(), liquor.lot().map_err(hp)?);
    Ok(bench)
}

/// The coal gas laboratory.
pub fn coal_gas_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_coal_gas(standard_bench()?, seed)
}

/// Takes `kg` of the lot `id` (all of it within rounding).
fn take_mass(b: &mut Bench, id: &str, kg: f64, e: &ElementTable) -> Result<Lot, LabError> {
    let lot = lot_in(b, id)?.clone();
    let held = lot.mass_kg(e).map_err(lab_error)?;
    if !(kg.is_finite() && kg > 0.0) {
        return Err(refuse(Refusal::Input));
    }
    if kg > held * (1.0 + 1e-9) {
        return Err(bench_refusal("short"));
    }
    if kg >= held * (1.0 - 1e-9) {
        b.lots.remove(id);
        return Ok(lot);
    }
    let (taken, rest) = lot.split(kg / held).map_err(lab_error)?;
    b.lots.insert(id.into(), rest);
    Ok(taken)
}

/// Draws `litres` of the copper liquor in `id`.
fn take_liquor(b: &mut Bench, id: &str, litres: f64) -> Result<CopperLiquor, LabError> {
    let held = CopperLiquor::from_lot(lot_in(b, id)?).map_err(hp)?;
    let total = held.litres().map_err(hp)?;
    if !(litres.is_finite() && litres > 0.0) {
        return Err(refuse(Refusal::Input));
    }
    if litres > total * (1.0 + 1e-9) {
        return Err(bench_refusal("short"));
    }
    if litres >= total * (1.0 - 1e-9) {
        b.lots.remove(id);
        return Ok(held);
    }
    let (taken, rest) = lot_in(b, id)?.split(litres / total).map_err(lab_error)?;
    b.lots.insert(id.into(), rest);
    CopperLiquor::from_lot(&taken).map_err(hp)
}

/// A holder's gas let down to the room, saturated over water: its volume at
/// the room's temperature and 1 atm, as the wet gas meter reads it.
fn metered_m3(gas: &GasCharge, ambient_k: f64) -> Result<f64, LabError> {
    let dry = gas.amounts.total() - gas.amounts.water;
    Ok(volume_at(
        dry,
        ambient_k,
        ATM_PA - water_vapour_pa(ambient_k)?,
    ))
}

/// Adds `sign` times the gas's elements to an exchange with the room.
fn exchange(
    gas: &chemifacta_core::high_pressure::Gases,
    sign: f64,
    into: &mut BTreeMap<String, f64>,
    e: &ElementTable,
) -> Result<(), LabError> {
    for (element, n) in gas.element_mol(e).map_err(hp)? {
        *into.entry(element).or_insert(0.0) += sign * n;
    }
    Ok(())
}

impl Lab {
    /// HP1f: the coal synthesis gas bench (the HP1b bench's operations too).
    pub fn new_coal_gas(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_high_pressure(bench, seed)?;
        lab.coal_gas_mode = true;
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    /// Runs a coal gas operation (`apply` sends them here).
    pub(crate) fn apply_coal_gas(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.coal_gas_mode {
            return Err(LabError::Invalid(
                "use Lab::new_coal_gas for the coal gas bench".into(),
            ));
        }
        let duration_s = operation_seconds(op).ok_or_else(|| refuse(Refusal::Input))?;
        let e = &self.chemistry.elements;
        let water_kg = molar_mass_kg("H2O", e).map_err(hp)?;
        let ambient = b.ambient_temperature_k;
        match op {
            Operation::CoalRunGenerator {
                generator,
                coke,
                coke_kg,
                water,
                into,
                water_into,
                ash_into,
            } => {
                distinct(&[coke, water, into, water_into, ash_into])?;
                if *coke_kg > params().map_err(hp)?.bench.maximum_coke_kg * (1.0 + 1e-9) {
                    return Err(bench_refusal("coke_charge"));
                }
                let charge = take_mass(b, coke, *coke_kg, e)?;
                let charge = CokeCharge::from_lot(&charge, e).map_err(hp)?;
                let generated = coal_gas::generate(*generator, &charge, ambient).map_err(hp)?;
                take_pure(b, water, "H2O", generated.steam_fed_mol)?;
                empty(b, water_into)?;
                let mut drain = water_lot(generated.condensate_water_mol);
                if generated.hydrogen_sulfide_mol > 0.0 {
                    drain.components.push(Component::Chemical {
                        record: "substance.hydrogen_sulfide".into(),
                        formula: "H2S".into(),
                        phase: "aq".into(),
                        mol: generated.hydrogen_sulfide_mol,
                    });
                }
                let drain_kg = drain.mass_kg(e).map_err(lab_error)?;
                b.lots.insert(water_into.clone(), drain);
                empty(b, ash_into)?;
                let ash = generated.ash_lot();
                let ash_kg = ash.mass_kg(e).map_err(lab_error)?;
                b.lots.insert(ash_into.clone(), ash);
                let volume = metered_m3(&generated.gas, ambient)?;
                store_gas(b, into, generated.gas.clone())?;
                self.advance(b, duration_s)?;
                reading(b, *coke_kg, Unit::Kilogram, COKE_CHARGE, BALANCE, r, rng)?;
                reading(
                    b,
                    generated.steam_fed_mol * water_kg,
                    Unit::Kilogram,
                    STEAM_WATER,
                    BALANCE,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    volume,
                    Unit::CubicMetre,
                    GENERATOR_GAS,
                    GAS_METER,
                    r,
                    rng,
                )?;
                reading(b, drain_kg, Unit::Kilogram, water_into, BALANCE, r, rng)?;
                reading(b, ash_kg, Unit::Kilogram, ash_into, BALANCE, r, rng)?;
                let mut exchange_mol = BTreeMap::new();
                exchange(&generated.air, 1.0, &mut exchange_mol, e)?;
                exchange(&generated.blow_gas, -1.0, &mut exchange_mol, e)?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::CoalGenerator {
                        generated: Box::new(generated),
                        exchange_mol,
                        duration_s,
                    },
                );
            }
            Operation::CoalShiftGas {
                gas,
                gas_mol,
                water,
                steam_per_dry_gas,
                inlet_temperature_k,
                into,
                water_into,
            } => {
                distinct(&[gas, water, into, water_into])?;
                let feed = take_gas(b, gas, *gas_mol)?;
                let shifted =
                    coal_gas::shift(&feed, *steam_per_dry_gas, *inlet_temperature_k, ambient)
                        .map_err(hp)?;
                take_pure(b, water, "H2O", shifted.steam_fed_mol)?;
                if shifted.condensate_water_mol > 0.0 {
                    empty(b, water_into)?;
                    b.lots
                        .insert(water_into.clone(), water_lot(shifted.condensate_water_mol));
                }
                let volume = metered_m3(&shifted.gas, ambient)?;
                store_gas(b, into, shifted.gas.clone())?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    shifted.inlet_k,
                    Unit::Kelvin,
                    SHIFT_INLET,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    shifted.outlet_k,
                    Unit::Kelvin,
                    SHIFT_BED,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    shifted.steam_fed_mol * water_kg,
                    Unit::Kilogram,
                    STEAM_WATER,
                    BALANCE,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    shifted.condensate_water_mol * water_kg,
                    Unit::Kilogram,
                    water_into,
                    BALANCE,
                    r,
                    rng,
                )?;
                reading(b, volume, Unit::CubicMetre, SHIFT_GAS, GAS_METER, r, rng)?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::CoalShift {
                        shifted: Box::new(shifted),
                        duration_s,
                    },
                );
            }
            Operation::CoalScrubGas {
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
                let charge = charge_kg / water_kg;
                take_pure(b, water, "H2O", charge)?;
                let scrubbed = coal_gas::scrub(&feed, *pressure_pa, *water_temperature_k, charge)
                    .map_err(hp)?;
                // The wash water, and what condensed from the gas, drain off;
                // what the water carried comes off at 1 atm to the room.
                empty(b, water_into)?;
                b.lots.insert(
                    water_into.clone(),
                    water_lot(scrubbed.water_out_mol + scrubbed.condensate_water_mol),
                );
                let volume = metered_m3(&scrubbed.gas, ambient)?;
                store_gas(b, into, scrubbed.gas.clone())?;
                self.advance(b, duration_s)?;
                reading(b, *charge_kg, Unit::Kilogram, SCRUB_WATER, BALANCE, r, rng)?;
                reading(
                    b,
                    *water_temperature_k,
                    Unit::Kelvin,
                    SCRUB_WATER,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(b, volume, Unit::CubicMetre, SCRUB_GAS, GAS_METER, r, rng)?;
                reading(
                    b,
                    scrubbed.net_work_j() / 3.6e6,
                    Unit::KilowattHour,
                    SCRUB_DRIVE,
                    ELECTRICITY_METER,
                    r,
                    rng,
                )?;
                let mut exchange_mol = BTreeMap::new();
                exchange(&scrubbed.released, -1.0, &mut exchange_mol, e)?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::CoalScrub {
                        scrubbed: Box::new(scrubbed),
                        exchange_mol,
                        duration_s,
                    },
                );
            }
            Operation::CoalCopperWash {
                gas,
                gas_mol,
                liquor,
                liquor_l,
                temperature_k,
                into,
                spent_into,
            } => {
                distinct(&[gas, liquor, into, spent_into])?;
                if gas_in(b, gas)?.pressure_pa
                    > chemifacta_core::high_pressure::params::params()
                        .map_err(hp)?
                        .bench
                        .maximum_rig_pressure_pa
                        * (1.0 + 1e-9)
                {
                    return Err(bench_refusal("rig_pressure"));
                }
                let feed = take_gas(b, gas, *gas_mol)?;
                let charge = take_liquor(b, liquor, *liquor_l)?;
                let washed = coal_gas::copper_wash(&feed, &charge, *temperature_k).map_err(hp)?;
                empty(b, spent_into)?;
                b.lots
                    .insert(spent_into.clone(), washed.liquor.lot().map_err(hp)?);
                let volume = metered_m3(&washed.gas, ambient)?;
                store_gas(b, into, washed.gas.clone())?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    *temperature_k,
                    Unit::Kelvin,
                    COPPER_TOWER,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(b, volume, Unit::CubicMetre, COPPER_GAS, GAS_METER, r, rng)?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::CoalCopperWash {
                        washed: Box::new(washed),
                        duration_s,
                    },
                );
            }
            Operation::CoalRegenerateLiquor {
                liquor,
                temperature_k,
                gas_into,
                liquor_into,
            } => {
                distinct(&[liquor, gas_into, liquor_into])?;
                let spent = CopperLiquor::from_lot(lot_in(b, liquor)?).map_err(hp)?;
                b.lots.remove(liquor);
                // The spent liquor has stood at the room's temperature.
                let done = coal_gas::regenerate(&spent, *temperature_k, ambient).map_err(hp)?;
                empty(b, liquor_into)?;
                b.lots
                    .insert(liquor_into.clone(), done.liquor.lot().map_err(hp)?);
                // The gas given off, cooled into a holder at 1 atm.
                let released = GasCharge::new(done.released, ATM_PA, ambient).map_err(hp)?;
                let volume = metered_m3(&released, ambient)?;
                if done.released.total() > 0.0 {
                    store_gas(b, gas_into, released)?;
                }
                self.advance(b, duration_s)?;
                reading(
                    b,
                    *temperature_k,
                    Unit::Kelvin,
                    REGENERATOR,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    done.steam_kg,
                    Unit::Kilogram,
                    REGENERATOR,
                    STEAM_METER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    volume,
                    Unit::CubicMetre,
                    RECOVERED_GAS,
                    GAS_METER,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::CoalRegenerate {
                        regenerated: Box::new(done),
                        duration_s,
                    },
                );
            }
            Operation::CoalAnalyseGas { gas } => self.coal_hempel(b, gas, duration_s, r, rng)?,
            _ => return Err(refuse(Refusal::Input)),
        }
        Ok(())
    }

    /// The Hempel analysis with a cuprous chloride pipette: CO2 in caustic,
    /// O2 in pyrogallol, CO in ammoniacal cuprous chloride, H2 burnt over
    /// copper oxide; the rest (N2, Ar and methane) stays.
    fn coal_hempel(
        &self,
        b: &mut Bench,
        gas: &str,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if gas_in(b, gas)?.amounts.fraction(Gas::Ammonia) > 1.0e-4 {
            return Err(bench_refusal("ammonia_in_sample"));
        }
        let mol = ATM_PA * HEMPEL_M3 / (GAS_CONSTANT * b.ambient_temperature_k);
        let sample = take_gas(b, gas, mol)?.amounts;
        let dry = sample.total() - sample.water;
        if dry <= 0.0 {
            return Err(hp(HpError::Refused(Refusal::NoGas)));
        }
        let mut volume = HEMPEL_M3;
        let mut volumes = vec![volume];
        for n in [
            sample.carbon_dioxide,
            sample.oxygen,
            sample.carbon_monoxide,
            sample.hydrogen,
        ] {
            volume -= HEMPEL_M3 * n / dry;
            volumes.push(volume);
        }
        self.advance(b, duration_s)?;
        let places = hempel_places();
        for (place, volume) in places.into_iter().zip(volumes) {
            reading(b, volume.max(0.0), Unit::CubicMetre, place, BURETTE, r, rng)?;
        }
        let read: Option<Vec<Measurement>> = places
            .iter()
            .map(|p| r.measurements.iter().rfind(|m| m.vessel == *p).cloned())
            .collect();
        if let Some(m) = read {
            let v: Vec<f64> = m.iter().map(|m| m.value).collect();
            let inverse = 1.0 / v[0];
            for (i, name) in hempel_names().into_iter().enumerate() {
                // The share absorbed in pipette i; the last is what stays.
                let (value, parts) = if i < 4 {
                    let share = (v[i] - v[i + 1]) * inverse;
                    let mut d = [0.0; 5];
                    d[i] += inverse;
                    d[i + 1] -= inverse;
                    d[0] -= share * inverse;
                    (share, d)
                } else {
                    let share = v[4] * inverse;
                    let mut d = [0.0; 5];
                    d[4] = inverse;
                    d[0] = -share * inverse;
                    (share, d)
                };
                let parts: Vec<(&Measurement, f64)> = parts
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| **d != 0.0)
                    .map(|(j, d)| (&m[j], *d))
                    .collect();
                derived(r, gas, name, (value, Unit::Fraction), &parts, b.elapsed_s);
            }
        }
        let mut drained_mol = BTreeMap::new();
        exchange(&sample, -1.0, &mut drained_mol, &self.chemistry.elements)?;
        self.report_hp(
            r,
            HighPressureEvaluation::Analysis {
                sample,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }

    /// NOTE2d: the blank of the coal gas analysis: the burette through the
    /// pipettes and the combustion with no gas.
    pub(crate) fn blank_coal_hempel(
        &self,
        b: &mut Bench,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.coal_gas_mode {
            return Err(LabError::Invalid(
                "use Lab::new_coal_gas for the coal gas bench".into(),
            ));
        }
        self.advance(b, seconds)?;
        let places = hempel_places();
        for place in places {
            reading(b, 0.0, Unit::CubicMetre, place, BURETTE, r, rng)?;
        }
        let read: Option<Vec<Measurement>> = places
            .iter()
            .map(|p| r.measurements.iter().rfind(|m| m.vessel == *p).cloned())
            .collect();
        let Some(m) = read else {
            return Ok(());
        };
        let per = 1.0 / HEMPEL_M3;
        for (i, name) in hempel_names().into_iter().enumerate() {
            let mut parts = vec![(&m[i], per)];
            let mut value = m[i].value * per;
            if i < 4 {
                parts.push((&m[i + 1], -per));
                value -= m[i + 1].value * per;
            }
            derived(
                r,
                crate::blank::BLANK_PLACE,
                name,
                (value, Unit::Fraction),
                &parts,
                b.elapsed_s,
            );
        }
        Ok(())
    }
}

fn hempel_places() -> [&'static str; 5] {
    [
        high_pressure::HEMPEL_SAMPLE,
        high_pressure::HEMPEL_AFTER_ALKALI,
        high_pressure::HEMPEL_AFTER_PYROGALLOL,
        HEMPEL_AFTER_CUPROUS,
        high_pressure::HEMPEL_AFTER_COMBUSTION,
    ]
}

fn hempel_names() -> [&'static str; 5] {
    [
        high_pressure::CARBON_DIOXIDE_FRACTION,
        high_pressure::OXYGEN_FRACTION,
        CARBON_MONOXIDE_FRACTION,
        high_pressure::HYDROGEN_FRACTION,
        high_pressure::RESIDUE_FRACTION,
    ]
}
