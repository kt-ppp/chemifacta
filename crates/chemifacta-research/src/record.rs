use std::collections::BTreeMap;

use chemifacta_lab::{ExperimentRecord, Lab, LabError, PlayerReport, Unit};
use serde::{Deserialize, Serialize};

use crate::{
    PlayerOperation, Procedure, RecordId, ResearchError, SampleId, require,
    verification::{RecordLineage, record_lineage},
};

/// Units are exact labels: graph extraction never silently converts units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuantityUnit {
    /// R3: g/L.
    KilogramPerCubicMetre,
    /// R3: kg per t product.
    KilogramPerTonne,
    KilogramPerDay,
    /// Plant-scale volume in m3 (a pilot chamber), shown as m3; the bench
    /// `CubicMetre` is shown in mL.
    ChamberCubicMetre,
    MolPerKilogramWater,
    Metre,
    Kilogram,
    Kelvin,
    CubicMetre,
    Ph,
    Second,
    Watt,
    Fraction,
    Percent,
    /// CER1c: a mortar's strength, Pa (the ceramics panel's prediction and
    /// the testing machine's stress).
    Pascal,
    /// CER1c-2: a testing machine's breaking load, N.
    Newton,
    /// FAT1c: saponification or acid value, mg KOH per g.
    MilligramKohPerGram,
    /// ELEC1b electrochemical meter units.
    Volt,
    Ampere,
    Coulomb,
    Joule,
    Ohm,
    /// ORG1c: theoretical stages of a still (a count).
    TheoreticalStages,
    /// ORG1e: specific gravity at 15 C, water at 15 C.
    SpecificGravity,
    /// ELEC2c: mol per litre of liquor.
    MolPerLitre,
    /// HP1c: an electricity meter's reading, kWh.
    KilowattHour,
    /// FERM1: the angle of a polarimeter, degrees.
    Degree,
    /// ADV1c: optical density of a photographic layer.
    OpticalDensity,
    /// ELEC4b: a ratio of two amounts (the molar ratio NaF/AlF3 of a bath).
    Ratio,
    /// NUC1b.1: counts per second.
    PerSecond,
    /// NUC1b.1: voltage fall of an electroscope leaf, V/s.
    VoltPerSecond,
}

