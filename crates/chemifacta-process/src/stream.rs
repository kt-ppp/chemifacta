use crate::{
    ProcessError, ProcessModel,
    model::{chemistry, nonnegative, require},
};
use chemifacta_core::{
    mixture::Mixture,
    species::{Phase, Species},
    units::{AmountOfSubstance, Pressure, Temperature},
};

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct MolarFlow(pub f64); // mol/s
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct MassFlow(pub f64); // kg/s
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Power(pub f64); // W = J/s

/// Every Mixture amount here denotes the material crossing a port in ONE SI
/// second (mol/s). It is never an equipment inventory. Species carry phases.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub rates: Mixture,
    pub temperature: Temperature,
    pub pressure: Pressure,
}
impl Stream {
    pub fn validate(&self) -> Result<(), ProcessError> {
        require(
            self.temperature.0.is_finite()
                && (273.15..=6000.0).contains(&self.temperature.0)
                && self.pressure.0.is_finite()
                && self.pressure.0 > 0.0,
            "stream T/P outside supported range",
        )?;
        for n in self.rates.amounts().values() {
            require(nonnegative(n.0), "invalid molar flow")?;
        }
        Ok(())
    }
    pub fn set_flow(&mut self, species: Species, flow: MolarFlow) -> Result<(), ProcessError> {
        self.rates
            .set_amount(species, AmountOfSubstance(flow.0))
            .map_err(chemistry)
    }
    pub fn mass_flow(&self, model: &ProcessModel) -> Result<MassFlow, ProcessError> {
        self.validate()?;
        self.rates
            .total_mass(&model.elements)
            .map(|m| MassFlow(m.0))
            .map_err(chemistry)
    }
    pub fn water_kg_s(&self, model: &ProcessModel) -> Result<f64, ProcessError> {
        Ok(self.rates.amount(&model.species("H2O", Phase::Liquid)?).0 * model.molar_mass("H2O")?)
    }
    /// M7: condensed h=0 at Tref, vapor additionally carries proxy L.
    /// Opt-in M12b: standard formation H plus source-bounded sensible H.
    /// Neither mode supplies solution excess/dilution enthalpy.
    pub fn enthalpy_flow(&self, model: &ProcessModel) -> Result<Power, ProcessError> {
        self.validate()?;
        if let Some(database) = &model.thermochemistry {
            let mut h = match &model.sulfuric {
                Some(sulfuric) => sulfuric
                    .solution_enthalpy_j(&self.rates)
                    .map_err(chemistry)?,
                None => 0.0,
            };
            for (species, n) in self.rates.amounts() {
                h += n.0
                    * database
                        .state(species, self.temperature)
                        .map_err(chemistry)?
                        .h_j_per_mol;
            }
            require(h.is_finite(), "standard enthalpy overflow")?;
            return Ok(Power(h));
        }
        require(
            (273.15..=373.15).contains(&self.temperature.0),
            "M7 caloric proxy temperature range",
        )?;
        let cp = model.parameters.heat_capacity_j_kg_k;
        let sensible = self.mass_flow(model)?.0
            * cp
            * (self.temperature.0 - model.parameters.reference_temperature_k);
        let gas_water =
            self.rates.amount(&model.species("H2O", Phase::Gas)?).0 * model.molar_mass("H2O")?;
        let h = sensible + gas_water * model.parameters.latent_heat_j_kg;
        require(h.is_finite(), "enthalpy overflow")?;
        Ok(Power(h))
    }
    pub fn scaled(&self, factor: f64) -> Result<Self, ProcessError> {
        require(nonnegative(factor), "invalid stream scale")?;
        let mut out = self.clone();
        out.rates = Mixture::new();
        for (s, n) in self.rates.amounts() {
            out.set_flow(s.clone(), MolarFlow(n.0 * factor))?;
        }
        Ok(out)
    }
}

/// Adiabatic mixing with common Cp; pressure letdown is ignored energetically.
/// Different port pressures are rejected (no implicit pump/compressor).
/// In standard-enthalpy mode only equal-temperature mixing is supported here;
/// use ChemicalUnit::MixAt for explicitly controlled, heated/cooled mixing.
pub fn mix(model: &ProcessModel, inputs: &[Stream]) -> Result<Stream, ProcessError> {
    let mut out = model.empty_stream();
    let mut weighted_t = 0.0;
    let mut mass = 0.0;
    if let Some(first) = inputs.first() {
        out.pressure = first.pressure;
        if model.thermochemistry.is_some() {
            out.temperature = first.temperature;
        }
    }
    for input in inputs {
        input.validate()?;
        require(
            model.thermochemistry.is_none() || input.temperature == out.temperature,
            "standard enthalpy mixing requires equal T or ChemicalUnit::MixAt",
        )?;
        require(
            (input.pressure.0 - out.pressure.0).abs() < 1e-6,
            "mixer pressure mismatch",
        )?;
        let m = input.mass_flow(model)?.0;
        weighted_t += m * (input.temperature.0 - out.temperature.0);
        mass += m;
        for (s, n) in input.rates.amounts() {
            out.set_flow(s.clone(), MolarFlow(out.rates.amount(s).0 + n.0))?;
        }
    }
    require(
        mass.is_finite() && weighted_t.is_finite(),
        "mixer numeric overflow",
    )?;
    if mass > 0.0 {
        out.temperature = Temperature(out.temperature.0 + weighted_t / mass);
    }
    out.validate()?;
    Ok(out)
}
