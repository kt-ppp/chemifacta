//! Explicit BAL1 engineering estimates around the unchanged soda chemistry.
use super::{Result, ensure, error};
use chemifacta_process::{
    Dimensions, Flowsheet, ProcessModel, Scale, SteadyState,
    soda::{SodaMetrics, SodaRoute, SodaSettings},
};
use serde::{Deserialize, Serialize};

pub const CAPACITY_FACTORS: [f64; 4] = [0.1, 0.25, 0.5, 1.0];
pub fn validate_capacity_factor(factor: f64) -> Result<()> {
    ensure(
        CAPACITY_FACTORS.contains(&factor),
        "unsupported factory capacity factor",
    )
}

/// Regional continuous trains. LAB experiments retain their existing charging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FactorySize {
    Pilot,
    Industry,
}

impl FactorySize {
    pub fn scale(self) -> Scale {
        match self {
            Self::Pilot => Scale::Pilot,
            Self::Industry => Scale::Industry,
        }
    }
    pub fn dimensions(self) -> Dimensions {
        Dimensions::preset(self.scale())
    }
    /// Geometrically similar cylinders: working volume scales by factor and
    /// bottom heating area by factor^(2/3). Chemistry stays in the base solve.
    pub fn dimensions_scaled(self, factor: f64) -> Result<Dimensions> {
        validate_capacity_factor(factor)?;
        let mut dimensions = self.dimensions();
        let length_ratio = factor.cbrt();
        dimensions.diameter_m *= length_ratio;
        dimensions.height_m *= length_ratio;
        dimensions.validate()?;
        Ok(dimensions)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewSettings {
    pub crew_per_shift: u64,
    pub shifts_per_day: u64,
    pub note: String,
}
impl CrewSettings {
    pub fn crew_count(&self) -> Result<u64> {
        self.crew_per_shift
            .checked_mul(self.shifts_per_day)
            .ok_or_else(|| error("crew count overflow"))
    }
    fn validate(&self) -> Result<()> {
        ensure(
            (1..=1000).contains(&self.crew_per_shift)
                && (1..=24).contains(&self.shifts_per_day)
                && !self.note.trim().is_empty(),
            "invalid capacity crew assumption",
        )?;
        self.crew_count()?;
        Ok(())
    }
}
/// BAL6 P6: crews proportional to the design capacity. The PILOT crew at
/// design factor 1 is the reference; a train of `ratio` times that capacity
/// keeps `round(reference per shift x ratio)` per shift, at least
/// `minimum_per_shift`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewScaling {
    pub minimum_per_shift: u64,
    pub note: String,
}
/// The crew of one train: the rule of `CapacitySettings::crew_for`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crew {
    pub crew_per_shift: u64,
    pub shifts_per_day: u64,
}
impl Crew {
    pub fn crew_count(&self) -> Result<u64> {
        self.crew_per_shift
            .checked_mul(self.shifts_per_day)
            .ok_or_else(|| error("crew count overflow"))
    }
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WetBottlenecks {
    pub ammonia: String,
    pub sulfate: String,
}
/// PROC5b.1 A1: units heated by direct firing or live steam (see the data).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectHeat {
    pub units: Vec<String>,
    pub note: String,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapacitySettings {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub limitations: String,
    pub wet_residence_time_s: f64,
    pub heat_driving_difference_k: f64,
    pub wet_bottlenecks: WetBottlenecks,
    /// PROC5b.1 A1: not rated by the bottom-area heat envelope.
    pub direct_heat: DirectHeat,
    /// The reference crew (PILOT, design factor 1) and, before BAL6, the
    /// crew of every PILOT train whatever its factor.
    pub pilot: CrewSettings,
    /// Before BAL6 only: the fixed INDUSTRY crew (old saves keep it).
    pub industry: CrewSettings,
    pub crew_scaling: CrewScaling,
    /// CH1b: the sulfur rating of lead-chamber works.
    pub lead_chamber: LeadChamberRating,
}
/// CH1b: a lead-chamber works is rated by the sulfur it burns a day; its
/// acid follows from the process (conversion) at that rate.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadChamberRating {
    /// PILOT at design factor 1.
    pub pilot_sulfur_kg_per_day: f64,
    /// INDUSTRY / PILOT (as the soda trains' 100-fold envelope).
    pub industry_ratio: f64,
    pub note: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitHeatCapacity {
    pub unit: String,
    pub required_watts_at_reference_flow: f64,
    pub available_watts: f64,
    pub product_kg_per_day: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapacityEvaluation {
    pub product_kg_per_day: f64,
    /// Deliberate design rating, bounded by the resized physical envelope.
    pub design_limit_kg_per_day: f64,
    pub volume_limit_kg_per_day: f64,
    pub heat_limit_kg_per_day: f64,
    pub wet_bottleneck: String,
    pub thermal_bottleneck: String,
    /// All positive unit heat loads, including fired and external heating.
    pub unit_heat_limits: Vec<UnitHeatCapacity>,
    /// R1: each installed stripping-stage cylinder must retain its liquid
    /// input for the selected contact time. No constraint is added in legacy mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_volume_limit_kg_per_day: Option<f64>,
    /// PROC5b.1 equipment sized at this design flow; never a throughput cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purification_equipment: Option<chemifacta_industry::capital::PurificationEquipment>,
    /// PROC5b.1 A1: directly fired / live-steam units sized to their duty at
    /// this design flow; never a throughput cap. None in saves rated by the
    /// earlier rule (every soda train has such units).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_heat_equipment: Option<Vec<chemifacta_industry::capital::DirectHeatEquipment>>,
}
impl CapacitySettings {
    pub fn from_toml(text: &str) -> Result<Self> {
        let settings: Self = toml::from_str(text).map_err(error)?;
        settings.validate()?;
        Ok(settings)
    }
    pub fn bundled() -> Result<&'static Self> {
        static SETTINGS: std::sync::OnceLock<CapacitySettings> = std::sync::OnceLock::new();
        if let Some(settings) = SETTINGS.get() {
            return Ok(settings);
        }
        let settings = Self::from_toml(include_str!("../../../../data/industry/capacity.toml"))?;
        let _ = SETTINGS.set(settings);
        Ok(SETTINGS.get().expect("initialized capacity settings"))
    }
    pub fn validate(&self) -> Result<()> {
        ensure(
            self.schema_version == 1
                && self.classification == "engineering_estimate"
                && !self.source.trim().is_empty()
                && !self.limitations.trim().is_empty(),
            "invalid capacity provenance/schema",
        )?;
        ensure(
            [self.wet_residence_time_s, self.heat_driving_difference_k]
                .into_iter()
                .all(|v| v.is_finite() && v > 0.0)
                && self.wet_bottlenecks.ammonia == "carbonation-tower"
                && self.wet_bottlenecks.sulfate == "leacher",
            "invalid capacity residence/heat/bottleneck assumption",
        )?;
        ensure(
            !self.direct_heat.units.is_empty()
                && self.direct_heat.units.iter().all(|u| !u.trim().is_empty())
                && !self.direct_heat.note.trim().is_empty(),
            "invalid direct-heat units",
        )?;
        self.pilot.validate()?;
        self.industry.validate()?;
        ensure(
            self.lead_chamber.pilot_sulfur_kg_per_day.is_finite()
                && self.lead_chamber.pilot_sulfur_kg_per_day > 0.0
                && self.lead_chamber.industry_ratio.is_finite()
                && self.lead_chamber.industry_ratio >= 1.0
                && !self.lead_chamber.note.trim().is_empty(),
            "invalid lead-chamber rating",
        )?;
        ensure(
            (1..=self.pilot.crew_per_shift).contains(&self.crew_scaling.minimum_per_shift)
                && !self.crew_scaling.note.trim().is_empty(),
            "invalid crew scaling assumption",
        )
    }
    /// CH1b: the sulfur a lead-chamber works of `size` and design `factor`
    /// burns a day.
    pub fn lead_chamber_sulfur_kg_per_day(&self, size: FactorySize, factor: f64) -> Result<f64> {
        validate_capacity_factor(factor)?;
        let size_ratio = match size {
            FactorySize::Pilot => 1.0,
            FactorySize::Industry => self.lead_chamber.industry_ratio,
        };
        Ok(self.lead_chamber.pilot_sulfur_kg_per_day * size_ratio * factor)
    }
    /// CH1b: the capacity record of a lead-chamber works burning
    /// `sulfur_kg_per_day` that makes `acid_kg_per_day` H2SO4 (100 %): the
    /// sulfur rating is the only limit.
    pub fn lead_chamber_capacity(
        &self,
        sulfur_kg_per_day: f64,
        acid_kg_per_day: f64,
    ) -> CapacityEvaluation {
        let _ = sulfur_kg_per_day;
        CapacityEvaluation {
            product_kg_per_day: acid_kg_per_day,
            design_limit_kg_per_day: acid_kg_per_day,
            volume_limit_kg_per_day: acid_kg_per_day,
            heat_limit_kg_per_day: acid_kg_per_day,
            wet_bottleneck: "sulfur-rating".into(),
            thermal_bottleneck: "sulfur-rating".into(),
            unit_heat_limits: Vec::new(),
            recovery_volume_limit_kg_per_day: None,
            purification_equipment: None,
            direct_heat_equipment: None,
        }
    }
    /// The fixed crew of a size before BAL6 (accepted in old saves only).
    pub fn legacy_crew(&self, size: FactorySize) -> &CrewSettings {
        match size {
            FactorySize::Pilot => &self.pilot,
            FactorySize::Industry => &self.industry,
        }
    }
    /// BAL6 P6: the crew of a train rated `design_kg_per_day`, against the
    /// PILOT design-factor-1 rating `reference_kg_per_day` of the same
    /// method and conditions (historical labour per tonne was about the same
    /// from 5 t a day to a whole industry; docs/economy/BAL6.md).
    pub fn crew_for(&self, design_kg_per_day: f64, reference_kg_per_day: f64) -> Result<Crew> {
        let ratio = design_kg_per_day / reference_kg_per_day;
        ensure(
            ratio.is_finite() && ratio > 0.0,
            "invalid crew capacity ratio",
        )?;
        let per_shift = (self.pilot.crew_per_shift as f64 * ratio).round();
        ensure(per_shift < 1e9, "crew count overflow")?;
        let crew = Crew {
            crew_per_shift: (per_shift as u64).max(self.crew_scaling.minimum_per_shift),
            shifts_per_day: self.pilot.shifts_per_day,
        };
        crew.crew_count()?;
        Ok(crew)
    }
    /// `crew_for` of a train of `size` and design `factor` whose rating is
    /// `capacity` (solves the PILOT factor-1 reference when it differs).
    pub fn crew_scaled(
        &self,
        model: &ProcessModel,
        route: SodaRoute,
        settings: &SodaSettings,
        size: FactorySize,
        factor: f64,
        capacity: &CapacityEvaluation,
    ) -> Result<Crew> {
        let reference = if size == FactorySize::Pilot && factor == 1.0 {
            capacity.product_kg_per_day
        } else {
            self.evaluate_scaled(model, route, settings, FactorySize::Pilot, 1.0)?
                .product_kg_per_day
        };
        self.crew_for(capacity.product_kg_per_day, reference)
    }
    pub fn evaluate(
        &self,
        model: &ProcessModel,
        route: SodaRoute,
        settings: &SodaSettings,
        size: FactorySize,
    ) -> Result<CapacityEvaluation> {
        self.validate()?;
        let (graph, state, metrics) = settings.solve(model, route)?;
        let mut capacity = self.evaluate_solved(
            model,
            route,
            size,
            (&graph, &state),
            &metrics,
            chemifacta_industry::capital::purification_active(route, settings),
        )?;
        let solved_product_kg_per_day = capacity.product_kg_per_day;
        if route == SodaRoute::Solvay
            && let Some(c) = &settings.ammonia_recovery_conditions
            && c.residence_seconds().map_err(error)? > 0.0
            && c.contact_time_s > 0.0
        {
            let wet_mass = state
                .streams
                .get("recovery-feed")
                .ok_or_else(|| error("missing recovery capacity feed"))?
                .mass_flow(model)?
                .0;
            let packing_hold_up = match c.contactor {
                Some(chemifacta_core::ammonia_recovery::ContactorDesign::Packed { height_m }) => {
                    // Uniform packing liquid holdup proxy inherited from M7;
                    // not measured ceramic packing holdup. Both holdup and
                    // imposed residence scale with known physical height.
                    height_m * c.contact_time_s / c.residence_seconds().map_err(error)?
                }
                _ => 1.0,
            };
            let limit = size.dimensions().working_volume_m3()
                * packing_hold_up
                * model.parameters.water_density_kg_m3
                / (c.contact_time_s * wet_mass)
                * metrics.product_kg_s
                * 86400.0;
            ensure(
                limit.is_finite() && limit > 0.0,
                "invalid recovery contact capacity",
            )?;
            capacity.recovery_volume_limit_kg_per_day = Some(limit);
            if limit < capacity.volume_limit_kg_per_day {
                capacity.volume_limit_kg_per_day = limit;
                capacity.wet_bottleneck = "ammonia-stripper".into();
            }
            capacity.product_kg_per_day = capacity
                .volume_limit_kg_per_day
                .min(capacity.heat_limit_kg_per_day);
            capacity.design_limit_kg_per_day = capacity.product_kg_per_day;
        }
        if chemifacta_industry::capital::purification_active(route, settings) {
            let p = settings
                .brine_purification
                .as_ref()
                .expect("active purification");
            let node = graph
                .nodes
                .iter()
                .find(|n| n.id == "purified-brine")
                .ok_or_else(|| error("purification design unit"))?;
            let wet = node
                .inputs
                .iter()
                .map(|id| state.streams[id].mass_flow(model).map(|x| x.0))
                .collect::<std::result::Result<Vec<_>, _>>()?
                .into_iter()
                .sum::<f64>();
            let flow = wet / model.parameters.water_density_kg_m3 * capacity.product_kg_per_day
                / (metrics.product_kg_s * 86400.0);
            capacity.purification_equipment = Some(
                chemifacta_industry::capital::PurificationEquipment::for_flow(
                    &p.conditions,
                    flow,
                    size.dimensions().fill_fraction,
                )
                .map_err(error)?,
            );
        }
        if capacity.product_kg_per_day != solved_product_kg_per_day {
            self.resize_direct_heat(
                model,
                &mut capacity,
                solved_product_kg_per_day,
                size.dimensions(),
            )?;
        }
        Ok(capacity)
    }
    pub fn evaluate_scaled(
        &self,
        model: &ProcessModel,
        route: SodaRoute,
        settings: &SodaSettings,
        size: FactorySize,
        factor: f64,
    ) -> Result<CapacityEvaluation> {
        let dimensions = size.dimensions_scaled(factor)?;
        let base_dimensions = size.dimensions();
        let mut capacity = self.evaluate(model, route, settings, size)?;
        let reference_product_kg_per_day = capacity.product_kg_per_day;
        capacity.design_limit_kg_per_day = capacity.product_kg_per_day * factor;
        capacity.volume_limit_kg_per_day *=
            dimensions.working_volume_m3() / base_dimensions.working_volume_m3();
        if let Some(limit) = &mut capacity.recovery_volume_limit_kg_per_day {
            *limit *= dimensions.working_volume_m3() / base_dimensions.working_volume_m3();
        }
        let area_ratio = dimensions.heating_area_m2() / base_dimensions.heating_area_m2();
        capacity.heat_limit_kg_per_day *= area_ratio;
        for unit in &mut capacity.unit_heat_limits {
            unit.available_watts *= area_ratio;
            unit.product_kg_per_day *= area_ratio;
        }
        capacity.product_kg_per_day = capacity
            .volume_limit_kg_per_day
            .min(capacity.heat_limit_kg_per_day)
            .min(capacity.design_limit_kg_per_day);
        if capacity.product_kg_per_day != reference_product_kg_per_day
            && let Some(equipment) = &capacity.purification_equipment
        {
            let p = settings
                .brine_purification
                .as_ref()
                .expect("purification design");
            let flow = equipment.design_flow_m3_s * capacity.product_kg_per_day
                / reference_product_kg_per_day;
            capacity.purification_equipment = Some(
                chemifacta_industry::capital::PurificationEquipment::for_flow(
                    &p.conditions,
                    flow,
                    dimensions.fill_fraction,
                )
                .map_err(error)?,
            );
        }
        // The size's base height: area follows the duty (proportional to the
        // factor), so volume and the 0.6 power cost follow the same law as
        // the uniform cylinders (V proportional to the factor).
        self.resize_direct_heat(
            model,
            &mut capacity,
            reference_product_kg_per_day,
            base_dimensions,
        )?;
        Ok(capacity)
    }
    /// PROC5b.1 A1: re-size each direct-heat unit when the design product
    /// changes (duty proportional to product) or the cylinder preset scales.
    fn resize_direct_heat(
        &self,
        model: &ProcessModel,
        capacity: &mut CapacityEvaluation,
        old_product_kg_per_day: f64,
        dimensions: Dimensions,
    ) -> Result<()> {
        let flux = model.parameters.heat_transfer_w_m2_k * self.heat_driving_difference_k;
        let new_product = capacity.product_kg_per_day;
        if let Some(units) = &mut capacity.direct_heat_equipment {
            for unit in units.iter_mut() {
                *unit = chemifacta_industry::capital::DirectHeatEquipment::for_duty(
                    &unit.unit,
                    // Ratio first: an unchanged product keeps the exact duty.
                    unit.duty_watts * (new_product / old_product_kg_per_day),
                    flux,
                    dimensions,
                )
                .map_err(error)?;
            }
        }
        Ok(())
    }
    fn evaluate_solved(
        &self,
        model: &ProcessModel,
        route: SodaRoute,
        size: FactorySize,
        solved: (&Flowsheet, &SteadyState),
        metrics: &SodaMetrics,
        purification: bool,
    ) -> Result<CapacityEvaluation> {
        let (graph, state) = solved;
        ensure(state.balance.closes(1e-8, 1e-8), "capacity process balance")?;
        let wet_bottleneck = match route {
            SodaRoute::Solvay => &self.wet_bottlenecks.ammonia,
            SodaRoute::Leblanc => &self.wet_bottlenecks.sulfate,
        };
        let wet = graph
            .nodes
            .iter()
            .find(|n| n.id == *wet_bottleneck)
            .ok_or_else(|| error("missing capacity wet unit"))?;
        let wet_mass_kg_s = wet
            .inputs
            .iter()
            .map(|p| state.streams[p].mass_flow(model).map(|m| m.0))
            .collect::<std::result::Result<Vec<_>, _>>()?
            .into_iter()
            .sum::<f64>();
        let dimensions = size.dimensions();
        let reference_product_kg_per_day = metrics.product_kg_s * 86400.0;
        let volume_limit_kg_per_day = dimensions.working_volume_m3()
            * model.parameters.water_density_kg_m3
            / (self.wet_residence_time_s * wet_mass_kg_s)
            * reference_product_kg_per_day;
        let available_watts = model.parameters.heat_transfer_w_m2_k
            * dimensions.heating_area_m2()
            * self.heat_driving_difference_k;
        let mut unit_heat_limits = Vec::new();
        let mut direct = Vec::new();
        for node in &graph.nodes {
            // PROC5b.1: the purification installation is sized to flow, not
            // the standard cylinder's heating surface. Its actual utility
            // duty remains in material/energy balances and operating costs.
            if node.id == "purified-brine" && purification {
                continue;
            }
            let result = &state.units[&node.id];
            let required = if let Some(burn) = &result.combustion {
                burn.lower_heating_power.0 - result.rejected_heat.0
            } else {
                result.external_heat.0.max(0.0)
            };
            ensure(
                required.is_finite() && required >= 0.0,
                "invalid unit capacity heat",
            )?;
            // PROC5b.1 A1: a directly fired / live-steam unit is sized to its
            // duty below instead of capping the train.
            if required > 0.0 && self.direct_heat.units.contains(&node.id) {
                direct.push((node.id.clone(), required));
                continue;
            }
            if required > 0.0 {
                let limit = available_watts / required * reference_product_kg_per_day;
                ensure(
                    limit.is_finite() && limit > 0.0,
                    "invalid unit heat capacity",
                )?;
                unit_heat_limits.push(UnitHeatCapacity {
                    unit: node.id.clone(),
                    required_watts_at_reference_flow: required,
                    available_watts,
                    product_kg_per_day: limit,
                });
            }
        }
        let limiting = unit_heat_limits
            .iter()
            .min_by(|a, b| a.product_kg_per_day.total_cmp(&b.product_kg_per_day))
            .ok_or_else(|| error("missing capacity heat load"))?;
        let heat_limit_kg_per_day = limiting.product_kg_per_day;
        let thermal_bottleneck = limiting.unit.clone();
        ensure(
            volume_limit_kg_per_day.is_finite() && volume_limit_kg_per_day > 0.0,
            "invalid volume capacity",
        )?;
        let product_kg_per_day = volume_limit_kg_per_day.min(heat_limit_kg_per_day);
        let flux = model.parameters.heat_transfer_w_m2_k * self.heat_driving_difference_k;
        let direct_heat_equipment = direct
            .into_iter()
            .map(|(unit, required)| {
                chemifacta_industry::capital::DirectHeatEquipment::for_duty(
                    &unit,
                    required * product_kg_per_day / reference_product_kg_per_day,
                    flux,
                    dimensions,
                )
                .map_err(error)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(CapacityEvaluation {
            product_kg_per_day: volume_limit_kg_per_day.min(heat_limit_kg_per_day),
            design_limit_kg_per_day: volume_limit_kg_per_day.min(heat_limit_kg_per_day),
            volume_limit_kg_per_day,
            heat_limit_kg_per_day,
            wet_bottleneck: wet_bottleneck.clone(),
            thermal_bottleneck,
            unit_heat_limits,
            recovery_volume_limit_kg_per_day: None,
            purification_equipment: None,
            direct_heat_equipment: Some(direct_heat_equipment),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(a: f64, b: f64) {
        assert!(
            (a - b).abs() <= 1e-7 * a.abs().max(b.abs()).max(1.0),
            "{a} != {b}"
        );
    }
    #[test]
    fn bundled_estimates_validate_and_bad_assumptions_are_rejected() {
        let bundled = CapacitySettings::bundled().unwrap();
        assert_eq!(bundled.pilot.crew_count().unwrap(), 6);
        assert_eq!(bundled.industry.crew_count().unwrap(), 12);
        assert_eq!(bundled.crew_scaling.minimum_per_shift, 1);
        for value in [0.0, -1.0, f64::INFINITY, f64::NAN] {
            let mut bad = bundled.clone();
            bad.wet_residence_time_s = value;
            assert!(bad.validate().is_err());
            let mut bad = bundled.clone();
            bad.heat_driving_difference_k = value;
            assert!(bad.validate().is_err());
        }
        let mut bad = bundled.clone();
        bad.pilot.crew_per_shift = 0;
        assert!(bad.validate().is_err());
        bad = bundled.clone();
        bad.industry.shifts_per_day = 0;
        assert!(bad.validate().is_err());
        bad = bundled.clone();
        bad.crew_scaling.minimum_per_shift = 0;
        assert!(bad.validate().is_err());
        bad = bundled.clone();
        bad.crew_scaling.minimum_per_shift = 3;
        assert!(bad.validate().is_err());
        bad = bundled.clone();
        bad.wet_bottlenecks.ammonia = "missing".into();
        assert!(bad.validate().is_err());
        bad = bundled.clone();
        bad.classification = "measured".into();
        assert!(bad.validate().is_err());
        assert!(CapacitySettings::from_toml("schema_version = 1").is_err());
        let source = include_str!("../../../../data/industry/capacity.toml");
        assert!(CapacitySettings::from_toml(&format!("unexpected = 1\n{source}")).is_err());
    }
    #[test]
    fn capacity_reproduces_bal1_and_obeys_every_heat_unit_and_geometry() {
        let model = ProcessModel::soda().unwrap();
        let assumptions = CapacitySettings::bundled().unwrap();
        // PROC2 (docs/process/PROC2.md): the metered limestone lowers the
        // kiln's heat; the ammonia PILOT is limited by the carbonation tower's
        // volume (963.897). PROC5b.1 A1: the directly fired lime kiln and the
        // engine house are sized to their duty and no longer cap a train, so
        // the PROC1 rules of revision 0 (kiln heat 953.936 before) reach the
        // same tower volume. The bicarbonate calciner (an indirectly heated
        // pan) is the hottest rated unit; the sulfate evaporator still binds.
        for (route, expected, bottleneck, revision) in [
            (SodaRoute::Leblanc, 398.996, "evaporator", 2),
            (SodaRoute::Solvay, 963.897, "bicarbonate-kiln", 2),
            (SodaRoute::Solvay, 963.897, "bicarbonate-kiln", 0),
        ] {
            let settings = SodaSettings {
                ammonia_recovery: 0.995,
                fuel_model_revision: revision,
                ..Default::default()
            };
            let pilot = assumptions
                .evaluate(&model, route, &settings, FactorySize::Pilot)
                .unwrap();
            assert!((pilot.product_kg_per_day - expected).abs() < 0.001);
            // Directly fired / live-steam units are sized, never rated.
            let direct = pilot.direct_heat_equipment.as_ref().unwrap();
            let expected_direct: &[&str] = match route {
                SodaRoute::Solvay => &["lime-kiln", "ammonia-stripper"],
                SodaRoute::Leblanc => &["salt-cake-furnace", "black-ash-furnace"],
            };
            for unit in expected_direct {
                let d = direct.iter().find(|d| d.unit == *unit).unwrap();
                close(
                    d.heating_area_m2,
                    d.duty_watts
                        / (model.parameters.heat_transfer_w_m2_k
                            * assumptions.heat_driving_difference_k),
                );
                assert!(pilot.unit_heat_limits.iter().all(|u| u.unit != *unit));
            }
            assert_eq!(pilot.thermal_bottleneck, bottleneck);
            assert_eq!(
                pilot.product_kg_per_day,
                pilot
                    .volume_limit_kg_per_day
                    .min(pilot.heat_limit_kg_per_day)
            );
            for heat in &pilot.unit_heat_limits {
                assert!(pilot.product_kg_per_day <= heat.product_kg_per_day);
                assert!(heat.required_watts_at_reference_flow > 0.0);
            }
            let industry = assumptions
                .evaluate(&model, route, &settings, FactorySize::Industry)
                .unwrap();
            close(
                industry.volume_limit_kg_per_day,
                pilot.volume_limit_kg_per_day * 1000.0,
            );
            close(
                industry.heat_limit_kg_per_day,
                pilot.heat_limit_kg_per_day * 100.0,
            );
            close(
                industry.product_kg_per_day,
                (pilot.volume_limit_kg_per_day * 1000.0).min(pilot.heat_limit_kg_per_day * 100.0),
            );
            // Residence time and driving temperature change the appropriate
            // physical bound, rather than introducing a capacity multiplier.
            let mut long_residence = assumptions.clone();
            long_residence.wet_residence_time_s *= 100.0;
            let slow = long_residence
                .evaluate(&model, route, &settings, FactorySize::Pilot)
                .unwrap();
            close(
                slow.volume_limit_kg_per_day,
                pilot.volume_limit_kg_per_day / 100.0,
            );
            assert_eq!(slow.product_kg_per_day, slow.volume_limit_kg_per_day);
            let mut lower_heat = assumptions.clone();
            lower_heat.heat_driving_difference_k /= 2.0;
            let cool = lower_heat
                .evaluate(&model, route, &settings, FactorySize::Pilot)
                .unwrap();
            close(
                cool.heat_limit_kg_per_day,
                pilot.heat_limit_kg_per_day / 2.0,
            );
            let scaled_settings = SodaSettings {
                flow_scale: 2.0,
                ..settings
            };
            let scaled = assumptions
                .evaluate(&model, route, &scaled_settings, FactorySize::Pilot)
                .unwrap();
            close(scaled.product_kg_per_day, pilot.product_kg_per_day);
        }
    }
    #[test]
    fn selectable_design_factors_resize_physical_envelopes_and_crews() {
        let model = ProcessModel::soda().unwrap();
        let assumptions = CapacitySettings::bundled().unwrap();
        for route in [SodaRoute::Solvay, SodaRoute::Leblanc] {
            for size in [FactorySize::Pilot, FactorySize::Industry] {
                let settings = SodaSettings::default();
                let base = assumptions
                    .evaluate(&model, route, &settings, size)
                    .unwrap();
                for factor in CAPACITY_FACTORS {
                    let scaled = assumptions
                        .evaluate_scaled(&model, route, &settings, size, factor)
                        .unwrap();
                    close(scaled.product_kg_per_day, base.product_kg_per_day * factor);
                    close(
                        scaled.volume_limit_kg_per_day,
                        base.volume_limit_kg_per_day * factor,
                    );
                    close(
                        scaled.heat_limit_kg_per_day,
                        base.heat_limit_kg_per_day * factor.powf(2.0 / 3.0),
                    );
                    assert!(scaled.product_kg_per_day <= scaled.design_limit_kg_per_day);
                    assert!(scaled.product_kg_per_day <= scaled.volume_limit_kg_per_day);
                    assert!(scaled.product_kg_per_day <= scaled.heat_limit_kg_per_day);
                    let dimensions = size.dimensions_scaled(factor).unwrap();
                    close(
                        dimensions.equipment_cost(&model).unwrap()
                            / size.dimensions().equipment_cost(&model).unwrap(),
                        factor.powf(0.6),
                    );
                    // BAL6 P6: crews follow the rating (PILOT factor 1 = 6,
                    // one per shift at least); INDUSTRY is 100 x PILOT.
                    let crew = assumptions
                        .crew_scaled(&model, route, &settings, size, factor, &scaled)
                        .unwrap();
                    let expected = match size {
                        FactorySize::Pilot if factor == 1.0 => 6,
                        FactorySize::Pilot => 3,
                        FactorySize::Industry => {
                            let ratio = scaled.product_kg_per_day
                                / assumptions
                                    .evaluate(&model, route, &settings, FactorySize::Pilot)
                                    .unwrap()
                                    .product_kg_per_day;
                            // Heat scales 100x, volume 1000x: a heat-limited
                            // PILOT gives 100; PROC2's volume-limited ammonia
                            // PILOT gives more (docs/process/PROC2.md).
                            assert!(
                                factor < 1.0
                                    || (ratio - 100.0).abs() < 1e-6
                                    || (route == SodaRoute::Solvay
                                        && (100.0..1000.0).contains(&ratio)),
                                "{ratio}"
                            );
                            3 * (2.0 * ratio).round() as u64
                        }
                    };
                    assert_eq!(crew.crew_count().unwrap(), expected);
                }
            }
        }
        for invalid in [0.0, 0.2, 1.1, -0.1, f64::NAN, f64::INFINITY] {
            assert!(
                assumptions
                    .evaluate_scaled(
                        &model,
                        SodaRoute::Solvay,
                        &SodaSettings::default(),
                        FactorySize::Pilot,
                        invalid
                    )
                    .is_err()
            );
        }
    }
}
