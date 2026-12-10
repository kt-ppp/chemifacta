//! ECON1b model A (docs/economy/ECON1a.md decisions 1, 3, 4; ECON1b.md): the
//! daily residual demand of a soda-ash market against its incumbent producers.
//! Provisional game settings, not historical prices.
//!
//! In units of the market's reference price P0 and reference daily demand D0
//! (x = p / P0, u = q / D0):
//! - buyers: D(x) = x^(−ε) (no use-capacity cap H yet: decision 4 leaves H
//!   and its adjustment time τ to a later stage);
//! - incumbents: S(x) = k · clamp((x − a) / (b − a), 0, 1), k = K / D0, their
//!   reachable variable costs spread evenly over [a, b] (a = 0.60, b = 1.40);
//! - the player's supply of the day meets the residual R(x) = D(x) − S(x), so
//!   the marginal price after u is x(u) = R⁻¹(u), and a lot from u to u + Δu
//!   is paid P0 · D0 · ∫ x(s) ds over [u, u + Δu] (decision 3).
//!
//! The integral is F(u) = u · x(u) + G(x(0)) − G(x(u)) with G = ∫ R dx in
//! closed form, so a day's lots telescope: splitting the same total in the
//! same order changes only the floating and whole-silver rounding. x(u) is a
//! bisection with a fixed number of steps, and the exponents 0.25, 0.5 and 1
//! use square roots and division only (IEEE exact operations), so the result
//! does not depend on a platform's `pow`.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{EconomyError, require};

/// Bisection steps of x(u): the bracket is within [0.6, 2.8] at the
/// configured values, so 64 halvings reach adjacent floats.
pub(crate) const SEARCH_STEPS: u32 = 64;

/// Model A of one component (ECON1a decision 4: [provisional] initial values
/// set from supply-and-demand and cost assumptions, never from a profit
/// target). Captured in the save when the model starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResidualSettings {
    /// The market component (ECON1b: `Na2CO3` only).
    pub component: String,
    /// |ε|, the buyers' price elasticity of demand.
    pub elasticity: f64,
    /// K / D0: the incumbent producers' capacity per reference daily demand.
    pub incumbent_capacity_ratio: f64,
    /// Lowest and highest reachable variable cost of the incumbents, per P0.
    pub incumbent_cost_low_ratio: f64,
    pub incumbent_cost_high_ratio: f64,
    /// D0 of the remote market (the foreign node shared by every port), pure
    /// component kg per year.
    pub remote_demand_kg_per_year: f64,
}

impl ResidualSettings {
    /// The settings of the bundled configuration.
    pub fn bundled() -> Result<Self, EconomyError> {
        crate::EconomyConfig::bundled()?
            .market
            .and_then(|m| m.residual)
            .ok_or_else(|| EconomyError::Invalid("bundled market has no residual model".into()))
    }

    pub(crate) fn validate(&self, market: &crate::MarketSettings) -> Result<(), EconomyError> {
        let a = self.incumbent_cost_low_ratio;
        let b = self.incumbent_cost_high_ratio;
        require(
            self.component == "Na2CO3"
                && market
                    .products
                    .iter()
                    .any(|p| p.component == self.component)
                && self.elasticity.is_finite()
                && (0.05..=5.0).contains(&self.elasticity)
                && self.incumbent_capacity_ratio.is_finite()
                && (0.01..=100.0).contains(&self.incumbent_capacity_ratio)
                && a.is_finite()
                && b.is_finite()
                && 0.01 <= a
                && a + 0.01 <= b
                && b <= 100.0
                && self.remote_demand_kg_per_year.is_finite()
                && (1.0..=1e12).contains(&self.remote_demand_kg_per_year),
            "invalid residual market settings",
        )
    }

    pub(crate) fn curve(&self) -> Curve {
        Curve::banded(
            self.elasticity,
            self.incumbent_capacity_ratio,
            self.incumbent_cost_low_ratio,
            self.incumbent_cost_high_ratio,
        )
    }
}

