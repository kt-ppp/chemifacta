//! Cleared empirical tables and provisional settings for `chemifacta_core::resin`.

use std::sync::OnceLock;

use serde::Deserialize;

use super::ResinError;
use crate::ledger::{Ledger, Permission};

const TABLES_TOML: &str = include_str!("../../../../data/resin/resin-tables.toml");
const SETTINGS_TOML: &str = include_str!("../../../../data/resin/resin.toml");
pub const REACTIONS_TOML: &str = include_str!("../../../../data/organic/resin-reactions.toml");

fn bad(msg: impl Into<String>) -> ResinError {
    ResinError::Data(msg.into())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodDistillationTable {
    pub source_bull129: String,
    pub heartwood_percent: [f64; 18],
    pub source_bull508: String,
    pub cord_lb: [f64; 12],
    pub retort_temperature_c: [f64; 2],
    pub complete_minimum_c: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodTarTable {
    pub source: String,
    pub creosote_upper_bound_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormalinTable {
    pub source: String,
    pub catalyst_temperature_c: f64,
    pub theoretical_ch2o_per_100_meoh: f64,
    pub practical_max_ch2o_per_100_meoh: f64,
    pub practical_theoretical_percent: f64,
    pub grade_ch2o_wt_percent: f64,
    pub grade_meoh_wt_percent: f64,
    pub grade_water_wt_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BakeliteTable {
    pub source_patents: String,
    pub source_ellis: String,
    pub source_nbs: String,
    pub cure_temperature_c: [f64; 2],
    pub pure_hexa_5_to_1_tensile_psi: [f64; 2],
    pub bakelizer_bake_c: [f64; 2],
    pub bakelizer_air_pressure_psi: f64,
    pub nbs_molded_surface_resistivity_ohm: f64,
    pub nbs_molded_dielectric_constant: [f64; 2],
    pub nbs_molded_dielectric_strength_v_per_mm: [f64; 2],
    pub nbs_molded_tensile_psi: [f64; 2],
    pub nbs_molded_water_24h_percent: [f64; 2],
    pub nbs_molded_density_g_cm3: [f64; 2],
    pub nbs_continuous_heat_limit_c: f64,
    pub nbs_laminated_xx: [f64; 4],
    pub nbs_laminated_x: [f64; 4],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilkCaseinTable {
    pub source_milk: String,
    pub source_casein: String,
    pub source_hardening: String,
    pub milk_casein_percent: [f64; 2],
    pub casein_share_of_protein_percent: [f64; 2],
    pub skim_casein_yield_range_percent: [f64; 2],
    pub skim_casein_yield_avg_percent: [f64; 2],
    pub casein_moisture_percent: [f64; 2],
    pub clear_whey_acidity_percent: [f64; 2],
    pub formalin_hardening_wt_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedData {
    schema_version: u32,
    pub sources: Vec<String>,
    pub wood_distillation: WoodDistillationTable,
    pub wood_tar: WoodTarTable,
    pub formalin: FormalinTable,
    pub bakelite: BakeliteTable,
    pub milk_casein: MilkCaseinTable,
}

impl SourcedData {
    fn check(self, ledger: &Ledger) -> Result<Self, ResinError> {
        if self.schema_version != 1 {
            return Err(bad("resin-tables schema_version"));
        }
        let used = [
            &self.wood_distillation.source_bull129,
            &self.wood_distillation.source_bull508,
            &self.wood_tar.source,
            &self.formalin.source,
            &self.bakelite.source_patents,
            &self.bakelite.source_ellis,
            &self.bakelite.source_nbs,
            &self.milk_casein.source_milk,
            &self.milk_casein.source_casein,
            &self.milk_casein.source_hardening,
        ];
        for id in self.sources.iter().chain(used) {
            if !self.sources.contains(id)
                || !ledger
                    .sources()
                    .any(|s| &s.id == id && s.permission == Permission::Cleared)
            {
                return Err(bad(format!("source {id} is missing or not cleared")));
            }
        }
        let grade_sum = self.formalin.grade_ch2o_wt_percent
            + self.formalin.grade_meoh_wt_percent
            + self.formalin.grade_water_wt_percent;
        if (grade_sum - 100.0).abs() > 1e-9 {
            return Err(bad("formalin grade composition must sum to 100"));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodComposition {
    pub moisture_fraction: f64,
    pub ash_fraction_dry: f64,
    pub organic_c_wt_pct: f64,
    pub organic_h_wt_pct: f64,
    pub organic_o_wt_pct: f64,
    pub charcoal_yield_dry: f64,
    pub charcoal_organic_c_wt_pct: f64,
    pub charcoal_organic_h_wt_pct: f64,
    pub charcoal_organic_o_wt_pct: f64,
    pub methanol_yield_dry: f64,
    pub acetic_acid_yield_dry: f64,
    pub acetone_yield_dry: f64,
    pub total_tar_yield_dry: f64,
    pub tar_phenol_fraction: f64,
    pub gas_yield_dry: f64,
    pub gas_mass_fractions: [f64; 4],
    pub decomp_water_yield_dry: f64,
}

impl WoodComposition {
    fn valid(&self) -> bool {
        let sum_pct = |a: f64, b: f64, c: f64| (a + b + c - 100.0).abs() <= 1e-9;
        let dry_sum = self.charcoal_yield_dry
            + self.methanol_yield_dry
            + self.acetic_acid_yield_dry
            + self.acetone_yield_dry
            + self.total_tar_yield_dry
            + self.gas_yield_dry
            + self.decomp_water_yield_dry;
        self.moisture_fraction > 0.0
            && self.moisture_fraction < 0.5
            && self.ash_fraction_dry > 0.0
            && self.ash_fraction_dry < self.charcoal_yield_dry
            && sum_pct(
                self.organic_c_wt_pct,
                self.organic_h_wt_pct,
                self.organic_o_wt_pct,
            )
            && sum_pct(
                self.charcoal_organic_c_wt_pct,
                self.charcoal_organic_h_wt_pct,
                self.charcoal_organic_o_wt_pct,
            )
            && (dry_sum - 1.0).abs() <= 1e-6
            && (self.gas_mass_fractions.iter().sum::<f64>() - 1.0).abs() <= 1e-6
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Woods {
    pub broadleaf: WoodComposition,
    pub conifer: WoodComposition,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoalTarCut {
    pub phenol_mass_fraction: f64,
    pub neutral_oil_c_wt_pct: f64,
    pub neutral_oil_h_wt_pct: f64,
    pub neutral_oil_o_wt_pct: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilkSettings {
    pub water_fraction: f64,
    pub casein_fraction: f64,
    pub whey_protein_fraction: f64,
    pub lactose_fraction: f64,
    pub mineral_fraction: f64,
    pub dried_moisture_fraction: f64,
    pub dried_residual_ash_fraction: f64,
    pub acid_coagulant_optimum_ratio_to_milk: f64,
    pub acid_coagulant_excess_ratio_to_milk: f64,
    pub hardening_bath_ch2o_range: [f64; 2],
    pub hardening_min_days: f64,
    pub target_peptide_bridges_per_unit: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhenolicSettings {
    pub resole_min_ch2o_to_phenol: f64,
    pub resole_max_ch2o_to_phenol: f64,
    pub novolak_max_ch2o_to_phenol: f64,
    pub cure_foam_temp_k: f64,
    pub cure_min_pressure_pa: f64,
    pub cure_good_temp_k: [f64; 2],
    pub overheat_temp_k: f64,
    pub cure_full_minutes: f64,
    pub ideal_phenol_to_hexa_mol: f64,
    pub brittle_phenol_to_hexa_cutoff: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ranges {
    pub charge_kg: [f64; 2],
    pub sample_kg: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instruments {
    pub balance_resolution_kg: f64,
    pub balance_random_kg: f64,
    pub thermometer_resolution_k: f64,
    pub thermometer_random_k: f64,
    pub tensile_resolution_pa: f64,
    pub tensile_random_pa: f64,
    pub resistivity_rel_random: f64,
    pub absorption_resolution_pct: f64,
    pub absorption_random_pct: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchStock {
    pub broadleaf_wood_kg: f64,
    pub conifer_wood_kg: f64,
    pub methanol_kg: f64,
    pub coal_tar_oil_kg: f64,
    pub benzene_kg: f64,
    pub phenol_kg: f64,
    pub formalin_kg: f64,
    pub ammonia_aq_kg: f64,
    pub skim_milk_kg: f64,
    pub naoh_aq_kg: f64,
    pub h2so4_aq_kg: f64,
    pub acetic_acid_kg: f64,
    pub lime_kg: f64,
    pub soda_ash_kg: f64,
    pub wood_flour_kg: f64,
    pub oxygen_gas_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Times {
    pub weigh_s: f64,
    pub pour_s: f64,
    pub distill_wood_s: f64,
    pub oxidize_methanol_s: f64,
    pub extract_phenol_s: f64,
    pub synthetic_phenol_step_s: f64,
    pub make_hexa_s: f64,
    pub condense_resin_s: f64,
    pub compound_s: f64,
    pub cure_setup_s: f64,
    pub coagulate_milk_s: f64,
    pub test_solvent_s: f64,
    pub test_heat_s: f64,
    pub test_water_s: f64,
    pub test_mechanical_s: f64,
    pub test_dielectric_s: f64,
    pub observe_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    pub classification: String,
    pub wood: Woods,
    pub coal_tar_cut: CoalTarCut,
    pub milk: MilkSettings,
    pub phenolic: PhenolicSettings,
    pub ranges: Ranges,
    pub instruments: Instruments,
    pub bench: BenchStock,
    pub time: Times,
}

impl Settings {
    fn check(self) -> Result<Self, ResinError> {
        let range = |r: [f64; 2]| r[0] > 0.0 && r[1] >= r[0];
        let milk_sum = self.milk.water_fraction
            + self.milk.casein_fraction
            + self.milk.whey_protein_fraction
            + self.milk.lactose_fraction
            + self.milk.mineral_fraction;
        if self.schema_version != 1
            || self.classification != "provisional"
            || !self.wood.broadleaf.valid()
            || !self.wood.conifer.valid()
            || (milk_sum - 1.0).abs() > 1e-6
            || !range(self.ranges.charge_kg)
            || !range(self.ranges.sample_kg)
            || !range(self.phenolic.cure_good_temp_k)
            || !range(self.milk.hardening_bath_ch2o_range)
        {
            return Err(bad("resin settings"));
        }
        Ok(self)
    }
}

pub fn sourced(ledger: &Ledger) -> Result<&'static SourcedData, ResinError> {
    static DATA: OnceLock<Result<SourcedData, String>> = OnceLock::new();
    match DATA.get_or_init(|| {
        toml::from_str::<SourcedData>(TABLES_TOML)
            .map_err(|e| e.to_string())
            .and_then(|d| d.check(ledger).map_err(|e| e.to_string()))
    }) {
        Ok(d) => Ok(d),
        Err(e) => Err(bad(e.clone())),
    }
}

pub fn settings() -> Result<&'static Settings, ResinError> {
    static DATA: OnceLock<Result<Settings, String>> = OnceLock::new();
    match DATA.get_or_init(|| {
        toml::from_str::<Settings>(SETTINGS_TOML)
            .map_err(|e| e.to_string())
            .and_then(|s| s.check().map_err(|e| e.to_string()))
    }) {
        Ok(s) => Ok(s),
        Err(e) => Err(bad(e.clone())),
    }
}
