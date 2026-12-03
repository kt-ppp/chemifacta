//! Ideal-gas thermochemistry at 1 bar. Enthalpies include the heat of
//! formation, so a reaction's heat follows from the amounts.
//!
//! - 298.15-1800 K: USGS Bulletin 2131 rows (the ledger). Between rows the
//!   enthalpy is the cubic through the printed enthalpies with the printed
//!   heat capacities as slopes, and the entropy the integral of that heat
//!   capacity over T, closed to the printed rows (between rows: estimated).
//! - 200-298.15 K: the NASA coefficients' change from 298.15 K added to the
//!   B2131 value at 298.15 K (estimated).
//! - Argon, carbon monoxide, methane and the nitrogen oxides
//!   ([`nasa_point`]): NASA/TP-2002-211556.

use std::{collections::BTreeMap, sync::OnceLock};

use crate::ledger::Ledger;

use super::{Gas, HpError, REFERENCE_K, Refusal, data_error, params::params, refused};

/// Gas constant of the NASA fits.
pub const NASA_GAS_CONSTANT: f64 = 8.314_510;
/// Lowest and highest temperature of the model's gases, K.
pub const MINIMUM_K: f64 = 200.0;
pub const MAXIMUM_K: f64 = 1800.0;

/// Ledger slugs of the NASA species.
pub const NASA_SPECIES: [&str; 11] = [
    "hydrogen",
    "nitrogen",
    "ammonia",
    "water_vapour",
    "oxygen",
    "argon",
    "carbon_dioxide",
    "nitric_oxide",
    "nitrogen_dioxide",
    "dinitrogen_tetroxide",
    "nitric_acid_vapour",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Molar enthalpy including the heat of formation, J/mol.
    pub h: f64,
    /// Standard molar entropy at 1 bar, J/(mol K).
    pub s: f64,
    /// Molar heat capacity, J/(mol K).
    pub cp: f64,
    pub estimated: bool,
}

#[derive(Debug, Clone, Copy)]
struct Row {
    t: f64,
    /// H(T) - H(298.15), J/mol.
    increment: f64,
    s: f64,
    cp: f64,
}

#[derive(Debug, Clone)]
struct Table {
    formation: f64,
    rows: Vec<Row>,
}

#[derive(Debug, Clone)]
pub(crate) struct Interval {
    min: f64,
    max: f64,
    /// a1..a7, b1, b2.
    c: [f64; 9],
}

#[derive(Debug)]
pub struct Thermo {
    tables: BTreeMap<Gas, Table>,
    nasa: BTreeMap<&'static str, Vec<Interval>>,
    liquid_water_formation: f64,
}

fn usgs_slug(g: Gas) -> Option<&'static str> {
    match g {
        Gas::Hydrogen => Some("hydrogen"),
        Gas::Nitrogen => Some("nitrogen"),
        Gas::Oxygen => Some("oxygen"),
        Gas::Ammonia => Some("ammonia"),
        Gas::Water => Some("steam"),
        Gas::CarbonDioxide => Some("carbon_dioxide"),
        Gas::Argon
        | Gas::CarbonMonoxide
        | Gas::Methane
        | Gas::Ethylene
        | Gas::Ethane
        | Gas::HydrogenSulfide => None,
    }
}

pub(crate) fn nasa_slug(g: Gas) -> &'static str {
    match g {
        Gas::Hydrogen => "hydrogen",
        Gas::Nitrogen => "nitrogen",
        Gas::Argon => "argon",
        Gas::Oxygen => "oxygen",
        Gas::Ammonia => "ammonia",
        Gas::Water => "water_vapour",
        Gas::CarbonDioxide => "carbon_dioxide",
        Gas::CarbonMonoxide => "carbon_monoxide",
        Gas::Methane => "methane",
        Gas::Ethylene => "ethylene",
        Gas::Ethane => "ethane",
        Gas::HydrogenSulfide => "hydrogen_sulfide",
    }
}

/// HP1f species, whose ledger IDs start with "coalgas." (the HP1b and HP1e
/// data fingerprints count "nasa." IDs).
const COAL_NASA_SPECIES: [&str; 2] = ["carbon_monoxide", "methane"];

/// HP1f-2b species, whose ledger IDs start with "cokeoven.".
const COKE_OVEN_NASA_SPECIES: [&str; 3] = ["ethylene", "ethane", "hydrogen_sulfide"];

