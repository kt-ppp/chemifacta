//! ECON5 (docs/process/ECON5.md): the city's merchant buys raw goods out of the regional
//! warehouse (data/economy/raw-sales.toml). A merchant takes only so much a year of each good in
//! each region, and the price falls with what was sold lately (a memory that decays day by day).
//! The terms of a sale travel in the replayed command, and nothing is kept before the first sale.
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::{EconomyError, SaveData, require};

const DATA: &str = include_str!("../../../data/economy/raw-sales.toml");
const DAYS_PER_YEAR: u64 = 365;

/// One raw good the merchant buys.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawGood {
    /// The code of the sale (the ledger's line is `raw:<code>`).
    pub code: String,
    /// Goods of one pool share the yearly limit and the memory.
    pub pool: String,
    /// Works' warehouse items.
    #[serde(default)]
    pub items: Vec<String>,
    /// The warehouse's cargos of the separating mines.
    #[serde(default)]
    pub cargos: Vec<String>,
    /// The materials of the whole-ore lots.
    #[serde(default)]
    pub materials: Vec<String>,
    /// The element counted (None: the whole mass).
    #[serde(default)]
    pub element: Option<String>,
    /// The merchant's selling price of the counted mass, silver/kg.
    pub price_per_kg: f64,
    /// The part of it the merchant keeps.
    pub merchant_share: f64,
    /// Silver per kg of the lot taken off (the copper ore's returning charge).
    #[serde(default)]
    pub charge_per_kg: f64,
    pub cap_kg_per_person_year: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSalesData {
    schema_version: u32,
    pub slope: f64,
    pub memory_days: u32,
    pub goods: Vec<RawGood>,
}

impl RawSalesData {
    fn validate(&self) -> Result<(), EconomyError> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        require(self.schema_version == 1, "raw sales schema")?;
        require(
            (0.0..1.0).contains(&self.slope) && (1..=3650).contains(&self.memory_days),
            "invalid raw sales terms",
        )?;
        for g in &self.goods {
            require(
                pos(g.price_per_kg)
                    && (0.0..1.0).contains(&g.merchant_share)
                    && g.charge_per_kg.is_finite()
                    && g.charge_per_kg >= 0.0
                    && pos(g.cap_kg_per_person_year),
                "invalid raw good",
            )?;
        }
        Ok(())
    }

    pub fn good(&self, code: &str) -> Option<&RawGood> {
        self.goods.iter().find(|g| g.code == code)
    }
    pub fn for_item(&self, item: &str) -> Option<&RawGood> {
        self.goods
            .iter()
            .find(|g| g.items.iter().any(|i| i == item))
    }
    pub fn for_cargo(&self, cargo: &str) -> Option<&RawGood> {
        self.goods
            .iter()
            .find(|g| g.cargos.iter().any(|c| c == cargo))
    }
    pub fn for_material(&self, material: &str) -> Option<&RawGood> {
        self.goods
            .iter()
            .find(|g| g.materials.iter().any(|m| m == material))
    }
}

/// The bundled raw goods.
pub fn raw_sales_data() -> Result<&'static RawSalesData, EconomyError> {
    static DATA_CELL: OnceLock<RawSalesData> = OnceLock::new();
    if let Some(data) = DATA_CELL.get() {
        return Ok(data);
    }
    let data: RawSalesData =
        toml::from_str(DATA).map_err(|e| EconomyError::Invalid(e.to_string()))?;
    data.validate()?;
    Ok(DATA_CELL.get_or_init(|| data))
}

/// The terms of one sale (captured by the replayed command).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawTerms {
    /// The goods sharing the limit and the memory.
    pub pool: String,
    /// Silver per counted kg, the merchant's share taken off.
    pub price_per_kg: f64,
    /// Silver per kg of the lot taken off.
    pub charge_per_kg: f64,
    /// Counted kg the merchant of this city takes in a year.
    pub cap_kg: f64,
    pub slope: f64,
    pub memory_days: u32,
}

impl RawTerms {
    fn validate(&self) -> Result<(), EconomyError> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        require(
            pos(self.price_per_kg)
                && self.charge_per_kg.is_finite()
                && self.charge_per_kg >= 0.0
                && pos(self.cap_kg)
                && (0.0..1.0).contains(&self.slope)
                && (1..=3650).contains(&self.memory_days),
            "invalid raw sale terms",
        )
    }
}

