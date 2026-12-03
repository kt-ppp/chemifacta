//! HP1f-2a: the liquid-vapour equilibrium of nitrogen, oxygen and argon and
//! the enthalpy and entropy of both phases (docs/process/HP1f-2.md).
//!
//! Peng-Robinson (D.-Y. Peng and D.B. Robinson, Ind. Eng. Chem. Fundam. 15,
//! 59, 1976) with the ledger's critical constants (the same as the vapour
//! equation of state of [`super::eos`]). One interaction coefficient, for
//! nitrogen with oxygen, is fitted to two isotherms of ICT vol. III p.352;
//! the argon pairs are 0. The other isotherms of the table and the argon
//! tables are only checks. Ideal-gas enthalpies and entropies come from
//! [`super::thermo`] above 200 K and, below it, from the heat capacity at
//! 200 K held constant [simplification: the diatomic gases' rotation is fully
//! excited, and argon's heat capacity is constant].
//!
//! Outside a model range (see `data/hp/hp1f2.toml`) the step is refused.

// Fixed-size three-component arrays are indexed by component; `!(a > b)` is
// deliberate (a NaN fails the check).
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use std::sync::OnceLock;

use super::{
    GAS_CONSTANT, Gas, HpError, Refusal,
    air_params::air_params,
    data_error,
    eos::critical,
    refused,
    thermo::{MINIMUM_K, thermo},
};

/// Nitrogen, oxygen, argon.
pub const COMPONENTS: [Gas; 3] = [Gas::Nitrogen, Gas::Oxygen, Gas::Argon];
/// Amounts or mole fractions in the order of [`COMPONENTS`].
pub type Mix = [f64; 3];

/// Standard pressure of the ideal-gas entropies, Pa.
const STANDARD_PA: f64 = 100_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Liquid,
    Vapour,
}

pub fn total(m: &Mix) -> f64 {
    m.iter().sum()
}

/// Mole fractions of amounts (all 0 when empty).
pub fn fractions(m: &Mix) -> Mix {
    let t = total(m);
    if t > 0.0 {
        [m[0] / t, m[1] / t, m[2] / t]
    } else {
        [0.0; 3]
    }
}

pub fn scaled(m: &Mix, k: f64) -> Mix {
    [m[0] * k, m[1] * k, m[2] * k]
}

