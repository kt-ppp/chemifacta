//! Settings of `data/metallurgy/copper-fire.toml`.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::Error;

pub const COPPER_FIRE_SOURCE: &str = include_str!("../../../../data/metallurgy/copper-fire.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub thermo: Thermo,
    pub exchange: Exchange,
    pub copper_oxygen: CopperOxygen,
    pub blow: Blow,
    pub volatility: Volatility,
    pub poling: Poling,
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
    pub max_run_s: f64,
    pub max_charge_kg: f64,
}

/// Printed rows at `t_k[0]` and `t_k[1]` (USGS Bulletin 2131).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thermo {
    pub t_k: [f64; 2],
    pub cu2o_df_h_kj: [f64; 2],
    pub cu2o_df_g_kj: [f64; 2],
    pub feo_df_h_kj: [f64; 2],
    pub feo_df_g_kj: [f64; 2],
    pub cu_increment_kj: [f64; 2],
}

impl Thermo {
    /// Linear interpolation between the two printed rows.
    pub fn at(&self, rows: [f64; 2], t: f64) -> f64 {
        let w = (t - self.t_k[0]) / (self.t_k[1] - self.t_k[0]);
        rows[0] + w * (rows[1] - rows[0])
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exchange {
    /// [provisional, unconfirmed] The USGS PbO table stops at 1000 K, so there is no printed
    /// row at the hearth temperature; the value only sets the order of the exchange.
    pub lead_dg_kj: f64,
    pub nickel_dg_kj: f64,
    pub arsenic_dg_kj: f64,
    pub antimony_dg_kj: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopperOxygen {
    pub saturation_mole_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blow {
    pub absorbed_o2_mol_per_s_per_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Volatility {
    pub arsenic_per_h: f64,
    pub antimony_per_h: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Poling {
    pub oxygen_share_from_bath: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub cement_copper_kg: f64,
    pub cement_copper_cu: f64,
    pub cement_copper_fe: f64,
    pub cement_copper_quartz: f64,
    pub cement_copper_water: f64,
    pub blister_kg: f64,
    pub flux_sand_kg: f64,
    pub charcoal_kg: f64,
    pub wood_pole_kg: f64,
    pub wood_c: f64,
    pub wood_h: f64,
    pub wood_o: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assay {
    pub resolution: f64,
    pub half_width_major: f64,
    pub half_width_minor: f64,
    pub half_width_trace: f64,
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub charge_s: f64,
    pub melt_s: f64,
    pub add_s: f64,
    pub pole_s: f64,
    pub skim_s: f64,
    pub cast_s: f64,
    pub assay_s: f64,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(COPPER_FIRE_SOURCE)
            .map_err(|e| Error::Data(format!("copper-fire.toml: {e}")))?;
        let b = &p.bench;
        let ok = p.schema_version == 1
            && p.classification == "provisional"
            && p.validity.minimum_k < p.validity.maximum_k
            && p.thermo.t_k[0] <= p.validity.minimum_k
            && p.thermo.t_k[1] >= p.validity.maximum_k
            && (b.cement_copper_cu
                + b.cement_copper_fe
                + b.cement_copper_quartz
                + b.cement_copper_water
                - 1.0)
                .abs()
                < 1e-9
            && (b.wood_c + b.wood_h + b.wood_o - 1.0).abs() < 1e-9;
        if !ok {
            return Err(Error::Data(
                "copper-fire.toml: unsupported schema, classification or ranges".into(),
            ));
        }
        Ok(p)
    })
    .as_ref()
    .map_err(Clone::clone)
}
