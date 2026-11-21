//! CER1b-1.2: Lyon (1974, NBS) viscosity factors, ON HOLD. The ledger keeps
//! `nbs-lyon-1974` as on_hold (the terms of use could not be confirmed;
//! docs/process/GLASSVISC1a.md), so none of his numbers are in the game's
//! data or build: [`Lyon::from_toml`] reads them from text the caller gives
//! (the core tests read their fixture). The game's viscosity
//! ([`super::viscosity::viscosity`]) never uses this module.
//!
//! The method, if the factors are ever cleared: log10 viscosity (poise) at
//! the tabulated temperatures from the composition (Table 1, components in
//! units of 10 wt %), the Fulcher equation through 700, 900 and 1300 C
//! (Appendix B), only inside the suggested limits (Table 3).

use serde::Deserialize;

use super::{Error, Oxides, viscosity::Fulcher};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    sources: Vec<SourceRef>,
    lyon: Row,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceRef {
    id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    permission: String,
    unmodelled_max_percent: f64,
    locator: String,
    temperatures_c: Vec<f64>,
    standard_error: Vec<f64>,
    glasses: Vec<u32>,
    fulcher_c: [f64; 3],
    factors: Factors,
    minor: Minor,
    limits: Limits,
}

/// Table 1 rows b1-b14, one value per temperature.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Factors {
    pub intercept: Vec<f64>,
    pub na2o: Vec<f64>,
    pub k2o: Vec<f64>,
    pub cao: Vec<f64>,
    pub mgo: Vec<f64>,
    pub al2o3: Vec<f64>,
    pub sqrt_na2o_k2o: Vec<f64>,
    pub na2o_cao: Vec<f64>,
    pub na2o_mgo: Vec<f64>,
    pub k2o_cao: Vec<f64>,
    pub k2o_mgo: Vec<f64>,
    pub cao_mgo: Vec<f64>,
    pub cao_squared: Vec<f64>,
    pub mgo_squared: Vec<f64>,
}

/// Table 1, minor components (700-1300 C).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Minor {
    pub temperatures_c: Vec<f64>,
    pub bao_ro: Vec<f64>,
    pub li2o: Vec<f64>,
    pub li2o_ro: Vec<f64>,
    pub b2o3: Vec<f64>,
    pub b2o3_ro: Vec<f64>,
    pub f2: Vec<f64>,
}

/// Table 3, wt % [lower, upper].
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub sio2: [f64; 2],
    pub na2o: [f64; 2],
    pub cao: [f64; 2],
    pub mgo: [f64; 2],
    pub cao_mgo: [f64; 2],
    pub k2o: [f64; 2],
    pub al2o3: [f64; 2],
    pub bao: [f64; 2],
    pub b2o3: [f64; 2],
    pub li2o: [f64; 2],
    pub f2: [f64; 2],
}

/// Lyon's factors, checked.
#[derive(Debug, Clone)]
pub struct Lyon {
    /// The permission the text states (must equal the ledger's).
    pub permission: crate::ledger::Permission,
    pub temperatures_c: Vec<f64>,
    pub standard_error: Vec<f64>,
    pub fulcher_c: [f64; 3],
    pub factors: Factors,
    pub minor: Minor,
    pub limits: Limits,
    pub unmodelled_max_percent: f64,
    na2o_kg_per_mol: f64,
    k2o_kg_per_mol: f64,
}

pub const SOURCE_ID: &str = "nbs-lyon-1974";

impl Lyon {
    /// Parse and check Lyon's factors from a TOML text. Its `permission`
    /// must equal the ledger's for `nbs-lyon-1974`.
    pub fn from_toml(text: &str) -> Result<Self, Error> {
        use crate::ledger::Permission;
        let f: File = toml::from_str(text).map_err(|e| Error::Data(e.to_string()))?;
        let bad = |what: &str| Error::Data(format!("Lyon factors: {what}"));
        if f.schema_version != 1 || f.sources.len() != 1 || f.sources[0].id != SOURCE_ID {
            return Err(bad("header"));
        }
        let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let permission = ledger
            .sources()
            .find(|x| x.id == SOURCE_ID)
            .map(|x| x.permission)
            .ok_or_else(|| bad("ledger source"))?;
        let stated = match f.lyon.permission.as_str() {
            "cleared" => Permission::Cleared,
            "on_hold" => Permission::OnHold,
            "unconfirmed" => Permission::Unconfirmed,
            _ => return Err(bad("permission")),
        };
        if stated != permission {
            return Err(bad("permission differs from the ledger"));
        }
        let l = f.lyon;
        let n = l.temperatures_c.len();
        let fa = &l.factors;
        let rows = [
            &fa.intercept,
            &fa.na2o,
            &fa.k2o,
            &fa.cao,
            &fa.mgo,
            &fa.al2o3,
            &fa.sqrt_na2o_k2o,
            &fa.na2o_cao,
            &fa.na2o_mgo,
            &fa.k2o_cao,
            &fa.k2o_mgo,
            &fa.cao_mgo,
            &fa.cao_squared,
            &fa.mgo_squared,
        ];
        let mi = &l.minor;
        let minor_rows = [
            &mi.bao_ro,
            &mi.li2o,
            &mi.li2o_ro,
            &mi.b2o3,
            &mi.b2o3_ro,
            &mi.f2,
        ];
        if l.locator.is_empty()
            || n != 8
            || l.standard_error.len() != n
            || l.glasses.len() != n
            || l.temperatures_c.windows(2).any(|w| w[1] <= w[0])
            || rows.iter().any(|r| r.len() != n)
            || mi.temperatures_c.as_slice() != &l.temperatures_c[1..]
            || minor_rows.iter().any(|r| r.len() != n - 1)
            || l.fulcher_c.iter().any(|t| !mi.temperatures_c.contains(t))
            || !(l.unmodelled_max_percent >= 0.0 && l.unmodelled_max_percent < 100.0)
        {
            return Err(bad("table shape"));
        }
        let elements =
            crate::element::ElementTable::builtin().map_err(|e| Error::Data(e.to_string()))?;
        Ok(Self {
            permission,
            temperatures_c: l.temperatures_c,
            standard_error: l.standard_error,
            fulcher_c: l.fulcher_c,
            factors: l.factors,
            minor: l.minor,
            limits: l.limits,
            unmodelled_max_percent: l.unmodelled_max_percent,
            na2o_kg_per_mol: crate::metallurgy::lot::species_molar_mass_formula("Na2O", &elements)?,
            k2o_kg_per_mol: crate::metallurgy::lot::species_molar_mass_formula("K2O", &elements)?,
        })
    }

