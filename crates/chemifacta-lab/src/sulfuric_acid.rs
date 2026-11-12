//! CH1a / CH1c-1 laboratory: the bell jar ("ガラス鐘の中で燃やす"), the barium
//! chloride / dilute HCl test, the NaOH titration with the player's own
//! calculation, the pilot lead chamber and the nitrous absorber test.
//!
//! All chemistry is `chemifacta_core::sulfuric_acid` and
//! `chemifacta_process::lead_chamber` — the same model the factory uses. The
//! experiments are replayable [`Lab`] operations on finite stocks. True
//! results are kept in the backend `Warning::SulfuricAcid`, which
//! `StepResult::player_view` redacts (AGENTS.md 3.3). This crate holds no
//! display text: observations are codes, sentences live in the catalog.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    mixture::Mixture,
    sulfuric_acid::{
        ATMOSPHERE_PA, BellJarResult, NitrousAbsorberConditions, SulfuricAcidModel,
        aqueous::{PrecipitateTest, SpeciationResult, VISIBLE_PRECIPITATE_MOL},
        bell_jar::WATER_DENSITY_KG_M3,
    },
    thermo::GAS_CONSTANT_J_PER_MOL_K,
};
use chemifacta_process::{ProcessModel, lead_chamber::LeadChamberSettings};
use serde::{Deserialize, Serialize};

pub use chemifacta_core::{
    ammonia_recovery::ContactorDesign,
    sulfuric_acid::{BellJarConditions, BellJarObservation, SulfurSource},
};

use crate::{
    Lab, LabError,
    chemistry::{REFERENCE_K, core_error, finite, from_mixture, nonnegative},
    model::*,
};

/// Bench reagent quantities for the barium test [暫定 scenario settings]:
/// 10 mL of 0.5 mol/L BaCl2, then 10 mL of 2 mol/L HCl.
pub const BARIUM_CHLORIDE_MOL: f64 = 0.005;
pub const DILUTE_HCL_MOL: f64 = 0.02;

// Bench apparatus (opaque IDs; display names are catalog entries).
pub const SULFUR: &str = "sulfuric-sulfur";
pub const NITRE: &str = "sulfuric-nitre";
pub const WATER: &str = "sulfuric-water";
pub const JAR: &str = "sulfuric-bell-jar";
pub const SPOON: &str = "sulfuric-spoon";
pub const DISH: &str = "sulfuric-jar-water";
pub const TUBE: &str = "sulfuric-test-tube";
pub const BARIUM: &str = "sulfuric-barium-chloride";
pub const ACID: &str = "sulfuric-dilute-hcl";
pub const TITRANT: &str = "sulfuric-titrant";
pub const VOLUME_METER: &str = "sulfuric-volume";
pub const PH_METER: &str = "sulfuric-ph";
/// Derived analytical result "硫酸になった割合" from the player's readings.
pub const ANALYSIS: &str = "sulfuric-titration-analysis";

/// Initial finite stocks of a fresh bench [暫定 scenario settings].
pub const SULFUR_STOCK_KG: f64 = 0.02;
pub const NITRE_STOCK_KG: f64 = 0.02;
pub const WATER_STOCK_KG: f64 = 0.5;
pub const BARIUM_STOCK_M3: f64 = 50e-6;
pub const ACID_STOCK_M3: f64 = 50e-6;
pub const TITRANT_MOL_PER_M3: f64 = 100.0;
pub const INITIAL_TITRANT_M3: f64 = 500e-6;
/// Default doses of the precipitate check.
pub const PRECIPITATE_ALIQUOT: f64 = 0.5;
pub const BARIUM_DOSE_M3: f64 = 10e-6;
pub const ACID_DOSE_M3: f64 = 10e-6;
/// Phenolphthalein end point interval (Merck transition range, pH).
pub const ENDPOINT_PH: [f64; 2] = [8.2, 10.0];
/// Conservative method allowance (mol NaOH), not certified accuracy.
pub const ENDPOINT_TOLERANCE_MOL: f64 = 0.00005;

// Pilot plant and test tower readings (instrument IDs).
pub const PILOT_VESSEL: &str = "lead-chamber-pilot";
pub const PILOT_CONVERSION: &str = "lead-chamber-pilot-conversion";
pub const PILOT_ACID_STRENGTH: &str = "lead-chamber-pilot-acid-strength";
pub const PILOT_NITRE: &str = "lead-chamber-pilot-nitre";
pub const PILOT_EXIT_SO2: &str = "lead-chamber-pilot-exit-so2";
pub const PILOT_EXIT_NOX: &str = "lead-chamber-pilot-exit-nox";
/// CH1c-2: the nitrogen oxides entering the pilot's absorber (as NO2,
/// kg/day; the absorber's outlet is the exit gas, `PILOT_EXIT_NOX`), and the
/// recovery the pilot derives from the two readings only, as the absorber
/// test does ("回収塔の入口と出口の窒素酸化物から回収率を求めた").
pub const PILOT_ABSORBER_INLET: &str = "lead-chamber-pilot-absorber-inlet-nox";
pub const PILOT_NOX_RECOVERY: &str = "lead-chamber-pilot-nox-recovery";
pub const ABSORBER_TOWER: &str = "nitrous-test-tower";
pub const ABSORBER_INLET: &str = "nitrous-test-inlet";
pub const ABSORBER_OUTLET: &str = "nitrous-test-outlet";
pub const ABSORBER_RECOVERY: &str = "nitrous-test-recovery";
pub(crate) const NOX_METER: &str = "nitrous-gas-meter";

/// Pilot plant basis [暫定]: 10 kg sulfur per day, one day per run.
pub const PILOT_SULFUR_KG_PER_DAY: f64 = 10.0;
pub const PILOT_SECONDS: f64 = 86_400.0;
/// Absorber test gas [暫定]: 1 mol air with 0.5 % NO and 0.5 % NO2, through
/// 1 kg of 78 % acid; the test takes 10 minutes.
pub const TEST_AIR_MOL: f64 = 1.0;
pub const TEST_NO_MOL: f64 = 0.005;
pub const TEST_NO2_MOL: f64 = 0.005;
pub const TEST_ACID_KG: f64 = 1.0;
pub const TEST_ACID_MASS_FRACTION: f64 = 0.78;
pub const TEST_SECONDS: f64 = 600.0;

static PROCESS_MODEL: OnceLock<Result<ProcessModel, String>> = OnceLock::new();
static FINGERPRINT: OnceLock<String> = OnceLock::new();

/// The shared CH1a process model (holds the sulfuric chemistry). Loaded once.
pub fn process_model() -> Result<&'static ProcessModel, LabError> {
    PROCESS_MODEL
        .get_or_init(|| ProcessModel::lead_chamber().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

pub fn model() -> Result<&'static SulfuricAcidModel, LabError> {
    process_model()?
        .sulfuric
        .as_ref()
        .ok_or_else(|| LabError::Chemistry("lead chamber model".into()))
}

/// FNV-1a of the CH1a data (change detector for the replay manifest).
pub(crate) fn data_fingerprint() -> Result<String, LabError> {
    let model = model()?;
    Ok(FINGERPRINT
        .get_or_init(|| {
            let bytes = format!("{:?}{:?}", model.data, model.thermal);
            let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
            format!("CH1a-sulfuric-data-fnv1a64:{hash:016x}")
        })
        .clone())
}

