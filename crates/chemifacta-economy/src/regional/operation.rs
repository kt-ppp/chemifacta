//! OPS1 operating rules of regional factories (docs/design/factory-operation.md):
//! daily upkeep, crews of waiting and paused factories, the water intake
//! choice and the saved codes of why a factory did not produce. The values
//! are provisional game settings (data/economy/operation.toml).
use super::{FactoryDay, FactoryMethod, IdleReason, RefusalCause, Replenishment, Result, ensure};
use chemifacta_industry::Material;
use chemifacta_logistics::NodeId;
use chemifacta_world::Position;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationSettings {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub limitations: String,
    /// Built transport lines (T1), and every factory before BAL6.
    pub upkeep_percent_per_year: u64,
    /// BAL6 P5: factories by method, per mille of the construction cost a
    /// year (historical repairs; docs/economy/BAL6.md).
    pub factory_upkeep_per_mille_per_year: FactoryUpkeep,
    pub days_per_year: u64,
    pub crew_reassembly_days: u64,
    pub intake_candidates: usize,
    pub intake_default_flow_ratio: u64,
    /// Fresh water limit of an intake (USGS: fresh water < 1,000 ppm).
    pub fresh_water_max_dissolved_mg_per_kg: u64,
}
/// BAL6 P5: yearly factory upkeep by method (per mille of construction).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactoryUpkeep {
    pub sulfate: u64,
    pub ammonia: u64,
    /// CH1b: lead-chamber (sulfuric acid) works.
    pub lead_chamber: u64,
    /// SALT1b-2: saltworks (an estimate; the ponds' floor upkeep apart).
    pub saltworks: u64,
}
impl OperationSettings {
    pub fn from_toml(text: &str) -> Result<Self> {
        let settings: Self = toml::from_str(text).map_err(super::error)?;
        settings.validate()?;
        Ok(settings)
    }
    pub fn bundled() -> Result<&'static Self> {
        static SETTINGS: std::sync::OnceLock<OperationSettings> = std::sync::OnceLock::new();
        if let Some(settings) = SETTINGS.get() {
            return Ok(settings);
        }
        let settings = Self::from_toml(include_str!("../../../../data/economy/operation.toml"))?;
        let _ = SETTINGS.set(settings);
        Ok(SETTINGS.get().expect("initialized operation settings"))
    }
    pub fn validate(&self) -> Result<()> {
        ensure(
            self.schema_version == 1
                && self.classification == "game_setting"
                && !self.source.trim().is_empty()
                && !self.limitations.trim().is_empty(),
            "invalid operation settings provenance/schema",
        )?;
        ensure(
            self.upkeep_percent_per_year <= 100
                && self.factory_upkeep_per_mille_per_year.sulfate <= 1000
                && self.factory_upkeep_per_mille_per_year.ammonia <= 1000
                && self.factory_upkeep_per_mille_per_year.lead_chamber <= 1000
                && self.factory_upkeep_per_mille_per_year.saltworks <= 1000
                && (1..=1000).contains(&self.days_per_year)
                && self.crew_reassembly_days <= 365
                && (1..=20).contains(&self.intake_candidates)
                && (1..=1000).contains(&self.intake_default_flow_ratio)
                && (1..=35_000).contains(&self.fresh_water_max_dissolved_mg_per_kg),
            "invalid operation settings",
        )
    }
    /// Daily upkeep of a transport line built for `construction_silver`: the
    /// yearly percentage spread evenly over the year, rounded down to whole
    /// silver.
    pub fn upkeep_per_day(&self, construction_silver: u64) -> u64 {
        let year = u128::from(construction_silver) * u128::from(self.upkeep_percent_per_year);
        // At most construction_silver, so it always fits in u64.
        (year / (100 * u128::from(self.days_per_year))) as u64
    }
    /// BAL6 P5: daily upkeep of a factory of `route` built for
    /// `construction_silver`, rounded down to whole silver.
    pub fn factory_upkeep_per_day(&self, method: FactoryMethod, construction_silver: u64) -> u64 {
        let rate = match method {
            FactoryMethod::Sulfate => self.factory_upkeep_per_mille_per_year.sulfate,
            FactoryMethod::Ammonia => self.factory_upkeep_per_mille_per_year.ammonia,
            FactoryMethod::LeadChamber => self.factory_upkeep_per_mille_per_year.lead_chamber,
            FactoryMethod::Saltworks => self.factory_upkeep_per_mille_per_year.saltworks,
        };
        let year = u128::from(construction_silver) * u128::from(rate);
        (year / (1000 * u128::from(self.days_per_year))) as u64
    }
    /// SALT1b-2: a saltworks' daily upkeep: its method's rate on the
    /// construction cost plus the ponds' floor upkeep (`floor_silver_per_year`,
    /// whole silver a year), spread evenly over the year, rounded down.
    pub fn saltworks_upkeep_per_day(
        &self,
        construction_silver: u64,
        floor_silver_per_year: u64,
    ) -> u64 {
        let year = u128::from(construction_silver)
            * u128::from(self.factory_upkeep_per_mille_per_year.saltworks)
            + u128::from(floor_silver_per_year) * 1000;
        (year / (1000 * u128::from(self.days_per_year))) as u64
    }
}

