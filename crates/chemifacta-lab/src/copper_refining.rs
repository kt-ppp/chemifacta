//! ELEC3b copper refining on the electrochemistry bench:
//! - make a bath from water, copper sulphate crystals, oil of vitriol and
//!   dilute hydrochloric acid (`PrepareRefiningBath`);
//! - charge a cell with a crude copper anode, a copper starter sheet and the
//!   bath (`AssembleRefiningCell`);
//! - pass current from the bench supply at a set temperature
//!   (`RunRefiningCell`);
//! - analyse a bath sample for copper, free acid, arsenic, nickel, iron and
//!   chloride (`AssayRefiningBath`) and a solid sample (anode, cathode or slime)
//!   for copper, silver, gold, arsenic, antimony, nickel, iron and lead
//!   (`AssayRefiningSolid`).
//!
//! Weighing the electrodes, looking and taking the cell apart are the ELEC1b
//! operations (taking apart gives the slime as `catholyte_out`). Chemistry
//! stays in `chemifacta_core::electro::copper_refining`; truths go into
//! `Warning::Electro` (redacted by `player_view`). Every operation advances the
//! clock by [`operation_seconds`] (RT1). The hydrogen of the cathode goes to the
//! hood.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    electro::copper_refining::{
        AnodeGradeName, Inv, RefiningCell, RefiningRunReport, RefiningStop,
        assay::{self, BathAssay, SolidAssay},
        lots,
        params::{COPPER_REFINING_SOURCE, params},
        species::{BATH, CRUDE_ANODE, HYDROCHLORIC_ACID, OIL_OF_VITRIOL, SLIME, STARTER_SHEET},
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

/// Manifest tag of the ELEC3b bench (replay selects it).
pub const MODEL_TAG: &str = "ELEC3b-copper-refining-Ulke1903-PHREEQC";

// Stocks and apparatus (opaque IDs; no UI strings).
pub const WATER: &str = "cr-water";
pub const CHALCANTHITE: &str = "cr-chalcanthite";
pub const OIL_OF_VITRIOL_STOCK: &str = "cr-oil-of-vitriol";
pub const HYDROCHLORIC_ACID_STOCK: &str = "cr-hydrochloric-acid";
pub const STARTER_SHEET_STOCK: &str = "cr-starter-sheet";
pub const ANODE_FIRE_REFINED: &str = "cr-anode-fire-refined";
pub const ANODE_BLISTER: &str = "cr-anode-blister";
pub const ANODE_NICKELIFEROUS: &str = "cr-anode-nickeliferous";

/// Bath analyses (instrument names of the readings), g/L.
pub const BATH_COPPER: &str = "cr-bath-copper";
pub const BATH_ACID: &str = "cr-bath-acid";
pub const BATH_ARSENIC: &str = "cr-bath-arsenic";
pub const BATH_NICKEL: &str = "cr-bath-nickel";
pub const BATH_IRON: &str = "cr-bath-iron";
pub const BATH_CHLORIDE: &str = "cr-bath-chloride";

/// MET2S-1.1: readings worked from the player's weighings of a refining run:
/// the anode's loss and the cathode's gain (kg), the cathode current
/// efficiency (fraction).
pub const ANODE_LOSS: &str = "cr-anode-loss";
pub const CATHODE_GAIN: &str = "cr-cathode-gain";
pub const CURRENT_EFFICIENCY: &str = "cr-current-efficiency";

/// Solid analyses, mass fractions.
pub const SOLID_COPPER: &str = "cr-solid-copper";
pub const SOLID_SILVER: &str = "cr-solid-silver";
pub const SOLID_GOLD: &str = "cr-solid-gold";
pub const SOLID_ARSENIC: &str = "cr-solid-arsenic";
pub const SOLID_ANTIMONY: &str = "cr-solid-antimony";
pub const SOLID_NICKEL: &str = "cr-solid-nickel";
pub const SOLID_IRON: &str = "cr-solid-iron";
pub const SOLID_LEAD: &str = "cr-solid-lead";

