//! ECON2b-1 (docs/design/econ2-merchant-prices.md, docs/economy/ECON2b-1.md):
//! the merchant's sulfuric acid and ammonia as two-sided model A markets, one
//! in every city. The day's net quantity u (the player's sales less the
//! works' purchases, per D0) prices both on one curve min(x(u), r_out):
//! `residual::TwoSided`. Acid sales move here from P7. The works of a region
//! buy from their city's market during the regional day in factory number
//! order, each lot paid the integral over its own part of the curve
//! (decision 6), and the economy records the day's total. The settings are
//! captured in the save by one replayed command (`adopt_chemical_markets`):
//! when a new game starts, or on an older save's next day. HP1e-2 adds a
//! nitric acid market of the same form, captured at a save's first nitric
//! acid works (`adopt_nitric_market`); no works buys from it.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    EconomyError, OperatingPrice, ReagentPrice, SaveData, config, require,
    residual::{Curve, TwoSided},
};

const DATA: &str = include_str!("../../../data/economy/chemical-markets.toml");
const NITRIC_DATA: &str = include_str!("../../../data/economy/nitric-market.toml");

/// The nitric acid market's component (as in the economy's market views).
pub const NITRIC_COMPONENT: &str = "HNO3";

/// The settings of data/economy/nitric-market.toml.
pub fn bundled_nitric_settings() -> Result<ChemicalSettings, EconomyError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        schema_version: u32,
        classification: String,
        nitric_acid: ChemicalSettings,
    }
    let file: File = toml::from_str(NITRIC_DATA)?;
    require(
        file.schema_version == 1 && file.classification == "provisional",
        "unknown nitric acid market data",
    )?;
    file.nitric_acid.validate()?;
    Ok(file.nitric_acid)
}

/// The merchant chemicals priced by these markets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MerchantChemical {
    SulfuricAcid,
    Ammonia,
}

impl MerchantChemical {
    pub const ALL: [Self; 2] = [Self::SulfuricAcid, Self::Ammonia];

    /// The market component (as in the economy's market views).
    pub fn component(self) -> &'static str {
        match self {
            Self::SulfuricAcid => "H2SO4",
            Self::Ammonia => "NH3",
        }
    }

    pub fn of_component(component: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.component() == component)
    }

    /// Whether a lot's species of this formula is the chemical itself (the
    /// process species write either order of the elements).
    pub fn is_formula(self, formula: &str) -> bool {
        match self {
            Self::SulfuricAcid => matches!(formula, "H2SO4" | "H2O4S"),
            Self::Ammonia => matches!(formula, "NH3" | "H3N"),
        }
    }
}

/// One chemical's market. Prices are silver per kg of the pure substance
/// before the city's freight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChemicalSettings {
    /// P0.
    pub reference_price_per_kg: f64,
    /// D0 per person and year, kg of the pure substance.
    pub kg_per_person_year: f64,
    /// |ε| of the buyers' demand.
    pub elasticity: f64,
    /// K / D0 of the incumbents, and their cost band per P0.
    pub incumbent_capacity_ratio: f64,
    pub incumbent_cost_low_ratio: f64,
    pub incumbent_cost_high_ratio: f64,
    /// The outside supply's price.
    pub outside_price_per_kg: f64,
    /// ECON2c: maximum kg/year the outside supply can deliver in one city
    /// (None in pre-ECON2c saves).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_annual_cap_kg: Option<f64>,
    /// Whether the city's acid freight (BAL7b F2) is added to both prices.
    pub regional_freight: bool,
}

impl ChemicalSettings {
    fn curve(&self) -> Curve {
        Curve::banded(
            self.elasticity,
            self.incumbent_capacity_ratio,
            self.incumbent_cost_low_ratio,
            self.incumbent_cost_high_ratio,
        )
    }

    /// The city's two prices (with its freight) and two-sided curve.
    fn in_city(&self, freight: f64) -> CityPrices {
        let freight = if self.regional_freight { freight } else { 0.0 };
        let p0 = self.reference_price_per_kg + freight;
        let outside = self.outside_price_per_kg + freight;
        CityPrices {
            p0,
            outside,
            curve: TwoSided::new(self.curve(), outside / p0),
        }
    }

