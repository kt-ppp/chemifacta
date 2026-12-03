//! Cleared empirical tables and provisional settings for `chemifacta_core::cellulose`
//! (POLY1d: wood pulp, CS2 manufacture & safety, viscose rayon, cellophane, and
//! cuprammonium rayon).

use std::sync::OnceLock;

use serde::Deserialize;

use super::CelluloseError;
use crate::ledger::{Ledger, Permission};

const TABLES_TOML: &str = include_str!("../../../../data/poly1d/cellulose-tables.toml");
const SETTINGS_TOML: &str = include_str!("../../../../data/poly1d/cellulose.toml");

fn bad(msg: impl Into<String>) -> CelluloseError {
    CelluloseError::Data(msg.into())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PulpTable {
    pub sulfite_screened_yield_percent: [f64; 2],
    pub sulfite_bleach_powder_percent: [f64; 2],
    pub sulfite_crude_yield_percent: [f64; 2],
    pub sulfite_mill_materials_lb_per_ton: [f64; 4],
    pub soda_screened_yield_percent: [f64; 2],
    pub soda_naoh_charge_percent: [f64; 2],
    pub soda_alkali_recovery_percent: [f64; 2],
    pub soda_bleach_powder_percent: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarbonDisulfideTable {
    pub gerard_retort_24h_lb: [f64; 3],
    pub taylor_furnace_24h_kw_and_lb: [f64; 3],
    pub hazard_constants: [f64; 9],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViscoseTable {
    pub steeping_naoh_wt_percent: f64,
    pub cs2_per_crumb_ratio: f64,
    pub bath_h2so4_wt_percent: [f64; 2],
    pub bath_na2so4_wt_percent: [f64; 2],
    pub bath_znso4_wt_percent: f64,
    pub bath_glucose_wt_percent: [f64; 2],
    pub cellophane_glycerin_bath_spgr: [f64; 3],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuprammoniumTable {
    pub dissolution_ratio: [f64; 5],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FiberPropertiesTable {
    pub rayon_sp_gr: f64,
    pub real_silk_sp_gr: f64,
    pub normal_moisture_percent: [f64; 2],
    pub wet_tenacity_loss_percent: [f64; 2],
    pub early_dry_tenacity_g_per_den: [f64; 2],
    pub nbs361_tenacity_and_stretch: [f64; 7],
    pub ca_thiocyanate_separation: [f64; 4],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedData {
    schema_version: u32,
    classification: String,
    pub sources: Vec<String>,
    pub pulp: PulpTable,
    pub carbon_disulfide: CarbonDisulfideTable,
    pub viscose: ViscoseTable,
    pub cuprammonium: CuprammoniumTable,
    pub fiber_properties: FiberPropertiesTable,
}

impl SourcedData {
    fn check(self, ledger: &Ledger) -> Result<Self, CelluloseError> {
        if self.schema_version != 1 {
            return Err(bad("cellulose-tables schema_version"));
        }
        if self.classification != "empirical" {
            return Err(bad("cellulose-tables classification"));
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
        let check_prop = |prop_id: &str, expected: &[f64]| -> Result<(), CelluloseError> {
            let prop = ledger
                .property(prop_id)
                .ok_or_else(|| bad(format!("missing ledger property {prop_id}")))?;
            if prop.values.as_slice() != expected {
                return Err(bad(format!(
                    "table mismatch with ledger property {prop_id}"
                )));
            }
            Ok(())
        };
        check_prop(
            "poly1d.pulp.spruce_sulfite_yields",
            &[
                self.pulp.sulfite_screened_yield_percent[0],
                self.pulp.sulfite_screened_yield_percent[1],
                self.pulp.sulfite_bleach_powder_percent[0],
                self.pulp.sulfite_bleach_powder_percent[1],
            ],
        )?;
        check_prop(
            "poly1d.pulp.sulfite_mill_materials",
            &[
                self.pulp.sulfite_crude_yield_percent[0],
                self.pulp.sulfite_crude_yield_percent[1],
                self.pulp.sulfite_mill_materials_lb_per_ton[0],
                self.pulp.sulfite_mill_materials_lb_per_ton[1],
                self.pulp.sulfite_mill_materials_lb_per_ton[2],
                self.pulp.sulfite_mill_materials_lb_per_ton[3],
            ],
        )?;
        check_prop(
            "poly1d.pulp.aspen_soda_yields",
            &[
                self.pulp.soda_screened_yield_percent[0],
                self.pulp.soda_screened_yield_percent[1],
                self.pulp.soda_naoh_charge_percent[0],
                self.pulp.soda_naoh_charge_percent[1],
                self.pulp.soda_alkali_recovery_percent[0],
                self.pulp.soda_alkali_recovery_percent[1],
                self.pulp.soda_bleach_powder_percent[0],
                self.pulp.soda_bleach_powder_percent[1],
            ],
        )?;
        check_prop(
            "poly1d.cs2.gerard_retort_24h",
            &self.carbon_disulfide.gerard_retort_24h_lb,
        )?;
        check_prop(
            "poly1d.cs2.taylor_electric_furnace",
            &self.carbon_disulfide.taylor_furnace_24h_kw_and_lb,
        )?;
        check_prop(
            "poly1d.cs2.hazard_constants",
            &self.carbon_disulfide.hazard_constants,
        )?;
        check_prop(
            "poly1d.viscose.steeping_and_bath",
            &[
                self.viscose.steeping_naoh_wt_percent,
                self.viscose.cs2_per_crumb_ratio,
                self.viscose.bath_h2so4_wt_percent[0],
                self.viscose.bath_h2so4_wt_percent[1],
                self.viscose.bath_na2so4_wt_percent[0],
                self.viscose.bath_na2so4_wt_percent[1],
                self.viscose.bath_znso4_wt_percent,
                self.viscose.bath_glucose_wt_percent[0],
                self.viscose.bath_glucose_wt_percent[1],
            ],
        )?;
        check_prop(
            "poly1d.cellophane.glycerin_bath_spgr",
            &self.viscose.cellophane_glycerin_bath_spgr,
        )?;
        check_prop(
            "poly1d.cuprammonium.dissolution_ratio",
            &self.cuprammonium.dissolution_ratio,
        )?;
        check_prop(
            "poly1d.rayon.density_and_wet_loss",
            &[
                self.fiber_properties.rayon_sp_gr,
                self.fiber_properties.real_silk_sp_gr,
                self.fiber_properties.normal_moisture_percent[0],
                self.fiber_properties.normal_moisture_percent[1],
                self.fiber_properties.wet_tenacity_loss_percent[0],
                self.fiber_properties.wet_tenacity_loss_percent[1],
                self.fiber_properties.early_dry_tenacity_g_per_den[0],
                self.fiber_properties.early_dry_tenacity_g_per_den[1],
            ],
        )?;
        check_prop(
            "poly1d.rayon.nbs361_tensile_elongation",
            &self.fiber_properties.nbs361_tenacity_and_stretch,
        )?;
        check_prop(
            "poly1d.rayon.thiocyanate_separation",
            &self.fiber_properties.ca_thiocyanate_separation,
        )?;
        Ok(self)
    }
}

pub fn sourced(ledger: &Ledger) -> Result<SourcedData, CelluloseError> {
    let parsed: SourcedData = toml::from_str(TABLES_TOML).map_err(|e| bad(e.to_string()))?;
    parsed.check(ledger)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodCompSettings {
    pub moisture_fraction: f64,
    pub ash_fraction_dry: f64,
    pub cellulose_fraction_dry: f64,
    pub lignin_hemicellulose_fraction_dry: f64,
    pub lignin_c_wt_pct: f64,
    pub lignin_h_wt_pct: f64,
    pub lignin_o_wt_pct: f64,
    pub resin_extractives_dry: f64,
    pub charcoal_carbon_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WoodTableSettings {
    pub broadleaf: WoodCompSettings,
    pub conifer: WoodCompSettings,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PulpSettings {
    pub sulfite_combined_so2_min_wt_pct: f64,
    pub sulfite_ca_hso3_excess_factor: f64,
    pub soda_naoh_charge_fraction_dry: f64,
    pub bleach_available_cl2_fraction: f64,
    pub dissolving_alkali_extract_fraction: f64,
    pub dissolving_alpha_cellulose_purity: f64,
    pub unbleached_dp: f64,
    pub dissolving_dp: f64,
    pub unbleached_moisture_fraction: f64,
    pub dissolving_moisture_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cs2Settings {
    pub retort_s_yield: f64,
    pub retort_c_efficiency: f64,
    pub electric_s_yield: f64,
    pub electric_c_efficiency: f64,
    pub electric_kwh_per_kg: f64,
    pub retort_min_temp_k: f64,
    pub retort_max_temp_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViscoseSettings {
    pub steep_naoh_wt_pct: f64,
    pub pressed_crumb_to_dry_pulp_mass: f64,
    pub pressed_naoh_wt_pct: f64,
    pub pressed_cellulose_wt_pct: f64,
    pub target_spinning_dp: f64,
    pub aging_ref_temp_k: f64,
    pub aging_rate_per_hour: f64,
    pub cs2_charge_min_ratio_cell: f64,
    pub cs2_charge_opt_ratio_cell: f64,
    pub cs2_charge_max_ratio_cell: f64,
    pub xanthate_initial_ds_at_opt: f64,
    pub dope_target_cellulose_wt_pct: f64,
    pub dope_target_naoh_wt_pct: f64,
    pub ripen_ref_temp_k: f64,
    pub ripen_rate_per_hour: f64,
    pub spinnable_ds_min: f64,
    pub spinnable_ds_max: f64,
    pub gel_ds_threshold: f64,
    pub spin_h2so4_min_wt_pct: f64,
    pub spin_na2so4_min_wt_pct: f64,
    pub spin_stretch_min_pct: f64,
    pub spin_stretch_opt_pct: f64,
    pub spin_stretch_max_pct: f64,
    pub cellophane_glycerin_bath_wt_pct: f64,
    pub cellophane_retained_glycerin_dry: f64,
    pub cellophane_moisture_fraction: f64,
    pub rayon_moisture_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuprammoniumSettings {
    pub cuoh2_per_cellulose_kg: f64,
    pub ammonia_nh3_per_cellulose_kg: f64,
    pub dope_cellulose_wt_pct: f64,
    pub stretch_factor_min: f64,
    pub stretch_factor_opt: f64,
    pub stretch_factor_max: f64,
    pub base_cu_recovery: f64,
    pub extra_vat_cu_recovery: f64,
    pub base_nh3_recovery: f64,
    pub extra_vat_nh3_recovery: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeSettings {
    pub charge_kg: [f64; 2],
    pub sample_kg: [f64; 2],
    pub temperature_k: [f64; 2],
    pub hours: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstrumentSettings {
    pub balance_resolution_kg: f64,
    pub balance_random_kg: f64,
    pub thermometer_resolution_k: f64,
    pub thermometer_random_k: f64,
    pub tenacity_resolution_g_den: f64,
    pub tenacity_random_g_den: f64,
    pub elongation_resolution_pct: f64,
    pub elongation_random_pct: f64,
    pub viscosity_resolution_s: f64,
    pub viscosity_random_s: f64,
    pub salt_index_resolution: f64,
    pub salt_index_random: f64,
    pub density_resolution: f64,
    pub density_random: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchSettings {
    pub broadleaf_wood_kg: f64,
    pub conifer_wood_kg: f64,
    pub charcoal_kg: f64,
    pub sulfur_kg: f64,
    pub limestone_kg: f64,
    pub naoh_kg: f64,
    pub h2so4_kg: f64,
    pub na2so4_kg: f64,
    pub znso4_kg: f64,
    pub glucose_kg: f64,
    pub na2s_kg: f64,
    pub bleaching_powder_kg: f64,
    pub glycerin_kg: f64,
    pub cuoh2_kg: f64,
    pub cuso4_kg: f64,
    pub ammonia_aq_kg: f64,
    pub ca_thiocyanate_kg: f64,
    pub water_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeSettings {
    pub pour_s: f64,
    pub weigh_s: f64,
    pub make_cs2_s: f64,
    pub cook_pulp_s: f64,
    pub purify_pulp_s: f64,
    pub steep_age_s: f64,
    pub xanthate_s: f64,
    pub dissolve_ripen_s: f64,
    pub spin_viscose_s: f64,
    pub cast_cellophane_s: f64,
    pub prepare_cupra_s: f64,
    pub spin_cupra_s: f64,
    pub measure_dope_s: f64,
    pub measure_tensile_s: f64,
    pub measure_density_s: f64,
    pub test_identify_s: f64,
    pub observe_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    classification: String,
    pub wood: WoodTableSettings,
    pub pulp: PulpSettings,
    pub cs2: Cs2Settings,
    pub viscose: ViscoseSettings,
    pub cuprammonium: CuprammoniumSettings,
    pub ranges: RangeSettings,
    pub instruments: InstrumentSettings,
    pub bench: BenchSettings,
    pub time: TimeSettings,
}

impl Settings {
    fn check(self) -> Result<Self, CelluloseError> {
        if self.schema_version != 1 || self.classification != "provisional" {
            return Err(bad("cellulose settings header"));
        }
        Ok(self)
    }
}

pub fn settings() -> Result<&'static Settings, CelluloseError> {
    static CACHE: OnceLock<Result<Settings, String>> = OnceLock::new();
    match CACHE.get_or_init(|| {
        toml::from_str::<Settings>(SETTINGS_TOML)
            .map_err(|e| e.to_string())
            .and_then(|s| s.check().map_err(|e| e.to_string()))
    }) {
        Ok(s) => Ok(s),
        Err(e) => Err(bad(e.clone())),
    }
}