pub fn plus(a: &Mix, b: &Mix) -> Mix {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Ideal-gas molar enthalpy (J/mol, zero for the elements at 298.15 K) and
/// entropy at 1 bar (J/(mol K)).
pub fn ideal_hs(gas: Gas, t: f64) -> Result<(f64, f64), HpError> {
    let th = thermo()?;
    if t >= MINIMUM_K {
        let p = th.ideal(gas, t)?;
        return Ok((p.h, p.s));
    }
    if !(t.is_finite() && t > 0.0) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let p = th.ideal(gas, MINIMUM_K)?;
    Ok((
        p.h + p.cp * (t - MINIMUM_K),
        p.s + p.cp * (t / MINIMUM_K).ln(),
    ))
}

/// Ideal-gas molar heat capacity, J/(mol K).
pub fn ideal_cp(gas: Gas, t: f64) -> Result<f64, HpError> {
    Ok(thermo()?.ideal(gas, t.max(MINIMUM_K))?.cp)
}

#[derive(Debug, Clone, Copy)]
pub struct PhaseState {
    pub z: f64,
    pub ln_phi: Mix,
    /// H - H(ideal gas, same T) per mol, J/mol.
    pub h_departure: f64,
    /// S - S(ideal gas, same T and P) per mol, J/(mol K).
    pub s_departure: f64,
}

#[derive(Debug, Clone)]
pub struct Eos {
    tc: [f64; 3],
    pc: [f64; 3],
    kappa: [f64; 3],
    kij: [[f64; 3]; 3],
}

impl Eos {
    pub fn with_interaction(kij_nitrogen_oxygen: f64) -> Result<Self, HpError> {
        let c = critical()?;
        let mut tc = [0.0; 3];
        let mut pc = [0.0; 3];
        let mut kappa = [0.0; 3];
        for (i, g) in COMPONENTS.iter().enumerate() {
            let k = c
                .get(g)
                .ok_or_else(|| data_error("critical constants of air"))?;
            tc[i] = k.temperature_k;
            pc[i] = k.pressure_pa;
            kappa[i] = 0.374_64 + 1.542_26 * k.acentric - 0.269_92 * k.acentric * k.acentric;
        }
        let mut kij = [[0.0; 3]; 3];
        kij[0][1] = kij_nitrogen_oxygen;
        kij[1][0] = kij_nitrogen_oxygen;
        Ok(Self { tc, pc, kappa, kij })
    }

    pub fn critical_temperature(&self, i: usize) -> f64 {
        self.tc[i]
    }

    /// a_i, da_i/dT, b_i of the pure components.
    fn pure(&self, t: f64) -> ([f64; 3], [f64; 3], [f64; 3]) {
        let mut a = [0.0; 3];
        let mut da = [0.0; 3];
        let mut b = [0.0; 3];
        let r = GAS_CONSTANT;
        for i in 0..3 {
            let a_c = 0.457_24 * r * r * self.tc[i] * self.tc[i] / self.pc[i];
            let root = 1.0 + self.kappa[i] * (1.0 - (t / self.tc[i]).sqrt());
            a[i] = a_c * root * root;
            da[i] = a_c * 2.0 * root * (-self.kappa[i] / (2.0 * (t * self.tc[i]).sqrt()));
            b[i] = 0.077_80 * r * self.tc[i] / self.pc[i];
        }
        (a, da, b)
    }

    /// The state of one phase of composition `x` (mole fractions).
    pub fn phase(&self, x: &Mix, t: f64, p: f64, phase: Phase) -> Result<PhaseState, HpError> {
        let (a, da, b) = self.pure(t);
        let mut a_mix = 0.0;
        let mut da_mix = 0.0;
        let mut b_mix = 0.0;
        let mut cross = [0.0; 3];
        for i in 0..3 {
            b_mix += x[i] * b[i];
            for j in 0..3 {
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
        let mut ln_phi = [0.0; 3];
        for i in 0..3 {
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

    /// Molar enthalpy of a phase, J/mol.
    pub fn enthalpy(&self, x: &Mix, t: f64, p: f64, phase: Phase) -> Result<f64, HpError> {
        let state = self.phase(x, t, p, phase)?;
        let mut h = state.h_departure;
        for i in 0..3 {
            if x[i] > 0.0 {
                h += x[i] * ideal_hs(COMPONENTS[i], t)?.0;
            }
        }
        Ok(h)
    }

    /// Molar entropy of a phase, J/(mol K).
    pub fn entropy(&self, x: &Mix, t: f64, p: f64, phase: Phase) -> Result<f64, HpError> {
        let state = self.phase(x, t, p, phase)?;
        let mut s = state.s_departure - GAS_CONSTANT * (p / STANDARD_PA).ln();
        for i in 0..3 {
            if x[i] > 0.0 {
                s += x[i] * (ideal_hs(COMPONENTS[i], t)?.1 - GAS_CONSTANT * x[i].ln());
            }
        }
        Ok(s)
    }

    /// Wilson's estimate of the K values (starting values only).
    fn wilson(&self, t: f64, p: f64) -> Mix {
        let omega = |i: usize| (self.kappa[i] - 0.374_64 + 0.0) / 1.542_26;
        let mut k = [0.0; 3];
        for (i, ki) in k.iter_mut().enumerate() {
            *ki = self.pc[i] / p * (5.373 * (1.0 + omega(i)) * (1.0 - self.tc[i] / t)).exp();
        }
        k
    }
}

/// Real roots of z^3 + c2 z^2 + c1 z + c0 in rising order.
pub(crate) fn cubic_roots(c2: f64, c1: f64, c0: f64) -> Vec<f64> {
    let p = c1 - c2 * c2 / 3.0;
    let q = 2.0 * c2 * c2 * c2 / 27.0 - c2 * c1 / 3.0 + c0;
    let d = (q / 2.0).powi(2) + (p / 3.0).powi(3);
    let mut roots = if d > 1e-18 {
        let s = d.sqrt();
        vec![(-q / 2.0 + s).cbrt() + (-q / 2.0 - s).cbrt() - c2 / 3.0]
    } else {
        let r = (-p / 3.0).max(0.0).sqrt();
        if r == 0.0 {
            vec![-c2 / 3.0]
        } else {
            let phi = (-q / (2.0 * r * r * r)).clamp(-1.0, 1.0).acos();
            (0..3)
                .map(|k| {
                    2.0 * r * ((phi + 2.0 * std::f64::consts::PI * f64::from(k)) / 3.0).cos()
                        - c2 / 3.0
                })
                .collect()
        }
    };
    for z in roots.iter_mut() {
        for _ in 0..4 {
            let f = ((*z + c2) * *z + c1) * *z + c0;
            let df = (3.0 * *z + 2.0 * c2) * *z + c1;
            if df.abs() < 1e-14 {
                break;
            }
            *z -= f / df;
        }
    }
    roots.sort_by(f64::total_cmp);
    roots.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    roots
}

/// Two phases in equilibrium.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Equilibrium {
    pub t: f64,
    pub p: f64,
    pub x: Mix,
    pub y: Mix,
    /// K = phi_liquid / phi_vapour of each component.
    pub k: Mix,
}

/// The interaction coefficient of the model (`data/hp/hp1f2.toml`).
pub fn model() -> Result<&'static Eos, HpError> {
    static EOS: OnceLock<Result<Eos, HpError>> = OnceLock::new();
    EOS.get_or_init(|| Eos::with_interaction(air_params()?.equilibrium.kij_nitrogen_oxygen))
        .as_ref()
        .map_err(Clone::clone)
}

fn check_range(eos: &Eos, t: f64, p: f64) -> Result<(), HpError> {
    let r = &air_params()?.equilibrium;
    if !(t.is_finite() && p.is_finite() && t >= r.minimum_temperature_k && p > 0.0) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if t > r.maximum_nitrogen_reduced_temperature * eos.tc[0] {
        return Err(refused(Refusal::TemperatureRange));
    }
    if p > r.maximum_pressure_pa * (1.0 + 1e-9) {
        return Err(refused(Refusal::PressureRange));
    }
    Ok(())
}

fn ratio(eos: &Eos, x: &Mix, y: &Mix, t: f64, p: f64) -> Result<Mix, HpError> {
    let l = eos.phase(x, t, p, Phase::Liquid)?;
    let v = eos.phase(y, t, p, Phase::Vapour)?;
    let mut k = [0.0; 3];
    for i in 0..3 {
        k[i] = (l.ln_phi[i] - v.ln_phi[i]).exp();
    }
    Ok(k)
}

/// The pressure at which the liquid `x` boils at `t`, and its vapour.
pub fn bubble_pressure(eos: &Eos, x: &Mix, t: f64) -> Result<Equilibrium, HpError> {
    check_range(eos, t, 101_325.0)?;
    let x = fractions(x);
    let w = eos.wilson(t, 101_325.0);
    // Wilson's K is proportional to 1/p.
    let mut p = (0..3).map(|i| x[i] * w[i]).sum::<f64>() * 101_325.0;
    let mut y = x;
    for _ in 0..200 {
        let k = ratio(eos, &x, &y, t, p)?;
        let s: f64 = (0..3).map(|i| k[i] * x[i]).sum();
        let mut ny = [0.0; 3];
        for i in 0..3 {
            ny[i] = k[i] * x[i] / s;
        }
        let moved = (0..3).map(|i| (ny[i] - y[i]).abs()).fold(0.0, f64::max);
        y = ny;
        p *= s;
        if !(p.is_finite() && p > 0.0) {
            return Err(refused(Refusal::NotConverged));
        }
        if (s - 1.0).abs() < 1e-11 && moved < 1e-11 {
            let k = ratio(eos, &x, &y, t, p)?;
            return Ok(Equilibrium { t, p, x, y, k });
        }
    }
    Err(refused(Refusal::NotConverged))
}

/// The temperature at which the liquid `x` boils at `p`, and its vapour.
pub fn bubble_temperature(eos: &Eos, x: &Mix, p: f64) -> Result<Equilibrium, HpError> {
    let x = fractions(x);
    // Start from Wilson's K, then secant steps in ln p against 1/T.
    let mut t0 = 80.0;
    for _ in 0..60 {
        let w = eos.wilson(t0, p);
        let s: f64 = (0..3).map(|i| w[i] * x[i]).sum();
        t0 *= 1.0 - 0.05 * s.ln().clamp(-1.0, 1.0);
        if (s - 1.0).abs() < 1e-3 {
            break;
        }
    }
    let f = |t: f64| -> Result<f64, HpError> { Ok((bubble_pressure(eos, &x, t)?.p / p).ln()) };
    secant_in_inverse_t(f, t0)
        .and_then(|t| bubble_pressure(eos, &x, t))
        .map(|mut e| {
            e.p = p;
            e
        })
}

/// Root of `f(T) = 0` for `f` rising with T, by secant steps in 1/T.
fn secant_in_inverse_t(
    f: impl Fn(f64) -> Result<f64, HpError>,
    start: f64,
) -> Result<f64, HpError> {
    let mut t1 = start;
    let mut f1 = f(t1)?;
    let mut t2 = start * 1.01;
    let mut f2 = f(t2)?;
    for _ in 0..60 {
        if f2.abs() < 1e-12 {
            return Ok(t2);
        }
        let (u1, u2) = (1.0 / t1, 1.0 / t2);
        if (f2 - f1).abs() < 1e-300 {
            break;
        }
        let u3 = u2 - f2 * (u2 - u1) / (f2 - f1);
        let t3 = (1.0 / u3).clamp(0.5 * t2, 1.5 * t2);
        t1 = t2;
        f1 = f2;
        t2 = t3;
        f2 = f(t2)?;
        if (t2 - t1).abs() < 1e-10 {
            return Ok(t2);
        }
    }
    if f2.abs() < 1e-9 {
        Ok(t2)
    } else {
        Err(refused(Refusal::NotConverged))
    }
}

/// The temperature at which the vapour `y` starts to condense at `p`.
pub fn dew_temperature(eos: &Eos, y: &Mix, p: f64) -> Result<Equilibrium, HpError> {
    let y = fractions(y);
    let f = |t: f64| -> Result<f64, HpError> { Ok((dew_pressure(eos, &y, t)?.p / p).ln()) };
    let mut t0 = 82.0;
    for _ in 0..60 {
        let w = eos.wilson(t0, p);
        let s: f64 = (0..3).map(|i| y[i] / w[i]).sum();
        t0 *= 1.0 + 0.05 * s.ln().clamp(-1.0, 1.0);
        if (s - 1.0).abs() < 1e-3 {
            break;
        }
    }
    secant_in_inverse_t(f, t0)
        .and_then(|t| dew_pressure(eos, &y, t))
        .map(|mut e| {
            e.p = p;
            e
        })
}

/// The pressure at which the vapour `y` starts to condense at `t`.
pub fn dew_pressure(eos: &Eos, y: &Mix, t: f64) -> Result<Equilibrium, HpError> {
    check_range(eos, t, 101_325.0)?;
    let y = fractions(y);
    let w = eos.wilson(t, 101_325.0);
    let mut p = 101_325.0 / (0..3).map(|i| y[i] / w[i]).sum::<f64>();
    let mut x = y;
    for _ in 0..200 {
        let k = ratio(eos, &x, &y, t, p)?;
        let s: f64 = (0..3).map(|i| y[i] / k[i]).sum();
        let mut nx = [0.0; 3];
        for i in 0..3 {
            nx[i] = y[i] / k[i] / s;
        }
        let moved = (0..3).map(|i| (nx[i] - x[i]).abs()).fold(0.0, f64::max);
        x = nx;
        p /= s;
        if !(p.is_finite() && p > 0.0) {
            return Err(refused(Refusal::NotConverged));
        }
        if (s - 1.0).abs() < 1e-11 && moved < 1e-11 {
            let k = ratio(eos, &x, &y, t, p)?;
            return Ok(Equilibrium { t, p, x, y, k });
        }
    }
    Err(refused(Refusal::NotConverged))
}

/// The two phases of an overall composition `z` at `t` and `p`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flash {
    /// Vapour fraction of the overall amount (0 at the bubble point, 1 at
    /// the dew point; below 0 subcooled liquid, above 1 superheated gas).
    pub vapour_fraction: f64,
    pub x: Mix,
    pub y: Mix,
}

/// Flash at a temperature and pressure. A feed outside the two-phase range
/// returns a vapour fraction below 0 or above 1 with the feed's composition
/// in both phases.
pub fn flash(eos: &Eos, z: &Mix, t: f64, p: f64) -> Result<Flash, HpError> {
    check_range(eos, t, p)?;
    let z = fractions(z);
    let bubble = bubble_pressure(eos, &z, t)?;
    if p >= bubble.p * (1.0 - 1e-12) {
        return Ok(Flash {
            vapour_fraction: -((p / bubble.p) - 1.0).max(0.0) - f64::EPSILON,
            x: z,
            y: bubble.y,
        });
    }
    let dew = dew_pressure(eos, &z, t)?;
    if p <= dew.p * (1.0 + 1e-12) {
        return Ok(Flash {
            vapour_fraction: 1.0 + (dew.p / p - 1.0).max(0.0) + f64::EPSILON,
            x: dew.x,
            y: z,
        });
    }
    let mut k = ratio(eos, &bubble.x, &z, t, p).unwrap_or(bubble.k);
    let mut x = bubble.x;
    let mut y = z;
    let mut beta = 0.5;
    for _ in 0..300 {
        beta = rachford_rice(&z, &k);
        let mut nx = [0.0; 3];
        let mut ny = [0.0; 3];
        for i in 0..3 {
            nx[i] = z[i] / (1.0 + beta * (k[i] - 1.0));
            ny[i] = k[i] * nx[i];
        }
        let sx: f64 = nx.iter().sum();
        let sy: f64 = ny.iter().sum();
        for i in 0..3 {
            nx[i] /= sx;
            ny[i] /= sy;
        }
        let nk = ratio(eos, &nx, &ny, t, p)?;
        let moved = (0..3)
            .map(|i| (nk[i] / k[i] - 1.0).abs())
            .fold(0.0, f64::max);
        x = nx;
        y = ny;
        k = nk;
        if moved < 1e-12 {
            return Ok(Flash {
                vapour_fraction: beta,
                x,
                y,
            });
        }
    }
    let _ = (x, y, beta);
    Err(refused(Refusal::NotConverged))
}

/// The vapour fraction for K values at a composition (bisection).
fn rachford_rice(z: &Mix, k: &Mix) -> f64 {
    let f = |b: f64| -> f64 {
        (0..3)
            .map(|i| z[i] * (k[i] - 1.0) / (1.0 + b * (k[i] - 1.0)))
            .sum()
    };
    let kmax = k.iter().cloned().fold(0.0, f64::max);
    let kmin = k.iter().cloned().fold(f64::INFINITY, f64::min);
    let mut lo = 1.0 / (1.0 - kmax) + 1e-12;
    let mut hi = 1.0 / (1.0 - kmin) - 1e-12;
    if kmax <= 1.0 {
        return 0.0;
    }
    if kmin >= 1.0 {
        return 1.0;
    }
    lo = lo.max(0.0);
    hi = hi.min(1.0);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// The temperature at which `z` at `p` has the given vapour fraction in
/// (0, 1), with the two phases there.
pub fn temperature_at_vapour_fraction(
    eos: &Eos,
    z: &Mix,
    p: f64,
    vapour_fraction: f64,
) -> Result<(f64, Flash), HpError> {
    let z = fractions(z);
    if !(vapour_fraction > 0.0 && vapour_fraction < 1.0) {
        return Err(refused(Refusal::Input));
    }
    let mut lo = bubble_temperature(eos, &z, p)?.t;
    let mut hi = dew_temperature(eos, &z, p)?.t;
    let mut mid = 0.5 * (lo + hi);
    let mut last = flash(eos, &z, mid, p)?;
    for _ in 0..80 {
        mid = 0.5 * (lo + hi);
        last = flash(eos, &z, mid, p)?;
        if last.vapour_fraction > vapour_fraction {
            hi = mid;
        } else {
            lo = mid;
        }
        if hi - lo < 1e-9 {
            break;
        }
    }
    last.vapour_fraction = vapour_fraction;
    Ok((mid, last))
}

/// The phases of the stream `z` (mole fractions) at `p` and the molar
/// enthalpy `h` (J/mol) it has, as after a valve: the temperature and the
/// flash. Below the bubble point's enthalpy the stream is all liquid (the
/// vapour fraction 0), above the dew point's all vapour (1).
pub fn flash_at_enthalpy(eos: &Eos, z: &Mix, p: f64, h: f64) -> Result<(f64, Flash), HpError> {
    let z = fractions(z);
    let bubble = bubble_temperature(eos, &z, p)?;
    let dew = dew_temperature(eos, &z, p)?;
    let h_bubble = eos.enthalpy(&z, bubble.t, p, Phase::Liquid)?;
    let h_dew = eos.enthalpy(&z, dew.t, p, Phase::Vapour)?;
    if h <= h_bubble {
        return Ok((
            bubble.t,
            Flash {
                vapour_fraction: 0.0,
                x: z,
                y: bubble.y,
            },
        ));
    }
    if h >= h_dew {
        return Ok((
            dew.t,
            Flash {
                vapour_fraction: 1.0,
                x: dew.x,
                y: z,
            },
        ));
    }
    let total_h = |t: f64| -> Result<(f64, Flash), HpError> {
        let f = flash(eos, &z, t, p)?;
        let beta = f.vapour_fraction.clamp(0.0, 1.0);
        let hl = eos.enthalpy(&f.x, t, p, Phase::Liquid)?;
        let hv = eos.enthalpy(&f.y, t, p, Phase::Vapour)?;
        Ok(((1.0 - beta) * hl + beta * hv, f))
    };
    let (mut lo, mut hi) = (bubble.t, dew.t);
    let mut best = (0.5 * (lo + hi), total_h(0.5 * (lo + hi))?.1);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        let (hm, f) = total_h(mid)?;
        best = (mid, f);
        if hm > h {
            hi = mid;
        } else {
            lo = mid;
        }
        if hi - lo < 1e-9 {
            break;
        }
    }
    Ok(best)
}
