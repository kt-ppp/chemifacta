//! ACID2b acid and fertilizer bench:
//! 1. Generate HCl gas from common salt and sulfuric acid (`GenerateHclGas`)
//!    and capture it in a cooled water absorption tower (`AbsorbHclGas`).
//! 2. Mix bone ash or phosphate rock with sulfuric acid (`MixSuperphosphate`)
//!    and cure the superphosphate (`CureSuperphosphate`).
//! 3. Combine ammonia liquor and recycled mother liquor (`CombineAmmoniaFeeds`)
//!    and neutralize/evaporate/crystallize ammonium sulfate
//!    (`CrystallizeAmmoniumSulfate`).
//! 4. Extract phosphorus by water, citrate or total acid digestion
//!    (`ExtractPhosphorus`), precipitate as `MgNH4PO4·6H2O`
//!    (`PrecipitatePhosphorus`), ignite to `Mg2P2O7` (`IgnitePyrophosphate`)
//!    and calculate P2O5 or P fraction from balance readings only
//!    (`CalculatePhosphorusFraction`).
//! 5. Titrate hydrochloric acid, sulfuric acid, superphosphate free acid or
//!    mother liquor with standardized NaOH (`TitrateFertilizerAcid`) and
//!    observe physical appearance (`ObserveFertilizer`).
//!
//! All chemistry is `chemifacta_core::fertilizer`. True compositions and
//! backend evaluations stay in `Warning::Fertilizer`, which
//! `StepResult::player_view` redacts; the player sees only instrument readings
//! and qualitative observations. Every operation advances the bench clock by
//! [`operation_seconds`] for the RT1 research-time model.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    fertilizer::{
        self,
        ammonium_sulfate::{self, AmmoniumSulfateResult, AmmoniumSulfateSettings},
        analysis::{
            self, AcidTitrationResult, AmmoniaAssayResult, ExtractionMode,
            PhosphorusExtractionResult, PhosphorusPrecipitationResult, PyrophosphateIgnitionResult,
        },
        hcl::{
            self, HclAbsorptionResult, HclAbsorptionSettings, HclGenerationResult,
            HclGeneratorSettings,
        },
        lots,
        superphosphate::{self, CureSuperphosphateResult, MixSuperphosphateResult},
        view::{self, FertilizerView},
    },
    metallurgy::{Error as CoreError, lot::Lot},
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, model::*};

/// Manifest tag of the ACID2b acid and fertilizer bench (replay selects it).
pub const MODEL_TAG: &str = "ACID2b-fertilizer-USGS-B2131-USCensus1900";

// Bench stock and working container IDs (opaque; no UI display strings here).
pub const SALT: &str = "fert-salt";
pub const CHAMBER_ACID: &str = "fert-chamber-acid";
pub const STRONG_ACID: &str = "fert-strong-acid";
pub const WATER: &str = "fert-water";
pub const BONE_ASH: &str = "fert-bone-ash";
pub const SC_PHOSPHATE_ROCK: &str = "fert-sc-phosphate-rock";
pub const FL_PHOSPHATE_ROCK: &str = "fert-fl-phosphate-rock";
pub const AMMONIA_LIQUOR: &str = "fert-ammonia-liquor";

pub const SALT_CAKE: &str = "fert-salt-cake";
pub const HCL_GAS: &str = "fert-hcl-gas";
pub const HYDROCHLORIC_ACID: &str = "fert-hydrochloric-acid";
pub const TAIL_GAS: &str = "fert-tail-gas";
pub const SUPERPHOSPHATE: &str = "fert-superphosphate";
pub const AMMONIUM_SULFATE: &str = "fert-ammonium-sulfate";
pub const MOTHER_LIQUOR: &str = "fert-mother-liquor";
pub const EXTRACT: &str = "fert-phosphate-extract";
pub const PRECIPITATE: &str = "fert-phosphate-precipitate";
pub const IGNITED: &str = "fert-ignited-pyrophosphate";
pub const TITRATION: &str = "fert-titration";
pub const ASSAY_SAMPLE: &str = "fert-assay-sample";