/// x^(−ε), with exact operations for ε = 0.25, 0.5, 1.
pub(crate) fn pow_neg(x: f64, elasticity: f64) -> f64 {
    if elasticity == 0.5 {
        1.0 / x.sqrt()
    } else if elasticity == 0.25 {
        1.0 / x.sqrt().sqrt()
    } else if elasticity == 1.0 {
        1.0 / x
    } else {
        x.powf(-elasticity)
    }
}

/// u^(−1/ε), the inverse of `pow_neg`.
pub(crate) fn root_neg(u: f64, elasticity: f64) -> f64 {
    if elasticity == 0.5 {
        1.0 / (u * u)
    } else if elasticity == 0.25 {
        let s = u * u;
        1.0 / (s * s)
    } else if elasticity == 1.0 {
        1.0 / u
    } else {
        u.powf(-1.0 / elasticity)
    }
}

/// ∫ x^(−ε) dx.
pub(crate) fn demand_primitive(x: f64, elasticity: f64) -> f64 {
    if elasticity == 0.5 {
        2.0 * x.sqrt()
    } else if elasticity == 0.25 {
        let s = x.sqrt();
        s * s.sqrt() / 0.75
    } else if elasticity == 1.0 {
        x.ln()
    } else {
        x.powf(1.0 - elasticity) / (1.0 - elasticity)
    }
}

/// The dimensionless residual demand of one market (see the module notes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Curve {
    elasticity: f64,
    capacity: f64,
    center: f64,
    width: f64,
    /// CER1d (GLMKT1a 2): the buyers' demand is `elastic` x^(−ε) + `fixed`:
    /// the elastic share of D0 and the incumbent glassworks' firm purchases
    /// per D0 (1 and 0 before the glass market starts: the curve is then the
    /// same, bit for bit, as every operation below reduces to the old one).
    elastic: f64,
    fixed: f64,
    /// ECON4d: the new method's band (None: the curve is exactly the one before).
    extra: Option<crate::new_method::NewBand>,
}

impl Curve {
    /// The incumbents with capacity `capacity` (per D0) and costs spread
    /// evenly over [low, high] (per P0), the buyers' |ε| = `elasticity`.
    pub(crate) fn banded(elasticity: f64, capacity: f64, low: f64, high: f64) -> Self {
        Self {
            elasticity,
            capacity,
            // The band as its centre and width: at the configured 0.6 and
            // 1.4 the centre is exactly 1, so the market clears at P0
            // (S(P0) = D0) without a rounding residue.
            center: 0.5 * (low + high),
            width: high - low,
            elastic: 1.0,
            fixed: 0.0,
            extra: None,
        }
    }

    /// ECON4d: the curve with the new method's band added to the supply.
    pub(crate) fn with_new_method(self, extra: Option<crate::new_method::NewBand>) -> Self {
        Self { extra, ..self }
    }

    /// CER1d: the soda-ash curve with the glass market's link.
    pub(crate) fn linked(self, elastic: f64, fixed: f64) -> Self {
        Self {
            elastic,
            fixed,
            ..self
        }
    }

    fn demand(&self, x: f64) -> f64 {
        self.elastic * pow_neg(x, self.elasticity) + self.fixed
    }

    /// The unclamped position in the incumbents' cost band (0 at a, 1 at b).
    fn band(&self, x: f64) -> f64 {
        0.5 + (x - self.center) / self.width
    }

    /// Share of the incumbents' capacity that runs at price x.
    pub(crate) fn utilization(&self, x: f64) -> f64 {
        self.band(x).clamp(0.0, 1.0)
    }

    /// Incumbent output at price x, per D0.
    pub(crate) fn incumbent_supply(&self, x: f64) -> f64 {
        self.capacity * self.utilization(x)
    }

    fn residual(&self, x: f64) -> f64 {
        match self.extra {
            None => self.demand(x) - self.incumbent_supply(x),
            Some(band) => self.demand(x) - self.incumbent_supply(x) - band.supply(x),
        }
    }

