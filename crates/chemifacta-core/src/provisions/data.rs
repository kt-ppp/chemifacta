//! `data/ferm3/provisions.toml`.

use std::sync::OnceLock;

use serde::Deserialize;

use super::ProvisionError;

pub const SOURCE: &str = include_str!("../../../../data/ferm3/provisions.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub schema_version: u32,
    pub sourced: Sourced,
    pub ranges: Ranges,
    pub hide: Hide,
    pub bone: Bone,
    pub meat: Meat,
    pub liming: Liming,
    pub boil: Boil,
    pub clarify: Clarify,
    pub evaporate: Evaporate,
    pub dry: Dry,
    pub grade: Grading,
    pub starch: Starch,
    pub cure: Cure,
    pub bench: BenchStock,
    pub instruments: Instruments,
    pub market: Market,
    pub timing: Timing,
}

macro_rules! table {
    ($name:ident { $($field:ident : $ty:ty),+ $(,)? }) => {
        #[derive(Debug, Clone, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $(pub $field: $ty,)+
        }
    };
}

table!(Market {
    glue_low_ratio: f64,
    roots_ratio: f64,
    meat_protein_full: f64,
});

table!(Sourced {
    gelatin_analysis: [f64; 4],
    lime_per_stock: f64,
    liming_days: [f64; 2],
    boil_runs_k: [f64; 2],
    degradation_per_hour: [f64; 2],
    degradation_at_k: [f64; 2],
    ossein_acid: [f64; 2],
    gelatin_moisture: [f64; 2],
    jelly_grades_g: [f64; 2],
    edible_ash_max: f64,
    starch_ash_max: f64,
    penetration_calcium: f64,
    penetration_magnesium: f64,
    brine_slowness: f64,
    salt_keeps: [f64; 2],
    acid_keeps: f64,
});

table!(Ranges {
    charge_kg: [f64; 2],
    liming_k: [f64; 2],
    liming_days: [f64; 2],
    acid_fraction: [f64; 2],
    demineralise_k: [f64; 2],
    demineralise_days: [f64; 2],
    boil_k: [f64; 2],
    boil_hours: [f64; 2],
    evaporate_k: [f64; 2],
    solids_fraction: [f64; 2],
    air_k: [f64; 2],
    fineness: [f64; 2],
    settle_hours: [f64; 2],
    washings: [f64; 2],
    starch_air_k: [f64; 2],
    cure_k: [f64; 2],
    cure_days: [f64; 2],
    thickness_m: [f64; 2],
});

table!(Hide {
    water: f64,
    salt: f64,
    collagen: f64,
    mucin: f64,
    fat: f64,
    tissue: f64,
});

table!(Bone {
    water: f64,
    collagen: f64,
    mucin: f64,
    fat: f64,
    tissue: f64,
    calcium_phosphate: f64,
    calcium_carbonate: f64,
});

table!(Meat {
    water: f64,
    protein: f64,
    fat: f64,
    ash: f64,
    protein_analysis: [f64; 4],
    fat_analysis: [f64; 4],
});

table!(Liming {
    mucin_per_day: f64,
    collagen_loss_per_day: f64,
    q10: f64,
    salt_half: f64,
    weak_lime_loss: f64,
    held_water_per_kg: f64,
});

table!(Boil {
    extract_per_hour: f64,
    extract_energy: f64,
    raw_factor: f64,
    mucin_factor: f64,
    fat_into_liquor: f64,
    tissue_into_liquor: f64,
    held_water_per_kg: f64,
    liquor_cp: f64,
    ambient_k: f64,
});

table!(Clarify {
    fat: f64,
    tissue: f64,
    mucin: f64,
    gelatin_loss: f64,
});

table!(Evaporate {
    hours: f64,
    latent_j_per_kg: f64,
});

table!(Dry {
    melt_base_k: f64,
    melt_rise_k: f64,
    days: f64,
});

table!(Grading {
    photographic_jelly_g: f64,
    photographic_ash: f64,
    photographic_impurity: f64,
    edible_jelly_g: f64,
    edible_impurity: f64,
    setting_share: f64,
});

table!(Starch {
    freed_base: f64,
    freed_rise: f64,
    water_half: f64,
    fibre_base: f64,
    fibre_rise: f64,
    soluble_remainder: f64,
    soluble_ash: f64,
    settle_hours: f64,
    fibre_settles: f64,
    fibre_left_per_washing: f64,
    starch_loss_per_washing: f64,
    wash_water_per_kg_starch: f64,
    cake_moisture: f64,
    dried_moisture: f64,
    paste_k: f64,
    pulp_water_per_kg: f64,
    dried_remainder_max: f64,
});

table!(Cure {
    penetration_days: f64,
    penetration_thickness_m: f64,
    penetration_q10: f64,
    dry_extraction: f64,
    spoil_days: f64,
    spoil_at_k: f64,
    spoil_q10: f64,
    roots_factor: f64,
    saturation: f64,
    keep_days: [f64; 2],
});

table!(BenchStock {
    hide_kg: f64,
    bone_kg: f64,
    lime_kg: f64,
    acid_kg: f64,
    acid_strength: f64,
    phosphoric_kg: f64,
    phosphoric_strength: f64,
    water_kg: f64,
    tuber_kg: f64,
    root_kg: f64,
    meat_kg: f64,
    salt_kg: f64,
    crude_calcium: f64,
    crude_magnesium: f64,
    vinegar_kg: f64,
    vinegar_acid: f64,
});

table!(Instruments {
    balance_resolution_kg: f64,
    balance_random_kg: f64,
    thermometer_resolution_k: f64,
    thermometer_random_k: f64,
    jelly_resolution_g: f64,
    jelly_random_g: f64,
    fraction_resolution: f64,
    fraction_random: f64,
    activity_resolution: f64,
    activity_random: f64,
    heat_resolution_j: f64,
    heat_random_j: f64,
});

table!(Timing {
    wash_s: f64,
    transfer_s: f64,
    filter_s: f64,
    test_s: f64,
    settle_overhead_s: f64,
});

pub fn settings() -> Result<&'static Settings, ProvisionError> {
    static CELL: OnceLock<Result<Settings, String>> = OnceLock::new();
    CELL.get_or_init(|| toml::from_str(SOURCE).map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| ProvisionError::Data(e.clone()))
}