impl From<Unit> for QuantityUnit {
    fn from(unit: Unit) -> Self {
        match unit {
            Unit::KilogramPerCubicMetre => Self::KilogramPerCubicMetre,
            Unit::KilogramPerTonne => Self::KilogramPerTonne,
            Unit::KilogramPerDay => Self::KilogramPerDay,
            Unit::MolPerKilogramWater => Self::MolPerKilogramWater,
            Unit::Metre => Self::Metre,
            Unit::Fraction => Self::Fraction,
            Unit::Kilogram => Self::Kilogram,
            Unit::Kelvin => Self::Kelvin,
            Unit::CubicMetre => Self::CubicMetre,
            Unit::Ph => Self::Ph,
            Unit::Newton => Self::Newton,
            Unit::Pascal => Self::Pascal,
            Unit::MilligramKohPerGram => Self::MilligramKohPerGram,
            Unit::Volt => Self::Volt,
            Unit::Ampere => Self::Ampere,
            Unit::Coulomb => Self::Coulomb,
            Unit::Joule => Self::Joule,
            Unit::Ohm => Self::Ohm,
            Unit::TheoreticalStages => Self::TheoreticalStages,
            Unit::SpecificGravity => Self::SpecificGravity,
            Unit::MolPerLitre => Self::MolPerLitre,
            Unit::KilowattHour => Self::KilowattHour,
            Unit::Degree => Self::Degree,
            Unit::OpticalDensity => Self::OpticalDensity,
            Unit::Ratio => Self::Ratio,
            Unit::PerSecond => Self::PerSecond,
            Unit::VoltPerSecond => Self::VoltPerSecond,
            Unit::Second => Self::Second,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub value: f64,
    pub unit: QuantityUnit,
    pub standard_uncertainty: f64,
    /// Conservative comparison interval, not a statistical confidence interval.
    pub maximum_error: f64,
}

impl Quantity {
    pub fn exact(value: f64, unit: QuantityUnit) -> Self {
        Self {
            value,
            unit,
            standard_uncertainty: 0.0,
            maximum_error: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), ResearchError> {
        require(
            self.value.is_finite()
                && self.standard_uncertainty.is_finite()
                && self.maximum_error.is_finite()
                && self.standard_uncertainty >= 0.0
                && self.maximum_error >= self.standard_uncertainty
                && (self.value - self.maximum_error).is_finite()
                && (self.value + self.maximum_error).is_finite(),
            "quantity must have finite value and nonnegative, bounded uncertainties",
        )
    }

    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.unit == other.unit
            && self.value - self.maximum_error <= other.value + other.maximum_error
            && other.value - other.maximum_error <= self.value + self.maximum_error
    }
}

impl From<&chemifacta_lab::Measurement> for Quantity {
    fn from(value: &chemifacta_lab::Measurement) -> Self {
        Self {
            value: value.value,
            unit: value.unit.into(),
            standard_uncertainty: value.standard_uncertainty,
            maximum_error: value.maximum_error,
        }
    }
}

/// A provisional game calendar; no wall-clock or locale dependence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GameDateTime {
    pub day: u64,
    pub second_of_day: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordMetadata {
    pub id: RecordId,
    pub date: GameDateTime,
    pub purpose: String,
    /// Player-declared method and physical aliquot identity, never chemical IDs.
    pub method: String,
    pub aliquot: String,
    /// Player-known conditions (e.g. prescribed added volume), not inferred
    /// from hidden inventory or the transfer fraction and a true volume.
    pub conditions: BTreeMap<String, Quantity>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotebookStep {
    pub operation: PlayerOperation,
    pub report: PlayerReport,
}

/// An allowlist projection. There is no Bench, species, seed, true composition,
/// true pH, solver result, or ExperimentRecord field in this type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotebookRecord {
    pub metadata: RecordMetadata,
    pub procedure: Procedure,
    pub steps: Vec<NotebookStep>,
    /// NOTE2c: which sample each reading step read, worked out from the
    /// experiment's whole history. Records made before have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineage: Option<RecordLineage>,
}

impl NotebookRecord {
    pub fn from_lab(
        source: &ExperimentRecord,
        metadata: RecordMetadata,
    ) -> Result<Self, ResearchError> {
        // This adapter never reads initial/final_state/manifest. The seed only
        // numbers the experiment's measurement noise: the lineage's
        // execution IDs are hashed from it and the player's own history.
        let steps = player_steps(&source.steps);
        let lineage = record_lineage(source.seed, &steps, 0)?;
        let mut record = Self::from_player_steps(metadata, steps)?;
        record.lineage = Some(lineage);
        Ok(record)
    }

    pub fn from_player_steps(
        metadata: RecordMetadata,
        steps: Vec<NotebookStep>,
    ) -> Result<Self, ResearchError> {
        let procedure = Procedure::new(
            steps.iter().map(|step| step.operation.clone()).collect(),
            metadata.conditions.clone(),
        )?;
        let record = Self {
            metadata,
            procedure,
            steps,
            lineage: None,
        };
        record.validate()?;
        Ok(record)
    }

    pub fn validate(&self) -> Result<(), ResearchError> {
        require(
            self.lineage
                .as_ref()
                .is_none_or(|l| l.steps.keys().all(|s| *s < self.steps.len())),
            "lineage of a step the record does not have",
        )?;
        require(
            self.metadata.date.second_of_day < 86_400,
            "invalid game time",
        )?;
        require(!self.metadata.method.trim().is_empty(), "method is empty")?;
        require(!self.metadata.aliquot.trim().is_empty(), "aliquot is empty")?;
        self.procedure.validate()?;
        let expected = Procedure::new(
            self.steps
                .iter()
                .map(|step| step.operation.clone())
                .collect(),
            self.metadata.conditions.clone(),
        )?;
        require(
            self.procedure == expected,
            "record procedure/steps disagree",
        )?;
        let mut previous = 0.0;
        for step in &self.steps {
            let r = &step.report;
            require(
                r.time_s.is_finite() && r.time_s >= previous,
                "invalid report time",
            )?;
            previous = r.time_s;
            for m in &r.measurements {
                Quantity::from(m).validate()?;
                require(
                    m.resolution.is_finite() && m.resolution > 0.0,
                    "invalid resolution",
                )?;
                require(
                    m.time_s.is_finite() && m.time_s == r.time_s,
                    "measurement time disagrees",
                )?;
            }
        }
        Ok(())
    }

    pub(crate) fn independent_of(&self, other: &Self) -> bool {
        self.metadata.id != other.metadata.id
            && (self.metadata.date.day != other.metadata.date.day
                || self.metadata.aliquot != other.metadata.aliquot)
    }
}

/// The player's view of recorded operations.
pub(crate) fn player_steps(steps: &[chemifacta_lab::RecordedStep]) -> Vec<NotebookStep> {
    steps
        .iter()
        .map(|step| NotebookStep {
            operation: PlayerOperation::from(&step.operation),
            report: step.result.player_view(),
        })
        .collect()
}

/// Labels and the player's guesses are the entire unknown-sample model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnknownSample {
    pub id: SampleId,
    pub label: String,
    pub identification_candidates: Vec<String>,
}

/// Backend-only storage. Never embed this in Notebook or a UI response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ReplayArchive {
    records: BTreeMap<RecordId, ExperimentRecord>,
}

impl ReplayArchive {
    pub fn insert(&mut self, id: RecordId, record: ExperimentRecord) -> Result<(), ResearchError> {
        if self.records.contains_key(&id) {
            return Err(ResearchError::Duplicate(format!("replay {id:?}")));
        }
        self.records.insert(id, record);
        Ok(())
    }

    pub fn record(&self, id: RecordId) -> Option<&ExperimentRecord> {
        self.records.get(&id)
    }

    pub fn replay(&self, id: RecordId) -> Result<Lab, LabError> {
        let record = self
            .record(id)
            .ok_or_else(|| LabError::Replay(format!("missing {id:?}")))?;
        Lab::replay(record)
    }
}