    /// The lowest cost of the incumbents.
    fn incumbent_floor(&self) -> f64 {
        self.center - 0.5 * self.width
    }

    /// The lowest cost of anything that supplies.
    fn floor(&self) -> f64 {
        match self.extra {
            None => self.incumbent_floor(),
            Some(band) => self.incumbent_floor().min(band.floor()),
        }
    }

    /// x(u): the marginal price (per P0) after the player's supply u (per D0)
    /// of the day. Nonincreasing in u; u ≥ 0.
    pub(crate) fn price(&self, u: f64) -> f64 {
        let floor = self.floor();
        if u >= self.demand(floor) {
            // Below every incumbent's cost: buyers alone.
            return root_neg((u - self.fixed) / self.elastic, self.elasticity);
        }
        let (top, capacity) = match self.extra {
            None => (floor + self.width, self.capacity),
            Some(band) => (
                (self.incumbent_floor() + self.width).max(band.top()),
                self.capacity + band.capacity,
            ),
        };
        let mut lo = floor;
        let mut hi = 2.0 * top.max(root_neg(capacity, self.elasticity));
        // CER1d: the firm purchases may hold the residual above u at the
        // bracket (never without them: the bracket is the one before).
        if self.fixed > 0.0 {
            let mut widen = 0;
            while self.residual(hi) > u && widen < 64 {
                hi *= 2.0;
                widen += 1;
            }
        }
        for _ in 0..SEARCH_STEPS {
            let mid = 0.5 * (lo + hi);
            if self.residual(mid) > u {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    }

    /// ∫ R dx (an antiderivative; only differences are used).
    fn primitive_of_residual(&self, x: f64) -> f64 {
        let g = self.band(x);
        let incumbents = if g <= 0.0 {
            0.0
        } else if g < 1.0 {
            0.5 * self.width * g * g
        } else {
            self.width * (g - 0.5)
        };
        let base = self.elastic * demand_primitive(x, self.elasticity) + self.fixed * x
            - self.capacity * incumbents;
        match self.extra {
            None => base,
            Some(band) => base - band.primitive(x),
        }
    }

    /// F(u) = ∫ x(s) ds over [0, u].
    fn revenue(&self, u: f64, g0: f64) -> f64 {
        if u == 0.0 {
            return 0.0;
        }
        let x = self.price(u);
        u * x + (g0 - self.primitive_of_residual(x))
    }

    /// The mean of x over a lot of `quantity` kg after `before` kg of the day
    /// in a market of reference demand `demand` kg/day: the lot is paid
    /// P0 × quantity × this. Zero quantity: the marginal price.
    pub(crate) fn lot_coefficient(
        &self,
        before: f64,
        quantity: f64,
        demand: f64,
    ) -> Result<f64, EconomyError> {
        require(
            before.is_finite()
                && before >= 0.0
                && quantity.is_finite()
                && quantity >= 0.0
                && demand.is_finite()
                && demand > 0.0,
            "invalid residual market quantity",
        )?;
        let u1 = before / demand;
        let after = before + quantity;
        let u2 = after / demand;
        let start = self.price(u1);
        if quantity == 0.0 || u2 == u1 {
            return Ok(start);
        }
        let g0 = self.primitive_of_residual(self.price(0.0));
        let end = self.price(u2);
        require(
            start.is_finite() && end.is_finite(),
            "invalid residual market price",
        )?;
        let mean = (self.revenue(u2, g0) - self.revenue(u1, g0)) * demand / quantity;
        // Within the lot's first and last marginal prices (ordered, since the
        // two branches of `price` may meet an ulp apart).
        let mean = mean.clamp(end.min(start), end.max(start));
        require(
            mean.is_finite() && mean >= 0.0,
            "invalid residual market price",
        )?;
        Ok(mean)
    }
}

/// ECON2b-1 (docs/design/econ2-merchant-prices.md): model A for a player who
/// both sells and buys. u is the day's net quantity per D0 (sales less
/// purchases), and the marginal price per P0 is p(u) = min(x(u), r_out):
/// buying raises x along the incumbents' higher costs until an outside
/// supply at r_out (without a quantity limit) takes over. One curve serves
/// both directions and a lot is paid its integral, so selling and buying
/// back the same day nets to zero, and a round trip over days cannot gain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TwoSided {
    curve: Curve,
    outside: f64,
    /// u at which x(u) reaches `outside` (≤ 0): below it, p = `outside`.
    edge: f64,
}

impl TwoSided {
    /// `outside` (r_out) is at least 1: the market clears at P0.
    pub(crate) fn new(curve: Curve, outside: f64) -> Self {
        Self {
            curve,
            outside,
            edge: curve.residual(outside),
        }
    }

