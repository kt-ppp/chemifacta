//! Aqueous speciation, activity coefficients, density, viscosity, and specific
//! conductance (`kappa`, S/m) following USGS PHREEQC `phreeqc.dat` (`calc_SC`,
//! `viscosity`, `calc_dielectrics`, `viscosity_0`; Appelo, Parkhurst & Post 2014;
//! Appelo 2017).

use serde::{Deserialize, Serialize};

use super::{
    Amounts, Error, GAS_CONSTANT, REFERENCE_K,
    params::{PhreeqcSpecies, check_temperature_pressure, params, phreeqc_data},
};
use crate::{element::ElementTable, metallurgy::lot::Lot, units::FARADAY_CONSTANT_C_PER_MOL};

const AVOGADRO: f64 = 6.022_140_76e23;
const R_LITER_ATM: f64 = 0.082_057_366;
const ELEMENTARY_CHARGE: f64 = 1.602_18e-19;
const VACUUM_PERMITTIVITY: f64 = 8.854_2e-12;
const BOLTZMANN: f64 = 1.380_66e-23;
const PI: f64 = std::f64::consts::PI;

/// Bulk elemental/ionic inventory of an aqueous electrolyte lot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ElectrolyteComposition {
    pub water_kg: f64,
    /// Net strong acid excess (`moles H+ - moles OH-`), mol.
    pub h_net_mol: f64,
    pub na_mol: f64,
    pub k_mol: f64,
    pub cl_mol: f64,
    pub so4_mol: f64,
    pub cu_mol: f64,
    pub zn_mol: f64,
}

/// Complete aqueous speciation, activity, and transport report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConductivityReport {
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub water_kg: f64,
    pub ionic_strength: f64,
    pub ph: f64,
    pub water_activity: f64,
    pub density_kg_per_m3: f64,
    pub volume_m3: f64,
    pub viscosity_mpa_s: f64,
    pub kappa_s_per_m: f64,
    pub h_plus_activity: f64,
    pub oh_minus_activity: f64,
    pub cu_2plus_activity: f64,
    pub zn_2plus_activity: f64,
    pub cu_total_molality: f64,
    pub zn_total_molality: f64,
    pub h_free_molality: f64,
    pub warnings: Vec<String>,
}

struct WaterProps {
    rho_0_g_per_cm3: f64,
    eps_r: f64,
    dh_a: f64,
    dh_b: f64,
    dh_av: f64,
    q_brn: f64,
    viscos_0_mpa_s: f64,
}

impl ElectrolyteComposition {
    pub fn from_lot(lot: &Lot, elements: &ElementTable) -> Result<Self, Error> {
        lot.validate(elements)?;
        let a = Amounts::of(lot)?;
        Self::from_amounts(&a)
    }

    pub fn from_amounts(a: &Amounts) -> Result<Self, Error> {
        if a.copper > 0.0
            || a.zinc > 0.0
            || a.platinum > 0.0
            || a.graphite > 0.0
            || a.chalcocyanite > 0.0
            || a.chalcanthite > 0.0
            || a.zinkosite > 0.0
            || a.goslarite > 0.0
            || a.hydrogen > 0.0
            || a.oxygen > 0.0
            || a.steam > 0.0
            || a.nitrogen > 0.0
        {
            return Err(Error::Input(
                "electrolyte lot contains undissolved solids or gases",
            ));
        }
        if a.sulfuric_acid > 0.0 {
            return Err(Error::Input(
                "undissociated H2SO4(l) must be diluted onto the ionic electrolyte basis first",
            ));
        }
        if a.net_charge_eq().abs() > 1e-8 * (a.water + 1.0) {
            return Err(Error::Balance(
                "electrolyte solution is not electrically neutral".into(),
            ));
        }
        if a.water <= 0.0 {
            return Err(Error::Input("electrolyte lot contains no liquid water"));
        }
        let water_kg = a.water * 18.015e-3;
        Ok(Self {
            water_kg,
            h_net_mol: a.h_plus - a.oh_minus,
            na_mol: a.na_plus,
            k_mol: a.k_plus,
            cl_mol: a.cl_minus,
            so4_mol: a.so4_2minus,
            cu_mol: a.cu_2plus,
            zn_mol: a.zn_2plus,
        })
    }

    pub fn total_solute_molality(&self) -> f64 {
        (self.h_net_mol.abs()
            + self.na_mol
            + self.k_mol
            + self.cl_mol
            + self.so4_mol
            + self.cu_mol
            + self.zn_mol)
            / self.water_kg
    }
}

