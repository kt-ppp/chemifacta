//! HP1f-2b: liquid-vapour equilibrium and enthalpy/entropy of coke-oven gas
//! mixtures (`H2, N2, Ar, O2, CO, CH4, C2H4, C2H6`) via Peng-Robinson.
//!
//! Binary interaction coefficients: `kij(N2, O2) = -0.0029` (calibrated in
//! HP1f-2a); `H2-N2`, `H2-CH4`, `H2-CO` and all other pairs are `0.0`
//! [provisional: no public-domain primary VLE datasets were found for the
//! hydrogen binaries]. Ideal-gas enthalpies and entropies come from
//! [`super::thermo`] above 200 K and from holding `Cp(200 K)` constant below
//! it [simplification].

#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use std::sync::OnceLock;

use super::{
    ATM_PA, GAS_CONSTANT, Gas, Gases, HpError, Refusal, STANDARD_PA,
    air_eos::{Phase, cubic_roots, ideal_hs},
    coke_oven_params::coke_oven_params,
    data_error,
    eos::critical,
    refused,
};

/// Cryogenic components of the coke-oven gas separation.
pub const COMPONENTS: [Gas; 8] = [
    Gas::Hydrogen,
    Gas::Nitrogen,
    Gas::Argon,
    Gas::Oxygen,
    Gas::CarbonMonoxide,
    Gas::Methane,
    Gas::Ethylene,
    Gas::Ethane,
];

pub const N: usize = COMPONENTS.len();
pub const H2: usize = 0;
pub const N2: usize = 1;
pub const AR: usize = 2;
pub const O2: usize = 3;
pub const CO: usize = 4;
pub const CH4: usize = 5;
pub const C2H4: usize = 6;
pub const C2H6: usize = 7;

/// Amounts or mole fractions in the order of [`COMPONENTS`].
pub type Mix = [f64; N];

pub fn total(m: &Mix) -> f64 {
    m.iter().sum()
}

pub fn fractions(m: &Mix) -> Mix {
    let t = total(m);
    if t > 0.0 {
        let mut out = [0.0; N];
        for i in 0..N {
            out[i] = m[i] / t;
        }
        out
    } else {
        [0.0; N]
    }
}

pub fn scaled(m: &Mix, k: f64) -> Mix {
    let mut out = [0.0; N];
    for i in 0..N {
        out[i] = m[i] * k;
    }
    out
}

pub fn plus(a: &Mix, b: &Mix) -> Mix {
    let mut out = [0.0; N];
    for i in 0..N {
        out[i] = a[i] + b[i];
    }
    out
}

pub fn from_gases(g: &Gases) -> Mix {
    let mut m = [0.0; N];
    for (i, gas) in COMPONENTS.iter().enumerate() {
        m[i] = g.get(*gas);
    }
    m
}

pub fn to_gases(m: &Mix) -> Gases {
    let mut g = Gases::default();
    for (i, gas) in COMPONENTS.iter().enumerate() {
        *g.get_mut(*gas) = m[i];
    }
    g
}

#[derive(Debug, Clone)]
pub struct Eos {
    tc: [f64; N],
    pc: [f64; N],
    acentric: [f64; N],
    kappa: [f64; N],
    kij: [[f64; N]; N],
}

impl Eos {
    pub fn load() -> Result<Self, HpError> {
        let c = critical()?;
        let eq = &coke_oven_params()?.equilibrium;
        let mut tc = [0.0; N];
        let mut pc = [0.0; N];
        let mut acentric = [0.0; N];
        let mut kappa = [0.0; N];
        for (i, g) in COMPONENTS.iter().enumerate() {
            let k = c
                .get(g)
                .ok_or_else(|| data_error("critical constants of coke-oven gas"))?;
            tc[i] = k.temperature_k;
            pc[i] = k.pressure_pa;
            acentric[i] = k.acentric;
            kappa[i] = 0.374_64 + 1.542_26 * k.acentric - 0.269_92 * k.acentric * k.acentric;
        }
        let mut kij = [[0.0; N]; N];
        let mut set_kij = |i: usize, j: usize, v: f64| {
            kij[i][j] = v;
            kij[j][i] = v;
        };
        set_kij(N2, O2, eq.kij_nitrogen_oxygen);
        set_kij(H2, N2, eq.kij_hydrogen_nitrogen);
        set_kij(H2, CH4, eq.kij_hydrogen_methane);
        set_kij(H2, CO, eq.kij_hydrogen_carbon_monoxide);
        Ok(Self {
            tc,
            pc,
            acentric,
            kappa,
            kij,
        })
    }

