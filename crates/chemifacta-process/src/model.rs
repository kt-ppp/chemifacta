use std::collections::BTreeMap;

use chemifacta_core::{
    brine::{BrineInput, BrineOptions, GasBoundary, equilibrate},
    brine_data::BrineDatabase,
    element::ElementTable,
    high_temperature::HighTemperatureDatabase,
    mixture::Mixture,
    pitzer::PitzerDatabase,
    species::{Phase, Species},
    sulfuric_acid::SulfuricAcidModel,
    units::Temperature,
};
use serde::Deserialize;
use thiserror::Error;

use crate::{fuel::Fuel, stream::Stream};

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("invalid process setting: {0}")]
    Invalid(String),
    #[error("chemistry: {0}")]
    Chemistry(String),
    #[error("steady recycle did not converge after {iterations} iterations (residual {residual})")]
    NonConvergence { iterations: usize, residual: f64 },
    #[error("balance failed: {0}")]
    Balance(String),
}

pub(crate) fn require(ok: bool, message: &str) -> Result<(), ProcessError> {
    if ok {
        Ok(())
    } else {
        Err(ProcessError::Invalid(message.into()))
    }
}
pub(crate) fn chemistry(e: impl std::fmt::Display) -> ProcessError {
    ProcessError::Chemistry(e.to_string())
}
pub(crate) fn nonnegative(x: f64) -> bool {
    x.is_finite() && x >= 0.0
}
pub(crate) fn fraction(x: f64) -> bool {
    x.is_finite() && (0.0..=1.0).contains(&x)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameters {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub reference_temperature_k: f64,
    /// One common mass Cp, including solids and vapor: explicit caloric proxy.
    pub heat_capacity_j_kg_k: f64,
    /// Constant free-water latent heat at reference temperature, not boiling law.
    pub latent_heat_j_kg: f64,
    pub water_density_kg_m3: f64,
    pub heat_transfer_w_m2_k: f64,
    pub settling_velocity_m_s: f64,
    pub reference_cost: f64,
    pub reference_volume_m3: f64,
    pub cost_exponent: f64,
    pub product_price_per_kg: f64,
    pub operating_cost_per_s: f64,
    pub fuels: Vec<Fuel>,
}

pub struct ProcessModel {
    pub elements: ElementTable,
    pub equilibrium_data: BrineDatabase,
    pub pitzer: PitzerDatabase,
    pub parameters: Parameters,
    /// Opt-in standard formation + sensible enthalpy. None retains M7's proxy.
    pub thermochemistry: Option<HighTemperatureDatabase>,
    /// CH1a opt-in: lead-chamber chemistry and the H2SO4-H2O solution
    /// enthalpy added to every stream's enthalpy. None (all existing models)
    /// leaves stream enthalpies exactly as before.
    pub sulfuric: Option<SulfuricAcidModel>,
}

/// PERF3c: the identity of a model's data for exact-input memos (the
/// fields `SodaSettings::solve_with`'s cache compares): equal keys mean the
/// same parameters, elements, Pitzer table, thermochemistry, sulfuric-acid
/// model and equilibrium data.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelKey {
    parameters: String,
    elements: ElementTable,
    pitzer: PitzerDatabase,
    thermochemistry: Option<HighTemperatureDatabase>,
    sulfuric: Option<String>,
    equilibrium_data: BrineDatabase,
}

