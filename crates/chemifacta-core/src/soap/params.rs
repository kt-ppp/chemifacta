//! The provisional and simplified settings of the soap model
//! (data/fat/fat.toml). Nothing here is a measured property.

use std::sync::OnceLock;

use serde::Deserialize;

use super::Error;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    classification: String,
    causticize: Causticize,
    saponify: Saponify,
    salting: Salting,
    hardness: Hardness,
    analysis: Analysis,
    observe: Observe,
    bench: Bench,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Causticize {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub maximum_carbonate_mol_per_kg: f64,
    pub mud_liquor_per_solid: f64,
    pub settle_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saponify {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub heat_up_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Salting {
    pub grain_short_mol_per_kg: f64,
    pub grain_long_mol_per_kg: f64,
    pub short_chain_maximum_carbons: u32,
    pub curd_water_per_soap: f64,
    pub soap_left_in_lye: f64,
    pub boil_s: f64,
    pub take_out_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hardness {
    pub lather_breaks_from: f64,
    pub dose_s: f64,
    pub minimum_water_kg: f64,
    pub maximum_water_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Analysis {
    pub potash_mol_per_m3: f64,
    pub potash_m3: f64,
    pub back_acid_mol_per_m3: f64,
    pub acid_value_alkali_mol_per_m3: f64,
    pub free_alkali_acid_mol_per_m3: f64,
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
    pub reflux_s: f64,
    pub titration_s: f64,
    pub burette_resolution_m3: f64,
    pub burette_half_width_m3: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observe {
    pub observe_s: f64,
    pub oil_none_below: f64,
    pub oil_many_above: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub tallow_kg: f64,
    pub olive_oil_kg: f64,
    pub coconut_oil_kg: f64,
    pub tallow_free_share: f64,
    pub olive_oil_free_share: f64,
    pub coconut_oil_free_share: f64,
    pub soda_ash_kg: f64,
    pub slaked_lime_kg: f64,
    pub salt_kg: f64,
    pub water_kg: f64,
    pub hard_water_kg: f64,
    pub hard_water_degrees: f64,
    pub soap_test_kg: f64,
}

/// The settings, validated once.
#[derive(Debug, Clone)]
pub struct Params {
    pub causticize: Causticize,
    pub saponify: Saponify,
    pub salting: Salting,
    pub hardness: Hardness,
    pub analysis: Analysis,
    pub observe: Observe,
    pub bench: Bench,
}

pub const SOURCE: &str = include_str!("../../../../data/fat/fat.toml");

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let f: File = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let bad = |what: &str| Error::Data(format!("soap settings: {what}"));
        if f.schema_version != 1 || f.classification != "provisional" {
            return Err(bad("header"));
        }
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let fraction = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let c = &f.causticize;
        if !(positive(c.minimum_k)
            && c.minimum_k < c.maximum_k
            && positive(c.maximum_carbonate_mol_per_kg)
            && positive(c.mud_liquor_per_solid)
            && positive(c.settle_s))
        {
            return Err(bad("causticize"));
        }
        let s = &f.saponify;
        if !(positive(s.minimum_k) && s.minimum_k < s.maximum_k && positive(s.heat_up_s)) {
            return Err(bad("saponify"));
        }
        let g = &f.salting;
        if !(positive(g.grain_short_mol_per_kg)
            && positive(g.grain_long_mol_per_kg)
            && g.short_chain_maximum_carbons >= 4
            && positive(g.curd_water_per_soap)
            && fraction(g.soap_left_in_lye)
            && positive(g.boil_s)
            && positive(g.take_out_s))
        {
            return Err(bad("salting"));
        }
        let h = &f.hardness;
        if !(fraction(h.lather_breaks_from)
            && positive(h.dose_s)
            && positive(h.minimum_water_kg)
            && h.minimum_water_kg < h.maximum_water_kg)
        {
            return Err(bad("hardness"));
        }
        let a = &f.analysis;
        if !([
            a.potash_mol_per_m3,
            a.potash_m3,
            a.back_acid_mol_per_m3,
            a.acid_value_alkali_mol_per_m3,
            a.free_alkali_acid_mol_per_m3,
            a.minimum_sample_kg,
            a.reflux_s,
            a.titration_s,
            a.burette_resolution_m3,
            a.burette_half_width_m3,
        ]
        .into_iter()
        .all(positive)
            && a.minimum_sample_kg < a.maximum_sample_kg)
        {
            return Err(bad("analysis"));
        }
        let o = &f.observe;
        if !(positive(o.observe_s)
            && fraction(o.oil_none_below)
            && fraction(o.oil_many_above)
            && o.oil_none_below < o.oil_many_above)
        {
            return Err(bad("observe"));
        }
        let b = &f.bench;
        if !([
            b.tallow_kg,
            b.olive_oil_kg,
            b.coconut_oil_kg,
            b.soda_ash_kg,
            b.slaked_lime_kg,
            b.salt_kg,
            b.water_kg,
            b.hard_water_kg,
            b.hard_water_degrees,
            b.soap_test_kg,
        ]
        .into_iter()
        .all(positive)
            && [
                b.tallow_free_share,
                b.olive_oil_free_share,
                b.coconut_oil_free_share,
            ]
            .into_iter()
            .all(fraction))
        {
            return Err(bad("bench"));
        }
        Ok(Params {
            causticize: f.causticize,
            saponify: f.saponify,
            salting: f.salting,
            hardness: f.hardness,
            analysis: f.analysis,
            observe: f.observe,
            bench: f.bench,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}
