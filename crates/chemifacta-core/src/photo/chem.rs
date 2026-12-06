//! Thermodynamics from the ledger (USGS B2131), the equilibria of silver in water, the light
//! sources and the optics of the silver layers.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{
    params::{Params, params},
    species::{Inv, Sp},
};
use crate::{
    electro::{Error, GAS_CONSTANT, REFERENCE_K, ledger_scalar},
    element::ElementTable,
};

/// 0.4343...: ln 10.
pub const LN10: f64 = std::f64::consts::LN_10;

/// Rate coefficient at `t_k` from its value at 298.15 K and an activation energy.
pub fn arrhenius(k298: f64, activation_j_per_mol: f64, t_k: f64) -> f64 {
    k298 * (-activation_j_per_mol / GAS_CONSTANT * (1.0 / t_k - 1.0 / REFERENCE_K)).exp()
}

/// Ag+ + Fe2+ = Ag + Fe3+ from USGS Bulletin 2131 (the ledger).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DevelopmentThermo {
    pub dh_j_per_mol: f64,
    pub ds_j_per_mol_k: f64,
}

impl DevelopmentThermo {
    pub fn dg_j_per_mol(self, t_k: f64) -> f64 {
        self.dh_j_per_mol - t_k * self.ds_j_per_mol_k
    }

    /// Equilibrium constant [Fe3+]/([Ag+][Fe2+]) at `t_k`, concentrations for activities [simplification].
    pub fn k(self, t_k: f64) -> f64 {
        (-self.dg_j_per_mol(t_k) / (GAS_CONSTANT * t_k)).exp()
    }
}

/// S(Ag, crystal) at 298.15 K: the first row of the USGS B2131 table in the ledger.
fn silver_entropy_298() -> Result<f64, Error> {
    let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
    ledger
        .property("usgs.silver.entropy")
        .filter(|p| p.values.len() >= 2 && (p.values[0] - REFERENCE_K).abs() < 1e-9)
        .map(|p| p.values[1])
        .ok_or_else(|| Error::Data("missing ledger property usgs.silver.entropy".into()))
}

