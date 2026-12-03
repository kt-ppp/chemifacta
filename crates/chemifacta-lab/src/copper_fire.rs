//! MET2b copper fire refining on the wet copper bench's apparatus (balance,
//! thermometer, the lot store):
//! - charge a hearth with stocks (cement copper, blister, sand) at a
//!   temperature (`ChargeCopperHearth`), add more later (`AddToCopperHearth`);
//! - blow air through the bath or hold it (`BlowCopperHearth`);
//! - push in a wood pole or charcoal (`PoleCopperHearth`);
//! - skim the slag into a lot (`SkimCopperHearth`);
//! - dip a sample of the metal (`SampleCopperHearth`);
//! - cast the metal as anodes of the ELEC3b refining cell (`CastCopperAnode`);
//! - analyse a sample of metal, slag or charge for copper, iron, nickel,
//!   lead, arsenic, antimony, silver, gold, silicon and oxygen
//!   (`AssayCopperSample`).
//!
//! Chemistry stays in `chemifacta_core::copper_fire`; truths go into
//! `Warning::Electro` (redacted by `player_view`). Every operation advances the
//! clock by [`operation_seconds`] (RT1). The gases (steam, SO2, HCl, CO2, the
//! trioxide vapours) go to the flue; the oxygen of the blast comes from the air.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    copper_fire::{
        ChargeReport, FireHearth, PoleReport, RunReport,
        assay::{SampleAssay, sample_assay},
        lots,
        params::{COPPER_FIRE_SOURCE, params},
    },
    element::ElementTable,
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        BALANCE, ElectroCellSlot, ElectroEvaluation, THERMOMETER, check_cell_or_lot_empty, core,
        reading, take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the MET2b bench (replay selects it).
pub const MODEL_TAG: &str = "MET2b-copper-fire-hearth-provisional";

// Stocks (opaque IDs; no UI strings).
pub const CEMENT_COPPER_STOCK: &str = "cf-cement-copper";
pub const BLISTER_STOCK: &str = "cf-blister";
pub const SAND_STOCK: &str = "cf-sand";
pub const CHARCOAL_STOCK: &str = "cf-charcoal";
pub const WOOD_POLE_STOCK: &str = "cf-wood-pole";

