//! ELEC2b diaphragm salt cell on the electrochemistry bench:
//! - make brine from salt and water (`PrepareSaltBrine`);
//! - charge a cell with an unglazed porous partition (modelled as the first
//!   generation cement diaphragm) with a carbon or magnetite anode and an iron
//!   cathode (`AssembleDiaphragmCell`);
//! - pass current from the bench supply at a set temperature, the anode and
//!   cathode gases collected apart (`RunDiaphragmCell`);
//! - absorb a gas in a burette (`AnalyseCellGas`);
//! - titrate the catholyte for caustic soda and salt (`TitrateCatholyte`);
//! - pass chlorine over slaked lime (`AbsorbChlorine`) and titrate the powder
//!   for available chlorine (`AssayAvailableChlorine`).
//!
//! ELEC2c: the catholyte titration also states the caustic soda and salt per
//! litre (from the two mass fractions, at 25 C) and, for a catholyte charged
//! without caustic soda and untouched since the cell was taken apart, weighs
//! the whole liquor first and works out the cathode current efficiency from
//! that weighing, the ammeter and the clock, and the caustic soda read.
//!
//! Weighing the electrodes, looking and taking the cell apart are the ELEC1b
//! operations. The chlorine is always collected: the anode gas collector is
//! required. Chemistry stays in `chemifacta_core::electro::chlor_alkali`;
//! truths go into `Warning::Electro` (redacted by `player_view`). Results the
//! player sees are computed from the readings only. Every operation advances
//! the clock by [`operation_seconds`] (RT1).

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    electro::{
        ATMOSPHERIC_PRESSURE_PA,
        chlor_alkali::{
            DiaphragmCell, DiaphragmRunReport, DiaphragmStop, Liquor, assay, bleach, lots,
            params::{CHLOR_ALKALI_SOURCE, params},
        },
        ict,
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        self, AMMETER, BALANCE, ElectroCellSlot, ElectroEvaluation, ElectroObservation,
        GAS_BURETTE, THERMOMETER, VOLTMETER, check_cell_or_lot_empty, core, reading,
        take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the ELEC2b bench (replay selects it).
pub const MODEL_TAG: &str = "ELEC2b-chlor-alkali-ICT6-Pitzer";

// Stocks and apparatus (opaque IDs; no UI strings).
pub const SALT: &str = "ca-salt";
pub const WATER: &str = "ca-water";
pub const SLAKED_LIME: &str = "ca-slaked-lime";
pub const MAGNETITE_ANODE: &str = "ca-magnetite-anode";
pub const CARBON_ANODE: &str = "ca-carbon-anode";
pub const IRON_CATHODE: &str = "ca-iron-cathode";
/// Titration burette.
pub const BURETTE: &str = "ca-burette";

// Where readings are taken.
pub const ALKALI_TITRATION: &str = "ca-alkali-titration";
pub const CHLORIDE_TITRATION: &str = "ca-chloride-titration";
pub const BLEACH_TITRATION: &str = "ca-bleach-titration";
/// ELEC2c: the whole catholyte on the balance before the sample is taken.
pub const CATHOLYTE_WHOLE: &str = "ca-catholyte-whole";
pub const GAS_HOLDER: &str = "ca-gas-holder";
pub const GAS_SAMPLE: &str = "ca-gas-sample";
pub const GAS_AFTER_CHLORINE: &str = "ca-gas-after-chlorine";
pub const GAS_AFTER_CARBON_DIOXIDE: &str = "ca-gas-after-carbon-dioxide";
pub const GAS_AFTER_OXYGEN: &str = "ca-gas-after-oxygen";

// Results computed from the readings (instrument names of the derived values).
pub const NAOH_FRACTION: &str = "ca-sodium-hydroxide-fraction";
pub const NACL_FRACTION: &str = "ca-sodium-chloride-fraction";
/// ELEC2c: mol/L and g/L at 25 C from the two mass fractions.
pub const NAOH_CONCENTRATION: &str = "ca-sodium-hydroxide-concentration";
pub const NACL_CONCENTRATION: &str = "ca-sodium-chloride-concentration";
pub const CURRENT_EFFICIENCY: &str = "ca-current-efficiency";
pub const AVAILABLE_CHLORINE: &str = "ca-available-chlorine";
pub const GAS_CHLORINE_SHARE: &str = "ca-gas-chlorine-share";
pub const GAS_CARBON_DIOXIDE_SHARE: &str = "ca-gas-carbon-dioxide-share";
pub const GAS_OXYGEN_SHARE: &str = "ca-gas-oxygen-share";
pub const GAS_RESIDUE_SHARE: &str = "ca-gas-residue-share";

/// What is seen at the salt cell that is not a plain lot or cell look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChlorAlkaliEvent {
    /// The supply cut out: the cell would have left the model's range.
    SupplyStopped(DiaphragmStop),
    /// No acid or thiosulphate was needed.
    TitratedAtOnce,
    /// Whether the gas left after the absorptions takes fire.
    GasResidue { burns: bool },
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ChlorAlkaliEvaluation {
    PrepareBrine {
        duration_s: f64,
    },
    Assemble {
        id: String,
        duration_s: f64,
        /// ELEC2c: caustic soda was in the catholyte charged, so no current
        /// efficiency can be read from its caustic soda afterwards.
        #[serde(default)]
        catholyte_caustic: bool,
    },
    Run {
        report: Box<DiaphragmRunReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AnalyseGas {
        truth: assay::GasAbsorption,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    TitrateCatholyte {
        truth: assay::CatholyteTitration,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AbsorbChlorine {
        report: bleach::BleachReport,
        duration_s: f64,
    },
    AssayBleach {
        truth: assay::BleachTitration,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl ChlorAlkaliEvaluation {
    /// Elements leaving the bench (negative amounts).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Run {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::AnalyseGas { drained_mol, .. }
            | Self::TitrateCatholyte { drained_mol, .. }
            | Self::AssayBleach { drained_mol, .. } => drained_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

/// Time an ELEC2b operation needs, s (RT1). `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::Blank { of } => crate::blank::blank_seconds(of),
        Operation::PrepareSaltBrine { .. } => Some(t.prepare_brine_s),
        Operation::AssembleDiaphragmCell { .. } => Some(t.assemble_s),
        Operation::RunDiaphragmCell { duration_s, .. } => {
            checked(*duration_s).map(|d| t.heat_s + d)
        }
        Operation::AnalyseCellGas { .. } => Some(t.analyse_gas_s),
        Operation::TitrateCatholyte { .. } => Some(t.titrate_catholyte_s),
        Operation::AbsorbChlorine { exposure_s, .. } => {
            checked(*exposure_s).map(|d| t.absorb_setup_s + d)
        }
        Operation::AssayAvailableChlorine { .. } => Some(t.assay_bleach_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let mut text = CHLOR_ALKALI_SOURCE.to_owned();
    if let Ok(t) = ict::tables() {
        text.push_str(&format!("{t:?}"));
    }
    let hash = text.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("ELEC2b-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The salt cell bench: salt, water, slaked lime, the two anodes and the iron
/// cathode, with the ELEC1b meters and a titration burette.
pub fn standard_bench() -> Result<Bench, LabError> {
    let _ = elements()?;
    let b = params().map_err(core)?.bench;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    for (id, lot) in [
        (SALT, lots::salt(b.salt_kg)),
        (WATER, lots::water(b.water_kg)),
        (SLAKED_LIME, lots::slaked_lime(b.slaked_lime_kg)),
        (MAGNETITE_ANODE, lots::magnetite_anode(b.magnetite_anode_kg)),
        (CARBON_ANODE, lots::carbon_anode(b.carbon_anode_kg)),
        (IRON_CATHODE, lots::iron_cathode(b.iron_cathode_kg)),
    ] {
        bench.lots.insert(id.into(), lot.map_err(core)?);
    }
    bench.instruments.insert(
        BURETTE.into(),
        Instrument {
            kind: InstrumentKind::Volume,
            resolution: b.burette_resolution_m3,
            random_half_width: b.burette_half_width_m3,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    Ok(bench)
}

/// The ELEC2b laboratory.
pub fn chlor_alkali_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_chlor_alkali(standard_bench()?, seed)
}

/// The most recent reading at `vessel`.
fn last<'a>(r: &'a StepResult, vessel: &str) -> Option<&'a Measurement> {
    r.measurements.iter().rfind(|m| m.vessel == vessel)
}

/// A value computed from readings, with its errors propagated linearly: each
/// part is `(reading, derivative of the value with respect to it)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn derived(
    r: &mut StepResult,
    vessel: &str,
    name: &str,
    (value, unit): (f64, Unit),
    parts: &[(&Measurement, f64)],
    time_s: f64,
) {
    let mut u2 = 0.0;
    let mut e = 0.0;
    let mut resolution: f64 = f64::MIN_POSITIVE;
    let mut calibrated = true;
    for (m, d) in parts {
        u2 += (d * m.standard_uncertainty).powi(2);
        e += d.abs() * m.maximum_error;
        resolution = resolution.max(d.abs() * m.resolution);
        calibrated &= m.calibration == Calibration::Calibrated;
    }
    let standard_uncertainty = u2.sqrt().max(resolution / 12.0_f64.sqrt());
    r.measurements.push(Measurement {
        vessel: vessel.into(),
        instrument: name.into(),
        time_s,
        value,
        unit,
        resolution,
        standard_uncertainty,
        maximum_error: e.max(standard_uncertainty),
        calibration: if calibrated {
            Calibration::Calibrated
        } else {
            Calibration::Uncalibrated
        },
    });
}

/// The whole catholyte (kg) and, for each run, the ammeter reading and the
/// time the current flowed (s).
type Electrolysis = (f64, Vec<(Measurement, f64)>);

fn salt_evaluation(step: &RecordedStep) -> Option<&ChlorAlkaliEvaluation> {
    step.result.warnings.iter().find_map(|w| match w {
        Warning::Electro(e) => match e.as_ref() {
            ElectroEvaluation::ChlorAlkali(e) => Some(e.as_ref()),
            _ => None,
        },
        _ => None,
    })
}

/// The catholyte mass a salt cell was taken apart with.
fn disassembled(step: &RecordedStep) -> Option<f64> {
    step.result.warnings.iter().find_map(|w| match w {
        Warning::Electro(e) => match e.as_ref() {
            ElectroEvaluation::DisassembleCell { catholyte_kg, .. } => *catholyte_kg,
            _ => None,
        },
        _ => None,
    })
}

/// ELEC2c: NaOH mol/L and NaCl g/L of the two mass fractions read in this
/// step (a titration finished at once counts as none of that salt and states
/// no concentration).
fn concentrations(r: &mut StepResult, time_s: f64) -> Result<(), LabError> {
    let read = |name: &str| {
        r.measurements
            .iter()
            .find(|m| m.instrument == name)
            .cloned()
    };
    let (naoh, nacl) = (read(NAOH_FRACTION), read(NACL_FRACTION));
    let value = |m: &Option<Measurement>| m.as_ref().map_or(0.0, |m| m.value.max(0.0));
    let (w1, w2) = (value(&naoh), value(&nacl));
    let at = |w1: f64, w2: f64| assay::catholyte_concentrations_from_readings(w1, w2).map_err(core);
    let here = at(w1, w2)?;
    const STEP: f64 = 1e-6;
    let by_naoh = at(w1 + STEP, w2)?;
    let by_nacl = at(w1, w2 + STEP)?;
    for (shown, vessel, name, unit) in [
        (
            &naoh,
            ALKALI_TITRATION,
            NAOH_CONCENTRATION,
            Unit::MolPerLitre,
        ),
        (
            &nacl,
            CHLORIDE_TITRATION,
            NACL_CONCENTRATION,
            Unit::KilogramPerCubicMetre,
        ),
    ] {
        if shown.is_none() {
            continue;
        }
        let pick = |c: (f64, f64)| {
            if name == NAOH_CONCENTRATION { c.0 } else { c.1 }
        };
        let mut parts = Vec::new();
        if let Some(m) = &naoh {
            parts.push((m, (pick(by_naoh) - pick(here)) / STEP));
        }
        if let Some(m) = &nacl {
            parts.push((m, (pick(by_nacl) - pick(here)) / STEP));
        }
        derived(r, vessel, name, (pick(here), unit), &parts, time_s);
    }
    Ok(())
}

/// ELEC2c: the current efficiency from the whole liquor's weighing, the
/// ammeter and clock of every run and the caustic soda read in this step.
fn current_efficiency(
    r: &mut StepResult,
    passed: &[(Measurement, f64)],
    time_s: f64,
) -> Result<(), LabError> {
    let find = |vessel: Option<&str>, name: &str| {
        r.measurements
            .iter()
            .find(|m| vessel.is_none_or(|v| m.vessel == v) && m.instrument == name)
            .cloned()
    };
    let (Some(naoh), Some(whole)) = (
        find(None, NAOH_FRACTION),
        find(Some(CATHOLYTE_WHOLE), BALANCE),
    ) else {
        return Ok(());
    };
    let charge_c: f64 = passed.iter().map(|(m, s)| m.value * s).sum();
    let value =
        assay::current_efficiency_from_readings(naoh.value, whole.value, charge_c).map_err(core)?;
    let mut parts = vec![(&naoh, value / naoh.value), (&whole, value / whole.value)];
    for (reading, seconds) in passed {
        parts.push((reading, -value * seconds / charge_c));
    }
    derived(
        r,
        ALKALI_TITRATION,
        CURRENT_EFFICIENCY,
        (value, Unit::Fraction),
        &parts,
        time_s,
    );
    Ok(())
}

fn drained(lot: &Lot, elements: &ElementTable) -> Result<BTreeMap<String, f64>, LabError> {
    Ok(lot
        .element_mol(elements)
        .map_err(core)?
        .into_iter()
        .map(|(k, v)| (k, -v))
        .collect())
}

fn event(r: &mut StepResult, vessel: &str, e: ChlorAlkaliEvent) {
    r.observations.push(Observation {
        vessel: vessel.into(),
        kind: ObservationKind::Electro(ElectroObservation::SaltEvent(e)),
    });
}

impl Lab {
    /// ELEC2b: the electrochemistry bench with the diaphragm salt cell.
    pub fn new_chlor_alkali(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.chlor_alkali_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-10-chlor-alkali".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn chlor_alkali(&self) -> Result<(), LabError> {
        if self.chlor_alkali_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_chlor_alkali for the salt cell".into(),
            ))
        }
    }

    fn report_salt(&self, r: &mut StepResult, e: ChlorAlkaliEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::ChlorAlkali(
                Box::new(e),
            ))));
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_salt_brine_op(
        &self,
        b: &mut Bench,
        solvent: &str,
        solvent_kg: f64,
        salt: &str,
        salt_kg: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        check_cell_or_lot_empty(b, into)?;
        let parts = take_lot_portions(self, b, &[(solvent, solvent_kg), (salt, salt_kg)])?;
        let elements = &self.chemistry.elements;
        let brine = lots::prepare_brine(&parts[0], &parts[1], b.ambient_temperature_k, elements)
            .map_err(core)?;
        let mass = brine.mass_kg(elements).map_err(core)?;
        b.lots.insert(into.into(), brine);
        let duration_s = params().map_err(core)?.timing.prepare_brine_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_salt(r, ChlorAlkaliEvaluation::PrepareBrine { duration_s });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assemble_diaphragm_cell_op(
        &self,
        b: &mut Bench,
        id: &str,
        anode: (&str, f64),
        cathode: (&str, f64),
        catholyte: (&str, f64),
        anolyte: (&str, f64),
        box_salt: Option<(&str, f64)>,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        check_cell_or_lot_empty(b, id)?;
        let mut requests = vec![anode, cathode, catholyte, anolyte];
        requests.extend(box_salt);
        let parts = take_lot_portions(self, b, &requests)?;
        let elements = &self.chemistry.elements;
        let (charged, _) = Liquor::from_lot(&parts[2], elements).map_err(core)?;
        let catholyte_caustic = charged.oh_mol > 1e-9;
        let cell = DiaphragmCell::new(
            &parts[0],
            &parts[1],
            &parts[2],
            &parts[3],
            parts.get(4),
            params().map_err(core)?.bench.cell_area_m2,
            b.ambient_temperature_k,
            ATMOSPHERIC_PRESSURE_PA,
            elements,
        )
        .map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Diaphragm(Box::new(cell)));
        let duration_s = params().map_err(core)?.timing.assemble_s;
        self.advance(b, duration_s)?;
        for (_, kg) in &requests {
            reading(b, *kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        self.report_salt(
            r,
            ChlorAlkaliEvaluation::Assemble {
                id: id.into(),
                duration_s,
                catholyte_caustic,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_diaphragm_cell_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        anode_gas: &str,
        cathode_gas: Option<&str>,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        let p = params().map_err(core)?;
        if !(current_a.is_finite() && current_a > 0.0 && current_a <= p.bench.max_current_a) {
            return Err(LabError::Invalid("current outside the bench supply".into()));
        }
        if !(duration_s.is_finite() && duration_s > 0.0) {
            return Err(LabError::Invalid("run duration must be positive".into()));
        }
        if cathode_gas == Some(anode_gas) {
            return Err(LabError::Invalid("choose distinct gas collectors".into()));
        }
        check_cell_or_lot_empty(b, anode_gas)?;
        if let Some(id) = cathode_gas {
            check_cell_or_lot_empty(b, id)?;
        }
        let mut cell = match b
            .electro_cells
            .get(cell_id)
            .ok_or_else(|| LabError::MissingVessel(cell_id.into()))?
        {
            ElectroCellSlot::Diaphragm(c) => (**c).clone(),
            _ => {
                return Err(LabError::Invalid(format!(
                    "{cell_id} is not a diaphragm salt cell"
                )));
            }
        };
        let elements = &self.chemistry.elements;
        let report = cell
            .run(current_a, duration_s, temperature_k, elements)
            .map_err(core)?;
        // Nothing passed: say why.
        if report.run_s <= 0.0 {
            return Err(match report.stopped {
                Some(stop) => core(stop.error()),
                None => LabError::Invalid("run duration must be positive".into()),
            });
        }
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::Diaphragm(Box::new(cell)));
        let mut exchange = BTreeMap::new();
        b.lots.insert(anode_gas.into(), report.anode_gas.clone());
        match cathode_gas {
            Some(id) => {
                b.lots.insert(id.into(), report.cathode_gas.clone());
            }
            // The hydrogen goes to the hood.
            None => exchange = drained(&report.cathode_gas, elements)?,
        }
        let total_s = p.timing.heat_s + duration_s;
        self.advance(b, total_s)?;
        reading(
            b,
            report.start_voltage.terminal_v,
            Unit::Volt,
            cell_id,
            VOLTMETER,
            r,
            rng,
        )?;
        reading(
            b,
            report.end_voltage.terminal_v,
            Unit::Volt,
            cell_id,
            VOLTMETER,
            r,
            rng,
        )?;
        reading(b, current_a, Unit::Ampere, cell_id, AMMETER, r, rng)?;
        reading(b, temperature_k, Unit::Kelvin, cell_id, THERMOMETER, r, rng)?;
        if let Some(stop) = report.stopped {
            event(r, cell_id, ChlorAlkaliEvent::SupplyStopped(stop));
        }
        self.report_salt(
            r,
            ChlorAlkaliEvaluation::Run {
                report: Box::new(report),
                atmosphere_exchange_mol: exchange,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn analyse_cell_gas_op(
        &self,
        b: &mut Bench,
        gas_lot: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        let elements = &self.chemistry.elements;
        let gas = b
            .lots
            .get(gas_lot)
            .ok_or_else(|| LabError::MissingVessel(gas_lot.into()))?
            .clone();
        let truth = assay::analyse_gas(
            &gas,
            b.ambient_temperature_k,
            ATMOSPHERIC_PRESSURE_PA,
            elements,
        )
        .map_err(core)?;
        // The sample goes into the reagents; the rest stays in the holder.
        let taken = if truth.sample_share >= 1.0 - 1e-12 {
            b.lots.remove(gas_lot);
            gas
        } else {
            let (taken, rest) = gas.split(truth.sample_share).map_err(core)?;
            b.lots.insert(gas_lot.into(), rest);
            taken
        };
        let drained_mol = drained(&taken, elements)?;
        let duration_s = params().map_err(core)?.timing.analyse_gas_s;
        self.advance(b, duration_s)?;
        for (where_, value) in [
            (GAS_HOLDER, truth.holder_m3),
            (GAS_SAMPLE, truth.sample_m3),
            (GAS_AFTER_CHLORINE, truth.after_chlorine_m3),
            (GAS_AFTER_CARBON_DIOXIDE, truth.after_carbon_dioxide_m3),
            (GAS_AFTER_OXYGEN, truth.after_oxygen_m3),
        ] {
            reading(b, value, Unit::CubicMetre, where_, GAS_BURETTE, r, rng)?;
        }
        reading(
            b,
            b.ambient_temperature_k,
            Unit::Kelvin,
            GAS_HOLDER,
            THERMOMETER,
            r,
            rng,
        )?;
        let readings: Option<Vec<Measurement>> = [
            GAS_SAMPLE,
            GAS_AFTER_CHLORINE,
            GAS_AFTER_CARBON_DIOXIDE,
            GAS_AFTER_OXYGEN,
        ]
        .iter()
        .map(|v| last(r, v).cloned())
        .collect();
        if let Some(m) = readings {
            let (v0, v1, v2, v3) = (m[0].value, m[1].value, m[2].value, m[3].value);
            let f = assay::gas_fractions_from_readings(v0, v1, v2, v3);
            let inv = 1.0 / v0;
            let time = b.elapsed_s;
            let own = |i: usize, f: f64| (&m[i], f);
            for (name, value, parts) in [
                (
                    GAS_CHLORINE_SHARE,
                    f[0],
                    vec![own(0, v1 * inv * inv), own(1, -inv)],
                ),
                (
                    GAS_CARBON_DIOXIDE_SHARE,
                    f[1],
                    vec![own(0, -f[1] * inv), own(1, inv), own(2, -inv)],
                ),
                (
                    GAS_OXYGEN_SHARE,
                    f[2],
                    vec![own(0, -f[2] * inv), own(2, inv), own(3, -inv)],
                ),
                (
                    GAS_RESIDUE_SHARE,
                    f[3],
                    vec![own(0, -f[3] * inv), own(3, inv)],
                ),
            ] {
                derived(r, GAS_SAMPLE, name, (value, Unit::Fraction), &parts, time);
            }
        }
        event(
            r,
            gas_lot,
            ChlorAlkaliEvent::GasResidue {
                burns: truth.residue_burns,
            },
        );
        self.report_salt(
            r,
            ChlorAlkaliEvaluation::AnalyseGas {
                truth,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn titrate_catholyte_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        let electrolysis = self.catholyte_electrolysis(b, lot)?;
        let parts = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let elements = &self.chemistry.elements;
        let truth = assay::titrate_catholyte(&parts[0], elements).map_err(core)?;
        let drained_mol = drained(&parts[0], elements)?;
        let duration_s = params().map_err(core)?.timing.titrate_catholyte_s;
        self.advance(b, duration_s)?;
        if let Some((whole_kg, _)) = &electrolysis {
            reading(
                b,
                *whole_kg,
                Unit::Kilogram,
                CATHOLYTE_WHOLE,
                BALANCE,
                r,
                rng,
            )?;
        }
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        let weighed = last(r, lot).cloned();
        for (where_, name, litres, from_readings) in [
            (
                ALKALI_TITRATION,
                NAOH_FRACTION,
                truth.acid_l,
                assay::sodium_hydroxide_fraction_from_readings
                    as fn(f64, f64) -> Result<f64, chemifacta_core::electro::Error>,
            ),
            (
                CHLORIDE_TITRATION,
                NACL_FRACTION,
                truth.silver_nitrate_l,
                assay::sodium_chloride_fraction_from_readings,
            ),
        ] {
            self.burette_result(
                b,
                where_,
                name,
                litres,
                weighed.as_ref(),
                from_readings,
                r,
                rng,
            )?;
        }
        concentrations(r, b.elapsed_s)?;
        if let Some((_, passed)) = &electrolysis {
            current_efficiency(r, passed, b.elapsed_s)?;
        }
        self.report_salt(
            r,
            ChlorAlkaliEvaluation::TitrateCatholyte {
                truth,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }

    /// ELEC2c: what the current efficiency of the liquor `lot` is read from,
    /// from this bench's own history: its whole mass and, for each run of the
    /// cell it came out of, the ammeter reading and the time the current
    /// flowed (s). `None` unless it is the catholyte of a salt cell charged
    /// without caustic soda, current was passed, and nothing has been taken
    /// from it since.
    fn catholyte_electrolysis(
        &self,
        b: &Bench,
        lot: &str,
    ) -> Result<Option<Electrolysis>, LabError> {
        let Some((apart, cell, out_kg)) = self.steps.iter().enumerate().rev().find_map(|(i, s)| {
            match (&s.operation, disassembled(s)) {
                (
                    Operation::DisassembleElectroCell {
                        cell,
                        catholyte_out: Some(out),
                        ..
                    },
                    Some(kg),
                ) if out == lot => Some((i, cell, kg)),
                _ => None,
            }
        }) else {
            return Ok(None);
        };
        let Some(held) = b.lots.get(lot) else {
            return Ok(None);
        };
        let whole_kg = held.mass_kg(&self.chemistry.elements).map_err(core)?;
        if (whole_kg - out_kg).abs() > 1e-9 {
            return Ok(None);
        }
        let before = &self.steps[..apart];
        let Some(charged) = before.iter().rposition(|s| {
            matches!(&s.operation, Operation::AssembleDiaphragmCell { cell: c, .. } if c == cell)
        }) else {
            return Ok(None);
        };
        if !matches!(
            salt_evaluation(&before[charged]),
            Some(ChlorAlkaliEvaluation::Assemble {
                catholyte_caustic: false,
                ..
            })
        ) {
            return Ok(None);
        }
        let mut passed = Vec::new();
        for s in &before[charged + 1..] {
            if !matches!(&s.operation, Operation::RunDiaphragmCell { cell: c, .. } if c == cell) {
                continue;
            }
            let ammeter = s
                .result
                .measurements
                .iter()
                .find(|m| m.vessel == *cell && m.unit == Unit::Ampere);
            match (ammeter, salt_evaluation(s)) {
                (Some(reading), Some(ChlorAlkaliEvaluation::Run { report, .. })) => {
                    passed.push((reading.clone(), report.run_s));
                }
                _ => return Ok(None),
            }
        }
        Ok((!passed.is_empty()).then_some((whole_kg, passed)))
    }

    /// NOTE2d: the blank of the catholyte titrations: both burettes at the
    /// end point with no liquor, and the results a sample of this mass would
    /// then show (the concentrations worked linearly from nothing). No current
    /// efficiency: its blank is the caustic soda's.
    pub(crate) fn blank_catholyte(
        &self,
        b: &mut Bench,
        sample_kg: f64,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        crate::blank::positive(sample_kg)?;
        self.advance(b, seconds)?;
        for (where_, name, per_litre) in [
            (
                ALKALI_TITRATION,
                NAOH_FRACTION,
                assay::sodium_hydroxide_fraction_from_readings(sample_kg, 1.0).map_err(core)?,
            ),
            (
                CHLORIDE_TITRATION,
                NACL_FRACTION,
                assay::sodium_chloride_fraction_from_readings(sample_kg, 1.0).map_err(core)?,
            ),
        ] {
            self.blank_burette(b, where_, name, per_litre, r, rng)?;
        }
        const STEP: f64 = 1e-6;
        let per_naoh = assay::catholyte_concentrations_from_readings(STEP, 0.0)
            .map_err(core)?
            .0
            / STEP;
        let per_nacl = assay::catholyte_concentrations_from_readings(0.0, STEP)
            .map_err(core)?
            .1
            / STEP;
        for (vessel, fraction, name, per, unit) in [
            (
                ALKALI_TITRATION,
                NAOH_FRACTION,
                NAOH_CONCENTRATION,
                per_naoh,
                Unit::MolPerLitre,
            ),
            (
                CHLORIDE_TITRATION,
                NACL_FRACTION,
                NACL_CONCENTRATION,
                per_nacl,
                Unit::KilogramPerCubicMetre,
            ),
        ] {
            let read = r
                .measurements
                .iter()
                .find(|m| m.instrument == fraction)
                .cloned();
            if let Some(read) = read {
                derived(
                    r,
                    vessel,
                    name,
                    (per * read.value, unit),
                    &[(&read, per)],
                    b.elapsed_s,
                );
            }
        }
        Ok(())
    }

    /// NOTE2d: the blank of the available-chlorine titration.
    pub(crate) fn blank_available_chlorine(
        &self,
        b: &mut Bench,
        sample_kg: f64,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        crate::blank::positive(sample_kg)?;
        let per_litre =
            assay::available_chlorine_from_readings(sample_kg, 1e-3).map_err(core)? * 1e3;
        self.advance(b, seconds)?;
        self.blank_burette(b, BLEACH_TITRATION, AVAILABLE_CHLORINE, per_litre, r, rng)
    }

    /// A burette at nothing and the value `per_litre` of its reading shows.
    fn blank_burette(
        &self,
        b: &Bench,
        where_: &str,
        name: &str,
        per_litre: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        reading(b, 0.0, Unit::CubicMetre, where_, BURETTE, r, rng)?;
        if let Some(titre) = last(r, where_).cloned() {
            let per_m3 = per_litre * 1000.0;
            derived(
                r,
                where_,
                name,
                (per_m3 * titre.value, Unit::Fraction),
                &[(&titre, per_m3)],
                b.elapsed_s,
            );
        }
        Ok(())
    }

    /// NOTE2d: the blank of the cell gas absorption: the four burette
    /// readings with no gas, and the shares of the analysis' own sample.
    pub(crate) fn blank_cell_gas(
        &self,
        b: &mut Bench,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        let sample = params().map_err(core)?.bench.gas_sample_m3;
        self.advance(b, seconds)?;
        let places = [
            GAS_SAMPLE,
            GAS_AFTER_CHLORINE,
            GAS_AFTER_CARBON_DIOXIDE,
            GAS_AFTER_OXYGEN,
        ];
        for where_ in places {
            reading(b, 0.0, Unit::CubicMetre, where_, GAS_BURETTE, r, rng)?;
        }
        let read: Option<Vec<Measurement>> = places.iter().map(|v| last(r, v).cloned()).collect();
        let Some(m) = read else {
            return Ok(());
        };
        let per = 1.0 / sample;
        for (name, from, less) in [
            (GAS_CHLORINE_SHARE, 0, Some(1)),
            (GAS_CARBON_DIOXIDE_SHARE, 1, Some(2)),
            (GAS_OXYGEN_SHARE, 2, Some(3)),
            (GAS_RESIDUE_SHARE, 3, None),
        ] {
            let mut parts = vec![(&m[from], per)];
            let mut value = m[from].value * per;
            if let Some(less) = less {
                parts.push((&m[less], -per));
                value -= m[less].value * per;
            }
            derived(
                r,
                GAS_SAMPLE,
                name,
                (value, Unit::Fraction),
                &parts,
                b.elapsed_s,
            );
        }
        Ok(())
    }

    /// Read the burette (m3) and compute the result from the weighing and it.
    #[allow(clippy::too_many_arguments)]
    fn burette_result(
        &self,
        b: &Bench,
        where_: &str,
        name: &str,
        true_l: f64,
        weighed: Option<&Measurement>,
        from_readings: fn(f64, f64) -> Result<f64, chemifacta_core::electro::Error>,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let resolution_l = params().map_err(core)?.bench.burette_resolution_m3 * 1000.0;
        if true_l < resolution_l {
            event(r, where_, ChlorAlkaliEvent::TitratedAtOnce);
            return Ok(());
        }
        reading(b, true_l * 1e-3, Unit::CubicMetre, where_, BURETTE, r, rng)?;
        let (Some(weighed), Some(titre)) = (weighed, last(r, where_).cloned()) else {
            return Ok(());
        };
        let litres = titre.value * 1000.0;
        let value = from_readings(weighed.value, litres).map_err(core)?;
        let per_m3 = if titre.value != 0.0 {
            value / titre.value
        } else {
            0.0
        };
        derived(
            r,
            where_,
            name,
            (value, Unit::Fraction),
            &[(&titre, per_m3), (weighed, -value / weighed.value)],
            b.elapsed_s,
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn absorb_chlorine_op(
        &self,
        b: &mut Bench,
        lime: &str,
        lime_kg: f64,
        gas: &str,
        temperature_k: f64,
        exposure_s: f64,
        into: &str,
        off_gas: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        if into == off_gas {
            return Err(LabError::Invalid(
                "choose distinct destination containers".into(),
            ));
        }
        check_cell_or_lot_empty(b, into)?;
        check_cell_or_lot_empty(b, off_gas)?;
        let gas_kg = {
            let g = b
                .lots
                .get(gas)
                .ok_or_else(|| LabError::MissingVessel(gas.into()))?;
            g.mass_kg(&self.chemistry.elements).map_err(core)?
        };
        let parts = take_lot_portions(self, b, &[(lime, lime_kg), (gas, gas_kg)])?;
        let elements = &self.chemistry.elements;
        let out = bleach::absorb(
            &parts[0],
            &parts[1],
            bleach::BleachSettings {
                temperature_k,
                exposure_s,
            },
            elements,
        )
        .map_err(core)?;
        let mass = out.product.mass_kg(elements).map_err(core)?;
        b.lots.insert(into.into(), out.product);
        if !out.off_gas.components.is_empty() {
            b.lots.insert(off_gas.into(), out.off_gas);
        }
        let duration_s = params().map_err(core)?.timing.absorb_setup_s + exposure_s;
        self.advance(b, duration_s)?;
        reading(b, lime_kg, Unit::Kilogram, lime, BALANCE, r, rng)?;
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        reading(b, temperature_k, Unit::Kelvin, into, THERMOMETER, r, rng)?;
        self.report_salt(
            r,
            ChlorAlkaliEvaluation::AbsorbChlorine {
                report: out.report,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_available_chlorine_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.chlor_alkali()?;
        let parts = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let elements = &self.chemistry.elements;
        let truth = assay::titrate_bleach(&parts[0], elements).map_err(core)?;
        let drained_mol = drained(&parts[0], elements)?;
        let duration_s = params().map_err(core)?.timing.assay_bleach_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        let weighed = last(r, lot).cloned();
        self.burette_result(
            b,
            BLEACH_TITRATION,
            AVAILABLE_CHLORINE,
            truth.thiosulfate_l,
            weighed.as_ref(),
            assay::available_chlorine_from_readings,
            r,
            rng,
        )?;
        self.report_salt(
            r,
            ChlorAlkaliEvaluation::AssayBleach {
                truth,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}
