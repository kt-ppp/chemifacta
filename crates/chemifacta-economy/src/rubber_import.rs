//! POLY1e (docs/process/POLY1e.md): crude rubber imported at the port, as the
//! coconut oil of the soap makers. The port's arrivals gather up to a year's
//! cap; a standing order buys from them each day at the port's price, into
//! the port region's warehouse. The settings are captured into a save, by a
//! replayed command, at its first rubber works, so a save never reads new
//! defaults.
use serde::{Deserialize, Serialize};

use crate::{EconomyError, FeedBuyOutcome, SaveData, require};

const SETTINGS: &str = include_str!("../../../data/economy/rubber-works.toml");
const DAYS_PER_YEAR: f64 = 365.0;
const MAXIMUM_ORDER_KG_PER_DAY: f64 = 1_000_000_000.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubberImportSettings {
    pub port_region: u32,
    pub crude_rubber_silver_per_kg: f64,
    pub cap_kg_per_year: f64,
}

#[derive(Deserialize)]
struct WorksFile {
    import: RubberImportSettings,
}

impl RubberImportSettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let file: WorksFile =
            toml::from_str(SETTINGS).map_err(|e| EconomyError::Invalid(e.to_string()))?;
        file.import.validate()?;
        Ok(file.import)
    }

    fn validate(&self) -> Result<(), EconomyError> {
        require(
            self.port_region >= 1
                && self.crude_rubber_silver_per_kg.is_finite()
                && self.crude_rubber_silver_per_kg > 0.0
                && self.cap_kg_per_year.is_finite()
                && self.cap_kg_per_year > 0.0,
            "invalid rubber import settings",
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubberImport {
    pub settings: RubberImportSettings,
    /// Crude rubber arrived and not yet bought, kg.
    pub pool_kg: f64,
    pub order_kg_per_day: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_buy: Option<FeedBuyOutcome>,
}

/// A day's bought crude rubber, for the port region's warehouse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubberDelivery {
    pub region: u32,
    pub micrograms: u128,
    pub spent_silver: u64,
}

fn slot(data: &SaveData) -> Option<&RubberImport> {
    data.state.market.as_ref()?.rubber_import.as_ref()
}

pub(crate) fn view(data: &SaveData) -> Option<RubberImport> {
    slot(data).cloned()
}

pub(crate) fn adopted(data: &SaveData) -> bool {
    slot(data).is_some()
}

pub(crate) fn adopt(
    data: &mut SaveData,
    settings: RubberImportSettings,
) -> Result<(), EconomyError> {
    settings.validate()?;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("no market".into()))?;
    require(
        market.rubber_import.is_none(),
        "rubber import already started",
    )?;
    market.rubber_import = Some(RubberImport {
        settings,
        pool_kg: 0.0,
        order_kg_per_day: 0.0,
        last_buy: None,
    });
    Ok(())
}

pub(crate) fn set_order(data: &mut SaveData, kg_per_day: f64) -> Result<(), EconomyError> {
    require(
        kg_per_day.is_finite() && (0.0..=MAXIMUM_ORDER_KG_PER_DAY).contains(&kg_per_day),
        "invalid daily purchase order",
    )?;
    data.state
        .market
        .as_mut()
        .and_then(|m| m.rubber_import.as_mut())
        .ok_or_else(|| EconomyError::Invalid("rubber import not started".into()))?
        .order_kg_per_day = kg_per_day;
    Ok(())
}

/// The day's arrivals and the standing order, paid from the funds less what
/// is reserved for the day's other charges.
pub(crate) fn advance_day(
    data: &mut SaveData,
    reserved_silver: u64,
) -> Result<Option<RubberDelivery>, EconomyError> {
    let available = data.state.funds.saturating_sub(reserved_silver);
    let Some(import) = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.rubber_import.as_mut())
    else {
        return Ok(None);
    };
    let s = &import.settings;
    import.pool_kg =
        (import.pool_kg + s.cap_kg_per_year / DAYS_PER_YEAR).clamp(0.0, s.cap_kg_per_year);
    let order = import.order_kg_per_day;
    if order <= 0.0 {
        import.last_buy = None;
        return Ok(None);
    }
    let available_kg = import.pool_kg;
    let wanted = order.min(available_kg);
    if wanted <= 1e-12 {
        import.last_buy = Some(FeedBuyOutcome::ShortSupply {
            ordered_kg: order,
            bought_kg: 0.0,
            spent_silver: 0,
        });
        return Ok(None);
    }
    let cost = (wanted * s.crude_rubber_silver_per_kg).round().max(1.0) as u64;
    if cost > available {
        import.last_buy = Some(FeedBuyOutcome::InsufficientFunds { ordered_kg: order });
        return Ok(None);
    }
    import.pool_kg = (import.pool_kg - wanted).max(0.0);
    import.last_buy = Some(if available_kg + 1e-9 < order {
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
    Ok(Some(RubberDelivery {
        region: s.port_region,
        micrograms: (wanted * 1e9).round() as u128,
        spent_silver: cost,
    }))
}

pub(crate) fn validate(data: &SaveData) -> Result<(), EconomyError> {
    let Some(import) = slot(data) else {
        return Ok(());
    };
    import.settings.validate()?;
    require(
        import.pool_kg.is_finite()
            && import.pool_kg >= 0.0
            && import.order_kg_per_day.is_finite()
            && import.order_kg_per_day >= 0.0,
        "invalid rubber import state",
    )
}
