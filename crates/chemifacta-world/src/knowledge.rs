//! Observation-only player knowledge. This module has no RegionTruth input.
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    Cell, DepositId, LakeId, MassInventory, Position, Substance, SurveyId, WaterParcel, WorldError,
    narrow, require,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SurveyTarget {
    Surface(Cell),
    Deposit(DepositId),
    Lake(LakeId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Property {
    MassFractionPpm(Substance),
    /// Bulk retained salts / solvent water, not dissolved concentration.
    BulkSaltMgPerWaterLiter,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurveyReport {
    pub id: SurveyId,
    pub target: SurveyTarget,
    pub area: SurveyArea,
    pub day: u64,
    pub method: SurveyMethod,
    pub measurements: Vec<Measurement>,
}

impl SurveyReport {
    pub fn validate(&self) -> Result<(), WorldError> {
        require(
            !self.measurements.is_empty() && self.measurements.len() <= 32,
            "survey measurements",
        )?;
        require(self.area.radius_m <= 1_000_000, "survey coverage radius")?;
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
pub struct FieldSample {
    pub(crate) target: SurveyTarget,
    pub(crate) position: Position,
    pub(crate) day: u64,
    pub(crate) ore: Option<MassInventory>,
    pub(crate) water: Option<WaterParcel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssayProtocol {
    pub grade_resolution_ppm: u32,
    pub salinity_resolution_mg_per_water_liter: u64,
}

impl FieldSample {
    pub fn analyse(
        &self,
        id: SurveyId,
        protocol: AssayProtocol,
    ) -> Result<SurveyReport, WorldError> {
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
        };
        result.validate()?;
        Ok(result)
    }
}
