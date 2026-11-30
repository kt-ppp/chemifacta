//! Partial pressures of HNO3 and water over aqueous nitric acid, ICT vol. III
//! pp.304-305 (G.B. Taylor).
//!
//! - Between temperatures: ln p linear in 1/T; where one end is blank, p is
//!   linear in T with the blank as 0 [simplification].
//! - Between concentrations: the same rule in the mass fraction.
//! - Below 20 % HNO3: p(HNO3) falls linearly to 0 in water and p(H2O) goes
//!   linearly to pure water's vapour pressure [simplification].
//! - A blank cell (a very small HNO3 pressure; no water over 100 % acid) is
//!   read as 0 [simplification].

use std::{collections::BTreeMap, sync::OnceLock};

use crate::{electro::water_saturation_pressure_pa, ledger::Ledger};

use super::{NitricError, Refusal, data_error, refused};

const MMHG_PA: f64 = 133.322_387_415;
/// Lowest mass percentage of the table.
const LOWEST_PERCENT: f64 = 20.0;

/// One printed row: temperature (C), HNO3 and water pressures (Pa; 0 where
/// blank).
type Row = (f64, f64, f64);

fn table() -> Result<&'static BTreeMap<u32, Vec<Row>>, NitricError> {
    static T: OnceLock<Result<BTreeMap<u32, Vec<Row>>, NitricError>> = OnceLock::new();
    T.get_or_init(|| {
        let ledger = Ledger::builtin().map_err(data_error)?;
        let values = &ledger
            .property("nitric.ict3.nitric_acid.partial_pressure")
            .ok_or_else(|| NitricError::Data("ICT III partial pressures".into()))?
            .values;
        if !values.len().is_multiple_of(4) {
            return Err(NitricError::Data("ICT III partial pressure rows".into()));
        }
        let mut out: BTreeMap<u32, Vec<Row>> = BTreeMap::new();
        for row in values.as_chunks::<4>().0 {
            let pa = |x: f64| if x < 0.0 { 0.0 } else { x * MMHG_PA };
            out.entry(row[0] as u32)
                .or_default()
                .push((row[1], pa(row[2]), pa(row[3])));
        }
        Ok(out)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Between two points of one variable: ln linear in `u` when both are
/// positive, else linear.
fn between(y0: f64, y1: f64, w: f64) -> f64 {
    if y0 > 0.0 && y1 > 0.0 {
        (y0.ln() + (y1.ln() - y0.ln()) * w).exp()
    } else {
        y0 + (y1 - y0) * w
    }
}

/// One concentration column at `t_c`: (HNO3, water), Pa.
fn column(rows: &[Row], t_c: f64) -> Result<(f64, f64), NitricError> {
    let i = rows
        .windows(2)
        .position(|w| t_c >= w[0].0 - 1e-9 && t_c <= w[1].0 + 1e-9)
        .ok_or(refused(Refusal::TemperatureRange))?;
    let (a, b) = (rows[i], rows[i + 1]);
    let share = |x: f64, y: f64| {
        let linear = (t_c - a.0) / (b.0 - a.0);
        if x > 0.0 && y > 0.0 {
            let inv = |t: f64| 1.0 / (t + 273.15);
            (inv(t_c) - inv(a.0)) / (inv(b.0) - inv(a.0))
        } else {
            linear
        }
    };
    Ok((
        between(a.1, b.1, share(a.1, b.1)),
        between(a.2, b.2, share(a.2, b.2)),
    ))
}

/// Partial pressures (HNO3, H2O), Pa, over aqueous nitric acid of mass
/// fraction `fraction` at `t_k`.
pub fn partial_pressures(fraction: f64, t_k: f64) -> Result<(f64, f64), NitricError> {
    if !(fraction.is_finite() && (-1e-12..=1.0 + 1e-12).contains(&fraction)) {
        return Err(refused(Refusal::CompositionRange));
    }
    let table = table()?;
    let t_c = t_k - 273.15;
    let percent = (fraction * 100.0).clamp(0.0, 100.0);
    if percent < LOWEST_PERCENT {
        let (acid, water) = column(
            table
                .get(&(LOWEST_PERCENT as u32))
                .ok_or_else(|| NitricError::Data("ICT III 20 %".into()))?,
            t_c,
        )?;
        let pure = water_saturation_pressure_pa(t_k).map_err(|_| {
            // Pure water is only needed below 20 % acid.
            refused(Refusal::TemperatureRange)
        })?;
        let w = percent / LOWEST_PERCENT;
        return Ok((acid * w, pure + (water - pure) * w));
    }
    let keys: Vec<u32> = table.keys().copied().collect();
    let i = keys
        .windows(2)
        .position(|w| percent >= f64::from(w[0]) - 1e-9 && percent <= f64::from(w[1]) + 1e-9)
        .ok_or(refused(Refusal::CompositionRange))?;
    let (lo, hi) = (keys[i], keys[i + 1]);
    let w = (percent - f64::from(lo)) / f64::from(hi - lo);
    if w <= 1e-12 {
        return column(&table[&lo], t_c);
    }
    if w >= 1.0 - 1e-12 {
        return column(&table[&hi], t_c);
    }
    let a = column(&table[&lo], t_c)?;
    let b = column(&table[&hi], t_c)?;
    Ok((between(a.0, b.0, w), between(a.1, b.1, w)))
}
