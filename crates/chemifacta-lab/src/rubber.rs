//! POLY1b rubber bench: coagulate the latex of the latex tree with acetic
//! acid; mill sulphur into the raw rubber; cure it in the digester at the
//! measured points only; determine the combined sulphur as Weber did
//! (acetone extraction, then Carius); try how a piece swells in benzene and
//! stretches in the hand; pour, cut, weigh and look
//! (docs/core/POLY1b.md).
//!
//! All chemistry is `chemifacta_core::rubber`; the lots are
//! [`Bench::organic_lots`]. The extracted sample is destroyed in the sealed
//! tube and leaves the bench; the swelling and stretching trials leave the
//! piece as it was [simplification]. True compositions stay in
//! `Warning::Rubber`, which `player_view` redacts; the player sees the
//! balance and determination readings and what is seen. Every operation is
//! first planned without touching the bench, and the same plan gives
//! [`operation_seconds`]. This crate holds no display text; refusals are
//! `rubber:<code>`.

use std::collections::BTreeMap;

use chemifacta_core::{
    organic::OrganicLot,
    rubber::{self as core, RubberError, Tables, data, view},
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, model::*};

/// Manifest tag of the POLY1b rubber bench (replay selects it).
pub const MODEL_TAG: &str = "POLY1b-rubber-bench-Weber1902";

// Bench IDs (opaque; display names are catalog entries).
pub const LATEX: &str = "rubber-latex";
pub const ACID: &str = "rubber-acetic-acid";
pub const SULPHUR: &str = "rubber-sulphur";
pub const BALANCE: &str = "rubber-balance";
pub const THERMOMETER: &str = "rubber-thermometer";
/// The combined-sulphur determination (a weighing of barium sulphate).
pub const SULPHUR_ASSAY: &str = "rubber-sulphur-assay";

/// Backend truth of a rubber bench operation (redacted from the player).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RubberEvaluation {
    Pour {
        mass_kg: f64,
        duration_s: f64,
    },
    Coagulate {
        latex_kg: f64,
        acid_kg: f64,
        duration_s: f64,
    },
    Mill {
        sulphur_parts: f64,
        duration_s: f64,
    },
    Cure {
        temperature_k: f64,
        minutes: f64,
        /// The measured point run.
        node_temperature_c: f64,
        node_minutes: f64,
        combined_percent: f64,
        combined_sulphur_kg: f64,
        duration_s: f64,
    },
    Assay {
        sample_kg: f64,
        combined_percent: f64,
        duration_s: f64,
        /// The burnt sample (negative elements and unresolved masses).
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// Weighing, trying or looking.
    Look {
        duration_s: f64,
    },
}

impl RubberEvaluation {
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Assay {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

/// What a trial or a look shows: a code the screen words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RubberObservation {
    /// `look`, `swelling` or `stretch`.
    pub trial: String,
    pub code: String,
}

pub(crate) fn rubber(e: RubberError) -> LabError {
    match e {
        RubberError::Refused(code) => refusal(code),
        RubberError::Data(m) | RubberError::Balance(m) => LabError::Chemistry(m),
    }
}

fn refusal(code: &str) -> LabError {
    LabError::Invalid(format!("rubber:{code}"))
}

/// The refusal code of a rubber bench error, for the screen.
pub fn refusal_code(e: &LabError) -> Option<&str> {
    match e {
        LabError::Invalid(m) => m.strip_prefix("rubber:"),
        _ => None,
    }
}

fn tables() -> Result<Tables, LabError> {
    Tables::builtin().map_err(rubber)
}

fn settings() -> Result<&'static data::Settings, LabError> {
    data::settings().map_err(rubber)
}

/// FNV-1a of the POLY1b data (change detector for the replay manifest).
pub(crate) fn data_fingerprint() -> String {
    let bytes = [data::TABLES_SOURCE, data::SETTINGS_SOURCE].concat();
    let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("POLY1b-data-fnv1a64:{hash:016x}")
}

