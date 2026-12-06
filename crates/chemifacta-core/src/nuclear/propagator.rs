//! The decay propagator: for one duration, the exact transition matrix of each
//! decay component (a connected group of nuclides). Build it once per step
//! length and apply it to any number of inventories.

use super::dd::{Dd, expm};
use super::{DecayKind, MAX_DURATION_S, NuclearError, NuclideTable};

/// Event counters appended to each component: alpha, beta-, electron capture,
/// isomeric transition, and released energy (keV per nucleus, summed).
pub(super) const COUNTERS: usize = 5;
/// Entries below this are rounding noise of the double-double evaluation
/// (its floor is ~1e-31) and are set to zero so no nuclide appears from noise.
const NOISE_FLOOR: f64 = 1e-28;

#[derive(Debug, Clone)]
pub(super) struct Component {
    pub members: Vec<usize>,
    /// Row-major `(n + COUNTERS)²` transition matrix. Rows `0..n` give the new
    /// amounts of the members; the last rows give the events during the step.
    pub matrix: Vec<f64>,
}

impl Component {
    pub fn dim(&self) -> usize {
        self.members.len() + COUNTERS
    }
}

#[derive(Debug, Clone)]
pub struct DecayPropagator {
    duration_s: f64,
    pub(super) components: Vec<Component>,
}

fn counter_row(kind: DecayKind) -> usize {
    match kind {
        DecayKind::Alpha => 0,
        DecayKind::BetaMinus => 1,
        DecayKind::ElectronCapture => 2,
        DecayKind::IsomericTransition => 3,
    }
}

impl DecayPropagator {
    pub fn new(table: &NuclideTable, duration_s: f64) -> Result<Self, NuclearError> {
        if !duration_s.is_finite() || !(0.0..=MAX_DURATION_S).contains(&duration_s) {
            return Err(NuclearError::InvalidDuration);
        }
        let t = Dd::new(duration_s);
        let mut components = Vec::new();
        for members in table.components() {
            let n = members.len();
            let dim = n + COUNTERS;
            let local = |global: usize| members.iter().position(|&m| m == global);
            let mut a = vec![Dd::ZERO; dim * dim];
            for (j, &g) in members.iter().enumerate() {
                let nuclide = &table.nuclides()[g];
                let Some(lambda) = nuclide.decay_constant() else {
                    continue;
                };
                for mode in &nuclide.modes {
                    let d = local(mode.daughter).ok_or_else(|| {
                        NuclearError::InvalidData(format!("{} leaves its component", nuclide.id))
                    })?;
                    // Exact product of two f64 values, so each column sums to zero.
                    let rate = Dd::new(lambda).mul(Dd::new(mode.fraction));
                    a[d * dim + j] = a[d * dim + j].add(rate);
                    a[j * dim + j] = a[j * dim + j].add(rate.neg());
                    let row = n + counter_row(mode.kind);
                    a[row * dim + j] = a[row * dim + j].add(rate);
                    let energy = n + COUNTERS - 1;
                    a[energy * dim + j] = a[energy * dim + j].add(rate.mul(Dd::new(mode.q_kev)));
                }
            }
            for v in a.iter_mut() {
                *v = v.mul(t);
            }
            let exp = expm(&a, dim);
            let matrix = exp
                .iter()
                .map(|v| {
                    let x = v.hi + v.lo;
                    if x.abs() < NOISE_FLOOR { 0.0 } else { x }
                })
                .collect();
            components.push(Component {
                members: members.clone(),
                matrix,
            });
        }
        Ok(Self {
            duration_s,
            components,
        })
    }

    pub fn duration_s(&self) -> f64 {
        self.duration_s
    }
}
