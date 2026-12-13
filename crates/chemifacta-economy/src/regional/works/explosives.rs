//! ACID2e (docs/design/acid2-acids-fertilizer.md, docs/process/ACID2e.md):
//! commercial industrial explosives (black powder, dynamite), powder magazines
//! with statutory capacity and separation rules, mine blasting productivity,
//! refinery stock fire safeguards, and deterministic daily accident evaluation.
//! No manufacturing processes, formulations, or explosive power values.

use super::*;
use chemifacta_core::metallurgy::lot::{Component, Lot};
use chemifacta_world::Mineral;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const BLACK_POWDER_ITEM: &str = "black_powder";
pub const DYNAMITE_ITEM: &str = "dynamite";
pub const BLACK_POWDER_RECORD: &str = "explosive.black_powder";
pub const DYNAMITE_RECORD: &str = "explosive.dynamite";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradeSettings {
    pub black_powder_silver_per_kg: f64,
    pub dynamite_silver_per_kg: f64,
    pub max_order_grams_per_day: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MagazineSettings {
    pub small_capacity_kg: f64,
    pub standard_capacity_kg: f64,
    pub large_capacity_kg: f64,
    pub min_city_distance_m: u32,
    pub min_facility_distance_m: u32,
    pub min_facility_distance_mounded_m: u32,
    pub min_magazine_distance_m: u32,
    pub min_magazine_distance_mounded_m: u32,
    pub require_safeguard_above_kg: f64,
    pub construction_silver_per_t: u64,
    pub masonry_multiplier: f64,
    pub lightning_conductor_silver: u64,
    pub earth_mound_silver: u64,
    pub crew_small: u64,
    pub crew_standard: u64,
    pub crew_large: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefinerySafeguardSettings {
    pub bund_silver: u64,
    pub lightning_conductor_silver: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MiningBlastingSettings {
    pub black_powder_kg_per_t_underground: f64,
    pub black_powder_kg_per_t_open: f64,
    pub dynamite_kg_per_t_underground: f64,
    pub dynamite_kg_per_t_open: f64,
    pub black_powder_multiplier: f64,
    pub dynamite_coal_multiplier: f64,
    pub dynamite_hard_rock_multiplier: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccidentSettings {
    pub magazine_base_daily_probability: f64,
    pub mine_base_daily_probability: f64,
    pub refinery_base_daily_probability: f64,
    pub refinery_reference_stock_kg: f64,
    pub refinery_naphtha_weight: f64,
    pub refinery_max_stock_factor: f64,
    pub lightning_prob_factor: f64,
    pub separate_prob_factor: f64,
    pub minor_repair_fraction: f64,
    pub major_repair_fraction: f64,
    pub band_small_m: u32,
    pub band_standard_m: u32,
    pub band_large_m: u32,
    pub refinery_unbunded_spread_m: u32,
    pub city_compensation_base_silver: u64,
    // [provisional] shares of damage and loss; game settings, not predictions.
    pub magazine_minor_share_masonry: f64,
    pub magazine_minor_share_plain: f64,
    pub magazine_loss_minor_masonry: f64,
    pub magazine_loss_major_masonry: f64,
    pub magazine_loss_minor_plain: f64,
    pub magazine_loss_major_plain: f64,
    pub magazine_air_share: f64,
    pub magazine_city_radius_m: u32,
    pub magazine_city_radius_mounded_m: u32,
    pub refinery_minor_share_bund: f64,
    pub refinery_minor_share_plain: f64,
    pub refinery_loss_share_bund: f64,
    pub refinery_loss_share_plain: f64,
    pub refinery_burn_share: f64,
    pub refinery_city_radius_m: u32,
    pub mine_minor_share: f64,
    pub mine_major_spread_m: u32,
    pub mine_city_radius_m: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplosivesSettings {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub limitations: String,
    pub trade: TradeSettings,
    pub magazine: MagazineSettings,
    pub refinery_safeguards: RefinerySafeguardSettings,
    pub mining: MiningBlastingSettings,
    pub accidents: AccidentSettings,
}

impl ExplosivesSettings {
    pub fn bundled() -> Result<&'static Self> {
        static SETTINGS: OnceLock<std::result::Result<ExplosivesSettings, String>> =
            OnceLock::new();
        SETTINGS
            .get_or_init(|| {
                let s: ExplosivesSettings =
                    toml::from_str(include_str!("../../../../../data/economy/explosives.toml"))
                        .map_err(|e| e.to_string())?;
                if s.validate().is_err() {
                    return Err("invalid explosives settings".into());
                }
                Ok(s)
            })
            .as_ref()
            .map_err(|e| error(e.clone()))
    }

    fn validate(&self) -> Result<()> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let prob = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        ensure(
            self.schema_version == 1
                && !self.source.trim().is_empty()
                && !self.limitations.trim().is_empty()
                && pos(self.trade.black_powder_silver_per_kg)
                && pos(self.trade.dynamite_silver_per_kg)
                && self.trade.max_order_grams_per_day > 0
                && pos(self.magazine.small_capacity_kg)
                && pos(self.magazine.standard_capacity_kg)
                && pos(self.magazine.large_capacity_kg)
                && self.magazine.masonry_multiplier >= 1.0
                && pos(self.mining.black_powder_kg_per_t_underground)
                && pos(self.mining.black_powder_kg_per_t_open)
                && pos(self.mining.dynamite_kg_per_t_underground)
                && pos(self.mining.dynamite_kg_per_t_open)
                && self.mining.black_powder_multiplier >= 1.0
                && self.mining.dynamite_coal_multiplier >= 1.0
                && self.mining.dynamite_hard_rock_multiplier >= 1.0
                && prob(self.accidents.magazine_base_daily_probability)
                && prob(self.accidents.mine_base_daily_probability)
                && prob(self.accidents.refinery_base_daily_probability)
                && pos(self.accidents.refinery_reference_stock_kg)
                && pos(self.accidents.refinery_naphtha_weight)
                && pos(self.accidents.refinery_max_stock_factor)
                && prob(self.accidents.lightning_prob_factor)
                && prob(self.accidents.separate_prob_factor)
                && prob(self.accidents.magazine_minor_share_masonry)
                && prob(self.accidents.magazine_minor_share_plain)
                && prob(self.accidents.magazine_loss_minor_masonry)
                && prob(self.accidents.magazine_loss_major_masonry)
                && prob(self.accidents.magazine_loss_minor_plain)
                && prob(self.accidents.magazine_loss_major_plain)
                && prob(self.accidents.magazine_air_share)
                && prob(self.accidents.refinery_minor_share_bund)
                && prob(self.accidents.refinery_minor_share_plain)
                && prob(self.accidents.refinery_loss_share_bund)
                && prob(self.accidents.refinery_loss_share_plain)
                && prob(self.accidents.refinery_burn_share)
                && prob(self.accidents.mine_minor_share)
                && prob(self.accidents.minor_repair_fraction)
                && prob(self.accidents.major_repair_fraction),
            "invalid explosives settings",
        )
    }

    pub fn price_per_kg(&self, kind: ExplosiveKind) -> f64 {
        match kind {
            ExplosiveKind::BlackPowder => self.trade.black_powder_silver_per_kg,
            ExplosiveKind::Dynamite => self.trade.dynamite_silver_per_kg,
        }
    }

    pub fn magazine_capacity_kg(&self, size: MagazineSize) -> f64 {
        match size {
            MagazineSize::Small => self.magazine.small_capacity_kg,
            MagazineSize::Standard => self.magazine.standard_capacity_kg,
            MagazineSize::Large => self.magazine.large_capacity_kg,
        }
    }

    pub fn magazine_crew(&self, size: MagazineSize) -> u64 {
        match size {
            MagazineSize::Small => self.magazine.crew_small,
            MagazineSize::Standard => self.magazine.crew_standard,
            MagazineSize::Large => self.magazine.crew_large,
        }
    }

    pub fn magazine_construction_silver(&self, input: &MagazineInput) -> Result<u64> {
        let cap_t = self.magazine_capacity_kg(input.size) / 1000.0;
        let mut base = cap_t * self.magazine.construction_silver_per_t as f64;
        if input.masonry {
            base *= self.magazine.masonry_multiplier;
        }
        let mut total = charge_value(base)?;
        if input.lightning_conductor {
            total = total
                .checked_add(self.magazine.lightning_conductor_silver)
                .ok_or_else(|| error("magazine construction overflow"))?;
        }
        if input.earth_mound {
            total = total
                .checked_add(self.magazine.earth_mound_silver)
                .ok_or_else(|| error("magazine construction overflow"))?;
        }
        Ok(total)
    }

    pub fn blasting_kg_per_t(
        &self,
        choice: ExplosiveChoice,
        method: crate::regional::MiningMethod,
    ) -> f64 {
        match (choice, method) {
            (ExplosiveChoice::None, _) => 0.0,
            (ExplosiveChoice::BlackPowder, crate::regional::MiningMethod::Underground) => {
                self.mining.black_powder_kg_per_t_underground
            }
            (ExplosiveChoice::BlackPowder, crate::regional::MiningMethod::Open) => {
                self.mining.black_powder_kg_per_t_open
            }
            (ExplosiveChoice::Dynamite, crate::regional::MiningMethod::Underground) => {
                self.mining.dynamite_kg_per_t_underground
            }
            (ExplosiveChoice::Dynamite, crate::regional::MiningMethod::Open) => {
                self.mining.dynamite_kg_per_t_open
            }
        }
    }

    pub fn productivity_multiplier(&self, choice: ExplosiveChoice, mineral: Mineral) -> f64 {
        match choice {
            ExplosiveChoice::None => 1.0,
            ExplosiveChoice::BlackPowder => self.mining.black_powder_multiplier,
            ExplosiveChoice::Dynamite => {
                if mineral == Mineral::Coal {
                    self.mining.dynamite_coal_multiplier
                } else {
                    self.mining.dynamite_hard_rock_multiplier
                }
            }
        }
    }

    pub fn repair_cost(&self, construction_silver: u64, level: DamageLevel) -> Result<u64> {
        let fraction = match level {
            DamageLevel::Minor => self.accidents.minor_repair_fraction,
            DamageLevel::Major => self.accidents.major_repair_fraction,
        };
        charge_value((construction_silver as f64 * fraction).max(1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplosiveKind {
    BlackPowder,
    Dynamite,
}

impl ExplosiveKind {
    pub const ALL: [Self; 2] = [Self::BlackPowder, Self::Dynamite];

    pub fn code(self) -> &'static str {
        match self {
            Self::BlackPowder => BLACK_POWDER_ITEM,
            Self::Dynamite => DYNAMITE_ITEM,
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            BLACK_POWDER_ITEM => Some(Self::BlackPowder),
            DYNAMITE_ITEM => Some(Self::Dynamite),
            _ => None,
        }
    }

    pub fn record(self) -> &'static str {
        match self {
            Self::BlackPowder => BLACK_POWDER_RECORD,
            Self::Dynamite => DYNAMITE_RECORD,
        }
    }

    pub fn lot(self, kg: f64) -> Lot {
        let components = if kg > 0.0 {
            vec![Component::Unresolved {
                record: self.record().into(),
                mass_kg: kg,
            }]
        } else {
            Vec::new()
        };
        Lot::new(self.record(), "commercial", components)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplosiveChoice {
    #[default]
    None,
    BlackPowder,
    Dynamite,
}

impl ExplosiveChoice {
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::BlackPowder => BLACK_POWDER_ITEM,
            Self::Dynamite => DYNAMITE_ITEM,
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "none" => Some(Self::None),
            BLACK_POWDER_ITEM => Some(Self::BlackPowder),
            DYNAMITE_ITEM => Some(Self::Dynamite),
            _ => None,
        }
    }

    pub fn kind(self) -> Option<ExplosiveKind> {
        match self {
            Self::None => None,
            Self::BlackPowder => Some(ExplosiveKind::BlackPowder),
            Self::Dynamite => Some(ExplosiveKind::Dynamite),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MagazineSize {
    Small,
    Standard,
    Large,
}

impl MagazineSize {
    pub fn code(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Standard => "standard",
            Self::Large => "large",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "small" => Some(Self::Small),
            "standard" => Some(Self::Standard),
            "large" => Some(Self::Large),
            _ => None,
        }
    }

    pub fn grams(self) -> Result<u64> {
        let kg = ExplosivesSettings::bundled()?.magazine_capacity_kg(self);
        Ok((kg * 1000.0).round() as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MagazineInput {
    pub size: MagazineSize,
    pub masonry: bool,
    pub lightning_conductor: bool,
    pub earth_mound: bool,
    pub separate_storage: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MagazineState {
    pub input: MagazineInput,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub black_powder: Option<Lot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamite: Option<Lot>,
}

impl MagazineState {
    pub fn new(input: MagazineInput) -> Self {
        Self {
            input,
            black_powder: None,
            dynamite: None,
        }
    }

    pub fn lot(&self, kind: ExplosiveKind) -> Option<&Lot> {
        match kind {
            ExplosiveKind::BlackPowder => self.black_powder.as_ref(),
            ExplosiveKind::Dynamite => self.dynamite.as_ref(),
        }
    }

    pub fn kind_kg(&self, kind: ExplosiveKind) -> f64 {
        self.lot(kind).map_or(0.0, |l| {
            l.components
                .iter()
                .map(|c| match c {
                    Component::Unresolved { mass_kg, .. } => *mass_kg,
                    _ => 0.0,
                })
                .sum()
        })
    }

    pub fn total_kg(&self) -> f64 {
        self.kind_kg(ExplosiveKind::BlackPowder) + self.kind_kg(ExplosiveKind::Dynamite)
    }

    pub fn capacity_kg(&self) -> Result<f64> {
        Ok(ExplosivesSettings::bundled()?.magazine_capacity_kg(self.input.size))
    }

    pub fn free_kg(&self) -> Result<f64> {
        Ok((self.capacity_kg()? - self.total_kg()).max(0.0))
    }

    pub fn add_lot(&mut self, kind: ExplosiveKind, lot: Lot) -> Result<()> {
        let slot = match kind {
            ExplosiveKind::BlackPowder => &mut self.black_powder,
            ExplosiveKind::Dynamite => &mut self.dynamite,
        };
        let next = match slot.take() {
            Some(held) => held.merged(&lot).map_err(error)?,
            None => lot,
        };
        if next.components.is_empty() {
            *slot = None;
        } else {
            *slot = Some(next);
        }
        Ok(())
    }

    pub fn take_kg(&mut self, kind: ExplosiveKind, kg: f64) -> Result<Option<Lot>> {
        if kg <= 0.0 {
            return Ok(None);
        }
        let slot = match kind {
            ExplosiveKind::BlackPowder => &mut self.black_powder,
            ExplosiveKind::Dynamite => &mut self.dynamite,
        };
        let Some(held) = slot.take() else {
            return Ok(None);
        };
        let total = held
            .components
            .iter()
            .map(|c| match c {
                Component::Unresolved { mass_kg, .. } => *mass_kg,
                _ => 0.0,
            })
            .sum::<f64>();
        if total <= 1e-12 {
            return Ok(None);
        }
        if kg >= total - 1e-12 {
            return Ok(Some(held));
        }
        let (taken, rest) = held.split(kg / total).map_err(error)?;
        *slot = Some(rest);
        Ok(Some(taken))
    }

    pub fn validate(&self) -> Result<()> {
        let cap = self.capacity_kg()?;
        let s = ExplosivesSettings::bundled()?;
        if cap > s.magazine.require_safeguard_above_kg {
            ensure(
                self.input.masonry || self.input.lightning_conductor,
                "magazine >500 kg needs masonry or lightning conductor",
            )?;
        }
        let total = self.total_kg();
        ensure(
            total.is_finite() && total >= 0.0 && total <= cap + 1e-6,
            "magazine stock exceeds capacity",
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplosiveOrder {
    pub grams_per_day: u64,
    pub silver_per_kg: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped_full: bool,
}

impl ExplosiveOrder {
    pub fn validate(&self) -> Result<bool> {
        let max_g = ExplosivesSettings::bundled()?.trade.max_order_grams_per_day;
        Ok(self.grams_per_day > 0
            && self.grams_per_day <= max_g
            && self.silver_per_kg.is_finite()
            && self.silver_per_kg > 0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DamageLevel {
    Minor,
    Major,
}

impl DamageLevel {
    pub fn code(self) -> &'static str {
        match self {
            Self::Minor => "minor",
            Self::Major => "major",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccidentCause {
    EquipmentFailure,
    ExternalFire,
    TransportAccident,
}

impl AccidentCause {
    pub fn code(self) -> &'static str {
        match self {
            Self::EquipmentFailure => "equipment_failure",
            Self::ExternalFire => "external_fire",
            Self::TransportAccident => "transport_accident",
        }
    }
}

/// FERM2-3: the weight of a kg of ether in the fire stock, against a kg of
/// ethanol (and of the refinery's lamp oil) [provisional].
pub const ETHER_FIRE_WEIGHT: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IncidentKind {
    Magazine,
    Refinery,
    Mine,
    /// FERM1-2: a distillery's stock of high-strength ethanol.
    Distillery,
    /// FERM2-3: a solvent works' stock of ether.
    SolventWorks,
    Cs2Works,
    /// NUC1f: radioactive liquid or product spilt in a nuclear works.
    RadioactiveSpill,
    /// NUC1f: radioactive dust of the feed.
    RadioactiveDust,
    /// ENV2: leaks of the chlorosilane works and the fluoride works.
    ChlorosilaneLeak,
    FluorideLeak,
}

impl IncidentKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Magazine => "magazine",
            Self::Refinery => "refinery",
            Self::Mine => "mine",
            Self::Distillery => "distillery",
            Self::SolventWorks => "solvent_works",
            Self::Cs2Works => "cs2_works",
            Self::RadioactiveSpill => "radioactive_spill",
            Self::RadioactiveDust => "radioactive_dust",
            Self::ChlorosilaneLeak => "chlorosilane_leak",
            Self::FluorideLeak => "fluoride_leak",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IncidentAdvice {
    InstallLightningConductor,
    BuildEarthMound,
    ReduceStock,
    SeparateStorage,
    UseMasonry,
    BuildBund,
    InstallWaterSealTank,
    InstallVentilationIsolation,
    /// NUC1f.
    FitDripTray,
    EnclosePowders,
    /// ENV2.
    SealJoints,
}

impl IncidentAdvice {
    pub fn code(self) -> &'static str {
        match self {
            Self::InstallLightningConductor => "lightning_conductor",
            Self::BuildEarthMound => "earth_mound",
            Self::ReduceStock => "reduce_stock",
            Self::SeparateStorage => "separate_storage",
            Self::UseMasonry => "masonry",
            Self::BuildBund => "bund",
            Self::InstallWaterSealTank => "water_seal_tank",
            Self::InstallVentilationIsolation => "ventilation_isolation",
            Self::FitDripTray => "drip_tray",
            Self::EnclosePowders => "dust_enclosure",
            Self::SealJoints => "seal_joints",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncidentRecord {
    /// The region industry's day (completed days); the screens show the
    /// planet's day, one more.
    pub day: u64,
    pub kind: IncidentKind,
    pub facility_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mineral: Option<Mineral>,
    pub cause: AccidentCause,
    pub lost_kg: f64,
    pub damage: DamageLevel,
    pub nearby_damaged: u32,
    pub city_compensation_silver: u64,
    pub air_emitted_kg: f64,
    pub land_emitted_kg: f64,
    pub river_emitted_kg: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub advice: Vec<IncidentAdvice>,
    /// NUC1f: the activity left on the works' floor, Bq.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_bq: Option<f64>,
    /// ENV2: the daily-average concentration of the leaked gas in the city's air, µg/m³
    /// (where the city lies downwind in the air model's range).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground_ug_m3: Option<f64>,
}

/// Pure SplitMix64 finalizer (same constants as chemifacta_world::generation::mix).
pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Deterministic uniform sample in [0.0, 1.0) keyed by (seed, day, tag, entity_id).
pub fn daily_uniform(seed: u64, day: u64, tag: u64, entity_id: u64) -> f64 {
    let h = splitmix64(
        seed ^ splitmix64(day.wrapping_mul(0x517c_c1b7_2722_0a95))
            ^ splitmix64(tag.wrapping_mul(0x9e37_79b9_7f4a_7c15))
            ^ splitmix64(entity_id),
    );
    (h >> 11) as f64 / ((1u64 << 53) as f64)
}

pub fn distance_sq_m(a: Position, b: Position) -> u64 {
    let dx = (i64::from(a.x_m) - i64::from(b.x_m)).unsigned_abs();
    let dz = (i64::from(a.z_m) - i64::from(b.z_m)).unsigned_abs();
    dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz))
}

pub fn pick_cause(u: f64, equip_w: f64, fire_w: f64, trans_w: f64) -> AccidentCause {
    let total = equip_w + fire_w + trans_w;
    if total <= 0.0 {
        return AccidentCause::EquipmentFailure;
    }
    let x = u * total;
    if x < equip_w {
        AccidentCause::EquipmentFailure
    } else if x < equip_w + fire_w {
        AccidentCause::ExternalFire
    } else {
        AccidentCause::TransportAccident
    }
}

/// Where a mine's explosive comes from (magazine id, kg) and the haul silver.
pub type MineExplosivePlan = (Vec<(u64, f64)>, u64);

pub fn checked_magazine_input(input: MagazineInput) -> Result<MagazineInput> {
    let s = ExplosivesSettings::bundled()?;
    let cap_kg = s.magazine_capacity_kg(input.size);
    if cap_kg > s.magazine.require_safeguard_above_kg
        && !input.masonry
        && !input.lightning_conductor
    {
        return Err(refusal(WorksRefusal::MagazineNeedsMasonryOrLightning));
    }
    Ok(input)
}

impl RegionalIndustry {
    fn refinery_stock_kgs(&self) -> Result<(f64, f64, f64)> {
        Ok((
            self.works_item_kg(NAPHTHA)?,
            self.works_item_kg(LAMP_OIL)?,
            self.works_item_kg(OFF_SPEC_LAMP_OIL)?,
        ))
    }

    pub(super) fn magazine_item_kg(&self, kind: ExplosiveKind) -> f64 {
        self.works
            .values()
            .filter_map(|w| w.magazine.as_ref())
            .map(|m| m.kind_kg(kind))
            .sum()
    }

    /// Check magazine siting rules (distance to city, other facilities/mines, other magazines).
    fn check_magazine_siting(
        &self,
        region: &Region,
        position: Position,
        input: MagazineInput,
    ) -> Result<()> {
        let s = ExplosivesSettings::bundled()?;
        self.check_land(position)?;
        let city = region
            .truth()
            .cities()
            .first()
            .ok_or_else(|| error("region city"))?;
        let min_city_sq = u64::from(s.magazine.min_city_distance_m).saturating_pow(2);
        if distance_sq_m(position, city.position) < min_city_sq {
            return Err(refusal(WorksRefusal::MagazineTooCloseToCity));
        }
        let fac_dist = if input.earth_mound {
            s.magazine.min_facility_distance_mounded_m
        } else {
            s.magazine.min_facility_distance_m
        };
        let min_fac_sq = u64::from(fac_dist).saturating_pow(2);
        for f in self.factories.values() {
            if distance_sq_m(position, f.position) < min_fac_sq {
                return Err(refusal(WorksRefusal::MagazineTooCloseToFacility));
            }
        }
        for m in self.mines.values() {
            if distance_sq_m(position, m.position) < min_fac_sq {
                return Err(refusal(WorksRefusal::MagazineTooCloseToFacility));
            }
        }
        for w in self.works.values() {
            if let Some(other) = &w.magazine {
                let mag_dist = if input.earth_mound || other.input.earth_mound {
                    s.magazine.min_magazine_distance_mounded_m
                } else {
                    s.magazine.min_magazine_distance_m
                };
                if distance_sq_m(position, w.position) < u64::from(mag_dist).saturating_pow(2) {
                    return Err(refusal(WorksRefusal::MagazineTooCloseToMagazine));
                }
            } else {
                let other_dist = if input.earth_mound {
                    s.magazine.min_facility_distance_mounded_m
                } else {
                    s.magazine.min_facility_distance_m
                };
                if distance_sq_m(position, w.position) < u64::from(other_dist).saturating_pow(2) {
                    return Err(refusal(WorksRefusal::MagazineTooCloseToFacility));
                }
            }
        }
        for p in self.petroleum_works().wells().values() {
            if distance_sq_m(position, p.position) < min_fac_sq {
                return Err(refusal(WorksRefusal::MagazineTooCloseToFacility));
            }
        }
        for p in self.petroleum_works().pits().values() {
            if distance_sq_m(position, p.position) < min_fac_sq {
                return Err(refusal(WorksRefusal::MagazineTooCloseToFacility));
            }
        }
        Ok(())
    }

    /// ACID2e 「見積もる」 for a powder magazine.
    pub fn quote_magazine(
        &self,
        region: &Region,
        economy: &crate::Economy,
        position: Position,
        input: MagazineInput,
    ) -> Result<WorksQuote> {
        let input = checked_magazine_input(input)?;
        self.check_magazine_siting(region, position, input)?;
        let s = ExplosivesSettings::bundled()?;
        let settings = WorksSettings::bundled()?;
        let construction = s.magazine_construction_silver(&input)?;
        let crew = s.magazine_crew(input.size);
        let mut quote = self.electric_quote(
            economy,
            WorksKind::PowderMagazine,
            position,
            construction,
            crew,
        )?;
        quote.grams_per_day = input.size.grams()?;
        quote.upkeep_per_day = settings.upkeep_per_day(construction)?;
        quote.magazine = Some(input);
        Ok(quote)
    }

    /// ACID2e 「建設する」 for a powder magazine.
    pub fn build_magazine_in(
        &mut self,
        region: &Region,
        position: Position,
        input: MagazineInput,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_magazine(region, economy, position, input)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// ACID2e 「避雷針を付ける」 on an existing powder magazine.
    pub fn add_magazine_lightning(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let s = ExplosivesSettings::bundled()?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let mag = works
            .magazine
            .as_mut()
            .filter(|m| !m.input.lightning_conductor)
            .ok_or_else(|| refusal(WorksRefusal::InvalidMagazine))?;
        mag.input.lightning_conductor = true;
        let cost = s.magazine.lightning_conductor_silver;
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// ACID2e 「土堤を築く」 on an existing powder magazine.
    pub fn add_magazine_mound(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let s = ExplosivesSettings::bundled()?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let mag = works
            .magazine
            .as_mut()
            .filter(|m| !m.input.earth_mound)
            .ok_or_else(|| refusal(WorksRefusal::InvalidMagazine))?;
        mag.input.earth_mound = true;
        let cost = s.magazine.earth_mound_silver;
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// ACID2e 「防油堤を築く」 on a refinery.
    pub fn add_refinery_bund(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let s = ExplosivesSettings::bundled()?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let r = works
            .refinery
            .as_mut()
            .filter(|r| !r.bund)
            .ok_or_else(|| refusal(WorksRefusal::InvalidRefinerySafeguard))?;
        r.bund = true;
        let cost = s.refinery_safeguards.bund_silver;
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// ACID2e 「避雷針を付ける」 on a refinery.
    pub fn add_refinery_lightning(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let s = ExplosivesSettings::bundled()?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let r = works
            .refinery
            .as_mut()
            .filter(|r| !r.lightning_conductor)
            .ok_or_else(|| refusal(WorksRefusal::InvalidRefinerySafeguard))?;
        r.lightning_conductor = true;
        let cost = s.refinery_safeguards.lightning_conductor_silver;
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    pub fn explosive_orders(&self) -> &BTreeMap<ExplosiveKind, ExplosiveOrder> {
        &self.explosive_orders
    }

    pub fn explosive_order(&self, kind: ExplosiveKind) -> Option<ExplosiveOrder> {
        self.explosive_orders.get(&kind).copied()
    }

    /// Configure standing city-merchant explosive order (`grams_per_day == 0` stops it).
    pub fn set_explosive_order(
        &mut self,
        kind: ExplosiveKind,
        grams_per_day: u64,
        silver_per_kg: f64,
    ) -> Result<()> {
        if grams_per_day == 0 {
            self.explosive_orders.remove(&kind);
            return Ok(());
        }
        let order = ExplosiveOrder {
            grams_per_day,
            silver_per_kg,
            stopped_full: false,
        };
        if !order.validate()? {
            return Err(refusal(WorksRefusal::InvalidExplosiveOrder));
        }
        self.explosive_orders.insert(kind, order);
        Ok(())
    }

    pub fn incidents(&self) -> &[IncidentRecord] {
        &self.incidents
    }

    /// TXT3: the advice of an incident record that still applies to its
    /// facility now: only the safeguards the facility has not got yet, and
    /// 「在庫を減らす」 only while the stock is still above the line the
    /// advice was given for. A facility that is gone has none. The record
    /// itself (and so the saved state) is not changed.
    pub fn outstanding_advice(&self, rec: &IncidentRecord) -> Vec<IncidentAdvice> {
        let Some(w) = self.works.get(&rec.facility_id) else {
            return Vec::new();
        };
        let Ok(s) = ExplosivesSettings::bundled() else {
            return rec.advice.clone();
        };
        rec.advice
            .iter()
            .copied()
            .filter(|a| {
                if let Some(m) = &w.magazine {
                    match a {
                        IncidentAdvice::InstallLightningConductor => !m.input.lightning_conductor,
                        IncidentAdvice::BuildEarthMound => !m.input.earth_mound,
                        IncidentAdvice::SeparateStorage => !m.input.separate_storage,
                        IncidentAdvice::UseMasonry => !m.input.masonry,
                        IncidentAdvice::ReduceStock => m.total_kg() > s.magazine.small_capacity_kg,
                        IncidentAdvice::BuildBund => false,
                        IncidentAdvice::InstallWaterSealTank => false,
                        IncidentAdvice::InstallVentilationIsolation => false,
                        IncidentAdvice::FitDripTray => false,
                        IncidentAdvice::EnclosePowders => false,
                        IncidentAdvice::SealJoints => false,
                    }
                } else if let Some(r) = &w.refinery {
                    match a {
                        IncidentAdvice::BuildBund => !r.bund,
                        IncidentAdvice::InstallLightningConductor => !r.lightning_conductor,
                        IncidentAdvice::ReduceStock => {
                            self.refinery_stock_kgs().is_ok_and(|(naphtha, lamp, off)| {
                                naphtha + lamp + off > s.accidents.refinery_reference_stock_kg
                            })
                        }
                        _ => false,
                    }
                } else if let Some(f) = &w.ferm {
                    match a {
                        IncidentAdvice::BuildBund => !f.bund,
                        IncidentAdvice::InstallLightningConductor => !f.lightning_conductor,
                        IncidentAdvice::ReduceStock => self
                            .strong_ethanol_kg()
                            .is_ok_and(|kg| kg > s.accidents.refinery_reference_stock_kg),
                        IncidentAdvice::InstallVentilationIsolation => {
                            f.leak.is_some_and(|l| !l.ventilation)
                        }
                        IncidentAdvice::SealJoints => f.leak.is_some_and(|l| !l.sealing),
                        _ => false,
                    }
                } else if let Some(n) = &w.nuc {
                    match a {
                        IncidentAdvice::FitDripTray => !n.safety.drip_tray,
                        IncidentAdvice::EnclosePowders => !n.safety.dust_enclosure,
                        _ => false,
                    }
                } else if let Some(cs) = &w.cs2_works {
                    let Ok(cs_set) = super::cellulose::CelluloseWorksSettings::bundled() else {
                        return true;
                    };
                    match a {
                        IncidentAdvice::InstallWaterSealTank => !cs.water_seal_tank,
                        IncidentAdvice::InstallVentilationIsolation => !cs.ventilation_isolation,
                        IncidentAdvice::InstallLightningConductor => !cs.lightning_conductor,
                        IncidentAdvice::ReduceStock => {
                            self.works_item_kg(CARBON_DISULFIDE).unwrap_or(0.0)
                                > cs_set.cs2_safety.reference_stock_kg
                        }
                        _ => false,
                    }
                } else {
                    false
                }
            })
            .collect()
    }

    /// Total free capacity (kg) across all undamaged powder magazines in this region.
    pub fn magazine_free_kg(&self) -> Result<f64> {
        let mut total = 0.0;
        for w in self.works.values() {
            if w.damaged.is_none()
                && let Some(m) = &w.magazine
            {
                total += m.free_kg()?;
            }
        }
        Ok(total)
    }

    /// Place `lot` into undamaged magazines up to free capacity; return any excess.
    pub(super) fn store_explosive_in_magazines(
        &mut self,
        kind: ExplosiveKind,
        mut lot: Lot,
    ) -> Result<Option<Lot>> {
        let total = lot_kg(&lot)?;
        if total <= 1e-12 {
            return Ok(None);
        }
        let ids: Vec<u64> = self
            .works
            .iter()
            .filter_map(|(id, w)| (w.damaged.is_none() && w.magazine.is_some()).then_some(*id))
            .collect();
        let mut remaining_kg = total;
        for id in ids {
            if remaining_kg <= 1e-12 {
                return Ok(None);
            }
            let mag = self
                .works
                .get_mut(&id)
                .and_then(|w| w.magazine.as_mut())
                .ok_or_else(|| error("magazine missing"))?;
            let free = mag.free_kg()?;
            if free <= 1e-12 {
                continue;
            }
            let take = remaining_kg.min(free);
            if take >= remaining_kg - 1e-12 {
                mag.add_lot(kind, lot)?;
                return Ok(None);
            }
            let (part, rest) = lot.split(take / remaining_kg).map_err(error)?;
            mag.add_lot(kind, part)?;
            lot = rest;
            remaining_kg -= take;
        }
        Ok(Some(lot))
    }

    /// Buy ordered commercial explosives into undamaged powder magazines.
    pub(in crate::regional) fn buy_explosives(
        &mut self,
        funds: &mut u64,
        charges: &mut Vec<(LedgerCategory, u64, String)>,
    ) -> Result<()> {
        if self.explosive_orders.is_empty() {
            return Ok(());
        }
        for kind in ExplosiveKind::ALL {
            let Some(mut order) = self.explosive_orders.get(&kind).copied() else {
                continue;
            };
            let free_kg = self.magazine_free_kg()?;
            let free_grams = (free_kg * 1000.0).floor() as u64;
            if free_grams == 0 {
                order.stopped_full = true;
                self.explosive_orders.insert(kind, order);
                continue;
            }
            order.stopped_full = false;
            self.explosive_orders.insert(kind, order);
            let cost_of = |grams: u64| charge_value(grams as f64 / 1000.0 * order.silver_per_kg);
            let mut grams = order.grams_per_day.min(free_grams);
            if cost_of(grams)? > *funds {
                grams = grams.min((*funds as f64 / order.silver_per_kg * 1000.0).floor() as u64);
                while grams > 0 && cost_of(grams)? > *funds {
                    grams = grams.saturating_sub(1000);
                }
            }
            if grams == 0 {
                continue;
            }
            let cost = cost_of(grams)?;
            let lot = kind.lot(grams as f64 / 1000.0);
            self.works_account.inputs.add_lot(&lot)?;
            let excess = self.store_explosive_in_magazines(kind, lot)?;
            ensure(
                excess.is_none(),
                "explosive stored within magazine capacity",
            )?;
            *funds -= cost;
            if cost > 0 {
                let ledger_key = match kind {
                    ExplosiveKind::BlackPowder => crate::saved::LEDGER_BLACK_POWDER,
                    ExplosiveKind::Dynamite => crate::saved::LEDGER_DYNAMITE,
                };
                charges.push((LedgerCategory::FuelAndRawMaterial, cost, ledger_key.into()));
            }
        }
        Ok(())
    }

    pub(super) fn explosive_to_city(
        &self,
        region: &Region,
        kind: ExplosiveKind,
        kg: f64,
    ) -> Result<super::ItemPlan> {
        let mut road = self.haul(region)?;
        let city = road.city;
        let mut sources: Vec<(Option<Position>, f64, f64, u64)> = Vec::new();
        if let Some(lot) = self.works_store.get(kind.code()) {
            let store_kg = lot_kg(lot)?;
            if store_kg > 1e-12 {
                sources.push((None, store_kg, 0.0, 0));
            }
        }
        for (id, w) in &self.works {
            if w.damaged.is_none()
                && let Some(m) = &w.magazine
            {
                let k = m.kind_kg(kind);
                if k > 1e-12 {
                    let rate = road
                        .per_kg(region, w.position, city)?
                        .ok_or_else(|| error("a magazine has no road to the city"))?;
                    sources.push((Some(w.position), k, rate, *id));
                }
            }
        }
        sources.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.3.cmp(&b.3)));
        let held: f64 = sources.iter().map(|s| s.1).sum();
        let target = kg.min(held);
        let mut plan = super::ItemPlan::default();
        let mut left = target;
        for (pos, avail, rate, _) in sources {
            if left <= 0.0 {
                break;
            }
            let take = left.min(avail);
            if take <= 0.0 {
                continue;
            }
            left -= take;
            plan.kg += take;
            plan.freight += take * rate;
            plan.parts.push((pos, take));
        }
        Ok(plan)
    }

    pub(super) fn take_explosive_for_shipment(
        &mut self,
        region: &Region,
        kind: ExplosiveKind,
        kg: f64,
    ) -> Result<Lot> {
        let mut road = self.haul(region)?;
        let city = road.city;
        let mut mag_ids: Vec<(f64, u64, f64)> = Vec::new();
        for (id, w) in &self.works {
            if w.damaged.is_none()
                && let Some(m) = &w.magazine
            {
                let k = m.kind_kg(kind);
                if k > 1e-12 {
                    let rate = road
                        .per_kg(region, w.position, city)?
                        .ok_or_else(|| error("a magazine has no road to the city"))?;
                    mag_ids.push((rate, *id, k));
                }
            }
        }
        mag_ids.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let mut out: Option<Lot> = None;
        let mut left = kg.max(0.0);
        if left > 0.0
            && let Some(store_lot) = self.store_take_even(kind.code(), left)?
        {
            left = (left - lot_kg(&store_lot)?).max(0.0);
            out = Some(store_lot);
        }
        for (_, id, avail) in mag_ids {
            if left <= 1e-12 {
                break;
            }
            let take = left.min(avail);
            if let Some(part) = self
                .works
                .get_mut(&id)
                .and_then(|w| w.magazine.as_mut())
                .map(|m| m.take_kg(kind, take))
                .transpose()?
                .flatten()
            {
                left = (left - lot_kg(&part)?).max(0.0);
                out = Some(match out {
                    Some(prev) => prev.merged(&part).map_err(error)?,
                    None => part,
                });
            }
        }
        out.ok_or_else(|| error("no explosive to ship"))
    }

    pub(in crate::regional) fn plan_mine_explosive(
        &self,
        region: &Region,
        mine_pos: Position,
        kind: ExplosiveKind,
        need_kg: f64,
    ) -> Result<Option<MineExplosivePlan>> {
        if need_kg <= 0.0 {
            return Ok(Some((Vec::new(), 0)));
        }
        let has_any = self.works.values().any(|w| {
            w.damaged.is_none() && w.magazine.as_ref().is_some_and(|m| m.kind_kg(kind) > 1e-12)
        });
        if !has_any {
            return Ok(None);
        }
        let mut road = self.haul(region)?;
        let mut candidates: Vec<(f64, u64, f64)> = Vec::new();
        for (id, w) in &self.works {
            if w.damaged.is_none()
                && let Some(m) = &w.magazine
            {
                let avail = m.kind_kg(kind);
                if avail > 1e-12
                    && let Some(rate) = road.per_kg(region, w.position, mine_pos)?
                {
                    candidates.push((rate, *id, avail));
                }
            }
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let total_avail: f64 = candidates.iter().map(|c| c.2).sum();
        if total_avail + 1e-9 < need_kg {
            return Ok(None);
        }
        let mut parts = Vec::new();
        let mut haul = 0.0;
        let mut left = need_kg;
        for (rate, id, avail) in candidates {
            if left <= 1e-12 {
                break;
            }
            let take = left.min(avail);
            if take <= 1e-12 {
                continue;
            }
            parts.push((id, take));
            haul += take * rate;
            left -= take;
        }
        Ok(Some((parts, charge_value(haul)?)))
    }

    pub(in crate::regional) fn take_mine_explosive(
        &mut self,
        mine_id: u64,
        mine_pos: Position,
        kind: ExplosiveKind,
        parts: &[(u64, f64)],
        day: u64,
    ) -> Result<f64> {
        let mut merged: Option<Lot> = None;
        let mut total = 0.0;
        for &(id, take) in parts {
            let mag = self
                .works
                .get_mut(&id)
                .and_then(|w| w.magazine.as_mut())
                .ok_or_else(|| error("magazine disappeared during blasting"))?;
            if let Some(part) = mag.take_kg(kind, take)? {
                total += lot_kg(&part)?;
                merged = Some(match merged {
                    Some(prev) => prev.merged(&part).map_err(error)?,
                    None => part,
                });
            }
        }
        if let Some(lot) = merged {
            self.release_lot(
                mine_id,
                "mine-blasting",
                ReleaseTo::Land,
                mine_pos,
                lot,
                day,
            )?;
        }
        Ok(total)
    }

    pub fn works_repair_cost(&self, id: u64) -> Result<Option<u64>> {
        let w = self
            .works
            .get(&id)
            .ok_or_else(|| refusal(WorksRefusal::UnknownWorks))?;
        w.damaged
            .map(|lvl| ExplosivesSettings::bundled()?.repair_cost(w.construction_silver, lvl))
            .transpose()
    }

    pub fn factory_repair_cost(&self, id: u64) -> Result<Option<u64>> {
        let f = self
            .factories
            .get(&id)
            .ok_or_else(|| error("unknown factory"))?;
        let Some(lvl) = f.damaged else {
            return Ok(None);
        };
        let mut f = f.clone();
        let extra = f.hcl_absorber.as_ref().map_or(0, |a| a.construction_silver);
        let c = f.process()?.construction_silver.saturating_add(extra);
        Ok(Some(ExplosivesSettings::bundled()?.repair_cost(c, lvl)?))
    }

    pub fn mine_repair_cost(&self, id: u64) -> Result<Option<u64>> {
        let m = self.mines.get(&id).ok_or_else(|| {
            crate::regional::mine::refusal(crate::regional::mine::MineRefusal::UnknownMine)
        })?;
        m.damaged
            .map(|lvl| ExplosivesSettings::bundled()?.repair_cost(m.construction_silver, lvl))
            .transpose()
    }

    /// Repair a damaged works; returns the silver paid.
    pub fn repair_works(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let cost = self
            .works_repair_cost(id)?
            .ok_or_else(|| refusal(WorksRefusal::NotDamaged))?;
        let mut next = self.clone();
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Upkeep,
            cost,
            crate::saved::LEDGER_REPAIR,
            ledger_region,
        )?;
        let w = next.works_mut(id)?;
        w.damaged = None;
        if w.reason == Some(WorksReason::Damaged) {
            w.reason = None;
        }
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// Repair a damaged factory; returns the silver paid.
    pub fn repair_factory(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let cost = self
            .factory_repair_cost(id)?
            .ok_or_else(|| refusal(WorksRefusal::NotDamaged))?;
        let mut next = self.clone();
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Upkeep,
            cost,
            crate::saved::LEDGER_REPAIR,
            ledger_region,
        )?;
        let f = next
            .factories
            .get_mut(&id)
            .ok_or_else(|| error("unknown factory"))?;
        f.damaged = None;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// Repair a damaged mine; returns the silver paid.
    pub fn repair_mine(
        &mut self,
        id: u64,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let cost = self
            .mine_repair_cost(id)?
            .ok_or_else(|| refusal(WorksRefusal::NotDamaged))?;
        let mut next = self.clone();
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Upkeep,
            cost,
            crate::saved::LEDGER_REPAIR,
            ledger_region,
        )?;
        let m = next.mines.get_mut(&id).ok_or_else(|| {
            crate::regional::mine::refusal(crate::regional::mine::MineRefusal::UnknownMine)
        })?;
        m.damaged = None;
        if m.reason == Some(crate::regional::mine::MineReason::Damaged) {
            m.reason = None;
        }
        *self = next;
        *economy = account;
        Ok(cost)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_spread_damage(
        &mut self,
        source_works: Option<u64>,
        source_mine: Option<u64>,
        center: Position,
        radius_m: u32,
        city_pos: Position,
        city_radius_m: u32,
        comp_silver: u64,
        funds: &mut u64,
        charges: &mut Vec<(LedgerCategory, u64, String)>,
    ) -> (u32, u64) {
        let mut nearby = 0u32;
        if radius_m > 0 {
            let r_sq = u64::from(radius_m).saturating_pow(2);
            let work_ids: Vec<u64> = self.works.keys().copied().collect();
            for id in work_ids {
                if Some(id) == source_works {
                    continue;
                }
                let w = self.works.get_mut(&id).expect("work id");
                if w.damaged.is_none() && distance_sq_m(center, w.position) <= r_sq {
                    w.damaged = Some(DamageLevel::Minor);
                    w.reason = Some(WorksReason::Damaged);
                    nearby += 1;
                }
            }
            let fac_ids: Vec<u64> = self.factories.keys().copied().collect();
            for id in fac_ids {
                let f = self.factories.get_mut(&id).expect("factory id");
                if f.damaged.is_none() && distance_sq_m(center, f.position) <= r_sq {
                    f.damaged = Some(DamageLevel::Minor);
                    f.status = crate::regional::FactoryStatus::Stopped;
                    nearby += 1;
                }
            }
            let mine_ids: Vec<u64> = self.mines.keys().copied().collect();
            for id in mine_ids {
                if Some(id) == source_mine {
                    continue;
                }
                let m = self.mines.get_mut(&id).expect("mine id");
                if m.damaged.is_none() && distance_sq_m(center, m.position) <= r_sq {
                    m.damaged = Some(DamageLevel::Minor);
                    m.reason = Some(crate::regional::mine::MineReason::Damaged);
                    nearby += 1;
                }
            }
        }
        let mut paid = 0u64;
        if comp_silver > 0
            && city_radius_m > 0
            && distance_sq_m(center, city_pos) <= u64::from(city_radius_m).saturating_pow(2)
        {
            paid = comp_silver.min(*funds);
            if paid > 0 {
                *funds -= paid;
                charges.push((
                    LedgerCategory::Disposal,
                    paid,
                    crate::saved::LEDGER_COMPENSATION.into(),
                ));
            }
        }
        (nearby, paid)
    }

    /// Evaluate daily deterministic accidents for magazines, refineries, and blasting mines.
    pub(in crate::regional) fn run_accidents(
        &mut self,
        region: &Region,
        day: u64,
        mine_days: &BTreeMap<u64, crate::regional::mine::MineDay>,
        funds: &mut u64,
        charges: &mut Vec<(LedgerCategory, u64, String)>,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<Vec<IncidentRecord>> {
        let has_candidates = !self.works.is_empty()
            || self
                .mines
                .values()
                .any(|m| m.enabled && m.damaged.is_none() && !m.explosive.is_none());
        if !has_candidates {
            return Ok(Vec::new());
        }
        let s = ExplosivesSettings::bundled()?;
        let city_pos = region
            .truth()
            .cities()
            .first()
            .ok_or_else(|| error("region city"))?
            .position;
        let mut today = Vec::new();

        // NUC1f: the spills and dust of today's nuclear works go on the record.
        for (&id, w) in &self.works {
            let Some(r) = w.last.as_ref().filter(|r| r.day == day) else {
                continue;
            };
            for a in r.nuc.iter().flat_map(|n| &n.accidents) {
                let dust = a.kind == IncidentKind::RadioactiveDust;
                today.push(IncidentRecord {
                    day,
                    kind: a.kind,
                    facility_id: id,
                    mineral: None,
                    cause: if dust {
                        AccidentCause::EquipmentFailure
                    } else {
                        AccidentCause::TransportAccident
                    },
                    lost_kg: a.floor_kg + a.air_kg,
                    damage: DamageLevel::Minor,
                    nearby_damaged: 0,
                    city_compensation_silver: 0,
                    air_emitted_kg: a.air_kg,
                    land_emitted_kg: a.floor_kg,
                    river_emitted_kg: 0.0,
                    advice: vec![if dust {
                        IncidentAdvice::EnclosePowders
                    } else {
                        IncidentAdvice::FitDripTray
                    }],
                    activity_bq: Some(a.floor_bq),
                    ground_ug_m3: None,
                });
            }
        }

        let work_ids: Vec<u64> = self.works.keys().copied().collect();
        for id in work_ids {
            let Some(w_snapshot) = self.works.get(&id).cloned() else {
                continue;
            };
            if w_snapshot.damaged.is_some() {
                continue;
            }
            if let Some(mag_snap) = &w_snapshot.magazine {
                let held_kg = mag_snap.total_kg();
                if held_kg <= 1e-12 {
                    continue;
                }
                let w0 = s.accidents.magazine_base_daily_probability / 3.0;
                let equip_w = w0
                    * if mag_snap.input.separate_storage {
                        s.accidents.separate_prob_factor
                    } else {
                        1.0
                    };
                let fire_w = w0
                    * if mag_snap.input.lightning_conductor {
                        s.accidents.lightning_prob_factor
                    } else {
                        1.0
                    };
                let trans_w = w0;
                let prob = equip_w + fire_w + trans_w;
                let u = daily_uniform(self.seed, day, 0x4143_4944_3265_0101, id);
                if u >= prob {
                    continue;
                }
                let cause = pick_cause(u / prob.max(1e-15), equip_w, fire_w, trans_w);
                let v = daily_uniform(self.seed, day, 0x4143_4944_3265_0102, id);
                let damage = if mag_snap.input.masonry {
                    if v < s.accidents.magazine_minor_share_masonry {
                        DamageLevel::Minor
                    } else {
                        DamageLevel::Major
                    }
                } else if v < s.accidents.magazine_minor_share_plain {
                    DamageLevel::Minor
                } else {
                    DamageLevel::Major
                };
                let loss_frac = match (damage, mag_snap.input.masonry) {
                    (DamageLevel::Minor, true) => s.accidents.magazine_loss_minor_masonry,
                    (DamageLevel::Major, true) => s.accidents.magazine_loss_major_masonry,
                    (DamageLevel::Minor, false) => s.accidents.magazine_loss_minor_plain,
                    (DamageLevel::Major, false) => s.accidents.magazine_loss_major_plain,
                };
                let w_mut = self.works.get_mut(&id).expect("magazine exists");
                w_mut.damaged = Some(damage);
                w_mut.reason = Some(WorksReason::Damaged);
                let mag_mut = w_mut.magazine.as_mut().expect("magazine state");
                let bp_lost = mag_mut.take_kg(
                    ExplosiveKind::BlackPowder,
                    mag_snap.kind_kg(ExplosiveKind::BlackPowder) * loss_frac,
                )?;
                let dy_lost = mag_mut.take_kg(
                    ExplosiveKind::Dynamite,
                    mag_snap.kind_kg(ExplosiveKind::Dynamite) * loss_frac,
                )?;
                // FIX15: the two explosives are two materials, so each is
                // released as its own lot (a `Lot` merges one material only).
                let mut lost_kg = 0.0;
                let mut air_kg = 0.0;
                let mut land_kg = 0.0;
                for lot in [bp_lost, dy_lost].into_iter().flatten() {
                    lost_kg += lot_kg(&lot)?;
                    let (air_lot, land_lot) =
                        lot.split(s.accidents.magazine_air_share).map_err(error)?;
                    air_kg += lot_kg(&air_lot)?;
                    land_kg += lot_kg(&land_lot)?;
                    self.release_lot(
                        id,
                        "magazine-accident-air",
                        ReleaseTo::Air,
                        w_snapshot.position,
                        air_lot,
                        day,
                    )?;
                    self.release_lot(
                        id,
                        "magazine-accident-land",
                        ReleaseTo::Land,
                        w_snapshot.position,
                        land_lot,
                        day,
                    )?;
                }
                let base_band = match mag_snap.input.size {
                    MagazineSize::Small => s.accidents.band_small_m,
                    MagazineSize::Standard => s.accidents.band_standard_m,
                    MagazineSize::Large => s.accidents.band_large_m,
                };
                let mut radius = match damage {
                    DamageLevel::Minor => base_band / 2,
                    DamageLevel::Major => base_band,
                };
                if mag_snap.input.earth_mound {
                    radius /= 2;
                }
                let city_radius = if mag_snap.input.earth_mound {
                    s.accidents.magazine_city_radius_mounded_m
                } else {
                    s.accidents.magazine_city_radius_m
                };
                let comp_est = ((s.accidents.city_compensation_base_silver as f64)
                    * (lost_kg / 500.0).clamp(0.5, 10.0)
                    * if mag_snap.input.masonry { 0.5 } else { 1.0 })
                .round() as u64;
                let (nearby_damaged, city_compensation_silver) = self.apply_spread_damage(
                    Some(id),
                    None,
                    w_snapshot.position,
                    radius,
                    city_pos,
                    city_radius,
                    comp_est,
                    funds,
                    charges,
                );
                let mut advice = Vec::new();
                if !mag_snap.input.lightning_conductor {
                    advice.push(IncidentAdvice::InstallLightningConductor);
                }
                if !mag_snap.input.earth_mound {
                    advice.push(IncidentAdvice::BuildEarthMound);
                }
                if held_kg > s.magazine.small_capacity_kg {
                    advice.push(IncidentAdvice::ReduceStock);
                }
                if !mag_snap.input.separate_storage {
                    advice.push(IncidentAdvice::SeparateStorage);
                }
                if !mag_snap.input.masonry {
                    advice.push(IncidentAdvice::UseMasonry);
                }
                today.push(IncidentRecord {
                    day,
                    kind: IncidentKind::Magazine,
                    facility_id: id,
                    mineral: None,
                    cause,
                    lost_kg,
                    damage,
                    nearby_damaged,
                    city_compensation_silver,
                    air_emitted_kg: air_kg,
                    land_emitted_kg: land_kg,
                    river_emitted_kg: 0.0,
                    advice,
                    activity_bq: None,
                    ground_ug_m3: None,
                });
            } else if let Some(ref_state) = &w_snapshot.refinery {
                let (naphtha_kg, lamp_kg, off_spec_kg) = self.refinery_stock_kgs()?;
                let raw_stock_kg = naphtha_kg + lamp_kg + off_spec_kg;
                let weighted_kg =
                    s.accidents.refinery_naphtha_weight * naphtha_kg + lamp_kg + off_spec_kg;
                if weighted_kg <= 1e-6 {
                    continue;
                }
                let factor = (weighted_kg / s.accidents.refinery_reference_stock_kg)
                    .min(s.accidents.refinery_max_stock_factor);
                let w0 = (s.accidents.refinery_base_daily_probability / 3.0) * factor;
                let equip_w = w0;
                let fire_w = w0
                    * if ref_state.lightning_conductor {
                        s.accidents.lightning_prob_factor
                    } else {
                        1.0
                    };
                let trans_w = w0;
                let prob = (equip_w + fire_w + trans_w).min(0.95);
                let u = daily_uniform(self.seed, day, 0x4143_4944_3265_0201, id);
                if u >= prob {
                    continue;
                }
                let cause = pick_cause(u / prob.max(1e-15), equip_w, fire_w, trans_w);
                let v = daily_uniform(self.seed, day, 0x4143_4944_3265_0202, id);
                let damage = if ref_state.bund {
                    if v < s.accidents.refinery_minor_share_bund {
                        DamageLevel::Minor
                    } else {
                        DamageLevel::Major
                    }
                } else if v < s.accidents.refinery_minor_share_plain {
                    DamageLevel::Minor
                } else {
                    DamageLevel::Major
                };
                let share = if ref_state.bund {
                    s.accidents.refinery_loss_share_bund
                } else {
                    s.accidents.refinery_loss_share_plain
                };
                // FIX15: the stock holds different materials (naphtha and
                // lamp oil), so the losses are kept one lot a material; the
                // burnt parts burn together.
                let mut taken: Vec<Lot> = Vec::new();
                for (item, avail) in [
                    (NAPHTHA, naphtha_kg),
                    (LAMP_OIL, lamp_kg),
                    (OFF_SPEC_LAMP_OIL, off_spec_kg),
                ] {
                    if avail > 1e-9
                        && let Some(part) = self.store_take_even(item, avail * share)?
                    {
                        match taken.iter_mut().find(|l| l.material == part.material) {
                            Some(held) => *held = held.merged(&part).map_err(error)?,
                            None => taken.push(part),
                        }
                    }
                }
                let mut lost_kg = 0.0;
                let mut air_kg = 0.0;
                let mut land_kg = 0.0;
                let mut burnt: BTreeMap<String, f64> = BTreeMap::new();
                let mut spills = Vec::new();
                for lot in taken {
                    lost_kg += lot_kg(&lot)?;
                    let (burn_lot, spill_lot) =
                        lot.split(s.accidents.refinery_burn_share).map_err(error)?;
                    for (element, mol) in lot_elements(&burn_lot)? {
                        *burnt.entry(element).or_default() += mol;
                    }
                    spills.push(spill_lot);
                }
                if burnt.values().any(|n| *n > 0.0) {
                    let (flue, air) = combustion(&burnt)?;
                    let flue_stock = kg_stock(flue)?;
                    air_kg = mass(&flue_stock)? as f64 / 1e9;
                    self.works_account.inputs.add_elements(&air);
                    self.works_account.emitted.add_stock(&flue_stock)?;
                    merge(&mut self.works_emitted, &flue_stock)?;
                    emissions.push(self.emission_at(
                        w_snapshot.id,
                        w_snapshot.position,
                        "refinery-fire",
                        flue_stock,
                        day,
                    )?);
                }
                for spill_lot in spills {
                    land_kg += lot_kg(&spill_lot)?;
                    self.release_lot(
                        id,
                        "refinery-fire-spill",
                        ReleaseTo::Land,
                        w_snapshot.position,
                        spill_lot,
                        day,
                    )?;
                }
                let w_mut = self.works.get_mut(&id).expect("refinery exists");
                w_mut.damaged = Some(damage);
                w_mut.reason = Some(WorksReason::Damaged);
                let radius = if ref_state.bund {
                    0
                } else {
                    s.accidents.refinery_unbunded_spread_m
                };
                let city_radius = if ref_state.bund {
                    0
                } else {
                    s.accidents.refinery_city_radius_m
                };
                let comp_est = if ref_state.bund {
                    0
                } else {
                    ((s.accidents.city_compensation_base_silver as f64)
                        * (lost_kg / 500.0).clamp(0.5, 6.0))
                    .round() as u64
                };
                let (nearby_damaged, city_compensation_silver) = self.apply_spread_damage(
                    Some(id),
                    None,
                    w_snapshot.position,
                    radius,
                    city_pos,
                    city_radius,
                    comp_est,
                    funds,
                    charges,
                );
                let mut advice = Vec::new();
                if !ref_state.bund {
                    advice.push(IncidentAdvice::BuildBund);
                }
                if !ref_state.lightning_conductor {
                    advice.push(IncidentAdvice::InstallLightningConductor);
                }
                if raw_stock_kg > s.accidents.refinery_reference_stock_kg {
                    advice.push(IncidentAdvice::ReduceStock);
                }
                today.push(IncidentRecord {
                    day,
                    kind: IncidentKind::Refinery,
                    facility_id: id,
                    mineral: None,
                    cause,
                    lost_kg,
                    damage,
                    nearby_damaged,
                    city_compensation_silver,
                    air_emitted_kg: air_kg,
                    land_emitted_kg: land_kg,
                    river_emitted_kg: 0.0,
                    advice,
                    activity_bq: None,
                    ground_ug_m3: None,
                });
            } else if let Some(f_state) = w_snapshot
                .ferm
                .filter(|f| f.distill.is_some() || f.solvent.is_some())
            {
                // FERM1-2: the warehouse's high-strength ethanol (above the
                // strength at which water puts the flame out) is the fire
                // stock, with the refinery's constants (ACID2e): ethanol
                // weighs like lamp oil [simplification].
                //
                // FERM2-3: a solvent works' fire stock is the warehouse's
                // ether, which weighs ETHER_FIRE_WEIGHT times a kg of
                // ethanol [provisional: ether's flash point is far lower; no
                // source for a weight was read].
                let solvent = f_state.solvent.is_some();
                let (strong_kg, weight, fire_item) = if solvent {
                    (
                        self.works_item_kg(crate::regional::works::ETHER)?,
                        ETHER_FIRE_WEIGHT,
                        crate::regional::works::ETHER,
                    )
                } else {
                    (
                        self.strong_ethanol_kg()?,
                        1.0,
                        crate::regional::works::ETHANOL,
                    )
                };
                if strong_kg <= 1e-6 {
                    continue;
                }
                let fire_port = if solvent {
                    "solvent-fire"
                } else {
                    "distillery-fire"
                };
                let spill_port = if solvent {
                    "solvent-fire-spill"
                } else {
                    "distillery-fire-spill"
                };
                let factor = (strong_kg * weight / s.accidents.refinery_reference_stock_kg)
                    .min(s.accidents.refinery_max_stock_factor);
                let w0 = (s.accidents.refinery_base_daily_probability / 3.0) * factor;
                let equip_w = w0;
                let fire_w = w0
                    * if f_state.lightning_conductor {
                        s.accidents.lightning_prob_factor
                    } else {
                        1.0
                    };
                let trans_w = w0;
                let prob = (equip_w + fire_w + trans_w).min(0.95);
                let u = daily_uniform(self.seed, day, 0x4645_524d_3102_0001, id);
                if u >= prob {
                    continue;
                }
                let cause = pick_cause(u / prob.max(1e-15), equip_w, fire_w, trans_w);
                let v = daily_uniform(self.seed, day, 0x4645_524d_3102_0002, id);
                let (minor_share, share) = if f_state.bund {
                    (
                        s.accidents.refinery_minor_share_bund,
                        s.accidents.refinery_loss_share_bund,
                    )
                } else {
                    (
                        s.accidents.refinery_minor_share_plain,
                        s.accidents.refinery_loss_share_plain,
                    )
                };
                let damage = if v < minor_share {
                    DamageLevel::Minor
                } else {
                    DamageLevel::Major
                };
                let mut lost_kg = 0.0;
                let mut air_kg = 0.0;
                let mut land_kg = 0.0;
                if let Some(lot) = self.store_take_even(fire_item, strong_kg * share)? {
                    lost_kg = lot_kg(&lot)?;
                    let (burn_lot, spill_lot) =
                        lot.split(s.accidents.refinery_burn_share).map_err(error)?;
                    let el = lot_elements(&burn_lot)?;
                    if el.values().any(|n| *n > 0.0) {
                        let (flue, air) = combustion(&el)?;
                        let flue_stock = kg_stock(flue)?;
                        air_kg = mass(&flue_stock)? as f64 / 1e9;
                        self.works_account.inputs.add_elements(&air);
                        self.works_account.emitted.add_stock(&flue_stock)?;
                        merge(&mut self.works_emitted, &flue_stock)?;
                        emissions.push(self.emission_at(
                            w_snapshot.id,
                            w_snapshot.position,
                            fire_port,
                            flue_stock,
                            day,
                        )?);
                    }
                    land_kg = lot_kg(&spill_lot)?;
                    self.release_lot(
                        id,
                        spill_port,
                        ReleaseTo::Land,
                        w_snapshot.position,
                        spill_lot,
                        day,
                    )?;
                }
                let w_mut = self.works.get_mut(&id).expect("distillery exists");
                w_mut.damaged = Some(damage);
                w_mut.reason = Some(WorksReason::Damaged);
                let (radius, city_radius) = if f_state.bund {
                    (0, 0)
                } else {
                    (
                        s.accidents.refinery_unbunded_spread_m,
                        s.accidents.refinery_city_radius_m,
                    )
                };
                let comp_est = if f_state.bund {
                    0
                } else {
                    ((s.accidents.city_compensation_base_silver as f64)
                        * (lost_kg / 500.0).clamp(0.5, 6.0))
                    .round() as u64
                };
                let (nearby_damaged, city_compensation_silver) = self.apply_spread_damage(
                    Some(id),
                    None,
                    w_snapshot.position,
                    radius,
                    city_pos,
                    city_radius,
                    comp_est,
                    funds,
                    charges,
                );
                let mut advice = Vec::new();
                if !f_state.bund {
                    advice.push(IncidentAdvice::BuildBund);
                }
                if !f_state.lightning_conductor {
                    advice.push(IncidentAdvice::InstallLightningConductor);
                }
                if strong_kg > s.accidents.refinery_reference_stock_kg {
                    advice.push(IncidentAdvice::ReduceStock);
                }
                today.push(IncidentRecord {
                    day,
                    kind: if solvent {
                        IncidentKind::SolventWorks
                    } else {
                        IncidentKind::Distillery
                    },
                    facility_id: id,
                    mineral: None,
                    cause,
                    lost_kg,
                    damage,
                    nearby_damaged,
                    city_compensation_silver,
                    air_emitted_kg: air_kg,
                    land_emitted_kg: land_kg,
                    river_emitted_kg: 0.0,
                    advice,
                    activity_bq: None,
                    ground_ug_m3: None,
                });
            } else if let Some(cs_state) = &w_snapshot.cs2_works {
                let cs_set = super::cellulose::CelluloseWorksSettings::bundled()?;
                let cs = &cs_set.cs2_safety;
                let cs2_kg = self.works_item_kg(CARBON_DISULFIDE)?;
                if cs2_kg <= 1e-6 {
                    continue;
                }
                let factor = (cs2_kg / cs.reference_stock_kg).min(cs.max_stock_factor);
                let w0 = (cs.base_daily_probability / 3.0) * factor;
                let equip_w = w0
                    * if cs_state.ventilation_isolation {
                        cs.ventilation_prob_factor
                    } else {
                        1.0
                    };
                let fire_w = w0
                    * if cs_state.lightning_conductor {
                        cs.lightning_prob_factor
                    } else {
                        1.0
                    };
                let trans_w = w0
                    * if cs_state.water_seal_tank {
                        cs.water_seal_prob_factor
                    } else {
                        1.0
                    };
                let prob = (equip_w + fire_w + trans_w).min(0.95);
                let u = daily_uniform(self.seed, day, 0x4353_3257_4f52_4b01, id);
                if u >= prob {
                    continue;
                }
                let cause = pick_cause(u / prob.max(1e-15), equip_w, fire_w, trans_w);
                let v = daily_uniform(self.seed, day, 0x4353_3257_4f52_4b02, id);
                let protected = cs_state.water_seal_tank && cs_state.ventilation_isolation;
                let damage = if protected {
                    if v < cs.minor_share_protected {
                        DamageLevel::Minor
                    } else {
                        DamageLevel::Major
                    }
                } else if v < cs.minor_share_plain {
                    DamageLevel::Minor
                } else {
                    DamageLevel::Major
                };
                let share = if cs_state.water_seal_tank {
                    cs.loss_share_protected
                } else {
                    cs.loss_share_plain
                };
                let taken = self.store_take_even(CARBON_DISULFIDE, cs2_kg * share)?;
                let mut lost_kg = 0.0;
                let mut air_kg = 0.0;
                let mut land_kg = 0.0;
                if let Some(lot) = taken {
                    lost_kg = lot_kg(&lot)?;
                    let burn_share = match cause {
                        AccidentCause::ExternalFire | AccidentCause::EquipmentFailure => {
                            cs.burn_share_fire
                        }
                        AccidentCause::TransportAccident => cs.burn_share_leak,
                    };
                    let (burn_lot, spill_lot) = lot.split(burn_share).map_err(error)?;
                    let el = lot_elements(&burn_lot)?;
                    if el.values().any(|n| *n > 0.0) {
                        let (flue, air) = combustion(&el)?;
                        let flue_stock = kg_stock(flue)?;
                        air_kg = mass(&flue_stock)? as f64 / 1e9;
                        self.works_account.inputs.add_elements(&air);
                        self.works_account.emitted.add_stock(&flue_stock)?;
                        merge(&mut self.works_emitted, &flue_stock)?;
                        emissions.push(self.emission_at(
                            w_snapshot.id,
                            w_snapshot.position,
                            "cs2-works-fire",
                            flue_stock,
                            day,
                        )?);
                    }
                    land_kg = lot_kg(&spill_lot)?;
                    self.release_lot(
                        id,
                        "cs2-works-spill",
                        ReleaseTo::Land,
                        w_snapshot.position,
                        spill_lot,
                        day,
                    )?;
                }
                let w_mut = self.works.get_mut(&id).expect("cs2 works exists");
                w_mut.damaged = Some(damage);
                w_mut.reason = Some(WorksReason::Damaged);
                let radius = if cs_state.ventilation_isolation {
                    cs.spread_m_protected
                } else {
                    cs.spread_m_unprotected
                };
                let comp_est = if protected {
                    0
                } else {
                    ((cs.city_compensation_base_silver as f64) * (lost_kg / 500.0).clamp(0.5, 6.0))
                        .round() as u64
                };
                let (nearby_damaged, city_compensation_silver) = self.apply_spread_damage(
                    Some(id),
                    None,
                    w_snapshot.position,
                    radius,
                    city_pos,
                    cs.city_radius_m,
                    comp_est,
                    funds,
                    charges,
                );
                let mut advice = Vec::new();
                if !cs_state.water_seal_tank {
                    advice.push(IncidentAdvice::InstallWaterSealTank);
                }
                if !cs_state.ventilation_isolation {
                    advice.push(IncidentAdvice::InstallVentilationIsolation);
                }
                if !cs_state.lightning_conductor {
                    advice.push(IncidentAdvice::InstallLightningConductor);
                }
                if cs2_kg > cs.reference_stock_kg {
                    advice.push(IncidentAdvice::ReduceStock);
                }
                today.push(IncidentRecord {
                    day,
                    kind: IncidentKind::Cs2Works,
                    facility_id: id,
                    mineral: None,
                    cause,
                    lost_kg,
                    damage,
                    nearby_damaged,
                    city_compensation_silver,
                    air_emitted_kg: air_kg,
                    land_emitted_kg: land_kg,
                    river_emitted_kg: 0.0,
                    advice,
                    activity_bq: None,
                    ground_ug_m3: None,
                });
            }
        }

        let mine_ids: Vec<u64> = self.mines.keys().copied().collect();
        for id in mine_ids {
            let Some(m_snap) = self.mines.get(&id).cloned() else {
                continue;
            };
            if m_snap.damaged.is_some()
                || m_snap.explosive.is_none()
                || !mine_days.get(&id).is_some_and(|d| d.explosive_kg > 0.0)
            {
                continue;
            }
            let prob = s.accidents.mine_base_daily_probability;
            let u = daily_uniform(self.seed, day, 0x4143_4944_3265_0301, id);
            if u >= prob {
                continue;
            }
            let w0 = prob / 3.0;
            let cause = pick_cause(u / prob.max(1e-15), w0, w0, w0);
            let v = daily_uniform(self.seed, day, 0x4143_4944_3265_0302, id);
            let damage = if v < s.accidents.mine_minor_share {
                DamageLevel::Minor
            } else {
                DamageLevel::Major
            };
            let m_mut = self.mines.get_mut(&id).expect("mine exists");
            m_mut.damaged = Some(damage);
            m_mut.reason = Some(crate::regional::mine::MineReason::Damaged);
            let radius = match damage {
                DamageLevel::Minor => 0,
                DamageLevel::Major => s.accidents.mine_major_spread_m,
            };
            let comp_est = if damage == DamageLevel::Major {
                s.accidents.city_compensation_base_silver
            } else {
                0
            };
            let (nearby_damaged, city_compensation_silver) = self.apply_spread_damage(
                None,
                Some(id),
                m_snap.position,
                radius,
                city_pos,
                s.accidents.mine_city_radius_m,
                comp_est,
                funds,
                charges,
            );
            today.push(IncidentRecord {
                day,
                kind: IncidentKind::Mine,
                facility_id: id,
                mineral: Some(m_snap.mineral),
                cause,
                lost_kg: 0.0,
                damage,
                nearby_damaged,
                city_compensation_silver,
                air_emitted_kg: 0.0,
                land_emitted_kg: 0.0,
                river_emitted_kg: 0.0,
                advice: Vec::new(),
                activity_bq: None,
                ground_ug_m3: None,
            });
        }
        if !today.is_empty() {
            self.incidents.extend(today.iter().cloned());
        }
        Ok(today)
    }
}
