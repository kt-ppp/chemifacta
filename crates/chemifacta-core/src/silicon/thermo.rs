//! The numbers the silicon bench takes from NBS Technical Note 270-3 and USGS B2131 p.213, and what is computed from them.
//! - Vapour pressures of SiHCl3, SiCl4, BCl3 and PCl3 [estimate]: from the formation free energies and enthalpies of the liquid
//!   and the gas at 298.15 K, with the heat capacities where both are printed (a constant vaporization enthalpy otherwise).
//!   No direct vapour pressure table could be checked in a public source; valid only inside `vapour_min_k..vapour_max_k`.
//! - The equilibrium constants of Si + 3 HCl = SiHCl3 + H2 and Si + 4 HCl = SiCl4 + 2 H2 [estimate]: 298.15 K values with the
//!   heat capacities at 298.15 K held constant, valid inside `reactor_min_k..reactor_max_k`.
//! - The enthalpy of SiO gas (USGS B2131 p.213) and of silicon carbide (NBS, 298.15 K only: the table has no heat capacity
//!   function, so no equilibrium involving the carbide is computed).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{
    params::{Params, params},
    species::Sp,
};
use crate::{
    electro::Error,
    metallurgy::thermo::{R, REFERENCE_K, Species, Thermochemistry},
};

pub(crate) fn mt() -> Result<&'static Thermochemistry, Error> {
    static T: OnceLock<Result<Thermochemistry, Error>> = OnceLock::new();
    T.get_or_init(Thermochemistry::builtin)
        .as_ref()
        .map_err(Clone::clone)
}

/// A volatile chlorosilane or chloride of the rectifying column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Volatile {
    /// Boron trichloride (light).
    Bcl3,
    /// Trichlorosilane.
    Sihcl3,
    /// Silicon tetrachloride.
    Sicl4,
    /// Phosphorus trichloride (heavy).
    Pcl3,
}

impl Volatile {
    pub const ALL: [Volatile; 4] = [
        Volatile::Bcl3,
        Volatile::Sihcl3,
        Volatile::Sicl4,
        Volatile::Pcl3,
    ];

    pub fn species(self) -> Sp {
        match self {
            Volatile::Bcl3 => Sp::BCl3,
            Volatile::Sihcl3 => Sp::SiHCl3,
            Volatile::Sicl4 => Sp::SiCl4,
            Volatile::Pcl3 => Sp::PCl3,
        }
    }

    pub fn from_species(s: Sp) -> Option<Volatile> {
        Volatile::ALL.into_iter().find(|v| v.species() == s)
    }
}

/// Vaporization at 298.15 K: (ΔG, ΔH, ΔCp) in J/mol, J/mol, J/(mol K).
fn vaporization(v: Volatile, p: &Params) -> (f64, f64, f64) {
    let n = &p.nbs;
    let c = n.cal_j;
    let (gl, gg, hl, hg, cpl, cpg) = match v {
        Volatile::Bcl3 => (
            n.bcl3_liq_gf,
            n.bcl3_gas_gf,
            n.bcl3_liq_hf,
            n.bcl3_gas_hf,
            Some(n.bcl3_liq_cp),
            Some(n.bcl3_gas_cp),
        ),
        Volatile::Sihcl3 => (
            n.sihcl3_liq_gf,
            n.sihcl3_gas_gf,
            n.sihcl3_liq_hf,
            n.sihcl3_gas_hf,
            None,
            Some(n.sihcl3_gas_cp),
        ),
        Volatile::Sicl4 => (
            n.sicl4_liq_gf,
            n.sicl4_gas_gf,
            n.sicl4_liq_hf,
            n.sicl4_gas_hf,
            Some(n.sicl4_liq_cp),
            Some(n.sicl4_gas_cp),
        ),
        Volatile::Pcl3 => (
            n.pcl3_liq_gf,
            n.pcl3_gas_gf,
            n.pcl3_liq_hf,
            n.pcl3_gas_hf,
            None,
            Some(n.pcl3_gas_cp),
        ),
    };
    let dcp = match (cpl, cpg) {
        (Some(l), Some(g)) => (g - l) * c,
        _ => 0.0,
    };
    ((gg - gl) * c * 1000.0, (hg - hl) * c * 1000.0, dcp)
}

