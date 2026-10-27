//! Ideal additive standard enthalpy and constant-Cp, constant-pressure balances.
//! Includes chemical formation enthalpy, not just sensible heat. This is not an
//! internal-energy/rigid-vessel solver: no PV work, latent or excess mixing heat.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::{
    mixture::Mixture,
    provenance::Conditions,
    thermo::{
        REFERENCE_TEMPERATURE_K, TemperatureModel, ThermoDatabase, ThermoError, finite, property,
    },
    units::{Energy, Temperature},
};

#[derive(Debug, Clone, Copy)]
pub struct ThermalStream<'a> {
    pub mixture: &'a Mixture,
    pub conditions: Conditions,
}

#[derive(Debug, Error)]
pub enum EnergyError {
    #[error(transparent)]
    Thermo(#[from] ThermoError),
    #[error("energy balance requires at least one inlet stream")]
    NoStreams,
    #[error("inlet and outlet element amounts or charge are inconsistent")]
    InventoryMismatch,
    #[error("total outlet heat capacity must be positive; got {0} J/K")]
    NonpositiveHeatCapacity(f64),
}

/// Sum n_i [formation H_i(298.15 K) + Cp_i (T-298.15 K)], in J.
/// At precisely 298.15 K, absent Cp is not needed and remains absent. Else every
/// nonzero component needs Cp. No solution excess/dilution enthalpy is inferred.
pub fn mixture_enthalpy(
    database: &ThermoDatabase,
    mixture: &Mixture,
    conditions: Conditions,
) -> Result<Energy, ThermoError> {
    let model = if conditions.temperature.0 == REFERENCE_TEMPERATURE_K {
        TemperatureModel::Reference
    } else {
        TemperatureModel::ConstantHeatCapacity
    };
    let reference = database.conditions_for_model(conditions, model)?;
    let mut h = 0.0;
    for (species, amount) in mixture.amounts() {
        let entry = database.entry(species)?;
        let mut molar = property(&entry.enthalpy, species, "formation enthalpy", reference)?;
        if model == TemperatureModel::ConstantHeatCapacity {
            molar = finite(
                molar
                    + property(&entry.heat_capacity, species, "heat capacity", reference)?
                        * (conditions.temperature.0 - REFERENCE_TEMPERATURE_K),
                "molar enthalpy",
            )?;
        }
        h = finite(h + amount.0 * molar, "mixture enthalpy")?;
    }
    Ok(Energy(h))
}

/// Sum n_i Cp_i in J/K. Negative conventional single-ion contributions are
/// retained. Only a whole-mixture Cp used as a temperature denominator must be
/// positive; an absent ionic Cp cannot be replaced with water or with zero.
pub fn mixture_heat_capacity(
    database: &ThermoDatabase,
    mixture: &Mixture,
    conditions: Conditions,
) -> Result<f64, ThermoError> {
    let reference =
        database.conditions_for_model(conditions, TemperatureModel::ConstantHeatCapacity)?;
    let mut cp = 0.0;
    for (species, amount) in mixture.amounts() {
        let entry = database.entry(species)?;
        cp = finite(
            cp + amount.0 * property(&entry.heat_capacity, species, "heat capacity", reference)?,
            "mixture heat capacity",
        )?;
    }
    Ok(cp)
}

/// Solve H_out(T) = sum(H_in) + heat for the caller-specified outlet inventory.
/// `heat=Energy(0.0)` is adiabatic; positive heat enters the system. Composition
/// can change via a balanced reaction, but this function does not find equilibrium.
/// All states use 1 bar and standard (I=0) quantities; fixed phases and the local
/// temperature approximation interval are checked for every inlet and outlet.
/// Elements and charge must agree within 1e-10 mol + 1e-10 relative tolerance.
pub fn adiabatic_temperature(
    database: &ThermoDatabase,
    streams: &[ThermalStream<'_>],
    final_mixture: &Mixture,
    heat: Energy,
) -> Result<Temperature, EnergyError> {
    if streams.is_empty() {
        return Err(EnergyError::NoStreams);
    }
    finite(heat.0, "external heat")?;
    check_inventory(streams, final_mixture)?;
    let mut incoming = 0.0;
    for stream in streams {
        incoming = finite(
            incoming + mixture_enthalpy(database, stream.mixture, stream.conditions)?.0,
            "inlet enthalpy",
        )?;
    }
    let standard = Conditions::standard();
    let reference_h = mixture_enthalpy(database, final_mixture, standard)?.0;
    let cp = mixture_heat_capacity(database, final_mixture, standard)?;
    if cp <= 0.0 {
        return Err(EnergyError::NonpositiveHeatCapacity(cp));
    }
    let t = finite(
        REFERENCE_TEMPERATURE_K
            + (finite(incoming + heat.0, "target enthalpy")? - reference_h) / cp,
        "adiabatic temperature",
    )?;
    let output = Conditions {
        temperature: Temperature(t),
        ..standard
    };
    database.conditions_for_model(output, TemperatureModel::ConstantHeatCapacity)?;
    Ok(Temperature(t))
}

fn check_inventory(streams: &[ThermalStream<'_>], output: &Mixture) -> Result<(), EnergyError> {
    let mut elements: BTreeMap<String, f64> = BTreeMap::new();
    let mut charge = 0.0;
    for stream in streams {
        for (species, n) in stream.mixture.amounts() {
            for (symbol, count) in species.formula().composition() {
                let total = elements.entry(symbol.clone()).or_default();
                *total = finite(*total + n.0 * f64::from(*count), "inlet element amount")?;
            }
            charge = finite(
                charge + n.0 * f64::from(species.formula().charge_number()),
                "inlet charge amount",
            )?;
        }
    }
    let mut final_elements: BTreeMap<String, f64> = BTreeMap::new();
    let mut final_charge = 0.0;
    for (species, n) in output.amounts() {
        for (symbol, count) in species.formula().composition() {
            let total = final_elements.entry(symbol.clone()).or_default();
            *total = finite(*total + n.0 * f64::from(*count), "outlet element amount")?;
        }
        final_charge = finite(
            final_charge + n.0 * f64::from(species.formula().charge_number()),
            "outlet charge amount",
        )?;
    }
    let keys: BTreeSet<_> = elements.keys().chain(final_elements.keys()).collect();
    if !near(charge, final_charge)
        || keys.into_iter().any(|k| {
            !near(
                *elements.get(k).unwrap_or(&0.0),
                *final_elements.get(k).unwrap_or(&0.0),
            )
        })
    {
        return Err(EnergyError::InventoryMismatch);
    }
    Ok(())
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-10 + 1e-10 * a.abs().max(b.abs())
}
