//! Element allocation of a carbonization test (MET1b-2a 2.3, decision 1).
//!
//! The products are unknown nonnegative amounts: definite species (mol),
//! measured compositions (kg of a material whose element mass fractions are
//! fixed, e.g. one measured tar) and free elements (mol of one element in a
//! product whose composition is solved). One product is the *remainder*: it
//! takes, element by element, what the input leaves after every other
//! product (the char of a regression branch, the unrecovered loss of a test
//! table). Its elements are unknowns too, so they cannot go negative.
//!
//! Observations are linear in the amounts and carry an uncertainty (a
//! standard error or a reporting allowance): the solution minimizes the sum
//! of squared normalized residuals subject to nonnegativity
//! (Lawson-Hanson NNLS) with the element balance as heavily weighted rows.
//! The remainder is then recomputed exactly from the balance, so elements
//! are conserved to rounding. Every normalized residual is reported; the
//! caller refuses a result whose residuals exceed its tolerance.
//! Deterministic: fixed column and row order, no randomness.

use std::collections::BTreeMap;

use super::Error;

/// Elements allocated by the balance (ash and other unresolved materials
/// are carried separately by the callers).
pub const ELEMENTS: [&str; 5] = ["C", "H", "N", "O", "S"];
/// Weights of the element-balance rows relative to unit-variance
/// observations, tried in turn until the remainder stays nonnegative within
/// `REPAIRABLE` (the remainder is recomputed exactly afterwards).
const BALANCE_WEIGHTS: [f64; 3] = [1e5, 1e7, 1e9];
/// Largest remainder deficit (relative to the largest input amount) removed
/// by lowering a contributing product.
const REPAIRABLE: f64 = 1e-4;

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub label: String,
    /// mol of each element (ELEMENTS order) per unit of the column.
    pub elements: [f64; 5],
    /// kg per unit of the column.
    pub mass_kg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    pub label: String,
    /// (column index, coefficient); remainder element e is column
    /// `columns.len() + e`.
    pub terms: Vec<(usize, f64)>,
    pub target: f64,
    pub sigma: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub columns: Vec<Column>,
    /// Input element amounts, mol (ELEMENTS order).
    pub input: [f64; 5],
    pub observations: Vec<Observation>,
    /// Weak pulls of single columns towards zero: (column, weight per unit).
    pub priors: Vec<(usize, f64)>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Residual {
    pub label: String,
    pub target: f64,
    pub model: f64,
    pub sigma: f64,
}

impl Residual {
    pub fn normalized(&self) -> f64 {
        (self.model - self.target) / self.sigma
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    pub amounts: Vec<f64>,
    /// Remainder element amounts, mol (ELEMENTS order), exact balance.
    pub remainder: [f64; 5],
    pub residuals: Vec<Residual>,
}

impl Problem {
    pub fn remainder_column(&self, element: usize) -> usize {
        self.columns.len() + element
    }

    fn remainder_of(&self, x: &[f64]) -> [f64; 5] {
        let mut remainder = self.input;
        for (j, c) in self.columns.iter().enumerate() {
            for (r, e) in remainder.iter_mut().zip(c.elements) {
                *r -= e * x[j];
            }
        }
        remainder
    }

    fn rows(&self, n: usize, scale: f64, weight: f64) -> Result<(Vec<Vec<f64>>, Vec<f64>), Error> {
        let mut rows: Vec<Vec<f64>> = Vec::new();
        let mut rhs = Vec::new();
        for (e, total) in self.input.iter().enumerate() {
            let mut row = vec![0.0; n];
            for (j, c) in self.columns.iter().enumerate() {
                row[j] = c.elements[e] / scale * weight;
            }
            row[self.columns.len() + e] = weight / scale;
            rows.push(row);
            rhs.push(total / scale * weight);
        }
        for o in &self.observations {
            if !(o.sigma.is_finite() && o.sigma > 0.0 && o.target.is_finite()) {
                return Err(Error::Data(format!("observation {}", o.label)));
            }
            let mut row = vec![0.0; n];
            for (j, a) in &o.terms {
                if *j >= n {
                    return Err(Error::Data(format!("observation column {}", o.label)));
                }
                row[*j] += a / o.sigma;
            }
            rows.push(row);
            rhs.push(o.target / o.sigma);
        }
        for (j, w) in &self.priors {
            let mut row = vec![0.0; n];
            row[*j] = *w;
            rows.push(row);
            rhs.push(0.0);
        }
        Ok((rows, rhs))
    }

