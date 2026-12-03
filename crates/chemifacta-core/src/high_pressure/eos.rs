//! Peng-Robinson (D.-Y. Peng and D.B. Robinson, Ind. Eng. Chem. Fundam.
//! 15, 59, 1976) for the vapour: fugacity coefficients and the enthalpy and
//! entropy departures. All interaction parameters are zero, nothing is
//! fitted. Critical constants are ledger values (ICT vol. III for H2, N2,
//! Ar, O2 and, since HP1f, CO and CH4; NBS Circular 279 for NH3); each
//! acentric factor follows from its definition, -log10(p_sat / p_c) - 1 at
//! 0.7 T_c, with the vapour pressure of the same publication (NH3: NBS
//! Circular 142). Water and carbon dioxide are left out of the equation of
//! state and taken as ideal.

use std::{collections::BTreeMap, sync::OnceLock};

use crate::ledger::Ledger;

use super::{
    ATM_PA, GAS_CONSTANT, Gas, Gases, HpError, Refusal, STANDARD_PA, data_error, params::params,
    positive, refused, separation::saturation, thermo::property, thermo::thermo,
};

/// Offset of the Celsius scale of ICT vol. III (T = t + 273.1).
const ICT_ZERO_K: f64 = 273.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Critical {
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub acentric: f64,
}

fn load_critical() -> Result<BTreeMap<Gas, Critical>, HpError> {
    let ledger = Ledger::builtin().map_err(data_error)?;
    let read = |id: &str| property(&ledger, id).map(<[f64]>::to_vec);
    let mut out = BTreeMap::new();
    for (gas, slug) in [
        (Gas::Hydrogen, "hydrogen"),
        (Gas::Nitrogen, "nitrogen"),
        (Gas::Argon, "argon"),
        (Gas::Oxygen, "oxygen"),
    ] {
        let point = read(&format!("ict3.{slug}.critical_point"))?;
        let (tc_c, pc_atm) = (point[0], point[1]);
        let t = 0.7 * (tc_c + ICT_ZERO_K);
        let p_atm = match gas {
            Gas::Hydrogen => {
                let c = read("ict3.hydrogen.vapour_pressure")?;
                let sum: f64 = c
                    .iter()
                    .enumerate()
                    .map(|(i, c)| c * t.powi(i as i32))
                    .sum();
                10f64.powf(sum / t)
            }
            Gas::Oxygen => {
                // ln p linear in 1/T between the printed rows.
                let rows = read("ict3.oxygen.vapour_pressure")?;
                let rows: Vec<(f64, f64)> = rows
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|r| (r[0] + ICT_ZERO_K, r[1]))
                    .collect();
                let pair = rows
                    .windows(2)
                    .find(|w| t <= w[0].0 && t >= w[1].0)
                    .ok_or_else(|| data_error("O2 vapour pressure rows"))?;
                let ((t0, p0), (t1, p1)) = (pair[0], pair[1]);
                let u = (1.0 / t - 1.0 / t0) / (1.0 / t1 - 1.0 / t0);
                (p0.ln() + u * (p1.ln() - p0.ln())).exp()
            }
            _ => {
                let c = read(&format!("ict3.{slug}.vapour_pressure"))?;
                10f64.powf(c[0] + c[1] / t + c[2] / (t * t) + c[3] / (t * t * t))
            }
        };
        out.insert(
            gas,
            Critical {
                temperature_k: tc_c + 273.15,
                pressure_pa: pc_atm * ATM_PA,
                acentric: -(p_atm / pc_atm).log10() - 1.0,
            },
        );
    }
    // HP1f: CO and CH4, and HP1f-2b: C2H4, C2H6 and H2S from printed
    // saturation rows (ln p linear in 1/T).
    for (gas, prefix, slug) in [
        (Gas::CarbonMonoxide, "coalgas", "carbon_monoxide"),
        (Gas::Methane, "coalgas", "methane"),
        (Gas::Ethylene, "cokeoven", "ethylene"),
        (Gas::Ethane, "cokeoven", "ethane"),
        (Gas::HydrogenSulfide, "cokeoven", "hydrogen_sulfide"),
    ] {
        let point = read(&format!("{prefix}.ict3.{slug}.critical_point"))?;
        let (tc_c, pc_atm) = (point[0], point[1]);
        let rows = read(&format!("{prefix}.ict3.{slug}.vapour_pressure"))?;
        let p_atm = saturation_between_rows(&rows, 0.7 * (tc_c + ICT_ZERO_K))?;
        out.insert(
            gas,
            Critical {
                temperature_k: tc_c + 273.15,
                pressure_pa: pc_atm * ATM_PA,
                acentric: -(p_atm / pc_atm).log10() - 1.0,
            },
        );
    }
    let point = read("nbs279.ammonia.critical_point")?;
    let tc = point[0] + 273.15;
    let pc = point[1] * ATM_PA;
    let psat = saturation(0.7 * tc)?.pressure_pa;
    out.insert(
        Gas::Ammonia,
        Critical {
            temperature_k: tc,
            pressure_pa: pc,
            acentric: -(psat / pc).log10() - 1.0,
        },
    );
    Ok(out)
}

