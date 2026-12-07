//! ADV1f-1: the Leclanche cell on the electrochemistry bench:
//! - make the liquid from water, sal ammoniac and zinc chloride (`PrepareDryCellElectrolyte`);
//! - pack a zinc can with manganese ore, ground carbon and the liquid (`AssembleDryCell`);
//! - close it on a resistance, or leave it on open circuit, for a time at a set temperature with an
//!   optional cut-off voltage (`RunDryCell`);
//! - find the manganese dioxide and the iron of an ore or a mix (`AssayManganeseOre`).
//!
//! Weighing, looking and taking the cell apart are the ELEC1b operations (the carbon pole with its
//! mix is the "cathode" side, the zinc can the "anode" side; the paste comes out as `anolyte_out`).
//! Chemistry stays in `chemifacta_core::electro::leclanche`; truths go into `Warning::Electro`
//! (redacted by `player_view`). Every operation advances the clock by [`operation_seconds`]. The
//! hydrogen of local action goes to the room.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    electro::leclanche::{
        DryCell, DryCellRunReport, DryCellStop, Inv, Sp, lots,
        params::{LECLANCHE_SOURCE, params},
        species::{CARBON, DEPOLARIZER, LIQUOR, MANGANESE_ORE, PASTE},
    },
    element::ElementTable,
    metallurgy::lot::{Lot, species_molar_mass_formula},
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

/// Manifest tag of the ADV1f bench (replay selects it).
pub const MODEL_TAG: &str = "ADV1f-leclanche-USGS-B2131-NBS-C500-C79";

// Stocks and apparatus (opaque IDs; no UI strings).
pub const WATER: &str = "lc-water";
pub const SAL_AMMONIAC_STOCK: &str = "lc-sal-ammoniac";
pub const ZINC_CHLORIDE_STOCK: &str = "lc-zinc-chloride";
pub const ZINC_STOCK: &str = "lc-zinc";
pub const ORE_STOCK: &str = "lc-ore";
pub const FERRUGINOUS_ORE_STOCK: &str = "lc-ore-ferruginous";
pub const CARBON_STOCK: &str = "lc-carbon";
pub const MANGANESE_ASSAY: &str = "lc-manganese-assay";
pub const IRON_ASSAY: &str = "lc-iron-assay";