/// The standard rubber bench [provisional stocks]: latex of the latex tree,
/// acetic acid and precipitated sulphur, a balance, a thermometer and the
/// sulphur determination.
pub fn standard_bench() -> Result<Bench, LabError> {
    let all = settings()?;
    let t = tables()?;
    let mut bench = Bench::default();
    let stock = &all.bench;
    for (id, lot) in [
        (LATEX, core::latex_lot(stock.latex_kg, "bench-stock", &t)),
        (
            ACID,
            core::acid_lot(stock.acetic_acid_kg, "bench-stock", &t),
        ),
        (
            SULPHUR,
            core::sulphur_lot(stock.sulphur_kg, "bench-stock", &t),
        ),
    ] {
        bench.organic_lots.insert(id.into(), lot.map_err(rubber)?);
    }
    // Scenario instrument assumptions [provisional]: a 10 mg balance, a 0.1 K
    // thermometer, and the determination read as a fraction.
    let assay = &all.assay;
    for (id, kind, resolution, half) in [
        (BALANCE, InstrumentKind::Balance, 1e-5, 1e-5),
        (THERMOMETER, InstrumentKind::Thermometer, 0.1, 0.1),
        (
            SULPHUR_ASSAY,
            InstrumentKind::Balance,
            assay.resolution_percent / 100.0,
            assay.random_half_width_percent / 100.0,
        ),
    ] {
        bench.instruments.insert(
            id.into(),
            Instrument {
                kind,
                resolution,
                random_half_width: half,
                systematic_bias: 0.0,
                calibration: Calibration::Calibrated,
                uncalibrated_bias: 0.0,
            },
        );
    }
    Ok(bench)
}

/// A fresh standard rubber bench.
pub fn rubber_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_rubber(standard_bench()?, seed)
}

// ------------------------------------------------------------- planning

/// What an operation will do to the bench, worked out without touching it.
struct Plan {
    lots: Vec<(String, Option<OrganicLot>)>,
    weigh: Vec<String>,
    /// `(truth, unit, container, instrument)` read afterwards.
    reading: Option<(f64, Unit, String, &'static str)>,
    seen: Option<(String, &'static str, &'static str)>,
    evaluation: RubberEvaluation,
    duration_s: f64,
}

impl Plan {
    fn new(duration_s: f64, evaluation: RubberEvaluation) -> Self {
        Self {
            lots: Vec::new(),
            weigh: Vec::new(),
            reading: None,
            seen: None,
            evaluation,
            duration_s,
        }
    }
    fn look(duration_s: f64) -> Self {
        Self::new(duration_s, RubberEvaluation::Look { duration_s })
    }
    /// Keep what is left of a lot, or free its container.
    fn keep(&mut self, id: &str, rest: Option<OrganicLot>) {
        self.lots.push((id.into(), rest));
    }
    fn put(&mut self, id: &str, lot: OrganicLot) {
        self.lots.push((id.into(), Some(lot)));
        self.weigh.push(id.into());
    }
}

fn used(b: &Bench, id: &str) -> bool {
    b.organic_lots.contains_key(id)
        || b.lots.contains_key(id)
        || b.vessels.contains_key(id)
        || b.dye_samples.contains_key(id)
        || b.pressure_gases.contains_key(id)
        || b.petroleum_lots.contains_key(id)
        || b.petroleum_rocks.contains_key(id)
}

/// The containers products go into: named, different, and empty (or emptied
/// by this operation: `freed`).
fn empty(b: &Bench, ids: &[&str], freed: &[&str]) -> Result<(), LabError> {
    for (i, id) in ids.iter().enumerate() {
        if id.is_empty() || ids[..i].contains(id) {
            return Err(refusal("same_container"));
        }
        if used(b, id) && !freed.contains(id) {
            return Err(refusal("container_busy"));
        }
    }
    Ok(())
}

fn lot<'a>(b: &'a Bench, id: &str) -> Result<&'a OrganicLot, LabError> {
    b.organic_lots
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))
}

fn instrument(b: &Bench, id: &str) -> Result<(), LabError> {
    if b.instruments.contains_key(id) {
        Ok(())
    } else {
        Err(LabError::MissingEquipment(id.into()))
    }
}

