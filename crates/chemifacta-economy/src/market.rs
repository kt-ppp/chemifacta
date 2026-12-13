//! Provisional game economy, not a model of historical prices or alien diets.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    ChallengeSession, EconomyError, Order, OrderDefinition, OrderState, SaveData, require,
    residual::{RemoteMarket, ResidualDay, ResidualMarkets, ResidualSettings},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarketSettings {
    pub default_population: u64,
    pub days_per_year: u64,
    pub elasticity: f64,
    pub order_interval_days: u64,
    pub maximum_active_orders: usize,
    pub maximum_order_history: usize,
    pub products: Vec<ProductDemand>,
    /// BAL6 P7: the configured market price is the historical price of
    /// ordinary trade, i.e. the average a seller gets by selling the daily
    /// demand every day (yesterday's supply D, today's D). The curve is
    /// raised by `price_scale` so that this average equals the configured
    /// price. Absent (saves before BAL6): the configured price is the price at
    /// zero supply, as before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub steady_reference_price: bool,
    /// ECON1b model A (residual demand against incumbent producers) for one
    /// component, soda ash, in every city market and the shared remote
    /// market. A new game starts with it; a save whose settings lack it
    /// keeps P7 until `Economy::ensure_residual_market` captures these
    /// settings in its log. Absent: P7 for every product.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub residual: Option<ResidualSettings>,
    /// ACID2d-1: N/P2O5/K2O fertilizer market, soil weights & feedstock pools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fertilizer: Option<crate::fertilizer_market::FertilizerMarketSettings>,
}