    /// p(u). Nonincreasing in u, any sign.
    pub(crate) fn price(&self, u: f64) -> f64 {
        if u <= self.edge {
            return self.outside;
        }
        if u >= 0.0 {
            return self.curve.price(u).min(self.outside);
        }
        // x(u) of a net buyer: residual(floor) > 0 > u > residual(outside).
        let mut lo = self.curve.floor();
        let mut hi = self.outside;
        for _ in 0..SEARCH_STEPS {
            let mid = 0.5 * (lo + hi);
            if self.curve.residual(mid) > u {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    }

    /// Share of the incumbents' capacity that runs at u.
    pub(crate) fn utilization(&self, u: f64) -> f64 {
        self.curve.utilization(self.price(u))
    }

    /// ∫ p(s) ds over [0, u] (negative for u < 0).
    fn area(&self, u: f64, g0: f64) -> f64 {
        if u == 0.0 {
            return 0.0;
        }
        if u < self.edge {
            return self.area(self.edge, g0) + (u - self.edge) * self.outside;
        }
        let x = self.price(u);
        u * x + (g0 - self.curve.primitive_of_residual(x))
    }

    /// The mean of p over [u1, u2] in either order (p(u1) when equal).
    pub(crate) fn mean(&self, u1: f64, u2: f64) -> Result<f64, EconomyError> {
        require(
            u1.is_finite() && u2.is_finite(),
            "invalid merchant market quantity",
        )?;
        let start = self.price(u1);
        if u1 == u2 {
            return Ok(start);
        }
        let g0 = self.curve.primitive_of_residual(self.curve.price(0.0));
        let end = self.price(u2);
        let mean = (self.area(u2, g0) - self.area(u1, g0)) / (u2 - u1);
        let mean = mean.clamp(end.min(start), end.max(start));
        require(
            mean.is_finite() && mean >= 0.0,
            "invalid merchant market price",
        )?;
        Ok(mean)
    }

    /// Units of D0 that the outside supply meets in a purchase from u1 down
    /// to u2 (u2 ≤ u1).
    pub(crate) fn outside_units(&self, u1: f64, u2: f64) -> f64 {
        (u1.min(self.edge) - u2).max(0.0)
    }
}

/// The incumbents' operating state of one market, and what its buyers took
/// from the player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResidualDay {
    /// Share of the incumbents' capacity that ran on the previous day (at the
    /// day's last price).
    pub(crate) incumbent_utilization_previous_day: f64,
    /// Measured pure kg the player supplied (sales, exports, deliveries)
    /// since the model started: the buyers consume all of it (the market
    /// keeps no stock).
    pub(crate) consumed_kg: f64,
}

impl ResidualDay {
    pub(crate) fn opened(curve: &Curve, previous_day_u: f64) -> Self {
        Self {
            incumbent_utilization_previous_day: curve.utilization(curve.price(previous_day_u)),
            consumed_kg: 0.0,
        }
    }
}

/// The foreign node every port's merchant sells to (ECON1a decision 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RemoteMarket {
    pub(crate) today_kg: f64,
    pub(crate) previous_day_kg: f64,
    pub(crate) day: ResidualDay,
}

/// Model A state of a save (inside the founding market's state).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResidualMarkets {
    pub(crate) settings: ResidualSettings,
    /// The first day priced by the model (1 for a new game; the update day
    /// for a save that began with P7).
    pub(crate) adopted_day: u64,
    /// City markets by planet region (1 = the founding city).
    pub(crate) markets: BTreeMap<u32, ResidualDay>,
    pub(crate) remote: RemoteMarket,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(elasticity: f64) -> ResidualSettings {
        ResidualSettings {
            component: "Na2CO3".into(),
            elasticity,
            incumbent_capacity_ratio: 2.0,
            incumbent_cost_low_ratio: 0.6,
            incumbent_cost_high_ratio: 1.4,
            remote_demand_kg_per_year: 500_000.0,
        }
    }