fn plan(b: &Bench, op: &Operation) -> Result<Plan, LabError> {
    let t = tables()?;
    let time = &settings()?.time;
    match op {
        Operation::PourRubber { from, to, mass_kg } => {
            if from == to || to.is_empty() {
                return Err(refusal("same_container"));
            }
            if used(b, to) && !b.organic_lots.contains_key(to) {
                return Err(refusal("container_busy"));
            }
            let (taken, rest) = core::take_kg(lot(b, from)?, *mass_kg, &t).map_err(rubber)?;
            let poured = t.mass_kg(&taken).map_err(rubber)?;
            let into = match b.organic_lots.get(to) {
                Some(onto) => {
                    if !core::pours_together(onto, &taken) {
                        return Err(refusal("mix_rubber"));
                    }
                    onto.merged(&taken, &t.ledger, &t.elements)
                        .map_err(|e| LabError::Chemistry(e.to_string()))?
                }
                None => taken,
            };
            let mut p = Plan::new(
                time.pour_s,
                RubberEvaluation::Pour {
                    mass_kg: poured,
                    duration_s: time.pour_s,
                },
            );
            p.keep(from, rest);
            p.lots.push((to.clone(), Some(into)));
            p.reading = Some((poured, Unit::Kilogram, to.clone(), BALANCE));
            Ok(p)
        }
        Operation::WeighRubber { lot: id } => {
            let kg = t.mass_kg(lot(b, id)?).map_err(rubber)?;
            instrument(b, BALANCE)?;
            let mut p = Plan::look(time.weigh_s);
            p.reading = Some((kg, Unit::Kilogram, id.clone(), BALANCE));
            Ok(p)
        }
        Operation::CoagulateLatex {
            latex,
            latex_kg,
            acid,
            acid_kg,
            rubber_to,
            serum_to,
        } => {
            if latex == acid {
                return Err(refusal("same_container"));
            }
            let out = core::coagulate(lot(b, latex)?, *latex_kg, lot(b, acid)?, *acid_kg, &t)
                .map_err(rubber)?;
            let mut freed = Vec::new();
            if out.latex_left.is_none() {
                freed.push(latex.as_str());
            }
            if out.acid_left.is_none() {
                freed.push(acid.as_str());
            }
            empty(b, &[rubber_to, serum_to], &freed)?;
            let duration_s = time.coagulate_s;
            let mut p = Plan::new(
                duration_s,
                RubberEvaluation::Coagulate {
                    latex_kg: *latex_kg,
                    acid_kg: *acid_kg,
                    duration_s,
                },
            );
            p.keep(latex, out.latex_left);
            p.keep(acid, out.acid_left);
            p.put(rubber_to, out.rubber);
            p.put(serum_to, out.serum);
            Ok(p)
        }
        Operation::MillSulphur {
            rubber: raw,
            rubber_kg,
            sulphur,
            sulphur_kg,
            to,
        } => {
            if raw == sulphur {
                return Err(refusal("same_container"));
            }
            let out =
                core::mix_sulphur(lot(b, raw)?, *rubber_kg, lot(b, sulphur)?, *sulphur_kg, &t)
                    .map_err(rubber)?;
            let mut freed = Vec::new();
            if out.rubber_left.is_none() {
                freed.push(raw.as_str());
            }
            if out.sulphur_left.is_none() {
                freed.push(sulphur.as_str());
            }
            empty(b, &[to], &freed)?;
            let duration_s = time.mix_s;
            let parts = core::sulphur_parts(&out.mix, &t).map_err(rubber)?;
            let mut p = Plan::new(
                duration_s,
                RubberEvaluation::Mill {
                    sulphur_parts: parts,
                    duration_s,
                },
            );
            p.keep(raw, out.rubber_left);
            p.keep(sulphur, out.sulphur_left);
            p.put(to, out.mix);
            Ok(p)
        }
        Operation::CureRubber {
            mix,
            temperature_k,
            minutes,
        } => {
            let out = core::cure(lot(b, mix)?, *temperature_k, *minutes, &t).map_err(rubber)?;
            let duration_s = core::cure_seconds(*minutes).map_err(rubber)?;
            let mut p = Plan::new(
                duration_s,
                RubberEvaluation::Cure {
                    temperature_k: *temperature_k,
                    minutes: *minutes,
                    node_temperature_c: out.node.temperature_c,
                    node_minutes: out.node.minutes,
                    combined_percent: out.node.combined_percent,
                    combined_sulphur_kg: out.combined_sulphur_kg,
                    duration_s,
                },
            );
            p.put(mix, out.product);
            // The digester's temperature, as set (the water bath of the
            // sourced method).
            p.reading = Some((*temperature_k, Unit::Kelvin, mix.clone(), THERMOMETER));
            Ok(p)
        }
        Operation::AssayCombinedSulphur {
            lot: id,
            sample_kg,
            extract_to,
        } => {
            let out = core::assay(lot(b, id)?, *sample_kg, &t).map_err(rubber)?;
            instrument(b, SULPHUR_ASSAY)?;
            let freed: &[&str] = if out.rest.is_none() { &[id] } else { &[] };
            empty(b, &[extract_to], freed)?;
            let duration_s = core::assay_seconds().map_err(rubber)?;
            let burnt = core::totals(&[&out.burnt], &t)
                .map_err(rubber)?
                .into_iter()
                .map(|(k, v)| (k, -v))
                .collect();
            let mut p = Plan::new(
                duration_s,
                RubberEvaluation::Assay {
                    sample_kg: *sample_kg,
                    combined_percent: out.combined_percent,
                    duration_s,
                    atmosphere_exchange_mol: burnt,
                },
            );
            p.keep(id, out.rest);
            p.put(extract_to, out.extract);
            p.reading = Some((
                out.combined_percent / 100.0,
                Unit::Fraction,
                id.clone(),
                SULPHUR_ASSAY,
            ));
            Ok(p)
        }
        Operation::SwellRubber { lot: id } => {
            let code = core::swelling(lot(b, id)?, &t).map_err(rubber)?;
            let mut p = Plan::look(time.swelling_s);
            p.seen = Some((id.clone(), "swelling", code));
            Ok(p)
        }
        Operation::StretchRubber { lot: id } => {
            let code = core::stretch(lot(b, id)?, &t).map_err(rubber)?;
            let mut p = Plan::look(time.stretch_s);
            p.seen = Some((id.clone(), "stretch", code));
            Ok(p)
        }
        Operation::ObserveRubber { lot: id } => {
            let code = view::observe(lot(b, id)?);
            let mut p = Plan::look(time.observe_s);
            p.seen = Some((id.clone(), "look", code));
            Ok(p)
        }
        _ => Err(LabError::Invalid("not a rubber bench operation".into())),
    }
}

