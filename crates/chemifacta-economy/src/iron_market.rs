//! MET1d-2: pig iron in ECON1b's model A (docs/process/IRON1a.md decision,
//! docs/process/MET1d-2.md). Every city market buys pig iron by weight at a
//! price set each day by the residual demand against its incumbent
//! suppliers, here two bands (the city's local charcoal furnaces and the
//! imports that arrive there), each with its own capacity and cost band:
//! S(x) = Σ kᵢ clamp((x − aᵢ)/(bᵢ − aᵢ), 0, 1), D(x) = x^(−ε), and a lot is
//! paid P0 · D0 · ∫ x(u) du over the lot (ECON1a decision 3), as soda ash.
//! The settings are captured by `AdoptPigIronMarket` (replayed), so a save
//! never reads new defaults. No market keeps stock; the buyers consume all.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    EconomyError, SaveData, require,
    residual::{SEARCH_STEPS, demand_primitive, pow_neg, root_neg},
};

pub const COMPONENT: &str = "pig_iron";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncumbentBand {
    pub name: String,
    /// K / D0 of the band.
    pub capacity_ratio: f64,
    pub cost_low_ratio: f64,
    pub cost_high_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PigIronSettings {
    pub reference_price_per_kg: f64,
    pub kg_per_person_year: f64,
    pub elasticity: f64,
    pub bands: Vec<IncumbentBand>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    schema_version: u32,
    reference_price_per_kg: f64,
    kg_per_person_year: f64,
    elasticity: f64,
    bands: Vec<IncumbentBand>,
}

impl PigIronSettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let file: SettingsFile =
            toml::from_str(include_str!("../../../data/economy/pig-iron.toml"))
                .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        require(file.schema_version == 1, "pig iron settings schema")?;
        let settings = Self {
            reference_price_per_kg: file.reference_price_per_kg,
            kg_per_person_year: file.kg_per_person_year,
            elasticity: file.elasticity,
            bands: file.bands,
        };
        settings.validate()?;
        Ok(settings)
    }

    pub(crate) fn validate(&self) -> Result<(), EconomyError> {
        require(
            self.reference_price_per_kg.is_finite()
                && (0.001..=10_000.0).contains(&self.reference_price_per_kg)
                && self.kg_per_person_year.is_finite()
                && (0.001..=1000.0).contains(&self.kg_per_person_year)
                && self.elasticity.is_finite()
                && (0.05..=5.0).contains(&self.elasticity)
                && (1..=4).contains(&self.bands.len())
                && self.bands.iter().all(|b| {
                    b.capacity_ratio.is_finite()
                        && (0.01..=100.0).contains(&b.capacity_ratio)
                        && b.cost_low_ratio.is_finite()
                        && b.cost_high_ratio.is_finite()
                        && 0.01 <= b.cost_low_ratio
                        && b.cost_low_ratio + 0.01 <= b.cost_high_ratio
                        && b.cost_high_ratio <= 100.0
                }),
            "invalid pig iron market settings",
        )
    }

    pub(crate) fn curve(&self) -> Curve {
        Curve::of(self.elasticity, &self.bands)
    }

    /// Σ K / D0.
    pub fn capacity_ratio(&self) -> f64 {
        self.bands.iter().map(|b| b.capacity_ratio).sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Band {
    capacity: f64,
    center: f64,
    width: f64,
}

impl Band {
    fn position(&self, x: f64) -> f64 {
        0.5 + (x - self.center) / self.width
    }
    fn floor(&self) -> f64 {
        self.center - 0.5 * self.width
    }
    fn top(&self) -> f64 {
        self.center + 0.5 * self.width
    }
}

/// The residual demand of one market with several incumbent bands.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Curve {
    elasticity: f64,
    bands: Vec<Band>,
    /// ECON4d: the new method's band (None: the curve is exactly the one before).
    extra: Option<crate::new_method::NewBand>,
}

impl Curve {
    /// CER1d: the curve of any model-A item with incumbent bands (pig iron,
    /// glass, lime).
    pub(crate) fn of(elasticity: f64, bands: &[IncumbentBand]) -> Self {
        Self {
            elasticity,
            bands: bands
                .iter()
                .map(|b| Band {
                    capacity: b.capacity_ratio,
                    // As soda ash: centre and width, so that bands centred on
                    // 1 clear the market at P0 without a rounding residue.
                    center: 0.5 * (b.cost_low_ratio + b.cost_high_ratio),
                    width: b.cost_high_ratio - b.cost_low_ratio,
                })
                .collect(),
            extra: None,
        }
    }

