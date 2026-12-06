//! ELEC3d: the merchant trade of the copper refineries (data/economy/copper-trade.toml).
//! The anode slime is sold to a merchant who pays for the silver and the gold in it (their price
//! times a payout share); the price falls linearly with the day's sales up to a daily cap, as the
//! cement copper's. The blister the player buys is priced from the refined copper's price less the
//! refining toll, plus its precious metals.
use serde::{Deserialize, Serialize};

use crate::{EconomyError, SaveData, require};

pub const COMPONENT: &str = "anode_slime";
/// MET2b-3: the blister copper the player sells.
pub const BLISTER_COMPONENT: &str = "blister_copper";

/// The slime sale's settings (captured by the replayed command).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlimeSaleSettings {
    /// Silver (the currency) per kg of silver and of gold.
    pub silver_per_kg_silver: f64,
    pub gold_per_kg_gold: f64,
    /// The share of the metals' value that is paid.
    pub payout: f64,
    pub daily_cap_kg: f64,
    pub slope: f64,
}

/// The blister purchase's settings (the price per kg of the grade's copper, silver and gold).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlisterTerms {
    pub copper_per_kg: f64,
    pub silver_per_kg_silver: f64,
    pub gold_per_kg_gold: f64,
    pub daily_cap_kg: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Metals {
    gold_per_kg_gold: f64,
    payout: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Slime {
    daily_cap_kg: f64,
    slope: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Blister {
    daily_cap_kg: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    metals: Metals,
    slime: Slime,
    blister: Blister,
}

fn file() -> Result<File, EconomyError> {
    let f: File = toml::from_str(include_str!("../../../data/economy/copper-trade.toml"))
        .map_err(|e| EconomyError::Invalid(e.to_string()))?;
    require(f.schema_version == 1, "copper trade settings schema")?;
    Ok(f)
}

/// Coins ("銀") one kilogram of gold is worth at the mint parity (ELEC2a), read by the mint
/// (MET3b-2) from the same datum as the slime's.
pub(crate) fn gold_parity_per_kg() -> Result<f64, EconomyError> {
    Ok(file()?.metals.gold_per_kg_gold)
}

impl SlimeSaleSettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let f = file()?;
        let s = Self {
            silver_per_kg_silver: crate::silver_parity_per_kg()?,
            gold_per_kg_gold: f.metals.gold_per_kg_gold,
            payout: f.metals.payout,
            daily_cap_kg: f.slime.daily_cap_kg,
            slope: f.slime.slope,
        };
        s.validate()?;
        Ok(s)
    }

    /// The payment for the silver and the gold of a lot, silver (the currency).
    pub fn metals_value(&self, silver_kg: f64, gold_kg: f64) -> f64 {
        self.payout * (silver_kg * self.silver_per_kg_silver + gold_kg * self.gold_per_kg_gold)
    }

    pub fn validate(&self) -> Result<(), EconomyError> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        require(
            pos(self.silver_per_kg_silver)
                && pos(self.gold_per_kg_gold)
                && self.payout.is_finite()
                && (0.1..=1.0).contains(&self.payout)
                && self.daily_cap_kg.is_finite()
                && (1.0..=1.0e9).contains(&self.daily_cap_kg)
                && self.slope.is_finite()
                && (0.0..1.0).contains(&self.slope),
            "invalid anode slime sale settings",
        )
    }
}

impl BlisterTerms {
    /// The copper price is the refined copper's reference price (per kg of copper) less the
    /// refining toll, from the cement copper's terms.
    pub fn bundled() -> Result<Self, EconomyError> {
        let f = file()?;
        let c = crate::CopperSaleSettings::bundled()?;
        let terms = Self {
            copper_per_kg: c.reference_price_per_kg / c.reference_copper_fraction
                - c.refining_charge_per_kg,
            silver_per_kg_silver: crate::silver_parity_per_kg()? * f.metals.payout,
            gold_per_kg_gold: f.metals.gold_per_kg_gold * f.metals.payout,
            daily_cap_kg: f.blister.daily_cap_kg,
        };
        require(
            terms.copper_per_kg > 0.0 && terms.daily_cap_kg >= 1.0,
            "invalid blister terms",
        )?;
        Ok(terms)
    }