impl ProcessModel {
    /// PERF3c: see [`ModelKey`].
    pub fn cache_key(&self) -> ModelKey {
        ModelKey {
            parameters: format!("{:?}", self.parameters),
            elements: self.elements.clone(),
            pitzer: self.pitzer.clone(),
            thermochemistry: self.thermochemistry.clone(),
            sulfuric: self.sulfuric.as_ref().map(|s| format!("{s:?}")),
            equilibrium_data: self.equilibrium_data.clone(),
        }
    }
    pub fn builtin() -> Result<Self, ProcessError> {
        Self::from_parameters(include_str!("../../../data/process/parameters.toml"))
    }
    pub fn from_parameters(text: &str) -> Result<Self, ProcessError> {
        let p: Parameters = toml::from_str(text).map_err(chemistry)?;
        require(
            p.schema_version == 1
                && p.classification == "game_simplification"
                && !p.source.trim().is_empty(),
            "parameter provenance/schema",
        )?;
        for x in [
            p.heat_capacity_j_kg_k,
            p.latent_heat_j_kg,
            p.water_density_kg_m3,
            p.heat_transfer_w_m2_k,
            p.settling_velocity_m_s,
            p.reference_cost,
            p.reference_volume_m3,
            p.cost_exponent,
        ] {
            require(
                x.is_finite() && x > 0.0,
                "positive finite model coefficient required",
            )?;
        }
        require(
            (273.15..=373.15).contains(&p.reference_temperature_k)
                && nonnegative(p.product_price_per_kg)
                && nonnegative(p.operating_cost_per_s),
            "invalid reference temperature or price",
        )?;
        require(!p.fuels.is_empty(), "empty fuel dataset")?;
        let mut ids = std::collections::BTreeSet::new();
        for fuel in &p.fuels {
            fuel.validate()?;
            require(ids.insert(&fuel.id), "duplicate fuel id")?;
        }
        Ok(Self {
            elements: ElementTable::builtin().map_err(chemistry)?,
            equilibrium_data: BrineDatabase::builtin().map_err(chemistry)?,
            pitzer: PitzerDatabase::builtin().map_err(chemistry)?,
            parameters: p,
            thermochemistry: None,
            sulfuric: None,
        })
    }
    /// Same chemistry for either soda route; no process/technology unlock flag.
    pub fn soda() -> Result<Self, ProcessError> {
        let mut model = Self::builtin()?;
        model.thermochemistry = Some(
            HighTemperatureDatabase::builtin()
                .and_then(|d| {
                    d.with_reference_only_profiles(include_str!(
                        "../../../data/process/proc5-thermal.toml"
                    ))
                })
                .map_err(chemistry)?,
        );
        Ok(model)
    }
    /// CH1a lead-chamber process: M12a + CH1a thermochemistry and the
    /// H2SO4-H2O integral solution enthalpy (NBS, 298.15 K data).
    pub fn lead_chamber() -> Result<Self, ProcessError> {
        let mut model = Self::builtin()?;
        let sulfuric = SulfuricAcidModel::builtin().map_err(chemistry)?;
        model.thermochemistry = Some(sulfuric.thermal.clone());
        model.sulfuric = Some(sulfuric);
        Ok(model)
    }
    pub fn species(&self, formula: &str, phase: Phase) -> Result<Species, ProcessError> {
        Species::parse(formula, phase, &self.elements).map_err(chemistry)
    }
    pub fn molar_mass(&self, formula: &str) -> Result<f64, ProcessError> {
        self.species(formula, Phase::Solid)?
            .formula()
            .molar_mass(&self.elements)
            .map(|m| m.0)
            .map_err(chemistry)
    }
    pub fn fuel(&self, id: &str) -> Result<&Fuel, ProcessError> {
        self.parameters
            .fuels
            .iter()
            .find(|f| f.id == id)
            .ok_or_else(|| ProcessError::Invalid(format!("unknown fuel: {id}")))
    }
    /// Isothermal equilibrium. Thermal phase/solution enthalpies are omitted by
    /// the separate caloric proxy, not silently replaced inside core.
    pub fn equilibrate(&self, stream: &Stream) -> Result<(Stream, Vec<String>), ProcessError> {
        stream.validate()?;
        require(
            (stream.pressure.0 - 101325.0).abs() < 1.0,
            "M7 equilibrium is restricted to 101325 Pa",
        )?;
        let water_basis = stream.water_kg_s(self)?;
        if water_basis == 0.0 {
            return Ok((stream.clone(), vec![]));
        }
        let result = equilibrate(
            &BrineInput {
                inventory: stream.scaled(1.0 / water_basis)?.rates,
                temperature: stream.temperature,
                gas: GasBoundary::None,
            },
            &self.equilibrium_data,
            &self.pitzer,
            &self.elements,
            &BrineOptions::default(),
        )
        .map_err(chemistry)?;
        let mut out = stream.clone();
        out.rates = result.inventory;
        out = out.scaled(water_basis)?;
        let mut warnings = result.warnings;
        for (id, ws) in result.data_warnings {
            for w in ws {
                warnings.push(format!("{id}: {w:?}"));
            }
        }
        Ok((out, warnings))
    }
    pub fn empty_stream(&self) -> Stream {
        Stream {
            rates: Mixture::new(),
            temperature: Temperature(self.parameters.reference_temperature_k),
            pressure: chemifacta_core::units::Pressure(101325.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrineEquilibriumResult {
    pub stream: Stream,
    pub water_activity: f64,
    pub ionic_strength_mol_per_kg: f64,
    pub saturation_indices: BTreeMap<String, f64>,
    pub warnings: Vec<String>,
}

impl ProcessModel {
    /// Aqueous-solid M3a brine equilibrium with explicit `BrineOptions`, exposing
    /// Pitzer water activity, ionic strength, and mineral saturation indices.
    pub fn equilibrate_with_options(
        &self,
        stream: &Stream,
        options: &BrineOptions,
    ) -> Result<BrineEquilibriumResult, ProcessError> {
        stream.validate()?;
        require(
            (stream.pressure.0 - 101325.0).abs() <= 1e-6,
            "aqueous brine equilibrium is fixed at 101325 Pa",
        )?;
        let water_basis = stream.water_kg_s(self)?;
        require(
            water_basis > 0.0,
            "explicit liquid H2O required for brine equilibrium",
        )?;
        let result = equilibrate(
            &BrineInput {
                inventory: stream.scaled(1.0 / water_basis)?.rates,
                temperature: stream.temperature,
                gas: GasBoundary::None,
            },
            &self.equilibrium_data,
            &self.pitzer,
            &self.elements,
            options,
        )
        .map_err(chemistry)?;
        let mut warnings = result.warnings.clone();
        for (id, ws) in &result.data_warnings {
            for w in ws {
                warnings.push(format!("{id}: {w:?}"));
            }
        }
        let mut out = self.empty_stream();
        out.temperature = stream.temperature;
        out.pressure = stream.pressure;
        out.rates = result.inventory;
        Ok(BrineEquilibriumResult {
            stream: out.scaled(water_basis)?,
            water_activity: result.water_activity,
            ionic_strength_mol_per_kg: result.ionic_strength_mol_per_kg,
            saturation_indices: result.saturation_indices,
            warnings,
        })
    }
}
