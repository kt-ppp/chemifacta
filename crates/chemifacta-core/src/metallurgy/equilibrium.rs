//! Constrained chemical equilibrium of the [`Species`] set at fixed T and P:
//! an ideal gas phase plus pure condensed phases (activity 1), solved by the
//! RAND Gibbs-energy minimisation with an active set for condensed phases.
//! The species set is exactly the one spanned by
//! [`super::thermo::reaction_set`]: no other product can appear. This is the
//! equilibrium *upper bound* of a test, not a kinetic prediction.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    Error,
    thermo::{R, STANDARD_PA, Species, Thermochemistry},
};

/// Element amounts below this (mol) are treated as absent.
const ELEMENT_FLOOR: f64 = 1e-14;
const MAX_ITERATIONS: usize = 400;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Equilibrium {
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub amounts_mol: BTreeMap<Species, f64>,
    /// Element chemical potentials divided by RT (Lagrange multipliers).
    pub element_potentials: BTreeMap<String, f64>,
    pub iterations: usize,
    /// At least one species property was interpolated or estimated.
    pub estimated_data: bool,
}

impl Equilibrium {
    pub fn amount(&self, s: Species) -> f64 {
        self.amounts_mol.get(&s).copied().unwrap_or(0.0)
    }
    pub fn gas_mol(&self) -> f64 {
        self.amounts_mol
            .iter()
            .filter(|(s, _)| s.is_gas())
            .map(|(_, n)| n)
            .sum()
    }
    pub fn mole_fraction(&self, s: Species) -> f64 {
        let n = self.gas_mol();
        if n > 0.0 { self.amount(s) / n } else { 0.0 }
    }
}

pub fn element_totals(amounts: &BTreeMap<Species, f64>) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for (s, n) in amounts {
        for (e, a) in s.composition() {
            *out.entry((*e).to_owned()).or_insert(0.0) += a * n;
        }
    }
    out
}

/// Equilibrium of a closed charge (initial amounts) at `kelvin` and `pressure_pa`.
pub fn equilibrate(
    thermo: &Thermochemistry,
    initial: &BTreeMap<Species, f64>,
    kelvin: f64,
    pressure_pa: f64,
) -> Result<Equilibrium, Error> {
    equilibrate_excluding(thermo, initial, kelvin, pressure_pa, &[])
}