    fn validate(&self) -> Result<(), EconomyError> {
        let p0 = self.reference_price_per_kg;
        let outside = self.outside_price_per_kg;
        let a = self.incumbent_cost_low_ratio;
        let b = self.incumbent_cost_high_ratio;
        require(
            p0.is_finite()
                && (1e-6..=1e6).contains(&p0)
                && self.kg_per_person_year.is_finite()
                && (1e-6..=1000.0).contains(&self.kg_per_person_year)
                && self.elasticity.is_finite()
                && (0.05..=5.0).contains(&self.elasticity)
                && self.incumbent_capacity_ratio.is_finite()
                && (0.01..=100.0).contains(&self.incumbent_capacity_ratio)
                && a.is_finite()
                && b.is_finite()
                && (0.01..=1.0).contains(&a)
                && a + 0.01 <= b
                && b <= 100.0
                && outside.is_finite()
                && outside >= p0
                && outside <= 1e9
                && self
                    .outside_annual_cap_kg
                    .is_none_or(|c| c.is_finite() && c > 0.0 && c <= 1e12)
                // Without the player's trade the price is at most the
                // outside supply's.
                && self.curve().price(0.0) <= outside / p0 + 1e-9,
            "invalid merchant chemical market settings",
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct CityPrices {
    p0: f64,
    outside: f64,
    curve: TwoSided,
}

/// The settings `adopt_chemical_markets` captures: the two markets, and the
/// laboratory's and the pilot plant's prices at their reference prices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChemicalMarketSettings {
    pub sulfuric_acid: ChemicalSettings,
    pub ammonia: ChemicalSettings,
    pub reagent_prices: Vec<ReagentPrice>,
    pub operating_prices: Vec<OperatingPrice>,
}

impl ChemicalMarketSettings {
    /// The settings of data/economy/chemical-markets.toml.
    pub fn bundled() -> Result<Self, EconomyError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            schema_version: u32,
            classification: String,
            sulfuric_acid: ChemicalSettings,
            ammonia: ChemicalSettings,
            reagent_prices: Vec<ReagentPrice>,
            operating_prices: Vec<OperatingPrice>,
        }
        let file: File = toml::from_str(DATA)?;
        require(
            file.schema_version == 1 && file.classification == "provisional",
            "unknown merchant chemical market data",
        )?;
        let settings = Self {
            sulfuric_acid: file.sulfuric_acid,
            ammonia: file.ammonia,
            reagent_prices: file.reagent_prices,
            operating_prices: file.operating_prices,
        };
        settings.validate()?;
        Ok(settings)
    }

    pub fn of(&self, chemical: MerchantChemical) -> &ChemicalSettings {
        match chemical {
            MerchantChemical::SulfuricAcid => &self.sulfuric_acid,
            MerchantChemical::Ammonia => &self.ammonia,
        }
    }

    pub(crate) fn validate(&self) -> Result<(), EconomyError> {
        self.sulfuric_acid.validate()?;
        self.ammonia.validate()?;
        let mut formulas = Vec::new();
        for price in &self.reagent_prices {
            let formula = config::parse_formula(&price.formula)?;
            require(
                !formulas.contains(&formula)
                    && price.silver_per_mol.is_finite()
                    && price.silver_per_mol > 0.0,
                "invalid or duplicate reagent price",
            )?;
            formulas.push(formula);
        }
        let mut items: Vec<&str> = Vec::new();
        for price in &self.operating_prices {
            require(
                !items.contains(&price.item.as_str())
                    && price.silver_per_kg.is_finite()
                    && price.silver_per_kg > 0.0,
                "invalid or duplicate operating price",
            )?;
            items.push(&price.item);
        }
        Ok(())
    }
}

/// One chemical's trade in one city.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChemicalDay {
    /// Pure substance the works bought today and on the previous day, µg.
    bought_today_ug: u64,
    bought_previous_day_ug: u64,
    /// Everything the works bought since the market started, µg.
    bought_ug: u64,
    /// Measured pure kg the player sold since the market started, all
    /// consumed by the city's buyers.
    consumed_kg: f64,
    /// HP1d: ammonia the player sold today and on the previous day, kg (the
    /// acid's sales are the city market's own supply). Omitted when 0.
    #[serde(default, skip_serializing_if = "is_zero_kg")]
    sold_today_kg: f64,
    #[serde(default, skip_serializing_if = "is_zero_kg")]
    sold_previous_day_kg: f64,
    /// Share of the incumbents' capacity that ran on the previous day.
    incumbent_utilization_previous_day: f64,
    /// ECON2c: pure kg purchased from the outside supply so far this year, µg.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    outside_year_ug: u64,
}

fn is_zero_kg(x: &f64) -> bool {
    *x == 0.0
}

fn is_zero_u64(x: &u64) -> bool {
    *x == 0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChemicalRegion {
    /// BAL7b F2: the city's acid freight, silver per kg.
    acid_freight_per_kg: f64,
    sulfuric_acid: ChemicalDay,
    ammonia: ChemicalDay,
}

impl ChemicalRegion {
    fn day(&self, chemical: MerchantChemical) -> &ChemicalDay {
        match chemical {
            MerchantChemical::SulfuricAcid => &self.sulfuric_acid,
            MerchantChemical::Ammonia => &self.ammonia,
        }
    }

    fn day_mut(&mut self, chemical: MerchantChemical) -> &mut ChemicalDay {
        match chemical {
            MerchantChemical::SulfuricAcid => &mut self.sulfuric_acid,
            MerchantChemical::Ammonia => &mut self.ammonia,
        }
    }
}

/// HP1e-2: the nitric acid market of a save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NitricMarket {
    settings: ChemicalSettings,
    adopted_day: u64,
    /// By planet region.
    regions: BTreeMap<u32, ChemicalDay>,
}