fn water_properties(temperature_k: f64, pressure_pa: f64) -> WaterProps {
    let tc = temperature_k - 273.15;
    let patm = pressure_pa / 101_325.0;
    let t_c = 647.096;
    let th = 1.0 - temperature_k / t_c;
    let rho_0_sat = 322.0
        * (1.0 + 1.992_740_64 * th.powf(1.0 / 3.0) + 1.099_653_42 * th.powf(2.0 / 3.0)
            - 0.510_839_303 * th.powf(5.0 / 3.0)
            - 1.754_934_79 * th.powf(16.0 / 3.0)
            - 45.517_035_2 * th.powf(43.0 / 3.0)
            - 6.746_944_5e5 * th.powf(110.0 / 3.0));
    let p0 = 5.188_000_0e-2
        + tc * (-4.188_551_9e-4
            + tc * (6.678_074_8e-6 + tc * (-3.664_869_9e-8 + tc * 8.350_191_2e-11)));
    let p1 = -6.025_134_8e-6
        + tc * (3.669_640_7e-7
            + tc * (-9.205_626_9e-9 + tc * (6.702_418_2e-11 - tc * 1.594_724_1e-13)));
    let p2 = -2.298_359_6e-9
        + tc * (-4.013_381_9e-10
            + tc * (1.261_982_1e-11 + tc * (-9.895_236_3e-14 + tc * 2.336_328_1e-16)));
    let p3 = 7.051_764_7e-11
        + tc * (6.856_683_1e-12
            + tc * (-2.282_975_0e-13 + tc * (1.811_331_3e-15 - tc * 4.247_532_4e-18)));
    let p_sat = (11.6702 - 3816.44 / (temperature_k - 46.13)).exp();
    let pa = patm.max(p_sat) - (p_sat - 1e-6);
    let sqrt_pa = pa.sqrt();
    let rho_0_kg_m3 = (rho_0_sat + pa * (p0 + pa * (p1 + pa * (p2 + sqrt_pa * p3)))).max(10.0);
    let kappa_0 = (p0 + pa * (2.0 * p1 + pa * (3.0 * p2 + sqrt_pa * 3.5 * p3))) / rho_0_kg_m3;
    let rho_0_g_per_cm3 = rho_0_kg_m3 / 1000.0;

    let d1000 = 3.4279e2 * (temperature_k * (-5.0866e-3 + temperature_k * 9.469e-7)).exp();
    let c_eps = -2.0525 + 3.1159e3 / (-1.8289e2 + temperature_k);
    let b_eps = -8.0325e3 + 4.2142e6 / temperature_k + 2.1417 * temperature_k;
    let pb = patm * 1.01325;
    let eps_r = (d1000 + c_eps * ((b_eps + pb) / (b_eps + 1e3)).ln()).max(10.0);

    let e2_dkt = 1.671_008e-3 / (eps_r * temperature_k);
    let dh_b_cm = (8.0 * PI * AVOGADRO * e2_dkt * rho_0_g_per_cm3 / 1e3).sqrt();
    let dh_a = dh_b_cm * e2_dkt / (2.0 * std::f64::consts::LN_10);
    let dh_av = dh_b_cm
        * e2_dkt
        * R_LITER_ATM
        * 1e3
        * temperature_k
        * (c_eps / (b_eps + pb) * 1.01325 / eps_r - kappa_0 / 3.0);
    let dh_b = dh_b_cm / 1e8;
    let q_brn = c_eps / (b_eps + pb) / (eps_r * eps_r) * 41.840_04;

    let tb = temperature_k / t_c;
    let denom = 1.67752 + 2.20462 / tb + 0.636_656_4 / (tb * tb) - 0.241_605 / (tb * tb * tb);
    let mu0 = 100.0 * tb.sqrt() / denom;
    let h2: [[f64; 7]; 6] = [
        [
            5.20094e-1,
            2.22531e-1,
            -2.81378e-1,
            1.61913e-1,
            -3.25372e-2,
            0.0,
            0.0,
        ],
        [
            8.50895e-2,
            9.99115e-1,
            -9.06851e-1,
            2.57399e-1,
            0.0,
            0.0,
            0.0,
        ],
        [-1.08374, 1.88797, -7.72479e-1, 0.0, 0.0, 0.0, 0.0],
        [
            -2.89555e-1,
            1.26613,
            -4.89837e-1,
            0.0,
            6.98452e-2,
            0.0,
            -4.35673e-3,
        ],
        [0.0, 0.0, -2.57040e-1, 0.0, 0.0, 8.72102e-3, 0.0],
        [0.0, 1.20573e-1, 0.0, 0.0, 0.0, 0.0, -5.93264e-4],
    ];
    let rb = rho_0_g_per_cm3 / 0.322;
    let tb_1 = 1.0 / tb - 1.0;
    let rb_1 = rb - 1.0;
    let mut s1 = 0.0;
    let mut tb_pow = 1.0;
    for row in h2 {
        let mut s2 = 0.0;
        let mut rb_pow = 1.0;
        for c in row {
            if c != 0.0 {
                s2 += c * rb_pow;
            }
            rb_pow *= rb_1;
        }
        s1 += s2 * tb_pow;
        tb_pow *= tb_1;
    }
    let viscos_0_mpa_s = mu0 * (rb * s1).exp() / 1e3;

    WaterProps {
        rho_0_g_per_cm3,
        eps_r,
        dh_a,
        dh_b,
        dh_av,
        q_brn,
        viscos_0_mpa_s,
    }
}

