//! What the institution knows about each planet region. Built only from the
//! planet configuration (coarse public geography) and expedition reports;
//! never from a generated region's hidden deposits.
use std::collections::BTreeMap;

use chemifacta_world::Geology;
use serde::{Deserialize, Serialize};

use crate::{
    BaseKind, ClimateZone, PlanetConfig, PlanetError, PlanetPosition, RegionNumber, ResourceKind,
    Result, ensure,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeStage {
    /// 伝聞: city name, position and an approximate population only.
    Rumor,
    /// 踏査済み: climate, coarse geology and resource kinds.
    Surveyed,
    /// 拠点あり: the region is generated and simulated; M10 surveys possible.
    Established,
}

/// A survey party on its way (踏査隊).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expedition {
    pub departure_day: u64,
    /// Economy day on which the report arrives.
    pub arrival_day: u64,
    pub cost_silver: u64,
    pub distance_km: u64,
}

/// Expedition report: a summary only. By construction it has no deposit
/// position, depth, grade or reserve field; those need a base and M10 surveys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpeditionReport {
    pub region: RegionNumber,
    pub day: u64,
    pub climate_zone: ClimateZone,
    pub mean_temperature_millikelvin: u32,
    pub annual_precipitation_mm: u32,
    /// The two largest land-geology classes (percent of land).
    pub geology: Vec<(Geology, u32)>,
    pub resources: Vec<ResourceKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EstablishedBase {
    pub kind: BaseKind,
    pub day: u64,
    /// World site id inside the region.
    pub site: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionKnowledge {
    pub stage: KnowledgeStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expedition: Option<Expedition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<ExpeditionReport>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bases: Vec<EstablishedBase>,
}

/// Public planet-map view of one region for the W2 screen (keys, no text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionSummary {
    pub region: RegionNumber,
    pub name_key: String,
    pub city_name_key: String,
    pub position_km: PlanetPosition,
    /// Population rounded to the nearest 10,000 (「約 {万人} 万人」).
    pub population_ten_thousands: u64,
    pub stage: KnowledgeStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expedition_arrival_day: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<ExpeditionReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanetKnowledge {
    regions: BTreeMap<RegionNumber, RegionKnowledge>,
}

impl PlanetKnowledge {
    /// Slot 1 is established (central laboratory); every other slot is rumour.
    pub fn new(config: &PlanetConfig) -> Self {
        Self {
            regions: config
                .slots
                .iter()
                .map(|s| {
                    (
                        s.number,
                        RegionKnowledge {
                            stage: if s.number == crate::HOME_REGION {
                                KnowledgeStage::Established
                            } else {
                                KnowledgeStage::Rumor
                            },
                            expedition: None,
                            report: None,
                            bases: Vec::new(),
                        },
                    )
                })
                .collect(),
        }
    }
    pub fn region(&self, number: RegionNumber) -> Result<&RegionKnowledge> {
        self.regions
            .get(&number)
            .ok_or(PlanetError::Missing("region knowledge"))
    }
    pub(crate) fn region_mut(&mut self, number: RegionNumber) -> Result<&mut RegionKnowledge> {
        self.regions
            .get_mut(&number)
            .ok_or(PlanetError::Missing("region knowledge"))
    }
    pub fn regions(&self) -> &BTreeMap<RegionNumber, RegionKnowledge> {
        &self.regions
    }
    /// The coarse report a survey party brings back: drawn from the planet
    /// layer only (slot climate, geology classes and resource kinds).
    pub fn report_for(
        config: &PlanetConfig,
        number: RegionNumber,
        day: u64,
    ) -> Result<ExpeditionReport> {
        let slot = config.slot(number)?;
        let generation = config.generation_config(number)?;
        Ok(ExpeditionReport {
            region: number,
            day,
            climate_zone: slot.climate_zone,
            mean_temperature_millikelvin: generation.mean_temperature_millikelvin,
            annual_precipitation_mm: generation.annual_precipitation_mm,
            geology: slot.geology.iter().take(2).copied().collect(),
            resources: slot.resources.clone(),
        })
    }
    pub fn summaries(&self, config: &PlanetConfig) -> Result<Vec<RegionSummary>> {
        config
            .slots
            .iter()
            .map(|slot| {
                let k = self.region(slot.number)?;
                Ok(RegionSummary {
                    region: slot.number,
                    name_key: slot.name_key.clone(),
                    city_name_key: slot.city_name_key.clone(),
                    position_km: slot.position_km,
                    population_ten_thousands: (slot.population + 5_000) / 10_000,
                    stage: k.stage,
                    expedition_arrival_day: k.expedition.as_ref().map(|e| e.arrival_day),
                    report: k.report.clone(),
                })
            })
            .collect()
    }
    pub(crate) fn validate(&self, config: &PlanetConfig, today: u64) -> Result<()> {
        ensure(
            self.regions
                .keys()
                .copied()
                .eq(config.slots.iter().map(|s| s.number)),
            "planet knowledge regions",
        )?;
        for (&number, k) in &self.regions {
            match k.stage {
                KnowledgeStage::Rumor => {
                    ensure(k.report.is_none() && k.bases.is_empty(), "rumour")?
                }
                KnowledgeStage::Surveyed => ensure(
                    k.expedition.is_none() && k.report.is_some() && k.bases.is_empty(),
                    "surveyed region",
                )?,
                KnowledgeStage::Established => ensure(
                    k.expedition.is_none()
                        && (number == crate::HOME_REGION || k.report.is_some())
                        && (number == crate::HOME_REGION || !k.bases.is_empty()),
                    "established region",
                )?,
            }
            if let Some(e) = &k.expedition {
                ensure(
                    k.stage == KnowledgeStage::Rumor
                        && e.departure_day <= today
                        && e.arrival_day > today,
                    "expedition in progress",
                )?;
            }
            if let Some(r) = &k.report {
                ensure(
                    *r == Self::report_for(config, number, r.day)?,
                    "expedition report differs from the planet layer",
                )?;
            }
        }
        Ok(())
    }
}
