//! Settings of `data/elec/leclanche.toml` (provisional, with the values read from a source marked there).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const LECLANCHE_SOURCE: &str = include_str!("../../../../../data/elec/leclanche.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub chemistry: Chemistry,
    pub electrodes: Electrodes,
    pub local_action: LocalAction,
    pub bench: Bench,
    pub assay: Assay,
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub minimum_ammonium_molality: f64,
    pub maximum_ammonium_molality: f64,
    pub maximum_zinc_molality: f64,
    pub spent_ammonium_molality: f64,
    pub minimum_water_per_dry_mix: f64,
    pub minimum_load_ohm: f64,
    pub maximum_load_ohm: f64,
    pub max_run_s: f64,
    pub max_substep_s: f64,
    pub max_steps: usize,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chemistry {
    pub diammine_formation_enthalpy_j_per_mol: f64,
    pub paste_ph: f64,
    pub paste_ph_reference_ammonium_molality: f64,
    pub zinc_activity_floor: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Electrodes {
    pub zinc_area_m2: f64,
    pub mix_thickness_m: f64,
    pub lining_thickness_m: f64,
    pub usable_manganese_share: f64,
    pub surface_share: f64,
    pub recovery_time_s: f64,
    pub reduced_surface_drop_v: f64,
    pub exhaustion_scale_v: f64,
    pub exhaustion_limit: f64,
    pub zinc_exchange_current_a_per_m2: f64,
    pub manganese_exchange_current_a_per_m2: f64,
    pub minimum_area_share: f64,
    pub mix_resistivity_ohm_m: f64,
    pub carbon_reference_share: f64,
    pub carbon_threshold_share: f64,
    pub carbon_exponent: f64,
    pub paste_conductivity_s_per_m: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalAction {
    pub base_mol_per_m2_s: f64,
    pub iron_factor_per_mass_fraction: f64,
    pub activation_j_per_mol: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub water_kg: f64,
    pub sal_ammoniac_kg: f64,
    pub zinc_chloride_kg: f64,
    pub zinc_kg: f64,
    pub carbon_kg: f64,
    pub ore_kg: f64,
    pub ore_manganese_dioxide: f64,
    pub ore_ferric_oxide: f64,
    pub ferruginous_ore_kg: f64,
    pub ferruginous_manganese_dioxide: f64,
    pub ferruginous_ferric_oxide: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub resolution: f64,
    pub half_width: f64,
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub prepare_liquor_s: f64,
    pub assemble_s: f64,
    pub run_setup_s: f64,
    pub assay_s: f64,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(LECLANCHE_SOURCE)
            .map_err(|e| Error::Data(format!("leclanche.toml: {e}")))?;
        if p.schema_version != 1 || p.classification != "provisional" {
            return Err(Error::Data(
                "leclanche.toml: unsupported schema or classification".into(),
            ));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
