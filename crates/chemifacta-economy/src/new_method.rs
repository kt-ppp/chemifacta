//! ECON4d (docs/process/ECON4.md 10, docs/design/econ3-price-eras.md): the new
//! method of the three basic chemicals. A city that is sold sulfuric acid, soda
//! ash or caustic soda by the player learns to make it the player's way: the
//! capacity of the new method, M (kg a day, one per city and chemical), follows
//! the player's sales and adds a band to the city's supply curve whose costs are
//! the cost of a works of the game (docs/process/ECON4.md 2.2).
//!
//! M(today) = M(yesterday) + (what the player sold the city today - M(yesterday)) / tau.
//!
//! M comes only from the player's sales: with none it stays at 0 and every curve
//! is exactly the one before. It falls back when the player stops selling [the
//! formula]; time alone changes nothing. The settings are captured in the save by
//! one replayed command (`AdoptNewMethods`) when a new game starts, so a save
//! without them is not linked and keeps its bytes.
//!
//! The basic prices of the day (`BasicIndex`) are the clearing prices of the
//! three markets with and without the new method, with no sale of the day (so
//! that the order of a day's deals does not matter). The later wares' merchant
//! prices and the markets' reference prices follow them (`price_links`).
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{EconomyError, SaveData, require};

const DATA: &str = include_str!("../../../data/economy/new-methods.toml");

/// The three basic chemicals, by their market component.
pub const ACID: &str = "H2SO4";
pub const SODA: &str = "Na2CO3";
pub const CAUSTIC: &str = crate::ceramics_market::CAUSTIC;

/// The new method's supply of a city's market, per D0 and per P0: a capacity
/// spread evenly over a band of costs (as the incumbents').
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NewBand {
    pub(crate) capacity: f64,
    center: f64,
    width: f64,
}

impl NewBand {
    pub(crate) fn new(capacity: f64, cost_low: f64, cost_high: f64) -> Self {
        Self {
            capacity,
            center: 0.5 * (cost_low + cost_high),
            width: cost_high - cost_low,
        }
    }

    fn position(&self, x: f64) -> f64 {
        0.5 + (x - self.center) / self.width
    }

    pub(crate) fn floor(&self) -> f64 {
        self.center - 0.5 * self.width
    }

    pub(crate) fn top(&self) -> f64 {
        self.center + 0.5 * self.width
    }

    /// The output at price x, per D0.
    pub(crate) fn supply(&self, x: f64) -> f64 {
        self.capacity * self.position(x).clamp(0.0, 1.0)
    }

    /// ∫ supply dx (only differences are used).
    pub(crate) fn primitive(&self, x: f64) -> f64 {
        let g = self.position(x);
        self.capacity
            * if g <= 0.0 {
                0.0
            } else if g < 1.0 {
                0.5 * self.width * g * g
            } else {
                self.width * (g - 0.5)
            }
    }
}

/// One chemical's costs under the new method, silver per kg [estimate].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewMethodWare {
    /// The market component: `H2SO4`, `Na2CO3` or `caustic_soda`.
    pub component: String,
    pub cost_low_silver_per_kg: f64,
    pub cost_high_silver_per_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewMethodSettings {
    /// The days the capacity takes to follow the sales [provisional].
    pub tau_days: f64,
    /// The incumbents' causticizing cost of a kg of NaOH: this many kg of soda
    /// ash at the city's price plus this much silver (ELEC2d decision 2, the
    /// caustic soda market's own settings). Before that market starts, the
    /// caustic soda's price follows the soda ash's by it.
    pub causticizing_soda_ash_kg_per_kg: f64,
    pub causticizing_other_silver_per_kg: f64,
    pub wares: Vec<NewMethodWare>,
}

impl NewMethodSettings {
    /// The settings of data/economy/new-methods.toml.
    pub fn bundled() -> Result<Self, EconomyError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            schema_version: u32,
            classification: String,
            tau_days: f64,
            causticizing_soda_ash_kg_per_kg: f64,
            causticizing_other_silver_per_kg: f64,
            wares: Vec<NewMethodWare>,
        }
        let file: File = toml::from_str(DATA)?;
        require(
            file.schema_version == 1 && file.classification == "provisional",
            "unknown new method data",
        )?;
        let settings = Self {
            tau_days: file.tau_days,
            causticizing_soda_ash_kg_per_kg: file.causticizing_soda_ash_kg_per_kg,
            causticizing_other_silver_per_kg: file.causticizing_other_silver_per_kg,
            wares: file.wares,
        };
        settings.validate()?;
        Ok(settings)
    }

    pub(crate) fn validate(&self) -> Result<(), EconomyError> {
        require(
            self.tau_days.is_finite()
                && (1.0..=3650.0).contains(&self.tau_days)
                && self.causticizing_soda_ash_kg_per_kg.is_finite()
                && self.causticizing_soda_ash_kg_per_kg > 0.0
                && self.causticizing_other_silver_per_kg.is_finite()
                && self.causticizing_other_silver_per_kg >= 0.0
                && self.wares.len() == 3
                && [ACID, SODA, CAUSTIC]
                    .iter()
                    .all(|c| self.wares.iter().filter(|w| w.component == *c).count() == 1)
                && self.wares.iter().all(|w| {
                    w.cost_low_silver_per_kg.is_finite()
                        && w.cost_high_silver_per_kg.is_finite()
                        && 0.0 < w.cost_low_silver_per_kg
                        && w.cost_low_silver_per_kg < w.cost_high_silver_per_kg
                        && w.cost_high_silver_per_kg <= 1e6
                }),
            "invalid new method settings",
        )
    }

    fn ware(&self, component: &str) -> Option<&NewMethodWare> {
        self.wares.iter().find(|w| w.component == component)
    }
}

