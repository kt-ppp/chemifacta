//! FERM1-2: the regional supply of the three crops (docs/process/FERM1.md Q1
//! and Q6, docs/design/ferm1-fermentation.md): grain, sugar root and tuber
//! are bought from the region's farms as the skim milk of POLY1c-2 is, up to
//! a cap of the region's population and its climate tier of the crop, at
//! the tier's price, by a standing daily order. Nothing is stocked on the
//! farm: the day's cap is the day's supply.
//!
//! The market's state starts with a region's first order (the settings are
//! captured into the save then, so the replay of the journal is the same
//! whatever the bundled file says later).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{EconomyError, FeedBuyOutcome, SaveData, require};

const SETTINGS: &str = include_str!("../../../data/economy/fermentation-works.toml");
const DAYS_PER_YEAR: f64 = 365.0;
const MAXIMUM_ORDER_KG_PER_DAY: f64 = 1_000_000_000.0;

/// The crops, by the code of the order.
pub const CROP_GRAIN: &str = "grain";
pub const CROP_ROOT: &str = "root";
pub const CROP_TUBER: &str = "tuber";
pub const CROPS: [&str; 3] = [CROP_GRAIN, CROP_ROOT, CROP_TUBER];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropClimateTier {
    pub climate_zone: String,
    pub cap_multiplier: f64,
    pub price_multiplier: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropSettings {
    pub base_price_silver_per_kg: f64,
    pub base_cap_kg_per_person_year: f64,
    pub climate_tiers: Vec<CropClimateTier>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropSupplySettings {
    pub grain: CropSettings,
    pub root: CropSettings,
    pub tuber: CropSettings,
}

#[derive(Deserialize)]
struct WorksFile {
    crop_supply: CropSupplySettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropState {
    pub pool_kg: f64,
    pub order_kg_per_day: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_buy: Option<FeedBuyOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropRegionState {
    pub climate_zone: String,
    pub crops: BTreeMap<String, CropState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropSupplyMarkets {
    pub settings: CropSupplySettings,
    pub regions: BTreeMap<u32, CropRegionState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropDelivery {
    pub region: u32,
    pub crop: String,
    pub micrograms: u128,
    pub spent_silver: u64,
}

/// One crop of a region as the order panel reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CropView {
    pub crop: String,
    pub price_silver_per_kg: f64,
    pub annual_cap_kg: f64,
    pub daily_cap_kg: f64,
    pub available_today_kg: f64,
    pub order_kg_per_day: f64,
    pub last_buy: Option<FeedBuyOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CropRegionView {
    pub region: u32,
    pub climate_zone: String,
    pub started: bool,
    pub crops: Vec<CropView>,
}

impl CropSettings {
    fn validate(&self) -> Result<(), EconomyError> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        require(
            pos(self.base_price_silver_per_kg)
                && pos(self.base_cap_kg_per_person_year)
                && !self.climate_tiers.is_empty()
                && self.climate_tiers.iter().all(|t| {
                    !t.climate_zone.is_empty() && pos(t.cap_multiplier) && pos(t.price_multiplier)
                }),
            "invalid crop supply settings",
        )
    }

    pub fn tier(&self, climate_zone: &str) -> Result<&CropClimateTier, EconomyError> {
        self.climate_tiers
            .iter()
            .find(|t| t.climate_zone == climate_zone)
            .ok_or_else(|| {
                EconomyError::Invalid(format!("unknown crop climate tier {climate_zone}"))
            })
    }

    /// `(price_silver_per_kg, annual_cap_kg, daily_cap_kg)` of a population.
    pub fn terms(
        &self,
        population: u64,
        climate_zone: &str,
    ) -> Result<(f64, f64, f64), EconomyError> {
        let tier = self.tier(climate_zone)?;
        let annual = population as f64 * self.base_cap_kg_per_person_year * tier.cap_multiplier;
        Ok((
            self.base_price_silver_per_kg * tier.price_multiplier,
            annual,
            annual / DAYS_PER_YEAR,
        ))
    }
}

impl CropSupplySettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let file: WorksFile =
            toml::from_str(SETTINGS).map_err(|e| EconomyError::Invalid(e.to_string()))?;
        file.crop_supply.validate()?;
        Ok(file.crop_supply)
    }

    fn validate(&self) -> Result<(), EconomyError> {
        for crop in CROPS {
            self.of(crop)?.validate()?;
        }
        Ok(())
    }

    pub fn of(&self, crop: &str) -> Result<&CropSettings, EconomyError> {
        match crop {
            CROP_GRAIN => Ok(&self.grain),
            CROP_ROOT => Ok(&self.root),
            CROP_TUBER => Ok(&self.tuber),
            _ => Err(EconomyError::Invalid(format!("unknown crop {crop}"))),
        }
    }
}

fn slot(data: &SaveData) -> Option<&CropSupplyMarkets> {
    data.state.market.as_ref()?.crop_supply.as_ref()
}

pub(crate) fn population(data: &SaveData, region: u32) -> Result<u64, EconomyError> {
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

pub(crate) fn has_active_orders(data: &SaveData) -> bool {
    slot(data).is_some_and(|m| {
        m.regions
            .values()
            .any(|r| r.crops.values().any(|c| c.order_kg_per_day > 0.0))
    })
}

/// A standing order of `kg_per_day` of a crop in a region (0 stops). The
/// first order of a save starts the market with `settings`; the first order
/// of a region records its climate tier.
pub(crate) fn set_order(
    data: &mut SaveData,
    region: u32,
    crop: &str,
    kg_per_day: f64,
    climate_zone: &str,
    settings: &CropSupplySettings,
) -> Result<(), EconomyError> {
    require(
        kg_per_day.is_finite() && (0.0..=MAXIMUM_ORDER_KG_PER_DAY).contains(&kg_per_day),
        "invalid daily crop purchase order",
    )?;
    settings.validate()?;
    settings.of(crop)?;
    let pop = population(data, region)?;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("no market".into()))?;
    let supply = market.crop_supply.get_or_insert_with(|| CropSupplyMarkets {
        settings: settings.clone(),
        regions: BTreeMap::new(),
    });
    if !supply.regions.contains_key(&region) {
        let mut crops = BTreeMap::new();
        for c in CROPS {
            let (_, _, daily) = supply.settings.of(c)?.terms(pop, climate_zone)?;
            crops.insert(
                c.to_owned(),
                CropState {
                    pool_kg: daily,
                    order_kg_per_day: 0.0,
                    last_buy: None,
                },
            );
        }
        supply.regions.insert(
            region,
            CropRegionState {
                climate_zone: climate_zone.to_owned(),
                crops,
            },
        );
    }
    let entry = supply
        .regions
        .get_mut(&region)
        .and_then(|r| r.crops.get_mut(crop))
        .ok_or_else(|| EconomyError::Invalid(format!("no crop supply of {crop}")))?;
    entry.order_kg_per_day = kg_per_day;
    Ok(())
}

pub(crate) fn advance_day(
    data: &mut SaveData,
    reserved_silver: u64,
) -> Result<Vec<CropDelivery>, EconomyError> {
    if slot(data).is_none() {
        return Ok(Vec::new());
    }
    let mut available = data.state.funds.saturating_sub(reserved_silver);
    let mut terms: BTreeMap<(u32, &'static str), (f64, f64)> = BTreeMap::new();
    {
        let supply = slot(data).expect("checked above");
        for (&r, st) in &supply.regions {
            let pop = population(data, r)?;
            for crop in CROPS {
                let (price, _, daily) = supply.settings.of(crop)?.terms(pop, &st.climate_zone)?;
                terms.insert((r, crop), (price, daily));
            }
        }
    }
    let supply = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.crop_supply.as_mut())
        .expect("checked above");
    let mut deliveries = Vec::new();
    for (&region, st) in &mut supply.regions {
        for crop in CROPS {
            let (price, daily_cap) = terms[&(region, crop)];
            let Some(c) = st.crops.get_mut(crop) else {
                continue;
            };
            // Nothing is stocked on the farm: the day's output is the day's pool.
            c.pool_kg = daily_cap;
            let order = c.order_kg_per_day;
            if order <= 0.0 {
                c.last_buy = None;
                continue;
            }
            let wanted = order.min(c.pool_kg);
            if wanted <= 1e-12 {
                c.last_buy = Some(FeedBuyOutcome::ShortSupply {
                    ordered_kg: order,
                    bought_kg: 0.0,
                    spent_silver: 0,
                });
                continue;
            }
            let cost = (wanted * price).round().max(1.0) as u64;
            if cost > available {
                c.last_buy = Some(FeedBuyOutcome::InsufficientFunds { ordered_kg: order });
                continue;
            }
            available -= cost;
            let short = daily_cap + 1e-9 < order;
            c.pool_kg = (c.pool_kg - wanted).max(0.0);
            c.last_buy = Some(if short {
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
            deliveries.push(CropDelivery {
                region,
                crop: crop.to_owned(),
                micrograms: (wanted * 1e9).round() as u128,
                spent_silver: cost,
            });
        }
    }
    Ok(deliveries)
}

pub(crate) fn view(
    data: &SaveData,
    region: u32,
    climate_hint: Option<&str>,
) -> Result<Option<CropRegionView>, EconomyError> {
    let Ok(pop) = population(data, region) else {
        return Ok(None);
    };
    let started = slot(data).and_then(|s| s.regions.get(&region).map(|r| (s, r)));
    let (settings, climate, state) = match started {
        Some((s, r)) => (s.settings.clone(), r.climate_zone.clone(), Some(r)),
        None => {
            let Some(c) = climate_hint else {
                return Ok(None);
            };
            (CropSupplySettings::bundled()?, c.to_owned(), None)
        }
    };
    let mut crops = Vec::new();
    for crop in CROPS {
        let (price, annual, daily) = settings.of(crop)?.terms(pop, &climate)?;
        let st = state.and_then(|r| r.crops.get(crop));
        crops.push(CropView {
            crop: crop.to_owned(),
            price_silver_per_kg: price,
            annual_cap_kg: annual,
            daily_cap_kg: daily,
            available_today_kg: st.map_or(daily, |c| c.pool_kg),
            order_kg_per_day: st.map_or(0.0, |c| c.order_kg_per_day),
            last_buy: st.and_then(|c| c.last_buy.clone()),
        });
    }
    Ok(Some(CropRegionView {
        region,
        climate_zone: climate,
        started: state.is_some(),
        crops,
    }))
}

pub(crate) fn validate(data: &SaveData) -> Result<(), EconomyError> {
    let Some(supply) = slot(data) else {
        return Ok(());
    };
    supply.settings.validate()?;
    for (&r, st) in &supply.regions {
        require(
            r == 1 || data.state.cities.contains_key(&r),
            "unknown crop supply region",
        )?;
        require(
            st.crops.keys().map(String::as_str).eq(CROPS),
            "crop supply crops",
        )?;
        for crop in CROPS {
            supply.settings.of(crop)?.tier(&st.climate_zone)?;
            let c = &st.crops[crop];
            require(
                c.pool_kg.is_finite()
                    && c.pool_kg >= 0.0
                    && c.order_kg_per_day.is_finite()
                    && c.order_kg_per_day >= 0.0,
                "invalid crop supply state",
            )?;
        }
    }
    Ok(())
}
