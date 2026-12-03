//! POLY1c-2: regional dairy skim-milk supply pools (docs/process/POLY1c.md Q6 Option A).
//!
//! Each region with an open city market supplies daily fresh skim milk up to a
//! population- and climate-tier cap (`[milk_supply]` in `data/economy/resin-works.toml`).
//! Humid alluvial/coastal regions sustain denser dairy herds with lower milk prices and
//! higher caps than arid and semi-arid basins. Standing daily purchase orders buy from
//! the regional pool into that region's warehouse.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{EconomyError, FeedBuyOutcome, SaveData, require};

const SETTINGS: &str = include_str!("../../../data/economy/resin-works.toml");
const DAYS_PER_YEAR: f64 = 365.0;
const MAXIMUM_ORDER_KG_PER_DAY: f64 = 1_000_000_000.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilkClimateTier {
    pub climate_zone: String,
    pub cap_multiplier: f64,
    pub price_multiplier: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilkSupplySettings {
    pub base_price_silver_per_kg: f64,
    pub base_cap_kg_per_person_year: f64,
    pub climate_tiers: Vec<MilkClimateTier>,
}

#[derive(Deserialize)]
struct EconomyResinWorksFile {
    milk_supply: MilkSupplySettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilkRegionProfile {
    pub climate_zone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilkRegionState {
    pub climate_zone: String,
    pub pool_kg: f64,
    pub order_kg_per_day: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_buy: Option<FeedBuyOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilkSupplyMarkets {
    pub settings: MilkSupplySettings,
    pub regions: BTreeMap<u32, MilkRegionState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilkDelivery {
    pub region: u32,
    pub micrograms: u128,
    pub spent_silver: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MilkRegionView {
    pub region: u32,
    pub climate_zone: String,
    pub started: bool,
    pub price_silver_per_kg: f64,
    pub annual_cap_kg: f64,
    pub daily_cap_kg: f64,
    pub available_today_kg: f64,
    pub order_kg_per_day: f64,
    pub last_buy: Option<FeedBuyOutcome>,
}

impl MilkSupplySettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let file: EconomyResinWorksFile =
            toml::from_str(SETTINGS).map_err(|e| EconomyError::Invalid(e.to_string()))?;
        file.milk_supply.validate()?;
        Ok(file.milk_supply)
    }

    pub fn validate(&self) -> Result<(), EconomyError> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        require(
            pos(self.base_price_silver_per_kg)
                && pos(self.base_cap_kg_per_person_year)
                && !self.climate_tiers.is_empty()
                && self
                    .climate_tiers
                    .iter()
                    .all(|t| !t.climate_zone.is_empty() && pos(t.cap_multiplier) && pos(t.price_multiplier)),
            "invalid milk supply settings",
        )
    }

    pub fn tier(&self, climate_zone: &str) -> Result<&MilkClimateTier, EconomyError> {
        self.climate_tiers
            .iter()
            .find(|t| t.climate_zone == climate_zone)
            .ok_or_else(|| EconomyError::Invalid(format!("unknown milk climate tier {climate_zone}")))
    }

    /// `(price_silver_per_kg, annual_cap_kg, daily_cap_kg)` for a city population and climate.
    pub fn region_terms(
        &self,
        population: u64,
        climate_zone: &str,
    ) -> Result<(f64, f64, f64), EconomyError> {
        let tier = self.tier(climate_zone)?;
        let price = self.base_price_silver_per_kg * tier.price_multiplier;
        let annual_cap = population as f64 * self.base_cap_kg_per_person_year * tier.cap_multiplier;
        let daily_cap = annual_cap / DAYS_PER_YEAR;
        Ok((price, annual_cap, daily_cap))
    }
}

fn slot(data: &SaveData) -> Option<&MilkSupplyMarkets> {
    data.state.market.as_ref()?.milk_supply.as_ref()
}

fn population(data: &SaveData, region: u32) -> Result<u64, EconomyError> {
    if region == 1 {
        data.state
            .market
            .as_ref()
            .map(|m| m.population)
            .ok_or_else(|| EconomyError::Invalid("no founding market".into()))
    } else {
        data.state
            .cities
            .get(&region)
            .map(|c| c.settings.population)
            .ok_or_else(|| EconomyError::Invalid(format!("no city market in region {region}")))
    }
}

pub(crate) fn adopted(data: &SaveData) -> bool {
    slot(data).is_some()
}

pub(crate) fn has_active_orders(data: &SaveData) -> bool {
    slot(data).is_some_and(|m| m.regions.values().any(|r| r.order_kg_per_day > 0.0))
}

pub(crate) fn adopt(
    data: &mut SaveData,
    settings: MilkSupplySettings,
    profiles: &[(u32, MilkRegionProfile)],
) -> Result<(), EconomyError> {
    settings.validate()?;
    require(data.state.market.is_some(), "no market")?;
    require(!adopted(data), "milk supply already started")?;
    let pmap: BTreeMap<u32, &MilkRegionProfile> =
        profiles.iter().map(|(r, p)| (*r, p)).collect();
    let mut regions_to_open: Vec<u32> = vec![1];
    regions_to_open.extend(data.state.cities.keys().copied());
    let mut regions = BTreeMap::new();
    for r in regions_to_open {
        let profile = pmap
            .get(&r)
            .ok_or_else(|| EconomyError::Invalid(format!("missing milk profile for region {r}")))?;
        let pop = population(data, r)?;
        let (_, _, daily_cap) = settings.region_terms(pop, &profile.climate_zone)?;
        regions.insert(
            r,
            MilkRegionState {
                climate_zone: profile.climate_zone.clone(),
                pool_kg: daily_cap,
                order_kg_per_day: 0.0,
                last_buy: None,
            },
        );
    }
    data.state
        .market
        .as_mut()
        .expect("checked above")
        .milk_supply = Some(MilkSupplyMarkets { settings, regions });
    Ok(())
}

pub(crate) fn add_city(
    data: &mut SaveData,
    region: u32,
    profile: Option<MilkRegionProfile>,
) -> Result<(), EconomyError> {
    if !adopted(data) {
        return Ok(());
    }
    let profile = profile.ok_or_else(|| {
        EconomyError::Invalid(format!("missing milk climate profile for region {region}"))
    })?;
    let pop = population(data, region)?;
    let milk = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.milk_supply.as_mut())
        .expect("checked above");
    let (_, _, daily_cap) = milk.settings.region_terms(pop, &profile.climate_zone)?;
    milk.regions.insert(
        region,
        MilkRegionState {
            climate_zone: profile.climate_zone,
            pool_kg: daily_cap,
            order_kg_per_day: 0.0,
            last_buy: None,
        },
    );
    Ok(())
}

pub(crate) fn set_order(
    data: &mut SaveData,
    region: u32,
    kg_per_day: f64,
) -> Result<(), EconomyError> {
    require(
        kg_per_day.is_finite() && (0.0..=MAXIMUM_ORDER_KG_PER_DAY).contains(&kg_per_day),
        "invalid daily milk purchase order",
    )?;
    let milk = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.milk_supply.as_mut())
        .ok_or_else(|| EconomyError::Invalid("milk supply not started".into()))?;
    let entry = milk
        .regions
        .get_mut(&region)
        .ok_or_else(|| EconomyError::Invalid(format!("no milk supply in region {region}")))?;
    entry.order_kg_per_day = kg_per_day;
    Ok(())
}

pub(crate) fn advance_day(
    data: &mut SaveData,
    reserved_silver: u64,
) -> Result<Vec<MilkDelivery>, EconomyError> {
    if !adopted(data) {
        return Ok(Vec::new());
    }
    let mut available = data.state.funds.saturating_sub(reserved_silver);
    let mut region_caps: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    {
        let milk = slot(data).expect("checked above");
        for (&r, st) in &milk.regions {
            let pop = population(data, r)?;
            let (price, _, daily_cap) = milk.settings.region_terms(pop, &st.climate_zone)?;
            region_caps.insert(r, (price, daily_cap));
        }
    }

    let milk = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.milk_supply.as_mut())
        .expect("checked above");
    let mut deliveries = Vec::new();
    for (&region, st) in &mut milk.regions {
        let (price, daily_cap) = region_caps[&region];
        // Fresh skim milk is a daily perishable agricultural byproduct: available pool
        // replenishes up to today's daily output rather than stockpiling for months.
        st.pool_kg = (st.pool_kg + daily_cap).min(daily_cap);
        let order = st.order_kg_per_day;
        if order <= 0.0 {
            st.last_buy = None;
            continue;
        }
        let available_kg = st.pool_kg;
        let wanted = order.min(available_kg);
        if wanted <= 1e-12 {
            st.last_buy = Some(FeedBuyOutcome::ShortSupply {
                ordered_kg: order,
                bought_kg: 0.0,
                spent_silver: 0,
            });
            continue;
        }
        let cost = (wanted * price).round().max(1.0) as u64;
        if cost > available {
            st.last_buy = Some(FeedBuyOutcome::InsufficientFunds { ordered_kg: order });
            continue;
        }
        available = available.saturating_sub(cost);
        st.pool_kg = (st.pool_kg - wanted).max(0.0);
        st.last_buy = Some(if available_kg + 1e-9 < order {
            FeedBuyOutcome::ShortSupply {
                ordered_kg: order,
                bought_kg: wanted,
                spent_silver: cost,
            }
        } else {
            FeedBuyOutcome::Bought {
                ordered_kg: order,
                bought_kg: wanted,
                spent_silver: cost,
            }
        });
        deliveries.push(MilkDelivery {
            region,
            micrograms: (wanted * 1e9).round() as u128,
            spent_silver: cost,
        });
    }
    Ok(deliveries)
}

