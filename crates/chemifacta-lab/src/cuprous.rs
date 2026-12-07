//! ADV1f-4 the cuprous oxide bench (`chemifacta_core::cuprous`):
//! - `OxidizeCopperPlate`, `PolishCopperPlate`: the dry way;
//! - `ReduceCopperSolution`, `FilterCopperPrecipitate`: the wet way;
//! - `WeighCopperSample`, `TestCopperPowder`, `ReduceCopperInHydrogen`: to tell what was made.
//!
//! Looks and test signs are shown; compositions stay in the backend evaluation.

use std::collections::BTreeMap;

use chemifacta_core::{
    cuprous::{
        self, Amounts, Cs, PLATE, POWDER, SLURRY, SOLUTION, TestReagent, TestSign, cuprous_params,
    },
    element::ElementTable,
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        BALANCE, ElectroEvaluation, ElectroObservation, check_cell_or_lot_empty, core, reading,
        take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the ADV1f-4 bench.
pub const MODEL_TAG: &str = "ADV1f4-cuprous-USGS-B2131-EB11-US1640335";

pub const PLATE_STOCK: &str = "cx-plate";
pub const VITRIOL_STOCK: &str = "cx-vitriol";
pub const ROCHELLE_STOCK: &str = "cx-rochelle";
pub const LYE_STOCK: &str = "cx-lye";
pub const SUGAR_STOCK: &str = "cx-sugar";
pub const SULFURIC_STOCK: &str = "cx-sulfuric";
pub const HYDROCHLORIC_STOCK: &str = "cx-hydrochloric";
pub const AMMONIA_STOCK: &str = "cx-ammonia";
pub const WATER_STOCK: &str = "cx-water";

/// Seen in a test tube.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopperTestSeen {
    pub reagent: TestReagent,
    pub signs: Vec<TestSign>,
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CuprousEvaluation {
    Weigh {
        mass_kg: f64,
    },
    Oxidize {
        report: cuprous::OxidationReport,
        duration_s: f64,
    },
    Polish {
        removed_mol: BTreeMap<String, f64>,
    },
    Reduce {
        report: cuprous::ReductionReport,
        duration_s: f64,
    },
    Filter {
        solid_mol: BTreeMap<String, f64>,
    },
    Test {
        report: cuprous::TestReport,
    },
    Hydrogen {
        report: cuprous::HydrogenReport,
    },
}

impl CuprousEvaluation {
    /// Elements the bench exchanged with the room and the hydrogen stream.
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        let oxygen = |mol: f64| {
            if mol == 0.0 {
                BTreeMap::new()
            } else {
                BTreeMap::from([("O".to_owned(), 2.0 * mol)])
            }
        };
        match self {
            Self::Oxidize { report, .. } => oxygen(report.oxygen_mol),
            Self::Test { report } => oxygen(report.oxygen_mol),
            Self::Hydrogen { report } => report.exchange_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = cuprous::CUPROUS_SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ADV1f4-data-fnv1a64:{hash:016x}")
}

/// Time an ADV1f-4 operation needs, s. `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = cuprous_params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::WeighCopperSample { .. } => Some(t.weigh_s),
        Operation::OxidizeCopperPlate { duration_s, .. } => {
            checked(*duration_s).map(|d| t.furnace_overhead_s + d)
        }
        Operation::PolishCopperPlate { .. } => Some(t.polish_s),
        Operation::ReduceCopperSolution { duration_s, .. } => {
            checked(*duration_s).map(|d| t.reduction_overhead_s + d)
        }
        Operation::FilterCopperPrecipitate { .. } => Some(t.filter_s),
        Operation::TestCopperPowder { .. } => Some(t.test_s),
        Operation::ReduceCopperInHydrogen { .. } => Some(t.hydrogen_s),
        _ => None,
    }
}

