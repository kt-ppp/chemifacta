//! The settings and data of `data/elec/bayer.toml`.

use std::sync::OnceLock;

use serde::Deserialize;

use super::Error;

pub const BAYER_SOURCE: &str = include_str!("../../../../data/elec/bayer.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solubility {
    pub gibbsite_log_k: f64,
    pub gibbsite_delta_h_kcal: f64,
    pub aluminate_analytic: [f64; 4],
    pub water_analytic: [f64; 6],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enthalpy {
    pub gibbsite_j: f64,
    pub boehmite_j: f64,
    pub aluminate_j: f64,
    pub hydroxide_j: f64,
    pub water_liquid_j: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub digestion_min_k: f64,
    pub digestion_max_k: f64,
    pub precipitation_min_k: f64,
    pub precipitation_max_k: f64,
    pub calcination_min_k: f64,
    pub calcination_max_k: f64,
    pub caustic_min_molal: f64,
    pub caustic_max_molal: f64,
    pub digestion_max_s: f64,
    pub precipitation_max_s: f64,
    pub calcination_max_s: f64,
    pub wash_stages_max: u8,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rate {
    pub time_s: f64,
    pub at_k: f64,
    pub activation_j: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinetics {
    pub gibbsite: Rate,
    pub boehmite: Rate,
    pub kaolinite: Rate,
    pub precipitation: Rate,
    pub reference_seed: f64,
    pub calcination: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mud {
    pub held_water_per_kg_solid: f64,
    pub wash_water_per_held: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heat {
    pub liquor_j_per_kg_k: f64,
    pub solid_j_per_kg_k: f64,
    pub water_latent_j_per_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Circuit {
    pub digestion_k: f64,
    pub digestion_min_k: f64,
    pub digestion_max_k: f64,
    pub digestion_s: f64,
    pub caustic_molal: f64,
    pub pregnant_ratio: f64,
    pub saturation_approach: f64,
    pub precipitation_k: f64,
    pub precipitation_s: f64,
    pub seed_per_kg_water: f64,
    pub calcination_k: f64,
    pub calcination_s: f64,
    pub wash_stages: u8,
    pub heat_recovery: f64,
    pub evaporation_economy: f64,
    pub boiler_efficiency: f64,
    pub kiln_efficiency: f64,
    pub cake_moisture: f64,
    pub cooling_rise_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchStocks {
    pub bauxite_kg: f64,
    pub caustic_soda_kg: f64,
    pub water_kg: f64,
    pub seed_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub prepare_s: f64,
    pub digest_handling_s: f64,
    pub wash_stage_s: f64,
    pub precipitate_handling_s: f64,
    pub calcine_handling_s: f64,
    pub assay_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
    pub fraction_resolution: f64,
    pub fraction_half_width: f64,
    pub molal_resolution: f64,
    pub molal_half_width: f64,
    pub ratio_resolution: f64,
    pub ratio_half_width: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub solubility: Solubility,
    pub enthalpy: Enthalpy,
    pub validity: Validity,
    pub kinetics: Kinetics,
    pub mud: Mud,
    pub heat: Heat,
    pub works: Circuit,
    pub bench: BenchStocks,
    pub timing: Timing,
    pub assay: Assay,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(BAYER_SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let w = &p.works;
        let ok = p.schema_version == 1
            && p.validity.digestion_min_k < p.validity.digestion_max_k
            && p.validity.digestion_min_k <= w.digestion_min_k
            && w.digestion_min_k <= w.digestion_k
            && w.digestion_k <= w.digestion_max_k
            && w.digestion_max_k <= p.validity.digestion_max_k
            && (1..=p.validity.wash_stages_max).contains(&w.wash_stages)
            && p.mud.held_water_per_kg_solid > 0.0
            && p.mud.wash_water_per_held > 0.0
            && w.evaporation_economy >= 1.0
            && w.boiler_efficiency > 0.0
            && w.boiler_efficiency <= 1.0
            && w.kiln_efficiency > 0.0
            && w.kiln_efficiency <= 1.0
            && (0.0..1.0).contains(&w.heat_recovery);
        if ok {
            Ok(p)
        } else {
            Err(Error::Data("invalid Bayer process settings".into()))
        }
    })
    .as_ref()
    .map_err(Clone::clone)
}