/// Inputs as on the bench (design: 「硫黄 {量} g」「硝石 {量} g」「鐘の中の水
/// {量} mL」「置いておく時間 {分} 分」「鐘の温度 {温度} ℃」).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BellJarSetup {
    pub sulfur_g: f64,
    pub nitre_g: f64,
    pub water_ml: f64,
    pub minutes: f64,
    pub temperature_c: f64,
}

impl Default for BellJarSetup {
    fn default() -> Self {
        let c = BellJarConditions::default();
        Self {
            sulfur_g: c.sulfur_g,
            nitre_g: c.nitre_g,
            water_ml: c.water_ml,
            minutes: c.minutes,
            temperature_c: c.temperature_k - 273.15,
        }
    }
}

impl BellJarSetup {
    pub fn conditions(&self) -> BellJarConditions {
        BellJarConditions {
            sulfur_g: self.sulfur_g,
            nitre_g: self.nitre_g,
            water_ml: self.water_ml,
            minutes: self.minutes,
            temperature_k: self.temperature_c + 273.15,
            ..BellJarConditions::default()
        }
    }

    /// The replayable laboratory operation (SI units) on the standard bench.
    pub fn operation(&self) -> Operation {
        Operation::BurnInBellJar {
            sulfur_stock: SULFUR.into(),
            nitre_stock: NITRE.into(),
            water_stock: WATER.into(),
            jar: JAR.into(),
            spoon: SPOON.into(),
            dish: DISH.into(),
            sulfur_kg: self.sulfur_g * 1e-3,
            nitre_kg: self.nitre_g * 1e-3,
            water_kg: self.water_ml * 1e-3,
            seconds: self.minutes * 60.0,
            temperature_k: self.temperature_c + 273.15,
        }
    }
}

/// Stable codes for the observations. The sentences shown to the player live
/// in the text catalog (docs/design/phase4-sulfuric-acid.md); this crate holds
/// no display text.
pub fn observation_code(observation: BellJarObservation) -> &'static str {
    match observation {
        BellJarObservation::BlueFlame => "blue_flame",
        BellJarObservation::PungentGasFilled => "pungent_gas_filled",
        BellJarObservation::ReddishBrownGas => "reddish_brown_gas",
        BellJarObservation::LiquidDropsOnGlass => "liquid_drops_on_glass",
        BellJarObservation::WhiteCrystalsOnGlass => "white_crystals_on_glass",
    }
}

fn observation_kind(observation: BellJarObservation) -> ObservationKind {
    match observation {
        BellJarObservation::BlueFlame => ObservationKind::BlueFlame,
        BellJarObservation::PungentGasFilled => ObservationKind::PungentGasFilled,
        BellJarObservation::ReddishBrownGas => ObservationKind::ReddishBrownGas,
        BellJarObservation::LiquidDropsOnGlass => ObservationKind::LiquidDropsOnGlass,
        BellJarObservation::WhiteCrystalsOnGlass => ObservationKind::WhiteCrystalsOnGlass,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrecipitateObservation {
    /// No visible precipitate with barium chloride.
    NoPrecipitate,
    /// The precipitate dissolved in dilute hydrochloric acid.
    Dissolved,
    /// The precipitate stayed after dilute hydrochloric acid.
    Remained,
}

/// Stable codes for the precipitate check; display text is in the catalog.
pub fn precipitate_code(observation: PrecipitateObservation) -> &'static str {
    match observation {
        PrecipitateObservation::NoPrecipitate => "no_precipitate",
        PrecipitateObservation::Dissolved => "dissolved",
        PrecipitateObservation::Remained => "remained",
    }
}

/// One bell-jar run outside the replayable bench (CH1a entry, kept for
/// tools). Player-visible: observations and test outcomes. Truth is backend.
#[derive(Debug, Clone)]
pub struct BellJarRun {
    setup: BellJarSetup,
    result: BellJarResult,
}

impl BellJarRun {
    pub fn setup(&self) -> BellJarSetup {
        self.setup
    }
    pub fn observations(&self) -> &[BellJarObservation] {
        &self.result.observations
    }
    pub fn observation_codes(&self) -> Vec<&'static str> {
        self.result
            .observations
            .iter()
            .map(|o| observation_code(*o))
            .collect()
    }
    fn solution(&self) -> Option<&Mixture> {
        self.result.analysis.as_ref().map(|a| &a.solution)
    }
    /// 「希塩酸を加える」 after barium chloride, with the bench reagents above.
    pub fn barium_chloride_test(
        &self,
        model: &SulfuricAcidModel,
    ) -> Result<PrecipitateObservation, LabError> {
        let Some(solution) = self.solution() else {
            return Ok(PrecipitateObservation::NoPrecipitate);
        };
        let test: PrecipitateTest = model
            .barium_chloride_test(solution, BARIUM_CHLORIDE_MOL, DILUTE_HCL_MOL)
            .map_err(core_error)?;
        Ok(if !test.precipitate_formed {
            PrecipitateObservation::NoPrecipitate
        } else if test.dissolved_in_acid {
            PrecipitateObservation::Dissolved
        } else {
            PrecipitateObservation::Remained
        })
    }
    /// pH of the jar water after adding `naoh_mol` NaOH (the player titrates).
    pub fn titration_ph(&self, model: &SulfuricAcidModel, naoh_mol: f64) -> Result<f64, LabError> {
        let solution = self
            .solution()
            .ok_or_else(|| LabError::Invalid("no water in the jar to titrate".into()))?;
        model.titration_ph(solution, naoh_mol).map_err(core_error)
    }
    /// Backend truth for tests and development tools only (AGENTS.md 3.3).
    pub fn backend_result(&self) -> &BellJarResult {
        &self.result
    }
}

pub fn run_bell_jar(
    model: &SulfuricAcidModel,
    setup: &BellJarSetup,
) -> Result<BellJarRun, LabError> {
    let result = model.bell_jar(&setup.conditions()).map_err(core_error)?;
    Ok(BellJarRun {
        setup: *setup,
        result,
    })
}

/// The player's own calculation (R1 style; no true value is used):
/// acid (mol H2SO4-equivalent) = NaOH at the end point / 2, divided by the
/// sulfur burnt (mol S from the weighed sulfur). Sulfurous acid titrated to
/// the same end point is counted too, as the design note says.
pub fn sulfate_fraction_from_titration(
    naoh_endpoint_mol: f64,
    sulfur_g: f64,
) -> Result<f64, LabError> {
    if !(naoh_endpoint_mol.is_finite() && naoh_endpoint_mol >= 0.0)
        || !(sulfur_g.is_finite() && sulfur_g > 0.0)
    {
        return Err(LabError::Invalid("titration amounts".into()));
    }
    Ok(naoh_endpoint_mol / 2.0 / (sulfur_g * 1e-3 / sulfur_kg_per_mol()?))
}

fn sulfur_kg_per_mol() -> Result<f64, LabError> {
    let elements = chemifacta_core::element::ElementTable::builtin().map_err(core_error)?;
    Ok(chemifacta_core::formula::Formula::parse("S", &elements)
        .map_err(core_error)?
        .molar_mass(&elements)
        .map_err(core_error)?
        .0)
}