/// The merchant chemical markets of a save (inside the founding market's
/// state; absent until `adopt_chemical_markets`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChemicalMarkets {
    settings: ChemicalMarketSettings,
    adopted_day: u64,
    /// City markets by planet region (1 = the founding city).
    regions: BTreeMap<u32, ChemicalRegion>,
    /// HP1e-2: absent until the first nitric acid works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nitric: Option<NitricMarket>,
    /// ECON2c: simulation day when the ECON2c price and cap review was
    /// adopted (absent in saves created before ECON2c).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    price_review_day: Option<u64>,
}

pub(crate) fn markets(data: &SaveData) -> Option<&ChemicalMarkets> {
    data.state.market.as_ref()?.chemicals.as_ref()
}

fn markets_mut(data: &mut SaveData) -> Option<&mut ChemicalMarkets> {
    data.state.market.as_mut()?.chemicals.as_mut()
}

/// D0 of `chemical` in the city of `region`, kg/day (None: no city market).
fn demand(
    data: &SaveData,
    settings: &ChemicalMarketSettings,
    region: u32,
    chemical: MerchantChemical,
) -> Option<f64> {
    let (population, multiplier) =
        crate::market::city_population(data, region, chemical.component())?;
    let days = data.config.market.as_ref()?.days_per_year as f64;
    Some(population as f64 * settings.of(chemical).kg_per_person_year * multiplier / days)
}

/// The player's sales of today and the previous day in the city's market:
/// the acid's are the city market's supply, the ammonia's are kept here
/// (HP1d).
fn sold(data: &SaveData, region: u32, chemical: MerchantChemical) -> (f64, f64) {
    match chemical {
        MerchantChemical::SulfuricAcid => {
            crate::market::city_supply(data, region, chemical.component()).unwrap_or((0.0, 0.0))
        }
        MerchantChemical::Ammonia => markets(data)
            .and_then(|m| m.regions.get(&region))
            .map_or((0.0, 0.0), |r| {
                (r.ammonia.sold_today_kg, r.ammonia.sold_previous_day_kg)
            }),
    }
}

fn kg(micrograms: u64) -> f64 {
    micrograms as f64 / 1e9
}

/// One city's market of one chemical as it stands.
struct Standing {
    p0: f64,
    outside: f64,
    curve: TwoSided,
    demand: f64,
}

fn standing(
    data: &SaveData,
    region: u32,
    chemical: MerchantChemical,
) -> Option<(Standing, &ChemicalDay)> {
    standing_with(data, region, chemical, true)
}

/// `standing`, with or without ECON4d's new method (the acid's only).
fn standing_with(
    data: &SaveData,
    region: u32,
    chemical: MerchantChemical,
    with_new_method: bool,
) -> Option<(Standing, &ChemicalDay)> {
    let all = markets(data)?;
    let city = all.regions.get(&region)?;
    let settings = all.settings.of(chemical);
    let prices = settings.in_city(city.acid_freight_per_kg);
    let demand = demand(data, &all.settings, region, chemical)?;
    let curve = match chemical {
        MerchantChemical::SulfuricAcid if with_new_method => {
            match crate::new_method::band(data, region, crate::new_method::ACID, prices.p0, demand)
            {
                Some(band) => TwoSided::new(
                    settings.curve().with_new_method(Some(band)),
                    prices.outside / prices.p0,
                ),
                None => prices.curve,
            }
        }
        _ => prices.curve,
    };
    Some((
        Standing {
            p0: prices.p0,
            outside: prices.outside,
            curve,
            demand,
        },
        city.day(chemical),
    ))
}

/// ECON4d: the acid's price in a city with no sale of the day, silver per
/// kg, with or without the new method.
pub(crate) fn zero_price(data: &SaveData, region: u32, with_new_method: bool) -> Option<f64> {
    let (standing, _) = standing_with(
        data,
        region,
        MerchantChemical::SulfuricAcid,
        with_new_method,
    )?;
    Some(standing.p0 * standing.curve.price(0.0))
}