/// Vapour pressure, Pa [estimate]. Outside the validated range an error.
pub fn vapour_pressure_pa(v: Volatile, kelvin: f64) -> Result<f64, Error> {
    let p = params()?;
    if !(kelvin.is_finite()
        && kelvin >= p.validity.vapour_min_k
        && kelvin <= p.validity.vapour_max_k)
    {
        return Err(Error::Range(
            "temperature outside the range the chlorosilane vapour pressures cover",
        ));
    }
    let (dg, dh, dcp) = vaporization(v, p);
    let t0 = REFERENCE_K;
    let ln_p0 = (1.0e5_f64).ln() - dg / (R * t0);
    let a = dh - dcp * t0;
    let ln_p = ln_p0 - a / R * (1.0 / kelvin - 1.0 / t0) + dcp / R * (kelvin / t0).ln();
    Ok(ln_p.exp())
}

/// Enthalpy of vaporization at `kelvin`, J/mol [estimate].
pub fn vaporization_enthalpy_j(v: Volatile, kelvin: f64) -> Result<f64, Error> {
    let p = params()?;
    let (_, dh, dcp) = vaporization(v, p);
    let _ = vapour_pressure_pa(v, kelvin)?;
    Ok(dh + dcp * (kelvin - REFERENCE_K))
}