    /// ECON1a 5: q / D0 = x^(−ε) − 2 clamp((x − 0.6) / 0.8, 0, 1).
    fn residual_reference(x: f64, e: f64) -> f64 {
        x.powf(-e) - 2.0 * ((x - 0.6) / 0.8).clamp(0.0, 1.0)
    }

    #[test]
    fn the_market_clears_at_the_reference_price_without_player_supply() {
        for e in [0.25, 0.5, 1.0, 0.7] {
            let c = settings(e).curve();
            assert_eq!(c.price(0.0), 1.0, "ε = {e}");
            assert_eq!(c.incumbent_supply(1.0), 1.0);
        }
    }

    #[test]
    fn the_inverse_matches_the_econ1a_steady_prices() {
        // ECON1a 5.2: 1,000 t a year, remote D0 500 t: 17.69 at ε = 0.5,
        // 4.42 at 0.25, 35.37 at 1.0; R1's city (17.91 t a year): 0.0227.
        let p0 = 70.74;
        let cases = [
            (0.5, 2.0, 17.69),
            (0.25, 2.0, 4.42),
            (1.0, 2.0, 35.37),
            (0.5, 1000.0 / 17.91, 0.0227),
            (0.5, 1000.0 / 1000.0, 48.37),
        ];
        for (e, u, expected) in cases {
            let p = p0 * settings(e).curve().price(u);
            assert!((p - expected).abs() < 0.006, "ε {e}, u {u}: {p}");
        }
        for e in [0.25, 0.5, 1.0, 0.7] {
            let c = settings(e).curve();
            let mut previous = c.price(0.0);
            for i in 1..400 {
                let u = f64::from(i) * 0.01;
                let x = c.price(u);
                assert!(x <= previous);
                assert!((residual_reference(x, e) - u).abs() < 1e-9, "ε {e}, u {u}");
                previous = x;
            }
        }
    }

    #[test]
    fn a_lot_is_paid_the_integral_of_the_marginal_price() {
        for e in [0.25, 0.5, 1.0, 0.7] {
            let c = settings(e).curve();
            for (before, quantity) in [(0.0, 10.0), (30.0, 25.0), (100.0, 1.0), (0.0, 400.0)] {
                let mean = c.lot_coefficient(before, quantity, 49.06).unwrap();
                // Midpoint rule over many slices.
                let n = 20_000;
                let h = quantity / f64::from(n) / 49.06;
                let numeric: f64 = (0..n)
                    .map(|i| c.price(before / 49.06 + (f64::from(i) + 0.5) * h))
                    .sum::<f64>()
                    / f64::from(n);
                assert!((mean - numeric).abs() < 1e-6 * numeric.max(1e-3), "ε {e}");
                assert!(
                    mean <= c.price(before / 49.06) && mean >= c.price((before + quantity) / 49.06)
                );
            }
            assert_eq!(
                c.lot_coefficient(7.0, 0.0, 49.06).unwrap(),
                c.price(7.0 / 49.06)
            );
        }
    }

