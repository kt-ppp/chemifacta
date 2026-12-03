//! MET2a-2: cement copper sold to an outside refiner. A reference price per kg
//! of a cement copper of the reference copper share, paid in proportion to the
//! copper the lot holds (a wetter or poorer cake is paid less per kg); it falls
//! linearly with the day's sales up to a daily cap; no population demand. A lot is paid the integral of the price over the lot, so selling it
//! in parts gives the same money (the same rule as the pig iron lot).
//! Settings: data/economy/cement-copper.toml (all [推算] / [暫定]).
use serde::{Deserialize, Serialize};

use crate::{EconomyError, SaveData, require};

pub const COMPONENT: &str = "cement_copper";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopperSaleSettings {
    /// Silver per kg of a cement copper holding `reference_copper_fraction` copper.
    pub reference_price_per_kg: f64,
    pub daily_cap_kg: f64,
    pub slope: f64,
    /// The copper share (by mass) the reference price is for [推算]. A command
    /// recorded before this field existed replays with the default.
    #[serde(default = "default_reference_copper_fraction")]
    pub reference_copper_fraction: f64,
}

/// The cement copper's copper share the first version of the price assumed.
fn default_reference_copper_fraction() -> f64 {
    0.75
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    schema_version: u32,
    reference_price_per_kg: f64,
    daily_cap_kg: f64,
    slope: f64,
    reference_copper_fraction: f64,
}

impl CopperSaleSettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let file: SettingsFile =
            toml::from_str(include_str!("../../../data/economy/cement-copper.toml"))
                .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        require(file.schema_version == 1, "cement copper settings schema")?;
        let settings = Self {
            reference_price_per_kg: file.reference_price_per_kg,
            daily_cap_kg: file.daily_cap_kg,
            slope: file.slope,
            reference_copper_fraction: file.reference_copper_fraction,
        };
        settings.validate()?;
        Ok(settings)
    }

    pub fn validate(&self) -> Result<(), EconomyError> {
        require(
            self.reference_price_per_kg.is_finite()
                && (0.001..=10_000.0).contains(&self.reference_price_per_kg)
                && self.daily_cap_kg.is_finite()
                && (1.0..=1.0e9).contains(&self.daily_cap_kg)
                && self.slope.is_finite()
                && (0.0..1.0).contains(&self.slope)
                && self.reference_copper_fraction.is_finite()
                && (0.1..=1.0).contains(&self.reference_copper_fraction),
            "invalid cement copper sale settings",
        )
    }
}

/// The sales of the current day, kept in the market state (a new day starts
/// at zero).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopperSales {
    pub day: u64,
    pub sold_kg: f64,
}

impl CopperSales {
    fn today(&self, day: u64) -> f64 {
        if self.day == day { self.sold_kg } else { 0.0 }
    }
}

fn sold_today(data: &SaveData) -> f64 {
    data.state
        .market
        .as_ref()
        .and_then(|m| m.cement_copper.as_ref())
        .map_or(0.0, |s| s.today(data.state.day))
}

/// Kilograms the refiner still takes today.
pub(crate) fn room_kg(data: &SaveData, settings: &CopperSaleSettings) -> f64 {
    (settings.daily_cap_kg - sold_today(data)).max(0.0)
}

/// (the lot's price per kg, the lot's mean coefficient) of selling `kg` of a
/// cement copper holding `copper_fraction` copper today. The price per kg is
/// the reference price in proportion to the copper share
/// (`P0 * copper_fraction / reference_copper_fraction`: the refiner pays for the
/// copper in the lot); the coefficient at the middle of the lot,
/// `1 - slope (q + kg/2) / cap`, is exact for a linear price.
pub(crate) fn quote(
    data: &SaveData,
    settings: &CopperSaleSettings,
    kg: f64,
    copper_fraction: f64,
) -> Result<(f64, f64), EconomyError> {
    require(kg.is_finite() && kg > 0.0, "invalid cement copper quantity")?;
    require(
        copper_fraction.is_finite() && copper_fraction > 0.0 && copper_fraction <= 1.0,
        "invalid cement copper share",
    )?;
    let q0 = sold_today(data);
    require(
        q0 + kg <= settings.daily_cap_kg * (1.0 + 1e-12),
        "cement copper is over the refiner's daily cap",
    )?;
    let mid = q0 + kg / 2.0;
    Ok((
        settings.reference_price_per_kg * copper_fraction / settings.reference_copper_fraction,
        1.0 - settings.slope * mid / settings.daily_cap_kg,
    ))
}

pub(crate) fn record_sale(data: &mut SaveData, kg: f64) -> Result<(), EconomyError> {
    let day = data.state.day;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("the market has no demand model".into()))?;
    let sold = market
        .cement_copper
        .get_or_insert_with(CopperSales::default)
        .today(day)
        + kg;
    require(sold.is_finite(), "cement copper sales overflow")?;
    market.cement_copper = Some(CopperSales { day, sold_kg: sold });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_settings_are_valid_and_the_price_falls() {
        let s = CopperSaleSettings::bundled().unwrap();
        assert!((s.reference_price_per_kg - 34.0).abs() < 1e-12);
        assert!(s.slope > 0.0 && s.slope < 1.0);
    }
}
