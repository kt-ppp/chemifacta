//! Economic calibration of the existing M7 dimensional cost law.
//! Kept outside ProcessModel: this changes currency, not chemical physics.
use chemifacta_core::ammonia_recovery::ContactorDesign;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_process::{ProcessModel, equipment::Dimensions};
use serde::{Deserialize, Serialize};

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
    let computational_units = computational_units
        .checked_add(u64::from(purification_active(route, settings)))
        .ok_or_else(|| IndustryError::Invalid("purification equipment count overflow".into()))?;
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
    require(
        !purification_active(route, settings),
        "purification requires sized equipment",
    )?;
    CapitalSettings::bundled()?.cost(raw_construction_cost(
        computational_units,
        route,
        settings,
        dimensions,
        model,
    )?)
}

fn raw_construction_cost(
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
    Ok(raw)
}

/// The actual design's purification cylinders replace the uniform aggregate
/// node and its added filter. PROC5b.1 (A1): each directly fired or
/// live-steam unit's uniform cylinder is replaced by its duty-sized one.
/// Pure/legacy plans without either retain the exact old sum.
pub fn construction_cost_with_purification(
    computational_units: u64,
    route: SodaRoute,
    settings: &SodaSettings,
    dimensions: Dimensions,
    model: &ProcessModel,
    equipment: Option<&PurificationEquipment>,
    direct_heat: &[DirectHeatEquipment],
) -> Result<f64, IndustryError> {
    if !purification_active(route, settings) {
        require(equipment.is_none(), "unexpected purification equipment")?;
    }
    if !purification_active(route, settings) && direct_heat.is_empty() {
        return estimated_construction_cost(
            computational_units,
            route,
            settings,
            dimensions,
            model,
        );
    }
    let uniform = dimensions
        .equipment_cost(model)
        .map_err(|e| IndustryError::Invalid(e.to_string()))?;
    let mut raw = raw_construction_cost(computational_units, route, settings, dimensions, model)?;
    if purification_active(route, settings) {
        let equipment = equipment
            .ok_or_else(|| IndustryError::Invalid("missing sized purification equipment".into()))?;
        raw = raw - equipment.vessel_equivalents as f64 * uniform + equipment.raw_m7_cost(model)?;
    }
    for unit in direct_heat {
        raw = raw - uniform + unit.raw_m7_cost(model)?;
    }
    CapitalSettings::bundled()?.cost(raw)
}

/// PROC5b.1 (A1, coordinator msg_3624a91f63e7): a unit heated by direct
/// firing or live steam (the engine house's boiler and still, lime kiln,
/// salt-cake and black-ash furnaces). Its duty does not pass a vessel wall,
/// so the factory's bottom-area heat envelope does not cap it. The unit is
/// sized to its duty at the design flow with the same envelope,
/// `A = Q / (U ΔT)`, a cylinder of that bottom area with the size's base
/// height and fill (volume proportional to the duty, as the uniform cylinders'
/// volume is to the design factor), priced by the existing M7 0.6 power rule. [Provisional]: not a
/// measured boiler, kiln or furnace rating or price.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectHeatEquipment {
    pub unit: String,
    pub duty_watts: f64,
    pub heating_area_m2: f64,
    pub diameter_m: f64,
    pub height_m: f64,
    pub fill_fraction: f64,
}
impl DirectHeatEquipment {
    pub fn for_duty(
        unit: &str,
        duty_watts: f64,
        heat_flux_w_m2: f64,
        size: Dimensions,
    ) -> Result<Self, IndustryError> {
        require(
            !unit.is_empty()
                && duty_watts.is_finite()
                && duty_watts > 0.0
                && heat_flux_w_m2.is_finite()
                && heat_flux_w_m2 > 0.0,
            "finite positive direct-heat duty and envelope required",
        )?;
        let heating_area_m2 = duty_watts / heat_flux_w_m2;
        let diameter_m = (4.0 * heating_area_m2 / std::f64::consts::PI).sqrt();
        let equipment = Self {
            unit: unit.to_owned(),
            duty_watts,
            heating_area_m2,
            diameter_m,
            height_m: size.height_m,
            fill_fraction: size.fill_fraction,
        };
        equipment
            .dimensions()
            .validate()
            .map_err(|e| IndustryError::Invalid(e.to_string()))?;
        Ok(equipment)
    }
    pub fn dimensions(&self) -> Dimensions {
        Dimensions {
            diameter_m: self.diameter_m,
            height_m: self.height_m,
            fill_fraction: self.fill_fraction,
        }
    }
    pub fn raw_m7_cost(&self, model: &ProcessModel) -> Result<f64, IndustryError> {
        self.dimensions()
            .equipment_cost(model)
            .map_err(|e| IndustryError::Invalid(e.to_string()))
    }
    pub fn installed_cost_silver(&self, model: &ProcessModel) -> Result<f64, IndustryError> {
        CapitalSettings::bundled()?.cost(self.raw_m7_cost(model)?)
    }
}

