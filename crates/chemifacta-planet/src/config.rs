//! Planet configuration (`data/planet/planet.toml`): region slots, routes,
//! expedition and base costs. All values are provisional game settings.
use std::collections::{BTreeMap, BTreeSet};

use chemifacta_logistics::{Catalog, TransportMode};
use chemifacta_world::{GenerationConfig, Geology, Mineral, Region, RegionKind, SiteKind};
use serde::{Deserialize, Serialize};

use crate::{PlanetError, Result, ensure};

/// Planet region slot number (1-based). Slot 1 is the founding region.
pub type RegionNumber = u32;
pub const HOME_REGION: RegionNumber = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaseKind {
    /// 研究支所: sampling and analysis.
    ResearchStation,
    /// パイロット拠点: small test plant.
    PilotBase,
    /// 工場用地: factory land and warehouse.
    FactorySite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteKind {
    /// 街道 (carts).
    Road,
    /// 海路 (sailing ships between regions with ports).
    Sea,
}

/// UNEP aridity classes of P / PET (World Atlas of Desertification, 1992),
/// with open-water evaporation standing in for PET (an approximation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClimateZone {
    HyperArid,
    Arid,
    SemiArid,
    DrySubhumid,
    Humid,
}

impl ClimateZone {
    /// The class's code (as it is saved).
    pub fn code(self) -> &'static str {
        match self {
            Self::HyperArid => "hyper_arid",
            Self::Arid => "arid",
            Self::SemiArid => "semi_arid",
            Self::DrySubhumid => "dry_subhumid",
            Self::Humid => "humid",
        }
    }
    /// Thresholds 0.05 / 0.20 / 0.50 / 0.65 on P / E (integer per-mille).
    pub fn from_climate(precipitation_mm: u32, evaporation_mm: u32) -> Result<Self> {
        ensure(evaporation_mm > 0, "climate evaporation")?;
        let index = u64::from(precipitation_mm) * 1000 / u64::from(evaporation_mm);
        Ok(match index {
            0..50 => Self::HyperArid,
            50..200 => Self::Arid,
            200..500 => Self::SemiArid,
            500..650 => Self::DrySubhumid,
            _ => Self::Humid,
        })
    }
}

/// Coarse resource kinds reported by a survey party (codes, no display text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    LakeBrine,
    Seawater,
    Limestone,
    Coal,
    NativeSulfur,
    Hematite,
    Pyrite,
    HotSpringWater,
    Pumice,
    Clay,
    RiverSand,
    Nitratine,
    Borax,
    CopperOre,
    LeadOre,
    /// NUC1d: the uraninite vein of the carbonate hills.
    UraniumOre,
    /// NUC1d: the monazite heavy sand of the coast.
    ThoriumOre,
    /// ADV1f: the pyrolusite beds of the coal-and-iron hills.
    ManganeseOre,
    /// ADV1f: the nickel sulfide ore of the arid plateau.
    NickelOre,
    /// ELEC4d: the karst bauxite of the carbonate hills.
    AluminiumOre,
    /// MET4: the zinc blende of the carbonate hills.
    ZincOre,
    /// MET5: the cassiterite lode of the coast and the cinnabar of the volcanic field.
    TinOre,
    MercuryOre,
    /// MET6: the silver vein of the volcanic field.
    SilverOre,
    /// GEO1d-4: the pegmatite of the granite massif (feldspar, white mica and quartz).
    FeldsparOre,
}

