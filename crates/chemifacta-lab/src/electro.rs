//! ELEC1b electrochemistry laboratory bench:
//! - Prepare sulfate/KCl solutions from crystalline salts (`PrepareElectroSolution`);
//! - Assemble Daniell cells (`AssembleDaniellCell`) and electrolysis cells
//!   (`AssembleElectrolysisCell`);
//! - Measure open-circuit voltage (`MeasureOpenCircuitVoltage`), discharge single
//!   or series/parallel Daniell banks (`DischargeDaniellBattery`), drive
//!   electrolysis from a Daniell battery bank (`ElectrolyzeWithBattery`) or
//!   bench DC power supply (`ElectrolyzeWithPowerSupply`);
//! - Weigh electrodes (`WeighElectroElectrode`), measure gas burette volume
//!   (`MeasureElectroGasVolume`), disassemble cells (`DisassembleElectroCell`),
//!   and make qualitative observations (`ObserveElectro`).
//!
//! All chemistry stays in `chemifacta_core::electro`. Backend evaluations and
//! hidden concentrations stay in `Warning::Electro`, redacted by `player_view`.
//! Every operation advances the bench clock by [`operation_seconds`] for RT1.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use chemifacta_core::{
    electro::{
        self, ATMOSPHERIC_PRESSURE_PA, Amounts,
        cell::{
            BatteryDischargeReport, BatteryLoadMode, DaniellCell, ElectrolysisCell,
            ElectrolysisDriveMode, ElectrolysisReport, ThermalMode, battery_ocv_and_resistance,
            discharge_battery, electrolyze_with_battery,
        },
        chlor_alkali::{
            DiaphragmCell,
            view::{self as salt_view, ChlorAlkaliLotView, DiaphragmCellView},
        },
        copper_refining::{RefiningCell, RefiningCellView, RefiningLotView},
        gas_volume_dry_m3, gas_volume_wet_m3, lots,
        params::{ELECTRO_SOURCE, PHREEQC_SOURCE, params},
        view::{ElecCellView, ElecLotView, view_daniell_cell, view_electrolysis_cell, view_lot},
    },
    element::ElementTable,
    metallurgy::{Error as CoreError, lot::Lot},
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, model::*};

/// Manifest tag of the ELEC1b electrochemistry bench (replay selects it).
pub const MODEL_TAG: &str = "ELEC1b-electro-USGS-B2131-PHREEQC";

// Bench stock and equipment IDs (opaque; no UI strings here).
pub const ZINC_PLATE: &str = "elec-zinc-plate";
pub const COPPER_PLATE: &str = "elec-copper-plate";
pub const PLATINUM_STRIP: &str = "elec-platinum-strip";
pub const GRAPHITE_ROD: &str = "elec-graphite-rod";
pub const CUSO4_1M: &str = "elec-cuso4-1m";
pub const CUSO4_05M: &str = "elec-cuso4-05m";
pub const CUSO4_005M: &str = "elec-cuso4-005m";
pub const ZNSO4_1M: &str = "elec-znso4-1m";
pub const H2SO4_1M: &str = "elec-h2so4-1m";
pub const NA2SO4_05M: &str = "elec-na2so4-05m";
pub const K2SO4_05M: &str = "elec-k2so4-05m";
pub const KCL_1M: &str = "elec-kcl-1m";
pub const WATER: &str = "elec-water";
pub const CHALCANTHITE: &str = "elec-chalcanthite";
pub const GOSLARITE: &str = "elec-goslarite";

