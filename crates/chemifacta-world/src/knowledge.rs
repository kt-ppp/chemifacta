//! Observation-only player knowledge. This module has no RegionTruth input.
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    Cell, DepositId, Geology, LakeId, MassInventory, Mineral, Position, Substance, SurveyId,
    WaterParcel, WorldError, narrow, require,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SurveyTarget {
    Surface(Cell),
    Deposit(DepositId),
    Lake(LakeId),
    River(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Property {
    MassFractionPpm(Substance),
    /// Bulk retained salts / solvent water, not dissolved concentration.
    BulkSaltMgPerWaterLiter,
    /// Dissolved-equivalent screening under SX1's explicit complete-dissolution
    /// assumption; not a solubility/speciation calculation or a drinking test.
    DissolvedSaltMgPerWaterLiter,
    DissolvedComponentMgPerWaterLiter(Substance),
    DepthMm,
    ResourceMassGrams,
    ElevationMm,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Estimate {
    pub value: u64,
    pub absolute_uncertainty: u64,
}

impl Estimate {
    pub fn interval(&self) -> (u64, u64) {
        (
            self.value.saturating_sub(self.absolute_uncertainty),
            self.value.saturating_add(self.absolute_uncertainty),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measurement {
    pub property: Property,
    pub estimate: Estimate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurveyArea {
    pub center: Position,
    pub radius_m: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurveyMethod {
    SampleAnalysis,
    FieldMeasurement,
    DrillingEstimate,
}

/// Observed classification of the held surface aliquot, never a regional
/// resource map. Mineral identification does not reveal depth or reserves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceObservation {
    Ground(Geology),
    Ore(Mineral),
    Water,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurveyReport {
    pub id: SurveyId,
    pub target: SurveyTarget,
    pub area: SurveyArea,
    pub day: u64,
    pub method: SurveyMethod,
    pub measurements: Vec<Measurement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<SurfaceObservation>,
}

impl SurveyReport {
    pub fn validate(&self) -> Result<(), WorldError> {
        require(
            !self.measurements.is_empty() && self.measurements.len() <= 32,
            "survey measurements",
        )?;
        require(self.area.radius_m <= 1_000_000, "survey coverage radius")?;
        validate_surface(self.target, self.surface)?;
        let mut seen = BTreeSet::new();
        for measurement in &self.measurements {
            require(
                seen.insert(measurement.property),
                "duplicate survey property",
            )?;
            require(
                measurement
                    .estimate
                    .value
                    .checked_add(measurement.estimate.absolute_uncertainty)
                    .is_some(),
                "survey interval overflow",
            )?;
            if matches!(measurement.property, Property::MassFractionPpm(_)) {
                require(
                    measurement.estimate.value <= 1_000_000
                        && measurement.estimate.absolute_uncertainty <= 1_000_000,
                    "grade ppm bounds",
                )?;
            }
            if let Property::DissolvedComponentMgPerWaterLiter(substance) = measurement.property {
                require(substance.is_salt(), "non-salt dissolved component")?;
            }
            if self.surface.is_some() {
                require(
                    self.method == SurveyMethod::SampleAnalysis && self.area.radius_m == 0,
                    "surface observation requires point sample analysis",
                )?;
                let appropriate = match self.surface {
                    Some(SurfaceObservation::Ground(_) | SurfaceObservation::Ore(_)) => {
                        matches!(measurement.property, Property::MassFractionPpm(_))
                    }
                    Some(SurfaceObservation::Water) => matches!(
                        measurement.property,
                        Property::BulkSaltMgPerWaterLiter
                            | Property::DissolvedSaltMgPerWaterLiter
                            | Property::DissolvedComponentMgPerWaterLiter(_)
                            | Property::MassFractionPpm(_)
                    ),
                    None => true,
                };
                require(
                    appropriate,
                    "surface sample reports only measured composition",
                )?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerKnowledge {
    reports: Vec<SurveyReport>,
}

impl PlayerKnowledge {
    /// The only estimate-update API accepts measurements, never hidden world
    /// state. Older evidence stays inspectable; newest day/id wins per property.
    /// Conflicting surveys are not silently fused into false precision.
    /// ```compile_fail
    /// use chemifacta_world::{PlayerKnowledge, Region};
    /// let region = Region::generate(1).unwrap();
    /// PlayerKnowledge::default().apply(region.truth());
    /// ```
    pub fn apply(&mut self, report: SurveyReport) -> Result<(), WorldError> {
        report.validate()?;
        require(
            !self.reports.iter().any(|r| r.id == report.id),
            "duplicate survey id",
        )?;
        self.reports.push(report);
        self.reports.sort_by_key(|r| (r.day, r.id));
        Ok(())
    }
    pub fn reports(&self) -> &[SurveyReport] {
        &self.reports
    }
    pub fn surveyed_areas(&self) -> impl Iterator<Item = &SurveyArea> {
        self.reports.iter().map(|r| &r.area)
    }
    pub fn estimate(&self, target: SurveyTarget, property: Property) -> Option<&Estimate> {
        self.reports
            .iter()
            .rev()
            .filter(|r| r.target == target)
            .find_map(|r| {
                r.measurements
                    .iter()
                    .find(|m| m.property == property)
                    .map(|m| &m.estimate)
            })
    }
    pub(crate) fn validate(&self) -> Result<(), WorldError> {
        let mut ids = BTreeSet::new();
        let mut previous = None;
        for report in &self.reports {
            report.validate()?;
            require(ids.insert(report.id), "duplicate saved survey id")?;
            require(
                previous.is_none_or(|key| key <= (report.day, report.id)),
                "unsorted survey records",
            )?;
            previous = Some((report.day, report.id));
        }
        Ok(())
    }
}

/// Backend sample: extraction is already debited before this is returned. Raw
/// composition is deliberately private; UI receives only analyse() output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "FieldSampleData")]
pub struct FieldSample {
    pub(crate) target: SurveyTarget,
    pub(crate) position: Position,
    pub(crate) day: u64,
    pub(crate) ore: Option<MassInventory>,
    pub(crate) water: Option<WaterParcel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) surface: Option<SurfaceObservation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldSampleData {
    target: SurveyTarget,
    position: Position,
    day: u64,
    ore: Option<MassInventory>,
    water: Option<WaterParcel>,
    #[serde(default)]
    surface: Option<SurfaceObservation>,
}

impl TryFrom<FieldSampleData> for FieldSample {
    type Error = WorldError;

    fn try_from(data: FieldSampleData) -> Result<Self, Self::Error> {
        let sample = Self {
            target: data.target,
            position: data.position,
            day: data.day,
            ore: data.ore,
            water: data.water,
            surface: data.surface,
        };
        sample.validate()?;
        Ok(sample)
    }
}

fn validate_surface(
    target: SurveyTarget,
    surface: Option<SurfaceObservation>,
) -> Result<(), WorldError> {
    require(
        match surface {
            None => true,
            Some(SurfaceObservation::Ground(_)) => matches!(target, SurveyTarget::Surface(_)),
            Some(SurfaceObservation::Ore(_)) => matches!(target, SurveyTarget::Deposit(_)),
            Some(SurfaceObservation::Water) => {
                matches!(target, SurveyTarget::Lake(_) | SurveyTarget::River(_))
            }
        },
        "surface observation target",
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssayProtocol {
    pub grade_resolution_ppm: u32,
    pub salinity_resolution_mg_per_water_liter: u64,
}

impl FieldSample {
    /// Structural validation for privately retained/serde-restored aliquots.
    /// Raw composition has no public getter; only analyse() produces knowledge.
    /// ```compile_fail
    /// use chemifacta_world::{Region, Position, Grams, WaterLiters};
    /// let mut region = Region::generate(1).unwrap();
    /// let sample = region.sample_surface(Position { x_m: 0, z_m: 0 }, Grams(1000), WaterLiters(10)).unwrap();
    /// let hidden = sample.ore;
    /// ```
    pub fn validate(&self) -> Result<(), WorldError> {
        validate_surface(self.target, self.surface)?;
        match (&self.ore, &self.water, self.target) {
            (Some(ore), None, SurveyTarget::Deposit(_) | SurveyTarget::Surface(_)) => {
                ore.validate()?;
                require(ore.total()?.0 > 0, "empty solid sample")?;
                if matches!(self.target, SurveyTarget::Surface(_)) {
                    require(
                        matches!(self.surface, Some(SurfaceObservation::Ground(_))),
                        "missing ground observation",
                    )?;
                }
            }
            (None, Some(water), SurveyTarget::Lake(_) | SurveyTarget::River(_)) => {
                water.validate()?;
                require(water.water.0 > 0, "dry water sample")?;
            }
            _ => {
                return Err(WorldError::Invalid(
                    "sample material/target mismatch".into(),
                ));
            }
        }
        Ok(())
    }

    pub fn analyse(
        &self,
        id: SurveyId,
        protocol: AssayProtocol,
    ) -> Result<SurveyReport, WorldError> {
        self.validate()?;
        require(
            (1..=1_000_000).contains(&protocol.grade_resolution_ppm)
                && protocol.salinity_resolution_mg_per_water_liter > 0,
            "assay resolution",
        )?;
        let quantize = |value: u64, resolution: u64| -> Result<Estimate, WorldError> {
            let rounded = narrow(
                u128::from(value / resolution) * u128::from(resolution)
                    + u128::from(resolution / 2),
            )?;
            Ok(Estimate {
                value: rounded,
                absolute_uncertainty: resolution / 2 + 1,
            })
        };
        let mut measurements = Vec::new();
        if let Some(ore) = &self.ore {
            require(ore.total()?.0 > 0, "empty ore sample")?;
            for &substance in ore.components().keys() {
                let mut estimate = quantize(
                    u64::from(ore.fraction_ppm(substance)?),
                    u64::from(protocol.grade_resolution_ppm),
                )?;
                estimate.value = estimate.value.min(1_000_000);
                measurements.push(Measurement {
                    property: Property::MassFractionPpm(substance),
                    estimate,
                });
            }
        }
        if let Some(water) = &self.water {
            require(water.water.0 > 0, "dry water sample")?;
            let concentration =
                narrow(u128::from(water.salts.total()?.0) * 1000 / u128::from(water.water.0))?;
            measurements.push(Measurement {
                property: Property::BulkSaltMgPerWaterLiter,
                estimate: quantize(
                    concentration,
                    protocol.salinity_resolution_mg_per_water_liter,
                )?,
            });
            if self.surface == Some(SurfaceObservation::Water) {
                // All recorded neutral salts are treated as dissolved for this
                // screening model. Keep the original bulk property for older
                // procurement code; do not call this a phase equilibrium result.
                // One component can lose <1 g at the integer aliquot boundary.
                // The total can accumulate that loss across all four salts.
                let concentration_uncertainty = 1000_u64.div_ceil(water.water.0);
                // KCl (seawater potassium, W1) is reported only when present,
                // so salt-lake reports keep their original measurement list.
                let potassium = water.salts.amount(Substance::KCl).0 > 0;
                let salt_count = if potassium { 5 } else { 4 };
                let mut estimate = quantize(
                    concentration,
                    protocol.salinity_resolution_mg_per_water_liter,
                )?;
                if concentration == 0 {
                    estimate.value = 0;
                }
                estimate.absolute_uncertainty = crate::add(
                    estimate.absolute_uncertainty,
                    concentration_uncertainty * salt_count,
                )?;
                measurements.push(Measurement {
                    property: Property::DissolvedSaltMgPerWaterLiter,
                    estimate,
                });
                for substance in [
                    Substance::NaCl,
                    Substance::MgCl2,
                    Substance::CaCl2,
                    Substance::Na2SO4,
                    Substance::KCl,
                ]
                .into_iter()
                .filter(|s| *s != Substance::KCl || potassium)
                {
                    let mass = water.salts.amount(substance);
                    let concentration =
                        narrow(u128::from(mass.0) * 1000 / u128::from(water.water.0))?;
                    let mut estimate = quantize(
                        concentration,
                        protocol.salinity_resolution_mg_per_water_liter,
                    )?;
                    if concentration == 0 {
                        estimate.value = 0;
                    }
                    estimate.absolute_uncertainty =
                        crate::add(estimate.absolute_uncertainty, concentration_uncertainty)?;
                    measurements.push(Measurement {
                        property: Property::DissolvedComponentMgPerWaterLiter(substance),
                        estimate,
                    });
                }
            }
        }
        let result = SurveyReport {
            id,
            target: self.target,
            area: SurveyArea {
                center: self.position,
                radius_m: 0,
            },
            day: self.day,
            method: SurveyMethod::SampleAnalysis,
            measurements,
            surface: self.surface,
        };
        result.validate()?;
        Ok(result)
    }
}
