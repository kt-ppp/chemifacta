//! ADV1f-2: the nickel bench, on the electrochemistry bench:
//! - the dry route of the sulfide ore: `RoastNickelOre`, `SmeltNickelMatte`, `RefineNickelMatte`,
//!   `DeadRoastNickelMatte`, `ReduceNickelOxide`;
//! - the battery's hydroxide: `DissolveNickelOxide`, `PrecipitateNickelHydroxide`;
//! - the nickel-iron cell: `AssembleNickelIronCell`, `RunNickelIronCell`;
//! - nickel, iron and sulfur of a sample: `AssayNickelSample`.
//!
//! Weighing, looking and taking the cell apart are the ELEC1b operations (the nickel plate is the
//! "anode" side as in the lead-acid cell, the iron plate the "cathode" side; the potash comes out as
//! `anolyte_out`). Chemistry stays in `chemifacta_core`; truths go into `Warning::Electro`
//! (redacted by `player_view`). Every operation advances the clock by [`operation_seconds`] (a run
//! by the time the cell really ran). The gases of the furnaces and of the cell go to the room.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    electro::nickel_iron::{
        NickelIronCell, NickelIronDirection, NickelIronRunReport, NickelIronStop, hydroxide, lots,
        params::{NICKEL_IRON_SOURCE, params},
    },
    element::ElementTable,
    metallurgy::{
        lot::{Lot, species_molar_mass_formula},
        nickel::{self, MatteSettings, ReductionSettings, RoastSettings},
    },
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

/// Manifest tag of the ADV1f-2 bench (replay selects it).
pub const MODEL_TAG: &str = "ADV1f-nickel-USGS-B2131-NBS-C500-C92";

// Stocks and apparatus (opaque IDs; no UI strings).
pub const ORE_STOCK: &str = "ni-ore";
pub const IRON_FLUX_STOCK: &str = "ni-iron-ore";
pub const LIMESTONE_STOCK: &str = "ni-limestone";
pub const SILICA_STOCK: &str = "ni-silica";
pub const CHARCOAL_STOCK: &str = "ni-charcoal";
pub const ACID_STOCK: &str = "ni-acid";
pub const SODA_STOCK: &str = "ni-soda";
pub const POTASH_STOCK: &str = "ni-potash";
pub const IRON_STOCK: &str = "ni-iron-powder";
pub const HYDROXIDE_STOCK: &str = "ni-hydroxide";
pub const GRAPHITE_STOCK: &str = "ni-graphite";
pub const FLAKE_STOCK: &str = "ni-flake";
pub const NICKEL_ASSAY: &str = "ni-nickel-assay";
pub const IRON_ASSAY: &str = "ni-iron-assay";
pub const SULFUR_ASSAY: &str = "ni-sulfur-assay";

/// What is seen at the cell that is not a plain look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NickelEvent {
    /// The run ended early.
    RunStopped(NickelIronStop),
}