pub const VOLTMETER: &str = "elec-voltmeter";
pub const AMMETER: &str = "elec-ammeter";
pub const BALANCE: &str = "elec-balance";
pub const THERMOMETER: &str = "elec-thermometer";
pub const GAS_BURETTE: &str = "elec-gas-burette";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElectrodeSide {
    Anode,
    Cathode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ElectroCellSlot {
    Daniell(Box<DaniellCell>),
    Electrolysis(Box<ElectrolysisCell>),
    /// ELEC2b: the diaphragm salt cell.
    Diaphragm(Box<DiaphragmCell>),
    /// ELEC3b: the copper refining cell.
    Refining(Box<RefiningCell>),
    /// MET2a: the wet copper tank.
    WetCopper(Box<chemifacta_core::copper_wet::WetTank>),
    /// MET2b: the copper fire-refining hearth.
    CopperFire(Box<chemifacta_core::copper_fire::FireHearth>),
    /// ADV1b: the lead-acid accumulator.
    Accumulator(Box<chemifacta_core::electro::lead_acid::AccumulatorCell>),
    /// ELEC4b: the aluminium cell.
    Smelter(Box<chemifacta_core::electro::aluminium::SmelterCell>),
    /// ADV1c: a coated sheet of paper or glass, or a silver mirror plate.
    Photo(Box<chemifacta_core::photo::PhotoSheet>),
    /// ADV1f: the Leclanche dry cell.
    DryCell(Box<chemifacta_core::electro::leclanche::DryCell>),
    /// ADV1f-2: the nickel-iron cell.
    NickelIron(Box<chemifacta_core::electro::nickel_iron::NickelIronCell>),
    /// ADV1f-3: a batch of silver bromide emulsion in gelatin.
    Emulsion(Box<chemifacta_core::photo::Emulsion>),
}

/// ADV1f-3: gelatin has no reported composition; its mass is conserved like an element, as the
/// unresolved parts of the lots are.
fn gelatin(out: &mut BTreeMap<String, f64>, kg: f64) {
    let key = format!("unresolved:{}", chemifacta_core::photo::species::GELATIN);
    *out.entry(key).or_insert(0.0) += kg;
}

impl ElectroCellSlot {
    pub fn element_mol(&self, elements: &ElementTable) -> Result<BTreeMap<String, f64>, CoreError> {
        let mut out = BTreeMap::new();
        let lots: Vec<&Lot> = match self {
            Self::Daniell(c) => vec![&c.anode, &c.cathode, &c.anolyte, &c.catholyte],
            Self::Electrolysis(c) => vec![&c.anode, &c.cathode, &c.bath],
            Self::Diaphragm(c) => return c.element_mol(elements),
            Self::Refining(c) => return c.element_mol(elements),
            Self::WetCopper(c) => return c.element_mol(elements),
            Self::CopperFire(c) => return Ok(c.element_mol()),
            Self::Accumulator(c) => return c.element_mol(elements),
            Self::Smelter(c) => return c.element_mol(elements),
            Self::Photo(c) => {
                let mut out = c.total().element_mol(elements)?;
                if let Some(layer) = &c.layer {
                    gelatin(&mut out, layer.gelatin_kg);
                }
                return Ok(out);
            }
            Self::DryCell(c) => return c.element_mol(elements),
            Self::NickelIron(c) => return c.element_mol(elements),
            Self::Emulsion(c) => {
                let mut out = c.inv.element_mol(elements)?;
                gelatin(&mut out, c.gelatin_kg);
                return Ok(out);
            }
        };
        for lot in lots {
            for (k, v) in lot.element_mol(elements)? {
                *out.entry(k).or_insert(0.0) += v;
            }
        }
        Ok(out)
    }

    pub fn charge(&self, elements: &ElementTable) -> Result<f64, CoreError> {
        match self {
            Self::Daniell(c) => Ok(c.anode.charge(elements)?
                + c.cathode.charge(elements)?
                + c.anolyte.charge(elements)?
                + c.catholyte.charge(elements)?),
            Self::Electrolysis(c) => Ok(c.anode.charge(elements)?
                + c.cathode.charge(elements)?
                + c.bath.charge(elements)?),
            Self::Diaphragm(c) => c.charge(elements),
            Self::Refining(c) => c.charge(elements),
            Self::WetCopper(c) => c.charge(elements),
            Self::CopperFire(_) => Ok(0.0),
            Self::Accumulator(c) => c.charge(elements),
            Self::Smelter(c) => c.charge(elements),
            Self::Photo(c) => Ok(c.total().net_charge()),
            Self::DryCell(c) => c.charge(elements),
            Self::NickelIron(c) => c.charge(elements),
            Self::Emulsion(c) => Ok(c.inv.net_charge()),
        }
    }

    pub fn validate(&self, elements: &ElementTable) -> Result<(), CoreError> {
        match self {
            Self::Daniell(c) => {
                c.anode.validate(elements)?;
                c.cathode.validate(elements)?;
                c.anolyte.validate(elements)?;
                c.catholyte.validate(elements)?;
            }
            Self::Electrolysis(c) => {
                c.anode.validate(elements)?;
                c.cathode.validate(elements)?;
                c.bath.validate(elements)?;
            }
            Self::Diaphragm(c) => c.validate(elements)?,
            Self::Refining(c) => c.validate(elements)?,
            Self::WetCopper(c) => c.validate(elements)?,
            Self::CopperFire(c) => c.validate(elements)?,
            Self::Accumulator(c) => c.validate(elements)?,
            Self::Smelter(c) => c.validate(elements)?,
            Self::Photo(c) => c.lot().validate(elements)?,
            Self::DryCell(c) => c.validate(elements)?,
            Self::NickelIron(c) => c.validate(elements)?,
            Self::Emulsion(c) => c.inv.lot("", "").validate(elements)?,
        }
        Ok(())
    }
}

/// Player-visible qualitative observations on the electrochemistry bench.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ElectroObservation {
    Lot(ElecLotView),
    Cell(ElecCellView),
    /// ELEC2b: the salt cell, a lot of its materials, or something seen while
    /// working with it.
    DiaphragmCell(DiaphragmCellView),
    SaltLot(ChlorAlkaliLotView),
    SaltEvent(crate::chlor_alkali::ChlorAlkaliEvent),
    /// ELEC3b: the refining cell, a lot of its materials, or something seen
    /// while working with it.
    RefiningCell(RefiningCellView),
    RefiningLot(RefiningLotView),
    RefiningEvent(crate::copper_refining::RefiningEvent),
    /// MET2a: the wet copper tank, a lot of its materials, or something seen
    /// while working with it.
    WetCopperTank(chemifacta_core::copper_wet::WetTankView),
    WetCopperLot(chemifacta_core::copper_wet::WetLotView),
    WetCopperEvent(crate::copper_wet::WetCopperEvent),
    /// MET2b: the fire-refining hearth.
    CopperFireHearth(chemifacta_core::copper_fire::HearthView),
    /// ADV1b: the lead-acid cell, a lot of its materials, or something seen while
    /// working with it.
    AccumulatorCell(chemifacta_core::electro::lead_acid::view::AccumulatorCellView),
    AccumulatorLot(chemifacta_core::electro::lead_acid::view::AccumulatorLotView),
    AccumulatorEvent(crate::lead_acid::AccumulatorEvent),
    /// ELEC4b: the aluminium cell, a lot of its materials, or something seen while
    /// working with it.
    SmelterCell(chemifacta_core::electro::aluminium::view::SmelterCellView),
    SmelterLot(chemifacta_core::electro::aluminium::view::SmelterLotView),
    SmelterEvent(crate::aluminium::SmelterEvent),
    /// ELEC4d: a lot of the Bayer process.
    BayerLot(chemifacta_core::bayer::view::BayerLotView),
    /// ELEC4e: a lot of the anode and fluoride bench.
    PotMaterialsLot(crate::potmaterials::PotMaterialsView),
    /// ADV1c: a sheet, a liquid of the photographic bench, or something seen working with them.
    PhotoSheet(chemifacta_core::photo::view::SheetView),
    PhotoLot(chemifacta_core::photo::view::LiquidView),
    PhotoEvent(crate::photo::PhotoEvent),
    /// ADV1f-4: a lot of the cuprous oxide bench, or the signs of a test tube.
    CuprousLot(chemifacta_core::cuprous::view::CuprousLook),
    /// FERM3: how a lot of the provisions bench looks, and the sign of a test.
    ProvisionLot(crate::provisions::ProvisionLook),
    ProvisionSign(crate::provisions::ProvisionSign),
    CopperTest(crate::cuprous::CopperTestSeen),
    /// ADV1d: a lot of the silicon bench, or something seen working with it.
    SiliconLot(chemifacta_core::silicon::view::SiliconLotView),
    SiliconEvent(crate::silicon::SiliconEvent),
    /// ADV1f: the dry cell, a lot of its materials, or something seen while
    /// working with it.
    DryCell(chemifacta_core::electro::leclanche::view::DryCellView),
    DryCellLot(chemifacta_core::electro::leclanche::view::DryCellLotView),
    DryCellEvent(crate::leclanche::DryCellEvent),
    /// ADV1f-2: the nickel-iron cell, a lot of the nickel bench, or something seen working
    /// with them.
    NickelIron(chemifacta_core::electro::nickel_iron::view::NickelIronView),
    NickelLot(chemifacta_core::electro::nickel_iron::view::NickelLotView),
    NickelEvent(crate::nickel::NickelEvent),
    /// ADV1f-3: an emulsion, or a lot of the bromine and dry-plate work.
    Emulsion(chemifacta_core::photo::view::EmulsionView),
    DryPlateLot(chemifacta_core::photo::view::DryPlateLook),
}

