//! Cleared tables and provisional settings for `chemifacta_core::fermentation`
//! (FERM1: sugars, starch, alcoholic and acetic fermentation).

use std::sync::OnceLock;

use serde::Deserialize;

use super::FermError;
use crate::ledger::{Ledger, Permission};

const TABLES_TOML: &str = include_str!("../../../../data/ferm1/fermentation-tables.toml");
const SETTINGS_TOML: &str = include_str!("../../../../data/ferm1/fermentation.toml");

fn bad(msg: impl Into<String>) -> FermError {
    FermError::Data(msg.into())
}

/// The measured and empirical figures, equal to the ledger properties.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedData {
    schema_version: u32,
    classification: String,
    pub sources: Vec<String>,
    pub crops: Crops,
    pub sugars: Sugars,
    pub enzymes: Enzymes,
    pub fermentation: Fermentation,
    pub acetic: Acetic,
    pub acid_saccharification: AcidSaccharification,
    pub methanol: Methanol,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crops {
    pub starch_and_sucrose_fraction: [f64; 5],
    pub grain_moisture_fraction: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sugars {
    pub rotation: [f64; 8],
    pub fehling_ratios: [f64; 4],
    pub solution_gravity: [f64; 3],
    pub analysis_constants: [f64; 5],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enzymes {
    pub diastase: [f64; 8],
    pub yeast_enzyme_c: [f64; 5],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fermentation {
    pub practice: [f64; 8],
    pub pasteur: [f64; 9],
    pub slator_q10: [f64; 4],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acetic {
    pub practice: [f64; 8],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcidSaccharification {
    pub practice: [f64; 5],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Methanol {
    pub detection: [f64; 4],
}

impl SourcedData {
    fn check(self, ledger: &Ledger) -> Result<Self, FermError> {
        if self.schema_version != 1 || self.classification != "empirical" {
            return Err(bad("fermentation-tables header"));
        }
        for id in &self.sources {
            let src = ledger
                .sources()
                .find(|s| &s.id == id)
                .ok_or_else(|| bad(format!("missing ledger source {id}")))?;
            if src.permission != Permission::Cleared {
                return Err(bad(format!("uncleared source {id}")));
            }
        }
        let check = |id: &str, expected: &[f64]| -> Result<(), FermError> {
            let prop = ledger
                .property(id)
                .ok_or_else(|| bad(format!("missing ledger property {id}")))?;
            if prop.values.as_slice() != expected {
                return Err(bad(format!("table mismatch with ledger property {id}")));
            }
            Ok(())
        };
        check(
            "ferm1.crop.composition",
            &self.crops.starch_and_sucrose_fraction,
        )?;
        check(
            "ferm1.crop.grain_moisture",
            &self.crops.grain_moisture_fraction,
        )?;
        check("ferm1.sugar.rotation", &self.sugars.rotation)?;
        check("ferm1.sugar.fehling_ratios", &self.sugars.fehling_ratios)?;
        check(
            "ferm1.sugar.solution_gravity",
            &self.sugars.solution_gravity,
        )?;
        check("ferm1.analysis.constants", &self.sugars.analysis_constants)?;
        check("ferm1.diastase.temperatures", &self.enzymes.diastase)?;
        check(
            "ferm1.yeast.enzyme_temperatures",
            &self.enzymes.yeast_enzyme_c,
        )?;
        check("ferm1.fermentation.practice", &self.fermentation.practice)?;
        check("ferm1.pasteur.balance", &self.fermentation.pasteur)?;
        check("ferm1.slator.q10", &self.fermentation.slator_q10)?;
        check("ferm1.acetic.process", &self.acetic.practice)?;
        check(
            "ferm1.acid_saccharification",
            &self.acid_saccharification.practice,
        )?;
        check("ferm1.methanol.detection", &self.methanol.detection)?;
        Ok(self)
    }
}

pub fn sourced(ledger: &Ledger) -> Result<SourcedData, FermError> {
    let parsed: SourcedData = toml::from_str(TABLES_TOML).map_err(|e| bad(e.to_string()))?;
    parsed.check(ledger)
}

// ---------------------------------------------------------------- settings

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ranges {
    pub charge_kg: [f64; 2],
    pub water_kg: [f64; 2],
    pub temperature_k: [f64; 2],
    pub hours: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Starchy {
    pub starch: f64,
    pub moisture: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Malt {
    pub starch: f64,
    pub moisture: f64,
    pub diastase: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Root {
    pub sucrose: f64,
    pub moisture: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remainder {
    pub c_wt: f64,
    pub h_wt: f64,
    pub o_wt: f64,
    pub n_wt: f64,
    pub ash_fraction: f64,
    pub native_starch_dp: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crop {
    pub grain: Starchy,
    pub malt: Malt,
    pub root: Root,
    pub tuber: Starchy,
    pub remainder: Remainder,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mash {
    pub gelatinise_k: [f64; 2],
    pub liquefy_hours: f64,
    pub liquefied_dp: f64,
    pub leftover_dextrin_dp: f64,
    pub saccharify_rate: f64,
    pub dextrin_in_ferment_rate: f64,
    pub min_water_per_starch: f64,
    pub saccharifying_activity_c: Vec<[f64; 2]>,
    pub diastase_survival_c: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acid {
    pub temperature_k: [f64; 2],
    pub reference_temperature_k: f64,
    pub reference_acid_fraction: f64,
    pub rate_per_h: f64,
    pub activation_j_per_mol: f64,
    pub reversion_fraction: f64,
    pub degradation_per_h: f64,
    pub reversion_dp: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Juice {
    pub pulp_water_per_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ferment {
    pub dt_hours: f64,
    pub k_opt_per_h: f64,
    pub half_saturation_g_per_l: f64,
    pub inhibition_exponent: f64,
    pub fructose_rel: f64,
    pub sucrose_rel: f64,
    pub maltose_rel: f64,
    pub co2_ethanol_loss_fraction: f64,
    pub fusel_ethanol_fraction: f64,
    pub fusel_per_kelvin: f64,
    pub fusel_reference_k: f64,
    pub max_start_ethanol_fraction: f64,
    pub cell_h_per_c: f64,
    pub cell_o_per_c: f64,
    pub q10_low_k: f64,
    pub q10_high_k: f64,
    pub min_activity: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrainSettings {
    pub glucose: bool,
    pub fructose: bool,
    pub sucrose: bool,
    pub maltose: bool,
    pub t_opt_k: f64,
    pub t_kill_k: f64,
    pub tolerance: f64,
    pub rate_scale: f64,
    pub cold_q10_factor: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strains {
    pub brewing_1: StrainSettings,
    pub brewing_2_cold: StrainSettings,
    pub wild_monosaccharide: StrainSettings,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AceticStrain {
    pub t_opt_k: f64,
    pub t_max_k: f64,
    pub acid_max: f64,
    pub rate_per_h: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AceticMethod {
    pub rate_multiplier: f64,
    pub loss_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AceticSettings {
    pub tar_limit_fraction: f64,
    pub soft_ethanol_fraction: f64,
    pub hard_ethanol_fraction: f64,
    pub cool_width_k: f64,
    pub dt_hours: f64,
    pub slow_cask: AceticStrain,
    pub fast_tower: AceticStrain,
    pub method_cask: AceticMethod,
    pub method_tower: AceticMethod,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strip {
    pub residual_ethanol_fraction: f64,
    pub integration_steps: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodVinegar {
    pub acetic: f64,
    pub methanol: f64,
    pub tar: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub grain_kg: f64,
    pub malt_kg: f64,
    pub root_kg: f64,
    pub tuber_kg: f64,
    pub wood_spirit_kg: f64,
    pub wood_vinegar_kg: f64,
    pub wood_vinegar: WoodVinegar,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Analysis {
    pub tube_dm: f64,
    pub titration_sample_g: f64,
    pub iodine_dp: [f64; 3],
    pub barfoed_monosaccharide_g_per_l: f64,
    pub barfoed_disaccharide_g_per_l: f64,
    pub fehling_titre_ml: [f64; 2],
    pub methanol_reddish_wt: f64,
    pub mineral_acid_mmol_per_kg: f64,
    pub partial_volume_glycerol: f64,
    pub partial_volume_succinic: f64,
    pub partial_volume_acetic: f64,
    pub partial_volume_dextrin: f64,
    pub partial_volume_other: f64,
    pub dextrin_rotation: f64,
    pub heat_kj_per_kcal: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instruments {
    pub balance_resolution_kg: f64,
    pub balance_random_kg: f64,
    pub thermometer_resolution_k: f64,
    pub thermometer_random_k: f64,
    pub polarimeter_resolution_deg: f64,
    pub polarimeter_random_deg: f64,
    pub burette_resolution_ml: f64,
    pub burette_random_ml: f64,
    pub hydrometer_resolution: f64,
    pub hydrometer_random: f64,
    pub balling_resolution: f64,
    pub balling_random: f64,
    pub refractometer_resolution: f64,
    pub refractometer_random: f64,
    pub heat_resolution_kj: f64,
    pub heat_random_kj: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Times {
    pub setup_s: f64,
    pub pour_s: f64,
    pub weigh_s: f64,
    pub extract_s: f64,
    pub strip_s: f64,
    pub observe_s: f64,
    pub polarimeter_s: f64,
    pub clerget_s: f64,
    pub fehling_s: f64,
    pub barfoed_s: f64,
    pub iodine_s: f64,
    pub gravity_s: f64,
    pub titration_s: f64,
    pub steam_distillation_s: f64,
    pub mineral_s: f64,
    pub methanol_colour_s: f64,
    pub refractometer_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    classification: String,
    pub ranges: Ranges,
    pub crop: Crop,
    pub mash: Mash,
    pub acid: Acid,
    pub juice: Juice,
    pub ferment: Ferment,
    pub strain: Strains,
    pub acetic: AceticSettings,
    pub strip: Strip,
    pub bench: Bench,
    pub analysis: Analysis,
    pub instruments: Instruments,
    pub time: Times,
}

static SETTINGS: OnceLock<Result<Settings, String>> = OnceLock::new();

pub fn settings() -> Result<&'static Settings, FermError> {
    SETTINGS
        .get_or_init(|| {
            let s: Settings = toml::from_str(SETTINGS_TOML).map_err(|e| e.to_string())?;
            if s.schema_version != 1 || s.classification != "provisional" {
                return Err("fermentation settings header".into());
            }
            Ok(s)
        })
        .as_ref()
        .map_err(|e| bad(e.clone()))
}
