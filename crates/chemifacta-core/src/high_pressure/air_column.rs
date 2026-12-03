//! HP1f-2a: a distillation column of equilibrium stages for air
//! (docs/process/HP1f-2.md). Constant molar overflow [simplification: the
//! two components' latent heats differ by under 20 %, so the flows are not
//! corrected stage by stage]; the stage temperatures and K values come from
//! the bubble point of each stage's liquid in [`super::air_eos`]. The stages
//! are solved by the bubble-point method of Wang and Henke (Hydrocarbon
//! Processing 45(8), 155, 1966): for each component a tridiagonal system of
//! the stage balances, then the temperatures from the bubble points.
//!
//! Stages are counted from the top (1) down to the bottom (N). Liquid
//! flows down and vapour up; a feed's liquid part enters the liquid leaving
//! the stage above, its vapour part the vapour of the stage below.

// Fixed-size three-component arrays are indexed by component; `!(a > b)` is
// deliberate (a NaN fails the check).
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use super::{
    HpError, Refusal,
    air_eos::{self, Eos, Mix, bubble_temperature, fractions, total},
    air_params::air_params,
    refused,
};

/// What goes into a stage from outside (amounts, mol).
#[derive(Debug, Clone, Copy)]
pub struct Feed {
    pub stage: usize,
    pub liquid: Mix,
    pub vapour: Mix,
}

#[derive(Debug, Clone)]
pub struct ColumnSpec {
    pub pressure_pa: f64,
    pub stages: usize,
    /// Liquid entering the top stage (the reflux), mol.
    pub reflux: Mix,
    pub feeds: Vec<Feed>,
    /// Vapour entering the bottom stage from below, mol.
    pub vapour_in: Mix,
    /// Vapour the bottom stage's reboiler makes from its liquid, mol (the
    /// composition is the equilibrium vapour of that liquid).
    pub reboil_mol: f64,
}

#[derive(Debug, Clone)]
pub struct ColumnResult {
    /// Vapour leaving the top, mol of each component.
    pub top_vapour: Mix,
    /// Liquid leaving the bottom, mol.
    pub bottom_liquid: Mix,
    /// Stage temperatures, K, top first.
    pub temperatures: Vec<f64>,
    /// Liquid mole fractions of each stage.
    pub liquid: Vec<Mix>,
    pub iterations: usize,
}

impl ColumnSpec {
    /// Mol entering from outside.
    pub fn input(&self) -> Mix {
        let mut m = air_eos::plus(&self.reflux, &self.vapour_in);
        for f in &self.feeds {
            m = air_eos::plus(&m, &air_eos::plus(&f.liquid, &f.vapour));
        }
        m
    }
}