/// One furnace or beaker step as it went (backend truth).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NickelStep {
    Roast,
    Smelt,
    Refine,
    DeadRoast,
    Reduce,
    Dissolve,
    Precipitate,
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NickelEvaluation {
    Step {
        step: NickelStep,
        /// Grade of the matte, share of nickel kept or of the oxide reduced.
        matte_grade: Option<f64>,
        nickel_recovery: Option<f64>,
        slag_sio2: Option<f64>,
        /// Heat the reactions gave off (negative: took in), J; `None` where the model has none.
        heat_released_j: Option<f64>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Assemble {
        id: String,
        duration_s: f64,
    },
    Run {
        report: Box<NickelIronRunReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Assay {
        nickel: f64,
        iron: f64,
        sulfur: f64,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl NickelEvaluation {
    /// Elements the bench took from the room (+) or gave away (-).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Step {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Run {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::Assay { drained_mol, .. } => drained_mol.clone(),
            Self::Assemble { .. } => BTreeMap::new(),
        }
    }
}

/// Time an ADV1f-2 operation needs, s. `None` for other operations and for settings the model
/// refuses.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let p = params().ok()?;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::RoastNickelOre {
            temperature_k,
            air_ratio,
            hold_s,
            ..
        } => roast_settings(*temperature_k, *air_ratio, *hold_s)
            .roast_seconds()
            .ok(),
        Operation::SmeltNickelMatte { hold_s, .. } => {
            MatteSettings { hold_s: *hold_s }.seconds().ok()
        }
        Operation::RefineNickelMatte { .. } => nickel::refine_seconds().ok(),
        Operation::DeadRoastNickelMatte {
            temperature_k,
            air_ratio,
            hold_s,
            ..
        } => roast_settings(*temperature_k, *air_ratio, *hold_s)
            .dead_roast_seconds()
            .ok(),
        Operation::ReduceNickelOxide {
            temperature_k,
            hold_s,
            ..
        } => ReductionSettings {
            temperature_k: *temperature_k,
            hold_s: *hold_s,
        }
        .seconds()
        .ok(),
        Operation::DissolveNickelOxide { .. } => Some(p.hydroxide.dissolve_s),
        Operation::PrecipitateNickelHydroxide { .. } => Some(p.hydroxide.precipitate_s),
        Operation::AssembleNickelIronCell { .. } => Some(p.timing.assemble_s),
        Operation::RunNickelIronCell { duration_s, .. } => {
            checked(*duration_s).map(|d| p.timing.run_setup_s + d)
        }
        Operation::AssayNickelSample { .. } => Some(p.timing.assay_s),
        _ => None,
    }
}

