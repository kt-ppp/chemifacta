//! FAT1b soap bench: weigh fats, soda ash, slaked lime, salt and water into
//! a pot or kettle; causticize the pot into a lye and a mud; boil the kettle
//! (saponify); boil it with salt and let it rest (salt out); take the soap
//! out; try a water with a soap solution a dose at a time (Clark's soap
//! test); titrate a sample (saponification value, acid value, free alkali);
//! look at a lot (docs/process/FAT1b.md).
//!
//! All chemistry is `chemifacta_core::soap`. The lots are the metallurgy
//! lots in `Bench::lots`, so taking a sample (`SampleLot`), weighing a lot
//! (`WeighLot`) and receiving a lot (`ReceiveLot`) work here as on the
//! metallurgy bench. True results stay in `Warning::Soap`, which
//! `player_view` redacts; the player sees the balance's and the burette's
//! readings and what is seen. Every operation advances the bench clock by
//! the time it needs ([`operation_seconds`]) for the research-time model
//! (RT1). This crate holds no display text.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{Error as CoreError, lot::Lot},
    soap::{
        self, Amounts,
        analysis::{self, Method, Titration},
        causticize::{self, CausticizeResult, CausticizeSettings},
        hardness::{self, DoseResult, Lather},
        kettle::{self, SaltResult, SaltSettings, SaponifyResult, SaponifySettings, TakeOutResult},
        lots,
        view::{self, SoapView},
    },
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, model::*};

/// Manifest tag of the FAT1b soap bench (replay selects it).
pub const MODEL_TAG: &str = "FAT1b-soap-USDA-FDC-SR-Legacy-Clark1847-Pitzer-causticizing";

// Bench IDs (opaque; display names are catalog entries).
pub const TALLOW: &str = "soap-tallow";
pub const OLIVE_OIL: &str = "soap-olive-oil";
pub const COCONUT_OIL: &str = "soap-coconut-oil";
pub const SODA_ASH: &str = "soap-soda-ash";
pub const SLAKED_LIME: &str = "soap-slaked-lime";
pub const SALT: &str = "soap-salt";
pub const WATER: &str = "soap-water";
pub const HARD_WATER: &str = "soap-hard-water";
pub const MAGNESIA_WATER: &str = "soap-magnesia-water";
pub const SOAP_TEST: &str = "soap-soap-test";
pub const POT: &str = "soap-pot";
pub const LYE: &str = "soap-lye";
pub const MUD: &str = "soap-mud";
pub const KETTLE: &str = "soap-kettle";
pub const SOAP: &str = "soap-soap";
pub const SPENT_LYE: &str = "soap-spent-lye";
pub const BOTTLE: &str = "soap-bottle";
pub const SOLUTION: &str = "soap-solution";
pub const BALANCE: &str = "soap-balance";
pub const BURETTE: &str = "soap-burette";
/// The container a titration's sample is reported under (the sample is
/// used up).
pub const TITRATION: &str = "soap-titration";
/// The blank of a saponification value.
pub const BLANK: &str = "soap-blank";
/// FAT1c: analytical values computed from a titration's readings.
pub const SAPONIFICATION_VALUE: &str = "soap-saponification-value";
pub const ACID_VALUE: &str = "soap-acid-value";
pub const FREE_ALKALI: &str = "soap-free-alkali";

/// Density taken for a burette's soap solution or titrant, kg/m3
/// [simplification].
pub const SOLUTION_DENSITY_KG_PER_M3: f64 = 1000.0;

/// What is seen at the soap bench (no composition).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SoapObservation {
    Lot(SoapView),
    /// After a dose of soap solution has been shaken in.
    Lather {
        lather: Lather,
        curd: bool,
    },
    /// The titration's end point was passed before any titrant.
    TitratedAtOnce {
        method: Method,
    },
}

