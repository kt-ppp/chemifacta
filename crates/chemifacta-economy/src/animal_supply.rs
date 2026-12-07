//! FERM3: the regional supply of hide pieces, bones and fresh meat
//! (docs/process/FERM3.md Q1 and Q2): bought as the crops of FERM1-2 are, by a
//! standing daily order up to a cap of the region's population. Nothing is
//! stocked: the day's cap is the day's supply. Bones come out of the ACID2 bone
//! ash pool where the fertilizer market is open, so that the glue works and the
//! manure makers compete for the same bones.
//!
//! The state starts with a save's first order (the settings are captured then).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{EconomyError, FeedBuyOutcome, SaveData, crop_supply::population, require};

const SETTINGS: &str = include_str!("../../../data/economy/ferm3-supply.toml");
const DAYS_PER_YEAR: f64 = 365.0;
const MAXIMUM_ORDER_KG_PER_DAY: f64 = 1_000_000_000.0;

/// The supplies, by the code of the order.
pub const SUPPLY_HIDE: &str = "hide";
pub const SUPPLY_BONE: &str = "bone";
pub const SUPPLY_MEAT: &str = "meat";
pub const ANIMAL_SUPPLIES: [&str; 3] = [SUPPLY_HIDE, SUPPLY_BONE, SUPPLY_MEAT];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimalSettings {
    pub price_silver_per_kg: f64,
    pub cap_kg_per_person_year: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimalSupplySettings {
    pub hide: AnimalSettings,
    pub bone: AnimalSettings,
    pub meat: AnimalSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SupplyFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    hide: AnimalSettings,
    bone: AnimalSettings,
    meat: AnimalSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimalOrderState {
    pub pool_kg: f64,
    pub order_kg_per_day: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_buy: Option<FeedBuyOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimalSupplyMarkets {
    pub settings: AnimalSupplySettings,
    pub regions: BTreeMap<u32, BTreeMap<String, AnimalOrderState>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimalDelivery {
    pub region: u32,
    pub supply: String,
    pub micrograms: u128,
    pub spent_silver: u64,
}

/// One supply of a region as the order panel reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimalView {
    pub supply: String,
    pub price_silver_per_kg: f64,
    pub daily_cap_kg: f64,
    pub available_today_kg: f64,
    pub order_kg_per_day: f64,
    pub last_buy: Option<FeedBuyOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimalRegionView {
    pub region: u32,
    pub started: bool,
    pub supplies: Vec<AnimalView>,
}

impl AnimalSupplySettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let file: SupplyFile =
            toml::from_str(SETTINGS).map_err(|e| EconomyError::Invalid(e.to_string()))?;
        require(file.schema_version == 1, "animal supply schema")?;
        let settings = Self {
            hide: file.hide,
            bone: file.bone,
            meat: file.meat,
        };
        settings.validate()?;
        Ok(settings)
    }

    fn validate(&self) -> Result<(), EconomyError> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        for s in ANIMAL_SUPPLIES {
            let a = self.of(s)?;
            require(
                pos(a.price_silver_per_kg) && pos(a.cap_kg_per_person_year),
                "invalid animal supply settings",
            )?;
        }
        Ok(())
    }

    pub fn of(&self, supply: &str) -> Result<&AnimalSettings, EconomyError> {
        match supply {
            SUPPLY_HIDE => Ok(&self.hide),
            SUPPLY_BONE => Ok(&self.bone),
            SUPPLY_MEAT => Ok(&self.meat),
            _ => Err(EconomyError::Invalid(format!("unknown supply {supply}"))),
        }
    }

    fn daily_cap(&self, supply: &str, population: u64) -> Result<f64, EconomyError> {
        Ok(population as f64 * self.of(supply)?.cap_kg_per_person_year / DAYS_PER_YEAR)
    }
}

fn slot(data: &SaveData) -> Option<&AnimalSupplyMarkets> {
    data.state.market.as_ref()?.animal_supply.as_ref()
}

/// The bones left in the region's ACID2 pool, kg, and the bone ash a kg of
/// bone gives. `None` while the region has no fertilizer market.
fn bone_pool(data: &SaveData, region: u32) -> Option<(f64, f64)> {
    let fertilizer = data.state.market.as_ref()?.fertilizer.as_ref()?;
    let ash = fertilizer.settings.feedstock.bone_ash_yield_per_dry_bone;
    let market = fertilizer.markets.get(&region)?;
    Some((market.bone_ash_pool_kg / ash, ash))
}

pub(crate) fn has_active_orders(data: &SaveData) -> bool {
    slot(data).is_some_and(|m| {
        m.regions
            .values()
            .any(|r| r.values().any(|s| s.order_kg_per_day > 0.0))
    })
}

/// A standing order of `kg_per_day` of a supply in a region (0 stops).
pub(crate) fn set_order(
    data: &mut SaveData,
    region: u32,
    supply: &str,
    kg_per_day: f64,
    settings: &AnimalSupplySettings,
) -> Result<(), EconomyError> {
    require(
        kg_per_day.is_finite() && (0.0..=MAXIMUM_ORDER_KG_PER_DAY).contains(&kg_per_day),
        "invalid daily animal supply order",
    )?;
    settings.validate()?;
    settings.of(supply)?;
    let pop = population(data, region)?;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("no market".into()))?;
    let markets = market
        .animal_supply
        .get_or_insert_with(|| AnimalSupplyMarkets {
            settings: settings.clone(),
            regions: BTreeMap::new(),
        });
    if !markets.regions.contains_key(&region) {
        let mut supplies = BTreeMap::new();
        for s in ANIMAL_SUPPLIES {
            supplies.insert(
                s.to_owned(),
                AnimalOrderState {
                    pool_kg: markets.settings.daily_cap(s, pop)?,
                    order_kg_per_day: 0.0,
                    last_buy: None,
                },
            );
        }
        markets.regions.insert(region, supplies);
    }
    markets
        .regions
        .get_mut(&region)
        .and_then(|r| r.get_mut(supply))
        .ok_or_else(|| EconomyError::Invalid(format!("no animal supply of {supply}")))?
        .order_kg_per_day = kg_per_day;
    Ok(())
}

