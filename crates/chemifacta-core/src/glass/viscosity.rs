//! CER1b-1: the viscosity of a soda-lime-silica glass (CER1a 3.1, docs/
//! design/cer1-ceramics.md decision 2; data/glass/glass-viscosity.toml).
//!
//! The game's viscosity (CER1b-1.1): a glass of NBS Standard Sample 710's
//! composition takes NBS's measured curve (Napolitano and Hawkins 1964,
//! 560-1450 C); every other glass has no value. Lyon (1974, NBS) is on hold
//! in the ledger (its author was not an NBS employee; the terms could not be
//! confirmed): his factors are used only when the ledger clears his source.
//! Then: log10 viscosity (poise) at 700, 900 and 1300 C from the
//! composition (Table 1), joined by the Fulcher equation through those three
//! values as his Appendix B does; used from 600 to 1300 C and only inside
//! his suggested limits (Table 3); the oxides his factors do not cover may
//! make up a provisional share (they count as the silica his components
//! replace). The raw functions ([`lyon_at_node`], [`lyon_fulcher`],
//! [`within_lyon`]) stay for the transcription tests. Outside these ranges
//! no value is returned.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{Error, Oxides, params::params};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    classification: String,
    sources: Vec<SourceRef>,
    lyon: LyonRow,
    nbs710: Nbs710Row,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceRef {
    id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct LyonRow {
    permission: String,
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Nbs710Row {
    locator: String,
    composition: std::collections::BTreeMap<String, f64>,
    a: f64,
    b: f64,
    t0_c: f64,
    range_c: [f64; 2],
    check_1300: [f64; 2],
    check_600: [f64; 2],
    softening_c: f64,
    annealing_c: f64,
    strain_c: f64,
}

/// The Fulcher equation log10 viscosity (poise) = a + b / (T - t0), T in C.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fulcher {
    pub a: f64,
    pub b: f64,
    pub t0_c: f64,
}

impl Fulcher {
    pub fn log10_poise(&self, celsius: f64) -> f64 {
        self.a + self.b / (celsius - self.t0_c)
    }

    /// Temperature (C) at which the viscosity is 10^log10_poise.
    pub fn celsius_at(&self, log10_poise: f64) -> f64 {
        self.t0_c + self.b / (log10_poise - self.a)
    }

    /// Through three (C, log10 poise) points, as Lyon's Appendix B:
    /// (-A T0 + B) + L T0 + T A = L T for each point.
    pub fn through(points: [(f64, f64); 3]) -> Result<Self, Error> {
        let mut m = [[0.0; 4]; 3];
        for (row, (t, l)) in m.iter_mut().zip(points) {
            *row = [1.0, l, t, l * t];
        }
        for i in 0..3 {
            let pivot = (i..3)
                .max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))
                .ok_or(Error::Solve("Fulcher fit"))?;
            m.swap(i, pivot);
            if m[i][i].abs() < 1e-12 {
                return Err(Error::Solve("Fulcher fit is singular"));
            }
            let pivot_row = m[i];
            for (r, row) in m.iter_mut().enumerate() {
                if r != i {
                    let f = row[i] / pivot_row[i];
                    for (x, p) in row.iter_mut().zip(pivot_row).skip(i) {
                        *x -= f * p;
                    }
                }
            }
        }
        let c0 = m[0][3] / m[0][0];
        let t0 = m[1][3] / m[1][1];
        let a = m[2][3] / m[2][2];
        let out = Self {
            a,
            b: c0 + a * t0,
            t0_c: t0,
        };
        if !(out.a.is_finite() && out.b.is_finite() && out.t0_c.is_finite() && out.b > 0.0) {
            return Err(Error::Solve("Fulcher fit is not a viscosity curve"));
        }
        Ok(out)
    }
}

/// Which data gave a viscosity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Model {
    /// Lyon 1974 factors and his Fulcher fit (estimate with the standard
    /// error of Table 1).
    Lyon1974,
    /// NBS Standard Sample 710's measured curve.
    Nbs710,
}

/// Why no viscosity is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutOfRange {
    Temperature,
    Composition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Viscosity {
    Within {
        log10_poise: f64,
        model: Model,
        fulcher: Fulcher,
    },
    Outside(OutOfRange),
}

impl Viscosity {
    pub fn log10_poise(&self) -> Option<f64> {
        match self {
            Self::Within { log10_poise, .. } => Some(*log10_poise),
            Self::Outside(_) => None,
        }
    }
}

