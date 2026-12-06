//! Chlorination of silicon: with hydrogen chloride (Wohler and Buff 1857; trichlorosilane and silicon tetrachloride with
//! hydrogen) and with chlorine (Berzelius 1824; silicon tetrachloride). The hydrogen chloride route is an equilibrium of
//! Si + 3 HCl = SiHCl3 + H2 and Si + 4 HCl = SiCl4 + 2 H2 at the reactor temperature [estimate from NBS 298.15 K rows,
//! 450–700 K]. How much silicon reacts in the time is a first-order law [provisional]. The impurities (Al, Fe, Ca, B, P)
//! chlorinate fully: aluminium, iron and calcium into chlorides that do not leave the reactor (a little is carried over as
//! dust), boron and phosphorus into BCl3 and PCl3 that leave with the vapour. The vapour goes through a cold trap, a flash of
//! the vapours with the inert gas [estimate]; silicon carbide is left alone.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    params::params,
    species::{Inv, Sp},
    thermo::{
        HclReaction, Volatile, gas_formation_enthalpy_j, hcl_ln_k, hcl_reaction_enthalpy_j,
        vapour_pressure_pa,
    },
};
use crate::{electro::Error, element::ElementTable, metallurgy::thermo::R};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reagent {
    Hcl,
    Cl2,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChlorinationReport {
    pub reagent: Reagent,
    /// Share of the silicon powder that reacted in the time.
    pub conversion: f64,
    pub trichlorosilane_mol: f64,
    pub tetrachlorosilane_mol: f64,
    pub hydrogen_mol: f64,
    /// Heat released by the silicon reactions (the impurities' heat is not counted), J.
    pub heat_released_j: f64,
    /// Selectivity to trichlorosilane among the chlorosilanes (HCl route), 0 to 1.
    pub tcs_share: f64,
    /// Silicon that did not react.
    pub silicon_left_mol: f64,
    /// What the trap condensed of the four volatile chlorides, mol.
    pub condensed_mol: BTreeMap<Volatile, f64>,
}

pub struct ChlorinationRun {
    pub condensate: Inv,
    pub residue: Inv,
    /// Gas and vapour that left uncondensed (formula, mol): hydrogen, hydrogen chloride or chlorine, and the vapour pressure's
    /// share of the chlorides.
    pub vent: BTreeMap<String, f64>,
    pub report: ChlorinationReport,
}

/// Rachford–Rice flash of the four volatile chlorides with an inert gas at (T, P): returns the liquid amounts.
pub fn flash_with_inert(
    n: &BTreeMap<Volatile, f64>,
    inert_mol: f64,
    kelvin: f64,
    pressure_pa: f64,
) -> Result<BTreeMap<Volatile, f64>, Error> {
    let mut ks = BTreeMap::new();
    for v in Volatile::ALL {
        ks.insert(v, vapour_pressure_pa(v, kelvin)? / pressure_pa);
    }
    let total: f64 = n.values().sum::<f64>() + inert_mol;
    if total <= 0.0 {
        return Ok(BTreeMap::new());
    }
    let f = |psi: f64| -> f64 {
        let mut s = 0.0;
        for (v, ni) in n {
            let k = ks[v];
            s += ni * (k - 1.0) / (1.0 + psi * (k - 1.0));
        }
        // The inert gas: K very large, it stays in the vapour.
        let k = 1.0e12;
        s + inert_mol * (k - 1.0) / (1.0 + psi * (k - 1.0))
    };
    // psi is the vapour fraction of the total; all vapour if f(1) >= 0.
    let psi = if f(1.0) >= 0.0 {
        1.0
    } else if f(0.0) <= 0.0 {
        0.0
    } else {
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if f(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    };
    let mut liquid = BTreeMap::new();
    for (v, ni) in n {
        let k = ks[v];
        // x_i = z_i / (1 + psi (K_i - 1)); the liquid amount is L x_i with L = total (1 - psi) and z_i = n_i / total.
        let l = ni / (1.0 + psi * (k - 1.0)) * (1.0 - psi);
        liquid.insert(*v, l.clamp(0.0, *ni));
    }
    Ok(liquid)
}

/// The equilibrium extents (ξ1 trichlorosilane, ξ2 tetrachlorosilane), mol, for `si` mol of silicon with `hcl0` mol of HCl.
pub fn hcl_equilibrium(si: f64, hcl0: f64, kelvin: f64) -> Result<(f64, f64), Error> {
    if si <= 0.0 || hcl0 <= 0.0 {
        return Ok((0.0, 0.0));
    }
    let pressure = super::params::params()?.rectify.pressure_pa / 1.0e5;
    let ln_k1 = hcl_ln_k(HclReaction::Trichlorosilane, kelvin)?;
    let ln_k2 = hcl_ln_k(HclReaction::Tetrachlorosilane, kelvin)?;
    let ln = |x: f64| x.max(1e-300).ln();
    // ln of the reaction quotients in the mixture of the extents.
    let f1 = |x1: f64, x2: f64| {
        let hcl = hcl0 - 3.0 * x1 - 4.0 * x2;
        let h2 = x1 + 2.0 * x2;
        let n = hcl0 - x1 - x2;
        ln(x1 / n) + ln(h2 / n) - 3.0 * ln(hcl / n) - pressure.ln() - ln_k1
    };
    let f2 = |x1: f64, x2: f64| {
        let hcl = hcl0 - 3.0 * x1 - 4.0 * x2;
        let h2 = x1 + 2.0 * x2;
        let n = hcl0 - x1 - x2;
        ln(x2 / n) + 2.0 * ln(h2 / n) - 4.0 * ln(hcl / n) - pressure.ln() - ln_k2
    };
    // Inner root for x1 at a given x2.
    let inner = |x2: f64| -> f64 {
        let hi0 = ((hcl0 - 4.0 * x2) / 3.0).max(0.0);
        let (mut lo, mut hi) = (0.0_f64, hi0);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if f1(mid, x2) < 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    };
    let (mut lo, mut hi) = (0.0_f64, hcl0 / 4.0);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        let x1 = inner(mid);
        if f2(x1, mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let x2 = 0.5 * (lo + hi);
    let x1 = inner(x2);
    if x1 + x2 <= si {
        return Ok((x1, x2));
    }
    // Silicon is the limit: the two chlorosilanes share it by the ratio K2/K1.
    let ln_ratio = ln_k2 - ln_k1;
    let g = |x2: f64| {
        let x1 = si - x2;
        let hcl = hcl0 - 3.0 * x1 - 4.0 * x2;
        let h2 = x1 + 2.0 * x2;
        ln(x2 * h2 / (x1.max(1e-300) * hcl.max(1e-300))) - ln_ratio
    };
    let upper = si.min((hcl0 - 3.0 * si).max(0.0));
    let (mut lo, mut hi) = (0.0_f64, upper);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if g(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let x2 = 0.5 * (lo + hi);
    Ok((si - x2, x2))
}

/// Chlorinate the silicon of `sample` (Si, SiC, Fe, Al, Ca, B, P) with `reagent_mol` mol of the reagent at
/// `reactor_k` for `duration_s`, cooling the vapour to `trap_k`.
pub fn run(
    sample: &Inv,
    reagent: Reagent,
    reagent_mol: f64,
    reactor_k: f64,
    duration_s: f64,
    trap_k: f64,
    elements: &ElementTable,
) -> Result<ChlorinationRun, Error> {
    let p = params()?;
    let v = &p.validity;
    let c = &p.chlorination;
    if !(reactor_k.is_finite() && reactor_k >= v.reactor_min_k && reactor_k <= v.reactor_max_k) {
        return Err(Error::Range(
            "reactor temperature outside the supported range",
        ));
    }
    if !(duration_s.is_finite() && duration_s > 0.0 && duration_s <= v.reactor_max_s) {
        return Err(Error::Range("reaction time outside the supported range"));
    }
    if !(trap_k.is_finite() && trap_k >= v.trap_min_k && trap_k <= v.trap_max_k) {
        return Err(Error::Range("trap temperature outside the supported range"));
    }
    if !(reagent_mol.is_finite() && reagent_mol > 0.0) {
        return Err(Error::Input("the reagent amount must be positive"));
    }
    for (sp, mol) in &sample.0 {
        if !(mol.is_finite() && *mol >= 0.0) {
            return Err(Error::Input("sample amount must be nonnegative"));
        }
        if !matches!(
            sp,
            Sp::Si | Sp::SiC | Sp::Fe | Sp::Al | Sp::Ca | Sp::B | Sp::P
        ) {
            return Err(Error::Input("not a sample of silicon metal"));
        }
    }
    let kg = sample.mass_kg(elements)?;
    if kg < v.reagent_min_kg {
        return Err(Error::Range("sample too small"));
    }
    let rate = match reagent {
        Reagent::Hcl => c.rate_hcl_per_s,
        Reagent::Cl2 => c.rate_cl2_per_s,
    };
    let k = rate * (-c.activation_j_per_mol / R * (1.0 / reactor_k - 1.0 / c.rate_ref_k)).exp();
    let conv = 1.0 - (-k * duration_s).exp();

    // The impurities first. (reagent per mol, product, product per mol, hydrogen per mol for the HCl route)
    let table: [(Sp, f64, f64, Sp, f64); 5] = match reagent {
        Reagent::Hcl => [
            (Sp::Al, 3.0, 1.0, Sp::AlCl3, 1.5),
            (Sp::Fe, 2.0, 1.0, Sp::FeCl2, 1.0),
            (Sp::Ca, 2.0, 1.0, Sp::CaCl2, 1.0),
            (Sp::B, 3.0, 1.0, Sp::BCl3, 1.5),
            (Sp::P, 3.0, 1.0, Sp::PCl3, 1.5),
        ],
        Reagent::Cl2 => [
            (Sp::Al, 1.5, 1.0, Sp::AlCl3, 0.0),
            (Sp::Fe, 1.5, 1.0, Sp::FeCl3, 0.0),
            (Sp::Ca, 1.0, 1.0, Sp::CaCl2, 0.0),
            (Sp::B, 1.5, 1.0, Sp::BCl3, 0.0),
            (Sp::P, 1.5, 1.0, Sp::PCl3, 0.0),
        ],
    };
    let imp_demand: f64 = table
        .iter()
        .map(|(sp, per, _, _, _)| sample.get(*sp) * c.impurity_share * per)
        .sum();
    let imp_scale = if imp_demand > reagent_mol {
        reagent_mol / imp_demand
    } else {
        1.0
    };
    let mut residue = Inv::default();
    let mut volatile_mol: BTreeMap<Volatile, f64> = BTreeMap::new();
    let mut hydrogen = 0.0;
    let mut reagent_left = reagent_mol;
    for (sp, per, ppm, prod, h2) in table {
        let n = sample.get(sp) * c.impurity_share * imp_scale;
        residue.add(sp, sample.get(sp) - n);
        reagent_left -= n * per;
        hydrogen += n * h2;
        if let Some(vol) = Volatile::from_species(prod) {
            *volatile_mol.entry(vol).or_insert(0.0) += n * ppm;
        } else {
            residue.add(prod, n * ppm);
        }
    }
    residue.add(Sp::SiC, sample.get(Sp::SiC));
    let n_si = sample.get(Sp::Si);
    let si_eff = n_si * conv;
    let (x1, x2, hcl_left, cl2_left, heat) = match reagent {
        Reagent::Hcl => {
            let (x1, x2) = hcl_equilibrium(si_eff, reagent_left, reactor_k)?;
            let heat = -(x1 * hcl_reaction_enthalpy_j(HclReaction::Trichlorosilane, reactor_k)?
                + x2 * hcl_reaction_enthalpy_j(HclReaction::Tetrachlorosilane, reactor_k)?);
            hydrogen += x1 + 2.0 * x2;
            (x1, x2, reagent_left - 3.0 * x1 - 4.0 * x2, 0.0, heat)
        }
        Reagent::Cl2 => {
            let x2 = si_eff.min(reagent_left / 2.0);
            (
                0.0,
                x2,
                0.0,
                reagent_left - 2.0 * x2,
                -x2 * gas_formation_enthalpy_j(Volatile::Sicl4),
            )
        }
    };
    residue.add(Sp::Si, n_si - x1 - x2);
    *volatile_mol.entry(Volatile::Sihcl3).or_insert(0.0) += x1;
    *volatile_mol.entry(Volatile::Sicl4).or_insert(0.0) += x2;
    let inert = hydrogen + hcl_left.max(0.0) + cl2_left.max(0.0);
    let liquid = flash_with_inert(&volatile_mol, inert, trap_k, p.rectify.pressure_pa)?;
    let mut condensate = Inv::default();
    let mut vent: BTreeMap<String, f64> = BTreeMap::new();
    let mut condensed_mol = BTreeMap::new();
    for (vol, n) in &volatile_mol {
        let l = liquid.get(vol).copied().unwrap_or(0.0);
        condensate.add(vol.species(), l);
        condensed_mol.insert(*vol, l);
        if n - l > 0.0 {
            vent.insert(vol.species().spec().1.to_owned(), n - l);
        }
    }
    // Dust: a little of the non-volatile chlorides goes over with the liquid.
    for sp in [Sp::AlCl3, Sp::FeCl2, Sp::FeCl3, Sp::CaCl2] {
        let n = residue.get(sp);
        if n > 0.0 {
            let moved = n * c.entrained_fraction;
            residue.add(sp, -moved);
            condensate.add(sp, moved);
        }
    }
    if hydrogen > 0.0 {
        vent.insert("H2".into(), hydrogen);
    }
    if hcl_left > 1e-15 {
        vent.insert("HCl".into(), hcl_left);
    }
    if cl2_left > 1e-15 {
        vent.insert("Cl2".into(), cl2_left);
    }
    residue.0.retain(|_, n| *n > 0.0);
    condensate.0.retain(|_, n| *n > 0.0);
    let tcs_share = if x1 + x2 > 0.0 { x1 / (x1 + x2) } else { 0.0 };
    Ok(ChlorinationRun {
        condensate,
        residue,
        vent,
        report: ChlorinationReport {
            reagent,
            conversion: conv,
            trichlorosilane_mol: x1,
            tetrachlorosilane_mol: x2,
            hydrogen_mol: hydrogen,
            heat_released_j: heat,
            tcs_share,
            silicon_left_mol: n_si - x1 - x2,
            condensed_mol,
        },
    })
}