/// Solves the column. Refuses stage numbers or pressures outside the range
/// and compositions it cannot solve (`unsolved`).
pub fn solve(eos: &Eos, spec: &ColumnSpec) -> Result<ColumnResult, HpError> {
    let c = &air_params()?.column;
    let n = spec.stages;
    if !(c.minimum_stages..=c.maximum_stages).contains(&n) {
        return Err(refused(Refusal::StagesRange));
    }
    if !(spec.pressure_pa >= c.minimum_pressure_pa * (1.0 - 1e-9)
        && spec.pressure_pa <= c.maximum_lower_pressure_pa * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::PressureRange));
    }
    if spec
        .feeds
        .iter()
        .any(|f| f.stage == 0 || f.stage > n || f.liquid.iter().chain(&f.vapour).any(|v| *v < 0.0))
        || spec.reflux.iter().chain(&spec.vapour_in).any(|v| *v < 0.0)
        || !(spec.reboil_mol.is_finite() && spec.reboil_mol >= 0.0)
    {
        return Err(refused(Refusal::Input));
    }
    // Constant molar overflow: liquid and vapour leaving each stage.
    let mut liquid_flow = vec![0.0; n + 1];
    let mut vapour_flow = vec![0.0; n + 2];
    liquid_flow[0] = total(&spec.reflux);
    for j in 1..=n {
        let feed_liquid: f64 = spec
            .feeds
            .iter()
            .filter(|f| f.stage == j)
            .map(|f| total(&f.liquid))
            .sum();
        liquid_flow[j] =
            liquid_flow[j - 1] + feed_liquid - if j == n { spec.reboil_mol } else { 0.0 };
    }
    vapour_flow[n + 1] = total(&spec.vapour_in);
    for j in (1..=n).rev() {
        let feed_vapour: f64 = spec
            .feeds
            .iter()
            .filter(|f| f.stage == j)
            .map(|f| total(&f.vapour))
            .sum();
        vapour_flow[j] =
            vapour_flow[j + 1] + feed_vapour + if j == n { spec.reboil_mol } else { 0.0 };
    }
    if liquid_flow[1..].iter().any(|l| *l <= 0.0) || vapour_flow[1..=n].iter().any(|v| *v < 0.0) {
        return Err(refused(Refusal::NoGas));
    }
    let reflux_x = fractions(&spec.reflux);
    let vapour_in_y = fractions(&spec.vapour_in);
    // Starting profile: the bubble point of the whole input at the top and
    // bottom, a straight line between.
    let all = fractions(&spec.input());
    let t_top = bubble_temperature(eos, &all, spec.pressure_pa)?.t;
    let mut temperatures = vec![t_top; n];
    let mut x = vec![all; n];
    let mut k = vec![[1.0; 3]; n];
    for j in 0..n {
        let e = bubble_temperature(eos, &x[j], spec.pressure_pa)?;
        temperatures[j] = e.t;
        k[j] = e.k;
    }
    let mut iterations = 0;
    loop {
        iterations += 1;
        if iterations > c.maximum_iterations {
            return Err(refused(Refusal::NotConverged));
        }
        // Component balances.
        let mut new_x = vec![[0.0; 3]; n];
        for i in 0..3 {
            let mut a = vec![0.0; n];
            let mut b = vec![0.0; n];
            let mut cc = vec![0.0; n];
            let mut d = vec![0.0; n];
            for j in 0..n {
                let stage = j + 1;
                a[j] = liquid_flow[stage - 1];
                b[j] = -(liquid_flow[stage] + vapour_flow[stage] * k[j][i]);
                cc[j] = if stage < n {
                    vapour_flow[stage + 1] * k[j + 1][i]
                } else {
                    0.0
                };
                let mut rhs = 0.0;
                for f in spec.feeds.iter().filter(|f| f.stage == stage) {
                    rhs -= f.liquid[i] + f.vapour[i];
                }
                if stage == 1 {
                    rhs -= liquid_flow[0] * reflux_x[i];
                    a[j] = 0.0;
                }
                if stage == n {
                    rhs -= vapour_flow[n + 1] * vapour_in_y[i];
                }
                d[j] = rhs;
            }
            let solved = thomas(&a, &b, &cc, &d)?;
            for j in 0..n {
                new_x[j][i] = solved[j].max(0.0);
            }
        }
        let mut moved = 0.0_f64;
        let mut new_t = vec![0.0; n];
        for j in 0..n {
            let mut norm = fractions(&new_x[j]);
            if total(&norm) <= 0.0 {
                return Err(refused(Refusal::NotConverged));
            }
            // Damping once the plain substitution has not settled (the
            // temperatures of a column near a pinch swing).
            if iterations > 40 {
                let w = match iterations {
                    ..=100 => 0.5,
                    _ => 0.85,
                };
                for i in 0..3 {
                    norm[i] = w * norm[i] + (1.0 - w) * x[j][i];
                }
                norm = fractions(&norm);
            }
            let e = bubble_temperature(eos, &norm, spec.pressure_pa)?;
            moved = moved.max((e.t - temperatures[j]).abs());
            for i in 0..3 {
                moved = moved.max((norm[i] - x[j][i]).abs());
            }
            new_t[j] = e.t;
            k[j] = e.k;
            x[j] = norm;
        }
        temperatures = new_t;
        if moved < c.tolerance {
            break;
        }
    }
    // Products: the top vapour is in equilibrium with the top liquid, and
    // the bottom liquid is stage N's liquid.
    let mut top = [0.0; 3];
    let mut bottom = [0.0; 3];
    for i in 0..3 {
        top[i] = vapour_flow[1] * k[0][i] * x[0][i];
        bottom[i] = liquid_flow[n] * x[n - 1][i];
    }
    let top_sum = total(&top);
    if top_sum > 0.0 {
        // The K values of a converged bubble point sum to 1 over x.
        top = air_eos::scaled(&top, vapour_flow[1] / top_sum);
    }
    Ok(ColumnResult {
        top_vapour: top,
        bottom_liquid: bottom,
        temperatures,
        liquid: x,
        iterations,
    })
}

/// Tridiagonal system: a[j] x[j-1] + b[j] x[j] + c[j] x[j+1] = d[j].
fn thomas(a: &[f64], b: &[f64], c: &[f64], d: &[f64]) -> Result<Vec<f64>, HpError> {
    let n = b.len();
    let mut cp = vec![0.0; n];
    let mut dp = vec![0.0; n];
    let mut denom = b[0];
    if denom == 0.0 {
        return Err(refused(Refusal::NotConverged));
    }
    cp[0] = c[0] / denom;
    dp[0] = d[0] / denom;
    for j in 1..n {
        denom = b[j] - a[j] * cp[j - 1];
        if denom == 0.0 {
            return Err(refused(Refusal::NotConverged));
        }
        cp[j] = c[j] / denom;
        dp[j] = (d[j] - a[j] * dp[j - 1]) / denom;
    }
    let mut x = vec![0.0; n];
    x[n - 1] = dp[n - 1];
    for j in (0..n - 1).rev() {
        x[j] = dp[j] - cp[j] * x[j + 1];
    }
    Ok(x)
}