/// The new methods of a save (inside the founding market's state).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewMethods {
    pub(crate) settings: NewMethodSettings,
    pub(crate) adopted_day: u64,
    /// M, kg a day, by planet region and component. A city or chemical that was
    /// never sold has none (M = 0).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) capacity_kg_per_day: BTreeMap<u32, BTreeMap<String, f64>>,
}

fn state(data: &SaveData) -> Option<&NewMethods> {
    data.state.market.as_ref()?.new_methods.as_ref()
}

/// Start the new methods once, in a market that has the demand model.
pub(crate) fn adopt(data: &mut SaveData, settings: NewMethodSettings) -> Result<(), EconomyError> {
    settings.validate()?;
    let adopted_day = data.state.day;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("the new methods need the demand model".into()))?;
    require(market.new_methods.is_none(), "the new methods start once")?;
    market.new_methods = Some(NewMethods {
        settings,
        adopted_day,
        capacity_kg_per_day: BTreeMap::new(),
    });
    Ok(())
}

pub(crate) fn started(data: &SaveData) -> bool {
    state(data).is_some()
}

/// M of a city's chemical, kg a day (0 without the new methods).
pub(crate) fn capacity_kg(data: &SaveData, region: u32, component: &str) -> f64 {
    state(data)
        .and_then(|s| s.capacity_kg_per_day.get(&region))
        .and_then(|c| c.get(component))
        .copied()
        .unwrap_or(0.0)
}

/// The new method's band in a market of reference price `p0` and reference
/// demand `d0` kg a day (None: no capacity, the curve stays as it was).
pub(crate) fn band(
    data: &SaveData,
    region: u32,
    component: &str,
    p0: f64,
    d0: f64,
) -> Option<NewBand> {
    let m = capacity_kg(data, region, component);
    if m <= 0.0 || p0.is_nan() || p0 <= 0.0 || d0.is_nan() || d0 <= 0.0 {
        return None;
    }
    let ware = state(data)?.settings.ware(component)?;
    Some(NewBand::new(
        m / d0,
        ware.cost_low_silver_per_kg / p0,
        ware.cost_high_silver_per_kg / p0,
    ))
}

/// What the player sold a city today, by component, before the day closes.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Sales(BTreeMap<&'static str, f64>);

pub(crate) fn sales_today(data: &SaveData, region: u32) -> Option<Sales> {
    state(data)?;
    let mut sales = BTreeMap::new();
    for component in [ACID, SODA] {
        if let Some((today, _)) = crate::market::city_supply(data, region, component) {
            sales.insert(component, today);
        }
    }
    if let Some(kg) =
        crate::ceramics_market::sold_today_kg(data, region, crate::ceramics_market::Ware::Caustic)
    {
        sales.insert(CAUSTIC, kg);
    }
    Some(Sales(sales))
}

/// Move M a step towards the day's sales (after the day's markets closed).
pub(crate) fn close_day(data: &mut SaveData, region: u32, sales: Option<Sales>) {
    let Some(sales) = sales else {
        return;
    };
    let Some(state) = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.new_methods.as_mut())
    else {
        return;
    };
    let tau = state.settings.tau_days;
    for (component, sold) in sales.0 {
        let m = state
            .capacity_kg_per_day
            .get(&region)
            .and_then(|c| c.get(component))
            .copied()
            .unwrap_or(0.0);
        if m == 0.0 && sold == 0.0 {
            continue;
        }
        let mut next = m + (sold - m) / tau;
        if next < 1e-9 {
            next = 0.0;
        }
        let city = state.capacity_kg_per_day.entry(region).or_default();
        if next == 0.0 {
            city.remove(component);
            if city.is_empty() {
                state.capacity_kg_per_day.remove(&region);
            }
        } else {
            city.insert(component.to_owned(), next);
        }
    }
}

/// The basic chemicals' prices of the day against the base era's, as the ratio
/// of each market's clearing price (no sale of the day) with the new method to
/// the one without it: 1 where the new method has no capacity.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BasicIndex {
    pub h2so4: f64,
    pub na2co3: f64,
    pub naoh: f64,
}

impl BasicIndex {
    pub const NONE: Self = Self {
        h2so4: 1.0,
        na2co3: 1.0,
        naoh: 1.0,
    };
}

/// The index of a city's day (None: the save has no new methods, or the city no
/// markets).
pub(crate) fn basic_index(data: &SaveData, region: u32) -> Option<BasicIndex> {
    let state = state(data)?;
    let ratio = |with: Option<f64>, without: Option<f64>| match (with, without) {
        (Some(a), Some(b)) if b > 0.0 => a / b,
        _ => 1.0,
    };
    let soda = |with_new_method| crate::market::soda_zero_price(data, region, with_new_method);
    // The caustic soda market's own price, or before it starts (and where it
    // has no market) the incumbents' causticizing cost at the soda ash's.
    let caustic = |with_new_method| {
        crate::ceramics_market::caustic_zero_price(data, region, with_new_method).or_else(|| {
            let ware = crate::ceramics_market::adopted(data, crate::ceramics_market::Ware::Caustic);
            if ware {
                return None;
            }
            soda(with_new_method).map(|p| {
                state.settings.causticizing_soda_ash_kg_per_kg * p
                    + state.settings.causticizing_other_silver_per_kg
            })
        })
    };
    Some(BasicIndex {
        h2so4: ratio(
            crate::chemical_market::zero_price(data, region, true),
            crate::chemical_market::zero_price(data, region, false),
        ),
        na2co3: ratio(soda(true), soda(false)),
        naoh: ratio(caustic(true), caustic(false)),
    })
}
