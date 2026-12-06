//! NUC1d: the external gamma dose a worker gets from a radioactive lot, and
//! the radon in a room.
//!
//! Gamma: the air kerma rate at a distance from a point source, from the
//! gamma lines of every nuclide of the lot (ENSDF intensities in
//! `data/nuclear/radiation.toml`) and the mass energy-absorption
//! coefficient of air (Hubbell 1969, `data/nuclear/air-photon.toml`):
//! K = sum_i A_i sum_lines y E (mu_en/rho)(E) / (4 pi r^2). One sievert is
//! taken as one gray of photons (the radiation weighting factor of photons is
//! 1; no tissue model, no organ doses) [simplification]. The source is a
//! point with no shielding or self-absorption and no attenuation in the air
//! [simplification: the lot's size and its container are not modelled, so
//! the dose is an upper bound for a distance larger than the lot]. Lines
//! below 10 keV are not counted (the air table starts there; they are
//! absorbed in the lot and its wrapping). Alpha and beta radiation and the
//! decay products of radon in the lungs are not counted: no internal dose.
//!
//! NUC1f: a flat shield between the source and the worker transmits
//! B exp(-mu x) of each line, with mu of the shield material (Hubbell 1969,
//! `data/nuclear/shield-photon.toml`) and the build-up of the scattered photons
//! taken as B = 1 + mu x [provisional: the published build-up tables (NYO-3075)
//! were not read; for lead this is on the high side, for thick water or concrete
//! it can be low].
//!
//! Radon: only a concentration, from the release rate and the air exchange of
//! the room [simplification]; no dose is made from it.
//!
//! No health model: the numbers are doses (mSv) against a stated, hypothetical
//! limit; no disease is made from them.

use super::radiation::RadiationTable;
use super::{NuclearError, NuclideInventory, NuclideTable};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// 1 MeV in J.
const MEV_J: f64 = 1.602_176_634e-13;
/// cm2/g to m2/kg.
const CM2_PER_G: f64 = 0.1;
/// Nearest distance accepted, m (the source is a point; closer is not
/// meaningful).
pub const MIN_DISTANCE_M: f64 = 0.05;
/// Lowest photon energy counted, MeV.
const MIN_PHOTON_MEV: f64 = 0.010;

/// A shield material of NUC1f.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShieldMaterial {
    Lead,
    Water,
    Concrete,
}

impl ShieldMaterial {
    pub const ALL: [Self; 3] = [Self::Lead, Self::Water, Self::Concrete];

