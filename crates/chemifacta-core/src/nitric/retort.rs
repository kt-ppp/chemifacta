//! Soda nitre distilled with sulfuric acid in a retort (HP1a 4.1).
//!
//! 1. NaNO3 + H2SO4 -> NaHSO4 + HNO3, as far as the acid allows
//!    [simplification: complete at every allowed pot temperature].
//! 2. NaNO3 + NaHSO4 -> Na2SO4 + HNO3, a share of what the first stage
//!    leaves, rising linearly from 0 at 150 C to 1 at 250 C [provisional].
//! 3. A share of each stage's acid decomposes,
//!    4 HNO3 -> 4 NO2 + 2 H2O + O2: 1 % of the first, 10 % of the second
//!    [provisional].
//!
//! All the water leaves with the vapour, which leaves at the pot's
//! temperature [simplification]. The condenser keeps liquid acid; the oxides
//! and oxygen leave it carrying acid and water at the partial pressures of
//! the condensed liquid (ICT III), with the oxides at equilibrium at the
//! condenser's temperature. No air in the apparatus [simplification].

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    ATM_PA, Mixture, NitreCake, NitricAcidSolution, NitricError, Refusal, SodaNitre, Species,
    SulfuricAcid, check_elements, in_range,
    params::params,
    refused,
    thermo::{equilibrate, nitric_thermo},
    vle::partial_pressures,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortInput {
    pub nitre: SodaNitre,
    pub acid: SulfuricAcid,
    /// Temperature of the charge as put in, K.
    pub charge_k: f64,
    pub pot_k: f64,
    pub condenser_k: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortResult {
    /// NaNO3 through the first and second stages, mol.
    pub first_stage_mol: f64,
    pub second_stage_mol: f64,
    /// Share of the second stage reached at this pot temperature.
    pub second_stage_progress: f64,
    /// HNO3 decomposed, mol.
    pub decomposed_mol: f64,
    /// Liquid acid in the receiver.
    pub distillate: NitricAcidSolution,
    pub cake: NitreCake,
    /// Gas leaving the condenser, at the condenser's temperature.
    pub off_gas: Mixture,
    /// Heat into the pot and heat taken out in the condenser, J.
    pub pot_heat_j: f64,
    pub condenser_heat_j: f64,
}

/// Share of the second stage's possible NaNO3 that reacts at `pot_k`.
pub fn second_stage_progress(pot_k: f64) -> Result<f64, NitricError> {
    let r = params()?.retort;
    Ok(
        ((pot_k - r.second_stage_start_k) / (r.second_stage_complete_k - r.second_stage_start_k))
            .clamp(0.0, 1.0),
    )
}

pub fn distil(input: &RetortInput, elements: &ElementTable) -> Result<RetortResult, NitricError> {
    let r = params()?.retort;
    let RetortInput {
        nitre,
        acid,
        charge_k,
        pot_k,
        condenser_k,
    } = *input;
    nitre.validate()?;
    acid.validate()?;
    if !(nitre.sodium_nitrate > 0.0 && acid.sulfuric_acid > 0.0) {
        return Err(refused(Refusal::Input));
    }
    if !in_range(pot_k, r.pot_minimum_k, r.pot_maximum_k)
        || !in_range(condenser_k, r.condenser_minimum_k, r.condenser_maximum_k)
        || !in_range(charge_k, r.condenser_minimum_k, 323.15)
    {
        return Err(refused(Refusal::TemperatureRange));
    }
    if acid.mass_fraction(elements)? < r.minimum_acid_mass_fraction - 1e-9 {
        return Err(refused(Refusal::CompositionRange));
    }
    let first = nitre.sodium_nitrate.min(acid.sulfuric_acid);
    let progress = second_stage_progress(pot_k)?;
    let second = progress * (nitre.sodium_nitrate - first).max(0.0).min(first);
    let decomposed = r.first_stage_decomposition * first + r.second_stage_decomposition * second;
    let cake = NitreCake {
        sodium_hydrogen_sulfate: first - second,
        sodium_sulfate: second + nitre.sodium_sulfate,
        sulfuric_acid: (acid.sulfuric_acid - first).max(0.0),
        sodium_nitrate: (nitre.sodium_nitrate - first - second).max(0.0),
    };
    let nitric = first + second - decomposed;
    let water = nitre.water + acid.water + 0.5 * decomposed;
    let oxides = Mixture::of(&[
        (Species::NitrogenDioxide, decomposed),
        (Species::Oxygen, 0.25 * decomposed),
    ]);
    let (distillate, off_gas) = condense(nitric, water, &oxides, condenser_k, elements)?;
    check_elements(
        &[nitre.element_mol(elements)?, acid.element_mol(elements)?],
        &[
            distillate.element_mol(elements)?,
            cake.element_mol(elements)?,
            off_gas.element_mol(elements)?,
        ],
        "retort",
    )?;
    let th = nitric_thermo()?;
    let charge_h = th.soda_nitre(&nitre, charge_k)? + th.sulfuric_solution(&acid, charge_k)?;
    let vapour = Mixture::of(&[
        (Species::NitricAcid, nitric),
        (Species::Water, water),
        (Species::NitrogenDioxide, decomposed),
        (Species::Oxygen, 0.25 * decomposed),
    ]);
    let vapour_h = th.gas(&vapour, pot_k)?;
    let pot_heat_j = th.nitre_cake(&cake, pot_k)? + vapour_h - charge_h;
    let condenser_heat_j =
        vapour_h - th.nitric_solution(&distillate, condenser_k)? - th.gas(&off_gas, condenser_k)?;
    Ok(RetortResult {
        first_stage_mol: first,
        second_stage_mol: second,
        second_stage_progress: progress,
        decomposed_mol: decomposed,
        distillate,
        cake,
        off_gas,
        pot_heat_j,
        condenser_heat_j,
    })
}

/// Splits acid and water vapour and the uncondensable oxides at `t`.
fn condense(
    nitric: f64,
    water: f64,
    oxides: &Mixture,
    t: f64,
    elements: &ElementTable,
) -> Result<(NitricAcidSolution, Mixture), NitricError> {
    let all_vapour = || -> Result<(NitricAcidSolution, Mixture), NitricError> {
        let mut gas = equilibrate(oxides, t, nitric + water)?;
        gas.nitric_acid += nitric;
        gas.water += water;
        Ok((NitricAcidSolution::default(), gas))
    };
    let (mut carried_acid, mut carried_water) = (0.0_f64, 0.0_f64);
    for _ in 0..500 {
        let liquid = NitricAcidSolution {
            nitric_acid: (nitric - carried_acid).max(0.0),
            water: (water - carried_water).max(0.0),
        };
        if liquid.total_mol() <= 1e-12 * (nitric + water) {
            return all_vapour();
        }
        let (pa, pw) = partial_pressures(liquid.mass_fraction(elements)?, t)?;
        let free = 1.0 - (pa + pw) / ATM_PA;
        if free <= 1e-6 {
            return all_vapour();
        }
        let gas = equilibrate(oxides, t, carried_acid + carried_water)?;
        let total = gas.total() / free;
        let next_acid = (total * pa / ATM_PA).min(nitric);
        let next_water = (total * pw / ATM_PA).min(water);
        let change = (next_acid - carried_acid).abs() + (next_water - carried_water).abs();
        if change <= 1e-13 * (nitric + water) {
            let liquid = NitricAcidSolution {
                nitric_acid: nitric - next_acid,
                water: water - next_water,
            };
            let mut gas = equilibrate(oxides, t, next_acid + next_water)?;
            gas.nitric_acid += next_acid;
            gas.water += next_water;
            return Ok((liquid, gas));
        }
        carried_acid = 0.5 * (carried_acid + next_acid);
        carried_water = 0.5 * (carried_water + next_water);
    }
    Err(refused(Refusal::NotConverged))
}
