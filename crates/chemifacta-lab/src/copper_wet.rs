//! MET2a wet copper on the electrochemistry bench's apparatus (balance,
//! thermometer, the lot store):
//! - charge a stirred tank with ore, scrap iron, water and oil of vitriol
//!   (`ChargeWetCopperTank`), add more later (`AddToWetCopperTank`);
//! - hold it at a temperature for a time, open to the air or not
//!   (`RunWetCopperTank`);
//! - pour off the liquor and take out the solids and, if asked, the iron
//!   pieces (`SeparateWetCopperTank`);
//! - analyse a liquor sample for copper, free acid, iron(II), iron(III) and
//!   chloride (`AssayWetCopperLiquor`) and a solid sample for copper, iron,
//!   chlorine and silicon (`AssayWetCopperSolid`).
//!
//! Chemistry stays in `chemifacta_core::copper_wet`; truths go into
//! `Warning::Electro` (redacted by `player_view`). Every operation advances the
//! clock by [`operation_seconds`] (RT1). The hydrogen of the iron goes to the
//! hood; the oxygen of an open tank comes from the air.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    copper_wet::{
        Grind, Inv, IronForm, TankRunReport, TankStop, WetTank,
        assay::{self, LiquorAssay, SolidAssay},
        lots,
        params::{COPPER_WET_SOURCE, params},
        species::{
            IRON_LUMP, IRON_POWDER, IRON_SHEET, LIQUOR, OIL_OF_VITRIOL, ORE_CRUSHED, ORE_GROUND,
            ORE_LUMP, WET_SOLIDS,
        },
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        self, BALANCE, ElectroCellSlot, ElectroEvaluation, ElectroObservation, THERMOMETER,
        check_cell_or_lot_empty, core, reading, take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the MET2a bench (replay selects it).
pub const MODEL_TAG: &str = "MET2a-copper-wet-tank-provisional";

// Stocks (opaque IDs; no UI strings).
pub const WATER: &str = "cw-water";
pub const OIL_OF_VITRIOL_STOCK: &str = "cw-oil-of-vitriol";
pub const ORE_CRUSHED_STOCK: &str = "cw-ore-crushed";
pub const ORE_GROUND_STOCK: &str = "cw-ore-ground";
pub const ORE_PICKED_STOCK: &str = "cw-ore-picked-ground";
pub const IRON_SHEET_STOCK: &str = "cw-iron-sheet";
pub const IRON_LUMP_STOCK: &str = "cw-iron-lump";
pub const IRON_POWDER_STOCK: &str = "cw-iron-powder";

/// Liquor analyses (instrument names of the readings), g/L.
pub const LIQUOR_COPPER: &str = "cw-liquor-copper";
pub const LIQUOR_ACID: &str = "cw-liquor-acid";
pub const LIQUOR_IRON_II: &str = "cw-liquor-iron-ii";
pub const LIQUOR_IRON_III: &str = "cw-liquor-iron-iii";
pub const LIQUOR_CHLORIDE: &str = "cw-liquor-chloride";

/// Solid analyses, mass fractions.
pub const SOLID_COPPER: &str = "cw-solid-copper";
pub const SOLID_IRON: &str = "cw-solid-iron";
pub const SOLID_CHLORINE: &str = "cw-solid-chlorine";
pub const SOLID_SILICON: &str = "cw-solid-silicon";

