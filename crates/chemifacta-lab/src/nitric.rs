//! HP1e nitric acid bench:
//! - a glass retort for dried soda nitre and sulfuric acid, with a
//!   water-cooled condenser and receiver;
//! - ammonia and room air passed over platinum gauze (unheated, preheated or
//!   electrically heated) and cooled;
//! - wash bottles of water or weak acid, with room air if wanted, and a
//!   bottle of soda solution for what is left;
//! - acid and nitre cake titrated with caustic soda, and the strength of
//!   nitric acid from a hydrometer (ICT III densities).
//!
//! Chemistry is `chemifacta_core::nitric`; true compositions go into
//! `Warning::Nitric` (redacted by `player_view`). The player sees the
//! balance, burette, thermometer and hydrometer readings and what is seen,
//! and the values worked out from those readings only. Room air drawn in and
//! samples or gas leaving are accounted as exchange with the room. Every
//! operation advances the clock by [`operation_seconds`] (RT1). This crate
//! holds no display text. Nitric acid is an industrial material here; no
//! nitration is offered.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
    nitric::{
        GasLot, Mixture, NitricAcidSolution, NitricError, Refusal, SodaLiquor, SodaNitre, Species,
        SulfuricAcid,
        absorption::{self, SodaInput, SodaResult, TowerInput, TowerResult},
        density,
        lots::{
            self, cake_lot, liquor_lot, lot_of, nitre_lot, nitric_lot, sulfuric_lot, water_lot,
        },
        molar_mass_kg,
        oxidation::{self, OxidationInput, OxidationResult},
        params::{HP1E_SOURCE, params},
        retort::{self, RetortInput, RetortResult},
    },
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, chlor_alkali::derived, electro::reading, model::*};

/// Manifest tag of the HP1e bench (replay selects it).
pub const MODEL_TAG: &str = "HP1e-nitric-NASA-NBS500-ICT3";

// Stocks (opaque IDs; no UI strings).
pub const DRIED_SODA_NITRE: &str = "nitric-dried-soda-nitre";
pub const SULFURIC_ACID: &str = "nitric-sulfuric-acid";
pub const WATER: &str = "nitric-water";
pub const SODA_ASH: &str = "nitric-soda-ash";
pub const AMMONIA: &str = "nitric-ammonia";

// Instruments.
pub const BALANCE: &str = "nitric-balance";
pub const BURETTE: &str = "nitric-burette";
pub const HYDROMETER: &str = "nitric-hydrometer";
pub const THERMOMETER: &str = "nitric-thermometer";

// Where readings are taken.
pub const RETORT_POT: &str = "nitric-retort-pot";
pub const GAUZE: &str = "nitric-gauze";
pub const WATER_JACKET: &str = "nitric-water-jacket";
pub const SAMPLE: &str = "nitric-sample";
pub const ALKALI_BURETTE: &str = "nitric-alkali-burette";
pub const HYDROMETER_JAR: &str = "nitric-hydrometer-jar";

// Derived values (instrument names).
pub const ACID_FRACTION: &str = "nitric-acid-fraction";
pub const FREE_ACID_FRACTION: &str = "nitric-free-acid-fraction";
pub const DENSITY_FRACTION: &str = "nitric-density-fraction";

/// Lot materials of the bench.
const NITRE_MATERIAL: &str = lots::NITRE_MATERIAL;
const SULFURIC_MATERIAL: &str = lots::SULFURIC_ACID_MATERIAL;
const NITRIC_MATERIAL: &str = lots::NITRIC_ACID_MATERIAL;
const CAKE_MATERIAL: &str = lots::NITRE_CAKE_MATERIAL;
const WATER_MATERIAL: &str = lots::WATER_RECORD;
const SODA_MATERIAL: &str = "species.legacy_027";

/// [provisional] NO2 mole fraction from which the brown colour is seen.
const BROWN_FRACTION: f64 = 5.0e-4;
/// [provisional] acid stronger than this fumes in moist air.
const FUMING_FRACTION: f64 = 0.86;

/// What is seen at the bench.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NitricObservation {
    /// A gas jar: whether brown fumes of nitrogen peroxide show.
    Gas { brown: bool },
    /// Nitric acid: whether it fumes in moist air.
    Acid { fumes: bool },
    /// A solid: a stock or the retort residue.
    Solid,
    /// Another clear liquid (water, sulfuric acid, a soda liquor).
    Liquid,
}