/// Pilot operating conditions chosen by the player (design: 「硫黄源」「空気
/// 理論量の {倍率} 倍」「硝石 硫黄 100 に対して {量}」「室の容積 {値} m³」
/// 「室の温度 {温度} ℃」「水蒸気 理論量の {倍率} 倍」, plus the towers).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadChamberPilotConditions {
    pub source: SulfurSource,
    pub air_ratio: f64,
    /// kg NaNO3 per 100 kg sulfur fed.
    pub nitre_per_100_sulfur: f64,
    pub chamber_volume_m3: f64,
    pub chamber_temperature_k: f64,
    pub steam_ratio: f64,
    /// Glover-type tower (脱硝塔) with the CH1a default conditions.
    pub glover: bool,
    /// Nitrous absorber (回収塔) internals; None = no absorber.
    pub absorber: Option<AbsorberDesign>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbsorberDesign {
    pub contactor: ContactorDesign,
    /// Trays (ignored for packing).
    pub stages: u32,
}

impl Default for LeadChamberPilotConditions {
    /// The factory default per kg of sulfur, scaled to the pilot [暫定].
    fn default() -> Self {
        Self {
            source: SulfurSource::Sulfur,
            air_ratio: 2.0,
            nitre_per_100_sulfur: 8.0,
            chamber_volume_m3: 12.0,
            chamber_temperature_k: 323.15,
            steam_ratio: 4.0,
            glover: false,
            absorber: None,
        }
    }
}

impl LeadChamberPilotConditions {
    /// Chamber volume per kg sulfur per day (the scale-free coordinate).
    pub fn chamber_m3_per_kg_sulfur_per_day(&self) -> f64 {
        self.chamber_volume_m3 / PILOT_SULFUR_KG_PER_DAY
    }

    pub fn validate(&self) -> Result<(), LabError> {
        let ok = |x: f64, lo: f64, hi: f64| x.is_finite() && (lo..=hi).contains(&x);
        if !(ok(self.air_ratio, 1.0, 10.0)
            && ok(self.nitre_per_100_sulfur, 0.0, 100.0)
            && ok(self.chamber_volume_m3, 0.01, 1000.0)
            && ok(self.chamber_temperature_k, 273.15, 373.15)
            && ok(self.steam_ratio, 0.0, 20.0))
        {
            return Err(LabError::Invalid(
                "pilot: air 1-10, nitre 0-100, chamber 0.01-1000 m3, 0-100 C, steam 0-20".into(),
            ));
        }
        if let Some(a) = self.absorber {
            let ok = match a.contactor {
                ContactorDesign::Packed { height_m } => ok(height_m, 0.0, 30.0),
                _ => a.stages <= 128,
            };
            if !ok {
                return Err(LabError::Invalid("absorber internals".into()));
            }
        }
        Ok(())
    }

    /// The CH1a process settings at the pilot scale. The same settings type
    /// (and model) as the factory; only the sulfur rate differs.
    pub fn settings(&self, model: &ProcessModel) -> Result<LeadChamberSettings, LabError> {
        self.validate()?;
        let base = if self.glover || self.absorber.is_some() {
            LeadChamberSettings::with_towers(model, self.source)
        } else {
            LeadChamberSettings::default_for(model, self.source)
        }
        .map_err(core_error)?;
        let mut settings = LeadChamberSettings {
            sulfur_kg_per_day: PILOT_SULFUR_KG_PER_DAY,
            nitre_per_100_sulfur: self.nitre_per_100_sulfur,
            ..base
        };
        settings.roaster.air_ratio = self.air_ratio;
        settings.chamber.volume_m3 = self.chamber_volume_m3;
        settings.chamber.temperature_k = self.chamber_temperature_k;
        settings.chamber.steam_ratio = self.steam_ratio;
        if !self.glover {
            settings.glover = None;
            settings.glover_feed_fraction = 1.0;
        }
        settings.absorber = self.absorber.map(|a| NitrousAbsorberConditions {
            contactor: a.contactor,
            stages: a.stages,
            temperature_k: REFERENCE_K,
        });
        Ok(settings)
    }
}

/// Absorber test tower settings (R2 internals vocabulary).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitrousTestConditions {
    pub contactor: ContactorDesign,
    pub stages: u32,
    pub temperature_k: f64,
    /// Control: the same air without nitrogen oxides.
    pub blank: bool,
}

impl Default for NitrousTestConditions {
    fn default() -> Self {
        Self {
            contactor: ContactorDesign::Packed { height_m: 2.0 },
            stages: 0,
            temperature_k: REFERENCE_K,
            blank: false,
        }
    }
}

/// Backend truth of one CH1c-1 operation (never shown before measurement).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SulfuricEvaluation {
    BellJar {
        conditions: BellJarConditions,
        sulfur_burnt_mol: f64,
        sulfur_to_sulfate_mol: f64,
        sulfur_iv_left_mol: f64,
        max_no2_mol_per_m3: f64,
        heat_released_j: f64,
        /// Elements taken up by the bench from the jar air (mol, signed).
        atmosphere_exchange_mol: BTreeMap<String, f64>,
        warnings: Vec<String>,
    },
    Precipitate {
        barium_sulfate_before_mol: f64,
        barium_sulfite_before_mol: f64,
        barium_sulfate_after_mol: f64,
        barium_sulfite_after_mol: f64,
    },
    Pilot {
        conditions: LeadChamberPilotConditions,
        sulfur_to_acid_fraction: f64,
        product_acid_mass_fraction: f64,
        nitre_per_100_sulfur: f64,
        exit_so2_kg_per_day: f64,
        exit_nox_as_no2_kg_per_day: f64,
        nox_recovery_fraction: Option<f64>,
        water_short: bool,
        sulfur_feed_kg_per_day: f64,
        nitre_kg_per_day: f64,
        nitre_pot_acid_kg_per_day: f64,
        steam_water_kg_per_day: f64,
        product_solution_kg_per_day: f64,
        warnings: Vec<String>,
    },
    Absorber {
        conditions: NitrousTestConditions,
        recovery_fraction: f64,
        acid_too_weak: bool,
        capacity_limited: bool,
        warnings: Vec<String>,
    },
}

impl SulfuricEvaluation {
    pub(crate) fn atmosphere_exchange(&self) -> Option<&BTreeMap<String, f64>> {
        match self {
            Self::BellJar {
                atmosphere_exchange_mol,
                ..
            } => Some(atmosphere_exchange_mol),
            _ => None,
        }
    }
}

fn amount(formula: &str, phase: Phase, mol: f64) -> ChemicalAmount {
    ChemicalAmount {
        formula: formula.into(),
        phase,
        mol,
    }
}

fn instrument(kind: InstrumentKind, resolution: f64, random_half_width: f64) -> Instrument {
    Instrument {
        kind,
        resolution,
        random_half_width,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    }
}