/// Time an operation needs on the rubber bench, s (the same value is added
/// to the bench clock). `None` for other operations and for an operation the
/// bench would refuse.
pub fn operation_seconds(bench: &Bench, op: &Operation) -> Option<f64> {
    if let Operation::Blank { of } = op {
        return crate::blank::blank_seconds(of);
    }
    plan(bench, op).ok().map(|p| p.duration_s)
}

/// How long a combined-sulphur determination takes (s).
pub(crate) fn assay_seconds() -> Option<f64> {
    core::assay_seconds().ok()
}

impl Lab {
    /// POLY1b apparatus: rubber lots as organic lots.
    pub fn new_rubber(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.rubber_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-11-rubber".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    /// NOTE2d: the blank of the combined-sulphur determination.
    pub(crate) fn blank_sulphur(
        &self,
        b: &mut Bench,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.rubber_mode {
            return Err(LabError::Invalid(
                "use Lab::new_rubber for the rubber apparatus".into(),
            ));
        }
        instrument(b, SULPHUR_ASSAY)?;
        self.advance(b, seconds)?;
        read(
            b,
            0.0,
            Unit::Fraction,
            crate::blank::BLANK_PLACE,
            SULPHUR_ASSAY,
            r,
            rng,
        )
    }

    /// One of the rubber bench operations.
    pub(crate) fn apply_rubber(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.rubber_mode {
            return Err(LabError::Invalid(
                "use Lab::new_rubber for the rubber apparatus".into(),
            ));
        }
        let plan = plan(b, op)?;
        for (id, lot) in plan.lots {
            match lot {
                Some(lot) => b.organic_lots.insert(id, lot),
                None => b.organic_lots.remove(&id),
            };
        }
        r.warnings.push(Warning::Rubber(Box::new(plan.evaluation)));
        self.advance(b, plan.duration_s)?;
        let t = tables()?;
        for id in &plan.weigh {
            if let Some(x) = b.organic_lots.get(id) {
                let kg = t.mass_kg(x).map_err(rubber)?;
                read(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
            }
        }
        if let Some((truth, unit, id, instrument)) = plan.reading {
            read(b, truth, unit, &id, instrument, r, rng)?;
        }
        if let Some((vessel, trial, code)) = plan.seen {
            r.observations.push(Observation {
                vessel,
                kind: ObservationKind::Rubber(RubberObservation {
                    trial: trial.to_owned(),
                    code: code.to_owned(),
                }),
            });
        }
        Ok(())
    }
}

/// A reading of a bench instrument (nothing without the instrument).
fn read(
    b: &Bench,
    truth: f64,
    unit: Unit,
    vessel: &str,
    instrument: &str,
    r: &mut StepResult,
    rng: &mut u64,
) -> Result<(), LabError> {
    if let Some(i) = b.instruments.get(instrument) {
        r.measurements.push(crate::instruments::measure(
            truth,
            unit,
            vessel,
            instrument,
            b.elapsed_s,
            i,
            rng,
        )?);
    }
    Ok(())
}
