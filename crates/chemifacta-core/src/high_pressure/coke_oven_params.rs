//! Model constants of `data/hp/hp1f2b.toml` (HP1f-2b).

use std::sync::OnceLock;

use serde::Deserialize;

use super::{HpError, data_error};

pub const HP1F2B_SOURCE: &str = include_str!("../../../../data/hp/hp1f2b.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CokeOvenParams {
    pub schema_version: u32,
    pub equilibrium: Equilibrium,
    pub water_wash: WaterWash,
    pub ammonia_wash: AmmoniaWash,
    pub cold_box: ColdBox,
    pub timing: Timing,
    pub bench: Bench,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equilibrium {
    pub kij_hydrogen_nitrogen: f64,
    pub kij_hydrogen_methane: f64,
    pub kij_hydrogen_carbon_monoxide: f64,
    pub kij_nitrogen_oxygen: f64,
    pub minimum_temperature_k: f64,
    pub maximum_temperature_k: f64,
    pub minimum_pressure_pa: f64,
    pub maximum_pressure_pa: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterWash {
    pub stages: u32,
    pub minimum_pressure_pa: f64,
    pub maximum_pressure_pa: f64,
    pub minimum_water_k: f64,
    pub maximum_water_k: f64,
    pub compressor_stages: u32,
    pub hydrogen_nitrogen_loss_factor: f64,
    pub pump_efficiency: f64,
    pub turbine_recovery: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniaWash {
    pub solution_ammonia_mass_fraction: f64,
    pub ammonia_per_co2_mol: f64,
    pub ammonia_per_h2s_mol: f64,
    pub removal_efficiency: f64,
    pub regeneration_steam_kg_per_kg_solution: f64,
    pub minimum_temperature_k: f64,
    pub maximum_temperature_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColdBox {
    pub maximum_carbon_dioxide_fraction: f64,
    pub maximum_water_fraction: f64,
    pub maximum_hydrogen_sulfide_fraction: f64,
    pub maximum_ammonia_fraction: f64,
    pub ethylene_minimum_k: f64,
    pub ethylene_maximum_k: f64,
    pub methane_minimum_k: f64,
    pub methane_maximum_k: f64,
    pub wash_minimum_k: f64,
    pub wash_maximum_k: f64,
    pub minimum_wash_stages: usize,
    pub maximum_wash_stages: usize,
    pub tolerance: f64,
    pub maximum_iterations: usize,
    pub minimum_warm_approach_k: f64,
    pub leak_reference_j_per_mol: f64,
    pub leak_reference_flow_mol_s: f64,
    pub leak_flow_exponent: f64,
    pub minimum_flow_mol_s: f64,
    pub maximum_flow_mol_s: f64,
    pub profile_steps: usize,
    pub expander_efficiency: f64,
    pub expander_outlet_pa: f64,
    pub precool_k: f64,
    pub refrigeration_cop: f64,
    pub product_pressure_pa: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub water_wash_s: f64,
    pub ammonia_wash_s: f64,
    pub separate_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub coke_oven_gas_mol: f64,
    pub ammonia_water_kg: f64,
    pub liquid_nitrogen_mol: f64,
    pub reference_coal_sample: String,
}

pub fn coke_oven_params() -> Result<&'static CokeOvenParams, HpError> {
    static P: OnceLock<Result<CokeOvenParams, HpError>> = OnceLock::new();
    P.get_or_init(|| {
        let p: CokeOvenParams = toml::from_str(HP1F2B_SOURCE).map_err(data_error)?;
        if p.schema_version != 1
            || p.water_wash.stages == 0
            || p.cold_box.minimum_wash_stages == 0
            || p.cold_box.minimum_wash_stages > p.cold_box.maximum_wash_stages
        {
            return Err(data_error("hp1f2b.toml"));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
