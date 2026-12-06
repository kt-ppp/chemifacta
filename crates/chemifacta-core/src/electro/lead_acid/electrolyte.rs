//! Sulphuric acid in water as the lead-acid cell's electrolyte: density and hydrometer
//! reading (Bureau of Standards Circular 19, Table 13), conductivity (ICT vol. VI) and
//! the activities of the ions and of water (USGS `pitzer.dat` with the bisulphate equilibrium
//! of the same file), which fix the cell's voltage.

use std::{collections::BTreeMap, sync::OnceLock};

use super::params::params;
use crate::{
    electro::{Error, FARADAY_C_PER_MOL, GAS_CONSTANT},
    pitzer::PitzerDatabase,
    units::Temperature,
};

/// kg of H2SO4 per mol (98.079 g/mol).
pub const H2SO4_KG_PER_MOL: f64 = 0.098079;
const WATER_KG_PER_MOL: f64 = 0.018015;

fn interpolate(table: &[[f64; 2]], x: f64) -> Option<f64> {
    let (first, last) = (table.first()?, table.last()?);
    if !(x >= first[0] && x <= last[0]) {
        return None;
    }
    let i = table
        .partition_point(|row| row[0] <= x)
        .clamp(1, table.len() - 1);
    let (a, b) = (table[i - 1], table[i]);
    Some(a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]))
}

/// Molality (mol H2SO4 per kg water) and mass fraction of an acid.
pub fn molality_of(h2so4_mol: f64, water_mol: f64) -> Result<f64, Error> {
    if !(h2so4_mol.is_finite() && h2so4_mol > 0.0 && water_mol.is_finite() && water_mol > 0.0) {
        return Err(Error::Input("an electrolyte needs both acid and water"));
    }
    Ok(h2so4_mol / (water_mol * WATER_KG_PER_MOL))
}

pub fn mass_fraction_of(h2so4_mol: f64, water_mol: f64) -> f64 {
    let acid = h2so4_mol * H2SO4_KG_PER_MOL;
    acid / (acid + water_mol * WATER_KG_PER_MOL)
}

/// Density at 20 C, g/mL, for a mass fraction.
pub fn density_20c(mass_fraction: f64) -> Result<f64, Error> {
    interpolate(&params()?.electrolyte.density_20c, mass_fraction)
        .ok_or(Error::Range("acid strength outside the density table"))
}

/// What a hydrometer reads in the acid at `temperature_k`: the density at 20 C over that of
/// water at 20 C, less Circular 92's slope for the warmth of the liquid.
pub fn hydrometer_reading(mass_fraction: f64, temperature_k: f64) -> Result<f64, Error> {
    let p = params()?;
    let table = &p.electrolyte.density_20c;
    let gravity = density_20c(mass_fraction)? / table[0][1];
    Ok(gravity - p.electrolyte.gravity_per_k * (temperature_k - 293.15))
}

/// Conductivity, S/m, at `temperature_k`.
pub fn conductivity_s_per_m(
    h2so4_mol: f64,
    water_mol: f64,
    temperature_k: f64,
) -> Result<f64, Error> {
    let p = params()?;
    let w = mass_fraction_of(h2so4_mol, water_mol);
    let density_kg_per_m3 = 1000.0 * density_20c(w)?;
    // mol of 1/2 H2SO4 per m3 of solution.
    let c = 2.0 * density_kg_per_m3 * w / H2SO4_KG_PER_MOL;
    let lambda = interpolate(&p.electrolyte.conductivity_18c, c)
        .ok_or(Error::Range("acid strength outside the conductivity table"))?;
    let kappa_18 = lambda * 1.0e-4 * c;
    Ok(kappa_18 * (1.0 + p.electrolyte.conductivity_per_k * (temperature_k - 291.15)))
}

/// The acid at a temperature: what is dissolved and the activities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcidState {
    pub molality: f64,
    pub mass_fraction: f64,
    pub m_h: f64,
    pub m_so4: f64,
    pub m_hso4: f64,
    pub a_h: f64,
    pub a_so4: f64,
    pub a_water: f64,
    pub ionic_strength: f64,
}

