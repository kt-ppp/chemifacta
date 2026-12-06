//! Settings of `data/silicon/silicon.toml` (provisional, with the values read from a source marked there).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const SILICON_SOURCE: &str = include_str!("../../../../data/silicon/silicon.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub furnace: Furnace,
    pub nbs: Nbs,
    pub usgs: Usgs,
    pub chlorination: Chlorination,
    pub assay: Assay,
    pub rectify: Rectify,
    pub bench: BenchParams,
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub charge_min_kg: f64,
    pub charge_max_kg: f64,
    pub power_min_w: f64,
    pub power_max_w: f64,
    pub run_max_s: f64,
    pub operating_min_k: f64,
    pub operating_max_k: f64,
    pub reactor_min_k: f64,
    pub reactor_max_k: f64,
    pub reactor_max_s: f64,
    pub trap_min_k: f64,
    pub trap_max_k: f64,
    pub reagent_min_kg: f64,
    pub vapour_min_k: f64,
    pub vapour_max_k: f64,
    pub stages_min: usize,
    pub stages_max: usize,
    pub reflux_min: f64,
    pub reflux_max: f64,
    pub heater_min_w: f64,
    pub heater_max_w: f64,
    pub condenser_min_k: f64,
    pub condenser_max_k: f64,
    pub feed_min_kg: f64,
    pub feed_max_kg: f64,
    pub max_steps: usize,
    pub assay_min_k: f64,
    pub assay_max_k: f64,
    pub assay_max_s: f64,
    pub sample_min_kg: f64,
    pub sample_max_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Furnace {
    pub loss_w: f64,
    pub loss_w_per_k: f64,
    pub lining_j_per_k: f64,
    pub gas_exit_k: f64,
    pub tap_k: f64,
    pub sio_loss_at_1900: f64,
    pub sio_loss_per_100k: f64,
    pub sio_loss_max: f64,
    pub carbide_ratio_start: f64,
    pub carbide_ratio_full: f64,
    pub carbide_change_k: f64,
    pub carbide_change_width_k: f64,
    pub electrode_kg_per_kwh: f64,
    pub reduced_fe2o3: f64,
    pub reduced_al2o3: f64,
    pub reduced_cao: f64,
    pub reduced_b2o3: f64,
    pub reduced_p2o5: f64,
}