/// Vapour pressure, atm, at `t`, K, from rows of (t C, p atm) in rising
/// order of t, ln p linear in 1/T.
fn saturation_between_rows(rows: &[f64], t: f64) -> Result<f64, HpError> {
    let rows: Vec<(f64, f64)> = rows
        .as_chunks::<2>()
        .0
        .iter()
        .map(|r| (r[0] + ICT_ZERO_K, r[1]))
        .collect();
    let pair = rows
        .windows(2)
        .find(|w| t >= w[0].0 && t <= w[1].0)
        .ok_or_else(|| data_error("vapour pressure rows"))?;
    let ((t0, p0), (t1, p1)) = (pair[0], pair[1]);
    let u = (1.0 / t - 1.0 / t0) / (1.0 / t1 - 1.0 / t0);
    Ok((p0.ln() + u * (p1.ln() - p0.ln())).exp())
}

/// Critical constants of the gases in the equation of state.
pub fn critical() -> Result<&'static BTreeMap<Gas, Critical>, HpError> {
    static C: OnceLock<Result<BTreeMap<Gas, Critical>, HpError>> = OnceLock::new();
    C.get_or_init(load_critical).as_ref().map_err(Clone::clone)
}

/// Real-gas state of a mixture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EosState {
    pub compressibility: f64,
    /// ln of each fugacity coefficient (0 outside the equation of state).
    ln_phi: [f64; Gas::ALL.len()],
    /// H - H(ideal) per mol of the whole gas, J/mol.
    pub enthalpy_departure: f64,
    /// S - S(ideal, same T and P) per mol of the whole gas, J/(mol K).
    pub entropy_departure: f64,
}

fn index(g: Gas) -> usize {
    Gas::ALL.iter().position(|x| *x == g).unwrap_or(0)
}

impl EosState {
    pub fn ln_phi(&self, g: Gas) -> f64 {
        self.ln_phi[index(g)]
    }

    pub fn phi(&self, g: Gas) -> f64 {
        self.ln_phi(g).exp()
    }

    fn ideal() -> Self {
        Self {
            compressibility: 1.0,
            ln_phi: [0.0; Gas::ALL.len()],
            enthalpy_departure: 0.0,
            entropy_departure: 0.0,
        }
    }
}

/// Largest real root of z^3 + c2 z^2 + c1 z + c0, polished by Newton steps.
fn largest_root(c2: f64, c1: f64, c0: f64) -> f64 {
    let p = c1 - c2 * c2 / 3.0;
    let q = 2.0 * c2 * c2 * c2 / 27.0 - c2 * c1 / 3.0 + c0;
    let d = (q / 2.0).powi(2) + (p / 3.0).powi(3);
    let mut z = if d > 0.0 {
        let s = d.sqrt();
        (-q / 2.0 + s).cbrt() + (-q / 2.0 - s).cbrt() - c2 / 3.0
    } else {
        let r = (-p / 3.0).max(0.0).sqrt();
        if r == 0.0 {
            -c2 / 3.0
        } else {
            let phi = (-q / (2.0 * r * r * r)).clamp(-1.0, 1.0).acos();
            2.0 * r * (phi / 3.0).cos() - c2 / 3.0
        }
    };
    for _ in 0..3 {
        let f = ((z + c2) * z + c1) * z + c0;
        let df = (3.0 * z + 2.0 * c2) * z + c1;
        if df.abs() < 1e-12 {
            break;
        }
        z -= f / df;
    }
    z
}

