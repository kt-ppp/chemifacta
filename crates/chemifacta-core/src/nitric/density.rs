//! Density of aqueous nitric acid, ICT vol. III pp.58-59 (d4t at 5-30 C,
//! 1-100 % HNO3). d4t is read as g/cm3. Linear in temperature and in the mass
//! percentage between the printed values; below 1 % extrapolated from the
//! 1 % and 2 % rows [simplification] (it gives pure water within 5e-5).

use std::sync::OnceLock;

use crate::ledger::Ledger;

use super::{NitricError, Refusal, data_error, in_range, refused};

const TEMPERATURES_C: [f64; 6] = [5.0, 10.0, 15.0, 20.0, 25.0, 30.0];
pub const MINIMUM_K: f64 = 278.15;
pub const MAXIMUM_K: f64 = 303.15;

/// Rows for 1..=100 %, g/cm3 at the six temperatures.
fn table() -> Result<&'static Vec<[f64; 6]>, NitricError> {
    static T: OnceLock<Result<Vec<[f64; 6]>, NitricError>> = OnceLock::new();
    T.get_or_init(|| {
        let ledger = Ledger::builtin().map_err(data_error)?;
        let values = &ledger
            .property("nitric.ict3.nitric_acid.density")
            .ok_or_else(|| NitricError::Data("ICT III densities".into()))?
            .values;
        if values.len() != 700 {
            return Err(NitricError::Data("ICT III density rows".into()));
        }
        let mut out = Vec::with_capacity(100);
        for (k, row) in values.as_chunks::<7>().0.iter().enumerate() {
            if (row[0] - (k + 1) as f64).abs() > 1e-9 {
                return Err(NitricError::Data("ICT III density order".into()));
            }
            let mut d = [0.0; 6];
            d.copy_from_slice(&row[1..]);
            out.push(d);
        }
        Ok(out)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The row of mass percentage `p` (an integer in 0..=100) at temperature
/// column weights; 0 % is extrapolated.
fn at_percent(rows: &[[f64; 6]], p: usize, i: usize, w: f64) -> f64 {
    let value = |r: &[f64; 6]| r[i] + (r[i + 1] - r[i]) * w;
    if p == 0 {
        2.0 * value(&rows[0]) - value(&rows[1])
    } else {
        value(&rows[p - 1])
    }
}

/// Density, kg/m3, of acid of mass fraction `fraction` at `t_k`.
pub fn density_kg_per_m3(fraction: f64, t_k: f64) -> Result<f64, NitricError> {
    if !in_range(t_k, MINIMUM_K, MAXIMUM_K) {
        return Err(refused(Refusal::TemperatureRange));
    }
    if !(fraction.is_finite() && (-1e-12..=1.0 + 1e-12).contains(&fraction)) {
        return Err(refused(Refusal::CompositionRange));
    }
    let rows = table()?;
    let t_c = (t_k - 273.15).clamp(TEMPERATURES_C[0], TEMPERATURES_C[5]);
    let i = (((t_c - TEMPERATURES_C[0]) / 5.0).floor() as usize).min(4);
    let w = (t_c - TEMPERATURES_C[i]) / 5.0;
    let percent = (fraction * 100.0).clamp(0.0, 100.0);
    let low = (percent.floor() as usize).min(99);
    let s = percent - low as f64;
    let a = at_percent(rows, low, i, w);
    let b = at_percent(rows, low + 1, i, w);
    Ok((a + (b - a) * s) * 1000.0)
}

/// The mass fraction of HNO3 whose density at `t_k` is `density` (the
/// density rises with the strength).
pub fn mass_fraction_from_density(density: f64, t_k: f64) -> Result<f64, NitricError> {
    let low = density_kg_per_m3(0.0, t_k)?;
    let high = density_kg_per_m3(1.0, t_k)?;
    if !in_range(density, low - 0.5, high + 0.5) {
        return Err(refused(Refusal::CompositionRange));
    }
    let (mut a, mut b) = (0.0_f64, 1.0_f64);
    for _ in 0..60 {
        let mid = 0.5 * (a + b);
        if density_kg_per_m3(mid, t_k)? < density {
            a = mid;
        } else {
            b = mid;
        }
    }
    Ok(0.5 * (a + b))
}