/// Known-preparation bench with finite stocks. Initialization performs no
/// reaction or measurement; the dish, spoon, jar and tube start empty.
pub fn sulfuric_lab(seed: u64) -> Result<Lab, LabError> {
    let mut bench = Bench::default();
    let mut vessel = |id: &str, kind, capacity_m3: f64, inventory| {
        let mut spec = VesselSpec::beaker(capacity_m3);
        spec.kind = kind;
        spec.maximum_temperature_k = 373.15;
        let mut v = Vessel::empty(spec);
        v.inventory = inventory;
        v.bath_k = Some(REFERENCE_K);
        bench.vessels.insert(id.into(), v);
    };
    let water = |kg: f64| amount("H2O", Phase::Liquid, kg / crate::chemistry::WATER_MOLAR_KG);
    let sulfur_mol = SULFUR_STOCK_KG / sulfur_kg_per_mol()?;
    let nitre_mol = NITRE_STOCK_KG
        / model()?
            .molar_mass_kg(&model()?.species.nitre)
            .map_err(core_error)?;
    vessel(
        SULFUR,
        VesselKind::ReagentBottle,
        0.0001,
        vec![amount("S", Phase::Solid, sulfur_mol)],
    );
    vessel(
        NITRE,
        VesselKind::ReagentBottle,
        0.0001,
        vec![amount("NaNO3", Phase::Solid, nitre_mol)],
    );
    vessel(
        WATER,
        VesselKind::ReagentBottle,
        0.0006,
        vec![water(WATER_STOCK_KG)],
    );
    vessel(JAR, VesselKind::Flask, 0.005, Vec::new());
    vessel(SPOON, VesselKind::EvaporatingDish, 0.0001, Vec::new());
    vessel(DISH, VesselKind::Beaker, 0.0005, Vec::new());
    vessel(TUBE, VesselKind::TestTube, 0.0001, Vec::new());
    vessel(
        BARIUM,
        VesselKind::ReagentBottle,
        0.0001,
        vec![
            water(BARIUM_STOCK_M3 * 1000.0),
            amount("Ba^2+", Phase::Aqueous, BARIUM_STOCK_M3 * 500.0),
            amount("Cl-", Phase::Aqueous, BARIUM_STOCK_M3 * 1000.0),
        ],
    );
    vessel(
        ACID,
        VesselKind::ReagentBottle,
        0.0001,
        vec![
            water(ACID_STOCK_M3 * 1000.0),
            amount("H+", Phase::Aqueous, ACID_STOCK_M3 * 2000.0),
            amount("Cl-", Phase::Aqueous, ACID_STOCK_M3 * 2000.0),
        ],
    );
    vessel(
        TITRANT,
        VesselKind::GraduatedCylinder,
        0.0006,
        vec![
            water(INITIAL_TITRANT_M3 * 1000.0),
            amount(
                "Na+",
                Phase::Aqueous,
                INITIAL_TITRANT_M3 * TITRANT_MOL_PER_M3,
            ),
            amount(
                "OH-",
                Phase::Aqueous,
                INITIAL_TITRANT_M3 * TITRANT_MOL_PER_M3,
            ),
        ],
    );
    bench.instruments.insert(
        VOLUME_METER.into(),
        instrument(InstrumentKind::Volume, 1e-8, 0.0),
    );
    bench.instruments.insert(
        PH_METER.into(),
        instrument(InstrumentKind::PhMeter, 0.01, 0.0),
    );
    Lab::new_sulfuric(bench, seed)
}

/// Pilot plant and test tower: the instruments only (the plant's materials
/// are flows, accounted by the process model and reported as used amounts).
pub fn sulfuric_plant_lab(seed: u64) -> Result<Lab, LabError> {
    let mut bench = Bench::default();
    // Scenario instrument assumptions [暫定], not certified analytical specs.
    for (id, kind, resolution, random) in [
        (PILOT_CONVERSION, InstrumentKind::Volume, 0.001, 0.001),
        (PILOT_ACID_STRENGTH, InstrumentKind::Volume, 0.001, 0.002),
        (PILOT_NITRE, InstrumentKind::Balance, 0.0001, 0.0),
        (PILOT_EXIT_SO2, InstrumentKind::Volume, 0.001, 0.002),
        (PILOT_EXIT_NOX, InstrumentKind::Volume, 0.001, 0.002),
        (NOX_METER, InstrumentKind::Volume, 1e-5, 1e-5),
        // CH1c-2 [暫定]: the same flow meter as the exit gas, at the
        // absorber's inlet. Records made before it have no such meter and
        // replay without the reading.
        (PILOT_ABSORBER_INLET, InstrumentKind::Volume, 0.001, 0.002),
    ] {
        bench
            .instruments
            .insert(id.into(), instrument(kind, resolution, random));
    }
    Lab::new_sulfuric(bench, seed)
}

/// 「ガラス鐘の中で燃やす」 on the standard bench.
pub fn burn(lab: &mut Lab, setup: &BellJarSetup) -> Result<StepResult, LabError> {
    lab.execute(setup.operation())
}

/// Precipitate check on half of the jar water (barium chloride, then dilute
/// hydrochloric acid).
pub fn test_precipitate(lab: &mut Lab) -> Result<StepResult, LabError> {
    lab.execute(Operation::TestSulfatePrecipitate {
        from: DISH.into(),
        tube: TUBE.into(),
        barium: BARIUM.into(),
        acid: ACID.into(),
        aliquot_fraction: PRECIPITATE_ALIQUOT,
        barium_m3: BARIUM_DOSE_M3,
        acid_m3: ACID_DOSE_M3,
    })
}

/// Ordinary dosing, indicator, pH and burette readings; the player selects
/// doses. The same general operations as the R1 titration.
pub fn titrate(lab: &mut Lab, dose_m3: f64) -> Result<StepResult, LabError> {
    if !dose_m3.is_finite() || dose_m3 <= 0.0 {
        return Err(LabError::Invalid("positive titration dose required".into()));
    }
    let available = lab
        .chemistry
        .volume(&lab.vessel(lab.state(), TITRANT)?.inventory)?;
    if dose_m3 > available {
        return Err(LabError::Invalid("titrant stock exhausted".into()));
    }
    let saved = lab.record();
    let run = |lab: &mut Lab| {
        if !lab.steps.iter().any(|s| {
            s.result
                .measurements
                .iter()
                .any(|m| m.vessel == TITRANT && m.unit == Unit::CubicMetre)
        }) {
            lab.execute(Operation::Measure {
                vessel: TITRANT.into(),
                instrument: VOLUME_METER.into(),
                tare_kg: 0.0,
            })?;
        }
        lab.execute(Operation::Transfer {
            from: TITRANT.into(),
            to: DISH.into(),
            fraction: dose_m3 / available,
            selection: Selection::Liquid,
        })?;
        lab.execute(Operation::Indicate {
            vessel: DISH.into(),
            indicator: Indicator::Phenolphthalein,
        })?;
        lab.execute(Operation::Measure {
            vessel: DISH.into(),
            instrument: PH_METER.into(),
            tare_kg: 0.0,
        })?;
        lab.execute(Operation::Measure {
            vessel: TITRANT.into(),
            instrument: VOLUME_METER.into(),
            tare_kg: 0.0,
        })
    };
    match run(lab) {
        Ok(r) => Ok(r),
        Err(e) => {
            *lab = Lab::replay(&saved)?;
            Err(e)
        }
    }
}

