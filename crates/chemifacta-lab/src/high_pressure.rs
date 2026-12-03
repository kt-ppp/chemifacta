//! HP1b high-pressure gas and ammonia synthesis bench:
//! - electrolytic hydrogen as collected and air in gas holders;
//! - wash, deoxidize over heated copper, burn hydrogen with air for
//!   synthesis gas, mix, dry over quicklime or caustic soda;
//! - a small multistage compressor with coolers, driven by motor or steam;
//! - a flow synthesis tube held at one temperature over an iron catalyst,
//!   with a cold receiver for the liquid ammonia under pressure and the
//!   off-gas let down into a holder;
//! - analyses: ammonia by absorption in standard sulfuric acid and
//!   back-titration with the remaining gas metered, water by the gain of a
//!   weighed drying tube, and CO2, O2 and H2 by the Hempel burette.
//!
//! Chemistry is `chemifacta_core::high_pressure`; true compositions go into
//! `Warning::HighPressure` (redacted by `player_view`). The player sees the
//! balance, thermometer, burette and gas meter readings and what is seen,
//! and the values worked out from those readings only. Every operation
//! advances the clock by [`operation_seconds`] (RT1). This crate holds no
//! display text.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    high_pressure::{
        ATM_PA, GAS_CONSTANT, Gas, GasCharge, Gases, HpError, Refusal, STP_MOLAR_VOLUME_M3,
        coal_gas,
        compression::{self, Compressed, CompressionSettings, Drive, DriveEnergy},
        eos, molar_mass_kg,
        params::{HP1B_SOURCE, params},
        purification::{self, DryingAgent, SpentAgent},
        separation::{self, Condensed},
        synthesis::{self, CatalystKind, Converted, ConverterSettings},
    },
    metallurgy::lot::{Component, Lot},
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, chlor_alkali::derived, electro::reading, model::*};

/// Manifest tag of the HP1b bench (replay selects it).
pub const MODEL_TAG: &str = "HP1b-ammonia-B2131-NASA-PR-TemkinPyzhev";

// Stocks (opaque IDs; no UI strings).
pub const ELECTROLYTIC_HYDROGEN: &str = "hp-electrolytic-hydrogen";
pub const AIR: &str = "hp-air";
pub const WATER: &str = "hp-water";
pub const QUICKLIME: &str = "hp-quicklime";
pub const CAUSTIC_SODA: &str = "hp-caustic-soda";
pub const FUSED_CATALYST: &str = "hp-fused-iron-catalyst";
pub const REDUCED_IRON_CATALYST: &str = "hp-reduced-iron-catalyst";

// Instruments.
pub const BALANCE: &str = "hp-balance";
pub const ANALYTICAL_BALANCE: &str = "hp-analytical-balance";
pub const GAS_METER: &str = "hp-gas-meter";
pub const BURETTE: &str = "hp-burette";
pub const THERMOMETER: &str = "hp-thermometer";
/// HP1c: the meters of the compressor's drive.
pub const ELECTRICITY_METER: &str = "hp-electricity-meter";
pub const STEAM_METER: &str = "hp-steam-meter";

// Where readings are taken.
pub const ACID_CHARGE: &str = "hp-acid-charge";
pub const ALKALI_BURETTE: &str = "hp-alkali-burette";
pub const RESIDUE_METER: &str = "hp-residue-gas";
pub const OFF_GAS_METER: &str = "hp-off-gas";
pub const RECEIVER: &str = "hp-receiver";
pub const TUBE_BED: &str = "hp-synthesis-tube";
pub const DRYING_TUBE_BEFORE: &str = "hp-drying-tube-before";
pub const DRYING_TUBE_AFTER: &str = "hp-drying-tube-after";
pub const SAMPLE_METER: &str = "hp-sample-gas";
pub const HEMPEL_SAMPLE: &str = "hp-hempel-sample";
pub const HEMPEL_AFTER_ALKALI: &str = "hp-hempel-after-alkali";
pub const HEMPEL_AFTER_PYROGALLOL: &str = "hp-hempel-after-pyrogallol";
pub const HEMPEL_AFTER_COMBUSTION: &str = "hp-hempel-after-combustion";
pub const COOLER_DRAIN: &str = "hp-cooler-drain";
pub const COMPRESSOR: &str = "hp-compressor";

// Derived values (instrument names).
pub const AMMONIA_FRACTION: &str = "hp-ammonia-fraction";
pub const WATER_FRACTION: &str = "hp-water-fraction";
pub const CARBON_DIOXIDE_FRACTION: &str = "hp-carbon-dioxide-fraction";
pub const OXYGEN_FRACTION: &str = "hp-oxygen-fraction";
pub const HYDROGEN_FRACTION: &str = "hp-hydrogen-fraction";
pub const RESIDUE_FRACTION: &str = "hp-residue-fraction";

/// Standard sulfuric acid (0.5 mol/L) and caustic soda (1 mol/L), mol/m^3.
pub const ACID_MOL_PER_M3: f64 = 500.0;
pub const ALKALI_MOL_PER_M3: f64 = 1000.0;
/// Hempel burette sample, m^3.
const HEMPEL_M3: f64 = 100.0e-6;
/// Cooling water of the cold receiver, K (colder needs refrigeration).
const BENCH_COOLING_WATER_K: f64 = 288.15;
/// The drying tube's own mass, kg.
const DRYING_TUBE_KG: f64 = 0.05;
/// A moisture sample may carry at most this share of ammonia.
const MOISTURE_AMMONIA_LIMIT: f64 = 1.0e-4;

/// What is seen at the bench.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HighPressureObservation {
    /// A holder: whether it smells of ammonia when a little is let out.
    Gas { smells_of_ammonia: bool },
    /// A colourless liquid; whether it boils away when let down (ammonia).
    Liquid { boils_off: bool },
    /// A solid stock or spent agent.
    Solid,
    /// Water collected from coolers or the burner.
    DrainWater,
}