pub(crate) fn view(
    data: &SaveData,
    region: u32,
    climate_hint: Option<&str>,
) -> Result<Option<MilkRegionView>, EconomyError> {
    let Ok(pop) = population(data, region) else {
        return Ok(None);
    };
    if let Some(milk) = slot(data)
        && let Some(st) = milk.regions.get(&region)
    {
        let (price, annual_cap, daily_cap) =
            milk.settings.region_terms(pop, &st.climate_zone)?;
        return Ok(Some(MilkRegionView {
            region,
            climate_zone: st.climate_zone.clone(),
            started: true,
            price_silver_per_kg: price,
            annual_cap_kg: annual_cap,
            daily_cap_kg: daily_cap,
            available_today_kg: st.pool_kg,
            order_kg_per_day: st.order_kg_per_day,
            last_buy: st.last_buy.clone(),
        }));
    }
    let Some(climate) = climate_hint else {
        return Ok(None);
    };
    let s = MilkSupplySettings::bundled()?;
    let (price, annual_cap, daily_cap) = s.region_terms(pop, climate)?;
    Ok(Some(MilkRegionView {
        region,
        climate_zone: climate.to_owned(),
        started: false,
        price_silver_per_kg: price,
        annual_cap_kg: annual_cap,
        daily_cap_kg: daily_cap,
        available_today_kg: daily_cap,
        order_kg_per_day: 0.0,
        last_buy: None,
    }))
}

pub(crate) fn validate(data: &SaveData) -> Result<(), EconomyError> {
    let Some(milk) = slot(data) else {
        return Ok(());
    };
    milk.settings.validate()?;
    for (&r, st) in &milk.regions {
        require(
            r == 1 || data.state.cities.contains_key(&r),
            "unknown milk supply region",
        )?;
        milk.settings.tier(&st.climate_zone)?;
        require(
            st.pool_kg.is_finite()
                && st.pool_kg >= 0.0
                && st.order_kg_per_day.is_finite()
                && st.order_kg_per_day >= 0.0,
            "invalid milk supply state",
        )?;
    }
    Ok(())
}