/// Start the markets: every city market open today, each with its acid
/// freight (`freight`, absent: 0), from the previous day's acid sales.
pub(crate) fn adopt(
    data: &mut SaveData,
    settings: ChemicalMarketSettings,
    freight: &[(u32, f64)],
    fertilizer_p2o5_reference_price_per_kg: Option<f64>,
) -> Result<(), EconomyError> {
    require(
        data.state
            .market
            .as_ref()
            .is_some_and(|m| m.chemicals.is_none()),
        "the merchant chemical markets need the demand model and start once",
    )?;
    settings.validate()?;
    let cities: Vec<u32> = std::iter::once(1)
        .chain(data.state.cities.keys().copied())
        .collect();
    let mut by_region = BTreeMap::new();
    for &(region, value) in freight {
        require(
            cities.contains(&region)
                && value.is_finite()
                && (0.0..=1e6).contains(&value)
                && by_region.insert(region, value).is_none(),
            "invalid merchant acid freight",
        )?;
    }
    let mut regions = BTreeMap::new();
    for region in cities {
        let acid_freight_per_kg = by_region.get(&region).copied().unwrap_or(0.0);
        let mut city = ChemicalRegion {
            acid_freight_per_kg,
            sulfuric_acid: ChemicalDay::default(),
            ammonia: ChemicalDay::default(),
        };
        for chemical in MerchantChemical::ALL {
            let curve = settings.of(chemical).in_city(acid_freight_per_kg).curve;
            let previous = sold(data, region, chemical).1;
            let d0 = demand(data, &settings, region, chemical)
                .ok_or_else(|| EconomyError::Invalid("merchant market without a city".into()))?;
            city.day_mut(chemical).incumbent_utilization_previous_day =
                curve.utilization(previous / d0);
        }
        regions.insert(region, city);
    }
    if let Some(price) = fertilizer_p2o5_reference_price_per_kg {
        require(
            price.is_finite() && (1e-6..=1e6).contains(&price),
            "invalid fertilizer price",
        )?;
        if let Some(fert) = data
            .state
            .market
            .as_mut()
            .and_then(|m| m.fertilizer.as_mut())
        {
            fert.settings.p2o5.reference_price_per_kg = price;
            fert.settings.validate()?;
        }
    }
    let adopted_day = data.state.day;
    let price_review_day = settings
        .sulfuric_acid
        .outside_annual_cap_kg
        .map(|_| adopted_day);
    data.state.market.as_mut().expect("checked above").chemicals = Some(ChemicalMarkets {
        settings,
        adopted_day,
        regions,
        nitric: None,
        price_review_day,
    });
    Ok(())
}

pub(crate) fn price_review_adopted(data: &SaveData) -> bool {
    markets(data).is_some_and(|m| m.price_review_day.is_some())
}

/// ECON2c: apply the revised merchant, reagent, operating and fertilizer
/// prices plus annual outside supply caps once on an older save.
pub(crate) fn adopt_price_review(
    data: &mut SaveData,
    chemical_settings: ChemicalMarketSettings,
    nitric_outside_annual_cap_kg: Option<f64>,
    fertilizer_p2o5_reference_price_per_kg: f64,
) -> Result<(), EconomyError> {
    require(
        markets(data).is_some_and(|m| m.price_review_day.is_none()),
        "ECON2c price review requires pre-ECON2c merchant chemical markets and applies once",
    )?;
    chemical_settings.validate()?;
    require(
        nitric_outside_annual_cap_kg.is_none_or(|c| c.is_finite() && c > 0.0 && c <= 1e12)
            && fertilizer_p2o5_reference_price_per_kg.is_finite()
            && (1e-6..=1e6).contains(&fertilizer_p2o5_reference_price_per_kg),
        "invalid ECON2c price review settings",
    )?;
    let day = data.state.day;
    let market = data
        .state
        .market
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("missing market state".into()))?;
    let all = market
        .chemicals
        .as_mut()
        .ok_or_else(|| EconomyError::Invalid("missing merchant chemical markets".into()))?;
    all.settings = chemical_settings;
    all.price_review_day = Some(day);
    if let Some(nitric) = &mut all.nitric {
        nitric.settings.outside_annual_cap_kg = nitric_outside_annual_cap_kg;
        nitric.settings.validate()?;
    }
    if let Some(fert) = &mut market.fertilizer {
        fert.settings.p2o5.reference_price_per_kg = fertilizer_p2o5_reference_price_per_kg;
        fert.settings.validate()?;
    }
    Ok(())
}

/// A city opened after the markets started joins them at their balance.
pub(crate) fn open_city(
    data: &mut SaveData,
    region: u32,
    acid_freight_per_kg: Option<f64>,
) -> Result<(), EconomyError> {
    let value = acid_freight_per_kg.unwrap_or(0.0);
    require(
        value.is_finite() && (0.0..=1e6).contains(&value),
        "invalid merchant acid freight",
    )?;
    let Some(all) = markets_mut(data) else {
        require(
            acid_freight_per_kg.is_none(),
            "acid freight without the merchant markets",
        )?;
        return Ok(());
    };
    let mut city = ChemicalRegion {
        acid_freight_per_kg: value,
        sulfuric_acid: ChemicalDay::default(),
        ammonia: ChemicalDay::default(),
    };
    for chemical in MerchantChemical::ALL {
        let curve = all.settings.of(chemical).in_city(value).curve;
        city.day_mut(chemical).incumbent_utilization_previous_day = curve.utilization(0.0);
    }
    all.regions.insert(region, city);
    if let Some(nitric) = &mut all.nitric {
        let curve = nitric.settings.in_city(value).curve;
        nitric.regions.insert(
            region,
            ChemicalDay {
                incumbent_utilization_previous_day: curve.utilization(0.0),
                ..ChemicalDay::default()
            },
        );
    }
    Ok(())
}

