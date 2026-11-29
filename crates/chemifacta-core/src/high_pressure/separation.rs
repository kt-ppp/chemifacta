//! Ammonia condensed out of the gas by cooling under pressure. The ammonia
//! left in the gas satisfies the vapour-liquid equality with the
//! Peng-Robinson fugacity of the gas and the saturated liquid's fugacity
//! raised by its pressure (Poynting),
//!   y phi(y) P = p_sat phi_sat exp(V (P - p_sat) / R T),
//! with NBS Circular 142 vapour pressure, latent heat and liquid volume.
//! Hydrogen, nitrogen and argon do not dissolve; water goes wholly into the
//! liquid ammonia [simplification].

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, ledger::Ledger};

use super::{
    GAS_CONSTANT, Gas, GasCharge, Gases, HpError, Refusal, data_error, eos, molar_mass_kg,
    params::params, refused, thermo::property, thermo::thermo,
};

const PSI_PA: f64 = 6_894.757_293_168;
/// The Btu of NBS Circular 142, J.
const C142_BTU_J: f64 = 1_054.1;
const POUND_KG: f64 = 0.453_592_37;
const CUBIC_FOOT_M3: f64 = 0.028_316_846_592;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Saturation {
    pub pressure_pa: f64,
    pub latent_j_per_mol: f64,
    pub liquid_volume_m3_per_mol: f64,
}

#[derive(Debug, Clone, Copy)]
struct Row {
    t: f64,
    pressure: f64,
    latent: f64,
    volume: f64,
}