fn roast_settings(temperature_k: f64, air_ratio: f64, hold_s: f64) -> RoastSettings {
    RoastSettings {
        temperature_k,
        air_ratio,
        hold_s,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = NICKEL_IRON_SOURCE
        .bytes()
        .chain(nickel::VALUES_SOURCE.bytes())
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ADV1f-nickel-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The nickel bench: ore, fluxes and charcoal, acid and lyes, iron, conductors and a bought
/// hydroxide, with the ELEC1b meters and the analysis.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let p = params().map_err(core)?;
    let b = p.bench;
    let a = p.assay;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    for (id, lot) in [
        (
            ORE_STOCK,
            lots::nickel_ore(b.ore_kg, b.ore_millerite, b.ore_pyrite, e),
        ),
        (IRON_FLUX_STOCK, lots::iron_flux(b.iron_flux_kg, e)),
        (LIMESTONE_STOCK, lots::limestone(b.limestone_kg, e)),
        (SILICA_STOCK, lots::silica(b.silica_kg, e)),
        (CHARCOAL_STOCK, lots::charcoal(b.charcoal_kg, e)),
        (ACID_STOCK, lots::dilute_acid(b.acid_water_kg, b.acid_kg, e)),
        (SODA_STOCK, lots::soda_lye(b.soda_water_kg, b.soda_kg, e)),
        (
            POTASH_STOCK,
            lots::potash_lye(b.potash_water_kg, b.potash_kg, e),
        ),
        (IRON_STOCK, lots::iron_powder(b.iron_kg, e)),
        (HYDROXIDE_STOCK, lots::nickel_hydroxide(b.hydroxide_kg, e)),
        (
            GRAPHITE_STOCK,
            chemifacta_core::electro::leclanche::lots::carbon(b.graphite_kg, e),
        ),
        (FLAKE_STOCK, lots::nickel_flake(b.nickel_flake_kg, e)),
    ] {
        bench.lots.insert(id.into(), lot.map_err(core)?);
    }
    for id in [NICKEL_ASSAY, IRON_ASSAY, SULFUR_ASSAY] {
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

/// The ADV1f-2 laboratory.
pub fn nickel_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_nickel(standard_bench()?, seed)
}

/// Put a product in an empty container; nothing when the step left none of it.
fn put(b: &mut Bench, id: &str, lot: Lot) {
    if !lot.components.is_empty() {
        b.lots.insert(id.into(), lot);
    }
}

impl Lab {
    /// ADV1f-2: the electrochemistry bench with the nickel furnaces and the nickel-iron cell.
    pub fn new_nickel(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.nickel_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-14-nickel".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn nickel(&self) -> Result<(), LabError> {
        if self.nickel_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_nickel for the nickel bench".into(),
            ))
        }
    }

    fn report_nickel(&self, r: &mut StepResult, e: NickelEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::Nickel(
                Box::new(e),
            ))));
    }

    /// Check the destinations, take the portions, and return them.
    fn nickel_take(
        &self,
        b: &mut Bench,
        requests: &[(&str, f64)],
        outputs: &[&str],
    ) -> Result<Vec<Lot>, LabError> {
        self.nickel()?;
        let taken = take_lot_portions(self, b, requests)?;
        for (i, id) in outputs.iter().enumerate() {
            if outputs[..i].contains(id) {
                return Err(LabError::Invalid(
                    "choose distinct destination containers".into(),
                ));
            }
            check_cell_or_lot_empty(b, id)?;
        }
        Ok(taken)
    }

    /// Advance the clock, weigh the products and record the truth.
    #[allow(clippy::too_many_arguments)]
    fn nickel_finish(
        &self,
        b: &mut Bench,
        products: Vec<(&str, Lot)>,
        truth: NickelEvaluation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let duration_s = match &truth {
            NickelEvaluation::Step { duration_s, .. } => *duration_s,
            _ => 0.0,
        };
        let elements = &self.chemistry.elements;
        let mut weighed = Vec::new();
        for (id, lot) in products {
            if !lot.components.is_empty() {
                weighed.push((id, lot.mass_kg(elements).map_err(core)?));
                put(b, id, lot);
            }
        }
        self.advance(b, duration_s)?;
        for (id, mass) in weighed {
            reading(b, mass, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        self.report_nickel(r, truth);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn roast_nickel_op(
        &self,
        b: &mut Bench,
        dead: bool,
        lot: &str,
        mass_kg: f64,
        settings: RoastSettings,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let taken = self.nickel_take(b, &[(lot, mass_kg)], &[into])?;
        let elements = &self.chemistry.elements;
        let result = if dead {
            nickel::dead_roast(&taken[0], &settings, elements)
        } else {
            nickel::roast(&taken[0], &settings, elements)
        }
        .map_err(core)?;
        let truth = NickelEvaluation::Step {
            step: if dead {
                NickelStep::DeadRoast
            } else {
                NickelStep::Roast
            },
            matte_grade: None,
            nickel_recovery: None,
            slag_sio2: None,
            heat_released_j: Some(-result.reaction_enthalpy_j),
            atmosphere_exchange_mol: result.atmosphere_exchange_mol,
            duration_s: result.duration_s,
        };
        self.nickel_finish(b, vec![(into, result.product)], truth, r, rng)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn smelt_nickel_op(
        &self,
        b: &mut Bench,
        calcine: &(String, f64),
        fluxes: &[(String, f64)],
        hold_s: f64,
        matte_out: &str,
        slag_out: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let requests: Vec<(&str, f64)> = std::iter::once(calcine)
            .chain(fluxes)
            .map(|(id, kg)| (id.as_str(), *kg))
            .collect();
        let taken = self.nickel_take(b, &requests, &[matte_out, slag_out])?;
        let rest: Vec<&Lot> = taken[1..].iter().collect();
        let result = nickel::smelt(
            &taken[0],
            &rest,
            &MatteSettings { hold_s },
            &self.chemistry.elements,
        )
        .map_err(core)?;
        let truth = NickelEvaluation::Step {
            step: NickelStep::Smelt,
            matte_grade: Some(result.matte_grade),
            nickel_recovery: Some(result.nickel_recovery),
            slag_sio2: Some(result.slag_sio2),
            heat_released_j: None,
            atmosphere_exchange_mol: result.atmosphere_exchange_mol,
            duration_s: result.duration_s,
        };
        self.nickel_finish(
            b,
            vec![(matte_out, result.matte), (slag_out, result.slag)],
            truth,
            r,
            rng,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn refine_nickel_op(
        &self,
        b: &mut Bench,
        matte: &(String, f64),
        fluxes: &[(String, f64)],
        into: &str,
        slag_out: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let requests: Vec<(&str, f64)> = std::iter::once(matte)
            .chain(fluxes)
            .map(|(id, kg)| (id.as_str(), *kg))
            .collect();
        let taken = self.nickel_take(b, &requests, &[into, slag_out])?;
        let rest: Vec<&Lot> = taken[1..].iter().collect();
        let result = nickel::refine(&taken[0], &rest, &self.chemistry.elements).map_err(core)?;
        let truth = NickelEvaluation::Step {
            step: NickelStep::Refine,
            matte_grade: Some(result.matte_grade_out),
            nickel_recovery: Some(result.nickel_recovery),
            slag_sio2: Some(result.slag_sio2),
            heat_released_j: None,
            atmosphere_exchange_mol: result.atmosphere_exchange_mol,
            duration_s: result.duration_s,
        };
        self.nickel_finish(
            b,
            vec![(into, result.refined), (slag_out, result.slag)],
            truth,
            r,
            rng,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reduce_nickel_op(
        &self,
        b: &mut Bench,
        oxide: &(String, f64),
        charcoal: &(String, f64),
        temperature_k: f64,
        hold_s: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let requests = [
            (oxide.0.as_str(), oxide.1),
            (charcoal.0.as_str(), charcoal.1),
        ];
        let taken = self.nickel_take(b, &requests, &[into])?;
        let result = nickel::reduce(
            &taken[0],
            &taken[1],
            &ReductionSettings {
                temperature_k,
                hold_s,
            },
            &self.chemistry.elements,
        )
        .map_err(core)?;
        let truth = NickelEvaluation::Step {
            step: NickelStep::Reduce,
            matte_grade: None,
            nickel_recovery: Some(result.oxide_reduced),
            slag_sio2: None,
            heat_released_j: Some(-result.reaction_enthalpy_j),
            atmosphere_exchange_mol: result.atmosphere_exchange_mol,
            duration_s: result.duration_s,
        };
        self.nickel_finish(b, vec![(into, result.metal)], truth, r, rng)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dissolve_nickel_op(
        &self,
        b: &mut Bench,
        oxide: &(String, f64),
        acid: &(String, f64),
        into: &str,
        residue_out: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let requests = [(oxide.0.as_str(), oxide.1), (acid.0.as_str(), acid.1)];
        let taken = self.nickel_take(b, &requests, &[into, residue_out])?;
        let result =
            hydroxide::dissolve(&taken[0], &taken[1], &self.chemistry.elements).map_err(core)?;
        let truth = NickelEvaluation::Step {
            step: NickelStep::Dissolve,
            matte_grade: None,
            nickel_recovery: None,
            slag_sio2: None,
            heat_released_j: Some(result.heat_j),
            atmosphere_exchange_mol: BTreeMap::new(),
            duration_s: params().map_err(core)?.hydroxide.dissolve_s,
        };
        self.nickel_finish(
            b,
            vec![(into, result.liquor), (residue_out, result.residue)],
            truth,
            r,
            rng,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn precipitate_nickel_op(
        &self,
        b: &mut Bench,
        liquor: &(String, f64),
        soda: &(String, f64),
        into: &str,
        filtrate_out: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let requests = [(liquor.0.as_str(), liquor.1), (soda.0.as_str(), soda.1)];
        let taken = self.nickel_take(b, &requests, &[into, filtrate_out])?;
        let result =
            hydroxide::precipitate(&taken[0], &taken[1], &self.chemistry.elements).map_err(core)?;
        let truth = NickelEvaluation::Step {
            step: NickelStep::Precipitate,
            matte_grade: None,
            nickel_recovery: Some(result.nickel_recovery),
            slag_sio2: None,
            heat_released_j: Some(result.heat_j),
            atmosphere_exchange_mol: BTreeMap::new(),
            duration_s: params().map_err(core)?.hydroxide.precipitate_s,
        };
        self.nickel_finish(
            b,
            vec![(into, result.cake), (filtrate_out, result.filtrate)],
            truth,
            r,
            rng,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assemble_nickel_iron_op(
        &self,
        b: &mut Bench,
        id: &str,
        parts: [&(String, f64); 4],
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let requests = parts.map(|(lot, kg)| (lot.as_str(), *kg));
        let taken = self.nickel_take(b, &requests, &[id])?;
        let cell = NickelIronCell::new(
            &taken[0],
            &taken[1],
            &taken[2],
            &taken[3],
            b.ambient_temperature_k,
            &self.chemistry.elements,
        )
        .map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::NickelIron(Box::new(cell)));
        let duration_s = params().map_err(core)?.timing.assemble_s;
        self.advance(b, duration_s)?;
        for (_, kg) in &requests {
            reading(b, *kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        self.report_nickel(
            r,
            NickelEvaluation::Assemble {
                id: id.into(),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_nickel_iron_op(
        &self,
        b: &mut Bench,
        cell_id: &str,
        direction: NickelIronDirection,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        limit_v: Option<f64>,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.nickel()?;
        let p = params().map_err(core)?;
        let mut cell = match b
            .electro_cells
            .get(cell_id)
            .ok_or_else(|| LabError::MissingVessel(cell_id.into()))?
        {
            ElectroCellSlot::NickelIron(c) => (**c).clone(),
            _ => {
                return Err(LabError::Invalid(format!(
                    "{cell_id} is not a nickel-iron cell"
                )));
            }
        };
        let report = cell
            .run(
                direction,
                current_a,
                duration_s,
                temperature_k,
                limit_v,
                &self.chemistry.elements,
            )
            .map_err(core)?;
        if report.run_s <= 0.0
            && let Some(stop) = report.stopped
        {
            return Err(core(stop.error()));
        }
        b.electro_cells
            .insert(cell_id.into(), ElectroCellSlot::NickelIron(Box::new(cell)));
        let mut exchange = BTreeMap::new();
        if report.hydrogen_mol > 0.0 {
            exchange.insert("H".to_owned(), -2.0 * report.hydrogen_mol);
        }
        if report.oxygen_mol > 0.0 {
            exchange.insert("O".to_owned(), -2.0 * report.oxygen_mol);
        }
        let total_s = p.timing.run_setup_s + report.run_s;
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
            r.observations.push(Observation {
                vessel: cell_id.into(),
                kind: ObservationKind::Electro(ElectroObservation::NickelEvent(
                    NickelEvent::RunStopped(stop),
                )),
            });
        }
        self.report_nickel(
            r,
            NickelEvaluation::Run {
                report: Box::new(report),
                atmosphere_exchange_mol: exchange,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_nickel_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.nickel()?;
        let p = params().map_err(core)?;
        let a = p.assay;
        if !(sample_kg.is_finite()
            && (a.minimum_sample_kg..=a.maximum_sample_kg).contains(&sample_kg))
        {
            return Err(LabError::Invalid(
                "sample outside the 1-50 g of the nickel analysis".into(),
            ));
        }
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let sample: &Lot = &taken[0];
        let elements = &self.chemistry.elements;
        let mol = sample.element_mol(elements).map_err(core)?;
        let mass = sample.mass_kg(elements).map_err(core)?;
        let share = |element: &str| -> Result<f64, LabError> {
            Ok(mol.get(element).copied().unwrap_or(0.0)
                * species_molar_mass_formula(element, elements)
                    .map_err(|e| LabError::Chemistry(e.to_string()))?
                / mass)
        };
        let (ni, fe, s) = (share("Ni")?, share("Fe")?, share("S")?);
        let drained_mol = mol.iter().map(|(k, v)| (k.clone(), -v)).collect();
        let duration_s = p.timing.assay_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        for (value, instrument) in [(ni, NICKEL_ASSAY), (fe, IRON_ASSAY), (s, SULFUR_ASSAY)] {
            reading(b, value, Unit::Fraction, lot, instrument, r, rng)?;
        }
        self.report_nickel(
            r,
            NickelEvaluation::Assay {
                nickel: ni,
                iron: fe,
                sulfur: s,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}