impl MarketSettings {
    /// BAL6 P7: P0 / configured price. Selling q = D after a day of D gives
    /// the average (P0 / e) ln(1 + e / (1 + e)); P0 makes it the configured
    /// price. 1 for saves before BAL6.
    pub fn price_scale(&self) -> f64 {
        if self.steady_reference_price {
            let e = self.elasticity;
            e / (e / (1.0 + e)).ln_1p()
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductDemand {
    pub component: String,
    pub kg_per_person_year: f64,
}

impl MarketSettings {
    pub(crate) fn validate(&self) -> Result<(), EconomyError> {
        require(
            (1..=1_000_000_000).contains(&self.default_population)
                && self.days_per_year > 0
                && self.elasticity.is_finite()
                && self.elasticity > 0.0
                && self.order_interval_days > 0
                && (1..=20).contains(&self.maximum_active_orders)
                && self.maximum_order_history <= 100,
            "invalid provisional market settings",
        )?;
        // CH1b: sulfuric acid (H2SO4) is an optional third product: saves
        // before CH1b keep the two original markets.
        require(
            (2..=3).contains(&self.products.len())
                && ["NaCl", "Na2CO3"].into_iter().all(|component| {
                    self.products
                        .iter()
                        .filter(|p| p.component == component)
                        .count()
                        == 1
                })
                && self
                    .products
                    .iter()
                    .all(|p| crate::config::MARKET_COMPONENTS.contains(&p.component.as_str()))
                && self
                    .products
                    .iter()
                    .filter(|p| p.component == "H2SO4")
                    .count()
                    <= 1
                && self.products.iter().all(|p| {
                    p.kg_per_person_year.is_finite()
                        && (0.001..=1000.0).contains(&p.kg_per_person_year)
                }),
            "invalid or duplicate product demand",
        )?;
        if let Some(residual) = &self.residual {
            residual.validate(self)?;
        }
        if let Some(fertilizer) = &self.fertilizer {
            fertilizer.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Supply {
    today_kg: f64,
    previous_day_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MarketState {
    pub population: u64,
    supply: BTreeMap<String, Supply>,
    /// ECON1b model A of every market (absent: P7, saves before ECON1b).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) residual: Option<ResidualMarkets>,
    /// MET1d-2: pig iron in model A (absent until a save's first blast
    /// furnace).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pig_iron: Option<crate::iron_market::PigIronMarkets>,
    /// CER1d: glass and lime in model A (absent until a save's first
    /// glassworks / lime kiln).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) glass: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lime: Option<crate::ceramics_market::WareMarkets>,
    /// ELEC2d: bleaching powder and caustic soda.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bleaching_powder: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) caustic: Option<crate::ceramics_market::WareMarkets>,
    /// FAT1e: crude glycerin (by its pure glycerol).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) glycerin: Option<crate::ceramics_market::WareMarkets>,
    /// PET1d: lamp oil, paraffin wax and naphtha (absent until a save's
    /// first refinery).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lamp_oil: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) paraffin_wax: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) naphtha: Option<crate::ceramics_market::WareMarkets>,
    /// ORG1f: dye, as alizarin (absent until a save's first alizarin works).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) dye: Option<crate::ceramics_market::WareMarkets>,
    /// POLY1e: rubber goods, ebonite and the port's crude rubber (absent
    /// until a save's first rubber works).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rubber_goods: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ebonite: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rubber_import: Option<crate::rubber_import::RubberImport>,
    /// POLY1c-2: cured phenolic resin goods, casein plastic goods, and regional dairy milk pools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) phenolic_resin: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) casein_plastic: Option<crate::ceramics_market::WareMarkets>,
    /// FERM1-2: ethanol, acetic acid and pressed yeast (absent until a save's
    /// first fermentation works), and the regional crop supply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ethanol: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) acetic_acid: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pressed_yeast: Option<crate::ceramics_market::WareMarkets>,
    /// FERM2-3: the pharmaceutical and food markets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) salicylic_acid: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) aspirin: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) acetanilide: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ether: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chloroform: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) granulated_sugar: Option<crate::ceramics_market::WareMarkets>,
    /// ADV1e: the markets of the advanced materials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) accumulator: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) photo_paper: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) silicon_metal: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) silicon_carbide: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chlorosilane: Option<crate::ceramics_market::WareMarkets>,
    /// ELEC4-3: the aluminium market.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) aluminium: Option<crate::ceramics_market::WareMarkets>,
    /// FERM3: glue, edible gelatin, tuber starch and preserved food.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) animal_glue: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) edible_gelatin: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) starch: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) preserved_food: Option<crate::ceramics_market::WareMarkets>,
    /// FERM3: the supply of hide pieces, bones and meat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) animal_supply: Option<crate::animal_supply::AnimalSupplyMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) uranium_yellow: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) thorium_nitrate: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rare_earth_oxalate: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) radium_chloride: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) crop_supply: Option<crate::crop_supply::CropSupplyMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) milk_supply: Option<crate::milk_supply::MilkSupplyMarkets>,
    /// POLY1d-2: regenerated cellulose fiber (rayon) and cellophane film.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rayon_fiber: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cellophane: Option<crate::ceramics_market::WareMarkets>,
    /// ELEC3d: electrolytic copper and bluestone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) refined_copper: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bluestone: Option<crate::ceramics_market::WareMarkets>,
    /// MET3a-2: lead bullion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lead: Option<crate::ceramics_market::WareMarkets>,
    /// MET3b-2: litharge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) litharge: Option<crate::ceramics_market::WareMarkets>,
    /// MET4: smelted zinc.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) zinc: Option<crate::ceramics_market::WareMarkets>,
    /// MET5: tin, gunmetal, tinplate, mercury and vermilion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tin: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bronze: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tinplate: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mercury: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) vermilion: Option<crate::ceramics_market::WareMarkets>,
    /// GEO1d-5: porcelain (absent until a save's first porcelain kiln).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) porcelain: Option<crate::ceramics_market::WareMarkets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) fertilizer: Option<crate::fertilizer_market::FertilizerMarkets>,
    /// ECON2b-1: the merchant's sulfuric acid and ammonia in model A, both
    /// ways (absent until `adopt_chemical_markets`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chemicals: Option<crate::chemical_market::ChemicalMarkets>,
    /// FAT1d: wash-based soap market and feedstock pools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) soap: Option<crate::soap_market::SoapMarkets>,
    /// MET2a-2: cement copper sold to the outside refiner (today's sales).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cement_copper: Option<crate::copper_market::CopperSales>,
    /// ELEC3d: the anode slime sold today.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) anode_slime: Option<crate::copper_trade::SlimeSales>,
    /// MET2b-3: the blister copper sold today.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) blister_copper: Option<crate::copper_trade::SlimeSales>,
    /// MET3b-2: the silver each region's mint took today.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mint: Option<crate::silver_trade::MintSales>,
    /// ECON4d: the new method of the three basic chemicals (a new game's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) new_methods: Option<crate::new_method::NewMethods>,
    /// ECON5: the raw goods each region's merchant bought, by `region/pool`.
    /// Omitted before the first sale.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) raw_sales: std::collections::BTreeMap<String, crate::raw_sale::RawSaleState>,
    /// PH1c: the size of the society's demands in the game's phase (absent:
    /// no phase limits — older saves and games that did not turn them on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) society: Option<SocietyScale>,
}

/// PH1c (docs/design/ph1-phases.md): what the game's phase makes of special
/// orders. Captured from the phase data by a command, so that a replay never
/// reads newer defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocietyScale {
    /// The phase of the game, from 1: which extra clients raise orders.
    pub phase: u8,
    /// The factor on the size of generated special orders.
    pub order_multiplier: u32,
}

impl MarketState {
    pub fn new(settings: &MarketSettings) -> Self {
        Self {
            population: settings.default_population,
            supply: settings
                .products
                .iter()
                .map(|p| (p.component.clone(), Supply::default()))
                .collect(),
            residual: settings.residual.as_ref().map(|r| {
                let curve = r.curve();
                ResidualMarkets {
                    settings: r.clone(),
                    adopted_day: 1,
                    markets: BTreeMap::from([(1, ResidualDay::opened(&curve, 0.0))]),
                    remote: RemoteMarket {
                        today_kg: 0.0,
                        previous_day_kg: 0.0,
                        day: ResidualDay::opened(&curve, 0.0),
                    },
                }
            }),
            pig_iron: None,
            glass: None,
            lime: None,
            bleaching_powder: None,
            caustic: None,
            glycerin: None,
            lamp_oil: None,
            paraffin_wax: None,
            naphtha: None,
            dye: None,
            rubber_goods: None,
            ebonite: None,
            rubber_import: None,
            phenolic_resin: None,
            casein_plastic: None,
            ethanol: None,
            acetic_acid: None,
            pressed_yeast: None,
            salicylic_acid: None,
            aspirin: None,
            acetanilide: None,
            ether: None,
            chloroform: None,
            granulated_sugar: None,
            accumulator: None,
            photo_paper: None,
            silicon_metal: None,
            silicon_carbide: None,
            chlorosilane: None,
            uranium_yellow: None,
            thorium_nitrate: None,
            rare_earth_oxalate: None,
            radium_chloride: None,
            aluminium: None,
            animal_glue: None,
            edible_gelatin: None,
            starch: None,
            preserved_food: None,
            animal_supply: None,
            crop_supply: None,
            rayon_fiber: None,
            cellophane: None,
            refined_copper: None,
            bluestone: None,
            lead: None,
            litharge: None,
            zinc: None,
            tin: None,
            bronze: None,
            tinplate: None,
            mercury: None,
            vermilion: None,
            porcelain: None,
            milk_supply: None,
            fertilizer: settings.fertilizer.as_ref().map(|f| {
                crate::fertilizer_market::new_home(settings.default_population, f)
                    .expect("validated fertilizer market settings")
            }),
            chemicals: None,
            soap: None,
            cement_copper: None,
            anode_slime: None,
            blister_copper: None,
            mint: None,
            new_methods: None,
            raw_sales: Default::default(),
            society: None,
        }
    }
}

/// Model A of `component`, if this save prices it so.
fn residual_of<'a>(data: &'a SaveData, component: &str) -> Option<&'a ResidualMarkets> {
    data.state
        .market
        .as_ref()?
        .residual
        .as_ref()
        .filter(|r| r.settings.component == component)
}

fn residual_mut<'a>(data: &'a mut SaveData, component: &str) -> Option<&'a mut ResidualMarkets> {
    data.state
        .market
        .as_mut()?
        .residual
        .as_mut()
        .filter(|r| r.settings.component == component)
}

/// The model's previous-day incumbent output of a city market (region 1:
/// the founding city), kg/day of the pure component.
fn incumbent_previous_day_kg(
    data: &SaveData,
    region: u32,
    component: &str,
    demand: f64,
) -> Option<f64> {
    let r = residual_of(data, component)?;
    let day = r.markets.get(&region)?;
    Some(day.incumbent_utilization_previous_day * r.settings.incumbent_capacity_ratio * demand)
}

/// The model's previous-day incumbent utilization of a city market.
fn incumbent_utilization(data: &SaveData, region: u32, component: &str) -> Option<f64> {
    let r = residual_of(data, component)?;
    Some(r.markets.get(&region)?.incumbent_utilization_previous_day)
}

/// CER1d: model A's curve of a city market (region 1: the founding city)
/// with the glass market's link into its soda-ash demand (GLMKT1a 2; none
/// before the glass market starts, so the curve is the ECON1b one), and
/// ECON4d's new method (none without capacity, so the curve is the same).
fn city_curve(
    data: &SaveData,
    r: &ResidualMarkets,
    region: u32,
    demand: f64,
) -> Result<crate::residual::Curve, EconomyError> {
    city_curve_with(data, r, region, demand, true)
}

/// `city_curve`, with or without ECON4d's new method.
fn city_curve_with(
    data: &SaveData,
    r: &ResidualMarkets,
    region: u32,
    demand: f64,
    with_new_method: bool,
) -> Result<crate::residual::Curve, EconomyError> {
    let curve = r.settings.curve();
    let glass = crate::ceramics_market::glass_soda_terms(data, region, demand)?;
    let soap = crate::soap_market::soap_soda_terms(data, region, demand);
    let curve = match (glass, soap) {
        (None, None) => curve,
        _ => {
            let (gs, gf) = glass.unwrap_or((0.0, 0.0));
            let (ss, sf) = soap.unwrap_or((0.0, 0.0));
            let elastic = (1.0 - (gs + ss).min(0.99)).max(0.0);
            curve.linked(elastic, gf + sf)
        }
    };
    if !with_new_method {
        return Ok(curve);
    }
    let base = base_price(data, region, &r.settings.component)?;
    Ok(curve.with_new_method(crate::new_method::band(
        data,
        region,
        &r.settings.component,
        base,
        demand,
    )))
}

/// A city's reference price of a market product (region 1: the founding
/// market's).
fn base_price(data: &SaveData, region: u32, component: &str) -> Result<f64, EconomyError> {
    if region == 1 {
        data.config
            .market_prices
            .iter()
            .find(|p| p.component == component)
            .map(|p| p.silver_per_kg)
            .ok_or_else(|| EconomyError::UnknownPrice(component.into()))
    } else {
        city(data, region)?.settings.base_price(data, component)
    }
}

/// ECON4d: a city's soda ash price with no sale of the day, silver per kg,
/// with or without the new method (None: no model-A soda ash market there).
pub(crate) fn soda_zero_price(data: &SaveData, region: u32, with_new_method: bool) -> Option<f64> {
    let r = residual_of(data, "Na2CO3")?;
    r.markets.get(&region)?;
    let settings = data.config.market.as_ref()?;
    let demand = if region == 1 {
        daily_demand(settings, data.state.market.as_ref()?, "Na2CO3")
    } else {
        city_demand(settings, city(data, region).ok()?, "Na2CO3")
    };
    let base = base_price(data, region, "Na2CO3").ok()?;
    let curve = city_curve_with(data, r, region, demand, with_new_method).ok()?;
    Some(base * curve.price(0.0))
}

/// The marginal price after `supply` of the day at reference price `base`:
/// P7's curve (its expression as before ECON1b), or model A for its
/// component.
fn marginal_price(
    data: &SaveData,
    settings: &MarketSettings,
    region: u32,
    component: &str,
    base: f64,
    supply: &Supply,
    demand: f64,
) -> f64 {
    match residual_of(data, component) {
        Some(r) => {
            let curve = city_curve(data, r, region, demand).unwrap_or_else(|_| r.settings.curve());
            base * curve.price(supply.today_kg / demand)
        }
        None => {
            base * settings.price_scale()
                / (1.0 + settings.elasticity * (supply.today_kg + supply.previous_day_kg) / demand)
        }
    }
}

/// W3 city market of a planet region other than the founding one (slot 1
/// keeps the original market above, byte for byte). Captured once, when the
/// region's first base is established; replay never reads new defaults.
/// Demand = population × the BAL2 per-capita figure × the region's demand
/// multiplier; prices follow the same BAL2 curve with this city's own supply
/// pressure. All multipliers are provisional game settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CityMarketSettings {
    pub population: u64,
    pub demand_multipliers: Vec<DemandMultiplier>,
    /// The city's merchant (SX1 price law: remote − freight − margin).
    pub exports: crate::ExportSettings,
    /// Open orders (offered or accepted) of this city at once (W4.1,
    /// provisional). Absent: the founding market's `maximum_active_orders`,
    /// the rule of every city opened before W4.1 (and its bytes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum_active_orders: Option<usize>,
    /// SALT1b-4 (decision 3, case 4B, [provisional]): the city market's
    /// reference price for salt (`NaCl`), equal to this city's merchant salt
    /// price per 1 kg of halite. Absent (saves before SALT1b-4): the founding
    /// market's `NaCl` price in `config.market_prices`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salt_price_per_kg: Option<f64>,
    /// BAL7b (F2): the city market's reference price for sulfuric acid (`H2SO4`),
    /// equal to the cheapest delivered price from a region with sulfur or pyrite.
    /// Absent in saves before BAL7b: uses `config.market_prices`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sulfuric_acid_price_per_kg: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandMultiplier {
    pub component: String,
    pub multiplier: f64,
}

impl CityMarketSettings {
    pub(crate) fn validate(&self, data: &SaveData) -> Result<(), EconomyError> {
        let settings =
            data.config.market.as_ref().ok_or_else(|| {
                EconomyError::Invalid("city markets need the demand model".into())
            })?;
        // CH1b: every multiplier names a product of the market, salt and soda
        // ash have one each; an optional product (sulfuric acid) without one
        // has the multiplier 1.
        require(
            (1..=1_000_000_000).contains(&self.population)
                && self
                    .demand_multipliers
                    .iter()
                    .all(|m| settings.products.iter().any(|p| p.component == m.component))
                && settings.products.iter().all(|p| {
                    let n = self
                        .demand_multipliers
                        .iter()
                        .filter(|m| m.component == p.component)
                        .count();
                    n == 1
                        || (n == 0
                            && !crate::config::ORDER_COMPONENTS.contains(&p.component.as_str()))
                })
                && self
                    .demand_multipliers
                    .iter()
                    .all(|m| m.multiplier.is_finite() && (0.01..=100.0).contains(&m.multiplier))
                && self
                    .maximum_active_orders
                    .is_none_or(|n| (1..=20).contains(&n))
                && self
                    .salt_price_per_kg
                    .is_none_or(|p| p.is_finite() && (0.001..=10_000.0).contains(&p))
                && self
                    .sulfuric_acid_price_per_kg
                    .is_none_or(|p| p.is_finite() && (0.001..=10_000.0).contains(&p)),
            "invalid city market settings",
        )?;
        self.exports.validate(&data.config)
    }
    pub(crate) fn multiplier(&self, component: &str) -> f64 {
        self.demand_multipliers
            .iter()
            .find(|m| m.component == component)
            .map_or(1.0, |m| m.multiplier)
    }
    pub(crate) fn base_price(&self, data: &SaveData, component: &str) -> Result<f64, EconomyError> {
        if let Some(price) = match component {
            "NaCl" => self.salt_price_per_kg,
            "H2SO4" => self.sulfuric_acid_price_per_kg,
            _ => None,
        } {
            return Ok(price);
        }
        data.config
            .market_prices
            .iter()
            .find(|p| p.component == component)
            .map(|p| p.silver_per_kg)
            .ok_or_else(|| EconomyError::UnknownPrice(component.into()))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CityMarket {
    pub(crate) settings: CityMarketSettings,
    supply: BTreeMap<String, Supply>,
    pub(crate) exports: crate::export::ExportState,
}

/// Open the market of `region`'s city (slot ≥ 2, at most once).
pub(crate) fn open_city(
    data: &mut SaveData,
    region: u32,
    settings: CityMarketSettings,
    fertilizer_soil: Option<crate::fertilizer_market::RegionSoilProfile>,
    soap_hardness_mg_l: Option<f64>,
    acid_freight_per_kg: Option<f64>,
    milk_profile: Option<crate::milk_supply::MilkRegionProfile>,
) -> Result<(), EconomyError> {
    require(region >= 2, "the founding region keeps its own market")?;
    require(
        !data.state.cities.contains_key(&region),
        "city market already open",
    )?;
    settings.validate(data)?;
    let products = &data.config.market.as_ref().expect("validated").products;
    let supply = products
        .iter()
        .map(|p| (p.component.clone(), Supply::default()))
        .collect();
    let exports = crate::export::ExportState::opened(settings.exports.clone(), data);
    let city = CityMarket {
        settings,
        supply,
        exports,
    };
    data.state.cities.insert(region, city.clone());
    // ECON1b: a city opened under model A starts at its equilibrium.
    if let Some(r) = data.state.market.as_mut().and_then(|m| m.residual.as_mut()) {
        let curve = r.settings.curve();
        r.markets.insert(region, ResidualDay::opened(&curve, 0.0));
    }
    crate::chemical_market::open_city(data, region, acid_freight_per_kg)?;
    crate::iron_market::open_city(data, region);
    crate::ceramics_market::open_city(data, region);
    crate::fertilizer_market::on_open_city(data, region, &city, fertilizer_soil)?;
    let mult = city
        .settings
        .demand_multipliers
        .iter()
        .find(|d| d.component == "Na2CO3")
        .map_or(1.0, |d| d.multiplier);
    crate::soap_market::add_city(
        data,
        region,
        city.settings.population,
        mult,
        soap_hardness_mg_l.unwrap_or(0.0),
    )?;
    crate::milk_supply::add_city(data, region, milk_profile)?;
    Ok(())
}

pub(crate) fn city(data: &SaveData, region: u32) -> Result<&CityMarket, EconomyError> {
    data.state
        .cities
        .get(&region)
        .ok_or_else(|| EconomyError::Invalid(format!("no city market in region {region}")))
}

fn city_demand(settings: &MarketSettings, city: &CityMarket, component: &str) -> f64 {
    let annual = settings
        .products
        .iter()
        .find(|p| p.component == component)
        .expect("validated demand")
        .kg_per_person_year;
    city.settings.population as f64 * annual * city.settings.multiplier(component)
        / settings.days_per_year as f64
}

pub(crate) fn city_views(data: &SaveData, region: u32) -> Result<Vec<MarketView>, EconomyError> {
    let settings = data
        .config
        .market
        .as_ref()
        .ok_or_else(|| EconomyError::Invalid("city markets need the demand model".into()))?;
    let city = city(data, region)?;
    let mut views: Vec<MarketView> = settings
        .products
        .iter()
        .map(|p| {
            let demand = city_demand(settings, city, &p.component);
            let supply = &city.supply[&p.component];
            let base = city
                .settings
                .base_price(data, &p.component)
                .expect("validated market price");
            MarketView {
                component: p.component.clone(),
                population: city.settings.population,
                demand_kg_per_day: demand,
                supplied_today_kg: supply.today_kg,
                supplied_previous_day_kg: supply.previous_day_kg,
                unmet_previous_day_kg: (demand - supply.previous_day_kg).max(0.0),
                marginal_price_per_kg: marginal_price(
                    data,
                    settings,
                    region,
                    &p.component,
                    base,
                    supply,
                    demand,
                ),
                incumbent_supply_previous_day_kg: incumbent_previous_day_kg(
                    data,
                    region,
                    &p.component,
                    demand,
                ),
                incumbent_utilization_previous_day: incumbent_utilization(
                    data,
                    region,
                    &p.component,
                ),
                consumed_kg: residual_of(data, &p.component)
                    .and_then(|r| r.markets.get(&region))
                    .map(|d| d.consumed_kg),
            }
        })
        .collect();
    for view in &mut views {
        crate::chemical_market::overlay(data, region, view);
    }
    Ok(views)
}

/// The BAL2 integral of `price_coefficient` on this city's own pressure.
pub(crate) fn city_price_coefficient(
    data: &SaveData,
    region: u32,
    component: &str,
    quantity: f64,
) -> Result<f64, EconomyError> {
    let settings = data
        .config
        .market
        .as_ref()
        .ok_or_else(|| EconomyError::Invalid("city markets need the demand model".into()))?;
    let city = city(data, region)?;
    let demand = city_demand(settings, city, component);
    let supply = city
        .supply
        .get(component)
        .ok_or_else(|| EconomyError::UnknownPrice(component.into()))?;
    if let Some(mean) = crate::chemical_market::sale_coefficient(data, region, component, quantity)?
    {
        return Ok(mean);
    }
    if let Some(r) = residual_of(data, component) {
        return city_curve(data, r, region, demand)?.lot_coefficient(
            supply.today_kg,
            quantity,
            demand,
        );
    }
    let pressure = 1.0 + settings.elasticity * (supply.today_kg + supply.previous_day_kg) / demand;
    let x = settings.elasticity * quantity / demand / pressure;
    let scale = settings.price_scale();
    let factor = scale
        * if x == 0.0 {
            1.0 / pressure
        } else {
            x.ln_1p() / x / pressure
        };
    require(
        factor.is_finite() && (0.0..=scale).contains(&factor),
        "invalid market pressure",
    )?;
    Ok(factor)
}

pub(crate) fn record_city_supply(
    data: &mut SaveData,
    region: u32,
    component: &str,
    quantity: f64,
) -> Result<(), EconomyError> {
    require(
        quantity.is_finite() && quantity >= 0.0,
        "invalid market supply",
    )?;
    let city = data
        .state
        .cities
        .get_mut(&region)
        .ok_or_else(|| EconomyError::Invalid(format!("no city market in region {region}")))?;
    let supply = city
        .supply
        .get_mut(component)
        .ok_or_else(|| EconomyError::UnknownPrice(component.into()))?;
    let total = supply.today_kg + quantity;
    require(total.is_finite(), "market supply overflow")?;
    supply.today_kg = total;
    record_consumed(data, region, component, quantity);
    crate::chemical_market::record_sale(data, region, component, quantity);
    Ok(())
}

/// ECON2b-1: the buyers' city of `region` for a merchant chemical: its
/// population and its demand multiplier for `component` (1 where it has
/// none). None: no city market.
pub(crate) fn city_population(data: &SaveData, region: u32, component: &str) -> Option<(u64, f64)> {
    if region == 1 {
        return data.state.market.as_ref().map(|m| (m.population, 1.0));
    }
    data.state
        .cities
        .get(&region)
        .map(|c| (c.settings.population, c.settings.multiplier(component)))
}

/// ECON2b-1: the player's sales of `component` in the city of `region`
/// today and on the previous day (None: the save does not sell it).
pub(crate) fn city_supply(data: &SaveData, region: u32, component: &str) -> Option<(f64, f64)> {
    let supply = if region == 1 {
        data.state.market.as_ref()?.supply.get(component)
    } else {
        data.state.cities.get(&region)?.supply.get(component)
    }?;
    Some((supply.today_kg, supply.previous_day_kg))
}

/// ECON1b: what the player supplies to a model-A market, its buyers consume.
fn record_consumed(data: &mut SaveData, region: u32, component: &str, quantity: f64) {
    if let Some(day) = residual_mut(data, component).and_then(|r| r.markets.get_mut(&region)) {
        day.consumed_kg += quantity;
    }
}

/// ECON1b: the incumbents' utilization at a market's last price of the day
/// (before the day's supply rolls over).
fn close_residual_day(data: &mut SaveData, region: u32, today: &BTreeMap<String, (f64, f64)>) {
    let Some(r) = data.state.market.as_ref().and_then(|m| m.residual.as_ref()) else {
        return;
    };
    let Some(&(today_kg, demand)) = today.get(&r.settings.component) else {
        return;
    };
    // CER1d: the day's curve (the glass incumbents of the previous day).
    let curve = city_curve(data, r, region, demand).unwrap_or_else(|_| r.settings.curve());
    let Some(r) = data.state.market.as_mut().and_then(|m| m.residual.as_mut()) else {
        return;
    };
    if let Some(day) = r.markets.get_mut(&region) {
        day.incumbent_utilization_previous_day = curve.utilization(curve.price(today_kg / demand));
    }
}

/// Daily city step, after the founding market: roll supply, then raise a
/// demand-driven order per city by the same rule (cap and history per city).
pub(crate) fn advance_cities(data: &mut SaveData) -> Result<(), EconomyError> {
    let regions: Vec<u32> = data.state.cities.keys().copied().collect();
    for region in regions {
        let today = city_today(data, region)?;
        // ECON4d: the day's sales, read before the markets close (M follows them
        // after: today's curves are those of M of yesterday).
        let sales = crate::new_method::sales_today(data, region);
        close_residual_day(data, region, &today);
        crate::chemical_market::close_day(data, region);
        crate::iron_market::close_day(data, region)?;
        crate::ceramics_market::close_day(data, region)?;
        crate::new_method::close_day(data, region, sales);
        let city = data.state.cities.get_mut(&region).expect("listed city");
        for supply in city.supply.values_mut() {
            supply.previous_day_kg = supply.today_kg;
            supply.today_kg = 0.0;
        }
        let views = city_views(data, region)?;
        generate_order(data, Some(region), views)?;
    }
    Ok(())
}

/// Today's supply and reference demand of every product of a city.
fn city_today(data: &SaveData, region: u32) -> Result<BTreeMap<String, (f64, f64)>, EconomyError> {
    let settings = data
        .config
        .market
        .as_ref()
        .ok_or_else(|| EconomyError::Invalid("city markets need the demand model".into()))?;
    let city = city(data, region)?;
    Ok(city
        .supply
        .iter()
        .map(|(c, s)| (c.clone(), (s.today_kg, city_demand(settings, city, c))))
        .collect())
}

/// Public demand/pricing information only; no true material composition or RNG.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketView {
    pub component: String,
    pub population: u64,
    pub demand_kg_per_day: f64,
    pub supplied_today_kg: f64,
    pub supplied_previous_day_kg: f64,
    pub unmet_previous_day_kg: f64,
    pub marginal_price_per_kg: f64,
    /// ECON1b model A: the incumbent producers' output of the previous day
    /// (kg/day of the pure component). Absent for P7 products.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub incumbent_supply_previous_day_kg: Option<f64>,
    /// ECON1b model A: the share of the incumbents' capacity that ran on the
    /// previous day (0–1). Absent for P7 products.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub incumbent_utilization_previous_day: Option<f64>,
    /// ECON1b model A: measured pure kg the player supplied since the model
    /// started, all consumed by the city's buyers. Absent for P7 products.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumed_kg: Option<f64>,
}

/// A city's marginal price of a product today, silver per pure kg (None:
/// the city does not trade it).
pub(crate) fn city_price_per_kg(
    data: &SaveData,
    region: u32,
    component: &str,
) -> Result<Option<f64>, EconomyError> {
    let views = if region == 1 {
        views(data)
    } else {
        city_views(data, region)?
    };
    Ok(views
        .into_iter()
        .find(|v| v.component == component)
        .map(|v| v.marginal_price_per_kg))
}

pub(crate) fn views(data: &SaveData) -> Vec<MarketView> {
    let (Some(settings), Some(state)) = (&data.config.market, &data.state.market) else {
        return vec![];
    };
    // Configuration declaration order is stable; never depend on hash iteration.
    let mut views: Vec<MarketView> = settings
        .products
        .iter()
        .map(|p| {
            let demand = daily_demand(settings, state, &p.component);
            let supply = &state.supply[&p.component];
            let base = data
                .config
                .market_prices
                .iter()
                .find(|price| price.component == p.component)
                .expect("validated market price")
                .silver_per_kg;
            MarketView {
                component: p.component.clone(),
                population: state.population,
                demand_kg_per_day: demand,
                supplied_today_kg: supply.today_kg,
                supplied_previous_day_kg: supply.previous_day_kg,
                unmet_previous_day_kg: (demand - supply.previous_day_kg).max(0.0),
                marginal_price_per_kg: marginal_price(
                    data,
                    settings,
                    1,
                    &p.component,
                    base,
                    supply,
                    demand,
                ),
                incumbent_supply_previous_day_kg: incumbent_previous_day_kg(
                    data,
                    1,
                    &p.component,
                    demand,
                ),
                incumbent_utilization_previous_day: incumbent_utilization(data, 1, &p.component),
                consumed_kg: residual_of(data, &p.component)
                    .and_then(|r| r.markets.get(&1))
                    .map(|d| d.consumed_kg),
            }
        })
        .collect();
    for view in &mut views {
        crate::chemical_market::overlay(data, 1, view);
    }
    views
}

fn daily_demand(settings: &MarketSettings, state: &MarketState, component: &str) -> f64 {
    let annual = settings
        .products
        .iter()
        .find(|p| p.component == component)
        .expect("validated demand")
        .kg_per_person_year;
    state.population as f64 * annual / settings.days_per_year as f64
}

/// Integrate P(s) = P0/(1 + elasticity*s/demand) over the entire sale
/// (P0 = configured price x `price_scale`, BAL6).
/// Including the candidate lot prevents avoiding price collapse with one large
/// transaction. Splitting lots changes only measurement/whole-silver rounding.
pub(crate) fn price_coefficient(
    data: &SaveData,
    component: &str,
    quantity: f64,
) -> Result<f64, EconomyError> {
    let (Some(settings), Some(state)) = (&data.config.market, &data.state.market) else {
        return Ok(1.0);
    };
    let demand = daily_demand(settings, state, component);
    let supply = &state.supply[component];
    if let Some(mean) = crate::chemical_market::sale_coefficient(data, 1, component, quantity)? {
        return Ok(mean);
    }
    if let Some(r) = residual_of(data, component) {
        return city_curve(data, r, 1, demand)?.lot_coefficient(supply.today_kg, quantity, demand);
    }
    let pressure = 1.0 + settings.elasticity * (supply.today_kg + supply.previous_day_kg) / demand;
    let x = settings.elasticity * quantity / demand / pressure;
    let scale = settings.price_scale();
    let factor = scale
        * if x == 0.0 {
            1.0 / pressure
        } else {
            x.ln_1p() / x / pressure
        };
    require(
        factor.is_finite() && (0.0..=scale).contains(&factor),
        "invalid market pressure",
    )?;
    Ok(factor)
}

pub(crate) fn record_supply(
    data: &mut SaveData,
    component: &str,
    quantity: f64,
) -> Result<(), EconomyError> {
    if let Some(state) = &mut data.state.market {
        require(
            quantity.is_finite() && quantity >= 0.0,
            "invalid market supply",
        )?;
        let supply = state
            .supply
            .get_mut(component)
            .ok_or_else(|| EconomyError::UnknownPrice(component.into()))?;
        let total = supply.today_kg + quantity;
        require(total.is_finite(), "market supply overflow")?;
        supply.today_kg = total;
        record_consumed(data, 1, component, quantity);
        crate::chemical_market::record_sale(data, 1, component, quantity);
    }
    Ok(())
}

pub(crate) fn advance(data: &mut SaveData) -> Result<(), EconomyError> {
    let (Some(settings), Some(state)) = (&data.config.market, &data.state.market) else {
        return Ok(());
    };
    let today: BTreeMap<String, (f64, f64)> = state
        .supply
        .iter()
        .map(|(c, s)| (c.clone(), (s.today_kg, daily_demand(settings, state, c))))
        .collect();
    let sales = crate::new_method::sales_today(data, 1);
    close_residual_day(data, 1, &today);
    crate::chemical_market::close_day(data, 1);
    crate::iron_market::close_day(data, 1)?;
    crate::ceramics_market::close_day(data, 1)?;
    crate::new_method::close_day(data, 1, sales);
    let Some(state) = &mut data.state.market else {
        return Ok(());
    };
    for supply in state.supply.values_mut() {
        supply.previous_day_kg = supply.today_kg;
        supply.today_kg = 0.0;
    }
    let views = views(data);
    generate_order(data, None, views)
}

/// The order's delivery region (slot 1 unless the order says otherwise).
pub(crate) fn order_region(order: &Order) -> u32 {
    order.definition.region.unwrap_or(1)
}

/// One demand-driven order for a city. `region` None is the founding
/// region's market (the pre-W3 rule, draw and IDs unchanged); the cap of
/// open orders and the bounded history count that city's orders only.
fn generate_order(
    data: &mut SaveData,
    region: Option<u32>,
    views: Vec<MarketView>,
) -> Result<(), EconomyError> {
    let settings = data
        .config
        .market
        .as_ref()
        .expect("market state has settings");
    let city = region.unwrap_or(1);
    let maximum_active = match region {
        Some(n) => data.state.cities[&n]
            .settings
            .maximum_active_orders
            .unwrap_or(settings.maximum_active_orders),
        None => settings.maximum_active_orders,
    };
    if !(data.state.day - 1).is_multiple_of(settings.order_interval_days)
        || data
            .state
            .orders
            .iter()
            .filter(|o| {
                order_region(o) == city
                    && matches!(o.state, OrderState::Offered | OrderState::Accepted)
            })
            .count()
            >= maximum_active
    {
        return Ok(());
    }
    // CH1b: special orders are for salt and soda ash only (the order
    // inspection is a dry-solid assay); the acid market raises none, so the
    // draw over the two original products is unchanged.
    let candidates: Vec<_> = views
        .into_iter()
        .filter(|v| crate::config::ORDER_COMPONENTS.contains(&v.component.as_str()))
        .filter(|v| v.unmet_previous_day_kg >= v.demand_kg_per_day * 0.2)
        .collect();
    if candidates.is_empty() {
        return Ok(());
    }
    let draw = match region {
        None => mix(data.state.generator.seed ^ mix(data.state.day)),
        Some(n) => mix(data.state.generator.seed
            ^ mix(data.state.day)
            ^ mix(0x4349_5459_0000_0000 | u64::from(n))),
    };
    let candidate = &candidates[(draw % candidates.len() as u64) as usize];
    let definition = generated_definition(data.state.day, draw, candidate, data, region)?;
    let session = ChallengeSession::new(definition.inspection_definition()?, draw)?;
    data.state.orders.push(Order {
        definition,
        state: OrderState::Offered,
        accepted_day: None,
        deadline_day: None,
        session,
    });
    // Preserve both authored initial requests forever. Bound only generated,
    // inactive history; active offers keep the usual accept-relative deadline.
    let maximum_history = settings.maximum_order_history;
    let mut history = data
        .state
        .orders
        .iter()
        .filter(|o| {
            order_region(o) == city
                && generated(data, o)
                && !matches!(o.state, OrderState::Offered | OrderState::Accepted)
        })
        .count();
    let initial_ids: Vec<_> = data.definitions.iter().map(|d| d.id.as_str()).collect();
    data.state.orders.retain(|o| {
        if order_region(o) == city
            && !initial_ids.contains(&o.definition.id.as_str())
            && !matches!(o.state, OrderState::Offered | OrderState::Accepted)
            && history > maximum_history
        {
            history -= 1;
            false
        } else {
            true
        }
    });
    Ok(())
}

fn generated(data: &SaveData, order: &Order) -> bool {
    !data.definitions.iter().any(|d| d.id == order.definition.id)
}

fn generated_definition(
    day: u64,
    draw: u64,
    v: &MarketView,
    data: &SaveData,
    region: Option<u32>,
) -> Result<OrderDefinition, EconomyError> {
    let shortage_fraction = v.unmet_previous_day_kg / v.demand_kg_per_day;
    // More unmet demand means a larger lot, stricter quality, longer deadline,
    // and higher per-kg premium. All coefficients are game settings (S2_1.md).
    let coverage_days = 1.0 + 2.0 * shortage_fraction;
    // PH1c: the phase of a game with phase limits makes the order larger; the
    // deadline and reward below follow the quantity.
    let society = data.state.market.as_ref().and_then(|m| m.society);
    let multiplier = society.map_or(1, |s| s.order_multiplier);
    let quantity = (v.unmet_previous_day_kg * coverage_days * f64::from(multiplier)).ceil();
    let deadline = 14 + (quantity / v.demand_kg_per_day * 7.0).ceil() as u64;
    use crate::saved;
    use chemifacta_core::saved_text::fill;
    // Founding-region clients keep their stored originals; other cities'
    // clients are the region-numbered originals (the screen shows the city).
    let (salt, glass, soap) = match region {
        None => (
            saved::CLIENT_SALT_GUILD,
            saved::CLIENT_GLASS_GUILD,
            saved::CLIENT_SOAP_GUILD,
        ),
        Some(_) => (
            saved::CLIENT_SALT_GUILD_IN,
            saved::CLIENT_GLASS_GUILD_IN,
            saved::CLIENT_SOAP_GUILD_IN,
        ),
    };
    // PH1c: later phases add clients to draw from (keys, not wording). Without
    // them the draw is as before.
    let phase = society.map_or(1, |s| s.phase);
    let extra = [
        (
            2,
            saved::CLIENT_HARBOUR_SHIPOWNERS,
            saved::CLIENT_HARBOUR_SHIPOWNERS_IN,
        ),
        (
            3,
            saved::CLIENT_CAPITAL_OFFICES,
            saved::CLIENT_CAPITAL_OFFICES_IN,
        ),
        (
            4,
            saved::CLIENT_STATE_GRANARY,
            saved::CLIENT_STATE_GRANARY_IN,
        ),
    ];
    let extra = extra
        .iter()
        .filter(|(from, _, _)| phase >= *from)
        .map(|(_, home, city)| if region.is_none() { *home } else { *city });
    let (mut clients, title, request, base_quality) = if v.component == "NaCl" {
        (
            vec![salt],
            saved::ORDER_SALT_TITLE,
            saved::ORDER_SALT_REQUEST,
            97,
        )
    } else {
        (
            vec![glass, soap],
            saved::ORDER_SODA_TITLE,
            saved::ORDER_SODA_REQUEST,
            95,
        )
    };
    clients.extend(extra);
    let client = clients[((draw >> 32) % clients.len() as u64) as usize];
    let region_text = region.map(|n| n.to_string()).unwrap_or_default();
    let client_text = fill(client, &[("region", &region_text)]);
    let client = client_text.as_str();
    let quality = base_quality + (2.0 * shortage_fraction).floor() as u64;
    let base_price = match region {
        Some(n) => data.state.cities[&n]
            .settings
            .base_price(data, &v.component)?,
        None => {
            data.config
                .market_prices
                .iter()
                .find(|p| p.component == v.component)
                .expect("validated market price")
                .silver_per_kg
        }
    };
    let reward = crate::rounded_cost(quantity * base_price * (1.1 + 0.4 * shortage_fraction))?;
    let id = match region {
        None => format!("demand-{day}-{}", v.component),
        Some(n) => format!("demand-{day}-{}-r{n}", v.component),
    };
    require(
        !data.state.orders.iter().any(|o| o.definition.id == id),
        "generated order ID collision",
    )?;
    let definition = OrderDefinition {
        id,
        client: client.into(),
        title: fill(title, &[("client", client)]),
        request: fill(
            request,
            &[
                ("client", client),
                ("quantity", &format!("{quantity:.0} kg")),
                ("deadline", &deadline.to_string()),
                ("quality", &format!("{quality}%")),
            ],
        ),
        component: v.component.clone(),
        minimum_mass_fraction: quality as f64 / 100.0,
        minimum_mass_kg: quantity,
        quality_condition: fill(
            saved::ORDER_QUALITY_CONDITION,
            &[
                ("component", &v.component),
                ("quality", &quality.to_string()),
            ],
        ),
        quantity_condition: fill(
            saved::ORDER_QUANTITY_CONDITION,
            &[("quantity", &format!("{quantity:.0}"))],
        ),
        deadline_days: deadline,
        reward,
        region,
    };
    definition.validate()?;
    Ok(definition)
}

/// ECON1b: the shared remote market (the foreign node every port's merchant
/// sells to; ECON1a decision 1). Prices are per each merchant's reference
/// remote price (`ExportProduct::remote_price_per_kg`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteMarketView {
    pub component: String,
    pub demand_kg_per_day: f64,
    pub supplied_today_kg: f64,
    pub supplied_previous_day_kg: f64,
    /// The marginal price now per the reference remote price.
    pub price_coefficient: f64,
    pub incumbent_supply_previous_day_kg: f64,
    /// Measured pure kg the merchants bought since the model started, all
    /// consumed by the remote buyers.
    pub consumed_kg: f64,
}

/// The remote market's reference daily demand.
fn remote_demand(data: &SaveData, r: &ResidualMarkets) -> f64 {
    let days = data.config.market.as_ref().map_or(365, |m| m.days_per_year);
    r.settings.remote_demand_kg_per_year / days as f64
}

pub(crate) fn remote_view(data: &SaveData, component: &str) -> Option<RemoteMarketView> {
    let r = residual_of(data, component)?;
    let demand = remote_demand(data, r);
    Some(RemoteMarketView {
        component: component.into(),
        demand_kg_per_day: demand,
        supplied_today_kg: r.remote.today_kg,
        supplied_previous_day_kg: r.remote.previous_day_kg,
        price_coefficient: r.settings.curve().price(r.remote.today_kg / demand),
        incumbent_supply_previous_day_kg: r.remote.day.incumbent_utilization_previous_day
            * r.settings.incumbent_capacity_ratio
            * demand,
        consumed_kg: r.remote.day.consumed_kg,
    })
}

/// A lot of `quantity` kg at the remote market after today's: the mean and
/// the last marginal price coefficient. None: P7 (the merchant's fixed price).
pub(crate) fn remote_lot(
    data: &SaveData,
    component: &str,
    quantity: f64,
) -> Result<Option<(f64, f64)>, EconomyError> {
    let Some(r) = residual_of(data, component) else {
        return Ok(None);
    };
    let demand = remote_demand(data, r);
    let curve = r.settings.curve();
    let mean = curve.lot_coefficient(r.remote.today_kg, quantity, demand)?;
    let end = curve.price((r.remote.today_kg + quantity) / demand);
    Ok(Some((mean, end)))
}

/// A merchant's purchase reaches the remote market (consumed there).
pub(crate) fn record_remote(
    data: &mut SaveData,
    component: &str,
    quantity: f64,
) -> Result<(), EconomyError> {
    if let Some(r) = residual_mut(data, component) {
        require(
            quantity.is_finite() && quantity >= 0.0,
            "invalid remote market supply",
        )?;
        let total = r.remote.today_kg + quantity;
        require(total.is_finite(), "remote market supply overflow")?;
        r.remote.today_kg = total;
        r.remote.day.consumed_kg += quantity;
    }
    Ok(())
}

/// Daily step of the remote market, after the cities'.
pub(crate) fn advance_remote(data: &mut SaveData) {
    let Some(r) = data.state.market.as_ref().and_then(|m| m.residual.as_ref()) else {
        return;
    };
    let demand = remote_demand(data, r);
    let r = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.residual.as_mut())
        .expect("checked above");
    let curve = r.settings.curve();
    r.remote.day.incumbent_utilization_previous_day =
        curve.utilization(curve.price(r.remote.today_kg / demand));
    r.remote.previous_day_kg = r.remote.today_kg;
    r.remote.today_kg = 0.0;
}