/// Sample analyses (instrument names of the readings), mass fractions.
pub const SAMPLE_COPPER: &str = "cf-sample-copper";
pub const SAMPLE_IRON: &str = "cf-sample-iron";
pub const SAMPLE_NICKEL: &str = "cf-sample-nickel";
pub const SAMPLE_LEAD: &str = "cf-sample-lead";
pub const SAMPLE_ARSENIC: &str = "cf-sample-arsenic";
pub const SAMPLE_ANTIMONY: &str = "cf-sample-antimony";
pub const SAMPLE_SILVER: &str = "cf-sample-silver";
pub const SAMPLE_GOLD: &str = "cf-sample-gold";
pub const SAMPLE_SILICON: &str = "cf-sample-silicon";
pub const SAMPLE_OXYGEN: &str = "cf-sample-oxygen";

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CopperFireEvaluation {
    Charge {
        id: String,
        report: Box<ChargeReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Blow {
        report: Box<RunReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Pole {
        report: Box<PoleReport>,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Skim {
        slag_kg: f64,
        copper_kg: f64,
        duration_s: f64,
    },
    Sample {
        duration_s: f64,
    },
    Cast {
        duration_s: f64,
    },
    AssaySample {
        truth: Box<SampleAssay>,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl CopperFireEvaluation {
    /// Elements leaving the bench (negative) or entering it from the air
    /// (positive).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Charge {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Blow {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Pole {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::AssaySample { drained_mol, .. } => drained_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

/// Time a MET2b operation needs, s (RT1). `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::ChargeCopperHearth { .. } => Some(t.charge_s + t.melt_s),
        Operation::AddToCopperHearth { .. } => Some(t.add_s),
        Operation::BlowCopperHearth { duration_s, .. } => checked(*duration_s),
        Operation::PoleCopperHearth { .. } => Some(t.pole_s),
        Operation::SkimCopperHearth { .. } => Some(t.skim_s),
        Operation::SampleCopperHearth { .. } => Some(t.add_s),
        Operation::CastCopperAnode { .. } => Some(t.cast_s),
        Operation::AssayCopperSample { .. } => Some(t.assay_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = COPPER_FIRE_SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("MET2b-data-fnv1a64:{hash:016x}")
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

/// The fire-refining bench: the wet copper bench's stocks and instruments,
/// plus stocks of cement copper, blister, sand, charcoal and wood poles, and
/// the sample analyses.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let p = params().map_err(core)?;
    let (b, a) = (p.bench, p.assay);
    let mut bench = crate::copper_wet::standard_bench()?;
    for (id, lot) in [
        (
            CEMENT_COPPER_STOCK,
            lots::cement_copper(b.cement_copper_kg, e),
        ),
        (BLISTER_STOCK, lots::blister(b.blister_kg, e)),
        (SAND_STOCK, lots::flux_sand(b.flux_sand_kg, e)),
        (CHARCOAL_STOCK, lots::charcoal(b.charcoal_kg, e)),
        (WOOD_POLE_STOCK, lots::wood_pole(b.wood_pole_kg)),
    ] {
        bench.lots.insert(id.into(), lot.map_err(core)?);
    }
    for (id, half) in [
        (SAMPLE_COPPER, a.half_width_major),
        (SAMPLE_IRON, a.half_width_major),
        (SAMPLE_SILICON, a.half_width_major),
        (SAMPLE_OXYGEN, a.half_width_major),
        (SAMPLE_NICKEL, a.half_width_minor),
        (SAMPLE_LEAD, a.half_width_minor),
        (SAMPLE_ARSENIC, a.half_width_minor),
        (SAMPLE_ANTIMONY, a.half_width_minor),
        (SAMPLE_SILVER, a.half_width_minor),
        (SAMPLE_GOLD, a.half_width_trace),
    ] {
        bench
            .instruments
            .insert(id.into(), analysis_instrument(a.resolution, half));
    }
    Ok(bench)
}

/// The MET2b laboratory.
pub fn copper_fire_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_copper_fire(standard_bench()?, seed)
}

fn hearth_of(b: &Bench, id: &str) -> Result<FireHearth, LabError> {
    match b
        .electro_cells
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))?
    {
        ElectroCellSlot::CopperFire(h) => Ok((**h).clone()),
        _ => Err(LabError::Invalid(format!(
            "{id} is not a fire-refining hearth"
        ))),
    }
}

fn put_hearth(b: &mut Bench, id: &str, h: FireHearth) {
    b.electro_cells
        .insert(id.into(), ElectroCellSlot::CopperFire(Box::new(h)));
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

/// Gas leaving the hearth as elements (negative) plus oxygen from the air.
fn exchange(
    e: &ElementTable,
    gas: &BTreeMap<String, f64>,
    air_oxygen_mol: f64,
) -> Result<BTreeMap<String, f64>, LabError> {
    let mut out: BTreeMap<String, f64> = chemifacta_core::electro::element_mol_of(gas, e)
        .map_err(core)?
        .into_iter()
        .map(|(k, v)| (k, -v))
        .collect();
    if air_oxygen_mol != 0.0 {
        *out.entry("O".into()).or_insert(0.0) += air_oxygen_mol;
    }
    Ok(out)
}

impl Lab {
    /// MET2b: the apparatus of the wet copper bench with the fire-refining
    /// hearth.
    pub fn new_copper_fire(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_copper_wet(bench, seed)?;
        lab.copper_fire_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-13-copper-fire".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn copper_fire(&self) -> Result<(), LabError> {
        if self.copper_fire_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_copper_fire for the fire-refining hearth".into(),
            ))
        }
    }

    fn report_fire(&self, r: &mut StepResult, e: CopperFireEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::CopperFire(
                Box::new(e),
            ))));
    }

    fn charge_fire(
        &self,
        b: &mut Bench,
        hearth: &mut FireHearth,
        requests: &[(&str, f64)],
    ) -> Result<(ChargeReport, BTreeMap<String, f64>), LabError> {
        let taken = take_lot_portions(self, b, requests)?;
        let e = &self.chemistry.elements;
        let report = hearth.charge(&taken, e).map_err(core)?;
        let ex = exchange(e, &report.gas_mol, report.air_oxygen_mol)?;
        Ok((report, ex))
    }

    pub(crate) fn charge_copper_hearth_op(
        &self,
        b: &mut Bench,
        id: &str,
        stocks: &[(String, f64)],
        temperature_k: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_fire()?;
        check_cell_or_lot_empty(b, id)?;
        if stocks.is_empty() {
            return Err(LabError::Invalid("a hearth needs a charge".into()));
        }
        let mut hearth = FireHearth::new(temperature_k).map_err(core)?;
        let requests: Vec<(&str, f64)> = stocks.iter().map(|(s, kg)| (s.as_str(), *kg)).collect();
        let (report, ex) = self.charge_fire(b, &mut hearth, &requests)?;
        put_hearth(b, id, hearth);
        let t = params().map_err(core)?.timing;
        let duration_s = t.charge_s + t.melt_s;
        self.advance(b, duration_s)?;
        for (_, kg) in &requests {
            reading(b, *kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        reading(b, temperature_k, Unit::Kelvin, id, THERMOMETER, r, rng)?;
        self.report_fire(
            r,
            CopperFireEvaluation::Charge {
                id: id.into(),
                report: Box::new(report),
                atmosphere_exchange_mol: ex,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn add_to_copper_hearth_op(
        &self,
        b: &mut Bench,
        id: &str,
        stock: &str,
        kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_fire()?;
        let mut hearth = hearth_of(b, id)?;
        let (report, ex) = self.charge_fire(b, &mut hearth, &[(stock, kg)])?;
        put_hearth(b, id, hearth);
        let duration_s = params().map_err(core)?.timing.add_s;
        self.advance(b, duration_s)?;
        reading(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        self.report_fire(
            r,
            CopperFireEvaluation::Charge {
                id: id.into(),
                report: Box::new(report),
                atmosphere_exchange_mol: ex,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn blow_copper_hearth_op(
        &self,
        b: &mut Bench,
        id: &str,
        duration_s: f64,
        air: bool,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_fire()?;
        let mut hearth = hearth_of(b, id)?;
        let e = &self.chemistry.elements;
        let report = hearth.run(duration_s, air, e).map_err(core)?;
        let t = hearth.temperature_k;
        put_hearth(b, id, hearth);
        // Oxygen from the blast in; the trioxide vapours (and their oxygen) out.
        let mut ex = exchange(e, &report.gas_mol, 0.0)?;
        if report.oxygen_absorbed_mol > 0.0 {
            *ex.entry("O".into()).or_insert(0.0) += report.oxygen_absorbed_mol;
        }
        self.advance(b, duration_s)?;
        reading(b, t, Unit::Kelvin, id, THERMOMETER, r, rng)?;
        self.report_fire(
            r,
            CopperFireEvaluation::Blow {
                report: Box::new(report),
                atmosphere_exchange_mol: ex,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn pole_copper_hearth_op(
        &self,
        b: &mut Bench,
        id: &str,
        stock: &str,
        kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_fire()?;
        let mut hearth = hearth_of(b, id)?;
        let taken = take_lot_portions(self, b, &[(stock, kg)])?;
        let e = &self.chemistry.elements;
        let report = hearth.pole(&taken[0], e).map_err(core)?;
        put_hearth(b, id, hearth);
        // The reductant leaves the bench as gas; the bath's oxygen it took
        // is in that gas, the air gave the rest.
        let el = taken[0].element_mol(e).map_err(core)?;
        let get = |k: &str| el.get(k).copied().unwrap_or(0.0);
        let need = 2.0 * get("C") + 0.5 * get("H");
        let surplus = (get("O") - need).max(0.0);
        let mut ex: BTreeMap<String, f64> = el.iter().map(|(k, v)| (k.clone(), -v)).collect();
        // The bench's oxygen changes by the surplus the reductant added to the
        // bath and what the bath lost; the reductant's own oxygen left (above).
        *ex.entry("O".into()).or_insert(0.0) += surplus - report.oxygen_removed_mol;
        let duration_s = params().map_err(core)?.timing.pole_s;
        self.advance(b, duration_s)?;
        reading(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        self.report_fire(
            r,
            CopperFireEvaluation::Pole {
                report: Box::new(report),
                atmosphere_exchange_mol: ex,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn skim_copper_hearth_op(
        &self,
        b: &mut Bench,
        id: &str,
        slag_into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_fire()?;
        check_cell_or_lot_empty(b, slag_into)?;
        let mut hearth = hearth_of(b, id)?;
        let sk = hearth.skim(&self.chemistry.elements).map_err(core)?;
        put_hearth(b, id, hearth);
        b.lots.insert(slag_into.into(), sk.slag);
        let duration_s = params().map_err(core)?.timing.skim_s;
        self.advance(b, duration_s)?;
        reading(b, sk.slag_kg, Unit::Kilogram, slag_into, BALANCE, r, rng)?;
        self.report_fire(
            r,
            CopperFireEvaluation::Skim {
                slag_kg: sk.slag_kg,
                copper_kg: sk.copper_kg,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn sample_copper_hearth_op(
        &self,
        b: &mut Bench,
        id: &str,
        into: &str,
        kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_fire()?;
        check_sample(kg)?;
        check_cell_or_lot_empty(b, into)?;
        let mut hearth = hearth_of(b, id)?;
        let lot = hearth
            .sample_metal(kg, &self.chemistry.elements)
            .map_err(core)?;
        put_hearth(b, id, hearth);
        b.lots.insert(into.into(), lot);
        let duration_s = params().map_err(core)?.timing.add_s;
        self.advance(b, duration_s)?;
        reading(b, kg, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_fire(r, CopperFireEvaluation::Sample { duration_s });
        Ok(())
    }

    pub(crate) fn cast_copper_anode_op(
        &self,
        b: &mut Bench,
        id: &str,
        anode_into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_fire()?;
        check_cell_or_lot_empty(b, anode_into)?;
        let mut hearth = hearth_of(b, id)?;
        let anode = hearth.cast_anode().map_err(core)?;
        let kg = anode.mass_kg(&self.chemistry.elements).map_err(core)?;
        b.electro_cells.remove(id);
        b.lots.insert(anode_into.into(), anode);
        let duration_s = params().map_err(core)?.timing.cast_s;
        self.advance(b, duration_s)?;
        reading(b, kg, Unit::Kilogram, anode_into, BALANCE, r, rng)?;
        self.report_fire(r, CopperFireEvaluation::Cast { duration_s });
        Ok(())
    }

    pub(crate) fn assay_copper_sample_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.copper_fire()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let sample = &taken[0];
        let e = &self.chemistry.elements;
        let truth = sample_assay(sample, e).map_err(core)?;
        let drained_mol = sample
            .element_mol(e)
            .map_err(core)?
            .into_iter()
            .map(|(k, v)| (k, -v))
            .collect();
        let duration_s = params().map_err(core)?.timing.assay_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        for (name, value) in [
            (SAMPLE_COPPER, truth.copper),
            (SAMPLE_IRON, truth.iron),
            (SAMPLE_NICKEL, truth.nickel),
            (SAMPLE_LEAD, truth.lead),
            (SAMPLE_ARSENIC, truth.arsenic),
            (SAMPLE_ANTIMONY, truth.antimony),
            (SAMPLE_SILVER, truth.silver),
            (SAMPLE_GOLD, truth.gold),
            (SAMPLE_SILICON, truth.silicon),
            (SAMPLE_OXYGEN, truth.oxygen),
        ] {
            reading(b, value, Unit::Fraction, lot, name, r, rng)?;
        }
        self.report_fire(
            r,
            CopperFireEvaluation::AssaySample {
                truth: Box::new(truth),
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}

// The materials the lots of this bench carry, for the research crate.
pub const MATERIALS: [&str; 5] = [
    chemifacta_core::copper_fire::SLAG,
    chemifacta_core::copper_fire::FLUX,
    chemifacta_core::copper_fire::POLE_WOOD,
    chemifacta_core::copper_fire::CEMENT_STOCK,
    chemifacta_core::copper_fire::CHARCOAL,
];