pub(crate) fn property<'a>(ledger: &'a Ledger, id: &str) -> Result<&'a [f64], HpError> {
    ledger
        .property(id)
        .map(|p| p.values.as_slice())
        .ok_or_else(|| HpError::Data(format!("missing ledger property {id}")))
}

fn load_table(ledger: &Ledger, slug: &str) -> Result<Table, HpError> {
    let column =
        |q: &str| -> Result<&[f64], HpError> { property(ledger, &format!("usgs.{slug}.{q}")) };
    let formation = *column("formation_enthalpy")?
        .first()
        .ok_or_else(|| data_error(slug))?;
    let cp = column("heat_capacity")?;
    let s = column("entropy")?;
    let h = column("enthalpy_increment")?;
    if cp.len() != s.len() || cp.len() != h.len() || cp.len() < 4 {
        return Err(HpError::Data(format!("B2131 {slug}: unequal columns")));
    }
    let mut rows = Vec::new();
    for ((a, b), c) in cp
        .as_chunks::<2>()
        .0
        .iter()
        .zip(s.as_chunks::<2>().0)
        .zip(h.as_chunks::<2>().0)
    {
        if a[0] != b[0] || a[0] != c[0] {
            return Err(HpError::Data(format!("B2131 {slug}: rows differ")));
        }
        rows.push(Row {
            t: a[0],
            cp: a[1],
            s: b[1],
            increment: c[1],
        });
    }
    if (rows[0].t - REFERENCE_K).abs() > 1e-9 {
        return Err(HpError::Data(format!("B2131 {slug}: no 298.15 K row")));
    }
    Ok(Table { formation, rows })
}

fn load_nasa(ledger: &Ledger, slug: &str) -> Result<Vec<Interval>, HpError> {
    load_nasa_property(ledger, &format!("nasa.{slug}.coefficients"))
}

/// NASA fits stored as groups of 11 (HP1e: the condensed species).
pub(crate) fn load_nasa_property(ledger: &Ledger, id: &str) -> Result<Vec<Interval>, HpError> {
    let v = property(ledger, id)?;
    if v.is_empty() || !v.len().is_multiple_of(11) {
        return Err(HpError::Data(format!("NASA {id}: coefficient count")));
    }
    Ok(v.as_chunks::<11>()
        .0
        .iter()
        .map(|x| {
            let mut c = [0.0; 9];
            c.copy_from_slice(&x[2..]);
            Interval {
                min: x[0],
                max: x[1],
                c,
            }
        })
        .collect())
}

pub(crate) fn evaluate_nasa(intervals: &[Interval], t: f64) -> Result<Point, HpError> {
    let interval = intervals
        .iter()
        .find(|i| t >= i.min && t <= i.max)
        .ok_or(refused(Refusal::TemperatureRange))?;
    let [a1, a2, a3, a4, a5, a6, a7, b1, b2] = interval.c;
    let r = NASA_GAS_CONSTANT;
    let cp =
        r * (a1 / (t * t) + a2 / t + a3 + a4 * t + a5 * t * t + a6 * t.powi(3) + a7 * t.powi(4));
    let h = r
        * t
        * (-a1 / (t * t)
            + a2 * t.ln() / t
            + a3
            + a4 * t / 2.0
            + a5 * t * t / 3.0
            + a6 * t.powi(3) / 4.0
            + a7 * t.powi(4) / 5.0
            + b1 / t);
    let s = r
        * (-a1 / (t * t) / 2.0 - a2 / t
            + a3 * t.ln()
            + a4 * t
            + a5 * t * t / 2.0
            + a6 * t.powi(3) / 3.0
            + a7 * t.powi(4) / 4.0
            + b2);
    Ok(Point {
        h,
        s,
        cp,
        estimated: false,
    })
}

