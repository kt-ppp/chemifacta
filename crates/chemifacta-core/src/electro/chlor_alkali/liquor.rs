//! One compartment's liquor: sodium chloride, sodium hydroxide, a little free
//! acid and chlorate in water, with undissolved salt. Anything else is outside
//! the model and refused. Chlorate counts as chloride for the activities, the
//! conductivity and the volume [simplification]; it does not enter the salt's
//! ion product.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{CHLORATE_RECORD, MAGNETITE_RECORD, SALT_RECORD, params::molar_mass};
use crate::{
    brine_data::BrineDatabase,
    electro::{
        CL_MINUS_RECORD, Error, GRAPHITE_RECORD, H_PLUS_RECORD, NA_PLUS_RECORD, OH_MINUS_RECORD,
        WATER_RECORD,
    },
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
    pitzer::PitzerDatabase,
    units::Temperature,
};

const OUTSIDE: Error = Error::Range(
    "the diaphragm cell model holds only sodium chloride and sodium hydroxide liquors",
);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Liquor {
    pub water_mol: f64,
    pub na_mol: f64,
    pub cl_mol: f64,
    pub oh_mol: f64,
    pub h_mol: f64,
    pub chlorate_mol: f64,
    pub salt_solid_mol: f64,
}

/// Anode crumbs lying in the anode box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Sludge {
    pub carbon_mol: f64,
    pub magnetite_mol: f64,
}

impl Sludge {
    pub fn is_empty(&self) -> bool {
        self.carbon_mol <= 0.0 && self.magnetite_mol <= 0.0
    }

    pub(crate) fn compact(&mut self) {
        self.carbon_mol = self.carbon_mol.max(0.0);
        self.magnetite_mol = self.magnetite_mol.max(0.0);
    }
}

impl Liquor {
    /// Read a brine, catholyte, anolyte or solid salt lot.
    pub fn from_lot(lot: &Lot, elements: &ElementTable) -> Result<(Self, Sludge), Error> {
        lot.validate(elements)?;
        let mut l = Self::default();
        let mut sludge = Sludge::default();
        for c in &lot.components {
            let Component::Chemical {
                record,
                formula,
                phase,
                mol,
            } = c
            else {
                return Err(OUTSIDE);
            };
            let slot = match (record.as_str(), formula.as_str(), phase.as_str()) {
                (WATER_RECORD, "H2O", "l") => &mut l.water_mol,
                (NA_PLUS_RECORD, "Na+", "aq") => &mut l.na_mol,
                (CL_MINUS_RECORD, "Cl-", "aq") => &mut l.cl_mol,
                (OH_MINUS_RECORD, "OH-", "aq") => &mut l.oh_mol,
                (H_PLUS_RECORD, "H+", "aq") => &mut l.h_mol,
                (CHLORATE_RECORD, "ClO3-", "aq") => &mut l.chlorate_mol,
                (SALT_RECORD, "NaCl", "s") => &mut l.salt_solid_mol,
                (GRAPHITE_RECORD, "C", "s") => &mut sludge.carbon_mol,
                (MAGNETITE_RECORD, "Fe3O4", "s") => &mut sludge.magnetite_mol,
                _ => return Err(OUTSIDE),
            };
            *slot += mol;
        }
        let charge = l.na_mol + l.h_mol - l.cl_mol - l.oh_mol - l.chlorate_mol;
        if charge.abs() > 1e-9 * l.na_mol.max(1.0) {
            return Err(Error::Input("the liquor is not electrically neutral"));
        }
        Ok((l, sludge))
    }

    pub fn water_kg(&self) -> f64 {
        molar_mass("H2O").map_or(0.0, |m| m * self.water_mol)
    }

    pub fn components(&self, sludge: &Sludge) -> Vec<Component> {
        [
            (WATER_RECORD, "H2O", "l", self.water_mol),
            (NA_PLUS_RECORD, "Na+", "aq", self.na_mol),
            (CL_MINUS_RECORD, "Cl-", "aq", self.cl_mol),
            (OH_MINUS_RECORD, "OH-", "aq", self.oh_mol),
            (H_PLUS_RECORD, "H+", "aq", self.h_mol),
            (CHLORATE_RECORD, "ClO3-", "aq", self.chlorate_mol),
            (SALT_RECORD, "NaCl", "s", self.salt_solid_mol),
            (GRAPHITE_RECORD, "C", "s", sludge.carbon_mol),
            (MAGNETITE_RECORD, "Fe3O4", "s", sludge.magnetite_mol),
        ]
        .into_iter()
        .filter(|x| x.3 > 0.0)
        .map(|(record, formula, phase, mol)| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol,
        })
        .collect()
    }

    pub fn lot(&self, material: &str, origin: &str, sludge: &Sludge) -> Lot {
        Lot::new(material, origin, self.components(sludge))
    }
}