    /// Silver (the currency) for `kg` of a blister holding these mass fractions.
    pub fn price(&self, kg: f64, copper: f64, silver: f64, gold: f64) -> f64 {
        kg * (copper * self.copper_per_kg
            + silver * self.silver_per_kg_silver
            + gold * self.gold_per_kg_gold)
    }
}

/// MET2b-3: the blister sale's settings (captured by the replayed command): the buying terms of
/// the blister the player may buy (`BlisterTerms`) at which the merchant also takes it, with the
/// slime's fall of the price with the day's sales.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlisterSaleSettings {
    pub copper_per_kg: f64,
    pub silver_per_kg_silver: f64,
    pub gold_per_kg_gold: f64,
    pub daily_cap_kg: f64,
    pub slope: f64,
}

impl BlisterSaleSettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let t = BlisterTerms::bundled()?;
        let s = Self {
            copper_per_kg: t.copper_per_kg,
            silver_per_kg_silver: t.silver_per_kg_silver,
            gold_per_kg_gold: t.gold_per_kg_gold,
            daily_cap_kg: t.daily_cap_kg,
            slope: file()?.slime.slope,
        };
        s.validate()?;
        Ok(s)
    }

    pub fn terms(&self) -> BlisterTerms {
        BlisterTerms {
            copper_per_kg: self.copper_per_kg,
            silver_per_kg_silver: self.silver_per_kg_silver,
            gold_per_kg_gold: self.gold_per_kg_gold,
            daily_cap_kg: self.daily_cap_kg,
        }
    }

    pub fn validate(&self) -> Result<(), EconomyError> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        require(
            pos(self.copper_per_kg)
                && pos(self.silver_per_kg_silver)
                && pos(self.gold_per_kg_gold)
                && self.daily_cap_kg.is_finite()
                && (1.0..=1.0e9).contains(&self.daily_cap_kg)
                && self.slope.is_finite()
                && (0.0..1.0).contains(&self.slope),
            "invalid blister copper sale settings",
        )
    }
}

fn blister_sold_today(data: &SaveData) -> f64 {
    data.state
        .market
        .as_ref()
        .and_then(|m| m.blister_copper.as_ref())
        .map_or(0.0, |s| {
            if s.day == data.state.day {
                s.sold_kg
            } else {
                0.0
            }
        })
}

/// Kilograms of blister the merchant still takes today.
pub(crate) fn blister_room_kg(data: &SaveData, settings: &BlisterSaleSettings) -> f64 {
    (settings.daily_cap_kg - blister_sold_today(data)).max(0.0)
}

/// (the lot's price per kg, the lot's mean coefficient) of selling `kg` of blister holding
/// `copper_kg`, `silver_kg` and `gold_kg` of the metals today, at the buying terms; the
/// coefficient at the middle of the lot.
pub(crate) fn blister_quote(
    data: &SaveData,
    settings: &BlisterSaleSettings,
    kg: f64,
    copper_kg: f64,
    silver_kg: f64,
    gold_kg: f64,
) -> Result<(f64, f64), EconomyError> {
    require(
        kg.is_finite() && kg > 0.0,
        "invalid blister copper quantity",
    )?;
    require(
        copper_kg.is_finite()
            && silver_kg.is_finite()
            && gold_kg.is_finite()
            && copper_kg >= 0.0
            && silver_kg >= 0.0
            && gold_kg >= 0.0
            && copper_kg + silver_kg + gold_kg <= kg * (1.0 + 1e-9),
        "invalid blister copper metals",
    )?;
    let q0 = blister_sold_today(data);
    require(
        q0 + kg <= settings.daily_cap_kg * (1.0 + 1e-12),
        "blister copper is over the merchant's daily cap",
    )?;
    let value = settings.terms().price(1.0, copper_kg, silver_kg, gold_kg);
    Ok((
        value / kg,
        1.0 - settings.slope * (q0 + kg / 2.0) / settings.daily_cap_kg,
    ))
}

pub(crate) fn record_blister_sale(data: &mut SaveData, kg: f64) -> Result<(), EconomyError> {
    let day = data.state.day;
    let sold = blister_sold_today(data) + kg;
    require(sold.is_finite(), "blister copper sales overflow")?;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("the market has no demand model".into()))?;
    market.blister_copper = Some(SlimeSales { day, sold_kg: sold });
    Ok(())
}

