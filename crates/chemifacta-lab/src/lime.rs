//! CER1b-2 lime bench: burn limestone or clayey limestone in a crucible
//! (temperature, hold, open or lidded), slake the quicklime (water, wait),
//! weigh slaked lime, sand and water into a mortar, mould specimens, cure
//! them (room air, moist, sealed, under water; days) and test their
//! strength (docs/process/CER1b-2.md).
//!
//! All chemistry is `chemifacta_core::lime`. The lots are the metallurgy
//! lots in `Bench::lots`, so taking a sample (`SampleLot`), weighing a lot
//! (`WeighLot`) and receiving a survey sample (`ReceiveLot`) work here as on
//! the metallurgy bench. Specimens cure with the bench clock wherever they
//! are kept: after every operation each specimen is brought up to the
//! clock, its CO2 and water exchange with the room and the bath recorded.
//! True results stay in `Warning::Lime`, which `player_view` redacts; the
//! player sees the balance's readings and what is seen of a lot. Every
//! operation advances the bench clock by the time it needs
//! ([`operation_seconds`]; curing by its days) for the research-time model
//! (RT1). This crate holds no display text.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    lime::{
        LimeState,
        calcine::{self, BurntView, CalcineResult, CalcineSettings},
        lots,
        mortar::{self, Aging, Curing, Shape, SpecimenView, TestResult},
        slake::{self, SlakeResult, SlakeSettings, SlakedView},
        strength::{StrengthMode, StrengthReading, Unevaluated},
    },
    metallurgy::{Error as CoreError, lot::Lot},
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, chemistry::finite, model::*};

/// Manifest tag of the CER1b-2 lime bench (replay selects it).
pub const MODEL_TAG: &str = "CER1b-2-lime-USGS-B2131-Oliveira2021-Sabin1896-NBS-T308";

// Bench IDs (opaque; display names are catalog entries).
pub const LIMESTONE: &str = "lime-limestone";
pub const CLAYEY_LIMESTONE: &str = "lime-clayey-limestone";
pub const QUICKLIME: &str = "lime-quicklime";
pub const HYDRATE: &str = "lime-hydrate";
pub const SAND: &str = "lime-sand";
pub const WATER: &str = "lime-water";
pub const CHARGE: &str = "lime-charge";
pub const BURNT: &str = "lime-burnt";
pub const SLAKED: &str = "lime-slaked";
pub const MORTAR: &str = "lime-mortar";
pub const SPECIMEN: &str = "lime-specimen";
pub const BALANCE: &str = "lime-balance";
/// CER1c-2: the tensile and compression testing machine (its reading is the
/// series value, with the series' spread as its uncertainty).
pub const TESTER: &str = "lime-testing-machine";

/// What is seen of a lime lot (no composition).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LimeObservation {
    Burnt(BurntView),
    Slaked(SlakedView),
    Specimen(SpecimenView),
    /// A broken specimen: the strength read (or why not) and the depth of
    /// the front the indicator shows on the broken face, mm (None outside
    /// the carbonation series).
    Strength {
        mode: StrengthMode,
        load_n: Option<f64>,
        stress_mpa: Option<f64>,
        unevaluated: Option<Unevaluated>,
        front_mm: Option<f64>,
    },
}