/// Interpolation between B2131 rows (see the module notes).
fn interpolate(table: &Table, t: f64) -> Result<Point, HpError> {
    let rows = &table.rows;
    let last = rows[rows.len() - 1];
    if t < rows[0].t - 1e-9 || t > last.t + 1e-9 {
        return Err(refused(Refusal::TemperatureRange));
    }
    let i = rows
        .windows(2)
        .position(|w| t <= w[1].t)
        .unwrap_or(rows.len() - 2);
    let (a, b) = (rows[i], rows[i + 1]);
    let w = b.t - a.t;
    let slope = (b.increment - a.increment) / w;
    let c2 = (3.0 * slope - 2.0 * a.cp - b.cp) / w;
    let c3 = (a.cp + b.cp - 2.0 * slope) / (w * w);
    let x = t - a.t;
    let increment = a.increment + a.cp * x + c2 * x * x + c3 * x * x * x;
    let cp = a.cp + 2.0 * c2 * x + 3.0 * c3 * x * x;
    // Cp as a polynomial in T, and the integral of Cp/T.
    let p2 = 3.0 * c3;
    let p1 = 2.0 * c2 - 6.0 * c3 * a.t;
    let p0 = a.cp - 2.0 * c2 * a.t + 3.0 * c3 * a.t * a.t;
    let integral = |u: f64| p0 * u.ln() + p1 * u + p2 * u * u / 2.0;
    let gap = b.s - a.s - (integral(b.t) - integral(a.t));
    let s = a.s + integral(t) - integral(a.t) + x / w * gap;
    let on_row = (t - a.t).abs() < 1e-9 || (t - b.t).abs() < 1e-9;
    Ok(Point {
        h: table.formation + increment,
        s,
        cp,
        estimated: !on_row,
    })
}

impl Thermo {
    fn load() -> Result<Self, HpError> {
        let ledger = Ledger::builtin().map_err(data_error)?;
        let mut tables = BTreeMap::new();
        for g in Gas::ALL {
            if let Some(slug) = usgs_slug(g) {
                tables.insert(g, load_table(&ledger, slug)?);
            }
        }
        let mut nasa = BTreeMap::new();
        for slug in NASA_SPECIES {
            nasa.insert(slug, load_nasa(&ledger, slug)?);
        }
        for slug in COAL_NASA_SPECIES {
            let id = format!("coalgas.nasa.{slug}.coefficients");
            nasa.insert(slug, load_nasa_property(&ledger, &id)?);
        }
        for slug in COKE_OVEN_NASA_SPECIES {
            let id = format!("cokeoven.nasa.{slug}.coefficients");
            nasa.insert(slug, load_nasa_property(&ledger, &id)?);
        }
        let liquid_water_formation = property(&ledger, "usgs.water.formation_enthalpy")?[0];
        Ok(Self {
            tables,
            nasa,
            liquid_water_formation,
        })
    }

    /// A gas of the model at `t`, K.
    pub fn ideal(&self, gas: Gas, t: f64) -> Result<Point, HpError> {
        if !(t.is_finite() && (MINIMUM_K..=MAXIMUM_K).contains(&t)) {
            return Err(refused(Refusal::TemperatureRange));
        }
        let nasa = &self.nasa[nasa_slug(gas)];
        let Some(table) = self.tables.get(&gas) else {
            return evaluate_nasa(nasa, t);
        };
        if t >= REFERENCE_K - 1e-9 {
            return interpolate(table, t.max(REFERENCE_K));
        }
        let here = evaluate_nasa(nasa, t)?;
        let reference = evaluate_nasa(nasa, REFERENCE_K)?;
        let base = interpolate(table, REFERENCE_K)?;
        Ok(Point {
            h: base.h + here.h - reference.h,
            s: base.s + here.s - reference.s,
            cp: here.cp,
            estimated: true,
        })
    }

    /// Any NASA species of [`NASA_SPECIES`] (200-6000 K), as printed.
    pub fn nasa_point(&self, slug: &str, t: f64) -> Result<Point, HpError> {
        let intervals = self
            .nasa
            .get(slug)
            .ok_or_else(|| HpError::Data(format!("NASA species {slug}")))?;
        evaluate_nasa(intervals, t)
    }

    /// Liquid water including its heat of formation, J/mol (constant heat
    /// capacity from 298.15 K).
    pub fn liquid_water_enthalpy(&self, t: f64) -> Result<f64, HpError> {
        let cp = params()?.water.liquid_heat_capacity_j_per_mol_k;
        Ok(self.liquid_water_formation + cp * (t - REFERENCE_K))
    }
}

pub fn thermo() -> Result<&'static Thermo, HpError> {
    static T: OnceLock<Result<Thermo, HpError>> = OnceLock::new();
    T.get_or_init(Thermo::load).as_ref().map_err(Clone::clone)
}
