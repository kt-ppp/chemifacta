//! Settings of `data/elec/copper-refining.toml` (provisional, with the values read from
//! Ulke 1903 marked there).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const COPPER_REFINING_SOURCE: &str =
    include_str!("../../../../../data/elec/copper-refining.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub kinetics: Kinetics,
    pub bleed: Bleed,
    pub works: Works,
    pub anode: Anode,
    pub codeposition: Codeposition,
    pub slime: Slime,
    pub bench: Bench,
    pub anodes: Anodes,
    pub assay: Assay,
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub minimum_current_density_a_per_m2: f64,
    pub maximum_current_density_a_per_m2: f64,
    pub max_substep_s: f64,
    pub max_run_s: f64,
    pub stirred: bool,
}

/// The electrode kinetics of the refining bath (ELEC3d). The bench cells of ELEC1b keep their
/// own copper exchange current density (`data/elec/electro.toml`).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinetics {
    /// Exchange current density of Cu2+/Cu in the acid copper sulfate bath, A/m2.
    pub copper_exchange_current_a_per_m2: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anode {
    pub cuprous_share_reference: f64,
    pub cuprous_reference_current_density_a_per_m2: f64,
    pub cuprous_reference_acid_g_per_l: f64,
    pub cuprous_current_exponent: f64,
    pub cuprous_acid_exponent: f64,
    pub cuprous_share_maximum: f64,
    pub film_adherent_share: f64,
    pub film_bulk_density_kg_per_m3: f64,
    pub film_resistivity_ohm_m: f64,
    pub contact_resistance_ohm_m2: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Codeposition {
    pub neutral_acid_half_g_per_l: f64,
    pub starved_copper_half_g_per_l: f64,
    pub arsenic_share_at_full_fault: f64,
    pub arsenic_half_g_per_l: f64,
    pub iron_share_at_full_fault: f64,
    pub iron_half_g_per_l: f64,
    pub silver_dissolving_share_at_full_fault: f64,
    pub chloride_protection_half_mol_per_kgw: f64,
    pub mechanical_coefficient: f64,
    pub mechanical_reference_current_density_a_per_m2: f64,
    pub mechanical_exponent: f64,
    pub suspended_slime_share: f64,
    pub mechanical_maximum_share_of_suspended: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slime {
    pub reference_acid_g_per_l: f64,
    pub cuprous_oxide_per_h: f64,
    pub copper_powder_per_h: f64,
    pub arsenic_trioxide_per_h: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub electrode_area_m2: f64,
    pub default_gap_m: f64,
    pub minimum_gap_m: f64,
    pub maximum_gap_m: f64,
    pub max_current_a: f64,
    pub water_kg: f64,
    pub chalcanthite_kg: f64,
    pub oil_of_vitriol_kg: f64,
    pub hydrochloric_acid_kg: f64,
    pub starter_sheet_kg: f64,
    pub anode_plate_kg: f64,
    pub oil_of_vitriol_h2so4_mass_fraction: f64,
    pub hydrochloric_acid_mol_per_kgw: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anodes {
    pub fire_refined: AnodeGrade,
    pub blister: AnodeGrade,
    pub nickeliferous: AnodeGrade,
}

/// Mass fractions of the species of a crude copper anode; copper is the balance.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnodeGrade {
    pub cu2o: f64,
    pub ag: f64,
    pub au: f64,
    pub ni: f64,
    pub fe: f64,
    pub pb: f64,
    pub as_metal: f64,
    pub as2o3: f64,
    pub sb_metal: f64,
    pub sb2o3: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub solid_resolution: f64,
    pub solid_half_width_copper: f64,
    pub solid_half_width_silver: f64,
    pub solid_half_width_gold: f64,
    pub solid_half_width_arsenic: f64,
    pub solid_half_width_antimony: f64,
    pub solid_half_width_nickel: f64,
    pub solid_half_width_iron: f64,
    pub solid_half_width_lead: f64,
    pub bath_resolution: f64,
    pub bath_half_width_copper: f64,
    pub bath_half_width_acid: f64,
    pub bath_half_width_arsenic: f64,
    pub bath_half_width_nickel: f64,
    pub bath_half_width_iron: f64,
    pub bath_half_width_chloride: f64,
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
}

/// ELEC3d: what the works does with the bath it draws off.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bleed {
    /// Share of the copper in the bleed that crystallises as bluestone.
    pub copper_crystal_recovery: f64,
    /// Share of the nickel in the mother liquor that crystallises as nickel vitriol.
    pub nickel_crystal_recovery: f64,
    /// The largest share of the bath drawn off in a day.
    pub max_daily_fraction: f64,
}

/// ELEC3d: the works' tank (one tank of 22 anodes and 23 cathodes) and its current.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Works {
    /// Active anode area of a tank, m2.
    pub tank_area_m2: f64,
    /// Bath in a tank, m3.
    pub tank_bath_m3: f64,
    /// Starter sheets in a tank, kg of copper.
    pub tank_starter_kg: f64,
    /// Plate gap, m, bath temperature, K, and the current density the works starts at, A/m2.
    pub gap_m: f64,
    pub temperature_k: f64,
    pub current_density_a_per_m2: f64,
    /// Bath density, kg/m3 (for the make-up of a tank's bath).
    pub bath_density_kg_per_m3: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub prepare_bath_s: f64,
    pub assemble_s: f64,
    pub heat_s: f64,
    pub collect_slime_s: f64,
    pub assay_bath_s: f64,
    pub assay_solid_s: f64,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(COPPER_REFINING_SOURCE)
            .map_err(|e| Error::Data(format!("copper-refining.toml: {e}")))?;
        if p.schema_version != 1 || p.classification != "provisional" {
            return Err(Error::Data(
                "copper-refining.toml: unsupported schema or classification".into(),
            ));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