/// The slime sold today, kept in the market state (a new day starts at zero).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlimeSales {
    pub day: u64,
    pub sold_kg: f64,
}

fn sold_today(data: &SaveData) -> f64 {
    data.state
        .market
        .as_ref()
        .and_then(|m| m.anode_slime.as_ref())
        .map_or(0.0, |s| {
            if s.day == data.state.day {
                s.sold_kg
            } else {
                0.0
            }
        })
}

/// Kilograms of slime the merchant still takes today.
pub(crate) fn room_kg(data: &SaveData, settings: &SlimeSaleSettings) -> f64 {
    (settings.daily_cap_kg - sold_today(data)).max(0.0)
}

/// (the lot's price per kg, the lot's mean coefficient) of selling `kg` of slime holding
/// `silver_kg` of silver and `gold_kg` of gold today: the metals' value at the payout, spread over
/// the lot's mass; the coefficient at the middle of the lot, `1 - slope (q + kg/2) / cap`.
pub(crate) fn quote(
    data: &SaveData,
    settings: &SlimeSaleSettings,
    kg: f64,
    silver_kg: f64,
    gold_kg: f64,
) -> Result<(f64, f64), EconomyError> {
    require(kg.is_finite() && kg > 0.0, "invalid anode slime quantity")?;
    require(
        silver_kg.is_finite()
            && gold_kg.is_finite()
            && silver_kg >= 0.0
            && gold_kg >= 0.0
            && silver_kg + gold_kg <= kg * (1.0 + 1e-9),
        "invalid anode slime metals",
    )?;
    let q0 = sold_today(data);
    require(
        q0 + kg <= settings.daily_cap_kg * (1.0 + 1e-12),
        "anode slime is over the merchant's daily cap",
    )?;
    let value = settings.metals_value(silver_kg, gold_kg);
    Ok((
        value / kg,
        1.0 - settings.slope * (q0 + kg / 2.0) / settings.daily_cap_kg,
    ))
}

pub(crate) fn record_sale(data: &mut SaveData, kg: f64) -> Result<(), EconomyError> {
    let day = data.state.day;
    let sold = sold_today(data) + kg;
    require(sold.is_finite(), "anode slime sales overflow")?;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("the market has no demand model".into()))?;
    market.anode_slime = Some(SlimeSales { day, sold_kg: sold });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ELEC3d.1: the silver of the slime and of the blister is counted at the currency's parity
    /// (0.1392 g of fine silver a coin), the gold at the mint parity; a recorded sale keeps the
    /// settings it was made with.
    #[test]
    fn silver_is_counted_at_the_currency_parity() {
        let parity = crate::silver_parity_per_kg().unwrap();
        assert!((parity - 1000.0 / 0.1392).abs() < 1e-9);
        assert!((7183.0..7184.0).contains(&parity), "{parity}");
        let s = SlimeSaleSettings::bundled().unwrap();
        assert_eq!(s.silver_per_kg_silver, parity);
        assert_eq!(s.gold_per_kg_gold, 109255.0);
        let b = BlisterTerms::bundled().unwrap();
        assert_eq!(b.silver_per_kg_silver, parity * s.payout);
        assert_eq!(b.gold_per_kg_gold, 109255.0 * s.payout);
        // A lot of 30 kg of silver and 0.5 kg of gold.
        let new = s.metals_value(30.0, 0.5);
        assert!((new - s.payout * (30.0 * parity + 0.5 * 109255.0)).abs() < 1e-6);
        // A sale recorded before ELEC3d.1 holds the 1900 market's 3,171 and is replayed at it.
        let old: SlimeSaleSettings = serde_json::from_str(
            r#"{"silver_per_kg_silver":3171.0,"gold_per_kg_gold":109255.0,"payout":0.92,
                "daily_cap_kg":2000.0,"slope":0.3}"#,
        )
        .unwrap();
        assert_eq!(old.silver_per_kg_silver, 3171.0);
        assert!(
            (old.metals_value(30.0, 0.5) - 0.92 * (30.0 * 3171.0 + 0.5 * 109255.0)).abs() < 1e-6
        );
        assert!(new > old.metals_value(30.0, 0.5));
    }
}
