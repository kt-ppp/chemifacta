//! MET3b-2: the mint's purchase of silver bullion and of the gold of a doré
//! (data/economy/precious-metals.toml `[mint]`). The silver is paid at the currency's parity
//! (`silver_parity_per_kg`, the one datum the copper trade also reads) times the price ratio; the
//! gold at the mint parity of ELEC2a. The mint of a region coins at most a share of the region's
//! people a day (a hard cap on the silver of the day, no fall of the price); what it does not take
//! stays with the player.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{EconomyError, SaveData, require};

pub const COMPONENT: &str = "silver_bullion";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mint {
    price_ratio: f64,
    max_grams_per_person_year: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    #[allow(dead_code)]
    currency: toml::Value,
    mint: Mint,
}

/// The mint's settings, captured by the replayed command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MintSettings {
    /// Silver (the currency) per kg of fine silver and of gold.
    pub silver_per_kg_silver: f64,
    pub gold_per_kg_gold: f64,
    /// The most silver a person's share of the region may coin a year, kg.
    pub max_kg_per_person_year: f64,
}

impl MintSettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let f: File = toml::from_str(include_str!("../../../data/economy/precious-metals.toml"))
            .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        require(f.schema_version == 1, "precious metals schema")?;
        let s = Self {
            silver_per_kg_silver: crate::silver_parity_per_kg()? * f.mint.price_ratio,
            gold_per_kg_gold: crate::copper_trade::gold_parity_per_kg()? * f.mint.price_ratio,
            max_kg_per_person_year: f.mint.max_grams_per_person_year / 1000.0,
        };
        s.validate()?;
        Ok(s)
    }

    pub fn validate(&self) -> Result<(), EconomyError> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        require(
            pos(self.silver_per_kg_silver)
                && pos(self.gold_per_kg_gold)
                && pos(self.max_kg_per_person_year),
            "invalid mint settings",
        )
    }

    /// Silver (the currency) for the fine silver and the gold of a lot.
    pub fn value(&self, silver_kg: f64, gold_kg: f64) -> f64 {
        silver_kg * self.silver_per_kg_silver + gold_kg * self.gold_per_kg_gold
    }
}

/// The silver each region's mint took today, kept in the market state (a new day starts at zero).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MintSales {
    pub day: u64,
    pub sold_kg: BTreeMap<u32, f64>,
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

fn sold_today(data: &SaveData, region: u32) -> f64 {
    data.state
        .market
        .as_ref()
        .and_then(|m| m.mint.as_ref())
        .filter(|s| s.day == data.state.day)
        .and_then(|s| s.sold_kg.get(&region).copied())
        .unwrap_or(0.0)
}

/// Kilograms of fine silver the region's mint coins in a day.
pub(crate) fn daily_cap_kg(
    data: &SaveData,
    settings: &MintSettings,
    region: u32,
) -> Result<f64, EconomyError> {
    let people = population(data, region)
        .ok_or_else(|| EconomyError::Invalid("the region has no market".into()))?;
    let days = data
        .config
        .market
        .as_ref()
        .ok_or_else(|| EconomyError::Invalid("the mint needs the demand model".into()))?
        .days_per_year;
    require(days > 0, "invalid days per year")?;
    Ok(people as f64 * settings.max_kg_per_person_year / days as f64)
}

/// Kilograms of silver the region's mint still takes today.
pub(crate) fn room_kg(
    data: &SaveData,
    settings: &MintSettings,
    region: u32,
) -> Result<f64, EconomyError> {
    Ok((daily_cap_kg(data, settings, region)? - sold_today(data, region)).max(0.0))
}

/// (the lot's price per kg of the lot, the coefficient (always 1: no fall of the price)).
pub(crate) fn quote(
    data: &SaveData,
    settings: &MintSettings,
    region: u32,
    kg: f64,
    silver_kg: f64,
    gold_kg: f64,
) -> Result<(f64, f64), EconomyError> {
    require(
        kg.is_finite() && kg > 0.0,
        "invalid silver bullion quantity",
    )?;
    require(
        silver_kg.is_finite()
            && gold_kg.is_finite()
            && silver_kg >= 0.0
            && gold_kg >= 0.0
            && silver_kg + gold_kg <= kg * (1.0 + 1e-9),
        "invalid silver bullion metals",
    )?;
    require(
        silver_kg <= room_kg(data, settings, region)? * (1.0 + 1e-12),
        "silver is over the mint's daily cap",
    )?;
    Ok((settings.value(silver_kg, gold_kg) / kg, 1.0))
}

pub(crate) fn record_sale(
    data: &mut SaveData,
    region: u32,
    silver_kg: f64,
) -> Result<(), EconomyError> {
    let day = data.state.day;
    let mut sold = data
        .state
        .market
        .as_ref()
        .and_then(|m| m.mint.clone())
        .filter(|s| s.day == day)
        .unwrap_or(MintSales {
            day,
            sold_kg: BTreeMap::new(),
        });
    let total = sold.sold_kg.entry(region).or_insert(0.0);
    *total += silver_kg;
    require(total.is_finite(), "mint sales overflow")?;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("the market has no demand model".into()))?;
    market.mint = Some(sold);
    Ok(())
}