/// As [`equilibrate`], with some species kept out of the solution (they must
/// not be present in `initial`).
pub fn equilibrate_excluding(
    thermo: &Thermochemistry,
    initial: &BTreeMap<Species, f64>,
    kelvin: f64,
    pressure_pa: f64,
    excluded: &[Species],
) -> Result<Equilibrium, Error> {
    if excluded
        .iter()
        .any(|s| initial.get(s).copied().unwrap_or(0.0) > 0.0)
    {
        return Err(Error::Input("an excluded species is in the charge"));
    }
    if !(kelvin.is_finite() && kelvin > 0.0) || !(pressure_pa.is_finite() && pressure_pa > 0.0) {
        return Err(Error::Input("temperature and pressure must be positive"));
    }
    if initial.values().any(|n| !super::nonnegative(*n)) {
        return Err(Error::Input("amounts must be finite and nonnegative"));
    }
    let totals = element_totals(initial);
    let elements: Vec<String> = totals
        .iter()
        .filter(|(_, b)| **b > ELEMENT_FLOOR)
        .map(|(e, _)| e.clone())
        .collect();
    if elements.is_empty() {
        return Err(Error::Input("empty charge"));
    }
    let b: Vec<f64> = elements.iter().map(|e| totals[e]).collect();
    let scale = b.iter().sum::<f64>();
    let species: Vec<Species> = Species::EQUILIBRIUM
        .into_iter()
        .filter(|s| !excluded.contains(s))
        .filter(|s| {
            s.composition()
                .iter()
                .all(|(e, _)| elements.iter().any(|x| x == e))
        })
        .collect();
    let a = |s: Species, e: usize| s.atoms(&elements[e]);
    let mut estimated = false;
    let mut c = BTreeMap::new();
    for s in &species {
        let p = thermo.at(*s, kelvin)?;
        estimated |= p.estimated;
        let mut value = p.gibbs_j_per_mol(kelvin) / (R * kelvin);
        if s.is_gas() {
            value += (pressure_pa / STANDARD_PA).ln();
        }
        c.insert(*s, value);
    }
    let gases: Vec<Species> = species.iter().copied().filter(|s| s.is_gas()).collect();
    let condensed: Vec<Species> = species.iter().copied().filter(|s| !s.is_gas()).collect();
    // Interior-point stage: finds which condensed phases exist without
    // following a path that empties an element out of the gas.
    let start = interior_point(&species, &c, &elements, &b, initial)?;
    let mut n: BTreeMap<Species, f64> = start.clone();
    let mut active: Vec<Species> = condensed
        .iter()
        .copied()
        .filter(|s| start[s] > 1e-9 * scale)
        .collect();
    for k in &condensed {
        if !active.contains(k) {
            n.insert(*k, 0.0);
        }
    }
    let mut potentials = vec![0.0; elements.len()];
    let mut last_added: Option<Species> = None;
    for iteration in 0..MAX_ITERATIONS {
        let total_gas: f64 = gases.iter().map(|g| n[g]).sum();
        let phi: BTreeMap<Species, f64> = gases
            .iter()
            .map(|g| (*g, c[g] + (n[g] / total_gas).ln()))
            .collect();
        let ne = elements.len();
        let has_gas = !gases.is_empty();
        let dim = ne + usize::from(has_gas) + active.len();
        let mut m = vec![vec![0.0; dim]; dim];
        let mut rhs = vec![0.0; dim];
        for e in 0..ne {
            let mut present = 0.0;
            for g in &gases {
                let ag = a(*g, e);
                if ag == 0.0 {
                    continue;
                }
                for (f, row) in m[e].iter_mut().enumerate().take(ne) {
                    *row += ag * a(*g, f) * n[g];
                }
                if has_gas {
                    m[e][ne] += ag * n[g];
                }
                rhs[e] += ag * n[g] * phi[g];
                present += ag * n[g];
            }
            for (i, k) in active.iter().enumerate() {
                m[e][ne + usize::from(has_gas) + i] = a(*k, e);
            }
            for s in &condensed {
                present += a(*s, e) * n[s];
            }
            rhs[e] += b[e] - present;
        }
        if has_gas {
            for (e, cell) in m[ne].iter_mut().enumerate().take(ne) {
                *cell = gases.iter().map(|g| a(*g, e) * n[g]).sum();
            }
            rhs[ne] = gases.iter().map(|g| n[g] * phi[g]).sum();
        }
        for (i, k) in active.iter().enumerate() {
            let row = ne + usize::from(has_gas) + i;
            for (e, cell) in m[row].iter_mut().enumerate().take(ne) {
                *cell = a(*k, e);
            }
            rhs[row] = c[k];
        }
        let deficit = |potentials: &[f64], active: &[Species]| {
            condensed
                .iter()
                .filter(|k| !active.contains(k))
                .map(|k| {
                    let mut d = c[k];
                    for (e, pi) in potentials.iter().enumerate() {
                        d -= a(*k, e) * pi;
                    }
                    (*k, d)
                })
                .min_by(|x, y| x.1.total_cmp(&y.1))
        };
        let x = match solve(m.clone(), rhs.clone()) {
            Some(x) => x,
            None => {
                // Too many condensed phases for the phase rule: drop the
                // smallest older one. A degenerate gas (e.g. nearly pure CO
                // with no solid buffer) leaves the oxygen potential
                // undetermined: add the most stable absent phase. Otherwise
                // regularise the gas block.
                if active.len() > 1 {
                    // Never drop the phase that was just added: an
                    // over-determined set means an older phase must go.
                    let (i, _) = active
                        .iter()
                        .enumerate()
                        .filter(|(_, k)| Some(**k) != last_added)
                        .min_by(|x, y| n[x.1].total_cmp(&n[y.1]))
                        .expect("nonempty");
                    let k = active.remove(i);
                    n.insert(k, 0.0);
                    continue;
                }
                if let Some((k, d)) = deficit(&potentials, &active)
                    && d < -1e-9
                {
                    active.push(k);
                    n.insert(k, 0.0);
                    last_added = Some(k);
                    continue;
                }
                let mut m = m;
                let ridge = 1e-10 * m.iter().flatten().fold(0.0_f64, |acc, v| acc.max(v.abs()));
                for (e, row) in m.iter_mut().enumerate().take(ne) {
                    row[e] += ridge;
                }
                solve(m, rhs).ok_or(Error::Solve("singular equilibrium system"))?
            }
        };
        potentials.copy_from_slice(&x[..ne]);
        let u = if has_gas { x[ne] } else { 0.0 };
        let mut bracket = BTreeMap::new();
        for g in &gases {
            let mut s = u - phi[g];
            for (e, pi) in potentials.iter().enumerate() {
                s += a(*g, e) * pi;
            }
            bracket.insert(*g, s);
        }
        let dk: Vec<f64> = (0..active.len())
            .map(|i| x[ne + usize::from(has_gas) + i])
            .collect();
        // Step length: major gas species and condensed phases stay positive.
        let mut lambda: f64 = 1.0;
        for g in &gases {
            let rel = bracket[g];
            if rel < 0.0 && n[g] / total_gas > 1e-6 {
                lambda = lambda.min(-0.95 / rel);
            }
        }
        let mut remove = None;
        for (i, k) in active.iter().enumerate() {
            if dk[i] < 0.0 {
                let limit = -n[k] / dk[i];
                if limit < lambda {
                    lambda = limit;
                    remove = Some(*k);
                }
            }
        }
        for g in &gases {
            let rel = bracket[g];
            let linear = n[g] * (1.0 + lambda * rel);
            let next = if linear > 0.0 && rel.abs() < 1.0 {
                linear
            } else {
                n[g] * (lambda * rel).clamp(-50.0, 50.0).exp()
            };
            n.insert(*g, next.max(1e-300));
        }
        for (i, k) in active.iter().enumerate() {
            n.insert(*k, (n[k] + lambda * dk[i]).max(0.0));
        }
        if let Some(k) = remove {
            n.insert(k, 0.0);
            active.retain(|x| *x != k);
            continue;
        }
        let gas_change = bracket.values().fold(0.0_f64, |m, v| m.max(v.abs()));
        let condensed_change = active
            .iter()
            .enumerate()
            .fold(0.0_f64, |m, (i, _)| m.max(dk[i].abs() / scale));
        let residual = (0..ne)
            .map(|e| {
                let mut s = -b[e];
                for sp in &species {
                    s += a(*sp, e) * n[sp];
                }
                s.abs() / scale
            })
            .fold(0.0_f64, f64::max);
        if lambda == 1.0 && gas_change < 1e-11 && condensed_change < 1e-13 && residual < 1e-13 {
            // Converged for this phase set: add the most stable absent phase.
            let candidate = deficit(&potentials, &active);
            match candidate {
                Some((k, d)) if d < -1e-9 => {
                    active.push(k);
                    n.insert(k, 0.0);
                    last_added = Some(k);
                }
                _ => {
                    let amounts = n
                        .iter()
                        .map(|(s, v)| (*s, if *v < scale * 1e-30 { 0.0 } else { *v }))
                        .collect();
                    return Ok(Equilibrium {
                        temperature_k: kelvin,
                        pressure_pa,
                        amounts_mol: amounts,
                        element_potentials: elements.iter().cloned().zip(potentials).collect(),
                        iterations: iteration + 1,
                        estimated_data: estimated,
                    });
                }
            }
        }
    }
    Err(Error::Solve("equilibrium did not converge"))
}