/// Backend truth of a soap operation (redacted from the player).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SoapEvaluation {
    Weigh {
        mass_kg: f64,
        duration_s: f64,
    },
    Causticize {
        settings: CausticizeSettings,
        result: Box<CausticizeResult>,
        duration_s: f64,
    },
    Saponify {
        settings: SaponifySettings,
        result: Box<SaponifyResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    SaltOut {
        settings: SaltSettings,
        result: Box<SaltResult>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    TakeOut {
        result: Box<TakeOutResult>,
        duration_s: f64,
    },
    Dose {
        result: Box<DoseResult>,
        duration_s: f64,
    },
    /// The sample is used up: it leaves the bench (to the drain, with the
    /// reagents, which never were on the bench).
    Titrate {
        result: Titration,
        duration_s: f64,
        drained_mol: BTreeMap<String, f64>,
    },
    Observe {
        duration_s: f64,
    },
}

impl SoapEvaluation {
    /// Elements (and unresolved masses) the bench gained (+) from or gave
    /// (-) to the room and the drain.
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Saponify {
                atmosphere_exchange_mol,
                ..
            }
            | Self::SaltOut {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            Self::Titrate { drained_mol, .. } => drained_mol.clone(),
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

/// Time a soap operation needs on the bench, from its own inputs. None for
/// other operations. The same value is added to the bench clock.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let s = match op {
        Operation::Blank { of } => return crate::blank::blank_seconds(of),
        Operation::AddToSoapPot { .. } => Ok(crate::metallurgy::SAMPLING_S),
        Operation::CausticizeLye { settings, .. } => {
            causticize::causticize_seconds(settings.stir_s)
        }
        Operation::SaponifyKettle { settings, .. } => kettle::saponify_seconds(settings.hold_s),
        Operation::SaltOutSoap { settings, .. } => kettle::salt_seconds(settings.rest_s),
        Operation::TakeOutSoap { .. } => kettle::take_out_seconds(),
        Operation::DoseSoapSolution { .. } => hardness::dose_seconds(),
        Operation::TitrateLot { method, .. } => analysis::titrate_seconds(*method),
        Operation::ObserveSoap { .. } => view::observe_seconds(),
        _ => return None,
    };
    s.ok()
}

/// FNV-1a of the soap data (change detector for the replay manifest).
pub(crate) fn data_fingerprint() -> String {
    let bytes = [
        soap::params::SOURCE,
        soap::data::COMPOSITION_SOURCE,
        soap::data::CLARK_SOURCE,
        soap::causticize::CAUSTICIZING_EQUILIBRIA,
    ]
    .concat();
    let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("FAT1b-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The standard soap bench: tallow, olive oil, coconut oil, soda ash, slaked
/// lime, salt, water, the two standard hard waters and Clark's soap test
/// [provisional stocks, data/fat/fat.toml], an analytical balance and a
/// burette.
pub fn standard_bench() -> Result<Bench, LabError> {
    let mut bench = Bench::default();
    let stocks = lots::standard_stocks(elements()?).map_err(core)?;
    for (id, lot) in [
        TALLOW,
        OLIVE_OIL,
        COCONUT_OIL,
        SODA_ASH,
        SLAKED_LIME,
        SALT,
        WATER,
        HARD_WATER,
        MAGNESIA_WATER,
        SOAP_TEST,
    ]
    .into_iter()
    .zip(stocks)
    {
        bench.lots.insert(id.into(), lot);
    }
    // Scenario instrument assumptions [provisional]: 0.1 mg balance; the
    // burette of data/fat/fat.toml.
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
    let a = &soap::params::params().map_err(core)?.analysis;
    bench.instruments.insert(
        BURETTE.into(),
        Instrument {
            kind: InstrumentKind::Volume,
            resolution: a.burette_resolution_m3,
            random_half_width: a.burette_half_width_m3,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    Ok(bench)
}

/// A fresh standard soap bench.
pub fn soap_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_soap(standard_bench()?, seed)
}

fn negated(map: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    map.iter().map(|(k, v)| (k.clone(), -v)).collect()
}

/// The bench's instrument reading of `truth` (none without the instrument).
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

fn titration_reading(
    b: &Bench,
    method: Method,
    elements: &ElementTable,
    r: &mut StepResult,
) -> Result<(), LabError> {
    let sample = r
        .measurements
        .iter()
        .rfind(|m| m.vessel == TITRATION && m.instrument == BALANCE)
        .cloned();
    let titre = r
        .measurements
        .iter()
        .rfind(|m| m.vessel == TITRATION && m.instrument == BURETTE)
        .cloned();
    let (Some(sample), Some(titre)) = (sample, titre) else {
        return Ok(());
    };
    let a = &soap::params::params().map_err(core)?.analysis;
    let (instrument, unit, value, scale, v_unc_sq, v_err, cal_ok) = match method {
        Method::Saponification => {
            let Some(blank) = r
                .measurements
                .iter()
                .rfind(|m| m.vessel == BLANK && m.instrument == BURETTE)
                .cloned()
            else {
                return Ok(());
            };
            let value = analysis::saponification_value_from_readings(
                blank.value,
                titre.value,
                sample.value,
                elements,
            )
            .map_err(core)?;
            let scale = a.back_acid_mol_per_m3
                * analysis::koh_mg_per_mol(elements).map_err(core)?
                / (sample.value * 1e3);
            (
                SAPONIFICATION_VALUE,
                Unit::MilligramKohPerGram,
                value,
                scale,
                titre.standard_uncertainty.powi(2) + blank.standard_uncertainty.powi(2),
                titre.maximum_error + blank.maximum_error,
                sample.calibration == Calibration::Calibrated
                    && titre.calibration == Calibration::Calibrated
                    && blank.calibration == Calibration::Calibrated,
            )
        }
        Method::Acid => {
            let value = analysis::acid_value_from_reading(titre.value, sample.value, elements)
                .map_err(core)?;
            let scale = a.acid_value_alkali_mol_per_m3
                * analysis::koh_mg_per_mol(elements).map_err(core)?
                / (sample.value * 1e3);
            (
                ACID_VALUE,
                Unit::MilligramKohPerGram,
                value,
                scale,
                titre.standard_uncertainty.powi(2),
                titre.maximum_error,
                sample.calibration == Calibration::Calibrated
                    && titre.calibration == Calibration::Calibrated,
            )
        }
        Method::FreeAlkali => {
            let value = analysis::free_alkali_from_reading(titre.value, sample.value, elements)
                .map_err(core)?;
            let scale = a.free_alkali_acid_mol_per_m3
                * analysis::naoh_kg_per_mol(elements).map_err(core)?
                / sample.value;
            (
                FREE_ALKALI,
                Unit::Fraction,
                value,
                scale,
                titre.standard_uncertainty.powi(2),
                titre.maximum_error,
                sample.calibration == Calibration::Calibrated
                    && titre.calibration == Calibration::Calibrated,
            )
        }
    };
    let resolution = (scale * titre.resolution).max(f64::MIN_POSITIVE);
    let u_v = scale * v_unc_sq.sqrt();
    let u_m = value.abs() * sample.standard_uncertainty / sample.value;
    let standard_uncertainty = u_v.hypot(u_m).max(resolution / 12.0_f64.sqrt());
    let e_m = value.abs() * sample.maximum_error
        / (sample.value - sample.maximum_error).max(f64::MIN_POSITIVE);
    let maximum_error = (scale * v_err + e_m).max(standard_uncertainty);
    r.measurements.push(Measurement {
        vessel: TITRATION.into(),
        instrument: instrument.into(),
        time_s: b.elapsed_s,
        value,
        unit,
        resolution,
        standard_uncertainty,
        maximum_error,
        calibration: if cal_ok {
            Calibration::Calibrated
        } else {
            Calibration::Uncalibrated
        },
    });
    Ok(())
}

impl Lab {
    /// FAT1b apparatus: the soap lots, pots, kettle, test bottle and
    /// titrations, on the metallurgy bench's lot handling.
    pub fn new_soap(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.metallurgy_mode = true;
        lab.soap_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-7-soap".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        let elements = &lab.chemistry.elements;
        for lot in lab.state.lots.values() {
            lot.validate(elements).map_err(core)?;
        }
        Ok(lab)
    }

    fn soap(&self) -> Result<(), LabError> {
        if self.soap_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_soap for the soap apparatus".into(),
            ))
        }
    }

    fn report_soap(&self, r: &mut StepResult, e: SoapEvaluation) {
        r.warnings.push(Warning::Soap(Box::new(e)));
    }

    fn lot<'a>(&self, b: &'a Bench, id: &str) -> Result<&'a Lot, LabError> {
        b.lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))
    }

    /// Take `mass_kg` from a lot: (taken, rest or None when all is taken).
    fn portion(&self, b: &Bench, from: &str, mass_kg: f64) -> Result<(Lot, Option<Lot>), LabError> {
        let elements = &self.chemistry.elements;
        let source = self.lot(b, from)?;
        let available = source.mass_kg(elements).map_err(core)?;
        if !(mass_kg.is_finite() && mass_kg > 0.0) || mass_kg > available {
            return Err(LabError::Invalid("requested mass exceeds the lot".into()));
        }
        let (taken, rest) = source.split(mass_kg / available).map_err(core)?;
        Ok((taken, (mass_kg < available).then_some(rest)))
    }

    /// 「量る」: `mass_kg` of a lot into a pot, kettle, bottle or flask
    /// (mixed with what is there).
    pub(crate) fn add_to_soap_pot(
        &self,
        b: &mut Bench,
        from: &str,
        pot: &str,
        mass_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.soap()?;
        if from == pot {
            return Err(LabError::Invalid("weigh into another container".into()));
        }
        if !b.lots.contains_key(pot) && b.vessels.contains_key(pot) {
            return Err(LabError::Invalid(format!("container {pot} is not empty")));
        }
        let elements = &self.chemistry.elements;
        let (taken, rest) = self.portion(b, from, mass_kg)?;
        let mut a = Amounts::of(&taken, elements).map_err(core)?;
        if let Some(existing) = b.lots.get(pot) {
            a = Amounts::of(existing, elements).map_err(core)?.plus(&a);
        }
        let mixed = a.lot(soap::MATERIAL_MIX, "soap-bench");
        b.lots.remove(from);
        if let Some(rest) = rest {
            b.lots.insert(from.into(), rest);
        }
        b.lots.insert(pot.into(), mixed);
        r.warnings.push(Warning::IdealDispensing);
        let duration_s = crate::metallurgy::SAMPLING_S;
        self.advance(b, duration_s)?;
        reading(b, mass_kg, Unit::Kilogram, pot, BALANCE, r, rng)?;
        self.report_soap(
            r,
            SoapEvaluation::Weigh {
                mass_kg,
                duration_s,
            },
        );
        Ok(())
    }

    /// 「苛性化する」.
    pub(crate) fn causticize_lye(
        &self,
        b: &mut Bench,
        pot: &str,
        lye: &str,
        mud: &str,
        settings: &CausticizeSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.soap()?;
        if lye == mud || lye == pot || mud == pot {
            return Err(LabError::Invalid("draw off into other containers".into()));
        }
        let elements = &self.chemistry.elements;
        let result =
            causticize::causticize(self.lot(b, pot)?, *settings, elements).map_err(core)?;
        self.take_lot(b, pot)?;
        self.put_lot(b, lye, result.lye.clone())?;
        if let Some(m) = &result.mud {
            self.put_lot(b, mud, m.clone())?;
        }
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = causticize::causticize_seconds(settings.stir_s).map_err(core)?;
        self.report_soap(
            r,
            SoapEvaluation::Causticize {
                settings: *settings,
                result: Box::new(result),
                duration_s,
            },
        );
        self.advance(b, duration_s)
    }

    /// 「けん化する」: the kettle in place.
    pub(crate) fn saponify_kettle(
        &self,
        b: &mut Bench,
        kettle_id: &str,
        settings: &SaponifySettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.soap()?;
        let elements = &self.chemistry.elements;
        let result =
            kettle::saponify(self.lot(b, kettle_id)?, *settings, elements).map_err(core)?;
        let gone = soap::element_mol_of(&result.off_gas_mol, elements).map_err(core)?;
        b.lots.insert(kettle_id.into(), result.product.clone());
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = kettle::saponify_seconds(settings.hold_s).map_err(core)?;
        self.report_soap(
            r,
            SoapEvaluation::Saponify {
                settings: *settings,
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: negated(&gone),
            },
        );
        self.advance(b, duration_s)
    }

    /// 「塩析する」: `salt_kg` of salt from a stock into the kettle, boiled
    /// and rested.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn salt_out_soap(
        &self,
        b: &mut Bench,
        kettle_id: &str,
        salt: &str,
        salt_kg: f64,
        settings: &SaltSettings,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.soap()?;
        if kettle_id == salt {
            return Err(LabError::Invalid("salt from another container".into()));
        }
        let elements = &self.chemistry.elements;
        let (taken, rest) = self.portion(b, salt, salt_kg)?;
        let result =
            kettle::salt_out(self.lot(b, kettle_id)?, &taken, *settings, elements).map_err(core)?;
        let gone = soap::element_mol_of(&result.boil.off_gas_mol, elements).map_err(core)?;
        b.lots.remove(salt);
        if let Some(rest) = rest {
            b.lots.insert(salt.into(), rest);
        }
        b.lots.insert(kettle_id.into(), result.boil.product.clone());
        r.warnings.push(Warning::IdealDispensing);
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        let duration_s = kettle::salt_seconds(settings.rest_s).map_err(core)?;
        self.advance(b, duration_s)?;
        reading(b, salt_kg, Unit::Kilogram, kettle_id, BALANCE, r, rng)?;
        self.report_soap(
            r,
            SoapEvaluation::SaltOut {
                settings: *settings,
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: negated(&gone),
            },
        );
        Ok(())
    }

    /// 「石けんを取り出す」.
    pub(crate) fn take_out_soap(
        &self,
        b: &mut Bench,
        kettle_id: &str,
        soap_id: &str,
        spent_lye: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.soap()?;
        if soap_id == spent_lye || soap_id == kettle_id || spent_lye == kettle_id {
            return Err(LabError::Invalid("take out into other containers".into()));
        }
        let elements = &self.chemistry.elements;
        let result = kettle::take_out(self.lot(b, kettle_id)?, elements).map_err(core)?;
        self.take_lot(b, kettle_id)?;
        self.put_lot(b, soap_id, result.soap.clone())?;
        if let Some(l) = &result.spent_lye {
            self.put_lot(b, spent_lye, l.clone())?;
        }
        let duration_s = kettle::take_out_seconds().map_err(core)?;
        self.report_soap(
            r,
            SoapEvaluation::TakeOut {
                result: Box::new(result),
                duration_s,
            },
        );
        self.advance(b, duration_s)
    }

    /// 「硬水で試す」: one dose of soap solution into the test bottle.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dose_soap_solution(
        &self,
        b: &mut Bench,
        bottle: &str,
        solution: &str,
        mass_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.soap()?;
        if bottle == solution {
            return Err(LabError::Invalid("dose from another container".into()));
        }
        let elements = &self.chemistry.elements;
        let (taken, rest) = self.portion(b, solution, mass_kg)?;
        let result = hardness::dose(self.lot(b, bottle)?, &taken, elements).map_err(core)?;
        b.lots.remove(solution);
        if let Some(rest) = rest {
            b.lots.insert(solution.into(), rest);
        }
        b.lots.insert(bottle.into(), result.bottle.clone());
        r.warnings.push(Warning::IdealDispensing);
        r.observations.push(Observation {
            vessel: bottle.into(),
            kind: ObservationKind::Soap(SoapObservation::Lather {
                lather: result.lather,
                curd: result.curd,
            }),
        });
        let duration_s = hardness::dose_seconds().map_err(core)?;
        self.advance(b, duration_s)?;
        // The burette's reading of the dose [simplification: the solution's
        // density is taken as water's].
        reading(
            b,
            mass_kg / SOLUTION_DENSITY_KG_PER_M3,
            Unit::CubicMetre,
            bottle,
            BURETTE,
            r,
            rng,
        )?;
        self.report_soap(
            r,
            SoapEvaluation::Dose {
                result: Box::new(result),
                duration_s,
            },
        );
        Ok(())
    }

    /// 「滴定する」: `sample_kg` of a lot, used up.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn titrate_lot(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        method: Method,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.soap()?;
        let elements = &self.chemistry.elements;
        let (taken, rest) = self.portion(b, lot, sample_kg)?;
        let result = analysis::titrate(&taken, method, elements).map_err(core)?;
        let mut drained: BTreeMap<String, f64> = taken
            .element_mol(elements)
            .map_err(core)?
            .into_iter()
            .map(|(k, v)| (k, -v))
            .collect();
        for (record, kg) in taken.unresolved_kg() {
            *drained.entry(format!("unresolved:{record}")).or_insert(0.0) -= kg;
        }
        b.lots.remove(lot);
        if let Some(rest) = rest {
            b.lots.insert(lot.into(), rest);
        }
        let duration_s = analysis::titrate_seconds(method).map_err(core)?;
        self.advance(b, duration_s)?;
        // The weighing of the sample, then the burette at the end point (and
        // the blank's, for a saponification value).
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
        if let Some(blank) = result.blank_m3 {
            reading(b, blank, Unit::CubicMetre, BLANK, BURETTE, r, rng)?;
        }
        if result.at_once {
            r.observations.push(Observation {
                vessel: TITRATION.into(),
                kind: ObservationKind::Soap(SoapObservation::TitratedAtOnce { method }),
            });
        } else {
            titration_reading(b, method, elements, r)?;
        }
        self.report_soap(
            r,
            SoapEvaluation::Titrate {
                result,
                duration_s,
                drained_mol: drained,
            },
        );
        Ok(())
    }

    /// NOTE2d: the blank of a soap titration: a flask with no soap taken
    /// through the method. The burette stands at nothing for the acid value
    /// and the free alkali, and at the method's blank for the saponification
    /// value; the worked value is what a sample of this mass would then show.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn blank_soap_titration(
        &self,
        b: &mut Bench,
        sample_kg: f64,
        method: Method,
        seconds: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.soap()?;
        crate::blank::positive(sample_kg)?;
        let elements = &self.chemistry.elements;
        let a = &soap::params::params().map_err(core)?.analysis;
        let koh = analysis::koh_mg_per_mol(elements).map_err(core)?;
        let (instrument, unit, scale) = match method {
            Method::Saponification => (
                SAPONIFICATION_VALUE,
                Unit::MilligramKohPerGram,
                a.back_acid_mol_per_m3 * koh / (sample_kg * 1e3),
            ),
            Method::Acid => (
                ACID_VALUE,
                Unit::MilligramKohPerGram,
                a.acid_value_alkali_mol_per_m3 * koh / (sample_kg * 1e3),
            ),
            Method::FreeAlkali => (
                FREE_ALKALI,
                Unit::Fraction,
                a.free_alkali_acid_mol_per_m3
                    * analysis::naoh_kg_per_mol(elements).map_err(core)?
                    / sample_kg,
            ),
        };
        let saponification = method == Method::Saponification;
        let end = if saponification {
            a.potash_mol_per_m3 * a.potash_m3 / a.back_acid_mol_per_m3
        } else {
            0.0
        };
        self.advance(b, seconds)?;
        reading(b, end, Unit::CubicMetre, TITRATION, BURETTE, r, rng)?;
        if saponification {
            reading(b, end, Unit::CubicMetre, BLANK, BURETTE, r, rng)?;
        }
        let burettes: Vec<Measurement> = r.measurements.clone();
        let Some(titre) = burettes.first() else {
            return Ok(());
        };
        let blank = burettes.get(1);
        let value = scale
            * match blank {
                Some(blank) => blank.value - titre.value,
                None => titre.value,
            };
        let resolution = (scale * titre.resolution).max(f64::MIN_POSITIVE);
        let u = blank.map_or(titre.standard_uncertainty, |m| {
            titre.standard_uncertainty.hypot(m.standard_uncertainty)
        });
        let bound = titre.maximum_error + blank.map_or(0.0, |m| m.maximum_error);
        r.measurements.push(Measurement {
            vessel: TITRATION.into(),
            instrument: instrument.into(),
            time_s: b.elapsed_s,
            value,
            unit,
            resolution,
            standard_uncertainty: (scale * u).max(resolution / 12.0_f64.sqrt()),
            maximum_error: (scale * bound).max(resolution / 12.0_f64.sqrt()),
            calibration: if burettes
                .iter()
                .all(|m| m.calibration == Calibration::Calibrated)
            {
                Calibration::Calibrated
            } else {
                Calibration::Uncalibrated
            },
        });
        Ok(())
    }

    /// 「観察する」.
    pub(crate) fn observe_soap(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.soap()?;
        let seen = view::view(self.lot(b, id)?, &self.chemistry.elements).map_err(core)?;
        r.observations.push(Observation {
            vessel: id.into(),
            kind: ObservationKind::Soap(SoapObservation::Lot(seen)),
        });
        let duration_s = view::observe_seconds().map_err(core)?;
        self.report_soap(r, SoapEvaluation::Observe { duration_s });
        self.advance(b, duration_s)
    }
}

/// Weigh `grams` of a stock into a pot.
pub fn weigh(lab: &mut Lab, from: &str, pot: &str, grams: f64) -> Result<StepResult, LabError> {
    lab.execute(Operation::AddToSoapPot {
        from: from.into(),
        pot: pot.into(),
        mass_kg: grams * 1e-3,
    })
}
