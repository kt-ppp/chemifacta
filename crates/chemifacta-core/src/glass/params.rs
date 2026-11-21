//! The provisional and simplified settings of the glass model
//! (data/glass/glass.toml). Nothing here is a measured property.

use std::sync::OnceLock;

use serde::Deserialize;

use super::Error;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    classification: String,
    melt: Melt,
    stones: Clearing,
    bubbles: Clearing,
    levels: Levels,
    viscosity: Viscosity,
    color: ColorLimits,
    forming: Forming,
    annealing: Annealing,
    bench: Bench,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Viscosity {
    pub other_oxides_max_percent: f64,
    pub series_band_mol: f64,
    pub nbs710_match_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Melt {
    pub maximum_k: f64,
    pub other_oxides_max_percent: f64,
}

/// tau = reference_s * exp(-(superheat - reference_superheat_k) / scale_k).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clearing {
    pub reference_superheat_k: f64,
    pub reference_s: f64,
    pub scale_k: f64,
}

impl Clearing {
    /// Share left after `hold_s` at `superheat_k` above the liquidus.
    pub fn left(&self, superheat_k: f64, hold_s: f64) -> f64 {
        let tau =
            self.reference_s * (-(superheat_k - self.reference_superheat_k) / self.scale_k).exp();
        (-hold_s / tau).exp()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Levels {
    pub many_above: f64,
    pub none_below: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorLimits {
    pub colorless_below: f64,
    pub pale_green_below: f64,
    pub green_below: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Forming {
    pub working_point_log10_poise: f64,
    pub softening_point_log10_poise: f64,
    pub seconds: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Annealing {
    pub cool_k_per_s: f64,
    pub air_cool_seconds: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub heat_up_seconds: f64,
    pub observe_seconds: f64,
    pub sand_kg: f64,
    pub sand_quartz: f64,
    pub sand_kaolinite: f64,
    pub sand_hematite: f64,
    pub soda_ash_kg: f64,
    pub limestone_kg: f64,
    pub limestone_calcite: f64,
    pub cullet_kg: f64,
    pub cullet_sio2: f64,
    pub cullet_na2o: f64,
    pub cullet_cao: f64,
}

/// The settings, validated once.
#[derive(Debug, Clone)]
pub struct Params {
    pub melt: Melt,
    pub stones: Clearing,
    pub bubbles: Clearing,
    pub levels: Levels,
    pub viscosity: Viscosity,
    pub color: ColorLimits,
    pub forming: Forming,
    pub annealing: Annealing,
    pub bench: Bench,
}

pub const SOURCE: &str = include_str!("../../../../data/glass/glass.toml");

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let f: File = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let bad = |what: &str| Error::Data(format!("glass settings: {what}"));
        if f.schema_version != 1 || f.classification != "provisional" {
            return Err(bad("header"));
        }
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let fraction = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        if !positive(f.melt.maximum_k)
            || !(f.melt.other_oxides_max_percent >= 0.0 && f.melt.other_oxides_max_percent < 100.0)
        {
            return Err(bad("melt"));
        }
        for c in [&f.stones, &f.bubbles] {
            if !positive(c.reference_s)
                || !positive(c.scale_k)
                || !c.reference_superheat_k.is_finite()
            {
                return Err(bad("clearing"));
            }
        }
        if !(fraction(f.levels.none_below)
            && fraction(f.levels.many_above)
            && f.levels.none_below < f.levels.many_above)
        {
            return Err(bad("levels"));
        }
        let v = &f.viscosity;
        if !(v.other_oxides_max_percent >= 0.0
            && v.other_oxides_max_percent < 100.0
            && v.series_band_mol >= 0.0
            && v.series_band_mol < 26.0
            && v.nbs710_match_percent > 0.0
            && v.nbs710_match_percent < 100.0)
        {
            return Err(bad("viscosity"));
        }
        let c = &f.color;
        if !(c.colorless_below > 0.0
            && c.colorless_below < c.pale_green_below
            && c.pale_green_below < c.green_below)
        {
            return Err(bad("color"));
        }
        if !(f.forming.working_point_log10_poise < f.forming.softening_point_log10_poise
            && positive(f.forming.seconds))
        {
            return Err(bad("forming"));
        }
        if !(positive(f.annealing.cool_k_per_s) && positive(f.annealing.air_cool_seconds)) {
            return Err(bad("annealing"));
        }
        let b = &f.bench;
        if !(positive(b.heat_up_seconds)
            && positive(b.observe_seconds)
            && positive(b.sand_kg)
            && positive(b.soda_ash_kg)
            && positive(b.limestone_kg)
            && positive(b.cullet_kg)
            && fraction(b.limestone_calcite)
            && (b.sand_quartz + b.sand_kaolinite + b.sand_hematite - 1.0).abs() < 1e-12
            && (b.cullet_sio2 + b.cullet_na2o + b.cullet_cao - 1.0).abs() < 1e-12)
        {
            return Err(bad("bench"));
        }
        Ok(Params {
            melt: f.melt,
            stones: f.stones,
            bubbles: f.bubbles,
            levels: f.levels,
            viscosity: f.viscosity,
            color: f.color,
            forming: f.forming,
            annealing: f.annealing,
            bench: f.bench,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}
