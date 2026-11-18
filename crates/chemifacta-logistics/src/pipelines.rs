use serde::Deserialize;
use std::sync::OnceLock;

use crate::{LogisticsError, ModeDefinition, TransportMode, require};

const BUNDLED_PIPELINES: &str = include_str!("../../../data/logistics/pipelines.toml");

#[derive(Deserialize)]
struct RawPipelineCatalog {
    schema_version: u32,
    pipelines: Vec<PipelineSpec>,
}

/// Flow-sized pipeline specification (BAL7b B2; provisional Hughes 1859 + Laxton 1863 table).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PipelineSpec {
    pub diameter_mm: u32,
    pub nominal_inches: u32,
    /// Daily throughput at 0% grade, as nominal water-density load (g/day).
    pub capacity_grams_per_day: u64,
    pub construction_microcredits_per_m: u64,
    pub cost_microcredits_per_kg_km: u64,
    pub energy_joules_per_kg_km: u64,
}

/// Validated table of flow-sized pipeline diameters, ascending by diameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineCatalog {
    specs: Vec<PipelineSpec>,
}

static BUNDLED_CACHE: OnceLock<Result<PipelineCatalog, String>> = OnceLock::new();

impl PipelineCatalog {
    /// Load and validate the bundled pipeline diameter table (`data/logistics/pipelines.toml`).
    pub fn bundled() -> Result<&'static Self, LogisticsError> {
        BUNDLED_CACHE
            .get_or_init(|| Self::from_toml(BUNDLED_PIPELINES).map_err(|e| e.to_string()))
            .as_ref()
            .map_err(|msg| LogisticsError::Invalid(msg.clone()))
    }

    /// Parse and validate a pipeline diameter TOML document.
    pub fn from_toml(text: &str) -> Result<Self, LogisticsError> {
        let raw: RawPipelineCatalog = toml::from_str(text)
            .map_err(|e| LogisticsError::Invalid(format!("pipelines TOML: {e}")))?;
        require(raw.schema_version == 1, "pipelines schema_version")?;
        require(!raw.pipelines.is_empty(), "empty pipeline diameter table")?;
        let mut prev_d = 0u32;
        let mut prev_cap = 0u64;
        for spec in &raw.pipelines {
            require(
                spec.diameter_mm > prev_d && spec.nominal_inches > 0,
                "pipeline diameters must be strictly ascending",
            )?;
            require(
                spec.capacity_grams_per_day > prev_cap
                    && spec.capacity_grams_per_day <= 1_000_000_000_000_000,
                "pipeline capacity range/order",
            )?;
            require(
                spec.construction_microcredits_per_m > 0
                    && spec.construction_microcredits_per_m <= 1_000_000_000_000,
                "pipeline construction range",
            )?;
            require(
                spec.cost_microcredits_per_kg_km > 0
                    && spec.cost_microcredits_per_kg_km <= 1_000_000_000
                    && spec.energy_joules_per_kg_km > 0
                    && spec.energy_joules_per_kg_km <= 1_000_000_000,
                "pipeline freight/energy rate range",
            )?;
            prev_d = spec.diameter_mm;
            prev_cap = spec.capacity_grams_per_day;
        }
        Ok(Self {
            specs: raw.pipelines,
        })
    }

    pub fn specs(&self) -> &[PipelineSpec] {
        &self.specs
    }

    pub fn spec(&self, diameter_mm: u32) -> Result<&PipelineSpec, LogisticsError> {
        self.specs
            .iter()
            .find(|s| s.diameter_mm == diameter_mm)
            .ok_or_else(|| {
                LogisticsError::Invalid(format!("unknown pipeline diameter {diameter_mm} mm"))
            })
    }

    /// Smallest diameter whose level-ground cargo throughput reaches
    /// `cargo_grams_per_day`, or the largest available diameter when larger.
    pub fn for_nominal_flow(
        &self,
        cargo_grams_per_day: u64,
        load_factor_ppm: u64,
    ) -> &PipelineSpec {
        let needed = u128::from(cargo_grams_per_day);
        self.specs
            .iter()
            .find(|s| {
                u128::from(s.capacity_grams_per_day) * u128::from(load_factor_ppm) / 1_000_000
                    >= needed
            })
            .unwrap_or_else(|| self.specs.last().expect("non-empty specs"))
    }
}

/// Capacity, construction, freight-cost, and energy rates resolved for a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EffectiveRates {
    pub capacity_grams_per_day: u64,
    pub construction_microcredits_per_m: u64,
    pub cost_microcredits_per_kg_km: u64,
    pub energy_joules_per_kg_km: u64,
}

pub(crate) fn effective_link_rates(
    mode: &ModeDefinition,
    pipe_diameter_mm: Option<u32>,
) -> Result<EffectiveRates, LogisticsError> {
    match pipe_diameter_mm {
        None => Ok(EffectiveRates {
            capacity_grams_per_day: mode.capacity_grams_per_day,
            construction_microcredits_per_m: mode.construction_microcredits_per_m,
            cost_microcredits_per_kg_km: mode.cost_microcredits_per_kg_km,
            energy_joules_per_kg_km: mode.energy_joules_per_kg_km,
        }),
        Some(diameter) => {
            require(
                mode.mode == TransportMode::Pipeline,
                "pipe diameter requires a pipeline mode",
            )?;
            let spec = PipelineCatalog::bundled()?.spec(diameter)?;
            Ok(EffectiveRates {
                capacity_grams_per_day: spec.capacity_grams_per_day,
                construction_microcredits_per_m: spec.construction_microcredits_per_m,
                cost_microcredits_per_kg_km: spec.cost_microcredits_per_kg_km,
                energy_joules_per_kg_km: spec.energy_joules_per_kg_km,
            })
        }
    }
}