/// What is seen at the refining cell that is not a plain look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefiningEvent {
    /// The supply cut out: the anode was all used, or the bath left the
    /// model's range.
    SupplyStopped(RefiningStop),
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RefiningEvaluation {
    PrepareBath {
        duration_s: f64,
    },
    Assemble {
        id: String,
        duration_s: f64,
    },
    Run {
        report: Box<RefiningRunReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        /// The bath was short of copper at some time of the run.
        short_of_copper: bool,
        /// The bath was nearly neutral at some time of the run.
        nearly_neutral: bool,
        duration_s: f64,
    },
    AssayBath {
        truth: Box<BathAssay>,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AssaySolid {
        truth: Box<SolidAssay>,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl RefiningEvaluation {
    /// Elements leaving the bench (negative) or entering it from the air
    /// (positive).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Run {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::AssayBath { drained_mol, .. } | Self::AssaySolid { drained_mol, .. } => {
                drained_mol.clone()
            }
            _ => BTreeMap::new(),
        }
    }
}

/// Time an ELEC3b operation needs, s (RT1). `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::PrepareRefiningBath { .. } => Some(t.prepare_bath_s),
        Operation::AssembleRefiningCell { .. } => Some(t.assemble_s),
        Operation::RunRefiningCell { duration_s, .. } => checked(*duration_s).map(|d| t.heat_s + d),
        Operation::AssayRefiningBath { .. } => Some(t.assay_bath_s),
        Operation::AssayRefiningSolid { .. } => Some(t.assay_solid_s),
        Operation::CalculateElectrodeMassChange { .. }
        | Operation::CalculateCurrentEfficiency { .. } => Some(0.0),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = COPPER_REFINING_SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ELEC3b-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn analysis_instrument(resolution: f64, half_width: f64) -> Instrument {
    Instrument {
        kind: InstrumentKind::Volume,
        resolution,
        random_half_width: half_width,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    }
}

/// The copper refining bench: stocks of the three anode grades, starter
/// sheets, water, crystals and acids, with the ELEC1b meters and the
/// analysis instruments.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let p = params().map_err(core)?;
    let b = p.bench;
    let a = p.assay;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    for (id, lot) in [
        (WATER, lots::water(b.water_kg, e)),
        (CHALCANTHITE, lots::chalcanthite(b.chalcanthite_kg, e)),
        (
            OIL_OF_VITRIOL_STOCK,
            lots::oil_of_vitriol(b.oil_of_vitriol_kg, e),
        ),
        (
            HYDROCHLORIC_ACID_STOCK,
            lots::hydrochloric_acid(b.hydrochloric_acid_kg, e),
        ),
        (
            STARTER_SHEET_STOCK,
            lots::starter_sheet(b.starter_sheet_kg, e),
        ),
        (
            ANODE_FIRE_REFINED,
            lots::crude_anode(AnodeGradeName::FireRefined, b.anode_plate_kg, e),
        ),
        (
            ANODE_BLISTER,
            lots::crude_anode(AnodeGradeName::Blister, b.anode_plate_kg, e),
        ),
        (
            ANODE_NICKELIFEROUS,
            lots::crude_anode(AnodeGradeName::Nickeliferous, b.anode_plate_kg, e),
        ),
    ] {
        bench.lots.insert(id.into(), lot.map_err(core)?);
    }
    for (id, half) in [
        (BATH_COPPER, a.bath_half_width_copper),
        (BATH_ACID, a.bath_half_width_acid),
        (BATH_ARSENIC, a.bath_half_width_arsenic),
        (BATH_NICKEL, a.bath_half_width_nickel),
        (BATH_IRON, a.bath_half_width_iron),
        (BATH_CHLORIDE, a.bath_half_width_chloride),
    ] {
        bench
            .instruments
            .insert(id.into(), analysis_instrument(a.bath_resolution, half));
    }
    for (id, half) in [
        (SOLID_COPPER, a.solid_half_width_copper),
        (SOLID_SILVER, a.solid_half_width_silver),
        (SOLID_GOLD, a.solid_half_width_gold),
        (SOLID_ARSENIC, a.solid_half_width_arsenic),
        (SOLID_ANTIMONY, a.solid_half_width_antimony),
        (SOLID_NICKEL, a.solid_half_width_nickel),
        (SOLID_IRON, a.solid_half_width_iron),
        (SOLID_LEAD, a.solid_half_width_lead),
    ] {
        bench
            .instruments
            .insert(id.into(), analysis_instrument(a.solid_resolution, half));
    }
    Ok(bench)
}

