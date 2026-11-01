//! Economic calibration of the existing M7 dimensional cost law.
//! Kept outside ProcessModel: this changes currency, not chemical physics.
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use serde::Deserialize;

use crate::{IndustryError, require};

/// Installed vessel equivalents under the existing M7 cylinder estimate.
/// The aggregate recovery/absorption operations each already count as one
/// vessel; every additional equilibrium stage requires one more equal cylinder.
/// This is an uncalibrated engineering estimate, not a tray-column quotation.
/// Legacy plans retain their original computational-node count exactly.
pub fn installed_equipment_count(
    computational_units: u64,
    route: SodaRoute,
    settings: &SodaSettings,
) -> Result<u64, IndustryError> {
    let Some(conditions) = &settings.ammonia_recovery_conditions else {
        return Ok(computational_units);
    };
    if route != SodaRoute::Solvay {
        return Ok(computational_units);
    }
    conditions
        .validate()
        .map_err(|e| IndustryError::Invalid(e.to_string()))?;
    computational_units
        .checked_add(u64::from(conditions.stages.saturating_sub(1)))
        .and_then(|n| n.checked_add(u64::from(conditions.absorber.stages.saturating_sub(1))))
        .ok_or_else(|| IndustryError::Invalid("installed recovery equipment overflow".into()))
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalSettings {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub reference_installed_silver: f64,
    pub reference_m7_cost: f64,
}

impl CapitalSettings {
    pub fn bundled() -> Result<Self, IndustryError> {
        Self::from_toml(include_str!("../../../data/industry/capital.toml"))
    }
    pub fn from_toml(text: &str) -> Result<Self, IndustryError> {
        let settings: Self =
            toml::from_str(text).map_err(|e| IndustryError::Invalid(e.to_string()))?;
        require(
            settings.schema_version == 1
                && !settings.source.trim().is_empty()
                && settings.classification == "estimate"
                && settings.reference_installed_silver.is_finite()
                && settings.reference_installed_silver > 0.0
                && settings.reference_m7_cost.is_finite()
                && settings.reference_m7_cost > 0.0,
            "invalid capital calibration",
        )?;
        Ok(settings)
    }
    pub fn cost(&self, raw_m7_cost: f64) -> Result<f64, IndustryError> {
        let cost = raw_m7_cost * self.reference_installed_silver / self.reference_m7_cost;
        require(
            raw_m7_cost.is_finite() && raw_m7_cost >= 0.0 && cost.is_finite(),
            "invalid calibrated construction cost",
        )?;
        Ok(cost)
    }
}
