//! M12c: process boundaries -> actual freight -> uniform quantity-based costs.
//! No technology flags or site coefficients. See docs/industry/M12c.md.
#![forbid(unsafe_code)]

mod acid;
pub mod capital;
mod evaluation;
pub mod lead_chamber;
pub mod public;
mod recorded;
mod research;
pub mod saltworks;
pub mod scenario;

pub use acid::*;
pub use evaluation::*;
pub use recorded::*;
pub use research::*;

use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IndustryError {
    #[error("invalid industry input: {0}")]
    Invalid(String),
    #[error(transparent)]
    World(#[from] chemifacta_world::WorldError),
    #[error(transparent)]
    Logistics(#[from] chemifacta_logistics::LogisticsError),
    #[error(transparent)]
    Process(#[from] chemifacta_process::ProcessError),
}

pub(crate) fn require(ok: bool, message: &str) -> Result<(), IndustryError> {
    if ok {
        Ok(())
    } else {
        Err(IndustryError::Invalid(message.into()))
    }
}

/// Uniform provisional economy. There is deliberately no site or route field.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Costs {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub salt_per_kg: f64,
    /// BAL6: salt dissolved in a natural brine, at the brine source.
    pub brine_salt_per_kg: f64,
    pub limestone_per_kg: f64,
    pub sulfuric_acid_per_kg: f64,
    pub sulfur_per_kg: f64,
    pub carbon_per_kg: f64,
    pub ammonia_per_kg: f64,
    pub water_per_kg: f64,
    pub co2_per_kg: f64,
    pub solid_waste_per_kg: f64,
    pub liquid_waste_per_kg: f64,
    pub hcl_emission_per_kg: f64,
    pub external_heat_per_gj: f64,
    /// CH1b: pyrite at the deposit, per kg of FeS2 (BAL2's ore price per
    /// unit of sulfur; docs/economy/CH1b.md).
    pub pyrite_per_kg: f64,
    /// CH1b: soda nitre at the deposit, per kg of NaNO3.
    pub nitre_per_kg: f64,
    /// CH1b: soda nitre on the remote (world) market, per kg of NaNO3. A
    /// city merchant sells imported nitre at this price + the freight from
    /// the remote market + `import_margin_per_kg` (BAL5 case B, reversed).
    pub nitre_remote_per_kg: f64,
    pub import_margin_per_kg: f64,
}
impl Costs {
    pub fn bundled() -> Result<Self, IndustryError> {
        Self::from_toml(include_str!("../../../data/industry/costs.toml"))
    }
    pub fn from_toml(text: &str) -> Result<Self, IndustryError> {
        let costs: Self =
            toml::from_str(text).map_err(|e| IndustryError::Invalid(e.to_string()))?;
        costs.validate()?;
        Ok(costs)
    }
    pub fn validate(&self) -> Result<(), IndustryError> {
        require(
            self.schema_version == 1
                && self.classification == "game_simplification"
                && !self.source.is_empty(),
            "cost provenance",
        )?;
        require(
            [
                self.salt_per_kg,
                self.brine_salt_per_kg,
                self.limestone_per_kg,
                self.sulfuric_acid_per_kg,
                self.sulfur_per_kg,
                self.carbon_per_kg,
                self.ammonia_per_kg,
                self.water_per_kg,
                self.co2_per_kg,
                self.solid_waste_per_kg,
                self.liquid_waste_per_kg,
                self.hcl_emission_per_kg,
                self.external_heat_per_gj,
                self.pyrite_per_kg,
                self.nitre_per_kg,
                self.nitre_remote_per_kg,
                self.import_margin_per_kg,
            ]
            .into_iter()
            .all(|x| x.is_finite() && x >= 0.0),
            "nonnegative finite costs",
        )
    }
}

/// T1b.1: where a factory may stand (`data/industry/sites.toml`, a
/// provisional game setting): at least `min_freeboard_mm` above the day's
/// lake and sea level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteRules {
    pub min_freeboard_mm: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SiteRulesFile {
    schema_version: u32,
    classification: String,
    source: String,
    limitations: String,
    min_freeboard_mm: u32,
}
impl SiteRules {
    pub fn bundled() -> Result<Self, IndustryError> {
        static RULES: std::sync::OnceLock<SiteRules> = std::sync::OnceLock::new();
        if let Some(rules) = RULES.get() {
            return Ok(*rules);
        }
        let rules = Self::from_toml(include_str!("../../../data/industry/sites.toml"))?;
        Ok(*RULES.get_or_init(|| rules))
    }
    pub fn from_toml(text: &str) -> Result<Self, IndustryError> {
        let file: SiteRulesFile =
            toml::from_str(text).map_err(|e| IndustryError::Invalid(e.to_string()))?;
        require(
            file.schema_version == 1
                && file.classification == "game_setting"
                && !file.source.is_empty()
                && !file.limitations.is_empty(),
            "site rules provenance",
        )?;
        Ok(Self {
            min_freeboard_mm: file.min_freeboard_mm,
        })
    }
    /// The lowest elevation (mm) a factory may stand at above `water_mm`,
    /// the highest water surface of the day.
    pub fn floor_mm(&self, water_mm: u32) -> u32 {
        water_mm.saturating_add(self.min_freeboard_mm)
    }
}
