//! The provisional and simplified settings of the lime model
//! (data/lime/lime.toml). Nothing here is a measured property.

use std::sync::OnceLock;

use serde::Deserialize;

use super::Error;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    classification: String,
    calcine: Calcine,
    hydraulic: Hydraulic,
    slaking: Slaking,
    hydration: Hydration,
    room: Room,
    mortar: Mortar,
    matching: Matching,
    bench: Bench,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calcine {
    pub maximum_k: f64,
    pub clay_dehydroxylation_k: f64,
    pub furnace_air_mol_per_s: f64,
    pub heat_up_s: f64,
    pub cooling_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hydraulic {
    pub onset_k: f64,
    pub plateau_k: f64,
    pub maximum_k: f64,
    pub formed_share: f64,
    pub hold_scale_s: f64,
}

impl Hydraulic {
    /// Share of the stoichiometric bound formed at `kelvin` after `hold_s`.
    pub fn share(&self, kelvin: f64, hold_s: f64) -> f64 {
        if kelvin < self.onset_k {
            return 0.0;
        }
        let t = ((kelvin - self.onset_k) / (self.plateau_k - self.onset_k)).min(1.0);
        self.formed_share * t * (1.0 - (-hold_s.max(0.0) / self.hold_scale_s).exp())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slaking {
    pub reference_k: f64,
    pub reference_s: f64,
    pub scale_k: f64,
    pub handling_s: f64,
    pub many_above: f64,
    pub none_below: f64,
    pub putty_from: f64,
    pub dry_below: f64,
}

impl Slaking {
    /// Time constant of slaking for a lime burnt at `burn_k`, s.
    pub fn time_constant_s(&self, burn_k: f64) -> f64 {
        self.reference_s * ((burn_k - self.reference_k) / self.scale_k).exp()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hydration {
    pub time_constant_days: f64,
    pub firm_hydrated_share: f64,
    pub firm_front_m: f64,
    pub crack_slaked_share: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Room {
    pub temperature_k: f64,
    pub relative_humidity: f64,
    pub co2_fraction: f64,
    pub temperature_band_k: f64,
    pub humidity_band: f64,
    pub co2_maximum_fraction: f64,
    pub moist_minimum_humidity: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mortar {
    pub fresh_density_kg_per_m3: f64,
    pub briquette_m: [f64; 3],
    pub minimum_dimension_m: f64,
    pub maximum_dimension_m: f64,
    pub maximum_specimens: u32,
    pub mould_s: f64,
    pub observe_s: f64,
    pub test_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Matching {
    pub sand_ratio_relative: f64,
    pub paste_lime_share_band: f64,
    pub water_relative: f64,
    pub hydrate_percent_band: f64,
    pub dry_mix_water_minimum: f64,
    pub dry_mix_water_maximum: f64,
    pub mould_hours_band: f64,
    pub age_days_band: f64,
    pub month_age_days_band: f64,
    pub hydraulic_maximum: f64,
    pub unslaked_maximum: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub limestone_kg: f64,
    pub limestone_calcite: f64,
    pub clayey_kg: f64,
    pub clayey_calcite: f64,
    pub clayey_quartz: f64,
    pub clayey_kaolinite: f64,
    pub clayey_hematite: f64,
    pub quicklime_kg: f64,
    pub quicklime_burn_k: f64,
    pub hydrate_kg: f64,
    pub sand_kg: f64,
    pub water_kg: f64,
}

/// The settings, validated once.
#[derive(Debug, Clone)]
pub struct Params {
    pub calcine: Calcine,
    pub hydraulic: Hydraulic,
    pub slaking: Slaking,
    pub hydration: Hydration,
    pub room: Room,
    pub mortar: Mortar,
    pub matching: Matching,
    pub bench: Bench,
}

pub const SOURCE: &str = include_str!("../../../../data/lime/lime.toml");

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let f: File = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let bad = |what: &str| Error::Data(format!("lime settings: {what}"));
        if f.schema_version != 1 || f.classification != "provisional" {
            return Err(bad("header"));
        }
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let fraction = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let c = &f.calcine;
        if !(positive(c.maximum_k)
            && positive(c.clay_dehydroxylation_k)
            && c.clay_dehydroxylation_k < c.maximum_k
            && positive(c.furnace_air_mol_per_s)
            && positive(c.heat_up_s)
            && positive(c.cooling_s))
        {
            return Err(bad("calcine"));
        }
        let h = &f.hydraulic;
        if !(positive(h.onset_k)
            && h.onset_k < h.plateau_k
            && h.plateau_k <= h.maximum_k
            && h.maximum_k <= c.maximum_k
            && fraction(h.formed_share)
            && positive(h.hold_scale_s))
        {
            return Err(bad("hydraulic"));
        }
        let s = &f.slaking;
        if !(positive(s.reference_k)
            && positive(s.reference_s)
            && positive(s.scale_k)
            && positive(s.handling_s)
            && fraction(s.many_above)
            && fraction(s.none_below)
            && s.none_below < s.many_above
            && fraction(s.dry_below)
            && fraction(s.putty_from)
            && s.dry_below < s.putty_from)
        {
            return Err(bad("slaking"));
        }
        let y = &f.hydration;
        if !(positive(y.time_constant_days)
            && fraction(y.firm_hydrated_share)
            && positive(y.firm_front_m)
            && fraction(y.crack_slaked_share))
        {
            return Err(bad("hydration"));
        }
        let r = &f.room;
        if !(positive(r.temperature_k)
            && fraction(r.relative_humidity)
            && fraction(r.co2_fraction)
            && positive(r.temperature_band_k)
            && fraction(r.humidity_band)
            && fraction(r.co2_maximum_fraction)
            && r.co2_fraction <= r.co2_maximum_fraction
            && fraction(r.moist_minimum_humidity)
            && r.relative_humidity + r.humidity_band < r.moist_minimum_humidity)
        {
            return Err(bad("room"));
        }
        let m = &f.mortar;
        if !(positive(m.fresh_density_kg_per_m3)
            && m.briquette_m.iter().all(|x| positive(*x))
            && positive(m.minimum_dimension_m)
            && m.minimum_dimension_m < m.maximum_dimension_m
            && m.maximum_specimens > 0
            && positive(m.mould_s)
            && positive(m.observe_s)
            && positive(m.test_s))
        {
            return Err(bad("mortar"));
        }
        let x = &f.matching;
        if !(fraction(x.sand_ratio_relative)
            && fraction(x.paste_lime_share_band)
            && fraction(x.water_relative)
            && positive(x.hydrate_percent_band)
            && fraction(x.dry_mix_water_minimum)
            && x.dry_mix_water_minimum < x.dry_mix_water_maximum
            && positive(x.mould_hours_band)
            && positive(x.age_days_band)
            && positive(x.month_age_days_band)
            && fraction(x.hydraulic_maximum)
            && fraction(x.unslaked_maximum))
        {
            return Err(bad("matching"));
        }
        let b = &f.bench;
        if !(positive(b.limestone_kg)
            && fraction(b.limestone_calcite)
            && positive(b.clayey_kg)
            && [
                b.clayey_calcite,
                b.clayey_quartz,
                b.clayey_kaolinite,
                b.clayey_hematite,
            ]
            .iter()
            .all(|x| fraction(*x))
            && (b.clayey_calcite + b.clayey_quartz + b.clayey_kaolinite + b.clayey_hematite - 1.0)
                .abs()
                < 1e-12
            && positive(b.quicklime_kg)
            && positive(b.quicklime_burn_k)
            && positive(b.hydrate_kg)
            && positive(b.sand_kg)
            && positive(b.water_kg))
        {
            return Err(bad("bench"));
        }
        Ok(Params {
            calcine: f.calcine,
            hydraulic: f.hydraulic,
            slaking: f.slaking,
            hydration: f.hydration,
            room: f.room,
            mortar: f.mortar,
            matching: f.matching,
            bench: f.bench,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}