/// HP1e-2: start the nitric acid market in every city of the merchant
/// markets (its freight is the city's acid freight).
pub(crate) fn adopt_nitric(
    data: &mut SaveData,
    settings: ChemicalSettings,
) -> Result<(), EconomyError> {
    settings.validate()?;
    let adopted_day = data.state.day;
    let all = markets_mut(data)
        .filter(|m| m.nitric.is_none())
        .ok_or_else(|| {
            EconomyError::Invalid("the nitric acid market needs the merchant markets".into())
        })?;
    let regions = all
        .regions
        .iter()
        .map(|(&region, city)| {
            let curve = settings.in_city(city.acid_freight_per_kg).curve;
            (
                region,
                ChemicalDay {
                    incumbent_utilization_previous_day: curve.utilization(0.0),
                    ..ChemicalDay::default()
                },
            )
        })
        .collect();
    all.nitric = Some(NitricMarket {
        settings,
        adopted_day,
        regions,
    });
    Ok(())
}

pub(crate) fn nitric_started(data: &SaveData) -> bool {
    markets(data).is_some_and(|m| m.nitric.is_some())
}

/// One city's nitric acid market as it stands.
fn nitric_standing(data: &SaveData, region: u32) -> Option<(Standing, &ChemicalDay)> {
    let all = markets(data)?;
    let city = all.regions.get(&region)?;
    let nitric = all.nitric.as_ref()?;
    let prices = nitric.settings.in_city(city.acid_freight_per_kg);
    let (population, multiplier) = crate::market::city_population(data, region, NITRIC_COMPONENT)?;
    let days = data.config.market.as_ref()?.days_per_year as f64;
    Some((
        Standing {
            p0: prices.p0,
            outside: prices.outside,
            curve: prices.curve,
            demand: population as f64 * nitric.settings.kg_per_person_year * multiplier / days,
        },
        nitric.regions.get(&region)?,
    ))
}

/// The reference price in `region` and the mean price per P0 of selling
/// `quantity` kg of pure HNO3 after today's sales.
pub(crate) fn nitric_sale(
    data: &SaveData,
    region: u32,
    quantity: f64,
) -> Result<Option<(f64, f64)>, EconomyError> {
    let Some((standing, day)) = nitric_standing(data, region) else {
        return Ok(None);
    };
    require(
        quantity.is_finite() && quantity >= 0.0,
        "invalid merchant market quantity",
    )?;
    let u = day.sold_today_kg / standing.demand;
    let mean = standing.curve.mean(u, u + quantity / standing.demand)?;
    Ok(Some((standing.p0, mean)))
}

/// A sale of `quantity` kg of pure HNO3, taken by the city's buyers.
pub(crate) fn record_nitric_sale(
    data: &mut SaveData,
    region: u32,
    quantity: f64,
) -> Result<(), EconomyError> {
    let day = markets_mut(data)
        .and_then(|m| m.nitric.as_mut())
        .and_then(|n| n.regions.get_mut(&region))
        .ok_or_else(|| {
            EconomyError::Invalid(format!("no nitric acid market in region {region}"))
        })?;
    day.consumed_kg += quantity;
    day.sold_today_kg += quantity;
    Ok(())
}

/// The day's total a region's works bought, into today's market.
pub(crate) fn record_purchase(
    data: &mut SaveData,
    region: u32,
    chemical: MerchantChemical,
    micrograms: u64,
) -> Result<(), EconomyError> {
    require(micrograms > 0, "empty merchant purchase")?;
    let (outside_cap_kg, outside_kg) = {
        let (standing, day) = standing(data, region, chemical).ok_or_else(|| {
            EconomyError::Invalid(format!("no merchant market in region {region}"))
        })?;
        let sold_today = sold(data, region, chemical).0;
        let u1 = (sold_today - kg(day.bought_today_ug)) / standing.demand;
        let u2 =
            (sold_today - kg(day.bought_today_ug.saturating_add(micrograms))) / standing.demand;
        let outside_kg = standing.curve.outside_units(u1, u2) * standing.demand;
        let cap_kg = markets(data)
            .expect("standing checked")
            .settings
            .of(chemical)
            .outside_annual_cap_kg;
        if let Some(cap) = cap_kg {
            let remaining_kg = (cap - kg(day.outside_year_ug)).max(0.0);
            if outside_kg > remaining_kg + 1e-6 {
                return Err(EconomyError::MerchantOutsideCap {
                    chemical: chemical.component().into(),
                    annual_cap_kg: cap,
                    remaining_kg,
                });
            }
        }
        (cap_kg, outside_kg)
    };
    let day = markets_mut(data)
        .and_then(|m| m.regions.get_mut(&region))
        .ok_or_else(|| EconomyError::Invalid(format!("no merchant market in region {region}")))?
        .day_mut(chemical);
    day.bought_today_ug = day
        .bought_today_ug
        .checked_add(micrograms)
        .ok_or(EconomyError::Overflow)?;
    day.bought_ug = day
        .bought_ug
        .checked_add(micrograms)
        .ok_or(EconomyError::Overflow)?;
    if let Some(cap_kg) = outside_cap_kg
        && outside_kg > 0.0
    {
        let cap_ug = (cap_kg * 1e9).round() as u64;
        let outside_ug = (outside_kg * 1e9).round() as u64;
        day.outside_year_ug = day.outside_year_ug.saturating_add(outside_ug).min(cap_ug);
    }
    Ok(())
}