pub(crate) fn advance_day(
    data: &mut SaveData,
    reserved_silver: u64,
) -> Result<Vec<AnimalDelivery>, EconomyError> {
    let Some(markets) = slot(data) else {
        return Ok(Vec::new());
    };
    let mut available = data.state.funds.saturating_sub(reserved_silver);
    let settings = markets.settings.clone();
    let regions: Vec<u32> = markets.regions.keys().copied().collect();
    let mut deliveries = Vec::new();
    for region in regions {
        let pop = population(data, region)?;
        for supply in ANIMAL_SUPPLIES {
            let price = settings.of(supply)?.price_silver_per_kg;
            let bones = (supply == SUPPLY_BONE)
                .then(|| bone_pool(data, region))
                .flatten();
            let cap = match bones {
                Some((kg, _)) => kg,
                None => settings.daily_cap(supply, pop)?,
            };
            let Some(state) = data
                .state
                .market
                .as_mut()
                .and_then(|m| m.animal_supply.as_mut())
                .and_then(|m| m.regions.get_mut(&region))
                .and_then(|r| r.get_mut(supply))
            else {
                continue;
            };
            state.pool_kg = cap;
            let order = state.order_kg_per_day;
            if order <= 0.0 {
                state.last_buy = None;
                continue;
            }
            let wanted = order.min(cap);
            if wanted <= 1e-12 {
                state.last_buy = Some(FeedBuyOutcome::ShortSupply {
                    ordered_kg: order,
                    bought_kg: 0.0,
                    spent_silver: 0,
                });
                continue;
            }
            let cost = (wanted * price).round().max(1.0) as u64;
            if cost > available {
                state.last_buy = Some(FeedBuyOutcome::InsufficientFunds { ordered_kg: order });
                continue;
            }
            available -= cost;
            state.pool_kg = (cap - wanted).max(0.0);
            state.last_buy = Some(if cap + 1e-9 < order {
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
            if let Some((_, ash)) = bones
                && let Some(market) = data
                    .state
                    .market
                    .as_mut()
                    .and_then(|m| m.fertilizer.as_mut())
                    .and_then(|f| f.markets.get_mut(&region))
            {
                market.bone_ash_pool_kg = (market.bone_ash_pool_kg - wanted * ash).max(0.0);
            }
            deliveries.push(AnimalDelivery {
                region,
                supply: supply.to_owned(),
                micrograms: (wanted * 1e9).round() as u128,
                spent_silver: cost,
            });
        }
    }
    Ok(deliveries)
}

pub(crate) fn view(data: &SaveData, region: u32) -> Result<Option<AnimalRegionView>, EconomyError> {
    let Ok(pop) = population(data, region) else {
        return Ok(None);
    };
    let started = slot(data).and_then(|m| m.regions.get(&region).map(|r| (m, r)));
    let (settings, state) = match started {
        Some((m, r)) => (m.settings.clone(), Some(r)),
        None => (AnimalSupplySettings::bundled()?, None),
    };
    let mut supplies = Vec::new();
    for supply in ANIMAL_SUPPLIES {
        let cap = match (supply == SUPPLY_BONE)
            .then(|| bone_pool(data, region))
            .flatten()
        {
            Some((kg, _)) => kg,
            None => settings.daily_cap(supply, pop)?,
        };
        let st = state.and_then(|r| r.get(supply));
        supplies.push(AnimalView {
            supply: supply.to_owned(),
            price_silver_per_kg: settings.of(supply)?.price_silver_per_kg,
            daily_cap_kg: cap,
            available_today_kg: st.map_or(cap, |s| s.pool_kg),
            order_kg_per_day: st.map_or(0.0, |s| s.order_kg_per_day),
            last_buy: st.and_then(|s| s.last_buy.clone()),
        });
    }
    Ok(Some(AnimalRegionView {
        region,
        started: state.is_some(),
        supplies,
    }))
}

pub(crate) fn validate(data: &SaveData) -> Result<(), EconomyError> {
    let Some(markets) = slot(data) else {
        return Ok(());
    };
    markets.settings.validate()?;
    for (&region, supplies) in &markets.regions {
        require(
            region == 1 || data.state.cities.contains_key(&region),
            "unknown animal supply region",
        )?;
        require(
            supplies.len() == ANIMAL_SUPPLIES.len()
                && ANIMAL_SUPPLIES.iter().all(|s| supplies.contains_key(*s)),
            "animal supplies",
        )?;
        for s in supplies.values() {
            require(
                s.pool_kg.is_finite()
                    && s.pool_kg >= 0.0
                    && s.order_kg_per_day.is_finite()
                    && s.order_kg_per_day >= 0.0,
                "invalid animal supply state",
            )?;
        }
    }
    Ok(())
}
