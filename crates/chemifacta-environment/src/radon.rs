//! ENV2 (docs/process/ENV2.md): radon-222 in the air of a region.
//!
//! The air model has no stock of air: a plume is a steady daily-rate
//! diagnostic. Radon follows the same rule, but its amounts do not fit the
//! integer micrograms of a [`crate::Stock`] (a tonne of uranium ore makes about
//! 10^12 atoms of Rn-222 a day, 4×10^-4 µg), so the day's radon is counted in
//! whole atoms in a ledger of its own:
//!
//! `received = decayed + exported`, exactly, in atoms.
//!
//! [simplification] A day's radon crosses the model's range (the air model's
//! `maximum_distance_m`) at the wind's speed; the share that decays on the way
//! (`1 - exp(-lambda * range / speed)`, 5 % for 50 km at 2 m/s) is `decayed`
//! (it becomes polonium and, within hours, lead-210, which this model does not
//! follow); the rest leaves the region (`exported`) and is not followed there.
//! The decay of the radon still in the ground's lots is the lots' own (NUC1d).
//! The ground concentration downwind is the air model's reflected Gaussian
//! with the decay of the way, a daily-rate diagnostic like the others.

use crate::{AirModel, Error, Point, Result, ensure};
use chemifacta_core::nuclear::NuclideTable;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// The nuclide of the radon the model carries.
pub const RADON_ID: &str = "Rn-222";

/// Radon-222 that a place gave to the air on a day, whole atoms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadonEmission {
    pub day: u64,
    pub facility_id: u64,
    pub port: String,
    pub position: Point,
    pub atoms: u128,
}

/// Radon the environment has received, in atoms.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadonLedger {
    pub received: u128,
    /// Decayed within the model's range (the atoms became polonium and lead).
    pub decayed: u128,
    /// Left the region as radon.
    pub exported: u128,
}

impl RadonLedger {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Every atom received is accounted for.
    pub fn balanced(&self) -> bool {
        self.decayed.checked_add(self.exported) == Some(self.received)
    }
}

/// Decay constant of Rn-222, 1/s, from the nuclide table (NUBASE2020).
pub fn radon_decay_constant() -> Result<f64> {
    static LAMBDA: OnceLock<std::result::Result<f64, String>> = OnceLock::new();
    LAMBDA
        .get_or_init(|| {
            let table = NuclideTable::builtin().map_err(|e| e.to_string())?;
            table
                .get(RADON_ID)
                .map_err(|e| e.to_string())?
                .decay_constant()
                .ok_or_else(|| "Rn-222 is stable".to_string())
        })
        .clone()
        .map_err(Error::Invalid)
}

impl AirModel {
    /// Share of a day's radon that decays before it has crossed the range.
    pub fn radon_range_decay_fraction(&self) -> Result<f64> {
        self.validate()?;
        let seconds = self.maximum_distance_m / self.speed();
        let fraction = -(-radon_decay_constant()? * seconds).exp_m1();
        ensure(
            fraction.is_finite() && (0.0..1.0).contains(&fraction),
            "radon decay fraction",
        )?;
        Ok(fraction)
    }

    /// Splits `atoms` into those that decay within the range and those that
    /// leave (the remainder of the rounding leaves).
    pub fn radon_split(&self, atoms: u128) -> Result<(u128, u128)> {
        let decayed = ((atoms as f64) * self.radon_range_decay_fraction()?).floor() as u128;
        let decayed = decayed.min(atoms);
        Ok((decayed, atoms - decayed))
    }

    /// Radon in the air at the ground of `receptor`, Bq/m³, a steady rate of
    /// the day's sources (the plume's reflected Gaussian at ground level with
    /// the decay of the way). None: no source is within the model's range.
    pub fn radon_ground_bq_m3(
        &self,
        sources: &[RadonEmission],
        receptor: Point,
    ) -> Result<Option<f64>> {
        self.validate()?;
        let lambda = radon_decay_constant()?;
        let mut any = false;
        let mut bq = 0.0;
        for s in sources {
            let dx = receptor.x_m as f64 - s.position.x_m as f64;
            let dz = receptor.z_m as f64 - s.position.z_m as f64;
            let speed = self.speed();
            let x = (dx * self.wind_x_m_s + dz * self.wind_z_m_s) / speed;
            let y = (-dx * self.wind_z_m_s + dz * self.wind_x_m_s) / speed;
            if x < self.minimum_distance_m || x > self.maximum_distance_m {
                continue;
            }
            any = true;
            let sy = self.sigma_y_intercept_m + self.sigma_y_slope * x;
            let sz = self.sigma_z_intercept_m + self.sigma_z_slope * x;
            let atoms_per_s = s.atoms as f64 / 86_400.0;
            let per_m3 = atoms_per_s / (std::f64::consts::PI * speed * sy * sz)
                * (-0.5 * (y / sy).powi(2) - lambda * x / speed).exp();
            bq += lambda * per_m3;
        }
        ensure(bq.is_finite(), "radon concentration overflow")?;
        Ok(any.then_some(bq))
    }
}

/// The saved form of the radon state: the ledger and the last day's sources,
/// atoms as decimal text (JSON numbers do not hold 128 bits).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackedRadon {
    pub ledger: [String; 3],
    pub last: Vec<(u64, String, i64, i64, String)>,
}

impl PackedRadon {
    pub(crate) fn pack(ledger: &RadonLedger, last: &[RadonEmission]) -> Option<Self> {
        if ledger.is_empty() && last.is_empty() {
            return None;
        }
        Some(Self {
            ledger: [
                ledger.received.to_string(),
                ledger.decayed.to_string(),
                ledger.exported.to_string(),
            ],
            last: last
                .iter()
                .map(|e| {
                    (
                        e.facility_id,
                        e.port.clone(),
                        e.position.x_m,
                        e.position.z_m,
                        e.atoms.to_string(),
                    )
                })
                .collect(),
        })
    }

    /// `day` is the environment's day (the last emissions are of that day).
    pub(crate) fn unpack(self, day: u64) -> Result<(RadonLedger, Vec<RadonEmission>)> {
        let number = |text: &str| -> Result<u128> {
            let n: u128 = text
                .parse()
                .map_err(|_| Error::Invalid("packed radon number".into()))?;
            ensure(n.to_string() == text, "noncanonical packed radon number")?;
            Ok(n)
        };
        let ledger = RadonLedger {
            received: number(&self.ledger[0])?,
            decayed: number(&self.ledger[1])?,
            exported: number(&self.ledger[2])?,
        };
        ensure(ledger.balanced(), "radon ledger balance")?;
        let mut last = Vec::with_capacity(self.last.len());
        for (facility_id, port, x_m, z_m, atoms) in self.last {
            last.push(RadonEmission {
                day,
                facility_id,
                port,
                position: Point { x_m, z_m },
                atoms: number(&atoms)?,
            });
        }
        Ok((ledger, last))
    }
}