/// The player's sale (already in the city's supply) is consumed by its buyers.
pub(crate) fn record_sale(data: &mut SaveData, region: u32, component: &str, quantity: f64) {
    let Some(chemical) = MerchantChemical::of_component(component) else {
        return;
    };
    if let Some(city) = markets_mut(data).and_then(|m| m.regions.get_mut(&region)) {
        let day = city.day_mut(chemical);
        day.consumed_kg += quantity;
        if chemical == MerchantChemical::Ammonia {
            day.sold_today_kg += quantity;
        }
    }
}

/// The city's reference price of `component` if these markets price it.
pub(crate) fn base_price(data: &SaveData, region: u32, component: &str) -> Option<f64> {
    let chemical = MerchantChemical::of_component(component)?;
    standing(data, region, chemical).map(|(s, _)| s.p0)
}

/// The mean price per P0 of a sale of `quantity` kg after today's trade
/// (None: these markets do not price the component).
pub(crate) fn sale_coefficient(
    data: &SaveData,
    region: u32,
    component: &str,
    quantity: f64,
) -> Result<Option<f64>, EconomyError> {
    let Some(chemical) = MerchantChemical::of_component(component) else {
        return Ok(None);
    };
    let Some((standing, day)) = standing(data, region, chemical) else {
        return Ok(None);
    };
    require(
        quantity.is_finite() && quantity >= 0.0,
        "invalid merchant market quantity",
    )?;
    let net = sold(data, region, chemical).0 - kg(day.bought_today_ug);
    standing
        .curve
        .mean(net / standing.demand, (net + quantity) / standing.demand)
        .map(Some)
}

/// The sold product's market view fields: the reference price and the
/// marginal price now, and the incumbents of the previous day.
pub(crate) fn overlay(data: &SaveData, region: u32, view: &mut crate::MarketView) {
    let Some(chemical) = MerchantChemical::of_component(&view.component) else {
        return;
    };
    let Some((standing, day)) = standing(data, region, chemical) else {
        return;
    };
    let net = sold(data, region, chemical).0 - kg(day.bought_today_ug);
    let all = markets(data).expect("standing found it");
    view.demand_kg_per_day = standing.demand;
    view.unmet_previous_day_kg = (standing.demand - view.supplied_previous_day_kg).max(0.0);
    view.marginal_price_per_kg = standing.p0 * standing.curve.price(net / standing.demand);
    view.incumbent_supply_previous_day_kg = Some(
        day.incumbent_utilization_previous_day
            * all.settings.of(chemical).incumbent_capacity_ratio
            * standing.demand,
    );
    view.incumbent_utilization_previous_day = Some(day.incumbent_utilization_previous_day);
    view.consumed_kg = Some(day.consumed_kg);
}

/// The incumbents' utilization at the day's last price, then today's
/// purchases become the previous day's (called before the day's sales roll).
pub(crate) fn close_day(data: &mut SaveData, region: u32) {
    let mut utilization = [None; 2];
    for (slot, chemical) in utilization.iter_mut().zip(MerchantChemical::ALL) {
        if let Some((standing, day)) = standing(data, region, chemical) {
            let net = sold(data, region, chemical).0 - kg(day.bought_today_ug);
            *slot = Some(standing.curve.utilization(net / standing.demand));
        }
    }
    let nitric = nitric_standing(data, region).map(|(standing, day)| {
        standing
            .curve
            .utilization(day.sold_today_kg / standing.demand)
    });
    let days_per_year = data
        .config
        .market
        .as_ref()
        .map_or(365, |m| m.days_per_year)
        .max(1);
    let new_year = data.state.day > 1 && (data.state.day - 1).is_multiple_of(days_per_year);
    if let Some(value) = nitric
        && let Some(day) = markets_mut(data)
            .and_then(|m| m.nitric.as_mut())
            .and_then(|n| n.regions.get_mut(&region))
    {
        day.incumbent_utilization_previous_day = value;
        day.sold_previous_day_kg = std::mem::replace(&mut day.sold_today_kg, 0.0);
        if new_year {
            day.outside_year_ug = 0;
        }
    }
    let Some(city) = markets_mut(data).and_then(|m| m.regions.get_mut(&region)) else {
        return;
    };
    for (value, chemical) in utilization.into_iter().zip(MerchantChemical::ALL) {
        let Some(value) = value else { continue };
        let day = city.day_mut(chemical);
        day.incumbent_utilization_previous_day = value;
        day.bought_previous_day_ug = day.bought_today_ug;
        day.bought_today_ug = 0;
        day.sold_previous_day_kg = std::mem::replace(&mut day.sold_today_kg, 0.0);
        if new_year {
            day.outside_year_ug = 0;
        }
    }
}