    /// kg of each remainder element per mol.
    pub fn remainder_mass_terms(atomic_kg: &[f64; 5], first: usize) -> Vec<(usize, f64)> {
        (0..5).map(|e| (first + e, atomic_kg[e])).collect()
    }

    pub fn solve(&self) -> Result<Solution, Error> {
        let n = self.columns.len() + 5;
        let scale = self
            .input
            .iter()
            .copied()
            .fold(0.0_f64, f64::max)
            .max(1e-300);
        let mut solved = None;
        for weight in BALANCE_WEIGHTS {
            let (rows, rhs) = self.rows(n, scale, weight)?;
            let x = nnls(&rows, &rhs)?;
            let remainder = self.remainder_of(&x);
            if remainder.iter().all(|r| *r >= -REPAIRABLE * scale) {
                solved = Some(x);
                break;
            }
        }
        let mut x = solved
            .ok_or_else(|| Error::Balance("the remainder cannot be kept nonnegative".into()))?;
        // Remove the last small deficits exactly: lower the largest
        // contributor of the element (its other elements go to the
        // remainder, which only grows).
        for _ in 0..(4 * n) {
            let remainder = self.remainder_of(&x);
            let Some(e) = (0..5).find(|e| remainder[*e] < -1e-13 * scale) else {
                break;
            };
            let Some(j) = (0..self.columns.len())
                .filter(|j| self.columns[*j].elements[e] > 0.0 && x[*j] > 0.0)
                .max_by(|p, q| {
                    (self.columns[*p].elements[e] * x[*p])
                        .total_cmp(&(self.columns[*q].elements[e] * x[*q]))
                })
            else {
                break;
            };
            let deficit = -remainder[e];
            x[j] = (x[j] - deficit / self.columns[j].elements[e]).max(0.0);
        }
        let mut remainder = self.remainder_of(&x);
        for (e, r) in remainder.iter_mut().enumerate() {
            if *r < -1e-12 * scale {
                return Err(Error::Balance(format!(
                    "{} would be negative in the remainder",
                    ELEMENTS[e]
                )));
            }
            *r = r.max(0.0);
        }
        let mut all = x.clone();
        all.truncate(self.columns.len());
        all.extend(remainder);
        let residuals = self
            .observations
            .iter()
            .map(|o| Residual {
                label: o.label.clone(),
                target: o.target,
                model: o.terms.iter().map(|(j, a)| a * all[*j]).sum(),
                sigma: o.sigma,
            })
            .collect();
        Ok(Solution {
            amounts: x[..self.columns.len()].to_vec(),
            remainder,
            residuals,
        })
    }
}

/// Lawson-Hanson nonnegative least squares: min |A x - b| subject to x >= 0.
pub fn nnls(a: &[Vec<f64>], b: &[f64]) -> Result<Vec<f64>, Error> {
    let m = a.len();
    let n = a.first().map_or(0, Vec::len);
    if b.len() != m || a.iter().any(|r| r.len() != n) {
        return Err(Error::Data("nnls shape".into()));
    }
    // Scale the columns to unit norm; undo at the end.
    let norms: Vec<f64> = (0..n)
        .map(|j| {
            let s = a.iter().map(|r| r[j] * r[j]).sum::<f64>().sqrt();
            if s > 0.0 { s } else { 1.0 }
        })
        .collect();
    let a: Vec<Vec<f64>> = a
        .iter()
        .map(|r| r.iter().zip(&norms).map(|(v, s)| v / s).collect())
        .collect();
    let mut x = vec![0.0; n];
    let mut passive = vec![false; n];
    let gradient = |x: &[f64]| -> Vec<f64> {
        let r: Vec<f64> = (0..m)
            .map(|i| b[i] - (0..n).map(|j| a[i][j] * x[j]).sum::<f64>())
            .collect();
        (0..n)
            .map(|j| (0..m).map(|i| a[i][j] * r[i]).sum())
            .collect()
    };
    let bnorm = b.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-300);
    let tolerance = 1e-12 * bnorm;
    for _ in 0..(10 * n + 50) {
        let w = gradient(&x);
        let mut best = None;
        for j in 0..n {
            if !passive[j] && w[j] > tolerance && best.is_none_or(|(_, v)| w[j] > v) {
                best = Some((j, w[j]));
            }
        }
        let Some((t, _)) = best else {
            break;
        };
        passive[t] = true;
        for _ in 0..(3 * n + 10) {
            let cols: Vec<usize> = (0..n).filter(|j| passive[*j]).collect();
            let z_p = least_squares(&a, b, &cols)?;
            let mut z = vec![0.0; n];
            for (k, j) in cols.iter().enumerate() {
                z[*j] = z_p[k];
            }
            if cols.iter().all(|j| z[*j] > 0.0) {
                x = z;
                break;
            }
            let mut alpha = f64::INFINITY;
            for j in &cols {
                if z[*j] <= 0.0 {
                    let d = x[*j] - z[*j];
                    if d > 0.0 {
                        alpha = alpha.min(x[*j] / d);
                    }
                }
            }
            if !alpha.is_finite() {
                alpha = 0.0;
            }
            for j in 0..n {
                x[j] += alpha * (z[j] - x[j]);
            }
            let mut moved = false;
            for j in cols {
                if x[j] <= 1e-15 * (1.0 + z[j].abs()) {
                    x[j] = 0.0;
                    passive[j] = false;
                    moved = true;
                }
            }
            if !moved {
                // Degenerate step: drop the most negative trial component.
                if let Some(j) = (0..n)
                    .filter(|j| passive[*j] && z[*j] <= 0.0)
                    .min_by(|p, q| z[*p].total_cmp(&z[*q]))
                {
                    x[j] = 0.0;
                    passive[j] = false;
                }
            }
        }
    }
    Ok(x.iter().zip(&norms).map(|(v, s)| v / s).collect())
}