pub fn purification_active(route: SodaRoute, settings: &SodaSettings) -> bool {
    route == SodaRoute::Solvay
        && settings.brine_purification.as_ref().is_some_and(|p| {
            p.conditions.method == chemifacta_core::brine_purification::PurificationMethod::LimeSoda
        })
}

/// PROC5b.1 required equipment at the train's design flow; no capacity cap.
/// Filtration uses the same cylinder equivalent as clarification, explicitly
/// provisional: no permeability, cake resistance or land-price model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PurificationEquipment {
    pub design_flow_m3_s: f64,
    pub residence_min_volume_m3: f64,
    pub settling_min_area_m2: f64,
    pub plan_area_each_m2: f64,
    pub working_volume_each_m3: f64,
    pub diameter_m: f64,
    pub height_m: f64,
    pub fill_fraction: f64,
    pub vessel_equivalents: u64,
    pub footprint_m2: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PurificationEquipmentAssumptions {
    schema_version: u32,
    classification: String,
    source: String,
    vessel_equivalents: u64,
}
impl PurificationEquipment {
    pub fn for_flow(
        conditions: &chemifacta_core::brine_purification::PurificationSettings,
        flow_m3_s: f64,
        fill_fraction: f64,
    ) -> Result<Self, IndustryError> {
        conditions
            .validate()
            .map_err(|e| IndustryError::Invalid(e.to_string()))?;
        require(
            flow_m3_s.is_finite()
                && flow_m3_s > 0.0
                && conditions.settling_velocity_m_s > 0.0
                && fill_fraction.is_finite()
                && fill_fraction > 0.0
                && fill_fraction <= 1.0,
            "finite positive purification design flow/velocity/fill required",
        )?;
        static ASSUMPTIONS: std::sync::OnceLock<PurificationEquipmentAssumptions> =
            std::sync::OnceLock::new();
        let a = ASSUMPTIONS.get_or_init(|| {
            toml::from_str(include_str!(
                "../../../data/industry/brine-purification.toml"
            ))
            .expect("bundled purification equipment assumptions")
        });
        require(
            a.schema_version == 1
                && a.classification == "provisional_engineering_assumptions"
                && !a.source.is_empty()
                && a.vessel_equivalents == 2,
            "purification equipment provenance",
        )?;
        let residence_min_volume_m3 = flow_m3_s * conditions.settling_time_s;
        let settling_min_area_m2 = flow_m3_s / conditions.settling_velocity_m_s;
        let plan_area_each_m2 =
            (residence_min_volume_m3 / conditions.liquid_depth_m).max(settling_min_area_m2);
        let working_volume_each_m3 = plan_area_each_m2 * conditions.liquid_depth_m;
        let diameter_m = (4.0 * plan_area_each_m2 / std::f64::consts::PI).sqrt();
        let height_m = conditions.liquid_depth_m / fill_fraction;
        let dimensions = Dimensions {
            diameter_m,
            height_m,
            fill_fraction,
        };
        dimensions
            .validate()
            .map_err(|e| IndustryError::Invalid(e.to_string()))?;
        let footprint_m2 = plan_area_each_m2 * a.vessel_equivalents as f64;
        require(footprint_m2.is_finite(), "purification footprint range")?;
        Ok(Self {
            design_flow_m3_s: flow_m3_s,
            residence_min_volume_m3,
            settling_min_area_m2,
            plan_area_each_m2,
            working_volume_each_m3,
            diameter_m,
            height_m,
            fill_fraction,
            vessel_equivalents: a.vessel_equivalents,
            footprint_m2,
        })
    }
    pub fn dimensions(&self) -> Dimensions {
        Dimensions {
            diameter_m: self.diameter_m,
            height_m: self.height_m,
            fill_fraction: self.fill_fraction,
        }
    }
    pub fn raw_m7_cost(&self, model: &ProcessModel) -> Result<f64, IndustryError> {
        self.dimensions()
            .equipment_cost(model)
            .map(|c| c * self.vessel_equivalents as f64)
            .map_err(|e| IndustryError::Invalid(e.to_string()))
    }
    pub fn installed_cost_silver(&self, model: &ProcessModel) -> Result<f64, IndustryError> {
        CapitalSettings::bundled()?.cost(self.raw_m7_cost(model)?)
    }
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
