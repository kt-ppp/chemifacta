//! CER1b-1 glass bench: weigh sand, soda ash, limestone and cullet into a
//! batch, melt it in a crucible (temperature and hold), form the melt, anneal
//! or air-cool the piece, and look at it (docs/process/CER1b-1.md).
//!
//! All chemistry is `chemifacta_core::glass`. The lots are the metallurgy
//! lots in `Bench::lots`, so weighing a sample (`SampleLot`), weighing a
//! whole lot (`WeighLot`) and receiving a survey sample (`ReceiveLot`) work
//! here as on the metallurgy bench. True results stay in `Warning::Glass`,
//! which `player_view` redacts; the player sees the balance's readings and
//! the appearance of the glass. Every operation advances the bench clock by
//! the time it needs ([`operation_seconds`]) for the research-time model
//! (RT1). This crate holds no display text.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    glass::{
        lots,
        model::{self, AnnealResult, Cooling, FormResult, MeltResult, MeltSettings, appearance},
    },
    metallurgy::{Error as CoreError, lot::Lot},
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    chemistry::{core_error, finite},
    model::*,
};

/// Manifest tag of the CER1b-1 glass bench (replay selects it).
pub const MODEL_TAG: &str = "CER1b-1-glass-PP440L-Lyon1974-NBS710-USGS-B2131";

// Bench IDs (opaque; display names are catalog entries).
pub const SAND: &str = "cer-sand";
pub const SODA_ASH: &str = "cer-soda-ash";
pub const LIMESTONE: &str = "cer-limestone";
pub const CULLET: &str = "cer-cullet";
pub const BATCH: &str = "cer-batch";
pub const MELT: &str = "cer-melt";
pub const PIECE: &str = "cer-piece";
pub const BALANCE: &str = "cer-balance";

/// Backend truth of a glass operation (redacted from the player).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GlassEvaluation {
    Batch {
        mass_kg: f64,
        duration_s: f64,
    },
    Melt {
        settings: MeltSettings,
        result: Box<MeltResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Form {
        result: FormResult,
        duration_s: f64,
    },
    Anneal {
        result: AnnealResult,
        duration_s: f64,
    },
    Observe {
        duration_s: f64,
    },
}

impl GlassEvaluation {
    /// Elements the bench gave to (-) the room (the melt's CO2 and steam).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Melt {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            _ => BTreeMap::new(),
        }
    }

    pub fn duration_s(&self) -> f64 {
        match self {
            Self::Batch { duration_s, .. }
            | Self::Melt { duration_s, .. }
            | Self::Form { duration_s, .. }
            | Self::Anneal { duration_s, .. }
            | Self::Observe { duration_s } => *duration_s,
        }
    }
}

fn core(e: CoreError) -> LabError {
    match e {
        CoreError::Input(m) | CoreError::Range(m) | CoreError::Solve(m) => {
            LabError::Invalid(m.to_owned())
        }
        CoreError::Data(m) | CoreError::Balance(m) => LabError::Chemistry(m),
    }
}

/// Time a glass operation needs on the bench, from its own inputs. None for
/// other operations. The same value is added to the bench clock.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let s = match op {
        Operation::AddToBatch { .. } => Ok(crate::metallurgy::SAMPLING_S),
        Operation::MeltBatch { settings, .. } => model::melt_seconds(settings.hold_s),
        Operation::FormGlass { .. } => model::form_seconds(),
        Operation::AnnealGlass { cooling, .. } => model::anneal_seconds(*cooling),
        Operation::ObserveGlass { .. } => model::observe_seconds(),
        _ => return None,
    };
    s.ok()
}