fn pitzer() -> Result<&'static PitzerDatabase, Error> {
    static P: OnceLock<Result<PitzerDatabase, String>> = OnceLock::new();
    P.get_or_init(|| PitzerDatabase::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| Error::Data(e.clone()))
}

/// Speciation and activities of `h2so4_mol` of acid in `water_mol` of water.
pub fn acid_state(h2so4_mol: f64, water_mol: f64, temperature_k: f64) -> Result<AcidState, Error> {
    let p = params()?;
    let v = &p.validity;
    if !(temperature_k >= v.minimum_k && temperature_k <= v.maximum_k) {
        return Err(Error::Range("temperature outside the accumulator's range"));
    }
    let m = molality_of(h2so4_mol, water_mol)?;
    if !(v.minimum_molality..=v.maximum_molality).contains(&m) {
        return Err(Error::Range(
            "acid strength outside the accumulator's range",
        ));
    }
    let t = Temperature(temperature_k);
    let e = &p.electrolyte;
    let log10_k_association = e.bisulfate_log10_k_association_25
        + e.bisulfate_enthalpy_j_per_mol / (GAS_CONSTANT * std::f64::consts::LN_10)
            * (1.0 / 298.15 - 1.0 / temperature_k);
    let k = 10f64.powf(-log10_k_association);
    let db = pitzer()?;
    let (mut g_h, mut g_so4, mut g_hso4) = (1.0_f64, 1.0_f64, 1.0_f64);
    let mut x = 0.5 * m;
    let mut last = None;
    for _ in 0..200 {
        // The bisulphate that makes (2m - x)(m - x) g_H g_SO4 = K x g_HSO4.
        let (mut lo, mut hi) = (1e-14 * m, m * (1.0 - 1e-14));
        for _ in 0..200 {
            x = 0.5 * (lo + hi);
            let f = (2.0 * m - x) * (m - x) * g_h * g_so4 / (x * g_hso4) - k;
            if f > 0.0 {
                lo = x;
            } else {
                hi = x;
            }
        }
        let molalities: BTreeMap<String, f64> = [
            ("H+".to_owned(), 2.0 * m - x),
            ("SO4^2-".to_owned(), m - x),
            ("HSO4-".to_owned(), x),
        ]
        .into_iter()
        .collect();
        let r = db
            .evaluate(&molalities, t)
            .map_err(|e| Error::Data(e.to_string()))?;
        let g = |name: &str| 10f64.powf(r.log10_gammas[name]);
        let next = (g("H+"), g("SO4^2-"), g("HSO4-"));
        let moved = (next.0 / g_h - 1.0)
            .abs()
            .max((next.1 / g_so4 - 1.0).abs())
            .max((next.2 / g_hso4 - 1.0).abs());
        // Damped fixed point.
        g_h = 0.5 * (g_h + next.0);
        g_so4 = 0.5 * (g_so4 + next.1);
        g_hso4 = 0.5 * (g_hso4 + next.2);
        last = Some(r);
        if moved < 1e-10 {
            break;
        }
    }
    let r = last.ok_or(Error::Data("no Pitzer result".into()))?;
    let (m_h, m_so4) = (2.0 * m - x, m - x);
    Ok(AcidState {
        molality: m,
        mass_fraction: mass_fraction_of(h2so4_mol, water_mol),
        m_h,
        m_so4,
        m_hso4: x,
        a_h: m_h * 10f64.powf(r.log10_gammas["H+"]),
        a_so4: m_so4 * 10f64.powf(r.log10_gammas["SO4^2-"]),
        a_water: r.water_activity,
        ionic_strength: r.ionic_strength,
    })
}

/// RT/F, V.
pub fn thermal_voltage(temperature_k: f64) -> f64 {
    GAS_CONSTANT * temperature_k / FARADAY_C_PER_MOL
}
