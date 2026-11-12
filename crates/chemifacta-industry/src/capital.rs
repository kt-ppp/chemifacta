//! Economic calibration of the existing M7 dimensional cost law.
//! Kept outside ProcessModel: this changes currency, not chemical physics.
use chemifacta_core::ammonia_recovery::ContactorDesign;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_process::{ProcessModel, equipment::Dimensions};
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
        .checked_add(if conditions.contactor.is_none() {
            u64::from(conditions.stages.saturating_sub(1))
        } else {
            0
        })
        .and_then(|n| {
            n.checked_add(if conditions.absorber.contactor.is_none() {
                u64::from(conditions.absorber.stages.saturating_sub(1))
            } else {
                0
            })
        })
        // R3: an R1 still's pre-heater trays, one cylinder each (R1's rule).
        .and_then(|n| {
            n.checked_add(if conditions.contactor.is_none() {
                u64::from(conditions.preheater_stages)
            } else {
                0
            })
        })
        .ok_or_else(|| IndustryError::Invalid("installed recovery equipment overflow".into()))
}

/// R2 shell and internals estimate. Existing M7/capital currency calibration is
/// unchanged. Relative internals rates are explicitly uncalibrated estimates,
/// not historical quotations or constants chosen to reach a payback target.
pub fn estimated_construction_cost(
    computational_units: u64,
    route: SodaRoute,
    settings: &SodaSettings,
    dimensions: Dimensions,
    model: &ProcessModel,
) -> Result<f64, IndustryError> {
    let count = installed_equipment_count(computational_units, route, settings)?;
    let unit = dimensions
        .equipment_cost(model)
        .map_err(|e| IndustryError::Invalid(e.to_string()))?;
    // Preserve legacy summation order and bits.
    let mut raw = (0..count).map(|_| unit).sum::<f64>();
    if route == SodaRoute::Solvay
        && let Some(c) = settings.ammonia_recovery_conditions
    {
        let rates: ContactorCostSettings =
            toml::from_str(include_str!("../../../data/industry/contactors.toml"))
                .map_err(|e| IndustryError::Invalid(e.to_string()))?;
        // R3: pre-heater trays sit above a tray still's own trays (the same
        // shell and internals); a packed still gets a sieve-tray section.
        let mut sections = vec![
            (
                c.contactor,
                if matches!(
                    c.contactor,
                    Some(ContactorDesign::SieveTray | ContactorDesign::BubbleCapTray)
                ) {
                    c.stages + c.preheater_stages
                } else {
                    c.stages
                },
            ),
            (c.absorber.contactor, c.absorber.stages),
        ];
        if c.preheater_stages > 0 && matches!(c.contactor, Some(ContactorDesign::Packed { .. })) {
            sections.push((Some(ContactorDesign::SieveTray), c.preheater_stages));
        }
        for (design, stages) in sections {
            if let Some(design) = design {
                let (height, internals) = match design {
                    ContactorDesign::SieveTray => (
                        rates.shell_allowance_m + rates.tray_spacing_m * f64::from(stages),
                        rates.sieve_per_tray * f64::from(stages),
                    ),
                    ContactorDesign::BubbleCapTray => (
                        rates.shell_allowance_m + rates.tray_spacing_m * f64::from(stages),
                        rates.bubble_cap_per_tray * f64::from(stages),
                    ),
                    ContactorDesign::Packed { height_m } => (
                        rates.shell_allowance_m + height_m,
                        rates.ceramic_packing_per_m * height_m,
                    ),
                };
                // Height is specified at the 1 m reference module; the normal
                // dimensional size factor scales the whole installation.
                raw += unit * (height.powf(model.parameters.cost_exponent) + internals - 1.0);
            }
        }
    }
    CapitalSettings::bundled()?.cost(raw)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContactorCostSettings {
    shell_allowance_m: f64,
    tray_spacing_m: f64,
    sieve_per_tray: f64,
    bubble_cap_per_tray: f64,
    ceramic_packing_per_m: f64,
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