/// Primal barrier method on all species (condensed phases kept positive by a
/// logarithmic barrier that is driven to zero; the gas has its own mixing
/// term). Returns amounts near the equilibrium with the right phase set.
fn interior_point(
    species: &[Species],
    c: &BTreeMap<Species, f64>,
    elements: &[String],
    b: &[f64],
    initial: &BTreeMap<Species, f64>,
) -> Result<BTreeMap<Species, f64>, Error> {
    let ns = species.len();
    let ne = elements.len();
    let scale: f64 = b.iter().sum();
    let a: Vec<Vec<f64>> = species
        .iter()
        .map(|s| elements.iter().map(|e| s.atoms(e)).collect())
        .collect();
    let gas: Vec<bool> = species.iter().map(|s| s.is_gas()).collect();
    let seed = scale * 1e-3 / ns as f64;
    let mut x: Vec<f64> = species
        .iter()
        .map(|s| initial.get(s).copied().unwrap_or(0.0) + seed)
        .collect();
    let objective = |x: &[f64], mu: f64| -> f64 {
        let total: f64 = (0..ns).filter(|i| gas[*i]).map(|i| x[i]).sum();
        (0..ns)
            .map(|i| {
                if gas[i] {
                    x[i] * (c[&species[i]] + (x[i] / total).ln())
                } else {
                    x[i] * c[&species[i]] - mu * x[i].ln()
                }
            })
            .sum()
    };
    let residual = |x: &[f64]| -> Vec<f64> {
        (0..ne)
            .map(|e| b[e] - (0..ns).map(|i| a[i][e] * x[i]).sum::<f64>())
            .collect()
    };
    let mut mu = scale * 1e-1;
    while mu > scale * 1e-16 {
        for _ in 0..200 {
            let total: f64 = (0..ns).filter(|i| gas[*i]).map(|i| x[i]).sum();
            let dim = ns + ne;
            let mut m = vec![vec![0.0; dim]; dim];
            let mut rhs = vec![0.0; dim];
            for i in 0..ns {
                // Variables are scaled by x: dx_i = x_i * d_i.
                if gas[i] {
                    rhs[i] = -x[i] * (c[&species[i]] + (x[i] / total).ln());
                    for j in 0..ns {
                        if gas[j] {
                            m[i][j] = -x[i] * x[j] / total;
                        }
                    }
                    m[i][i] += x[i];
                } else {
                    rhs[i] = -(x[i] * c[&species[i]] - mu);
                    m[i][i] = mu;
                }
                for e in 0..ne {
                    m[i][ns + e] = x[i] * a[i][e];
                    m[ns + e][i] = x[i] * a[i][e];
                }
            }
            let r = residual(&x);
            rhs[ns..ns + ne].copy_from_slice(&r);
            let d = solve(m, rhs).ok_or(Error::Solve("singular barrier system"))?;
            let mut alpha: f64 = 1.0;
            for di in d.iter().take(ns) {
                if *di < 0.0 {
                    alpha = alpha.min(-0.99 / di);
                }
            }
            let feasible = r.iter().map(|v| v.abs()).sum::<f64>() < 1e-12 * scale;
            let step =
                |alpha: f64| -> Vec<f64> { (0..ns).map(|i| x[i] * (1.0 + alpha * d[i])).collect() };
            let mut next = step(alpha);
            if feasible {
                let f0 = objective(&x, mu);
                while objective(&next, mu) > f0 + 1e-14 * f0.abs() && alpha > 1e-10 {
                    alpha *= 0.5;
                    next = step(alpha);
                }
            }
            let change = d.iter().take(ns).fold(0.0_f64, |m, v| m.max(v.abs()));
            x = next;
            if change * alpha < 1e-9 && feasible {
                break;
            }
        }
        mu *= 0.1;
    }
    Ok(species.iter().copied().zip(x).collect())
}