/// Backend truth (redacted by `player_view`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NitricEvaluation {
    Retort {
        input: Box<RetortInput>,
        result: Box<RetortResult>,
        duration_s: f64,
    },
    Oxidize {
        input: OxidationInput,
        result: Box<OxidationResult>,
        /// Elements of the room air drawn in.
        drawn_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Absorb {
        result: Box<TowerResult>,
        drawn_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    SodaBottle {
        result: Box<SodaResult>,
        duration_s: f64,
    },
    /// A titration: the sample leaves the bench.
    Titration {
        fraction: f64,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Hydrometer {
        mass_fraction: f64,
        density_kg_per_m3: f64,
        duration_s: f64,
    },
    /// Gas let out into the hood.
    Vent {
        gas: Mixture,
        vented_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Weigh {
        mass_kg: f64,
        duration_s: f64,
    },
    Observe {
        duration_s: f64,
    },
    /// Acid poured into another lot.
    Pour {
        duration_s: f64,
    },
}

impl NitricEvaluation {
    /// Elements entering the bench (positive) or leaving it (negative).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Oxidize { drawn_mol, .. } | Self::Absorb { drawn_mol, .. } => drawn_mol.clone(),
            Self::Titration { drained_mol, .. } => drained_mol.clone(),
            Self::Vent { vented_mol, .. } => vented_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

/// Time an HP1e operation needs, s (RT1). `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::NitricRetort { .. } => Some(t.retort_setup_s + t.retort_distillation_s),
        Operation::NitricOxidizeAmmonia { ammonia_mol, .. } => {
            checked(*ammonia_mol).map(|n| t.oxidation_setup_s + n * t.oxidation_per_mol_ammonia_s)
        }
        Operation::NitricAbsorbGas { bottles, .. } => {
            Some(t.absorption_setup_s + f64::from(*bottles) * t.absorption_per_bottle_s)
        }
        Operation::NitricSodaBottle { .. } => Some(t.soda_s),
        Operation::NitricTitrate { .. } => Some(t.titration_s),
        Operation::NitricHydrometer { .. } => Some(t.hydrometer_s),
        Operation::NitricWeighLot { .. } => Some(t.weigh_s),
        // [provisional] pouring takes as long as a look.
        Operation::NitricVentGas { .. }
        | Operation::NitricObserve { .. }
        | Operation::NitricPour { .. } => Some(t.observe_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let mut text = HP1E_SOURCE.to_owned();
    if let Ok(ledger) = chemifacta_core::ledger::Ledger::builtin() {
        // The nitric data, the NASA gases, dry air and liquid water.
        for p in ledger.properties().filter(|p| {
            ["nitric.", "nasa.", "ict1.dry_air.", "usgs.water."]
                .iter()
                .any(|prefix| p.id.starts_with(prefix))
        }) {
            text.push_str(&format!("{}{:?}", p.id, p.values));
        }
    }
    if let Ok(hp) = chemifacta_core::high_pressure::params::params() {
        text.push_str(&format!("{:?}", hp.water));
    }
    let hash = text.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("HP1e-data-fnv1a64:{hash:016x}")
}

/// The bench's refusal of a core step, as `nitric:<code>` (the screen words
/// the code).
pub(crate) fn nitric(e: NitricError) -> LabError {
    match e {
        NitricError::Refused(r) => LabError::Invalid(format!("nitric:{}", r.code())),
        NitricError::Data(m) | NitricError::Balance(m) => LabError::Chemistry(m),
    }
}

fn refuse(r: Refusal) -> LabError {
    nitric(NitricError::Refused(r))
}

/// A bench refusal beyond the core's.
fn bench_refusal(code: &str) -> LabError {
    LabError::Invalid(format!("nitric:{code}"))
}

/// The refusal code of a bench error, if it is one.
pub fn refusal_code(error: &LabError) -> Option<String> {
    match error {
        LabError::Invalid(m) => m.strip_prefix("nitric:").map(str::to_owned),
        _ => None,
    }
}

/// The lot must be of `material` and hold only the listed formulas.
fn only(lot: &Lot, material: &str, formulas: &[&str]) -> Result<(), LabError> {
    let fits = lot.material == material
        && lot.components.iter().all(
            |c| matches!(c, Component::Chemical { formula, .. } if formulas.contains(&formula.as_str())),
        );
    if fits {
        Ok(())
    } else {
        Err(bench_refusal("wrong_stock"))
    }
}

fn empty(b: &Bench, id: &str) -> Result<(), LabError> {
    if id.is_empty()
        || b.lots.contains_key(id)
        || b.vessels.contains_key(id)
        || b.nitric_gases.contains_key(id)
        || b.pressure_gases.contains_key(id)
        || b.organic_lots.contains_key(id)
    {
        return Err(bench_refusal("occupied"));
    }
    Ok(())
}

fn distinct(ids: &[&str]) -> Result<(), LabError> {
    for (i, a) in ids.iter().enumerate() {
        if ids[i + 1..].contains(a) {
            return Err(bench_refusal("occupied"));
        }
    }
    Ok(())
}

fn lot_in<'a>(b: &'a Bench, id: &str) -> Result<&'a Lot, LabError> {
    b.lots
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))
}