pub const BALANCE: &str = "fert-balance";
pub const BURETTE: &str = "fert-burette";
pub const THERMOMETER: &str = "fert-thermometer";
/// Derived "P2O5/P in the sample" result from the player's weighings.
pub const PHOSPHORUS_ANALYSIS: &str = "fert-phosphorus-analysis";

/// Player-visible qualitative observations on the ACID2b bench (no
/// compositions or true assay fractions).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FertilizerObservation {
    Lot(FertilizerView),
    /// Acid titration end point was reached before adding titrant (no free
    /// acid).
    TitratedAtOnce,
    /// Ammonium sulfate solution remained undersaturated after evaporation, so
    /// no crystals separated from the mother liquor.
    UndersaturatedMotherLiquor,
}

/// Backend truth of an ACID2b operation (redacted from `player_view`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FertilizerEvaluation {
    GenerateHcl {
        settings: HclGeneratorSettings,
        result: Box<HclGenerationResult>,
        duration_s: f64,
    },
    AbsorbHcl {
        settings: HclAbsorptionSettings,
        result: Box<HclAbsorptionResult>,
        duration_s: f64,
    },
    MixSuperphosphate {
        result: Box<MixSuperphosphateResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    CureSuperphosphate {
        result: Box<CureSuperphosphateResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    CombineAmmoniaFeeds {
        mass_kg: f64,
        duration_s: f64,
    },
    CrystallizeAmmoniumSulfate {
        settings: AmmoniumSulfateSettings,
        result: Box<AmmoniumSulfateResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    ExtractPhosphorus {
        result: Box<PhosphorusExtractionResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    PrecipitatePhosphorus {
        result: Box<PhosphorusPrecipitationResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    IgnitePyrophosphate {
        temperature_k: f64,
        result: Box<PyrophosphateIgnitionResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    TitrateAcid {
        result: AcidTitrationResult,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    AssayAmmonia {
        result: AmmoniaAssayResult,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Observe {
        duration_s: f64,
    },
}

impl FertilizerEvaluation {
    /// Elements the bench gained (+) from or gave (-) to the hood/room and
    /// analytical drain.
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::MixSuperphosphate {
                atmosphere_exchange_mol,
                ..
            }
            | Self::CureSuperphosphate {
                atmosphere_exchange_mol,
                ..
            }
            | Self::CrystallizeAmmoniumSulfate {
                atmosphere_exchange_mol,
                ..
            }
            | Self::ExtractPhosphorus {
                atmosphere_exchange_mol,
                ..
            }
            | Self::PrecipitatePhosphorus {
                atmosphere_exchange_mol,
                ..
            }
            | Self::IgnitePyrophosphate {
                atmosphere_exchange_mol,
                ..
            }
            | Self::TitrateAcid {
                atmosphere_exchange_mol,
                ..
            }
            | Self::AssayAmmonia {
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

/// Time an ACID2b operation needs on the bench, s, from its own inputs
/// (curing: its days). `None` for non-ACID2b operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let s = match op {
        Operation::Blank { of } => return crate::blank::blank_seconds(of),
        Operation::GenerateHclGas { settings, .. } => hcl::generate_hcl_seconds(settings.hold_s),
        Operation::AbsorbHclGas { .. } => hcl::absorb_hcl_seconds(),
        Operation::MixSuperphosphate { .. } => superphosphate::mix_superphosphate_seconds(),
        Operation::CureSuperphosphate { days, .. } => {
            superphosphate::cure_superphosphate_seconds(*days)
        }
        Operation::CombineAmmoniaFeeds { .. } => Ok(crate::metallurgy::SAMPLING_S),
        Operation::CrystallizeAmmoniumSulfate { .. } => {
            ammonium_sulfate::crystallize_ammonium_sulfate_seconds()
        }
        Operation::ExtractPhosphorus { .. } => analysis::extract_seconds(),
        Operation::PrecipitatePhosphorus { .. } => analysis::precipitate_seconds(),
        Operation::IgnitePyrophosphate { .. } => analysis::ignite_seconds(),
        Operation::CalculatePhosphorusFraction { .. } => Ok(0.0),
        Operation::TitrateFertilizerAcid { .. } => analysis::titrate_seconds(),
        Operation::AssayAmmonia { .. } => analysis::assay_ammonia_seconds(),
        Operation::ObserveFertilizer { .. } => view::observe_seconds(),
        _ => return None,
    };
    s.ok()
}

/// NOTE2d: the blank of the phosphorus determination takes the extraction,
/// the precipitation and the ignition [provisional], s.
pub fn blank_phosphorus_seconds() -> Option<f64> {
    Some(
        analysis::extract_seconds().ok()?
            + analysis::precipitate_seconds().ok()?
            + analysis::ignite_seconds().ok()?,
    )
}

/// FNV-1a fingerprint of the ACID2b settings file (change detector for the
/// replay manifest).
pub(crate) fn data_fingerprint() -> String {
    let hash = fertilizer::params::SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ACID2b-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The standard ACID2b bench: common salt, 50 deg Be chamber acid, 60 deg Be
/// strong acid, water, bone ash, South Carolina phosphate rock, Florida
/// phosphate rock, coke-oven ammonia liquor, an analytical balance, a burette
/// and a thermometer.
pub fn standard_bench() -> Result<Bench, LabError> {
    let mut bench = Bench::default();
    let stocks = lots::standard_stocks(elements()?).map_err(core)?;
    for (id, lot) in [
        SALT,
        CHAMBER_ACID,
        STRONG_ACID,
        WATER,
        BONE_ASH,
        SC_PHOSPHATE_ROCK,
        FL_PHOSPHATE_ROCK,
        AMMONIA_LIQUOR,
    ]
    .into_iter()
    .zip(stocks)
    {
        bench.lots.insert(id.into(), lot);
    }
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
    let an = &fertilizer::params::params().map_err(core)?.analysis;
    bench.instruments.insert(
        BURETTE.into(),
        Instrument {
            kind: InstrumentKind::Volume,
            resolution: an.burette_resolution_m3,
            random_half_width: an.burette_half_width_m3,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    bench.instruments.insert(
        THERMOMETER.into(),
        Instrument {
            kind: InstrumentKind::Thermometer,
            resolution: 0.1,
            random_half_width: 0.1,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    Ok(bench)
}

/// A fresh standard ACID2b bench.
pub fn fertilizer_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_fertilizer(standard_bench()?, seed)
}

fn negated(map: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    map.iter().map(|(k, v)| (k.clone(), -v)).collect()
}

fn lot_delta_mol(
    before: &[&Lot],
    after: &[&Lot],
    elements: &ElementTable,
) -> Result<BTreeMap<String, f64>, LabError> {
    let mut out = BTreeMap::new();
    for lot in after {
        for (e, n) in lot.element_mol(elements).map_err(core)? {
            *out.entry(e).or_insert(0.0) += n;
        }
    }
    for lot in before {
        for (e, n) in lot.element_mol(elements).map_err(core)? {
            *out.entry(e).or_insert(0.0) -= n;
        }
    }
    Ok(out)
}

fn reading(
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

impl Lab {
    /// ACID2b apparatus: HCl generator and water absorption tower,
    /// superphosphate mixer/den and curing, ammonium sulfate crystallizer,
    /// gravimetric phosphorus analysis and acid titration.
    pub fn new_fertilizer(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.metallurgy_mode = true;
        lab.fertilizer_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-8-fertilizer".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        let elements = &lab.chemistry.elements;
        for lot in lab.state.lots.values() {
            lot.validate(elements).map_err(core)?;
        }
        Ok(lab)
    }

    fn fertilizer(&self) -> Result<(), LabError> {
        if self.fertilizer_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_fertilizer for the acid and fertilizer apparatus".into(),
            ))
        }
    }

    fn report_fertilizer(&self, r: &mut StepResult, e: FertilizerEvaluation) {
        r.warnings.push(Warning::Fertilizer(Box::new(e)));
    }

    fn fert_lot<'a>(&self, b: &'a Bench, id: &str) -> Result<&'a Lot, LabError> {
        b.lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))
    }

    fn portion_lot(
        &self,
        b: &Bench,
        from: &str,
        mass_kg: f64,
    ) -> Result<(Lot, Option<Lot>), LabError> {
        let elements = &self.chemistry.elements;
        let source = self.fert_lot(b, from)?;
        let available = source.mass_kg(elements).map_err(core)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) || mass_kg > available + 1e-12 {
            return Err(LabError::Invalid("requested mass exceeds the lot".into()));
        }
        if (mass_kg - available).abs() <= 1e-12 {
            return Ok((source.clone(), None));
        }
        let (taken, rest) = source.split(mass_kg / available).map_err(core)?;
        Ok((taken, Some(rest)))
    }

    fn check_empty_dest(
        &self,
        b: &Bench,
        id: &str,
        allowed_overwrite: &[&str],
    ) -> Result<(), LabError> {
        if allowed_overwrite.contains(&id) {
            return Ok(());
        }
        if b.lots.contains_key(id) || b.vessels.contains_key(id) {
            return Err(LabError::Invalid(format!("container {id} is not empty")));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn generate_hcl_gas_op(
        &self,
        b: &mut Bench,
        salt: &str,
        salt_kg: f64,
        acid: &str,
        acid_kg: f64,
        residue: &str,
        off_gas: &str,
        settings: &HclGeneratorSettings,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        if salt == acid || residue == off_gas {
            return Err(LabError::Invalid("choose distinct containers".into()));
        }
        let (salt_part, salt_rest) = self.portion_lot(b, salt, salt_kg)?;
        let (acid_part, acid_rest) = self.portion_lot(b, acid, acid_kg)?;
        let mut overwrites = Vec::new();
        if salt_rest.is_none() {
            overwrites.push(salt);
        }
        if acid_rest.is_none() {
            overwrites.push(acid);
        }
        self.check_empty_dest(b, residue, &overwrites)?;
        self.check_empty_dest(b, off_gas, &overwrites)?;

        let elements = &self.chemistry.elements;
        let result =
            hcl::generate_hcl_gas(&salt_part, &acid_part, *settings, elements).map_err(core)?;

        b.lots.remove(salt);
        if let Some(rest) = salt_rest {
            b.lots.insert(salt.into(), rest);
        }
        b.lots.remove(acid);
        if let Some(rest) = acid_rest {
            b.lots.insert(acid.into(), rest);
        }
        b.lots.insert(residue.into(), result.residue.clone());
        b.lots.insert(off_gas.into(), result.off_gas.clone());

        r.warnings.push(Warning::IdealDispensing);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = hcl::generate_hcl_seconds(settings.hold_s).map_err(core)?;
        self.advance(b, duration_s)?;
        reading(b, salt_kg, Unit::Kilogram, salt, BALANCE, r, rng)?;
        reading(b, acid_kg, Unit::Kilogram, acid, BALANCE, r, rng)?;
        self.report_fertilizer(
            r,
            FertilizerEvaluation::GenerateHcl {
                settings: *settings,
                result: Box::new(result),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn absorb_hcl_gas_op(
        &self,
        b: &mut Bench,
        gas: &str,
        absorbent: &str,
        absorbent_kg: f64,
        recovered_acid: &str,
        residual_gas: &str,
        settings: &HclAbsorptionSettings,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        if gas == absorbent || recovered_acid == residual_gas {
            return Err(LabError::Invalid("choose distinct containers".into()));
        }
        let gas_lot = self.fert_lot(b, gas)?.clone();
        let (abs_part, abs_rest) = self.portion_lot(b, absorbent, absorbent_kg)?;
        let mut overwrites = vec![gas];
        if abs_rest.is_none() {
            overwrites.push(absorbent);
        }
        self.check_empty_dest(b, recovered_acid, &overwrites)?;
        self.check_empty_dest(b, residual_gas, &overwrites)?;

        let elements = &self.chemistry.elements;
        let result = hcl::absorb_hcl(&gas_lot, &abs_part, *settings, elements).map_err(core)?;
        let acid_mass = result.recovered_acid.mass_kg(elements).map_err(core)?;
        let outlet_k = result.outlet_temperature_k;

        b.lots.remove(gas);
        b.lots.remove(absorbent);
        if let Some(rest) = abs_rest {
            b.lots.insert(absorbent.into(), rest);
        }
        b.lots
            .insert(recovered_acid.into(), result.recovered_acid.clone());
        b.lots
            .insert(residual_gas.into(), result.residual_gas.clone());

        r.warnings.push(Warning::IdealDispensing);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = hcl::absorb_hcl_seconds().map_err(core)?;
        self.advance(b, duration_s)?;
        reading(b, absorbent_kg, Unit::Kilogram, absorbent, BALANCE, r, rng)?;
        reading(
            b,
            acid_mass,
            Unit::Kilogram,
            recovered_acid,
            BALANCE,
            r,
            rng,
        )?;
        reading(
            b,
            outlet_k,
            Unit::Kelvin,
            recovered_acid,
            THERMOMETER,
            r,
            rng,
        )?;
        self.report_fertilizer(
            r,
            FertilizerEvaluation::AbsorbHcl {
                settings: *settings,
                result: Box::new(result),
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mix_superphosphate_op(
        &self,
        b: &mut Bench,
        phosphate: &str,
        phosphate_kg: f64,
        acid: &str,
        acid_kg: f64,
        product: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        if phosphate == acid {
            return Err(LabError::Invalid("choose distinct containers".into()));
        }
        let (phos_part, phos_rest) = self.portion_lot(b, phosphate, phosphate_kg)?;
        let (acid_part, acid_rest) = self.portion_lot(b, acid, acid_kg)?;
        let mut overwrites = Vec::new();
        if phos_rest.is_none() {
            overwrites.push(phosphate);
        }
        if acid_rest.is_none() {
            overwrites.push(acid);
        }
        self.check_empty_dest(b, product, &overwrites)?;

        let elements = &self.chemistry.elements;
        let result =
            superphosphate::mix_superphosphate(&phos_part, &acid_part, elements).map_err(core)?;
        let gone = fertilizer::element_mol_of(&result.off_gas_mol, elements).map_err(core)?;
        let prod_mass = result.product.mass_kg(elements).map_err(core)?;

        b.lots.remove(phosphate);
        if let Some(rest) = phos_rest {
            b.lots.insert(phosphate.into(), rest);
        }
        b.lots.remove(acid);
        if let Some(rest) = acid_rest {
            b.lots.insert(acid.into(), rest);
        }
        b.lots.insert(product.into(), result.product.clone());

        r.warnings.push(Warning::IdealDispensing);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = superphosphate::mix_superphosphate_seconds().map_err(core)?;
        self.advance(b, duration_s)?;
        reading(b, phosphate_kg, Unit::Kilogram, phosphate, BALANCE, r, rng)?;
        reading(b, acid_kg, Unit::Kilogram, acid, BALANCE, r, rng)?;
        reading(b, prod_mass, Unit::Kilogram, product, BALANCE, r, rng)?;
        self.report_fertilizer(
            r,
            FertilizerEvaluation::MixSuperphosphate {
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: negated(&gone),
            },
        );
        Ok(())
    }

    pub(crate) fn cure_superphosphate_op(
        &self,
        b: &mut Bench,
        lot_id: &str,
        days: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        let elements = &self.chemistry.elements;
        let lot = self.fert_lot(b, lot_id)?;
        let (result, off_gas) =
            superphosphate::cure_superphosphate_with_off_gas(lot, days, elements).map_err(core)?;
        let gone = fertilizer::element_mol_of(&off_gas, elements).map_err(core)?;
        b.lots.insert(lot_id.into(), result.product.clone());
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let duration_s = superphosphate::cure_superphosphate_seconds(days).map_err(core)?;
        self.report_fertilizer(
            r,
            FertilizerEvaluation::CureSuperphosphate {
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: negated(&gone),
            },
        );
        self.advance(b, duration_s)
    }

    pub(crate) fn combine_ammonia_feeds_op(
        &self,
        b: &mut Bench,
        from: &str,
        into: &str,
        mass_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        if from == into {
            return Err(LabError::Invalid("choose distinct containers".into()));
        }
        if !b.lots.contains_key(into) && b.vessels.contains_key(into) {
            return Err(LabError::Invalid(format!("container {into} is not empty")));
        }
        let elements = &self.chemistry.elements;
        let (taken, rest) = self.portion_lot(b, from, mass_kg)?;
        let combined = if let Some(existing) = b.lots.get(into) {
            ammonium_sulfate::combine_ammonia_feeds(existing, &taken, elements).map_err(core)?
        } else {
            let _ =
                ammonium_sulfate::combine_ammonia_feeds(&taken, &taken, elements).map_err(core)?;
            taken
        };
        b.lots.remove(from);
        if let Some(rest) = rest {
            b.lots.insert(from.into(), rest);
        }
        b.lots.insert(into.into(), combined);
        r.warnings.push(Warning::IdealDispensing);
        let duration_s = crate::metallurgy::SAMPLING_S;
        self.advance(b, duration_s)?;
        reading(b, mass_kg, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_fertilizer(
            r,
            FertilizerEvaluation::CombineAmmoniaFeeds {
                mass_kg,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn crystallize_ammonium_sulfate_op(
        &self,
        b: &mut Bench,
        liquor: &str,
        liquor_kg: f64,
        acid: &str,
        acid_kg: f64,
        crystals: &str,
        mother_liquor: &str,
        settings: &AmmoniumSulfateSettings,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        if liquor == acid || crystals == mother_liquor {
            return Err(LabError::Invalid("choose distinct containers".into()));
        }
        let (liq_part, liq_rest) = self.portion_lot(b, liquor, liquor_kg)?;
        let (acid_part, acid_rest) = self.portion_lot(b, acid, acid_kg)?;
        let mut overwrites = Vec::new();
        if liq_rest.is_none() {
            overwrites.push(liquor);
        }
        if acid_rest.is_none() {
            overwrites.push(acid);
        }
        self.check_empty_dest(b, crystals, &overwrites)?;
        self.check_empty_dest(b, mother_liquor, &overwrites)?;

        let elements = &self.chemistry.elements;
        let result = ammonium_sulfate::crystallize_ammonium_sulfate(
            &liq_part, &acid_part, *settings, elements,
        )
        .map_err(core)?;
        let gone = fertilizer::element_mol_of(&result.off_gas_mol, elements).map_err(core)?;

        b.lots.remove(liquor);
        if let Some(rest) = liq_rest {
            b.lots.insert(liquor.into(), rest);
        }
        b.lots.remove(acid);
        if let Some(rest) = acid_rest {
            b.lots.insert(acid.into(), rest);
        }
        if let Some(c) = &result.crystals {
            b.lots.insert(crystals.into(), c.clone());
        } else {
            r.observations.push(Observation {
                vessel: mother_liquor.into(),
                kind: ObservationKind::Fertilizer(
                    FertilizerObservation::UndersaturatedMotherLiquor,
                ),
            });
        }
        b.lots
            .insert(mother_liquor.into(), result.mother_liquor.clone());

        r.warnings.push(Warning::IdealDispensing);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = ammonium_sulfate::crystallize_ammonium_sulfate_seconds().map_err(core)?;
        self.advance(b, duration_s)?;
        reading(b, liquor_kg, Unit::Kilogram, liquor, BALANCE, r, rng)?;
        reading(b, acid_kg, Unit::Kilogram, acid, BALANCE, r, rng)?;
        if result.crystals.is_some() {
            reading(
                b,
                result.crystallized_kg,
                Unit::Kilogram,
                crystals,
                BALANCE,
                r,
                rng,
            )?;
        }
        self.report_fertilizer(
            r,
            FertilizerEvaluation::CrystallizeAmmoniumSulfate {
                settings: *settings,
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: negated(&gone),
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn extract_phosphorus_op(
        &self,
        b: &mut Bench,
        sample: &str,
        sample_kg: f64,
        extract: &str,
        mode: ExtractionMode,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        if sample == extract {
            return Err(LabError::Invalid("choose distinct containers".into()));
        }
        let (taken, rest) = self.portion_lot(b, sample, sample_kg)?;
        let mut overwrites = Vec::new();
        if rest.is_none() {
            overwrites.push(sample);
        }
        self.check_empty_dest(b, extract, &overwrites)?;

        let elements = &self.chemistry.elements;
        let result = analysis::extract_phosphorus(&taken, mode, elements).map_err(core)?;
        let exchange = lot_delta_mol(&[&taken], &[&result.extract], elements)?;

        b.lots.remove(sample);
        if let Some(rest) = rest {
            b.lots.insert(sample.into(), rest);
        }
        b.lots.insert(extract.into(), result.extract.clone());

        r.warnings.push(Warning::IdealDispensing);
        r.warnings.push(Warning::IdealFilterNoEntrainedLiquid);
        let duration_s = analysis::extract_seconds().map_err(core)?;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, ASSAY_SAMPLE, BALANCE, r, rng)?;
        self.report_fertilizer(
            r,
            FertilizerEvaluation::ExtractPhosphorus {
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        );
        Ok(())
    }

    pub(crate) fn precipitate_phosphorus_op(
        &self,
        b: &mut Bench,
        extract: &str,
        precipitate: &str,
        magnesia_mg_mol: f64,
        ammonia_nh3_mol: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        let ext_lot = self.fert_lot(b, extract)?.clone();
        self.check_empty_dest(b, precipitate, &[extract])?;

        let elements = &self.chemistry.elements;
        let result = analysis::precipitate_magnesium_ammonium_phosphate(
            &ext_lot,
            magnesia_mg_mol,
            ammonia_nh3_mol,
            elements,
        )
        .map_err(core)?;
        let exchange = lot_delta_mol(&[&ext_lot], &[&result.precipitate], elements)?;

        b.lots.remove(extract);
        b.lots
            .insert(precipitate.into(), result.precipitate.clone());

        r.warnings.push(Warning::IdealFilterNoEntrainedLiquid);
        let duration_s = analysis::precipitate_seconds().map_err(core)?;
        self.advance(b, duration_s)?;
        r.observations.push(Observation {
            vessel: precipitate.into(),
            kind: ObservationKind::WhitePrecipitateFormed,
        });
        self.report_fertilizer(
            r,
            FertilizerEvaluation::PrecipitatePhosphorus {
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        );
        Ok(())
    }

    pub(crate) fn ignite_pyrophosphate_op(
        &self,
        b: &mut Bench,
        precipitate: &str,
        ignited: &str,
        temperature_k: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        let precip_lot = self.fert_lot(b, precipitate)?.clone();
        self.check_empty_dest(b, ignited, &[precipitate])?;

        let elements = &self.chemistry.elements;
        let result =
            analysis::ignite_pyrophosphate(&precip_lot, temperature_k, elements).map_err(core)?;
        let gone = fertilizer::element_mol_of(&result.off_gas_mol, elements).map_err(core)?;
        let pyro_kg = result.pyrophosphate_kg;

        b.lots.remove(precipitate);
        b.lots.insert(ignited.into(), result.ignited.clone());

        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = analysis::ignite_seconds().map_err(core)?;
        self.advance(b, duration_s)?;
        reading(b, pyro_kg, Unit::Kilogram, ignited, BALANCE, r, rng)?;
        self.report_fertilizer(
            r,
            FertilizerEvaluation::IgnitePyrophosphate {
                temperature_k,
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: negated(&gone),
            },
        );
        Ok(())
    }

    pub(crate) fn calculate_phosphorus_fraction_op(
        &self,
        b: &Bench,
        pyrophosphate_kg: f64,
        sample_kg: f64,
        as_p2o5: bool,
    ) -> Result<Measurement, LabError> {
        self.fertilizer()?;
        let elements = &self.chemistry.elements;
        let value = if as_p2o5 {
            analysis::p2o5_fraction_from_readings(pyrophosphate_kg, sample_kg, elements)
                .map_err(core)?
        } else {
            analysis::phosphorus_fraction_from_readings(pyrophosphate_kg, sample_kg, elements)
                .map_err(core)?
        };
        let bal = b
            .instruments
            .get(BALANCE)
            .ok_or_else(|| LabError::MissingEquipment(BALANCE.into()))?;
        let factor = if as_p2o5 {
            analysis::p2o5_gravimetric_factor(elements).map_err(core)?
        } else {
            analysis::phosphorus_gravimetric_factor(elements).map_err(core)?
        };
        let bal_max = bal.random_half_width + 0.5 * bal.resolution + bal.systematic_bias.abs();
        let max_err = (factor * bal_max + value * bal_max) / (sample_kg - bal_max).max(1e-12);
        Ok(Measurement {
            vessel: IGNITED.into(),
            instrument: PHOSPHORUS_ANALYSIS.into(),
            time_s: b.elapsed_s,
            value,
            unit: Unit::Fraction,
            resolution: factor * bal.resolution / sample_kg.max(1e-12),
            standard_uncertainty: max_err / 3.0_f64.sqrt(),
            maximum_error: max_err,
            calibration: bal.calibration,
        })
    }

    /// NOTE2d: the blank of the phosphorus determination: the reagents
    /// carried through to the ignition, the crucible weighed before and after.
    pub(crate) fn blank_phosphorus(
        &self,
        b: &mut Bench,
        sample_kg: f64,
        as_p2o5: bool,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        let elements = &self.chemistry.elements;
        let factor = if as_p2o5 {
            analysis::p2o5_gravimetric_factor(elements).map_err(core)?
        } else {
            analysis::phosphorus_gravimetric_factor(elements).map_err(core)?
        };
        let i = b
            .instruments
            .get(BALANCE)
            .ok_or_else(|| LabError::MissingEquipment(BALANCE.into()))?
            .clone();
        self.advance(b, seconds)?;
        r.measurements.push(crate::blank::gravimetric(
            factor,
            sample_kg,
            &i,
            b.elapsed_s,
            IGNITED,
            PHOSPHORUS_ANALYSIS,
            rng,
        )?);
        Ok(())
    }

    /// NOTE2d: the blank of the free-acid titration: no sample, the burette
    /// at the end point.
    pub(crate) fn blank_fertilizer_titration(
        &self,
        b: &mut Bench,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        self.advance(b, seconds)?;
        reading(b, 0.0, Unit::CubicMetre, TITRATION, BURETTE, r, rng)
    }

    pub(crate) fn titrate_fertilizer_acid_op(
        &self,
        b: &mut Bench,
        lot_id: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        let elements = &self.chemistry.elements;
        let (taken, rest) = self.portion_lot(b, lot_id, sample_kg)?;
        let result = analysis::titrate_acid(&taken, elements).map_err(core)?;
        let drained = lot_delta_mol(&[&taken], &[], elements)?;

        b.lots.remove(lot_id);
        if let Some(rest) = rest {
            b.lots.insert(lot_id.into(), rest);
        }

        let duration_s = analysis::titrate_seconds().map_err(core)?;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, TITRATION, BALANCE, r, rng)?;
        reading(
            b,
            result.titre_m3,
            Unit::CubicMetre,
            TITRATION,
            BURETTE,
            r,
            rng,
        )?;
        if result.at_once {
            r.observations.push(Observation {
                vessel: TITRATION.into(),
                kind: ObservationKind::Fertilizer(FertilizerObservation::TitratedAtOnce),
            });
        }
        self.report_fertilizer(
            r,
            FertilizerEvaluation::TitrateAcid {
                result,
                duration_s,
                atmosphere_exchange_mol: drained,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_ammonia_op(
        &self,
        b: &mut Bench,
        lot_id: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        let elements = &self.chemistry.elements;
        let (taken, rest) = self.portion_lot(b, lot_id, sample_kg)?;
        let result = analysis::assay_ammonia(&taken, elements).map_err(core)?;
        let drained = lot_delta_mol(&[&taken], &[], elements)?;

        b.lots.remove(lot_id);
        if let Some(rest) = rest {
            b.lots.insert(lot_id.into(), rest);
        }

        let duration_s = analysis::assay_ammonia_seconds().map_err(core)?;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, TITRATION, BALANCE, r, rng)?;
        reading(
            b,
            result.titre_m3,
            Unit::CubicMetre,
            TITRATION,
            BURETTE,
            r,
            rng,
        )?;
        self.report_fertilizer(
            r,
            FertilizerEvaluation::AssayAmmonia {
                result,
                duration_s,
                atmosphere_exchange_mol: drained,
            },
        );
        Ok(())
    }

    pub(crate) fn observe_fertilizer_op(
        &self,
        b: &mut Bench,
        lot_id: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.fertilizer()?;
        let seen = view::view(self.fert_lot(b, lot_id)?, &self.chemistry.elements).map_err(core)?;
        r.observations.push(Observation {
            vessel: lot_id.into(),
            kind: ObservationKind::Fertilizer(FertilizerObservation::Lot(seen)),
        });
        let duration_s = view::observe_seconds().map_err(core)?;
        self.report_fertilizer(r, FertilizerEvaluation::Observe { duration_s });
        self.advance(b, duration_s)
    }
}