/// What a lot bought from the merchant costs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MerchantLot {
    /// Silver for the whole lot (not yet rounded).
    pub silver: f64,
    /// The mean price over the lot, silver per kg of the pure substance.
    pub silver_per_kg: f64,
    /// The part met by the outside supply, kg.
    pub outside_kg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BookEntry {
    p0: f64,
    curve: TwoSided,
    demand: f64,
    /// The day's net quantity, kg: sales less purchases.
    net_kg: f64,
    /// Annual outside supply cap, kg (None if unlimited).
    outside_annual_cap_kg: Option<f64>,
    /// Remaining outside supply for the current year, kg.
    outside_remaining_kg: f64,
}

/// One city's merchant chemicals as a buyer meets them: a copy of the market
/// that fills as the works of the region buy in turn.
#[derive(Debug, Clone, PartialEq)]
pub struct MerchantBook {
    sulfuric_acid: BookEntry,
    ammonia: BookEntry,
}

impl MerchantBook {
    fn entry(&self, chemical: MerchantChemical) -> &BookEntry {
        match chemical {
            MerchantChemical::SulfuricAcid => &self.sulfuric_acid,
            MerchantChemical::Ammonia => &self.ammonia,
        }
    }

    fn entry_mut(&mut self, chemical: MerchantChemical) -> &mut BookEntry {
        match chemical {
            MerchantChemical::SulfuricAcid => &mut self.sulfuric_acid,
            MerchantChemical::Ammonia => &mut self.ammonia,
        }
    }

    /// The price of `quantity` kg bought next (the book is unchanged). At
    /// zero quantity the price per kg is the marginal price.
    pub fn quote(
        &self,
        chemical: MerchantChemical,
        quantity: f64,
    ) -> Result<MerchantLot, EconomyError> {
        require(
            quantity.is_finite() && quantity >= 0.0,
            "invalid merchant market quantity",
        )?;
        let e = self.entry(chemical);
        let u1 = e.net_kg / e.demand;
        let u2 = (e.net_kg - quantity) / e.demand;
        let silver_per_kg = e.p0 * e.curve.mean(u1, u2)?;
        Ok(MerchantLot {
            silver: silver_per_kg * quantity,
            silver_per_kg,
            outside_kg: e.curve.outside_units(u1, u2) * e.demand,
        })
    }

    /// `quote`, refusing if outside supply exceeds the annual limit (the book is unchanged).
    pub fn take_quote(
        &self,
        chemical: MerchantChemical,
        quantity: f64,
    ) -> Result<MerchantLot, EconomyError> {
        let lot = self.quote(chemical, quantity)?;
        let e = self.entry(chemical);
        if let Some(cap) = e.outside_annual_cap_kg
            && lot.outside_kg > e.outside_remaining_kg + 1e-9
        {
            return Err(EconomyError::MerchantOutsideCap {
                chemical: chemical.component().into(),
                annual_cap_kg: cap,
                remaining_kg: e.outside_remaining_kg,
            });
        }
        Ok(lot)
    }

    /// `take_quote`, then the lot is taken from the market.
    pub fn buy(
        &mut self,
        chemical: MerchantChemical,
        quantity: f64,
    ) -> Result<MerchantLot, EconomyError> {
        let lot = self.take_quote(chemical, quantity)?;
        let e = self.entry_mut(chemical);
        e.net_kg -= quantity;
        if e.outside_annual_cap_kg.is_some() {
            e.outside_remaining_kg = (e.outside_remaining_kg - lot.outside_kg).max(0.0);
        }
        Ok(lot)
    }
}

/// Whose purchases a book already holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BookBasis {
    /// The works' day: today's sales less what they bought today so far.
    Day,
    /// A quote for a new works: today's sales less what the region's works
    /// bought on the previous day (they buy again before it does).
    Quote,
}

pub(crate) fn book(data: &SaveData, region: u32, basis: BookBasis) -> Option<MerchantBook> {
    let entry = |chemical| {
        let (standing, day) = standing(data, region, chemical)?;
        let bought = match basis {
            BookBasis::Day => day.bought_today_ug,
            BookBasis::Quote => day.bought_previous_day_ug.max(day.bought_today_ug),
        };
        let cap = markets(data)?.settings.of(chemical).outside_annual_cap_kg;
        Some(BookEntry {
            p0: standing.p0,
            curve: standing.curve,
            demand: standing.demand,
            net_kg: sold(data, region, chemical).0 - kg(bought),
            outside_annual_cap_kg: cap,
            outside_remaining_kg: cap.map_or(0.0, |c| (c - kg(day.outside_year_ug)).max(0.0)),
        })
    };
    Some(MerchantBook {
        sulfuric_acid: entry(MerchantChemical::SulfuricAcid)?,
        ammonia: entry(MerchantChemical::Ammonia)?,
    })
}

