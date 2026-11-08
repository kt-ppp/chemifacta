//! Provisional game economy, not a model of historical prices or alien diets.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    ChallengeSession, EconomyError, Order, OrderDefinition, OrderState, SaveData, require,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarketSettings {
    pub default_population: u64,
    pub days_per_year: u64,
    pub elasticity: f64,
    pub order_interval_days: u64,
    pub maximum_active_orders: usize,
    pub maximum_order_history: usize,
    pub products: Vec<ProductDemand>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductDemand {
    pub component: String,
    pub kg_per_person_year: f64,
}

impl MarketSettings {
    pub(crate) fn validate(&self) -> Result<(), EconomyError> {
        require(
            (1..=1_000_000_000).contains(&self.default_population)
                && self.days_per_year > 0
                && self.elasticity.is_finite()
                && self.elasticity > 0.0
                && self.order_interval_days > 0
                && (1..=20).contains(&self.maximum_active_orders)
                && self.maximum_order_history <= 100,
            "invalid provisional market settings",
        )?;
        require(
            self.products.len() == 2
                && ["NaCl", "Na2CO3"].into_iter().all(|component| {
                    self.products
                        .iter()
                        .filter(|p| p.component == component)
                        .count()
                        == 1
                })
                && self.products.iter().all(|p| {
                    p.kg_per_person_year.is_finite()
                        && (0.001..=1000.0).contains(&p.kg_per_person_year)
                }),
            "invalid or duplicate product demand",
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Supply {
    today_kg: f64,
    previous_day_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MarketState {
    pub population: u64,
    supply: BTreeMap<String, Supply>,
}

impl MarketState {
    pub fn new(settings: &MarketSettings) -> Self {
        Self {
            population: settings.default_population,
            supply: settings
                .products
                .iter()
                .map(|p| (p.component.clone(), Supply::default()))
                .collect(),
        }
    }
}

/// Public demand/pricing information only; no true material composition or RNG.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketView {
    pub component: String,
    pub population: u64,
    pub demand_kg_per_day: f64,
    pub supplied_today_kg: f64,
    pub supplied_previous_day_kg: f64,
    pub unmet_previous_day_kg: f64,
    pub marginal_price_per_kg: f64,
}

pub(crate) fn views(data: &SaveData) -> Vec<MarketView> {
    let (Some(settings), Some(state)) = (&data.config.market, &data.state.market) else {
        return vec![];
    };
    // Configuration declaration order is stable; never depend on hash iteration.
    settings
        .products
        .iter()
        .map(|p| {
            let demand = daily_demand(settings, state, &p.component);
            let supply = &state.supply[&p.component];
            let base = data
                .config
                .market_prices
                .iter()
                .find(|price| price.component == p.component)
                .expect("validated market price")
                .silver_per_kg;
            MarketView {
                component: p.component.clone(),
                population: state.population,
                demand_kg_per_day: demand,
                supplied_today_kg: supply.today_kg,
                supplied_previous_day_kg: supply.previous_day_kg,
                unmet_previous_day_kg: (demand - supply.previous_day_kg).max(0.0),
                marginal_price_per_kg: base
                    / (1.0
                        + settings.elasticity * (supply.today_kg + supply.previous_day_kg)
                            / demand),
            }
        })
        .collect()
}

fn daily_demand(settings: &MarketSettings, state: &MarketState, component: &str) -> f64 {
    let annual = settings
        .products
        .iter()
        .find(|p| p.component == component)
        .expect("validated demand")
        .kg_per_person_year;
    state.population as f64 * annual / settings.days_per_year as f64
}

/// Integrate P(s) = P0/(1 + elasticity*s/demand) over the entire sale.
/// Including the candidate lot prevents avoiding price collapse with one large
/// transaction. Splitting lots changes only measurement/whole-silver rounding.
pub(crate) fn price_coefficient(
    data: &SaveData,
    component: &str,
    quantity: f64,
) -> Result<f64, EconomyError> {
    let (Some(settings), Some(state)) = (&data.config.market, &data.state.market) else {
        return Ok(1.0);
    };
    let demand = daily_demand(settings, state, component);
    let supply = &state.supply[component];
    let pressure = 1.0 + settings.elasticity * (supply.today_kg + supply.previous_day_kg) / demand;
    let x = settings.elasticity * quantity / demand / pressure;
    let factor = if x == 0.0 {
        1.0 / pressure
    } else {
        x.ln_1p() / x / pressure
    };
    require(
        factor.is_finite() && (0.0..=1.0).contains(&factor),
        "invalid market pressure",
    )?;
    Ok(factor)
}

pub(crate) fn record_supply(
    data: &mut SaveData,
    component: &str,
    quantity: f64,
) -> Result<(), EconomyError> {
    if let Some(state) = &mut data.state.market {
        require(
            quantity.is_finite() && quantity >= 0.0,
            "invalid market supply",
        )?;
        let supply = state
            .supply
            .get_mut(component)
            .ok_or_else(|| EconomyError::UnknownPrice(component.into()))?;
        let total = supply.today_kg + quantity;
        require(total.is_finite(), "market supply overflow")?;
        supply.today_kg = total;
    }
    Ok(())
}

pub(crate) fn advance(data: &mut SaveData) -> Result<(), EconomyError> {
    let Some(state) = &mut data.state.market else {
        return Ok(());
    };
    for supply in state.supply.values_mut() {
        supply.previous_day_kg = supply.today_kg;
        supply.today_kg = 0.0;
    }
    let settings = data
        .config
        .market
        .as_ref()
        .expect("market state has settings");
    if !(data.state.day - 1).is_multiple_of(settings.order_interval_days)
        || data
            .state
            .orders
            .iter()
            .filter(|o| matches!(o.state, OrderState::Offered | OrderState::Accepted))
            .count()
            >= settings.maximum_active_orders
    {
        return Ok(());
    }
    let candidates: Vec<_> = views(data)
        .into_iter()
        .filter(|v| v.unmet_previous_day_kg >= v.demand_kg_per_day * 0.2)
        .collect();
    if candidates.is_empty() {
        return Ok(());
    }
    let draw = mix(data.state.generator.seed ^ mix(data.state.day));
    let candidate = &candidates[(draw % candidates.len() as u64) as usize];
    let definition = generated_definition(data.state.day, draw, candidate, data)?;
    let session = ChallengeSession::new(definition.inspection_definition()?, draw)?;
    data.state.orders.push(Order {
        definition,
        state: OrderState::Offered,
        accepted_day: None,
        deadline_day: None,
        session,
    });
    // Preserve both authored initial requests forever. Bound only generated,
    // inactive history; active offers keep the usual accept-relative deadline.
    let maximum_history = settings.maximum_order_history;
    let mut history = data
        .state
        .orders
        .iter()
        .filter(|o| {
            generated(data, o) && !matches!(o.state, OrderState::Offered | OrderState::Accepted)
        })
        .count();
    let initial_ids: Vec<_> = data.definitions.iter().map(|d| d.id.as_str()).collect();
    data.state.orders.retain(|o| {
        if !initial_ids.contains(&o.definition.id.as_str())
            && !matches!(o.state, OrderState::Offered | OrderState::Accepted)
            && history > maximum_history
        {
            history -= 1;
            false
        } else {
            true
        }
    });
    Ok(())
}

fn generated(data: &SaveData, order: &Order) -> bool {
    !data.definitions.iter().any(|d| d.id == order.definition.id)
}

fn generated_definition(
    day: u64,
    draw: u64,
    v: &MarketView,
    data: &SaveData,
) -> Result<OrderDefinition, EconomyError> {
    let shortage_fraction = v.unmet_previous_day_kg / v.demand_kg_per_day;
    // More unmet demand means a larger lot, stricter quality, longer deadline,
    // and higher per-kg premium. All coefficients are game settings (S2_1.md).
    let coverage_days = 1.0 + 2.0 * shortage_fraction;
    let quantity = (v.unmet_previous_day_kg * coverage_days).ceil();
    let deadline = 14 + (quantity / v.demand_kg_per_day * 7.0).ceil() as u64;
    use crate::saved;
    use chemifacta_core::saved_text::fill;
    let (client, title, request, base_quality) = if v.component == "NaCl" {
        (
            saved::CLIENT_SALT_GUILD,
            saved::ORDER_SALT_TITLE,
            saved::ORDER_SALT_REQUEST,
            97,
        )
    } else {
        let clients = [saved::CLIENT_GLASS_GUILD, saved::CLIENT_SOAP_GUILD];
        let client = clients[((draw >> 32) % clients.len() as u64) as usize];
        (
            client,
            saved::ORDER_SODA_TITLE,
            saved::ORDER_SODA_REQUEST,
            95,
        )
    };
    let quality = base_quality + (2.0 * shortage_fraction).floor() as u64;
    let base_price = data
        .config
        .market_prices
        .iter()
        .find(|p| p.component == v.component)
        .expect("validated market price")
        .silver_per_kg;
    let reward = crate::rounded_cost(quantity * base_price * (1.1 + 0.4 * shortage_fraction))?;
    let id = format!("demand-{day}-{}", v.component);
    require(
        !data.state.orders.iter().any(|o| o.definition.id == id),
        "generated order ID collision",
    )?;
    let definition = OrderDefinition {
        id,
        client: client.into(),
        title: fill(title, &[("client", client)]),
        request: fill(
            request,
            &[
                ("client", client),
                ("quantity", &format!("{quantity:.0} kg")),
                ("deadline", &deadline.to_string()),
                ("quality", &format!("{quality}%")),
            ],
        ),
        component: v.component.clone(),
        minimum_mass_fraction: quality as f64 / 100.0,
        minimum_mass_kg: quantity,
        quality_condition: fill(
            saved::ORDER_QUALITY_CONDITION,
            &[
                ("component", &v.component),
                ("quality", &quality.to_string()),
            ],
        ),
        quantity_condition: fill(
            saved::ORDER_QUANTITY_CONDITION,
            &[("quantity", &format!("{quantity:.0}"))],
        ),
        deadline_days: deadline,
        reward,
    };
    definition.validate()?;
    Ok(definition)
}

/// SplitMix64 finalizer: fixed wrapping integer operations, no ambient RNG.
fn mix(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}