/// What is seen at the tank that is not a plain look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WetCopperEvent {
    /// The run stopped early because the liquor left the model's range.
    RunStopped(TankStop),
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WetCopperEvaluation {
    Charge {
        id: String,
        duration_s: f64,
    },
    Add {
        id: String,
        duration_s: f64,
    },
    Run {
        report: Box<TankRunReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Separate {
        duration_s: f64,
    },
    AssayLiquor {
        truth: Box<LiquorAssay>,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AssaySolid {
        truth: Box<SolidAssay>,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl WetCopperEvaluation {
    /// Elements leaving the bench (negative) or entering it from the air
    /// (positive).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Run {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::AssayLiquor { drained_mol, .. } | Self::AssaySolid { drained_mol, .. } => {
                drained_mol.clone()
            }
            _ => BTreeMap::new(),
        }
    }
}

/// Time a MET2a operation needs, s (RT1). `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::ChargeWetCopperTank { .. } => Some(t.charge_s),
        Operation::AddToWetCopperTank { .. } => Some(t.add_s),
        Operation::RunWetCopperTank { duration_s, .. } => {
            checked(*duration_s).map(|d| t.heat_s + d)
        }
        Operation::SeparateWetCopperTank { .. } => Some(t.separate_s),
        Operation::AssayWetCopperLiquor { .. } => Some(t.assay_liquor_s),
        Operation::AssayWetCopperSolid { .. } => Some(t.assay_solid_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = COPPER_WET_SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("MET2a-data-fnv1a64:{hash:016x}")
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

/// The wet copper bench: stocks of ores, scrap iron, water and oil of
/// vitriol, with the ELEC1b meters and the analysis instruments.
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
        (
            ORE_CRUSHED_STOCK,
            lots::ore(
                Grind::Crushed,
                b.ore_as_dug_atacamite_fraction,
                b.ore_as_dug_crushed_kg,
                e,
            ),
        ),
        (
            ORE_GROUND_STOCK,
            lots::ore(
                Grind::Ground,
                b.ore_as_dug_atacamite_fraction,
                b.ore_as_dug_ground_kg,
                e,
            ),
        ),
        (
            ORE_PICKED_STOCK,
            lots::ore(
                Grind::Ground,
                b.ore_picked_atacamite_fraction,
                b.ore_picked_ground_kg,
                e,
            ),
        ),
        (
            IRON_SHEET_STOCK,
            lots::scrap_iron(IronForm::Sheet, b.iron_sheet_kg, e),
        ),
        (
            IRON_LUMP_STOCK,
            lots::scrap_iron(IronForm::Lump, b.iron_lump_kg, e),
        ),
        (
            IRON_POWDER_STOCK,
            lots::scrap_iron(IronForm::Powder, b.iron_powder_kg, e),
        ),
    ] {
        bench.lots.insert(id.into(), lot.map_err(core)?);
    }
    for (id, half) in [
        (LIQUOR_COPPER, a.liquor_half_width_copper),
        (LIQUOR_ACID, a.liquor_half_width_acid),
        (LIQUOR_IRON_II, a.liquor_half_width_iron),
        (LIQUOR_IRON_III, a.liquor_half_width_iron),
        (LIQUOR_CHLORIDE, a.liquor_half_width_chloride),
    ] {
        bench
            .instruments
            .insert(id.into(), analysis_instrument(a.liquor_resolution, half));
    }
    for (id, half) in [
        (SOLID_COPPER, a.solid_half_width_copper),
        (SOLID_IRON, a.solid_half_width_iron),
        (SOLID_CHLORINE, a.solid_half_width_chlorine),
        (SOLID_SILICON, a.solid_half_width_silicon),
    ] {
        bench
            .instruments
            .insert(id.into(), analysis_instrument(a.solid_resolution, half));
    }
    Ok(bench)
}

/// The MET2a laboratory.
pub fn copper_wet_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_copper_wet(standard_bench()?, seed)
}

fn drained(lot: &Lot, elements: &ElementTable) -> Result<BTreeMap<String, f64>, LabError> {
    Ok(lot
        .element_mol(elements)
        .map_err(core)?
        .into_iter()
        .map(|(k, v)| (k, -v))
        .collect())
}