/// ECON1b: start model A in a save that began with P7, from its P7 state on
/// this day. Every city's supply of today and of the previous day carries
/// over; the incumbents' previous day follows the previous day's supply on
/// the new curve; the remote market starts without supply (P7 had none).
pub(crate) fn adopt_residual(
    data: &mut SaveData,
    settings: ResidualSettings,
) -> Result<(), EconomyError> {
    let market = data.config.market.as_ref().ok_or_else(|| {
        EconomyError::Invalid("the residual market needs the demand model".into())
    })?;
    let state = data.state.market.as_ref().ok_or_else(|| {
        EconomyError::Invalid("the residual market needs the demand model".into())
    })?;
    require(state.residual.is_none(), "the residual market has started")?;
    settings.validate(market)?;
    let curve = settings.curve();
    let component = &settings.component;
    let mut markets = BTreeMap::new();
    let home = &state.supply[component];
    markets.insert(
        1,
        ResidualDay::opened(
            &curve,
            home.previous_day_kg / daily_demand(market, state, component),
        ),
    );
    for (&region, city) in &data.state.cities {
        let supply = &city.supply[component];
        markets.insert(
            region,
            ResidualDay::opened(
                &curve,
                supply.previous_day_kg / city_demand(market, city, component),
            ),
        );
    }
    let residual = ResidualMarkets {
        adopted_day: data.state.day,
        markets,
        remote: RemoteMarket {
            today_kg: 0.0,
            previous_day_kg: 0.0,
            day: ResidualDay::opened(&curve, 0.0),
        },
        settings,
    };
    data.state.market.as_mut().expect("checked above").residual = Some(residual);
    Ok(())
}

/// SplitMix64 finalizer: fixed wrapping integer operations, no ambient RNG.
fn mix(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}
