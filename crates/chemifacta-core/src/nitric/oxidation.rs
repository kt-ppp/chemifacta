//! Ammonia and dry air through platinum gauze (HP1a 4.3, 7.2).
//!
//! 4 NH3 + 5 O2 -> 4 NO + 6 H2O for the share of the yield, the rest
//! 4 NH3 + 3 O2 -> 2 N2 + 6 H2O; all ammonia reacts [simplification]. The
//! yield is 92 % when the mixture is preheated (to 100 C or more) or the
//! gauze is heated electrically, else 88 % [source range, point chosen].
//! The gauze temperature is the adiabatic one (NASA heat balance), or with
//! electric heating the chosen one; outside 750-850 C the run is refused.
//! The gas leaving the gauze is then cooled: water condenses (as pure water,
//! no oxides dissolved [simplification]) and the oxides come to equilibrium
//! with the oxygen left, the cooling taken as slow enough for that
//! [simplification]. The platinum is not consumed (its cost is a fixed cost
//! of the works).

use serde::{Deserialize, Serialize};

use crate::{
    electro::water_saturation_pressure_pa, element::ElementTable,
    high_pressure::purification::dry_air,
};

use super::{
    ATM_PA, Mixture, NitricError, REFERENCE_K, Refusal, Species, check_elements, data_error,
    in_range, molar_mass_kg,
    params::params,
    refused,
    thermo::{equilibrate, nitric_thermo},
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Heating {
    /// The mixture at room temperature.
    Unheated,
    /// The mixture preheated to `feed_k`.
    Preheated { feed_k: f64 },
    /// The gauze held at `gauze_k` by an electric current.
    Electric { gauze_k: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OxidationInput {
    pub ammonia_mol: f64,
    /// Dry air, mol.
    pub air_mol: f64,
    pub heating: Heating,
    /// Temperature the gas is cooled to, K.
    pub cooled_k: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OxidationResult {
    /// Mole fraction of NH3 in the feed.
    pub ammonia_fraction: f64,
    /// Share of the ammonia that became NO.
    pub yield_to_nitric_oxide: f64,
    pub gauze_k: f64,
    /// The gas as it leaves the gauze.
    pub hot_gas: Mixture,
    /// The cooled gas, at `cooled_k`.
    pub gas: Mixture,
    /// Water condensed on cooling, mol.
    pub condensed_water_mol: f64,
    /// Heat to preheat the mixture, electric heat to the gauze and heat taken
    /// out on cooling, J.
    pub preheat_heat_j: f64,
    pub electric_heat_j: f64,
    pub cooling_heat_j: f64,
}

/// Dry air as a mixture of the model's gases.
pub fn air(mol: f64) -> Result<Mixture, NitricError> {
    let a = dry_air()?;
    Ok(Mixture::of(&[
        (Species::Nitrogen, a.nitrogen * mol),
        (Species::Oxygen, a.oxygen * mol),
        (Species::Argon, a.argon * mol),
        (Species::CarbonDioxide, a.carbon_dioxide * mol),
    ]))
}

pub fn oxidize(
    input: &OxidationInput,
    elements: &ElementTable,
) -> Result<OxidationResult, NitricError> {
    let o = params()?.oxidation;
    let OxidationInput {
        ammonia_mol,
        air_mol,
        heating,
        cooled_k,
    } = *input;
    if !(ammonia_mol.is_finite() && ammonia_mol > 0.0 && air_mol.is_finite() && air_mol > 0.0) {
        return Err(refused(Refusal::Input));
    }
    if !in_range(cooled_k, o.cooled_minimum_k, o.cooled_maximum_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let fraction = ammonia_mol / (ammonia_mol + air_mol);
    if fraction < o.minimum_ammonia_fraction - 1e-9 {
        return Err(refused(Refusal::CompositionRange));
    }
    if fraction > o.maximum_ammonia_fraction + 1e-9 {
        return Err(refused(Refusal::ExplosiveMixture));
    }
    let (feed_k, heated) = match heating {
        Heating::Unheated => (o.feed_k, false),
        Heating::Preheated { feed_k } => {
            if !in_range(feed_k, o.feed_k, o.preheat_maximum_k) {
                return Err(refused(Refusal::TemperatureRange));
            }
            (feed_k, feed_k >= o.preheat_counts_from_k - 1e-9)
        }
        Heating::Electric { gauze_k } => {
            if !in_range(gauze_k, o.gauze_minimum_k, o.gauze_maximum_k) {
                return Err(refused(Refusal::TemperatureRange));
            }
            (o.feed_k, true)
        }
    };
    let selectivity = if heated {
        o.yield_heated
    } else {
        o.yield_unheated
    };
    let mut feed = air(air_mol)?;
    feed.ammonia += ammonia_mol;
    let used_oxygen = ammonia_mol * (1.25 * selectivity + 0.75 * (1.0 - selectivity));
    if feed.oxygen < used_oxygen {
        return Err(refused(Refusal::OxygenShort));
    }
    let mut hot = feed;
    hot.ammonia = 0.0;
    hot.oxygen -= used_oxygen;
    hot.nitric_oxide += selectivity * ammonia_mol;
    hot.nitrogen += 0.5 * (1.0 - selectivity) * ammonia_mol;
    hot.water += 1.5 * ammonia_mol;
    let th = nitric_thermo()?;
    let cold_feed_h = th.gas(&feed, REFERENCE_K)?;
    let feed_h = th.gas(&feed, feed_k)?;
    let (gauze_k, electric_heat_j) = match heating {
        Heating::Electric { gauze_k } => {
            let q = th.gas(&hot, gauze_k)? - feed_h;
            // The gas alone would already be hotter than the chosen gauze.
            if q < 0.0 {
                return Err(refused(Refusal::TemperatureRange));
            }
            (gauze_k, q)
        }
        _ => {
            let (mut lo, mut hi) = (REFERENCE_K, 3000.0_f64);
            for _ in 0..100 {
                let mid = 0.5 * (lo + hi);
                if th.gas(&hot, mid)? > feed_h {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let t = 0.5 * (lo + hi);
            if !in_range(t, o.gauze_minimum_k, o.gauze_maximum_k) {
                return Err(refused(Refusal::TemperatureRange));
            }
            (t, 0.0)
        }
    };
    let (gas, condensed) = cool(&hot, cooled_k)?;
    check_elements(
        &[feed.element_mol(elements)?],
        &[
            gas.element_mol(elements)?,
            super::element_totals(&[("H2O", condensed)], elements)?,
        ],
        "ammonia oxidation",
    )?;
    let cooling_heat_j = th.gas(&hot, gauze_k)?
        - th.gas(&gas, cooled_k)?
        - condensed * th.liquid_water_molar(cooled_k)?;
    Ok(OxidationResult {
        ammonia_fraction: fraction,
        yield_to_nitric_oxide: selectivity,
        gauze_k,
        hot_gas: hot,
        gas,
        condensed_water_mol: condensed,
        preheat_heat_j: feed_h - cold_feed_h,
        electric_heat_j,
        cooling_heat_j,
    })
}

/// Cools a gas to `t` at 1 atm: water condenses down to saturation and the
/// oxides come to equilibrium.
pub fn cool(gas: &Mixture, t: f64) -> Result<(Mixture, f64), NitricError> {
    let saturation = water_saturation_pressure_pa(t).map_err(data_error)?;
    if saturation >= ATM_PA {
        return Err(refused(Refusal::TemperatureRange));
    }
    let mut condensed = 0.0;
    for _ in 0..100 {
        let mut wet = *gas;
        wet.water = gas.water - condensed;
        let out = equilibrate(&wet, t, 0.0)?;
        let dry = out.total() - out.water;
        let held = saturation / (ATM_PA - saturation) * dry;
        let next = (gas.water - held).max(0.0);
        if (next - condensed).abs() <= 1e-13 * gas.total().max(1e-12) {
            let mut wet = *gas;
            wet.water = gas.water - next;
            return Ok((equilibrate(&wet, t, 0.0)?, next));
        }
        condensed = next;
    }
    Err(refused(Refusal::NotConverged))
}

/// The soda nitre that a lead chamber's nitre pot would need to give the
/// same nitrogen oxides as `gas` (1 mol NaNO3 for each N in NO, NO2 and
/// N2O4).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitreEquivalent {
    pub nitrogen_oxide_n_mol: f64,
    pub sodium_nitrate_kg: f64,
}

pub fn nitre_equivalent(
    gas: &Mixture,
    elements: &ElementTable,
) -> Result<NitreEquivalent, NitricError> {
    gas.validate()?;
    let n = gas.nitrogen_oxide_n();
    Ok(NitreEquivalent {
        nitrogen_oxide_n_mol: n,
        sodium_nitrate_kg: n * molar_mass_kg("NaNO3", elements)?,
    })
}