/// One chemical of a city's merchant market, for the screens (ECON2b-2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChemicalView {
    pub chemical: MerchantChemical,
    /// P0 in this city (with its freight).
    pub reference_price_per_kg: f64,
    /// The outside supply's price in this city.
    pub outside_price_per_kg: f64,
    pub demand_kg_per_day: f64,
    /// The marginal price now.
    pub marginal_price_per_kg: f64,
    pub sold_today_kg: f64,
    pub bought_previous_day_kg: f64,
    /// Everything the works bought since the market started.
    pub bought_kg: f64,
    pub incumbent_supply_previous_day_kg: f64,
    pub incumbent_utilization_previous_day: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_annual_cap_kg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_remaining_kg: Option<f64>,
}

/// HP1e-2: a city's nitric acid market, for the screens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitricView {
    pub reference_price_per_kg: f64,
    pub outside_price_per_kg: f64,
    pub demand_kg_per_day: f64,
    /// The marginal price now.
    pub marginal_price_per_kg: f64,
    pub sold_today_kg: f64,
    pub incumbent_supply_previous_day_kg: f64,
    pub incumbent_utilization_previous_day: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_annual_cap_kg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_remaining_kg: Option<f64>,
}

/// A city's merchant chemical markets, for the screens (ECON2b-2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChemicalMarketView {
    pub region: u32,
    pub adopted_day: u64,
    pub chemicals: Vec<ChemicalView>,
    /// HP1e-2: after a save's first nitric acid works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nitric_acid: Option<NitricView>,
}

pub(crate) fn view(data: &SaveData, region: u32) -> Option<ChemicalMarketView> {
    let all = markets(data)?;
    let chemicals = MerchantChemical::ALL
        .into_iter()
        .map(|chemical| {
            let (standing, day) = standing(data, region, chemical)?;
            let sold_today = sold(data, region, chemical).0;
            let net = sold_today - kg(day.bought_today_ug);
            let cap = all.settings.of(chemical).outside_annual_cap_kg;
            Some(ChemicalView {
                chemical,
                reference_price_per_kg: standing.p0,
                outside_price_per_kg: standing.outside,
                demand_kg_per_day: standing.demand,
                marginal_price_per_kg: standing.p0 * standing.curve.price(net / standing.demand),
                sold_today_kg: sold_today,
                bought_previous_day_kg: kg(day.bought_previous_day_ug),
                bought_kg: kg(day.bought_ug),
                incumbent_supply_previous_day_kg: day.incumbent_utilization_previous_day
                    * all.settings.of(chemical).incumbent_capacity_ratio
                    * standing.demand,
                incumbent_utilization_previous_day: day.incumbent_utilization_previous_day,
                outside_annual_cap_kg: cap,
                outside_remaining_kg: cap.map(|c| (c - kg(day.outside_year_ug)).max(0.0)),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let nitric_acid = nitric_standing(data, region).map(|(standing, day)| {
        let cap = all
            .nitric
            .as_ref()
            .and_then(|n| n.settings.outside_annual_cap_kg);
        NitricView {
            reference_price_per_kg: standing.p0,
            outside_price_per_kg: standing.outside,
            demand_kg_per_day: standing.demand,
            marginal_price_per_kg: standing.p0
                * standing.curve.price(day.sold_today_kg / standing.demand),
            sold_today_kg: day.sold_today_kg,
            incumbent_supply_previous_day_kg: day.incumbent_utilization_previous_day
                * all
                    .nitric
                    .as_ref()
                    .map_or(0.0, |n| n.settings.incumbent_capacity_ratio)
                * standing.demand,
            incumbent_utilization_previous_day: day.incumbent_utilization_previous_day,
            outside_annual_cap_kg: cap,
            outside_remaining_kg: cap.map(|c| (c - kg(day.outside_year_ug)).max(0.0)),
        }
    });
    Some(ChemicalMarketView {
        region,
        adopted_day: all.adopted_day,
        chemicals,
        nitric_acid,
    })
}

/// The lab reagent price the markets captured, if they price this formula.
pub(crate) fn reagent_price(
    data: &SaveData,
    formula: &chemifacta_core::formula::Formula,
) -> Result<Option<f64>, EconomyError> {
    let Some(all) = markets(data) else {
        return Ok(None);
    };
    for p in &all.settings.reagent_prices {
        if &config::parse_formula(&p.formula)? == formula {
            return Ok(Some(p.silver_per_mol));
        }
    }
    Ok(None)
}

/// The pilot raw-material price the markets captured, if they price it.
pub(crate) fn operating_price(data: &SaveData, item: &str) -> Option<f64> {
    markets(data)?
        .settings
        .operating_prices
        .iter()
        .find(|p| p.item == item)
        .map(|p| p.silver_per_kg)
}