/// Least squares on the selected columns by Householder QR.
#[allow(clippy::needless_range_loop)] // Dense matrix arithmetic by index.
fn least_squares(a: &[Vec<f64>], b: &[f64], cols: &[usize]) -> Result<Vec<f64>, Error> {
    let m = a.len();
    let k = cols.len();
    let mut r: Vec<Vec<f64>> = (0..m)
        .map(|i| cols.iter().map(|j| a[i][*j]).collect())
        .collect();
    let mut y = b.to_vec();
    for c in 0..k {
        let norm = (c..m).map(|i| r[i][c] * r[i][c]).sum::<f64>().sqrt();
        if norm == 0.0 {
            continue;
        }
        let alpha = if r[c][c] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = (c..m).map(|i| r[i][c]).collect();
        v[0] -= alpha;
        let vv = v.iter().map(|x| x * x).sum::<f64>();
        if vv == 0.0 {
            continue;
        }
        for col in c..k {
            let s = (c..m).map(|i| v[i - c] * r[i][col]).sum::<f64>() * 2.0 / vv;
            for i in c..m {
                r[i][col] -= s * v[i - c];
            }
        }
        let s = (c..m).map(|i| v[i - c] * y[i]).sum::<f64>() * 2.0 / vv;
        for i in c..m {
            y[i] -= s * v[i - c];
        }
    }
    let mut z = vec![0.0; k];
    let largest = (0..k).map(|c| r[c][c].abs()).fold(0.0_f64, f64::max);
    for c in (0..k).rev() {
        let d = r[c][c];
        if d.abs() <= 1e-13 * largest.max(1e-300) {
            z[c] = 0.0;
            continue;
        }
        let s = ((c + 1)..k).map(|j| r[c][j] * z[j]).sum::<f64>();
        z[c] = (y[c] - s) / d;
    }
    if z.iter().any(|v| !v.is_finite()) {
        return Err(Error::Solve("allocation least squares"));
    }
    Ok(z)
}

/// Element mol per kg of a material with the given element mass fractions.
pub fn per_kg(fractions: &BTreeMap<String, f64>, atomic_kg: &[f64; 5]) -> [f64; 5] {
    let mut out = [0.0; 5];
    for (e, symbol) in ELEMENTS.iter().enumerate() {
        out[e] = fractions.get(*symbol).copied().unwrap_or(0.0) / atomic_kg[e];
    }
    out
}
