//! FAT1d: wash-based city soap market (`ECON1b` model A with `SOAPMKT1a`
//! wash demand, opening-day water hardness baseline [Option B], active-content
//! & chain-length comparison [Decision 12]), tallow & R2 coconut-oil standing
//! purchase pools (Decision 4), and incumbent soda-ash demand link (`soda_link`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    EconomyError, SaveData,
    iron_market::IncumbentBand,
    market::{CityMarket, MarketSettings},
    require,
    residual::{SEARCH_STEPS, demand_primitive, pow_neg, root_neg},
};

/// Molar mass of CaCO3, kg/mol (Ca 40.078 + C 12.011 + 3*O 47.997).
const CACO3_KG_PER_MOL: f64 = 0.100086;
/// Sodium oleate (`C18H33NaO2`) reference incumbent soap molar mass, kg/mol.
pub const REFERENCE_SOAP_KG_PER_MOL: f64 = 0.304443;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoapMarketSettings {
    pub reference_price_per_kg: f64,
    pub kg_per_person_year: f64,
    pub elasticity: f64,
    pub incumbent_active_fraction: f64,
    pub incumbent_fat_kg_per_soap_kg: f64,
    pub incumbent_tallow_share: f64,
    pub incumbent_coconut_share: f64,
    pub soda_incumbent_share: f64,
    pub soda_ash_per_incumbent_soap_kg: f64,
    pub wash_volume_liters: f64,
    pub wash_target_active_kg: f64,
    pub bands: Vec<IncumbentBand>,
    pub tallow_price_per_kg: f64,
    pub coconut_oil_price_per_kg: f64,
    pub tallow_cap_kg_per_person_year: f64,
    pub coconut_oil_port_region: u32,
    pub coconut_oil_cap_kg_per_year: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    soap: SoapSection,
    feedstock: FeedstockSection,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SoapSection {
    reference_price_per_kg: f64,
    kg_per_person_year: f64,
    elasticity: f64,
    incumbent_active_fraction: f64,
    incumbent_fat_kg_per_soap_kg: f64,
    incumbent_tallow_share: f64,
    incumbent_coconut_share: f64,
    soda_incumbent_share: f64,
    soda_ash_per_incumbent_soap_kg: f64,
    wash_volume_liters: f64,
    wash_target_active_kg: f64,
    bands: Vec<IncumbentBand>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeedstockSection {
    tallow_price_per_kg: f64,
    coconut_oil_price_per_kg: f64,
    tallow_cap_kg_per_person_year: f64,
    coconut_oil_port_region: u32,
    coconut_oil_cap_kg_per_year: f64,
}

impl SoapMarketSettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let file: SettingsFile =
            toml::from_str(include_str!("../../../data/economy/soap-market.toml"))
                .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        require(file.schema_version == 1, "soap market settings schema")?;
        let s = Self {
            reference_price_per_kg: file.soap.reference_price_per_kg,
            kg_per_person_year: file.soap.kg_per_person_year,
            elasticity: file.soap.elasticity,
            incumbent_active_fraction: file.soap.incumbent_active_fraction,
            incumbent_fat_kg_per_soap_kg: file.soap.incumbent_fat_kg_per_soap_kg,
            incumbent_tallow_share: file.soap.incumbent_tallow_share,
            incumbent_coconut_share: file.soap.incumbent_coconut_share,
            soda_incumbent_share: file.soap.soda_incumbent_share,
            soda_ash_per_incumbent_soap_kg: file.soap.soda_ash_per_incumbent_soap_kg,
            wash_volume_liters: file.soap.wash_volume_liters,
            wash_target_active_kg: file.soap.wash_target_active_kg,
            bands: file.soap.bands,
            tallow_price_per_kg: file.feedstock.tallow_price_per_kg,
            coconut_oil_price_per_kg: file.feedstock.coconut_oil_price_per_kg,
            tallow_cap_kg_per_person_year: file.feedstock.tallow_cap_kg_per_person_year,
            coconut_oil_port_region: file.feedstock.coconut_oil_port_region,
            coconut_oil_cap_kg_per_year: file.feedstock.coconut_oil_cap_kg_per_year,
        };
        s.validate()?;
        Ok(s)
    }

    pub(crate) fn validate(&self) -> Result<(), EconomyError> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        require(
            pos(self.reference_price_per_kg)
                && pos(self.kg_per_person_year)
                && self.elasticity.is_finite()
                && (0.05..=5.0).contains(&self.elasticity)
                && pos(self.incumbent_active_fraction)
                && self.incumbent_active_fraction <= 1.0
                && pos(self.incumbent_fat_kg_per_soap_kg)
                && pos(self.incumbent_tallow_share)
                && pos(self.incumbent_coconut_share)
                && (self.incumbent_tallow_share + self.incumbent_coconut_share - 1.0).abs() < 1e-9
                && pos(self.soda_incumbent_share)
                && pos(self.soda_ash_per_incumbent_soap_kg)
                && pos(self.wash_volume_liters)
                && pos(self.wash_target_active_kg)
                && pos(self.tallow_price_per_kg)
                && pos(self.coconut_oil_price_per_kg)
                && pos(self.tallow_cap_kg_per_person_year)
                && pos(self.coconut_oil_cap_kg_per_year)
                && self.coconut_oil_port_region >= 1
                && (1..=4).contains(&self.bands.len())
                && self.bands.iter().all(|b| {
                    b.capacity_ratio.is_finite()
                        && (0.01..=100.0).contains(&b.capacity_ratio)
                        && b.cost_low_ratio.is_finite()
                        && b.cost_high_ratio.is_finite()
                        && 0.01 <= b.cost_low_ratio
                        && b.cost_low_ratio + 0.01 <= b.cost_high_ratio
                        && b.cost_high_ratio <= 100.0
                }),
            "invalid soap market settings",
        )
    }

    pub fn wet_soap_per_wash_kg(
        &self,
        hardness_caco3_mg_l: f64,
        active_fraction: f64,
        mean_soap_kg_per_mol: f64,
    ) -> Result<f64, EconomyError> {
        require(
            hardness_caco3_mg_l.is_finite()
                && hardness_caco3_mg_l >= 0.0
                && active_fraction.is_finite()
                && active_fraction > 0.0
                && active_fraction <= 1.0
                && mean_soap_kg_per_mol.is_finite()
                && mean_soap_kg_per_mol > 0.0,
            "invalid wash soap parameters",
        )?;
        let h_mol_per_kg = (hardness_caco3_mg_l * 1e-6) / CACO3_KG_PER_MOL;
        let loss_active_kg = 2.0 * self.wash_volume_liters * h_mol_per_kg * mean_soap_kg_per_mol;
        Ok((self.wash_target_active_kg + loss_active_kg) / active_fraction)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feedstock {
    Tallow,
    CoconutOil,
}

impl Feedstock {
    pub fn item(self) -> &'static str {
        match self {
            Self::Tallow => "tallow",
            Self::CoconutOil => "coconut_oil",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FeedBuyOutcome {
    Bought {
        ordered_kg: f64,
        bought_kg: f64,
        spent_silver: u64,
    },
    ShortSupply {
        ordered_kg: f64,
        bought_kg: f64,
        spent_silver: u64,
    },
    InsufficientFunds {
        ordered_kg: f64,
    },
}

/// Daily purchased feedstock delivered into a region's `works_store`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedstockDelivery {
    pub region: u32,
    pub feedstock: Feedstock,
    pub micrograms: u128,
    pub spent_silver: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionSoapMarket {
    pub opening_hardness_mg_l: f64,
    pub current_hardness_mg_l: f64,
    pub baseline_wash_kg: f64,
    pub baseline_washes_per_day: f64,
    pub baseline_wet_kg_per_day: f64,
    pub incumbent_utilization_previous_day: f64,
    pub previous_incumbent_kg: f64,
    pub previous_day_washes: f64,
    pub today_washes: f64,
    pub tallow_pool_kg: f64,
    pub coconut_oil_pool_kg: f64,
    pub tallow_order_kg_per_day: f64,
    pub coconut_oil_order_kg_per_day: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_tallow_buy: Option<FeedBuyOutcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_coconut_buy: Option<FeedBuyOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoapMarkets {
    pub settings: SoapMarketSettings,
    pub markets: BTreeMap<u32, RegionSoapMarket>,
}

/// Wash demand curve anchored cleanly on Option B (`N0`, `C0 = P0 * w0`) and
/// physical incumbent capacity (`K_kg = cap_ratio * D0_wet_kg`).
struct CurveEval<'a> {
    settings: &'a SoapMarketSettings,
    n0: f64,
    c0: f64,
    d0_wet: f64,
    w_inc: f64,
}

impl<'a> CurveEval<'a> {
    fn p0(&self) -> f64 {
        self.settings.reference_price_per_kg
    }

    fn demand_washes(&self, p_wash: f64) -> f64 {
        self.n0 * pow_neg(p_wash / self.c0, self.settings.elasticity)
    }

    fn incumbent_kg(&self, p_wash: f64) -> f64 {
        let p_kg = p_wash / self.w_inc;
        let x = p_kg / self.p0();
        self.settings
            .bands
            .iter()
            .map(|b| {
                let cap_kg = b.capacity_ratio * self.d0_wet;
                let g = ((x - b.cost_low_ratio) / (b.cost_high_ratio - b.cost_low_ratio))
                    .clamp(0.0, 1.0);
                cap_kg * g
            })
            .sum()
    }

    fn utilization(&self, p_wash: f64) -> f64 {
        let total_cap: f64 = self
            .settings
            .bands
            .iter()
            .map(|b| b.capacity_ratio * self.d0_wet)
            .sum();
        if total_cap <= 0.0 {
            0.0
        } else {
            self.incumbent_kg(p_wash) / total_cap
        }
    }

    fn residual_washes(&self, p_wash: f64) -> f64 {
        self.demand_washes(p_wash) - self.incumbent_kg(p_wash) / self.w_inc
    }

    fn price_per_wash(&self, u_washes: f64) -> f64 {
        let low_band = self
            .settings
            .bands
            .iter()
            .map(|b| b.cost_low_ratio)
            .fold(f64::INFINITY, f64::min);
        let floor_p = low_band * self.p0() * self.w_inc;
        if u_washes >= self.demand_washes(floor_p) {
            return self.c0 * root_neg(u_washes / self.n0, self.settings.elasticity);
        }
        let high_band = self
            .settings
            .bands
            .iter()
            .map(|b| b.cost_high_ratio)
            .fold(0.0, f64::max);
        let cap_ratio: f64 = self.settings.bands.iter().map(|b| b.capacity_ratio).sum();
        let high_demand_p = self.c0
            * root_neg(
                (cap_ratio * self.d0_wet / self.w_inc).min(0.5 * self.n0) / self.n0,
                self.settings.elasticity,
            );
        let mut lo = floor_p.min(self.c0 * 0.1);
        let mut hi = 4.0
            * (high_band * self.p0() * self.w_inc)
                .max(high_demand_p)
                .max(self.c0);
        for _ in 0..SEARCH_STEPS {
            let mid = 0.5 * (lo + hi);
            if self.residual_washes(mid) > u_washes {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    }

    /// Primitive G(p) = ∫ R(p) dp in washes * silver (so G(p(0)) - G(p(u)) + u * p(u) = silver revenue).
    fn primitive(&self, p_wash: f64) -> f64 {
        let eps = self.settings.elasticity;
        let d_int = self.n0 * self.c0 * demand_primitive(p_wash / self.c0, eps);
        let x = (p_wash / self.w_inc) / self.p0();
        let s_int: f64 = self
            .settings
            .bands
            .iter()
            .map(|b| {
                let cap_kg = b.capacity_ratio * self.d0_wet;
                let width = b.cost_high_ratio - b.cost_low_ratio;
                let g = (x - b.cost_low_ratio) / width;
                let scale = cap_kg * self.p0() * width;
                scale
                    * if g <= 0.0 {
                        0.0
                    } else if g < 1.0 {
                        0.5 * g * g
                    } else {
                        g - 0.5
                    }
            })
            .sum();
        d_int - s_int
    }

    fn revenue(&self, u_washes: f64, g0: f64) -> f64 {
        if u_washes <= 0.0 {
            return 0.0;
        }
        let p = self.price_per_wash(u_washes);
        u_washes * p + (g0 - self.primitive(p))
    }

    fn lot_silver(&self, before_washes: f64, added_washes: f64) -> Result<f64, EconomyError> {
        require(
            before_washes.is_finite()
                && before_washes >= 0.0
                && added_washes.is_finite()
                && added_washes > 0.0,
            "invalid wash quantity",
        )?;
        let g0 = self.primitive(self.price_per_wash(0.0));
        let rev = (self.revenue(before_washes + added_washes, g0)
            - self.revenue(before_washes, g0))
        .max(0.0);
        Ok(rev)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoapMarketView {
    pub region: u32,
    pub started: bool,
    pub population: u64,
    pub opening_hardness_mg_l: f64,
    pub current_hardness_mg_l: f64,
    pub incumbent_wet_kg_per_day: f64,
    pub incumbent_utilization_previous_day: f64,
    pub reference_price_per_kg: f64,
    pub marginal_price_per_kg: f64,
    pub baseline_wet_kg_per_day: f64,
    pub tallow_price_per_kg: f64,
    pub tallow_annual_cap_kg: f64,
    pub tallow_available_kg: f64,
    pub tallow_order_kg_per_day: f64,
    pub last_tallow_buy: Option<FeedBuyOutcome>,
    pub coconut_oil_port: bool,
    pub coconut_oil_price_per_kg: f64,
    pub coconut_oil_annual_cap_kg: f64,
    pub coconut_oil_available_kg: f64,
    pub coconut_oil_order_kg_per_day: f64,
    pub last_coconut_buy: Option<FeedBuyOutcome>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoapQuote {
    pub region: u32,
    pub kg: f64,
    pub active_fraction: f64,
    pub mean_soap_kg_per_mol: f64,
    pub free_alkali_oh_mol_per_kg: f64,
    pub hardness_mg_l: f64,
    pub washes: f64,
    pub silver: u64,
    pub effective_price_per_kg: f64,
    pub marginal_price_per_kg: f64,
}

fn soda_multiplier(settings: &MarketSettings, city: Option<&CityMarket>) -> f64 {
    if let Some(c) = city {
        c.settings
            .demand_multipliers
            .iter()
            .find(|d| d.component == "Na2CO3")
            .map_or(1.0, |d| d.multiplier)
    } else {
        settings
            .products
            .iter()
            .find(|p| p.component == "Na2CO3")
            .map_or(1.0, |_| 1.0)
    }
}

fn region_population_and_mult(data: &SaveData, region: u32) -> Result<(u64, f64), EconomyError> {
    if region == 1 {
        let m = data
            .state
            .market
            .as_ref()
            .ok_or_else(|| EconomyError::Invalid("missing home market".into()))?;
        return Ok((m.population, 1.0));
    }
    let city = data
        .state
        .cities
        .get(&region)
        .ok_or_else(|| EconomyError::Invalid(format!("unknown city market {region}")))?;
    let settings = data
        .config
        .market
        .as_ref()
        .ok_or_else(|| EconomyError::Invalid("missing market settings".into()))?;
    let mult = soda_multiplier(settings, Some(city));
    Ok((city.settings.population, mult))
}

pub(crate) fn open_region(
    settings: &SoapMarketSettings,
    population: u64,
    mult: f64,
    hardness_mg_l: f64,
) -> Result<RegionSoapMarket, EconomyError> {
    let w0 = settings.wet_soap_per_wash_kg(
        hardness_mg_l,
        settings.incumbent_active_fraction,
        REFERENCE_SOAP_KG_PER_MOL,
    )?;
    let d0_wet = settings.kg_per_person_year * (population as f64) * mult / 365.0;
    let n0 = if w0 > 0.0 { d0_wet / w0 } else { 0.0 };
    Ok(RegionSoapMarket {
        opening_hardness_mg_l: hardness_mg_l,
        current_hardness_mg_l: hardness_mg_l,
        baseline_wash_kg: w0,
        baseline_washes_per_day: n0,
        baseline_wet_kg_per_day: d0_wet,
        incumbent_utilization_previous_day: 0.5,
        previous_incumbent_kg: d0_wet,
        previous_day_washes: 0.0,
        today_washes: 0.0,
        tallow_pool_kg: 0.0,
        coconut_oil_pool_kg: 0.0,
        tallow_order_kg_per_day: 0.0,
        coconut_oil_order_kg_per_day: 0.0,
        last_tallow_buy: None,
        last_coconut_buy: None,
    })
}

pub(crate) fn validate(data: &SaveData) -> Result<(), EconomyError> {
    let Some(soap) = data.state.market.as_ref().and_then(|m| m.soap.as_ref()) else {
        return Ok(());
    };
    soap.settings.validate()?;
    for (&r, m) in &soap.markets {
        require(
            r == 1 || data.state.cities.contains_key(&r),
            "unknown soap market region",
        )?;
        validate_region_soap(m)?;
    }
    Ok(())
}

pub(crate) fn validate_region_soap(m: &RegionSoapMarket) -> Result<(), EconomyError> {
    let nn = |x: f64| x.is_finite() && x >= 0.0;
    let pos = |x: f64| x.is_finite() && x > 0.0;
    require(
        nn(m.opening_hardness_mg_l)
            && nn(m.current_hardness_mg_l)
            && pos(m.baseline_wash_kg)
            && pos(m.baseline_washes_per_day)
            && pos(m.baseline_wet_kg_per_day)
            && nn(m.incumbent_utilization_previous_day)
            && m.incumbent_utilization_previous_day <= 1.0 + 1e-12
            && nn(m.previous_incumbent_kg)
            && nn(m.previous_day_washes)
            && nn(m.today_washes)
            && nn(m.tallow_pool_kg)
            && nn(m.coconut_oil_pool_kg)
            && nn(m.tallow_order_kg_per_day)
            && nn(m.coconut_oil_order_kg_per_day),
        "invalid region soap market state",
    )
}

pub(crate) fn adopted(data: &SaveData) -> bool {
    data.state.market.as_ref().is_some_and(|m| m.soap.is_some())
}

pub(crate) fn adopt(
    data: &mut SaveData,
    settings: SoapMarketSettings,
    region_hardness_mg_l: &[(u32, f64)],
) -> Result<(), EconomyError> {
    settings.validate()?;
    let hmap: BTreeMap<u32, f64> = region_hardness_mg_l.iter().copied().collect();
    let mut regions: Vec<u32> = vec![1];
    regions.extend(data.state.cities.keys().copied());
    let mut markets = BTreeMap::new();
    for r in regions {
        let (pop, mult) = region_population_and_mult(data, r)?;
        let h = hmap.get(&r).copied().unwrap_or(0.0);
        markets.insert(r, open_region(&settings, pop, mult, h)?);
    }
    if let Some(m) = &mut data.state.market {
        m.soap = Some(SoapMarkets { settings, markets });
    }
    Ok(())
}

pub(crate) fn add_city(
    data: &mut SaveData,
    region: u32,
    population: u64,
    mult: f64,
    hardness_mg_l: f64,
) -> Result<(), EconomyError> {
    let Some(soap) = data.state.market.as_mut().and_then(|m| m.soap.as_mut()) else {
        return Ok(());
    };
    if !soap.markets.contains_key(&region) {
        let entry = open_region(&soap.settings, population, mult, hardness_mg_l)?;
        soap.markets.insert(region, entry);
    }
    Ok(())
}

/// PH1g: the river hardness (mg/L as CaCO3) when it is why the city's soap
/// makers leave no tallow: at today's hardness their share takes the whole
/// daily supply, at the opening hardness it would not (the same washes), and
/// the pool is empty. None otherwise.
pub(crate) fn hard_water_takes_tallow(data: &SaveData, region: u32) -> Option<f64> {
    let soap = data.state.market.as_ref()?.soap.as_ref()?;
    let m = soap.markets.get(&region)?;
    let s = &soap.settings;
    let population = region_population_and_mult(data, region).ok()?.0 as f64;
    let daily = s.tallow_cap_kg_per_person_year * population / 365.0;
    let taken = m.previous_incumbent_kg * s.incumbent_fat_kg_per_soap_kg * s.incumbent_tallow_share;
    let wash = |hardness: f64| {
        s.wet_soap_per_wash_kg(
            hardness,
            s.incumbent_active_fraction,
            REFERENCE_SOAP_KG_PER_MOL,
        )
        .ok()
    };
    let at_opening = taken * wash(m.opening_hardness_mg_l)? / wash(m.current_hardness_mg_l)?;
    (m.current_hardness_mg_l > m.opening_hardness_mg_l
        && m.tallow_pool_kg < 1.0
        && taken >= daily
        && at_opening < daily)
        .then_some(m.current_hardness_mg_l)
}

pub(crate) fn set_hardness(
    data: &mut SaveData,
    region: u32,
    hardness_mg_l: f64,
) -> Result<(), EconomyError> {
    require(
        hardness_mg_l.is_finite() && hardness_mg_l >= 0.0,
        "invalid river hardness",
    )?;
    if let Some(m) = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.soap.as_mut())
        .and_then(|s| s.markets.get_mut(&region))
    {
        m.current_hardness_mg_l = hardness_mg_l;
    }
    Ok(())
}

pub(crate) fn set_feed_order(
    data: &mut SaveData,
    region: u32,
    feedstock: Feedstock,
    kg_per_day: f64,
) -> Result<(), EconomyError> {
    require(
        kg_per_day.is_finite() && (0.0..=1_000_000_000.0).contains(&kg_per_day),
        "invalid daily purchase order",
    )?;
    let soap = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.soap.as_mut())
        .ok_or_else(|| EconomyError::Invalid("soap market not started".into()))?;
    if feedstock == Feedstock::CoconutOil {
        require(
            region == soap.settings.coconut_oil_port_region,
            "coconut oil is only imported at port region",
        )?;
    }
    let m = soap
        .markets
        .get_mut(&region)
        .ok_or_else(|| EconomyError::Invalid(format!("no soap market for region {region}")))?;
    match feedstock {
        Feedstock::Tallow => m.tallow_order_kg_per_day = kg_per_day,
        Feedstock::CoconutOil => m.coconut_oil_order_kg_per_day = kg_per_day,
    }
    Ok(())
}

pub fn view(
    data: &SaveData,
    region: u32,
    current_hardness_mg_l: f64,
) -> Result<Option<SoapMarketView>, EconomyError> {
    if data.state.market.is_none() {
        return Ok(None);
    }
    let (pop, mult) = match region_population_and_mult(data, region) {
        Ok(v) => v,
        Err(_) => return Ok(None),
    };
    if let Some(soap) = data.state.market.as_ref().and_then(|m| m.soap.as_ref())
        && let Some(m) = soap.markets.get(&region)
    {
        let s = &soap.settings;
        let w_inc = s.wet_soap_per_wash_kg(
            m.current_hardness_mg_l,
            s.incumbent_active_fraction,
            REFERENCE_SOAP_KG_PER_MOL,
        )?;
        let eval = CurveEval {
            settings: s,
            n0: m.baseline_washes_per_day,
            c0: s.reference_price_per_kg * m.baseline_wash_kg,
            d0_wet: m.baseline_wet_kg_per_day,
            w_inc,
        };
        let p_wash = eval.price_per_wash(m.today_washes);
        let marginal_price_per_kg = p_wash / w_inc;
        let cap_ratio: f64 = s.bands.iter().map(|b| b.capacity_ratio).sum();
        let incumbent_washes =
            m.incumbent_utilization_previous_day * cap_ratio * m.baseline_washes_per_day;
        let is_port = region == s.coconut_oil_port_region;
        return Ok(Some(SoapMarketView {
            region,
            started: true,
            population: pop,
            opening_hardness_mg_l: m.opening_hardness_mg_l,
            current_hardness_mg_l: m.current_hardness_mg_l,
            incumbent_wet_kg_per_day: incumbent_washes * w_inc,
            incumbent_utilization_previous_day: m.incumbent_utilization_previous_day,
            reference_price_per_kg: s.reference_price_per_kg,
            marginal_price_per_kg,
            baseline_wet_kg_per_day: m.baseline_wet_kg_per_day,
            tallow_price_per_kg: s.tallow_price_per_kg,
            tallow_annual_cap_kg: s.tallow_cap_kg_per_person_year * (pop as f64),
            tallow_available_kg: m.tallow_pool_kg,
            tallow_order_kg_per_day: m.tallow_order_kg_per_day,
            last_tallow_buy: m.last_tallow_buy.clone(),
            coconut_oil_port: is_port,
            coconut_oil_price_per_kg: s.coconut_oil_price_per_kg,
            coconut_oil_annual_cap_kg: if is_port {
                s.coconut_oil_cap_kg_per_year
            } else {
                0.0
            },
            coconut_oil_available_kg: if is_port { m.coconut_oil_pool_kg } else { 0.0 },
            coconut_oil_order_kg_per_day: if is_port {
                m.coconut_oil_order_kg_per_day
            } else {
                0.0
            },
            last_coconut_buy: m.last_coconut_buy.clone(),
        }));
    }
    // Read-only equilibrium preview before MarketState.soap has been started.
    let s = SoapMarketSettings::bundled()?;
    let preview = open_region(&s, pop, mult, current_hardness_mg_l)?;
    let is_port = region == s.coconut_oil_port_region;
    Ok(Some(SoapMarketView {
        region,
        started: false,
        population: pop,
        opening_hardness_mg_l: current_hardness_mg_l,
        current_hardness_mg_l,
        incumbent_wet_kg_per_day: preview.baseline_wet_kg_per_day,
        incumbent_utilization_previous_day: 0.5,
        reference_price_per_kg: s.reference_price_per_kg,
        marginal_price_per_kg: s.reference_price_per_kg,
        baseline_wet_kg_per_day: preview.baseline_wet_kg_per_day,
        tallow_price_per_kg: s.tallow_price_per_kg,
        tallow_annual_cap_kg: s.tallow_cap_kg_per_person_year * (pop as f64),
        tallow_available_kg: 0.0,
        tallow_order_kg_per_day: 0.0,
        last_tallow_buy: None,
        coconut_oil_port: is_port,
        coconut_oil_price_per_kg: s.coconut_oil_price_per_kg,
        coconut_oil_annual_cap_kg: if is_port {
            s.coconut_oil_cap_kg_per_year
        } else {
            0.0
        },
        coconut_oil_available_kg: 0.0,
        coconut_oil_order_kg_per_day: 0.0,
        last_coconut_buy: None,
    }))
}

pub fn quote(
    data: &SaveData,
    region: u32,
    kg: f64,
    active_fraction: f64,
    mean_soap_kg_per_mol: f64,
    free_alkali_oh_mol_per_kg: f64,
) -> Result<SoapQuote, EconomyError> {
    require(kg.is_finite() && kg > 0.0, "soap sale kg must be positive")?;
    let soap = data
        .state
        .market
        .as_ref()
        .and_then(|m| m.soap.as_ref())
        .ok_or_else(|| EconomyError::Invalid("soap market not started".into()))?;
    let m = soap
        .markets
        .get(&region)
        .ok_or_else(|| EconomyError::Invalid(format!("no soap market for region {region}")))?;
    let s = &soap.settings;
    let w_inc = s.wet_soap_per_wash_kg(
        m.current_hardness_mg_l,
        s.incumbent_active_fraction,
        REFERENCE_SOAP_KG_PER_MOL,
    )?;
    let w_player = s.wet_soap_per_wash_kg(
        m.current_hardness_mg_l,
        active_fraction,
        mean_soap_kg_per_mol,
    )?;
    let eval = CurveEval {
        settings: s,
        n0: m.baseline_washes_per_day,
        c0: s.reference_price_per_kg * m.baseline_wash_kg,
        d0_wet: m.baseline_wet_kg_per_day,
        w_inc,
    };
    let washes = kg / w_player;
    let raw_silver = eval.lot_silver(m.today_washes, washes)?;
    let silver = raw_silver.round() as u64;
    let marginal_p_wash = eval.price_per_wash(m.today_washes);
    Ok(SoapQuote {
        region,
        kg,
        active_fraction,
        mean_soap_kg_per_mol,
        free_alkali_oh_mol_per_kg,
        hardness_mg_l: m.current_hardness_mg_l,
        washes,
        silver,
        effective_price_per_kg: raw_silver / kg,
        marginal_price_per_kg: marginal_p_wash / w_player,
    })
}

pub(crate) fn sell(
    data: &mut SaveData,
    region: u32,
    kg: f64,
    active_fraction: f64,
    mean_soap_kg_per_mol: f64,
    free_alkali_oh_mol_per_kg: f64,
) -> Result<SoapQuote, EconomyError> {
    let q = quote(
        data,
        region,
        kg,
        active_fraction,
        mean_soap_kg_per_mol,
        free_alkali_oh_mol_per_kg,
    )?;
    let m = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.soap.as_mut())
        .and_then(|s| s.markets.get_mut(&region))
        .expect("checked in quote");
    m.today_washes += q.washes;
    Ok(q)
}

/// Daily replenishment of tallow & R2 coconut oil after incumbent use, standing
/// buy execution against remaining funds, and utilization rollover.
pub(crate) fn advance_day(
    data: &mut SaveData,
    reserved_silver: u64,
) -> Result<Vec<FeedstockDelivery>, EconomyError> {
    let regions: Vec<u32> = data
        .state
        .market
        .as_ref()
        .and_then(|m| m.soap.as_ref())
        .map(|s| s.markets.keys().copied().collect())
        .unwrap_or_default();
    if regions.is_empty() {
        return Ok(Vec::new());
    }
    let settings = data
        .state
        .market
        .as_ref()
        .and_then(|m| m.soap.as_ref())
        .expect("nonempty")
        .settings
        .clone();
    let mut pops = BTreeMap::new();
    for &r in &regions {
        pops.insert(r, region_population_and_mult(data, r)?.0);
    }

    let mut available_funds = data.state.funds.saturating_sub(reserved_silver);
    let mut deliveries = Vec::new();

    for r in regions {
        let pop = pops[&r] as f64;
        let m = data
            .state
            .market
            .as_mut()
            .and_then(|m| m.soap.as_mut())
            .and_then(|s| s.markets.get_mut(&r))
            .expect("region exists");
        let w_inc = settings.wet_soap_per_wash_kg(
            m.current_hardness_mg_l,
            settings.incumbent_active_fraction,
            REFERENCE_SOAP_KG_PER_MOL,
        )?;
        let cap_ratio: f64 = settings.bands.iter().map(|b| b.capacity_ratio).sum();
        let eval = CurveEval {
            settings: &settings,
            n0: m.baseline_washes_per_day,
            c0: settings.reference_price_per_kg * m.baseline_wash_kg,
            d0_wet: m.baseline_wet_kg_per_day,
            w_inc,
        };
        let p_clear = eval.price_per_wash(m.today_washes);
        let inc_washes_today =
            m.incumbent_utilization_previous_day * cap_ratio * m.baseline_washes_per_day;
        let inc_kg_today = inc_washes_today * w_inc;
        m.previous_incumbent_kg = inc_kg_today;

        // 1. Tallow replenishment (incumbent's 60% share subtracted first)
        let tallow_cap = settings.tallow_cap_kg_per_person_year * pop;
        let tallow_inc_kg =
            inc_kg_today * settings.incumbent_fat_kg_per_soap_kg * settings.incumbent_tallow_share;
        m.tallow_pool_kg =
            (m.tallow_pool_kg + tallow_cap / 365.0 - tallow_inc_kg).clamp(0.0, tallow_cap);

        // 2. Coconut oil replenishment at port region R2 (incumbent's 40% share subtracted first)
        let is_port = r == settings.coconut_oil_port_region;
        if is_port {
            let coco_inc_kg = inc_kg_today
                * settings.incumbent_fat_kg_per_soap_kg
                * settings.incumbent_coconut_share;
            m.coconut_oil_pool_kg = (m.coconut_oil_pool_kg
                + settings.coconut_oil_cap_kg_per_year / 365.0
                - coco_inc_kg)
                .clamp(0.0, settings.coconut_oil_cap_kg_per_year);
        }

        // 3. Standing buy orders (tallow, then R2 coconut oil)
        let mut execute_buy = |feed: Feedstock,
                               order: f64,
                               pool: &mut f64,
                               price: f64,
                               last: &mut Option<FeedBuyOutcome>| {
            if order <= 0.0 {
                *last = None;
                return;
            }
            let avail = *pool;
            let wanted = order.min(avail);
            if wanted <= 1e-12 {
                *last = Some(FeedBuyOutcome::ShortSupply {
                    ordered_kg: order,
                    bought_kg: 0.0,
                    spent_silver: 0,
                });
                return;
            }
            let cost = (wanted * price).round().max(1.0) as u64;
            if cost > available_funds {
                *last = Some(FeedBuyOutcome::InsufficientFunds { ordered_kg: order });
                return;
            }
            available_funds -= cost;
            *pool = (*pool - wanted).max(0.0);
            deliveries.push(FeedstockDelivery {
                region: r,
                feedstock: feed,
                micrograms: (wanted * 1e9).round() as u128,
                spent_silver: cost,
            });
            *last = if avail + 1e-9 < order {
                Some(FeedBuyOutcome::ShortSupply {
                    ordered_kg: order,
                    bought_kg: wanted,
                    spent_silver: cost,
                })
            } else {
                Some(FeedBuyOutcome::Bought {
                    ordered_kg: order,
                    bought_kg: wanted,
                    spent_silver: cost,
                })
            };
        };

        execute_buy(
            Feedstock::Tallow,
            m.tallow_order_kg_per_day,
            &mut m.tallow_pool_kg,
            settings.tallow_price_per_kg,
            &mut m.last_tallow_buy,
        );
        if is_port {
            execute_buy(
                Feedstock::CoconutOil,
                m.coconut_oil_order_kg_per_day,
                &mut m.coconut_oil_pool_kg,
                settings.coconut_oil_price_per_kg,
                &mut m.last_coconut_buy,
            );
        }

        // 4. Utilization adjustment and day rollover
        m.incumbent_utilization_previous_day = eval.utilization(p_clear);
        m.previous_day_washes = m.today_washes;
        m.today_washes = 0.0;
    }

    Ok(deliveries)
}

/// FAT1e: a city's soapmakers as the glycerin market reads them: the
/// incumbents' soap of the day before, the city's opening soap demand, kg a
/// day, and that demand per person and year (None without a soap market).
pub(crate) fn soapmakers(data: &SaveData, region: u32) -> Option<(f64, f64, f64)> {
    let soap = data.state.market.as_ref()?.soap.as_ref()?;
    let m = soap.markets.get(&region)?;
    Some((
        m.previous_incumbent_kg,
        m.baseline_wet_kg_per_day,
        soap.settings.kg_per_person_year,
    ))
}

/// Share of city `Na2CO3` demand attributed to soapmakers `(baseline_share, firm_incumbent_share)`.
pub(crate) fn soap_soda_terms(
    data: &SaveData,
    region: u32,
    soda_demand: f64,
) -> Option<(f64, f64)> {
    let soap = data.state.market.as_ref()?.soap.as_ref()?;
    let m = soap.markets.get(&region)?;
    if soda_demand <= 0.0 {
        return None;
    }
    let s = &soap.settings;
    let baseline_soda =
        m.baseline_wet_kg_per_day * s.soda_incumbent_share * s.soda_ash_per_incumbent_soap_kg;
    let firm_soda =
        m.previous_incumbent_kg * s.soda_incumbent_share * s.soda_ash_per_incumbent_soap_kg;
    Some((
        (baseline_soda / soda_demand).clamp(0.0, 1.0),
        (firm_soda / soda_demand).max(0.0),
    ))
}