fn vant_hoff(log_k_25: f64, delta_h_j: f64, temperature_k: f64) -> f64 {
    10.0_f64.powf(log_k_25)
        * (-delta_h_j / GAS_CONSTANT * (1.0 / temperature_k - 1.0 / REFERENCE_K)).exp()
}

/// Viscosity of water, mPa s, with the correlation of [`evaluate_conductivity`].
pub(crate) fn water_viscosity_mpa_s(temperature_k: f64, pressure_pa: f64) -> f64 {
    water_properties(temperature_k, pressure_pa).viscos_0_mpa_s
}

/// The ion product of water (molal activity scale) at `temperature_k`, from
/// the PHREEQC constant and enthalpy used by [`evaluate_conductivity`].
pub(crate) fn water_ion_product(temperature_k: f64) -> Result<f64, Error> {
    let eq = &phreeqc_data()?.equilibria;
    Ok(vant_hoff(eq.h2o_log_k, eq.h2o_delta_h_j, temperature_k))
}

fn calc_vm(
    sp: &PhreeqcSpecies,
    temperature_k: f64,
    pressure_pa: f64,
    mu: f64,
    wp: &WaterProps,
) -> f64 {
    let Some(vm) = sp.vm else {
        return 0.0;
    };
    let tc = temperature_k - 273.15;
    let patm = pressure_pa / 101_325.0;
    let pb_s = 2600.0 + patm * 1.01325;
    let tk_s = tc + 45.15;
    let sqrt_mu = mu.sqrt();
    let mut v = 41.84
        * (vm[0] * 0.1 + vm[1] * 100.0 / pb_s + vm[2] / tk_s + vm[3] * 1e4 / (pb_s * tk_s))
        - vm[4] * wp.q_brn;
    if sp.charge != 0 {
        let z2 = f64::from(sp.charge * sp.charge);
        let b_av = vm[5];
        v += z2
            * 0.5
            * wp.dh_av
            * if b_av < 1e-5 {
                sqrt_mu
            } else {
                sqrt_mu / (1.0 + b_av * wp.dh_b * sqrt_mu)
            };
    }
    if vm[6] != 0.0 || vm[7] != 0.0 || vm[8] != 0.0 {
        let bi = vm[6] + vm[7] / tk_s + vm[8] * tk_s;
        let i_term = if (vm[9] - 1.0).abs() < 1e-12 {
            mu
        } else if mu > 0.0 {
            mu.powf(vm[9])
        } else {
            0.0
        };
        v += bi * i_term;
    }
    v
}

fn gamma_species(sp: &PhreeqcSpecies, mu: f64, wp: &WaterProps) -> f64 {
    let z = f64::from(sp.charge);
    if sp.charge == 0 {
        return 10.0_f64.powf(sp.gamma[1] * mu);
    }
    let sqrt_mu = mu.sqrt();
    let log10_g = if sp.gamma[0] > 0.0 {
        -wp.dh_a * z * z * sqrt_mu / (1.0 + wp.dh_b * sp.gamma[0] * sqrt_mu) + sp.gamma[1] * mu
    } else {
        -wp.dh_a * z * z * (sqrt_mu / (1.0 + sqrt_mu) - 0.3 * mu)
    };
    10.0_f64.powf(log10_g)
}