/// Backend evaluation truth (redacted from `StepResult::player_view`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ElectroEvaluation {
    /// FERM3 the provisions bench.
    Provision(Box<crate::provisions::ProvisionEvaluation>),
    PrepareSolution {
        duration_s: f64,
    },
    AssembleDaniell {
        id: String,
        ocv_v: f64,
        internal_resistance_ohm: f64,
        duration_s: f64,
    },
    AssembleElectrolysis {
        id: String,
        duration_s: f64,
    },
    MeasureOcv {
        ocv_v: f64,
        equivalent_resistance_ohm: f64,
        duration_s: f64,
    },
    DischargeBattery {
        report: Box<BatteryDischargeReport>,
        duration_s: f64,
    },
    ElectrolyzeWithBattery {
        report: Box<ElectrolysisReport>,
        battery: Box<BatteryDischargeReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    ElectrolyzeWithPowerSupply {
        report: Box<ElectrolysisReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    WeighElectrode {
        side: ElectrodeSide,
        mass_kg: f64,
        duration_s: f64,
    },
    MeasureGasVolume {
        volume_dry_m3: f64,
        volume_wet_m3: f64,
        duration_s: f64,
    },
    DisassembleCell {
        id: String,
        duration_s: f64,
        /// ELEC2c: the salt cell's catholyte as it came out, kg (the current
        /// efficiency is read only while nothing has been taken from it).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        catholyte_kg: Option<f64>,
    },
    Observe {
        duration_s: f64,
    },
    /// ELEC2b salt cell, analyses and bleaching powder.
    ChlorAlkali(Box<crate::chlor_alkali::ChlorAlkaliEvaluation>),
    /// ELEC3b refining cell and its analyses.
    CopperRefining(Box<crate::copper_refining::RefiningEvaluation>),
    /// MET2a wet copper tank and its analyses.
    WetCopper(Box<crate::copper_wet::WetCopperEvaluation>),
    /// MET2b copper fire-refining hearth and its analyses.
    CopperFire(Box<crate::copper_fire::CopperFireEvaluation>),
    /// ADV1b lead-acid accumulator and its analyses.
    LeadAcid(Box<crate::lead_acid::AccumulatorEvaluation>),
    /// ELEC4b aluminium cell and its analyses.
    Aluminium(Box<crate::aluminium::SmelterEvaluation>),
    /// ELEC4d Bayer process and its analyses.
    Bayer(Box<crate::bayer::BayerEvaluation>),
    /// ELEC4e carbon anodes, hydrofluoric acid and synthetic fluorides.
    PotMaterials(Box<crate::potmaterials::PotMaterialsEvaluation>),
    /// ADV1c photographic silver chloride, silver mirror and silver recovery.
    Photo(Box<crate::photo::PhotoEvaluation>),
    /// ADV1f-4 cuprous oxide.
    Cuprous(Box<crate::cuprous::CuprousEvaluation>),
    /// ADV1d electric-furnace silicon, its assay, chlorination and rectification.
    Silicon(Box<crate::silicon::SiliconEvaluation>),
    /// ADV1f Leclanche dry cell and the ore analysis.
    Leclanche(Box<crate::leclanche::DryCellEvaluation>),
    /// ADV1f-2 nickel furnaces, hydroxide, nickel-iron cell and analysis.
    Nickel(Box<crate::nickel::NickelEvaluation>),
}

impl ElectroEvaluation {
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::ElectrolyzeWithBattery {
                atmosphere_exchange_mol,
                ..
            }
            | Self::ElectrolyzeWithPowerSupply {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::ChlorAlkali(e) => e.atmosphere_exchange(),
            Self::CopperRefining(e) => e.atmosphere_exchange(),
            Self::WetCopper(e) => e.atmosphere_exchange(),
            Self::CopperFire(e) => e.atmosphere_exchange(),
            Self::LeadAcid(e) => e.atmosphere_exchange(),
            Self::Aluminium(e) => e.atmosphere_exchange(),
            Self::Bayer(e) => e.atmosphere_exchange(),
            Self::PotMaterials(e) => e.atmosphere_exchange(),
            Self::Photo(e) => e.atmosphere_exchange(),
            Self::Cuprous(e) => e.atmosphere_exchange(),
            Self::Provision(e) => e.atmosphere_exchange(),
            Self::Silicon(e) => e.atmosphere_exchange(),
            Self::Leclanche(e) => e.atmosphere_exchange(),
            Self::Nickel(e) => e.atmosphere_exchange(),
            _ => BTreeMap::new(),
        }
    }
}

pub(crate) fn core(e: CoreError) -> LabError {
    match e {
        CoreError::Input(m) | CoreError::Range(m) | CoreError::Solve(m) => {
            LabError::Invalid(m.to_owned())
        }
        CoreError::Data(m) | CoreError::Balance(m) => LabError::Chemistry(m),
    }
}

fn check_duration(s: f64) -> Result<f64, LabError> {
    if s.is_finite() && s >= 0.0 {
        Ok(s)
    } else {
        Err(LabError::Invalid(
            "duration must be finite and nonnegative".into(),
        ))
    }
}

/// Time an ELEC1b operation needs on the bench, s, for the RT1 research-time
/// model. Returns `None` for non-ELEC1b operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let s = match op {
        Operation::PrepareElectroSolution { .. } => Ok(t.prepare_solution_s),
        Operation::AssembleDaniellCell { .. } | Operation::AssembleElectrolysisCell { .. } => {
            Ok(t.assemble_cell_s)
        }
        Operation::MeasureOpenCircuitVoltage { .. } => Ok(t.measure_voltage_s),
        Operation::DischargeDaniellBattery { duration_s, .. } => {
            check_duration(*duration_s).map(|d| d + t.measure_voltage_s)
        }
        Operation::ElectrolyzeWithBattery { duration_s, .. }
        | Operation::ElectrolyzeWithPowerSupply { duration_s, .. } => {
            check_duration(*duration_s).map(|d| d + t.measure_voltage_s)
        }
        Operation::WeighElectroElectrode { .. } => Ok(t.weigh_electrode_s),
        Operation::MeasureElectroGasVolume { .. } => Ok(t.measure_gas_volume_s),
        Operation::DisassembleElectroCell { .. } => Ok(t.disassemble_cell_s),
        Operation::ObserveElectro { .. } => Ok(t.observe_s),
        _ => return None,
    };
    s.ok()
}