/// A copper plate, the solutions of both ways and of the tests, and a balance.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = ElementTable::builtin().map_err(|e| LabError::Chemistry(e.to_string()))?;
    let b = cuprous_params().map_err(core)?.bench;
    let plate = cuprous_params().map_err(core)?.plate;
    let mut bench = crate::electro::standard_bench()?;
    bench.lots.clear();
    let mut copper = Amounts::default();
    copper.add(
        Cs::Copper,
        plate.mass_kg / Cs::Copper.kg_per_mol(&e).map_err(core)?,
    );
    bench.lots.insert(PLATE_STOCK.into(), copper.lot(PLATE, ""));
    // A solution of `solutes` (mol per kg of water), `total_kg` in all.
    let mut put = |id: &str, solutes: &[(Cs, f64)], total_kg: f64| -> Result<(), LabError> {
        let mut per_kg_water = 0.0;
        for (s, n) in solutes {
            per_kg_water += n * s.kg_per_mol(&e).map_err(core)?;
        }
        let water_kg = total_kg / (1.0 + per_kg_water);
        let mut a = Amounts::default();
        for (s, n) in solutes {
            a.add(*s, n * water_kg);
        }
        a.add(
            Cs::Water,
            water_kg / Cs::Water.kg_per_mol(&e).map_err(core)?,
        );
        bench.lots.insert(id.into(), a.lot(SOLUTION, ""));
        Ok(())
    };
    let v = b.vitriol_mol_per_kg;
    put(
        VITRIOL_STOCK,
        &[(Cs::CopperTwo, v), (Cs::Sulfate, v)],
        b.vitriol_kg,
    )?;
    let r = b.rochelle_mol_per_kg;
    put(
        ROCHELLE_STOCK,
        &[(Cs::PotassiumIon, r), (Cs::SodiumIon, r), (Cs::Tartrate, r)],
        b.rochelle_kg,
    )?;
    let l = b.lye_mol_per_kg;
    put(
        LYE_STOCK,
        &[(Cs::SodiumIon, l), (Cs::Hydroxide, l)],
        b.lye_kg,
    )?;
    put(SUGAR_STOCK, &[(Cs::Sugar, b.sugar_mol_per_kg)], b.sugar_kg)?;
    let s = b.sulfuric_mol_per_kg;
    put(
        SULFURIC_STOCK,
        &[(Cs::HydrogenIon, 2.0 * s), (Cs::Sulfate, s)],
        b.sulfuric_kg,
    )?;
    let h = b.hydrochloric_mol_per_kg;
    put(
        HYDROCHLORIC_STOCK,
        &[(Cs::HydrogenIon, h), (Cs::Chloride, h)],
        b.hydrochloric_kg,
    )?;
    put(
        AMMONIA_STOCK,
        &[(Cs::Ammonia, b.ammonia_mol_per_kg)],
        b.ammonia_kg,
    )?;
    put(WATER_STOCK, &[], b.water_kg)?;
    Ok(bench)
}

/// The ADV1f-4 laboratory.
pub fn cuprous_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_cuprous(standard_bench()?, seed)
}

/// Portions taken: lot and mass, kg.
type Portions<'a> = Vec<(&'a str, f64)>;

/// Solids of a lot by formula, for the backend evaluation.
fn by_formula(a: &Amounts) -> BTreeMap<String, f64> {
    a.0.iter()
        .filter(|(_, n)| **n > 0.0)
        .map(|(s, n)| (s.spec().1.to_owned(), *n))
        .collect()
}

/// The amounts of a lot of the wanted material.
fn amounts(b: &Bench, id: &str, material: &str, refusal: &str) -> Result<Amounts, LabError> {
    let lot = b
        .lots
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))?;
    if lot.material != material {
        return Err(LabError::Invalid(refusal.into()));
    }
    Amounts::from_lot(lot).map_err(core)
}

