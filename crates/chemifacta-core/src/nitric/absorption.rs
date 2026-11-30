//! Nitrogen oxides absorbed in water towers, and what is left in a soda
//! tower (HP1a 4.3).
//!
//! Water towers [provisional form]: each tower (on the bench each wash
//! bottle) takes half of the oxides that reach it, the train at most 97 %;
//! the share is the same for NO, NO2 and N2O4. The oxides taken become acid
//! with the oxygen of the gas and any secondary air,
//! NOx + (5 - 2x)/4 O2 + 1/2 H2O -> HNO3 (x oxygen atoms per N). The acid
//! vapour in the incoming gas is taken up. The liquid and the tail gas are
//! at the water's temperature; the tail leaves with acid and water at the
//! liquid's partial pressures (ICT III) and its remaining oxides at
//! equilibrium. The acid may reach 50 % HNO3, or 65 % with water at 10 C or
//! colder; a run that would make it stronger is refused.
//!
//! Soda tower: NO + NO2 + Na2CO3 -> 2 NaNO2 + CO2, then the NO2 left
//! 2 NO2 + Na2CO3 -> NaNO3 + NaNO2 + CO2; all that can pair is taken
//! [simplification]; NO without NO2 passes. The gas keeps its water
//! [simplification].

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    ATM_PA, GasLot, Mixture, NitricAcidSolution, NitricError, REFERENCE_K, Refusal, SodaLiquor,
    check_elements, in_range,
    oxidation::air,
    params::params,
    refused,
    thermo::{equilibrate, nitric_thermo},
    vle::partial_pressures,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TowerInput {
    pub gas: GasLot,
    /// Air added before the towers, mol (0 for none).
    pub secondary_air_mol: f64,
    pub towers: u32,
    /// Water, or weak acid, in the towers.
    pub absorbent: NitricAcidSolution,
    pub water_k: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TowerResult {
    /// Share of the oxides taken by the towers.
    pub efficiency: f64,
    pub absorbed_n_mol: f64,
    pub oxygen_used_mol: f64,
    pub acid: NitricAcidSolution,
    pub acid_mass_fraction: f64,
    /// The gas leaving the towers.
    pub tail: GasLot,
    /// Heat taken out by cooling water, J.
    pub cooling_heat_j: f64,
}

/// Share of the oxides that `towers` towers take.
pub fn tower_efficiency(towers: u32) -> Result<f64, NitricError> {
    let a = params()?.absorption;
    if towers == 0 || towers > a.maximum_towers {
        return Err(refused(Refusal::TowersRange));
    }
    let passed = (1.0 - a.share_per_tower).powi(towers as i32);
    Ok((1.0 - passed).min(a.maximum_efficiency))
}

/// The strongest acid water at `water_k` may make, mass fraction.
pub fn strength_limit(water_k: f64) -> Result<f64, NitricError> {
    let a = params()?.absorption;
    Ok(if water_k <= a.cold_water_maximum_k + 1e-9 {
        a.cold_maximum_acid_mass_fraction
    } else {
        a.maximum_acid_mass_fraction
    })
}

pub fn absorb(input: &TowerInput, elements: &ElementTable) -> Result<TowerResult, NitricError> {
    let a = params()?.absorption;
    let TowerInput {
        gas,
        secondary_air_mol,
        towers,
        absorbent,
        water_k,
    } = input;
    let (towers, water_k) = (*towers, *water_k);
    let efficiency = tower_efficiency(towers)?;
    gas.amounts.validate()?;
    absorbent.validate()?;
    if !(secondary_air_mol.is_finite() && *secondary_air_mol >= 0.0 && absorbent.water > 0.0) {
        return Err(refused(Refusal::Input));
    }
    if !in_range(water_k, a.water_minimum_k, a.water_maximum_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    // Ammonia would not pass an acid tower unchanged.
    if gas.amounts.ammonia > 0.0 {
        return Err(refused(Refusal::CompositionRange));
    }
    let secondary = air(*secondary_air_mol)?;
    let mixed = gas.amounts.plus(&secondary);
    let pool = mixed.nitrogen_oxide_n();
    if pool + mixed.nitric_acid <= 1e-15 {
        return Err(refused(Refusal::NoNitrogenOxides));
    }
    let absorbed = efficiency * pool;
    let monoxide_share = if pool > 0.0 {
        mixed.nitric_oxide / pool
    } else {
        0.0
    };
    let oxygen_used = absorbed * (0.75 * monoxide_share + 0.25 * (1.0 - monoxide_share));
    if oxygen_used > mixed.oxygen + 1e-12 {
        return Err(refused(Refusal::OxygenShort));
    }
    let mut rest = mixed;
    rest.oxygen = (mixed.oxygen - oxygen_used).max(0.0);
    rest.nitric_oxide *= 1.0 - efficiency;
    rest.nitrogen_dioxide *= 1.0 - efficiency;
    rest.dinitrogen_tetroxide *= 1.0 - efficiency;
    rest.nitric_acid = 0.0;
    rest.water = 0.0;
    let nitric = absorbent.nitric_acid + mixed.nitric_acid + absorbed;
    let water = absorbent.water + mixed.water - 0.5 * absorbed;
    if water <= 0.0 {
        return Err(refused(Refusal::AcidTooStrong));
    }
    let (mut carried_acid, mut carried_water) = (0.0_f64, 0.0_f64);
    for _ in 0..500 {
        let liquid = NitricAcidSolution {
            nitric_acid: (nitric - carried_acid).max(0.0),
            water: water - carried_water,
        };
        if liquid.water <= 0.0 {
            return Err(refused(Refusal::AcidTooStrong));
        }
        let (pa, pw) = partial_pressures(liquid.mass_fraction(elements)?, water_k)?;
        let free = 1.0 - (pa + pw) / ATM_PA;
        if free <= 1e-6 {
            return Err(refused(Refusal::TemperatureRange));
        }
        let dry = equilibrate(&rest, water_k, carried_acid + carried_water)?;
        let total = dry.total() / free;
        let next_acid = (total * pa / ATM_PA).min(nitric);
        let next_water = total * pw / ATM_PA;
        if next_water >= water {
            return Err(refused(Refusal::AcidTooStrong));
        }
        let change = (next_acid - carried_acid).abs() + (next_water - carried_water).abs();
        if change <= 1e-13 * (nitric + water) {
            let acid = NitricAcidSolution {
                nitric_acid: nitric - next_acid,
                water: water - next_water,
            };
            let strength = acid.mass_fraction(elements)?;
            if strength > strength_limit(water_k)? + 1e-9 {
                return Err(refused(Refusal::AcidTooStrong));
            }
            let mut tail = equilibrate(&rest, water_k, next_acid + next_water)?;
            tail.nitric_acid += next_acid;
            tail.water += next_water;
            check_elements(
                &[
                    gas.amounts.element_mol(elements)?,
                    secondary.element_mol(elements)?,
                    absorbent.element_mol(elements)?,
                ],
                &[acid.element_mol(elements)?, tail.element_mol(elements)?],
                "absorption towers",
            )?;
            let th = nitric_thermo()?;
            let heat_in = th.gas(&gas.amounts, gas.temperature_k)?
                + th.gas(&secondary, REFERENCE_K)?
                + th.nitric_solution(absorbent, water_k)?;
            let heat_out = th.gas(&tail, water_k)? + th.nitric_solution(&acid, water_k)?;
            return Ok(TowerResult {
                efficiency,
                absorbed_n_mol: absorbed,
                oxygen_used_mol: oxygen_used,
                acid,
                acid_mass_fraction: strength,
                tail: GasLot {
                    amounts: tail,
                    temperature_k: water_k,
                },
                cooling_heat_j: heat_in - heat_out,
            });
        }
        carried_acid = 0.5 * (carried_acid + next_acid);
        carried_water = 0.5 * (carried_water + next_water);
    }
    Err(refused(Refusal::NotConverged))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SodaInput {
    pub gas: GasLot,
    pub liquor: SodaLiquor,
    pub liquor_k: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SodaResult {
    pub absorbed_n_mol: f64,
    pub carbonate_used_mol: f64,
    pub gas: GasLot,
    pub liquor: SodaLiquor,
    pub cooling_heat_j: f64,
}

pub fn soda_tower(input: &SodaInput, elements: &ElementTable) -> Result<SodaResult, NitricError> {
    let p = params()?;
    let SodaInput {
        gas,
        liquor,
        liquor_k,
    } = input;
    let liquor_k = *liquor_k;
    gas.amounts.validate()?;
    liquor.validate()?;
    if !(liquor.sodium_carbonate > 0.0 && liquor.water > 0.0) {
        return Err(refused(Refusal::Input));
    }
    if !in_range(
        liquor_k,
        p.absorption.water_minimum_k,
        p.absorption.water_maximum_k,
    ) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let sodium = liquor.sodium_carbonate + 0.5 * (liquor.sodium_nitrite + liquor.sodium_nitrate);
    if liquor.water < p.soda.minimum_water_per_carbonate * sodium - 1e-9 {
        return Err(refused(Refusal::CompositionRange));
    }
    if gas.amounts.ammonia > 0.0 {
        return Err(refused(Refusal::CompositionRange));
    }
    let monoxide = gas.amounts.nitric_oxide;
    let dioxide = gas.amounts.nitrogen_dioxide + 2.0 * gas.amounts.dinitrogen_tetroxide;
    if dioxide <= 1e-15 {
        return Err(refused(Refusal::NoNitrogenOxides));
    }
    let pairs = monoxide.min(dioxide);
    let extra = dioxide - pairs;
    let carbonate = pairs + 0.5 * extra;
    if carbonate > liquor.sodium_carbonate + 1e-12 {
        return Err(refused(Refusal::SodaShort));
    }
    let mut out: Mixture = gas.amounts;
    out.nitric_oxide = monoxide - pairs;
    out.nitrogen_dioxide = 0.0;
    out.dinitrogen_tetroxide = 0.0;
    out.carbon_dioxide += carbonate;
    let after = SodaLiquor {
        sodium_carbonate: (liquor.sodium_carbonate - carbonate).max(0.0),
        sodium_nitrite: liquor.sodium_nitrite + 2.0 * pairs + 0.5 * extra,
        sodium_nitrate: liquor.sodium_nitrate + 0.5 * extra,
        water: liquor.water,
    };
    check_elements(
        &[
            gas.amounts.element_mol(elements)?,
            liquor.element_mol(elements)?,
        ],
        &[out.element_mol(elements)?, after.element_mol(elements)?],
        "soda tower",
    )?;
    let th = nitric_thermo()?;
    let heat_in = th.gas(&gas.amounts, gas.temperature_k)? + th.soda_liquor(liquor, liquor_k)?;
    let heat_out = th.gas(&out, liquor_k)? + th.soda_liquor(&after, liquor_k)?;
    Ok(SodaResult {
        absorbed_n_mol: pairs + dioxide,
        carbonate_used_mol: carbonate,
        gas: GasLot {
            amounts: out,
            temperature_k: liquor_k,
        },
        liquor: after,
        cooling_heat_j: heat_in - heat_out,
    })
}