/// The checked data.
#[derive(Debug)]
pub struct Data {
    pub temperatures_c: Vec<f64>,
    pub standard_error: Vec<f64>,
    pub fulcher_c: [f64; 3],
    pub factors: Factors,
    pub minor: Minor,
    pub limits: Limits,
    pub nbs710_composition: Oxides,
    pub nbs710: Fulcher,
    pub nbs710_range_c: [f64; 2],
    pub nbs710_check_1300: [f64; 2],
    pub nbs710_check_600: [f64; 2],
    pub nbs710_points_c: [f64; 3],
    /// Molar masses of Na2O and K2O (the element table), for the
    /// equimolecular Na2O.K2O term.
    pub na2o_kg_per_mol: f64,
    pub k2o_kg_per_mol: f64,
    /// True only when the ledger clears `nbs-lyon-1974` (CER1b-1.1: on hold).
    pub lyon_cleared: bool,
}

pub const SOURCE: &str = include_str!("../../../../data/glass/glass-viscosity.toml");
pub const LYON_SOURCE: &str = "nbs-lyon-1974";
pub const NBS710_SOURCE: &str = "nbs-710-1964";

/// Whether the game may use Lyon's factors (the ledger clears his source).
pub fn lyon_cleared() -> Result<bool, Error> {
    Ok(data()?.lyon_cleared)
}