    fn pure(&self, t: f64) -> ([f64; N], [f64; N], [f64; N]) {
        let mut a = [0.0; N];
        let mut da = [0.0; N];
        let mut b = [0.0; N];
        let r = GAS_CONSTANT;
        for i in 0..N {
            let a_c = 0.457_24 * r * r * self.tc[i] * self.tc[i] / self.pc[i];
            let root = 1.0 + self.kappa[i] * (1.0 - (t / self.tc[i]).sqrt());
            a[i] = a_c * root * root;
            da[i] = a_c * 2.0 * root * (-self.kappa[i] / (2.0 * (t * self.tc[i]).sqrt()));
            b[i] = 0.077_80 * r * self.tc[i] / self.pc[i];
        }
        (a, da, b)
    }

    pub fn phase(&self, x: &Mix, t: f64, p: f64, phase: Phase) -> Result<PhaseState<N>, HpError> {
        let (a, da, b) = self.pure(t);
        let mut a_mix = 0.0;
        let mut da_mix = 0.0;
        let mut b_mix = 0.0;
        let mut cross = [0.0; N];
        for i in 0..N {
            b_mix += x[i] * b[i];
            for j in 0..N {
                let aij = (a[i] * a[j]).sqrt() * (1.0 - self.kij[i][j]);
                a_mix += x[i] * x[j] * aij;
                da_mix += x[i]
                    * x[j]
                    * (1.0 - self.kij[i][j])
                    * 0.5
                    * (a[i] * a[j]).sqrt()
                    * (da[i] / a[i] + da[j] / a[j]);
                cross[i] += x[j] * aij;
            }
        }
        let rt = GAS_CONSTANT * t;
        let big_a = a_mix * p / (rt * rt);
        let big_b = b_mix * p / rt;
        let roots = cubic_roots(
            -(1.0 - big_b),
            big_a - 3.0 * big_b * big_b - 2.0 * big_b,
            -(big_a * big_b - big_b * big_b - big_b.powi(3)),
        );
        let valid: Vec<f64> = roots.into_iter().filter(|z| *z > big_b).collect();
        let z = match phase {
            Phase::Liquid => valid.first().copied(),
            Phase::Vapour => valid.last().copied(),
        }
        .ok_or_else(|| refused(Refusal::NotConverged))?;
        let root2 = std::f64::consts::SQRT_2;
        let log = ((z + (1.0 + root2) * big_b) / (z + (1.0 - root2) * big_b)).ln();
        let mut ln_phi = [0.0; N];
        for i in 0..N {
            ln_phi[i] = b[i] / b_mix * (z - 1.0)
                - (z - big_b).ln()
                - big_a / (2.0 * root2 * big_b) * (2.0 * cross[i] / a_mix - b[i] / b_mix) * log;
        }
        Ok(PhaseState {
            z,
            ln_phi,
            h_departure: rt * (z - 1.0) + (t * da_mix - a_mix) / (2.0 * root2 * b_mix) * log,
            s_departure: GAS_CONSTANT * (z - big_b).ln() + da_mix / (2.0 * root2 * b_mix) * log,
        })
    }

    pub fn enthalpy(&self, x: &Mix, t: f64, p: f64, phase: Phase) -> Result<f64, HpError> {
        let state = self.phase(x, t, p, phase)?;
        let mut h = state.h_departure;
        for i in 0..N {
            if x[i] > 0.0 {
                h += x[i] * ideal_hs(COMPONENTS[i], t)?.0;
            }
        }
        Ok(h)
    }

    pub fn entropy(&self, x: &Mix, t: f64, p: f64, phase: Phase) -> Result<f64, HpError> {
        let state = self.phase(x, t, p, phase)?;
        let mut s = state.s_departure - GAS_CONSTANT * (p / STANDARD_PA).ln();
        for i in 0..N {
            if x[i] > 0.0 {
                s += x[i] * (ideal_hs(COMPONENTS[i], t)?.1 - GAS_CONSTANT * x[i].ln());
            }
        }
        Ok(s)
    }

