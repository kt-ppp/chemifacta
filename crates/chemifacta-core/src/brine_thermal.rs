//! Coupled temperature/composition equilibrium with a local additive-enthalpy
//! approximation. Standard partial molar H and Cp are required for every species.
//! Concentrated-solution excess enthalpy is not supplied by this approximation.
use thiserror::Error;

use crate::{
    brine::{self, BrineError, BrineInput, BrineOptions, BrineResult, GasBoundary},
    brine_data::BrineDatabase,
    element::ElementTable,
    energy::{mixture_enthalpy, mixture_heat_capacity},
    pitzer::PitzerDatabase,
    provenance::Conditions,
    thermo::{ThermoDatabase, ThermoError},
    units::{Energy, Temperature},
};

#[derive(Debug, Clone, PartialEq)]
pub struct AdiabaticResult {
    pub equilibrium: BrineResult,
    pub temperature: Temperature,
    pub inlet_enthalpy: Energy,
    pub outlet_enthalpy: Energy,
    pub residual: Energy,
    pub warnings: Vec<String>,
}
#[derive(Debug, Error)]
pub enum AdiabaticError {
    #[error(transparent)]
    Equilibrium(#[from] BrineError),
    #[error(transparent)]
    ThermalData(#[from] ThermoError),
    #[error("unsupported adiabatic condition: {0}")]
    Unsupported(&'static str),
    #[error("enthalpy root not bracketed within the thermal model interval")]
    OutsideThermalRange,
    #[error("coupled enthalpy/composition calculation did not converge")]
    NonConvergence,
}

/// Constant-pressure, single-inlet H_out(T,equilibrium(T)) = H_in + heat.
/// The energy model retains M2's conservative 288.15..308.15 K approximation
/// interval and I=0 standard partial molar quantities. No absent Cp is replaced
/// by zero, even at the reference temperature. Gas boundaries are rejected:
/// open gas requires reservoir enthalpy, fixed headspace requires a U balance.
/// Pitzer controls equilibrium but does not supply excess mixing enthalpy here.
pub fn adiabatic_equilibrate(
    input: &BrineInput,
    db: &BrineDatabase,
    pitzer: &PitzerDatabase,
    thermo: &ThermoDatabase,
    elements: &ElementTable,
    options: &BrineOptions,
    heat: Energy,
) -> Result<AdiabaticResult, AdiabaticError> {
    if !matches!(input.gas, GasBoundary::None) {
        return Err(AdiabaticError::Unsupported(
            "gas boundary energy model unavailable",
        ));
    }
    if !heat.0.is_finite() {
        return Err(AdiabaticError::Unsupported("nonfinite external heat"));
    }
    let conditions = Conditions {
        temperature: input.temperature,
        ..Conditions::standard()
    };
    if mixture_heat_capacity(thermo, &input.inventory, conditions)? <= 0.0 {
        return Err(AdiabaticError::Unsupported(
            "nonpositive total inlet heat capacity",
        ));
    }
    let incoming = mixture_enthalpy(thermo, &input.inventory, conditions)?;
    let target = incoming.0 + heat.0;
    if !target.is_finite() {
        return Err(AdiabaticError::Unsupported("enthalpy overflow"));
    }
    let range = thermo
        .approximation_validity
        .temperature_k
        .ok_or(AdiabaticError::Unsupported("missing thermal interval"))?;
    // This is an explicit bound of the coupled model, not an extrapolation of
    // the supplied database's local heat-capacity approximation.
    let mut low = range.min.max(288.15);
    let mut high = range.max.min(308.15);
    let evaluate = |t: f64| -> Result<(BrineResult, Energy), AdiabaticError> {
        let mut trial = input.clone();
        trial.temperature = Temperature(t);
        let result = brine::equilibrate(&trial, db, pitzer, elements, options)?;
        let conditions = Conditions {
            temperature: Temperature(t),
            ..Conditions::standard()
        };
        if mixture_heat_capacity(thermo, &result.inventory, conditions)? <= 0.0 {
            return Err(AdiabaticError::Unsupported(
                "nonpositive total outlet heat capacity",
            ));
        }
        let h = mixture_enthalpy(thermo, &result.inventory, conditions)?;
        Ok((result, h))
    };
    let (_, h_low) = evaluate(low)?;
    let (_, h_high) = evaluate(high)?;
    if h_low.0 > target || h_high.0 < target {
        return Err(AdiabaticError::OutsideThermalRange);
    }
    for _ in 0..80 {
        let t = (low + high) * 0.5;
        let (equilibrium, h) = evaluate(t)?;
        let residual = h.0 - target;
        if residual.abs() <= 1e-6 || high - low < 1e-11 {
            if residual.abs() > 1e-5 {
                return Err(AdiabaticError::NonConvergence);
            }
            return Ok(AdiabaticResult {
                equilibrium, temperature: Temperature(t), inlet_enthalpy: incoming,
                outlet_enthalpy: h, residual: Energy(residual),
                warnings: vec![
                    "constant standard partial molar Cp; local 288.15..308.15 K approximation".into(),
                    "excess, dilution and mixing enthalpy omitted; concentrated brine calorimetry is not validated".into(),
                    "NBS thermal data and PHREEQC equilibrium data are independently evaluated; not one strictly consistent Gibbs-energy dataset".into(),
                ],
            });
        }
        if residual > 0.0 {
            high = t;
        } else {
            low = t;
        }
    }
    Err(AdiabaticError::NonConvergence)
}
