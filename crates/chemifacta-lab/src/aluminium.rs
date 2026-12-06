//! ELEC4b the aluminium cell on the electrochemistry bench:
//! - mix a bath from cryolite, aluminium fluoride, fluorspar and alumina
//!   (`PrepareSmelterBath`);
//! - set up a cell with that bath and a carbon anode (`AssembleSmelter`);
//! - heat it with the furnace (`HeatSmelter`), pass a current (`RunSmelter`), feed
//!   fluorides or alumina (`FeedSmelter`), tap the metal (`TapSmelterMetal`);
//! - take a sample of the bath (`SampleSmelterBath`) and assay it for its alumina and
//!   its cryolite ratio (`AssaySmelterBath`).
//!
//! Weighing and looking are the ELEC1b operations. Chemistry stays in
//! `chemifacta_core::electro::aluminium`; truths go into `Warning::Electro` (redacted by
//! `player_view`). Every operation advances the clock by [`operation_seconds`]; heating
//! and running take the time the physics took. The gases and the fume go to the hood.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    electro::aluminium::{
        SmelterCell, SmelterHeatReport, SmelterRunReport, SmelterStop,
        cell::{BathAssayTruth, assay_bath},
        lots,
        params::{ALUMINIUM_SOURCE, params},
        species::{
            ALF3_POWDER, ALUMINA_POWDER, CARBON_ANODE, CRYOLITE_POWDER, FLUORSPAR_POWDER,
            SMELTER_BATH,
        },
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        self, AMMETER, BALANCE, ElectroCellSlot, ElectroEvaluation, ElectroObservation,
        THERMOMETER, VOLTMETER, check_cell_or_lot_empty, core, reading, take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the ELEC4b bench (replay selects it).
pub const MODEL_TAG: &str = "ELEC4b-aluminium-USGS-B2131-Arkhipov-Tkacheva-2021-Richards-1896";

// Stocks and apparatus (opaque IDs; no UI strings).
pub const CRYOLITE_STOCK: &str = "al-cryolite";
pub const ALF3_STOCK: &str = "al-aluminium-fluoride";
pub const FLUORSPAR_STOCK: &str = "al-fluorspar";
pub const ALUMINA_STOCK: &str = "al-alumina";
pub const CARBON_ANODE_STOCK: &str = "al-carbon-anode";
pub const ASSAY_ALUMINA: &str = "al-assay-alumina";
pub const ASSAY_RATIO: &str = "al-assay-ratio";

/// What is seen at the cell that is not a plain look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmelterEvent {
    /// The run ended early: an anode effect, the bath froze or overheated, the anode was
    /// used up or the cryolite ratio left the model's range.
    RunStopped(SmelterStop),
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SmelterEvaluation {
    PrepareBath {
        duration_s: f64,
    },
    Assemble {
        id: String,
        duration_s: f64,
    },
    Heat {
        report: Box<SmelterHeatReport>,
        duration_s: f64,
    },
    Run {
        report: Box<SmelterRunReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Feed {
        duration_s: f64,
    },
    Tap {
        duration_s: f64,
    },
    Sample {
        duration_s: f64,
    },
    Assay {
        truth: BathAssayTruth,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl SmelterEvaluation {
    /// Elements leaving the bench (negative) or entering it from the air (positive).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Run {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::Assay { drained_mol, .. } => drained_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

/// Time an ELEC4b operation needs, s. `None` for other operations (heating and running take the
/// time the cell needs, which is not known before it is done: they report 0 here and the clock
/// is advanced by the real time).
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::PrepareSmelterBath { .. } => Some(t.prepare_bath_s),
        Operation::AssembleSmelter { .. } => Some(t.assemble_s),
        Operation::HeatSmelter { .. } => Some(0.0),
        Operation::RunSmelter { duration_s, .. } => checked(*duration_s),
        Operation::FeedSmelter { .. } => Some(t.feed_s),
        Operation::TapSmelterMetal { .. } | Operation::SampleSmelterBath { .. } => Some(t.tap_s),
        Operation::AssaySmelterBath { .. } => Some(t.assay_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = ALUMINIUM_SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ELEC4b-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The aluminium bench: stocks of cryolite, aluminium fluoride, fluorspar, alumina and carbon
/// anodes, with the ELEC1b meters and two assays.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let p = params().map_err(core)?;
    let b = p.bench;
    let a = p.assay;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    for (id, lot) in [
        (CRYOLITE_STOCK, lots::cryolite_powder(b.cryolite_kg, e)),
        (
            ALF3_STOCK,
            lots::aluminium_fluoride_powder(b.aluminium_fluoride_kg, e),
        ),
        (FLUORSPAR_STOCK, lots::fluorspar_powder(b.fluorspar_kg, e)),
        (ALUMINA_STOCK, lots::alumina_powder(b.alumina_kg, e)),
        (CARBON_ANODE_STOCK, lots::carbon_anode(b.carbon_anode_kg, e)),
    ] {
        bench.lots.insert(id.into(), lot.map_err(core)?);
    }
    let instrument = |resolution, half| Instrument {
        kind: InstrumentKind::Volume,
        resolution,
        random_half_width: half,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    };
    bench.instruments.insert(
        ASSAY_ALUMINA.into(),
        instrument(a.fraction_resolution, a.fraction_half_width),
    );
    bench.instruments.insert(
        ASSAY_RATIO.into(),
        instrument(a.ratio_resolution, a.ratio_half_width),
    );
    Ok(bench)
}

/// The ELEC4b laboratory.
pub fn aluminium_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_aluminium(standard_bench()?, seed)
}

fn drained(lot: &Lot, elements: &ElementTable) -> Result<BTreeMap<String, f64>, LabError> {
    Ok(lot
        .element_mol(elements)
        .map_err(core)?
        .into_iter()
        .map(|(k, v)| (k, -v))
        .collect())
}

fn event(r: &mut StepResult, vessel: &str, e: SmelterEvent) {
    r.observations.push(Observation {
        vessel: vessel.into(),
        kind: ObservationKind::Electro(ElectroObservation::SmelterEvent(e)),
    });
}

fn check_sample(sample_kg: f64) -> Result<(), LabError> {
    let a = params().map_err(core)?.assay;
    if sample_kg.is_finite() && (a.minimum_sample_kg..=a.maximum_sample_kg).contains(&sample_kg) {
        Ok(())
    } else {
        Err(LabError::Invalid(
            "sample outside the 1-200 g of the analyses".into(),
        ))
    }
}

fn smelter<'a>(b: &'a Bench, id: &str) -> Result<&'a SmelterCell, LabError> {
    match b
        .electro_cells
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))?
    {
        ElectroCellSlot::Smelter(c) => Ok(c),
        _ => Err(LabError::Invalid(format!("{id} is not an aluminium cell"))),
    }
}

