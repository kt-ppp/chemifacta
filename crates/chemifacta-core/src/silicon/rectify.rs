//! Batch rectification of the chlorosilanes (BCl3, SiHCl3, SiCl4, PCl3): a pot, `stages` theoretical stages with a fixed
//! holdup, a partial condenser at the player's temperature, a reflux drum and receivers that change when the head temperature
//! passes the limits the player sets. Ideal solution (Raoult) with the estimated vapour pressures of `thermo`, constant molal
//! overflow [simplification], boil-up from the heater's power. Flux form with a small Euler step: every mole that leaves one
//! place enters another, so the amounts of the four chlorides are conserved exactly (pot + column + drum + receivers + vent).
//! The solids in the feed (non-volatile chlorides and dust) stay in the pot. Valid only where the vapour pressures are
//! (270–350 K).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    chlorination::flash_with_inert,
    params::params,
    species::{Inv, Sp},
    thermo::{Volatile, vaporization_enthalpy_j, vapour_pressure_pa},
};
use crate::{electro::Error, element::ElementTable, metallurgy::thermo::R};

const N: usize = 4;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnSettings {
    pub stages: usize,
    pub reflux_ratio: f64,
    pub heater_w: f64,
    pub condenser_k: f64,
    /// Time at total reflux before anything is taken off, s.
    pub equilibrate_s: f64,
    /// Head temperature limits, K, ascending: the receiver changes when the head passes the limit; after the last one the run
    /// stops.
    pub head_limits_k: Vec<f64>,
    pub max_duration_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stop {
    /// The head passed the last limit.
    LastCut,
    /// The pot ran down to its minimum.
    PotLow,
    /// The time ran out.
    Time,
    /// A stage ran dry (the condenser let nothing back).
    ColumnDry,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RectifyReport {
    pub stop: Stop,
    pub run_s: f64,
    pub steps: usize,
    /// Receiver in use when it stopped (0-based; equals the number of receivers when the last limit was passed).
    pub receiver_reached: usize,
    pub head_k: f64,
    pub pot_k: f64,
    pub boil_up_mol_per_s: f64,
    /// Heat of the heater, of which the boiling used, the condenser took, and the loss, J.
    pub heater_j: f64,
    pub boil_j: f64,
    pub condenser_j: f64,
    pub loss_j: f64,
    /// Vapour that the partial condenser let go, by chloride, mol.
    pub vent_mol: BTreeMap<Volatile, f64>,
    /// Amount taken into each receiver, mol.
    pub receiver_mol: Vec<f64>,
}

pub struct RectifyRun {
    pub receivers: Vec<Inv>,
    pub pot: Inv,
    pub report: RectifyReport,
}

/// Bubble point of a liquid (mole fractions `x`, sum 1) at `pressure_pa`, K; Newton from `guess`, bisection as a fallback.
pub fn bubble_point_k(x: &[f64; N], pressure_pa: f64, guess: f64) -> Result<f64, Error> {
    let p = params()?;
    let (tmin, tmax) = (p.validity.vapour_min_k, p.validity.vapour_max_k);
    let f = |t: f64| -> Result<(f64, f64), Error> {
        let mut s = 0.0;
        let mut d = 0.0;
        for (i, v) in Volatile::ALL.iter().enumerate() {
            if x[i] > 0.0 {
                let pv = vapour_pressure_pa(*v, t)?;
                s += x[i] * pv;
                d += x[i] * pv * vaporization_enthalpy_j(*v, t)? / (R * t * t);
            }
        }
        Ok((s - pressure_pa, d))
    };
    let mut t = guess.clamp(tmin, tmax);
    for _ in 0..20 {
        let (g, d) = f(t)?;
        if g.abs() < 1e-6 * pressure_pa {
            return Ok(t);
        }
        if d <= 0.0 {
            break;
        }
        let next = t - g / d;
        if !(tmin..=tmax).contains(&next) {
            break;
        }
        if (next - t).abs() < 1e-9 {
            return Ok(next);
        }
        t = next;
    }
    let (mut lo, mut hi) = (tmin, tmax);
    if f(lo)?.0 > 0.0 || f(hi)?.0 < 0.0 {
        return Err(Error::Range(
            "the liquid's boiling point lies outside the range of the vapour pressures",
        ));
    }
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if f(mid)?.0 < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

fn fractions(m: &[f64; N]) -> Option<[f64; N]> {
    let s: f64 = m.iter().sum();
    if s <= 0.0 {
        return None;
    }
    Some([m[0] / s, m[1] / s, m[2] / s, m[3] / s])
}

fn k_values(t: f64, pressure_pa: f64) -> Result<[f64; N], Error> {
    let mut k = [0.0; N];
    for (i, v) in Volatile::ALL.iter().enumerate() {
        k[i] = vapour_pressure_pa(*v, t)? / pressure_pa;
    }
    Ok(k)
}

/// Rectify the chlorosilanes of `feed`. The non-volatile chlorides of the feed stay in the pot.
pub fn run(
    feed: &Inv,
    settings: &ColumnSettings,
    elements: &ElementTable,
) -> Result<RectifyRun, Error> {
    let mut out = run_volatile(feed, settings, elements)?;
    for sp in [Sp::AlCl3, Sp::FeCl2, Sp::FeCl3, Sp::CaCl2] {
        out.pot.add(sp, feed.get(sp));
    }
    out.pot.0.retain(|_, n| *n > 0.0);
    Ok(out)
}

fn run_volatile(
    feed: &Inv,
    settings: &ColumnSettings,
    elements: &ElementTable,
) -> Result<RectifyRun, Error> {
    let p = params()?;
    let v = &p.validity;
    let r = &p.rectify;
    if settings.stages < v.stages_min || settings.stages > v.stages_max {
        return Err(Error::Range("number of stages outside the supported range"));
    }
    if !(settings.reflux_ratio.is_finite()
        && settings.reflux_ratio >= v.reflux_min
        && settings.reflux_ratio <= v.reflux_max)
    {
        return Err(Error::Range("reflux ratio outside the supported range"));
    }
    if !(settings.heater_w.is_finite()
        && settings.heater_w >= v.heater_min_w
        && settings.heater_w <= v.heater_max_w)
    {
        return Err(Error::Range("heater power outside the supported range"));
    }
    if !(settings.condenser_k.is_finite()
        && settings.condenser_k >= v.condenser_min_k
        && settings.condenser_k <= v.condenser_max_k)
    {
        return Err(Error::Range(
            "condenser temperature outside the supported range",
        ));
    }
    if !(settings.equilibrate_s.is_finite() && settings.equilibrate_s >= 0.0)
        || !(settings.max_duration_s.is_finite() && settings.max_duration_s > 0.0)
    {
        return Err(Error::Range("column times must be finite and positive"));
    }
    let lim = &settings.head_limits_k;
    if lim.is_empty()
        || lim.len() > 4
        || lim.windows(2).any(|w| w[1] <= w[0])
        || lim
            .iter()
            .any(|t| !(*t >= v.vapour_min_k && *t <= v.vapour_max_k))
    {
        return Err(Error::Range(
            "head temperature limits must ascend inside the vapour pressure range",
        ));
    }
    for (sp, mol) in &feed.0 {
        if !(mol.is_finite() && *mol >= 0.0) {
            return Err(Error::Input("feed amount must be nonnegative"));
        }
        if Volatile::from_species(*sp).is_none()
            && !matches!(sp, Sp::AlCl3 | Sp::FeCl2 | Sp::FeCl3 | Sp::CaCl2)
        {
            return Err(Error::Input(
                "the column takes chlorosilanes with their dust",
            ));
        }
    }
    let kg = feed.mass_kg(elements)?;
    if kg < v.feed_min_kg || kg > v.feed_max_kg {
        return Err(Error::Range("feed mass outside the bench column"));
    }
    let mut pot = [0.0; N];
    for (i, vol) in Volatile::ALL.iter().enumerate() {
        pot[i] = feed.get(vol.species());
    }
    let nst = settings.stages;
    let holdup_total = nst as f64 * r.stage_holdup_mol + r.drum_holdup_mol;
    let pot_total: f64 = pot.iter().sum();
    if pot_total < holdup_total + r.pot_minimum_mol {
        return Err(Error::Range(
            "the feed is too little for the column's holdup",
        ));
    }
    let pressure = r.pressure_pa;
    // The column starts wet with the feed's composition: its holdups are taken out of the pot.
    let z = fractions(&pot).ok_or(Error::Input("the feed has no chlorosilane"))?;
    let mut stage = vec![[0.0; N]; nst];
    let mut drum = [0.0; N];
    for i in 0..N {
        for s in stage.iter_mut() {
            s[i] = z[i] * r.stage_holdup_mol;
        }
        drum[i] = z[i] * r.drum_holdup_mol;
        pot[i] -= z[i] * holdup_total;
    }
    let mut t_stage = vec![bubble_point_k(&z, pressure, 310.0)?; nst];
    let mut receivers = vec![[0.0; N]; lim.len()];
    let mut vent = [0.0; N];
    let mut t = 0.0;
    let mut steps = 0usize;
    let mut cut = 0usize;
    let mut t_pot = t_stage[0];
    let mut head = t_stage[nst - 1];
    let mut v_last = 0.0;
    let mut condenser_j = 0.0;
    let mut boil_j = 0.0;
    let stop;
    loop {
        if t >= settings.max_duration_s {
            stop = Stop::Time;
            break;
        }
        if cut >= lim.len() {
            stop = Stop::LastCut;
            break;
        }
        let pot_sum: f64 = pot.iter().sum();
        if pot_sum <= r.pot_minimum_mol {
            stop = Stop::PotLow;
            break;
        }
        if steps >= v.max_steps {
            return Err(Error::Range("the column run needs too many steps"));
        }
        steps += 1;
        // Pot vapour.
        let xp = fractions(&pot).ok_or(Error::Solve("the pot ran empty"))?;
        t_pot = bubble_point_k(&xp, pressure, t_pot)?;
        let kp = k_values(t_pot, pressure)?;
        let mut y_pot = [0.0; N];
        let mut h_mix = 0.0;
        for (i, vol) in Volatile::ALL.iter().enumerate() {
            y_pot[i] = kp[i] * xp[i];
            h_mix += y_pot[i] * vaporization_enthalpy_j(*vol, t_pot)?;
        }
        let boil = r.heater_efficiency * settings.heater_w / h_mix;
        v_last = boil;
        // Stage vapours.
        let mut y = vec![[0.0; N]; nst];
        let mut kmax = 1.0_f64;
        let mut x_st = vec![[0.0; N]; nst];
        for j in 0..nst {
            let xj = fractions(&stage[j]).ok_or(Error::Solve("a column stage ran dry"));
            let xj = match xj {
                Ok(x) => x,
                Err(_) => {
                    return finish(
                        pot,
                        &stage,
                        drum,
                        receivers,
                        vent,
                        Stop::ColumnDry,
                        t,
                        steps,
                        cut,
                        head,
                        t_pot,
                        v_last,
                        settings,
                        condenser_j,
                        boil_j,
                        elements,
                    );
                }
            };
            t_stage[j] = bubble_point_k(&xj, pressure, t_stage[j])?;
            let kj = k_values(t_stage[j], pressure)?;
            for i in 0..N {
                y[j][i] = kj[i] * xj[i];
                kmax = kmax.max(kj[i]);
            }
            x_st[j] = xj;
        }
        head = t_stage[nst - 1];
        let equilibrating = t < settings.equilibrate_s;
        if !equilibrating && head > lim[cut] {
            cut += 1;
            continue;
        }
        // Partial condenser on the top vapour.
        let dt =
            (r.time_step_fraction * r.stage_holdup_mol / (boil * (1.0 + kmax))).min(r.max_step_s);
        let dt = if equilibrating {
            dt.min(settings.equilibrate_s - t).max(1e-6)
        } else {
            dt
        };
        let top = y[nst - 1];
        let mut vap_moles = BTreeMap::new();
        for (i, vol) in Volatile::ALL.iter().enumerate() {
            vap_moles.insert(*vol, boil * dt * top[i]);
        }
        let liq = flash_with_inert(&vap_moles, 0.0, settings.condenser_k, pressure)?;
        let mut cond = [0.0; N]; // moles condensed this step
        for (i, vol) in Volatile::ALL.iter().enumerate() {
            cond[i] = liq.get(vol).copied().unwrap_or(0.0);
            vent[i] += boil * dt * top[i] - cond[i];
            condenser_j += cond[i] * vaporization_enthalpy_j(*vol, settings.condenser_k)?;
        }
        boil_j += boil * dt * h_mix;
        let c_tot: f64 = cond.iter().sum();
        // Drum: what is condensed goes in; the same total leaves, split into reflux and distillate.
        let xd = fractions(&drum).ok_or(Error::Solve("the drum ran empty"))?;
        let (l_frac, d_frac) = if equilibrating {
            (1.0, 0.0)
        } else {
            (
                settings.reflux_ratio / (settings.reflux_ratio + 1.0),
                1.0 / (settings.reflux_ratio + 1.0),
            )
        };
        let reflux = c_tot * l_frac / dt; // mol/s down the column
        for i in 0..N {
            drum[i] += cond[i] - c_tot * xd[i];
            receivers[cut.min(lim.len() - 1)][i] += c_tot * d_frac * xd[i];
        }
        // Stages (flux form).
        let mut new_stage = stage.clone();
        for j in 0..nst {
            for i in 0..N {
                let from_above = if j + 1 < nst { x_st[j + 1][i] } else { xd[i] };
                let from_below = if j == 0 { y_pot[i] } else { y[j - 1][i] };
                let dm = dt
                    * (reflux * from_above + boil * from_below
                        - reflux * x_st[j][i]
                        - boil * y[j][i]);
                new_stage[j][i] = (stage[j][i] + dm).max(0.0);
            }
        }
        // Pot.
        for i in 0..N {
            let dm = dt * (reflux * x_st[0][i] - boil * y_pot[i]);
            pot[i] = (pot[i] + dm).max(0.0);
        }
        stage = new_stage;
        t += dt;
    }
    finish(
        pot,
        &stage,
        drum,
        receivers,
        vent,
        stop,
        t,
        steps,
        cut,
        head,
        t_pot,
        v_last,
        settings,
        condenser_j,
        boil_j,
        elements,
    )
}

#[allow(clippy::too_many_arguments)]
fn finish(
    mut pot: [f64; N],
    stage: &[[f64; N]],
    drum: [f64; N],
    receivers: Vec<[f64; N]>,
    vent: [f64; N],
    stop: Stop,
    t: f64,
    steps: usize,
    cut: usize,
    head: f64,
    t_pot: f64,
    boil: f64,
    settings: &ColumnSettings,
    condenser_j: f64,
    boil_j: f64,
    _elements: &ElementTable,
) -> Result<RectifyRun, Error> {
    // Drain: the column and drum liquid runs back into the pot.
    for s in stage {
        for i in 0..N {
            pot[i] += s[i];
        }
    }
    for i in 0..N {
        pot[i] += drum[i];
    }
    let to_inv = |m: &[f64; N]| {
        let mut inv = Inv::default();
        for (i, vol) in Volatile::ALL.iter().enumerate() {
            inv.add(vol.species(), m[i]);
        }
        inv.0.retain(|_, n| *n > 0.0);
        inv
    };
    let receiver_mol = receivers.iter().map(|m| m.iter().sum::<f64>()).collect();
    let heater_j = settings.heater_w * t;
    let mut vent_mol = BTreeMap::new();
    for (i, vol) in Volatile::ALL.iter().enumerate() {
        vent_mol.insert(*vol, vent[i]);
    }
    Ok(RectifyRun {
        receivers: receivers.iter().map(to_inv).collect(),
        pot: to_inv(&pot),
        report: RectifyReport {
            stop,
            run_s: t,
            steps,
            receiver_reached: cut,
            head_k: head,
            pot_k: t_pot,
            boil_up_mol_per_s: boil,
            heater_j,
            boil_j,
            condenser_j,
            loss_j: heater_j - boil_j,
            vent_mol,
            receiver_mol,
        },
    })
}