fn rows() -> Result<&'static Vec<Row>, HpError> {
    static R: OnceLock<Result<Vec<Row>, HpError>> = OnceLock::new();
    R.get_or_init(|| {
        let ledger = Ledger::builtin().map_err(data_error)?;
        let elements = ElementTable::builtin().map_err(data_error)?;
        let molar = molar_mass_kg("NH3", &elements)?;
        let v = property(&ledger, "nbs142.ammonia.saturation")?;
        if v.is_empty() || !v.len().is_multiple_of(4) {
            return Err(data_error("NH3 saturation rows"));
        }
        Ok(v.as_chunks::<4>()
            .0
            .iter()
            .map(|r| Row {
                t: (r[0] - 32.0) / 1.8 + 273.15,
                pressure: r[1] * PSI_PA,
                latent: r[2] * C142_BTU_J / POUND_KG * molar,
                volume: r[3] * CUBIC_FOOT_M3 / POUND_KG * molar,
            })
            .collect())
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Temperature range of the saturation table, K.
pub fn temperature_range() -> Result<(f64, f64), HpError> {
    let r = rows()?;
    Ok((r[0].t, r[r.len() - 1].t))
}

/// Saturated ammonia at `t`, K (-60 to 125 degrees F): ln p linear in 1/T,
/// latent heat and liquid volume linear in T between the 5 F rows.
pub fn saturation(t: f64) -> Result<Saturation, HpError> {
    let rows = rows()?;
    if !(t.is_finite() && t >= rows[0].t - 1e-9 && t <= rows[rows.len() - 1].t + 1e-9) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let i = rows
        .windows(2)
        .position(|w| t <= w[1].t)
        .unwrap_or(rows.len() - 2);
    let (a, b) = (rows[i], rows[i + 1]);
    let u = (1.0 / t - 1.0 / a.t) / (1.0 / b.t - 1.0 / a.t);
    let w = (t - a.t) / (b.t - a.t);
    Ok(Saturation {
        pressure_pa: (a.pressure.ln() + u * (b.pressure.ln() - a.pressure.ln())).exp(),
        latent_j_per_mol: a.latent + w * (b.latent - a.latent),
        liquid_volume_m3_per_mol: a.volume + w * (b.volume - a.volume),
    })
}

/// Liquid ammonia including its heat of formation, J/mol: the saturated
/// vapour's enthalpy less the latent heat (pressure on the liquid ignored).
pub fn liquid_ammonia_enthalpy(t: f64) -> Result<f64, HpError> {
    let s = saturation(t)?;
    let pure = Gases::of(&[(Gas::Ammonia, 1.0)]);
    let vapour = eos::enthalpy(&pure, t, s.pressure_pa)?;
    Ok(vapour - s.latent_j_per_mol)
}

/// Mole fraction of ammonia in a gas standing over liquid ammonia at `t`
/// and `pressure`, the rest of the gas being `others` (ammonia and water
/// ignored). `None` when the gas cannot be saturated (it stays all gas).
pub fn saturated_ammonia_fraction(
    others: &Gases,
    t: f64,
    pressure: f64,
) -> Result<Option<f64>, HpError> {
    let s = saturation(t)?;
    let mut rest = *others;
    rest.ammonia = 0.0;
    rest.water = 0.0;
    let n = rest.total();
    let pure = Gases::of(&[(Gas::Ammonia, 1.0)]);
    let phi_sat = eos::state(&pure, t, s.pressure_pa)?.phi(Gas::Ammonia);
    let liquid_fugacity = s.pressure_pa
        * phi_sat
        * (s.liquid_volume_m3_per_mol * (pressure - s.pressure_pa) / (GAS_CONSTANT * t)).exp();
    if n <= 0.0 {
        return Ok((pressure > s.pressure_pa).then_some(0.0));
    }
    let mut y = (s.pressure_pa / pressure).min(0.5);
    for _ in 0..200 {
        let mut gas = rest.scaled((1.0 - y) / n);
        gas.ammonia = y;
        let phi = eos::state(&gas, t, pressure)?.phi(Gas::Ammonia);
        let next = liquid_fugacity / (phi * pressure);
        if next >= 1.0 - 1e-9 {
            return Ok(None);
        }
        if (next - y).abs() < 1e-13 {
            return Ok(Some(next));
        }
        y = 0.5 * (y + next);
    }
    Err(refused(Refusal::NotConverged))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Condensed {
    /// The gas leaving the cold separator, at its temperature and the same
    /// pressure.
    pub vapour: GasCharge,
    pub liquid_ammonia_mol: f64,
    pub liquid_water_mol: f64,
    /// Heat taken out, J (positive).
    pub heat_removed_j: f64,
    /// Work of the refrigerating machine for the part of that heat taken
    /// out below the cooling water's temperature, J.
    pub refrigeration_work_j: f64,
}

fn split_cold(gas: &Gases, t: f64, pressure: f64) -> Result<(Gases, f64, f64), HpError> {
    let mut vapour = *gas;
    let mut liquid_nh3 = 0.0;
    let mut liquid_water = 0.0;
    if gas.ammonia > 0.0
        && let Some(y) = saturated_ammonia_fraction(gas, t, pressure)?
    {
        let others = gas.total() - gas.ammonia - gas.water;
        let stays = y / (1.0 - y) * others;
        if stays < gas.ammonia {
            vapour.ammonia = stays;
            liquid_nh3 = gas.ammonia - stays;
        }
    }
    if liquid_nh3 > 0.0 {
        liquid_water = gas.water;
        vapour.water = 0.0;
    } else if gas.water > 0.0 {
        let stays =
            super::purification::saturated_water_mol(vapour.total() - gas.water, t, pressure)?;
        if stays < gas.water {
            vapour.water = stays;
            liquid_water = gas.water - stays;
        }
    }
    Ok((vapour, liquid_nh3, liquid_water))
}

fn duty(h_in: f64, gas: &Gases, t: f64, pressure: f64) -> Result<(Gases, f64, f64, f64), HpError> {
    let (vapour, nh3, water) = split_cold(gas, t, pressure)?;
    let mut h = eos::enthalpy(&vapour, t, pressure)?;
    if nh3 > 0.0 {
        h += nh3 * liquid_ammonia_enthalpy(t)?;
    }
    if water > 0.0 {
        h += water * thermo()?.liquid_water_enthalpy(t)?;
    }
    Ok((vapour, nh3, water, h_in - h))
}

/// Cools the gas to `cold_k` at its pressure and draws off the liquid.
/// Heat down to `cooling_water_k` goes to cooling water; below it a
/// refrigerating machine works.
pub fn condense(feed: &GasCharge, cold_k: f64, cooling_water_k: f64) -> Result<Condensed, HpError> {
    if cold_k > feed.temperature_k + 1e-9 {
        return Err(refused(Refusal::TemperatureRange));
    }
    let h_in = eos::enthalpy(&feed.amounts, feed.temperature_k, feed.pressure_pa)?;
    condense_stream(
        &feed.amounts,
        h_in,
        feed.temperature_k,
        feed.pressure_pa,
        cold_k,
        cooling_water_k,
    )
}

/// [`condense`] for gas entering with enthalpy `h_in`, J (streams mixed on
/// the way in), the hottest of them at `hot_k`.
pub(crate) fn condense_stream(
    amounts: &Gases,
    h_in: f64,
    hot_k: f64,
    p: f64,
    cold_k: f64,
    cooling_water_k: f64,
) -> Result<Condensed, HpError> {
    let (low, high) = temperature_range()?;
    if !(cold_k.is_finite() && cold_k >= low && cold_k <= high) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !(cooling_water_k.is_finite() && cooling_water_k >= low && cooling_water_k <= high) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let (vapour, nh3, water, heat) = duty(h_in, amounts, cold_k, p)?;
    let mut work = 0.0;
    if cold_k < cooling_water_k {
        let by_water = if hot_k > cooling_water_k {
            duty(h_in, amounts, cooling_water_k, p)?.3
        } else {
            0.0
        };
        let below = (heat - by_water).max(0.0);
        let eta = params()?.separation.refrigeration_carnot_fraction;
        work = below * (cooling_water_k - cold_k) / cold_k / eta;
    }
    let elements = ElementTable::builtin().map_err(data_error)?;
    let mut out = vapour.element_mol(&elements)?;
    super::add_elements(
        &mut out,
        &Gases::of(&[(Gas::Ammonia, nh3), (Gas::Water, water)]).element_mol(&elements)?,
    );
    super::check_elements(
        &amounts.element_mol(&elements)?,
        &out,
        1e-10,
        "condensation",
    )?;
    Ok(Condensed {
        vapour: GasCharge::new(vapour, p, cold_k)?,
        liquid_ammonia_mol: nh3,
        liquid_water_mol: water,
        heat_removed_j: heat,
        refrigeration_work_j: work,
    })
}