fn lot_mass(b: &Bench, id: &str, e: &ElementTable) -> Result<f64, LabError> {
    lot_in(b, id)?
        .mass_kg(e)
        .map_err(|e| LabError::Chemistry(e.to_string()))
}

/// Takes `kg` of a lot (all of it within rounding).
fn take_kg(b: &mut Bench, id: &str, kg: f64, e: &ElementTable) -> Result<Lot, LabError> {
    if !(kg.is_finite() && kg > 0.0) {
        return Err(refuse(Refusal::Input));
    }
    let held = lot_mass(b, id, e)?;
    if kg > held * (1.0 + 1e-9) {
        return Err(bench_refusal("short"));
    }
    if kg >= held * (1.0 - 1e-9) {
        return b
            .lots
            .remove(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()));
    }
    let (taken, rest) = lot_in(b, id)?
        .split(kg / held)
        .map_err(|e| LabError::Chemistry(e.to_string()))?;
    b.lots.insert(id.into(), rest);
    Ok(taken)
}

fn gas_in<'a>(b: &'a Bench, id: &str) -> Result<&'a GasLot, LabError> {
    b.nitric_gases
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))
}

fn take_jar(b: &mut Bench, id: &str) -> Result<GasLot, LabError> {
    b.nitric_gases
        .remove(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))
}

fn put_lot(b: &mut Bench, id: &str, lot: Lot) -> Result<(), LabError> {
    if lot.components.is_empty() {
        return Ok(());
    }
    empty(b, id)?;
    b.lots.insert(id.into(), lot);
    Ok(())
}

fn put_gas(b: &mut Bench, id: &str, gas: GasLot) -> Result<(), LabError> {
    empty(b, id)?;
    b.nitric_gases.insert(id.into(), gas);
    Ok(())
}

/// What a titration of one kind of sample reports: the acid fraction's
/// name, the acid it is reported as and that acid's hydrogen ions.
#[derive(Clone, Copy)]
struct TitrationBasis {
    value: &'static str,
    reported: &'static str,
    per_equivalent: f64,
}

impl TitrationBasis {
    const NITRIC: Self = Self {
        value: ACID_FRACTION,
        reported: "HNO3",
        per_equivalent: 1.0,
    };
    const SULFURIC: Self = Self {
        value: FREE_ACID_FRACTION,
        reported: "H2SO4",
        per_equivalent: 2.0,
    };

    fn of_material(material: &str) -> Result<Self, LabError> {
        match material {
            NITRIC_MATERIAL => Ok(Self::NITRIC),
            SULFURIC_MATERIAL | CAKE_MATERIAL => Ok(Self::SULFURIC),
            _ => Err(bench_refusal("not_titratable")),
        }
    }

    fn of_value(name: &str) -> Option<Self> {
        match name {
            ACID_FRACTION => Some(Self::NITRIC),
            FREE_ACID_FRACTION => Some(Self::SULFURIC),
            _ => None,
        }
    }

    fn equivalent_kg(self, e: &ElementTable) -> Result<f64, LabError> {
        Ok(molar_mass_kg(self.reported, e).map_err(nitric)? / self.per_equivalent)
    }
}

/// The alkali's own strength, added to the newest (derived) value.
fn add_titrant_uncertainty(r: &mut StepResult, value: f64, relative_half_width: f64) {
    let titrant = value.abs() * relative_half_width;
    if let Some(m) = r.measurements.last_mut() {
        m.standard_uncertainty = m.standard_uncertainty.hypot(titrant / 3.0_f64.sqrt());
        m.maximum_error += titrant;
    }
}

fn latest<'a>(r: &'a StepResult, vessel: &str, instrument: &str) -> Option<&'a Measurement> {
    r.measurements
        .iter()
        .rfind(|m| m.vessel == vessel && m.instrument == instrument)
}

