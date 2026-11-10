//! Lead-chamber kinetics shared by the plug-flow chamber and the closed bell
//! jar. Deterministic fixed-step RK4 of the rate-limiting extent with exact
//! clipping at regime boundaries (SO2/water exhausted, acid-strength limit).
//!
//! Extent xi = mol O2 consumed by 2 NO + O2 -> 2 NO2 (IUPAC definition
//! -d[O2]/dt = k[NO]^2[O2]). The fate of the NO2 formed defines the regime:
//!
//! | regime | NO2 fate (instantaneous) | net per xi |
//! |---|---|---|
//! | Regenerating | SO2 + NO2 + H2O -> H2SO4 + NO | SO2 -2, H2O -2, H2SO4 +2, O2 -1 |
//! | Crystallising | 2 SO2 + 3 NO2 + H2O -> 2 NOHSO4 + NO | NO -4/3, SO2 -4/3, H2O -2/3, NOHSO4 +4/3, O2 -1 |
//! | Accumulating | stays NO2 (no SO2 or no water) | NO -2, NO2 +2, O2 -1 |
//!
//! The split between the first two is the estimated acid strength above which
//! nitrous compounds stay dissolved as NOHSO4 (see data `estimates`).

use super::SulfuricError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChamberState {
    pub so2: f64,
    pub o2: f64,
    pub no: f64,
    pub no2: f64,
    /// All available water, vapour or condensed (mol or mol/s).
    pub water: f64,
    pub acid: f64,
    pub nitrosyl: f64,
    /// Other gas (N2, ...), counted in the gas volume only.
    pub inert_gas: f64,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Regime {
    Idle,
    Regenerating,
    Crystallising,
    Accumulating,
}

/// Point on the chamber/bell-jar profile (coordinate = m3 or s).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChamberProfilePoint {
    pub coordinate: f64,
    pub so2: f64,
    pub no: f64,
    pub no2: f64,
    pub o2: f64,
    pub acid: f64,
    pub nitrosyl: f64,
    pub regime: Regime,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AcidLimit {
    pub threshold: f64,
    pub acid_kg: f64,
    pub water_kg: f64,
}

impl AcidLimit {
    /// Largest additional H2SO4 (mol, taking one H2O each) before the
    /// mass fraction reaches the threshold. Zero at or above it.
    pub fn regeneration_capacity(&self, s: &ChamberState) -> f64 {
        let w = self.threshold;
        let x = (self.water_kg * w * s.water - self.acid_kg * (1.0 - w) * s.acid)
            / (self.acid_kg * (1.0 - w) + self.water_kg * w);
        x.max(0.0)
    }
}

impl ChamberState {
    pub fn dry_gas(&self) -> f64 {
        self.so2 + self.o2 + self.no + self.no2 + self.inert_gas
    }

    /// Relative zero for regime decisions (scale-free: lab mol or plant mol/s).
    fn epsilon(&self) -> f64 {
        1e-12 * (self.so2 + self.o2 + self.no + self.no2 + self.acid + self.nitrosyl + self.water)
    }

    pub fn regime(&self, limit: &AcidLimit) -> Regime {
        let eps = self.epsilon();
        if self.no <= eps || self.o2 <= eps {
            Regime::Idle
        } else if self.so2 > eps && self.water > eps {
            if limit.regeneration_capacity(self) > eps {
                Regime::Regenerating
            } else {
                Regime::Crystallising
            }
        } else {
            Regime::Accumulating
        }
    }

    fn shifted(&self, regime: Regime, xi: f64) -> Self {
        let mut s = *self;
        s.o2 -= xi;
        match regime {
            Regime::Regenerating => {
                s.so2 -= 2.0 * xi;
                s.water -= 2.0 * xi;
                s.acid += 2.0 * xi;
            }
            Regime::Crystallising => {
                s.no -= 4.0 / 3.0 * xi;
                s.so2 -= 4.0 / 3.0 * xi;
                s.water -= 2.0 / 3.0 * xi;
                s.nitrosyl += 4.0 / 3.0 * xi;
            }
            Regime::Accumulating => {
                s.no -= 2.0 * xi;
                s.no2 += 2.0 * xi;
            }
            Regime::Idle => s.o2 += xi,
        }
        s
    }

    /// Largest extent before a consumed quantity or the acid limit is hit.
    fn max_extent(&self, regime: Regime, limit: &AcidLimit) -> f64 {
        match regime {
            Regime::Regenerating => self
                .o2
                .min(self.so2 / 2.0)
                .min(self.water / 2.0)
                .min(limit.regeneration_capacity(self) / 2.0),
            Regime::Crystallising => self
                .o2
                .min(self.no * 0.75)
                .min(self.so2 * 0.75)
                .min(self.water * 1.5),
            Regime::Accumulating => self.o2.min(self.no / 2.0),
            Regime::Idle => 0.0,
        }
    }

    fn clamp(&mut self) {
        for v in [
            &mut self.so2,
            &mut self.o2,
            &mut self.no,
            &mut self.no2,
            &mut self.water,
            &mut self.acid,
            &mut self.nitrosyl,
        ] {
            if *v < 0.0 {
                *v = 0.0;
            }
        }
    }

    /// Instantaneous fast chemistry for NO2/NOHSO4 already present (inlet).
    pub fn fast_step(&mut self, limit: &AcidLimit) {
        // Dilute acid releases dissolved nitrous compounds:
        // 2 NOHSO4 + H2O -> 2 H2SO4 + NO + NO2.
        if self.nitrosyl > 0.0 && self.water > 0.0 {
            let room = limit.regeneration_capacity(self);
            let x = (self.nitrosyl / 2.0).min(self.water).min(room / 2.0);
            if x > 0.0 {
                self.nitrosyl -= 2.0 * x;
                self.water -= x;
                self.acid += 2.0 * x;
                self.no += x;
                self.no2 += x;
            }
        }
        // SO2 + NO2 + H2O -> H2SO4 + NO.
        let x = self
            .no2
            .min(self.so2)
            .min(self.water)
            .min(limit.regeneration_capacity(self));
        if x > 0.0 {
            self.no2 -= x;
            self.so2 -= x;
            self.water -= x;
            self.acid += x;
            self.no += x;
        }
        // Remaining NO2 with SO2 in strong acid: 2 SO2 + 3 NO2 + H2O -> 2 NOHSO4 + NO.
        if self.so2 > 0.0 && self.water > 0.0 {
            let y = (self.no2 / 3.0).min(self.so2 / 2.0).min(self.water);
            if y > 0.0 {
                self.no2 -= 3.0 * y;
                self.so2 -= 2.0 * y;
                self.water -= y;
                self.nitrosyl += 2.0 * y;
                self.no += y;
            }
        }
        self.clamp();
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct IntegrationStats {
    pub regime_switches: u32,
    pub regimes: std::collections::BTreeSet<Regime>,
    pub profile: Vec<ChamberProfilePoint>,
}

/// Integrate over `span` (m3 for plug flow, s for a closed vessel) in
/// `steps` equal steps. `rate(state)` returns d(xi)/d(coordinate) >= 0.
pub(crate) fn integrate(
    state: &mut ChamberState,
    span: f64,
    steps: u32,
    limit: &AcidLimit,
    profile_points: u32,
    rate: impl Fn(&ChamberState) -> f64,
) -> Result<IntegrationStats, SulfuricError> {
    if !(span.is_finite() && span >= 0.0) || steps == 0 || steps > 1_000_000 {
        return Err(super::invalid("integration span/steps"));
    }
    let mut stats = IntegrationStats::default();
    let h = span / f64::from(steps);
    let every = (steps / profile_points.max(1)).max(1);
    let point = |s: &ChamberState, x: f64, r: Regime| ChamberProfilePoint {
        coordinate: x,
        so2: s.so2,
        no: s.no,
        no2: s.no2,
        o2: s.o2,
        acid: s.acid,
        nitrosyl: s.nitrosyl,
        regime: r,
    };
    stats.profile.push(point(state, 0.0, state.regime(limit)));
    let mut last_regime = state.regime(limit);
    for step in 0..steps {
        let mut remaining = h;
        for _ in 0..8 {
            let regime = state.regime(limit);
            stats.regimes.insert(regime);
            if regime != last_regime {
                stats.regime_switches += 1;
                last_regime = regime;
            }
            if regime == Regime::Idle || remaining <= 0.0 {
                break;
            }
            let r = |s: &ChamberState| {
                let mut s = *s;
                s.clamp();
                rate(&s).max(0.0)
            };
            let k1 = r(state);
            let k2 = r(&state.shifted(regime, 0.5 * remaining * k1));
            let k3 = r(&state.shifted(regime, 0.5 * remaining * k2));
            let k4 = r(&state.shifted(regime, remaining * k3));
            let xi = remaining * (k1 + 2.0 * k2 + 2.0 * k3 + k4) / 6.0;
            if !xi.is_finite() {
                return Err(super::invalid("nonfinite kinetic extent"));
            }
            let maximum = state.max_extent(regime, limit);
            if xi <= maximum {
                *state = state.shifted(regime, xi);
                state.clamp();
                break;
            }
            // Event inside the step: advance exactly to it, then continue the
            // remaining fraction of the step in the new regime.
            let fraction = if xi > 0.0 { maximum / xi } else { 1.0 };
            *state = state.shifted(regime, maximum);
            state.clamp();
            remaining *= 1.0 - fraction;
        }
        if (step + 1) % every == 0 || step + 1 == steps {
            stats
                .profile
                .push(point(state, h * f64::from(step + 1), state.regime(limit)));
        }
    }
    Ok(stats)
}
