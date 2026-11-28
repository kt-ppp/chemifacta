//! Standard reduction potentials, Nernst equilibrium potentials, reaction
//! enthalpies, and thermoneutral cell voltages computed strictly from cleared
//! USGS B2131 data in the ledger.

use serde::{Deserialize, Serialize};

use super::{
    Amounts, Error, FARADAY_C_PER_MOL, GAS_CONSTANT, REFERENCE_K, STANDARD_PRESSURE_PA,
    SpeciesThermo, Thermo298, conductivity::ConductivityReport, params::params, thermo_298,
};
use crate::{element::ElementTable, metallurgy::lot::Lot};

/// Standard reduction potentials vs SHE at `temperature_k` (V).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StandardPotentials {
    pub temperature_k: f64,
    pub cu_2plus_to_cu_v: f64,
    pub zn_2plus_to_zn_v: f64,
    pub h_plus_to_h2_v: f64,
    pub o2_to_h2o_v: f64,
    pub daniell_e0_v: f64,
    pub water_v_rev_std_v: f64,
    pub water_v_tn_std_v: f64,
    pub daniell_v_tn_std_v: f64,
}

/// Equilibrium Nernst reduction potentials for half-reactions vs SHE at
/// `temperature_k` and measured aqueous activities (V).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ElectrodeEquilibria {
    pub e_eq_cu_v: f64,
    pub e_eq_zn_v: f64,
    pub e_eq_her_v: f64,
    pub e_eq_oer_v: f64,
}

fn reduction_e0(
    products: &[(f64, SpeciesThermo)],
    reactants: &[(f64, SpeciesThermo)],
    z: f64,
    temperature_k: f64,
) -> Result<f64, Error> {
    let mut dg_298 = 0.0;
    let mut ds_298 = 0.0;
    for (coef, sp) in products {
        let g = sp
            .df_g_j
            .ok_or_else(|| Error::Data("missing Gibbs formation energy".into()))?;
        let s = sp
            .s_j_k
            .ok_or_else(|| Error::Data("missing standard entropy".into()))?;
        dg_298 += coef * g;
        ds_298 += coef * s;
    }
    for (coef, sp) in reactants {
        let g = sp
            .df_g_j
            .ok_or_else(|| Error::Data("missing Gibbs formation energy".into()))?;
        let s = sp
            .s_j_k
            .ok_or_else(|| Error::Data("missing standard entropy".into()))?;
        dg_298 -= coef * g;
        ds_298 -= coef * s;
    }
    let dg_t = dg_298 - ds_298 * (temperature_k - REFERENCE_K);
    Ok(-dg_t / (z * FARADAY_C_PER_MOL))
}

/// Compute standard electrode potentials and standard thermoneutral voltages
/// from USGS B2131 at `temperature_k`.
pub fn standard_potentials(temperature_k: f64) -> Result<StandardPotentials, Error> {
    super::params::check_temperature(temperature_k)?;
    let t = thermo_298()?;
    // Cu2+ + H2 -> Cu + 2 H+ (z = 2 vs SHE)
    let cu_2plus_to_cu_v = reduction_e0(
        &[(1.0, t.copper), (2.0, t.hydrogen_ion)],
        &[(1.0, t.cu_2plus), (1.0, t.hydrogen_gas)],
        2.0,
        temperature_k,
    )?;
    // Zn2+ + H2 -> Zn + 2 H+ (z = 2 vs SHE)
    let zn_2plus_to_zn_v = reduction_e0(
        &[(1.0, t.zinc), (2.0, t.hydrogen_ion)],
        &[(1.0, t.zn_2plus), (1.0, t.hydrogen_gas)],
        2.0,
        temperature_k,
    )?;
    // O2 + 2 H2 -> 2 H2O (z = 4 vs SHE)
    let o2_to_h2o_v = reduction_e0(
        &[(2.0, t.water_liquid)],
        &[(1.0, t.oxygen_gas), (2.0, t.hydrogen_gas)],
        4.0,
        temperature_k,
    )?;
    let water_dh_298 = -t.water_liquid.df_h_j; // H2O -> H2 + 1/2 O2
    let water_v_tn_std_v = water_dh_298 / (2.0 * FARADAY_C_PER_MOL);
    let daniell_dh_298 =
        (t.zn_2plus.df_h_j + t.copper.df_h_j) - (t.zinc.df_h_j + t.cu_2plus.df_h_j);
    let daniell_v_tn_std_v = -daniell_dh_298 / (2.0 * FARADAY_C_PER_MOL);
    Ok(StandardPotentials {
        temperature_k,
        cu_2plus_to_cu_v,
        zn_2plus_to_zn_v,
        h_plus_to_h2_v: 0.0,
        o2_to_h2o_v,
        daniell_e0_v: cu_2plus_to_cu_v - zn_2plus_to_zn_v,
        water_v_rev_std_v: o2_to_h2o_v,
        water_v_tn_std_v,
        daniell_v_tn_std_v,
    })
}