/// Backend truth (redacted by `player_view`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum HighPressureEvaluation {
    Wash {
        washed: Box<purification::Washed>,
        duration_s: f64,
    },
    Deoxidize {
        deoxidized: Box<purification::Deoxidized>,
        /// Water condensed when the gas cooled to the room.
        condensed_mol: f64,
        duration_s: f64,
    },
    Burn {
        burnt: Box<purification::Burnt>,
        duration_s: f64,
    },
    Mix {
        gas: GasCharge,
        duration_s: f64,
    },
    Dry {
        agent: DryingAgent,
        spent: SpentAgent,
        water_taken_mol: f64,
        carbon_dioxide_taken_mol: f64,
        duration_s: f64,
    },
    Compress {
        compressed: Box<Compressed>,
        drive: Drive,
        energy: DriveEnergy,
        duration_s: f64,
    },
    Synthesis {
        feed: GasCharge,
        converted: Box<Converted>,
        condensed: Box<Condensed>,
        /// Heat the furnace gave the gas to bring it to the bed temperature
        /// and hold it there (negative: taken away), J.
        furnace_heat_j: f64,
        duration_s: f64,
    },
    /// An analysis: the sample leaves the bench.
    Analysis {
        sample: Gases,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Weigh {
        mass_kg: f64,
        duration_s: f64,
    },
    Observe {
        duration_s: f64,
    },
    /// HP1f: a coke generator; the air in less the blow gas out.
    CoalGenerator {
        generated: Box<coal_gas::Generated>,
        exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    CoalShift {
        shifted: Box<coal_gas::Shifted>,
        duration_s: f64,
    },
    /// HP1f: the water wash; what the water carried off to the room.
    CoalScrub {
        scrubbed: Box<coal_gas::Scrubbed>,
        exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    CoalCopperWash {
        washed: Box<coal_gas::CopperWashed>,
        duration_s: f64,
    },
    CoalRegenerate {
        regenerated: Box<coal_gas::Regenerated>,
        duration_s: f64,
    },
    /// HP1f-2a: a liquefier; the room air drawn in.
    AirLiquefied {
        liquefied: Box<chemifacta_core::high_pressure::air_separation::Liquefied>,
        exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AirBoiledOff {
        boiled: Box<chemifacta_core::high_pressure::air_separation::BoiledOff>,
        duration_s: f64,
    },
    AirPlant {
        plant: Box<chemifacta_core::high_pressure::air_separation::Plant>,
        exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    /// HP1f-2b: water wash of coke-oven gas; what the water carried off.
    CokeWaterWash {
        washed: Box<chemifacta_core::high_pressure::coke_oven::WaterWashed>,
        exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    /// HP1f-2b: 3 % ammonia water wash of coke-oven gas.
    CokeAmmoniaWash {
        washed: Box<chemifacta_core::high_pressure::coke_oven::AmmoniaWashed>,
        duration_s: f64,
    },
    /// HP1f-2b: cryogenic separation; trace frozen impurities vented on defrost.
    CokeSeparate {
        separated: Box<chemifacta_core::high_pressure::coke_oven::Separated>,
        exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl HighPressureEvaluation {
    /// Elements leaving the bench (negative amounts).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Analysis { drained_mol, .. } => drained_mol.clone(),
            Self::CoalGenerator { exchange_mol, .. }
            | Self::CoalScrub { exchange_mol, .. }
            | Self::AirLiquefied { exchange_mol, .. }
            | Self::AirPlant { exchange_mol, .. }
            | Self::CokeWaterWash { exchange_mol, .. }
            | Self::CokeSeparate { exchange_mol, .. } => exchange_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

/// Time an HP1b operation needs, s (RT1). `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::HpWashGas { .. } => Some(t.wash_s),
        Operation::HpDeoxidizeGas { .. } => Some(t.deoxidize_s),
        Operation::HpBurnHydrogen { .. } => Some(t.burn_s),
        Operation::HpMixGases { .. } => Some(t.mix_s),
        Operation::HpDryGas { .. } => Some(t.dry_s),
        Operation::HpCompressGas { gas_mol, .. } => {
            checked(*gas_mol).map(|n| t.compress_setup_s + n * t.compress_s_per_mol)
        }
        Operation::HpRunSynthesisTube { duration_s, .. } => {
            checked(*duration_s).map(|d| t.synthesis_setup_s + d)
        }
        Operation::Blank { of } => crate::blank::blank_seconds(of),
        Operation::HpTitrateAmmonia { .. } => Some(t.titrate_ammonia_s),
        Operation::HpMeasureGasWater { .. } => Some(t.moisture_s),
        Operation::HpAnalyseGas { .. } => Some(t.gas_analysis_s),
        Operation::HpWeighLot { .. } => Some(t.weigh_liquid_s),
        Operation::HpObserve { .. } => Some(t.observe_s),
        Operation::CoalRunGenerator { .. }
        | Operation::CoalShiftGas { .. }
        | Operation::CoalScrubGas { .. }
        | Operation::CoalCopperWash { .. }
        | Operation::CoalRegenerateLiquor { .. }
        | Operation::CoalAnalyseGas { .. }
        | Operation::CoalMeasureCarbonMonoxide { .. } => crate::coal_gas::operation_seconds(op),
        Operation::AirLiquefy { .. }
        | Operation::AirBoilOff { .. }
        | Operation::AirRunPlant { .. } => crate::air_separation::operation_seconds(op),
        Operation::CokeWaterWash { .. }
        | Operation::CokeAmmoniaWash { .. }
        | Operation::CokeSeparate { .. } => crate::coke_oven::operation_seconds(op),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let mut text = HP1B_SOURCE.to_owned();
    if let Ok(ledger) = chemifacta_core::ledger::Ledger::builtin() {
        // The gas data of the ledger (hp1b and the B2131 gases).
        for p in ledger.properties().filter(|p| {
            p.id.starts_with("nasa.")
                || p.id.starts_with("ict3.")
                || p.id.starts_with("nbs")
                || p.id.starts_with("ict1.")
                || ["ammonia", "hydrogen", "nitrogen", "oxygen", "steam"]
                    .iter()
                    .any(|g| p.id.starts_with(&format!("usgs.{g}.")))
        }) {
            text.push_str(&format!("{}{:?}", p.id, p.values));
        }
    }
    let hash = text.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("HP1b-data-fnv1a64:{hash:016x}")
}

/// The bench's refusal of a core step, as `hp:<code>` (the screen words the
/// code).
pub(crate) fn hp(e: HpError) -> LabError {
    match e {
        HpError::Refused(r) => LabError::Invalid(format!("hp:{}", r.code())),
        HpError::Data(m) | HpError::Balance(m) => LabError::Chemistry(m),
    }
}

pub(crate) fn refuse(r: Refusal) -> LabError {
    hp(HpError::Refused(r))
}

/// A bench refusal beyond the core's.
pub(crate) fn bench_refusal(code: &str) -> LabError {
    LabError::Invalid(format!("hp:{code}"))
}

/// The refusal code of a bench error, if it is one.
pub fn refusal_code(error: &LabError) -> Option<String> {
    match error {
        LabError::Invalid(m) => m.strip_prefix("hp:").map(str::to_owned),
        _ => None,
    }
}

fn chemical(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

pub(crate) fn water_lot(mol: f64) -> Lot {
    Lot::new(
        "species.legacy_001",
        "",
        vec![chemical("species.legacy_001", "H2O", "l", mol)],
    )
}

pub(crate) fn pure_solid(
    record: &str,
    formula: &str,
    kg: f64,
    e: &ElementTable,
) -> Result<Lot, LabError> {
    let mol = kg / molar_mass_kg(formula, e).map_err(hp)?;
    Ok(Lot::new(
        record,
        "",
        vec![chemical(record, formula, "s", mol)],
    ))
}

fn fused_catalyst_lot(kg: f64, e: &ElementTable) -> Result<Lot, LabError> {
    let c = &params().map_err(hp)?.catalyst;
    let mut components = Vec::new();
    for (record, formula, share) in [
        ("substance.iron", "Fe", c.fused_iron_fraction),
        ("substance.potassium_oxide", "K2O", c.fused_potash_fraction),
        ("substance.alumina", "Al2O3", c.fused_alumina_fraction),
    ] {
        components.push(chemical(
            record,
            formula,
            "s",
            kg * share / molar_mass_kg(formula, e).map_err(hp)?,
        ));
    }
    Ok(Lot::new("material.fused_iron_catalyst", "", components))
}

/// The high-pressure bench: gas holders of electrolytic hydrogen and air,
/// water, the drying agents, the two catalysts and the instruments.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = ElementTable::builtin().map_err(|e| LabError::Chemistry(e.to_string()))?;
    let p = params().map_err(hp)?;
    let b = p.bench;
    let mut bench = Bench::default();
    bench.pressure_gases.insert(
        ELECTROLYTIC_HYDROGEN.into(),
        purification::electrolytic_hydrogen(
            b.electrolytic_hydrogen_mol,
            p.purification.collection_air_leak_fraction,
            b.collection_k,
        )
        .map_err(hp)?,
    );
    bench.pressure_gases.insert(
        AIR.into(),
        purification::air(b.air_mol, bench.ambient_temperature_k).map_err(hp)?,
    );
    let water_mol = b.water_kg / molar_mass_kg("H2O", &e).map_err(hp)?;
    for (id, lot) in [
        (WATER, water_lot(water_mol)),
        (
            QUICKLIME,
            pure_solid("species.legacy_024", "CaO", b.quicklime_kg, &e)?,
        ),
        (
            CAUSTIC_SODA,
            pure_solid("substance.sodium_hydroxide", "NaOH", b.caustic_soda_kg, &e)?,
        ),
        (FUSED_CATALYST, fused_catalyst_lot(b.fused_catalyst_kg, &e)?),
        (REDUCED_IRON_CATALYST, {
            let mut lot = pure_solid("substance.iron", "Fe", b.unpromoted_catalyst_kg, &e)?;
            lot.material = "material.reduced_iron_catalyst".into();
            lot
        }),
    ] {
        bench.lots.insert(id.into(), lot);
    }
    let i = p.instruments;
    let instrument = |kind, resolution, half_width| Instrument {
        kind,
        resolution,
        random_half_width: half_width,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    };
    for (id, spec) in [
        (BALANCE, instrument(InstrumentKind::Balance, 1e-5, 1e-5)),
        (
            ANALYTICAL_BALANCE,
            instrument(
                InstrumentKind::Balance,
                i.analytical_balance_resolution_kg,
                i.analytical_balance_half_width_kg,
            ),
        ),
        (
            THERMOMETER,
            instrument(InstrumentKind::Thermometer, 0.1, 0.3),
        ),
        (
            GAS_METER,
            instrument(
                InstrumentKind::Volume,
                i.gas_meter_resolution_m3,
                i.gas_meter_half_width_m3,
            ),
        ),
        (
            BURETTE,
            instrument(
                InstrumentKind::Volume,
                i.burette_resolution_m3,
                i.burette_half_width_m3,
            ),
        ),
        (
            ELECTRICITY_METER,
            instrument(
                InstrumentKind::ElectricityMeter,
                i.electricity_meter_resolution_kwh,
                i.electricity_meter_half_width_kwh,
            ),
        ),
        (
            STEAM_METER,
            instrument(
                InstrumentKind::SteamMeter,
                i.steam_meter_resolution_kg,
                i.steam_meter_half_width_kg,
            ),
        ),
    ] {
        bench.instruments.insert(id.into(), spec);
    }
    Ok(bench)
}

/// The HP1b laboratory.
pub fn high_pressure_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_high_pressure(standard_bench()?, seed)
}

pub(crate) fn empty(b: &Bench, id: &str) -> Result<(), LabError> {
    if id.is_empty()
        || b.lots.contains_key(id)
        || b.vessels.contains_key(id)
        || b.pressure_gases.contains_key(id)
    {
        return Err(bench_refusal("occupied"));
    }
    Ok(())
}

pub(crate) fn distinct(ids: &[&str]) -> Result<(), LabError> {
    for (i, a) in ids.iter().enumerate() {
        if ids[i + 1..].contains(a) {
            return Err(bench_refusal("occupied"));
        }
    }
    Ok(())
}

pub(crate) fn gas_in<'a>(b: &'a Bench, id: &str) -> Result<&'a GasCharge, LabError> {
    b.pressure_gases
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))
}

/// Takes `mol` of a holder's gas (all of it within rounding).
pub(crate) fn take_gas(b: &mut Bench, id: &str, mol: f64) -> Result<GasCharge, LabError> {
    let source = gas_in(b, id)?.clone();
    let total = source.amounts.total();
    if !(mol.is_finite() && mol > 0.0) {
        return Err(refuse(Refusal::Input));
    }
    if mol > total * (1.0 + 1e-9) {
        return Err(bench_refusal("short"));
    }
    if (mol - total).abs() <= total * 1e-9 {
        b.pressure_gases.remove(id);
        return Ok(source);
    }
    let (taken, rest) = source.split(mol / total).map_err(hp)?;
    b.pressure_gases.insert(id.into(), rest);
    Ok(taken)
}

pub(crate) fn lot_in<'a>(b: &'a Bench, id: &str) -> Result<&'a Lot, LabError> {
    b.lots
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))
}

