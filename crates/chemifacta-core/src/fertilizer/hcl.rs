//! ACID2b Decision 2: Hydrochloric acid generation (common salt + sulfuric
//! acid) and capture in a water absorption tower.
//!
//! In the absorption tower, the recovered hydrochloric acid concentration and
//! amount and the residual uncaptured HCl gas are determined by:
//! 1. **Contact capability** (`contact_ntu`): transfer fraction
//!    `eta = 1 - exp(-contact_ntu)`.
//! 2. **Water amount** (`water`): liquid mass dilutes the absorbed HCl and
//!    provides sensible heat capacity.
//! 3. **Heat rejection / cooling** (`cooling_conductance_w_per_k`): absorbing
//!    1 mol of HCl(g) into aqueous solution releases 74.8 kJ at 298.15 K
//!    (USGS B2131: `Cl-(aq) -167.1 kJ/mol` minus `HCl(g) -92.3 kJ/mol`).
//!    Uncooled or weakly cooled heat raises the outlet liquid temperature
//!    `outlet_temperature_k` toward boiling (373.15 K).
//! 4. **VLE concentration upper bound** [simplification]: because
//!    finite-concentration HCl-H2O VLE tables have unconfirmed redistribution
//!    permissions (ACID2a section 3), the maximum absorbable HCl mass fraction
//!    in the liquid is bounded by `w_max(T_out)`, decreasing linearly from
//!    38 wt % at 293.15 K to 20 wt % at 373.15 K.

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    Amounts, Error, MATERIAL_HCL_GAS, MATERIAL_HYDROCHLORIC_ACID, MATERIAL_SALT_CAKE,
    MATERIAL_WATER, check_conservation, enthalpy_298, fm, params::params,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HclGeneratorSettings {
    pub temperature_k: f64,
    pub hold_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HclGenerationResult {
    /// Solid salt-cake residue (`material.salt_cake`: `Na2SO4`, `NaHSO4`,
    /// unreacted `NaCl`, remaining `H2SO4` and `H2O`).
    pub residue: Lot,
    /// Evolved gas stream (`material.hcl_generator_gas`: `HCl(g)` and
    /// evaporated `H2O(g)`).
    pub off_gas: Lot,
    pub hcl_generated_mol: f64,
    pub steam_generated_mol: f64,
    pub na2so4_formed_mol: f64,
    pub nahso4_formed_mol: f64,
    /// Standard reaction enthalpy at 298.15 K (USGS B2131), J, evaluated when
    /// the reaction completes to `Na2SO4` without residual `NaHSO4` (whose
    /// formation enthalpy is not in USGS B2131).
    pub reaction_heat_298_j: Option<f64>,
}

/// Generate HCl off-gas and salt cake by heating common salt with sulfuric
/// acid.
pub fn generate_hcl_gas(
    salt: &Lot,
    sulfuric_acid: &Lot,
    settings: HclGeneratorSettings,
    elements: &ElementTable,
) -> Result<HclGenerationResult, Error> {
    let p = &params()?.hcl_generator;
    let t = settings.temperature_k;
    if !(t.is_finite() && settings.hold_s.is_finite() && settings.hold_s >= 0.0) {
        return Err(Error::Input(
            "HCl generator temperature and hold must be finite and nonnegative",
        ));
    }
    if t < p.minimum_k || t > p.maximum_k {
        return Err(Error::Range(
            "HCl generator temperature outside the salt-cake pan/roaster range",
        ));
    }
    salt.validate(elements)?;
    sulfuric_acid.validate(elements)?;
    let s_in = Amounts::of(salt)?;
    let a_in = Amounts::of(sulfuric_acid)?;
    if s_in.halite <= 0.0 {
        return Err(Error::Input("HCl generator requires a salt lot with NaCl"));
    }
    if a_in.sulfuric_acid <= 0.0 {
        return Err(Error::Input(
            "HCl generator requires a sulfuric acid lot with H2SO4",
        ));
    }
    let mut a = s_in.plus(&a_in);
    let kinetic = 1.0 - (-settings.hold_s / p.time_constant_s).exp();

    // Stage 1 (pan): NaCl + H2SO4 -> NaHSO4 + HCl(g).
    let stage1_bound = a.halite.min(a.sulfuric_acid);
    let stage1 = stage1_bound * kinetic;
    a.halite -= stage1;
    a.sulfuric_acid -= stage1;
    a.bisulfate += stage1;
    a.hcl_gas += stage1;

    // Stage 2 (roaster, above roasting_onset_k): NaHSO4 + NaCl -> Na2SO4 + HCl(g).
    let stage2_factor = p.second_stage_factor(t) * kinetic;
    let stage2_bound = a.bisulfate.min(a.halite);
    let stage2 = stage2_bound * stage2_factor;
    a.bisulfate -= stage2;
    a.halite -= stage2;
    a.thenardite += stage2;
    a.hcl_gas += stage2;

    // Free water evaporation into the gas stream during heating.
    let evap_share = ((t - p.minimum_k) / (393.15 - p.minimum_k)).clamp(0.0, 1.0) * kinetic;
    let steam_mol = a.water * evap_share;
    a.water -= steam_mol;
    a.steam += steam_mol;

    let gas_amounts = Amounts {
        hcl_gas: a.hcl_gas,
        steam: a.steam,
        nitrogen: a.nitrogen,
        oxygen: a.oxygen,
        co2_gas: a.co2_gas,
        ..Amounts::default()
    };

    a.hcl_gas = 0.0;
    a.steam = 0.0;
    a.nitrogen = 0.0;
    a.oxygen = 0.0;
    a.co2_gas = 0.0;

    let residue = a.lot(MATERIAL_SALT_CAKE, &salt.origin);
    let off_gas = gas_amounts.lot(MATERIAL_HCL_GAS, &salt.origin);

    check_conservation(
        &[salt, sulfuric_acid],
        &[&residue, &off_gas],
        &BTreeMap::new(),
        "HCl generation",
        elements,
    )?;

    let h = enthalpy_298()?;
    let reaction_heat_298_j = if (stage1 - stage2).abs() <= 1e-12 {
        Some(stage2 * h.salt_cake_reaction() + steam_mol * h.water_vaporization())
    } else {
        None
    };

    Ok(HclGenerationResult {
        residue,
        off_gas,
        hcl_generated_mol: stage1 + stage2,
        steam_generated_mol: steam_mol,
        na2so4_formed_mol: stage2,
        nahso4_formed_mol: stage1 - stage2,
        reaction_heat_298_j,
    })
}

use std::collections::BTreeMap;

/// Settings of a water absorption tower for hydrogen chloride gas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HclAbsorptionSettings {
    /// Inlet water and coolant temperature, K (273.15..=373.15 K).
    pub inlet_temperature_k: f64,
    /// Lumped heat rejection conductance `UA` to coolant at
    /// `inlet_temperature_k`, W/K (>= 0).
    pub cooling_conductance_w_per_k: f64,
    /// Number of mass-transfer units (NTU > 0) of the absorption tower /
    /// Woulfe bottle train.
    pub contact_ntu: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HclAbsorptionResult {
    /// Recovered aqueous hydrochloric acid (`material.hydrochloric_acid`).
    pub recovered_acid: Lot,
    /// Uncaptured residual tail gas (`material.hcl_generator_gas`).
    pub residual_gas: Lot,
    pub absorbed_hcl_mol: f64,
    pub residual_hcl_mol: f64,
    pub condensed_steam_mol: f64,
    pub recovered_hcl_mass_fraction: f64,
    pub contact_transfer_fraction: f64,
    pub vle_max_mass_fraction: f64,
    pub outlet_temperature_k: f64,
    /// Standard absorption enthalpy at 298.15 K (USGS B2131), J (negative:
    /// exothermic heat released).
    pub absorption_heat_298_j: f64,
    /// Heat removed by tower cooling, J (>= 0).
    pub cooling_removed_j: f64,
    /// Sensible heat gained by the liquid stream, J (>= 0).
    pub liquid_sensible_gain_j: f64,
    /// Always false: finite-concentration HCl-H2O VLE tables are not cleared
    /// in the ledger, so the concentration cap is an upper-bound model
    /// [simplification].
    pub vle_table_cleared: bool,
}

/// Absorb hydrogen chloride from `gas` into `absorbent` (water or dilute
/// hydrochloric acid) in a water absorption tower.
pub fn absorb_hcl(
    gas: &Lot,
    absorbent: &Lot,
    settings: HclAbsorptionSettings,
    elements: &ElementTable,
) -> Result<HclAbsorptionResult, Error> {
    let p = &params()?.hcl_absorption;
    let t_in = settings.inlet_temperature_k;
    if !(t_in.is_finite()
        && settings.cooling_conductance_w_per_k.is_finite()
        && settings.cooling_conductance_w_per_k >= 0.0
        && settings.contact_ntu.is_finite()
        && settings.contact_ntu > 0.0)
    {
        return Err(Error::Input(
            "HCl absorption settings must be finite with positive NTU and nonnegative cooling",
        ));
    }
    if t_in < p.minimum_inlet_k || t_in >= p.boiling_k {
        return Err(Error::Range(
            "absorber inlet temperature outside the liquid water range",
        ));
    }
    gas.validate(elements)?;
    absorbent.validate(elements)?;
    let g_in = Amounts::of(gas)?;
    let l_in = Amounts::of(absorbent)?;
    if g_in.hcl_gas <= 0.0 {
        return Err(Error::Input("feed gas contains no HCl(g) to absorb"));
    }
    if absorbent.material != MATERIAL_WATER && absorbent.material != MATERIAL_HYDROCHLORIC_ACID {
        return Err(Error::Input(
            "absorbent must be water or dilute hydrochloric acid",
        ));
    }
    if l_in.water <= 0.0 || (l_in.h_plus - l_in.cl_minus).abs() > 1e-12 {
        return Err(Error::Input("absorbent must contain liquid water"));
    }

    let h = enthalpy_298()?;
    let hcl_m = fm("HCl", elements)?;
    let h2o_m = fm("H2O", elements)?;
    let contact_eta = 1.0 - (-settings.contact_ntu).exp();
    let max_contact_hcl = g_in.hcl_gas * contact_eta;
    // Steam in the hot generator gas condenses in the water tower up to the
    // contact transfer fraction.
    let condensed_steam = g_in.steam * contact_eta;
    let water_liq_mol = l_in.water + condensed_steam;
    let water_liq_kg = water_liq_mol * h2o_m;
    let initial_hcl_mol = l_in.cl_minus;
    let initial_liq_kg = water_liq_kg + initial_hcl_mol * hcl_m;

    let heat_per_mol_hcl = -h.hcl_absorption(); // +74800 J/mol released
    let c_liq = initial_liq_kg * p.liquid_cp_j_per_kg_k;
    let ua_t = settings.cooling_conductance_w_per_k * p.handling_s;
    let thermal_denom = (c_liq + ua_t).max(1e-9);

    let temp_at = |n_abs: f64| -> f64 { t_in + (n_abs * heat_per_mol_hcl) / thermal_denom };
    let feasible = |n_abs: f64| -> bool {
        let t_out = temp_at(n_abs);
        if t_out > p.boiling_k {
            return false;
        }
        let hcl_kg = (initial_hcl_mol + n_abs) * hcl_m;
        let tot_kg = water_liq_kg + hcl_kg;
        let w = if tot_kg > 0.0 { hcl_kg / tot_kg } else { 0.0 };
        w <= p.max_mass_fraction(t_out) + 1e-15
    };

    let absorbed_hcl = if !feasible(0.0) {
        0.0
    } else if feasible(max_contact_hcl) {
        max_contact_hcl
    } else {
        let (mut lo, mut hi) = (0.0, max_contact_hcl);
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if feasible(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    };

    let outlet_temperature_k = temp_at(absorbed_hcl);
    let vle_max_mass_fraction = p.max_mass_fraction(outlet_temperature_k);
    let total_hcl_liq_mol = initial_hcl_mol + absorbed_hcl;
    let total_hcl_liq_kg = total_hcl_liq_mol * hcl_m;
    let total_liq_kg = water_liq_kg + total_hcl_liq_kg;
    let recovered_hcl_mass_fraction = if total_liq_kg > 0.0 {
        total_hcl_liq_kg / total_liq_kg
    } else {
        0.0
    };

    let mut liq_out = l_in;
    liq_out.water = water_liq_mol;
    liq_out.h_plus = total_hcl_liq_mol;
    liq_out.cl_minus = total_hcl_liq_mol;
    let recovered_acid = liq_out.lot(MATERIAL_HYDROCHLORIC_ACID, &absorbent.origin);

    let mut gas_out = g_in;
    gas_out.hcl_gas = (g_in.hcl_gas - absorbed_hcl).max(0.0);
    gas_out.steam = (g_in.steam - condensed_steam).max(0.0);
    let residual_gas = gas_out.lot(MATERIAL_HCL_GAS, &gas.origin);

    check_conservation(
        &[gas, absorbent],
        &[&recovered_acid, &residual_gas],
        &BTreeMap::new(),
        "HCl water absorption",
        elements,
    )?;

    let absorption_heat_298_j = absorbed_hcl * h.hcl_absorption();
    let delta_t = outlet_temperature_k - t_in;
    let cooling_removed_j = ua_t * delta_t;
    let liquid_sensible_gain_j = c_liq * delta_t;

    Ok(HclAbsorptionResult {
        recovered_acid,
        residual_gas,
        absorbed_hcl_mol: absorbed_hcl,
        residual_hcl_mol: gas_out.hcl_gas,
        condensed_steam_mol: condensed_steam,
        recovered_hcl_mass_fraction,
        contact_transfer_fraction: contact_eta,
        vle_max_mass_fraction,
        outlet_temperature_k,
        absorption_heat_298_j,
        cooling_removed_j,
        liquid_sensible_gain_j,
        vle_table_cleared: false,
    })
}

pub fn generate_hcl_seconds(hold_s: f64) -> Result<f64, Error> {
    if !(hold_s.is_finite() && hold_s >= 0.0) {
        return Err(Error::Input("hold time must be nonnegative"));
    }
    Ok(params()?.hcl_generator.handling_s + hold_s)
}

pub fn absorb_hcl_seconds() -> Result<f64, Error> {
    Ok(params()?.hcl_absorption.handling_s)
}
