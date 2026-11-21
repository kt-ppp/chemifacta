//! Butler-Volmer / Tafel electrode polarization kinetics, mass-transport
//! limiting currents, competing half-reaction current partitioning, and ohmic
//! cell voltage breakdown.

use serde::{Deserialize, Serialize};

use super::{
    Error, FARADAY_C_PER_MOL, GAS_CONSTANT,
    conductivity::ConductivityReport,
    params::{ElectrodeMaterial, HalfReaction, params},
    thermo::ElectrodeEquilibria,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HalfReactionTerm {
    pub reaction: HalfReaction,
    pub e_eq_v: f64,
    pub j0_a_per_m2: f64,
    pub alpha_a: f64,
    pub alpha_c: f64,
    /// Upper anodic limiting current density (`None` = bulk phase / unlimited;
    /// `Some(0.0)` = anodic direction suppressed).
    pub j_lim_a_per_m2: Option<f64>,
    /// Upper cathodic limiting current density (`None` = unlimited solvent;
    /// `Some(0.0)` = cathodic direction suppressed).
    pub j_lim_c_per_m2: Option<f64>,
}

/// Voltage decomposition and competing current shares at one operating
/// current `current_a >= 0.0`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellVoltageBreakdown {
    pub current_a: f64,
    pub current_density_a_per_m2: f64,
    pub anode_potential_she_v: f64,
    pub cathode_potential_she_v: f64,
    pub e_rev_anode_v: f64,
    pub e_rev_cathode_v: f64,
    /// Open-circuit reversible cell voltage (for electrolysis: `E_rev_a - E_rev_c >= 0`;
    /// for battery discharge: `E_rev_c - E_rev_a >= 0`).
    pub v_rev_v: f64,
    /// Magnitude of anode activation/concentration overpotential, >= 0, V.
    pub anode_overpotential_v: f64,
    /// Magnitude of cathode activation/concentration overpotential, >= 0, V.
    pub cathode_overpotential_v: f64,
    /// Total ohmic resistance (electrolyte + diaphragm/wiring), Ohm.
    pub r_total_ohm: f64,
    /// Ohmic drop `I * R_total >= 0`, V.
    pub ir_drop_v: f64,
    /// Cell terminal voltage (for electrolysis: required applied voltage;
    /// for battery discharge: delivered terminal voltage), V.
    pub v_terminal_v: f64,
    /// Cathodic current fractions `[0.0, 1.0]` summing to 1.0 when `current_a > 0`.
    pub cathode_cu_fraction: f64,
    pub cathode_her_fraction: f64,
    /// Anodic current fractions `[0.0, 1.0]` summing to 1.0 when `current_a > 0`.
    pub anode_cu_fraction: f64,
    pub anode_zn_fraction: f64,
    pub anode_oer_fraction: f64,
}

/// Partial current density `j(E)` (A/m^2, anodic > 0, cathodic < 0) with mixed
/// Butler-Volmer charge transfer and mass-transport limitation. Strictly
/// non-decreasing in `e_v`.
pub fn partial_current_density(e_v: f64, term: &HalfReactionTerm, temperature_k: f64) -> f64 {
    let eta = e_v - term.e_eq_v;
    let frt = FARADAY_C_PER_MOL / (GAS_CONSTANT * temperature_k);
    if eta >= 0.0 {
        if let Some(jl) = term.j_lim_a_per_m2
            && jl <= 0.0
        {
            return 0.0;
        }
        let ra = (term.alpha_a * frt * eta).min(80.0).exp();
        let rc = (-term.alpha_c * frt * eta).max(-80.0).exp();
        let j_raw = term.j0_a_per_m2 * (ra - rc);
        match term.j_lim_a_per_m2 {
            Some(jl) => j_raw / (1.0 + (term.j0_a_per_m2 / jl) * ra),
            None => j_raw,
        }
    } else {
        if let Some(jl) = term.j_lim_c_per_m2
            && jl <= 0.0
        {
            return 0.0;
        }
        let ra = (term.alpha_a * frt * eta).max(-80.0).exp();
        let rc = (-term.alpha_c * frt * eta).min(80.0).exp();
        let j_raw = term.j0_a_per_m2 * (ra - rc);
        match term.j_lim_c_per_m2 {
            Some(jl) => j_raw / (1.0 + (term.j0_a_per_m2 / jl) * rc),
            None => j_raw,
        }
    }
}

