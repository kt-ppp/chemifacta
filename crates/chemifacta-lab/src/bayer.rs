//! ELEC4d the Bayer process on the bench:
//! - make up a caustic liquor (`PrepareBayerLiquor`);
//! - digest bauxite in it in the autoclave (`DigestBauxite`);
//! - separate and wash the red mud (`WashRedMud`);
//! - cool the liquor on seed and let the hydrate grow (`PrecipitateHydrate`);
//! - burn the hydrate to alumina (`CalcineHydrate`);
//! - assay a solid (`AssayBayerSolid`: alumina, reactive silica, iron oxide) or a liquor
//!   (`AssayBayerLiquor`: caustic and Al/Na).
//!
//! Weighing and looking are the ELEC1b operations. Chemistry stays in
//! `chemifacta_core::bayer`; truths go into `Warning::Electro` (redacted by `player_view`).
//! Washing water comes from the tap and the kiln's steam goes up the hood: both are the
//! operation's exchange with the surroundings.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    bayer::{
        self, DigestReport, LiquorAssay, PrecipitationReport, SolidAssay,
        params::{BAYER_SOURCE, params},
        species::{Inv, Sp},
        works::reference_ore,
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        self, BALANCE, ElectroEvaluation, check_cell_or_lot_empty, reading, take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the ELEC4d bench (replay selects it).
pub const MODEL_TAG: &str = "ELEC4d-bayer-PHREEQC-NBS-Bayer-US382505-US515895";

// Stocks and instruments (opaque IDs; no UI strings).
pub const BAUXITE_STOCK: &str = "bayer-bauxite";
/// A 50 % caustic soda solution.
pub const CAUSTIC_STOCK: &str = "bayer-caustic";
pub const WATER_STOCK: &str = "bayer-water";
pub const SEED_STOCK: &str = "bayer-seed";
pub const ASSAY_SOLID_ALUMINA: &str = "bayer-assay-alumina";
pub const ASSAY_SOLID_SILICA: &str = "bayer-assay-silica";
pub const ASSAY_SOLID_IRON: &str = "bayer-assay-iron";
pub const ASSAY_LIQUOR_CAUSTIC: &str = "bayer-assay-caustic";
pub const ASSAY_LIQUOR_RATIO: &str = "bayer-assay-ratio";