    /// CER1d: the glass market's link leaves the curve bit for bit when it
    /// is (1, 0), and with firm purchases the inverse and the lot integral
    /// stay exact.
    #[test]
    fn the_glass_link_keeps_the_curve_and_its_integral() {
        for e in [0.25, 0.5, 1.0, 0.7] {
            let c = settings(e).curve();
            let same = c.linked(1.0, 0.0);
            for i in 0..300 {
                let u = f64::from(i) * 0.013;
                assert_eq!(c.price(u).to_bits(), same.price(u).to_bits(), "ε {e} u {u}");
                assert_eq!(
                    c.lot_coefficient(u * 49.06, 3.0, 49.06).unwrap().to_bits(),
                    same.lot_coefficient(u * 49.06, 3.0, 49.06)
                        .unwrap()
                        .to_bits()
                );
            }
        }
        // GLMKT1a: 0.1992 of 0.41 kg/person/year is glass; at the
        // equilibrium the incumbents buy it all (fixed = 1 − elastic).
        let share = 0.1992 / 0.41;
        for (elastic, fixed) in [(1.0 - share, share), (1.0 - share, 0.3 * share), (0.3, 0.9)] {
            let c = settings(0.5).curve().linked(elastic, fixed);
            let mut previous = f64::INFINITY;
            for i in 0..400 {
                let u = f64::from(i) * 0.01;
                let x = c.price(u);
                assert!(x <= previous && x.is_finite());
                assert!((c.residual(x) - u).abs() < 1e-9, "{elastic} {fixed} u {u}");
                previous = x;
            }
            for (before, quantity) in [(0.0, 10.0), (30.0, 25.0), (0.0, 200.0)] {
                let mean = c.lot_coefficient(before, quantity, 49.06).unwrap();
                let n = 20_000;
                let h = quantity / f64::from(n) / 49.06;
                let numeric: f64 = (0..n)
                    .map(|i| c.price(before / 49.06 + (f64::from(i) + 0.5) * h))
                    .sum::<f64>()
                    / f64::from(n);
                assert!((mean - numeric).abs() < 1e-6 * numeric.max(1e-3));
            }
        }
        // At the equilibrium the market still clears at P0.
        let c = settings(0.5).curve().linked(1.0 - share, share);
        assert!((c.price(0.0) - 1.0).abs() < 1e-12);
        // Fewer incumbent glassworks buy less soda ash: a lower price.
        let fewer = settings(0.5).curve().linked(1.0 - share, 0.5 * share);
        assert!(fewer.price(0.0) < 1.0 && fewer.price(0.5) < c.price(0.5));
    }

    /// ECON2b-1: A1's sulfuric acid (ECON2a 2.2) and N1's ammonia.
    fn two_sided() -> [TwoSided; 3] {
        let acid = |p0: f64, outside: f64| TwoSided::new(settings(0.5).curve(), outside / p0);
        [
            acid(30.75, 84.56),
            acid(30.75 + 28.376, 84.56 + 28.376),
            TwoSided::new(settings(0.5).curve(), 1.0),
        ]
    }

    #[test]
    fn a_net_buyer_pays_the_incumbents_then_the_outside_supply() {
        for m in two_sided() {
            assert_eq!(m.price(0.0), 1.0);
            let mut previous = m.price(-30.0);
            assert_eq!(previous, m.outside);
            for i in 0..=6000 {
                let u = -3.0 + f64::from(i) * 0.001;
                let p = m.price(u);
                assert!(p <= previous + 1e-12, "u {u}: {p} > {previous}");
                assert!(p <= m.outside);
                if p < m.outside {
                    // p is the residual demand's inverse.
                    assert!((m.curve.residual(p) - u).abs() < 1e-9, "u {u}");
                }
                previous = p;
            }
            // The switch to the outside supply is continuous.
            let e = m.edge;
            assert!((m.price(e + 1e-12) - m.price(e - 1e-12)).abs() < 1e-9);
        }
        // ECON2a 2.2: in region 1 the incumbents give a buyer 1.397 D0.
        let [acid, _, ammonia] = two_sided();
        assert!((acid.edge + 1.397).abs() < 1e-3, "{}", acid.edge);
        assert_eq!(ammonia.edge, 0.0);
        assert_eq!(ammonia.price(-5.0), 1.0);
    }