    /// ECON4d: the curve with the new method's band added to the supply.
    pub(crate) fn with_new_method(self, extra: Option<crate::new_method::NewBand>) -> Self {
        Self { extra, ..self }
    }

    /// Incumbent output at price x, per D0.
    pub(crate) fn incumbent_supply(&self, x: f64) -> f64 {
        self.bands
            .iter()
            .map(|b| b.capacity * b.position(x).clamp(0.0, 1.0))
            .sum()
    }

    fn capacity(&self) -> f64 {
        self.bands.iter().map(|b| b.capacity).sum()
    }

    /// Share of the incumbents' whole capacity running at price x.
    pub(crate) fn utilization(&self, x: f64) -> f64 {
        self.incumbent_supply(x) / self.capacity()
    }

    fn residual(&self, x: f64) -> f64 {
        match self.extra {
            None => pow_neg(x, self.elasticity) - self.incumbent_supply(x),
            Some(band) => pow_neg(x, self.elasticity) - self.incumbent_supply(x) - band.supply(x),
        }
    }

    fn floor(&self) -> f64 {
        let floor = self
            .bands
            .iter()
            .map(Band::floor)
            .fold(f64::INFINITY, f64::min);
        match self.extra {
            None => floor,
            Some(band) => floor.min(band.floor()),
        }
    }

    /// x(u), nonincreasing in u ≥ 0.
    pub(crate) fn price(&self, u: f64) -> f64 {
        let floor = self.floor();
        if u >= pow_neg(floor, self.elasticity) {
            return root_neg(u, self.elasticity);
        }
        let top = self.bands.iter().map(Band::top).fold(0.0, f64::max);
        let (top, capacity) = match self.extra {
            None => (top, self.capacity()),
            Some(band) => (top.max(band.top()), self.capacity() + band.capacity),
        };
        let mut lo = floor;
        let mut hi = 2.0 * top.max(root_neg(capacity, self.elasticity));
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

    /// ∫ R dx (only differences are used).
    fn primitive_of_residual(&self, x: f64) -> f64 {
        let incumbents: f64 = self
            .bands
            .iter()
            .map(|b| {
                let g = b.position(x);
                b.capacity
                    * if g <= 0.0 {
                        0.0
                    } else if g < 1.0 {
                        0.5 * b.width * g * g
                    } else {
                        b.width * (g - 0.5)
                    }
            })
            .sum();
        let base = demand_primitive(x, self.elasticity) - incumbents;
        match self.extra {
            None => base,
            Some(band) => base - band.primitive(x),
        }
    }

    fn revenue(&self, u: f64, g0: f64) -> f64 {
        if u == 0.0 {
            return 0.0;
        }
        let x = self.price(u);
        u * x + (g0 - self.primitive_of_residual(x))
    }

    /// The mean of x over a lot of `quantity` kg after `before` kg of the day.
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
            "invalid pig iron market quantity",
        )?;
        let (u1, u2) = (before / demand, (before + quantity) / demand);
        let start = self.price(u1);
        if quantity == 0.0 || u2 == u1 {
            return Ok(start);
        }
        let g0 = self.primitive_of_residual(self.price(0.0));
        let end = self.price(u2);
        let mean = (self.revenue(u2, g0) - self.revenue(u1, g0)) * demand / quantity;
        let mean = mean.clamp(end.min(start), end.max(start));
        require(
            mean.is_finite() && mean >= 0.0,
            "invalid pig iron market price",
        )?;
        Ok(mean)
    }
}

/// One city's pig iron day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PigIronDay {
    pub(crate) today_kg: f64,
    pub(crate) previous_day_kg: f64,
    pub(crate) incumbent_utilization_previous_day: f64,
    /// Pig iron the player sold since the market started (all consumed).
    pub(crate) consumed_kg: f64,
}

impl PigIronDay {
    fn opened(curve: &Curve) -> Self {
        Self {
            today_kg: 0.0,
            previous_day_kg: 0.0,
            incumbent_utilization_previous_day: curve.utilization(curve.price(0.0)),
            consumed_kg: 0.0,
        }
    }
}

