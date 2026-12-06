//! ADV1b the lead-acid accumulator on the electrochemistry bench:
//! - make the acid from water and oil of vitriol (`PrepareAccumulatorAcid`);
//! - paste a lead grid with litharge (`PastePlate`);
//! - charge a cell with two plates (lead sheets or pasted plates) and the acid
//!   (`AssembleAccumulator`);
//! - pass a set current in either direction at a set temperature, with an
//!   optional cut-off voltage (`RunAccumulator`);
//! - read the hydrometer in an acid or in a cell (`ReadAccumulatorHydrometer`) and
//!   titrate a sample of acid (`AssayAccumulatorAcid`).
//!
//! Weighing the plates, looking and taking the cell apart are the ELEC1b
//! operations (the positive plate is the "anode" side, the negative the
//! "cathode" side; the acid comes out as `anolyte_out`). Chemistry stays in
//! `chemifacta_core::electro::lead_acid`; truths go into `Warning::Electro`
//! (redacted by `player_view`). Every operation advances the clock by
//! [`operation_seconds`]. The gases of overcharge go to the hood.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    electro::lead_acid::{
        AccumulatorCell, AccumulatorRunReport, AccumulatorStop, Direction, Inv,
        electrolyte::{hydrometer_reading, mass_fraction_of},
        lots,
        params::{LEAD_ACID_SOURCE, params},
        species::{ACID, LEAD_SHEET, LITHARGE, OIL_OF_VITRIOL, PASTED_PLATE, Sp},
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

/// Manifest tag of the ADV1b bench (replay selects it).
pub const MODEL_TAG: &str = "ADV1b-lead-acid-USGS-B2131-NBS-C19-C92-ICT6-PHREEQC";

// Stocks and apparatus (opaque IDs; no UI strings).
pub const WATER: &str = "la-water";
pub const OIL_OF_VITRIOL_STOCK: &str = "la-oil-of-vitriol";
pub const LEAD_SHEET_STOCK: &str = "la-lead-sheet";
pub const LITHARGE_STOCK: &str = "la-litharge";
pub const HYDROMETER: &str = "la-hydrometer";
pub const ACID_TITRATION: &str = "la-acid-titration";