    #[test]
    fn a_two_sided_lot_is_paid_the_integral_in_either_direction() {
        for m in two_sided() {
            for (u1, u2) in [
                (0.0, -0.5),
                (0.0, -4.3),
                (-1.0, -2.0),
                (-3.0, -3.5),
                (0.7, -0.9),
                (-2.5, 1.5),
                (0.0, 3.0),
            ] {
                let mean = m.mean(u1, u2).unwrap();
                let n = 40_000;
                let h = (u2 - u1) / f64::from(n);
                let numeric: f64 = (0..n)
                    .map(|i| m.price(u1 + (f64::from(i) + 0.5) * h))
                    .sum::<f64>()
                    / f64::from(n);
                assert!(
                    (mean - numeric).abs() < 1e-5 * numeric.max(1e-3),
                    "{u1} {u2}: {mean} vs {numeric}"
                );
            }
        }
    }

    #[test]
    fn selling_and_buying_back_cannot_gain() {
        for m in two_sided() {
            for (u, du) in [(0.0, 3.0), (0.0, -3.0), (-1.0, 0.8), (0.4, -2.0)] {
                // Out and back along the same curve the same day: no change.
                let out = m.mean(u, u + du).unwrap() * du;
                let back = m.mean(u + du, u).unwrap() * -du;
                assert!((out + back).abs() < 1e-9, "{u} {du}: {out} {back}");
            }
            // Buying one day (from 0 down) and selling the next (from 0 up)
            // never gains: the purchase costs at least the sale's return.
            for q in [0.1, 1.0, 5.0, 40.0] {
                let paid = m.mean(0.0, -q).unwrap() * q;
                let received = m.mean(0.0, q).unwrap() * q;
                assert!(paid >= received - 1e-12, "{q}: {paid} < {received}");
            }
        }
    }

    #[test]
    fn a_two_sided_purchase_split_in_the_same_order_keeps_the_amount() {
        let [m, _, _] = two_sided();
        let (p0, d0) = (30.75, 23.93);
        let total = 150.0;
        let single = p0 * total * m.mean(0.0, -total / d0).unwrap();
        for parts in [2u32, 3, 7, 50] {
            let mut q = 0.0;
            let mut sum = 0.0;
            for _ in 0..parts {
                let lot = total / f64::from(parts);
                sum += p0 * lot * m.mean(-q / d0, -(q + lot) / d0).unwrap();
                q += lot;
            }
            assert!((sum - single).abs() < 1e-6, "{parts}: {sum} vs {single}");
        }
        // The outside share: beyond the incumbents' 1.397 D0.
        let beyond = m.outside_units(0.0, -total / d0) * d0;
        assert!((beyond - (total + m.edge * d0)).abs() < 1e-9);
        assert_eq!(m.outside_units(0.0, -1.0), 0.0);
    }

    #[test]
    fn splitting_a_day_in_the_same_order_keeps_the_amount() {
        let c = settings(0.5).curve();
        let (p0, d0) = (70.74, 49.06);
        let total = 137.0;
        let single = (p0 * total * c.lot_coefficient(0.0, total, d0).unwrap()).floor();
        for parts in [2u32, 3, 7, 50] {
            let mut q = 0.0;
            let mut sum = 0.0;
            for _ in 0..parts {
                let lot = total / f64::from(parts);
                sum += (p0 * lot * c.lot_coefficient(q, lot, d0).unwrap()).floor();
                q += lot;
            }
            // Only the whole-silver floor of each lot differs.
            assert!(
                sum <= single + 1.0 && sum >= single - f64::from(parts),
                "{parts}: {sum} vs {single}"
            );
        }
    }
}