/// Model A of pig iron in a save (inside the founding market's state).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PigIronMarkets {
    pub(crate) settings: PigIronSettings,
    pub(crate) adopted_day: u64,
    /// City markets by planet region (1 = the founding city).
    pub(crate) markets: BTreeMap<u32, PigIronDay>,
}

/// What a city's pig iron market shows (public numbers only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PigIronView {
    pub region: u32,
    pub population: u64,
    pub reference_price_per_kg: f64,
    pub demand_kg_per_day: f64,
    pub supplied_today_kg: f64,
    pub marginal_price_per_kg: f64,
    pub incumbent_capacity_kg_per_day: f64,
    pub incumbent_supply_previous_day_kg: f64,
    pub incumbent_utilization_previous_day: f64,
    pub consumed_kg: f64,
}

fn markets(data: &SaveData) -> Option<&PigIronMarkets> {
    data.state.market.as_ref()?.pig_iron.as_ref()
}

fn population(data: &SaveData, region: u32) -> Option<u64> {
    if region == 1 {
        data.state.market.as_ref().map(|m| m.population)
    } else {
        data.state
            .cities
            .get(&region)
            .map(|c| c.settings.population)
    }
}

fn demand(data: &SaveData, settings: &PigIronSettings, region: u32) -> Result<f64, EconomyError> {
    let days = data
        .config
        .market
        .as_ref()
        .ok_or_else(|| EconomyError::Invalid("the pig iron market needs the demand model".into()))?
        .days_per_year;
    let people = population(data, region)
        .ok_or_else(|| EconomyError::Invalid(format!("no city market in region {region}")))?;
    Ok(people as f64 * settings.kg_per_person_year / days as f64)
}

pub(crate) fn adopted(data: &SaveData) -> bool {
    markets(data).is_some()
}

/// Start the model in every city market open today (one replayed command).
pub(crate) fn adopt(data: &mut SaveData, settings: PigIronSettings) -> Result<(), EconomyError> {
    settings.validate()?;
    require(
        data.config.market.is_some(),
        "the pig iron market needs the demand model",
    )?;
    let curve = settings.curve();
    let state = data.state.market.as_mut().ok_or_else(|| {
        EconomyError::Invalid("the pig iron market needs the demand model".into())
    })?;
    require(state.pig_iron.is_none(), "the pig iron market has started")?;
    let mut days = BTreeMap::from([(1, PigIronDay::opened(&curve))]);
    for region in data.state.cities.keys() {
        days.insert(*region, PigIronDay::opened(&curve));
    }
    let day = data.state.day;
    data.state.market.as_mut().expect("checked above").pig_iron = Some(PigIronMarkets {
        settings,
        adopted_day: day + 1,
        markets: days,
    });
    Ok(())
}

/// A newly opened city joins at its equilibrium.
pub(crate) fn open_city(data: &mut SaveData, region: u32) {
    if let Some(m) = data.state.market.as_mut().and_then(|m| m.pig_iron.as_mut()) {
        let curve = m.settings.curve();
        m.markets
            .entry(region)
            .or_insert_with(|| PigIronDay::opened(&curve));
    }
}

pub(crate) fn view(data: &SaveData, region: u32) -> Result<Option<PigIronView>, EconomyError> {
    let Some(m) = markets(data) else {
        return Ok(None);
    };
    let Some(day) = m.markets.get(&region) else {
        return Ok(None);
    };
    let d0 = demand(data, &m.settings, region)?;
    let curve = m.settings.curve();
    let capacity = m.settings.capacity_ratio() * d0;
    Ok(Some(PigIronView {
        region,
        population: population(data, region).unwrap_or(0),
        reference_price_per_kg: m.settings.reference_price_per_kg,
        demand_kg_per_day: d0,
        supplied_today_kg: day.today_kg,
        marginal_price_per_kg: m.settings.reference_price_per_kg * curve.price(day.today_kg / d0),
        incumbent_capacity_kg_per_day: capacity,
        incumbent_supply_previous_day_kg: day.incumbent_utilization_previous_day * capacity,
        incumbent_utilization_previous_day: day.incumbent_utilization_previous_day,
        consumed_kg: day.consumed_kg,
    }))
}