fn event(r: &mut StepResult, vessel: &str, e: WetCopperEvent) {
    r.observations.push(Observation {
        vessel: vessel.into(),
        kind: ObservationKind::Electro(ElectroObservation::WetCopperEvent(e)),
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

fn tank_of(b: &Bench, id: &str) -> Result<WetTank, LabError> {
    match b
        .electro_cells
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))?
    {
        ElectroCellSlot::WetCopper(t) => Ok((**t).clone()),
        _ => Err(LabError::Invalid(format!("{id} is not a wet copper tank"))),
    }
}

/// Split stocks into solids and liquids by what they hold.
fn sort_parts(taken: Vec<Lot>, solids_n: usize) -> Result<(Vec<Lot>, Vec<Lot>), LabError> {
    let mut solids = taken;
    let liquids = solids.split_off(solids_n);
    Ok((solids, liquids))
}

impl Lab {
    /// MET2a: the apparatus of the electrochemistry bench with the wet copper
    /// tank.
    pub fn new_copper_wet(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.copper_wet_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-12-copper-wet".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn copper_wet(&self) -> Result<(), LabError> {
        if self.copper_wet_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_copper_wet for the wet copper tank".into(),
            ))
        }
    }

    fn report_wet(&self, r: &mut StepResult, e: WetCopperEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::WetCopper(
                Box::new(e),
            ))));
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn charge_wet_copper_tank_op(
        &self,
        b: &mut Bench,
        id: &str,
        solids: &[(String, f64)],
        liquids: &[(String, f64)],
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_wet()?;
        check_cell_or_lot_empty(b, id)?;
        if solids.is_empty() && liquids.is_empty() {
            return Err(LabError::Invalid("a tank needs a charge".into()));
        }
        let requests: Vec<(&str, f64)> = solids
            .iter()
            .chain(liquids)
            .map(|(s, kg)| (s.as_str(), *kg))
            .collect();
        let taken = take_lot_portions(self, b, &requests)?;
        let (solid_lots, liquid_lots) = sort_parts(taken, solids.len())?;
        let elements = &self.chemistry.elements;
        let tank = WetTank::new(&solid_lots, &liquid_lots, b.ambient_temperature_k, elements)
            .map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::WetCopper(Box::new(tank)));
        let duration_s = params().map_err(core)?.timing.charge_s;
        self.advance(b, duration_s)?;
        for (_, kg) in &requests {
            reading(b, *kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        self.report_wet(
            r,
            WetCopperEvaluation::Charge {
                id: id.into(),
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn add_to_wet_copper_tank_op(
        &self,
        b: &mut Bench,
        id: &str,
        stock: &str,
        kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_wet()?;
        let mut tank = tank_of(b, id)?;
        let taken = take_lot_portions(self, b, &[(stock, kg)])?;
        let elements = &self.chemistry.elements;
        tank.absorb(&taken[0], elements).map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::WetCopper(Box::new(tank)));
        let duration_s = params().map_err(core)?.timing.add_s;
        self.advance(b, duration_s)?;
        reading(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        self.report_wet(
            r,
            WetCopperEvaluation::Add {
                id: id.into(),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_wet_copper_tank_op(
        &self,
        b: &mut Bench,
        id: &str,
        duration_s: f64,
        temperature_k: f64,
        aerated: bool,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_wet()?;
        let p = params().map_err(core)?;
        let mut tank = tank_of(b, id)?;
        let elements = &self.chemistry.elements;
        let report = tank
            .run(duration_s, temperature_k, aerated, elements)
            .map_err(core)?;
        if report.run_s <= 0.0 {
            return Err(match report.stopped {
                Some(stop) => core(stop.error()),
                None => LabError::Invalid("run duration must be positive".into()),
            });
        }
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::WetCopper(Box::new(tank)));
        // Hydrogen goes to the hood; the oxygen of an open tank comes from the air.
        let mut exchange = BTreeMap::new();
        if report.hydrogen_mol > 0.0 {
            exchange.insert("H".to_owned(), -2.0 * report.hydrogen_mol);
        }
        if report.oxygen_taken_mol > 0.0 {
            exchange.insert("O".to_owned(), 2.0 * report.oxygen_taken_mol);
        }
        let total_s = p.timing.heat_s + duration_s;
        self.advance(b, total_s)?;
        reading(b, temperature_k, Unit::Kelvin, id, THERMOMETER, r, rng)?;
        if let Some(stop) = report.stopped {
            event(r, id, WetCopperEvent::RunStopped(stop));
        }
        self.report_wet(
            r,
            WetCopperEvaluation::Run {
                report: Box::new(report),
                atmosphere_exchange_mol: exchange,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn separate_wet_copper_tank_op(
        &self,
        b: &mut Bench,
        id: &str,
        liquor_into: &str,
        solids_into: &str,
        iron_into: Option<&str>,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_wet()?;
        let mut names = std::collections::BTreeSet::new();
        for name in [liquor_into, solids_into].into_iter().chain(iron_into) {
            if !names.insert(name) {
                return Err(LabError::Invalid(
                    "choose distinct destination containers".into(),
                ));
            }
            check_cell_or_lot_empty(b, name)?;
        }
        let tank = tank_of(b, id)?;
        let elements = &self.chemistry.elements;
        let sep = tank.separate(iron_into.is_some(), elements).map_err(core)?;
        b.electro_cells.remove(id);
        let liquor_kg = sep.liquor.mass_kg(elements).map_err(core)?;
        let solids_kg = sep.solids.mass_kg(elements).map_err(core)?;
        b.lots.insert(liquor_into.into(), sep.liquor);
        b.lots.insert(solids_into.into(), sep.solids);
        if let (Some(name), Some(iron)) = (iron_into, sep.iron) {
            b.lots.insert(name.into(), iron);
        }
        let duration_s = params().map_err(core)?.timing.separate_s;
        self.advance(b, duration_s)?;
        reading(b, liquor_kg, Unit::Kilogram, liquor_into, BALANCE, r, rng)?;
        reading(b, solids_kg, Unit::Kilogram, solids_into, BALANCE, r, rng)?;
        self.report_wet(r, WetCopperEvaluation::Separate { duration_s });
        Ok(())
    }

    pub(crate) fn assay_wet_copper_liquor_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_wet()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let sample = &taken[0];
        if sample.material != LIQUOR {
            return Err(LabError::Invalid("the sample is not a liquor".into()));
        }
        let elements = &self.chemistry.elements;
        let inv = Inv::from_lot(sample).map_err(core)?;
        let truth = assay::liquor_assay(&inv, b.ambient_temperature_k, elements).map_err(core)?;
        let drained_mol = drained(sample, elements)?;
        let duration_s = params().map_err(core)?.timing.assay_liquor_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        for (name, value) in [
            (LIQUOR_COPPER, truth.copper_g_per_l),
            (LIQUOR_ACID, truth.acid_g_per_l),
            (LIQUOR_IRON_II, truth.iron_ii_g_per_l),
            (LIQUOR_IRON_III, truth.iron_iii_g_per_l),
            (LIQUOR_CHLORIDE, truth.chloride_g_per_l),
        ] {
            reading(b, value, Unit::KilogramPerCubicMetre, lot, name, r, rng)?;
        }
        self.report_wet(
            r,
            WetCopperEvaluation::AssayLiquor {
                truth: Box::new(truth),
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_wet_copper_solid_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_wet()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let sample = &taken[0];
        if !matches!(
            sample.material.as_str(),
            ORE_LUMP | ORE_CRUSHED | ORE_GROUND | IRON_LUMP | IRON_SHEET | IRON_POWDER | WET_SOLIDS
        ) {
            return Err(LabError::Invalid(
                "the sample is not an ore, iron or wet solids".into(),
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
            (SOLID_IRON, truth.iron),
            (SOLID_CHLORINE, truth.chlorine),
            (SOLID_SILICON, truth.silicon),
        ] {
            reading(b, value, Unit::Fraction, lot, name, r, rng)?;
        }
        self.report_wet(
            r,
            WetCopperEvaluation::AssaySolid {
                truth: Box::new(truth),
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}

// The materials the lots of this bench carry, for the research crate.
pub const MATERIALS: [&str; 9] = [
    ORE_LUMP,
    ORE_CRUSHED,
    ORE_GROUND,
    IRON_LUMP,
    IRON_SHEET,
    IRON_POWDER,
    LIQUOR,
    WET_SOLIDS,
    OIL_OF_VITRIOL,
];