const WATER_MATERIAL: &str = "material.water";

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BayerEvaluation {
    Prepare {
        duration_s: f64,
    },
    Digest {
        report: Box<DigestReport>,
        duration_s: f64,
    },
    Wash {
        caustic_lost_mol: f64,
        wash_water_kg: f64,
        water_in_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Precipitate {
        report: Box<PrecipitationReport>,
        duration_s: f64,
    },
    Calcine {
        converted: f64,
        heat_j: f64,
        vapour_out_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AssaySolid {
        truth: SolidAssay,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AssayLiquor {
        truth: LiquorAssay,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl BayerEvaluation {
    /// Elements leaving the bench (negative) or entering it (positive).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Wash { water_in_mol, .. } => water_in_mol.clone(),
            Self::Calcine { vapour_out_mol, .. } => vapour_out_mol.clone(),
            Self::AssaySolid { drained_mol, .. } | Self::AssayLiquor { drained_mol, .. } => {
                drained_mol.clone()
            }
            _ => BTreeMap::new(),
        }
    }
}

/// Time an ELEC4d operation needs, s. `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = params().ok()?.timing;
    let with = |run: f64, handling: f64| (run.is_finite() && run >= 0.0).then_some(run + handling);
    match op {
        Operation::PrepareBayerLiquor { .. } => Some(t.prepare_s),
        Operation::DigestBauxite { duration_s, .. } => with(*duration_s, t.digest_handling_s),
        Operation::WashRedMud { stages, .. } => Some(f64::from(*stages) * t.wash_stage_s),
        Operation::PrecipitateHydrate { duration_s, .. } => {
            with(*duration_s, t.precipitate_handling_s)
        }
        Operation::CalcineHydrate { duration_s, .. } => with(*duration_s, t.calcine_handling_s),
        Operation::AssayBayerSolid { .. } | Operation::AssayBayerLiquor { .. } => Some(t.assay_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = BAYER_SOURCE.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("ELEC4d-data-fnv1a64:{hash:016x}")
}

fn model(e: bayer::Error) -> LabError {
    match e {
        bayer::Error::Input(m) | bayer::Error::Range(m) => LabError::Invalid(m.to_owned()),
        bayer::Error::Material => {
            LabError::Invalid("the process does not take this material".into())
        }
        bayer::Error::Data(m) => LabError::Chemistry(m),
    }
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The bench's stocks (bauxite of the world's mean grade, 50 % caustic, water, seed) with
/// the ELEC1b balance and the wet analyses.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let p = params().map_err(model)?;
    let s = p.bench;
    let a = p.assay;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    let of = |sp: Sp, kg: f64, material: &str| -> Result<Lot, LabError> {
        let mut inv = Inv::default();
        inv.add(sp, kg / sp.kg_per_mol(e).map_err(model)?);
        Ok(inv.lot(material, ""))
    };
    let ore = reference_ore(e).map_err(model)?;
    let ore_kg = ore
        .mass_kg(e)
        .map_err(|x| LabError::Chemistry(x.to_string()))?;
    bench
        .lots
        .insert(BAUXITE_STOCK.into(), ore.scaled(s.bauxite_kg / ore_kg));
    bench.lots.insert(
        CAUSTIC_STOCK.into(),
        bayer::make_liquor(s.caustic_soda_kg / 2.0, s.caustic_soda_kg / 2.0, e).map_err(model)?,
    );
    bench.lots.insert(
        WATER_STOCK.into(),
        of(Sp::Water, s.water_kg, WATER_MATERIAL)?,
    );
    bench.lots.insert(
        SEED_STOCK.into(),
        of(Sp::Gibbsite, s.seed_kg, bayer::HYDRATE)?,
    );
    let instrument = |resolution, half| Instrument {
        kind: InstrumentKind::Volume,
        resolution,
        random_half_width: half,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    };
    for (id, resolution, half) in [
        (
            ASSAY_SOLID_ALUMINA,
            a.fraction_resolution,
            a.fraction_half_width,
        ),
        (
            ASSAY_SOLID_SILICA,
            a.fraction_resolution,
            a.fraction_half_width,
        ),
        (
            ASSAY_SOLID_IRON,
            a.fraction_resolution,
            a.fraction_half_width,
        ),
        (ASSAY_LIQUOR_CAUSTIC, a.molal_resolution, a.molal_half_width),
        (ASSAY_LIQUOR_RATIO, a.ratio_resolution, a.ratio_half_width),
    ] {
        bench
            .instruments
            .insert(id.into(), instrument(resolution, half));
    }
    Ok(bench)
}

/// The ELEC4d laboratory.
pub fn bayer_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_bayer(standard_bench()?, seed)
}

fn signed(lot: &Lot, e: &ElementTable, sign: f64) -> Result<BTreeMap<String, f64>, LabError> {
    Ok(lot
        .element_mol(e)
        .map_err(|x| LabError::Chemistry(x.to_string()))?
        .into_iter()
        .map(|(k, v)| (k, sign * v))
        .collect())
}

fn mass(lot: &Lot, e: &ElementTable) -> Result<f64, LabError> {
    lot.mass_kg(e)
        .map_err(|x| LabError::Chemistry(x.to_string()))
}

/// Two empty, different containers.
fn two_empty(b: &Bench, a: &str, c: &str) -> Result<(), LabError> {
    if a == c {
        return Err(LabError::Invalid("two products need two containers".into()));
    }
    check_cell_or_lot_empty(b, a)?;
    check_cell_or_lot_empty(b, c)
}

fn check_sample(sample_kg: f64) -> Result<(), LabError> {
    let a = params().map_err(model)?.assay;
    if sample_kg.is_finite() && (a.minimum_sample_kg..=a.maximum_sample_kg).contains(&sample_kg) {
        Ok(())
    } else {
        Err(LabError::Invalid(
            "sample outside the 1-200 g of the analyses".into(),
        ))
    }
}

/// The whole of a container.
fn whole(lab: &Lab, b: &mut Bench, id: &str) -> Result<Lot, LabError> {
    let kg = mass(
        b.lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?,
        &lab.chemistry.elements,
    )?;
    let mut taken = take_lot_portions(lab, b, &[(id, kg)])?;
    Ok(taken.remove(0))
}

/// Put a product down and weigh it (nothing is put down when nothing came).
fn put(
    lab: &Lab,
    b: &mut Bench,
    id: &str,
    lot: Lot,
    r: &mut StepResult,
    rng: &mut u64,
) -> Result<(), LabError> {
    let kg = mass(&lot, &lab.chemistry.elements)?;
    if kg > 0.0 {
        b.lots.insert(id.into(), lot);
        reading(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
    }
    Ok(())
}

impl Lab {
    /// ELEC4d: the bench of the Bayer process.
    pub fn new_bayer(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.bayer_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-14-bayer".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn bayer(&self) -> Result<(), LabError> {
        if self.bayer_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_bayer for the Bayer process".into(),
            ))
        }
    }

    fn report_bayer(&self, r: &mut StepResult, e: BayerEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::Bayer(
                Box::new(e),
            ))));
    }

    pub(crate) fn prepare_bayer_liquor_op(
        &self,
        b: &mut Bench,
        parts: [(&str, f64); 2],
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.bayer()?;
        check_cell_or_lot_empty(b, into)?;
        let taken = take_lot_portions(self, b, &parts)?;
        let mut all = Inv::default();
        for lot in &taken {
            for (sp, mol) in Inv::liquor(lot).map_err(model)?.0 {
                all.add(sp, mol);
            }
        }
        if all.get(Sp::Hydroxide) <= 0.0 || all.get(Sp::Water) <= 0.0 {
            return Err(LabError::Invalid(
                "a liquor needs caustic soda and water".into(),
            ));
        }
        let duration_s = params().map_err(model)?.timing.prepare_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        put(self, b, into, all.lot(bayer::LIQUOR, ""), r, rng)?;
        self.report_bayer(r, BayerEvaluation::Prepare { duration_s });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn digest_bauxite_op(
        &self,
        b: &mut Bench,
        ore: (&str, f64),
        liquor: (&str, f64),
        temperature_k: f64,
        seconds: f64,
        liquor_into: &str,
        residue_into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.bayer()?;
        two_empty(b, liquor_into, residue_into)?;
        let taken = take_lot_portions(self, b, &[ore, liquor])?;
        let d = bayer::digest(
            &taken[0],
            &taken[1],
            temperature_k,
            seconds,
            &self.chemistry.elements,
        )
        .map_err(model)?;
        let duration_s = seconds + params().map_err(model)?.timing.digest_handling_s;
        self.advance(b, duration_s)?;
        put(self, b, liquor_into, d.liquor, r, rng)?;
        put(self, b, residue_into, d.residue, r, rng)?;
        self.report_bayer(
            r,
            BayerEvaluation::Digest {
                report: Box::new(d.report),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn wash_red_mud_op(
        &self,
        b: &mut Bench,
        liquor: &str,
        residue: &str,
        stages: u8,
        liquor_into: &str,
        mud_into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.bayer()?;
        two_empty(b, liquor_into, mud_into)?;
        let clear = whole(self, b, liquor)?;
        let solids = whole(self, b, residue)?;
        let e = &self.chemistry.elements;
        let w = bayer::separate_and_wash(&clear, &solids, stages, e).map_err(model)?;
        let mut water = Inv::default();
        water.add(
            Sp::Water,
            w.wash_water_kg / Sp::Water.kg_per_mol(e).map_err(model)?,
        );
        let water_in_mol = signed(&water.lot(WATER_MATERIAL, ""), e, 1.0)?;
        let duration_s = f64::from(stages) * params().map_err(model)?.timing.wash_stage_s;
        self.advance(b, duration_s)?;
        put(self, b, liquor_into, w.liquor, r, rng)?;
        put(self, b, mud_into, w.mud, r, rng)?;
        self.report_bayer(
            r,
            BayerEvaluation::Wash {
                caustic_lost_mol: w.caustic_lost_mol,
                wash_water_kg: w.wash_water_kg,
                water_in_mol,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn precipitate_hydrate_op(
        &self,
        b: &mut Bench,
        liquor: (&str, f64),
        seed: Option<(&str, f64)>,
        temperature_k: f64,
        seconds: f64,
        liquor_into: &str,
        hydrate_into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.bayer()?;
        two_empty(b, liquor_into, hydrate_into)?;
        let mut requests = vec![liquor];
        requests.extend(seed);
        let taken = take_lot_portions(self, b, &requests)?;
        let p = bayer::precipitate(
            &taken[0],
            taken.get(1),
            temperature_k,
            seconds,
            &self.chemistry.elements,
        )
        .map_err(model)?;
        let duration_s = seconds + params().map_err(model)?.timing.precipitate_handling_s;
        self.advance(b, duration_s)?;
        put(self, b, liquor_into, p.liquor, r, rng)?;
        put(self, b, hydrate_into, p.hydrate, r, rng)?;
        self.report_bayer(
            r,
            BayerEvaluation::Precipitate {
                report: Box::new(p.report),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn calcine_hydrate_op(
        &self,
        b: &mut Bench,
        lot: (&str, f64),
        temperature_k: f64,
        seconds: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.bayer()?;
        check_cell_or_lot_empty(b, into)?;
        let taken = take_lot_portions(self, b, &[lot])?;
        let e = &self.chemistry.elements;
        let c = bayer::calcine(&taken[0], temperature_k, seconds, e).map_err(model)?;
        let vapour_out_mol = signed(&c.vapour, e, -1.0)?;
        let duration_s = seconds + params().map_err(model)?.timing.calcine_handling_s;
        self.advance(b, duration_s)?;
        put(self, b, into, c.alumina, r, rng)?;
        self.report_bayer(
            r,
            BayerEvaluation::Calcine {
                converted: c.converted,
                heat_j: c.heat_j,
                vapour_out_mol,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_bayer_solid_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.bayer()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let e = &self.chemistry.elements;
        let truth = bayer::assay_solid(&taken[0], e).map_err(model)?;
        let drained_mol = signed(&taken[0], e, -1.0)?;
        let duration_s = params().map_err(model)?.timing.assay_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        for (value, instrument) in [
            (truth.alumina, ASSAY_SOLID_ALUMINA),
            (truth.reactive_silica, ASSAY_SOLID_SILICA),
            (truth.iron_oxide, ASSAY_SOLID_IRON),
        ] {
            reading(b, value, Unit::Fraction, lot, instrument, r, rng)?;
        }
        self.report_bayer(
            r,
            BayerEvaluation::AssaySolid {
                truth,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_bayer_liquor_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.bayer()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let e = &self.chemistry.elements;
        let truth = bayer::assay_liquor(&taken[0], e).map_err(model)?;
        let drained_mol = signed(&taken[0], e, -1.0)?;
        let duration_s = params().map_err(model)?.timing.assay_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        reading(
            b,
            truth.caustic_molal,
            Unit::MolPerKilogramWater,
            lot,
            ASSAY_LIQUOR_CAUSTIC,
            r,
            rng,
        )?;
        reading(b, truth.ratio, Unit::Ratio, lot, ASSAY_LIQUOR_RATIO, r, rng)?;
        self.report_bayer(
            r,
            BayerEvaluation::AssayLiquor {
                truth,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}