/// The nitric acid bench: dried soda nitre, 92 % sulfuric acid, water, soda
/// ash, an ammonia holder and the instruments.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = ElementTable::builtin().map_err(|e| LabError::Chemistry(e.to_string()))?;
    let p = params().map_err(nitric)?;
    let b = p.bench;
    let per_kg = |kg: f64, formula: &str| -> Result<f64, LabError> {
        Ok(kg / molar_mass_kg(formula, &e).map_err(nitric)?)
    };
    let nitre = SodaNitre {
        sodium_nitrate: per_kg(b.dried_nitre_kg * b.nitre_sodium_nitrate_fraction, "NaNO3")?,
        water: per_kg(b.dried_nitre_kg * b.nitre_water_fraction, "H2O")?,
        sodium_sulfate: per_kg(b.dried_nitre_kg * b.nitre_sodium_sulfate_fraction, "Na2SO4")?,
    };
    let acid = SulfuricAcid {
        sulfuric_acid: per_kg(b.sulfuric_acid_kg * b.sulfuric_acid_mass_fraction, "H2SO4")?,
        water: per_kg(
            b.sulfuric_acid_kg * (1.0 - b.sulfuric_acid_mass_fraction),
            "H2O",
        )?,
    };
    let mut bench = Bench::default();
    for (id, lot) in [
        (DRIED_SODA_NITRE, nitre_lot(&nitre)),
        (SULFURIC_ACID, sulfuric_lot(&acid)),
        (WATER, water_lot(b.water_mol)),
        (
            SODA_ASH,
            lot_of(
                SODA_MATERIAL,
                &[(SODA_MATERIAL, "Na2CO3", "s", b.sodium_carbonate_mol)],
            ),
        ),
    ] {
        bench.lots.insert(id.into(), lot);
    }
    bench.nitric_gases.insert(
        AMMONIA.into(),
        GasLot {
            amounts: Mixture::of(&[(Species::Ammonia, b.ammonia_mol)]),
            temperature_k: bench.ambient_temperature_k,
        },
    );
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
        (
            BALANCE,
            instrument(
                InstrumentKind::Balance,
                i.balance_resolution_kg,
                i.balance_half_width_kg,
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
            HYDROMETER,
            instrument(
                InstrumentKind::Hydrometer,
                i.hydrometer_resolution_kg_per_m3,
                i.hydrometer_half_width_kg_per_m3,
            ),
        ),
        (
            THERMOMETER,
            instrument(
                InstrumentKind::Thermometer,
                i.thermometer_resolution_k,
                i.thermometer_half_width_k,
            ),
        ),
    ] {
        bench.instruments.insert(id.into(), spec);
    }
    Ok(bench)
}

/// The HP1e laboratory.
pub fn nitric_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_nitric(standard_bench()?, seed)
}

impl Lab {
    /// HP1e: the nitric acid bench.
    pub fn new_nitric(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.nitric_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-13-nitric".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn report_nitric(&self, r: &mut StepResult, e: NitricEvaluation) {
        r.warnings.push(Warning::Nitric(Box::new(e)));
    }

    /// Elements of `mix` times `sign`.
    fn exchange(&self, mix: &Mixture, sign: f64) -> Result<BTreeMap<String, f64>, LabError> {
        Ok(mix
            .element_mol(&self.chemistry.elements)
            .map_err(nitric)?
            .into_iter()
            .map(|(k, v)| (k, sign * v))
            .collect())
    }

