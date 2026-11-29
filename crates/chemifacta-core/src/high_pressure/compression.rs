//! Compression in stages of equal pressure ratio with the gas cooled to the
//! cooling water's temperature after every stage. Each stage is adiabatic:
//! the isentropic outlet follows from the real-gas entropy, and the work is
//! the isentropic enthalpy rise over the stage efficiency. Water condensing
//! in the coolers is drained. A stage delivering hotter than the cylinders
//! allow is refused (use more stages).
//!
//! The compressor is driven by an electric motor or directly by the engine
//! house's steam engine (`data/process/fuel.toml`: steam-side indicated work
//! = gas work / the blowing engine's efficiency).

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    Gas, GasCharge, Gases, HpError, Refusal, add_elements, check_elements, data_error, eos,
    params::{params, steam_engine},
    positive,
    purification::{check_explosive, saturated_water_mol},
    refused,
    separation::{saturated_ammonia_fraction, temperature_range},
    thermo::{MAXIMUM_K, thermo},
    within,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompressionSettings {
    pub outlet_pa: f64,
    pub stages: u32,
    /// The gas leaves every cooler at this temperature.
    pub cooling_k: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    pub inlet_pa: f64,
    pub outlet_pa: f64,
    pub discharge_k: f64,
    pub indicated_j: f64,
    pub cooler_heat_j: f64,
    pub condensed_water_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Compressed {
    pub stages: Vec<Stage>,
    pub gas: GasCharge,
    /// Water drained from the coolers (liquid, at the cooling temperature).
    pub drain_water_mol: f64,
    /// Work done on the gas, J.
    pub indicated_j: f64,
    /// Work at the shaft (mechanical losses), J.
    pub shaft_j: f64,
    /// Heat taken by the coolers, J.
    pub cooler_heat_j: f64,
    /// Reversible isothermal work for the delivered gas from the inlet
    /// pressure at the cooling temperature, J.
    pub isothermal_j: f64,
}

impl Compressed {
    /// Isothermal work over shaft work.
    pub fn isothermal_efficiency(&self) -> f64 {
        if self.shaft_j > 0.0 {
            self.isothermal_j / self.shaft_j
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drive {
    Electric,
    Steam,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct DriveEnergy {
    /// Electricity taken by the motor, J (0 for the steam drive).
    pub electric_j: f64,
    /// Boiler steam of the engine, kg (0 for the motor).
    pub steam_kg: f64,
}

/// What a drive takes to do the compressor's work.
pub fn drive_energy(indicated_j: f64, drive: Drive) -> Result<DriveEnergy, HpError> {
    if !(indicated_j.is_finite() && indicated_j >= 0.0) {
        return Err(refused(Refusal::Input));
    }
    let c = &params()?.compression;
    Ok(match drive {
        Drive::Electric => DriveEnergy {
            electric_j: indicated_j / c.mechanical_efficiency / c.motor_efficiency,
            steam_kg: 0.0,
        },
        Drive::Steam => {
            let e = steam_engine()?;
            DriveEnergy {
                electric_j: 0.0,
                steam_kg: indicated_j / e.gas_per_steam_work * e.steam_kg_per_indicated_j,
            }
        }
    })
}

/// One adiabatic stage from (`t`, `inlet`) to `outlet`: the delivery
/// temperature and the work on the gas.
pub(crate) fn adiabatic_stage(
    gas: &Gases,
    t: f64,
    inlet: f64,
    outlet: f64,
) -> Result<(f64, f64), HpError> {
    let c = &params()?.compression;
    let s1 = eos::entropy(gas, t, inlet)?;
    let hot = |e: HpError| match e {
        HpError::Refused(Refusal::TemperatureRange) => refused(Refusal::DischargeTooHot),
        other => other,
    };
    let isentropic =
        eos::solve_temperature(s1, t, MAXIMUM_K, |x| eos::entropy(gas, x, outlet)).map_err(hot)?;
    let h1 = eos::enthalpy(gas, t, inlet)?;
    let h_isentropic = eos::enthalpy(gas, isentropic, outlet)?;
    let h2 = h1 + (h_isentropic - h1) / c.isentropic_efficiency;
    let top = (isentropic + (isentropic - t).max(0.0) + 50.0).min(MAXIMUM_K);
    let delivery = eos::solve_temperature(h2, (isentropic - 5.0).max(200.0), top, |x| {
        eos::enthalpy(gas, x, outlet)
    })
    .map_err(hot)?;
    Ok((delivery, h2 - h1))
}

/// Compresses the gas.
pub fn compress(feed: &GasCharge, s: &CompressionSettings) -> Result<Compressed, HpError> {
    let c = &params()?.compression;
    if !(1..=c.maximum_stages).contains(&s.stages) {
        return Err(refused(Refusal::StagesRange));
    }
    if !(s.outlet_pa.is_finite()
        && s.outlet_pa > feed.pressure_pa * (1.0 + 1e-9)
        && s.outlet_pa <= c.maximum_outlet_pa * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::PressureRange));
    }
    if !(c.minimum_cooling_k..=c.maximum_cooling_k).contains(&s.cooling_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !positive(feed.amounts.total()) {
        return Err(refused(Refusal::NoGas));
    }
    check_explosive(&feed.amounts)?;
    let thermo = thermo()?;
    let ratio = (s.outlet_pa / feed.pressure_pa).powf(1.0 / f64::from(s.stages));
    let mut gas = feed.amounts;
    let mut t = feed.temperature_k;
    let mut inlet = feed.pressure_pa;
    let mut stages = Vec::new();
    let mut drained = 0.0;
    let mut work = 0.0;
    let mut cooled = 0.0;
    for i in 0..s.stages {
        let outlet = if i + 1 == s.stages {
            s.outlet_pa
        } else {
            inlet * ratio
        };
        let (delivery, indicated) = adiabatic_stage(&gas, t, inlet, outlet)?;
        if delivery > c.maximum_discharge_k {
            return Err(refused(Refusal::DischargeTooHot));
        }
        let h_delivery = eos::enthalpy(&gas, delivery, outlet)?;
        let mut next = gas;
        let held = saturated_water_mol(next.total() - next.water, s.cooling_k, outlet)?;
        let condensed = (next.water - held).max(0.0);
        next.water -= condensed;
        if next.ammonia > 0.0 {
            let (low, high) = temperature_range()?;
            if (low..=high).contains(&s.cooling_k)
                && let Some(y) = saturated_ammonia_fraction(&next, s.cooling_k, outlet)?
                && next.fraction(Gas::Ammonia) > y
            {
                return Err(refused(Refusal::AmmoniaCondenses));
            }
        }
        let q = h_delivery
            - eos::enthalpy(&next, s.cooling_k, outlet)?
            - condensed * thermo.liquid_water_enthalpy(s.cooling_k)?;
        stages.push(Stage {
            inlet_pa: inlet,
            outlet_pa: outlet,
            discharge_k: delivery,
            indicated_j: indicated,
            cooler_heat_j: q,
            condensed_water_mol: condensed,
        });
        drained += condensed;
        work += indicated;
        cooled += q;
        gas = next;
        t = s.cooling_k;
        inlet = outlet;
    }
    // Energy: what goes in leaves with the gas, the drain and the coolers.
    let h_in = eos::enthalpy(&feed.amounts, feed.temperature_k, feed.pressure_pa)?;
    let h_out = eos::enthalpy(&gas, s.cooling_k, s.outlet_pa)?
        + drained * thermo.liquid_water_enthalpy(s.cooling_k)?;
    let residual = h_in + work - h_out - cooled;
    let scale = work.abs().max(cooled.abs()).max(1.0);
    if !within(residual, 1e-8 * scale + 1e-12 * h_in.abs()) {
        return Err(HpError::Balance(format!(
            "compression energy residual {residual} J"
        )));
    }
    let elements = ElementTable::builtin().map_err(data_error)?;
    let mut after = gas.element_mol(&elements)?;
    add_elements(
        &mut after,
        &Gases::of(&[(Gas::Water, drained)]).element_mol(&elements)?,
    );
    check_elements(
        &feed.amounts.element_mol(&elements)?,
        &after,
        1e-10,
        "compression",
    )?;
    let isothermal = eos::enthalpy(&gas, s.cooling_k, s.outlet_pa)?
        - eos::enthalpy(&gas, s.cooling_k, feed.pressure_pa)?
        - s.cooling_k
            * (eos::entropy(&gas, s.cooling_k, s.outlet_pa)?
                - eos::entropy(&gas, s.cooling_k, feed.pressure_pa)?);
    Ok(Compressed {
        stages,
        gas: GasCharge::new(gas, s.outlet_pa, s.cooling_k)?,
        drain_water_mol: drained,
        indicated_j: work,
        shaft_j: work / c.mechanical_efficiency,
        cooler_heat_j: cooled,
        isothermal_j: isothermal,
    })
}
