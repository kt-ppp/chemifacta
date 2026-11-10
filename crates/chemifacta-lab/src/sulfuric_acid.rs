//! CH1a laboratory entry: the bell-jar experiment ("ガラス鐘の中で燃やす"),
//! the barium chloride / dilute HCl test and a titration helper.
//!
//! All chemistry is `chemifacta_core::sulfuric_acid` — the same model the
//! pilot and factory use. This module only converts bench units (g, mL, min,
//! deg C) and keeps the true result away from the player-facing outcome.
//! It is not yet an `Operation` of the replayable `Lab`; CH1c wires it into
//! the notebook/replay flow.

use chemifacta_core::{
    mixture::Mixture,
    sulfuric_acid::{BellJarResult, SulfuricAcidModel, aqueous::PrecipitateTest},
};
use serde::{Deserialize, Serialize};

pub use chemifacta_core::sulfuric_acid::{BellJarConditions, BellJarObservation};

use crate::{LabError, chemistry::core_error};

/// Bench reagent quantities for the barium test [暫定 scenario settings]:
/// 10 mL of 0.5 mol/L BaCl2, then 10 mL of 2 mol/L HCl.
pub const BARIUM_CHLORIDE_MOL: f64 = 0.005;
pub const DILUTE_HCL_MOL: f64 = 0.02;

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

/// One bell-jar run. Player-visible: observations and the outcomes of the
/// tests the player performs. The true model result is backend-only.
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
    /// The water in the jar after the run (None without water).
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
    // Molar mass of S from the builtin element table.
    let elements = chemifacta_core::element::ElementTable::builtin().map_err(core_error)?;
    let sulfur_kg_per_mol = chemifacta_core::formula::Formula::parse("S", &elements)
        .map_err(core_error)?
        .molar_mass(&elements)
        .map_err(core_error)?
        .0;
    let sulfur_mol = sulfur_g * 1e-3 / sulfur_kg_per_mol;
    Ok(naoh_endpoint_mol / 2.0 / sulfur_mol)
}