/// Moles of the only component `formula` of a stock lot.
fn pure_mol(b: &Bench, id: &str, formula: &str) -> Result<f64, LabError> {
    match lot_in(b, id)?.components.as_slice() {
        [
            Component::Chemical {
                formula: f, mol, ..
            },
        ] if f == formula => Ok(*mol),
        _ => Err(bench_refusal("wrong_stock")),
    }
}

/// Takes `mol` from a one-component stock.
pub(crate) fn take_pure(b: &mut Bench, id: &str, formula: &str, mol: f64) -> Result<(), LabError> {
    let available = pure_mol(b, id, formula)?;
    if !(mol.is_finite() && mol > 0.0) {
        return Err(refuse(Refusal::Input));
    }
    if mol > available * (1.0 + 1e-9) {
        return Err(bench_refusal("short"));
    }
    if mol >= available * (1.0 - 1e-12) {
        b.lots.remove(id);
        return Ok(());
    }
    let lot = lot_in(b, id)?;
    let (_, rest) = lot
        .split(mol / available)
        .map_err(|e| LabError::Chemistry(e.to_string()))?;
    b.lots.insert(id.into(), rest);
    Ok(())
}

pub(crate) fn store_gas(b: &mut Bench, id: &str, gas: GasCharge) -> Result<(), LabError> {
    empty(b, id)?;
    if gas.amounts.total() > params().map_err(hp)?.bench.maximum_gas_mol {
        return Err(bench_refusal("holder_full"));
    }
    b.pressure_gases.insert(id.into(), gas);
    Ok(())
}