/// What is seen at the cell that is not a plain look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DryCellEvent {
    /// The run ended early.
    RunStopped(DryCellStop),
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DryCellEvaluation {
    PrepareElectrolyte {
        duration_s: f64,
    },
    Assemble {
        id: String,
        duration_s: f64,
    },
    Run {
        report: Box<DryCellRunReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AssayOre {
        manganese_dioxide: f64,
        iron: f64,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl DryCellEvaluation {
    /// Elements leaving the bench (negative).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Run {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::AssayOre { drained_mol, .. } => drained_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

/// Time an ADV1f operation needs, s. `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::PrepareDryCellElectrolyte { .. } => Some(t.prepare_liquor_s),
        Operation::AssembleDryCell { .. } => Some(t.assemble_s),
        Operation::RunDryCell { duration_s, .. } => checked(*duration_s).map(|d| t.run_setup_s + d),
        Operation::AssayManganeseOre { .. } => Some(t.assay_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = LECLANCHE_SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ADV1f-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The dry-cell bench: water, the two salts, zinc, two manganese ores and carbon, with the ELEC1b
/// meters and the ore analysis.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let p = params().map_err(core)?;
    let b = p.bench;
    let a = p.assay;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    for (id, lot) in [
        (WATER, lots::water(b.water_kg, e)),
        (SAL_AMMONIAC_STOCK, lots::sal_ammoniac(b.sal_ammoniac_kg, e)),
        (
            ZINC_CHLORIDE_STOCK,
            lots::zinc_chloride(b.zinc_chloride_kg, e),
        ),
        (ZINC_STOCK, lots::zinc_can(b.zinc_kg, e)),
        (
            ORE_STOCK,
            lots::manganese_ore(b.ore_kg, b.ore_manganese_dioxide, b.ore_ferric_oxide, e),
        ),
        (
            FERRUGINOUS_ORE_STOCK,
            lots::manganese_ore(
                b.ferruginous_ore_kg,
                b.ferruginous_manganese_dioxide,
                b.ferruginous_ferric_oxide,
                e,
            ),
        ),
        (CARBON_STOCK, lots::carbon(b.carbon_kg, e)),
    ] {
        bench.lots.insert(id.into(), lot.map_err(core)?);
    }
    for id in [MANGANESE_ASSAY, IRON_ASSAY] {
        bench.instruments.insert(
            id.into(),
            Instrument {
                kind: InstrumentKind::Volume,
                resolution: a.resolution,
                random_half_width: a.half_width,
                systematic_bias: 0.0,
                calibration: Calibration::Calibrated,
                uncalibrated_bias: 0.0,
            },
        );
    }
    Ok(bench)
}

/// The ADV1f laboratory.
pub fn leclanche_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_leclanche(standard_bench()?, seed)
}

fn event(r: &mut StepResult, vessel: &str, e: DryCellEvent) {
    r.observations.push(Observation {
        vessel: vessel.into(),
        kind: ObservationKind::Electro(ElectroObservation::DryCellEvent(e)),
    });
}

impl Lab {
    /// ADV1f: the electrochemistry bench with the Leclanche cell.
    pub fn new_leclanche(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.leclanche_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-13-leclanche".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn leclanche(&self) -> Result<(), LabError> {
        if self.leclanche_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_leclanche for the dry cell".into(),
            ))
        }
    }

    fn report_dry_cell(&self, r: &mut StepResult, e: DryCellEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::Leclanche(
                Box::new(e),
            ))));
    }

    pub(crate) fn prepare_dry_cell_electrolyte_op(
        &self,
        b: &mut Bench,
        parts: &[(String, f64)],
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.leclanche()?;
        check_cell_or_lot_empty(b, into)?;
        if parts.is_empty() {
            return Err(LabError::Invalid("a liquid needs at least one part".into()));
        }
        let requests: Vec<(&str, f64)> = parts.iter().map(|(id, kg)| (id.as_str(), *kg)).collect();
        let taken = take_lot_portions(self, b, &requests)?;
        let elements = &self.chemistry.elements;
        let liquid = lots::prepare_liquor(&taken, elements).map_err(core)?;
        let mass = liquid.mass_kg(elements).map_err(core)?;
        b.lots.insert(into.into(), liquid);
        let duration_s = params().map_err(core)?.timing.prepare_liquor_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_dry_cell(r, DryCellEvaluation::PrepareElectrolyte { duration_s });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assemble_dry_cell_op(
        &self,
        b: &mut Bench,
        id: &str,
        zinc: (&str, f64),
        ore: (&str, f64),
        carbon: (&str, f64),
        electrolyte: (&str, f64),
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.leclanche()?;
        check_cell_or_lot_empty(b, id)?;
        let requests = [zinc, ore, carbon, electrolyte];
        let taken = take_lot_portions(self, b, &requests)?;
        let elements = &self.chemistry.elements;
        let cell = DryCell::new(
            &taken[0],
            &taken[1],
            &taken[2],
            &taken[3],
            b.ambient_temperature_k,
            elements,
        )
        .map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::DryCell(Box::new(cell)));
        let duration_s = params().map_err(core)?.timing.assemble_s;
        self.advance(b, duration_s)?;
        for (_, kg) in &requests {
            reading(b, *kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        self.report_dry_cell(
            r,
            DryCellEvaluation::Assemble {
                id: id.into(),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_dry_cell_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        load_ohm: Option<f64>,
        duration_s: f64,
        temperature_k: f64,
        cutoff_v: Option<f64>,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.leclanche()?;
        let p = params().map_err(core)?;
        let mut cell = match b
            .electro_cells
            .get(cell_id)
            .ok_or_else(|| LabError::MissingVessel(cell_id.into()))?
        {
            ElectroCellSlot::DryCell(c) => (**c).clone(),
            _ => return Err(LabError::Invalid(format!("{cell_id} is not a dry cell"))),
        };
        let elements = &self.chemistry.elements;
        let report = cell
            .run(load_ohm, duration_s, temperature_k, cutoff_v, elements)
            .map_err(core)?;
        if load_ohm.is_some()
            && report.run_s <= 0.0
            && let Some(stop) = report.stopped
        {
            return Err(core(stop.error()));
        }
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::DryCell(Box::new(cell)));
        let mut exchange = BTreeMap::new();
        if report.hydrogen_mol > 0.0 {
            exchange.insert("H".to_owned(), -2.0 * report.hydrogen_mol);
        }
        // The clock moves by the time the cell was really left closed or open.
        let total_s = p.timing.run_setup_s + report.run_s;
        self.advance(b, total_s)?;
        for v in [
            report.start_voltage.terminal_v,
            report.end_voltage.terminal_v,
        ] {
            reading(b, v, Unit::Volt, cell_id, VOLTMETER, r, rng)?;
        }
        if load_ohm.is_some() {
            for i in [report.start_voltage.current_a, report.end_voltage.current_a] {
                reading(b, i, Unit::Ampere, cell_id, AMMETER, r, rng)?;
            }
        }
        reading(b, temperature_k, Unit::Kelvin, cell_id, THERMOMETER, r, rng)?;
        if let Some(stop) = report.stopped {
            event(r, cell_id, DryCellEvent::RunStopped(stop));
        }
        self.report_dry_cell(
            r,
            DryCellEvaluation::Run {
                report: Box::new(report),
                atmosphere_exchange_mol: exchange,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_manganese_ore_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.leclanche()?;
        let p = params().map_err(core)?;
        let a = p.assay;
        if !(sample_kg.is_finite()
            && (a.minimum_sample_kg..=a.maximum_sample_kg).contains(&sample_kg))
        {
            return Err(LabError::Invalid(
                "sample outside the 1-50 g of the ore analysis".into(),
            ));
        }
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let sample: &Lot = &taken[0];
        if sample.material != MANGANESE_ORE && sample.material != DEPOLARIZER {
            return Err(LabError::Invalid(
                "the sample is not a manganese ore".into(),
            ));
        }
        let elements = &self.chemistry.elements;
        let inv = Inv::from_lot(sample).map_err(core)?;
        let mass = sample.mass_kg(elements).map_err(core)?;
        let manganese_dioxide = inv.kg_of(Sp::MnO2, elements).map_err(core)? / mass;
        let iron = 2.0
            * inv.get(Sp::Hematite)
            * species_molar_mass_formula("Fe", elements)
                .map_err(|e| LabError::Chemistry(e.to_string()))?
            / mass;
        let drained_mol = sample
            .element_mol(elements)
            .map_err(core)?
            .into_iter()
            .map(|(k, v)| (k, -v))
            .collect();
        let duration_s = p.timing.assay_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        reading(
            b,
            manganese_dioxide,
            Unit::Fraction,
            lot,
            MANGANESE_ASSAY,
            r,
            rng,
        )?;
        reading(b, iron, Unit::Fraction, lot, IRON_ASSAY, r, rng)?;
        self.report_dry_cell(
            r,
            DryCellEvaluation::AssayOre {
                manganese_dioxide,
                iron,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}

// The materials the lots of this bench carry, for the research crate.
pub const MATERIALS: [&str; 5] = [MANGANESE_ORE, CARBON, LIQUOR, DEPOLARIZER, PASTE];
