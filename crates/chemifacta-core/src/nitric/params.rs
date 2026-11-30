//! Model constants of `data/hp/hp1e.toml`.

use std::sync::OnceLock;

use serde::Deserialize;

use super::{NitricError, data_error};

pub const HP1E_SOURCE: &str = include_str!("../../../../data/hp/hp1e.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub retort: Retort,
    pub oxidation: Oxidation,
    pub absorption: Absorption,
    pub soda: Soda,
    pub bench: Bench,
    pub timing: Timing,
    pub instruments: Instruments,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retort {
    pub pot_minimum_k: f64,
    pub pot_maximum_k: f64,
    pub condenser_minimum_k: f64,
    pub condenser_maximum_k: f64,
    pub second_stage_start_k: f64,
    pub second_stage_complete_k: f64,
    pub first_stage_decomposition: f64,
    pub second_stage_decomposition: f64,
    pub minimum_acid_mass_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Oxidation {
    pub minimum_ammonia_fraction: f64,
    pub maximum_ammonia_fraction: f64,
    pub gauze_minimum_k: f64,
    pub gauze_maximum_k: f64,
    pub feed_k: f64,
    pub preheat_counts_from_k: f64,
    pub preheat_maximum_k: f64,
    pub yield_heated: f64,
    pub yield_unheated: f64,
    pub cooled_minimum_k: f64,
    pub cooled_maximum_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Absorption {
    pub share_per_tower: f64,
    pub maximum_efficiency: f64,
    pub maximum_towers: u32,
    pub water_minimum_k: f64,
    pub water_maximum_k: f64,
    pub cold_water_maximum_k: f64,
    pub maximum_acid_mass_fraction: f64,
    pub cold_maximum_acid_mass_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Soda {
    pub minimum_water_per_carbonate: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub nitre_sodium_nitrate_fraction: f64,
    pub nitre_water_fraction: f64,
    pub nitre_sodium_sulfate_fraction: f64,
    pub sulfuric_acid_mass_fraction: f64,
    pub dried_nitre_kg: f64,
    pub sulfuric_acid_kg: f64,
    pub sodium_carbonate_mol: f64,
    pub water_mol: f64,
    pub ammonia_mol: f64,
    pub retort_maximum_charge_kg: f64,
    pub oxidation_maximum_ammonia_mol: f64,
    pub nitre_cake_titration_maximum_kg: f64,
    pub acid_titration_maximum_kg: f64,
    pub hydrometer_minimum_sample_m3: f64,
    pub hydrometer_minimum_k: f64,
    pub hydrometer_maximum_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub retort_setup_s: f64,
    pub retort_distillation_s: f64,
    pub oxidation_setup_s: f64,
    pub oxidation_per_mol_ammonia_s: f64,
    pub absorption_setup_s: f64,
    pub absorption_per_bottle_s: f64,
    pub soda_s: f64,
    pub titration_s: f64,
    pub hydrometer_s: f64,
    pub weigh_s: f64,
    pub observe_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instruments {
    pub balance_resolution_kg: f64,
    pub balance_half_width_kg: f64,
    pub burette_resolution_m3: f64,
    pub burette_half_width_m3: f64,
    pub titrant_concentration_mol_per_m3: f64,
    pub titrant_relative_half_width: f64,
    pub hydrometer_resolution_kg_per_m3: f64,
    pub hydrometer_half_width_kg_per_m3: f64,
    pub thermometer_resolution_k: f64,
    pub thermometer_half_width_k: f64,
}

pub fn params() -> Result<&'static Params, NitricError> {
    static P: OnceLock<Result<Params, NitricError>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(HP1E_SOURCE).map_err(data_error)?;
        if p.schema_version != 1 {
            return Err(NitricError::Data("hp1e schema".into()));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