/// Gaussian elimination with partial pivoting; None if singular.
fn solve(mut m: Vec<Vec<f64>>, mut rhs: Vec<f64>) -> Option<Vec<f64>> {
    let n = rhs.len();
    // Row equilibration: rows of trace species or absent phases are small
    // but not singular.
    for (row, r) in m.iter_mut().zip(rhs.iter_mut()) {
        let big = row.iter().fold(0.0_f64, |acc, v| acc.max(v.abs()));
        if big == 0.0 || !big.is_finite() {
            return None;
        }
        row.iter_mut().for_each(|v| *v /= big);
        *r /= big;
    }
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| m[i][col].abs().total_cmp(&m[j][col].abs()))?;
        if m[pivot][col].abs() <= 1e-14 {
            return None;
        }
        m.swap(col, pivot);
        rhs.swap(col, pivot);
        let (top, bottom) = m.split_at_mut(col + 1);
        let pivot_row = &top[col];
        for (offset, row) in bottom.iter_mut().enumerate() {
            let f = row[col] / pivot_row[col];
            if f == 0.0 {
                continue;
            }
            for (cell, p) in row.iter_mut().zip(pivot_row).skip(col) {
                *cell -= f * p;
            }
            rhs[col + 1 + offset] -= f * rhs[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let mut s = rhs[row];
        for k in row + 1..n {
            s -= m[row][k] * x[k];
        }
        x[row] = s / m[row][row];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Dense linear solve shared by the metallurgy solvers.
pub(crate) fn solve_dense(m: Vec<Vec<f64>>, rhs: Vec<f64>) -> Option<Vec<f64>> {
    solve(m, rhs)
}
