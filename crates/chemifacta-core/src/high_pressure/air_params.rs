//! Model constants of `data/hp/hp1f2.toml` (HP1f-2a).

use std::sync::OnceLock;

use serde::Deserialize;

use super::{HpError, data_error};

pub const HP1F2_SOURCE: &str = include_str!("../../../../data/hp/hp1f2.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirParams {
    pub schema_version: u32,
    pub equilibrium: Equilibrium,
    pub cold_box: ColdBox,
    pub expander: Expander,
    pub pretreatment: Pretreatment,
    pub column: Column,
    pub timing: Timing,
    pub bench: Bench,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equilibrium {
    pub kij_nitrogen_oxygen: f64,
    pub fit_isotherms_c: Vec<f64>,
    pub minimum_temperature_k: f64,
    pub maximum_pressure_pa: f64,
    pub maximum_nitrogen_reduced_temperature: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColdBox {
    pub minimum_warm_approach_k: f64,
    pub maximum_warm_approach_k: f64,
    pub leak_reference_j_per_mol: f64,
    pub leak_reference_flow_mol_s: f64,
    pub leak_flow_exponent: f64,
    pub cold_end_approach_k: f64,
    pub minimum_flow_mol_s: f64,
    pub maximum_flow_mol_s: f64,
    pub profile_steps: usize,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expander {
    pub isentropic_efficiency: f64,
    pub work_recovery: f64,
    pub minimum_fraction: f64,
    pub maximum_fraction: f64,
    pub minimum_inlet_k: f64,
    pub maximum_inlet_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pretreatment {
    pub precool_k: f64,
    pub refrigeration_cop: f64,
    pub caustic_mol_per_co2: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub minimum_stages: usize,
    pub maximum_stages: usize,
    pub single_pressure_pa: f64,
    pub lower_pressure_pa: f64,
    pub upper_pressure_pa: f64,
    pub minimum_pressure_pa: f64,
    pub maximum_lower_pressure_pa: f64,
    pub minimum_condenser_approach_k: f64,
    pub lower_reflux_fraction: f64,
    pub single_boil_up: f64,
    pub tolerance: f64,
    pub maximum_iterations: usize,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub liquefy_s: f64,
    pub distill_s: f64,
    pub separate_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub dewar_l: f64,
    pub caustic_soda_kg: f64,
    pub maximum_air_mol: f64,
    /// [provisional] liquid air, mol per litre of the Dewar (0.87 kg/L).
    pub liquid_mol_per_l: f64,
    /// Steps of the still's Rayleigh integration.
    pub still_steps: usize,
}

pub fn air_params() -> Result<&'static AirParams, HpError> {
    static P: OnceLock<Result<AirParams, HpError>> = OnceLock::new();
    P.get_or_init(|| {
        let p: AirParams = toml::from_str(HP1F2_SOURCE).map_err(data_error)?;
        if p.schema_version != 1
            || p.column.minimum_stages == 0
            || p.column.minimum_stages > p.column.maximum_stages
            || !(0.0 < p.column.lower_reflux_fraction && p.column.lower_reflux_fraction < 1.0)
        {
            return Err(data_error("hp1f2.toml"));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