pub fn data() -> Result<&'static Data, Error> {
    static D: OnceLock<Result<Data, Error>> = OnceLock::new();
    D.get_or_init(|| {
        let f: File = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let bad = |what: &str| Error::Data(format!("glass viscosity data: {what}"));
        if f.schema_version != 1 || f.classification != "empirical" {
            return Err(bad("header"));
        }
        use crate::ledger::Permission;
        let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let permission = |id: &str| ledger.sources().find(|x| x.id == id).map(|x| x.permission);
        if f.sources.len() != 2
            || !f.sources.iter().any(|s| s.id == LYON_SOURCE)
            || !f.sources.iter().any(|s| s.id == NBS710_SOURCE)
        {
            return Err(bad("sources"));
        }
        // The measured 710 curve must be cleared; Lyon's factors carry the
        // ledger's permission of their source and are used only if cleared.
        if permission(NBS710_SOURCE) != Some(Permission::Cleared) {
            return Err(bad("NBS 710 source not cleared"));
        }
        let lyon_permission = permission(LYON_SOURCE).ok_or_else(|| bad("Lyon source"))?;
        let stated = match f.lyon.permission.as_str() {
            "cleared" => Permission::Cleared,
            "on_hold" => Permission::OnHold,
            "unconfirmed" => Permission::Unconfirmed,
            _ => return Err(bad("Lyon permission")),
        };
        if stated != lyon_permission {
            return Err(bad("Lyon permission differs from the ledger"));
        }
        let lyon_cleared = lyon_permission == Permission::Cleared;
        let l = &f.lyon;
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
        {
            return Err(bad("Lyon table shape"));
        }
        let v = &f.nbs710;
        let get = |k: &str| v.composition.get(k).copied().unwrap_or(0.0);
        let known = ["SiO2", "Na2O", "K2O", "CaO", "Sb2O3", "SO3", "R2O3"];
        if v.locator.is_empty()
            || v.composition.keys().any(|k| !known.contains(&k.as_str()))
            || (v.composition.values().sum::<f64>() - 100.0).abs() > 0.05
            || v.range_c[0] >= v.range_c[1]
            || v.range_c.iter().any(|x| !x.is_finite())
        {
            return Err(bad("NBS 710"));
        }
        let nbs710 = Fulcher {
            a: v.a,
            b: v.b,
            t0_c: v.t0_c,
        };
        let elements =
            crate::element::ElementTable::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let na2o_kg_per_mol =
            crate::metallurgy::lot::species_molar_mass_formula("Na2O", &elements)?;
        let k2o_kg_per_mol = crate::metallurgy::lot::species_molar_mass_formula("K2O", &elements)?;
        Ok(Data {
            temperatures_c: l.temperatures_c.clone(),
            standard_error: l.standard_error.clone(),
            fulcher_c: l.fulcher_c,
            factors: l.factors.clone(),
            minor: l.minor.clone(),
            limits: l.limits.clone(),
            nbs710_composition: Oxides {
                sio2: get("SiO2"),
                na2o: get("Na2O"),
                k2o: get("K2O"),
                cao: get("CaO"),
                other: get("Sb2O3") + get("SO3") + get("R2O3"),
                ..Oxides::default()
            },
            nbs710,
            nbs710_range_c: v.range_c,
            nbs710_check_1300: v.check_1300,
            nbs710_check_600: v.check_600,
            nbs710_points_c: [v.softening_c, v.annealing_c, v.strain_c],
            na2o_kg_per_mol,
            k2o_kg_per_mol,
            lyon_cleared,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Lyon's log10 viscosity (poise) at the `index`-th tabulated temperature
/// (0 = 600 C ... 7 = 1300 C), unchecked: composition in wt % of the glass.
/// The minor terms have no 600 C factors (index 0 takes none).
pub fn lyon_at_node(c: &Oxides, index: usize) -> Result<f64, Error> {
    let d = data()?;
    if index >= d.temperatures_c.len() {
        return Err(Error::Input("Lyon temperature index"));
    }
    let x = |w: f64| w / 10.0;
    let (na, k, ca, mg, al) = (x(c.na2o), x(c.k2o), x(c.cao), x(c.mgo), x(c.al2o3));
    let (ba, bo, li, f2) = (x(c.bao), x(c.b2o3), x(c.li2o), x(c.f2));
    // Footnote 1 and Appendix B: the equimolecular Na2O.K2O that the two
    // alkalis could form, in the same 10 wt % units, under a square root.
    let (mn, mk) = (d.na2o_kg_per_mol, d.k2o_kg_per_mol);
    let pair = (na / mn).min(k / mk) * (mn + mk);
    let f = &d.factors;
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
        let m = &d.minor;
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

/// Lyon's Fulcher curve of a composition (wt %), unchecked (Appendix B).
pub fn lyon_fulcher(c: &Oxides) -> Result<Fulcher, Error> {
    let d = data()?;
    let mut points = [(0.0, 0.0); 3];
    for (p, t) in points.iter_mut().zip(d.fulcher_c) {
        let i = d
            .temperatures_c
            .iter()
            .position(|x| *x == t)
            .ok_or(Error::Data("Lyon Fulcher point".into()))?;
        *p = (t, lyon_at_node(c, i)?);
    }
    Fulcher::through(points)
}

/// Inside Lyon's Table 3 limits (wt %), with the uncovered oxides at most
/// their provisional share.
pub fn within_lyon(c: &Oxides) -> Result<bool, Error> {
    let d = data()?;
    let p = c.percent()?;
    let l = &d.limits;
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
        && uncovered <= params()?.viscosity.unmodelled_max_percent + 1e-9)
}

/// Within the provisional match of Standard Sample 710's analysis in every
/// oxide.
pub fn is_nbs710(c: &Oxides) -> Result<bool, Error> {
    let d = data()?;
    let p = c.percent()?;
    let r = &d.nbs710_composition;
    let tol = params()?.viscosity.nbs710_match_percent;
    let pairs = [
        (p.sio2, r.sio2),
        (p.na2o, r.na2o),
        (p.k2o, r.k2o),
        (p.cao, r.cao),
        (p.mgo, r.mgo),
        (
            p.al2o3 + p.fe2o3 + p.other + p.bao + p.b2o3 + p.li2o + p.f2,
            r.other,
        ),
    ];
    Ok(pairs.iter().all(|(a, b)| (a - b).abs() <= tol + 1e-9))
}

/// The viscosity of a glass of composition `c` (any mass unit) at `kelvin`:
/// the 710 curve for 710's composition, Lyon only while cleared, else none.
pub fn viscosity(c: &Oxides, kelvin: f64) -> Result<Viscosity, Error> {
    if !kelvin.is_finite() {
        return Err(Error::Input("temperature must be finite"));
    }
    let d = data()?;
    let p = c.percent()?;
    let celsius = kelvin - 273.15;
    if is_nbs710(&p)? {
        let [lo, hi] = d.nbs710_range_c;
        if !(lo..=hi).contains(&celsius) {
            return Ok(Viscosity::Outside(OutOfRange::Temperature));
        }
        return Ok(Viscosity::Within {
            log10_poise: d.nbs710.log10_poise(celsius),
            model: Model::Nbs710,
            fulcher: d.nbs710,
        });
    }
    // CER1b-1.1: Lyon's factors only when his source is cleared.
    if !d.lyon_cleared || !within_lyon(&p)? {
        return Ok(Viscosity::Outside(OutOfRange::Composition));
    }
    let (lo, hi) = (
        d.temperatures_c[0],
        d.temperatures_c[d.temperatures_c.len() - 1],
    );
    if !(lo..=hi).contains(&celsius) {
        return Ok(Viscosity::Outside(OutOfRange::Temperature));
    }
    let fulcher = lyon_fulcher(&p)?;
    if celsius <= fulcher.t0_c {
        return Err(Error::Solve("Fulcher curve below its T0"));
    }
    Ok(Viscosity::Within {
        log10_poise: fulcher.log10_poise(celsius),
        model: Model::Lyon1974,
        fulcher,
    })
}
