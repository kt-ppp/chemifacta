//! Settings of `data/metallurgy/copper-wet.toml` (all provisional).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const COPPER_WET_SOURCE: &str = include_str!("../../../../data/metallurgy/copper-wet.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub grind: Grinds,
    pub iron: Iron,
    pub cement_copper: CementCopper,
    pub leach: Leach,
    pub cementation: Cementation,
    pub separation: Separation,
    pub bench: Bench,
    pub assay: Assay,
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub max_substep_s: f64,
    pub min_substep_s: f64,
    pub step_fraction: f64,
    pub respeciate_share: f64,
    pub max_run_s: f64,
    pub max_tank_kg: f64,
    pub atacamite_density_kg_per_m3: f64,
    pub iron_density_kg_per_m3: f64,
    pub copper_density_kg_per_m3: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grinds {
    pub lump_diameter_m: f64,
    pub crushed_diameter_m: f64,
    pub ground_diameter_m: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Iron {
    pub lump_diameter_m: f64,
    pub sheet_thickness_m: f64,
    pub powder_diameter_m: f64,
    pub coarse_fines_share: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CementCopper {
    pub diameter_m: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leach {
    pub rate_m_per_s: f64,
    pub activation_kj_per_mol: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cementation {
    pub cu2_rate_m_per_s: f64,
    pub cu2_activation_kj_per_mol: f64,
    pub acid_rate_m_per_s: f64,
    pub acid_activation_kj_per_mol: f64,
    pub ferric_rate_m_per_s: f64,
    pub ferric_activation_kj_per_mol: f64,
    pub oxygen_rate_m_per_s: f64,
    pub oxygen_activation_kj_per_mol: f64,
    pub dissolved_oxygen_mol_per_m3: f64,
    pub ferrous_oxidation_per_s: f64,
    pub ferrous_oxidation_activation_kj_per_mol: f64,
    pub copper_ferric_rate_m_per_s: f64,
    pub copper_oxygen_rate_m_per_s: f64,
    pub copper_activation_kj_per_mol: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Separation {
    pub retained_liquor_kg_per_kg: f64,
    pub retained_liquor_maximum_share: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub water_kg: f64,
    pub oil_of_vitriol_kg: f64,
    pub ore_as_dug_crushed_kg: f64,
    pub ore_as_dug_ground_kg: f64,
    pub ore_picked_ground_kg: f64,
    pub iron_sheet_kg: f64,
    pub iron_lump_kg: f64,
    pub iron_powder_kg: f64,
    pub ore_as_dug_atacamite_fraction: f64,
    pub ore_picked_atacamite_fraction: f64,
    pub oil_of_vitriol_h2so4_mass_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub liquor_resolution: f64,
    pub liquor_half_width_copper: f64,
    pub liquor_half_width_acid: f64,
    pub liquor_half_width_iron: f64,
    pub liquor_half_width_chloride: f64,
    pub solid_resolution: f64,
    pub solid_half_width_copper: f64,
    pub solid_half_width_iron: f64,
    pub solid_half_width_chlorine: f64,
    pub solid_half_width_silicon: f64,
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub charge_s: f64,
    pub add_s: f64,
    pub heat_s: f64,
    pub separate_s: f64,
    pub assay_liquor_s: f64,
    pub assay_solid_s: f64,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(COPPER_WET_SOURCE)
            .map_err(|e| Error::Data(format!("copper-wet.toml: {e}")))?;
        if p.schema_version != 1 || p.classification != "provisional" {
            return Err(Error::Data(
                "copper-wet.toml: unsupported schema or classification".into(),
            ));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