    fn wilson(&self, t: f64, p: f64) -> Mix {
        let mut k = [0.0; N];
        for i in 0..N {
            k[i] =
                self.pc[i] / p * (5.373 * (1.0 + self.acentric[i]) * (1.0 - self.tc[i] / t)).exp();
        }
        k
    }
}

/// Phase-state outputs of [`Eos::phase`], generic in component count.
/// Note: kept local here while [`super::air_eos::PhaseState`] stays 3-component.
#[derive(Debug, Clone, Copy)]
pub struct PhaseState<const M: usize> {
    pub z: f64,
    pub ln_phi: [f64; M],
    pub h_departure: f64,
    pub s_departure: f64,
}

pub fn model() -> Result<&'static Eos, HpError> {
    static EOS: OnceLock<Result<Eos, HpError>> = OnceLock::new();
    EOS.get_or_init(Eos::load).as_ref().map_err(Clone::clone)
}

pub fn check_range(t: f64, p: f64) -> Result<(), HpError> {
    let r = &coke_oven_params()?.equilibrium;
    if !(t.is_finite() && p.is_finite() && t >= r.minimum_temperature_k && p > 0.0) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !(p >= r.minimum_pressure_pa * (1.0 - 1e-9) && p <= r.maximum_pressure_pa * (1.0 + 1e-9)) {
        return Err(refused(Refusal::PressureRange));
    }
    Ok(())
}

pub fn k_values(eos: &Eos, x: &Mix, y: &Mix, t: f64, p: f64) -> Result<Mix, HpError> {
    let l = eos.phase(x, t, p, Phase::Liquid)?;
    let v = eos.phase(y, t, p, Phase::Vapour)?;
    let mut k = [0.0; N];
    for i in 0..N {
        k[i] = (l.ln_phi[i] - v.ln_phi[i]).exp();
    }
    Ok(k)
}

/// Two-phase flash of overall composition `z` at `t`, K, and `p`, Pa.
/// Returns `vapour_fraction` in `[0, 1]` (0 when subcooled liquid, 1 when
/// superheated vapour) with equilibrium phase mole fractions `x` and `y`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flash {
    pub vapour_fraction: f64,
    pub x: Mix,
    pub y: Mix,
}

