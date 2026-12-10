//! GEO1d porcelain bench: weigh kaolin, flint, feldspar, mica and whiting into a body (and a
//! glaze), fire the body in a kiln (temperature and hold), glaze and fire the biscuit, look at
//! the piece and test its water absorption (docs/process/GEO1d.md).
//!
//! All chemistry is `chemifacta_core::porcelain`. The lots are the metallurgy lots in
//! `Bench::lots` (`SampleLot`, `WeighLot`, `ReceiveLot` work as on the metallurgy bench). True
//! results stay in `Warning::Porcelain`, which `player_view` redacts; the player sees the
//! balance's readings and the look and sound of the piece. Every operation advances the bench
//! clock by the time it needs ([`operation_seconds`]) for the research-time model (RT1). This
//! crate holds no display text.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error as CoreError,
        lot::{Component, Lot, species_molar_mass},
        thermo::Species,
    },
    porcelain::{self, FireSettings, FiredState, MATERIAL_BODY},
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, model::*};

/// Manifest tag of the GEO1d porcelain bench (replay selects it).
pub const MODEL_TAG: &str = "GEO1d-porcelain-USGS-B2131-NIST-T310-provisional";

// Bench IDs (opaque; display names are catalog entries).
pub const KAOLIN: &str = "por-kaolin";
pub const FLINT: &str = "por-flint";
pub const POTASH_FELDSPAR: &str = "por-potash-feldspar";
pub const SODA_FELDSPAR: &str = "por-soda-feldspar";
pub const MICA: &str = "por-mica";
pub const WHITING: &str = "por-whiting";
pub const WATER: &str = "por-water";
pub const BODY: &str = "por-body";
pub const GLAZE: &str = "por-glaze";
pub const PIECE: &str = "por-piece";
pub const BALANCE: &str = "por-balance";

/// Ledger record of the bench's raw materials.
pub const MATERIAL_STOCK: &str = "material.porcelain_raw_material";
/// Kilograms in each standard stock [provisional bench assumption].
pub const STOCK_KG: f64 = 20.0;
/// Looking at and tapping a piece, s [provisional].
pub const OBSERVE_S: f64 = 600.0;
/// Boiling the piece in water and soaking it, then weighing, s [provisional].
pub const ABSORPTION_TEST_S: f64 = 8.0 * 3600.0;

/// Backend truth of a porcelain operation (redacted from the player).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PorcelainEvaluation {
    Weigh {
        mass_kg: f64,
        duration_s: f64,
    },
    Fire {
        settings: FireSettings,
        state: Box<FiredState>,
        released_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Glaze {
        settings: FireSettings,
        state: Box<FiredState>,
        released_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Observe {
        duration_s: f64,
    },
    Absorption {
        percent: f64,
        duration_s: f64,
    },
}

impl PorcelainEvaluation {
    /// Elements the bench gave to (-) the room (the firing's steam and carbon dioxide).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        let released = match self {
            Self::Fire { released_mol, .. } | Self::Glaze { released_mol, .. } => released_mol,
            _ => return BTreeMap::new(),
        };
        let mut out = BTreeMap::new();
        if let Ok(elements) = ElementTable::builtin() {
            for (formula, n) in released {
                if let Ok(f) = chemifacta_core::formula::Formula::parse(formula, &elements) {
                    for (e, a) in f.composition() {
                        *out.entry(e.clone()).or_insert(0.0) -= f64::from(*a) * n;
                    }
                }
            }
        }
        out
    }

    pub fn duration_s(&self) -> f64 {
        match self {
            Self::Weigh { duration_s, .. }
            | Self::Fire { duration_s, .. }
            | Self::Glaze { duration_s, .. }
            | Self::Observe { duration_s }
            | Self::Absorption { duration_s, .. } => *duration_s,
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

/// Time a porcelain operation needs on the bench, from its own inputs. None for other
/// operations. The same value is added to the bench clock.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    match op {
        Operation::AddToBody { .. } | Operation::AddToGlaze { .. } => {
            Some(crate::metallurgy::SAMPLING_S)
        }
        Operation::FireBody { settings, .. } | Operation::GlazePiece { settings, .. } => {
            porcelain::fire_seconds(settings).ok()
        }
        Operation::ObservePorcelain { .. } => Some(OBSERVE_S),
        Operation::TestAbsorption { .. } => Some(ABSORPTION_TEST_S),
        _ => None,
    }
}

