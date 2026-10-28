//! CHO surrogate complete combustion; no ash, nitrogen, sulfur or incomplete burn.
use crate::{
    MassFlow, MolarFlow, Power, ProcessError, ProcessModel, Stream,
    model::{fraction, nonnegative, require},
};
use chemifacta_core::species::Phase;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fuel {
    pub id: String,
    pub lower_heating_value_j_kg: f64,
    pub carbon_mass_fraction: f64,
    pub hydrogen_mass_fraction: f64,
    pub oxygen_mass_fraction: f64,
    pub price_per_kg: f64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Combustion {
    /// Elemental bookkeeping surrogate (fuel C/H/O plus stoichiometric oxygen).
    /// This is not the actual chemical species of wood or coal.
    pub reactants: Stream,
    pub flue: Stream,
    pub oxygen_from_air: MolarFlow,
    pub co2: MassFlow,
    pub lower_heating_power: Power,
    /// M7: LHV + reference water-vapor enthalpy, a reference conversion (not HHV).
    /// M12b standard formation-H streams already carry chemical energy: 0 W.
    pub chemical_power: Power,
    pub fuel_cost_per_s: f64,
}
impl Fuel {
    pub fn validate(&self) -> Result<(), ProcessError> {
        require(
            !self.id.trim().is_empty()
                && !self.source.trim().is_empty()
                && self.lower_heating_value_j_kg.is_finite()
                && self.lower_heating_value_j_kg > 0.0
                && nonnegative(self.price_per_kg)
                && [
                    self.carbon_mass_fraction,
                    self.hydrogen_mass_fraction,
                    self.oxygen_mass_fraction,
                ]
                .into_iter()
                .all(fraction)
                && (self.carbon_mass_fraction
                    + self.hydrogen_mass_fraction
                    + self.oxygen_mass_fraction
                    - 1.0)
                    .abs()
                    < 1e-12,
            "fuel must have source, LHV and normalized CHO composition",
        )
    }
    pub fn burn(&self, model: &ProcessModel, rate: MassFlow) -> Result<Combustion, ProcessError> {
        require(
            model.thermochemistry.is_none(),
            "M7 surrogate combustion requires caloric proxy; use ChemicalUnit::Fired for standard enthalpy",
        )?;
        self.validate()?;
        require(nonnegative(rate.0), "invalid fuel rate")?;
        let carbon = rate.0 * self.carbon_mass_fraction / model.molar_mass("C")?;
        let hydrogen = rate.0 * self.hydrogen_mass_fraction / model.molar_mass("H")?;
        let oxygen = rate.0 * self.oxygen_mass_fraction / model.molar_mass("O")?;
        let air_oxygen = carbon + hydrogen / 4.0 - oxygen / 2.0;
        require(
            nonnegative(air_oxygen),
            "fuel surrogate requires negative combustion oxygen",
        )?;
        let mut reactants = model.empty_stream();
        for (f, p, n) in [
            ("C", Phase::Solid, carbon),
            ("H2", Phase::Gas, hydrogen / 2.0),
            ("O2", Phase::Gas, oxygen / 2.0 + air_oxygen),
        ] {
            reactants.set_flow(model.species(f, p)?, MolarFlow(n))?;
        }
        let mut flue = model.empty_stream();
        flue.set_flow(model.species("CO2", Phase::Gas)?, MolarFlow(carbon))?;
        flue.set_flow(model.species("H2O", Phase::Gas)?, MolarFlow(hydrogen / 2.0))?;
        let lhv = rate.0 * self.lower_heating_value_j_kg;
        let chemical = lhv + flue.enthalpy_flow(model)?.0;
        require(
            lhv.is_finite() && chemical.is_finite(),
            "combustion power overflow",
        )?;
        let cost = rate.0 * self.price_per_kg;
        require(cost.is_finite(), "fuel cost overflow")?;
        Ok(Combustion {
            reactants,
            flue,
            oxygen_from_air: MolarFlow(air_oxygen),
            co2: MassFlow(carbon * model.molar_mass("CO2")?),
            lower_heating_power: Power(lhv),
            chemical_power: Power(chemical),
            fuel_cost_per_s: cost,
        })
    }
}
