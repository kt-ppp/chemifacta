use chemifacta_core::{element::ElementTable, formula::Formula};
use serde::{Deserialize, Deserializer, Serialize, de::Error};

use crate::{AssayModel, ChallengeError, QualitySettings, require};

/// Scenario assumptions, not chemical laws or a certified assay specification.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChallengeDefinition {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    pub client: String,
    pub request: String,
    pub provisional_note: String,
    pub conditions: AcceptanceConditions,
    pub inspection: InspectionSettings,
    pub rewards: RewardSchedule,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DefinitionData {
    schema_version: u32,
    id: String,
    title: String,
    client: String,
    request: String,
    provisional_note: String,
    conditions: AcceptanceConditions,
    inspection: InspectionSettings,
    rewards: RewardSchedule,
}

impl<'de> Deserialize<'de> for ChallengeDefinition {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let d = DefinitionData::deserialize(deserializer)?;
        let result = Self {
            schema_version: d.schema_version,
            id: d.id,
            title: d.title,
            client: d.client,
            request: d.request,
            provisional_note: d.provisional_note,
            conditions: d.conditions,
            inspection: d.inspection,
            rewards: d.rewards,
        };
        result.validate().map_err(D::Error::custom)?;
        Ok(result)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptanceConditions {
    /// M6-compatible name: minimum fraction of the configured assay component.
    pub minimum_nacl_mass_fraction: f64,
    pub minimum_mass_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InspectionSettings {
    /// Publicly requested component, matched only against identified solid phases.
    pub component_formula: String,
    pub assay: AssayModel,
    #[serde(default)]
    pub quality: Option<QualitySettings>,
    pub mass_kg: ErrorModel,
    /// Historical M6 field name: error for the configured component's fraction.
    pub nacl_mass_fraction: ErrorModel,
}

/// Uniform random error plus a fixed offset, rounded to the stated resolution.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ErrorModel {
    pub resolution: f64,
    pub random_half_width: f64,
    pub systematic_bias: f64,
}

impl ErrorModel {
    pub fn validate(&self) -> Result<(), ChallengeError> {
        require(
            self.resolution.is_finite()
                && self.resolution > 0.0
                && self.random_half_width.is_finite()
                && self.random_half_width >= 0.0
                && self.systematic_bias.is_finite(),
            "invalid inspection error model",
        )?;
        let bound = self.maximum_error();
        require(
            bound.is_finite() && bound > 0.0 && self.standard_uncertainty().is_finite(),
            "invalid inspection uncertainty",
        )
    }

    pub fn maximum_error(&self) -> f64 {
        self.random_half_width + self.resolution * 0.5 + self.systematic_bias.abs()
    }

    pub fn standard_uncertainty(&self) -> f64 {
        (self.random_half_width / 3.0_f64.sqrt())
            .hypot(self.resolution / 12.0_f64.sqrt())
            .hypot(self.systematic_bias)
    }
}

/// Cumulative one-time entitlements in provisional game currency units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardSchedule {
    pub accepted: u64,
    pub candidate: u64,
    pub verified: u64,
    pub reproducible: u64,
}

impl ChallengeDefinition {
    pub fn from_toml(input: &str) -> Result<Self, ChallengeError> {
        Ok(toml::from_str(input)?)
    }

    pub fn builtin_salt_lake() -> Result<Self, ChallengeError> {
        Self::from_toml(include_str!("../../../data/challenges/salt_lake.toml"))
    }

    pub fn validate(&self) -> Result<(), ChallengeError> {
        require(self.schema_version == 1, "unsupported challenge schema")?;
        for value in [
            &self.id,
            &self.title,
            &self.client,
            &self.request,
            &self.provisional_note,
        ] {
            require(!value.trim().is_empty(), "empty challenge text")?;
        }
        require(
            self.conditions.minimum_nacl_mass_fraction.is_finite()
                && (0.0..=1.0).contains(&self.conditions.minimum_nacl_mass_fraction)
                && self.conditions.minimum_mass_kg.is_finite()
                && self.conditions.minimum_mass_kg > 0.0,
            "invalid acceptance conditions",
        )?;
        self.inspection.mass_kg.validate()?;
        self.inspection.nacl_mass_fraction.validate()?;
        let elements =
            ElementTable::builtin().map_err(|e| ChallengeError::Invalid(e.to_string()))?;
        let component = Formula::parse(&self.inspection.component_formula, &elements)
            .map_err(|e| ChallengeError::Invalid(e.to_string()))?;
        require(
            component.charge_number() == 0,
            "inspection component must be neutral",
        )?;
        component
            .molar_mass(&elements)
            .map_err(|e| ChallengeError::Invalid(e.to_string()))?;
        if let Some(quality) = &self.inspection.quality {
            quality.validate(&elements)?;
        }
        if let AssayModel::SaltConvention(settings) = &self.inspection.assay {
            require(
                component
                    == Formula::parse("NaCl", &elements)
                        .map_err(|e| ChallengeError::Invalid(e.to_string()))?,
                "salt convention estimates NaCl only; use direct_solid for another target",
            )?;
            settings.validate(&elements)?;
        }
        require(
            self.rewards.accepted <= self.rewards.candidate
                && self.rewards.candidate <= self.rewards.verified
                && self.rewards.verified <= self.rewards.reproducible,
            "reward entitlements must be monotonic",
        )
    }
}