/// What is seen at the cell that is not a plain look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccumulatorEvent {
    /// The run ended early: the plates could give no more at this rate, the
    /// cut-off voltage was reached, or the acid left the model's range.
    RunStopped(AccumulatorStop),
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AccumulatorEvaluation {
    PrepareAcid {
        duration_s: f64,
    },
    Paste {
        duration_s: f64,
    },
    Assemble {
        id: String,
        duration_s: f64,
    },
    Run {
        report: Box<AccumulatorRunReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Hydrometer {
        mass_fraction: f64,
        duration_s: f64,
    },
    AssayAcid {
        mass_fraction: f64,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl AccumulatorEvaluation {
    /// Elements leaving the bench (negative) or entering it from the air
    /// (positive).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Run {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::AssayAcid { drained_mol, .. } => drained_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

/// Time an ADV1b operation needs, s. `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::PrepareAccumulatorAcid { .. } => Some(t.prepare_acid_s),
        Operation::PastePlate { .. } => Some(t.paste_s),
        Operation::AssembleAccumulator { .. } => Some(t.assemble_s),
        Operation::RunAccumulator { duration_s, .. } => checked(*duration_s).map(|d| t.heat_s + d),
        Operation::ReadAccumulatorHydrometer { .. } => Some(t.read_s),
        Operation::AssayAccumulatorAcid { .. } => Some(t.assay_acid_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = LEAD_ACID_SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ADV1b-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The lead-acid bench: water, oil of vitriol, lead sheet and litharge, with the
/// ELEC1b meters, a hydrometer and an acid titration.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let p = params().map_err(core)?;
    let b = p.bench;
    let a = p.assay;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    for (id, lot) in [
        (WATER, lots::water(b.water_kg, e)),
        (
            OIL_OF_VITRIOL_STOCK,
            lots::oil_of_vitriol(b.oil_of_vitriol_kg, e),
        ),
        (LEAD_SHEET_STOCK, lots::lead_sheet(b.lead_sheet_kg, e)),
        (LITHARGE_STOCK, lots::litharge(b.litharge_kg, e)),
    ] {
        bench.lots.insert(id.into(), lot.map_err(core)?);
    }
    let instrument = |kind, resolution, half| Instrument {
        kind,
        resolution,
        random_half_width: half,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    };
    bench.instruments.insert(
        HYDROMETER.into(),
        instrument(
            InstrumentKind::Hydrometer,
            a.gravity_resolution,
            a.gravity_half_width,
        ),
    );
    bench.instruments.insert(
        ACID_TITRATION.into(),
        instrument(InstrumentKind::Volume, a.acid_resolution, a.acid_half_width),
    );
    Ok(bench)
}

/// The ADV1b laboratory.
pub fn lead_acid_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_lead_acid(standard_bench()?, seed)
}

fn drained(lot: &Lot, elements: &ElementTable) -> Result<BTreeMap<String, f64>, LabError> {
    Ok(lot
        .element_mol(elements)
        .map_err(core)?
        .into_iter()
        .map(|(k, v)| (k, -v))
        .collect())
}

fn event(r: &mut StepResult, vessel: &str, e: AccumulatorEvent) {
    r.observations.push(Observation {
        vessel: vessel.into(),
        kind: ObservationKind::Electro(ElectroObservation::AccumulatorEvent(e)),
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

impl Lab {
    /// ADV1b: the electrochemistry bench with the lead-acid cell.
    pub fn new_lead_acid(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.lead_acid_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-12-lead-acid".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn lead_acid(&self) -> Result<(), LabError> {
        if self.lead_acid_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_lead_acid for the accumulator".into(),
            ))
        }
    }

    fn report_accumulator(&self, r: &mut StepResult, e: AccumulatorEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::LeadAcid(
                Box::new(e),
            ))));
    }

    pub(crate) fn prepare_accumulator_acid_op(
        &self,
        b: &mut Bench,
        parts: &[(String, f64)],
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.lead_acid()?;
        check_cell_or_lot_empty(b, into)?;
        if parts.is_empty() {
            return Err(LabError::Invalid("an acid needs at least one part".into()));
        }
        let requests: Vec<(&str, f64)> = parts.iter().map(|(id, kg)| (id.as_str(), *kg)).collect();
        let taken = take_lot_portions(self, b, &requests)?;
        let elements = &self.chemistry.elements;
        let acid = lots::prepare_acid(&taken, elements).map_err(core)?;
        let mass = acid.mass_kg(elements).map_err(core)?;
        b.lots.insert(into.into(), acid);
        let duration_s = params().map_err(core)?.timing.prepare_acid_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_accumulator(r, AccumulatorEvaluation::PrepareAcid { duration_s });
        Ok(())
    }

    pub(crate) fn paste_plate_op(
        &self,
        b: &mut Bench,
        grid: (&str, f64),
        litharge: (&str, f64),
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.lead_acid()?;
        check_cell_or_lot_empty(b, into)?;
        let requests = [grid, litharge];
        let taken = take_lot_portions(self, b, &requests)?;
        if taken[0].material != LEAD_SHEET || taken[1].material != LITHARGE {
            return Err(LabError::Invalid(
                "a plate is pasted from a lead grid and litharge".into(),
            ));
        }
        let elements = &self.chemistry.elements;
        let mut inv = Inv::from_lot(&taken[0]).map_err(core)?;
        for (sp, mol) in Inv::from_lot(&taken[1]).map_err(core)?.0 {
            inv.add(sp, mol);
        }
        let plate = inv.lot(PASTED_PLATE, "");
        plate.validate(elements).map_err(core)?;
        let mass = plate.mass_kg(elements).map_err(core)?;
        b.lots.insert(into.into(), plate);
        let duration_s = params().map_err(core)?.timing.paste_s;
        self.advance(b, duration_s)?;
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_accumulator(r, AccumulatorEvaluation::Paste { duration_s });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assemble_accumulator_op(
        &self,
        b: &mut Bench,
        id: &str,
        negative: (&str, f64),
        positive: (&str, f64),
        acid: (&str, f64),
        gap_m: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.lead_acid()?;
        check_cell_or_lot_empty(b, id)?;
        let requests = [negative, positive, acid];
        let taken = take_lot_portions(self, b, &requests)?;
        let elements = &self.chemistry.elements;
        let p = params().map_err(core)?;
        let cell = AccumulatorCell::new(
            &taken[0],
            &taken[1],
            &taken[2],
            p.bench.plate_outline_m2,
            gap_m,
            b.ambient_temperature_k,
            elements,
        )
        .map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Accumulator(Box::new(cell)));
        let duration_s = p.timing.assemble_s;
        self.advance(b, duration_s)?;
        for (_, kg) in &requests {
            reading(b, *kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        self.report_accumulator(
            r,
            AccumulatorEvaluation::Assemble {
                id: id.into(),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_accumulator_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        direction: Direction,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        cutoff_v: Option<f64>,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.lead_acid()?;
        let p = params().map_err(core)?;
        if !(current_a.is_finite() && current_a > 0.0 && current_a <= p.validity.max_current_a) {
            return Err(LabError::Invalid("current outside the bench supply".into()));
        }
        if !(duration_s.is_finite() && duration_s > 0.0) {
            return Err(LabError::Invalid("run duration must be positive".into()));
        }
        let mut cell = match b
            .electro_cells
            .get(cell_id)
            .ok_or_else(|| LabError::MissingVessel(cell_id.into()))?
        {
            ElectroCellSlot::Accumulator(c) => (**c).clone(),
            _ => {
                return Err(LabError::Invalid(format!(
                    "{cell_id} is not a lead-acid cell"
                )));
            }
        };
        let elements = &self.chemistry.elements;
        let report = cell
            .run(
                direction,
                current_a,
                duration_s,
                temperature_k,
                cutoff_v,
                elements,
            )
            .map_err(core)?;
        if report.run_s <= 0.0 {
            return Err(match report.stopped {
                Some(stop) => core(stop.error()),
                None => LabError::Invalid("run duration must be positive".into()),
            });
        }
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::Accumulator(Box::new(cell)));
        let mut exchange = BTreeMap::new();
        if report.hydrogen_mol > 0.0 {
            exchange.insert("H".to_owned(), -2.0 * report.hydrogen_mol);
        }
        if report.oxygen_mol > 0.0 {
            exchange.insert("O".to_owned(), -2.0 * report.oxygen_mol);
        }
        // The clock moves by the time the current really flowed.
        let total_s = p.timing.heat_s + report.run_s;
        self.advance(b, total_s)?;
        for v in [
            report.start_voltage.terminal_v,
            report.end_voltage.terminal_v,
        ] {
            reading(b, v, Unit::Volt, cell_id, VOLTMETER, r, rng)?;
        }
        reading(b, current_a, Unit::Ampere, cell_id, AMMETER, r, rng)?;
        reading(b, temperature_k, Unit::Kelvin, cell_id, THERMOMETER, r, rng)?;
        if let Some(stop) = report.stopped {
            event(r, cell_id, AccumulatorEvent::RunStopped(stop));
        }
        self.report_accumulator(
            r,
            AccumulatorEvaluation::Run {
                report: Box::new(report),
                atmosphere_exchange_mol: exchange,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn read_accumulator_hydrometer_op(
        &self,
        b: &mut Bench,
        target: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.lead_acid()?;
        let elements = &self.chemistry.elements;
        let (fraction, temperature_k) = if let Some(slot) = b.electro_cells.get(target) {
            match slot {
                ElectroCellSlot::Accumulator(c) => {
                    let s = c.acid_state(b.ambient_temperature_k).map_err(core)?;
                    (s.mass_fraction, b.ambient_temperature_k)
                }
                _ => {
                    return Err(LabError::Invalid(format!(
                        "{target} is not a lead-acid cell"
                    )));
                }
            }
        } else if let Some(lot) = b.lots.get(target) {
            if lot.material != ACID {
                return Err(LabError::Invalid("the hydrometer needs an acid".into()));
            }
            let inv = Inv::from_lot(lot).map_err(core)?;
            (
                mass_fraction_of(inv.get(Sp::So4), inv.get(Sp::Water)),
                b.ambient_temperature_k,
            )
        } else {
            return Err(LabError::MissingVessel(target.into()));
        };
        let _ = elements;
        let truth = hydrometer_reading(fraction, temperature_k).map_err(core)?;
        let duration_s = params().map_err(core)?.timing.read_s;
        self.advance(b, duration_s)?;
        reading(b, truth, Unit::SpecificGravity, target, HYDROMETER, r, rng)?;
        reading(b, temperature_k, Unit::Kelvin, target, THERMOMETER, r, rng)?;
        self.report_accumulator(
            r,
            AccumulatorEvaluation::Hydrometer {
                mass_fraction: fraction,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_accumulator_acid_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.lead_acid()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let sample = &taken[0];
        if sample.material != ACID && sample.material != OIL_OF_VITRIOL {
            return Err(LabError::Invalid("the sample is not an acid".into()));
        }
        let elements = &self.chemistry.elements;
        let inv = Inv::from_lot(sample).map_err(core)?;
        let acid_mol = inv.get(Sp::So4) + inv.get(Sp::SulfuricAcid);
        let fraction = mass_fraction_of(acid_mol, inv.get(Sp::Water));
        let drained_mol = drained(sample, elements)?;
        let duration_s = params().map_err(core)?.timing.assay_acid_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        reading(b, fraction, Unit::Fraction, lot, ACID_TITRATION, r, rng)?;
        self.report_accumulator(
            r,
            AccumulatorEvaluation::AssayAcid {
                mass_fraction: fraction,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}

// The materials the lots of this bench carry, for the research crate.
pub const MATERIALS: [&str; 5] = [ACID, OIL_OF_VITRIOL, LEAD_SHEET, LITHARGE, PASTED_PLATE];
