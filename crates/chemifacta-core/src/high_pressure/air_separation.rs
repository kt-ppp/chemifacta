//! HP1f-2a: air separation (docs/process/HP1f-2.md): air compressed, cooled
//! in counterflow exchangers by the gases going back, expanded through a
//! valve (Linde) or partly in an engine (Claude), and separated in a single
//! or a double column. The equilibrium and the enthalpies are
//! [`super::air_eos`]; the columns [`super::air_column`]; the compressor
//! [`super::compression`].
//!
//! - [`pretreat`]: air from the room, its carbon dioxide taken by caustic
//!   soda (2 NaOH + CO2 -> Na2CO3 + H2O) and its water removed [simplification:
//!   all water], with the refrigeration the cooling takes.
//! - [`liquefy`]: a liquefier (Linde or Claude) making liquid air; the yield
//!   follows from the energy balance with the heat leak and the warm-end
//!   approach.
//! - [`separate`]: a plant making gaseous nitrogen and oxygen. The plant is
//!   kept cold by the compression pressure; the warm-end approach of the
//!   exchangers follows from the cold balance (a larger pressure than needed
//!   shows as a larger approach, wasting cold; less than needed is refused).
//! - [`boil_off`]: the batch still for liquid air (Rayleigh distillation).
//!
//! Heat balances of the columns are not tracked (constant molar overflow);
//! the cold box is closed as a whole [simplification]. Every step conserves
//! the three gases' amounts; energy residuals are checked.

// Fixed-size three-component arrays are indexed by component; `!(a > b)` is
// deliberate (a NaN fails the check).
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use serde::{Deserialize, Serialize};

use crate::ledger::Ledger;

use super::{
    ATM_PA, Gas, GasCharge, Gases, HpError, Refusal,
    air_column::{self, ColumnSpec, Feed},
    air_eos::{
        self, Eos, Mix, Phase, bubble_temperature, dew_temperature, flash_at_enthalpy, fractions,
        model, plus, scaled, temperature_at_vapour_fraction, total,
    },
    air_params::air_params,
    compression::{CompressionSettings, Drive, compress, drive_energy},
    data_error,
    params::params,
    positive,
    purification::dry_air,
    refused,
};

pub const NITROGEN: usize = 0;
pub const OXYGEN: usize = 1;
pub const ARGON: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Machine {
    /// Throttled through a valve (Joule-Thomson).
    Linde,
    /// Part of the air expanded in an engine.
    Claude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Columns {
    Single,
    Double,
}

// --- measured tables (checks and the fit) --------------------------------

/// The oxygen-nitrogen table of ICT vol. III p.352: per isotherm the
/// temperature (K), the liquid's O2 fractions with the total pressure (atm)
/// and the vapour's O2 fraction.
#[derive(Debug, Clone)]
pub struct Isotherm {
    pub t_k: f64,
    pub points: Vec<IsothermPoint>,
}

#[derive(Debug, Clone, Copy)]
pub struct IsothermPoint {
    pub liquid_oxygen: f64,
    pub pressure_atm: Option<f64>,
    pub vapour_oxygen: f64,
}

pub fn oxygen_nitrogen_table() -> Result<Vec<Isotherm>, HpError> {
    let ledger = Ledger::builtin().map_err(data_error)?;
    let get = |id: &str| -> Result<Vec<f64>, HpError> {
        ledger
            .property(id)
            .map(|p| p.values.clone())
            .ok_or_else(|| HpError::Data(format!("missing ledger property {id}")))
    };
    let p = get("airsep.ict3.oxygen_nitrogen.pressure")?;
    let c = get("airsep.ict3.oxygen_nitrogen.vapour")?;
    let xs = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 1.0];
    let mut out = Vec::new();
    for (pr, cr) in p.chunks(12).zip(c.chunks(13)) {
        if pr.len() != 12 || cr.len() != 13 || pr[0] != cr[0] {
            return Err(data_error("oxygen-nitrogen table rows"));
        }
        let points = xs
            .iter()
            .enumerate()
            .map(|(i, x)| IsothermPoint {
                liquid_oxygen: *x,
                pressure_atm: match i {
                    0..=9 => Some(pr[1 + i]),
                    10 => None,
                    _ => Some(pr[11]),
                },
                vapour_oxygen: cr[1 + i] / 100.0,
            })
            .collect();
        out.push(Isotherm {
            t_k: pr[0] + 273.15,
            points,
        });
    }
    Ok(out)
}

/// Mean squared ln-pressure error of the interior points of one isotherm.
fn isotherm_misfit(eos: &Eos, iso: &Isotherm) -> Result<f64, HpError> {
    let mut sum = 0.0;
    let mut n = 0.0;
    for pt in &iso.points {
        let (Some(p), true) = (
            pt.pressure_atm,
            pt.liquid_oxygen > 0.0 && pt.liquid_oxygen < 1.0,
        ) else {
            continue;
        };
        let b = air_eos::bubble_pressure(
            eos,
            &[1.0 - pt.liquid_oxygen, pt.liquid_oxygen, 0.0],
            iso.t_k,
        )?;
        sum += (b.p / ATM_PA / p).ln().powi(2);
        n += 1.0;
    }
    Ok(sum / n)
}

/// The nitrogen-oxygen interaction coefficient that fits the isotherms of
/// `data/hp/hp1f2.toml` (golden-section search on the squared ln-pressure
/// error).
pub fn fit_interaction() -> Result<f64, HpError> {
    let table = oxygen_nitrogen_table()?;
    let chosen: Vec<&Isotherm> = air_params()?
        .equilibrium
        .fit_isotherms_c
        .iter()
        .map(|c| {
            table
                .iter()
                .find(|i| (i.t_k - 273.15 - c).abs() < 1e-6)
                .ok_or_else(|| data_error("fit isotherm"))
        })
        .collect::<Result<_, _>>()?;
    let misfit = |k: f64| -> Result<f64, HpError> {
        let eos = Eos::with_interaction(k)?;
        let mut s = 0.0;
        for iso in &chosen {
            s += isotherm_misfit(&eos, iso)?;
        }
        Ok(s)
    };
    let phi = (5.0_f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = (-0.05, 0.05);
    let (mut c, mut d) = (b - phi * (b - a), a + phi * (b - a));
    let (mut fc, mut fd) = (misfit(c)?, misfit(d)?);
    for _ in 0..60 {
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - phi * (b - a);
            fc = misfit(c)?;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + phi * (b - a);
            fd = misfit(d)?;
        }
    }
    Ok(0.5 * (a + b))
}