/// (P0, the lot's mean coefficient) of selling `kg` today in `region`.
pub(crate) fn quote(data: &SaveData, region: u32, kg: f64) -> Result<(f64, f64), EconomyError> {
    let m = markets(data)
        .ok_or_else(|| EconomyError::Invalid("the pig iron market has not started".into()))?;
    let day = m
        .markets
        .get(&region)
        .ok_or_else(|| EconomyError::Invalid(format!("no city market in region {region}")))?;
    require(kg.is_finite() && kg > 0.0, "invalid pig iron quantity")?;
    let d0 = demand(data, &m.settings, region)?;
    let coefficient = m.settings.curve().lot_coefficient(day.today_kg, kg, d0)?;
    Ok((m.settings.reference_price_per_kg, coefficient))
}

pub(crate) fn record_sale(data: &mut SaveData, region: u32, kg: f64) -> Result<(), EconomyError> {
    let day = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.pig_iron.as_mut())
        .and_then(|m| m.markets.get_mut(&region))
        .ok_or_else(|| EconomyError::Invalid("the pig iron market has not started".into()))?;
    day.today_kg += kg;
    day.consumed_kg += kg;
    require(day.today_kg.is_finite(), "pig iron supply overflow")
}

/// End of a city's day: the incumbents' run at the day's last price, then a
/// new day.
pub(crate) fn close_day(data: &mut SaveData, region: u32) -> Result<(), EconomyError> {
    let Some(m) = markets(data) else {
        return Ok(());
    };
    if !m.markets.contains_key(&region) {
        return Ok(());
    }
    let d0 = demand(data, &m.settings, region)?;
    let curve = m.settings.curve();
    let m = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.pig_iron.as_mut())
        .expect("checked above");
    let day = m.markets.get_mut(&region).expect("checked above");
    day.incumbent_utilization_previous_day = curve.utilization(curve.price(day.today_kg / d0));
    day.previous_day_kg = day.today_kg;
    day.today_kg = 0.0;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_bands_clear_at_the_reference_price() {
        let s = PigIronSettings::bundled().unwrap();
        let c = s.curve();
        assert_eq!(c.price(0.0), 1.0);
        // Local 1.5 D0 and imports 0.5 D0, each half running: D0 at P0.
        assert_eq!(c.incumbent_supply(1.0), 1.0);
        assert_eq!(c.utilization(1.0), 0.5);
        // Below every band's floor (0.65 P0) the incumbents stop.
        assert!(c.incumbent_supply(0.65).abs() < 1e-12);
        assert_eq!(c.incumbent_supply(0.6), 0.0);
        assert!((c.incumbent_supply(1.35) - 2.0).abs() < 1e-12);
        // The imports stop below 0.80 P0, the local furnaces below 0.65 P0.
        let x = c.price(0.3);
        assert!(x < 1.0 && x > 0.65);
        let mut previous = 1.0;
        for i in 1..300 {
            let u = f64::from(i) * 0.01;
            let x = c.price(u);
            assert!(x <= previous);
            assert!((c.residual(x) - u).abs() < 1e-9, "{u}");
            previous = x;
        }
    }

    #[test]
    fn a_lot_is_paid_the_integral_and_splitting_keeps_it() {
        let c = PigIronSettings::bundled().unwrap().curve();
        let d0 = 493.15;
        for (before, quantity) in [(0.0, 100.0), (200.0, 300.0), (0.0, 1500.0)] {
            let mean = c.lot_coefficient(before, quantity, d0).unwrap();
            let n = 20_000;
            let h = quantity / f64::from(n) / d0;
            let numeric: f64 = (0..n)
                .map(|i| c.price(before / d0 + (f64::from(i) + 0.5) * h))
                .sum::<f64>()
                / f64::from(n);
            assert!((mean - numeric).abs() < 1e-6, "{before} {quantity}");
        }
        let whole = 700.0 * c.lot_coefficient(0.0, 700.0, d0).unwrap();
        let parts: f64 = (0..7)
            .map(|i| 100.0 * c.lot_coefficient(100.0 * f64::from(i), 100.0, d0).unwrap())
            .sum();
        assert!((whole - parts).abs() < 1e-9 * whole);
    }
}
