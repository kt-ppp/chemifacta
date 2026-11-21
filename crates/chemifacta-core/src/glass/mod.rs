//! CER1b-1 soda-lime glass (docs/process/CER1b-1.md, CER1a decision 2 case
//! A, docs/design/cer1-ceramics.md decision 2): the batch of sand, soda ash,
//! limestone and cullet; the decomposition of its carbonates (CO2; heat from
//! USGS B2131); whether it melts (the Na2O-CaO-SiO2 liquidus of USGS PP440-L,
//! interpolated between its points; outside them not judged); the viscosity
//! (CER1b-1.2, GLASSVISC1a: the NBS Standard Sample 710 curve, Bornhoeft and
//! Brueckner's CaO series and the high-temperature triangles with Jin's
//! glasses; Lyon 1974 is on hold and not in the build); forming, annealing
//! and what can be seen of the glass.
//!
//! Lots are the metallurgy lots (`metallurgy::lot::Lot`); a melt or a glass
//! carries its history in `Lot::glass`. True compositions and model results
//! are backend values: the laboratory shows only the appearance.

pub mod liquidus;
pub mod lots;
pub mod lyon;
pub mod model;
pub mod params;
pub mod viscosity;

pub use crate::metallurgy::Error;

/// Oxide masses of a glass or of a batch counted on the oxide basis (any
/// unit; shares are taken of their sum). `other` is everything outside the
/// listed oxides (the unresolved remainder of an ash, Sb2O3, ...).
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Oxides {
    pub sio2: f64,
    pub na2o: f64,
    pub k2o: f64,
    pub cao: f64,
    pub mgo: f64,
    pub al2o3: f64,
    pub fe2o3: f64,
    pub bao: f64,
    pub b2o3: f64,
    pub li2o: f64,
    pub f2: f64,
    pub other: f64,
}

impl Oxides {
    pub fn total(&self) -> f64 {
        self.sio2
            + self.na2o
            + self.k2o
            + self.cao
            + self.mgo
            + self.al2o3
            + self.fe2o3
            + self.bao
            + self.b2o3
            + self.li2o
            + self.f2
            + self.other
    }

    /// The same composition as mass % (sums to 100).
    pub fn percent(&self) -> Result<Self, Error> {
        let t = self.total();
        let parts = [
            self.sio2, self.na2o, self.k2o, self.cao, self.mgo, self.al2o3, self.fe2o3, self.bao,
            self.b2o3, self.li2o, self.f2, self.other,
        ];
        if !(t.is_finite() && t > 0.0) || parts.iter().any(|x| !(x.is_finite() && *x >= 0.0)) {
            return Err(Error::Input(
                "oxide masses must be finite, nonnegative, not all zero",
            ));
        }
        let k = 100.0 / t;
        Ok(Self {
            sio2: self.sio2 * k,
            na2o: self.na2o * k,
            k2o: self.k2o * k,
            cao: self.cao * k,
            mgo: self.mgo * k,
            al2o3: self.al2o3 * k,
            fe2o3: self.fe2o3 * k,
            bao: self.bao * k,
            b2o3: self.b2o3 * k,
            li2o: self.li2o * k,
            f2: self.f2 * k,
            other: self.other * k,
        })
    }
}