// --- air ----------------------------------------------------------------

/// Air from the room, dry and without its carbon dioxide.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Pretreated {
    /// Nitrogen, oxygen and argon, mol.
    pub air: Mix,
    /// Carbon dioxide taken from the air, mol.
    pub carbon_dioxide_mol: f64,
    /// Caustic soda the tower used, mol (sodium carbonate and water come
    /// out: 2 NaOH + CO2 -> Na2CO3 + H2O).
    pub caustic_mol: f64,
}

/// `air_mol` of room air (dry-air composition of the ledger) after the
/// caustic tower.
pub fn pretreat(air_mol: f64) -> Result<Pretreated, HpError> {
    if !positive(air_mol) {
        return Err(refused(Refusal::Input));
    }
    let a = dry_air()?;
    let mut m = [a.get(Gas::Nitrogen), a.get(Gas::Oxygen), a.get(Gas::Argon)];
    let co2 = a.get(Gas::CarbonDioxide);
    let sum: f64 = m.iter().sum::<f64>() + co2;
    for v in m.iter_mut() {
        *v = *v / sum * air_mol;
    }
    let co2 = co2 / sum * air_mol;
    Ok(Pretreated {
        air: m,
        carbon_dioxide_mol: co2,
        caustic_mol: air_params()?.pretreatment.caustic_mol_per_co2 * co2,
    })
}

/// Electricity of the ammonia refrigeration that cools `air` (mol), already
/// compressed to `p`, from `t_k` to the pre-cooling temperature, J.
fn precool_electric_j(air: &Mix, t_k: f64, p: f64) -> Result<f64, HpError> {
    let pt = &air_params()?.pretreatment;
    if t_k <= pt.precool_k {
        return Ok(0.0);
    }
    let eos = model()?;
    let x = fractions(air);
    let dh = eos.enthalpy(&x, t_k, p, Phase::Vapour)?
        - eos.enthalpy(&x, pt.precool_k, p, Phase::Vapour)?;
    Ok(total(air) * dh / pt.refrigeration_cop)
}

/// The temperature the air enters the cold box at.
fn box_inlet_k(ambient_k: f64, precool: bool) -> Result<f64, HpError> {
    Ok(if precool {
        ambient_k.min(air_params()?.pretreatment.precool_k)
    } else {
        ambient_k
    })
}

fn gases_of(m: &Mix) -> Gases {
    Gases::of(&[
        (Gas::Nitrogen, m[0]),
        (Gas::Oxygen, m[1]),
        (Gas::Argon, m[2]),
    ])
}

/// Compresses `air` (mol) from 1 atm and `t_k` to `outlet_pa` in the fewest
/// stages the cylinders allow; the shaft work and the electricity, J.
pub struct Compression {
    pub stages: u32,
    pub shaft_j: f64,
    pub indicated_j: f64,
    pub electric_j: f64,
    pub cooler_heat_j: f64,
}

pub fn compress_air(air: &Mix, t_k: f64, outlet_pa: f64) -> Result<Compression, HpError> {
    let ratio = outlet_pa / ATM_PA;
    let max = params()?.compression.maximum_stages;
    if !(ratio > 1.0) {
        return Err(refused(Refusal::PressureRange));
    }
    let mut stages = ((ratio.ln() / 5.5_f64.ln()).ceil() as u32).max(1);
    let feed = GasCharge::new(gases_of(air), ATM_PA, t_k)?;
    loop {
        if stages > max {
            return Err(refused(Refusal::DischargeTooHot));
        }
        match compress(
            &feed,
            &CompressionSettings {
                outlet_pa,
                stages,
                cooling_k: t_k,
            },
        ) {
            Ok(c) => {
                let drive = drive_energy(c.indicated_j, Drive::Electric)?;
                return Ok(Compression {
                    stages,
                    shaft_j: c.shaft_j,
                    indicated_j: c.indicated_j,
                    electric_j: drive.electric_j,
                    cooler_heat_j: c.cooler_heat_j,
                });
            }
            Err(HpError::Refused(Refusal::DischargeTooHot)) => stages += 1,
            Err(e) => return Err(e),
        }
    }
}

// --- heat exchange ------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct Hot {
    amounts: Mix,
    p: f64,
    t_start: f64,
    t_end: f64,
}

#[derive(Debug, Clone, Copy)]
struct Cold {
    amounts: Mix,
    p: f64,
    t_start: f64,
}

fn stream_h(eos: &Eos, amounts: &Mix, t: f64, p: f64) -> Result<f64, HpError> {
    let n = total(amounts);
    if n <= 0.0 {
        return Ok(0.0);
    }
    Ok(n * eos.enthalpy(&fractions(amounts), t, p, Phase::Vapour)?)
}