/// FNV-1a of the glass data (change detector for the replay manifest).
pub(crate) fn data_fingerprint() -> String {
    let bytes = [
        chemifacta_core::glass::liquidus::SOURCE,
        chemifacta_core::glass::viscosity::SOURCE,
        chemifacta_core::glass::params::SOURCE,
    ]
    .concat();
    let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("CER1b-1-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The standard glass bench: river sand, soda ash, limestone and cullet
/// [provisional stocks, data/glass/glass.toml] and an analytical balance.
pub fn standard_bench() -> Result<Bench, LabError> {
    let mut bench = Bench::default();
    let [sand, soda, lime, cullet] = lots::standard_stocks(elements()?).map_err(core)?;
    for (id, lot) in [
        (SAND, sand),
        (SODA_ASH, soda),
        (LIMESTONE, lime),
        (CULLET, cullet),
    ] {
        bench.lots.insert(id.into(), lot);
    }
    // Scenario instrument assumption [provisional]: 0.1 mg balance.
    bench.instruments.insert(
        BALANCE.into(),
        Instrument {
            kind: InstrumentKind::Balance,
            resolution: 1e-7,
            random_half_width: 1e-7,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    Ok(bench)
}

/// A fresh standard glass bench.
pub fn glass_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_glass(standard_bench()?, seed)
}

impl Lab {
    /// CER1b-1 apparatus: the glass lots, crucible furnace, forming and the
    /// annealing oven, on the metallurgy bench's lot handling.
    pub fn new_glass(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.metallurgy_mode = true;
        lab.glass_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-5-glass".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        let elements = &lab.chemistry.elements;
        for lot in lab.state.lots.values() {
            lot.validate(elements).map_err(core)?;
        }
        Ok(lab)
    }

    fn glass(&self) -> Result<(), LabError> {
        if self.glass_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_glass for the glass apparatus".into(),
            ))
        }
    }

    fn report(&self, r: &mut StepResult, e: GlassEvaluation) {
        r.warnings.push(Warning::Glass(Box::new(e)));
    }

    /// Weigh `mass_kg` of a stock lot into the batch (made when empty).
    pub(crate) fn add_to_batch(
        &self,
        b: &mut Bench,
        from: &str,
        batch: &str,
        mass_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.glass()?;
        if from == batch {
            return Err(LabError::Invalid("weigh into another container".into()));
        }
        let elements = &self.chemistry.elements;
        let source = self.take_lot(b, from)?;
        let available = source.mass_kg(elements).map_err(core)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) || mass_kg > available {
            return Err(LabError::Invalid("requested mass exceeds the lot".into()));
        }
        let (taken, rest) = source.split(mass_kg / available).map_err(core)?;
        if mass_kg < available {
            b.lots.insert(from.into(), rest);
        }
        let existing = b.lots.remove(batch);
        let merged = lots::add_to_batch(existing, taken).map_err(core)?;
        self.put_lot(b, batch, merged)?;
        r.warnings.push(Warning::IdealDispensing);
        let duration_s = crate::metallurgy::SAMPLING_S;
        self.advance(b, duration_s)?;
        if let Some(i) = b.instruments.get(BALANCE) {
            r.measurements.push(crate::instruments::measure(
                mass_kg,
                Unit::Kilogram,
                batch,
                BALANCE,
                b.elapsed_s,
                i,
                rng,
            )?);
        }
        self.report(
            r,
            GlassEvaluation::Batch {
                mass_kg,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn melt_batch(
        &self,
        b: &mut Bench,
        batch: &str,
        melt: &str,
        settings: &MeltSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.glass()?;
        finite(settings.temperature_k, "furnace temperature")?;
        let lot = self.take_lot(b, batch)?;
        let result = model::melt(&lot, *settings, &self.chemistry.elements).map_err(core)?;
        let mut exchange = BTreeMap::new();
        for (formula, n) in &result.off_gas_mol {
            let f = chemifacta_core::formula::Formula::parse(formula, &self.chemistry.elements)
                .map_err(core_error)?;
            for (e, a) in f.composition() {
                *exchange.entry(e.clone()).or_insert(0.0) -= f64::from(*a) * n;
            }
        }
        self.put_lot(b, melt, result.product.clone())?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = model::melt_seconds(settings.hold_s).map_err(core)?;
        self.report(
            r,
            GlassEvaluation::Melt {
                settings: *settings,
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        );
        self.advance(b, duration_s)
    }

    pub(crate) fn form_glass(
        &self,
        b: &mut Bench,
        melt: &str,
        piece: &str,
        temperature_k: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.glass()?;
        let lot = b
            .lots
            .get(melt)
            .ok_or_else(|| LabError::MissingVessel(melt.into()))?;
        let (formed, result) =
            model::form(lot, temperature_k, &self.chemistry.elements).map_err(core)?;
        if melt != piece {
            self.take_lot(b, melt)?;
            self.put_lot(b, piece, formed)?;
        } else {
            b.lots.insert(piece.into(), formed);
        }
        let duration_s = model::form_seconds().map_err(core)?;
        self.report(r, GlassEvaluation::Form { result, duration_s });
        self.advance(b, duration_s)
    }

    pub(crate) fn anneal_glass(
        &self,
        b: &mut Bench,
        piece: &str,
        cooling: Cooling,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.glass()?;
        let lot = b
            .lots
            .get(piece)
            .ok_or_else(|| LabError::MissingVessel(piece.into()))?;
        let (cooled, result) =
            model::anneal(lot, cooling, &self.chemistry.elements).map_err(core)?;
        b.lots.insert(piece.into(), cooled);
        let duration_s = model::anneal_seconds(cooling).map_err(core)?;
        self.report(r, GlassEvaluation::Anneal { result, duration_s });
        self.advance(b, duration_s)
    }

    pub(crate) fn observe_glass(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.glass()?;
        let lot: &Lot = b
            .lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?;
        let seen = appearance(lot).ok_or_else(|| LabError::Invalid("not a melt".into()))?;
        r.observations.push(Observation {
            vessel: id.into(),
            kind: ObservationKind::Glass(seen),
        });
        let duration_s = model::observe_seconds().map_err(core)?;
        self.report(r, GlassEvaluation::Observe { duration_s });
        self.advance(b, duration_s)
    }
}

/// Weigh `grams` of a stock into the standard batch.
pub fn add(lab: &mut Lab, from: &str, grams: f64) -> Result<StepResult, LabError> {
    lab.execute(Operation::AddToBatch {
        from: from.into(),
        batch: BATCH.into(),
        mass_kg: grams * 1e-3,
    })
}

/// The whole round on the standard containers (helper for tests and
/// scripted runs; players run the steps): melt, form (when a forming
/// temperature is given; CER1b-1.1: the game's glasses have no viscosity
/// while Lyon 1974 is on hold, so forming them is refused), anneal or
/// air-cool, observe. Without forming the melt is cooled in its crucible.
pub fn round_steps(
    melt_k: f64,
    hold_s: f64,
    form_k: Option<f64>,
    cooling: Cooling,
) -> Vec<Operation> {
    let mut ops = vec![Operation::MeltBatch {
        batch: BATCH.into(),
        melt: MELT.into(),
        settings: MeltSettings {
            temperature_k: melt_k,
            hold_s,
        },
    }];
    let last = if let Some(temperature_k) = form_k {
        ops.push(Operation::FormGlass {
            melt: MELT.into(),
            piece: PIECE.into(),
            temperature_k,
        });
        PIECE
    } else {
        MELT
    };
    ops.push(Operation::AnnealGlass {
        piece: last.into(),
        cooling,
    });
    ops.push(Operation::ObserveGlass { lot: last.into() });
    ops
}