fn species_idx<'a>(list: &'a [PhreeqcSpecies], name: &str) -> Result<&'a PhreeqcSpecies, Error> {
    list.iter()
        .find(|s| s.name == name)
        .ok_or_else(|| Error::Data(format!("missing PHREEQC conductivity species {name}")))
}

/// Volume, m3, of a solution of the free ions Na+, Cl-, OH- and H+ (mol) in
/// `water_kg` of water, with the same PHREEQC molar volumes and water density
/// as [`evaluate_conductivity`] but without its 5 mol/kgw limit. Only for the
/// ELEC2b diaphragm cell's sodium chloride and hydroxide solutions, whose
/// concentrations the caller checks against the Pitzer and ICT ranges.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sodium_solution_volume_m3(
    water_kg: f64,
    na_mol: f64,
    cl_mol: f64,
    oh_mol: f64,
    h_mol: f64,
    temperature_k: f64,
    pressure_pa: f64,
) -> Result<f64, Error> {
    if !(water_kg.is_finite() && water_kg > 0.0) {
        return Err(Error::Input("a solution needs water"));
    }
    let phq = phreeqc_data()?;
    let wp = water_properties(temperature_k, pressure_pa);
    let ions = [
        ("Na+", na_mol),
        ("Cl-", cl_mol),
        ("OH-", oh_mol),
        ("H+", h_mol),
    ];
    let mut species = Vec::with_capacity(ions.len());
    let mut mu = 0.0;
    for (name, mol) in ions {
        let s = species_idx(&phq.species, name)?;
        let m = mol / water_kg;
        mu += 0.5 * m * f64::from(s.charge * s.charge);
        species.push((s, m));
    }
    let mut mass_g = 0.0;
    let mut solute_cm3 = 0.0;
    for (s, m) in &species {
        mass_g += m * s.gfw;
        solute_cm3 += m * calc_vm(s, temperature_k, pressure_pa, mu, &wp);
    }
    let density_g_cm3 =
        wp.rho_0_g_per_cm3 * (1e3 + mass_g) / (wp.rho_0_g_per_cm3 * solute_cm3 + 1e3);
    let litres_per_kgw = 1e-3 * (1e3 + mass_g) / density_g_cm3;
    Ok(litres_per_kgw * water_kg * 1e-3)
}