pub(crate) fn data_fingerprint() -> String {
    let hash = ELECTRO_SOURCE
        .bytes()
        .chain([0])
        .chain(PHREEQC_SOURCE.bytes())
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ELEC1b-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

pub fn standard_bench() -> Result<Bench, LabError> {
    let mut bench = Bench::default();
    let stocks = lots::standard_stocks(elements()?).map_err(core)?;
    for (id, lot) in [
        ZINC_PLATE,
        COPPER_PLATE,
        PLATINUM_STRIP,
        GRAPHITE_ROD,
        CUSO4_1M,
        CUSO4_05M,
        CUSO4_005M,
        ZNSO4_1M,
        H2SO4_1M,
        NA2SO4_05M,
        K2SO4_05M,
        KCL_1M,
        WATER,
        CHALCANTHITE,
        GOSLARITE,
    ]
    .into_iter()
    .zip(stocks)
    {
        bench.lots.insert(id.into(), lot);
    }
    let inst = &params().map_err(core)?.instruments;
    bench.instruments.insert(
        VOLTMETER.into(),
        Instrument {
            kind: InstrumentKind::Voltmeter,
            resolution: inst.voltmeter_resolution_v,
            random_half_width: inst.voltmeter_half_width_v,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: inst.voltmeter_uncalibrated_bias_v,
        },
    );
    bench.instruments.insert(
        AMMETER.into(),
        Instrument {
            kind: InstrumentKind::Ammeter,
            resolution: inst.ammeter_resolution_a,
            random_half_width: inst.ammeter_half_width_a,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: inst.ammeter_uncalibrated_bias_a,
        },
    );
    bench.instruments.insert(
        BALANCE.into(),
        Instrument {
            kind: InstrumentKind::Balance,
            resolution: inst.balance_resolution_kg,
            random_half_width: inst.balance_half_width_kg,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    bench.instruments.insert(
        THERMOMETER.into(),
        Instrument {
            kind: InstrumentKind::Thermometer,
            resolution: inst.thermometer_resolution_k,
            random_half_width: inst.thermometer_half_width_k,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    bench.instruments.insert(
        GAS_BURETTE.into(),
        Instrument {
            kind: InstrumentKind::Volume,
            resolution: inst.gas_burette_resolution_m3,
            random_half_width: inst.gas_burette_half_width_m3,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    Ok(bench)
}

pub fn electro_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_electro(standard_bench()?, seed)
}

/// ELEC1c 「電気の実験」: the standard bench with the voltmeter and the
/// ammeter not yet calibrated (they read with their uncalibrated bias until
/// the player calibrates them).
pub fn panel_bench() -> Result<Bench, LabError> {
    let mut bench = standard_bench()?;
    for id in [VOLTMETER, AMMETER] {
        if let Some(meter) = bench.instruments.get_mut(id) {
            meter.calibration = Calibration::Uncalibrated;
        }
    }
    Ok(bench)
}

/// ELEC1c: the electricity panel's laboratory ([`panel_bench`]).
pub fn panel_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_electro(panel_bench()?, seed)
}

pub(crate) fn reading(
    b: &Bench,
    truth: f64,
    unit: Unit,
    target: &str,
    instrument: &str,
    r: &mut StepResult,
    rng: &mut u64,
) -> Result<(), LabError> {
    if let Some(i) = b.instruments.get(instrument) {
        if i.calibration == Calibration::Uncalibrated
            && !r.warnings.contains(&Warning::UncalibratedInstrument)
        {
            r.warnings.push(Warning::UncalibratedInstrument);
        }
        r.measurements.push(crate::instruments::measure(
            truth,
            unit,
            target,
            instrument,
            b.elapsed_s,
            i,
            rng,
        )?);
    }
    Ok(())
}

fn validate_cell_ids(strings: &[Vec<String>]) -> Result<(), LabError> {
    if strings.is_empty() || strings.iter().any(|s| s.is_empty()) {
        return Err(LabError::Invalid(
            "battery bank requires at least one non-empty series string".into(),
        ));
    }
    let mut seen = BTreeSet::new();
    for s in strings {
        for id in s {
            if !seen.insert(id.clone()) {
                return Err(LabError::Invalid(format!(
                    "duplicate cell {id} in battery circuit"
                )));
            }
        }
    }
    Ok(())
}

fn remove_and_build_bank(
    b: &Bench,
    strings: &[Vec<String>],
) -> Result<Vec<Vec<DaniellCell>>, LabError> {
    validate_cell_ids(strings)?;
    let mut bank = Vec::with_capacity(strings.len());
    for s in strings {
        let mut row = Vec::with_capacity(s.len());
        for id in s {
            let slot = b
                .electro_cells
                .get(id)
                .ok_or_else(|| LabError::MissingVessel(id.clone()))?;
            match slot {
                ElectroCellSlot::Daniell(c) => row.push((**c).clone()),
                ElectroCellSlot::Electrolysis(_)
                | ElectroCellSlot::Diaphragm(_)
                | ElectroCellSlot::Refining(_)
                | ElectroCellSlot::WetCopper(_)
                | ElectroCellSlot::Accumulator(_)
                | ElectroCellSlot::Smelter(_)
                | ElectroCellSlot::Photo(_)
                | ElectroCellSlot::DryCell(_)
                | ElectroCellSlot::NickelIron(_)
                | ElectroCellSlot::Emulsion(_)
                | ElectroCellSlot::CopperFire(_) => {
                    return Err(LabError::Invalid(format!(
                        "cell {id} is an electrolysis cell, not a Daniell battery cell"
                    )));
                }
            }
        }
        bank.push(row);
    }
    Ok(bank)
}

fn commit_bank(b: &mut Bench, strings: &[Vec<String>], updated: Vec<Vec<DaniellCell>>) {
    for (ids, cells) in strings.iter().zip(updated) {
        for (id, cell) in ids.iter().zip(cells) {
            b.electro_cells
                .insert(id.clone(), ElectroCellSlot::Daniell(Box::new(cell)));
        }
    }
}

pub(crate) fn take_lot_portions(
    lab: &Lab,
    b: &mut Bench,
    requests: &[(&str, f64)],
) -> Result<Vec<Lot>, LabError> {
    // Reject selecting the same stock twice if combined mass exceeds it, by sequential removal on a clone!
    let mut staged_lots = b.lots.clone();
    let elements = &lab.chemistry.elements;
    let mut taken = Vec::with_capacity(requests.len());
    for &(id, mass_kg) in requests {
        let source = staged_lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?
            .clone();
        let avail = source.mass_kg(elements).map_err(core)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) || mass_kg > avail + 1e-12 {
            return Err(LabError::Invalid("requested mass exceeds the lot".into()));
        }
        if (mass_kg - avail).abs() <= 1e-12 {
            staged_lots.remove(id);
            taken.push(source);
        } else {
            let (part, rest) = source.split(mass_kg / avail).map_err(core)?;
            staged_lots.insert(id.into(), rest);
            taken.push(part);
        }
    }
    b.lots = staged_lots;
    Ok(taken)
}

pub(crate) fn check_cell_or_lot_empty(b: &Bench, id: &str) -> Result<(), LabError> {
    if b.lots.contains_key(id) || b.vessels.contains_key(id) || b.electro_cells.contains_key(id) {
        return Err(LabError::Invalid(format!("container {id} is not empty")));
    }
    Ok(())
}

impl Lab {
    pub fn new_electro(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.metallurgy_mode = true;
        lab.electro_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-9-electro".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        let elements = &lab.chemistry.elements;
        for lot in lab.state.lots.values() {
            lot.validate(elements).map_err(core)?;
        }
        for cell in lab.state.electro_cells.values() {
            cell.validate(elements).map_err(core)?;
        }
        Ok(lab)
    }

    fn electro(&self) -> Result<(), LabError> {
        if self.electro_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_electro for the electrochemistry apparatus".into(),
            ))
        }
    }

    fn report_electro(&self, r: &mut StepResult, e: ElectroEvaluation) {
        r.warnings.push(Warning::Electro(Box::new(e)));
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_electro_solution_op(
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
        self.electro()?;
        check_cell_or_lot_empty(b, into)?;
        let parts = take_lot_portions(self, b, &[(solvent, solvent_kg), (salt, salt_kg)])?;
        let elements = &self.chemistry.elements;
        let product =
            lots::dissolve_sulfate_crystal(&parts[0], &parts[1], elements).map_err(core)?;
        let mass = product.mass_kg(elements).map_err(core)?;
        b.lots.insert(into.into(), product);
        let duration_s = params().map_err(core)?.timing.prepare_solution_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_electro(r, ElectroEvaluation::PrepareSolution { duration_s });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assemble_daniell_cell_op(
        &self,
        b: &mut Bench,
        id: &str,
        zinc_stock: &str,
        zinc_kg: f64,
        copper_stock: &str,
        copper_kg: f64,
        anolyte_stock: &str,
        anolyte_kg: f64,
        catholyte_stock: &str,
        catholyte_kg: f64,
        area_m2: f64,
        gap_m: f64,
        diaphragm_ohm: f64,
        thermal_mode: ThermalMode,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.electro()?;
        check_cell_or_lot_empty(b, id)?;
        let parts = take_lot_portions(
            self,
            b,
            &[
                (zinc_stock, zinc_kg),
                (copper_stock, copper_kg),
                (anolyte_stock, anolyte_kg),
                (catholyte_stock, catholyte_kg),
            ],
        )?;
        let elements = &self.chemistry.elements;
        let cell = DaniellCell::new(
            parts[0].clone(),
            parts[1].clone(),
            parts[2].clone(),
            parts[3].clone(),
            area_m2,
            gap_m,
            diaphragm_ohm,
            b.ambient_temperature_k,
            ATMOSPHERIC_PRESSURE_PA,
            thermal_mode,
            elements,
        )
        .map_err(core)?;
        let ocv_v = cell.open_circuit_voltage(elements).map_err(core)?;
        let internal_resistance_ohm = cell.internal_resistance_ohm(elements).map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Daniell(Box::new(cell)));
        let duration_s = params().map_err(core)?.timing.assemble_cell_s;
        self.advance(b, duration_s)?;
        reading(b, zinc_kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        reading(b, copper_kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        reading(b, ocv_v, Unit::Volt, id, VOLTMETER, r, rng)?;
        self.report_electro(
            r,
            ElectroEvaluation::AssembleDaniell {
                id: id.into(),
                ocv_v,
                internal_resistance_ohm,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assemble_electrolysis_cell_op(
        &self,
        b: &mut Bench,
        id: &str,
        anode_stock: &str,
        anode_kg: f64,
        cathode_stock: &str,
        cathode_kg: f64,
        bath_stock: &str,
        bath_kg: f64,
        area_m2: f64,
        gap_m: f64,
        stirred: bool,
        thermal_mode: ThermalMode,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.electro()?;
        check_cell_or_lot_empty(b, id)?;
        let parts = take_lot_portions(
            self,
            b,
            &[
                (anode_stock, anode_kg),
                (cathode_stock, cathode_kg),
                (bath_stock, bath_kg),
            ],
        )?;
        let elements = &self.chemistry.elements;
        let diaphragm_ohm = params()
            .map_err(core)?
            .cell_defaults
            .electrolysis_diaphragm_ohm;
        let cell = ElectrolysisCell::new(
            parts[0].clone(),
            parts[1].clone(),
            parts[2].clone(),
            area_m2,
            gap_m,
            diaphragm_ohm,
            b.ambient_temperature_k,
            ATMOSPHERIC_PRESSURE_PA,
            stirred,
            thermal_mode,
            elements,
        )
        .map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Electrolysis(Box::new(cell)));
        let duration_s = params().map_err(core)?.timing.assemble_cell_s;
        self.advance(b, duration_s)?;
        reading(b, anode_kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        reading(b, cathode_kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        self.report_electro(
            r,
            ElectroEvaluation::AssembleElectrolysis {
                id: id.into(),
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn measure_open_circuit_voltage_op(
        &self,
        b: &mut Bench,
        strings: &[Vec<String>],
        wiring_ohm: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.electro()?;
        let bank = remove_and_build_bank(b, strings)?;
        let elements = &self.chemistry.elements;
        let (ocv_v, equivalent_resistance_ohm, _) =
            battery_ocv_and_resistance(&bank, wiring_ohm, elements).map_err(core)?;
        let label = strings[0][0].clone();
        let duration_s = params().map_err(core)?.timing.measure_voltage_s;
        self.advance(b, duration_s)?;
        reading(b, ocv_v, Unit::Volt, &label, VOLTMETER, r, rng)?;
        self.report_electro(
            r,
            ElectroEvaluation::MeasureOcv {
                ocv_v,
                equivalent_resistance_ohm,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn discharge_daniell_battery_op(
        &self,
        b: &mut Bench,
        strings: &[Vec<String>],
        wiring_ohm: f64,
        load_mode: BatteryLoadMode,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.electro()?;
        check_duration(duration_s)?;
        let mut bank = remove_and_build_bank(b, strings)?;
        let elements = &self.chemistry.elements;
        let rep = discharge_battery(&mut bank, wiring_ohm, load_mode, duration_s, elements)
            .map_err(core)?;
        commit_bank(b, strings, bank);
        let total_step_s = duration_s + params().map_err(core)?.timing.measure_voltage_s;
        self.advance(b, total_step_s)?;
        let label = &strings[0][0];
        reading(
            b,
            rep.terminal_voltage_v,
            Unit::Volt,
            label,
            VOLTMETER,
            r,
            rng,
        )?;
        reading(b, rep.total_current_a, Unit::Ampere, label, AMMETER, r, rng)?;
        reading(
            b,
            rep.average_temperature_k,
            Unit::Kelvin,
            label,
            THERMOMETER,
            r,
            rng,
        )?;
        self.report_electro(
            r,
            ElectroEvaluation::DischargeBattery {
                report: Box::new(rep),
                duration_s: total_step_s,
            },
        );
        Ok(())
    }

    fn collect_or_vent_gas(
        b: &mut Bench,
        collector: Option<&str>,
        gas_lot: &Lot,
        mol: f64,
        formula: &str,
        exchange: &mut BTreeMap<String, f64>,
        elements: &ElementTable,
    ) -> Result<(), LabError> {
        if mol <= 0.0 {
            return Ok(());
        }
        if let Some(id) = collector {
            check_cell_or_lot_empty(b, id)?;
            b.lots.insert(id.into(), gas_lot.clone());
        } else {
            let mut single = BTreeMap::new();
            single.insert(formula.to_owned(), mol);
            for (el, n) in electro::element_mol_of(&single, elements).map_err(core)? {
                *exchange.entry(el).or_insert(0.0) -= n;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn electrolyze_with_battery_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        strings: &[Vec<String>],
        wiring_ohm: f64,
        duration_s: f64,
        h2_collector: Option<&str>,
        o2_collector: Option<&str>,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.electro()?;
        check_duration(duration_s)?;
        let mut cell = match b
            .electro_cells
            .get(cell_id)
            .ok_or_else(|| LabError::MissingVessel(cell_id.into()))?
        {
            ElectroCellSlot::Electrolysis(c) => (**c).clone(),
            ElectroCellSlot::Daniell(_)
            | ElectroCellSlot::Diaphragm(_)
            | ElectroCellSlot::Refining(_)
            | ElectroCellSlot::WetCopper(_)
            | ElectroCellSlot::Accumulator(_)
            | ElectroCellSlot::Smelter(_)
            | ElectroCellSlot::Photo(_)
            | ElectroCellSlot::DryCell(_)
            | ElectroCellSlot::NickelIron(_)
            | ElectroCellSlot::Emulsion(_)
            | ElectroCellSlot::CopperFire(_) => {
                return Err(LabError::Invalid(
                    "target electrolysis container must be an electrolysis cell".into(),
                ));
            }
        };
        if let (Some(a), Some(c)) = (h2_collector, o2_collector)
            && a == c
        {
            return Err(LabError::Invalid("choose distinct gas collectors".into()));
        }
        if let Some(id) = h2_collector {
            check_cell_or_lot_empty(b, id)?;
        }
        if let Some(id) = o2_collector {
            check_cell_or_lot_empty(b, id)?;
        }
        let mut bank = remove_and_build_bank(b, strings)?;
        let elements = &self.chemistry.elements;
        let (rep, bat) =
            electrolyze_with_battery(&mut cell, &mut bank, wiring_ohm, duration_s, elements)
                .map_err(core)?;
        commit_bank(b, strings, bank);
        b.electro_cells.insert(
            cell_id.into(),
            ElectroCellSlot::Electrolysis(Box::new(cell)),
        );
        let mut exchange = BTreeMap::new();
        Self::collect_or_vent_gas(
            b,
            h2_collector,
            &rep.h2_gas,
            rep.h2_evolved_mol,
            "H2",
            &mut exchange,
            elements,
        )?;
        Self::collect_or_vent_gas(
            b,
            o2_collector,
            &rep.o2_gas,
            rep.o2_evolved_mol,
            "O2",
            &mut exchange,
            elements,
        )?;
        let total_step_s = duration_s + params().map_err(core)?.timing.measure_voltage_s;
        self.advance(b, total_step_s)?;
        reading(
            b,
            rep.terminal_voltage_v,
            Unit::Volt,
            cell_id,
            VOLTMETER,
            r,
            rng,
        )?;
        reading(b, rep.current_a, Unit::Ampere, cell_id, AMMETER, r, rng)?;
        reading(
            b,
            rep.final_temperature_k,
            Unit::Kelvin,
            cell_id,
            THERMOMETER,
            r,
            rng,
        )?;
        self.report_electro(
            r,
            ElectroEvaluation::ElectrolyzeWithBattery {
                report: Box::new(rep),
                battery: Box::new(bat),
                atmosphere_exchange_mol: exchange,
                duration_s: total_step_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn electrolyze_with_power_supply_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        drive: ElectrolysisDriveMode,
        duration_s: f64,
        h2_collector: Option<&str>,
        o2_collector: Option<&str>,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.electro()?;
        check_duration(duration_s)?;
        let mut cell = match b
            .electro_cells
            .get(cell_id)
            .ok_or_else(|| LabError::MissingVessel(cell_id.into()))?
        {
            ElectroCellSlot::Electrolysis(c) => (**c).clone(),
            ElectroCellSlot::Daniell(_)
            | ElectroCellSlot::Diaphragm(_)
            | ElectroCellSlot::Refining(_)
            | ElectroCellSlot::WetCopper(_)
            | ElectroCellSlot::Accumulator(_)
            | ElectroCellSlot::Smelter(_)
            | ElectroCellSlot::Photo(_)
            | ElectroCellSlot::DryCell(_)
            | ElectroCellSlot::NickelIron(_)
            | ElectroCellSlot::Emulsion(_)
            | ElectroCellSlot::CopperFire(_) => {
                return Err(LabError::Invalid(
                    "target electrolysis container must be an electrolysis cell".into(),
                ));
            }
        };
        if let (Some(a), Some(c)) = (h2_collector, o2_collector)
            && a == c
        {
            return Err(LabError::Invalid("choose distinct gas collectors".into()));
        }
        if let Some(id) = h2_collector {
            check_cell_or_lot_empty(b, id)?;
        }
        if let Some(id) = o2_collector {
            check_cell_or_lot_empty(b, id)?;
        }
        let elements = &self.chemistry.elements;
        let rep = cell.run(drive, duration_s, elements).map_err(core)?;
        b.electro_cells.insert(
            cell_id.into(),
            ElectroCellSlot::Electrolysis(Box::new(cell)),
        );
        let mut exchange = BTreeMap::new();
        Self::collect_or_vent_gas(
            b,
            h2_collector,
            &rep.h2_gas,
            rep.h2_evolved_mol,
            "H2",
            &mut exchange,
            elements,
        )?;
        Self::collect_or_vent_gas(
            b,
            o2_collector,
            &rep.o2_gas,
            rep.o2_evolved_mol,
            "O2",
            &mut exchange,
            elements,
        )?;
        let total_step_s = duration_s + params().map_err(core)?.timing.measure_voltage_s;
        self.advance(b, total_step_s)?;
        reading(
            b,
            rep.terminal_voltage_v,
            Unit::Volt,
            cell_id,
            VOLTMETER,
            r,
            rng,
        )?;
        reading(b, rep.current_a, Unit::Ampere, cell_id, AMMETER, r, rng)?;
        reading(
            b,
            rep.final_temperature_k,
            Unit::Kelvin,
            cell_id,
            THERMOMETER,
            r,
            rng,
        )?;
        self.report_electro(
            r,
            ElectroEvaluation::ElectrolyzeWithPowerSupply {
                report: Box::new(rep),
                atmosphere_exchange_mol: exchange,
                duration_s: total_step_s,
            },
        );
        Ok(())
    }

    pub(crate) fn weigh_electro_electrode_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        side: ElectrodeSide,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.electro()?;
        let elements = &self.chemistry.elements;
        let lot = match b
            .electro_cells
            .get(cell_id)
            .ok_or_else(|| LabError::MissingVessel(cell_id.into()))?
        {
            ElectroCellSlot::Daniell(c) => match side {
                ElectrodeSide::Anode => c.anode.clone(),
                ElectrodeSide::Cathode => c.cathode.clone(),
            },
            ElectroCellSlot::Electrolysis(c) => match side {
                ElectrodeSide::Anode => c.anode.clone(),
                ElectrodeSide::Cathode => c.cathode.clone(),
            },
            ElectroCellSlot::Diaphragm(c) => {
                let [anode, cathode, _, _] = c.lots();
                match side {
                    ElectrodeSide::Anode => anode,
                    ElectrodeSide::Cathode => cathode,
                }
            }
            ElectroCellSlot::Refining(c) => {
                let [anode, cathode, _, _] = c.lots();
                match side {
                    ElectrodeSide::Anode => anode,
                    ElectrodeSide::Cathode => cathode,
                }
            }
            ElectroCellSlot::Accumulator(c) => {
                // The positive plate is the anode side, the negative plate the cathode side.
                let [negative, positive, _] = c.lots();
                match side {
                    ElectrodeSide::Anode => positive,
                    ElectrodeSide::Cathode => negative,
                }
            }
            ElectroCellSlot::Smelter(c) => {
                // The carbon anode is the anode side, the metal pad the cathode side.
                let [_, metal, anode] = c.lots(elements).map_err(core)?;
                match side {
                    ElectrodeSide::Anode => anode,
                    ElectrodeSide::Cathode => metal,
                }
            }
            ElectroCellSlot::DryCell(c) => {
                // The zinc can is the anode side, the carbon pole with its mix the cathode side.
                let [zinc, mix, _] = c.lots();
                match side {
                    ElectrodeSide::Anode => zinc,
                    ElectrodeSide::Cathode => mix,
                }
            }
            ElectroCellSlot::NickelIron(c) => {
                // The nickel plate is the anode side, the iron plate the cathode side.
                let [positive, negative, _] = c.lots();
                match side {
                    ElectrodeSide::Anode => positive,
                    ElectrodeSide::Cathode => negative,
                }
            }
            ElectroCellSlot::WetCopper(_) | ElectroCellSlot::CopperFire(_) => {
                return Err(LabError::Invalid(
                    "a copper furnace or tank has no electrodes to weigh".into(),
                ));
            }
            ElectroCellSlot::Photo(_) => {
                return Err(LabError::Invalid(
                    "a coated sheet has no electrodes to weigh; use WeighPhotoSheet".into(),
                ));
            }
            ElectroCellSlot::Emulsion(_) => {
                return Err(LabError::Invalid(
                    "an emulsion has no electrodes to weigh".into(),
                ));
            }
        };
        let mass_kg = lot.mass_kg(elements).map_err(core)?;
        let duration_s = params().map_err(core)?.timing.weigh_electrode_s;
        self.advance(b, duration_s)?;
        reading(b, mass_kg, Unit::Kilogram, cell_id, BALANCE, r, rng)?;
        self.report_electro(
            r,
            ElectroEvaluation::WeighElectrode {
                side,
                mass_kg,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn measure_electro_gas_volume_op(
        &self,
        b: &mut Bench,
        gas_lot_id: &str,
        wet_over_water: bool,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.electro()?;
        let gas_lot = b
            .lots
            .get(gas_lot_id)
            .ok_or_else(|| LabError::MissingVessel(gas_lot_id.into()))?;
        let a = Amounts::of(gas_lot).map_err(core)?;
        let mol = a.hydrogen + a.oxygen + a.steam + a.nitrogen;
        if mol <= 0.0 || a.water > 0.0 || a.copper > 0.0 || a.zinc > 0.0 {
            return Err(LabError::Invalid(
                "gas volume measurement requires a gas collector lot".into(),
            ));
        }
        let v_dry = gas_volume_dry_m3(mol, b.ambient_temperature_k, ATMOSPHERIC_PRESSURE_PA)
            .map_err(core)?;
        let v_wet = gas_volume_wet_m3(mol, b.ambient_temperature_k, ATMOSPHERIC_PRESSURE_PA)
            .map_err(core)?;
        let volume_m3 = if wet_over_water { v_wet } else { v_dry };
        let duration_s = params().map_err(core)?.timing.measure_gas_volume_s;
        self.advance(b, duration_s)?;
        reading(
            b,
            volume_m3,
            Unit::CubicMetre,
            gas_lot_id,
            GAS_BURETTE,
            r,
            rng,
        )?;
        reading(
            b,
            b.ambient_temperature_k,
            Unit::Kelvin,
            gas_lot_id,
            THERMOMETER,
            r,
            rng,
        )?;
        self.report_electro(
            r,
            ElectroEvaluation::MeasureGasVolume {
                volume_dry_m3: v_dry,
                volume_wet_m3: v_wet,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn disassemble_electro_cell_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        anode_out: &str,
        cathode_out: &str,
        anolyte_out: &str,
        catholyte_out: Option<&str>,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.electro()?;
        let mut names = BTreeSet::new();
        for name in [anode_out, cathode_out, anolyte_out]
            .into_iter()
            .chain(catholyte_out)
        {
            if !names.insert(name) {
                return Err(LabError::Invalid(
                    "choose distinct destination containers".into(),
                ));
            }
            check_cell_or_lot_empty(b, name)?;
        }
        let slot = b
            .electro_cells
            .remove(cell_id)
            .ok_or_else(|| LabError::MissingVessel(cell_id.into()))?;
        let mut catholyte_kg = None;
        match slot {
            ElectroCellSlot::Daniell(c) => {
                let c_out = catholyte_out.ok_or_else(|| {
                    LabError::Invalid("disassembling a Daniell cell requires catholyte_out".into())
                })?;
                b.lots.insert(anode_out.into(), c.anode);
                b.lots.insert(cathode_out.into(), c.cathode);
                b.lots.insert(anolyte_out.into(), c.anolyte);
                b.lots.insert(c_out.into(), c.catholyte);
            }
            ElectroCellSlot::Electrolysis(c) => {
                b.lots.insert(anode_out.into(), c.anode);
                b.lots.insert(cathode_out.into(), c.cathode);
                b.lots.insert(anolyte_out.into(), c.bath);
            }
            ElectroCellSlot::Diaphragm(c) => {
                let c_out = catholyte_out.ok_or_else(|| {
                    LabError::Invalid("disassembling a salt cell requires catholyte_out".into())
                })?;
                let [anode, cathode, anolyte, catholyte] = c.lots();
                catholyte_kg = Some(catholyte.mass_kg(&self.chemistry.elements).map_err(core)?);
                b.lots.insert(anode_out.into(), anode);
                b.lots.insert(cathode_out.into(), cathode);
                b.lots.insert(anolyte_out.into(), anolyte);
                b.lots.insert(c_out.into(), catholyte);
            }
            ElectroCellSlot::WetCopper(_) => {
                return Err(LabError::Invalid(
                    "a wet copper tank is emptied with SeparateWetCopperTank".into(),
                ));
            }
            ElectroCellSlot::CopperFire(_) => {
                return Err(LabError::Invalid(
                    "a fire-refining hearth is emptied by skimming and casting".into(),
                ));
            }
            ElectroCellSlot::Photo(_) => {
                return Err(LabError::Invalid(
                    "a coated sheet is not taken apart as a cell".into(),
                ));
            }
            ElectroCellSlot::Emulsion(_) => {
                return Err(LabError::Invalid(
                    "an emulsion is not taken apart as a cell".into(),
                ));
            }
            ElectroCellSlot::Accumulator(c) => {
                // Positive plate to the anode container, negative to the cathode container,
                // the acid to the anolyte container.
                let [negative, positive, acid] = c.lots();
                b.lots.insert(anode_out.into(), positive);
                b.lots.insert(cathode_out.into(), negative);
                b.lots.insert(anolyte_out.into(), acid);
            }
            ElectroCellSlot::DryCell(c) => {
                // The zinc can to the anode container (nothing if it is all gone), the mix to
                // the cathode container, the paste to the anolyte container.
                let [zinc, mix, paste] = c.lots();
                if !zinc.components.is_empty() {
                    b.lots.insert(anode_out.into(), zinc);
                }
                b.lots.insert(cathode_out.into(), mix);
                b.lots.insert(anolyte_out.into(), paste);
            }
            ElectroCellSlot::NickelIron(c) => {
                // Nickel plate to the anode container, iron to the cathode container, the
                // potash to the anolyte container.
                let [positive, negative, lye] = c.lots();
                b.lots.insert(anode_out.into(), positive);
                b.lots.insert(cathode_out.into(), negative);
                b.lots.insert(anolyte_out.into(), lye);
            }
            ElectroCellSlot::Smelter(c) => {
                // The carbon anode to the anode container, the metal to the cathode container,
                // the bath to the anolyte container.
                let [bath, metal, anode] = c.lots(&self.chemistry.elements).map_err(core)?;
                b.lots.insert(anode_out.into(), anode);
                b.lots.insert(cathode_out.into(), metal);
                b.lots.insert(anolyte_out.into(), bath);
            }
            ElectroCellSlot::Refining(c) => {
                let slime_out = catholyte_out.ok_or_else(|| {
                    LabError::Invalid(
                        "disassembling a refining cell requires catholyte_out for the slime".into(),
                    )
                })?;
                let [anode, cathode, bath, slime] = c.lots();
                b.lots.insert(anode_out.into(), anode);
                b.lots.insert(cathode_out.into(), cathode);
                b.lots.insert(anolyte_out.into(), bath);
                if !c.slime.is_empty() {
                    b.lots.insert(slime_out.into(), slime);
                }
            }
        }
        let duration_s = params().map_err(core)?.timing.disassemble_cell_s;
        self.advance(b, duration_s)?;
        self.report_electro(
            r,
            ElectroEvaluation::DisassembleCell {
                id: cell_id.into(),
                duration_s,
                catholyte_kg,
            },
        );
        Ok(())
    }

    pub(crate) fn observe_electro_op(
        &self,
        b: &mut Bench,
        target: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.electro()?;
        let elements = &self.chemistry.elements;
        let obs = if let Some(slot) = b.electro_cells.get(target) {
            match slot {
                ElectroCellSlot::Daniell(c) => {
                    ElectroObservation::Cell(view_daniell_cell(c, elements).map_err(core)?)
                }
                ElectroCellSlot::Electrolysis(c) => {
                    ElectroObservation::Cell(view_electrolysis_cell(c, elements).map_err(core)?)
                }
                ElectroCellSlot::Diaphragm(c) => {
                    ElectroObservation::DiaphragmCell(salt_view::view_cell(c))
                }
                ElectroCellSlot::WetCopper(c) => ElectroObservation::WetCopperTank(
                    chemifacta_core::copper_wet::view::view_tank(c, elements).map_err(core)?,
                ),
                ElectroCellSlot::CopperFire(c) => ElectroObservation::CopperFireHearth(
                    chemifacta_core::copper_fire::view::view_hearth(c, elements).map_err(core)?,
                ),
                ElectroCellSlot::Accumulator(c) => ElectroObservation::AccumulatorCell(
                    chemifacta_core::electro::lead_acid::view::view_cell(c, elements)
                        .map_err(core)?,
                ),
                ElectroCellSlot::Smelter(c) => ElectroObservation::SmelterCell(
                    chemifacta_core::electro::aluminium::view::view_cell(c, elements)
                        .map_err(core)?,
                ),
                ElectroCellSlot::Refining(c) => ElectroObservation::RefiningCell(
                    chemifacta_core::electro::copper_refining::view::view_cell(c, elements)
                        .map_err(core)?,
                ),
                ElectroCellSlot::Photo(c) => {
                    ElectroObservation::PhotoSheet(crate::photo::view_slot(c, elements)?)
                }
                ElectroCellSlot::DryCell(c) => ElectroObservation::DryCell(
                    chemifacta_core::electro::leclanche::view::view_cell(c),
                ),
                ElectroCellSlot::NickelIron(c) => ElectroObservation::NickelIron(
                    chemifacta_core::electro::nickel_iron::view::view_cell(c),
                ),
                ElectroCellSlot::Emulsion(c) => ElectroObservation::Emulsion(
                    chemifacta_core::photo::view::view_emulsion(c).map_err(core)?,
                ),
            }
        } else if let Some(lot) = b.lots.get(target) {
            // ADV1f: asked first, and only on the dry-cell bench, so the looks of the older
            // benches' lots stay as they were.
            let dry = if self.leclanche_mode {
                chemifacta_core::electro::leclanche::view::view_lot(lot).map_err(core)?
            } else {
                None
            };
            let nickel = if self.nickel_mode {
                chemifacta_core::electro::nickel_iron::view::view_lot(lot).map_err(core)?
            } else {
                None
            };
            let plate_work = self
                .dry_plate_mode
                .then(|| chemifacta_core::photo::view::view_dry_lot(lot))
                .flatten();
            let copper = if self.cuprous_mode {
                chemifacta_core::cuprous::view::view_lot(lot).map_err(core)?
            } else {
                None
            };
            let provision = if self.provisions_mode {
                crate::provisions::view_lot(lot)?
            } else {
                None
            };
            let pot = self
                .potmaterials_mode
                .then(|| crate::potmaterials::view_lot(lot))
                .flatten();
            if let Some(seen) = provision {
                ElectroObservation::ProvisionLot(seen)
            } else if let Some(seen) = pot {
                ElectroObservation::PotMaterialsLot(seen)
            } else if let Some(seen) = copper {
                ElectroObservation::CuprousLot(seen)
            } else if let Some(seen) = plate_work {
                ElectroObservation::DryPlateLot(seen)
            } else if let Some(seen) = dry {
                ElectroObservation::DryCellLot(seen)
            } else if let Some(seen) = nickel {
                ElectroObservation::NickelLot(seen)
            } else if let Some(seen) = crate::silicon::view_silicon_lot(lot)? {
                ElectroObservation::SiliconLot(seen)
            } else if let Some(seen) = chemifacta_core::bayer::view::view_lot(lot) {
                ElectroObservation::BayerLot(seen)
            } else if let Some(seen) = crate::photo::view_photo_lot(lot, elements)? {
                ElectroObservation::PhotoLot(seen)
            } else {
                match salt_view::view_lot(lot, elements).map_err(core)? {
                    Some(seen) => ElectroObservation::SaltLot(seen),
                    None => {
                        if let Some(seen) =
                            chemifacta_core::electro::lead_acid::view::view_lot(lot, elements)
                                .map_err(core)?
                        {
                            ElectroObservation::AccumulatorLot(seen)
                        } else if let Some(seen) =
                            chemifacta_core::electro::aluminium::view::view_lot(lot)
                        {
                            ElectroObservation::SmelterLot(seen)
                        } else {
                            match chemifacta_core::electro::copper_refining::view::view_lot(
                                lot, elements,
                            )
                            .map_err(core)?
                            {
                                Some(seen) => ElectroObservation::RefiningLot(seen),
                                None => {
                                    match chemifacta_core::copper_wet::view::view_lot(lot, elements)
                                        .map_err(core)?
                                    {
                                        Some(seen) => ElectroObservation::WetCopperLot(seen),
                                        None => ElectroObservation::Lot(
                                            view_lot(lot, elements).map_err(core)?,
                                        ),
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            return Err(LabError::MissingVessel(target.into()));
        };
        r.observations.push(Observation {
            vessel: target.into(),
            kind: ObservationKind::Electro(obs),
        });
        let duration_s = params().map_err(core)?.timing.observe_s;
        self.report_electro(r, ElectroEvaluation::Observe { duration_s });
        self.advance(b, duration_s)
    }
}