pub fn flash(eos: &Eos, z: &Mix, t: f64, p: f64) -> Result<Flash, HpError> {
    check_range(t, p)?;
    let z = fractions(z);
    if total(&z) <= 0.0 {
        return Err(refused(Refusal::NoGas));
    }
    let mut k = eos.wilson(t, p);
    let mut prev_beta = f64::NAN;
    let mut single_streak = 0usize;
    let mut x = z;
    let mut y = z;
    for iter in 0..400 {
        let rr = |b: f64| -> f64 {
            (0..N)
                .filter(|&i| z[i] > 0.0)
                .map(|i| z[i] * (k[i] - 1.0) / (1.0 + b * (k[i] - 1.0)))
                .sum()
        };
        let (beta, mut nx, mut ny) = if rr(0.0) <= 0.0 {
            let mut ny = [0.0; N];
            for i in 0..N {
                ny[i] = k[i] * z[i];
            }
            (0.0, z, fractions(&ny))
        } else if rr(1.0) >= 0.0 {
            let mut nx = [0.0; N];
            for i in 0..N {
                nx[i] = if k[i] > 0.0 { z[i] / k[i] } else { 0.0 };
            }
            (1.0, fractions(&nx), z)
        } else {
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if rr(mid) > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let b = 0.5 * (lo + hi);
            let mut nx = [0.0; N];
            let mut ny = [0.0; N];
            for i in 0..N {
                if z[i] > 0.0 {
                    nx[i] = z[i] / (1.0 + b * (k[i] - 1.0));
                    ny[i] = k[i] * nx[i];
                }
            }
            (b, fractions(&nx), fractions(&ny))
        };
        for i in 0..N {
            if z[i] == 0.0 {
                nx[i] = 0.0;
                ny[i] = 0.0;
            }
        }
        let nk = k_values(eos, &nx, &ny, t, p)?;
        let moved = (0..N)
            .filter(|&i| z[i] > 1e-12)
            .map(|i| {
                let ki = k[i].max(1e-30);
                let nki = nk[i].clamp(1e-30, 1e30);
                (nki / ki - 1.0).abs()
            })
            .fold(0.0_f64, f64::max);
        x = nx;
        y = ny;
        if (beta == 0.0 || beta == 1.0) && beta == prev_beta {
            single_streak += 1;
        } else {
            single_streak = 0;
        }
        // If the mixture stays solidly single-phase even when the incipient
        // trace drop crosses a cubic-root boundary, return that single phase.
        if single_streak >= 40
            && ((beta == 1.0 && rr(1.0) > 0.05) || (beta == 0.0 && rr(0.0) < -0.05))
        {
            return Ok(Flash {
                vapour_fraction: beta,
                x: if beta == 0.0 { z } else { x },
                y: if beta == 1.0 { z } else { y },
            });
        }
        if moved < 1e-9 && (beta - prev_beta).abs() < 1e-10 {
            // Collapse trivial single-root solutions where liquid and vapour
            // picked the same compressibility root (ignoring pure-component
            // vapour/liquid branches where `x == y` but `z_l != z_v`).
            let diff = (0..N).map(|i| (x[i] - y[i]).abs()).fold(0.0, f64::max);
            if diff < 1e-7 {
                let z_l = eos.phase(&z, t, p, Phase::Liquid)?.z;
                let z_v = eos.phase(&z, t, p, Phase::Vapour)?.z;
                if (z_l - z_v).abs() < 1e-5 {
                    let beta_single = if z_l > 0.4 { 1.0 } else { 0.0 };
                    return Ok(Flash {
                        vapour_fraction: beta_single,
                        x: z,
                        y: z,
                    });
                }
            }
            return Ok(Flash {
                vapour_fraction: beta,
                x,
                y,
            });
        }
        prev_beta = beta;
        if iter > 60 {
            for i in 0..N {
                k[i] = (k[i].max(1e-30) * nk[i].clamp(1e-30, 1e30)).sqrt();
            }
        } else {
            for i in 0..N {
                k[i] = nk[i].clamp(1e-30, 1e30);
            }
        }
    }
    let _ = (x, y);
    Err(refused(Refusal::NotConverged))
}

/// Molar enthalpy of a mixture `z` (mole fractions) at `t` and `p` after
/// flashing into equilibrium phases, J/mol.
pub fn mixture_enthalpy(eos: &Eos, z: &Mix, t: f64, p: f64) -> Result<f64, HpError> {
    let f = flash(eos, z, t, p)?;
    if f.vapour_fraction <= 0.0 {
        eos.enthalpy(&f.x, t, p, Phase::Liquid)
    } else if f.vapour_fraction >= 1.0 {
        eos.enthalpy(&f.y, t, p, Phase::Vapour)
    } else {
        let hl = eos.enthalpy(&f.x, t, p, Phase::Liquid)?;
        let hv = eos.enthalpy(&f.y, t, p, Phase::Vapour)?;
        Ok((1.0 - f.vapour_fraction) * hl + f.vapour_fraction * hv)
    }
}

/// Normal boiling temperature of `x` at `p`, K, by bisection on `flash`.
pub fn bubble_temperature(eos: &Eos, x: &Mix, p: f64) -> Result<f64, HpError> {
    let x = fractions(x);
    let r = &coke_oven_params()?.equilibrium;
    let mut lo = r.minimum_temperature_k;
    let mut hi = 240.0_f64.min(r.maximum_temperature_k);
    if flash(eos, &x, hi, p)?.vapour_fraction <= 0.0 {
        return Err(refused(Refusal::TemperatureRange));
    }
    for _ in 0..70 {
        let mid = 0.5 * (lo + hi);
        if flash(eos, &x, mid, p)?.vapour_fraction > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
        if hi - lo < 1e-8 {
            break;
        }
    }
    Ok(0.5 * (lo + hi))
}

/// Pure liquid nitrogen molar enthalpy at 1 atm (saturated liquid at its
/// normal boiling point), J/mol.
pub fn liquid_nitrogen_enthalpy(eos: &Eos) -> Result<(f64, f64), HpError> {
    let mut n2 = [0.0; N];
    n2[N2] = 1.0;
    let t_b = bubble_temperature(eos, &n2, ATM_PA)?;
    let h = eos.enthalpy(&n2, t_b, ATM_PA, Phase::Liquid)?;
    Ok((t_b, h))
}
