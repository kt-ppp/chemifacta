//! Settings of `data/elec/nickel-iron.toml` (provisional, with the values read from a source marked there).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const NICKEL_IRON_SOURCE: &str = include_str!("../../../../../data/elec/nickel-iron.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub chemistry: Chemistry,
    pub electrodes: Electrodes,
    pub hydroxide: Hydroxide,
    pub bench: Bench,
    pub assay: Assay,
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub minimum_potash_mass_fraction: f64,
    pub maximum_potash_mass_fraction: f64,
    pub minimum_water_per_positive: f64,
    pub maximum_discharge_per_hour: f64,
    pub maximum_charge_per_hour: f64,
    pub max_run_s: f64,
    pub max_substep_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chemistry {
    pub emf_v: f64,
    pub nickel_hydroxide_formation_enthalpy_j_per_mol: f64,
    pub nickelic_hydroxide_formation_enthalpy_j_per_mol: f64,
    pub ferrous_hydroxide_formation_enthalpy_j_per_mol: f64,
    pub usable_nickel_share: f64,
    pub usable_iron_share: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Electrodes {
    pub resistance_ohm_ah: f64,
    pub conductor_reference_share: f64,
    pub conductor_threshold_share: f64,
    pub conductor_exponent: f64,
    pub exchange_current_a_per_ah: f64,
    pub exhaustion_scale_v: f64,
    pub exhaustion_limit: f64,
    pub charge_share: f64,
    pub charge_share_exponent: f64,
    pub gassing_rise_v: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hydroxide {
    pub dissolve_s: f64,
    pub precipitate_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub ore_kg: f64,
    pub ore_millerite: f64,
    pub ore_pyrite: f64,
    pub iron_flux_kg: f64,
    pub limestone_kg: f64,
    pub silica_kg: f64,
    pub charcoal_kg: f64,
    pub acid_water_kg: f64,
    pub acid_kg: f64,
    pub soda_water_kg: f64,
    pub soda_kg: f64,
    pub potash_water_kg: f64,
    pub potash_kg: f64,
    pub iron_kg: f64,
    pub hydroxide_kg: f64,
    pub graphite_kg: f64,
    pub nickel_flake_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub assemble_s: f64,
    pub run_setup_s: f64,
    pub assay_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub resolution: f64,
    pub half_width: f64,
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(NICKEL_IRON_SOURCE)
            .map_err(|e| Error::Data(format!("nickel-iron.toml: {e}")))?;
        if p.schema_version != 1 || p.classification != "provisional" {
            return Err(Error::Data(
                "nickel-iron.toml: unsupported schema or classification".into(),
            ));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