/// What the merchants of one region bought of one pool.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSaleState {
    /// The year (from day 1) `year_kg` counts.
    pub year: u64,
    pub year_kg: f64,
    /// The recent sales, as of `day`.
    pub memory_kg: f64,
    pub day: u64,
    /// Counted kg sold in all, out of the region into the merchant's hands.
    pub total_kg: f64,
}

/// A merchant's offer for a lot.
#[derive(Debug, Clone, PartialEq)]
pub struct RawOffer {
    /// Silver (the currency), before the freight; 0 when the lot is not worth it.
    pub amount: u64,
    /// The price coefficient of the recent sales.
    pub coefficient: f64,
    /// Counted kg the merchant still takes this year, and in a year.
    pub room_kg: f64,
    pub cap_kg: f64,
}

fn year_of(day: u64) -> u64 {
    day.saturating_sub(1) / DAYS_PER_YEAR
}

fn key(region: u32, pool: &str) -> String {
    format!("{region}/{pool}")
}

fn state<'a>(data: &'a SaveData, region: u32, pool: &str) -> Option<&'a RawSaleState> {
    data.state
        .market
        .as_ref()?
        .raw_sales
        .get(&key(region, pool))
}

/// The recent sales as of today: a day at a time, so that every platform
/// computes the same value.
fn memory_today(data: &SaveData, region: u32, terms: &RawTerms) -> f64 {
    let Some(s) = state(data, region, &terms.pool) else {
        return 0.0;
    };
    let days = data.state.day.saturating_sub(s.day);
    if days > 20 * u64::from(terms.memory_days) {
        return 0.0;
    }
    let keep = 1.0 - 1.0 / f64::from(terms.memory_days);
    (0..days).fold(s.memory_kg, |m, _| m * keep)
}

fn bought_this_year(data: &SaveData, region: u32, pool: &str) -> f64 {
    state(data, region, pool)
        .filter(|s| s.year == year_of(data.state.day))
        .map_or(0.0, |s| s.year_kg)
}

/// The terms today of a good in a region's city (refused where there is no
/// city market).
pub(crate) fn terms(data: &SaveData, region: u32, code: &str) -> Result<RawTerms, EconomyError> {
    let all = raw_sales_data()?;
    let good = all
        .good(code)
        .ok_or_else(|| EconomyError::Invalid("no such raw good".into()))?;
    let (population, _) = crate::market::city_population(data, region, "NaCl")
        .ok_or_else(|| EconomyError::Invalid("the region has no city market".into()))?;
    let terms = RawTerms {
        pool: good.pool.clone(),
        price_per_kg: good.price_per_kg * (1.0 - good.merchant_share),
        charge_per_kg: good.charge_per_kg,
        cap_kg: good.cap_kg_per_person_year * population as f64,
        slope: all.slope,
        memory_days: all.memory_days,
    };
    terms.validate()?;
    Ok(terms)
}

/// Counted kg the merchant still takes this year.
pub(crate) fn room_kg(data: &SaveData, region: u32, terms: &RawTerms) -> f64 {
    (terms.cap_kg - bought_this_year(data, region, &terms.pool)).max(0.0)
}