pub fn development_thermo() -> Result<&'static DevelopmentThermo, Error> {
    static T: OnceLock<Result<DevelopmentThermo, Error>> = OnceLock::new();
    T.get_or_init(|| {
        let h = |x: &str| ledger_scalar(&format!("usgs.{x}.formation_enthalpy"));
        let s = |x: &str| ledger_scalar(&format!("usgs.{x}.entropy"));
        Ok(DevelopmentThermo {
            dh_j_per_mol: h("fe_3plus_ion")? - h("silver_ion")? - h("fe_2plus_ion")?,
            ds_j_per_mol_k: silver_entropy_298()? + s("fe_3plus_ion")?
                - s("silver_ion")?
                - s("fe_2plus_ion")?,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The same constant from the Gibbs energies of formation (a check on the enthalpy and entropy route).
pub fn development_log10_k_from_gibbs() -> Result<f64, Error> {
    let g = |x: &str| ledger_scalar(&format!("usgs.{x}.gibbs_formation_energy"));
    let dg = g("fe_3plus_ion")? - g("silver_ion")? - g("fe_2plus_ion")?;
    Ok(-dg / (GAS_CONSTANT * REFERENCE_K * LN10))
}

/// Solubility product of AgCl from the ledger's USGS B2131 rows (a check on the setting).
pub fn ksp_agcl_log10_from_gibbs() -> Result<f64, Error> {
    let g = |x: &str| ledger_scalar(&format!("usgs.{x}.gibbs_formation_energy"));
    let dg = g("silver_ion")? + g("chloride_ion")? - g("chlorargyrite")?;
    Ok(-dg / (GAS_CONSTANT * REFERENCE_K * LN10))
}

/// Liquid volume (L) of an inventory: its liquid mass over the liquid density.
pub fn liquid_volume_l(inv: &Inv, elements: &ElementTable, p: &Params) -> Result<f64, Error> {
    Ok(inv.liquid_mass_kg(elements)? / p.sheet.liquid_density_kg_per_l)
}

// ---- partition of silver among ligands --------------------------------------------------------

/// Concentration of the complex M L_n in equilibrium with total metal `m_t` and total ligand `l_t`
/// (all mol/L), beta = [ML_n] / ([M][L]^n).
fn partition(m_t: f64, l_t: f64, n: f64, beta: f64) -> f64 {
    if m_t <= 0.0 || l_t <= 0.0 {
        return 0.0;
    }
    let top = m_t.min(l_t / n);
    let (mut lo, mut hi) = (0.0, top);
    for _ in 0..80 {
        let c = 0.5 * (lo + hi);
        let f = c - beta * (m_t - c) * (l_t - n * c).max(0.0).powf(n);
        if f > 0.0 {
            hi = c;
        } else {
            lo = c;
        }
    }
    0.5 * (lo + hi)
}

struct Silver {
    a_free: f64,
    thio: f64,
    ammine: f64,
    chloro: f64,
    s_free: f64,
    n_free: f64,
    cl_free: f64,
}

/// Dissolved silver `a_t` (mol/L, all forms) shared among Ag+, the thiosulphate, ammine and chloro
/// complexes, given the total ligand concentrations (complexes counted in).
fn share_silver(a_t: f64, s_t: f64, n_t: f64, cl_t: f64, p: &Params) -> Silver {
    let e = &p.equilibrium;
    let c1 = partition(a_t, s_t, 2.0, 10f64.powf(e.thiosulfate_log10_beta2));
    let a1 = a_t - c1;
    let c2 = partition(a1, n_t, 2.0, 10f64.powf(e.ammine_log10_beta2));
    let a2 = a1 - c2;
    let c3 = partition(a2, cl_t, 2.0, 10f64.powf(e.chloro_log10_beta2));
    Silver {
        a_free: a2 - c3,
        thio: c1,
        ammine: c2,
        chloro: c3,
        s_free: s_t - 2.0 * c1,
        n_free: n_t - 2.0 * c2,
        cl_free: cl_t - 2.0 * c3,
    }
}

/// Equilibrium of silver chloride with the liquid, and of dissolved silver with thiosulphate,
/// ammonia and chloride (ideal solutions, 298.15 K constants). Silver chloride dissolves from or
/// settles into the solid of `inv`; the species of the inventory are rewritten and every element
/// and the charge stay as they were.
pub fn equilibrate_silver(inv: &mut Inv, v_l: f64, p: &Params) -> Result<(), Error> {
    if v_l <= 0.0 {
        return Ok(());
    }
    let touched = inv.get(Sp::AgPlus)
        + inv.get(Sp::AgCl)
        + inv.get(Sp::AgS2O3Two)
        + inv.get(Sp::AgNh3Two)
        + inv.get(Sp::AgCl2);
    if touched <= 0.0 {
        return Ok(());
    }
    let ksp = 10f64.powf(p.equilibrium.ksp_agcl_log10);
    let dissolved =
        inv.get(Sp::AgPlus) + inv.get(Sp::AgS2O3Two) + inv.get(Sp::AgNh3Two) + inv.get(Sp::AgCl2);
    let solid = inv.get(Sp::AgCl);
    let s_tot = inv.get(Sp::S2O3) + 2.0 * inv.get(Sp::AgS2O3Two);
    let n_tot = inv.get(Sp::Nh3) + 2.0 * inv.get(Sp::AgNh3Two);
    let cl_tot = inv.get(Sp::ClMinus) + 2.0 * inv.get(Sp::AgCl2);
    let at = |x: f64| {
        share_silver(
            (dissolved - x) / v_l,
            s_tot / v_l,
            n_tot / v_l,
            (cl_tot - x) / v_l,
            p,
        )
    };
    let h = |x: f64| {
        let s = at(x);
        s.a_free * s.cl_free - ksp
    };
    // x: silver chloride that settles out (negative: that dissolves).
    let x_max = dissolved.min(cl_tot);
    let x_min = -solid;
    let x = if h(0.0) > 0.0 {
        let (mut lo, mut hi) = (0.0, x_max);
        for _ in 0..70 {
            let m = 0.5 * (lo + hi);
            if h(m) > 0.0 {
                lo = m;
            } else {
                hi = m;
            }
        }
        0.5 * (lo + hi)
    } else if solid > 0.0 && h(x_min) > 0.0 {
        let (mut lo, mut hi) = (x_min, 0.0);
        for _ in 0..70 {
            let m = 0.5 * (lo + hi);
            if h(m) > 0.0 {
                lo = m;
            } else {
                hi = m;
            }
        }
        0.5 * (lo + hi)
    } else if solid > 0.0 {
        x_min
    } else {
        0.0
    };
    let s = at(x);
    inv.set(Sp::AgCl, solid + x);
    inv.set(Sp::AgPlus, s.a_free * v_l);
    inv.set(Sp::AgS2O3Two, s.thio * v_l);
    inv.set(Sp::AgNh3Two, s.ammine * v_l);
    inv.set(Sp::AgCl2, s.chloro * v_l);
    inv.set(Sp::S2O3, s.s_free * v_l);
    inv.set(Sp::Nh3, s.n_free * v_l);
    inv.set(Sp::ClMinus, s.cl_free * v_l);
    Ok(())
}

// ---- ammonia, hydroxide and the silver oxide -------------------------------------------------

/// The acid-base balance of ammonia, the ammine complex of silver and silver oxide in a neutral
/// liquid (298.15 K constants, ideal solution). Solves the hydroxide concentration from charge
/// balance; water follows from the hydrogen balance.
pub fn speciate_ammonia(inv: &mut Inv, elements: &ElementTable, p: &Params) -> Result<(), Error> {
    let n_t = inv.get(Sp::Nh3) + inv.get(Sp::Nh4) + 2.0 * inv.get(Sp::AgNh3Two);
    let ag_t = inv.get(Sp::AgPlus) + inv.get(Sp::AgNh3Two) + 2.0 * inv.get(Sp::Ag2O);
    if n_t <= 0.0 {
        return Ok(());
    }
    if inv.net_charge().abs() > 1e-7 {
        return Err(Error::Input("the liquid is not electrically neutral"));
    }
    let v = liquid_volume_l(inv, elements, p)?;
    if v <= 0.0 {
        return Err(Error::Input("no liquid"));
    }
    let e = &p.equilibrium;
    let kw = 10f64.powf(e.log10_kw);
    let ka = 10f64.powf(-e.ammonium_pka);
    let beta = 10f64.powf(e.ammine_log10_beta2);
    let ksp2 = 10f64.powf(e.ag2o_log10_k_acid + 2.0 * e.log10_kw);
    let (n_c, ag_c) = (n_t / v, ag_t / v);
    // Charge of everything the balance does not touch, mol/L.
    let acid_base = [
        Sp::HPlus,
        Sp::OhMinus,
        Sp::Nh3,
        Sp::Nh4,
        Sp::AgPlus,
        Sp::AgNh3Two,
        Sp::Ag2O,
    ];
    let fixed: f64 = inv
        .0
        .iter()
        .filter(|(s, _)| !acid_base.contains(s))
        .map(|(s, n)| s.charge() * n)
        .sum::<f64>()
        / v;
    // For a hydroxide concentration y: free ammonia, free Ag+, ammine, silver oxide, charge residual.
    let state = |y: f64| {
        let h = kw / y;
        let r = h / ka;
        let solve_n3 = |a_of: &dyn Fn(f64) -> f64| {
            let (mut lo, mut hi) = (0.0, n_c / (1.0 + r));
            for _ in 0..90 {
                let n3 = 0.5 * (lo + hi);
                let f = n3 * (1.0 + r) + 2.0 * beta * a_of(n3) * n3 * n3 - n_c;
                if f > 0.0 {
                    hi = n3;
                } else {
                    lo = n3;
                }
            }
            0.5 * (lo + hi)
        };
        let free = |n3: f64| ag_c / (1.0 + beta * n3 * n3);
        let n3 = solve_n3(&free);
        let a = free(n3);
        let (n3, a, amm, solid) = if a * a * y * y > ksp2 && y > 0.0 {
            let a_s = ksp2.sqrt() / y;
            let n3 = solve_n3(&|_| a_s);
            let amm = beta * a_s * n3 * n3;
            (n3, a_s, amm, ((ag_c - a_s - amm) / 2.0).max(0.0))
        } else {
            (n3, a, beta * a * n3 * n3, 0.0)
        };
        let resid = fixed + a + amm + n3 * r - y + h;
        (n3, a, amm, solid, r, resid)
    };
    let (mut lo, mut hi) = (-14.0_f64, 1.0_f64);
    for _ in 0..200 {
        let m = 0.5 * (lo + hi);
        if state(10f64.powf(m)).5 > 0.0 {
            lo = m;
        } else {
            hi = m;
        }
    }
    let y = 10f64.powf(0.5 * (lo + hi));
    let (n3, a, amm, solid, r, _) = state(y);
    let h_before = inv.element_mol(elements)?.get("H").copied().unwrap_or(0.0);
    inv.set(Sp::HPlus, kw / y * v);
    inv.set(Sp::OhMinus, y * v);
    inv.set(Sp::Nh3, n3 * v);
    inv.set(Sp::Nh4, n3 * r * v);
    inv.set(Sp::AgPlus, a * v);
    inv.set(Sp::AgNh3Two, amm * v);
    inv.set(Sp::Ag2O, solid * v);
    inv.set(Sp::Water, 0.0);
    let h_rest = inv.element_mol(elements)?.get("H").copied().unwrap_or(0.0);
    let water = 0.5 * (h_before - h_rest);
    if water < 0.0 {
        return Err(Error::Range(
            "the liquid has no water left for this balance",
        ));
    }
    inv.set(Sp::Water, water);
    Ok(())
}

// ---- light and the latent image --------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum LightSource {
    Sun,
    Overcast,
    Shade,
    /// A candle at a distance (m): 1 lux at 1 m.
    Candle {
        distance_m: f64,
    },
}

impl LightSource {
    pub fn illuminance_lx(self, p: &Params) -> Result<f64, Error> {
        match self {
            LightSource::Sun => Ok(p.light.sun_lx),
            LightSource::Overcast => Ok(p.light.overcast_lx),
            LightSource::Shade => Ok(p.light.shade_lx),
            LightSource::Candle { distance_m } => {
                if distance_m.is_finite()
                    && (p.light.minimum_candle_distance_m..=p.light.maximum_candle_distance_m)
                        .contains(&distance_m)
                {
                    Ok(1.0 / (distance_m * distance_m))
                } else {
                    Err(Error::Range("candle distance outside the bench"))
                }
            }
        }
    }
}

/// Share of the grains made developable by an exposure `e_ls` (lux seconds): a grain needs
/// `hits` light quanta (Poisson) and the grains' sensitivities are log-normal.
pub fn developable_fraction(e_ls: f64, diameter_um: f64, p: &Params) -> f64 {
    if e_ls <= 0.0 {
        return 0.0;
    }
    let l = &p.latent;
    let median = l.median_ls * (l.reference_diameter_um / diameter_um).powi(2);
    let mut sum = 0.0;
    let mut weight = 0.0;
    let nodes = 81;
    for i in 0..nodes {
        let z = -5.0 + 10.0 * f64::from(i) / f64::from(nodes - 1);
        let w = (-0.5 * z * z).exp();
        let lambda = e_ls / (median * (l.sigma_ln * z).exp());
        // P(k >= hits) for a Poisson mean lambda.
        let mut term = (-lambda).exp();
        let mut below = 0.0;
        for k in 0..l.hits {
            below += term;
            term *= lambda / f64::from(k + 1);
        }
        sum += w * (1.0 - below).clamp(0.0, 1.0);
        weight += w;
    }
    sum / weight
}

// ---- optics ----------------------------------------------------------------------------------

/// Optical density of a zone from its silver, g/m2 of the zone: transmission on glass, reflection
/// from paper (with a floor of surface reflectance).
pub fn density(silver_g_per_m2: f64, paper: bool, p: &Params) -> f64 {
    let d_lin = p.optics.covering_power_per_g_m2 * silver_g_per_m2;
    if paper {
        let r = p.optics.paper_surface_reflectance;
        -(r + (1.0 - r) * 10f64.powf(-d_lin)).log10()
    } else {
        d_lin
    }
}

fn film_k(thickness_nm: f64, p: &Params) -> f64 {
    let t = &p.optics.film_k_by_thickness_nm;
    if thickness_nm <= t[0][0] {
        return t[0][1];
    }
    for w in t.windows(2) {
        if thickness_nm <= w[1][0] {
            let f = (thickness_nm - w[0][0]) / (w[1][0] - w[0][0]);
            return w[0][1] + f * (w[1][1] - w[0][1]);
        }
    }
    t[t.len() - 1][1]
}

/// Reflectance of a thick silver layer at normal incidence from the optical constants.
pub fn bulk_reflectance(p: &Params) -> f64 {
    let (n, k) = (p.optics.bulk_n, p.optics.bulk_k);
    ((n - 1.0).powi(2) + k * k) / ((n + 1.0).powi(2) + k * k)
}

/// Transmission and reflectance of a silver film of `thickness_nm` [simplification: no interference;
/// reflectance = bulk reflectance times the share of the light that does not pass].
pub fn film_optics(thickness_nm: f64, p: &Params) -> (f64, f64) {
    if thickness_nm <= 0.0 {
        return (1.0, 0.0);
    }
    let k = film_k(thickness_nm, p);
    let t =
        (-4.0 * std::f64::consts::PI * k * thickness_nm / (p.optics.wavelength_um * 1000.0)).exp();
    (t, bulk_reflectance(p) * (1.0 - t))
}

pub fn parameters() -> Result<&'static Params, Error> {
    params()
}
