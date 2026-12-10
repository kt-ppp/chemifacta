//! The provisional and simplified settings of the porcelain model
//! (data/porcelain/porcelain.toml). Nothing here is a measured property.

use std::sync::OnceLock;

use serde::Deserialize;

use super::Error;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    classification: String,
    firing: Firing,
    mullite: Mullite,
    melt: Melt,
    pores: Pores,
    appearance: Appearance,
    glaze: Glaze,
    density_kg_per_m3: Density,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Firing {
    pub maximum_k: f64,
    pub drying_k: f64,
    pub dehydroxylation_k: f64,
    pub muscovite_dehydroxylation_k: f64,
    pub calcite_decomposition_k: f64,
    pub maximum_hold_s: f64,
    pub rate_k_per_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mullite {
    pub onset_k: f64,
    pub plateau_k: f64,
    pub hold_scale_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Melt {
    pub start_k: f64,
    pub full_k: f64,
    pub hold_scale_s: f64,
    pub silica_mass_per_flux_mass: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pores {
    pub green_porosity: f64,
    pub closing_liquid_volume: f64,
    pub sealed_initial: f64,
    pub overfire_liquid_volume: f64,
    pub bloat_per_liquid_volume: f64,
    pub slump_liquid_volume: f64,
    pub class_limits_percent: [f64; 3],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Appearance {
    pub translucent_liquid_volume: f64,
    pub translucent_absorption_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glaze {
    pub melt_hold_scale_s: f64,
    pub cao_lowering_k: f64,
    pub seal_start: f64,
    pub seal_full: f64,
    pub minimum_mass_fraction: f64,
    pub maximum_mass_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Density {
    pub quartz: f64,
    pub cristobalite: f64,
    pub kaolinite: f64,
    pub corundum: f64,
    pub microcline: f64,
    pub albite: f64,
    pub muscovite: f64,
    pub mullite: f64,
    pub calcite: f64,
    pub lime: f64,
    pub glass: f64,
    pub water: f64,
}

/// The settings, validated once.
#[derive(Debug, Clone)]
pub struct Params {
    pub firing: Firing,
    pub mullite: Mullite,
    pub melt: Melt,
    pub pores: Pores,
    pub appearance: Appearance,
    pub glaze: Glaze,
    pub density: Density,
}

pub const SOURCE: &str = include_str!("../../../../data/porcelain/porcelain.toml");

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let bad = |what: &str| Error::Data(format!("porcelain.toml: {what}"));
        let f: File = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        if f.schema_version != 1 || f.classification != "provisional" {
            return Err(bad("schema or classification"));
        }
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let fraction = |x: f64| x.is_finite() && (0.0..1.0).contains(&x);
        let t = &f.firing;
        if !(positive(t.drying_k)
            && t.drying_k < t.dehydroxylation_k
            && t.dehydroxylation_k < t.muscovite_dehydroxylation_k
            && t.calcite_decomposition_k < t.maximum_k
            && t.muscovite_dehydroxylation_k < t.maximum_k
            && positive(t.maximum_hold_s)
            && positive(t.rate_k_per_s))
        {
            return Err(bad("firing"));
        }
        let m = &f.mullite;
        if !(m.onset_k < m.plateau_k && positive(m.hold_scale_s)) {
            return Err(bad("mullite"));
        }
        let m = &f.melt;
        if !(m.start_k < m.full_k
            && m.full_k <= t.maximum_k
            && positive(m.hold_scale_s)
            && positive(m.silica_mass_per_flux_mass))
        {
            return Err(bad("melt"));
        }
        let p = &f.pores;
        let l = p.class_limits_percent;
        if !(fraction(p.green_porosity)
            && positive(p.closing_liquid_volume)
            && fraction(p.sealed_initial)
            && p.green_porosity + p.sealed_initial < 1.0
            && p.overfire_liquid_volume < p.slump_liquid_volume
            && p.bloat_per_liquid_volume >= 0.0
            && l[0] > l[1]
            && l[1] > l[2]
            && l[2] > 0.0)
        {
            return Err(bad("pores"));
        }
        let a = &f.appearance;
        if !(fraction(a.translucent_liquid_volume) && positive(a.translucent_absorption_percent)) {
            return Err(bad("appearance"));
        }
        let g = &f.glaze;
        if !(positive(g.melt_hold_scale_s)
            && g.cao_lowering_k >= 0.0
            && g.seal_start < g.seal_full
            && fraction(g.seal_start)
            && g.seal_full <= 1.0
            && positive(g.minimum_mass_fraction)
            && g.minimum_mass_fraction < g.maximum_mass_fraction)
        {
            return Err(bad("glaze"));
        }
        let d = &f.density_kg_per_m3;
        if ![
            d.quartz,
            d.cristobalite,
            d.kaolinite,
            d.corundum,
            d.microcline,
            d.albite,
            d.muscovite,
            d.mullite,
            d.calcite,
            d.lime,
            d.glass,
            d.water,
        ]
        .into_iter()
        .all(positive)
        {
            return Err(bad("density"));
        }
        Ok(Params {
            firing: f.firing,
            mullite: f.mullite,
            melt: f.melt,
            pores: f.pores,
            appearance: f.appearance,
            glaze: f.glaze,
            density: f.density_kg_per_m3,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}
