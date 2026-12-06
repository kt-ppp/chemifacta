//! Cleared tables and provisional settings for `chemifacta_core::food` (FERM2-2: sugar
//! refining and the sodium bicarbonate specification).

use std::sync::OnceLock;

use serde::Deserialize;

use super::FoodError;
use crate::ledger::{Ledger, Permission};

const TABLES_TOML: &str = include_str!("../../../../data/ferm2/food-tables.toml");
const SETTINGS_TOML: &str = include_str!("../../../../data/ferm2/food.toml");

fn bad(msg: impl Into<String>) -> FoodError {
    FoodError::Data(msg.into())
}

/// The measured and empirical figures, equal to the ledger properties.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedData {
    schema_version: u32,
    classification: String,
    pub sources: Vec<String>,
    pub sugar: Sugar,
    pub char: Char,
    pub refinery: Refinery,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sugar {
    pub liming: [f64; 12],
    pub saturation: [f64; 10],
    pub solubility: [f64; 2],
    pub after_products: [f64; 12],
    pub refinery_defecation: [f64; 8],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Char {
    pub adsorption: [f64; 6],
    pub practice: [f64; 10],
    pub composition: [f64; 14],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refinery {
    pub liquors: [f64; 11],
    pub balance: [f64; 11],
    pub raw_and_washed: [f64; 9],
}

impl SourcedData {
    fn check(self, ledger: &Ledger) -> Result<Self, FoodError> {
        if self.schema_version != 1 || self.classification != "empirical" {
            return Err(bad("food-tables header"));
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
        let check = |id: &str, expected: &[f64]| -> Result<(), FoodError> {
            let prop = ledger
                .property(id)
                .ok_or_else(|| bad(format!("missing ledger property {id}")))?;
            if prop.values.as_slice() != expected {
                return Err(bad(format!("table mismatch with ledger property {id}")));
            }
            Ok(())
        };
        check("ferm2b.liming", &self.sugar.liming)?;
        check("ferm2b.saturation", &self.sugar.saturation)?;
        check("ferm2b.solubility", &self.sugar.solubility)?;
        check("ferm2b.after_products", &self.sugar.after_products)?;
        check(
            "ferm2b.refinery_defecation",
            &self.sugar.refinery_defecation,
        )?;
        check("ferm2b.char_adsorption", &self.char.adsorption)?;
        check("ferm2b.char_practice", &self.char.practice)?;
        check("ferm2b.char_composition", &self.char.composition)?;
        check("ferm2b.liquors", &self.refinery.liquors)?;
        check("ferm2b.refinery_balance", &self.refinery.balance)?;
        check("ferm2b.raw_and_washed", &self.refinery.raw_and_washed)?;
        Ok(self)
    }
}

pub fn sourced(ledger: &Ledger) -> Result<SourcedData, FoodError> {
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
    pub gas_kg: [f64; 2],
}

/// Shares of a juice or raw sugar, mass fractions; the water is the rest.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SugarStock {
    pub sucrose: f64,
    pub glucose: f64,
    pub fructose: f64,
    pub nacl: f64,
    pub caso4: f64,
    pub phosphoric: f64,
    pub oxalic: f64,
    pub organic: f64,
    pub colour: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimeStock {
    pub hydroxide: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BicarbonateStock {
    pub carbonate: f64,
    pub nacl: f64,
    pub water: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stocks {
    pub juice: SugarStock,
    pub raw_sugar: SugarStock,
    pub lime: LimeStock,
    pub bicarbonate_crude: BicarbonateStock,
    pub bicarbonate_pure: BicarbonateStock,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lumps {
    /// Mass percent of C, H, O, N.
    pub organic: [f64; 4],
    pub colour: [f64; 4],
    pub sulphide_weight: f64,
    pub iron_weight: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defecation {
    pub temperature_k: [f64; 2],
    pub dose: [f64; 2],
    pub coag_start_k: f64,
    pub coag_full_k: f64,
    pub organic_max: f64,
    pub organic_scale: f64,
    pub colour_max: f64,
    pub colour_scale: f64,
    pub invert_per_h: f64,
    pub invert_q10: f64,
    pub caramel_start_k: f64,
    pub caramel_per_h: f64,
    pub caramel_q10: f64,
    pub neutralisation_kj_per_mol: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carbonation {
    pub absorption: f64,
    pub alkalinity_safe: f64,
    pub redissolve_max: f64,
    pub redissolve_scale: f64,
    pub bleach_max: f64,
    pub bleach_mol_per_kg_colour: f64,
    pub inversion_per_mmol_h: f64,
    pub inversion_ref_k: f64,
    pub inversion_q10: f64,
    pub cake_liquor_per_solid: f64,
    pub hours: [f64; 2],
    pub heat_co2_kj_per_mol: f64,
    pub heat_so2_kj_per_mol: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evaporation {
    pub temperature_k: [f64; 2],
    pub brix: [f64; 2],
    pub entrainment: f64,
    pub caso4_per_kg_water: f64,
    pub colour_per_h: f64,
    pub colour_ref_k: f64,
    pub colour_q10: f64,
    pub latent_kj_per_kg_273: f64,
    pub latent_kj_per_kg_per_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bed {
    pub removal_colour: f64,
    pub removal_organic: f64,
    pub removal_salts: f64,
    pub removal_nacl: f64,
    pub removal_invert: f64,
    pub removal_sucrose: f64,
    pub capacity_colour: f64,
    pub capacity_organic: f64,
    pub capacity_salts: f64,
    pub capacity_invert: f64,
    pub flow_ref: f64,
    pub carbon_ref: f64,
    pub carbon_exponent: f64,
    pub deposit_scale: f64,
    pub pore_liquor_per_kg: f64,
    pub liquor_k: [f64; 2],
    pub bed_k: [f64; 2],
    pub hours: [f64; 2],
    pub scorch_k: f64,
    pub scorch_per_10k: f64,
    pub scorch_cap: f64,
    pub wetting_kj_per_kg: f64,
    pub sulphide_leach: f64,
    pub iron_leach: f64,
    pub leach_cap: f64,
    /// Share of iron oxide in the black at which it begins to tint the liquor.
    pub iron_ref: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sweeten {
    pub temperature_k: [f64; 2],
    pub displacement: f64,
    pub desorb_invert: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revivify {
    pub kiln_k: [f64; 2],
    pub hours: [f64; 2],
    pub char_mid_k: f64,
    pub char_width_k: f64,
    pub sulphate_per_h: f64,
    pub sulphate_ref_k: f64,
    pub sulphate_scale_k: f64,
    pub burn_deposit_per_h: f64,
    pub burn_deposit_ref_k: f64,
    pub burn_deposit_scale_k: f64,
    pub burn_constituent_per_h: f64,
    pub burn_constituent_ref_k: f64,
    pub burn_constituent_scale_k: f64,
    pub o2_mass_fraction: f64,
    pub burn_kj_per_mol: f64,
    pub sulphate_reduction_kj_per_mol: f64,
    pub vaporisation_kj_per_mol: f64,
    pub air_kg: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crystal {
    pub pan_k: [f64; 2],
    pub cool_k: [f64; 2],
    pub water_fraction: [f64; 2],
    pub hours: [f64; 2],
    pub solubility_a: f64,
    pub solubility_b: f64,
    pub solubility_c: f64,
    pub saturation_q: f64,
    pub false_grain_max: f64,
    pub false_grain_tau_h: f64,
    pub free_cooling_k_per_h: f64,
    pub false_grain_per_k_h: f64,
    pub film_per_crystal: f64,
    pub wash_kappa: f64,
    pub wash_saturation: f64,
    pub wash_kg_max_per_crystal: f64,
    pub crystallisation_kj_per_mol: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dry {
    pub temperature_k: [f64; 2],
    pub per_h: f64,
    pub ref_k: f64,
    pub scale_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tests {
    pub chloride_mmol_per_kg: f64,
    pub phenolphthalein_mmol_per_kg: f64,
    pub sample_g: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Granulated {
    pub pol_min: f64,
    pub moisture_max: f64,
    pub ash_max: f64,
    pub colour_max: f64,
    pub reducing_max: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub juice_kg: f64,
    pub raw_sugar_kg: f64,
    pub lime_kg: f64,
    pub char_kg: f64,
    pub bicarbonate_crude_kg: f64,
    pub bicarbonate_pure_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instruments {
    pub balance_resolution_kg: f64,
    pub balance_random_kg: f64,
    pub thermometer_resolution_k: f64,
    pub thermometer_random_k: f64,
    pub refractometer_resolution: f64,
    pub refractometer_random: f64,
    pub polarimeter_resolution: f64,
    pub polarimeter_random: f64,
    pub burette_resolution_ml: f64,
    pub burette_random_ml: f64,
    pub colorimeter_resolution: f64,
    pub colorimeter_random: f64,
    pub alkalinity_resolution: f64,
    pub alkalinity_random: f64,
    pub reducing_resolution: f64,
    pub reducing_random: f64,
    pub ash_resolution_fraction: f64,
    pub ash_random_fraction: f64,
    pub moisture_resolution_fraction: f64,
    pub moisture_random_fraction: f64,
    pub char_resolution_fraction: f64,
    pub char_random_fraction: f64,
    pub heat_resolution_kj: f64,
    pub heat_random_kj: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Times {
    pub setup_s: f64,
    pub pour_s: f64,
    pub weigh_s: f64,
    pub observe_s: f64,
    pub brix_s: f64,
    pub polarisation_s: f64,
    pub alkalinity_s: f64,
    pub reducing_s: f64,
    pub colour_s: f64,
    pub ash_s: f64,
    pub moisture_s: f64,
    pub char_s: f64,
    pub titration_s: f64,
    pub ignition_s: f64,
    pub chloride_s: f64,
    pub phenolphthalein_s: f64,
    pub filter_hour_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    classification: String,
    pub ranges: Ranges,
    pub stock: Stocks,
    pub lumps: Lumps,
    pub defecation: Defecation,
    pub carbonation: Carbonation,
    pub evaporation: Evaporation,
    pub bed: Bed,
    pub sweeten: Sweeten,
    pub revivify: Revivify,
    pub crystal: Crystal,
    pub dry: Dry,
    pub tests: Tests,
    pub granulated: Granulated,
    pub bench: Bench,
    pub instruments: Instruments,
    pub time: Times,
}

static SETTINGS: OnceLock<Result<Settings, String>> = OnceLock::new();

pub fn settings() -> Result<&'static Settings, FoodError> {
    SETTINGS
        .get_or_init(|| {
            let s: Settings = toml::from_str(SETTINGS_TOML).map_err(|e| e.to_string())?;
            if s.schema_version != 1 || s.classification != "provisional" {
                return Err("food settings header".to_owned());
            }
            Ok(s)
        })
        .as_ref()
        .map_err(|e| bad(e.clone()))
}

/// The settings text, for the data fingerprint of an experiment record.
pub fn fingerprint_text() -> (&'static str, &'static str) {
    (TABLES_TOML, SETTINGS_TOML)
}
