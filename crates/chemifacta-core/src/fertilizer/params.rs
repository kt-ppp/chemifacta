//! Provisional and simplified settings of the ACID2b acid and fertilizer
//! model (`data/fertilizer/fertilizer.toml`). Nothing here is a measured
//! property.

use std::sync::OnceLock;

use serde::Deserialize;

use super::Error;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    classification: String,
    hcl_generator: HclGenerator,
    hcl_absorption: HclAbsorption,
    superphosphate: Superphosphate,
    ammonium_sulfate: AmmoniumSulfate,
    analysis: Analysis,
    bench: Bench,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HclGenerator {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub roasting_onset_k: f64,
    pub roasting_full_k: f64,
    pub time_constant_s: f64,
    pub handling_s: f64,
}

impl HclGenerator {
    /// Share of the second-stage reaction (NaHSO4 + NaCl -> Na2SO4 + HCl)
    /// active at `temperature_k`.
    pub fn second_stage_factor(&self, temperature_k: f64) -> f64 {
        if temperature_k <= self.roasting_onset_k {
            0.0
        } else if temperature_k >= self.roasting_full_k {
            1.0
        } else {
            (temperature_k - self.roasting_onset_k) / (self.roasting_full_k - self.roasting_onset_k)
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HclAbsorption {
    pub minimum_inlet_k: f64,
    pub boiling_k: f64,
    pub max_mass_fraction_at_293k: f64,
    pub max_mass_fraction_at_boiling: f64,
    pub reference_vle_k: f64,
    pub liquid_cp_j_per_kg_k: f64,
    pub handling_s: f64,
}

impl HclAbsorption {
    /// Upper-bound HCl mass fraction in aqueous solution at `temperature_k`
    /// [simplification].
    pub fn max_mass_fraction(&self, temperature_k: f64) -> f64 {
        if temperature_k <= self.reference_vle_k {
            self.max_mass_fraction_at_293k
        } else if temperature_k >= self.boiling_k {
            self.max_mass_fraction_at_boiling
        } else {
            let span = self.boiling_k - self.reference_vle_k;
            let t = (temperature_k - self.reference_vle_k) / span;
            self.max_mass_fraction_at_293k
                - t * (self.max_mass_fraction_at_293k - self.max_mass_fraction_at_boiling)
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Superphosphate {
    pub initial_conversion_share: f64,
    pub curing_time_constant_days: f64,
    pub upper_bound_days: f64,
    pub maximum_curing_days: f64,
    pub dcpd_conversion_share: f64,
    pub initial_reversion_share: f64,
    pub cured_reversion_share: f64,
    pub steam_evaporated_per_mol_acid: f64,
    pub wet_paste_threshold: f64,
    pub mix_handling_s: f64,
}

impl Superphosphate {
    /// Fraction of the remaining gap to the stoichiometric upper bound
    /// closed during `days` of curing [simplification].
    pub fn curing_closure(&self, days: f64) -> f64 {
        if days <= 0.0 {
            0.0
        } else if days >= self.upper_bound_days {
            1.0
        } else {
            let raw = 1.0 - (-days / self.curing_time_constant_days).exp();
            let at_cap = 1.0 - (-self.upper_bound_days / self.curing_time_constant_days).exp();
            (raw / at_cap).min(1.0)
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmoniumSulfate {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub solubility_at_273k_kg_per_kg_water: f64,
    pub solubility_slope_per_k: f64,
    pub base_unneutralized_volatilization_share: f64,
    pub maximum_evaporate_share: f64,
    pub crystallize_s: f64,
}

impl AmmoniumSulfate {
    /// Solubility of `(NH4)2SO4` in water at `temperature_k`, kg per kg H2O
    /// [simplification].
    pub fn solubility_kg_per_kg_water(&self, temperature_k: f64) -> f64 {
        self.solubility_at_273k_kg_per_kg_water
            + self.solubility_slope_per_k * (temperature_k - 273.15).max(0.0)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Analysis {
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
    pub standard_naoh_mol_per_l: f64,
    pub burette_resolution_m3: f64,
    pub burette_half_width_m3: f64,
    pub minimum_ignition_k: f64,
    pub maximum_ignition_k: f64,
    pub titrate_s: f64,
    pub extract_s: f64,
    pub precipitate_s: f64,
    pub ignite_s: f64,
    pub observe_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub salt_kg: f64,
    pub salt_nacl_fraction: f64,
    pub salt_water_fraction: f64,
    pub chamber_acid_kg: f64,
    pub chamber_acid_h2so4_fraction: f64,
    pub strong_acid_kg: f64,
    pub strong_acid_h2so4_fraction: f64,
    pub water_kg: f64,
    pub bone_ash_kg: f64,
    pub bone_ash_whitlockite: f64,
    pub bone_ash_calcite: f64,
    pub bone_ash_quartz: f64,
    pub bone_ash_water: f64,
    pub sc_rock_kg: f64,
    pub sc_rock_fluorapatite: f64,
    pub sc_rock_calcite: f64,
    pub sc_rock_quartz: f64,
    pub sc_rock_hematite: f64,
    pub sc_rock_alumina: f64,
    pub sc_rock_water: f64,
    pub fl_rock_kg: f64,
    pub fl_rock_fluorapatite: f64,
    pub fl_rock_calcite: f64,
    pub fl_rock_quartz: f64,
    pub fl_rock_hematite: f64,
    pub fl_rock_alumina: f64,
    pub fl_rock_water: f64,
    pub ammonia_liquor_kg: f64,
    pub ammonia_liquor_nh3_fraction: f64,
}

#[derive(Debug, Clone)]
pub struct Params {
    pub hcl_generator: HclGenerator,
    pub hcl_absorption: HclAbsorption,
    pub superphosphate: Superphosphate,
    pub ammonium_sulfate: AmmoniumSulfate,
    pub analysis: Analysis,
    pub bench: Bench,
}

pub const SOURCE: &str = include_str!("../../../../data/fertilizer/fertilizer.toml");

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, Error>> = OnceLock::new();
    P.get_or_init(|| {
        let f: File = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let bad = |what: &str| Error::Data(format!("fertilizer settings: {what}"));
        if f.schema_version != 1 || f.classification != "provisional" {
            return Err(bad("header"));
        }
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let frac = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let g = &f.hcl_generator;
        if !(pos(g.minimum_k)
            && g.minimum_k < g.roasting_onset_k
            && g.roasting_onset_k < g.roasting_full_k
            && g.roasting_full_k <= g.maximum_k
            && pos(g.time_constant_s)
            && pos(g.handling_s))
        {
            return Err(bad("hcl_generator"));
        }
        let a = &f.hcl_absorption;
        if !(pos(a.minimum_inlet_k)
            && a.minimum_inlet_k < a.reference_vle_k
            && a.reference_vle_k < a.boiling_k
            && frac(a.max_mass_fraction_at_boiling)
            && frac(a.max_mass_fraction_at_293k)
            && a.max_mass_fraction_at_boiling < a.max_mass_fraction_at_293k
            && pos(a.liquid_cp_j_per_kg_k)
            && pos(a.handling_s))
        {
            return Err(bad("hcl_absorption"));
        }
        let s = &f.superphosphate;
        if !(frac(s.initial_conversion_share)
            && s.initial_conversion_share > 0.0
            && pos(s.curing_time_constant_days)
            && pos(s.upper_bound_days)
            && s.upper_bound_days <= s.maximum_curing_days
            && frac(s.dcpd_conversion_share)
            && frac(s.initial_reversion_share)
            && frac(s.cured_reversion_share)
            && s.initial_reversion_share <= s.cured_reversion_share
            && s.steam_evaporated_per_mol_acid >= 0.0
            && frac(s.wet_paste_threshold)
            && pos(s.mix_handling_s))
        {
            return Err(bad("superphosphate"));
        }
        let am = &f.ammonium_sulfate;
        if !(pos(am.minimum_k)
            && am.minimum_k < am.maximum_k
            && pos(am.solubility_at_273k_kg_per_kg_water)
            && am.solubility_slope_per_k >= 0.0
            && frac(am.base_unneutralized_volatilization_share)
            && frac(am.maximum_evaporate_share)
            && am.maximum_evaporate_share > 0.0
            && pos(am.crystallize_s))
        {
            return Err(bad("ammonium_sulfate"));
        }
        let an = &f.analysis;
        if !(pos(an.minimum_sample_kg)
            && an.minimum_sample_kg < an.maximum_sample_kg
            && pos(an.standard_naoh_mol_per_l)
            && pos(an.burette_resolution_m3)
            && pos(an.burette_half_width_m3)
            && pos(an.minimum_ignition_k)
            && an.minimum_ignition_k < an.maximum_ignition_k
            && pos(an.titrate_s)
            && pos(an.extract_s)
            && pos(an.precipitate_s)
            && pos(an.ignite_s)
            && pos(an.observe_s))
        {
            return Err(bad("analysis"));
        }
        Ok(Params {
            hcl_generator: f.hcl_generator,
            hcl_absorption: f.hcl_absorption,
            superphosphate: f.superphosphate,
            ammonium_sulfate: f.ammonium_sulfate,
            analysis: f.analysis,
            bench: f.bench,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}
