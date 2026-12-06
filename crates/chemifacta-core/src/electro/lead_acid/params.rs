//! Settings of `data/elec/lead-acid.toml` (provisional, with the values read from a source marked there).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const LEAD_ACID_SOURCE: &str = include_str!("../../../../../data/elec/lead-acid.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub electrolyte: Electrolyte,
    pub plates: Plates,
    pub side_reactions: SideReactions,
    pub bench: Bench,
    pub assay: Assay,
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub minimum_molality: f64,
    pub maximum_molality: f64,
    pub max_current_a: f64,
    pub max_run_s: f64,
    pub max_substep_s: f64,
    pub max_steps: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Electrolyte {
    pub density_20c: Vec<[f64; 2]>,
    pub gravity_per_k: f64,
    pub conductivity_18c: Vec<[f64; 2]>,
    pub conductivity_per_k: f64,
    pub bisulfate_log10_k_association_25: f64,
    pub bisulfate_enthalpy_j_per_mol: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plates {
    pub sheet_active_fraction: f64,
    pub positive_exchange_current_a_per_m2: f64,
    pub negative_exchange_current_a_per_m2: f64,
    pub pasted_plate_roughness: f64,
    pub minimum_area_share: f64,
    pub plate_resistance_ohm_m2: f64,
    pub separator_factor: f64,
    pub utilisation_at_five_hour_rate: f64,
    pub rate_exponent: f64,
    pub maximum_utilisation: f64,
    pub exhaustion_scale_v: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideReactions {
    pub hydrogen_exchange_current_a_per_m2: f64,
    pub oxygen_exchange_current_a_per_m2: f64,
    pub charge_transfer_coefficient: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub plate_outline_m2: f64,
    pub default_gap_m: f64,
    pub minimum_gap_m: f64,
    pub maximum_gap_m: f64,
    pub water_kg: f64,
    pub oil_of_vitriol_kg: f64,
    pub lead_sheet_kg: f64,
    pub litharge_kg: f64,
    pub oil_of_vitriol_h2so4_mass_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub gravity_resolution: f64,
    pub gravity_half_width: f64,
    pub acid_resolution: f64,
    pub acid_half_width: f64,
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub prepare_acid_s: f64,
    pub paste_s: f64,
    pub assemble_s: f64,
    pub heat_s: f64,
    pub read_s: f64,
    pub assay_acid_s: f64,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(LEAD_ACID_SOURCE)
            .map_err(|e| Error::Data(format!("lead-acid.toml: {e}")))?;
        if p.schema_version != 1 || p.classification != "provisional" {
            return Err(Error::Data(
                "lead-acid.toml: unsupported schema or classification".into(),
            ));
        }
        let e = &p.electrolyte;
        let sorted = |t: &[[f64; 2]]| t.len() >= 2 && t.windows(2).all(|w| w[0][0] < w[1][0]);
        if !(sorted(&e.density_20c) && sorted(&e.conductivity_18c)) {
            return Err(Error::Data("lead-acid.toml: a table is not sorted".into()));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