fn halite_log10_k(temperature_k: f64) -> Result<f64, Error> {
    static D: OnceLock<Result<BrineDatabase, Error>> = OnceLock::new();
    D.get_or_init(|| BrineDatabase::builtin().map_err(|e| Error::Data(e.to_string())))
        .as_ref()
        .map_err(Clone::clone)?
        .log10_k("halite", Temperature(temperature_k))
        .map_err(|_| Error::Range("temperature outside the salt solubility data"))
}

/// `log10(a_Na a_Cl) - log10 K` with `x` mol more salt dissolved.
fn salt_index(l: &Liquor, x: f64, temperature_k: f64, log_k: f64) -> Result<f64, Error> {
    let w = l.water_kg();
    let m_na = (l.na_mol + x) / w;
    let m_cl = (l.cl_mol + x) / w;
    let mut m = BTreeMap::new();
    m.insert("Na+".to_owned(), m_na);
    m.insert("Cl-".to_owned(), (l.cl_mol + l.chlorate_mol + x) / w);
    m.insert("OH-".to_owned(), l.oh_mol / w);
    if l.h_mol > 0.0 {
        m.insert("H+".to_owned(), l.h_mol / w);
    }
    let r = PitzerDatabase::builtin()
        .map_err(|e| Error::Data(e.to_string()))?
        .evaluate_without_missing(&m, Temperature(temperature_k))
        .map_err(|_| Error::Range("liquor outside the Pitzer activity range"))?;
    let lg = |s: &str| r.log10_gammas.get(s).copied().unwrap_or(0.0);
    Ok(m_na.max(1e-300).log10() + m_cl.max(1e-300).log10() + lg("Na+") + lg("Cl-") - log_k)
}

/// Highest ionic strength tried while dissolving (the Pitzer limit is 12).
const DISSOLVING_LIMIT_MOL_PER_KG: f64 = 11.9;

/// Bring the liquor and its solid salt to equilibrium: dissolve while below
/// saturation and salt is left, salt out when above.
pub(crate) fn settle_salt(l: &mut Liquor, temperature_k: f64) -> Result<(), Error> {
    let w = l.water_kg();
    if w.is_nan() || w <= 0.0 {
        return Ok(());
    }
    let log_k = halite_log10_k(temperature_k)?;
    let f = |x: f64| salt_index(l, x, temperature_k, log_k);
    let room = DISSOLVING_LIMIT_MOL_PER_KG * w - l.na_mol - l.h_mol;
    let top = l.salt_solid_mol.min(room.max(0.0));
    let at_zero = if l.na_mol > 0.0 && l.cl_mol > 0.0 && room > 0.0 {
        f(0.0)?
    } else if room <= 0.0 {
        1.0
    } else {
        -1.0
    };
    let x = if at_zero.abs() <= 1e-10 {
        0.0
    } else if at_zero > 0.0 {
        let low = -l.na_mol.min(l.cl_mol) * (1.0 - 1e-9);
        let high = if room <= 0.0 { room } else { 0.0 };
        root(f, low.min(high), high)?
    } else if top > 0.0 {
        if f(top)? <= 0.0 {
            if top < l.salt_solid_mol {
                return Err(Error::Range("liquor outside the Pitzer activity range"));
            }
            top
        } else {
            root(f, 0.0, top)?
        }
    } else {
        0.0
    };
    l.na_mol += x;
    l.cl_mol += x;
    l.salt_solid_mol = (l.salt_solid_mol - x).max(0.0);
    Ok(())
}

/// The root of an increasing function between `a` (negative) and `b`
/// (positive) by the Illinois method.
fn root(f: impl Fn(f64) -> Result<f64, Error>, a: f64, b: f64) -> Result<f64, Error> {
    let (mut a, mut b) = (a, b);
    let mut fa = f(a)?;
    let mut fb = f(b)?;
    if fa >= 0.0 {
        return Ok(a);
    }
    if fb <= 0.0 {
        return Ok(b);
    }
    for _ in 0..200 {
        let c = b - fb * (b - a) / (fb - fa);
        let fc = f(c)?;
        if fc.abs() <= 1e-10 || (b - a).abs() <= 1e-13 * b.abs().max(1.0) {
            return Ok(c);
        }
        if fc * fb < 0.0 {
            a = b;
            fa = fb;
        } else {
            fa *= 0.5;
        }
        b = c;
        fb = fc;
    }
    Err(Error::Solve("the salt equilibrium did not converge"))
}
