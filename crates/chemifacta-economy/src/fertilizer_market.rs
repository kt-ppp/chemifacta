//! ACID2d-1 (docs/design/acid2-acids-fertilizer.md, docs/process/FERTMKT1a.md):
//! City fertilizer market ("肥料") decomposed into three ECON1b Model A
//! nutrient sub-markets (N, P2O5, K2O) with daily capacity ceiling H,
//! regional soil deficiency weights and arable area derived from geology and
//! climate P/E ratio, incumbent organic/ash supplies, chemical-form efficacy,
//! and R2 phosphate-rock + urban bone-ash standing purchase pools.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    fertilizer::{
        MATERIAL_BONE_ASH, MATERIAL_PHOSPHATE_ROCK, MATERIAL_SUPERPHOSPHATE, superphosphate,
    },
    metallurgy::lot::Lot,
    provisions::{DICALCIUM, PHOSPHATE_MATERIAL},
};
use serde::{Deserialize, Serialize};

use crate::{
    EconomyError, SaveData,
    market::CityMarket,
    require,
    residual::{demand_primitive, pow_neg, root_neg},
};

const FERTILIZER_SEARCH_STEPS: u32 = 80;

pub const GEOLOGY_KEYS: [&str; 6] = [
    "evaporite",
    "alluvium",
    "carbonate_hills",
    "coal_bearing_sediments",
    "sandstone",
    "volcanic",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nutrient {
    N,
    P2o5,
    K2o,
}

impl Nutrient {
    pub const ALL: [Self; 3] = [Self::N, Self::P2o5, Self::K2o];

    pub fn code(self) -> &'static str {
        match self {
            Self::N => "n",
            Self::P2o5 => "p2o5",
            Self::K2o => "k2o",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::N => 0,
            Self::P2o5 => 1,
            Self::K2o => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FertilizerFeedstock {
    PhosphateRock,
    BoneAsh,
}

impl FertilizerFeedstock {
    pub fn code(self) -> &'static str {
        match self {
            Self::PhosphateRock => "phosphate_rock",
            Self::BoneAsh => "bone_ash",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "phosphate_rock" => Some(Self::PhosphateRock),
            "bone_ash" => Some(Self::BoneAsh),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NutrientParams {
    pub reference_price_per_kg: f64,
    pub kg_per_person_year: f64,
    pub cap_kg_per_ha_year: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncumbentParams {
    pub band_low_ratio: f64,
    pub band_high_ratio: f64,
    pub manure_d0_ratio_n: f64,
    pub manure_d0_ratio_p2o5: f64,
    pub manure_d0_ratio_k2o: f64,
    pub bone_meal_p2o5_kg_per_person_year: f64,
    pub wood_ash_p2o5_kg_per_person_year: f64,
    pub wood_ash_k2o_kg_per_person_year: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FertilizerFeedParams {
    pub phosphate_rock_port_region: u32,
    pub phosphate_rock_price_per_kg: f64,
    pub phosphate_rock_cap_kg_per_year: f64,
    pub phosphate_rock_p2o5_fraction: f64,
    pub bone_ash_price_per_kg: f64,
    pub bone_dry_kg_per_person_year: f64,
    pub bone_ash_yield_per_dry_bone: f64,
    pub incumbent_bone_meal_p2o5_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoistureParams {
    pub n_intercept: f64,
    pub n_pe_slope: f64,
    pub p2o5_intercept: f64,
    pub p2o5_pe_slope: f64,
    pub k2o_intercept: f64,
    pub k2o_pe_slope: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeologyNutrientWeights {
    pub n: f64,
    pub p2o5: f64,
    pub k2o: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoilWeightParams {
    pub max_pe_ratio: f64,
    pub min_weight: f64,
    pub max_weight: f64,
    pub moisture: MoistureParams,
    pub geology: BTreeMap<String, GeologyNutrientWeights>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArableParams {
    pub arid_pe_threshold: f64,
    pub humid_pe_threshold: f64,
    pub arid_ha_per_person: f64,
    pub temperate_ha_per_person: f64,
    pub humid_ha_per_person: f64,
    pub min_ha_per_person: f64,
    pub max_ha_per_person: f64,
    pub geology_factor: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FertilizerMarketSettings {
    pub elasticity: f64,
    pub insoluble_p2o5_efficacy: f64,
    pub n: NutrientParams,
    pub p2o5: NutrientParams,
    pub k2o: NutrientParams,
    pub incumbents: IncumbentParams,
    pub feedstock: FertilizerFeedParams,
    pub soil_weights: SoilWeightParams,
    pub arable: ArableParams,
    pub standalone_home_pe: f64,
    pub standalone_home_geology: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    schema_version: u32,
    #[allow(dead_code)]
    classification: String,
    #[allow(dead_code)]
    source: String,
    market: MarketSection,
    incumbents: IncumbentParams,
    feedstock: FertilizerFeedParams,
    soil_weights: SoilWeightParams,
    arable: ArableParams,
    standalone_home_soil: StandaloneHomeSoil,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarketSection {
    elasticity: f64,
    insoluble_p2o5_efficacy: f64,
    n: NutrientParams,
    p2o5: NutrientParams,
    k2o: NutrientParams,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StandaloneHomeSoil {
    pe_ratio: f64,
    geology: BTreeMap<String, f64>,
}

impl FertilizerMarketSettings {
    pub fn bundled() -> Result<Self, EconomyError> {
        let file: SettingsFile =
            toml::from_str(include_str!("../../../data/economy/fertilizer-market.toml"))
                .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        require(
            file.schema_version == 1,
            "fertilizer market settings schema",
        )?;
        let settings = Self {
            elasticity: file.market.elasticity,
            insoluble_p2o5_efficacy: file.market.insoluble_p2o5_efficacy,
            n: file.market.n,
            p2o5: file.market.p2o5,
            k2o: file.market.k2o,
            incumbents: file.incumbents,
            feedstock: file.feedstock,
            soil_weights: file.soil_weights,
            arable: file.arable,
            standalone_home_pe: file.standalone_home_soil.pe_ratio,
            standalone_home_geology: file.standalone_home_soil.geology,
        };
        settings.validate()?;
        Ok(settings)
    }

    pub fn nutrient(&self, nutrient: Nutrient) -> &NutrientParams {
        match nutrient {
            Nutrient::N => &self.n,
            Nutrient::P2o5 => &self.p2o5,
            Nutrient::K2o => &self.k2o,
        }
    }

    pub fn validate(&self) -> Result<(), EconomyError> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        let nonneg = |v: f64| v.is_finite() && v >= 0.0;
        for np in [&self.n, &self.p2o5, &self.k2o] {
            require(
                pos(np.reference_price_per_kg)
                    && pos(np.kg_per_person_year)
                    && pos(np.cap_kg_per_ha_year),
                "invalid fertilizer nutrient parameters",
            )?;
        }
        require(
            self.elasticity.is_finite()
                && (0.05..=5.0).contains(&self.elasticity)
                && self.insoluble_p2o5_efficacy.is_finite()
                && (0.0..=1.0).contains(&self.insoluble_p2o5_efficacy),
            "invalid fertilizer elasticity or efficacy",
        )?;
        let inc = &self.incumbents;
        require(
            inc.band_low_ratio.is_finite()
                && inc.band_high_ratio.is_finite()
                && 0.01 <= inc.band_low_ratio
                && inc.band_low_ratio + 0.01 <= inc.band_high_ratio
                && inc.band_high_ratio <= 100.0
                && nonneg(inc.manure_d0_ratio_n)
                && nonneg(inc.manure_d0_ratio_p2o5)
                && nonneg(inc.manure_d0_ratio_k2o)
                && nonneg(inc.bone_meal_p2o5_kg_per_person_year)
                && nonneg(inc.wood_ash_p2o5_kg_per_person_year)
                && nonneg(inc.wood_ash_k2o_kg_per_person_year),
            "invalid fertilizer incumbent parameters",
        )?;
        let fd = &self.feedstock;
        require(
            fd.phosphate_rock_port_region >= 1
                && pos(fd.phosphate_rock_price_per_kg)
                && pos(fd.phosphate_rock_cap_kg_per_year)
                && fd.phosphate_rock_p2o5_fraction.is_finite()
                && (0.01..=1.0).contains(&fd.phosphate_rock_p2o5_fraction)
                && pos(fd.bone_ash_price_per_kg)
                && pos(fd.bone_dry_kg_per_person_year)
                && fd.bone_ash_yield_per_dry_bone.is_finite()
                && (0.01..=1.0).contains(&fd.bone_ash_yield_per_dry_bone)
                && fd.incumbent_bone_meal_p2o5_fraction.is_finite()
                && (0.01..=1.0).contains(&fd.incumbent_bone_meal_p2o5_fraction),
            "invalid fertilizer feedstock parameters",
        )?;
        let sw = &self.soil_weights;
        require(
            pos(sw.max_pe_ratio)
                && pos(sw.min_weight)
                && pos(sw.max_weight)
                && sw.min_weight <= sw.max_weight
                && [
                    sw.moisture.n_intercept,
                    sw.moisture.n_pe_slope,
                    sw.moisture.p2o5_intercept,
                    sw.moisture.p2o5_pe_slope,
                    sw.moisture.k2o_intercept,
                    sw.moisture.k2o_pe_slope,
                ]
                .into_iter()
                .all(f64::is_finite),
            "invalid soil weight bounds",
        )?;
        for key in GEOLOGY_KEYS {
            let g = sw
                .geology
                .get(key)
                .ok_or_else(|| EconomyError::Invalid(format!("missing soil geology {key}")))?;
            require(
                pos(g.n) && pos(g.p2o5) && pos(g.k2o),
                "invalid geology weight",
            )?;
            let af =
                self.arable.geology_factor.get(key).ok_or_else(|| {
                    EconomyError::Invalid(format!("missing arable geology {key}"))
                })?;
            require(pos(*af), "invalid arable geology factor")?;
        }
        let ar = &self.arable;
        require(
            pos(ar.arid_pe_threshold)
                && pos(ar.humid_pe_threshold)
                && ar.arid_pe_threshold < ar.humid_pe_threshold
                && pos(ar.arid_ha_per_person)
                && pos(ar.temperate_ha_per_person)
                && pos(ar.humid_ha_per_person)
                && pos(ar.min_ha_per_person)
                && pos(ar.max_ha_per_person)
                && ar.min_ha_per_person <= ar.max_ha_per_person,
            "invalid arable parameters",
        )?;
        let _ = self.soil_profile(&self.standalone_home_geology, self.standalone_home_pe)?;
        Ok(())
    }

    pub fn soil_profile(
        &self,
        geology_shares: &BTreeMap<String, f64>,
        pe_ratio: f64,
    ) -> Result<RegionSoilProfile, EconomyError> {
        require(
            pe_ratio.is_finite() && pe_ratio >= 0.0,
            "invalid P/E ratio for soil profile",
        )?;
        require(!geology_shares.is_empty(), "empty geology shares")?;
        let mut total = 0.0;
        for (k, &v) in geology_shares {
            require(
                GEOLOGY_KEYS.contains(&k.as_str()) && v.is_finite() && v >= 0.0,
                "invalid geology share",
            )?;
            total += v;
        }
        require(total > 0.0, "geology share total must be positive")?;

        let sw = &self.soil_weights;
        let pe = pe_ratio.min(sw.max_pe_ratio);
        let m_n = sw.moisture.n_intercept + sw.moisture.n_pe_slope * pe;
        let m_p = sw.moisture.p2o5_intercept + sw.moisture.p2o5_pe_slope * pe;
        let m_k = sw.moisture.k2o_intercept + sw.moisture.k2o_pe_slope * pe;

        let mut gn = 0.0;
        let mut gp = 0.0;
        let mut gk = 0.0;
        let mut arable_geo = 0.0;
        for (k, &v) in geology_shares {
            let share = v / total;
            let row = &sw.geology[k];
            gn += share * row.n;
            gp += share * row.p2o5;
            gk += share * row.k2o;
            arable_geo += share * self.arable.geology_factor[k];
        }
        let weights = [
            (gn * m_n).clamp(sw.min_weight, sw.max_weight),
            (gp * m_p).clamp(sw.min_weight, sw.max_weight),
            (gk * m_k).clamp(sw.min_weight, sw.max_weight),
        ];
        let base_ha = if pe_ratio < self.arable.arid_pe_threshold {
            self.arable.arid_ha_per_person
        } else if pe_ratio < self.arable.humid_pe_threshold {
            self.arable.temperate_ha_per_person
        } else {
            self.arable.humid_ha_per_person
        };
        let arable_ha_per_person = (base_ha * arable_geo)
            .clamp(self.arable.min_ha_per_person, self.arable.max_ha_per_person);
        Ok(RegionSoilProfile {
            weights,
            arable_ha_per_person,
        })
    }

    pub fn standalone_home_soil(&self) -> Result<RegionSoilProfile, EconomyError> {
        self.soil_profile(&self.standalone_home_geology, self.standalone_home_pe)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionSoilProfile {
    pub weights: [f64; 3],
    pub arable_ha_per_person: f64,
}

impl RegionSoilProfile {
    pub fn validate(&self) -> Result<(), EconomyError> {
        require(
            self.weights.iter().all(|w| w.is_finite() && *w > 0.0)
                && self.arable_ha_per_person.is_finite()
                && self.arable_ha_per_person > 0.0,
            "invalid region soil profile",
        )
    }

    pub fn weight(&self, nutrient: Nutrient) -> f64 {
        self.weights[nutrient.index()]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NutrientDay {
    pub today_effective_kg: f64,
    pub previous_day_effective_kg: f64,
    pub incumbent_utilization_previous_day: f64,
    pub consumed_effective_kg: f64,
}

impl Default for NutrientDay {
    fn default() -> Self {
        Self {
            today_effective_kg: 0.0,
            previous_day_effective_kg: 0.0,
            incumbent_utilization_previous_day: 0.5,
            consumed_effective_kg: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FertilizerBuyOutcome {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FertilizerFeedDelivery {
    pub region: u32,
    pub feedstock: FertilizerFeedstock,
    pub micrograms: u128,
    pub spent_silver: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegionFertilizerMarket {
    pub soil: RegionSoilProfile,
    pub nutrients: [NutrientDay; 3],
    pub phosphate_rock_pool_kg: f64,
    pub bone_ash_pool_kg: f64,
    pub phosphate_rock_order_kg_per_day: f64,
    pub bone_ash_order_kg_per_day: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_rock_buy: Option<FertilizerBuyOutcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_bone_ash_buy: Option<FertilizerBuyOutcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FertilizerMarkets {
    pub adopted_day: u64,
    pub settings: FertilizerMarketSettings,
    pub markets: BTreeMap<u32, RegionFertilizerMarket>,
}

struct NutrientCurve {
    p0: f64,
    d0_day: f64,
    h_day: f64,
    eps: f64,
    band_low: f64,
    band_high: f64,
    incumbent_cap_day: f64,
}

impl NutrientCurve {
    fn new(
        settings: &FertilizerMarketSettings,
        nutrient: Nutrient,
        population: u64,
        days_per_year: u64,
        soil: &RegionSoilProfile,
    ) -> Self {
        let np = settings.nutrient(nutrient);
        let inc = &settings.incumbents;
        let pop = population as f64;
        let dpy = days_per_year.max(1) as f64;
        let w = soil.weight(nutrient);
        let arable_ha = soil.arable_ha_per_person * pop;
        let d0_day = np.kg_per_person_year * pop * w / dpy;
        let h_day = arable_ha * np.cap_kg_per_ha_year * (0.5 + 0.5 * w) / dpy;
        let incumbent_cap_day = match nutrient {
            Nutrient::N => inc.manure_d0_ratio_n * d0_day,
            Nutrient::P2o5 => {
                inc.manure_d0_ratio_p2o5 * d0_day
                    + (inc.bone_meal_p2o5_kg_per_person_year + inc.wood_ash_p2o5_kg_per_person_year)
                        * pop
                        / dpy
            }
            Nutrient::K2o => {
                inc.manure_d0_ratio_k2o * d0_day + inc.wood_ash_k2o_kg_per_person_year * pop / dpy
            }
        };
        Self {
            p0: np.reference_price_per_kg,
            d0_day,
            h_day,
            eps: settings.elasticity,
            band_low: inc.band_low_ratio,
            band_high: inc.band_high_ratio,
            incumbent_cap_day,
        }
    }

    fn p_cap(&self) -> f64 {
        if self.d0_day <= 0.0 || self.h_day <= 0.0 {
            return 0.0;
        }
        self.p0 * root_neg(self.h_day / self.d0_day, self.eps)
    }

    fn demand(&self, p: f64) -> f64 {
        if self.h_day <= 0.0 || self.d0_day <= 0.0 {
            return 0.0;
        }
        if p <= self.p_cap() {
            self.h_day
        } else {
            self.d0_day * pow_neg(p / self.p0, self.eps)
        }
    }

    fn utilization(&self, p: f64) -> f64 {
        if self.incumbent_cap_day <= 0.0 {
            return 0.0;
        }
        let x = p / self.p0;
        ((x - self.band_low) / (self.band_high - self.band_low)).clamp(0.0, 1.0)
    }

    fn incumbent_supply(&self, p: f64) -> f64 {
        self.incumbent_cap_day * self.utilization(p)
    }

    fn residual(&self, p: f64) -> f64 {
        self.demand(p) - self.incumbent_supply(p)
    }

    fn price(&self, q: f64) -> f64 {
        if self.h_day <= 0.0 || self.d0_day <= 0.0 || q >= self.h_day {
            return 0.0;
        }
        let mut hi = if self.incumbent_cap_day > 0.0 {
            let ratio = (self.incumbent_cap_day / self.d0_day).max(1e-12);
            (self.p0 * root_neg(ratio, self.eps))
                .max(self.band_high * self.p0)
                .max(self.p_cap())
                * 2.0
        } else {
            self.p0 * 100.0
        };
        for _ in 0..48 {
            if self.residual(hi) <= q.max(0.0) {
                break;
            }
            hi *= 2.0;
        }
        let target = q.max(0.0);
        let mut lo = 0.0;
        for _ in 0..FERTILIZER_SEARCH_STEPS {
            let mid = 0.5 * (lo + hi);
            if self.residual(mid) > target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    }

    fn primitive(&self, p: f64) -> f64 {
        if self.h_day <= 0.0 || self.d0_day <= 0.0 || p <= 0.0 {
            return 0.0;
        }
        let p_cap = self.p_cap();
        let d_int = if p <= p_cap {
            self.h_day * p
        } else {
            self.h_day * p_cap
                + self.d0_day
                    * self.p0
                    * (demand_primitive(p / self.p0, self.eps)
                        - demand_primitive(p_cap / self.p0, self.eps))
        };
        let s_int = if self.incumbent_cap_day <= 0.0 {
            0.0
        } else {
            let width = self.band_high - self.band_low;
            let g = (p / self.p0 - self.band_low) / width;
            let band = if g <= 0.0 {
                0.0
            } else if g < 1.0 {
                0.5 * g * g
            } else {
                g - 0.5
            };
            self.incumbent_cap_day * self.p0 * width * band
        };
        d_int - s_int
    }

    fn revenue(&self, q: f64, g0: f64) -> f64 {
        let q_eff = q.clamp(0.0, self.h_day);
        if q_eff <= 0.0 {
            return 0.0;
        }
        let p = self.price(q_eff);
        (q_eff * p + (g0 - self.primitive(p))).max(0.0)
    }

    fn lot_silver(&self, before: f64, added: f64) -> Result<f64, EconomyError> {
        require(
            before.is_finite() && before >= 0.0 && added.is_finite() && added >= 0.0,
            "invalid fertilizer nutrient quantity",
        )?;
        if added <= 0.0 {
            return Ok(0.0);
        }
        let p_zero = self.price(0.0);
        let g0 = self.primitive(p_zero);
        Ok((self.revenue(before + added, g0) - self.revenue(before, g0)).max(0.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LotNutrientAssay {
    pub total_mass_kg: f64,
    pub effective_n_kg: f64,
    pub effective_p2o5_kg: f64,
    pub effective_k2o_kg: f64,
    pub water_soluble_p2o5_fraction: f64,
    pub citrate_soluble_p2o5_fraction: f64,
    pub available_p2o5_fraction: f64,
    pub insoluble_p2o5_fraction: f64,
    pub reverted_p2o5_fraction: f64,
    pub total_p2o5_fraction: f64,
}

/// Evaluate chemically available + slow-release nutrient mass (kg) of a lot
/// using `ACID2b::breakdown` and `FertilizerMarketSettings::insoluble_p2o5_efficacy`.
pub fn lot_nutrients(
    lot: &Lot,
    settings: &FertilizerMarketSettings,
    elements: &ElementTable,
) -> Result<LotNutrientAssay, EconomyError> {
    let total_mass_kg = lot
        .mass_kg(elements)
        .map_err(|e| EconomyError::Invalid(e.to_string()))?;
    require(total_mass_kg > 0.0, "empty fertilizer lot")?;

    let mut effective_n_kg = 0.0;
    let mut effective_p2o5_kg = 0.0;
    let mut effective_k2o_kg = 0.0;
    let mut water_sol = 0.0;
    let mut citrate_sol = 0.0;
    let mut available_p = 0.0;
    let mut insoluble_p = 0.0;
    let mut reverted_p = 0.0;
    let mut total_p = 0.0;

    if matches!(
        lot.material.as_str(),
        MATERIAL_SUPERPHOSPHATE | MATERIAL_PHOSPHATE_ROCK | MATERIAL_BONE_ASH
    ) {
        let bd = superphosphate::breakdown(lot, elements)
            .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        water_sol = bd.water_soluble_p2o5_fraction;
        citrate_sol = bd.citrate_soluble_p2o5_fraction;
        available_p = bd.available_p2o5_fraction;
        insoluble_p = bd.insoluble_p2o5_fraction;
        reverted_p = bd.reverted_p2o5_kg / total_mass_kg;
        total_p = bd.total_p2o5_fraction;
        effective_p2o5_kg =
            bd.available_p2o5_kg + bd.insoluble_p2o5_kg * settings.insoluble_p2o5_efficacy;
    }

    // FIX7: the glue works' precipitated phosphate. Its dicalcium phosphate
    // counts as the citrate-soluble phosphate of a superphosphate does (fully
    // available) [simplification: the dry, anhydrous salt, without the water
    // and the dirt of a works' precipitate].
    if lot.material == PHOSPHATE_MATERIAL {
        let p2o5_molar = chemifacta_core::formula::Formula::parse("P2O5", elements)
            .map_err(|e| EconomyError::Invalid(e.to_string()))?
            .molar_mass(elements)
            .map_err(|e| EconomyError::Invalid(e.to_string()))?
            .0;
        let mol: f64 =
            lot.components
                .iter()
                .map(|c| match c {
                    chemifacta_core::metallurgy::lot::Component::Chemical {
                        record, mol, ..
                    } if record == DICALCIUM.record => *mol,
                    _ => 0.0,
                })
                .sum();
        effective_p2o5_kg = 0.5 * mol * p2o5_molar;
        total_p = effective_p2o5_kg / total_mass_kg;
        citrate_sol = total_p;
        available_p = total_p;
    }

    let k2o_molar = chemifacta_core::formula::Formula::parse("K2O", elements)
        .map_err(|e| EconomyError::Invalid(e.to_string()))?
        .molar_mass(elements)
        .map_err(|e| EconomyError::Invalid(e.to_string()))?
        .0;
    let n_molar = chemifacta_core::formula::Formula::parse("N", elements)
        .map_err(|e| EconomyError::Invalid(e.to_string()))?
        .molar_mass(elements)
        .map_err(|e| EconomyError::Invalid(e.to_string()))?
        .0;

    for comp in &lot.components {
        if let chemifacta_core::metallurgy::lot::Component::Chemical { formula, mol, .. } = comp {
            if *mol <= 0.0 {
                continue;
            }
            let parsed = chemifacta_core::formula::Formula::parse(formula, elements)
                .map_err(|e| EconomyError::Invalid(e.to_string()))?;
            if let Some(n_coeff) = parsed.composition().get("N").copied()
                && matches!(
                    formula.as_str(),
                    "NH3" | "NH4+" | "NO3-" | "NaNO3" | "KNO3" | "(NH4)2SO4" | "NH4Cl"
                )
            {
                effective_n_kg += (*mol) * f64::from(n_coeff) * n_molar;
            }
            if let Some(k_coeff) = parsed.composition().get("K").copied()
                && matches!(
                    formula.as_str(),
                    "K+" | "KCl" | "K2SO4" | "KNO3" | "K2CO3" | "K2O"
                )
            {
                effective_k2o_kg += (*mol) * (f64::from(k_coeff) * 0.5) * k2o_molar;
            }
        }
    }

    Ok(LotNutrientAssay {
        total_mass_kg,
        effective_n_kg,
        effective_p2o5_kg,
        effective_k2o_kg,
        water_soluble_p2o5_fraction: water_sol,
        citrate_soluble_p2o5_fraction: citrate_sol,
        available_p2o5_fraction: available_p,
        insoluble_p2o5_fraction: insoluble_p,
        reverted_p2o5_fraction: reverted_p,
        total_p2o5_fraction: total_p,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct NutrientMarketView {
    pub nutrient: Nutrient,
    pub reference_price_per_kg: f64,
    pub marginal_price_per_kg: f64,
    pub demand_kg_per_day: f64,
    pub daily_cap_kg: f64,
    pub supplied_today_kg: f64,
    pub supplied_previous_day_kg: f64,
    pub incumbent_supply_previous_day_kg: f64,
    pub incumbent_utilization_previous_day: f64,
    pub incumbent_capacity_kg: f64,
    pub consumed_kg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FertilizerMarketView {
    pub region: u32,
    pub started: bool,
    pub population: u64,
    pub soil_weights: [f64; 3],
    pub arable_ha_per_person: f64,
    pub arable_ha: f64,
    pub nutrients: [NutrientMarketView; 3],
    pub phosphate_rock_port: bool,
    pub phosphate_rock_price_per_kg: f64,
    pub phosphate_rock_annual_cap_kg: f64,
    pub phosphate_rock_available_kg: f64,
    pub phosphate_rock_order_kg_per_day: f64,
    pub last_rock_buy: Option<FertilizerBuyOutcome>,
    pub bone_ash_price_per_kg: f64,
    pub bone_ash_annual_cap_kg: f64,
    pub bone_ash_available_kg: f64,
    pub bone_ash_order_kg_per_day: f64,
    pub last_bone_ash_buy: Option<FertilizerBuyOutcome>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FertilizerQuote {
    pub region: u32,
    pub total_mass_kg: f64,
    pub effective_n_kg: f64,
    pub effective_p2o5_kg: f64,
    pub effective_k2o_kg: f64,
    pub n_silver: f64,
    pub p2o5_silver: f64,
    pub k2o_silver: f64,
    pub raw_silver: f64,
    pub silver: u64,
    pub effective_price_per_kg: f64,
}

pub(crate) fn adopted(data: &SaveData) -> bool {
    data.state
        .market
        .as_ref()
        .is_some_and(|m| m.fertilizer.is_some())
}

pub(crate) fn has_active_orders(data: &SaveData) -> bool {
    data.state
        .market
        .as_ref()
        .and_then(|m| m.fertilizer.as_ref())
        .is_some_and(|f| {
            f.markets.values().any(|r| {
                r.phosphate_rock_order_kg_per_day > 0.0 || r.bone_ash_order_kg_per_day > 0.0
            })
        })
}

pub(crate) fn days_per_year(data: &SaveData) -> u64 {
    data.config.market.as_ref().map_or(365, |m| m.days_per_year)
}

pub(crate) fn new_home(
    population: u64,
    settings: &FertilizerMarketSettings,
) -> Result<FertilizerMarkets, EconomyError> {
    let soil = settings.standalone_home_soil()?;
    let mut markets = BTreeMap::new();
    markets.insert(1, open_region(1, population, settings, soil)?);
    Ok(FertilizerMarkets {
        adopted_day: 1,
        settings: settings.clone(),
        markets,
    })
}

pub(crate) fn open_region(
    region: u32,
    population: u64,
    settings: &FertilizerMarketSettings,
    soil: RegionSoilProfile,
) -> Result<RegionFertilizerMarket, EconomyError> {
    soil.validate()?;
    let _ = region;
    let mut nutrients: [NutrientDay; 3] = Default::default();
    for nut in Nutrient::ALL {
        let curve = NutrientCurve::new(settings, nut, population.max(1), 365, &soil);
        nutrients[nut.index()].incumbent_utilization_previous_day =
            curve.utilization(curve.price(0.0));
    }
    Ok(RegionFertilizerMarket {
        soil,
        nutrients,
        phosphate_rock_pool_kg: 0.0,
        bone_ash_pool_kg: 0.0,
        phosphate_rock_order_kg_per_day: 0.0,
        bone_ash_order_kg_per_day: 0.0,
        last_rock_buy: None,
        last_bone_ash_buy: None,
    })
}

pub(crate) fn on_open_city(
    data: &mut SaveData,
    region: u32,
    city: &CityMarket,
    soil: Option<RegionSoilProfile>,
) -> Result<(), EconomyError> {
    let Some(fert) = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.fertilizer.as_mut())
    else {
        return Ok(());
    };
    let profile = match soil {
        Some(s) => s,
        None => fert.settings.standalone_home_soil()?,
    };
    let entry = open_region(region, city.settings.population, &fert.settings, profile)?;
    fert.markets.insert(region, entry);
    Ok(())
}

fn region_population(data: &SaveData, region: u32) -> Result<u64, EconomyError> {
    if region == 1 {
        Ok(data
            .state
            .market
            .as_ref()
            .ok_or_else(|| EconomyError::Invalid("missing home market".into()))?
            .population)
    } else {
        Ok(data
            .state
            .cities
            .get(&region)
            .ok_or_else(|| EconomyError::Invalid(format!("unknown city market {region}")))?
            .settings
            .population)
    }
}

pub(crate) fn ensure_markets(
    data: &mut SaveData,
    soil_by_region: BTreeMap<u32, RegionSoilProfile>,
) -> Result<bool, EconomyError> {
    if data.state.market.is_none() {
        return Ok(false);
    }
    let d_settings = FertilizerMarketSettings::bundled()?;
    let existing = adopted(data);
    let regions: Vec<u32> = std::iter::once(1)
        .chain(data.state.cities.keys().copied())
        .collect();
    if !existing {
        let mut markets = BTreeMap::new();
        for r in regions {
            let pop = region_population(data, r)?;
            let soil = match soil_by_region.get(&r) {
                Some(s) => s.clone(),
                None => d_settings.standalone_home_soil()?,
            };
            markets.insert(r, open_region(r, pop, &d_settings, soil)?);
        }
        let day = data.state.day;
        data.state.market.as_mut().expect("checked").fertilizer = Some(FertilizerMarkets {
            adopted_day: day,
            settings: d_settings,
            markets,
        });
        return Ok(true);
    }
    let mut pops = BTreeMap::new();
    for &r in &regions {
        pops.insert(r, region_population(data, r)?);
    }
    let fert = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.fertilizer.as_mut())
        .expect("adopted");
    let mut changed = false;
    for r in regions {
        if let Some(new_soil) = soil_by_region.get(&r)
            && !fert.markets.contains_key(&r)
        {
            new_soil.validate()?;
            let settings = fert.settings.clone();
            let entry = open_region(r, pops[&r], &settings, new_soil.clone())?;
            fert.markets.insert(r, entry);
            changed = true;
        }
    }
    Ok(changed)
}

pub(crate) fn validate(data: &SaveData) -> Result<(), EconomyError> {
    let Some(fert) = data
        .state
        .market
        .as_ref()
        .and_then(|m| m.fertilizer.as_ref())
    else {
        return Ok(());
    };
    fert.settings.validate()?;
    for (&r, m) in &fert.markets {
        require(
            r == 1 || data.state.cities.contains_key(&r),
            "unknown fertilizer market region",
        )?;
        m.soil.validate()?;
        for n in &m.nutrients {
            require(
                n.today_effective_kg.is_finite()
                    && n.today_effective_kg >= 0.0
                    && n.previous_day_effective_kg.is_finite()
                    && n.previous_day_effective_kg >= 0.0
                    && n.incumbent_utilization_previous_day.is_finite()
                    && (0.0..=1.0).contains(&n.incumbent_utilization_previous_day)
                    && n.consumed_effective_kg.is_finite()
                    && n.consumed_effective_kg >= 0.0,
                "invalid fertilizer nutrient day",
            )?;
        }
        require(
            m.phosphate_rock_pool_kg.is_finite()
                && m.phosphate_rock_pool_kg >= 0.0
                && m.bone_ash_pool_kg.is_finite()
                && m.bone_ash_pool_kg >= 0.0
                && m.phosphate_rock_order_kg_per_day.is_finite()
                && m.phosphate_rock_order_kg_per_day >= 0.0
                && m.bone_ash_order_kg_per_day.is_finite()
                && m.bone_ash_order_kg_per_day >= 0.0,
            "invalid fertilizer feedstock state",
        )?;
    }
    Ok(())
}

pub fn view(data: &SaveData, region: u32) -> Result<Option<FertilizerMarketView>, EconomyError> {
    if data.state.market.is_none() || (region != 1 && !data.state.cities.contains_key(&region)) {
        return Ok(None);
    }
    let pop = region_population(data, region)?;
    let dpy = days_per_year(data);
    let Some(fert) = data
        .state
        .market
        .as_ref()
        .and_then(|m| m.fertilizer.as_ref())
    else {
        return Ok(None);
    };
    let Some(m) = fert.markets.get(&region) else {
        return Ok(None);
    };
    let s = &fert.settings;
    let is_port = region == s.feedstock.phosphate_rock_port_region;
    let bone_ash_cap = pop as f64
        * s.feedstock.bone_dry_kg_per_person_year
        * s.feedstock.bone_ash_yield_per_dry_bone;
    let nutrients = [Nutrient::N, Nutrient::P2o5, Nutrient::K2o].map(|nut| {
        let curve = NutrientCurve::new(s, nut, pop, dpy, &m.soil);
        let day = &m.nutrients[nut.index()];
        NutrientMarketView {
            nutrient: nut,
            reference_price_per_kg: curve.p0,
            marginal_price_per_kg: curve.price(day.today_effective_kg),
            demand_kg_per_day: curve.d0_day,
            daily_cap_kg: curve.h_day,
            supplied_today_kg: day.today_effective_kg,
            supplied_previous_day_kg: day.previous_day_effective_kg,
            incumbent_supply_previous_day_kg: day.incumbent_utilization_previous_day
                * curve.incumbent_cap_day,
            incumbent_utilization_previous_day: day.incumbent_utilization_previous_day,
            incumbent_capacity_kg: curve.incumbent_cap_day,
            consumed_kg: day.consumed_effective_kg,
        }
    });
    let arable_ha = m.soil.arable_ha_per_person * pop as f64;
    Ok(Some(FertilizerMarketView {
        region,
        started: true,
        population: pop,
        soil_weights: m.soil.weights,
        arable_ha_per_person: m.soil.arable_ha_per_person,
        arable_ha,
        nutrients,
        phosphate_rock_port: is_port,
        phosphate_rock_price_per_kg: s.feedstock.phosphate_rock_price_per_kg,
        phosphate_rock_annual_cap_kg: if is_port {
            s.feedstock.phosphate_rock_cap_kg_per_year
        } else {
            0.0
        },
        phosphate_rock_available_kg: if is_port {
            m.phosphate_rock_pool_kg
        } else {
            0.0
        },
        phosphate_rock_order_kg_per_day: if is_port {
            m.phosphate_rock_order_kg_per_day
        } else {
            0.0
        },
        last_rock_buy: if is_port {
            m.last_rock_buy.clone()
        } else {
            None
        },
        bone_ash_price_per_kg: s.feedstock.bone_ash_price_per_kg,
        bone_ash_annual_cap_kg: bone_ash_cap,
        bone_ash_available_kg: m.bone_ash_pool_kg,
        bone_ash_order_kg_per_day: m.bone_ash_order_kg_per_day,
        last_bone_ash_buy: m.last_bone_ash_buy.clone(),
    }))
}

pub fn quote(
    data: &SaveData,
    region: u32,
    total_mass_kg: f64,
    effective_n_kg: f64,
    effective_p2o5_kg: f64,
    effective_k2o_kg: f64,
) -> Result<FertilizerQuote, EconomyError> {
    require(
        total_mass_kg.is_finite()
            && total_mass_kg > 0.0
            && effective_n_kg.is_finite()
            && effective_n_kg >= 0.0
            && effective_p2o5_kg.is_finite()
            && effective_p2o5_kg >= 0.0
            && effective_k2o_kg.is_finite()
            && effective_k2o_kg >= 0.0,
        "invalid fertilizer sale quantities",
    )?;
    require(
        effective_n_kg + effective_p2o5_kg + effective_k2o_kg > 0.0,
        "fertilizer lot contains no active plant nutrients",
    )?;
    let pop = region_population(data, region)?;
    let dpy = days_per_year(data);
    let fert = data
        .state
        .market
        .as_ref()
        .and_then(|m| m.fertilizer.as_ref())
        .ok_or_else(|| EconomyError::Invalid("fertilizer market not started".into()))?;
    let m = fert.markets.get(&region).ok_or_else(|| {
        EconomyError::Invalid(format!("no fertilizer market for region {region}"))
    })?;

    let s = &fert.settings;
    let c_n = NutrientCurve::new(s, Nutrient::N, pop, dpy, &m.soil);
    let c_p = NutrientCurve::new(s, Nutrient::P2o5, pop, dpy, &m.soil);
    let c_k = NutrientCurve::new(s, Nutrient::K2o, pop, dpy, &m.soil);

    let n_silver = c_n.lot_silver(m.nutrients[0].today_effective_kg, effective_n_kg)?;
    let p2o5_silver = c_p.lot_silver(m.nutrients[1].today_effective_kg, effective_p2o5_kg)?;
    let k2o_silver = c_k.lot_silver(m.nutrients[2].today_effective_kg, effective_k2o_kg)?;

    let raw_silver = n_silver + p2o5_silver + k2o_silver;
    let silver = raw_silver.round() as u64;
    Ok(FertilizerQuote {
        region,
        total_mass_kg,
        effective_n_kg,
        effective_p2o5_kg,
        effective_k2o_kg,
        n_silver,
        p2o5_silver,
        k2o_silver,
        raw_silver,
        silver,
        effective_price_per_kg: raw_silver / total_mass_kg,
    })
}

pub(crate) fn sell(
    data: &mut SaveData,
    region: u32,
    total_mass_kg: f64,
    effective_n_kg: f64,
    effective_p2o5_kg: f64,
    effective_k2o_kg: f64,
) -> Result<FertilizerQuote, EconomyError> {
    let q = quote(
        data,
        region,
        total_mass_kg,
        effective_n_kg,
        effective_p2o5_kg,
        effective_k2o_kg,
    )?;
    let pop = region_population(data, region)?;
    let dpy = days_per_year(data);
    let fert = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.fertilizer.as_mut())
        .expect("checked in quote");
    let s = &fert.settings;
    let m = fert.markets.get_mut(&region).expect("checked in quote");
    let effs = [effective_n_kg, effective_p2o5_kg, effective_k2o_kg];
    for nut in Nutrient::ALL {
        let curve = NutrientCurve::new(s, nut, pop, dpy, &m.soil);
        let day = &mut m.nutrients[nut.index()];
        let before = day.today_effective_kg;
        day.today_effective_kg = before + effs[nut.index()];
        day.consumed_effective_kg +=
            (day.today_effective_kg.min(curve.h_day) - before.min(curve.h_day)).max(0.0);
    }
    Ok(q)
}

pub(crate) fn set_feed_order(
    data: &mut SaveData,
    region: u32,
    feedstock: FertilizerFeedstock,
    kg_per_day: f64,
) -> Result<(), EconomyError> {
    require(
        kg_per_day.is_finite() && (0.0..=1e9).contains(&kg_per_day),
        "invalid fertilizer feedstock order rate",
    )?;
    let fert = data
        .state
        .market
        .as_mut()
        .and_then(|m| m.fertilizer.as_mut())
        .ok_or_else(|| EconomyError::Invalid("fertilizer market not started".into()))?;
    if feedstock == FertilizerFeedstock::PhosphateRock {
        require(
            region == fert.settings.feedstock.phosphate_rock_port_region,
            "phosphate rock is imported at port region 2 only",
        )?;
    }
    let m = fert.markets.get_mut(&region).ok_or_else(|| {
        EconomyError::Invalid(format!("no fertilizer market for region {region}"))
    })?;
    match feedstock {
        FertilizerFeedstock::PhosphateRock => m.phosphate_rock_order_kg_per_day = kg_per_day,
        FertilizerFeedstock::BoneAsh => m.bone_ash_order_kg_per_day = kg_per_day,
    }
    Ok(())
}

pub(crate) fn advance_day(
    data: &mut SaveData,
    reserved_silver: u64,
) -> Result<Vec<FertilizerFeedDelivery>, EconomyError> {
    let regions: Vec<u32> = data
        .state
        .market
        .as_ref()
        .and_then(|m| m.fertilizer.as_ref())
        .map(|f| f.markets.keys().copied().collect())
        .unwrap_or_default();
    if regions.is_empty() {
        return Ok(Vec::new());
    }
    let dpy = days_per_year(data);
    let settings = data
        .state
        .market
        .as_ref()
        .and_then(|m| m.fertilizer.as_ref())
        .expect("nonempty")
        .settings
        .clone();
    let mut pops = BTreeMap::new();
    for &r in &regions {
        pops.insert(r, region_population(data, r)?);
    }

    let mut available_funds = data.state.funds.saturating_sub(reserved_silver);
    let mut deliveries = Vec::new();

    for r in regions {
        let pop = pops[&r];
        let pop_f = pop as f64;
        let m = data
            .state
            .market
            .as_mut()
            .and_then(|m| m.fertilizer.as_mut())
            .and_then(|f| f.markets.get_mut(&r))
            .expect("region exists");

        let p_curve = NutrientCurve::new(&settings, Nutrient::P2o5, pop, dpy, &m.soil);
        let p_clear = p_curve.price(m.nutrients[Nutrient::P2o5.index()].today_effective_kg);
        let p_util = p_curve.utilization(p_clear);

        // 1. Phosphate rock replenishment at port region R2 (1,000 t/yr cap [provisional]).
        let is_port = r == settings.feedstock.phosphate_rock_port_region;
        if is_port {
            let cap = settings.feedstock.phosphate_rock_cap_kg_per_year;
            m.phosphate_rock_pool_kg =
                (m.phosphate_rock_pool_kg + cap / dpy as f64).clamp(0.0, cap);
        }

        // 2. Urban bone ash replenishment: (4.0 kg dry bone/person/yr - incumbent bone meal) * 0.6.
        let bone_meal_dry_daily =
            p_util * settings.feedstock.bone_dry_kg_per_person_year * pop_f / dpy as f64;
        let raw_bone_daily = settings.feedstock.bone_dry_kg_per_person_year * pop_f / dpy as f64;
        let bone_ash_added = (raw_bone_daily - bone_meal_dry_daily).max(0.0)
            * settings.feedstock.bone_ash_yield_per_dry_bone;
        let bone_ash_cap = pop_f
            * settings.feedstock.bone_dry_kg_per_person_year
            * settings.feedstock.bone_ash_yield_per_dry_bone;
        m.bone_ash_pool_kg = (m.bone_ash_pool_kg + bone_ash_added).clamp(0.0, bone_ash_cap);

        // 3. Standing buy orders against remaining funds after labor & regional upkeep.
        let mut execute_buy =
            |feed: FertilizerFeedstock,
             order: f64,
             pool: &mut f64,
             price: f64,
             last: &mut Option<FertilizerBuyOutcome>| {
                if order <= 0.0 {
                    *last = None;
                    return;
                }
                let avail = *pool;
                let wanted = order.min(avail);
                if wanted <= 1e-12 {
                    *last = Some(FertilizerBuyOutcome::ShortSupply {
                        ordered_kg: order,
                        bought_kg: 0.0,
                        spent_silver: 0,
                    });
                    return;
                }
                let max_affordable_kg = if price > 0.0 {
                    available_funds as f64 / price
                } else {
                    wanted
                };
                let bought = wanted.min(max_affordable_kg);
                if bought <= 1e-12 {
                    *last = Some(FertilizerBuyOutcome::InsufficientFunds { ordered_kg: order });
                    return;
                }
                let cost = (bought * price).round().min(available_funds as f64) as u64;
                if cost == 0 && price > 0.0 {
                    *last = Some(FertilizerBuyOutcome::InsufficientFunds { ordered_kg: order });
                    return;
                }
                available_funds -= cost;
                *pool = (*pool - bought).max(0.0);
                deliveries.push(FertilizerFeedDelivery {
                    region: r,
                    feedstock: feed,
                    micrograms: (bought * 1e9).round() as u128,
                    spent_silver: cost,
                });
                *last = if avail + 1e-9 < order && bought + 1e-9 >= avail {
                    Some(FertilizerBuyOutcome::ShortSupply {
                        ordered_kg: order,
                        bought_kg: bought,
                        spent_silver: cost,
                    })
                } else if bought + 1e-9 < wanted {
                    Some(FertilizerBuyOutcome::InsufficientFunds { ordered_kg: order })
                } else {
                    Some(FertilizerBuyOutcome::Bought {
                        ordered_kg: order,
                        bought_kg: bought,
                        spent_silver: cost,
                    })
                };
            };

        if is_port {
            execute_buy(
                FertilizerFeedstock::PhosphateRock,
                m.phosphate_rock_order_kg_per_day,
                &mut m.phosphate_rock_pool_kg,
                settings.feedstock.phosphate_rock_price_per_kg,
                &mut m.last_rock_buy,
            );
        } else {
            m.last_rock_buy = None;
        }
        execute_buy(
            FertilizerFeedstock::BoneAsh,
            m.bone_ash_order_kg_per_day,
            &mut m.bone_ash_pool_kg,
            settings.feedstock.bone_ash_price_per_kg,
            &mut m.last_bone_ash_buy,
        );

        // 4. Roll over daily nutrient supply & incumbent utilization.
        for nut in Nutrient::ALL {
            let curve = NutrientCurve::new(&settings, nut, pop, dpy, &m.soil);
            let day = &mut m.nutrients[nut.index()];
            let clear_p = curve.price(day.today_effective_kg);
            day.incumbent_utilization_previous_day = curve.utilization(clear_p);
            day.previous_day_effective_kg = day.today_effective_kg;
            day.today_effective_kg = 0.0;
        }
    }

    Ok(deliveries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_load_and_soil_weights_follow_geology_and_climate() {
        let s = FertilizerMarketSettings::bundled().unwrap();
        let home = s.standalone_home_soil().unwrap();
        assert!(home.weights.iter().all(|w| *w > 0.4 && *w < 1.8));
        assert!(home.arable_ha_per_person > 0.3 && home.arable_ha_per_person < 0.8);

        let volcanic_wet = s
            .soil_profile(&[("volcanic".into(), 1.0)].into(), 0.9)
            .unwrap();
        let evaporite_dry = s
            .soil_profile(&[("evaporite".into(), 1.0)].into(), 0.05)
            .unwrap();
        assert!(volcanic_wet.weight(Nutrient::P2o5) > evaporite_dry.weight(Nutrient::P2o5));
        assert!(volcanic_wet.weight(Nutrient::K2o) > evaporite_dry.weight(Nutrient::K2o));
        assert!(evaporite_dry.weight(Nutrient::N) > volcanic_wet.weight(Nutrient::N));
    }

    #[test]
    fn nutrient_curve_is_bounded_at_zero_supply_caps_at_h_and_preserves_split() {
        let s = FertilizerMarketSettings::bundled().unwrap();
        let soil = s.standalone_home_soil().unwrap();
        let c = NutrientCurve::new(&s, Nutrient::P2o5, 30_000, 365, &soil);

        let p_zero = c.price(0.0);
        assert!(p_zero.is_finite() && p_zero > c.p0);
        assert!(c.residual(p_zero).abs() < 1e-6);

        // Monotonic decrease & zero above daily physiological cap H.
        let p_half = c.price(0.5 * c.h_day);
        assert!(p_half > 0.0 && p_half < p_zero);
        assert_eq!(c.price(c.h_day), 0.0);
        assert_eq!(c.price(c.h_day * 1.5), 0.0);

        // Split invariance: dividing any sale into parts preserves total revenue.
        let whole = c.lot_silver(0.0, 400.0).unwrap();
        let parts: f64 = (0..4)
            .map(|i| c.lot_silver(100.0 * f64::from(i), 100.0).unwrap())
            .sum();
        assert!((whole - parts).abs() < 1e-7 * whole, "{whole} vs {parts}");

        // Sales past H add zero marginal value.
        let at_cap = c.lot_silver(0.0, c.h_day).unwrap();
        let beyond = c.lot_silver(c.h_day, 500.0).unwrap();
        assert_eq!(beyond, 0.0);
        let combined = c.lot_silver(0.0, c.h_day + 500.0).unwrap();
        assert!((combined - at_cap).abs() < 1e-7 * at_cap);
    }

    #[test]
    fn lot_nutrients_scores_available_p2o5_higher_than_insoluble_rock() {
        let el = ElementTable::builtin().unwrap();
        let s = FertilizerMarketSettings::bundled().unwrap();
        let [_, chamber, _, _, _, _, fl_rock, _] =
            chemifacta_core::fertilizer::lots::standard_stocks(&el).unwrap();
        let rock_assay = lot_nutrients(&fl_rock, &s, &el).unwrap();
        assert!((rock_assay.total_p2o5_fraction - 0.32).abs() < 0.002);
        assert_eq!(rock_assay.available_p2o5_fraction, 0.0);
        assert!(
            (rock_assay.effective_p2o5_kg - 0.5 * 0.32 * rock_assay.total_mass_kg).abs() < 0.01
        );

        let rock_100 = fl_rock.scaled(100.0 / rock_assay.total_mass_kg);
        let acid_100 = chamber.scaled(100.0 / chamber.mass_kg(&el).unwrap());
        let mixed = superphosphate::mix_superphosphate(&rock_100, &acid_100, &el).unwrap();
        let cured = superphosphate::cure_superphosphate(&mixed.product, 14.0, &el).unwrap();
        let ssp_assay = lot_nutrients(&cured.product, &s, &el).unwrap();
        assert!(ssp_assay.available_p2o5_fraction > 0.14);
        assert!(ssp_assay.effective_p2o5_kg > 0.14 * ssp_assay.total_mass_kg);
    }
}