impl Lab {
    /// ELEC4b: the electrochemistry bench with the aluminium cell.
    pub fn new_aluminium(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.aluminium_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-13-aluminium".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn aluminium(&self) -> Result<(), LabError> {
        if self.aluminium_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_aluminium for the aluminium cell".into(),
            ))
        }
    }

    fn report_smelter(&self, r: &mut StepResult, e: SmelterEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::Aluminium(
                Box::new(e),
            ))));
    }

    pub(crate) fn prepare_smelter_bath_op(
        &self,
        b: &mut Bench,
        parts: &[(String, f64)],
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.aluminium()?;
        check_cell_or_lot_empty(b, into)?;
        if parts.is_empty() {
            return Err(LabError::Invalid("a bath needs at least one part".into()));
        }
        let requests: Vec<(&str, f64)> = parts.iter().map(|(id, kg)| (id.as_str(), *kg)).collect();
        let taken = take_lot_portions(self, b, &requests)?;
        let elements = &self.chemistry.elements;
        let bath = lots::prepare_bath(&taken, elements).map_err(core)?;
        let mass = bath.mass_kg(elements).map_err(core)?;
        b.lots.insert(into.into(), bath);
        let duration_s = params().map_err(core)?.timing.prepare_bath_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_smelter(r, SmelterEvaluation::PrepareBath { duration_s });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assemble_smelter_op(
        &self,
        b: &mut Bench,
        id: &str,
        bath: (&str, f64),
        anode: (&str, f64),
        gap_m: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.aluminium()?;
        check_cell_or_lot_empty(b, id)?;
        let requests = [bath, anode];
        let taken = take_lot_portions(self, b, &requests)?;
        let elements = &self.chemistry.elements;
        let cell = SmelterCell::new(&taken[0], &taken[1], gap_m, elements).map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Smelter(Box::new(cell)));
        let duration_s = params().map_err(core)?.timing.assemble_s;
        self.advance(b, duration_s)?;
        for (_, kg) in &requests {
            reading(b, *kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        self.report_smelter(
            r,
            SmelterEvaluation::Assemble {
                id: id.into(),
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn heat_smelter_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        target_k: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.aluminium()?;
        let mut cell = smelter(b, cell_id)?.clone();
        let report = cell
            .heat_to(target_k, &self.chemistry.elements)
            .map_err(core)?;
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::Smelter(Box::new(cell)));
        let duration_s = report.elapsed_s;
        self.advance(b, duration_s)?;
        reading(b, report.end_k, Unit::Kelvin, cell_id, THERMOMETER, r, rng)?;
        self.report_smelter(
            r,
            SmelterEvaluation::Heat {
                report: Box::new(report),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_smelter_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        current_a: f64,
        duration_s: f64,
        furnace_w: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.aluminium()?;
        let p = params().map_err(core)?;
        if !(current_a.is_finite() && current_a >= 0.0 && current_a <= p.validity.max_current_a) {
            return Err(LabError::Invalid("current outside the bench supply".into()));
        }
        if !(duration_s.is_finite() && duration_s > 0.0) {
            return Err(LabError::Invalid("run duration must be positive".into()));
        }
        let mut cell = smelter(b, cell_id)?.clone();
        let elements = &self.chemistry.elements;
        let report = cell
            .run(current_a, duration_s, furnace_w, elements)
            .map_err(core)?;
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::Smelter(Box::new(cell)));
        // The gases and the fume leave through the hood.
        let mut exchange = BTreeMap::new();
        let leave = |m: &mut BTreeMap<String, f64>, k: &str, n: f64| {
            if n != 0.0 {
                *m.entry(k.to_owned()).or_insert(0.0) -= n;
            }
        };
        leave(
            &mut exchange,
            "C",
            report.carbon_dioxide_mol + report.carbon_monoxide_mol,
        );
        leave(
            &mut exchange,
            "O",
            2.0 * report.carbon_dioxide_mol + report.carbon_monoxide_mol,
        );
        leave(&mut exchange, "Na", report.fume_mol);
        leave(&mut exchange, "Al", report.fume_mol);
        leave(&mut exchange, "F", 4.0 * report.fume_mol);
        // The clock moves by the time the cell really ran.
        self.advance(b, report.run_s)?;
        if let (Some(a), Some(z)) = (report.start_voltage, report.end_voltage) {
            for v in [a.terminal_v, z.terminal_v] {
                reading(b, v, Unit::Volt, cell_id, VOLTMETER, r, rng)?;
            }
            reading(b, current_a, Unit::Ampere, cell_id, AMMETER, r, rng)?;
        }
        reading(b, report.end_k, Unit::Kelvin, cell_id, THERMOMETER, r, rng)?;
        if let Some(stop) = report.stopped {
            event(r, cell_id, SmelterEvent::RunStopped(stop));
        }
        let run_s = report.run_s;
        self.report_smelter(
            r,
            SmelterEvaluation::Run {
                report: Box::new(report),
                atmosphere_exchange_mol: exchange,
                duration_s: run_s,
            },
        );
        Ok(())
    }

    pub(crate) fn feed_smelter_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        lot: (&str, f64),
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.aluminium()?;
        let mut cell = smelter(b, cell_id)?.clone();
        let taken = take_lot_portions(self, b, &[lot])?;
        let elements = &self.chemistry.elements;
        if !matches!(
            taken[0].material.as_str(),
            CRYOLITE_POWDER | ALF3_POWDER | FLUORSPAR_POWDER | ALUMINA_POWDER | SMELTER_BATH
        ) {
            return Err(LabError::Invalid(
                "only fluorides and alumina are fed to the bath".into(),
            ));
        }
        cell.feed(&taken[0], elements).map_err(core)?;
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::Smelter(Box::new(cell)));
        let duration_s = params().map_err(core)?.timing.feed_s;
        self.advance(b, duration_s)?;
        reading(b, lot.1, Unit::Kilogram, cell_id, BALANCE, r, rng)?;
        self.report_smelter(r, SmelterEvaluation::Feed { duration_s });
        Ok(())
    }

    pub(crate) fn tap_smelter_metal_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.aluminium()?;
        check_cell_or_lot_empty(b, into)?;
        let mut cell = smelter(b, cell_id)?.clone();
        let metal = cell.tap_metal().map_err(core)?;
        let mass = metal.mass_kg(&self.chemistry.elements).map_err(core)?;
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::Smelter(Box::new(cell)));
        b.lots.insert(into.into(), metal);
        let duration_s = params().map_err(core)?.timing.tap_s;
        self.advance(b, duration_s)?;
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_smelter(r, SmelterEvaluation::Tap { duration_s });
        Ok(())
    }

    pub(crate) fn sample_smelter_bath_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        sample_kg: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.aluminium()?;
        check_sample(sample_kg)?;
        check_cell_or_lot_empty(b, into)?;
        let mut cell = smelter(b, cell_id)?.clone();
        let sample = cell
            .sample_bath(sample_kg, &self.chemistry.elements)
            .map_err(core)?;
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::Smelter(Box::new(cell)));
        b.lots.insert(into.into(), sample);
        let duration_s = params().map_err(core)?.timing.tap_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_smelter(r, SmelterEvaluation::Sample { duration_s });
        Ok(())
    }

    pub(crate) fn assay_smelter_bath_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.aluminium()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let sample = &taken[0];
        let elements = &self.chemistry.elements;
        let truth = assay_bath(sample, elements).map_err(core)?;
        let drained_mol = drained(sample, elements)?;
        let duration_s = params().map_err(core)?.timing.assay_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        reading(
            b,
            truth.alumina_fraction,
            Unit::Fraction,
            lot,
            ASSAY_ALUMINA,
            r,
            rng,
        )?;
        reading(
            b,
            truth.cryolite_ratio,
            Unit::Ratio,
            lot,
            ASSAY_RATIO,
            r,
            rng,
        )?;
        self.report_smelter(
            r,
            SmelterEvaluation::Assay {
                truth,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}

// The materials the lots of this bench carry, for the research crate.
pub const MATERIALS: [&str; 6] = [
    CRYOLITE_POWDER,
    ALF3_POWDER,
    FLUORSPAR_POWDER,
    ALUMINA_POWDER,
    CARBON_ANODE,
    SMELTER_BATH,
];
