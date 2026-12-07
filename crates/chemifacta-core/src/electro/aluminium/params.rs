//! Settings of `data/elec/aluminium.toml` (provisional, with the values read from a source marked there).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const ALUMINIUM_SOURCE: &str = include_str!("../../../../../data/elec/aluminium.toml");
/// ELEC4-3: the works' `[works]` table. Kept apart from [`ALUMINIUM_SOURCE`], whose
/// fingerprint the bench records carry.
const WORKS_SOURCE: &str = include_str!("../../../../../data/elec/aluminium-works.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub bath: Bath,
    pub conductivity: Conductivity,
    pub electrode: Electrode,
    pub efficiency: Efficiency,
    pub thermal: Thermal,
    pub bench: Bench,
    pub assay: Assay,
    pub timing: Timing,
    pub works: PotWorks,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub minimum_cryolite_ratio: f64,
    pub maximum_cryolite_ratio: f64,
    pub maximum_calcium_fluoride_wt: f64,
    pub maximum_alumina_wt: f64,
    pub max_current_a: f64,
    pub max_current_density_a_m2: f64,
    pub max_run_s: f64,
    pub max_substep_s: f64,
    pub max_steps: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bath {
    pub saturation_alumina_wt: f64,
    pub liquidus_by_ratio_k: Vec<[f64; 2]>,
    pub liquidus_alumina_k: Vec<[f64; 2]>,
    pub molten_margin_k: f64,
    pub melting_width_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conductivity {
    pub a: [f64; 4],
    pub b: [f64; 4],
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Electrode {
    pub anode_tafel_v_per_decade: f64,
    pub anode_exchange_a_m2: f64,
    pub cathode_tafel_v_per_decade: f64,
    pub cathode_exchange_a_m2: f64,
    pub bubble_ohm_m2: f64,
    pub external_resistance_ohm: f64,
    pub anode_effect_threshold_wt: f64,
    pub anode_effect_extra_v: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Efficiency {
    pub metal_solubility_mol_m3: f64,
    pub solubility_reference_k: f64,
    pub solubility_activation_j_per_mol: f64,
    pub mass_transfer_m_s: f64,
    pub fluoride_loss_kg_per_kg_al: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thermal {
    pub ambient_k: f64,
    pub wall_conductance_w_per_k: f64,
    pub crucible_carbon_kg: f64,
    pub furnace_max_w: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub anode_face_m2: f64,
    pub cathode_pad_m2: f64,
    pub default_gap_m: f64,
    pub minimum_gap_m: f64,
    pub maximum_gap_m: f64,
    pub cryolite_kg: f64,
    pub aluminium_fluoride_kg: f64,
    pub fluorspar_kg: f64,
    pub alumina_kg: f64,
    pub carbon_anode_kg: f64,
    pub minimum_anode_kg: f64,
}

/// ELEC4-3: the reference pot of the works' potline (one pot of the many the works runs).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PotWorks {
    pub current_a: f64,
    pub gap_m: f64,
    pub working_k: f64,
    pub cryolite_kg: f64,
    pub aluminium_fluoride_kg: f64,
    pub fluorspar_kg: f64,
    pub alumina_kg: f64,
    pub anode_kg: f64,
    /// The most the pot's temperature may differ after a day from its working temperature, K.
    pub max_drift_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub fraction_resolution: f64,
    pub fraction_half_width: f64,
    pub ratio_resolution: f64,
    pub ratio_half_width: f64,
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub prepare_bath_s: f64,
    pub assemble_s: f64,
    pub feed_s: f64,
    pub tap_s: f64,
    pub assay_s: f64,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(&format!("{ALUMINIUM_SOURCE}\n{WORKS_SOURCE}"))
            .map_err(|e| Error::Data(format!("aluminium.toml: {e}")))?;
        if p.schema_version != 1 || p.classification != "provisional" {
            return Err(Error::Data(
                "aluminium.toml: unsupported schema or classification".into(),
            ));
        }
        let sorted = |t: &[[f64; 2]]| t.len() >= 2 && t.windows(2).all(|w| w[0][0] < w[1][0]);
        if !(sorted(&p.bath.liquidus_by_ratio_k) && sorted(&p.bath.liquidus_alumina_k)) {
            return Err(Error::Data("aluminium.toml: a table is not sorted".into()));
        }
        let v = &p.validity;
        if !(v.minimum_k < v.maximum_k && v.minimum_cryolite_ratio < v.maximum_cryolite_ratio) {
            return Err(Error::Data("aluminium.toml: a range is empty".into()));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