/// Backend truth of a lime operation (redacted from the player).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LimeEvaluation {
    Calcine {
        settings: CalcineSettings,
        result: Box<CalcineResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Slake {
        settings: SlakeSettings,
        result: Box<SlakeResult>,
        duration_s: f64,
    },
    Mortar {
        mass_kg: f64,
        duration_s: f64,
    },
    Mould {
        specimens: Vec<String>,
        duration_s: f64,
    },
    Cure {
        specimens: Vec<String>,
        curing: Curing,
        duration_s: f64,
    },
    /// The specimens brought up to the clock after an operation: their
    /// exchange with the room and the bath, all specimens together.
    Curing {
        specimens: Vec<String>,
        aging: Aging,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Observe {
        duration_s: f64,
    },
    Test {
        result: TestResult,
        duration_s: f64,
    },
}

impl LimeEvaluation {
    /// Elements the bench gained (+) from or gave (-) to the room and bath.
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Calcine {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Curing {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            _ => BTreeMap::new(),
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

/// Time a lime operation needs on the bench, from its own inputs (curing:
/// its days). None for other operations. The same value is added to the
/// bench clock.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let s = match op {
        Operation::CalcineLot { settings, .. } => calcine::calcine_seconds(settings.hold_s),
        Operation::SlakeLime { settings, .. } => slake::slake_seconds(settings.wait_s),
        Operation::AddToMortar { .. } => Ok(crate::metallurgy::SAMPLING_S),
        Operation::MouldSpecimens { .. } => mortar::mould_seconds(),
        Operation::CureSpecimens { days, .. } => mortar::cure_seconds(*days),
        Operation::ObserveLime { .. } => mortar::observe_seconds(),
        Operation::TestStrength { .. } => mortar::test_seconds(),
        _ => return None,
    };
    s.ok()
}

/// FNV-1a of the lime data (change detector for the replay manifest).
pub(crate) fn data_fingerprint() -> String {
    let bytes = [
        chemifacta_core::lime::params::SOURCE,
        chemifacta_core::lime::strength::SOURCE,
        chemifacta_core::lime::carbonation::SOURCE,
    ]
    .concat();
    let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("CER1b-2-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The standard lime bench: limestone, clayey limestone, quicklime, dry
/// hydrated lime, sand and water [provisional stocks, data/lime/lime.toml]
/// and an analytical balance.
pub fn standard_bench() -> Result<Bench, LabError> {
    let mut bench = Bench::default();
    let [stone, clayey, quick, hydrate, sand, water] =
        lots::standard_stocks(elements()?).map_err(core)?;
    for (id, lot) in [
        (LIMESTONE, stone),
        (CLAYEY_LIMESTONE, clayey),
        (QUICKLIME, quick),
        (HYDRATE, hydrate),
        (SAND, sand),
        (WATER, water),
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

/// A fresh standard lime bench.
pub fn lime_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_lime(standard_bench()?, seed)
}

fn negated(map: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    map.iter().map(|(k, v)| (k.clone(), -v)).collect()
}

impl Lab {
    /// CER1b-2 apparatus: the lime lots, crucible furnace, slaking, mortar,
    /// moulds and curing, on the metallurgy bench's lot handling.
    pub fn new_lime(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.metallurgy_mode = true;
        lab.lime_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-6-lime".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        let elements = &lab.chemistry.elements;
        for lot in lab.state.lots.values() {
            lot.validate(elements).map_err(core)?;
        }
        Ok(lab)
    }

    fn lime(&self) -> Result<(), LabError> {
        if self.lime_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_lime for the lime apparatus".into(),
            ))
        }
    }

    fn report_lime(&self, r: &mut StepResult, e: LimeEvaluation) {
        r.warnings.push(Warning::Lime(Box::new(e)));
    }

    pub(crate) fn calcine_lot(
        &self,
        b: &mut Bench,
        charge: &str,
        product: &str,
        settings: &CalcineSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.lime()?;
        finite(settings.temperature_k, "furnace temperature")?;
        let elements = &self.chemistry.elements;
        let lot = b
            .lots
            .get(charge)
            .ok_or_else(|| LabError::MissingVessel(charge.into()))?;
        let result = calcine::calcine(lot, *settings, elements).map_err(core)?;
        self.take_lot(b, charge)?;
        self.put_lot(b, product, result.product.clone())?;
        let gone =
            chemifacta_core::lime::element_mol_of(&result.off_gas_mol, elements).map_err(core)?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = calcine::calcine_seconds(settings.hold_s).map_err(core)?;
        self.report_lime(
            r,
            LimeEvaluation::Calcine {
                settings: *settings,
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: negated(&gone),
            },
        );
        self.advance(b, duration_s)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn slake_lime(
        &self,
        b: &mut Bench,
        lime: &str,
        water: &str,
        water_kg: f64,
        product: &str,
        settings: &SlakeSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.lime()?;
        if lime == water {
            return Err(LabError::Invalid("slake with another container".into()));
        }
        let elements = &self.chemistry.elements;
        let stock = b
            .lots
            .get(water)
            .ok_or_else(|| LabError::MissingVessel(water.into()))?;
        let available = stock.mass_kg(elements).map_err(core)?;
        if !(water_kg.is_finite() && water_kg > 0.0) || water_kg > available {
            return Err(LabError::Invalid("requested mass exceeds the lot".into()));
        }
        let (taken, rest) = stock.split(water_kg / available).map_err(core)?;
        let quick = b
            .lots
            .get(lime)
            .ok_or_else(|| LabError::MissingVessel(lime.into()))?;
        let result = slake::slake(quick, &taken, *settings, elements).map_err(core)?;
        self.take_lot(b, lime)?;
        self.take_lot(b, water)?;
        if water_kg < available {
            b.lots.insert(water.into(), rest);
        }
        self.put_lot(b, product, result.product.clone())?;
        r.warnings.push(Warning::IdealDispensing);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = slake::slake_seconds(settings.wait_s).map_err(core)?;
        self.report_lime(
            r,
            LimeEvaluation::Slake {
                settings: *settings,
                result: Box::new(result),
                duration_s,
            },
        );
        self.advance(b, duration_s)
    }

    pub(crate) fn add_to_mortar(
        &self,
        b: &mut Bench,
        from: &str,
        mortar_id: &str,
        mass_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.lime()?;
        if from == mortar_id {
            return Err(LabError::Invalid("weigh into another container".into()));
        }
        let elements = &self.chemistry.elements;
        let source = b
            .lots
            .get(from)
            .ok_or_else(|| LabError::MissingVessel(from.into()))?;
        let available = source.mass_kg(elements).map_err(core)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) || mass_kg > available {
            return Err(LabError::Invalid("requested mass exceeds the lot".into()));
        }
        let (taken, rest) = source.split(mass_kg / available).map_err(core)?;
        let existing = b.lots.get(mortar_id).cloned();
        if existing.is_none() && b.vessels.contains_key(mortar_id) {
            return Err(LabError::Invalid(format!(
                "container {mortar_id} is not empty"
            )));
        }
        let merged = mortar::add_to_mortar(existing, &taken, elements).map_err(core)?;
        self.take_lot(b, from)?;
        if mass_kg < available {
            b.lots.insert(from.into(), rest);
        }
        b.lots.insert(mortar_id.into(), merged);
        r.warnings.push(Warning::IdealDispensing);
        let duration_s = crate::metallurgy::SAMPLING_S;
        self.advance(b, duration_s)?;
        if let Some(i) = b.instruments.get(BALANCE) {
            r.measurements.push(crate::instruments::measure(
                mass_kg,
                Unit::Kilogram,
                mortar_id,
                BALANCE,
                b.elapsed_s,
                i,
                rng,
            )?);
        }
        self.report_lime(
            r,
            LimeEvaluation::Mortar {
                mass_kg,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mould_specimens(
        &self,
        b: &mut Bench,
        mortar_id: &str,
        shape: &Shape,
        count: u32,
        demould_s: f64,
        prefix: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.lime()?;
        let elements = &self.chemistry.elements;
        let lot = b
            .lots
            .get(mortar_id)
            .ok_or_else(|| LabError::MissingVessel(mortar_id.into()))?;
        let (specimens, rest) =
            mortar::mould(lot, *shape, count, demould_s, b.elapsed_s, elements).map_err(core)?;
        let ids: Vec<String> = (1..=specimens.len())
            .map(|i| format!("{prefix}-{i}"))
            .collect();
        if prefix.is_empty()
            || ids
                .iter()
                .any(|id| b.lots.contains_key(id) || b.vessels.contains_key(id))
        {
            return Err(LabError::Invalid(format!(
                "container {prefix} is not empty"
            )));
        }
        self.take_lot(b, mortar_id)?;
        if let Some(rest) = rest {
            b.lots.insert(mortar_id.into(), rest);
        }
        for (id, s) in ids.iter().zip(specimens) {
            b.lots.insert(id.clone(), s);
        }
        let duration_s = mortar::mould_seconds().map_err(core)?;
        self.report_lime(
            r,
            LimeEvaluation::Mould {
                specimens: ids,
                duration_s,
            },
        );
        self.advance(b, duration_s)
    }

    pub(crate) fn cure_specimens_op(
        &self,
        b: &mut Bench,
        specimens: &[String],
        curing: &Curing,
        days: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.lime()?;
        let duration_s = mortar::cure_seconds(days).map_err(core)?;
        if specimens.is_empty() {
            return Err(LabError::Invalid("choose the specimens".into()));
        }
        let mut placed = Vec::new();
        for id in specimens {
            let lot = b
                .lots
                .get(id)
                .ok_or_else(|| LabError::MissingVessel(id.clone()))?;
            placed.push(mortar::place(lot, *curing).map_err(core)?);
        }
        for (id, lot) in specimens.iter().zip(placed) {
            b.lots.insert(id.clone(), lot);
        }
        self.report_lime(
            r,
            LimeEvaluation::Cure {
                specimens: specimens.to_vec(),
                curing: *curing,
                duration_s,
            },
        );
        self.advance(b, duration_s)
    }

    pub(crate) fn observe_lime(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.lime()?;
        let elements = &self.chemistry.elements;
        let lot: &Lot = b
            .lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?;
        let seen = match &lot.lime {
            Some(LimeState::Burnt(_)) => LimeObservation::Burnt(
                calcine::burnt_view(lot)
                    .map_err(core)?
                    .ok_or_else(|| LabError::Invalid("nothing to observe".into()))?,
            ),
            Some(LimeState::Slaked(_)) => LimeObservation::Slaked(
                slake::slaked_view(lot, elements)
                    .map_err(core)?
                    .ok_or_else(|| LabError::Invalid("nothing to observe".into()))?,
            ),
            Some(LimeState::Specimen(_)) => {
                LimeObservation::Specimen(mortar::view(lot, elements).map_err(core)?)
            }
            _ => return Err(LabError::Invalid("nothing to observe".into())),
        };
        r.observations.push(Observation {
            vessel: id.into(),
            kind: ObservationKind::Lime(seen),
        });
        let duration_s = mortar::observe_seconds().map_err(core)?;
        self.report_lime(r, LimeEvaluation::Observe { duration_s });
        self.advance(b, duration_s)
    }

    pub(crate) fn test_strength(
        &self,
        b: &mut Bench,
        id: &str,
        mode: StrengthMode,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.lime()?;
        let elements = &self.chemistry.elements;
        let lot = b
            .lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?;
        let (broken, result) = mortar::test(lot, mode, b.elapsed_s, elements).map_err(core)?;
        b.lots.insert(id.into(), broken);
        let (load_n, stress_mpa, unevaluated) = match &result.reading {
            StrengthReading::Load { newtons, .. } => (Some(*newtons), None, None),
            StrengthReading::Stress { megapascals, .. } => (None, Some(*megapascals), None),
            StrengthReading::Unevaluated(u) => (None, None, Some(*u)),
        };
        r.observations.push(Observation {
            vessel: id.into(),
            kind: ObservationKind::Lime(LimeObservation::Strength {
                mode,
                load_n,
                stress_mpa,
                unevaluated,
                front_mm: result.front_mm,
            }),
        });
        let duration_s = mortar::test_seconds().map_err(core)?;
        let spread = chemifacta_core::lime::strength::spread(&result.reading).map_err(core)?;
        self.report_lime(r, LimeEvaluation::Test { result, duration_s });
        self.advance(b, duration_s)?;
        // CER1c-2: the machine's reading at the end of the test: the series'
        // value; the conservative bound covers the same series' lowest and
        // highest, the standard uncertainty is that range as a uniform
        // distribution [simplification].
        if let Some(s) = spread {
            r.measurements.push(Measurement {
                vessel: id.into(),
                instrument: TESTER.into(),
                time_s: b.elapsed_s,
                value: s.value,
                unit: if s.load { Unit::Newton } else { Unit::Pascal },
                resolution: s.resolution,
                standard_uncertainty: (s.highest - s.lowest) / 12f64.sqrt(),
                maximum_error: (s.highest - s.value).max(s.value - s.lowest),
                calibration: Calibration::Calibrated,
            });
        }
        Ok(())
    }

    /// Bring every specimen up to the bench clock (after an operation).
    pub(crate) fn cure_to_clock(&self, b: &mut Bench, r: &mut StepResult) -> Result<(), LabError> {
        if !self.lime_mode {
            return Ok(());
        }
        let elements = &self.chemistry.elements;
        let mut total = Aging::default();
        let mut exchange: BTreeMap<String, f64> = BTreeMap::new();
        let mut cured = Vec::new();
        let ids: Vec<String> = b
            .lots
            .iter()
            .filter(|(_, l)| matches!(&l.lime, Some(LimeState::Specimen(s)) if s.evaluated_s < b.elapsed_s))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            let (lot, aging) =
                mortar::cure_to(&b.lots[&id], b.elapsed_s, elements).map_err(core)?;
            b.lots.insert(id.clone(), lot);
            if aging.is_empty() {
                continue;
            }
            for (e, n) in aging.exchange_mol() {
                *exchange.entry(e).or_insert(0.0) += n;
            }
            total.co2_from_room_mol += aging.co2_from_room_mol;
            total.water_to_room_mol += aging.water_to_room_mol;
            total.water_from_bath_mol += aging.water_from_bath_mol;
            total.carbonated_mol += aging.carbonated_mol;
            total.hydrated_mol += aging.hydrated_mol;
            total.late_slaked_mol += aging.late_slaked_mol;
            total.heat_298_j += aging.heat_298_j;
            cured.push(id);
        }
        if !cured.is_empty() {
            self.report_lime(
                r,
                LimeEvaluation::Curing {
                    specimens: cured,
                    aging: total,
                    atmosphere_exchange_mol: exchange,
                },
            );
        }
        Ok(())
    }
}

/// Weigh `grams` of a stock into the standard mortar.
pub fn add(lab: &mut Lab, from: &str, grams: f64) -> Result<StepResult, LabError> {
    lab.execute(Operation::AddToMortar {
        from: from.into(),
        mortar: MORTAR.into(),
        mass_kg: grams * 1e-3,
    })
}