/// 「硫酸になった割合を計算する」 from the entered end point and the weighed
/// sulfur (for a blank, the sulfur of the experiment it controls).
pub fn calculate_fraction(
    lab: &mut Lab,
    endpoint_volume_m3: f64,
    sulfur_basis_g: f64,
) -> Result<StepResult, LabError> {
    lab.execute(Operation::CalculateSulfateFraction {
        dish: DISH.into(),
        titrant: TITRANT.into(),
        titrant_mol_per_m3: TITRANT_MOL_PER_M3,
        sulfur_basis_kg: sulfur_basis_g * 1e-3,
        endpoint_tolerance_mol: ENDPOINT_TOLERANCE_MOL,
        endpoint_volume_m3,
    })
}

/// One pilot day on a fresh plant record.
pub fn run_pilot(
    conditions: &LeadChamberPilotConditions,
    seed: u64,
) -> Result<ExperimentRecord, LabError> {
    let mut lab = sulfuric_plant_lab(seed)?;
    lab.execute(Operation::RunLeadChamberPilot {
        conditions: *conditions,
    })?;
    Ok(lab.record())
}

/// One absorber test on a fresh plant record.
pub fn run_absorber_test(
    conditions: &NitrousTestConditions,
    seed: u64,
) -> Result<ExperimentRecord, LabError> {
    let mut lab = sulfuric_plant_lab(seed)?;
    lab.execute(Operation::TestNitrousAbsorber {
        conditions: *conditions,
    })?;
    Ok(lab.record())
}

/// Remaining finite stocks on a bench, as reagent formula -> mol (S, NaNO3,
/// H2O, BaCl2, HCl, NaOH). The difference before/after an operation is
/// "the reagents used by this operation" for the economy (CH1b).
pub fn stock_mol(bench: &Bench) -> Result<BTreeMap<String, f64>, LabError> {
    let chemistry = crate::chemistry::Chemistry::builtin()?;
    let mut result = BTreeMap::new();
    for (vessel, formula, species, phase) in [
        (SULFUR, "S", "S", Phase::Solid),
        (NITRE, "NaNO3", "NaNO3", Phase::Solid),
        (WATER, "H2O", "H2O", Phase::Liquid),
        (BARIUM, "BaCl2", "Ba^2+", Phase::Aqueous),
        (ACID, "HCl", "Cl-", Phase::Aqueous),
        (TITRANT, "NaOH", "Na+", Phase::Aqueous),
    ] {
        if let Some(v) = bench.vessels.get(vessel) {
            let mix = chemistry.mixture(&v.inventory)?;
            result.insert(
                formula.to_owned(),
                mix.amount(&chemistry.species(species, phase)?).0,
            );
        }
    }
    Ok(result)
}

/// The recorded bell-jar operation of a laboratory record, if any.
pub fn recorded_burn(record: &ExperimentRecord) -> Option<&Operation> {
    record
        .steps
        .iter()
        .map(|s| &s.operation)
        .find(|op| matches!(op, Operation::BurnInBellJar { .. }))
}