impl ResourceKind {
    fn of_mineral(mineral: Mineral) -> Self {
        match mineral {
            Mineral::Limestone => Self::Limestone,
            Mineral::Coal => Self::Coal,
            Mineral::NativeSulfur => Self::NativeSulfur,
            Mineral::Hematite => Self::Hematite,
            Mineral::Pyrite => Self::Pyrite,
            Mineral::Pumice => Self::Pumice,
            Mineral::Clay => Self::Clay,
            Mineral::RiverSand => Self::RiverSand,
            Mineral::Nitratine => Self::Nitratine,
            Mineral::Borax => Self::Borax,
            Mineral::Atacamite | Mineral::Chalcopyrite => Self::CopperOre,
            Mineral::Galena => Self::LeadOre,
            Mineral::Uraninite => Self::UraniumOre,
            Mineral::Monazite => Self::ThoriumOre,
            Mineral::Pyrolusite => Self::ManganeseOre,
            Mineral::Millerite => Self::NickelOre,
            Mineral::Bauxite => Self::AluminiumOre,
            Mineral::Sphalerite => Self::ZincOre,
            Mineral::Cassiterite | Mineral::CassiteriteSand => Self::TinOre,
            Mineral::Cinnabar => Self::MercuryOre,
            Mineral::Acanthite => Self::SilverOre,
            Mineral::Pegmatite => Self::FeldsparOre,
        }
    }
    /// Resource kinds a generation rule produces: its water body (the sea, or
    /// the saline lake of a dry closed basin; the fresh caldera lake of the
    /// volcanic field and the flow-through lake of the river plain are not
    /// listed resources), its hot springs, and the minerals of its finite
    /// deposits. `None` without a generation rule.
    pub fn of_region_kind(kind: RegionKind) -> Option<Vec<Self>> {
        if !kind.generation_implemented() {
            return None;
        }
        let mut result = Vec::new();
        match kind {
            RegionKind::CoastalPort => result.push(Self::Seawater),
            RegionKind::SaltLakeBasin | RegionKind::CoalIronHills | RegionKind::AridPlateau => {
                result.push(Self::LakeBrine)
            }
            RegionKind::VolcanicField | RegionKind::AlluvialPlain => {}
        }
        if kind.has_hot_springs() {
            result.push(Self::HotSpringWater);
        }
        for resource in kind.deposit_minerals().into_iter().map(Self::of_mineral) {
            // MET2b-2: the chalcopyrite and the atacamite are both copper
            // ore; a resource kind is listed once.
            if !result.contains(&resource) {
                result.push(resource);
            }
        }
        Some(result)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpeditionSettings {
    pub base_cost_silver: u64,
    pub cost_silver_per_km: u64,
    pub speed_km_per_day: u32,
    pub survey_days: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseDefinition {
    pub kind: BaseKind,
    pub site: SiteKind,
    pub cost_silver: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteKindDefinition {
    pub kind: RouteKind,
    /// M11 mode whose container rules, rate and capacity this kind uses.
    pub m11_mode: TransportMode,
    pub speed_km_per_day: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteDefinition {
    pub id: u32,
    pub a: RegionNumber,
    pub b: RegionNumber,
    pub kind: RouteKind,
    pub distance_km: u32,
}

impl RouteDefinition {
    pub fn joins(&self, x: RegionNumber, y: RegionNumber) -> bool {
        (self.a == x && self.b == y) || (self.a == y && self.b == x)
    }
}

/// Planet-map coordinates in km (a flat planet-layer projection).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanetPosition {
    pub x: i32,
    pub z: i32,
}

/// Differences from `data/world/region.toml`. Kind, population and sea level
/// come from the slot and the planet; everything else defaults to M10.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerationOverrides {
    pub side: Option<u32>,
    pub spacing_m: Option<u32>,
    pub floor_elevation_mm: Option<u32>,
    pub ring_slope_mm: Option<u32>,
    pub quadratic_slope_mm: Option<u32>,
    pub noise_amplitude_mm: Option<u32>,
    pub initial_lake_depth_mm: Option<u32>,
    pub mean_temperature_millikelvin: Option<u32>,
    pub annual_precipitation_mm: Option<u32>,
    pub annual_evaporation_mm: Option<u32>,
    pub seasonal_temperature_amplitude_millikelvin: Option<u32>,
    pub runoff_per_mille: Option<u32>,
    pub shelf_depth_mm: Option<u32>,
}

/// W3 city market and merchant of a slot (provisional game settings, fiction;
/// docs/design/phase3-planet.md「W3」3). Demand = population × the BAL2
/// per-capita figure × the multiplier. Merchant price = remote 9 − freight −
/// margin 1 silver/kg (the SX1 law; remote price and margin stay SX1's).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotMarket {
    pub soda_ash_demand_multiplier: f64,
    pub salt_demand_multiplier: f64,
    /// Before BAL6 only: a fixed freight from the city to markets outside the
    /// region (silver per kg). Read in older planet saves and ignored: the
    /// merchant's freight follows the planet's routes (BAL6 P9,
    /// `InterRegionNetwork::export_freight`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_freight_silver_per_kg: Option<f64>,
    /// Measured dry soda ash the city's merchant contracts per month (kg).
    pub export_monthly_cap_kg: f64,
    /// Open orders of the city at once (W4.1, provisional). Absent (slot
    /// settings embedded in planet saves before W4.1): the founding market's
    /// cap, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum_active_orders: Option<usize>,
    /// CH1b: the city's sulfuric-acid demand multiplier (provisional).
    /// Absent (slot settings embedded in planet saves before CH1b): the
    /// bundled slot's, else 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sulfuric_acid_demand_multiplier: Option<f64>,
}

impl SlotMarket {
    fn validate(&self) -> Result<()> {
        ensure(
            [self.soda_ash_demand_multiplier, self.salt_demand_multiplier]
                .into_iter()
                .all(|m| m.is_finite() && (0.01..=100.0).contains(&m))
                && self
                    .export_freight_silver_per_kg
                    .is_none_or(|f| f.is_finite() && f > 0.0)
                && self.export_monthly_cap_kg.is_finite()
                && self.export_monthly_cap_kg > 0.0
                && self
                    .maximum_active_orders
                    .is_none_or(|n| (1..=20).contains(&n))
                && self
                    .sulfuric_acid_demand_multiplier
                    .is_none_or(|m| m.is_finite() && (0.01..=100.0).contains(&m)),
            "slot market",
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionSlot {
    pub number: RegionNumber,
    pub kind: RegionKind,
    pub name_key: String,
    pub city_name_key: String,
    pub position_km: PlanetPosition,
    /// Trading-city population used by the generator (slots 2..). For slot 1
    /// this is the rumoured figure only; M10 keeps its seeded draw.
    pub population: u64,
    pub climate_zone: ClimateZone,
    /// Coarse composition of land cells, percent, descending.
    pub geology: Vec<(Geology, u32)>,
    pub resources: Vec<ResourceKind>,
    #[serde(default)]
    pub generation: GenerationOverrides,
    /// W3. Absent in planet saves written before W3 (their embedded copy of
    /// the configuration); `World` then uses the bundled slot's values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market: Option<SlotMarket>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanetConfig {
    pub schema_version: u32,
    pub classification: String,
    pub provenance: String,
    pub sea_level_mm: u32,
    pub expedition: ExpeditionSettings,
    pub bases: Vec<BaseDefinition>,
    pub route_kinds: Vec<RouteKindDefinition>,
    pub routes: Vec<RouteDefinition>,
    pub slots: Vec<RegionSlot>,
    /// BAL6 P9. Absent in planet saves written before BAL6 (their embedded
    /// copy of the configuration); the bundled rule applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exports: Option<ExportRule>,
    /// RES3b: the bicarbonates the rivers of a region carry. Absent in every
    /// planet saved before RES3b (their embedded copy), and then absent
    /// stays: those games' regions, also the ones established later, have no
    /// bicarbonate. A new game takes it from the bundled configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard_water: Option<chemifacta_environment::HardWater>,
    /// FIX14: the river a town draws its water from is large enough for its
    /// population. Absent in every planet saved before FIX14 (their embedded
    /// copy), and then absent stays: those games keep the intake nearest the
    /// city, also in regions established later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub town_water: Option<chemifacta_environment::TownWater>,
}

/// BAL6 P9 (user decision, BAL5 case B): a city merchant's freight to the
/// remote market is the planet's road freight to the nearest seaport plus
/// the sea beyond the port. The distance beyond the port is an estimate
/// (BAL5 2.1: the planet's inter-region distances are 200-1,500 km).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportRule {
    pub sea_km_beyond_port: u32,
}

/// SplitMix64 finaliser (same constants as the M10 generator).
fn mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

impl PlanetConfig {
    pub fn bundled() -> Result<Self> {
        Self::from_toml(include_str!("../../../data/planet/planet.toml"))
    }
    pub fn from_toml(text: &str) -> Result<Self> {
        let config: Self = toml::from_str(text).map_err(|e| PlanetError::Invalid(e.to_string()))?;
        config.validate()?;
        Ok(config)
    }
    pub fn validate(&self) -> Result<()> {
        ensure(
            self.schema_version == 1
                && !self.classification.is_empty()
                && !self.provenance.is_empty(),
            "planet provenance",
        )?;
        let e = &self.expedition;
        ensure(
            e.speed_km_per_day > 0 && e.survey_days <= 3650 && e.base_cost_silver > 0,
            "expedition settings",
        )?;
        ensure(
            self.exports
                .as_ref()
                .is_none_or(|x| (1..=40_000).contains(&x.sea_km_beyond_port)),
            "export rule",
        )?;
        ensure(
            self.hard_water.as_ref().is_none_or(|h| {
                h.base_mg_per_liter <= 1000
                    && h.carbonate_mg_per_liter <= 1000
                    && h.magnesium_per_mille <= 1000
            }),
            "hard water rule",
        )?;
        ensure(
            self.town_water.as_ref().is_none_or(|t| {
                (1..=1000).contains(&t.liters_per_person_day) && (1..=100).contains(&t.flow_ratio)
            }),
            "town water rule",
        )?;
        let kinds: BTreeSet<_> = self.bases.iter().map(|b| b.kind).collect();
        ensure(
            kinds.len() == 3
                && self.bases.len() == 3
                && self.bases.iter().all(|b| {
                    b.cost_silver > 0
                        && matches!(
                            b.site,
                            SiteKind::FieldStation
                                | SiteKind::PilotPlant
                                | SiteKind::IndustrialPlant
                        )
                }),
            "base definitions",
        )?;
        let catalog = Catalog::bundled()?;
        let mut route_kinds = BTreeSet::new();
        for k in &self.route_kinds {
            catalog.mode(k.m11_mode)?;
            ensure(
                route_kinds.insert(k.kind)
                    && (1..=2000).contains(&k.speed_km_per_day)
                    && k.m11_mode != TransportMode::Pipeline,
                "route kinds",
            )?;
        }
        let numbers: Vec<_> = self.slots.iter().map(|s| s.number).collect();
        ensure(
            !numbers.is_empty()
                && numbers.len() <= 64
                && numbers.iter().enumerate().all(|(i, n)| *n == i as u32 + 1),
            "region slots must be numbered 1..N",
        )?;
        let mut route_ids = BTreeSet::new();
        for r in &self.routes {
            ensure(
                route_ids.insert(r.id)
                    && r.a != r.b
                    && numbers.contains(&r.a)
                    && numbers.contains(&r.b)
                    && route_kinds.contains(&r.kind)
                    && (200..=1500).contains(&r.distance_km),
                "inter-region route",
            )?;
        }
        ensure(
            self.slots[0].kind == RegionKind::SaltLakeBasin
                && self.slots[0].generation == GenerationOverrides::default()
                && self.generation_config(HOME_REGION)? == GenerationConfig::bundled()?,
            "slot 1 must be the M10 salt-lake basin",
        )?;
        for slot in &self.slots {
            ensure(
                !slot.name_key.is_empty()
                    && !slot.city_name_key.is_empty()
                    && (1_000..=10_000_000).contains(&slot.population),
                "slot keys/population",
            )?;
            let total: u32 = slot.geology.iter().map(|g| g.1).sum();
            let unique: BTreeSet<_> = slot.geology.iter().map(|g| g.0).collect();
            ensure(
                total == 100
                    && unique.len() == slot.geology.len()
                    && slot.geology.windows(2).all(|w| w[0].1 >= w[1].1),
                "slot geology composition must be descending percent summing to 100",
            )?;
            let config = self.generation_config(slot.number)?;
            ensure(
                ClimateZone::from_climate(
                    config.annual_precipitation_mm,
                    config.annual_evaporation_mm,
                )? == slot.climate_zone,
                "slot climate zone differs from its climate",
            )?;
            let unique: BTreeSet<_> = slot.resources.iter().collect();
            ensure(
                !slot.resources.is_empty() && unique.len() == slot.resources.len(),
                "slot resources",
            )?;
            if let Some(market) = &slot.market {
                market.validate()?;
                if slot.number == HOME_REGION {
                    // Region 1 keeps the founding economy's market and SX1
                    // merchant; its slot only records the same values.
                    let exports = chemifacta_economy::ExportSettings::bundled()?;
                    let soda = exports
                        .products
                        .iter()
                        .find(|p| p.component == "Na2CO3")
                        .ok_or(PlanetError::Missing("soda ash export"))?;
                    // The merchant's freight is the routes' (BAL6 P9; the
                    // founding figure is checked against them in the tests).
                    ensure(
                        market.soda_ash_demand_multiplier == 1.0
                            && market.salt_demand_multiplier == 1.0
                            && market
                                .sulfuric_acid_demand_multiplier
                                .is_none_or(|m| m == 1.0)
                            && market.export_monthly_cap_kg == soda.monthly_cap_kg,
                        "slot 1 market must equal the founding economy",
                    )?;
                    let founding = chemifacta_economy::EconomyConfig::bundled()?
                        .market
                        .ok_or(PlanetError::Missing("founding market"))?;
                    ensure(
                        market
                            .maximum_active_orders
                            .is_none_or(|n| n == founding.maximum_active_orders),
                        "slot 1 order cap must equal the founding economy",
                    )?;
                }
            }
            if let Some(resources) = ResourceKind::of_region_kind(slot.kind) {
                // MET3a-2: a save made before the lead ore was added to the
                // coal-and-iron hills keeps its slot as it was (its region 3
                // is already generated; only a region opened later has the
                // galena).
                // NUC1d: likewise for the uraninite (hills) and the monazite
                // (coast), added after it.
                // ADV1f: and for the manganese (hills) and nickel (arid
                // plateau) ores, added after those.
                // ELEC4d: and for the bauxite (hills), added after those.
                // MET4: and for the zinc blende (hills), added after those.
                let without = |extra: &[(RegionKind, ResourceKind)]| -> Vec<ResourceKind> {
                    resources
                        .iter()
                        .copied()
                        .filter(|r| !extra.iter().any(|(k, x)| *k == slot.kind && x == r))
                        .collect()
                };
                // GEO1d-4: and for the feldspar ore (the pegmatite of the coast), added after those.
                let geo1d = [(RegionKind::CoastalPort, ResourceKind::FeldsparOre)];
                // MET6: and for the silver ore (volcanic field), added after those.
                let met6 = [(RegionKind::VolcanicField, ResourceKind::SilverOre)];
                // MET5: and for the tin (coast) and mercury (volcanic field) ores.
                let met5 = [
                    (RegionKind::CoastalPort, ResourceKind::TinOre),
                    (RegionKind::VolcanicField, ResourceKind::MercuryOre),
                ];
                let met4 = [(RegionKind::CoalIronHills, ResourceKind::ZincOre)];
                let elec4d = [(RegionKind::CoalIronHills, ResourceKind::AluminiumOre)];
                let adv1f = [
                    (RegionKind::CoalIronHills, ResourceKind::ManganeseOre),
                    (RegionKind::AridPlateau, ResourceKind::NickelOre),
                ];
                let nuc1d = [
                    (RegionKind::CoalIronHills, ResourceKind::UraniumOre),
                    (RegionKind::CoastalPort, ResourceKind::ThoriumOre),
                ];
                let met3a = [(RegionKind::CoalIronHills, ResourceKind::LeadOre)];
                let before_geo1d = without(&geo1d);
                let before_met6 = without(&[&geo1d[..], &met6].concat());
                let before_met5 = without(&[&geo1d[..], &met6[..], &met5].concat());
                let before_met4 = without(&[&geo1d[..], &met6[..], &met5, &met4].concat());
                let before_elec4d =
                    without(&[&geo1d[..], &met6[..], &met5, &met4, &elec4d].concat());
                let before_adv1f =
                    without(&[&geo1d[..], &met6[..], &met5, &met4, &elec4d, &adv1f].concat());
                let before_nuc1d = without(
                    &[&geo1d[..], &met6[..], &met5, &met4, &elec4d, &adv1f, &nuc1d].concat(),
                );
                let before_later_additions = without(
                    &[
                        &geo1d[..],
                        &met6[..],
                        &met5,
                        &met4,
                        &elec4d,
                        &adv1f,
                        &nuc1d,
                        &met3a,
                    ]
                    .concat(),
                );
                ensure(
                    resources == slot.resources
                        || before_geo1d == slot.resources
                        || before_met6 == slot.resources
                        || before_met5 == slot.resources
                        || before_met4 == slot.resources
                        || before_elec4d == slot.resources
                        || before_adv1f == slot.resources
                        || before_nuc1d == slot.resources
                        || before_later_additions == slot.resources,
                    "slot resources differ from the generation rule",
                )?;
                config.validate()?;
            }
        }
        Ok(())
    }
    pub fn slot(&self, number: RegionNumber) -> Result<&RegionSlot> {
        self.slots
            .iter()
            .find(|s| s.number == number)
            .ok_or(PlanetError::Missing("region slot"))
    }
    pub fn base(&self, kind: BaseKind) -> Result<&BaseDefinition> {
        self.bases
            .iter()
            .find(|b| b.kind == kind)
            .ok_or(PlanetError::Missing("base kind"))
    }
    pub fn route_kind(&self, kind: RouteKind) -> Result<&RouteKindDefinition> {
        self.route_kinds
            .iter()
            .find(|k| k.kind == kind)
            .ok_or(PlanetError::Missing("route kind"))
    }
    /// The slot's M10 generation configuration (bundled + differences).
    pub fn generation_config(&self, number: RegionNumber) -> Result<GenerationConfig> {
        let slot = self.slot(number)?;
        let o = &slot.generation;
        let base = GenerationConfig::bundled()?;
        let coast = slot.kind == RegionKind::CoastalPort;
        Ok(GenerationConfig {
            side: o.side.unwrap_or(base.side),
            spacing_m: o.spacing_m.unwrap_or(base.spacing_m),
            floor_elevation_mm: o.floor_elevation_mm.unwrap_or(base.floor_elevation_mm),
            ring_slope_mm: o.ring_slope_mm.unwrap_or(base.ring_slope_mm),
            quadratic_slope_mm: o.quadratic_slope_mm.unwrap_or(base.quadratic_slope_mm),
            noise_amplitude_mm: o.noise_amplitude_mm.unwrap_or(base.noise_amplitude_mm),
            initial_lake_depth_mm: o
                .initial_lake_depth_mm
                .unwrap_or(base.initial_lake_depth_mm),
            mean_temperature_millikelvin: o
                .mean_temperature_millikelvin
                .unwrap_or(base.mean_temperature_millikelvin),
            annual_precipitation_mm: o
                .annual_precipitation_mm
                .unwrap_or(base.annual_precipitation_mm),
            annual_evaporation_mm: o
                .annual_evaporation_mm
                .unwrap_or(base.annual_evaporation_mm),
            seasonal_temperature_amplitude_millikelvin: o
                .seasonal_temperature_amplitude_millikelvin
                .unwrap_or(base.seasonal_temperature_amplitude_millikelvin),
            runoff_per_mille: o.runoff_per_mille.unwrap_or(base.runoff_per_mille),
            kind: slot.kind,
            population: (number != HOME_REGION).then_some(slot.population),
            sea_level_mm: coast.then_some(self.sea_level_mm),
            shelf_depth_mm: if coast { o.shelf_depth_mm } else { None },
        })
    }
    /// Region seed: slot 1 uses the planet seed itself, so a new planet's
    /// founding region is exactly the M10 region of the same seed; other
    /// slots use an independent SplitMix64 stream per slot number, so no
    /// region depends on which others exist or were generated first.
    pub fn region_seed(planet_seed: u64, number: RegionNumber) -> u64 {
        if number == HOME_REGION {
            planet_seed
        } else {
            mix(planet_seed ^ mix(u64::from(number).wrapping_mul(0x5245_4749_4f4e_0001)))
        }
    }
    /// Deterministic generation of a slot's region at planet day 0.
    pub fn generate_region(&self, planet_seed: u64, number: RegionNumber) -> Result<Region> {
        let config = self.generation_config(number)?;
        Ok(Region::generate_with(
            Self::region_seed(planet_seed, number),
            &config,
        )?)
    }
    /// Travel days of one route (⌈distance ÷ speed⌉, at least 1).
    pub fn route_days(&self, route: &RouteDefinition) -> Result<u64> {
        let speed = u64::from(self.route_kind(route.kind)?.speed_km_per_day);
        Ok(u64::from(route.distance_km).div_ceil(speed).max(1))
    }
    /// Fewest travel days (any route kinds) between two slots: a sample sent
    /// from a region to the central laboratory (W3). Deterministic Dijkstra
    /// (ties by slot number). `None` if unconnected.
    pub fn route_days_between(&self, from: RegionNumber, to: RegionNumber) -> Option<u64> {
        let mut best: BTreeMap<RegionNumber, u64> = BTreeMap::from([(from, 0)]);
        let mut done = BTreeSet::new();
        loop {
            let (&node, &days) = best
                .iter()
                .filter(|(n, _)| !done.contains(*n))
                .min_by_key(|(n, d)| (**d, **n))?;
            if node == to {
                return Some(days);
            }
            done.insert(node);
            for r in &self.routes {
                let other = if r.a == node {
                    r.b
                } else if r.b == node {
                    r.a
                } else {
                    continue;
                };
                let d = days + self.route_days(r).ok()?;
                if best.get(&other).is_none_or(|old| d < *old) {
                    best.insert(other, d);
                }
            }
        }
    }
    /// Shortest route distance (any route kind) between two slots, km.
    /// Deterministic Dijkstra (ties by slot number). `None` if unconnected.
    pub fn route_distance_km(&self, from: RegionNumber, to: RegionNumber) -> Option<u64> {
        let mut best: BTreeMap<RegionNumber, u64> = BTreeMap::from([(from, 0)]);
        let mut done = BTreeSet::new();
        loop {
            let (&node, &distance) = best
                .iter()
                .filter(|(n, _)| !done.contains(*n))
                .min_by_key(|(n, d)| (**d, **n))?;
            if node == to {
                return Some(distance);
            }
            done.insert(node);
            for r in &self.routes {
                let other = if r.a == node {
                    r.b
                } else if r.b == node {
                    r.a
                } else {
                    continue;
                };
                let d = distance + u64::from(r.distance_km);
                if best.get(&other).is_none_or(|old| d < *old) {
                    best.insert(other, d);
                }
            }
        }
    }
}