/// Kind of water body a factory's water intake draws from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaterSourceKind {
    River,
    /// The shore point of a fresh lake (never a salt lake or the sea).
    Lake,
}

/// T1c: the public map an intake is chosen on (`RegionalIndustry::
/// default_water_intake_on`): its network and catalogue, its terminals (the
/// public river intake points are the water terminals of `Origin::Public`)
/// and the shore point of each lake (a fresh lake's is an intake).
#[derive(Debug, Clone, Copy)]
pub struct IntakeMap<'a> {
    pub network: &'a chemifacta_logistics::Network,
    pub catalog: &'a chemifacta_logistics::Catalog,
    pub terminals: &'a [chemifacta_industry::Terminal],
    pub shores: &'a std::collections::BTreeMap<chemifacta_world::LakeId, NodeId>,
}
/// T1c: one daily water lot of a factory (one water port): whole liters
/// withdrawn and the freight mass in grams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaterLot {
    pub liters: u64,
    pub grams: u64,
}

/// One water intake a factory site may draw from (OPS1 design 3).
#[derive(Debug, Clone, PartialEq)]
pub struct IntakeOption {
    /// Logistics node the water is carried from: a public river intake point
    /// or the shore point of a fresh lake.
    pub node: NodeId,
    pub position: Position,
    pub kind: WaterSourceKind,
    /// The M13 water node the factory withdraws from.
    pub water_node: u32,
    /// Natural flow (river: one day of its catchment's water; lake: one day
    /// of the reaches flowing into it), in whole liters per day.
    pub flow_liters_per_day: u64,
    /// Dissolved solids of the source today (mg per kg of water, rounded
    /// down). Only fresh sources are choices.
    pub dissolved_mg_per_kg: u64,
    /// Road distance from the intake to the site.
    pub distance_km: f64,
    /// Freight of the factory's whole daily water lot from this intake
    /// (least cost route), whole silver per day, rounded up per port.
    pub transport_silver_per_day: u64,
    /// Freight days of the slowest water port.
    pub transport_days: u64,
}
impl IntakeOption {
    /// Natural flow divided by the daily withdrawal.
    pub fn flow_ratio(&self, withdrawal_liters_per_day: u64) -> f64 {
        self.flow_liters_per_day as f64 / withdrawal_liters_per_day.max(1) as f64
    }
}

/// The intake choices of a site, nearest first, and the default (design 3):
/// the nearest whose flow is at least `ratio` times the withdrawal, else the
/// largest flow. `options` must be sorted.
pub fn default_intake(
    options: &[IntakeOption],
    withdrawal_liters_per_day: u64,
    ratio: u64,
) -> Option<usize> {
    let needed = u128::from(withdrawal_liters_per_day) * u128::from(ratio);
    options
        .iter()
        .position(|o| u128::from(o.flow_liters_per_day) >= needed)
        .or_else(|| {
            // Largest flow; among equal flows the nearest (first) one.
            let mut best: Option<usize> = None;
            for (i, o) in options.iter().enumerate() {
                let better = match best {
                    None => true,
                    Some(b) => o.flow_liters_per_day > options[b].flow_liters_per_day,
                };
                if better {
                    best = Some(i);
                }
            }
            best
        })
}