/// Normal boiling point of the pure liquid at `pressure_pa`, K (bisection inside the validated range).
pub fn boiling_point_k(v: Volatile, pressure_pa: f64) -> Result<f64, Error> {
    let p = params()?;
    let (mut lo, mut hi) = (p.validity.vapour_min_k, p.validity.vapour_max_k);
    if vapour_pressure_pa(v, lo)? > pressure_pa || vapour_pressure_pa(v, hi)? < pressure_pa {
        return Err(Error::Range("boiling point outside the validated range"));
    }
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if vapour_pressure_pa(v, mid)? < pressure_pa {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

/// The two silicon–hydrogen chloride reactions that run at 450–700 K.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HclReaction {
    /// Si + 3 HCl = SiHCl3 + H2.
    Trichlorosilane,
    /// Si + 4 HCl = SiCl4 + 2 H2.
    Tetrachlorosilane,
}

/// ΔH(298), ΔS(298) and ΔCp(298) of the reaction, J/mol, J/(mol K), J/(mol K).
pub fn hcl_reaction_data(r: HclReaction) -> Result<(f64, f64, f64), Error> {
    let p = params()?;
    let n = &p.nbs;
    let c = n.cal_j;
    let t = mt()?;
    let h2 = t.at(Species::Hydrogen, REFERENCE_K)?;
    let si = t.at(Species::Silicon, REFERENCE_K)?;
    let (hf_p, s_p, cp_p, nhcl, nh2) = match r {
        HclReaction::Trichlorosilane => (
            n.sihcl3_gas_hf * c * 1000.0,
            n.sihcl3_gas_s * c,
            n.sihcl3_gas_cp * c,
            3.0,
            1.0,
        ),
        HclReaction::Tetrachlorosilane => (
            n.sicl4_gas_hf * c * 1000.0,
            n.sicl4_gas_s * c,
            n.sicl4_gas_cp * c,
            4.0,
            2.0,
        ),
    };
    let u = &p.usgs;
    let dh = hf_p - nhcl * u.hcl_hf_298_kj * 1000.0;
    let ds = s_p + nh2 * h2.entropy_j_per_mol_k - nhcl * u.hcl_s_298 - si.entropy_j_per_mol_k;
    let dcp = cp_p + nh2 * h2.heat_capacity_j_per_mol_k
        - nhcl * u.hcl_cp_298
        - si.heat_capacity_j_per_mol_k;
    Ok((dh, ds, dcp))
}

/// ln K of the reaction at `kelvin` (standard pressure 1 bar) [estimate].
pub fn hcl_ln_k(r: HclReaction, kelvin: f64) -> Result<f64, Error> {
    let p = params()?;
    if !(kelvin.is_finite()
        && kelvin >= p.validity.reactor_min_k
        && kelvin <= p.validity.reactor_max_k)
    {
        return Err(Error::Range(
            "temperature outside the range of the chlorosilane equilibrium",
        ));
    }
    let (dh, ds, dcp) = hcl_reaction_data(r)?;
    let t0 = REFERENCE_K;
    let dg = dh + dcp * (kelvin - t0) - kelvin * (ds + dcp * (kelvin / t0).ln());
    Ok(-dg / (R * kelvin))
}

/// Reaction enthalpy at `kelvin`, J per mole of the reaction as written [estimate].
pub fn hcl_reaction_enthalpy_j(r: HclReaction, kelvin: f64) -> Result<f64, Error> {
    let (dh, _, dcp) = hcl_reaction_data(r)?;
    Ok(dh + dcp * (kelvin - REFERENCE_K))
}

/// Formation enthalpy of a chlorosilane gas at 298.15 K, J/mol (NBS).
pub fn gas_formation_enthalpy_j(v: Volatile) -> f64 {
    let p = match params() {
        Ok(p) => p,
        Err(_) => return f64::NAN,
    };
    let n = &p.nbs;
    let kcal = match v {
        Volatile::Bcl3 => n.bcl3_gas_hf,
        Volatile::Sihcl3 => n.sihcl3_gas_hf,
        Volatile::Sicl4 => n.sicl4_gas_hf,
        Volatile::Pcl3 => n.pcl3_gas_hf,
    };
    kcal * n.cal_j * 1000.0
}

/// Formation enthalpy of the liquid at 298.15 K, J/mol (NBS).
pub fn liquid_formation_enthalpy_j(v: Volatile) -> f64 {
    let p = match params() {
        Ok(p) => p,
        Err(_) => return f64::NAN,
    };
    let n = &p.nbs;
    let kcal = match v {
        Volatile::Bcl3 => n.bcl3_liq_hf,
        Volatile::Sihcl3 => n.sihcl3_liq_hf,
        Volatile::Sicl4 => n.sicl4_liq_hf,
        Volatile::Pcl3 => n.pcl3_liq_hf,
    };
    kcal * n.cal_j * 1000.0
}

/// Formation enthalpy of beta silicon carbide at 298.15 K, J/mol (NBS TN 270-3 p.175).
pub fn sic_formation_enthalpy_j() -> Result<f64, Error> {
    let n = &params()?.nbs;
    Ok(n.sic_beta_hf_kcal * n.cal_j * 1000.0)
}

/// Enthalpy of SiO gas relative to the elements in their reference states, J/mol (USGS B2131 p.213, 298.15–1800 K).
/// The table's formation enthalpy changes by the heat of fusion of silicon at 1685 K; the sensible heat is used here:
/// the 298.15 K formation enthalpy plus (H_T − H_298).
pub fn sio_enthalpy_j(kelvin: f64) -> Result<f64, Error> {
    let u = &params()?.usgs;
    let (t0, t1) = (u.sio_hot_t[0], u.sio_hot_t[u.sio_hot_t.len() - 1]);
    if !(kelvin.is_finite() && kelvin >= t0 && kelvin <= t1) {
        return Err(Error::Range("SiO gas enthalpy outside the USGS rows"));
    }
    let h = |i: usize| u.sio_hot_h_over_t[i] * u.sio_hot_t[i]; // J/mol
    let mut i = 0;
    while i + 2 < u.sio_hot_t.len() && kelvin > u.sio_hot_t[i + 1] {
        i += 1;
    }
    let f = (kelvin - u.sio_hot_t[i]) / (u.sio_hot_t[i + 1] - u.sio_hot_t[i]);
    let inc = h(i) + f * (h(i + 1) - h(i));
    Ok(u.sio_hf_298_kj * 1000.0 + inc)
}

/// Enthalpy of a species of the furnace relative to the elements, J/mol, at `kelvin` (USGS rows through the metallurgy
/// thermochemistry; the carbide is taken at 298.15 K only).
pub fn furnace_enthalpy_j(sp: Sp, kelvin: f64) -> Result<f64, Error> {
    let t = mt()?;
    let at = |s: Species| -> Result<f64, Error> { Ok(t.at(s, kelvin)?.enthalpy_j_per_mol) };
    Ok(match sp {
        Sp::Quartz => at(Species::Quartz)?,
        Sp::Carbon => at(Species::Carbon)?,
        Sp::Si => at(Species::Silicon)?,
        Sp::Fe => at(Species::Iron)?,
        Sp::Fe2O3 => at(Species::Hematite)?,
        Sp::Al2O3 => at(Species::Corundum)?,
        Sp::CaO => at(Species::Lime)?,
        Sp::SiC => {
            if (kelvin - REFERENCE_K).abs() > 1e-9 {
                return Err(Error::Range(
                    "silicon carbide has a formation enthalpy at 298.15 K only",
                ));
            }
            sic_formation_enthalpy_j()?
        }
        // Elements in their reference states, and the oxides of boron and phosphorus: no row checked here.
        Sp::Al | Sp::Ca | Sp::B | Sp::P => 0.0,
        _ => {
            return Err(Error::Range(
                "no enthalpy of this species in the furnace model",
            ));
        }
    })
}

/// Carbon monoxide gas enthalpy relative to the elements, J/mol.
pub fn co_enthalpy_j(kelvin: f64) -> Result<f64, Error> {
    Ok(mt()?
        .at(Species::CarbonMonoxide, kelvin)?
        .enthalpy_j_per_mol)
}
