//! The synthesis loop at steady state: recycle and make-up gas through the
//! converter, ammonia condensed out, some gas lost by leaks and some purged
//! to hold the inert gases down, and the rest pushed round again by the
//! recycle compressor. All amounts are per hour. The make-up arrives
//! compressed to the loop pressure and cooled; it joins either before the
//! separator (its water is taken up by the liquid ammonia) or before the
//! converter.
//!
//! The recycle is solved by Wegstein-accelerated substitution. Without
//! purge or leak, inert gases would pile up without end: refused.

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    Gas, GasCharge, Gases, HpError, Refusal, STP_MOLAR_VOLUME_M3, add_elements, check_elements,
    compression::adiabatic_stage,
    data_error, eos,
    params::params,
    positive, refused,
    separation::condense_stream,
    synthesis::{CatalystKind, ConverterSettings, check_carbon_monoxide, convert},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MakeupPoint {
    BeforeSeparator,
    BeforeConverter,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoopSettings {
    pub pressure_pa: f64,
    pub bed_k: f64,
    pub catalyst: CatalystKind,
    pub catalyst_volume_m3: f64,
    pub condenser_k: f64,
    pub cooling_water_k: f64,
    /// Share of the loop gas (after the separator and the leaks) blown off.
    pub purge_fraction: f64,
    /// Gas lost by leaks, mol per mol of make-up.
    pub leak_per_makeup: f64,
    /// Pressure lost round the loop, made up by the recycle compressor.
    pub pressure_drop_pa: f64,
    pub makeup: MakeupPoint,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoopState {
    /// All per hour: mol, J.
    pub converter_feed: Gases,
    pub converter_outlet: Gases,
    pub recycle: Gases,
    pub purge: Gases,
    pub leak: Gases,
    pub liquid_ammonia_mol: f64,
    pub liquid_water_mol: f64,
    pub space_velocity_per_h: f64,
    pub converter_heat_removed_j: f64,
    pub condenser_heat_j: f64,
    pub refrigeration_work_j: f64,
    /// Heat the loop's exchangers give the gas on its way back to the bed
    /// temperature (warming the cold recycle to the cooling water, and the
    /// converter feed up to the bed).
    pub feed_heating_j: f64,
    /// Work of the recycle compressor on the gas, and at its shaft.
    pub recycle_indicated_j: f64,
    pub recycle_shaft_j: f64,
    pub poison_activity: f64,
    pub equilibrium_ammonia_fraction: f64,
    pub iterations: u32,
}

impl LoopState {
    /// Ammonia leaving the converter, mole fraction.
    pub fn outlet_ammonia_fraction(&self) -> f64 {
        self.converter_outlet.fraction(Gas::Ammonia)
    }

    /// Argon and (HP1f) methane at the converter inlet, mole fraction.
    pub fn inert_fraction(&self) -> f64 {
        self.converter_feed.fraction(Gas::Argon) + self.converter_feed.fraction(Gas::Methane)
    }
}

struct Pass {
    next: Gases,
    state: LoopState,
}

fn pass(makeup: &Gases, makeup_k: f64, recycle: &Gases, s: &LoopSettings) -> Result<Pass, HpError> {
    let p = s.pressure_pa;
    let feed = match s.makeup {
        MakeupPoint::BeforeConverter => recycle.plus(makeup),
        MakeupPoint::BeforeSeparator => *recycle,
    };
    if !positive(feed.total()) {
        return Err(refused(Refusal::NoGas));
    }
    let velocity = feed.total() * STP_MOLAR_VOLUME_M3 / s.catalyst_volume_m3;
    let converted = convert(
        &feed,
        p,
        &ConverterSettings {
            bed_k: s.bed_k,
            catalyst: s.catalyst,
            space_velocity_per_h: velocity,
        },
    )?;
    let mut to_separator = converted.outlet;
    let mut h = eos::enthalpy(&converted.outlet, s.bed_k, p)?;
    if s.makeup == MakeupPoint::BeforeSeparator {
        to_separator = to_separator.plus(makeup);
        h += eos::enthalpy(makeup, makeup_k, p)?;
    }
    let cold = condense_stream(
        &to_separator,
        h,
        s.bed_k,
        p,
        s.condenser_k,
        s.cooling_water_k,
    )?;
    let vapour = cold.vapour.amounts;
    let leak_total = (s.leak_per_makeup * makeup.total()).min(0.5 * vapour.total());
    let leak = vapour.scaled(leak_total / vapour.total());
    let kept = vapour.minus(&leak);
    let purge = kept.scaled(s.purge_fraction);
    let next = kept.minus(&purge);
    // Recycle compressor: suction at the cooling water temperature
    // [simplification].
    let suction = p - s.pressure_drop_pa;
    let (discharge, work) = adiabatic_stage(&next, s.cooling_water_k, suction, p)?;
    let warming =
        eos::enthalpy(&next, s.cooling_water_k, suction)? - eos::enthalpy(&next, s.condenser_k, p)?;
    let mut entering = eos::enthalpy(&next, discharge, p)?;
    if s.makeup == MakeupPoint::BeforeConverter {
        entering += eos::enthalpy(makeup, makeup_k, p)?;
    }
    let feed_heating = warming + eos::enthalpy(&feed, s.bed_k, p)? - entering;
    Ok(Pass {
        next,
        state: LoopState {
            converter_feed: feed,
            converter_outlet: converted.outlet,
            recycle: next,
            purge,
            leak,
            liquid_ammonia_mol: cold.liquid_ammonia_mol,
            liquid_water_mol: cold.liquid_water_mol,
            space_velocity_per_h: velocity,
            converter_heat_removed_j: converted.heat_removed_j,
            condenser_heat_j: cold.heat_removed_j,
            refrigeration_work_j: cold.refrigeration_work_j,
            feed_heating_j: feed_heating,
            recycle_indicated_j: work,
            recycle_shaft_j: work / params()?.compression.mechanical_efficiency,
            poison_activity: converted.poison_activity,
            equilibrium_ammonia_fraction: converted.equilibrium_ammonia_fraction,
            iterations: 0,
        },
    })
}

/// Steady state for `makeup`, mol per hour, delivered at the loop pressure
/// and `makeup_k`.
pub fn solve(makeup: &GasCharge, s: &LoopSettings) -> Result<LoopState, HpError> {
    let p = &params()?.recycle;
    let m = makeup.amounts;
    if !positive(m.total()) {
        return Err(refused(Refusal::NoGas));
    }
    // HP1f: the limit holds for the gas coming into the loop, before the
    // recycle dilutes it.
    check_carbon_monoxide(&m)?;
    if (makeup.pressure_pa - s.pressure_pa).abs() > 1e-6 * s.pressure_pa {
        return Err(refused(Refusal::PressureRange));
    }
    let finite_share = |x: f64| (0.0..=0.9).contains(&x);
    if !(s.catalyst_volume_m3.is_finite()
        && s.catalyst_volume_m3 > 0.0
        && finite_share(s.purge_fraction)
        && s.leak_per_makeup.is_finite()
        && (0.0..=1.0).contains(&s.leak_per_makeup)
        && s.pressure_drop_pa.is_finite()
        && s.pressure_drop_pa > 0.0
        && s.pressure_drop_pa < 0.5 * s.pressure_pa)
    {
        return Err(refused(Refusal::Input));
    }
    if s.purge_fraction <= 0.0
        && s.leak_per_makeup <= 0.0
        && m.argon + m.methane + m.carbon_monoxide > 0.0
    {
        return Err(refused(Refusal::InertsAccumulate));
    }
    let tolerance = p.tolerance * m.total();
    let mut x = m.scaled(3.0);
    x.water = 0.0;
    x.oxygen = 0.0;
    let mut previous: Option<(Gases, Gases)> = None;
    for iteration in 1..=p.maximum_iterations {
        let result = pass(&m, makeup.temperature_k, &x, s)?;
        let g = result.next;
        let gap = Gas::ALL
            .iter()
            .map(|k| (g.get(*k) - x.get(*k)).abs())
            .fold(0.0, f64::max);
        if gap <= tolerance {
            let mut state = result.state;
            state.iterations = iteration;
            balance(&m, &state)?;
            return Ok(state);
        }
        let mut next = g;
        if iteration > 3
            && let Some((x0, g0)) = previous
        {
            for k in Gas::ALL {
                let dx = x.get(k) - x0.get(k);
                if dx.abs() > 1e-14 * m.total() {
                    let slope = (g.get(k) - g0.get(k)) / dx;
                    if slope < 1.0 {
                        let q = (slope / (slope - 1.0)).clamp(-30.0, 0.0);
                        *next.get_mut(k) = (q * x.get(k) + (1.0 - q) * g.get(k)).max(0.0);
                    }
                }
            }
        }
        previous = Some((x, g));
        x = next;
    }
    Err(refused(Refusal::NotConverged))
}

/// Make-up against what leaves the loop (the recycle's change is within the
/// tolerance).
fn balance(makeup: &Gases, s: &LoopState) -> Result<(), HpError> {
    let elements = ElementTable::builtin().map_err(data_error)?;
    let mut out = s.purge.plus(&s.leak).element_mol(&elements)?;
    add_elements(
        &mut out,
        &Gases::of(&[
            (Gas::Ammonia, s.liquid_ammonia_mol),
            (Gas::Water, s.liquid_water_mol),
        ])
        .element_mol(&elements)?,
    );
    check_elements(
        &makeup.element_mol(&elements)?,
        &out,
        1e-6,
        "synthesis loop",
    )
}