/// Saved code of one reason shown under a factory's status (OPS1 design 1).
/// The screen builds the sentence from the catalog; saves keep only codes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FactoryReason {
    /// The water source cannot give one day's water (`Refused { cause:
    /// Environment }` on a water port).
    Water { material: Material },
    /// The source has none of the material left (`Unavailable`).
    Unavailable { material: Material },
    /// The deposit holds less than one day's ore (`DepositInsufficient`).
    DepositInsufficient { material: Material },
    /// The road cannot carry the lot today (`FreightCapacity`).
    FreightCapacity { material: Material },
    /// Not enough silver to buy the lot (`Replenishment::Funds`).
    PurchaseFunds { material: Material },
    /// A lot is on its way; `arrival_day` when the freight knows it.
    InTransit {
        material: Material,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arrival_day: Option<u64>,
    },
    /// T1b: the lot reached the factory by the end of the day, after the
    /// day's production: the factory runs the next day (`Procured` or
    /// `InTransit` with nothing left on its way).
    ArrivedToday { material: Material },
    /// T1b.1: every road that could carry the lot is under the day's water
    /// (`Refused { cause: NoRoute }`: the land links under water are closed).
    RoadFlooded { material: Material },
    /// T1b.1: the water intake came within the freeboard of the day's salt
    /// lake or sea (`Refused { cause: IntakeSalted }`).
    IntakeSalted { material: Material },
    /// ECON2c: the merchant's outside supply reached this year's limit
    /// (`Refused { cause: OutsideCap }`).
    OutsideCap { material: Material },
    /// Not enough silver for running costs and wages (`IdleReason::Funds`).
    OperatingFunds,
    /// HP1e-2: no liquid ammonia in the warehouse for the lead chamber
    /// (`IdleReason::WarehouseAmmonia`).
    NoWarehouseAmmonia,
    /// ACID2e: stopped by accident damage until repaired.
    Damaged,
    /// A feed is short for a reason the day report does not name (the
    /// fallback sentence 「…が届いていません」).
    Missing { material: Material },
}

impl FactoryDay {
    /// The reasons the screen shows under this factory's status for this
    /// day: the funds stop first, then one line per short feed and distinct
    /// cause, in feed order. Empty when the factory produced, was paused or
    /// its crew was still assembling (the live state shows those).
    pub fn reasons(&self) -> Vec<FactoryReason> {
        let mut reasons = Vec::new();
        match self.idle {
            None | Some(IdleReason::Disabled) | Some(IdleReason::Reassembling) => {
                return reasons;
            }
            Some(IdleReason::Funds) => reasons.push(FactoryReason::OperatingFunds),
            Some(IdleReason::WarehouseAmmonia) => {
                reasons.push(FactoryReason::NoWarehouseAmmonia);
                return reasons;
            }
            Some(IdleReason::Damaged) => {
                reasons.push(FactoryReason::Damaged);
                return reasons;
            }
            Some(IdleReason::Feeds) => {}
        }
        for feed in self.feeds.iter().filter(|f| !f.ready) {
            let material = feed.material;
            let reason = match &feed.replenishment {
                Replenishment::Refused { cause, .. } => match cause {
                    RefusalCause::Environment if material == Material::Water => {
                        FactoryReason::Water { material }
                    }
                    RefusalCause::Environment => FactoryReason::Missing { material },
                    // T1b.1: the only closed links are those under the
                    // day's water (and lots' saved links), so no open route
                    // means the roads are under water.
                    RefusalCause::NoRoute => FactoryReason::RoadFlooded { material },
                    RefusalCause::IntakeSalted => FactoryReason::IntakeSalted { material },
                    RefusalCause::OutsideCap => FactoryReason::OutsideCap { material },
                    RefusalCause::Unavailable => FactoryReason::Unavailable { material },
                    RefusalCause::DepositInsufficient => {
                        FactoryReason::DepositInsufficient { material }
                    }
                    RefusalCause::FreightCapacity => FactoryReason::FreightCapacity { material },
                },
                Replenishment::Funds => FactoryReason::PurchaseFunds { material },
                // Still on its way after today's arrivals: arrives later.
                Replenishment::InTransit | Replenishment::Procured
                    if feed.arrival_day.is_some() =>
                {
                    FactoryReason::InTransit {
                        material,
                        arrival_day: feed.arrival_day,
                    }
                }
                // T1b: delivered by the end of today (the factory can run on
                // the day the screen shows next): 「%s は今日届きました。明日
                // から運転します。」.
                Replenishment::InTransit | Replenishment::Procured => {
                    FactoryReason::ArrivedToday { material }
                }
                Replenishment::NotNeeded => FactoryReason::Missing { material },
            };
            if !reasons.contains(&reason) {
                reasons.push(reason);
            }
        }
        reasons
    }
}