    /// log10 viscosity (poise) at the `index`-th tabulated temperature
    /// (0 = 600 C ... 7 = 1300 C), composition in wt % of the glass. The
    /// minor terms have no 600 C factors (index 0 takes none).
    pub fn at_node(&self, c: &Oxides, index: usize) -> Result<f64, Error> {
        if index >= self.temperatures_c.len() {
            return Err(Error::Input("Lyon temperature index"));
        }
        let x = |w: f64| w / 10.0;
        let (na, k, ca, mg, al) = (x(c.na2o), x(c.k2o), x(c.cao), x(c.mgo), x(c.al2o3));
        let (ba, bo, li, f2) = (x(c.bao), x(c.b2o3), x(c.li2o), x(c.f2));
        // Footnote 1 and Appendix B: the equimolecular Na2O.K2O that the
        // two alkalis could form, in the same 10 wt % units, under a root.
        let (mn, mk) = (self.na2o_kg_per_mol, self.k2o_kg_per_mol);
        let pair = (na / mn).min(k / mk) * (mn + mk);
        let f = &self.factors;
        let i = index;
        let mut sum = f.intercept[i]
            + f.na2o[i] * na
            + f.k2o[i] * k
            + f.cao[i] * ca
            + f.mgo[i] * mg
            + f.al2o3[i] * al
            + f.sqrt_na2o_k2o[i] * pair.sqrt()
            + f.na2o_cao[i] * na * ca
            + f.na2o_mgo[i] * na * mg
            + f.k2o_cao[i] * k * ca
            + f.k2o_mgo[i] * k * mg
            + f.cao_mgo[i] * ca * mg
            + f.cao_squared[i] * ca * ca
            + f.mgo_squared[i] * mg * mg;
        if i > 0 {
            let m = &self.minor;
            let j = i - 1;
            sum += m.bao_ro[j] * ba * (ca + mg)
                + m.li2o[j] * li
                + m.li2o_ro[j] * li * (ca + mg + ba)
                + m.b2o3[j] * bo
                + m.b2o3_ro[j] * bo * (ca + mg + ba)
                + m.f2[j] * f2;
        } else if ba + bo + li + f2 > 0.0 {
            return Err(Error::Range(
                "Lyon prints no 600 C factors for minor oxides",
            ));
        }
        Ok(sum)
    }

    /// The Fulcher curve of a composition (wt %) through 700, 900 and
    /// 1300 C (Appendix B).
    pub fn fulcher(&self, c: &Oxides) -> Result<Fulcher, Error> {
        let mut points = [(0.0, 0.0); 3];
        for (p, t) in points.iter_mut().zip(self.fulcher_c) {
            let i = self
                .temperatures_c
                .iter()
                .position(|x| *x == t)
                .ok_or(Error::Data("Lyon Fulcher point".into()))?;
            *p = (t, self.at_node(c, i)?);
        }
        Fulcher::through(points)
    }

    /// Inside the Table 3 limits (wt %), with the uncovered oxides at most
    /// their provisional share.
    pub fn within(&self, c: &Oxides) -> Result<bool, Error> {
        let p = c.percent()?;
        let l = &self.limits;
        let inside = |x: f64, r: [f64; 2]| x >= r[0] - 1e-9 && x <= r[1] + 1e-9;
        let uncovered = p.fe2o3 + p.other;
        Ok(inside(p.sio2, l.sio2)
            && inside(p.na2o, l.na2o)
            && inside(p.cao, l.cao)
            && inside(p.mgo, l.mgo)
            && inside(p.cao + p.mgo, l.cao_mgo)
            && inside(p.k2o, l.k2o)
            && inside(p.al2o3, l.al2o3)
            && inside(p.bao, l.bao)
            && inside(p.b2o3, l.b2o3)
            && inside(p.li2o, l.li2o)
            && inside(p.f2, l.f2)
            && uncovered <= self.unmodelled_max_percent + 1e-9)
    }
}
