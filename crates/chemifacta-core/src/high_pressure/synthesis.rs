//! N2 + 3 H2 <=> 2 NH3 over iron.
//!
//! Equilibrium: the ideal-gas constant from the B2131 gases and the
//! Peng-Robinson fugacities of the mixture. Compared with the measured K_p
//! of ICT vol. VII p.239, never fitted to it.
//!
//! Rate: the Temkin-Pyzhev form in activities, which stops at equilibrium
//! and runs backwards above it. Two constants are calibrated to two points
//! of the 1922 U.S. Ordnance figure (`data/hp/hp1b.toml`). Water (and
//! oxygen, which becomes water on the catalyst) poisons reversibly. HP1f:
//! carbon monoxide becomes methane and water on the catalyst, and poisons as
//! that water; above the limit of `data/hp/hp1f.toml` it is refused. Carbon
//! dioxide is refused. The bed is held at one temperature.

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    GAS_CONSTANT, Gas, Gases, HpError, Refusal, STANDARD_PA, STP_MOLAR_VOLUME_M3, check_elements,
    coal_gas, data_error, eos, params::params, positive, purification::oxygen_to_water, refused,
    thermo::thermo,
};

/// Step of the rate integral in the stretched variable (converged to about
/// 1e-6 of the outlet).
const STRETCH_STEP: f64 = 0.2;
/// Beyond this the outlet is the equilibrium to double precision.
const STRETCH_END: f64 = 25.0;

/// ln K of N2 + 3 H2 = 2 NH3, standard state 1 bar.
pub fn ln_equilibrium_constant(t: f64) -> Result<f64, HpError> {
    let thermo = thermo()?;
    let g = |gas: Gas| -> Result<f64, HpError> {
        let p = thermo.ideal(gas, t)?;
        Ok(p.h - t * p.s)
    };
    let delta = 2.0 * g(Gas::Ammonia)? - g(Gas::Nitrogen)? - 3.0 * g(Gas::Hydrogen)?;
    Ok(-delta / (GAS_CONSTANT * t))
}

/// Enthalpy of N2 + 3 H2 = 2 NH3 at 1 bar ideal gas, J per mol N2.
pub fn reaction_enthalpy(t: f64) -> Result<f64, HpError> {
    let thermo = thermo()?;
    Ok(2.0 * thermo.ideal(Gas::Ammonia, t)?.h
        - thermo.ideal(Gas::Nitrogen, t)?.h
        - 3.0 * thermo.ideal(Gas::Hydrogen, t)?.h)
}

/// The gas after `extent` mol of N2 has reacted.
fn after(gas: &Gases, extent: f64) -> Gases {
    let mut out = *gas;
    out.nitrogen = (gas.nitrogen - extent).max(0.0);
    out.hydrogen = (gas.hydrogen - 3.0 * extent).max(0.0);
    out.ammonia = (gas.ammonia + 2.0 * extent).max(0.0);
    out
}

/// Activities (fugacity over 1 bar) of N2, H2 and NH3.
fn activities(gas: &Gases, t: f64, pressure: f64) -> Result<[f64; 3], HpError> {
    let total = gas.total();
    let state = eos::state(gas, t, pressure)?;
    Ok([Gas::Nitrogen, Gas::Hydrogen, Gas::Ammonia]
        .map(|g| state.phi(g) * gas.get(g) / total * pressure / STANDARD_PA))
}

fn check_synthesis_gas(gas: &Gases) -> Result<(), HpError> {
    gas.validate()?;
    if !positive(gas.total()) {
        return Err(refused(Refusal::NoGas));
    }
    if gas.fraction(Gas::CarbonDioxide) > params()?.equilibrium.maximum_carbon_dioxide_fraction {
        return Err(refused(Refusal::CarbonDioxide));
    }
    check_carbon_monoxide(gas)
}

/// HP1f: refuses carbon monoxide above what the catalyst takes.
pub(crate) fn check_carbon_monoxide(gas: &Gases) -> Result<(), HpError> {
    if gas.carbon_monoxide > 0.0
        && gas.fraction(Gas::CarbonMonoxide)
            > coal_gas::params()?
                .synthesis
                .maximum_carbon_monoxide_fraction
                * (1.0 + 1e-9)
    {
        return Err(refused(Refusal::CarbonMonoxide));
    }
    Ok(())
}

/// HP1f: CO + 3 H2 -> CH4 + H2O on the catalyst, before the synthesis
/// [simplification: complete].
fn monoxide_to_methane(gas: &Gases) -> Result<(Gases, f64), HpError> {
    let co = gas.carbon_monoxide;
    if co == 0.0 {
        return Ok((*gas, 0.0));
    }
    if gas.hydrogen < 3.0 * co {
        return Err(refused(Refusal::CompositionRange));
    }
    let mut out = *gas;
    out.carbon_monoxide = 0.0;
    out.hydrogen -= 3.0 * co;
    out.methane += co;
    out.water += co;
    Ok((out, co))
}

