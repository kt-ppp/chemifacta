//! Settings of `data/photo/photo.toml` (provisional, with the values read from a source marked there).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const PHOTO_SOURCE: &str = include_str!("../../../../data/photo/photo.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub equilibrium: Equilibrium,
    pub molar_volume: MolarVolume,
    pub sheet: SheetParams,
    pub coating: Coating,
    pub light: Light,
    pub photolysis: Photolysis,
    pub latent: Latent,
    pub development: Development,
    pub fixing: Fixing,
    pub optics: Optics,
    pub mirror: MirrorParams,
    pub recovery: Recovery,
    pub dissolving: Dissolving,
    pub bench: BenchParams,
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub maximum_molarity: f64,
    pub minimum_bath_kg: f64,
    pub maximum_bath_kg: f64,
    pub maximum_exposure_ls: f64,
    pub maximum_immersion_s: f64,
    pub maximum_exposure_s: f64,
    pub max_substep_s: f64,
    pub max_steps: usize,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equilibrium {
    pub ksp_agcl_log10: f64,
    pub ammine_log10_beta2: f64,
    pub chloro_log10_beta2: f64,
    pub thiosulfate_log10_beta2: f64,
    pub ag2o_log10_k_acid: f64,
    pub log10_kw: f64,
    pub ammonium_pka: f64,
    pub maximum_ionic_strength: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MolarVolume {
    pub agcl_m3_per_mol: f64,
    pub ag_m3_per_mol: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetParams {
    pub area_m2: f64,
    pub zones: usize,
    pub wedge_density_step: f64,
    pub paper_mass_kg: f64,
    pub glass_mass_kg: f64,
    pub paper_liquid_kg_per_m2: f64,
    pub glass_liquid_kg_per_m2: f64,
    pub liquid_density_kg_per_l: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coating {
    pub grain_diameter_um: f64,
    pub reference_silver_mol_per_kg: f64,
    pub grain_strength_exponent: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    pub sun_lx: f64,
    pub overcast_lx: f64,
    pub shade_lx: f64,
    pub minimum_candle_distance_m: f64,
    pub maximum_candle_distance_m: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Photolysis {
    pub printing_out_exposure_ls: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Latent {
    pub hits: u32,
    pub median_ls: f64,
    pub sigma_ln: f64,
    pub reference_diameter_um: f64,
    pub fog_share: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Development {
    pub rate_mol_per_s_m2_per_molar2: f64,
    pub activation_j_per_mol: f64,
    pub autocatalysis_gain: f64,
    pub autocatalysis_reference_mol_per_m2: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixing {
    pub dissolution_mol_per_s_m2_per_molar: f64,
    pub activation_j_per_mol: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Optics {
    pub covering_power_per_g_m2: f64,
    pub paper_surface_reflectance: f64,
    pub wavelength_um: f64,
    pub bulk_n: f64,
    pub bulk_k: f64,
    pub film_k_by_thickness_nm: Vec<[f64; 2]>,
    pub silver_density_kg_m3: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MirrorParams {
    pub wall_mol_per_s_m2_per_molar2: f64,
    pub bulk_mol_per_s_per_l_per_molar2: f64,
    pub activation_j_per_mol: f64,
    pub hydroxide_reference_molar: f64,
    pub hydroxide_order: f64,
    pub sugar_rate_factor: f64,
    pub standing_limit_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recovery {
    pub iron_surface_m2_per_kg: f64,
    pub rate_mol_per_s_m2_per_molar: f64,
    pub activation_j_per_mol: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dissolving {
    pub no_below_mass_fraction: f64,
    pub no2_above_mass_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchParams {
    pub water_kg: f64,
    pub salt_solution_kg: f64,
    pub salt_mol_per_kg: f64,
    pub copperas_solution_kg: f64,
    pub copperas_mol_per_kg: f64,
    pub thiosulfate_solution_kg: f64,
    pub thiosulfate_mol_per_kg: f64,
    pub ammonia_solution_kg: f64,
    pub ammonia_mol_per_kg: f64,
    pub lye_solution_kg: f64,
    pub lye_mol_per_kg: f64,
    pub formaldehyde_solution_kg: f64,
    pub formaldehyde_mol_per_kg: f64,
    pub sugar_solution_kg: f64,
    pub sugar_mol_per_kg: f64,
    pub nitric_acid_kg: f64,
    pub nitric_acid_mass_fraction: f64,
    pub silver_kg: f64,
    pub iron_kg: f64,
    pub assay_resolution: f64,
    pub assay_half_width: f64,
    pub reflectance_resolution: f64,
    pub reflectance_half_width: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub dissolve_s: f64,
    pub prepare_s: f64,
    pub coat_s: f64,
    pub expose_overhead_s: f64,
    pub immerse_overhead_s: f64,
    pub read_s: f64,
    pub recover_overhead_s: f64,
    pub mirror_overhead_s: f64,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params =
            toml::from_str(PHOTO_SOURCE).map_err(|e| Error::Data(format!("photo.toml: {e}")))?;
        if p.schema_version != 1 || p.classification != "provisional" {
            return Err(Error::Data(
                "photo.toml: unsupported schema or classification".into(),
            ));
        }
        let o = &p.optics.film_k_by_thickness_nm;
        if o.len() < 2 || !o.windows(2).all(|w| w[0][0] < w[1][0]) {
            return Err(Error::Data("photo.toml: film table is not sorted".into()));
        }
        if p.sheet.zones < 2 || p.latent.hits == 0 {
            return Err(Error::Data("photo.toml: zones or hits".into()));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