/// Solve electrode potential `E` (V vs SHE) so `sum_k j_k(E) == target_j`.
/// When `target_j == 0.0`, returns `(primary_e_eq, vec![0.0; terms.len()])`.
pub fn solve_electrode_potential(
    target_j: f64,
    terms: &[HalfReactionTerm],
    temperature_k: f64,
    open_circuit_e_v: f64,
) -> Result<(f64, Vec<f64>), Error> {
    if terms.is_empty() {
        return Err(Error::Input("electrode has no active half-reactions"));
    }
    if target_j.abs() <= 1e-18 {
        return Ok((open_circuit_e_v, vec![0.0; terms.len()]));
    }
    let total_j = |e: f64| -> f64 {
        terms
            .iter()
            .map(|t| partial_current_density(e, t, temperature_k))
            .sum()
    };

    let mut lo = -8.0_f64;
    let mut hi = 8.0_f64;
    if total_j(lo) > target_j {
        lo = -30.0;
    }
    if total_j(hi) < target_j {
        hi = 30.0;
    }
    if total_j(lo) > target_j || total_j(hi) < target_j {
        return Err(Error::Solve(
            "electrode polarization bracket did not enclose target current density",
        ));
    }
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if total_j(mid) < target_j {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let e = 0.5 * (lo + hi);
    let mut parts: Vec<f64> = terms
        .iter()
        .map(|t| partial_current_density(e, t, temperature_k))
        .collect();
    // Snap negligible numerical opposite-sign rounding if any
    if target_j < 0.0 {
        for p in &mut parts {
            if *p > 0.0 {
                *p = 0.0;
            }
        }
    } else {
        for p in &mut parts {
            if *p < 0.0 {
                *p = 0.0;
            }
        }
    }
    Ok((e, parts))
}

/// Build cathodic half-reaction terms for electrolysis or Daniell cathode.
pub fn cathode_terms(
    material: ElectrodeMaterial,
    cond: &ConductivityReport,
    eq: &ElectrodeEquilibria,
    stirred: bool,
    allow_cu_deposition: bool,
    allow_her: bool,
) -> Result<Vec<HalfReactionTerm>, Error> {
    let p = params()?;
    let k = &p.kinetics;
    let alpha = k.alpha_default;
    let km = if stirred {
        p.cell_defaults.km_stirred_m_per_s
    } else {
        p.cell_defaults.km_unstirred_m_per_s
    };
    let mut terms = Vec::new();
    if allow_cu_deposition && cond.cu_total_molality > 0.0 {
        // Approximate molarity c (mol/m^3) from molality * density (~water + solutes):
        // c_Cu2+ = n_Cu2+ / volume_m3 = (cu_molality * water_kg) / volume_m3.
        let c_cu_mol_per_m3 = (cond.cu_total_molality * cond.water_kg) / cond.volume_m3;
        let j_lim_cu = 2.0 * FARADAY_C_PER_MOL * km * c_cu_mol_per_m3;
        terms.push(HalfReactionTerm {
            reaction: HalfReaction::CopperRedox,
            e_eq_v: eq.e_eq_cu_v,
            j0_a_per_m2: k.cu_j0_a_per_m2,
            alpha_a: alpha,
            alpha_c: alpha,
            j_lim_a_per_m2: Some(0.0),
            j_lim_c_per_m2: Some(j_lim_cu.max(1e-9)),
        });
    }
    if allow_her {
        terms.push(HalfReactionTerm {
            reaction: HalfReaction::HydrogenEvolution,
            e_eq_v: eq.e_eq_her_v,
            j0_a_per_m2: material.j0_her(k),
            alpha_a: alpha,
            alpha_c: alpha,
            j_lim_a_per_m2: Some(0.0),
            j_lim_c_per_m2: None,
        });
    }
    Ok(terms)
}

/// Build anodic half-reaction terms for copper dissolution, zinc dissolution,
/// or inert oxygen evolution.
pub fn anode_terms(
    material: ElectrodeMaterial,
    eq: &ElectrodeEquilibria,
    cu_moles_available: f64,
    zn_moles_available: f64,
    allow_oer: bool,
) -> Result<Vec<HalfReactionTerm>, Error> {
    let k = &params()?.kinetics;
    let alpha = k.alpha_default;
    let mut terms = Vec::new();
    match material {
        ElectrodeMaterial::Zinc => {
            if zn_moles_available > 0.0 {
                terms.push(HalfReactionTerm {
                    reaction: HalfReaction::ZincRedox,
                    e_eq_v: eq.e_eq_zn_v,
                    j0_a_per_m2: k.zn_j0_a_per_m2,
                    alpha_a: alpha,
                    alpha_c: alpha,
                    j_lim_a_per_m2: None,
                    j_lim_c_per_m2: Some(0.0),
                });
            }
        }
        ElectrodeMaterial::Copper => {
            if cu_moles_available > 0.0 {
                terms.push(HalfReactionTerm {
                    reaction: HalfReaction::CopperRedox,
                    e_eq_v: eq.e_eq_cu_v,
                    j0_a_per_m2: k.cu_j0_a_per_m2,
                    alpha_a: alpha,
                    alpha_c: alpha,
                    j_lim_a_per_m2: None,
                    j_lim_c_per_m2: Some(0.0),
                });
            } else if allow_oer {
                terms.push(HalfReactionTerm {
                    reaction: HalfReaction::OxygenEvolution,
                    e_eq_v: eq.e_eq_oer_v,
                    j0_a_per_m2: material.j0_oer(k),
                    alpha_a: alpha,
                    alpha_c: alpha,
                    j_lim_a_per_m2: None,
                    j_lim_c_per_m2: Some(0.0),
                });
            }
        }
        ElectrodeMaterial::Platinum | ElectrodeMaterial::Graphite => {
            if allow_oer {
                terms.push(HalfReactionTerm {
                    reaction: HalfReaction::OxygenEvolution,
                    e_eq_v: eq.e_eq_oer_v,
                    j0_a_per_m2: material.j0_oer(k),
                    alpha_a: alpha,
                    alpha_c: alpha,
                    j_lim_a_per_m2: None,
                    j_lim_c_per_m2: Some(0.0),
                });
            }
        }
    }
    Ok(terms)
}

pub fn fraction_for(reaction: HalfReaction, terms: &[HalfReactionTerm], parts: &[f64]) -> f64 {
    let total: f64 = parts.iter().map(|x| x.abs()).sum();
    if total <= 0.0 {
        return 0.0;
    }
    let matched: f64 = terms
        .iter()
        .zip(parts.iter())
        .filter(|(t, _)| t.reaction == reaction)
        .map(|(_, p)| p.abs())
        .sum();
    (matched / total).clamp(0.0, 1.0)
}