fn check_state(t: f64, pressure: f64) -> Result<(), HpError> {
    let e = &params()?.equilibrium;
    if !(e.minimum_temperature_k..=e.maximum_temperature_k).contains(&t) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !(pressure.is_finite() && pressure > 0.0 && pressure <= e.maximum_pressure_pa * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::PressureRange));
    }
    Ok(())
}

/// Extent (mol N2 reacted; negative: ammonia decomposes) to equilibrium.
/// Oxygen, if any, is taken as inert here (the converter burns it first).
pub fn equilibrium_extent(gas: &Gases, t: f64, pressure: f64) -> Result<f64, HpError> {
    check_synthesis_gas(gas)?;
    check_state(t, pressure)?;
    let low = -gas.ammonia / 2.0;
    let high = gas.nitrogen.min(gas.hydrogen / 3.0);
    if !positive(high - low) {
        return Ok(0.0);
    }
    let ln_k = ln_equilibrium_constant(t)?;
    // f rises with the extent from -inf at `low` to +inf at `high`.
    let f = |x: f64| -> Result<f64, HpError> {
        let [n2, h2, nh3] = activities(&after(gas, x), t, pressure)?;
        Ok(2.0 * nh3.ln() - n2.ln() - 3.0 * h2.ln() - ln_k)
    };
    let (mut a, mut b) = (low, high);
    let tolerance = 1e-15 * (high - low);
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if m <= a || m >= b || b - a <= tolerance {
            break;
        }
        if f(m)? > 0.0 {
            b = m;
        } else {
            a = m;
        }
    }
    Ok(0.5 * (a + b))
}