/// Vapour state of the gas at `t`, K, and `pressure`, Pa.
pub fn state(gas: &Gases, t: f64, pressure: f64) -> Result<EosState, HpError> {
    let p = &params()?.eos;
    if !(t.is_finite() && t > 0.0) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !(pressure.is_finite() && pressure > 0.0 && pressure <= p.maximum_pressure_pa * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::PressureRange));
    }
    let total = gas.total();
    if !positive(total) {
        return Err(refused(Refusal::NoGas));
    }
    let constants = critical()?;
    let ideal_share = (gas.water + gas.carbon_dioxide) / total;
    if pressure > p.ideal_below_pa && ideal_share > p.maximum_ideal_species_fraction {
        return Err(refused(Refusal::CompositionRange));
    }
    // (gas, y within the equation of state, a, da/dT, b)
    let mut list: [(Gas, f64, f64, f64, f64); Gas::ALL.len()] =
        [(Gas::Hydrogen, 0.0, 0.0, 0.0, 0.0); Gas::ALL.len()];
    let mut n = 0;
    let mut share = 0.0;
    for (g, c) in constants {
        let x = gas.get(*g);
        if x <= 0.0 {
            continue;
        }
        let r = GAS_CONSTANT;
        let kappa = 0.374_64 + 1.542_26 * c.acentric - 0.269_92 * c.acentric * c.acentric;
        let a_c = 0.457_24 * r * r * c.temperature_k * c.temperature_k / c.pressure_pa;
        let root = 1.0 + kappa * (1.0 - (t / c.temperature_k).sqrt());
        let a = a_c * root * root;
        let da = a_c * 2.0 * root * (-kappa / (2.0 * (t * c.temperature_k).sqrt()));
        let b = 0.077_80 * r * c.temperature_k / c.pressure_pa;
        list[n] = (*g, x, a, da, b);
        n += 1;
        share += x;
    }
    if n == 0 {
        return Ok(EosState::ideal());
    }
    let list = &mut list[..n];
    for item in list.iter_mut() {
        item.1 /= share;
    }
    let share = share / total;
    let mut a_mix = 0.0;
    let mut da_mix = 0.0;
    let mut b_mix = 0.0;
    for (_, yi, ai, dai, bi) in list.iter() {
        b_mix += yi * bi;
        for (_, yj, aj, daj, _) in list.iter() {
            let aij = (ai * aj).sqrt();
            a_mix += yi * yj * aij;
            da_mix += yi * yj * aij * 0.5 * (dai / ai + daj / aj);
        }
    }
    let rt = GAS_CONSTANT * t;
    let big_a = a_mix * pressure / (rt * rt);
    let big_b = b_mix * pressure / rt;
    let z = largest_root(
        -(1.0 - big_b),
        big_a - 3.0 * big_b * big_b - 2.0 * big_b,
        -(big_a * big_b - big_b * big_b - big_b.powi(3)),
    );
    if !(z.is_finite() && z > big_b) {
        return Err(HpError::Data("Peng-Robinson vapour root".into()));
    }
    let root2 = std::f64::consts::SQRT_2;
    let log = ((z + (1.0 + root2) * big_b) / (z + (1.0 - root2) * big_b)).ln();
    let mut ln_phi = [0.0; Gas::ALL.len()];
    for (g, _, ai, _, bi) in list.iter() {
        let cross: f64 = list
            .iter()
            .map(|(_, yj, aj, _, _)| yj * (ai * aj).sqrt())
            .sum();
        ln_phi[index(*g)] = bi / b_mix * (z - 1.0)
            - (z - big_b).ln()
            - big_a / (2.0 * root2 * big_b) * (2.0 * cross / a_mix - bi / b_mix) * log;
    }
    let h = rt * (z - 1.0) + (t * da_mix - a_mix) / (2.0 * root2 * b_mix) * log;
    let s = GAS_CONSTANT * (z - big_b).ln() + da_mix / (2.0 * root2 * b_mix) * log;
    Ok(EosState {
        compressibility: z,
        ln_phi,
        enthalpy_departure: share * h,
        entropy_departure: share * s,
    })
}

/// Real-gas enthalpy of the amounts (including heats of formation), J.
pub fn enthalpy(gas: &Gases, t: f64, pressure: f64) -> Result<f64, HpError> {
    let total = gas.total();
    if total <= 0.0 {
        return Ok(0.0);
    }
    let thermo = thermo()?;
    let mut h = total * state(gas, t, pressure)?.enthalpy_departure;
    for (g, n) in gas.iter() {
        if n > 0.0 {
            h += n * thermo.ideal(g, t)?.h;
        }
    }
    Ok(h)
}

/// Real-gas entropy of the amounts, J/K.
pub fn entropy(gas: &Gases, t: f64, pressure: f64) -> Result<f64, HpError> {
    let total = gas.total();
    if total <= 0.0 {
        return Ok(0.0);
    }
    let thermo = thermo()?;
    let mut s = total * state(gas, t, pressure)?.entropy_departure;
    for (g, n) in gas.iter() {
        if n > 0.0 {
            s += n
                * (thermo.ideal(g, t)?.s
                    - GAS_CONSTANT * (n / total * pressure / STANDARD_PA).ln());
        }
    }
    Ok(s)
}

/// Solves `f(T) = target` for an increasing `f` between `low` and `high`.
pub(crate) fn solve_temperature(
    target: f64,
    low: f64,
    high: f64,
    f: impl Fn(f64) -> Result<f64, HpError>,
) -> Result<f64, HpError> {
    let (f_low, f_high) = (f(low)?, f(high)?);
    if target < f_low - 1e-6 * target.abs().max(1.0)
        || target > f_high + 1e-6 * target.abs().max(1.0)
    {
        return Err(refused(Refusal::TemperatureRange));
    }
    // Secant steps kept inside the bracket (Illinois).
    let (mut a, mut b) = (low, high);
    let (mut fa, mut fb) = (f_low - target, f_high - target);
    for _ in 0..80 {
        if (b - a).abs() < 1e-9 || fa.abs() < 1e-9 {
            break;
        }
        let mut m = (a * fb - b * fa) / (fb - fa);
        if !(m > a && m < b) {
            m = 0.5 * (a + b);
        }
        let fm = f(m)? - target;
        if fm.abs() < 1e-9 {
            return Ok(m);
        }
        if (fm < 0.0) == (fa < 0.0) {
            a = m;
            fa = fm;
            fb *= 0.5;
        } else {
            b = m;
            fb = fm;
            fa *= 0.5;
        }
    }
    Ok(if fa.abs() < fb.abs() { a } else { b })
}