    pub fn code(self) -> &'static str {
        match self {
            Self::Lead => "lead",
            Self::Water => "water",
            Self::Concrete => "concrete",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.code() == code)
    }

    pub fn density_kg_m3(self) -> Result<f64, NuclearError> {
        Ok(self.table()?.density_g_cm3 * 1000.0)
    }

    /// Mass attenuation coefficient, cm2/g, by log-log interpolation
    /// (10 keV to 10 MeV; at an absorption edge the lower side).
    pub fn mass_attenuation(self, e_mev: f64) -> Result<f64, NuclearError> {
        let rows = &self.table()?.rows;
        let (lo, hi) = (rows[0][0], rows[rows.len() - 1][0]);
        if !(e_mev.is_finite() && e_mev >= lo && e_mev <= hi) {
            return Err(NuclearError::InvalidAmount);
        }
        let i = rows.partition_point(|r| r[0] < e_mev).max(1);
        let (a, b) = (rows[i - 1], rows[i]);
        let f = (e_mev / a[0]).ln() / (b[0] / a[0]).ln();
        Ok((a[1].ln() + f * (b[1].ln() - a[1].ln())).exp())
    }

    fn table(self) -> Result<&'static MaterialTable, NuclearError> {
        static T: OnceLock<Option<ShieldTables>> = OnceLock::new();
        let t = T
            .get_or_init(|| {
                toml::from_str::<ShieldTables>(include_str!(
                    "../../../../data/nuclear/shield-photon.toml"
                ))
                .ok()
                .filter(ShieldTables::valid)
            })
            .as_ref()
            .ok_or(NuclearError::InvalidAmount)?;
        Ok(match self {
            Self::Lead => &t.lead,
            Self::Water => &t.water,
            Self::Concrete => &t.concrete,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MaterialTable {
    density_g_cm3: f64,
    rows: Vec<[f64; 2]>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ShieldTables {
    schema_version: u32,
    source: String,
    accessed: String,
    lead: MaterialTable,
    water: MaterialTable,
    concrete: MaterialTable,
}

impl ShieldTables {
    fn valid(&self) -> bool {
        self.schema_version == 1
            && !self.source.is_empty()
            && !self.accessed.is_empty()
            && [&self.lead, &self.water, &self.concrete].iter().all(|m| {
                m.density_g_cm3 > 0.0
                    && m.rows.len() >= 2
                    && m.rows.iter().all(|r| r[0] > 0.0 && r[1] > 0.0)
                    && m.rows.windows(2).all(|w| w[0][0] <= w[1][0])
            })
    }
}

/// A flat shield of one material.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shield {
    pub material: ShieldMaterial,
    pub thickness_cm: f64,
}

impl Shield {
    /// The share of the dose of a photon of `e_mev` that gets through, with the
    /// build-up: (1 + mu x) exp(-mu x).
    pub fn transmission(&self, e_mev: f64) -> Result<f64, NuclearError> {
        if !(self.thickness_cm.is_finite() && self.thickness_cm >= 0.0) {
            return Err(NuclearError::InvalidAmount);
        }
        let mu_x = self.material.mass_attenuation(e_mev)?
            * (self.material.density_kg_m3()? / 1000.0)
            * self.thickness_cm;
        Ok((1.0 + mu_x) * (-mu_x).exp())
    }
}

/// Air kerma rate (Gy/s, taken as Sv/s) at `distance_m` from a point source
/// holding `inv`.
pub fn gamma_air_kerma_rate(
    inv: &NuclideInventory,
    table: &NuclideTable,
    rad: &RadiationTable,
    distance_m: f64,
) -> Result<f64, NuclearError> {
    shielded_air_kerma_rate(inv, table, rad, distance_m, None)
}

/// The same behind `shield`.
pub fn shielded_air_kerma_rate(
    inv: &NuclideInventory,
    table: &NuclideTable,
    rad: &RadiationTable,
    distance_m: f64,
    shield: Option<Shield>,
) -> Result<f64, NuclearError> {
    if !(distance_m.is_finite() && distance_m >= MIN_DISTANCE_M) {
        return Err(NuclearError::InvalidAmount);
    }
    let mut per_area = 0.0;
    for (id, _) in inv.iter() {
        let Some(r) = rad.get(id) else { continue };
        let a = inv.activity_bq(table, id)?;
        if a <= 0.0 {
            continue;
        }
        for line in &r.gamma {
            let e_mev = line.energy_kev / 1000.0;
            if e_mev < MIN_PHOTON_MEV {
                continue;
            }
            let (_, mu_en) = rad.air_coefficients(e_mev)?;
            let through = match shield {
                Some(s) => s.transmission(e_mev)?,
                None => 1.0,
            };
            per_area += a * line.percent / 100.0 * e_mev * MEV_J * mu_en * CM2_PER_G * through;
        }
    }
    Ok(per_area / (4.0 * std::f64::consts::PI * distance_m * distance_m))
}

/// The dose rate in mSv per hour at `distance_m`.
pub fn gamma_dose_rate_msv_per_h(
    inv: &NuclideInventory,
    table: &NuclideTable,
    rad: &RadiationTable,
    distance_m: f64,
) -> Result<f64, NuclearError> {
    Ok(gamma_air_kerma_rate(inv, table, rad, distance_m)? * 3600.0 * 1000.0)
}

/// The dose rate in mSv per hour at `distance_m` behind `shield`.
pub fn shielded_dose_rate_msv_per_h(
    inv: &NuclideInventory,
    table: &NuclideTable,
    rad: &RadiationTable,
    distance_m: f64,
    shield: Option<Shield>,
) -> Result<f64, NuclearError> {
    Ok(shielded_air_kerma_rate(inv, table, rad, distance_m, shield)? * 3600.0 * 1000.0)
}

/// Steady radon activity concentration in a room, Bq/m3: `atoms` of a radon
/// isotope (decay constant `lambda_per_s`) reach the room evenly over
/// `release_s`, the room holds `room_m3` and its air is changed `per_hour`
/// times an hour. The balance is dN/dt = E - (v + lambda) N, so the activity
/// concentration is lambda E / (V (v + lambda)) [simplification: the air of the
/// room is one well-mixed volume; no decay products, no dose from them].
pub fn radon_concentration_bq_per_m3(
    atoms: f64,
    release_s: f64,
    lambda_per_s: f64,
    room_m3: f64,
    per_hour: f64,
) -> Result<f64, NuclearError> {
    if !(atoms.is_finite()
        && atoms >= 0.0
        && release_s.is_finite()
        && release_s > 0.0
        && lambda_per_s.is_finite()
        && lambda_per_s > 0.0
        && room_m3.is_finite()
        && room_m3 > 0.0
        && per_hour.is_finite()
        && per_hour > 0.0)
    {
        return Err(NuclearError::InvalidAmount);
    }
    let v = per_hour / 3600.0;
    let e = atoms / release_s;
    Ok(lambda_per_s * e / (room_m3 * (v + lambda_per_s)))
}

/// The hypothetical annual limit used for the works' dose records, mSv
/// [provisional: a stated hypothesis for a world whose people are not
/// Earth's; the figure is the ICRP occupational average of 20 mSv a year].
pub const ANNUAL_LIMIT_MSV: f64 = 20.0;
