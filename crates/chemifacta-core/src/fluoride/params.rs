//! The settings and data of `data/elec/fluoride.toml`.

use std::sync::OnceLock;

use serde::Deserialize;

use super::Error;
use crate::bayer::params::Rate;

pub const FLUORIDE_SOURCE: &str = include_str!("../../../../data/elec/fluoride.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enthalpy {
    pub fluorite_j: f64,
    pub sulfuric_acid_liquid_j: f64,
    pub anhydrite_j: f64,
    pub hydrogen_fluoride_gas_j: f64,
    pub hydrogen_fluoride_acid_j: f64,
    pub silica_j: f64,
    pub silicon_tetrafluoride_j: f64,
    pub water_liquid_j: f64,
    pub water_gas_j: f64,
    pub calcite_j: f64,
    pub carbon_dioxide_j: f64,
    pub alumina_j: f64,
    pub sodium_carbonate_j: f64,
    pub cryolite_j: f64,
    pub aluminium_fluoride_j: f64,
    pub alumina_g_j: f64,
    pub aluminium_fluoride_g_j: f64,
    pub hydrogen_fluoride_gas_g_j: f64,
    pub water_gas_g_j: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub generator_min_k: f64,
    pub generator_max_k: f64,
    pub acid_min: f64,
    pub product_acid_max: f64,
    pub tube_min_k: f64,
    pub tube_max_k: f64,
    pub minimum_s: f64,
    pub maximum_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinetics {
    pub generation: Rate,
    pub fluorination: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Process {
    pub absorber_efficiency: f64,
    pub alumina_dissolved: f64,
    pub cryolite_solubility: f64,
    pub sodium_fluoride_solubility: f64,
    pub wash_water_per_kg: f64,
    pub cake_moisture: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fluorspar {
    pub silica: f64,
    pub calcite: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeatData {
    pub solid_j_per_kg_k: f64,
    pub acid_j_per_kg_k: f64,
    pub gas_j_per_kg_k: f64,
    pub water_latent_j_per_kg: f64,
    pub furnace_efficiency: f64,
    pub hold_w_per_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Works {
    pub generator_k: f64,
    pub generator_s: f64,
    pub acid_strength: f64,
    pub acid_excess: f64,
    pub tube_k: f64,
    pub tube_min_k: f64,
    pub tube_max_k: f64,
    pub tube_s: f64,
    pub absorber_water_per_kg_spar: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchStocks {
    pub fluorspar_kg: f64,
    pub sulfuric_acid_kg: f64,
    pub sulfuric_acid_strength: f64,
    pub water_kg: f64,
    pub alumina_kg: f64,
    pub soda_ash_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub generate_handling_s: f64,
    pub precipitate_s: f64,
    pub tube_handling_s: f64,
    pub assay_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
    pub fraction_resolution: f64,
    pub fraction_half_width: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub enthalpy: Enthalpy,
    pub validity: Validity,
    pub kinetics: Kinetics,
    pub process: Process,
    pub fluorspar: Fluorspar,
    pub heat: HeatData,
    pub works: Works,
    pub bench: BenchStocks,
    pub timing: Timing,
    pub assay: Assay,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(FLUORIDE_SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let v = &p.validity;
        let w = &p.works;
        let share = |x: f64| x > 0.0 && x <= 1.0;
        let ok = p.schema_version == 1
            && v.generator_min_k <= w.generator_k
            && w.generator_k <= v.generator_max_k
            && v.tube_min_k <= w.tube_min_k
            && w.tube_min_k <= w.tube_k
            && w.tube_k <= w.tube_max_k
            && w.tube_max_k <= v.tube_max_k
            && (v.minimum_s..=v.maximum_s).contains(&w.generator_s)
            && (v.minimum_s..=v.maximum_s).contains(&w.tube_s)
            && v.acid_min <= w.acid_strength
            && w.acid_strength < 1.0
            && w.acid_excess >= 1.0
            && share(p.process.absorber_efficiency)
            && share(p.process.alumina_dissolved)
            && share(p.heat.furnace_efficiency)
            && p.fluorspar.silica >= 0.0
            && p.fluorspar.calcite >= 0.0
            && p.fluorspar.silica + p.fluorspar.calcite < 0.5;
        if ok {
            Ok(p)
        } else {
            Err(Error::Data("invalid fluoride settings".into()))
        }
    })
    .as_ref()
    .map_err(Clone::clone)
}