/// Evaluate speciation, activities, viscosity, density, and specific
/// conductivity of `comp` at `(temperature_k, pressure_pa)`.
pub fn evaluate_conductivity(
    comp: &ElectrolyteComposition,
    temperature_k: f64,
    pressure_pa: f64,
) -> Result<ConductivityReport, Error> {
    check_temperature_pressure(temperature_k, pressure_pa)?;
    let val = &params()?.validity;
    let total_solute_m = comp.total_solute_molality();
    if total_solute_m > val.max_molality_mol_per_kgw {
        return Err(Error::Range(
            "electrolyte solute molality exceeds the conductivity/activity model range",
        ));
    }
    let phq = phreeqc_data()?;
    let wp = water_properties(temperature_k, pressure_pa);

    let names = [
        "H+",
        "OH-",
        "Na+",
        "K+",
        "Cl-",
        "SO4-2",
        "HSO4-",
        "NaSO4-",
        "KSO4-",
        "Cu+2",
        "Zn+2",
        "CuSO4",
        "ZnSO4",
        "Zn(SO4)2-2",
    ];
    let sp: Vec<&PhreeqcSpecies> = names
        .iter()
        .map(|n| species_idx(&phq.species, n))
        .collect::<Result<_, _>>()?;
    // Indices into `sp` and molality vector `m`:
    const IH: usize = 0;
    const IOH: usize = 1;
    const INA: usize = 2;
    const IK: usize = 3;
    const ICL: usize = 4;
    const ISO4: usize = 5;
    const IHSO4: usize = 6;
    const INASO4: usize = 7;
    const IKSO4: usize = 8;
    const ICU: usize = 9;
    const IZN: usize = 10;
    const ICUSO4: usize = 11;
    const IZNSO4: usize = 12;
    const IZNSO42: usize = 13;

    let eq = &phq.equilibria;
    let k_h2o = vant_hoff(eq.h2o_log_k, eq.h2o_delta_h_j, temperature_k);
    let k_hso4 = vant_hoff(eq.hso4_log_k, eq.hso4_delta_h_j, temperature_k);
    let k_naso4 = vant_hoff(eq.naso4_log_k, eq.naso4_delta_h_j, temperature_k);
    let k_kso4 = vant_hoff(eq.kso4_log_k, eq.kso4_delta_h_j, temperature_k);
    let k_cuso4 = vant_hoff(eq.cuso4_log_k, eq.cuso4_delta_h_j, temperature_k);
    let k_znso4 = vant_hoff(eq.znso4_log_k, eq.znso4_delta_h_j, temperature_k);
    let k_znso42 = vant_hoff(eq.znso4_2_log_k, eq.znso4_2_delta_h_j, temperature_k);

    let inv_w = 1.0 / comp.water_kg;
    let h_net = comp.h_net_mol * inv_w;
    let na_tot = comp.na_mol * inv_w;
    let k_tot = comp.k_mol * inv_w;
    let cl_tot = comp.cl_mol * inv_w;
    let so4_tot = comp.so4_mol * inv_w;
    let cu_tot = comp.cu_mol * inv_w;
    let zn_tot = comp.zn_mol * inv_w;

    let mut m = [0.0_f64; 14];
    m[INA] = na_tot;
    m[IK] = k_tot;
    m[ICL] = cl_tot;
    m[ISO4] = so4_tot;
    m[ICU] = cu_tot;
    m[IZN] = zn_tot;
    m[IH] = h_net.max(1e-7);
    m[IOH] = (-h_net).max(1e-7);

    let mut g = [1.0_f64; 14];
    for _ in 0..100 {
        let mut mu = 0.0;
        for (i, s) in sp.iter().enumerate() {
            mu += 0.5 * m[i] * f64::from(s.charge * s.charge);
        }
        for (i, s) in sp.iter().enumerate() {
            g[i] = gamma_species(s, mu, &wp);
        }

        // Solve for [H+] by monotonic bisection with current free [SO4^2-].
        let s_cur = m[ISO4];
        let mut lo = 1e-15_f64;
        let mut hi = h_net.max(1.0) + 1.0;
        for _ in 0..80 {
            let mid = (lo * hi).sqrt();
            let oh = k_h2o / (mid * g[IH] * g[IOH]);
            let hso4 = k_hso4 * (mid * g[IH]) * (s_cur * g[ISO4]) / g[IHSO4];
            if mid + hso4 - oh - h_net > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let h = (lo * hi).sqrt();
        let oh = k_h2o / (h * g[IH] * g[IOH]);

        // Solve free [SO4^2-] in [0, so4_tot] by monotonic bisection.
        let s_free = if so4_tot > 0.0 {
            let mut slo = 0.0_f64;
            let mut shi = so4_tot;
            for _ in 0..80 {
                let s = 0.5 * (slo + shi);
                let act_s = s * g[ISO4];
                let na_f = na_tot / (1.0 + k_naso4 * g[INA] * act_s / g[INASO4]);
                let k_f = k_tot / (1.0 + k_kso4 * g[IK] * act_s / g[IKSO4]);
                let cu_f = cu_tot / (1.0 + k_cuso4 * g[ICU] * act_s / g[ICUSO4]);
                let zn_f = zn_tot
                    / (1.0
                        + k_znso4 * g[IZN] * act_s / g[IZNSO4]
                        + k_znso42 * g[IZN] * act_s * act_s / g[IZNSO42]);
                let hso4 = k_hso4 * (h * g[IH]) * act_s / g[IHSO4];
                let znso4 = k_znso4 * (zn_f * g[IZN]) * act_s / g[IZNSO4];
                let znso42 = k_znso42 * (zn_f * g[IZN]) * act_s * act_s / g[IZNSO42];
                let residual = s
                    + hso4
                    + (na_tot - na_f)
                    + (k_tot - k_f)
                    + (cu_tot - cu_f)
                    + znso4
                    + 2.0 * znso42
                    - so4_tot;
                if residual > 0.0 {
                    shi = s;
                } else {
                    slo = s;
                }
            }
            0.5 * (slo + shi)
        } else {
            0.0
        };

        let act_s = s_free * g[ISO4];
        let na_f = na_tot / (1.0 + k_naso4 * g[INA] * act_s / g[INASO4]);
        let k_f = k_tot / (1.0 + k_kso4 * g[IK] * act_s / g[IKSO4]);
        let cu_f = cu_tot / (1.0 + k_cuso4 * g[ICU] * act_s / g[ICUSO4]);
        let zn_f = zn_tot
            / (1.0
                + k_znso4 * g[IZN] * act_s / g[IZNSO4]
                + k_znso42 * g[IZN] * act_s * act_s / g[IZNSO42]);
        let next_m = [
            h,
            oh,
            na_f,
            k_f,
            cl_tot,
            s_free,
            k_hso4 * (h * g[IH]) * act_s / g[IHSO4],
            na_tot - na_f,
            k_tot - k_f,
            cu_f,
            zn_f,
            cu_tot - cu_f,
            k_znso4 * (zn_f * g[IZN]) * act_s / g[IZNSO4],
            k_znso42 * (zn_f * g[IZN]) * act_s * act_s / g[IZNSO42],
        ];
        let err = m
            .iter()
            .zip(next_m.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        for (cur, nxt) in m.iter_mut().zip(next_m.iter()) {
            *cur = 0.5 * *cur + 0.5 * *nxt;
        }
        if err < 1e-12 {
            break;
        }
    }

    let mut mu = 0.0;
    for (i, s) in sp.iter().enumerate() {
        mu += 0.5 * m[i] * f64::from(s.charge * s.charge);
    }
    let sqrt_mu = mu.sqrt();
    for (i, s) in sp.iter().enumerate() {
        g[i] = gamma_species(s, mu, &wp);
    }

    // Solution density and volume (per 1 kg H2O, then scaled to comp.water_kg).
    let mut m_t = 0.0;
    let mut vm_tc = [0.0_f64; 14];
    let mut v_solutes = 0.0;
    for (i, s) in sp.iter().enumerate() {
        m_t += m[i] * s.gfw;
        let vm = calc_vm(s, temperature_k, pressure_pa, mu, &wp);
        vm_tc[i] = vm;
        v_solutes += m[i] * vm;
    }
    let density_g_cm3 = if m_t > 0.0 {
        wp.rho_0_g_per_cm3 * (1e3 + m_t) / (wp.rho_0_g_per_cm3 * v_solutes + 1e3)
    } else {
        wp.rho_0_g_per_cm3
    };
    let sol_mass_kg_per_kgw = 1e-3 * (m_t + 1e3);
    let sol_vol_l_per_kgw = sol_mass_kg_per_kgw / density_g_cm3;

    // Viscosity (Jones-Dole + Falkenhagen) on 1 kg H2O basis.
    let tc = temperature_k - 273.15;
    let viscos_0_25 = phq.phreeqc_viscosity_0_25_mpa_s;
    let v_cl = calc_vm(sp[ICL], temperature_k, pressure_pa, mu, &wp);
    let mut bc = 0.0;
    let mut dc = 0.0;
    let mut m_plus = 0.0;
    let mut m_min = 0.0;
    let mut eq_plus = 0.0;
    let mut eq_min = 0.0;
    let mut eq_dw_plus = 0.0;
    let mut eq_dw_min = 0.0;
    let mut v_an = 0.0;
    let mut m_an = 0.0;
    for (i, s) in sp.iter().enumerate() {
        let moles = m[i];
        if moles < 1e-9 {
            continue;
        }
        let l_z = f64::from(s.charge.abs());
        if let Some(visc) = s.viscosity {
            let f_z = if l_z > 0.0 {
                (l_z * l_z + l_z) / 2.0
            } else {
                mu / moles
            };
            bc += (visc[0] + visc[1] * (-visc[2] * tc).exp()) * moles;
            let t2 = if visc[5] >= 1.0 {
                mu / 3.0 / visc[5]
            } else if visc[5] > 0.4 {
                -0.8 / visc[5]
            } else {
                -1.0
            };
            let t3 = (visc[3] * (-visc[4] * tc).exp())
                * moles
                * (mu.powf(visc[5]) * (1.0 + t2) + (moles * f_z).powf(visc[5]))
                / (2.0 + t2);
            if t3 > -1e-5 {
                dc += t3;
            }
            if visc[6] != 0.0 && s.charge <= 0 {
                let v_i = if i == ICL { v_cl } else { vm_tc[i] };
                v_an += v_i * visc[6] * moles;
                m_an += moles;
            }
        } else if i == ICL {
            v_an += v_cl * moles;
            m_an += moles;
        }
        if s.charge == 0 {
            continue;
        }
        let Some(dw_arr) = s.dw else {
            continue;
        };
        let mut dw = dw_arr[0] * (viscos_0_25 / wp.viscos_0_mpa_s);
        if (tc - 25.0).abs() > 1e-12 && dw_arr[1] != 0.0 {
            dw *= (dw_arr[1] / temperature_k - dw_arr[1] / REFERENCE_K).exp();
        }
        let eq_i = moles * l_z;
        if s.charge < 0 {
            m_min += moles;
            eq_min += eq_i;
            eq_dw_min += eq_i / dw;
        } else {
            m_plus += moles;
            eq_plus += eq_i;
            eq_dw_plus += eq_i / dw;
        }
    }
    let a_visc = if m_plus > 0.0 && m_min > 0.0 && eq_dw_plus > 0.0 && eq_dw_min > 0.0 {
        let z1 = eq_plus / m_plus;
        let z2 = eq_min / m_min;
        let t2 = ((eq_plus + eq_min) * 0.5).sqrt();
        let d1 = eq_plus / eq_dw_plus * z1;
        let d2 = eq_min / eq_dw_min * z2;
        let t1 = (z2 * d1 - z1 * d2)
            / ((d1 + d2).sqrt() + ((z2 * d1 + z1 * d2) * ((z1 + z2) / (z1 * z2))).sqrt());
        let psi = (d1 * z2 * z2 + d2 * z1 * z1) * 0.25 - t1 * t1;
        1.293_81e-11 * (temperature_k / wp.eps_r * z1.max(z2) / (z1 + z2)).sqrt() / (d1 * d2)
            * psi
            * t2
    } else {
        0.0
    };
    if m_an > 0.0 {
        v_an /= m_an;
    }
    let fan = if m_an == 0.0 || (v_an - v_cl).abs() < 1e-2 {
        1.0
    } else if 2.0 - v_an / v_cl > 0.05 {
        2.0 - v_an / v_cl
    } else if 2.0 - v_an * mu > 0.05 {
        2.0 - v_an * mu
    } else {
        0.05
    };
    let viscosity_mpa_s = wp.viscos_0_mpa_s + a_visc + wp.viscos_0_mpa_s * fan * (bc + dc);

    // PHREEQC `calc_SC` (Falk == true because H+ has a3 = 24.01 > 24).
    let dw_sc = 1e4 * FARADAY_CONSTANT_C_PER_MOL * FARADAY_CONSTANT_C_PER_MOL
        / (GAS_CONSTANT * REFERENCE_K);
    let mut m_p = 0.0;
    let mut m_n = 0.0;
    let mut eq_p = 0.0;
    let mut eq_n = 0.0;
    let mut eq_dw_p = 0.0;
    let mut eq_dw_n = 0.0;
    let mut dws = [None; 14];
    for (i, s) in sp.iter().enumerate() {
        let moles = m[i];
        if moles < 1e-12 || s.charge == 0 {
            continue;
        }
        let Some(dw_arr) = s.dw else {
            continue;
        };
        let mut dw = dw_arr[0] * (viscos_0_25 / wp.viscos_0_mpa_s);
        if (tc - 25.0).abs() > 1e-12 && dw_arr[1] != 0.0 {
            dw *= (dw_arr[1] / temperature_k - dw_arr[1] / REFERENCE_K).exp();
        }
        dws[i] = Some(dw);
        let eq_i = moles * f64::from(s.charge.abs());
        if s.charge > 0 {
            m_p += moles;
            eq_p += eq_i;
            eq_dw_p += eq_i * dw;
        } else {
            m_n += moles;
            eq_n += eq_i;
            eq_dw_n += eq_i * dw;
        }
    }
    let sc_us_cm = if m_p > 0.0 && m_n > 0.0 && (eq_dw_p + eq_dw_n) > 0.0 {
        let z_plus = eq_p / m_p;
        let z_min = eq_n / m_n;
        let t1 = (eq_dw_p / m_p) / (eq_dw_p / m_p + eq_dw_n / m_n);
        let q = 1.0 / ((t1 / z_plus + (1.0 - t1) / z_min) * (z_min + z_plus));
        let sqrt_q = q.sqrt();
        let ec2_6pi = (ELEMENTARY_CHARGE * ELEMENTARY_CHARGE) / (6.0 * PI);
        let b1 = ec2_6pi / (2.0 * VACUUM_PERMITTIVITY * wp.eps_r * BOLTZMANN * temperature_k) * q
            / (1.0 + sqrt_q)
            * wp.dh_b
            * 1e10
            * z_plus
            * z_min;
        let b2 = ec2_6pi * AVOGADRO / wp.viscos_0_mpa_s * wp.dh_b * 1e17;
        let mu_min = 3.0 * m_n * (z_min - 1.0) + m_n;
        let mu_plus = 3.0 * m_p * (z_plus - 1.0) + m_p;
        let ll_sc = 0.5e3 * (eq_p + eq_n) / sol_vol_l_per_kgw / sol_vol_l_per_kgw;
        let a_frac = 2.0 / (eq_p + eq_n);

        let mut sc = 0.0;
        for (i, s) in sp.iter().enumerate() {
            let Some(dw) = dws[i] else {
                continue;
            };
            let Some(dw_arr) = s.dw else {
                continue;
            };
            let l_z = f64::from(s.charge.abs());
            let a_p = dw_arr[2];
            let a2_p = dw_arr[3];
            let av_p = dw_arr[4];
            let a3_p = dw_arr[5];
            if a3_p != 0.0 && a3_p > -5.01 && a3_p < 4.99 {
                let a = if a_p != 0.0 { a_p } else { 1.6 };
                let a2 = if a2_p != 0.0 { a2_p } else { 4.73 };
                let a3 = mu.powf(a3_p);
                let av = if av_p != 0.0 {
                    (wp.viscos_0_mpa_s / viscosity_mpa_s).powf(av_p)
                } else {
                    1.0
                };
                let ka = wp.dh_b * a2 * sqrt_mu / (1.0 + a3);
                let ff = av * (-a * wp.dh_a * l_z * sqrt_mu / (1.0 + ka)).exp();
                sc += m[i] * l_z * l_z * (dw * ff) * 1e3 * dw_sc;
            } else {
                let mut a = if a_p != 0.0 { a_p } else { 3.5 };
                let mut a2 = a2_p;
                let av = av_p;
                if s.charge < 0 {
                    let shift = 0.126 * l_z * (z_plus - 1.0);
                    a -= shift;
                    a2 += shift;
                }
                let dw_eq = dw * dw_sc * l_z;
                let t_vm = if a2 == 0.0 {
                    1.0
                } else if i == IH {
                    (1.0 + mu).powf(a2)
                } else {
                    let v0 = calc_vm(s, temperature_k, pressure_pa, 0.0, &wp);
                    let raw = 1.0 + (vm_tc[i] - v0);
                    let powered = if raw > 0.0 { raw.powf(a2) } else { 1.0 };
                    powered.max(1.0)
                };
                let ka = if a3_p == 0.0 || a3_p >= 5.0 {
                    wp.dh_b * a * t_vm * sqrt_mu
                } else {
                    wp.dh_b * a * mu.powf(a2)
                }
                .max(-0.9);
                let mut lam = (dw_eq - b2 * l_z * sqrt_mu / (1.0 + ka))
                    * (1.0 - b1 * sqrt_mu / ((1.0 + ka) * (1.0 + ka)));
                if av != 0.0 {
                    lam *= (wp.viscos_0_mpa_s / viscosity_mpa_s).powf(av);
                }
                let denom = if s.charge > 0 {
                    mu_plus / (eq_p * a_frac)
                } else {
                    mu_min / (eq_n * a_frac)
                };
                sc += lam * (m[i] * l_z * l_z / denom) * ll_sc;
            }
        }
        sc
    } else {
        0.0
    };

    let sum_molality: f64 = m.iter().sum();
    let water_activity = (1.0 - 0.018_015 * sum_molality).clamp(0.5, 1.0);
    let h_act = m[IH] * g[IH];
    let oh_act = m[IOH] * g[IOH];
    let ph = -h_act.max(1e-16).log10();

    let mut warnings = Vec::new();
    if cu_tot > val.divalent_viscosity_warn_molality
        || zn_tot > val.divalent_viscosity_warn_molality
    {
        warnings.push(
            "phreeqc: Cu2+ and Zn2+ lack Jones-Dole viscosity terms above 0.5 mol/kgw".into(),
        );
    }

    Ok(ConductivityReport {
        temperature_k,
        pressure_pa,
        water_kg: comp.water_kg,
        ionic_strength: mu,
        ph,
        water_activity,
        density_kg_per_m3: density_g_cm3 * 1e3,
        volume_m3: sol_vol_l_per_kgw * 1e-3 * comp.water_kg,
        viscosity_mpa_s,
        kappa_s_per_m: (sc_us_cm * 1e-4).max(1e-9),
        h_plus_activity: h_act,
        oh_minus_activity: oh_act,
        cu_2plus_activity: m[ICU] * g[ICU],
        zn_2plus_activity: m[IZN] * g[IZN],
        cu_total_molality: cu_tot,
        zn_total_molality: zn_tot,
        h_free_molality: m[IH],
        warnings,
    })
}
