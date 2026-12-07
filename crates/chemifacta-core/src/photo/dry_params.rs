//! Settings of `data/photo/dry-plate.toml` (ADV1f-3). Kept apart from `photo.toml`, whose
//! fingerprint is part of the records of the ADV1c bench.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const DRY_PLATE_SOURCE: &str = include_str!("../../../../data/photo/dry-plate.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DryParams {
    pub schema_version: u32,
    pub classification: String,
    pub bromide: Bromide,
    pub stripping: Stripping,
    pub emulsion: EmulsionParams,
    pub ripening: Ripening,
    pub washing: Washing,
    pub plate: Plate,
    pub development: PlateDevelopment,
    pub molar_volume: DryMolarVolume,
    pub view: ViewParams,
    pub bench: DryBench,
    pub assay: Assay,
    pub timing: DryTiming,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bromide {
    pub bromine_per_chlorine_mass: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stripping {
    pub steam_scale_kg_per_kg: f64,
    pub maximum_steam_kg_per_kg: f64,
    pub minimum_bittern_kg: f64,
    pub maximum_bittern_kg: f64,
    pub maximum_chlorine_ratio: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmulsionParams {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub minimum_gelatin_fraction: f64,
    pub maximum_gelatin_fraction: f64,
    pub minimum_batch_kg: f64,
    pub maximum_batch_kg: f64,
    pub maximum_silver_mol_per_kg: f64,
    pub maximum_bromide_ratio: f64,
    pub fresh_grain_um: f64,
    pub reference_silver_mol_per_kg: f64,
    pub grain_silver_exponent: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ripening {
    pub reference_k: f64,
    pub activation_j_per_mol: f64,
    pub maximum_duration_s: f64,
    pub grain_growth_um3_per_s: f64,
    pub sensitisation_maximum: f64,
    pub sensitisation_time_s: f64,
    pub fog_share: f64,
    pub fog_time_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Washing {
    pub time_constant_s: f64,
    pub maximum_duration_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plate {
    pub minimum_emulsion_kg_per_m2: f64,
    pub maximum_emulsion_kg_per_m2: f64,
    pub dry_s: f64,
    pub desensitising_bromide_mol_per_kg_gelatin: f64,
    pub crystal_salts_mol_per_kg_gelatin: f64,
    pub liquid_kg_per_m2: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlateDevelopment {
    pub rate_l_per_mol_s: f64,
    pub activation_j_per_mol: f64,
    pub unexposed_rate_factor: f64,
    pub bromide_restraint_molar: f64,
    pub fog_bromide_restraint_molar: f64,
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub maximum_immersion_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DryMolarVolume {
    pub agbr_m3_per_mol: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewParams {
    pub violet_above_um: f64,
    pub green_above_um: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DryBench {
    pub bittern_kg: f64,
    pub bittern_mgcl2: f64,
    pub bittern_mgso4: f64,
    pub bittern_nacl: f64,
    pub bittern_kcl: f64,
    pub chlorine_kg: f64,
    pub potash_solution_kg: f64,
    pub potash_mol_per_kg: f64,
    pub oxalate_solution_kg: f64,
    pub oxalate_mol_per_kg: f64,
    pub gelatin_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
    pub fraction_resolution: f64,
    pub fraction_half_width: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DryTiming {
    pub strip_s: f64,
    pub salt_s: f64,
    pub assay_s: f64,
    pub emulsify_s: f64,
    pub ripen_overhead_s: f64,
    pub wash_overhead_s: f64,
    pub coat_overhead_s: f64,
}

pub fn dry_params() -> Result<&'static DryParams, Error> {
    static P: OnceLock<Result<DryParams, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: DryParams = toml::from_str(DRY_PLATE_SOURCE)
            .map_err(|e| Error::Data(format!("dry-plate.toml: {e}")))?;
        if p.schema_version != 1 || p.classification != "provisional" {
            return Err(Error::Data(
                "dry-plate.toml: unsupported schema or classification".into(),
            ));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