/// The offer for a lot of `lot_kg` holding `counted_kg` today.
pub(crate) fn offer(
    data: &SaveData,
    region: u32,
    terms: &RawTerms,
    lot_kg: f64,
    counted_kg: f64,
) -> Result<RawOffer, EconomyError> {
    terms.validate()?;
    require(
        lot_kg.is_finite()
            && lot_kg > 0.0
            && counted_kg.is_finite()
            && counted_kg >= 0.0
            && counted_kg <= lot_kg * (1.0 + 1e-9),
        "invalid raw sale quantity",
    )?;
    let room = room_kg(data, region, terms);
    require(
        counted_kg <= room + terms.cap_kg * 1e-12,
        "over the merchant's yearly limit",
    )?;
    let memory = memory_today(data, region, terms);
    let coefficient =
        1.0 - terms.slope * ((memory + counted_kg / 2.0) / terms.cap_kg).clamp(0.0, 1.0);
    let value = counted_kg * terms.price_per_kg * coefficient - lot_kg * terms.charge_per_kg;
    require(
        value.is_finite() && value < crate::MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    Ok(RawOffer {
        amount: value.max(0.0).floor() as u64,
        coefficient,
        room_kg: room,
        cap_kg: terms.cap_kg,
    })
}

/// Count a sale of `counted_kg` today.
pub(crate) fn record(
    data: &mut SaveData,
    region: u32,
    terms: &RawTerms,
    counted_kg: f64,
) -> Result<(), EconomyError> {
    let day = data.state.day;
    let memory = memory_today(data, region, terms) + counted_kg;
    let year_kg = bought_this_year(data, region, &terms.pool) + counted_kg;
    let total = state(data, region, &terms.pool).map_or(0.0, |s| s.total_kg) + counted_kg;
    require(
        memory.is_finite() && year_kg.is_finite() && total.is_finite(),
        "raw sales overflow",
    )?;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("the region has no city market".into()))?;
    market.raw_sales.insert(
        key(region, &terms.pool),
        RawSaleState {
            year: year_of(day),
            year_kg,
            memory_kg: memory,
            day,
            total_kg: total,
        },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The data's selling prices are those the other data files hold.
    #[test]
    fn prices_follow_the_named_files() {
        let data = raw_sales_data().unwrap();
        let price = |code: &str| data.good(code).unwrap().price_per_kg;
        let costs = chemifacta_industry::Costs::bundled().unwrap();
        assert_eq!(price("limestone"), costs.limestone_per_kg);
        assert_eq!(price("sulfur"), costs.sulfur_per_kg);
        assert_eq!(price("coal_carbon"), costs.carbon_per_kg);
        assert_eq!(price("nitre"), costs.nitre_per_kg);
        // FeS2 by its sulfur: 2 x 32.06 / 119.975.
        assert!((price("pyrite") * 64.12 / 119.975 - costs.pyrite_per_kg).abs() < 1e-3);
        let config = crate::EconomyConfig::bundled().unwrap();
        let operating = |item: &str| {
            config
                .operating_prices
                .iter()
                .find(|p| p.item == item)
                .unwrap()
                .silver_per_kg
        };
        assert_eq!(price("wood"), operating("wood"));
        assert_eq!(price("coal"), operating("coal"));
    }

    /// The yearly limit holds until the next year, and the price recovers as
    /// the memory of the sale decays.
    #[test]
    fn yearly_limit_and_recovery() {
        let mut economy = crate::Economy::new(12).unwrap();
        let cap = economy.raw_terms_in(1, "nitre").unwrap().cap_kg;
        let funds = economy.funds();
        let first = economy
            .sell_raw_in(1, "nitre", cap * 0.8, cap * 0.8, 0)
            .unwrap();
        assert_eq!(economy.funds(), funds + first.quote.amount);
        assert!((first.quote.demand_price_coefficient - (1.0 - 0.3 * 0.4)).abs() < 1e-12);
        let terms = economy.raw_terms_in(1, "nitre").unwrap();
        assert!((economy.raw_room_kg(1, &terms) - cap * 0.2).abs() < 1e-9);
        assert!(
            economy
                .sell_raw_in(1, "nitre", cap * 0.3, cap * 0.3, 0)
                .is_err()
        );
        let rest = cap * 0.1;
        let soon = economy.raw_offer_in(1, &terms, rest, rest).unwrap();
        for _ in 0..365 {
            economy.advance_day(0).unwrap();
        }
        assert!((economy.raw_room_kg(1, &terms) - cap).abs() < 1e-9);
        let later = economy.raw_offer_in(1, &terms, rest, rest).unwrap();
        assert!(later.coefficient > soon.coefficient && later.amount > soon.amount);
        // Loading replays the command log and checks it gives this state.
        let bytes = serde_json::to_string(&economy).unwrap();
        let loaded: crate::Economy = serde_json::from_str(&bytes).unwrap();
        assert_eq!(serde_json::to_string(&loaded).unwrap(), bytes);
        assert_eq!(
            loaded.raw_sold_in(1, "nitre"),
            economy.raw_sold_in(1, "nitre")
        );
    }

    /// The copper ore's charge is 3 pounds (800 coins) a long ton.
    #[test]
    fn copper_returning_charge() {
        let data = raw_sales_data().unwrap();
        let copper = data.good("copper_ore").unwrap();
        assert!((copper.charge_per_kg - 3.0 * 800.0 / 1016.0469088).abs() < 1e-4);
    }
}