/// FNV-1a of the porcelain data (change detector for the replay manifest).
pub(crate) fn data_fingerprint() -> String {
    let hash = porcelain::params::SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("GEO1d-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn stock_lot(species: Species, origin: &str) -> Result<Lot, LabError> {
    let mol = STOCK_KG / species_molar_mass(species, elements()?).map_err(core)?;
    Ok(Lot::new(
        MATERIAL_STOCK,
        origin,
        vec![Component::Phase { species, mol }],
    ))
}

/// The standard porcelain bench: kaolin (kaolinite), flint (quartz), potash and soda feldspar,
/// white mica, whiting (calcite) and water [provisional stocks: each pure, 20 kg] and an
/// analytical balance.
pub fn standard_bench() -> Result<Bench, LabError> {
    let mut bench = Bench::default();
    for (id, species) in [
        (KAOLIN, Species::Kaolinite),
        (FLINT, Species::Quartz),
        (POTASH_FELDSPAR, Species::Microcline),
        (SODA_FELDSPAR, Species::Albite),
        (MICA, Species::Muscovite),
        (WHITING, Species::Calcite),
    ] {
        bench
            .lots
            .insert(id.into(), stock_lot(species, "geo1d-standard-stock")?);
    }
    bench.lots.insert(
        WATER.into(),
        Lot::new(
            MATERIAL_STOCK,
            "geo1d-standard-stock",
            vec![Component::Chemical {
                record: "species.legacy_001".into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: STOCK_KG
                    / chemifacta_core::metallurgy::lot::species_molar_mass_formula(
                        "H2O",
                        elements()?,
                    )
                    .map_err(core)?,
            }],
        ),
    );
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

/// A fresh standard porcelain bench.
pub fn porcelain_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_porcelain(standard_bench()?, seed)
}

impl Lab {
    /// GEO1d apparatus: the porcelain lots, kiln and absorption test, on the metallurgy bench's
    /// lot handling.
    pub fn new_porcelain(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.metallurgy_mode = true;
        lab.porcelain_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-6-porcelain".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        let elements = &lab.chemistry.elements;
        for lot in lab.state.lots.values() {
            lot.validate(elements).map_err(core)?;
        }
        Ok(lab)
    }

    fn porcelain(&self) -> Result<(), LabError> {
        if self.porcelain_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_porcelain for the porcelain apparatus".into(),
            ))
        }
    }

    fn report_porcelain(&self, r: &mut StepResult, e: PorcelainEvaluation) {
        r.warnings.push(Warning::Porcelain(Box::new(e)));
    }

    /// Weigh `mass_kg` of a stock lot into the body or the glaze (made when empty).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add_to_mix(
        &self,
        b: &mut Bench,
        from: &str,
        mix: &str,
        material: &str,
        mass_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.porcelain()?;
        if from == mix {
            return Err(LabError::Invalid("weigh into another container".into()));
        }
        let elements = &self.chemistry.elements;
        let source = self.take_lot(b, from)?;
        let available = source.mass_kg(elements).map_err(core)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) || mass_kg > available {
            return Err(LabError::Invalid("requested mass exceeds the lot".into()));
        }
        let (mut taken, rest) = source.split(mass_kg / available).map_err(core)?;
        if mass_kg < available {
            b.lots.insert(from.into(), rest);
        }
        taken.material = material.into();
        taken.porcelain = None;
        let merged = match b.lots.remove(mix) {
            None => taken,
            Some(existing) => {
                if existing.material != material || existing.porcelain.is_some() {
                    return Err(LabError::Invalid("weigh into an unfired mix".into()));
                }
                existing.merged(&taken).map_err(core)?
            }
        };
        self.put_lot(b, mix, merged)?;
        r.warnings.push(Warning::IdealDispensing);
        let duration_s = crate::metallurgy::SAMPLING_S;
        self.advance(b, duration_s)?;
        if let Some(i) = b.instruments.get(BALANCE) {
            r.measurements.push(crate::instruments::measure(
                mass_kg,
                Unit::Kilogram,
                mix,
                BALANCE,
                b.elapsed_s,
                i,
                rng,
            )?);
        }
        self.report_porcelain(
            r,
            PorcelainEvaluation::Weigh {
                mass_kg,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn fire_body(
        &self,
        b: &mut Bench,
        body: &str,
        piece: &str,
        settings: &FireSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.porcelain()?;
        let lot = b
            .lots
            .get(body)
            .ok_or_else(|| LabError::MissingVessel(body.into()))?;
        if lot.material != MATERIAL_BODY {
            return Err(LabError::Invalid("not a body".into()));
        }
        let result = porcelain::fire(lot, settings, &self.chemistry.elements).map_err(core)?;
        if body != piece {
            self.take_lot(b, body)?;
            self.put_lot(b, piece, result.lot.clone())?;
        } else {
            b.lots.insert(piece.into(), result.lot.clone());
        }
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = porcelain::fire_seconds(settings).map_err(core)?;
        self.report_porcelain(
            r,
            PorcelainEvaluation::Fire {
                settings: *settings,
                state: Box::new(result.state),
                released_mol: result.released_mol,
                duration_s,
            },
        );
        self.advance(b, duration_s)
    }

    pub(crate) fn glaze_piece(
        &self,
        b: &mut Bench,
        piece: &str,
        glaze: &str,
        settings: &FireSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.porcelain()?;
        let lot = b
            .lots
            .get(piece)
            .ok_or_else(|| LabError::MissingVessel(piece.into()))?;
        let glaze_lot = b
            .lots
            .get(glaze)
            .ok_or_else(|| LabError::MissingVessel(glaze.into()))?;
        let state = lot
            .porcelain
            .as_deref()
            .cloned()
            .ok_or_else(|| LabError::Invalid("not a fired piece".into()))?;
        let fired = porcelain::FireResult {
            lot: lot.clone(),
            state,
            released_mol: BTreeMap::new(),
        };
        let result = porcelain::glaze(&fired, glaze_lot, settings, &self.chemistry.elements)
            .map_err(core)?;
        self.take_lot(b, glaze)?;
        b.lots.insert(piece.into(), result.lot.clone());
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = porcelain::fire_seconds(settings).map_err(core)?;
        self.report_porcelain(
            r,
            PorcelainEvaluation::Glaze {
                settings: *settings,
                state: Box::new(result.state),
                released_mol: result.released_mol,
                duration_s,
            },
        );
        self.advance(b, duration_s)
    }

    pub(crate) fn observe_porcelain(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.porcelain()?;
        let lot = b
            .lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?;
        let state = lot
            .porcelain
            .as_deref()
            .ok_or_else(|| LabError::Invalid("not a fired piece".into()))?;
        let seen = porcelain::appearance(state).map_err(core)?;
        r.observations.push(Observation {
            vessel: id.into(),
            kind: ObservationKind::Porcelain(seen),
        });
        self.report_porcelain(
            r,
            PorcelainEvaluation::Observe {
                duration_s: OBSERVE_S,
            },
        );
        self.advance(b, OBSERVE_S)
    }

    /// Weigh the dry piece, boil and soak it, weigh it wet: two readings of the balance. The
    /// piece is dried again and unchanged.
    pub(crate) fn test_absorption(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.porcelain()?;
        let lot = b
            .lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?;
        let state = lot
            .porcelain
            .as_deref()
            .ok_or_else(|| LabError::Invalid("not a fired piece".into()))?;
        let percent = state.absorption_percent().map_err(core)?;
        let dry = lot.mass_kg(&self.chemistry.elements).map_err(core)?;
        let wet = dry * (1.0 + percent / 100.0);
        let instrument = b
            .instruments
            .get(BALANCE)
            .ok_or_else(|| LabError::MissingEquipment(BALANCE.into()))?
            .clone();
        // Both readings carry the time the step ends (the report's time, which a record's
        // validation requires of every measurement of the step).
        let at = b.elapsed_s + ABSORPTION_TEST_S;
        for value in [dry, wet] {
            r.measurements.push(crate::instruments::measure(
                value,
                Unit::Kilogram,
                id,
                BALANCE,
                at,
                &instrument,
                rng,
            )?);
        }
        self.report_porcelain(
            r,
            PorcelainEvaluation::Absorption {
                percent,
                duration_s: ABSORPTION_TEST_S,
            },
        );
        self.advance(b, ABSORPTION_TEST_S)
    }
}

/// Weigh `grams` of a stock into the standard body.
pub fn add_to_body(lab: &mut Lab, from: &str, grams: f64) -> Result<StepResult, LabError> {
    lab.execute(Operation::AddToBody {
        from: from.into(),
        body: BODY.into(),
        mass_kg: grams * 1e-3,
    })
}
