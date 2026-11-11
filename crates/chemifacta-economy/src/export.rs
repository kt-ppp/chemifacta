//! SX1 merchant contracts, separate from regional demand and its price curve.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{EconomyConfig, EconomyError, SaveData, require};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportSettings {
    pub products: Vec<ExportProduct>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportProduct {
    pub component: String,
    pub remote_price_per_kg: f64,
    pub remote_freight_per_kg: f64,
    pub merchant_margin_per_kg: f64,
    /// Measured dry requested-component kg contracted per accounting month.
    pub monthly_cap_kg: f64,
}

impl ExportProduct {
    pub fn price_per_kg(&self) -> f64 {
        self.remote_price_per_kg - self.remote_freight_per_kg - self.merchant_margin_per_kg
    }
}

impl ExportSettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        Ok(toml::from_str(include_str!(
            "../../../data/economy/exports.toml"
        ))?)
    }

    pub fn validate(&self, config: &EconomyConfig) -> Result<(), EconomyError> {
        let mut components = BTreeSet::new();
        require(!self.products.is_empty(), "missing export products")?;
        for p in &self.products {
            let regional = config
                .market_prices
                .iter()
                .find(|v| v.component == p.component);
            // BAL6 P9: the freight follows the planet's routes, so the price
            // may be zero or below: the merchant then does not buy
            // (`EconomyError::ExportNotBought`).
            require(
                components.insert(&p.component)
                    && regional.is_some_and(|v| p.price_per_kg() < v.silver_per_kg)
                    && p.price_per_kg().is_finite()
                    && [
                        p.remote_price_per_kg,
                        p.remote_freight_per_kg,
                        p.merchant_margin_per_kg,
                        p.monthly_cap_kg,
                    ]
                    .into_iter()
                    .all(|n| n.is_finite() && n > 0.0),
                "invalid export price/cap or duplicate product",
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportView {
    pub component: String,
    pub remote_price_per_kg: f64,
    pub remote_freight_per_kg: f64,
    pub merchant_margin_per_kg: f64,
    pub export_price_per_kg: f64,
    pub monthly_cap_kg: f64,
    pub committed_this_month_kg: f64,
    pub remaining_kg: f64,
    pub month_start_day: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportState {
    settings: ExportSettings,
    month_start_day: u64,
    committed: BTreeMap<String, f64>,
}

impl ExportState {
    /// A city merchant's contract state opened today (W3 city markets).
    pub(crate) fn opened(settings: ExportSettings, data: &SaveData) -> Self {
        Self {
            settings,
            month_start_day: month_start(data),
            committed: BTreeMap::new(),
        }
    }
}

fn product_views(state: &ExportState, month_start_day: u64) -> Vec<ExportView> {
    state
        .settings
        .products
        .iter()
        .map(|p| {
            let used = state.committed.get(&p.component).copied().unwrap_or(0.0);
            ExportView {
                component: p.component.clone(),
                remote_price_per_kg: p.remote_price_per_kg,
                remote_freight_per_kg: p.remote_freight_per_kg,
                merchant_margin_per_kg: p.merchant_margin_per_kg,
                export_price_per_kg: p.price_per_kg(),
                monthly_cap_kg: p.monthly_cap_kg,
                committed_this_month_kg: used,
                remaining_kg: (p.monthly_cap_kg - used).max(0.0),
                month_start_day,
            }
        })
        .collect()
}

/// The merchant of `region`'s city (W3); capacity is that city's own.
pub(crate) fn city_views(data: &SaveData, region: u32) -> Result<Vec<ExportView>, EconomyError> {
    Ok(product_views(
        &crate::market::city(data, region)?.exports,
        month_start(data),
    ))
}

pub(crate) fn city_view(
    data: &SaveData,
    region: u32,
    component: &str,
) -> Result<ExportView, EconomyError> {
    city_views(data, region)?
        .into_iter()
        .find(|v| v.component == component)
        .ok_or_else(|| EconomyError::UnknownPrice(component.into()))
}

pub(crate) fn city_reserve(
    data: &mut SaveData,
    region: u32,
    component: &str,
    quantity: f64,
) -> Result<(), EconomyError> {
    let v = city_view(data, region, component)?;
    check_capacity(&v, quantity)?;
    let city = data
        .state
        .cities
        .get_mut(&region)
        .ok_or_else(|| EconomyError::Invalid(format!("no city market in region {region}")))?;
    *city.exports.committed.entry(component.into()).or_default() += quantity;
    Ok(())
}

pub(crate) fn settings(data: &SaveData) -> ExportSettings {
    data.state
        .exports
        .as_ref()
        .map(|s| s.settings.clone())
        .unwrap_or_else(|| ExportSettings::bundled().expect("bundled export TOML"))
}

fn month_start(data: &SaveData) -> u64 {
    (data.state.day - 1) / data.config.days_per_month * data.config.days_per_month + 1
}

pub(crate) fn views(data: &SaveData) -> Vec<ExportView> {
    settings(data)
        .products
        .iter()
        .map(|p| {
            let used = data
                .state
                .exports
                .as_ref()
                .and_then(|s| s.committed.get(&p.component))
                .copied()
                .unwrap_or(0.0);
            ExportView {
                component: p.component.clone(),
                remote_price_per_kg: p.remote_price_per_kg,
                remote_freight_per_kg: p.remote_freight_per_kg,
                merchant_margin_per_kg: p.merchant_margin_per_kg,
                export_price_per_kg: p.price_per_kg(),
                monthly_cap_kg: p.monthly_cap_kg,
                committed_this_month_kg: used,
                remaining_kg: (p.monthly_cap_kg - used).max(0.0),
                month_start_day: month_start(data),
            }
        })
        .collect()
}

pub(crate) fn view(data: &SaveData, component: &str) -> Result<ExportView, EconomyError> {
    let settings = settings(data);
    settings.validate(&data.config)?;
    views(data)
        .into_iter()
        .find(|v| v.component == component)
        .ok_or_else(|| EconomyError::UnknownPrice(component.into()))
}

pub(crate) fn configure(data: &mut SaveData, settings: ExportSettings) -> Result<(), EconomyError> {
    settings.validate(&data.config)?;
    // Changing price or capacity never creates a second allowance this month.
    if let Some(state) = &data.state.exports {
        for (component, used) in &state.committed {
            require(
                settings
                    .products
                    .iter()
                    .any(|p| &p.component == component && p.monthly_cap_kg >= *used),
                "new export settings cannot remove committed capacity",
            )?;
        }
    }
    let start = month_start(data);
    let state = data.state.exports.get_or_insert_with(|| ExportState {
        settings: settings.clone(),
        month_start_day: start,
        committed: BTreeMap::new(),
    });
    state.settings = settings;
    Ok(())
}

pub(crate) fn reserve(
    data: &mut SaveData,
    component: &str,
    quantity: f64,
) -> Result<(), EconomyError> {
    let v = view(data, component)?;
    check_capacity(&v, quantity)?;
    let state = data
        .state
        .exports
        .as_mut()
        .expect("export settings captured by command");
    *state.committed.entry(component.into()).or_default() += quantity;
    Ok(())
}

pub(crate) fn check_capacity(v: &ExportView, quantity: f64) -> Result<(), EconomyError> {
    require(
        quantity.is_finite() && quantity >= 0.0,
        "invalid export quantity",
    )?;
    // BAL6 P9: freight to the remote market eats the whole price.
    if v.export_price_per_kg <= 0.0 {
        return Err(EconomyError::ExportNotBought {
            component: v.component.clone(),
            export_price_per_kg: v.export_price_per_kg,
        });
    }
    if quantity > v.remaining_kg {
        return Err(EconomyError::ExportCapacity {
            component: v.component.clone(),
            monthly_cap_kg: v.monthly_cap_kg,
            remaining_kg: v.remaining_kg,
        });
    }
    Ok(())
}

pub(crate) fn advance(data: &mut SaveData) {
    let start = month_start(data);
    if let Some(state) = &mut data.state.exports
        && state.month_start_day != start
    {
        state.month_start_day = start;
        state.committed.clear();
    }
    // Every city merchant renews its monthly contracts on the same day.
    for city in data.state.cities.values_mut() {
        if city.exports.month_start_day != start {
            city.exports.month_start_day = start;
            city.exports.committed.clear();
        }
    }
}