impl Lab {
    pub(crate) fn sulfuric_model(&self) -> Result<&'static SulfuricAcidModel, LabError> {
        if !self.sulfuric_mode {
            return Err(LabError::Invalid(
                "use Lab::new_sulfuric for the CH1c-1 apparatus".into(),
            ));
        }
        model()
    }

    fn withdraw(
        &self,
        b: &mut Bench,
        id: &str,
        formula: &str,
        phase: Phase,
        mol: f64,
    ) -> Result<(), LabError> {
        nonnegative(mol, "reagent amount")?;
        if mol == 0.0 {
            return Ok(());
        }
        let mut v = self.vessel(b, id)?.clone();
        let mut mix = self.chemistry.mixture(&v.inventory)?;
        let species = self.chemistry.species(formula, phase)?;
        let available = mix.amount(&species).0;
        if mol > available * (1.0 + 1e-12) {
            return Err(LabError::Invalid(format!("finite stock {id} insufficient")));
        }
        mix.set_amount(
            species,
            chemifacta_core::units::AmountOfSubstance((available - mol).max(0.0)),
        )
        .map_err(core_error)?;
        v.inventory = from_mixture(&mix);
        v.equilibrium_ph = None;
        b.vessels.insert(id.into(), v);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn burn_in_bell_jar(
        &self,
        b: &mut Bench,
        stocks: [&str; 3],
        jar: &str,
        spoon: &str,
        dish: &str,
        conditions: BellJarConditions,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        let model = self.sulfuric_model()?;
        let ids = [stocks[0], stocks[1], stocks[2], jar, spoon, dish];
        if ids.iter().collect::<std::collections::BTreeSet<_>>().len() != ids.len() {
            return Err(LabError::Invalid("bell jar apparatus must differ".into()));
        }
        for id in [jar, spoon, dish] {
            if !self.vessel(b, id)?.inventory.is_empty() {
                return Err(LabError::Invalid(
                    "the jar, spoon and dish must be clean before burning".into(),
                ));
            }
        }
        let before_h = self.chemistry.bench_enthalpy(b)?;
        let result = model.bell_jar(&conditions).map_err(core_error)?;
        let sp = &model.species;
        let sulfur =
            conditions.sulfur_g * 1e-3 / model.molar_mass_kg(&sp.sulfur).map_err(core_error)?;
        let nitre =
            conditions.nitre_g * 1e-3 / model.molar_mass_kg(&sp.nitre).map_err(core_error)?;
        let water_m3 = conditions.water_ml * 1e-6;
        let water = water_m3 * WATER_DENSITY_KG_M3 / model.water_molar_kg();
        self.withdraw(b, stocks[0], "S", Phase::Solid, sulfur)?;
        self.withdraw(b, stocks[1], "NaNO3", Phase::Solid, nitre)?;
        self.withdraw(b, stocks[2], "H2O", Phase::Liquid, water)?;
        // Jar air at the jar temperature and 1 atm (as in the core model):
        // the bench exchanges elements with it; the gas left in the jar goes
        // back to the room when the jar is lifted.
        let gas_m3 = conditions.jar_volume_l * 1e-3 - water_m3;
        let air_mol =
            ATMOSPHERE_PA * gas_m3 / (GAS_CONSTANT_J_PER_MOL_K * conditions.temperature_k);
        let x = model.data.estimates.air_oxygen_mole_fraction;
        let mut exchange = BTreeMap::new();
        let elements = |m: &Mixture| m.element_amounts().map_err(core_error);
        for (element, n) in [
            ("O".to_owned(), 2.0 * air_mol * x),
            ("N".to_owned(), 2.0 * air_mol * (1.0 - x)),
        ] {
            *exchange.entry(element).or_insert(0.0) += n;
        }
        for (element, n) in elements(&result.gas)? {
            *exchange.entry(element).or_insert(0.0) -= n.0;
        }
        let place =
            |b: &mut Bench, id: &str, m: &Mixture, ph: Option<f64>| -> Result<(), LabError> {
                let mut v = self.vessel(b, id)?.clone();
                v.inventory = self.chemistry.normalize(&from_mixture(m))?;
                v.equilibrium_ph = ph.filter(|_| v.temperature_k == REFERENCE_K);
                v.mixed = false;
                b.vessels.insert(id.into(), v);
                Ok(())
            };
        place(b, spoon, &result.spoon_residue, None)?;
        place(b, jar, &result.deposit, None)?;
        if let Some(analysis) = &result.analysis {
            place(b, dish, &analysis.solution, Some(analysis.ph))?;
            r.warnings.push(Warning::IdealActivity);
            if analysis.ionic_strength_mol_kg > 0.1 {
                r.warnings.push(Warning::ConcentratedSolutionExtrapolation);
            }
        }
        b.elapsed_s += finite(conditions.minutes * 60.0, "bell jar time")?;
        r.heat.bath_j += self.chemistry.bench_enthalpy(b)? - before_h;
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        for observation in &result.observations {
            r.observations.push(Observation {
                vessel: jar.into(),
                kind: observation_kind(*observation),
            });
        }
        r.warnings.push(Warning::SulfuricAcid(Box::new(
            SulfuricEvaluation::BellJar {
                conditions,
                sulfur_burnt_mol: result.sulfur_burnt_mol,
                sulfur_to_sulfate_mol: result.sulfur_to_sulfate_mol,
                sulfur_iv_left_mol: result.sulfur_iv_left_mol,
                max_no2_mol_per_m3: result.max_no2_mol_per_m3,
                heat_released_j: result.heat_released_j,
                atmosphere_exchange_mol: exchange,
                warnings: result.warnings,
            },
        )));
        Ok(())
    }

    /// Speciation of one vessel with the CH1a aqueous model (298.15 K only).
    /// Observations of solids are added only when `observe` is set.
    pub(crate) fn sulfuric_equilibrium(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
        observe: bool,
    ) -> Result<Option<SpeciationResult>, LabError> {
        let model = self.sulfuric_model()?;
        let mut v = self.vessel(b, id)?.clone();
        v.equilibrium_ph = None;
        if self.chemistry.water_mol(&v.inventory)? == 0.0 {
            if v.inventory.iter().any(|a| a.phase == Phase::Aqueous) {
                r.warnings.push(Warning::DryResidueSpeciationUnavailable);
            }
            b.vessels.insert(id.into(), v);
            return Ok(None);
        }
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        if v.temperature_k != REFERENCE_K {
            r.warnings.push(Warning::EquilibriumOutsideRange {
                vessel: id.into(),
                temperature_k: v.temperature_k,
            });
            b.vessels.insert(id.into(), v);
            return Ok(None);
        }
        let mixture = self.chemistry.mixture(&v.inventory)?;
        let result = match model.speciate(&mixture, 0.0) {
            Ok(result) => result,
            Err(error) => {
                r.warnings.push(Warning::EquilibriumUnavailable {
                    vessel: id.into(),
                    reason: error.to_string(),
                });
                b.vessels.insert(id.into(), v);
                return Ok(None);
            }
        };
        r.warnings.push(Warning::IdealActivity);
        if result.ionic_strength_mol_kg > 0.1 {
            r.warnings.push(Warning::ConcentratedSolutionExtrapolation);
        }
        let before_solid = self.solid_info(&v.inventory)?;
        v.inventory = from_mixture(&result.solution);
        let after_solid = self.solid_info(&v.inventory)?;
        if observe {
            if after_solid.0 - before_solid.0 > 1e-8 {
                r.observations.push(Observation {
                    vessel: id.into(),
                    kind: ObservationKind::PrecipitateAppeared {
                        color: after_solid.1,
                    },
                });
            } else if before_solid.0 > 1e-8 && after_solid.0 <= 1e-8 {
                r.observations.push(Observation {
                    vessel: id.into(),
                    kind: ObservationKind::SolidDisappeared,
                });
            }
        }
        v.equilibrium_ph = Some(result.ph);
        b.vessels.insert(id.into(), v);
        Ok(Some(result))
    }

    fn barium_solids(&self, b: &Bench, id: &str) -> Result<(f64, f64), LabError> {
        let mix = self.chemistry.mixture(&self.vessel(b, id)?.inventory)?;
        Ok((
            mix.amount(&self.chemistry.species("BaSO4", Phase::Solid)?)
                .0,
            mix.amount(&self.chemistry.species("BaSO3", Phase::Solid)?)
                .0,
        ))
    }

    fn dose(
        &self,
        b: &mut Bench,
        from: &str,
        to: &str,
        volume_m3: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        if !(volume_m3.is_finite() && volume_m3 > 0.0) {
            return Err(LabError::Invalid("positive reagent dose required".into()));
        }
        let available = self.chemistry.volume(&self.vessel(b, from)?.inventory)?;
        if volume_m3 > available {
            return Err(LabError::Invalid(format!(
                "finite stock {from} insufficient"
            )));
        }
        self.transfer(b, from, to, volume_m3 / available, Selection::Liquid, r)?;
        self.sulfuric_equilibrium(b, from, r, false)?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn test_sulfate_precipitate(
        &self,
        b: &mut Bench,
        from: &str,
        tube: &str,
        barium: &str,
        acid: &str,
        aliquot_fraction: f64,
        barium_m3: f64,
        acid_m3: f64,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.sulfuric_model()?;
        let ids = [from, tube, barium, acid];
        if ids.iter().collect::<std::collections::BTreeSet<_>>().len() != ids.len() {
            return Err(LabError::Invalid(
                "precipitate apparatus must differ".into(),
            ));
        }
        if !(aliquot_fraction.is_finite() && aliquot_fraction > 0.0 && aliquot_fraction <= 1.0) {
            return Err(LabError::Invalid(
                "aliquot fraction must be in (0, 1]".into(),
            ));
        }
        if !self.vessel(b, tube)?.inventory.is_empty() {
            return Err(LabError::Invalid("the test tube must be clean".into()));
        }
        if self.chemistry.water_mol(&self.vessel(b, from)?.inventory)? == 0.0 {
            return Err(LabError::Invalid("no water to test".into()));
        }
        self.transfer(b, from, tube, aliquot_fraction, Selection::Liquid, r)?;
        self.sulfuric_equilibrium(b, from, r, false)?;
        self.dose(b, barium, tube, barium_m3, r)?;
        self.sulfuric_equilibrium(b, tube, r, false)?;
        let (sulfate_before, sulfite_before) = self.barium_solids(b, tube)?;
        let formed = sulfate_before + sulfite_before >= VISIBLE_PRECIPITATE_MOL;
        r.observations.push(Observation {
            vessel: tube.into(),
            kind: if formed {
                ObservationKind::PrecipitateAppeared {
                    color: Color::White,
                }
            } else {
                ObservationKind::NoVisibleChange
            },
        });
        self.dose(b, acid, tube, acid_m3, r)?;
        self.sulfuric_equilibrium(b, tube, r, false)?;
        let (sulfate_after, sulfite_after) = self.barium_solids(b, tube)?;
        if formed {
            r.observations.push(Observation {
                vessel: tube.into(),
                kind: if sulfate_after + sulfite_after < VISIBLE_PRECIPITATE_MOL {
                    ObservationKind::PrecipitateDissolvedInAcid
                } else {
                    ObservationKind::PrecipitateRemainedInAcid
                },
            });
        }
        r.warnings.push(Warning::SulfuricAcid(Box::new(
            SulfuricEvaluation::Precipitate {
                barium_sulfate_before_mol: sulfate_before,
                barium_sulfite_before_mol: sulfite_before,
                barium_sulfate_after_mol: sulfate_after,
                barium_sulfite_after_mol: sulfite_after,
            },
        )));
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn calculate_sulfate_fraction(
        &self,
        b: &Bench,
        dish: &str,
        titrant: &str,
        titrant_mol_per_m3: f64,
        sulfur_basis_kg: f64,
        endpoint_tolerance_mol: f64,
        endpoint_volume_m3: f64,
    ) -> Result<Measurement, LabError> {
        self.sulfuric_model()?;
        if nonnegative(titrant_mol_per_m3, "standard titrant concentration")? == 0.0
            || nonnegative(sulfur_basis_kg, "weighed sulfur")? == 0.0
        {
            return Err(LabError::Invalid(
                "titrant concentration and weighed sulfur must be positive".into(),
            ));
        }
        nonnegative(endpoint_tolerance_mol, "endpoint allowance")?;
        nonnegative(endpoint_volume_m3, "entered endpoint volume")?;
        // The weighed sulfur and the aliquots taken are the recorded,
        // player-known operations; nothing is read from the inventory.
        let mut remaining = 1.0;
        let mut burnt = None;
        for step in &self.steps {
            match &step.operation {
                Operation::BurnInBellJar {
                    dish: d, sulfur_kg, ..
                } if d == dish => burnt = Some(*sulfur_kg),
                Operation::TestSulfatePrecipitate {
                    from,
                    aliquot_fraction,
                    ..
                } if from == dish => remaining *= 1.0 - aliquot_fraction,
                Operation::Transfer { from, .. } | Operation::WeighAdd { from, .. }
                    if from == dish =>
                {
                    return Err(LabError::Invalid(
                        "an untracked portion of the jar water was removed".into(),
                    ));
                }
                _ => {}
            }
        }
        let burnt = burnt.ok_or_else(|| LabError::Invalid("burn in the bell jar first".into()))?;
        if burnt > 0.0 && burnt != sulfur_basis_kg {
            return Err(LabError::Invalid(
                "the basis must be the sulfur weighed for this jar".into(),
            ));
        }
        if remaining <= 0.0 {
            return Err(LabError::Invalid("no jar water left to titrate".into()));
        }
        let readings: Vec<_> = self
            .steps
            .iter()
            .flat_map(|s| &s.result.measurements)
            .filter(|m| m.vessel == titrant && m.unit == Unit::CubicMetre)
            .collect();
        let (first, last) = readings
            .first()
            .zip(readings.last())
            .filter(|_| readings.len() >= 2)
            .ok_or_else(|| LabError::Invalid("two actual burette readings required".into()))?;
        let (ph_step, ph) = self
            .steps
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, s)| {
                s.result
                    .measurements
                    .iter()
                    .find(|m| m.vessel == dish && m.unit == Unit::Ph)
                    .map(|m| (index, m))
            })
            .ok_or_else(|| LabError::Invalid("measured endpoint pH required".into()))?;
        if self.steps[ph_step + 1..].iter().any(|s| {
            !matches!(
                s.operation,
                Operation::Measure { .. }
                    | Operation::Indicate { .. }
                    | Operation::Observe { .. }
                    | Operation::CalculateSulfateFraction { .. }
            )
        }) {
            return Err(LabError::Invalid(
                "physical operation after endpoint reading; measure pH again".into(),
            ));
        }
        if !(ENDPOINT_PH[0]..=ENDPOINT_PH[1]).contains(&ph.value) {
            return Err(LabError::Invalid(
                "observed titration is outside the phenolphthalein end point".into(),
            ));
        }
        if self.vessel(b, dish)?.equilibrium_ph.is_none() {
            return Err(LabError::Invalid("endpoint measurement is stale".into()));
        }
        let volume_bound = first.maximum_error + last.maximum_error;
        if ((first.value - last.value) - endpoint_volume_m3).abs() > volume_bound + 1e-12 {
            return Err(LabError::Invalid(
                "entered endpoint disagrees with actual burette readings".into(),
            ));
        }
        let sulfur_mol = sulfur_basis_kg / sulfur_kg_per_mol()?;
        // Diprotic acid equivalents in the whole jar water per mol sulfur.
        let scale = titrant_mol_per_m3 / 2.0 / remaining / sulfur_mol;
        let value = endpoint_volume_m3 * scale;
        let standard_uncertainty =
            first.standard_uncertainty.hypot(last.standard_uncertainty) * scale;
        let maximum_error =
            volume_bound * scale + endpoint_tolerance_mol / 2.0 / remaining / sulfur_mol;
        if ![scale, value, standard_uncertainty, maximum_error]
            .into_iter()
            .all(f64::is_finite)
            || maximum_error < standard_uncertainty
            || value > 1.0 + maximum_error
        {
            return Err(LabError::Invalid(
                "analytical fraction outside the physical interval".into(),
            ));
        }
        Ok(Measurement {
            vessel: dish.into(),
            instrument: ANALYSIS.into(),
            time_s: b.elapsed_s,
            value,
            unit: Unit::Fraction,
            resolution: first.resolution.max(last.resolution) * scale,
            standard_uncertainty,
            maximum_error,
            calibration: if [*first, *last, ph]
                .into_iter()
                .all(|m| m.calibration == Calibration::Calibrated)
            {
                Calibration::Calibrated
            } else {
                Calibration::Uncalibrated
            },
        })
    }

    pub(crate) fn run_lead_chamber_pilot(
        &self,
        b: &mut Bench,
        conditions: &LeadChamberPilotConditions,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.sulfuric_model()?;
        let model = process_model()?;
        let settings = conditions.settings(model)?;
        let (_, state, m) = settings.solve(model).map_err(core_error)?;
        let readings = [
            (PILOT_CONVERSION, m.sulfur_to_acid_fraction, Unit::Fraction),
            (
                PILOT_ACID_STRENGTH,
                m.product_acid_mass_fraction,
                Unit::Fraction,
            ),
            (PILOT_NITRE, m.nitre_per_100_sulfur / 100.0, Unit::Fraction),
            (PILOT_EXIT_SO2, m.exit_so2_kg_per_day, Unit::KilogramPerDay),
            (
                PILOT_EXIT_NOX,
                m.exit_nox_as_no2_kg_per_day,
                Unit::KilogramPerDay,
            ),
        ];
        b.elapsed_s += PILOT_SECONDS;
        for (id, truth, unit) in readings {
            let meter = b
                .instruments
                .get(id)
                .ok_or_else(|| LabError::MissingEquipment(id.into()))?;
            r.measurements.push(crate::instruments::measure(
                truth,
                unit,
                PILOT_VESSEL,
                id,
                b.elapsed_s,
                meter,
                rng,
            )?);
        }
        // CH1c-2: with an absorber and its inlet meter, the recovery from the
        // inlet and outlet (exit) readings only, with the bounds of their
        // reading intervals (the absorber test's rule; flows, so no carrier
        // assumption is needed).
        if conditions.absorber.is_some()
            && let Some(meter) = b.instruments.get(PILOT_ABSORBER_INLET)
        {
            let gas = state
                .streams
                .get("chamber-gas")
                .ok_or_else(|| LabError::Invalid("pilot absorber inlet".into()))?;
            let mol = |f: &str| -> Result<f64, LabError> {
                Ok(gas
                    .rates
                    .amount(
                        &model
                            .species(f, chemifacta_core::species::Phase::Gas)
                            .map_err(core_error)?,
                    )
                    .0)
            };
            let truth = (mol("NO")? + mol("NO2")?)
                * model.molar_mass("NO2").map_err(core_error)?
                * PILOT_SECONDS;
            let inlet = crate::instruments::measure(
                truth,
                Unit::KilogramPerDay,
                PILOT_VESSEL,
                PILOT_ABSORBER_INLET,
                b.elapsed_s,
                meter,
                rng,
            )?;
            r.measurements.push(inlet.clone());
            let outlet = r
                .measurements
                .iter()
                .find(|x| x.instrument == PILOT_EXIT_NOX)
                .cloned()
                .ok_or_else(|| LabError::MissingEquipment(PILOT_EXIT_NOX.into()))?;
            if inlet.value > inlet.maximum_error {
                let recovery = |n_in: f64, n_out: f64| 1.0 - n_out.max(0.0) / n_in;
                let value = recovery(inlet.value, outlet.value);
                let low = recovery(
                    inlet.value - inlet.maximum_error,
                    outlet.value + outlet.maximum_error,
                );
                let high = recovery(
                    inlet.value + inlet.maximum_error,
                    outlet.value - outlet.maximum_error,
                );
                let bound = (value - low).abs().max((high - value).abs()).max(1e-8);
                r.measurements.push(crate::test_tower::derived_measurement(
                    PILOT_VESSEL,
                    PILOT_NOX_RECOVERY,
                    b.elapsed_s,
                    value,
                    Unit::Fraction,
                    bound,
                    if inlet.calibration == Calibration::Calibrated
                        && outlet.calibration == Calibration::Calibrated
                    {
                        Calibration::Calibrated
                    } else {
                        Calibration::Uncalibrated
                    },
                ));
            }
        }
        if m.water_short {
            r.observations.push(Observation {
                vessel: PILOT_VESSEL.into(),
                kind: ObservationKind::ChamberCrystals,
            });
        }
        r.warnings
            .push(Warning::SulfuricAcid(Box::new(SulfuricEvaluation::Pilot {
                conditions: *conditions,
                sulfur_to_acid_fraction: m.sulfur_to_acid_fraction,
                product_acid_mass_fraction: m.product_acid_mass_fraction,
                nitre_per_100_sulfur: m.nitre_per_100_sulfur,
                exit_so2_kg_per_day: m.exit_so2_kg_per_day,
                exit_nox_as_no2_kg_per_day: m.exit_nox_as_no2_kg_per_day,
                nox_recovery_fraction: m.nox_recovery_fraction,
                water_short: m.water_short,
                sulfur_feed_kg_per_day: settings.sulfur_kg_per_day,
                nitre_kg_per_day: m.nitre_kg_per_day,
                nitre_pot_acid_kg_per_day: m.nitre_pot_acid_kg_per_day,
                steam_water_kg_per_day: m.steam_water_kg_per_day,
                product_solution_kg_per_day: m.product_solution_kg_per_day,
                warnings: m.warnings,
            })));
        Ok(())
    }

    pub(crate) fn test_nitrous_absorber(
        &self,
        b: &mut Bench,
        conditions: &NitrousTestConditions,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        let model = self.sulfuric_model()?;
        let sp = &model.species;
        let set = |m: &mut Mixture, s: &chemifacta_core::species::Species, n: f64| {
            m.set_amount(s.clone(), chemifacta_core::units::AmountOfSubstance(n))
                .map_err(core_error)
        };
        let x = model.data.estimates.air_oxygen_mole_fraction;
        let mut gas = Mixture::new();
        set(&mut gas, &sp.o2, TEST_AIR_MOL * x)?;
        set(&mut gas, &sp.n2, TEST_AIR_MOL * (1.0 - x))?;
        if !conditions.blank {
            set(&mut gas, &sp.no, TEST_NO_MOL)?;
            set(&mut gas, &sp.no2, TEST_NO2_MOL)?;
        }
        let mut acid = Mixture::new();
        set(
            &mut acid,
            &sp.acid,
            TEST_ACID_KG * TEST_ACID_MASS_FRACTION / model.acid_molar_kg(),
        )?;
        set(
            &mut acid,
            &sp.water,
            TEST_ACID_KG * (1.0 - TEST_ACID_MASS_FRACTION) / model.water_molar_kg(),
        )?;
        let result = model
            .absorb_nitrous(
                &gas,
                REFERENCE_K,
                &acid,
                &NitrousAbsorberConditions {
                    contactor: conditions.contactor,
                    stages: conditions.stages,
                    temperature_k: conditions.temperature_k,
                },
            )
            .map_err(core_error)?;
        let fraction = |m: &Mixture| {
            let total: f64 = m.amounts().values().map(|n| n.0).sum();
            let nox = m.amount(&sp.no).0 + m.amount(&sp.no2).0;
            if total > 0.0 { nox / total } else { 0.0 }
        };
        b.elapsed_s += TEST_SECONDS;
        let meter = b
            .instruments
            .get(NOX_METER)
            .ok_or_else(|| LabError::MissingEquipment(NOX_METER.into()))?;
        let read = |truth, id, rng: &mut u64| {
            crate::instruments::measure(
                truth,
                Unit::Fraction,
                ABSORBER_TOWER,
                id,
                b.elapsed_s,
                meter,
                rng,
            )
        };
        let inlet = read(fraction(&gas), ABSORBER_INLET, rng)?;
        let outlet = read(fraction(&result.gas), ABSORBER_OUTLET, rng)?;
        r.measurements.extend([inlet.clone(), outlet.clone()]);
        // Recovery from the readings only. The carrier air passes unchanged
        // (no O2 is used by the absorption), so NOx per mol carrier is y/(1-y).
        if inlet.value > inlet.maximum_error {
            let ratio = |y: f64| y.max(0.0) / (1.0 - y.max(0.0));
            let recovery = |y_in: f64, y_out: f64| 1.0 - ratio(y_out) / ratio(y_in);
            let value = recovery(inlet.value, outlet.value);
            let low = recovery(
                inlet.value - inlet.maximum_error,
                outlet.value + outlet.maximum_error,
            );
            let high = recovery(
                inlet.value + inlet.maximum_error,
                outlet.value - outlet.maximum_error,
            );
            let bound = (value - low).abs().max((high - value).abs()).max(1e-8);
            r.measurements.push(crate::test_tower::derived_measurement(
                ABSORBER_TOWER,
                ABSORBER_RECOVERY,
                b.elapsed_s,
                value,
                Unit::Fraction,
                bound,
                if inlet.calibration == Calibration::Calibrated
                    && outlet.calibration == Calibration::Calibrated
                {
                    Calibration::Calibrated
                } else {
                    Calibration::Uncalibrated
                },
            ));
        }
        r.warnings.push(Warning::SulfuricAcid(Box::new(
            SulfuricEvaluation::Absorber {
                conditions: *conditions,
                recovery_fraction: result.recovery_fraction,
                acid_too_weak: result.acid_too_weak,
                capacity_limited: result.capacity_limited,
                warnings: result.warnings,
            },
        )));
        Ok(())
    }
}