pub(crate) fn volume_at(mol: f64, t: f64, pressure: f64) -> f64 {
    mol * GAS_CONSTANT * t / pressure
}

pub(crate) fn water_vapour_pa(t: f64) -> Result<f64, LabError> {
    chemifacta_core::electro::water_saturation_pressure_pa(t)
        .map_err(|e| LabError::Invalid(e.to_string()))
}

pub(crate) fn latest<'a>(r: &'a StepResult, vessel: &str) -> Option<&'a Measurement> {
    r.measurements.iter().rfind(|m| m.vessel == vessel)
}

fn observation(r: &mut StepResult, vessel: &str, seen: HighPressureObservation) {
    r.observations.push(Observation {
        vessel: vessel.into(),
        kind: ObservationKind::HighPressure(seen),
    });
}

impl Lab {
    /// HP1b: the high-pressure gas and synthesis bench.
    pub fn new_high_pressure(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.high_pressure_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-12-high-pressure".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    pub(crate) fn report_hp(&self, r: &mut StepResult, e: HighPressureEvaluation) {
        r.warnings.push(Warning::HighPressure(Box::new(e)));
    }

    /// Runs an HP1b operation (`apply` sends them here).
    pub(crate) fn apply_high_pressure(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.high_pressure_mode {
            return Err(LabError::Invalid(
                "use Lab::new_high_pressure for the high-pressure bench".into(),
            ));
        }
        let duration_s = operation_seconds(op).ok_or_else(|| refuse(Refusal::Input))?;
        let e = &self.chemistry.elements;
        let water_kg = molar_mass_kg("H2O", e).map_err(hp)?;
        match op {
            Operation::HpWashGas {
                gas,
                gas_mol,
                water,
                water_kg: charge_kg,
                water_temperature_k,
                into,
                water_into,
            } => {
                distinct(&[gas, water, into, water_into])?;
                let feed = take_gas(b, gas, *gas_mol)?;
                let charge = charge_kg / water_kg;
                take_pure(b, water, "H2O", charge)?;
                let washed = purification::wash(&feed, charge, *water_temperature_k).map_err(hp)?;
                empty(b, water_into)?;
                b.lots
                    .insert(water_into.clone(), water_lot(washed.water_out_mol));
                store_gas(b, into, washed.gas.clone())?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    washed.water_out_k,
                    Unit::Kelvin,
                    water_into,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    washed.water_out_mol * water_kg,
                    Unit::Kilogram,
                    water_into,
                    BALANCE,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::Wash {
                        washed: Box::new(washed),
                        duration_s,
                    },
                );
            }
            Operation::HpDeoxidizeGas {
                gas,
                gas_mol,
                bed_temperature_k,
                into,
                water_into,
            } => {
                distinct(&[gas, into, water_into])?;
                let feed = take_gas(b, gas, *gas_mol)?;
                let done = purification::deoxidize(&feed, *bed_temperature_k).map_err(hp)?;
                // The gas cools to the room in the holder; water above
                // saturation there condenses.
                let mut kept = done.gas.clone();
                kept.temperature_k = b.ambient_temperature_k;
                let held = purification::saturated_water_mol(
                    kept.amounts.total() - kept.amounts.water,
                    kept.temperature_k,
                    kept.pressure_pa,
                )
                .map_err(hp)?;
                let condensed_mol = (kept.amounts.water - held).max(0.0);
                kept.amounts.water -= condensed_mol;
                if condensed_mol > 0.0 {
                    empty(b, water_into)?;
                    b.lots.insert(water_into.clone(), water_lot(condensed_mol));
                }
                store_gas(b, into, kept)?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    *bed_temperature_k,
                    Unit::Kelvin,
                    into,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    condensed_mol * water_kg,
                    Unit::Kilogram,
                    water_into,
                    BALANCE,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::Deoxidize {
                        deoxidized: Box::new(done),
                        condensed_mol,
                        duration_s,
                    },
                );
            }
            Operation::HpBurnHydrogen {
                hydrogen,
                hydrogen_mol,
                air,
                air_mol,
                cooling_temperature_k,
                into,
                water_into,
            } => {
                distinct(&[hydrogen, air, into, water_into])?;
                let h = take_gas(b, hydrogen, *hydrogen_mol)?;
                let a = take_gas(b, air, *air_mol)?;
                let burnt =
                    purification::burn_hydrogen(&h, &a, *cooling_temperature_k).map_err(hp)?;
                if burnt.liquid_water_mol > 0.0 {
                    empty(b, water_into)?;
                    b.lots
                        .insert(water_into.clone(), water_lot(burnt.liquid_water_mol));
                }
                store_gas(b, into, burnt.gas.clone())?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    burnt.liquid_water_mol * water_kg,
                    Unit::Kilogram,
                    water_into,
                    BALANCE,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::Burn {
                        burnt: Box::new(burnt),
                        duration_s,
                    },
                );
            }
            Operation::HpMixGases {
                first,
                first_mol,
                second,
                second_mol,
                into,
            } => {
                distinct(&[first, second, into])?;
                let x = take_gas(b, first, *first_mol)?;
                let y = take_gas(b, second, *second_mol)?;
                let mixed = purification::mix(&x, &y).map_err(hp)?;
                store_gas(b, into, mixed.clone())?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    mixed.temperature_k,
                    Unit::Kelvin,
                    into,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::Mix {
                        gas: mixed,
                        duration_s,
                    },
                );
            }
            Operation::HpDryGas {
                gas,
                gas_mol,
                agent,
                stock,
                agent_kg,
                into,
                spent_into,
            } => {
                distinct(&[gas, stock, into, spent_into])?;
                let feed = take_gas(b, gas, *gas_mol)?;
                let (_, formula) = agent.record();
                let agent_mol = agent_kg / molar_mass_kg(formula, e).map_err(hp)?;
                take_pure(b, stock, formula, agent_mol)?;
                let dried = purification::dry(&feed, *agent, agent_mol).map_err(hp)?;
                let spent = dried.spent.lot(*agent);
                let spent_kg = spent
                    .mass_kg(e)
                    .map_err(|e| LabError::Chemistry(e.to_string()))?;
                empty(b, spent_into)?;
                b.lots.insert(spent_into.clone(), spent);
                store_gas(b, into, dried.gas.clone())?;
                self.advance(b, duration_s)?;
                reading(b, *agent_kg, Unit::Kilogram, stock, BALANCE, r, rng)?;
                reading(b, spent_kg, Unit::Kilogram, spent_into, BALANCE, r, rng)?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::Dry {
                        agent: *agent,
                        spent: dried.spent,
                        water_taken_mol: dried.water_taken_mol,
                        carbon_dioxide_taken_mol: dried.carbon_dioxide_taken_mol,
                        duration_s,
                    },
                );
            }
            Operation::HpCompressGas {
                gas,
                gas_mol,
                outlet_pressure_pa,
                stages,
                cooling_temperature_k,
                drive,
                into,
                water_into,
            } => {
                distinct(&[gas, into, water_into])?;
                if *outlet_pressure_pa
                    > params().map_err(hp)?.bench.maximum_rig_pressure_pa * (1.0 + 1e-9)
                {
                    return Err(bench_refusal("rig_pressure"));
                }
                let feed = take_gas(b, gas, *gas_mol)?;
                let compressed = compression::compress(
                    &feed,
                    &CompressionSettings {
                        outlet_pa: *outlet_pressure_pa,
                        stages: *stages,
                        cooling_k: *cooling_temperature_k,
                    },
                )
                .map_err(hp)?;
                let energy =
                    compression::drive_energy(compressed.indicated_j, *drive).map_err(hp)?;
                if compressed.drain_water_mol > 0.0 {
                    empty(b, water_into)?;
                    b.lots
                        .insert(water_into.clone(), water_lot(compressed.drain_water_mol));
                }
                store_gas(b, into, compressed.gas.clone())?;
                self.advance(b, duration_s)?;
                // The hottest delivery, and what drained from the coolers.
                let hottest = compressed
                    .stages
                    .iter()
                    .map(|s| s.discharge_k)
                    .fold(0.0, f64::max);
                reading(b, hottest, Unit::Kelvin, COMPRESSOR, THERMOMETER, r, rng)?;
                // The drive's meter: the motor's electricity or the
                // engine's steam over the work.
                match drive {
                    Drive::Electric => reading(
                        b,
                        energy.electric_j / 3.6e6,
                        Unit::KilowattHour,
                        COMPRESSOR,
                        ELECTRICITY_METER,
                        r,
                        rng,
                    )?,
                    Drive::Steam => reading(
                        b,
                        energy.steam_kg,
                        Unit::Kilogram,
                        COMPRESSOR,
                        STEAM_METER,
                        r,
                        rng,
                    )?,
                }
                reading(
                    b,
                    compressed.drain_water_mol * water_kg,
                    Unit::Kilogram,
                    COOLER_DRAIN,
                    BALANCE,
                    r,
                    rng,
                )?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::Compress {
                        compressed: Box::new(compressed),
                        drive: *drive,
                        energy,
                        duration_s,
                    },
                );
            }
            Operation::HpRunSynthesisTube {
                gas,
                catalyst,
                catalyst_kg,
                bed_temperature_k,
                space_velocity_per_h,
                duration_s: run_s,
                condenser_temperature_k,
                liquid_into,
                off_gas_into,
            } => {
                distinct(&[gas, catalyst, liquid_into, off_gas_into])?;
                self.synthesis_run(
                    b,
                    gas,
                    catalyst,
                    *catalyst_kg,
                    *bed_temperature_k,
                    *space_velocity_per_h,
                    *run_s,
                    *condenser_temperature_k,
                    liquid_into,
                    off_gas_into,
                    duration_s,
                    r,
                    rng,
                )?;
            }
            Operation::HpTitrateAmmonia {
                gas,
                sample_m3,
                acid_m3,
            } => self.titrate_ammonia(b, gas, *sample_m3, *acid_m3, duration_s, r, rng)?,
            Operation::HpMeasureGasWater { gas, sample_m3 } => {
                self.measure_gas_water(b, gas, *sample_m3, duration_s, r, rng)?
            }
            Operation::HpAnalyseGas { gas } => self.hempel_analysis(b, gas, duration_s, r, rng)?,
            Operation::HpWeighLot { lot } => {
                let mass_kg = lot_in(b, lot)?
                    .mass_kg(e)
                    .map_err(|e| LabError::Chemistry(e.to_string()))?;
                self.advance(b, duration_s)?;
                reading(b, mass_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
                self.report_hp(
                    r,
                    HighPressureEvaluation::Weigh {
                        mass_kg,
                        duration_s,
                    },
                );
            }
            Operation::HpObserve { target } => {
                let seen = if let Some(gas) = b.pressure_gases.get(target) {
                    HighPressureObservation::Gas {
                        smells_of_ammonia: gas.amounts.fraction(Gas::Ammonia) > 5e-5,
                    }
                } else {
                    let lot = lot_in(b, target)?;
                    let has = |formula: &str, phase: &str| {
                        lot.components.iter().any(|c| matches!(c, Component::Chemical { formula: f, phase: p, mol, .. } if f == formula && p == phase && *mol > 0.0))
                    };
                    if has("NH3", "l") {
                        HighPressureObservation::Liquid { boils_off: true }
                    } else if lot.material == coal_gas::LIQUOR_RECORD {
                        // HP1f: the copper liquor.
                        HighPressureObservation::Liquid { boils_off: false }
                    } else if lot.material == "species.legacy_001" {
                        HighPressureObservation::DrainWater
                    } else {
                        HighPressureObservation::Solid
                    }
                };
                self.advance(b, duration_s)?;
                observation(r, target, seen);
                self.report_hp(r, HighPressureEvaluation::Observe { duration_s });
            }
            _ => return Err(refuse(Refusal::Input)),
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn synthesis_run(
        &self,
        b: &mut Bench,
        gas: &str,
        catalyst: &str,
        catalyst_kg: f64,
        bed_k: f64,
        space_velocity: f64,
        run_s: f64,
        cold_k: f64,
        liquid_into: &str,
        off_gas_into: &str,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let e = &self.chemistry.elements;
        let p = params().map_err(hp)?;
        if !(run_s.is_finite() && run_s > 0.0) {
            return Err(refuse(Refusal::Input));
        }
        let bed_lot = lot_in(b, catalyst)?;
        let kind = match bed_lot.material.as_str() {
            "material.fused_iron_catalyst" => CatalystKind::FusedIron,
            "material.reduced_iron_catalyst" => CatalystKind::ReducedIron,
            _ => return Err(bench_refusal("not_catalyst")),
        };
        let held = bed_lot
            .mass_kg(e)
            .map_err(|e| LabError::Chemistry(e.to_string()))?;
        if !(catalyst_kg.is_finite() && catalyst_kg > 0.0) {
            return Err(refuse(Refusal::Input));
        }
        if catalyst_kg > held * (1.0 + 1e-9) || catalyst_kg > p.bench.maximum_catalyst_kg {
            return Err(bench_refusal("catalyst_amount"));
        }
        let volume = catalyst_kg / p.catalyst.bulk_density_kg_per_m3;
        // The flow meter is set in space velocity: the gas drawn from the
        // cylinder over the run.
        let drawn_mol = space_velocity * volume * run_s / 3600.0 / STP_MOLAR_VOLUME_M3;
        let source_pressure = gas_in(b, gas)?.pressure_pa;
        if source_pressure > p.bench.maximum_rig_pressure_pa * (1.0 + 1e-9) {
            return Err(bench_refusal("rig_pressure"));
        }
        let feed = take_gas(b, gas, drawn_mol)?;
        let converted = synthesis::convert(
            &feed.amounts,
            feed.pressure_pa,
            &ConverterSettings {
                bed_k,
                catalyst: kind,
                space_velocity_per_h: space_velocity,
            },
        )
        .map_err(hp)?;
        let hot = GasCharge::new(converted.outlet, feed.pressure_pa, bed_k).map_err(hp)?;
        let furnace = eos::enthalpy(&converted.outlet, bed_k, feed.pressure_pa).map_err(hp)?
            - eos::enthalpy(&feed.amounts, feed.temperature_k, feed.pressure_pa).map_err(hp)?;
        let condensed = separation::condense(&hot, cold_k, BENCH_COOLING_WATER_K).map_err(hp)?;
        // The receiver is held closed under pressure.
        let liquid_mol = condensed.liquid_ammonia_mol + condensed.liquid_water_mol;
        if liquid_mol > 0.0 {
            empty(b, liquid_into)?;
            let mut components = Vec::new();
            if condensed.liquid_ammonia_mol > 0.0 {
                components.push(chemical(
                    "species.legacy_032",
                    "NH3",
                    "l",
                    condensed.liquid_ammonia_mol,
                ));
            }
            if condensed.liquid_water_mol > 0.0 {
                components.push(chemical(
                    "species.legacy_001",
                    "H2O",
                    "l",
                    condensed.liquid_water_mol,
                ));
            }
            b.lots.insert(
                liquid_into.into(),
                Lot::new("species.legacy_032", "", components),
            );
        }
        // The rest is let down into a holder at 1 atm and room temperature.
        let off = GasCharge::new(condensed.vapour.amounts, ATM_PA, b.ambient_temperature_k)
            .map_err(hp)?;
        let off_volume = volume_at(off.amounts.total(), off.temperature_k, ATM_PA);
        store_gas(b, off_gas_into, off)?;
        self.advance(b, duration_s)?;
        reading(b, bed_k, Unit::Kelvin, TUBE_BED, THERMOMETER, r, rng)?;
        let liquid_kg = if liquid_mol > 0.0 {
            lot_in(b, liquid_into)?
                .mass_kg(e)
                .map_err(|e| LabError::Chemistry(e.to_string()))?
        } else {
            0.0
        };
        reading(b, liquid_kg, Unit::Kilogram, RECEIVER, BALANCE, r, rng)?;
        reading(
            b,
            off_volume,
            Unit::CubicMetre,
            OFF_GAS_METER,
            GAS_METER,
            r,
            rng,
        )?;
        reading(
            b,
            b.ambient_temperature_k,
            Unit::Kelvin,
            OFF_GAS_METER,
            THERMOMETER,
            r,
            rng,
        )?;
        self.report_hp(
            r,
            HighPressureEvaluation::Synthesis {
                feed,
                converted: Box::new(converted),
                condensed: Box::new(condensed),
                furnace_heat_j: furnace,
                duration_s,
            },
        );
        Ok(())
    }

    /// Draws `sample_m3` of a holder's gas at 1 atm and room temperature.
    pub(crate) fn draw_sample(
        &self,
        b: &mut Bench,
        gas: &str,
        sample_m3: f64,
    ) -> Result<Gases, LabError> {
        if !(sample_m3.is_finite() && sample_m3 > 0.0 && sample_m3 <= 0.1) {
            return Err(bench_refusal("sample_measure"));
        }
        let mol = ATM_PA * sample_m3 / (GAS_CONSTANT * b.ambient_temperature_k);
        Ok(take_gas(b, gas, mol)?.amounts)
    }

    fn drained(&self, sample: &Gases) -> Result<BTreeMap<String, f64>, LabError> {
        Ok(sample
            .element_mol(&self.chemistry.elements)
            .map_err(hp)?
            .into_iter()
            .map(|(k, v)| (k, -v))
            .collect())
    }

    pub(crate) fn analysis_done(
        &self,
        r: &mut StepResult,
        sample: Gases,
        duration_s: f64,
    ) -> Result<(), LabError> {
        let drained_mol = self.drained(&sample)?;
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

    #[allow(clippy::too_many_arguments)]
    fn titrate_ammonia(
        &self,
        b: &mut Bench,
        gas: &str,
        sample_m3: f64,
        acid_m3: f64,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !(acid_m3.is_finite() && acid_m3 > 0.0 && acid_m3 <= 0.001) {
            return Err(bench_refusal("acid_measure"));
        }
        let sample = self.draw_sample(b, gas, sample_m3)?;
        let acid_equivalents = 2.0 * ACID_MOL_PER_M3 * acid_m3;
        let left = acid_equivalents - sample.ammonia;
        if left < 0.0 {
            return Err(bench_refusal("acid_short"));
        }
        let alkali_m3 = left / ALKALI_MOL_PER_M3;
        // The rest bubbles through the acid and is metered over water.
        let t = b.ambient_temperature_k;
        let residue = sample.total() - sample.ammonia - sample.water;
        let residue_m3 = volume_at(residue, t, ATM_PA - water_vapour_pa(t)?);
        self.advance(b, duration_s)?;
        reading(b, acid_m3, Unit::CubicMetre, ACID_CHARGE, BURETTE, r, rng)?;
        reading(
            b,
            alkali_m3,
            Unit::CubicMetre,
            ALKALI_BURETTE,
            BURETTE,
            r,
            rng,
        )?;
        reading(
            b,
            residue_m3,
            Unit::CubicMetre,
            RESIDUE_METER,
            GAS_METER,
            r,
            rng,
        )?;
        reading(b, t, Unit::Kelvin, RESIDUE_METER, THERMOMETER, r, rng)?;
        let values: Option<Vec<Measurement>> = [
            latest(r, ACID_CHARGE),
            latest(r, ALKALI_BURETTE),
            r.measurements
                .iter()
                .find(|m| m.vessel == RESIDUE_METER && m.instrument == GAS_METER),
            r.measurements
                .iter()
                .find(|m| m.vessel == RESIDUE_METER && m.instrument == THERMOMETER),
        ]
        .into_iter()
        .map(|m| m.cloned())
        .collect();
        if let Some(m) = values {
            let at = |va: f64, vb: f64, vg: f64, tg: f64| -> Result<f64, LabError> {
                let ammonia = (2.0 * ACID_MOL_PER_M3 * va - ALKALI_MOL_PER_M3 * vb).max(0.0);
                let other = (ATM_PA - water_vapour_pa(tg)?) * vg / (GAS_CONSTANT * tg);
                Ok(if ammonia + other > 0.0 {
                    ammonia / (ammonia + other)
                } else {
                    0.0
                })
            };
            let v = [m[0].value, m[1].value, m[2].value, m[3].value];
            let y = at(v[0], v[1], v[2], v[3])?;
            let mut parts = Vec::new();
            for (i, step) in [1e-8, 1e-8, 1e-6, 0.05].into_iter().enumerate() {
                let mut w = v;
                w[i] += step;
                parts.push((&m[i], (at(w[0], w[1], w[2], w[3])? - y) / step));
            }
            let time = b.elapsed_s;
            derived(r, gas, AMMONIA_FRACTION, (y, Unit::Fraction), &parts, time);
        }
        self.analysis_done(r, sample, duration_s)
    }

    fn high_pressure(&self) -> Result<(), LabError> {
        if self.high_pressure_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_high_pressure for the high-pressure bench".into(),
            ))
        }
    }

    /// NOTE2d: the blank of the ammonia titration (an empty receiver): the
    /// acid charged and all of it titrated back, worked as the share a gas
    /// sample of `sample_m3` would then show.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn blank_ammonia(
        &self,
        b: &mut Bench,
        sample_m3: f64,
        acid_m3: f64,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.high_pressure()?;
        crate::blank::positive(sample_m3)?;
        if !(acid_m3.is_finite() && acid_m3 > 0.0 && acid_m3 <= 0.001) {
            return Err(bench_refusal("acid_measure"));
        }
        let n = ATM_PA * sample_m3 / (GAS_CONSTANT * b.ambient_temperature_k);
        self.advance(b, seconds)?;
        reading(b, acid_m3, Unit::CubicMetre, ACID_CHARGE, BURETTE, r, rng)?;
        let alkali_m3 = 2.0 * ACID_MOL_PER_M3 * acid_m3 / ALKALI_MOL_PER_M3;
        reading(
            b,
            alkali_m3,
            Unit::CubicMetre,
            ALKALI_BURETTE,
            BURETTE,
            r,
            rng,
        )?;
        let (Some(a), Some(back)) = (
            latest(r, ACID_CHARGE).cloned(),
            latest(r, ALKALI_BURETTE).cloned(),
        ) else {
            return Ok(());
        };
        let (per_acid, per_alkali) = (2.0 * ACID_MOL_PER_M3 / n, -ALKALI_MOL_PER_M3 / n);
        derived(
            r,
            crate::blank::BLANK_PLACE,
            AMMONIA_FRACTION,
            (per_acid * a.value + per_alkali * back.value, Unit::Fraction),
            &[(&a, per_acid), (&back, per_alkali)],
            b.elapsed_s,
        );
        Ok(())
    }

    /// NOTE2d: the blank of the water measurement: the drying tube weighed
    /// before and after with no gas.
    pub(crate) fn blank_gas_water(
        &self,
        b: &mut Bench,
        sample_m3: f64,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.high_pressure()?;
        crate::blank::positive(sample_m3)?;
        let molar = molar_mass_kg("H2O", &self.chemistry.elements).map_err(hp)?;
        let n = ATM_PA * sample_m3 / (GAS_CONSTANT * b.ambient_temperature_k);
        self.advance(b, seconds)?;
        for place in [DRYING_TUBE_BEFORE, DRYING_TUBE_AFTER] {
            reading(
                b,
                DRYING_TUBE_KG,
                Unit::Kilogram,
                place,
                ANALYTICAL_BALANCE,
                r,
                rng,
            )?;
        }
        let (Some(before), Some(after)) = (
            latest(r, DRYING_TUBE_BEFORE).cloned(),
            latest(r, DRYING_TUBE_AFTER).cloned(),
        ) else {
            return Ok(());
        };
        let per = 1.0 / (molar * n);
        derived(
            r,
            crate::blank::BLANK_PLACE,
            WATER_FRACTION,
            ((after.value - before.value) * per, Unit::Fraction),
            &[(&after, per), (&before, -per)],
            b.elapsed_s,
        );
        Ok(())
    }

    /// NOTE2d: the blank of the Hempel analysis: the burette through the
    /// absorptions and the combustion with no gas, and the shares of the
    /// analysis' own 100 mL.
    pub(crate) fn blank_hempel(
        &self,
        b: &mut Bench,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.high_pressure()?;
        self.advance(b, seconds)?;
        let places = [
            HEMPEL_SAMPLE,
            HEMPEL_AFTER_ALKALI,
            HEMPEL_AFTER_PYROGALLOL,
            HEMPEL_AFTER_COMBUSTION,
        ];
        for place in places {
            reading(b, 0.0, Unit::CubicMetre, place, BURETTE, r, rng)?;
        }
        let read: Option<Vec<Measurement>> = places.iter().map(|p| latest(r, p).cloned()).collect();
        let Some(m) = read else {
            return Ok(());
        };
        let per = 1.0 / HEMPEL_M3;
        for (name, from, less) in [
            (CARBON_DIOXIDE_FRACTION, 0, Some(1)),
            (OXYGEN_FRACTION, 1, Some(2)),
            (HYDROGEN_FRACTION, 2, Some(3)),
            (RESIDUE_FRACTION, 3, None),
        ] {
            let mut parts = vec![(&m[from], per)];
            let mut value = m[from].value * per;
            if let Some(less) = less {
                parts.push((&m[less], -per));
                value -= m[less].value * per;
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

    fn measure_gas_water(
        &self,
        b: &mut Bench,
        gas: &str,
        sample_m3: f64,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if gas_in(b, gas)?.amounts.fraction(Gas::Ammonia) > MOISTURE_AMMONIA_LIMIT {
            return Err(bench_refusal("ammonia_in_sample"));
        }
        let sample = self.draw_sample(b, gas, sample_m3)?;
        let molar = molar_mass_kg("H2O", &self.chemistry.elements).map_err(hp)?;
        let gain = sample.water * molar;
        let t = b.ambient_temperature_k;
        let dry_m3 = volume_at(sample.total() - sample.water, t, ATM_PA);
        self.advance(b, duration_s)?;
        reading(
            b,
            DRYING_TUBE_KG,
            Unit::Kilogram,
            DRYING_TUBE_BEFORE,
            ANALYTICAL_BALANCE,
            r,
            rng,
        )?;
        reading(
            b,
            DRYING_TUBE_KG + gain,
            Unit::Kilogram,
            DRYING_TUBE_AFTER,
            ANALYTICAL_BALANCE,
            r,
            rng,
        )?;
        reading(b, dry_m3, Unit::CubicMetre, SAMPLE_METER, GAS_METER, r, rng)?;
        reading(b, t, Unit::Kelvin, SAMPLE_METER, THERMOMETER, r, rng)?;
        let values: Option<Vec<Measurement>> = [
            latest(r, DRYING_TUBE_BEFORE),
            latest(r, DRYING_TUBE_AFTER),
            r.measurements
                .iter()
                .find(|m| m.vessel == SAMPLE_METER && m.instrument == GAS_METER),
            r.measurements
                .iter()
                .find(|m| m.vessel == SAMPLE_METER && m.instrument == THERMOMETER),
        ]
        .into_iter()
        .map(|m| m.cloned())
        .collect();
        if let Some(m) = values {
            let at = |m0: f64, m1: f64, v: f64, tg: f64| {
                let water = (m1 - m0).max(0.0) / molar;
                water / (water + ATM_PA * v / (GAS_CONSTANT * tg))
            };
            let v = [m[0].value, m[1].value, m[2].value, m[3].value];
            let y = at(v[0], v[1], v[2], v[3]);
            let mut parts = Vec::new();
            for (i, step) in [1e-9, 1e-9, 1e-6, 0.05].into_iter().enumerate() {
                let mut w = v;
                w[i] += step;
                parts.push((&m[i], (at(w[0], w[1], w[2], w[3]) - y) / step));
            }
            let time = b.elapsed_s;
            derived(r, gas, WATER_FRACTION, (y, Unit::Fraction), &parts, time);
        }
        self.analysis_done(r, sample, duration_s)
    }

    fn hempel_analysis(
        &self,
        b: &mut Bench,
        gas: &str,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if gas_in(b, gas)?.amounts.fraction(Gas::Ammonia) > MOISTURE_AMMONIA_LIMIT {
            return Err(bench_refusal("ammonia_in_sample"));
        }
        let sample = self.draw_sample(b, gas, HEMPEL_M3)?;
        // Volumes over water, saturated throughout: shares are of the dry
        // gas.
        let dry = sample.total() - sample.water;
        if dry <= 0.0 {
            return Err(refuse(Refusal::NoGas));
        }
        let share = |n: f64| n / dry;
        let v0 = HEMPEL_M3;
        let v1 = v0 * (1.0 - share(sample.carbon_dioxide));
        let v2 = v1 - v0 * share(sample.oxygen);
        let v3 = v2 - v0 * share(sample.hydrogen);
        self.advance(b, duration_s)?;
        let places = [
            HEMPEL_SAMPLE,
            HEMPEL_AFTER_ALKALI,
            HEMPEL_AFTER_PYROGALLOL,
            HEMPEL_AFTER_COMBUSTION,
        ];
        for (place, volume) in places.into_iter().zip([v0, v1, v2, v3]) {
            reading(b, volume.max(0.0), Unit::CubicMetre, place, BURETTE, r, rng)?;
        }
        let values: Option<Vec<Measurement>> =
            places.iter().map(|p| latest(r, p).cloned()).collect();
        if let Some(m) = values {
            let v: Vec<f64> = m.iter().map(|m| m.value).collect();
            let inv = 1.0 / v[0];
            let time = b.elapsed_s;
            // (name, value, [(reading, derivative)])
            let table = [
                (
                    CARBON_DIOXIDE_FRACTION,
                    (v[0] - v[1]) * inv,
                    vec![(0, v[1] * inv * inv), (1, -inv)],
                ),
                (
                    OXYGEN_FRACTION,
                    (v[1] - v[2]) * inv,
                    vec![(0, -(v[1] - v[2]) * inv * inv), (1, inv), (2, -inv)],
                ),
                (
                    HYDROGEN_FRACTION,
                    (v[2] - v[3]) * inv,
                    vec![(0, -(v[2] - v[3]) * inv * inv), (2, inv), (3, -inv)],
                ),
                (
                    RESIDUE_FRACTION,
                    v[3] * inv,
                    vec![(0, -v[3] * inv * inv), (3, inv)],
                ),
            ];
            for (name, value, parts) in table {
                let parts: Vec<(&Measurement, f64)> =
                    parts.into_iter().map(|(i, d)| (&m[i], d)).collect();
                derived(r, gas, name, (value, Unit::Fraction), &parts, time);
            }
        }
        self.analysis_done(r, sample, duration_s)
    }
}