/// The smallest temperature difference of a counterflow exchanger that
/// cools the hot segments (in order) with the cold streams, all cold
/// streams leaving at `t_warm_exit`. `None` when nothing is exchanged.
fn minimum_approach(
    eos: &Eos,
    hot: &[Hot],
    cold: &[Cold],
    t_warm_exit: f64,
) -> Result<Option<f64>, HpError> {
    let steps = air_params()?.cold_box.profile_steps;
    // Cumulative heat of the hot stream by temperature.
    let mut hot_curve = Vec::new(); // (q from the warm end, t)
    let mut q = 0.0;
    for seg in hot {
        let h0 = stream_h(eos, &seg.amounts, seg.t_start, seg.p)?;
        let mut last = h0;
        for i in 0..=steps {
            let t = seg.t_start + (seg.t_end - seg.t_start) * i as f64 / steps as f64;
            let h = stream_h(eos, &seg.amounts, t, seg.p)?;
            hot_curve.push((q + (h0 - h), t));
            last = h;
        }
        q += h0 - last;
    }
    let q_hot = q;
    let cold_total: f64 = cold
        .iter()
        .map(|c| {
            Ok::<f64, HpError>(
                stream_h(eos, &c.amounts, t_warm_exit, c.p)?
                    - stream_h(eos, &c.amounts, c.t_start, c.p)?,
            )
        })
        .sum::<Result<f64, _>>()?;
    let q_max = q_hot.min(cold_total);
    if !(q_max > 0.0) {
        return Ok(None);
    }
    // The cold temperature at which the streams have taken `q` from the warm
    // end: the sum over streams of (h(T_exit) - h(T)) for T above the
    // stream's own start, or its whole duty below it.
    let absorbed = |t: f64| -> Result<f64, HpError> {
        let mut s = 0.0;
        for c in cold {
            let tt = t.max(c.t_start);
            s += stream_h(eos, &c.amounts, t_warm_exit, c.p)? - stream_h(eos, &c.amounts, tt, c.p)?;
        }
        Ok(s)
    };
    let t_cold_floor = cold.iter().map(|c| c.t_start).fold(f64::INFINITY, f64::min);
    let mut minimum = f64::INFINITY;
    for (qh, th) in &hot_curve {
        if *qh > q_max {
            break;
        }
        let (mut lo, mut hi) = (t_cold_floor, t_warm_exit);
        for _ in 0..50 {
            let mid = 0.5 * (lo + hi);
            if absorbed(mid)? > *qh {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        minimum = minimum.min(th - 0.5 * (lo + hi));
    }
    Ok(Some(minimum))
}

/// Heat leaking into the cold part, J per mol of air.
fn leak_j_per_mol(flow_mol_s: f64) -> Result<f64, HpError> {
    let c = &air_params()?.cold_box;
    if !(flow_mol_s >= c.minimum_flow_mol_s * (1.0 - 1e-9)
        && flow_mol_s <= c.maximum_flow_mol_s * (1.0 + 1e-9))
    {
        return Err(refused(Refusal::Input));
    }
    Ok(c.leak_reference_j_per_mol
        * (c.leak_reference_flow_mol_s / flow_mol_s).powf(c.leak_flow_exponent))
}

/// Isenthalpic expansion of the vapour `z` from (`t`, `p_high`) to `p_low`:
/// the temperature of the gas there, when it stays gas.
struct EngineOutlet {
    t_k: f64,
    work_j_per_mol: f64,
}

fn engine(eos: &Eos, z: &Mix, t_in: f64, p_high: f64, p_low: f64) -> Result<EngineOutlet, HpError> {
    let ex = &air_params()?.expander;
    if !(ex.minimum_inlet_k..=ex.maximum_inlet_k).contains(&t_in) {
        return Err(refused(Refusal::TemperatureRange));
    }
    let s_in = eos.entropy(z, t_in, p_high, Phase::Vapour)?;
    let h_in = eos.enthalpy(z, t_in, p_high, Phase::Vapour)?;
    let dew = dew_temperature(eos, z, p_low)?.t;
    // Isentropic outlet temperature, bisection (entropy rises with T).
    let (mut lo, mut hi) = (dew - 40.0, t_in);
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if eos.entropy(z, mid, p_low, Phase::Vapour)? > s_in {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let t_s = 0.5 * (lo + hi);
    let h_s = eos.enthalpy(z, t_s, p_low, Phase::Vapour)?;
    let h_out = h_in - ex.isentropic_efficiency * (h_in - h_s);
    let (mut lo, mut hi) = (dew - 40.0, t_in);
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if eos.enthalpy(z, mid, p_low, Phase::Vapour)? > h_out {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let t_out = 0.5 * (lo + hi);
    if t_out < dew + 0.5 {
        return Err(refused(Refusal::ExpanderWet));
    }
    Ok(EngineOutlet {
        t_k: t_out,
        work_j_per_mol: h_in - h_out,
    })
}

// --- the liquefier ------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LiquefierSettings {
    pub machine: Machine,
    /// Mol of air taken in (compressed once).
    pub air_mol: f64,
    pub high_pressure_pa: f64,
    pub ambient_k: f64,
    /// Air flow, mol/s (sets the heat leak per mol).
    pub flow_mol_s: f64,
    /// Claude: the share of the air that goes through the engine and the
    /// temperature it enters at.
    pub engine_fraction: f64,
    pub engine_inlet_k: f64,
    /// Cool the compressed air with ammonia refrigeration before the cold
    /// part (Greenwood p.82).
    pub precool: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Liquefied {
    /// Liquid air made, mol of each gas.
    pub liquid: Mix,
    /// Gas that went back out, mol (warmed to the warm-end temperature).
    pub gas_out: Mix,
    pub pretreated: Pretreated,
    /// Temperature of the liquid, K.
    pub liquid_k: f64,
    /// Temperature at which the compressed air enters the valve, K.
    pub valve_inlet_k: f64,
    pub warm_approach_k: f64,
    pub minimum_approach_k: f64,
    pub compressor_stages: u32,
    pub compressor_shaft_j: f64,
    pub compressor_cooler_heat_j: f64,
    pub electric_j: f64,
    pub refrigeration_electric_j: f64,
    pub engine_work_j: f64,
    pub heat_leak_j: f64,
}

/// Runs a liquefier until `air_mol` of air has been taken in.
pub fn liquefy(s: &LiquefierSettings) -> Result<Liquefied, HpError> {
    let pt = pretreat(s.air_mol)?;
    liquefy_pretreated(pt, s)
}

/// Runs a liquefier on an already CO2-free nitrogen–oxygen–argon mixture
/// `feed` (mol of each gas).
pub fn liquefy_gas(feed: &Mix, s: &LiquefierSettings) -> Result<Liquefied, HpError> {
    if feed.iter().any(|x| !x.is_finite() || *x < 0.0) || !positive(total(feed)) {
        return Err(refused(Refusal::Input));
    }
    let pt = Pretreated {
        air: *feed,
        carbon_dioxide_mol: 0.0,
        caustic_mol: 0.0,
    };
    liquefy_pretreated(pt, s)
}

fn liquefy_pretreated(pt: Pretreated, s: &LiquefierSettings) -> Result<Liquefied, HpError> {
    let c = &air_params()?.cold_box;
    let eos = model()?;
    let p_low = ATM_PA;
    let z = fractions(&pt.air);
    let f = total(&pt.air);
    let e = match s.machine {
        Machine::Linde => 0.0,
        Machine::Claude => {
            let ex = &air_params()?.expander;
            if !(ex.minimum_fraction..=ex.maximum_fraction).contains(&s.engine_fraction) {
                return Err(refused(Refusal::Input));
            }
            s.engine_fraction
        }
    };
    if !(s.high_pressure_pa > p_low * 1.5
        && s.high_pressure_pa <= params()?.compression.maximum_outlet_pa)
    {
        return Err(refused(Refusal::PressureRange));
    }
    let leak = leak_j_per_mol(s.flow_mol_s)?;
    let t_box = box_inlet_k(s.ambient_k, s.precool)?;
    let t_w = t_box - c.minimum_warm_approach_k;
    let h_f = eos.enthalpy(&z, t_box, s.high_pressure_pa, Phase::Vapour)?;
    let (work, t_x) = if e > 0.0 {
        let o = engine(eos, &z, s.engine_inlet_k, s.high_pressure_pa, p_low)?;
        (e * o.work_j_per_mol, o.t_k)
    } else {
        (0.0, 0.0)
    };
    let h_exp_out = if e > 0.0 {
        e * eos.enthalpy(&z, t_w, p_low, Phase::Vapour)?
    } else {
        0.0
    };
    // Energy balance per mol of air as a function of the liquid made.
    let sep = 1.0 - e;
    let balance = |l: f64| -> Result<(f64, f64, Mix, Mix, f64), HpError> {
        let beta = 1.0 - l / sep;
        let (t_s, fl) = temperature_at_vapour_fraction(eos, &z, p_low, beta)?;
        let h_l = eos.enthalpy(&fl.x, t_s, p_low, Phase::Liquid)?;
        let h_v = eos.enthalpy(&fl.y, t_w, p_low, Phase::Vapour)?;
        let out = l * h_l + (sep - l) * h_v + h_exp_out;
        Ok((h_f + leak - work - out, t_s, fl.x, fl.y, h_l))
    };
    let l_max = sep * 0.9;
    let (g0, ..) = balance(1e-6)?;
    if g0 > 0.0 {
        return Err(refused(Refusal::ColdShort));
    }
    let (mut lo, mut hi) = (1e-6, l_max);
    if balance(hi)?.0 < 0.0 {
        return Err(refused(Refusal::NotConverged));
    }
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if balance(mid)?.0 > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let l = 0.5 * (lo + hi);
    let (resid, t_s, x_l, y_v, h_l) = balance(l)?;
    let scale = h_f.abs().max(1.0);
    if resid.abs() > 1e-6 * scale {
        return Err(HpError::Balance(format!(
            "liquefier energy residual {resid} J/mol"
        )));
    }
    // Where the compressed air meets the valve: h(T_c, P) equals the enthalpy
    // after expansion of the separator's feed.
    let h_valve = (l * h_l + (sep - l) * eos.enthalpy(&y_v, t_s, p_low, Phase::Vapour)?) / sep;
    let (mut lo_t, mut hi_t) = (t_s - 5.0, t_box);
    for _ in 0..100 {
        let mid = 0.5 * (lo_t + hi_t);
        if eos.enthalpy(&z, mid, s.high_pressure_pa, Phase::Vapour)? > h_valve {
            hi_t = mid;
        } else {
            lo_t = mid;
        }
    }
    let t_c = 0.5 * (lo_t + hi_t);
    // The profile: the air from ambient to the valve inlet (the engine's
    // share leaves at the engine's inlet temperature), the returning gases.
    let mut hot = Vec::new();
    if e > 0.0 {
        hot.push(Hot {
            amounts: scaled(&z, 1.0),
            p: s.high_pressure_pa,
            t_start: t_box,
            t_end: s.engine_inlet_k,
        });
        hot.push(Hot {
            amounts: scaled(&z, sep),
            p: s.high_pressure_pa,
            t_start: s.engine_inlet_k,
            t_end: t_c,
        });
    } else {
        hot.push(Hot {
            amounts: z,
            p: s.high_pressure_pa,
            t_start: t_box,
            t_end: t_c,
        });
    }
    let mut cold = vec![Cold {
        amounts: scaled(&y_v, sep - l),
        p: p_low,
        t_start: t_s,
    }];
    if e > 0.0 {
        cold.push(Cold {
            amounts: scaled(&z, e),
            p: p_low,
            t_start: t_x,
        });
    }
    let approach = minimum_approach(eos, &hot, &cold, t_w)?.unwrap_or(f64::INFINITY);
    if t_c < t_s || approach < 0.0 {
        return Err(refused(Refusal::ExchangerPinch));
    }
    // Compressor and refrigeration.
    let comp = compress_air(&pt.air, s.ambient_k, s.high_pressure_pa)?;
    let cooling = if s.precool {
        precool_electric_j(&pt.air, s.ambient_k, s.high_pressure_pa)?
    } else {
        0.0
    };
    let liquid = scaled(&x_l, l * f);
    let gas_out = {
        let mut g = scaled(&y_v, (sep - l) * f);
        g = plus(&g, &scaled(&z, e * f));
        g
    };
    check_mix(&pt.air, &plus(&liquid, &gas_out), 1e-9, "liquefier")?;
    Ok(Liquefied {
        liquid,
        gas_out,
        pretreated: pt,
        liquid_k: t_s,
        valve_inlet_k: t_c,
        warm_approach_k: c.minimum_warm_approach_k,
        minimum_approach_k: approach,
        compressor_stages: comp.stages,
        compressor_shaft_j: comp.shaft_j,
        compressor_cooler_heat_j: comp.cooler_heat_j,
        electric_j: comp.electric_j + cooling,
        refrigeration_electric_j: cooling,
        engine_work_j: work * f,
        heat_leak_j: leak * f,
    })
}

/// Spreads the (tiny) residual of the iterative solutions over the parts of
/// a split, in proportion to their amounts, so that the parts add up to the
/// whole to rounding. A residual beyond `tolerance` is refused.
fn close_split(
    whole: &Mix,
    parts: &mut [&mut Mix],
    tolerance: f64,
    what: &str,
) -> Result<(), HpError> {
    let scale = total(whole).max(1.0);
    for i in 0..3 {
        let sum: f64 = parts.iter().map(|p| p[i]).sum();
        let d = whole[i] - sum;
        if d.abs() > tolerance * scale {
            return Err(HpError::Balance(format!(
                "{what}: component {i} off by {d}"
            )));
        }
        if sum > 0.0 {
            for p in parts.iter_mut() {
                p[i] += d * p[i] / sum;
            }
        } else if let Some(p) = parts.first_mut() {
            p[i] += d;
        }
    }
    Ok(())
}

fn check_mix(a: &Mix, b: &Mix, tolerance: f64, what: &str) -> Result<(), HpError> {
    let scale = total(a).max(1.0);
    for i in 0..3 {
        if (a[i] - b[i]).abs() > tolerance * scale {
            return Err(HpError::Balance(format!(
                "{what}: component {i} off by {}",
                a[i] - b[i]
            )));
        }
    }
    Ok(())
}

// --- the separation plant -------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlantSettings {
    pub machine: Machine,
    pub columns: Columns,
    pub air_mol: f64,
    pub high_pressure_pa: f64,
    pub ambient_k: f64,
    pub flow_mol_s: f64,
    /// Stages of the single column, or of the double column's lower column.
    pub stages_first: usize,
    /// Stages of the double column's upper column (ignored for one column).
    pub stages_second: usize,
    pub engine_fraction: f64,
    pub engine_inlet_k: f64,
    pub precool: bool,
    /// Boil-up of the single column, mol per mol of liquid fed; 0 for the
    /// model's default.
    pub single_boil_up: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct LiquidDraw {
    /// Share of the overhead nitrogen product drawn cold as liquid nitrogen
    /// (0..=1), instead of warming in the main exchanger.
    pub nitrogen_fraction: f64,
    /// Share of the upper column's bottom liquid drawn as liquid oxygen
    /// product (0..=1), instead of warming in the main exchanger.
    pub oxygen_fraction: f64,
}

fn is_zero_mix(m: &Mix) -> bool {
    *m == [0.0; 3]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plant {
    /// The overhead gas (nitrogen) and the bottom product (oxygen), mol.
    pub nitrogen: Mix,
    pub oxygen: Mix,
    /// Liquid overhead (nitrogen) and bottom (oxygen) drawn cold, mol.
    #[serde(default, skip_serializing_if = "is_zero_mix")]
    pub liquid_nitrogen: Mix,
    #[serde(default, skip_serializing_if = "is_zero_mix")]
    pub liquid_oxygen: Mix,
    /// Air that went back out unseparated (the single column works on the
    /// liquefied part of the air only), mol.
    pub waste: Mix,
    pub pretreated: Pretreated,
    /// Mole fractions of the products.
    pub nitrogen_purity: f64,
    pub oxygen_purity: f64,
    /// Share of the air's oxygen that is in the oxygen product.
    pub oxygen_recovery: f64,
    pub pressure_product_pa: f64,
    /// The liquid share of the air as it enters the columns (from the cold
    /// the plant has beyond what keeps it cold).
    pub feed_liquid_fraction: f64,
    pub minimum_approach_k: f64,
    pub compressor_stages: u32,
    pub compressor_shaft_j: f64,
    pub compressor_cooler_heat_j: f64,
    pub electric_j: f64,
    pub refrigeration_electric_j: f64,
    pub engine_work_j: f64,
    pub heat_leak_j: f64,
    pub top_k: f64,
    pub bottom_k: f64,
    pub iterations: usize,
}

/// Runs a separation plant without cold liquid draws. The single column
/// works on the liquid air a liquefier makes (the rest of the air goes back
/// as waste); the double column takes all the air, with the liquid share the
/// cold beyond the losses gives.
pub fn separate(s: &PlantSettings) -> Result<Plant, HpError> {
    separate_with_draw(s, LiquidDraw::default())
}

/// Runs a separation plant with optional cold liquid draws of nitrogen (from
/// the lower column condenser) and oxygen (from the upper column bottom).
pub fn separate_with_draw(s: &PlantSettings, draw: LiquidDraw) -> Result<Plant, HpError> {
    let c = air_params()?;
    let eos = model()?;
    if !(draw.nitrogen_fraction.is_finite()
        && (0.0..=1.0).contains(&draw.nitrogen_fraction)
        && draw.oxygen_fraction.is_finite()
        && (0.0..=1.0).contains(&draw.oxygen_fraction))
    {
        return Err(refused(Refusal::Input));
    }
    let has_draw = draw.nitrogen_fraction > 0.0 || draw.oxygen_fraction > 0.0;
    if s.columns == Columns::Single {
        if has_draw {
            return Err(refused(Refusal::Input));
        }
        return separate_single(s);
    }
    let pt = pretreat(s.air_mol)?;
    let f = total(&pt.air);
    let z = fractions(&pt.air);
    let e = match s.machine {
        Machine::Linde => 0.0,
        Machine::Claude => {
            let ex = &c.expander;
            if !(ex.minimum_fraction..=ex.maximum_fraction).contains(&s.engine_fraction) {
                return Err(refused(Refusal::Input));
            }
            s.engine_fraction
        }
    };
    if !(s.high_pressure_pa > ATM_PA * 1.5
        && s.high_pressure_pa <= params()?.compression.maximum_outlet_pa)
    {
        return Err(refused(Refusal::PressureRange));
    }
    let leak = leak_j_per_mol(s.flow_mol_s)?;
    let t_box = box_inlet_k(s.ambient_k, s.precool)?;
    let t_w = t_box - c.cold_box.minimum_warm_approach_k;
    let p_l = c.column.lower_pressure_pa;
    let p_u = c.column.upper_pressure_pa;
    if !(p_l > p_u) {
        return Err(refused(Refusal::PressureRange));
    }
    let h_f = eos.enthalpy(&z, t_box, s.high_pressure_pa, Phase::Vapour)?;
    let work_per = if e > 0.0 {
        e * engine(eos, &z, s.engine_inlet_k, s.high_pressure_pa, p_u)?.work_j_per_mol
    } else {
        0.0
    };
    let dew_l = dew_temperature(eos, &z, p_l)?;
    let h_dew = eos.enthalpy(&z, dew_l.t, p_l, Phase::Vapour)?;
    let latent = |x: &Mix, t: f64, p: f64| -> Result<f64, HpError> {
        Ok(eos.enthalpy(x, t, p, Phase::Vapour)? - eos.enthalpy(x, t, p, Phase::Liquid)?)
    };
    let to_upper = |amounts: &Mix, t: f64| -> Result<(Mix, Mix), HpError> {
        let n = total(amounts);
        if n <= 1e-300 {
            return Ok(([0.0; 3], [0.0; 3]));
        }
        let x = fractions(amounts);
        let h = eos.enthalpy(&x, t, p_l, Phase::Liquid)?;
        let (_, fl) = flash_at_enthalpy(eos, &x, p_u, h)?;
        let beta = fl.vapour_fraction.clamp(0.0, 1.0);
        Ok((scaled(&fl.x, n * (1.0 - beta)), scaled(&fl.y, n * beta)))
    };
    let rho = c.column.lower_reflux_fraction;
    let stream_h_phase = |m: &Mix, t: f64, p: f64, ph: Phase| -> Result<f64, HpError> {
        let n = total(m);
        if n <= 1e-300 {
            return Ok(0.0);
        }
        Ok(n * eos.enthalpy(&fractions(m), t, p, ph)?)
    };

    let mut out_h = if has_draw {
        let n2_est = [1.0, 0.0, 0.0];
        let o2_est = [0.0, 1.0, 0.0];
        let ln2_est = draw.nitrogen_fraction * z[NITROGEN];
        let lo2_est = draw.oxygen_fraction * (z[OXYGEN] + z[ARGON]);
        let gn2_est = (z[NITROGEN] - ln2_est).max(0.0);
        let go2_est = (z[OXYGEN] + z[ARGON] - lo2_est).max(0.0);
        gn2_est * eos.enthalpy(&n2_est, t_w, p_u, Phase::Vapour)?
            + go2_est * eos.enthalpy(&o2_est, t_w, p_u, Phase::Vapour)?
            + ln2_est * eos.enthalpy(&n2_est, 79.5, p_u, Phase::Liquid)?
            + lo2_est * eos.enthalpy(&o2_est, 92.5, p_u, Phase::Liquid)?
    } else {
        eos.enthalpy(&z, t_w, p_u, Phase::Vapour)?
    };

    let outer_limit = if has_draw { 12 } else { 1 };
    let mut solved = None;
    let mut prev_boil: Option<f64> = None;
    for iter in 0..outer_limit {
        let balance = h_f + leak - work_per - out_h;
        if balance > 0.0 {
            return Err(refused(Refusal::ColdShort));
        }
        let (_t_feed, feed_flash) =
            flash_at_enthalpy(eos, &z, p_l, h_dew + balance / (1.0 - e))?;
        let liquid_share = (1.0 - feed_flash.vapour_fraction).clamp(0.0, 0.95);
        let lower_feed = scaled(&z, 1.0 - e);
        let feed_liquid = scaled(&lower_feed, liquid_share);
        let feed_vapour = scaled(&lower_feed, 1.0 - liquid_share);
        let v1 = total(&feed_vapour);
        let mut reflux = scaled(&[1.0, 0.0, 0.0], rho * v1);
        let mut lower = None;
        for _ in 0..300 {
            let r = air_column::solve(
                eos,
                &ColumnSpec {
                    pressure_pa: p_l,
                    stages: s.stages_first,
                    reflux,
                    feeds: vec![Feed {
                        stage: s.stages_first,
                        liquid: feed_liquid,
                        vapour: [0.0; 3],
                    }],
                    vapour_in: feed_vapour,
                    reboil_mol: 0.0,
                },
            )?;
            let next = scaled(&fractions(&r.top_vapour), rho * v1);
            let moved = (0..3)
                .map(|i| (next[i] - reflux[i]).abs())
                .fold(0.0, f64::max);
            for i in 0..3 {
                reflux[i] = 0.5 * (reflux[i] + next[i]);
            }
            lower = Some(r);
            if moved < 1e-8 {
                break;
            }
        }
        let lower = lower.ok_or_else(|| refused(Refusal::NotConverged))?;
        let y_top = fractions(&lower.top_vapour);
        let t_cond = lower.temperatures[0];
        let t_bottom_lower = *lower.temperatures.last().unwrap_or(&0.0);
        let duty = total(&lower.top_vapour) * latent(&y_top, t_cond, p_l)?;
        let n2_amounts = scaled(&y_top, (1.0 - rho) * v1);
        let (liquid_n2, flash_n2) = to_upper(&n2_amounts, t_cond)?;
        let (liquor_liquid, liquor_vapour) = to_upper(&lower.bottom_liquid, t_bottom_lower)?;
        let feed_stage = (s.stages_second / 2).max(1);
        let mut boil = prev_boil
            .filter(|&b| b > 0.0 && b < total(&liquid_n2) + total(&liquor_liquid))
            .unwrap_or(duty / 6800.0);
        let mut upper = None;
        for _ in 0..300 {
            if boil >= total(&liquid_n2) + total(&liquor_liquid) {
                return Err(refused(Refusal::NoGas));
            }
            let r = air_column::solve(
                eos,
                &ColumnSpec {
                    pressure_pa: p_u,
                    stages: s.stages_second,
                    reflux: liquid_n2,
                    feeds: vec![
                        Feed {
                            stage: 1,
                            liquid: [0.0; 3],
                            vapour: flash_n2,
                        },
                        Feed {
                            stage: feed_stage,
                            liquid: liquor_liquid,
                            vapour: plus(&liquor_vapour, &scaled(&z, e)),
                        },
                    ],
                    vapour_in: [0.0; 3],
                    reboil_mol: boil,
                },
            )?;
            let bottom = fractions(&r.bottom_liquid);
            let t_b = *r.temperatures.last().unwrap_or(&0.0);
            let next = duty / latent(&bottom, t_b, p_u)?;
            let moved = (next - boil).abs();
            boil = 0.5 * (boil + next);
            upper = Some(r);
            if moved < 1e-8 {
                break;
            }
        }
        let upper = upper.ok_or_else(|| refused(Refusal::NotConverged))?;
        prev_boil = Some(boil);
        let t_top = upper.temperatures[0];
        let t_bottom = *upper.temperatures.last().unwrap_or(&0.0);
        if t_cond - t_bottom < c.column.minimum_condenser_approach_k {
            return Err(refused(Refusal::CondenserPinch));
        }
        let ln2_draw = scaled(&upper.top_vapour, draw.nitrogen_fraction);
        let gas_n2 = scaled(&upper.top_vapour, 1.0 - draw.nitrogen_fraction);
        let lo2_draw = scaled(&upper.bottom_liquid, draw.oxygen_fraction);
        let gas_o2 = scaled(&upper.bottom_liquid, 1.0 - draw.oxygen_fraction);
        let new_out_h = if has_draw {
            stream_h_phase(&gas_n2, t_w, p_u, Phase::Vapour)?
                + stream_h_phase(&gas_o2, t_w, p_u, Phase::Vapour)?
                + stream_h_phase(&ln2_draw, t_top, p_u, Phase::Liquid)?
                + stream_h_phase(&lo2_draw, t_bottom, p_u, Phase::Liquid)?
        } else {
            out_h
        };
        let done = !has_draw || (new_out_h - out_h).abs() < 1e-3 * h_f.abs().max(1.0);
        out_h = 0.5 * (out_h + new_out_h);
        solved = Some((
            _t_feed,
            liquid_share,
            lower,
            upper,
            t_bottom,
            gas_n2,
            gas_o2,
            ln2_draw,
            lo2_draw,
            balance,
        ));
        if done || iter + 1 == outer_limit {
            break;
        }
    }
    let (
        t_feed,
        liquid_share,
        lower,
        upper,
        t_bottom,
        gas_n2,
        gas_o2,
        ln2_draw,
        lo2_draw,
        balance,
    ) = solved.ok_or_else(|| refused(Refusal::NotConverged))?;
    // The exchanger profile: the air cooled to the lower column's feed
    // condition, the gaseous products warmed.
    let mut hot = Vec::new();
    let (mut lo_t, mut hi_t) = (60.0, t_box);
    let h_valve = h_dew + balance / (1.0 - e);
    for _ in 0..100 {
        let mid = 0.5 * (lo_t + hi_t);
        if eos.enthalpy(&z, mid, s.high_pressure_pa, Phase::Vapour)? > h_valve.max(h_dew + balance)
        {
            hi_t = mid;
        } else {
            lo_t = mid;
        }
    }
    let t_c = 0.5 * (lo_t + hi_t).max(t_feed);
    if e > 0.0 {
        hot.push(Hot {
            amounts: z,
            p: s.high_pressure_pa,
            t_start: t_box,
            t_end: s.engine_inlet_k,
        });
        hot.push(Hot {
            amounts: scaled(&z, 1.0 - e),
            p: s.high_pressure_pa,
            t_start: s.engine_inlet_k,
            t_end: t_c,
        });
    } else {
        hot.push(Hot {
            amounts: z,
            p: s.high_pressure_pa,
            t_start: t_box,
            t_end: t_c,
        });
    }
    let mut cold = Vec::new();
    if total(&gas_n2) > 1e-12 {
        cold.push(Cold {
            amounts: gas_n2,
            p: p_u,
            t_start: upper.temperatures[0],
        });
    }
    if total(&gas_o2) > 1e-12 {
        cold.push(Cold {
            amounts: gas_o2,
            p: p_u,
            t_start: t_bottom,
        });
    }
    let approach = minimum_approach(eos, &hot, &cold, t_w)?.unwrap_or(f64::INFINITY);
    if approach < 0.0 {
        return Err(refused(Refusal::ExchangerPinch));
    }
    let comp = compress_air(&pt.air, s.ambient_k, s.high_pressure_pa)?;
    let cooling = if s.precool {
        precool_electric_j(&pt.air, s.ambient_k, s.high_pressure_pa)?
    } else {
        0.0
    };
    let mut nitrogen = scaled(&gas_n2, f);
    let mut liquid_nitrogen = scaled(&ln2_draw, f);
    let mut oxygen = scaled(&gas_o2, f);
    let mut liquid_oxygen = scaled(&lo2_draw, f);
    close_split(
        &pt.air,
        &mut [
            &mut nitrogen,
            &mut liquid_nitrogen,
            &mut oxygen,
            &mut liquid_oxygen,
        ],
        1e-6,
        "separation plant",
    )?;
    Ok(plant_result_with_draw(
        nitrogen,
        oxygen,
        liquid_nitrogen,
        liquid_oxygen,
        [0.0; 3],
        pt,
        p_u,
        liquid_share,
        approach,
        &comp,
        cooling,
        work_per * f,
        leak * f,
        upper.temperatures[0],
        t_bottom,
        lower.iterations + upper.iterations,
    ))
}

#[allow(clippy::too_many_arguments)]
fn plant_result_with_draw(
    nitrogen: Mix,
    oxygen: Mix,
    liquid_nitrogen: Mix,
    liquid_oxygen: Mix,
    waste: Mix,
    pretreated: Pretreated,
    pressure: f64,
    feed_liquid_fraction: f64,
    approach: f64,
    comp: &Compression,
    cooling: f64,
    engine_work_j: f64,
    heat_leak_j: f64,
    top_k: f64,
    bottom_k: f64,
    iterations: usize,
) -> Plant {
    let purity = |a: &Mix, b: &Mix, i: usize| {
        let m = plus(a, b);
        if total(&m) > 0.0 {
            m[i] / total(&m)
        } else {
            0.0
        }
    };
    let total_o2 = plus(&oxygen, &liquid_oxygen);
    Plant {
        nitrogen_purity: purity(&nitrogen, &liquid_nitrogen, NITROGEN),
        oxygen_purity: purity(&oxygen, &liquid_oxygen, OXYGEN),
        oxygen_recovery: total_o2[OXYGEN] / pretreated.air[OXYGEN],
        nitrogen,
        oxygen,
        liquid_nitrogen,
        liquid_oxygen,
        waste,
        pretreated,
        pressure_product_pa: pressure,
        feed_liquid_fraction,
        minimum_approach_k: approach,
        compressor_stages: comp.stages,
        compressor_shaft_j: comp.shaft_j,
        compressor_cooler_heat_j: comp.cooler_heat_j,
        electric_j: comp.electric_j + cooling,
        refrigeration_electric_j: cooling,
        engine_work_j,
        heat_leak_j,
        top_k,
        bottom_k,
        iterations,
    }
}

#[allow(clippy::too_many_arguments)]
fn plant_result(
    nitrogen: Mix,
    oxygen: Mix,
    waste: Mix,
    pretreated: Pretreated,
    pressure: f64,
    feed_liquid_fraction: f64,
    approach: f64,
    comp: &Compression,
    cooling: f64,
    engine_work_j: f64,
    heat_leak_j: f64,
    top_k: f64,
    bottom_k: f64,
    iterations: usize,
) -> Plant {
    plant_result_with_draw(
        nitrogen,
        oxygen,
        [0.0; 3],
        [0.0; 3],
        waste,
        pretreated,
        pressure,
        feed_liquid_fraction,
        approach,
        comp,
        cooling,
        engine_work_j,
        heat_leak_j,
        top_k,
        bottom_k,
        iterations,
    )
}

/// The single column: a Linde liquefier makes liquid air, the column
/// separates it (liquid at the top, a boil-up from the bottom); the air that
/// stays gas goes back out as waste.
fn separate_single(s: &PlantSettings) -> Result<Plant, HpError> {
    let c = air_params()?;
    let eos = model()?;
    if s.machine != Machine::Linde {
        return Err(refused(Refusal::Input));
    }
    let liq = liquefy(&LiquefierSettings {
        machine: Machine::Linde,
        air_mol: s.air_mol,
        high_pressure_pa: s.high_pressure_pa,
        ambient_k: s.ambient_k,
        flow_mol_s: s.flow_mol_s,
        engine_fraction: 0.0,
        engine_inlet_k: 0.0,
        precool: s.precool,
    })?;
    let p = c.column.single_pressure_pa;
    let boil_per = if s.single_boil_up > 0.0 {
        s.single_boil_up
    } else {
        c.column.single_boil_up
    };
    if !(0.0 < boil_per && boil_per < 1.0) {
        return Err(refused(Refusal::Input));
    }
    let n_liquid = total(&liq.liquid);
    let r = air_column::solve(
        eos,
        &ColumnSpec {
            pressure_pa: p,
            stages: s.stages_first,
            reflux: [0.0; 3],
            feeds: vec![Feed {
                stage: 1,
                liquid: liq.liquid,
                vapour: [0.0; 3],
            }],
            vapour_in: [0.0; 3],
            reboil_mol: boil_per * n_liquid,
        },
    )?;
    let comp = Compression {
        stages: liq.compressor_stages,
        shaft_j: liq.compressor_shaft_j,
        indicated_j: 0.0,
        electric_j: liq.electric_j - liq.refrigeration_electric_j,
        cooler_heat_j: liq.compressor_cooler_heat_j,
    };
    let share = n_liquid / total(&liq.pretreated.air);
    let (mut top, mut bottom, mut waste) = (r.top_vapour, r.bottom_liquid, liq.gas_out);
    close_split(
        &liq.pretreated.air,
        &mut [&mut top, &mut bottom, &mut waste],
        1e-6,
        "single column plant",
    )?;
    Ok(plant_result(
        top,
        bottom,
        waste,
        liq.pretreated,
        p,
        share,
        liq.minimum_approach_k,
        &comp,
        liq.refrigeration_electric_j,
        liq.engine_work_j,
        liq.heat_leak_j,
        r.temperatures[0],
        *r.temperatures.last().unwrap_or(&0.0),
        r.iterations,
    ))
}

// --- the batch still --------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoiledOff {
    /// Vapour taken off, mol of each gas.
    pub vapour: Mix,
    /// The liquid left, mol.
    pub liquid: Mix,
    /// The liquid's boiling temperature before and after, K.
    pub start_k: f64,
    pub end_k: f64,
    /// Heat the liquid took to boil off the vapour, J.
    pub heat_j: f64,
}

/// Boils off `fraction` (0 to 1, exclusive) of the liquid at `pressure_pa`,
/// the vapour leaving in equilibrium with the liquid at each instant
/// (Rayleigh distillation in `steps` steps).
pub fn boil_off(
    liquid: &Mix,
    pressure_pa: f64,
    fraction: f64,
    steps: usize,
) -> Result<BoiledOff, HpError> {
    let c = &air_params()?.column;
    if !(fraction > 0.0 && fraction < 1.0) || steps == 0 {
        return Err(refused(Refusal::Input));
    }
    if !(c.minimum_pressure_pa * (1.0 - 1e-9)..=c.maximum_lower_pressure_pa * (1.0 + 1e-9))
        .contains(&pressure_pa)
    {
        return Err(refused(Refusal::PressureRange));
    }
    if !positive(total(liquid)) {
        return Err(refused(Refusal::NoGas));
    }
    let eos = model()?;
    let mut rest = *liquid;
    let mut vapour = [0.0; 3];
    let target = total(liquid) * fraction;
    let dn = target / steps as f64;
    let start = bubble_temperature(eos, &fractions(&rest), pressure_pa)?;
    let mut heat = 0.0;
    for _ in 0..steps {
        // Midpoint in the step: the vapour of the liquid half way through.
        let x0 = fractions(&rest);
        let e0 = bubble_temperature(eos, &x0, pressure_pa)?;
        let half = {
            let mut m = rest;
            for i in 0..3 {
                m[i] = (m[i] - 0.5 * dn * e0.y[i]).max(0.0);
            }
            m
        };
        let e = bubble_temperature(eos, &fractions(&half), pressure_pa)?;
        let mut take = [0.0; 3];
        for i in 0..3 {
            take[i] = (dn * e.y[i]).min(rest[i]);
        }
        let taken = total(&take);
        let y = fractions(&take);
        heat += taken
            * (eos.enthalpy(&y, e.t, pressure_pa, Phase::Vapour)?
                - eos.enthalpy(&fractions(&half), e.t, pressure_pa, Phase::Liquid)?);
        for i in 0..3 {
            rest[i] -= take[i];
            vapour[i] += take[i];
        }
    }
    let end = bubble_temperature(eos, &fractions(&rest), pressure_pa)?;
    close_split(liquid, &mut [&mut vapour, &mut rest], 1e-9, "still")?;
    Ok(BoiledOff {
        vapour,
        liquid: rest,
        start_k: start.t,
        end_k: end.t,
        heat_j: heat,
    })
}

/// Gas amounts of a mix.
pub fn to_gases(m: &Mix) -> Gases {
    gases_of(m)
}