/// NBS Technical Note 270-3 rows (kcal/mol, cal/(deg mol)), 298.15 K.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nbs {
    pub cal_j: f64,
    pub sic_beta_hf_kcal: f64,
    pub sic_beta_gf_kcal: f64,
    pub sic_beta_s_cal: f64,
    pub sic_beta_cp_cal: f64,
    pub sicl4_liq_hf: f64,
    pub sicl4_liq_gf: f64,
    pub sicl4_liq_s: f64,
    pub sicl4_liq_cp: f64,
    pub sicl4_gas_hf: f64,
    pub sicl4_gas_gf: f64,
    pub sicl4_gas_s: f64,
    pub sicl4_gas_cp: f64,
    pub sihcl3_liq_hf: f64,
    pub sihcl3_liq_gf: f64,
    pub sihcl3_liq_s: f64,
    pub sihcl3_gas_hf: f64,
    pub sihcl3_gas_gf: f64,
    pub sihcl3_gas_s: f64,
    pub sihcl3_gas_cp: f64,
    pub bcl3_liq_hf: f64,
    pub bcl3_liq_gf: f64,
    pub bcl3_liq_s: f64,
    pub bcl3_liq_cp: f64,
    pub bcl3_gas_hf: f64,
    pub bcl3_gas_gf: f64,
    pub bcl3_gas_s: f64,
    pub bcl3_gas_cp: f64,
    pub pcl3_liq_hf: f64,
    pub pcl3_liq_gf: f64,
    pub pcl3_liq_s: f64,
    pub pcl3_gas_hf: f64,
    pub pcl3_gas_gf: f64,
    pub pcl3_gas_s: f64,
    pub pcl3_gas_cp: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usgs {
    pub sio_hf_298_kj: f64,
    pub sio_gf_298_kj: f64,
    pub sio_s_298: f64,
    pub sio_cp_298: f64,
    pub sio_hot_t: Vec<f64>,
    pub sio_hot_h_over_t: Vec<f64>,
    pub hcl_hf_298_kj: f64,
    pub hcl_s_298: f64,
    pub hcl_cp_298: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chlorination {
    pub rate_hcl_per_s: f64,
    pub rate_cl2_per_s: f64,
    pub rate_ref_k: f64,
    pub activation_j_per_mol: f64,
    pub impurity_share: f64,
    pub entrained_fraction: f64,
    pub carbide_inert: bool,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub rate_per_s: f64,
    pub rate_ref_k: f64,
    pub activation_j_per_mol: f64,
    pub rate_ref_oh_mol_per_kg: f64,
    pub oh_excess: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rectify {
    pub stage_holdup_mol: f64,
    pub drum_holdup_mol: f64,
    pub pot_minimum_mol: f64,
    pub heater_efficiency: f64,
    pub time_step_fraction: f64,
    pub max_step_s: f64,
    pub pressure_pa: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchParams {
    pub quartz_kg: f64,
    pub quartz_sio2: f64,
    pub quartz_al2o3: f64,
    pub quartz_fe2o3: f64,
    pub quartz_cao: f64,
    pub quartz_b2o3: f64,
    pub quartz_p2o5: f64,
    pub sand_kg: f64,
    pub sand_sio2: f64,
    pub sand_al2o3: f64,
    pub sand_fe2o3: f64,
    pub sand_cao: f64,
    pub sand_b2o3: f64,
    pub sand_p2o5: f64,
    pub coke_kg: f64,
    pub coke_carbon: f64,
    pub coke_sio2: f64,
    pub coke_al2o3: f64,
    pub coke_fe2o3: f64,
    pub coke_cao: f64,
    pub coke_b2o3: f64,
    pub coke_p2o5: f64,
    pub charcoal_kg: f64,
    pub charcoal_carbon: f64,
    pub charcoal_sio2: f64,
    pub charcoal_al2o3: f64,
    pub charcoal_fe2o3: f64,
    pub charcoal_cao: f64,
    pub charcoal_b2o3: f64,
    pub charcoal_p2o5: f64,
    pub lye_kg: f64,
    pub lye_naoh_mol_per_kg_water: f64,
    pub hcl_kg: f64,
    pub chlorine_kg: f64,
    pub furnace_kwh_resolution: f64,
    pub furnace_kwh_half_width: f64,
    pub gas_resolution: f64,
    pub gas_half_width: f64,
    pub chloride_resolution: f64,
    pub chloride_half_width: f64,
    pub head_resolution: f64,
    pub head_half_width: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub furnace_overhead_s: f64,
    pub assay_overhead_s: f64,
    pub chlorinate_overhead_s: f64,
    pub rectify_overhead_s: f64,
    pub analyse_s: f64,
}

impl Params {
    fn check(&self) -> Result<(), Error> {
        if self.schema_version != 1 {
            return Err(Error::Data(
                "silicon settings: unknown schema_version".into(),
            ));
        }
        let u = &self.usgs;
        if u.sio_hot_t.len() != u.sio_hot_h_over_t.len()
            || u.sio_hot_t.windows(2).any(|w| w[1] <= w[0])
        {
            return Err(Error::Data(
                "silicon settings: SiO table not ascending".into(),
            ));
        }
        let b = &self.bench;
        let sums = [
            (
                "quartz",
                b.quartz_sio2
                    + b.quartz_al2o3
                    + b.quartz_fe2o3
                    + b.quartz_cao
                    + b.quartz_b2o3
                    + b.quartz_p2o5,
            ),
            (
                "sand",
                b.sand_sio2 + b.sand_al2o3 + b.sand_fe2o3 + b.sand_cao + b.sand_b2o3 + b.sand_p2o5,
            ),
            (
                "coke",
                b.coke_carbon
                    + b.coke_sio2
                    + b.coke_al2o3
                    + b.coke_fe2o3
                    + b.coke_cao
                    + b.coke_b2o3
                    + b.coke_p2o5,
            ),
            (
                "charcoal",
                b.charcoal_carbon
                    + b.charcoal_sio2
                    + b.charcoal_al2o3
                    + b.charcoal_fe2o3
                    + b.charcoal_cao
                    + b.charcoal_b2o3
                    + b.charcoal_p2o5,
            ),
        ];
        for (name, s) in sums {
            if (s - 1.0).abs() > 1e-6 {
                return Err(Error::Data(format!(
                    "silicon settings: {name} fractions sum to {s}"
                )));
            }
        }
        Ok(())
    }
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(SILICON_SOURCE)
            .map_err(|e| Error::Data(format!("silicon settings: {e}")))?;
        p.check()?;
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