/// The ELEC3b laboratory.
pub fn copper_refining_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_copper_refining(standard_bench()?, seed)
}

fn drained(lot: &Lot, elements: &ElementTable) -> Result<BTreeMap<String, f64>, LabError> {
    Ok(lot
        .element_mol(elements)
        .map_err(core)?
        .into_iter()
        .map(|(k, v)| (k, -v))
        .collect())
}

fn event(r: &mut StepResult, vessel: &str, e: RefiningEvent) {
    r.observations.push(Observation {
        vessel: vessel.into(),
        kind: ObservationKind::Electro(ElectroObservation::RefiningEvent(e)),
    });
}

fn check_sample(sample_kg: f64) -> Result<(), LabError> {
    let a = params().map_err(core)?.assay;
    if sample_kg.is_finite() && (a.minimum_sample_kg..=a.maximum_sample_kg).contains(&sample_kg) {
        Ok(())
    } else {
        Err(LabError::Invalid(
            "sample outside the 1-50 g of the analyses".into(),
        ))
    }
}

impl Lab {
    /// ELEC3b: the electrochemistry bench with the copper refining cell.
    pub fn new_copper_refining(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.copper_refining_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-11-copper-refining".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn copper_refining(&self) -> Result<(), LabError> {
        if self.copper_refining_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_copper_refining for the refining cell".into(),
            ))
        }
    }

    /// The balance's standard uncertainty and maximum error of one weighing.
    fn balance_for_calculation(
        &self,
        b: &Bench,
        balance: &str,
    ) -> Result<(f64, f64, f64, crate::model::Calibration), LabError> {
        self.copper_refining()?;
        let i = b
            .instruments
            .get(balance)
            .ok_or_else(|| LabError::MissingEquipment(balance.into()))?;
        if i.kind != InstrumentKind::Balance {
            return Err(LabError::Invalid("weighings need a balance".into()));
        }
        let u = ((i.random_half_width / 3.0_f64.sqrt()).hypot(i.resolution / 12.0_f64.sqrt()))
            .hypot(i.systematic_bias);
        let bound = 2.0 * (i.random_half_width + 0.5 * i.resolution + i.systematic_bias.abs());
        Ok((u, bound, i.resolution, i.calibration))
    }

    /// MET2S-1.1: an electrode's mass change over a run from two weighings.
    pub(crate) fn calculate_electrode_mass_change(
        &self,
        b: &Bench,
        balance: &str,
        side: crate::electro::ElectrodeSide,
        before_kg: f64,
        after_kg: f64,
    ) -> Result<Measurement, LabError> {
        let (u, bound, resolution, calibration) = self.balance_for_calculation(b, balance)?;
        if !(before_kg.is_finite() && before_kg > 0.0 && after_kg.is_finite() && after_kg > 0.0) {
            return Err(LabError::Invalid("weighings must be positive".into()));
        }
        let (value, instrument) = match side {
            crate::electro::ElectrodeSide::Anode => (before_kg - after_kg, ANODE_LOSS),
            crate::electro::ElectrodeSide::Cathode => (after_kg - before_kg, CATHODE_GAIN),
        };
        Ok(Measurement {
            vessel: String::new(),
            instrument: instrument.into(),
            time_s: b.elapsed_s,
            value,
            unit: Unit::Kilogram,
            resolution,
            standard_uncertainty: u * 2.0_f64.sqrt(),
            maximum_error: bound * 2.0,
            calibration,
        })
    }

    /// MET2S-1.1: the cathode current efficiency, the weighed gain over what
    /// Faraday's law gives for the charge passed [the ammeter's own error is
    /// not carried: simplification].
    pub(crate) fn calculate_current_efficiency(
        &self,
        b: &Bench,
        balance: &str,
        gain_kg: f64,
        charge_c: f64,
    ) -> Result<Measurement, LabError> {
        let (u, bound, resolution, calibration) = self.balance_for_calculation(b, balance)?;
        if !(gain_kg.is_finite() && charge_c.is_finite() && charge_c > 0.0) {
            return Err(LabError::Invalid("gain and charge must be given".into()));
        }
        let cu = chemifacta_core::metallurgy::lot::species_molar_mass_formula(
            "Cu",
            &self.chemistry.elements,
        )
        .map_err(|e| LabError::Invalid(e.to_string()))?;
        let theory_kg = charge_c / (2.0 * chemifacta_core::electro::FARADAY_C_PER_MOL) * cu;
        let value = gain_kg / theory_kg;
        Ok(Measurement {
            vessel: String::new(),
            instrument: CURRENT_EFFICIENCY.into(),
            time_s: b.elapsed_s,
            value,
            unit: Unit::Fraction,
            resolution: resolution / theory_kg,
            standard_uncertainty: u * 2.0_f64.sqrt() / theory_kg,
            maximum_error: bound * 2.0 / theory_kg,
            calibration,
        })
    }

    fn report_refining(&self, r: &mut StepResult, e: RefiningEvaluation) {
        r.warnings.push(Warning::Electro(Box::new(
            ElectroEvaluation::CopperRefining(Box::new(e)),
        )));
    }

    pub(crate) fn prepare_refining_bath_op(
        &self,
        b: &mut Bench,
        parts: &[(String, f64)],
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_refining()?;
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
        self.report_refining(r, RefiningEvaluation::PrepareBath { duration_s });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assemble_refining_cell_op(
        &self,
        b: &mut Bench,
        id: &str,
        anode: (&str, f64),
        cathode: (&str, f64),
        bath: (&str, f64),
        gap_m: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_refining()?;
        check_cell_or_lot_empty(b, id)?;
        let requests = [anode, cathode, bath];
        let taken = take_lot_portions(self, b, &requests)?;
        let elements = &self.chemistry.elements;
        let p = params().map_err(core)?;
        let cell = RefiningCell::new(
            &taken[0],
            &taken[1],
            &taken[2],
            p.bench.electrode_area_m2,
            gap_m,
            b.ambient_temperature_k,
            elements,
        )
        .map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Refining(Box::new(cell)));
        let duration_s = p.timing.assemble_s;
        self.advance(b, duration_s)?;
        for (_, kg) in &requests {
            reading(b, *kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        self.report_refining(
            r,
            RefiningEvaluation::Assemble {
                id: id.into(),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_refining_cell_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_refining()?;
        let p = params().map_err(core)?;
        if !(current_a.is_finite() && current_a > 0.0 && current_a <= p.bench.max_current_a) {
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
            ElectroCellSlot::Refining(c) => (**c).clone(),
            _ => {
                return Err(LabError::Invalid(format!(
                    "{cell_id} is not a copper refining cell"
                )));
            }
        };
        let elements = &self.chemistry.elements;
        let was_short = cell.was_short_of_copper;
        let was_neutral = cell.was_nearly_neutral;
        cell.was_short_of_copper = false;
        cell.was_nearly_neutral = false;
        let report = cell
            .run(current_a, duration_s, temperature_k, elements)
            .map_err(core)?;
        if report.run_s <= 0.0 {
            return Err(match report.stopped {
                Some(stop) => core(stop.error()),
                None => LabError::Invalid("run duration must be positive".into()),
            });
        }
        let (short_of_copper, nearly_neutral) = (cell.was_short_of_copper, cell.was_nearly_neutral);
        cell.was_short_of_copper |= was_short;
        cell.was_nearly_neutral |= was_neutral;
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::Refining(Box::new(cell)));
        // Hydrogen goes to the hood; the oxygen the slime copper took comes
        // from the air.
        let mut exchange = BTreeMap::new();
        if report.hydrogen_mol > 0.0 {
            exchange.insert("H".to_owned(), -2.0 * report.hydrogen_mol);
        }
        if report.oxygen_absorbed_mol > 0.0 {
            exchange.insert("O".to_owned(), 2.0 * report.oxygen_absorbed_mol);
        }
        let total_s = p.timing.heat_s + duration_s;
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
            event(r, cell_id, RefiningEvent::SupplyStopped(stop));
        }
        self.report_refining(
            r,
            RefiningEvaluation::Run {
                report: Box::new(report),
                atmosphere_exchange_mol: exchange,
                short_of_copper,
                nearly_neutral,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_refining_bath_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_refining()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let sample = &taken[0];
        if sample.material != BATH {
            return Err(LabError::Invalid("the sample is not a bath".into()));
        }
        let elements = &self.chemistry.elements;
        let inv = Inv::from_lot(sample).map_err(core)?;
        let truth = assay::bath_assay(&inv, b.ambient_temperature_k, elements).map_err(core)?;
        let drained_mol = drained(sample, elements)?;
        let duration_s = params().map_err(core)?.timing.assay_bath_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        for (name, value) in [
            (BATH_COPPER, truth.copper_g_per_l),
            (BATH_ACID, truth.acid_g_per_l),
            (BATH_ARSENIC, truth.arsenic_g_per_l),
            (BATH_NICKEL, truth.nickel_g_per_l),
            (BATH_IRON, truth.iron_g_per_l),
            (BATH_CHLORIDE, truth.chloride_g_per_l),
        ] {
            reading(b, value, Unit::KilogramPerCubicMetre, lot, name, r, rng)?;
        }
        self.report_refining(
            r,
            RefiningEvaluation::AssayBath {
                truth: Box::new(truth),
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_refining_solid_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_refining()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let sample = &taken[0];
        if !matches!(
            sample.material.as_str(),
            CRUDE_ANODE | STARTER_SHEET | SLIME
        ) {
            return Err(LabError::Invalid(
                "the sample is not an anode, a cathode or slime".into(),
            ));
        }
        let elements = &self.chemistry.elements;
        let inv = Inv::from_lot(sample).map_err(core)?;
        let truth = assay::solid_assay(&inv, elements).map_err(core)?;
        let drained_mol = drained(sample, elements)?;
        let duration_s = params().map_err(core)?.timing.assay_solid_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        for (name, value) in [
            (SOLID_COPPER, truth.copper),
            (SOLID_SILVER, truth.silver),
            (SOLID_GOLD, truth.gold),
            (SOLID_ARSENIC, truth.arsenic),
            (SOLID_ANTIMONY, truth.antimony),
            (SOLID_NICKEL, truth.nickel),
            (SOLID_IRON, truth.iron),
            (SOLID_LEAD, truth.lead),
        ] {
            reading(b, value, Unit::Fraction, lot, name, r, rng)?;
        }
        self.report_refining(
            r,
            RefiningEvaluation::AssaySolid {
                truth: Box::new(truth),
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}

// The materials the lots of this bench carry, for the research crate.
pub const MATERIALS: [&str; 6] = [
    CRUDE_ANODE,
    BATH,
    SLIME,
    STARTER_SHEET,
    OIL_OF_VITRIOL,
    HYDROCHLORIC_ACID,
];