/// Evaluate Nernst half-cell reduction potentials (V vs SHE) using activities
/// from `cond` and gas partial pressure ratio `gas_pressure_pa / 1 bar`.
pub fn nernst_equilibria(
    cond: &ConductivityReport,
    gas_pressure_pa: f64,
) -> Result<ElectrodeEquilibria, Error> {
    let std = standard_potentials(cond.temperature_k)?;
    let trace = params()?.kinetics.trace_ion_molality;
    let rt_2f = GAS_CONSTANT * cond.temperature_k / (2.0 * FARADAY_C_PER_MOL);
    let rt_4f = 0.5 * rt_2f;
    let p_bar = gas_pressure_pa / STANDARD_PRESSURE_PA;

    let a_cu = cond.cu_2plus_activity.max(trace);
    let a_zn = cond.zn_2plus_activity.max(trace);
    let a_h = cond.h_plus_activity.max(1e-14);
    let a_w = cond.water_activity.max(1e-6);

    let e_eq_cu_v = std.cu_2plus_to_cu_v + rt_2f * a_cu.ln();
    let e_eq_zn_v = std.zn_2plus_to_zn_v + rt_2f * a_zn.ln();
    let e_eq_her_v = rt_2f * ((a_h * a_h) / p_bar).ln();
    let e_eq_oer_v = std.o2_to_h2o_v + rt_4f * (p_bar * a_h.powi(4) / (a_w * a_w)).ln();
    Ok(ElectrodeEquilibria {
        e_eq_cu_v,
        e_eq_zn_v,
        e_eq_her_v,
        e_eq_oer_v,
    })
}

/// 298.15 K formation enthalpy + constant-Cp sensible enthalpy of a lot at
/// `temperature_k` (J).
pub fn lot_enthalpy_j(
    lot: &Lot,
    temperature_k: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    let a = Amounts::of(lot)?;
    amounts_enthalpy_j(&a, temperature_k, elements)
}

/// Total enthalpy (`H_298 + C_th * (T - 298.15)`) of `Amounts` at
/// `temperature_k` (J). Uses USGS B2131 formation enthalpies and `electro.toml`
/// heat capacities so every energy transformation reconciles cleanly.
pub fn amounts_enthalpy_j(
    a: &Amounts,
    temperature_k: f64,
    _elements: &ElementTable,
) -> Result<f64, Error> {
    let t = thermo_298()?;
    let h298 = h_298_j(a, t);
    let cp = heat_capacity_j_per_k(a)?;
    Ok(h298 + cp * (temperature_k - REFERENCE_K))
}

pub fn h_298_j(a: &Amounts, t: &Thermo298) -> f64 {
    a.copper * t.copper.df_h_j
        + a.zinc * t.zinc.df_h_j
        + a.platinum * t.platinum.df_h_j
        + a.chalcocyanite * t.chalcocyanite.df_h_j
        + a.chalcanthite * t.chalcanthite.df_h_j
        + a.zinkosite * t.zinkosite.df_h_j
        + a.goslarite * t.goslarite.df_h_j
        + a.water * t.water_liquid.df_h_j
        + a.h_plus * t.hydrogen_ion.df_h_j
        + a.oh_minus * t.hydroxide_ion.df_h_j
        + a.cu_2plus * t.cu_2plus.df_h_j
        + a.zn_2plus * t.zn_2plus.df_h_j
        + a.so4_2minus * t.sulfate_ion.df_h_j
        + a.cl_minus * t.chloride_ion.df_h_j
        + a.hydrogen * t.hydrogen_gas.df_h_j
        + a.oxygen * t.oxygen_gas.df_h_j
    // Graphite (ref state, 0), Na+/K+ spectator ions stay constant across every
    // cell reaction in ELEC1b so they cancel identically in ΔH.
}

/// Constant-T heat capacity `C_p` (J/K) of solids, aqueous solution, and gases.
pub fn heat_capacity_j_per_k(a: &Amounts) -> Result<f64, Error> {
    let th = &params()?.thermal;
    let metal_cp = a.copper * th.cu_cp_j_per_mol_k
        + a.zinc * th.zn_cp_j_per_mol_k
        + a.platinum * th.pt_cp_j_per_mol_k
        + a.graphite * th.graphite_cp_j_per_mol_k;
    // Aqueous electrolyte thermal mass approximated on solution water + solute
    // formula masses using `solution_cp_j_per_kg_k` [provisional/simplification].
    let aq_kg = a.water * 0.018_015
        + a.h_plus * 0.001_008
        + a.oh_minus * 0.017_007
        + a.cu_2plus * 0.063_546
        + a.zn_2plus * 0.065_390
        + a.na_plus * 0.022_990
        + a.k_plus * 0.039_098
        + a.cl_minus * 0.035_453
        + a.so4_2minus * 0.096_064;
    let gas_cp = a.hydrogen * th.h2_cp_j_per_mol_k + a.oxygen * th.o2_cp_j_per_mol_k;
    Ok(metal_cp + aq_kg * th.solution_cp_j_per_kg_k + gas_cp)
}
