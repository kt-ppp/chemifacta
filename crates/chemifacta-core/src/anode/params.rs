//! The settings and data of `data/elec/anode.toml`.

use std::sync::OnceLock;

use serde::Deserialize;

use super::Error;

pub const ANODE_SOURCE: &str = include_str!("../../../../data/elec/anode.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub calcination_min_k: f64,
    pub calcination_max_k: f64,
    pub calcination_min_s: f64,
    pub calcination_max_s: f64,
    pub binder_min: f64,
    pub binder_max: f64,
    pub baking_min_k: f64,
    pub baking_max_k: f64,
    pub baking_min_s: f64,
    pub baking_max_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binder {
    pub coke_yield: f64,
    pub release_from_k: f64,
    pub release_to_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Furnace {
    pub efficiency: f64,
    pub packing_kg_per_kg: f64,
    pub hold_w_per_kg: f64,
    pub ash_j_per_kg_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Works {
    pub binder: f64,
    pub binder_max: f64,
    pub calcination_k: f64,
    pub baking_k: f64,
    pub baking_min_k: f64,
    pub baking_max_k: f64,
    pub calcination_s: f64,
    pub baking_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchStocks {
    pub petroleum_coke_kg: f64,
    pub oven_coke_kg: f64,
    pub pitch_kg: f64,
    pub oven_coke_ash: f64,
    pub oven_coke_carbon: f64,
    pub oven_coke_hydrogen: f64,
    pub oven_coke_sulfur: f64,
    pub ash_silica: f64,
    pub ash_alumina: f64,
    pub ash_iron_oxide: f64,
    pub ash_lime: f64,
    pub ash_titania: f64,
    pub petroleum_coke_carbon: f64,
    pub petroleum_coke_hydrogen: f64,
    pub pitch_carbon: f64,
    pub pitch_hydrogen: f64,
    pub pitch_oxygen: f64,
    pub pitch_nitrogen: f64,
    pub pitch_sulfur: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub calcine_handling_s: f64,
    pub mix_s: f64,
    pub bake_handling_s: f64,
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
    pub validity: Validity,
    pub binder: Binder,
    pub furnace: Furnace,
    pub works: Works,
    pub bench: BenchStocks,
    pub timing: Timing,
    pub assay: Assay,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(ANODE_SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let v = &p.validity;
        let w = &p.works;
        let ok = p.schema_version == 1
            && 0.0 < v.binder_min
            && v.binder_min <= w.binder
            && w.binder <= w.binder_max
            && w.binder_max <= v.binder_max
            && v.binder_max < 1.0
            && v.calcination_min_k <= w.calcination_k
            && w.calcination_k <= v.calcination_max_k
            && p.binder.release_from_k < p.binder.release_to_k
            && p.binder.release_to_k <= w.baking_min_k
            && w.baking_min_k <= w.baking_k
            && w.baking_k <= w.baking_max_k
            && w.baking_max_k <= v.baking_max_k
            && (v.calcination_min_s..=v.calcination_max_s).contains(&w.calcination_s)
            && (v.baking_min_s..=v.baking_max_s).contains(&w.baking_s)
            && p.binder.coke_yield > 0.0
            && p.binder.coke_yield < 1.0
            && p.furnace.efficiency > 0.0
            && p.furnace.efficiency <= 1.0;
        if ok {
            Ok(p)
        } else {
            Err(Error::Data("invalid anode settings".into()))
        }
    })
    .as_ref()
    .map_err(Clone::clone)
}