    /// Runs an HP1e operation (`apply` sends them here).
    pub(crate) fn apply_nitric(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.nitric_mode {
            return Err(LabError::Invalid(
                "use Lab::new_nitric for the nitric acid bench".into(),
            ));
        }
        let duration_s = operation_seconds(op).ok_or_else(|| refuse(Refusal::Input))?;
        let e = &self.chemistry.elements;
        let p = params().map_err(nitric)?;
        match op {
            Operation::NitricRetort {
                nitre,
                nitre_kg,
                acid,
                acid_kg,
                pot_temperature_k,
                condenser_temperature_k,
                distillate_into,
                cake_into,
                gas_into,
            } => {
                distinct(&[nitre, acid, distillate_into, cake_into, gas_into])?;
                if nitre_kg + acid_kg > p.bench.retort_maximum_charge_kg * (1.0 + 1e-9) {
                    return Err(bench_refusal("charge_too_large"));
                }
                let solid = take_kg(b, nitre, *nitre_kg, e)?;
                only(&solid, NITRE_MATERIAL, &["NaNO3", "H2O", "Na2SO4"])?;
                let liquid = take_kg(b, acid, *acid_kg, e)?;
                only(&liquid, SULFURIC_MATERIAL, &["H2SO4", "H2O"])?;
                let input = RetortInput {
                    nitre: SodaNitre {
                        sodium_nitrate: lots::formula_mol(&solid, "NaNO3"),
                        water: lots::formula_mol(&solid, "H2O"),
                        sodium_sulfate: lots::formula_mol(&solid, "Na2SO4"),
                    },
                    acid: SulfuricAcid {
                        sulfuric_acid: lots::formula_mol(&liquid, "H2SO4"),
                        water: lots::formula_mol(&liquid, "H2O"),
                    },
                    charge_k: b.ambient_temperature_k,
                    pot_k: *pot_temperature_k,
                    condenser_k: *condenser_temperature_k,
                };
                let result = retort::distil(&input, e).map_err(nitric)?;
                let distillate_kg = result.distillate.mass_kg(e).map_err(nitric)?;
                let cake_kg = result.cake.mass_kg(e).map_err(nitric)?;
                put_lot(b, distillate_into, nitric_lot(&result.distillate))?;
                put_lot(b, cake_into, cake_lot(&result.cake))?;
                put_gas(
                    b,
                    gas_into,
                    GasLot {
                        amounts: result.off_gas,
                        temperature_k: *condenser_temperature_k,
                    },
                )?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    *pot_temperature_k,
                    Unit::Kelvin,
                    RETORT_POT,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(
                    b,
                    distillate_kg,
                    Unit::Kilogram,
                    distillate_into,
                    BALANCE,
                    r,
                    rng,
                )?;
                reading(b, cake_kg, Unit::Kilogram, cake_into, BALANCE, r, rng)?;
                self.report_nitric(
                    r,
                    NitricEvaluation::Retort {
                        input: Box::new(input),
                        result: Box::new(result),
                        duration_s,
                    },
                );
            }
            Operation::NitricOxidizeAmmonia {
                ammonia,
                ammonia_mol,
                air_mol,
                heating,
                cooled_temperature_k,
                gas_into,
                water_into,
            } => {
                distinct(&[ammonia, gas_into, water_into])?;
                self.oxidize_ammonia(
                    b,
                    ammonia,
                    OxidationInput {
                        ammonia_mol: *ammonia_mol,
                        air_mol: *air_mol,
                        heating: *heating,
                        cooled_k: *cooled_temperature_k,
                    },
                    gas_into,
                    water_into,
                    duration_s,
                    r,
                    rng,
                )?;
            }
            Operation::NitricAbsorbGas {
                gas,
                air_mol,
                bottles,
                absorbent,
                absorbent_kg,
                water_temperature_k,
                acid_into,
                tail_into,
            } => {
                distinct(&[gas, absorbent, acid_into, tail_into])?;
                let jar = take_jar(b, gas)?;
                let liquid = take_kg(b, absorbent, *absorbent_kg, e)?;
                if liquid.material == NITRIC_MATERIAL {
                    only(&liquid, NITRIC_MATERIAL, &["HNO3", "H2O"])?;
                } else {
                    only(&liquid, WATER_MATERIAL, &["H2O"])?;
                }
                let result = absorption::absorb(
                    &TowerInput {
                        gas: jar,
                        secondary_air_mol: *air_mol,
                        towers: *bottles,
                        absorbent: NitricAcidSolution {
                            nitric_acid: lots::formula_mol(&liquid, "HNO3"),
                            water: lots::formula_mol(&liquid, "H2O"),
                        },
                        water_k: *water_temperature_k,
                    },
                    e,
                )
                .map_err(nitric)?;
                let acid_kg = result.acid.mass_kg(e).map_err(nitric)?;
                let drawn = oxidation::air(*air_mol).map_err(nitric)?;
                let drawn_mol = self.exchange(&drawn, 1.0)?;
                put_lot(b, acid_into, nitric_lot(&result.acid))?;
                put_gas(b, tail_into, result.tail.clone())?;
                self.advance(b, duration_s)?;
                reading(
                    b,
                    *water_temperature_k,
                    Unit::Kelvin,
                    WATER_JACKET,
                    THERMOMETER,
                    r,
                    rng,
                )?;
                reading(b, acid_kg, Unit::Kilogram, acid_into, BALANCE, r, rng)?;
                self.report_nitric(
                    r,
                    NitricEvaluation::Absorb {
                        result: Box::new(result),
                        drawn_mol,
                        duration_s,
                    },
                );
            }
            Operation::NitricSodaBottle {
                gas,
                soda,
                soda_kg,
                water,
                water_kg,
                temperature_k,
                liquor_into,
                gas_into,
            } => {
                distinct(&[gas, soda, water, liquor_into, gas_into])?;
                let jar = take_jar(b, gas)?;
                let ash = take_kg(b, soda, *soda_kg, e)?;
                only(&ash, SODA_MATERIAL, &["Na2CO3"])?;
                let liquid = take_kg(b, water, *water_kg, e)?;
                only(&liquid, WATER_MATERIAL, &["H2O"])?;
                let result = absorption::soda_tower(
                    &SodaInput {
                        gas: jar,
                        liquor: SodaLiquor {
                            sodium_carbonate: lots::formula_mol(&ash, "Na2CO3"),
                            water: lots::formula_mol(&liquid, "H2O"),
                            ..Default::default()
                        },
                        liquor_k: *temperature_k,
                    },
                    e,
                )
                .map_err(nitric)?;
                let liquor_kg = result.liquor.mass_kg(e).map_err(nitric)?;
                put_lot(b, liquor_into, liquor_lot(&result.liquor))?;
                put_gas(b, gas_into, result.gas.clone())?;
                self.advance(b, duration_s)?;
                reading(b, liquor_kg, Unit::Kilogram, liquor_into, BALANCE, r, rng)?;
                self.report_nitric(
                    r,
                    NitricEvaluation::SodaBottle {
                        result: Box::new(result),
                        duration_s,
                    },
                );
            }
            Operation::NitricTitrate { lot, sample_kg } => {
                self.titrate_nitric(b, lot, *sample_kg, duration_s, r, rng)?
            }
            Operation::NitricHydrometer { lot, temperature_k } => {
                self.hydrometer(b, lot, *temperature_k, duration_s, r, rng)?
            }
            Operation::NitricVentGas { gas } => {
                let jar = take_jar(b, gas)?;
                let vented_mol = self.exchange(&jar.amounts, -1.0)?;
                self.advance(b, duration_s)?;
                self.report_nitric(
                    r,
                    NitricEvaluation::Vent {
                        gas: jar.amounts,
                        vented_mol,
                        duration_s,
                    },
                );
            }
            Operation::NitricWeighLot { lot } => {
                let mass_kg = lot_mass(b, lot, e)?;
                self.advance(b, duration_s)?;
                reading(b, mass_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
                self.report_nitric(
                    r,
                    NitricEvaluation::Weigh {
                        mass_kg,
                        duration_s,
                    },
                );
            }
            Operation::NitricObserve { target } => {
                let seen = if let Some(jar) = b.nitric_gases.get(target) {
                    NitricObservation::Gas {
                        brown: jar.amounts.fraction(Species::NitrogenDioxide) > BROWN_FRACTION,
                    }
                } else {
                    let lot = lot_in(b, target)?;
                    match lot.material.as_str() {
                        NITRIC_MATERIAL => NitricObservation::Acid {
                            fumes: NitricAcidSolution {
                                nitric_acid: lots::formula_mol(lot, "HNO3"),
                                water: lots::formula_mol(lot, "H2O"),
                            }
                            .mass_fraction(e)
                            .map_err(nitric)?
                                > FUMING_FRACTION,
                        },
                        NITRE_MATERIAL | CAKE_MATERIAL | SODA_MATERIAL => NitricObservation::Solid,
                        _ => NitricObservation::Liquid,
                    }
                };
                self.advance(b, duration_s)?;
                r.observations.push(Observation {
                    vessel: target.clone(),
                    kind: ObservationKind::Nitric(seen),
                });
                self.report_nitric(r, NitricEvaluation::Observe { duration_s });
            }
            Operation::NitricPour { from, into } => {
                distinct(&[from, into])?;
                for id in [from, into] {
                    if lot_in(b, id)?.material != NITRIC_MATERIAL {
                        return Err(bench_refusal("not_nitric_acid"));
                    }
                }
                let poured = b
                    .lots
                    .remove(from)
                    .ok_or_else(|| LabError::MissingVessel(from.clone()))?;
                let joined = lot_in(b, into)?
                    .merged(&poured)
                    .map_err(|e| LabError::Chemistry(e.to_string()))?;
                b.lots.insert(into.clone(), joined);
                self.advance(b, duration_s)?;
                self.report_nitric(r, NitricEvaluation::Pour { duration_s });
            }
            _ => return Err(refuse(Refusal::Input)),
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn oxidize_ammonia(
        &self,
        b: &mut Bench,
        ammonia: &str,
        input: OxidationInput,
        gas_into: &str,
        water_into: &str,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let e = &self.chemistry.elements;
        let p = params().map_err(nitric)?;
        if input.ammonia_mol > p.bench.oxidation_maximum_ammonia_mol * (1.0 + 1e-9) {
            return Err(bench_refusal("charge_too_large"));
        }
        let holder = gas_in(b, ammonia)?.clone();
        let held = holder.amounts.ammonia;
        if (holder.amounts.total() - held).abs() > 1e-12 {
            return Err(bench_refusal("wrong_stock"));
        }
        if input.ammonia_mol > held * (1.0 + 1e-9) {
            return Err(bench_refusal("short"));
        }
        let result = oxidation::oxidize(&input, e).map_err(nitric)?;
        if input.ammonia_mol >= held * (1.0 - 1e-9) {
            take_jar(b, ammonia)?;
        } else {
            let mut rest = holder;
            rest.amounts.ammonia = held - input.ammonia_mol;
            b.nitric_gases.insert(ammonia.into(), rest);
        }
        let drawn = oxidation::air(input.air_mol).map_err(nitric)?;
        let drawn_mol = self.exchange(&drawn, 1.0)?;
        put_lot(b, water_into, water_lot(result.condensed_water_mol))?;
        put_gas(
            b,
            gas_into,
            GasLot {
                amounts: result.gas,
                temperature_k: input.cooled_k,
            },
        )?;
        let water_kg = result.condensed_water_mol * molar_mass_kg("H2O", e).map_err(nitric)?;
        self.advance(b, duration_s)?;
        reading(b, result.gauze_k, Unit::Kelvin, GAUZE, THERMOMETER, r, rng)?;
        reading(b, water_kg, Unit::Kilogram, water_into, BALANCE, r, rng)?;
        self.report_nitric(
            r,
            NitricEvaluation::Oxidize {
                input,
                result: Box::new(result),
                drawn_mol,
                duration_s,
            },
        );
        Ok(())
    }

    /// Acid (or nitre cake) titrated with caustic soda to neutrality.
    fn titrate_nitric(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let e = &self.chemistry.elements;
        let p = params().map_err(nitric)?;
        let material = lot_in(b, lot)?.material.clone();
        let basis = TitrationBasis::of_material(&material)?;
        // (formula, hydrogen ions per formula) and the sample limit.
        let (acids, limit): (&[(&str, f64)], f64) = match material.as_str() {
            NITRIC_MATERIAL => (&[("HNO3", 1.0)], p.bench.acid_titration_maximum_kg),
            SULFURIC_MATERIAL => (&[("H2SO4", 2.0)], p.bench.acid_titration_maximum_kg),
            _ => (
                &[("H2SO4", 2.0), ("NaHSO4", 1.0)],
                p.bench.nitre_cake_titration_maximum_kg,
            ),
        };
        if !(sample_kg.is_finite() && sample_kg > 0.0 && sample_kg <= limit * (1.0 + 1e-9)) {
            return Err(bench_refusal("sample_measure"));
        }
        let sample = take_kg(b, lot, sample_kg, e)?;
        let equivalents: f64 = acids
            .iter()
            .map(|(f, h)| h * lots::formula_mol(&sample, f))
            .sum();
        let equivalent_kg = basis.equivalent_kg(e)?;
        let concentration = p.instruments.titrant_concentration_mol_per_m3;
        let volume = equivalents / concentration;

        let drained_mol: BTreeMap<String, f64> = sample
            .element_mol(e)
            .map_err(|e| LabError::Chemistry(e.to_string()))?
            .into_iter()
            .map(|(k, v)| (k, -v))
            .collect();
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, SAMPLE, BALANCE, r, rng)?;
        reading(b, volume, Unit::CubicMetre, ALKALI_BURETTE, BURETTE, r, rng)?;

        let mass = latest(r, SAMPLE, BALANCE).cloned();
        let used = latest(r, ALKALI_BURETTE, BURETTE).cloned();
        if let (Some(mass), Some(used)) = (mass, used)
            && mass.value > 0.0
        {
            let value = used.value * concentration * equivalent_kg / mass.value;
            let parts = [
                (&used, concentration * equivalent_kg / mass.value),
                (&mass, -value / mass.value),
            ];
            let time = b.elapsed_s;
            derived(r, lot, basis.value, (value, Unit::Fraction), &parts, time);
            add_titrant_uncertainty(r, value, p.instruments.titrant_relative_half_width);
        }
        self.report_nitric(
            r,
            NitricEvaluation::Titration {
                fraction: equivalents * equivalent_kg / sample_kg,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }

    /// NOTE2d: the blank of a titration of `lot`: the burette reads with no
    /// sample, and the acid fraction is worked for the sample's own mass. The
    /// sample's kind is taken from the titration it goes with (the titration
    /// may have used the lot up), else from the lot.
    pub(crate) fn blank_nitric_titration(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.nitric_mode {
            return Err(LabError::Invalid(
                "use Lab::new_nitric for the nitric acid bench".into(),
            ));
        }
        crate::blank::positive(sample_kg)?;
        let titrated = self.steps.iter().rev().find_map(|s| match &s.operation {
            Operation::NitricTitrate {
                lot: of,
                sample_kg: mass,
            } if of == lot && *mass == sample_kg => s
                .result
                .measurements
                .iter()
                .find_map(|m| TitrationBasis::of_value(&m.instrument)),
            _ => None,
        });
        let basis = match titrated {
            Some(basis) => basis,
            None => TitrationBasis::of_material(&lot_in(b, lot)?.material)?,
        };
        let e = &self.chemistry.elements;
        let p = params().map_err(nitric)?;
        let concentration = p.instruments.titrant_concentration_mol_per_m3;
        let per_m3 = concentration * basis.equivalent_kg(e)? / sample_kg;
        self.advance(b, duration_s)?;
        reading(b, 0.0, Unit::CubicMetre, ALKALI_BURETTE, BURETTE, r, rng)?;
        if let Some(used) = latest(r, ALKALI_BURETTE, BURETTE).cloned() {
            let value = used.value * per_m3;
            let time = b.elapsed_s;
            derived(
                r,
                lot,
                basis.value,
                (value, Unit::Fraction),
                &[(&used, per_m3)],
                time,
            );
            add_titrant_uncertainty(r, value, p.instruments.titrant_relative_half_width);
        }
        Ok(())
    }

    /// A hydrometer floated in nitric acid at `temperature_k`; the acid goes
    /// back.
    fn hydrometer(
        &self,
        b: &mut Bench,
        lot: &str,
        temperature_k: f64,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let e = &self.chemistry.elements;
        let p = params().map_err(nitric)?;
        let held = lot_in(b, lot)?;
        if held.material != NITRIC_MATERIAL {
            return Err(bench_refusal("not_nitric_acid"));
        }
        let fraction = NitricAcidSolution {
            nitric_acid: lots::formula_mol(held, "HNO3"),
            water: lots::formula_mol(held, "H2O"),
        }
        .mass_fraction(e)
        .map_err(nitric)?;
        let true_density = density::density_kg_per_m3(fraction, temperature_k).map_err(nitric)?;
        if lot_mass(b, lot, e)? / true_density < p.bench.hydrometer_minimum_sample_m3 * (1.0 - 1e-9)
        {
            return Err(bench_refusal("sample_too_small"));
        }
        self.advance(b, duration_s)?;
        reading(
            b,
            true_density,
            Unit::KilogramPerCubicMetre,
            HYDROMETER_JAR,
            HYDROMETER,
            r,
            rng,
        )?;
        reading(
            b,
            temperature_k,
            Unit::Kelvin,
            HYDROMETER_JAR,
            THERMOMETER,
            r,
            rng,
        )?;
        let d = latest(r, HYDROMETER_JAR, HYDROMETER).cloned();
        let t = latest(r, HYDROMETER_JAR, THERMOMETER).cloned();
        if let (Some(d), Some(t)) = (d, t) {
            // The table covers 5-30 C; a thermometer error past an end is
            // read at the end.
            let at = |density_read: f64, t_read: f64| {
                density::mass_fraction_from_density(
                    density_read,
                    t_read.clamp(density::MINIMUM_K, density::MAXIMUM_K),
                )
            };
            // A reading past the table's densities gives no strength.
            if let Ok(value) = at(d.value, t.value) {
                let step_t = if t.value > 290.0 { -0.5 } else { 0.5 };
                let slope = |hi: Result<f64, NitricError>, step: f64| {
                    hi.map(|v| (v - value) / step).unwrap_or(0.0)
                };
                let step_d = if value > 0.5 { -0.5 } else { 0.5 };
                let parts = [
                    (&d, slope(at(d.value + step_d, t.value), step_d)),
                    (&t, slope(at(d.value, t.value + step_t), step_t)),
                ];
                let time = b.elapsed_s;
                derived(
                    r,
                    lot,
                    DENSITY_FRACTION,
                    (value, Unit::Fraction),
                    &parts,
                    time,
                );
            }
        }
        self.report_nitric(
            r,
            NitricEvaluation::Hydrometer {
                mass_fraction: fraction,
                density_kg_per_m3: true_density,
                duration_s,
            },
        );
        Ok(())
    }
}