impl Lab {
    /// ADV1f-4: the cuprous oxide bench.
    pub fn new_cuprous(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.cuprous_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-21-cuprous".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn cuprous(&self) -> Result<(), LabError> {
        if self.cuprous_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_cuprous for the cuprous oxide bench".into(),
            ))
        }
    }

    fn report_cuprous(&self, r: &mut StepResult, e: CuprousEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::Cuprous(
                Box::new(e),
            ))));
    }

    /// Take portions of solutions; a zero portion is left out. Also returns what was taken, for
    /// [`Self::weighed_portions`].
    fn cuprous_portions<'a>(
        &self,
        b: &mut Bench,
        requests: &[(&'a str, f64)],
    ) -> Result<(Amounts, Portions<'a>), LabError> {
        for (id, kg) in requests {
            if !(kg.is_finite() && *kg >= 0.0) {
                return Err(LabError::Invalid("mass must be finite".into()));
            }
            if *kg > 0.0 {
                amounts(b, id, SOLUTION, "not a solution of the cuprous oxide bench")?;
            }
        }
        let wanted: Vec<(&str, f64)> = requests.iter().filter(|x| x.1 > 0.0).copied().collect();
        let mut sum = Amounts::default();
        for part in take_lot_portions(self, b, &wanted)? {
            sum.merge(&Amounts::from_lot(&part).map_err(core)?);
        }
        Ok((sum, wanted))
    }

    /// The balance's readings of the portions, stamped like every reading with the end of the
    /// step (the notebook takes no other time).
    fn weighed_portions(
        &self,
        b: &Bench,
        portions: &[(&str, f64)],
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        for (id, kg) in portions {
            reading(b, *kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        Ok(())
    }

    pub(crate) fn weigh_copper_sample_op(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.cuprous()?;
        let mass_kg = b
            .lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?
            .mass_kg(&self.chemistry.elements)
            .map_err(core)?;
        self.advance(b, cuprous_params().map_err(core)?.timing.weigh_s)?;
        reading(b, mass_kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        self.report_cuprous(r, CuprousEvaluation::Weigh { mass_kg });
        Ok(())
    }

    pub(crate) fn oxidize_copper_plate_op(
        &self,
        b: &mut Bench,
        plate: &str,
        temperature_k: f64,
        duration_s: f64,
        water_quench: bool,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.cuprous()?;
        let before = amounts(b, plate, PLATE, "not a copper plate")?;
        let (after, report) =
            cuprous::oxidize(&before, temperature_k, duration_s, water_quench).map_err(core)?;
        b.lots.insert(plate.into(), after.lot(PLATE, ""));
        let total = cuprous_params().map_err(core)?.timing.furnace_overhead_s + duration_s;
        self.advance(b, total)?;
        self.report_cuprous(
            r,
            CuprousEvaluation::Oxidize {
                report,
                duration_s: total,
            },
        );
        Ok(())
    }

    pub(crate) fn polish_copper_plate_op(
        &self,
        b: &mut Bench,
        plate: &str,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.cuprous()?;
        check_cell_or_lot_empty(b, into)?;
        let before = amounts(b, plate, PLATE, "not a copper plate")?;
        let (after, powder) = cuprous::polish(&before).map_err(core)?;
        b.lots.insert(plate.into(), after.lot(PLATE, ""));
        let mass = powder.mass_kg(&self.chemistry.elements).map_err(core)?;
        b.lots.insert(into.into(), powder.lot(POWDER, ""));
        self.advance(b, cuprous_params().map_err(core)?.timing.polish_s)?;
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_cuprous(
            r,
            CuprousEvaluation::Polish {
                removed_mol: by_formula(&powder),
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reduce_copper_solution_op(
        &self,
        b: &mut Bench,
        portions: [(&str, f64); 4],
        temperature_k: f64,
        duration_s: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.cuprous()?;
        check_cell_or_lot_empty(b, into)?;
        let (mix, weighed) = self.cuprous_portions(b, &portions)?;
        let (after, report) = cuprous::reduce(&mix, temperature_k, duration_s).map_err(core)?;
        b.lots.insert(into.into(), after.lot(SLURRY, ""));
        let total = cuprous_params().map_err(core)?.timing.reduction_overhead_s + duration_s;
        self.advance(b, total)?;
        self.weighed_portions(b, &weighed, r, rng)?;
        r.warnings.push(Warning::IdealDispensing);
        self.report_cuprous(
            r,
            CuprousEvaluation::Reduce {
                report,
                duration_s: total,
            },
        );
        Ok(())
    }

    pub(crate) fn filter_copper_precipitate_op(
        &self,
        b: &mut Bench,
        slurry: &str,
        water: (&str, f64),
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.cuprous()?;
        let (solid_id, filtrate_id) = (format!("{into}-solid"), format!("{into}-filtrate"));
        check_cell_or_lot_empty(b, &solid_id)?;
        check_cell_or_lot_empty(b, &filtrate_id)?;
        let mother = amounts(b, slurry, SLURRY, "not a precipitate in its liquor")?;
        let (wash, weighed) = self.cuprous_portions(b, &[water])?;
        let (solid, filtrate) = cuprous::filter(&mother, &wash).map_err(core)?;
        b.lots.remove(slurry);
        let mass = solid.mass_kg(&self.chemistry.elements).map_err(core)?;
        b.lots.insert(solid_id.clone(), solid.lot(POWDER, ""));
        b.lots.insert(filtrate_id, filtrate.lot(SOLUTION, ""));
        self.advance(b, cuprous_params().map_err(core)?.timing.filter_s)?;
        self.weighed_portions(b, &weighed, r, rng)?;
        reading(b, mass, Unit::Kilogram, &solid_id, BALANCE, r, rng)?;
        self.report_cuprous(
            r,
            CuprousEvaluation::Filter {
                solid_mol: by_formula(&solid),
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn test_copper_powder_op(
        &self,
        b: &mut Bench,
        sample: (&str, f64),
        reagent: (&str, f64),
        water: (&str, f64),
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.cuprous()?;
        check_cell_or_lot_empty(b, into)?;
        amounts(b, sample.0, POWDER, "the test takes a copper powder")?;
        if !(reagent.1.is_finite() && reagent.1 > 0.0) {
            return Err(LabError::Invalid("mass must be finite".into()));
        }
        let pinch = take_lot_portions(self, b, &[sample])?;
        let pinch = Amounts::from_lot(&pinch[0]).map_err(core)?;
        let (liquid, reagent_weighed) = self.cuprous_portions(b, &[reagent])?;
        let (dilution, water_weighed) = self.cuprous_portions(b, &[water])?;
        let (tube, report) =
            cuprous::dissolution_test(&pinch, &liquid, &dilution, &self.chemistry.elements)
                .map_err(core)?;
        b.lots.insert(into.into(), tube.lot(SOLUTION, ""));
        self.advance(b, cuprous_params().map_err(core)?.timing.test_s)?;
        let weighed = [vec![sample], reagent_weighed, water_weighed].concat();
        self.weighed_portions(b, &weighed, r, rng)?;
        r.observations.push(Observation {
            vessel: into.into(),
            kind: ObservationKind::Electro(ElectroObservation::CopperTest(CopperTestSeen {
                reagent: report.reagent,
                signs: report.signs.clone(),
            })),
        });
        self.report_cuprous(r, CuprousEvaluation::Test { report });
        Ok(())
    }

    pub(crate) fn reduce_copper_in_hydrogen_op(
        &self,
        b: &mut Bench,
        sample: (&str, f64),
        temperature_k: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.cuprous()?;
        check_cell_or_lot_empty(b, into)?;
        amounts(
            b,
            sample.0,
            POWDER,
            "hydrogen reduction takes a copper powder",
        )?;
        let p = cuprous_params().map_err(core)?;
        if !(sample.1.is_finite() && sample.1 <= p.hydrogen.maximum_sample_kg) {
            return Err(LabError::Invalid("sample outside the boat's range".into()));
        }
        let boat = take_lot_portions(self, b, &[sample])?;
        let boat = Amounts::from_lot(&boat[0]).map_err(core)?;
        let (residue, report) = cuprous::hydrogen_reduce(&boat, temperature_k).map_err(core)?;
        let after = residue.mass_kg(&self.chemistry.elements).map_err(core)?;
        b.lots.insert(into.into(), residue.lot(POWDER, ""));
        self.advance(b, p.timing.hydrogen_s)?;
        // The boat before and after: the loss is for the player to work out.
        reading(b, sample.1, Unit::Kilogram, sample.0, BALANCE, r, rng)?;
        reading(b, after, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_cuprous(r, CuprousEvaluation::Hydrogen { report });
        Ok(())
    }
}
