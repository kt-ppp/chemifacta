//! CER1b-1.2: the viscosity of a soda-lime-silica glass (decisions of
//! docs/process/GLASSVISC1a.md; data/glass/glass-viscosity.toml).
//!
//! - **NBS 710**: a glass of Standard Sample 710's analysis takes NBS's
//!   measured curve (Napolitano and Hawkins 1964, 560-1450 C).
//! - **Case 1, the series**: Bornhoeft and Brueckner's (1999) six glasses
//!   (26 - x) Na2O . x CaO . 74 SiO2 (mol %) with their VFT curves. A glass
//!   within a provisional band of the series' 74 mol % SiO2 (the oxides
//!   outside Na2O-CaO-SiO2, up to their provisional share, counted as
//!   silica) is placed on the series by its CaO share of the modifiers,
//!   x = 26 CaO / (Na2O + CaO); log10 eta at the temperature is interpolated
//!   linearly in x between the two neighbouring glasses, from the higher of
//!   their Tg to 1350 C.
//! - **Case 2, high temperatures**: those six glasses and Jin et al.'s
//!   (2025) Si65 and Si70 (analysed) split the ternary into triangles (mass
//!   fractions); log10 eta is interpolated barycentrically where every
//!   vertex has a value at the temperature (Jin's measured range only: no
//!   value between his points' ends or in his 10^4-10^8 Pa s gap).
//! - Karlsson's (2021) Al0 points are kept for the independent check of
//!   case 2; the game does not use them.
//!
//! Lyon (1974) is on hold and not here (see [`super::lyon`]). Outside these
//! ranges no value is returned. Values are log10 Pa s inside and log10
//! poise (= Pa s + 1) at the boundary ([`Viscosity::log10_poise`]).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{Error, Oxides, params::params};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    classification: String,
    sources: Vec<SourceRef>,
    series: SeriesRow,
    jin: JinRow,
    triangles: Vec<TriangleRow>,
    karlsson_al0: KarlssonRow,
    nbs710: Nbs710Row,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceRef {
    id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SeriesRow {
    locator: String,
    sio2_mol: f64,
    top_c: f64,
    glass: Vec<SeriesGlassRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SeriesGlassRow {
    id: String,
    na2o_mol: f64,
    cao_mol: f64,
    a: f64,
    b: f64,
    t0_c: f64,
    tg_c: f64,
    tl_c: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct JinRow {
    locator: String,
    printed_unit: String,
    unit_used: String,
    glass: Vec<PointGlassRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PointGlassRow {
    id: String,
    na2o_mol: f64,
    cao_mol: f64,
    sio2_mol: f64,
    points: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TriangleRow {
    points: [String; 3],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct KarlssonRow {
    locator: String,
    na2o_mol: f64,
    cao_mol: f64,
    sio2_mol: f64,
    points: Vec<[f64; 2]>,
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

/// The Fulcher (VFT) equation log10 eta = a + b / (T - t0), T in C, in the
/// unit of its source (poise for NBS 710, Pa s for Bornhoeft).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fulcher {
    pub a: f64,
    pub b: f64,
    pub t0_c: f64,
}

impl Fulcher {
    pub fn log10_poise(&self, celsius: f64) -> f64 {
        self.at(celsius)
    }

    /// log10 viscosity in the curve's own unit.
    pub fn at(&self, celsius: f64) -> f64 {
        self.a + self.b / (celsius - self.t0_c)
    }

    /// Temperature (C) at which the viscosity is 10^log10 (curve's unit).
    pub fn celsius_at(&self, log10: f64) -> f64 {
        self.t0_c + self.b / (log10 - self.a)
    }

    /// Through three (C, log10) points, as Lyon's Appendix B:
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
    /// NBS Standard Sample 710's measured curve.
    Nbs710,
    /// Case 1: Bornhoeft and Brueckner's series, interpolated in CaO.
    Series,
    /// Case 2: the high-temperature triangles (series and Jin).
    Triangles,
}

/// Why no viscosity is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutOfRange {
    Temperature,
    Composition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Viscosity {
    Within { log10_poise: f64, model: Model },
    Outside(OutOfRange),
}

impl Viscosity {
    pub fn log10_poise(&self) -> Option<f64> {
        match self {
            Self::Within { log10_poise, .. } => Some(*log10_poise),
            Self::Outside(_) => None,
        }
    }

    pub fn log10_pa_s(&self) -> Option<f64> {
        self.log10_poise().map(|p| p - 1.0)
    }
}

/// A glass of the series: composition (mol % and mass %, Na2O/CaO/SiO2)
/// and its VFT curve in Pa s, with the range it is used in.
#[derive(Debug, Clone)]
pub struct SeriesGlass {
    pub id: String,
    pub mol: [f64; 3],
    pub mass: [f64; 3],
    pub vft: Fulcher,
    pub tg_c: f64,
    pub tl_c: f64,
    pub range_c: [f64; 2],
}

impl SeriesGlass {
    /// log10 Pa s inside its range, else None.
    pub fn log10_pa_s(&self, celsius: f64) -> Option<f64> {
        (self.range_c[0]..=self.range_c[1])
            .contains(&celsius)
            .then(|| self.vft.at(celsius))
    }
}

/// Measured points of one glass: (C ascending, log10 Pa s).
#[derive(Debug, Clone)]
pub struct PointGlass {
    pub id: String,
    pub mol: [f64; 3],
    pub mass: [f64; 3],
    pub points: Vec<(f64, f64)>,
}

impl PointGlass {
    pub fn range_c(&self) -> [f64; 2] {
        [self.points[0].0, self.points[self.points.len() - 1].0]
    }

    /// log10 Pa s, linear in 1/T between neighbouring measured points
    /// [simplification]; None outside the first and last point.
    pub fn log10_pa_s(&self, celsius: f64) -> Option<f64> {
        let [lo, hi] = self.range_c();
        if !(lo..=hi).contains(&celsius) {
            return None;
        }
        let inv = |c: f64| 1.0 / (c + 273.15);
        for w in self.points.windows(2) {
            let ((ta, la), (tb, lb)) = (w[0], w[1]);
            if (ta..=tb).contains(&celsius) {
                let f = (inv(celsius) - inv(ta)) / (inv(tb) - inv(ta));
                return Some(la + f * (lb - la));
            }
        }
        (self.points.len() == 1).then(|| self.points[0].1)
    }
}

#[derive(Debug, Clone, Copy)]
enum Vertex {
    Series(usize),
    Jin(usize),
}

#[derive(Debug, Clone)]
struct Triangle {
    vertices: [Vertex; 3],
    xy: [(f64, f64); 3],
}

/// The checked data.
#[derive(Debug)]
pub struct Data {
    pub series: Vec<SeriesGlass>,
    pub series_sio2_mol: f64,
    pub jin: Vec<PointGlass>,
    pub karlsson_al0: PointGlass,
    triangles: Vec<Triangle>,
    pub nbs710_composition: Oxides,
    pub nbs710: Fulcher,
    pub nbs710_range_c: [f64; 2],
    pub nbs710_check_1300: [f64; 2],
    pub nbs710_check_600: [f64; 2],
    pub nbs710_points_c: [f64; 3],
}

impl Data {
    /// The triangles as vertex IDs and their mass-fraction compositions.
    pub fn triangles(&self) -> Vec<([String; 3], [[f64; 3]; 3])> {
        self.triangles
            .iter()
            .map(|t| {
                let v = t.vertices.map(|v| self.vertex(v));
                (
                    [v[0].0.clone(), v[1].0.clone(), v[2].0.clone()],
                    [v[0].1, v[1].1, v[2].1],
                )
            })
            .collect()
    }

    fn vertex(&self, v: Vertex) -> (String, [f64; 3]) {
        match v {
            Vertex::Series(i) => (self.series[i].id.clone(), self.series[i].mass),
            Vertex::Jin(i) => (self.jin[i].id.clone(), self.jin[i].mass),
        }
    }

    fn vertex_value(&self, v: Vertex, celsius: f64) -> Option<f64> {
        match v {
            Vertex::Series(i) => self.series[i].log10_pa_s(celsius),
            Vertex::Jin(i) => self.jin[i].log10_pa_s(celsius),
        }
    }
}

pub const SOURCE: &str = include_str!("../../../../data/glass/glass-viscosity.toml");
pub const SOURCES: [&str; 5] = [
    "bornhoft-bruckner-1999",
    "jin-2025",
    "jin-2025-data",
    "karlsson-2021",
    "nbs-710-1964",
];

const MOLAR: [&str; 3] = ["Na2O", "CaO", "SiO2"];

fn molar_masses() -> Result<[f64; 3], Error> {
    let elements =
        crate::element::ElementTable::builtin().map_err(|e| Error::Data(e.to_string()))?;
    let m = |f: &str| crate::metallurgy::lot::species_molar_mass_formula(f, &elements);
    Ok([m(MOLAR[0])?, m(MOLAR[1])?, m(MOLAR[2])?])
}

/// mol % of Na2O, CaO, SiO2 to mass % (the element table's molar masses).
pub fn mass_of_mol(mol: [f64; 3]) -> Result<[f64; 3], Error> {
    let m = molar_masses()?;
    let kg = [mol[0] * m[0], mol[1] * m[1], mol[2] * m[2]];
    let t: f64 = kg.iter().sum();
    Ok(kg.map(|x| 100.0 * x / t))
}

/// mass % of Na2O, CaO, SiO2 to mol %.
pub fn mol_of_mass(mass: [f64; 3]) -> Result<[f64; 3], Error> {
    let m = molar_masses()?;
    let n = [mass[0] / m[0], mass[1] / m[1], mass[2] / m[2]];
    let t: f64 = n.iter().sum();
    Ok(n.map(|x| 100.0 * x / t))
}

/// Ternary plane coordinates (Na2O at the origin, SiO2 at (100, 0), CaO at
/// (50, 86.6)) of a Na2O, CaO, SiO2 composition (any scale).
fn xy(c: [f64; 3]) -> (f64, f64) {
    let t = c[0] + c[1] + c[2];
    let (ca, si) = (100.0 * c[1] / t, 100.0 * c[2] / t);
    (si + ca / 2.0, ca * 3f64.sqrt() / 2.0)
}

fn signed_area(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    0.5 * ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1))
}

fn barycentric(t: &[(f64, f64); 3], p: (f64, f64)) -> Option<[f64; 3]> {
    let [a, b, c] = *t;
    let whole = signed_area(a, b, c);
    let w = [
        signed_area(p, b, c) / whole,
        signed_area(a, p, c) / whole,
        signed_area(a, b, p) / whole,
    ];
    w.iter().all(|x| *x >= -1e-9).then_some(w)
}

pub fn data() -> Result<&'static Data, Error> {
    static D: OnceLock<Result<Data, Error>> = OnceLock::new();
    D.get_or_init(|| {
        let f: File = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let bad = |what: &str| Error::Data(format!("glass viscosity data: {what}"));
        if f.schema_version != 1 || f.classification != "empirical" {
            return Err(bad("header"));
        }
        // Every source is cleared in the ledger (Lyon, on hold, is not here).
        let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        if f.sources.len() != SOURCES.len()
            || f.sources.iter().any(|s| {
                !SOURCES.contains(&s.id.as_str())
                    || !ledger
                        .sources()
                        .any(|x| x.id == s.id && x.permission == crate::ledger::Permission::Cleared)
            })
        {
            return Err(bad("sources"));
        }
        let positive = |x: f64| x.is_finite() && x > 0.0;
        // Case 1: the series.
        let s = &f.series;
        if s.locator.is_empty() || s.glass.len() < 2 || !positive(s.top_c) {
            return Err(bad("series"));
        }
        let mut series = Vec::new();
        for g in &s.glass {
            let mol = [g.na2o_mol, g.cao_mol, s.sio2_mol];
            if (mol.iter().sum::<f64>() - 100.0).abs() > 1e-9
                || !(positive(g.b) && g.tg_c > g.t0_c && g.tl_c > g.tg_c && g.tg_c < s.top_c)
            {
                return Err(bad(&format!("series glass {}", g.id)));
            }
            series.push(SeriesGlass {
                id: g.id.clone(),
                mol,
                mass: mass_of_mol(mol)?,
                vft: Fulcher {
                    a: g.a,
                    b: g.b,
                    t0_c: g.t0_c,
                },
                tg_c: g.tg_c,
                tl_c: g.tl_c,
                range_c: [g.tg_c, s.top_c],
            });
        }
        if series.windows(2).any(|w| w[1].mol[1] <= w[0].mol[1]) {
            return Err(bad("series order"));
        }
        // Case 2: Jin's points, as log10 Pa s (see the data's header).
        let j = &f.jin;
        if j.locator.is_empty()
            || j.printed_unit != "log(dPa s)"
            || j.unit_used != "log10 Pa s"
            || j.glass.is_empty()
        {
            return Err(bad("Jin"));
        }
        let points_of = |id: &str, mol: [f64; 3], pts: Vec<(f64, f64)>| {
            let mut pts = pts;
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            if pts.is_empty()
                || pts.windows(2).any(|w| w[1].0 <= w[0].0)
                || pts.iter().any(|(c, l)| !(c.is_finite() && l.is_finite()))
                || (mol.iter().sum::<f64>() - 100.0).abs() > 0.05
            {
                return Err(bad(&format!("points of {id}")));
            }
            Ok(PointGlass {
                id: id.to_owned(),
                mol,
                mass: mass_of_mol(mol)?,
                points: pts,
            })
        };
        let mut jin = Vec::new();
        for g in &j.glass {
            let pts = g
                .points
                .iter()
                .map(|[inv, l]| (1e4 / inv - 273.15, *l))
                .collect();
            jin.push(points_of(&g.id, [g.na2o_mol, g.cao_mol, g.sio2_mol], pts)?);
        }
        let k = &f.karlsson_al0;
        if k.locator.is_empty() {
            return Err(bad("Karlsson"));
        }
        // logEta in dPa s: log10 Pa s = logEta - 1.
        let karlsson_al0 = points_of(
            "Al0",
            [k.na2o_mol, k.cao_mol, k.sio2_mol],
            k.points.iter().map(|[c, l]| (*c, l - 1.0)).collect(),
        )?;
        // The triangles.
        let find = |id: &str| {
            series
                .iter()
                .position(|g| g.id == id)
                .map(Vertex::Series)
                .or_else(|| jin.iter().position(|g| g.id == id).map(Vertex::Jin))
                .ok_or_else(|| bad(&format!("triangle vertex {id}")))
        };
        let mut triangles = Vec::new();
        for t in &f.triangles {
            let vertices = [
                find(&t.points[0])?,
                find(&t.points[1])?,
                find(&t.points[2])?,
            ];
            let mass = |v: Vertex| match v {
                Vertex::Series(i) => series[i].mass,
                Vertex::Jin(i) => jin[i].mass,
            };
            let pts = vertices.map(|v| xy(mass(v)));
            if signed_area(pts[0], pts[1], pts[2]).abs() < 1e-9 {
                return Err(bad("degenerate triangle"));
            }
            triangles.push(Triangle { vertices, xy: pts });
        }
        if triangles.is_empty() {
            return Err(bad("no triangles"));
        }
        // NBS 710.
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
        Ok(Data {
            series,
            series_sio2_mol: s.sio2_mol,
            jin,
            karlsson_al0,
            triangles,
            nbs710_composition: Oxides {
                sio2: get("SiO2"),
                na2o: get("Na2O"),
                k2o: get("K2O"),
                cao: get("CaO"),
                other: get("Sb2O3") + get("SO3") + get("R2O3"),
                ..Oxides::default()
            },
            nbs710: Fulcher {
                a: v.a,
                b: v.b,
                t0_c: v.t0_c,
            },
            nbs710_range_c: v.range_c,
            nbs710_check_1300: v.check_1300,
            nbs710_check_600: v.check_600,
            nbs710_points_c: [v.softening_c, v.annealing_c, v.strain_c],
        })
    })
    .as_ref()
    .map_err(Clone::clone)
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

/// Case 1: log10 Pa s on the series at the CaO share `x` (mol % of 26) and
/// `celsius`, linear in x between the neighbouring glasses. None when x is
/// beyond the series or the temperature outside both glasses' range.
pub fn series_value(x: f64, celsius: f64) -> Result<Option<f64>, Error> {
    let d = data()?;
    let s = &d.series;
    for w in s.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if (a.mol[1]..=b.mol[1]).contains(&x) {
            // At a glass of the series, its own curve and range.
            if x == a.mol[1] {
                return Ok(a.log10_pa_s(celsius));
            }
            if x == b.mol[1] {
                return Ok(b.log10_pa_s(celsius));
            }
            let f = (x - a.mol[1]) / (b.mol[1] - a.mol[1]);
            return Ok(match (a.log10_pa_s(celsius), b.log10_pa_s(celsius)) {
                (Some(la), Some(lb)) => Some(la + f * (lb - la)),
                _ => None,
            });
        }
    }
    Ok(None)
}

/// What case 2 gives for a composition (mass %, Na2O/CaO/SiO2).
#[derive(Debug, Clone, PartialEq)]
pub enum TriangleValue {
    /// In no triangle.
    NotCovered,
    /// In a triangle whose vertices do not all have a value there.
    NoSupport,
    /// log10 Pa s.
    Value(f64),
}

/// Case 2: barycentric in the triangle holding the composition, where every
/// vertex has a value at `celsius`.
pub fn triangle_value(mass: [f64; 3], celsius: f64) -> Result<TriangleValue, Error> {
    let d = data()?;
    let p = xy(mass);
    for t in &d.triangles {
        if let Some(w) = barycentric(&t.xy, p) {
            let mut sum = 0.0;
            for (wi, v) in w.iter().zip(t.vertices) {
                let Some(l) = d.vertex_value(v, celsius) else {
                    return Ok(TriangleValue::NoSupport);
                };
                sum += wi * l;
            }
            return Ok(TriangleValue::Value(sum));
        }
    }
    Ok(TriangleValue::NotCovered)
}

/// The viscosity of a glass of composition `c` (any mass unit) at `kelvin`:
/// NBS 710's curve for its composition; else case 1 on the series' band;
/// else case 2 at high temperatures; else none.
pub fn viscosity(c: &Oxides, kelvin: f64) -> Result<Viscosity, Error> {
    if !kelvin.is_finite() {
        return Err(Error::Input("temperature must be finite"));
    }
    let d = data()?;
    let p = c.percent()?;
    let celsius = kelvin - 273.15;
    let within = |log10_pa_s: f64, model| {
        Ok(Viscosity::Within {
            log10_poise: log10_pa_s + 1.0,
            model,
        })
    };
    if is_nbs710(&p)? {
        let [lo, hi] = d.nbs710_range_c;
        if !(lo..=hi).contains(&celsius) {
            return Ok(Viscosity::Outside(OutOfRange::Temperature));
        }
        return Ok(Viscosity::Within {
            log10_poise: d.nbs710.log10_poise(celsius),
            model: Model::Nbs710,
        });
    }
    let v = &params()?.viscosity;
    let other = 100.0 - p.na2o - p.cao - p.sio2;
    if other > v.other_oxides_max_percent + 1e-9 {
        return Ok(Viscosity::Outside(OutOfRange::Composition));
    }
    // The oxides outside the system count as silica [provisional].
    let mass = [p.na2o, p.cao, p.sio2 + other.max(0.0)];
    let mol = mol_of_mass(mass)?;
    let modifiers = mol[0] + mol[1];
    if (mol[2] - d.series_sio2_mol).abs() <= v.series_band_mol + 1e-9 && modifiers > 0.0 {
        let x = (100.0 - d.series_sio2_mol) * mol[1] / modifiers;
        let (lo, hi) = (d.series[0].mol[1], d.series[d.series.len() - 1].mol[1]);
        if (lo..=hi).contains(&x) {
            return match series_value(x, celsius)? {
                Some(l) => within(l, Model::Series),
                None => Ok(Viscosity::Outside(OutOfRange::Temperature)),
            };
        }
    }
    match triangle_value(mass, celsius)? {
        TriangleValue::Value(l) => within(l, Model::Triangles),
        TriangleValue::NoSupport => Ok(Viscosity::Outside(OutOfRange::Temperature)),
        TriangleValue::NotCovered => Ok(Viscosity::Outside(OutOfRange::Composition)),
    }
}