/// The equilibrium mixture reached from `gas` at `t` and `pressure`.
pub fn equilibrium(gas: &Gases, t: f64, pressure: f64) -> Result<Gases, HpError> {
    Ok(after(gas, equilibrium_extent(gas, t, pressure)?))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalystKind {
    /// Fused iron oxide with potash and alumina, reduced.
    FusedIron,
    /// Reduced iron without promoters.
    ReducedIron,
}

impl CatalystKind {
    pub fn activity(self) -> Result<f64, HpError> {
        Ok(match self {
            Self::FusedIron => 1.0,
            Self::ReducedIron => params()?.catalyst.unpromoted_activity,
        })
    }
}

/// Activity left with `water_fraction` of water in the gas at `t`.
pub fn poison_activity(water_fraction: f64, t: f64) -> Result<f64, HpError> {
    let p = &params()?.poison;
    let k = p.k0 * (p.adsorption_enthalpy_j_per_mol / (GAS_CONSTANT * t)).exp();
    Ok(1.0 / (1.0 + k * water_fraction.max(0.0)))
}

/// Temkin-Pyzhev driving term (without the rate constant).
fn driving_term(a: [f64; 3], k: f64, alpha: f64) -> f64 {
    let [n2, h2, nh3] = a;
    if nh3 <= 0.0 {
        return if h2 > 0.0 && n2 > 0.0 {
            f64::INFINITY
        } else {
            0.0
        };
    }
    let q = h2 * h2 * h2 / (nh3 * nh3);
    if q <= 0.0 {
        return f64::NEG_INFINITY;
    }
    k * n2 * q.powf(alpha) - q.powf(alpha - 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConverterSettings {
    pub bed_k: f64,
    pub catalyst: CatalystKind,
    /// Inlet gas volume at 0 C and 1 atm per catalyst volume per hour.
    pub space_velocity_per_h: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Converted {
    pub outlet: Gases,
    /// Mol N2 turned into ammonia (negative: ammonia decomposed).
    pub extent_mol: f64,
    pub equilibrium_extent_mol: f64,
    /// Water made from the inlet's oxygen on the catalyst, mol.
    pub water_from_oxygen_mol: f64,
    /// HP1f: methane made from the inlet's carbon monoxide, mol.
    #[serde(default, skip_serializing_if = "super::is_zero")]
    pub methane_from_monoxide_mol: f64,
    pub poison_activity: f64,
    pub catalyst_activity: f64,
    /// Ammonia mole fraction the bed could reach at equilibrium.
    pub equilibrium_ammonia_fraction: f64,
    /// Heat taken out of the bed to keep it at its temperature, J, for gas
    /// entering at bed temperature.
    pub heat_removed_j: f64,
    /// The rate law was used between 20 and 300 atm (the pressures of its
    /// calibration and checks); outside it is an extrapolation.
    pub pressure_extrapolated: bool,
}

/// Outlet of an isothermal bed for `feed` (mol, entering at `pressure`).
pub fn convert(feed: &Gases, pressure: f64, s: &ConverterSettings) -> Result<Converted, HpError> {
    let p = params()?;
    let k = &p.kinetics;
    check_synthesis_gas(feed)?;
    if !(k.minimum_temperature_k..=k.maximum_temperature_k).contains(&s.bed_k) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !(pressure >= k.minimum_pressure_pa * (1.0 - 1e-9)
        && pressure <= k.maximum_pressure_pa * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::PressureRange));
    }
    if !(k.minimum_space_velocity_per_h..=k.maximum_space_velocity_per_h)
        .contains(&s.space_velocity_per_h)
    {
        return Err(refused(Refusal::SpaceVelocityRange));
    }
    let moles = feed.total();
    let (burnt, water_from_oxygen) = oxygen_to_water(feed)?;
    let (burnt, methane_from_monoxide) = monoxide_to_methane(&burnt)?;
    // Per mole of inlet gas.
    let start = burnt.scaled(1.0 / moles);
    let t = s.bed_k;
    let poison = poison_activity(start.fraction(Gas::Water), t)?;
    let catalyst = s.catalyst.activity()?;
    let rate_constant = poison
        * catalyst
        * k.pre_exponential_mol_per_m3_s
        * (-k.activation_energy_j_per_mol / (GAS_CONSTANT * t)).exp();
    // Catalyst volume x time per mole of inlet gas, m^3 s / mol.
    let contact = STP_MOLAR_VOLUME_M3 * 3600.0 / s.space_velocity_per_h;
    let last = equilibrium_extent(&start, t, pressure)?;
    let equilibrium_k = ln_equilibrium_constant(t)?.exp();
    // The contact needed to reach extent x = last (1 - e^-u) is the
    // integral of (last - x) / (rate constant x driving term) over u,
    // which stays finite at equilibrium (and at no ammonia at all).
    let integrand = |u: f64| -> Result<f64, HpError> {
        let x = last * (1.0 - (-u).exp());
        let gas = after(&start, x);
        let r = driving_term(activities(&gas, t, pressure)?, equilibrium_k, k.alpha);
        Ok(if r.is_infinite() {
            0.0
        } else {
            (last - x) / (rate_constant * r)
        })
    };
    let mut extent = 0.0;
    if last.abs() > 1e-14 {
        let mut u = 0.0;
        let mut passed = 0.0;
        let mut g0 = integrand(0.0)?;
        extent = last;
        while u < STRETCH_END {
            let gm = integrand(u + STRETCH_STEP / 2.0)?;
            let g1 = integrand(u + STRETCH_STEP)?;
            let step = STRETCH_STEP * (g0 + 4.0 * gm + g1) / 6.0;
            if !step.is_finite() || step < 0.0 {
                // At equilibrium to rounding.
                break;
            }
            if passed + step >= contact {
                // Inside this step: solve on Simpson's rule of the part.
                let (mut low, mut high) = (0.0, STRETCH_STEP);
                for _ in 0..30 {
                    let w = 0.5 * (low + high);
                    let part = w * (g0 + 4.0 * integrand(u + w / 2.0)? + integrand(u + w)?) / 6.0;
                    if passed + part > contact {
                        high = w;
                    } else {
                        low = w;
                    }
                }
                extent = last * (1.0 - (-(u + 0.5 * (low + high))).exp());
                break;
            }
            passed += step;
            u += STRETCH_STEP;
            g0 = g1;
        }
    }
    let outlet = after(&start, extent).scaled(moles);
    let equilibrium_gas = after(&start, last);
    let heat = eos::enthalpy(feed, t, pressure)? - eos::enthalpy(&outlet, t, pressure)?;
    let elements = ElementTable::builtin().map_err(data_error)?;
    check_elements(
        &feed.element_mol(&elements)?,
        &outlet.element_mol(&elements)?,
        1e-10,
        "converter",
    )?;
    Ok(Converted {
        outlet,
        extent_mol: extent * moles,
        equilibrium_extent_mol: last * moles,
        water_from_oxygen_mol: water_from_oxygen,
        methane_from_monoxide_mol: methane_from_monoxide,
        poison_activity: poison,
        catalyst_activity: catalyst,
        equilibrium_ammonia_fraction: equilibrium_gas.fraction(Gas::Ammonia),
        heat_removed_j: heat,
        pressure_extrapolated: !(20.0 * super::ATM_PA..=300.0 * super::ATM_PA * (1.0 + 1e-9))
            .contains(&pressure),
    })
}
