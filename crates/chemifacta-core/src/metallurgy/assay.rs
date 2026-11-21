//! Wet gravimetric determination of iron (18th-19th century method): the ore
//! is digested in hydrochloric acid, the iron is thrown down with ammonia as
//! iron(III) hydroxide, filtered, ignited and weighed as Fe2O3.
//!
//! The aqueous chemistry is the PHREEQC iron selection in
//! `data/metallurgy/iron-aqueous.toml` at 298.15 K with Davies activities.
//! Iron(II) and iron(III) are separate (no redox coupling): iron(II) left in
//! solution is not precipitated as iron(III) hydroxide, as in the real method
//! when the oxidation step is left out. Digestion rates are not modelled: an
//! acid-sufficient digestion dissolves the iron phases completely; quartz and
//! carbon stay as the insoluble residue [simplification].

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    Error,
    lot::{Component, Lot, species_molar_mass},
    thermo::Species,
};

/// Davies A at 25 C, as in `chemifacta_core::aqueous`.
pub const DAVIES_A: f64 = 0.509;
pub const WATER_KG_PER_MOL: f64 = 0.018_015;
/// Ionic strength above which Davies is an extrapolation (mol/kg).
pub const DAVIES_LIMIT: f64 = 0.5;

/// Components of the aqueous model (water is implicit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Comp {
    H,
    Fe3,
    Fe2,
    Cl,
    NH3,
    Ca,
}

impl Comp {
    const ALL: [Self; 6] = [Self::H, Self::Fe3, Self::Fe2, Self::Cl, Self::NH3, Self::Ca];
    pub const fn formula(self) -> &'static str {
        match self {
            Self::H => "H+",
            Self::Fe3 => "Fe^3+",
            Self::Fe2 => "Fe^2+",
            Self::Cl => "Cl-",
            Self::NH3 => "NH3",
            Self::Ca => "Ca^2+",
        }
    }
    const fn charge(self) -> f64 {
        match self {
            Self::H => 1.0,
            Self::Fe3 => 3.0,
            Self::Fe2 => 2.0,
            Self::Cl => -1.0,
            Self::NH3 => 0.0,
            Self::Ca => 2.0,
        }
    }
    fn key(name: &str) -> Option<Self> {
        Some(match name {
            "H" => Self::H,
            "Fe3" => Self::Fe3,
            "Fe2" => Self::Fe2,
            "Cl" => Self::Cl,
            "NH3" => Self::NH3,
            "Ca" => Self::Ca,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct DataSpecies {
    id: String,
    first_line: u32,
    last_line: u32,
    source_reaction: String,
    formula: String,
    charge: i32,
    components: BTreeMap<String, f64>,
    water: f64,
    log10_beta: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct DataPhase {
    id: String,
    first_line: u32,
    last_line: u32,
    source_reaction: String,
    formula: String,
    log10_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    schema_version: u32,
    source: String,
    temperature_k: f64,
    species: Vec<DataSpecies>,
    phases: Vec<DataPhase>,
}

#[derive(Debug, Clone)]
struct Product {
    formula: String,
    charge: f64,
    nu: Vec<(Comp, f64)>,
    water: f64,
    log10_beta: f64,
}

#[derive(Debug, Clone)]
pub struct IronAqueousModel {
    products: Vec<Product>,
    /// log10 K of Fe(OH)3(a) + 3 H+ = Fe+3 + 3 H2O.
    hydroxide_log_k: f64,
    pub temperature_k: f64,
    pub source: String,
    /// (id, first_line, last_line, source reaction) for the record.
    pub provenance: Vec<(String, u32, u32, String)>,
}

pub fn model() -> Result<&'static IronAqueousModel, Error> {
    static MODEL: OnceLock<Result<IronAqueousModel, String>> = OnceLock::new();
    MODEL
        .get_or_init(|| {
            let d: Data = toml::from_str(include_str!(
                "../../../../data/metallurgy/iron-aqueous.toml"
            ))
            .map_err(|e| e.to_string())?;
            if d.schema_version != 1 {
                return Err("iron aqueous schema".into());
            }
            let mut provenance = Vec::new();
            let mut products = Vec::new();
            for s in &d.species {
                let mut nu = Vec::new();
                for (k, v) in &s.components {
                    nu.push((Comp::key(k).ok_or(format!("component {k}"))?, *v));
                }
                let charge: f64 = nu.iter().map(|(c, v)| c.charge() * v).sum();
                if (charge - f64::from(s.charge)).abs() > 1e-12 {
                    return Err(format!("{}: charge", s.id));
                }
                provenance.push((
                    s.id.clone(),
                    s.first_line,
                    s.last_line,
                    s.source_reaction.clone(),
                ));
                products.push(Product {
                    formula: s.formula.clone(),
                    charge,
                    nu,
                    water: s.water,
                    log10_beta: s.log10_beta,
                });
            }
            let hydroxide = d
                .phases
                .iter()
                .find(|p| p.id == "ferric_hydroxide_amorphous" && p.formula == "Fe(OH)3")
                .ok_or("Fe(OH)3(a) missing")?;
            for p in &d.phases {
                provenance.push((
                    p.id.clone(),
                    p.first_line,
                    p.last_line,
                    p.source_reaction.clone(),
                ));
            }
            Ok(IronAqueousModel {
                products,
                hydroxide_log_k: hydroxide.log10_k,
                temperature_k: d.temperature_k,
                source: d.source,
                provenance,
            })
        })
        .as_ref()
        .map_err(|e| Error::Data(e.clone()))
}

/// Component totals of an aqueous system (mol), water included.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Totals {
    pub comps: BTreeMap<Comp, f64>,
    pub water_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Speciation {
    /// (formula, aqueous mol), components and products.
    pub aqueous: Vec<(String, f64)>,
    pub ferric_hydroxide_mol: f64,
    pub water_mol: f64,
    pub ph: f64,
    pub ionic_strength: f64,
    /// Davies used above 0.5 mol/kg: quantitative values are extrapolated.
    pub concentrated: bool,
}

impl IronAqueousModel {
    /// Component stoichiometry of an inventory entry: (components, water).
    /// None for species outside the model (e.g. inert solids).
    pub fn decompose(&self, formula: &str, phase: &str) -> Option<(Vec<(Comp, f64)>, f64)> {
        match (formula, phase) {
            ("H2O", "l") => return Some((vec![], 1.0)),
            ("Fe(OH)3", "s") => return Some((vec![(Comp::Fe3, 1.0), (Comp::H, -3.0)], 3.0)),
            (_, "aq") => {}
            _ => return None,
        }
        if let Some(c) = Comp::ALL.into_iter().find(|c| c.formula() == formula) {
            return Some((vec![(c, 1.0)], 0.0));
        }
        self.products
            .iter()
            .find(|p| p.formula == formula)
            .map(|p| (p.nu.clone(), p.water))
    }

    /// All aqueous formulas the model can hold.
    pub fn aqueous_formulas(&self) -> Vec<String> {
        Comp::ALL
            .iter()
            .map(|c| c.formula().to_owned())
            .chain(self.products.iter().map(|p| p.formula.clone()))
            .collect()
    }

    /// Equilibrium speciation at 298.15 K, with Fe(OH)3(a) precipitating when
    /// supersaturated (and dissolving when undersaturated).
    pub fn speciate(&self, totals: &Totals) -> Result<Speciation, Error> {
        if !(totals.water_mol.is_finite() && totals.water_mol > 0.0) {
            return Err(Error::Input("aqueous system needs water"));
        }
        if totals.comps.values().any(|v| !v.is_finite()) {
            return Err(Error::Input("component totals must be finite"));
        }
        let present: Vec<Comp> = Comp::ALL
            .into_iter()
            .filter(|c| *c == Comp::H || totals.comps.get(c).copied().unwrap_or(0.0) > 0.0)
            .collect();
        for (c, v) in &totals.comps {
            if *c != Comp::H && *v < 0.0 {
                return Err(Error::Input("negative component total"));
            }
        }
        let products: Vec<&Product> = self
            .products
            .iter()
            .filter(|p| p.nu.iter().all(|(c, _)| present.contains(c)))
            .collect();
        let tot = |c: Comp| totals.comps.get(&c).copied().unwrap_or(0.0);
        let mut ln_m: BTreeMap<Comp, f64> = present
            .iter()
            .map(|c| {
                let guess = if *c == Comp::H {
                    1e-7
                } else {
                    tot(*c) / (totals.water_mol * WATER_KG_PER_MOL)
                };
                (*c, guess.ln())
            })
            .collect();
        let mut solid = 0.0_f64;
        let mut with_solid = false;
        let mut ionic = 0.0_f64;
        let ln10 = std::f64::consts::LN_10;
        let davies = |z: f64, i: f64| -> f64 {
            let s = i.sqrt();
            -DAVIES_A * z * z * (s / (1.0 + s) - 0.3 * i) * ln10
        };
        for _outer in 0..200 {
            let water_kg = |solid: f64, m: &BTreeMap<Comp, f64>| -> f64 {
                // Free water from the water balance (products consume water).
                let w = totals.water_mol;
                let mut used = 3.0 * solid;
                for p in &products {
                    let ln = ln_product(p, m, ionic, &davies);
                    used += p.water * ln.exp() * w * WATER_KG_PER_MOL;
                }
                (w - used).max(w * 0.5) * WATER_KG_PER_MOL
            };
            let mut converged = false;
            for _ in 0..200 {
                let w = water_kg(solid, &ln_m);
                let n = present.len() + usize::from(with_solid);
                let mut f = vec![0.0; n];
                let mut jac = vec![vec![0.0; n]; n];
                let mut scale = vec![0.0; n];
                for (i, c) in present.iter().enumerate() {
                    let m_free = ln_m[c].exp();
                    f[i] = m_free * w - tot(*c);
                    scale[i] = m_free * w + tot(*c).abs();
                    jac[i][i] += m_free * w;
                    for p in &products {
                        let nu = p.nu.iter().find(|(x, _)| x == c).map_or(0.0, |(_, v)| *v);
                        if nu == 0.0 {
                            continue;
                        }
                        let mj = ln_product(p, &ln_m, ionic, &davies).exp() * w;
                        f[i] += nu * mj;
                        scale[i] += (nu * mj).abs();
                        for (k, d) in present.iter().enumerate() {
                            let nud = p.nu.iter().find(|(x, _)| x == d).map_or(0.0, |(_, v)| *v);
                            jac[i][k] += nu * nud * mj;
                        }
                    }
                    if with_solid {
                        let nu = match c {
                            Comp::Fe3 => 1.0,
                            Comp::H => -3.0,
                            _ => 0.0,
                        };
                        f[i] += nu * solid;
                        scale[i] += (nu * solid).abs();
                        jac[i][n - 1] = nu;
                    }
                }
                if with_solid {
                    // ln IAP - ln K = 0: ln a(Fe3+) - 3 ln a(H+) - ln K.
                    let fe = ln_m[&Comp::Fe3] + davies(3.0, ionic);
                    let h = ln_m[&Comp::H] + davies(1.0, ionic);
                    f[n - 1] = fe - 3.0 * h - self.hydroxide_log_k * ln10;
                    scale[n - 1] = 1.0;
                    for (k, d) in present.iter().enumerate() {
                        jac[n - 1][k] = match d {
                            Comp::Fe3 => 1.0,
                            Comp::H => -3.0,
                            _ => 0.0,
                        };
                    }
                }
                let worst = f
                    .iter()
                    .zip(&scale)
                    .map(|(v, s)| v.abs() / s.max(1e-300))
                    .fold(0.0_f64, f64::max);
                if worst < 1e-13 {
                    converged = true;
                    break;
                }
                let rhs: Vec<f64> = f.iter().map(|v| -v).collect();
                let step = super::equilibrium::solve_dense(jac, rhs)
                    .ok_or(Error::Solve("singular aqueous system"))?;
                let biggest = step
                    .iter()
                    .take(present.len())
                    .fold(0.0_f64, |m, v| m.max(v.abs()));
                let damp = if biggest > 2.0 { 2.0 / biggest } else { 1.0 };
                for (i, c) in present.iter().enumerate() {
                    *ln_m.get_mut(c).expect("present") += damp * step[i];
                }
                if with_solid {
                    solid += damp * step[n - 1];
                }
            }
            if !converged {
                return Err(Error::Solve("aqueous speciation did not converge"));
            }
            // Phase check for Fe(OH)3(a).
            let si = if present.contains(&Comp::Fe3) {
                ln_m[&Comp::Fe3] + davies(3.0, ionic)
                    - 3.0 * (ln_m[&Comp::H] + davies(1.0, ionic))
                    - self.hydroxide_log_k * ln10
            } else {
                f64::NEG_INFINITY
            };
            if !with_solid && si > 1e-10 {
                with_solid = true;
                continue;
            }
            if with_solid && solid < 0.0 {
                with_solid = false;
                solid = 0.0;
                continue;
            }
            // Ionic strength update (fixed point).
            let w = water_kg(solid, &ln_m);
            let mut i_new = 0.0;
            for c in &present {
                i_new += 0.5 * c.charge().powi(2) * ln_m[c].exp();
            }
            for p in &products {
                i_new += 0.5 * p.charge.powi(2) * ln_product(p, &ln_m, ionic, &davies).exp();
            }
            let done = (i_new - ionic).abs() <= 1e-12 * i_new.max(1e-12);
            ionic = i_new;
            if done {
                let mut aqueous = Vec::new();
                let mut water_used = 3.0 * solid;
                for c in &present {
                    aqueous.push((c.formula().to_owned(), ln_m[c].exp() * w));
                }
                for p in &products {
                    let n = ln_product(p, &ln_m, ionic, &davies).exp() * w;
                    water_used += p.water * n;
                    aqueous.push((p.formula.clone(), n));
                }
                let ph = -(ln_m[&Comp::H] + davies(1.0, ionic)) / ln10;
                return Ok(Speciation {
                    aqueous,
                    ferric_hydroxide_mol: if with_solid { solid } else { 0.0 },
                    water_mol: totals.water_mol - water_used,
                    ph,
                    ionic_strength: ionic,
                    concentrated: ionic > DAVIES_LIMIT,
                });
            }
        }
        Err(Error::Solve("ionic strength did not converge"))
    }
}

/// ln of the molality of a product species.
fn ln_product(
    p: &Product,
    ln_m: &BTreeMap<Comp, f64>,
    ionic: f64,
    davies: &impl Fn(f64, f64) -> f64,
) -> f64 {
    let mut ln = p.log10_beta * std::f64::consts::LN_10 - davies(p.charge, ionic);
    for (c, nu) in &p.nu {
        ln += nu * (ln_m[c] + davies(c.charge(), ionic));
    }
    ln
}

/// Result of digesting a sample in hydrochloric acid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Digestion {
    /// Dissolved components (mol): Fe3, Fe2, Ca; H consumed is negative.
    pub dissolved: BTreeMap<Comp, f64>,
    pub water_formed_mol: f64,
    /// Gases set free: H2 from metallic iron, CO2 from calcite (mol).
    pub hydrogen_mol: f64,
    pub carbon_dioxide_mol: f64,
    /// Insoluble residue left (quartz, carbon), mol.
    pub residue: Vec<(Species, f64)>,
    /// Fraction of each acid-soluble phase dissolved (1 = acid sufficient).
    pub fraction_dissolved: f64,
}

/// Wustite Fe0.947O: iron(III) per formula unit from charge balance
/// (2x + 3y = 2, x + y = 0.947).
const WUSTITE_FE3: f64 = 2.0 - 2.0 * 0.947;
const WUSTITE_FE2: f64 = 0.947 - WUSTITE_FE3;

/// Digest a dry sample lot in an amount of free acid (mol H+). Iron phases,
/// lime and calcite dissolve; quartz and carbon do not. With too little acid
/// every soluble phase dissolves to the same fraction [simplification].
pub fn digest(sample: &Lot, acid_h_mol: f64) -> Result<Digestion, Error> {
    if !super::nonnegative(acid_h_mol) {
        return Err(Error::Input("acid amount must be nonnegative"));
    }
    let mut demand = 0.0;
    let mut residue = Vec::new();
    for c in &sample.components {
        match c {
            Component::Phase { species, mol } => {
                demand += mol
                    * match species {
                        Species::Hematite => 6.0,
                        Species::Magnetite => 8.0,
                        Species::Wustite => 2.0,
                        Species::Iron => 2.0,
                        Species::Lime | Species::Calcite => 2.0,
                        // MET1d-2b: the ore's clay stays with the insoluble
                        // residue [simplification: hot acid attacks kaolinite
                        // a little].
                        Species::Quartz | Species::Carbon | Species::Kaolinite => {
                            residue.push((*species, *mol));
                            0.0
                        }
                        _ => return Err(Error::Input("sample phase outside the assay model")),
                    };
            }
            _ => {
                return Err(Error::Input(
                    "the assay takes dry mineral samples of known phases only",
                ));
            }
        }
    }
    let fraction = if demand > acid_h_mol {
        acid_h_mol / demand
    } else {
        1.0
    };
    let mut out = Digestion {
        dissolved: BTreeMap::new(),
        water_formed_mol: 0.0,
        hydrogen_mol: 0.0,
        carbon_dioxide_mol: 0.0,
        residue,
        fraction_dissolved: fraction,
    };
    let mut add = |c: Comp, v: f64| *out.dissolved.entry(c).or_insert(0.0) += v;
    let mut water = 0.0;
    let (mut h2, mut co2) = (0.0, 0.0);
    for c in &sample.components {
        if let Component::Phase { species, mol } = c {
            let n = mol * fraction;
            let left = mol - n;
            match species {
                Species::Hematite => {
                    add(Comp::Fe3, 2.0 * n);
                    add(Comp::H, -6.0 * n);
                    water += 3.0 * n;
                }
                Species::Magnetite => {
                    add(Comp::Fe3, 2.0 * n);
                    add(Comp::Fe2, n);
                    add(Comp::H, -8.0 * n);
                    water += 4.0 * n;
                }
                Species::Wustite => {
                    add(Comp::Fe3, WUSTITE_FE3 * n);
                    add(Comp::Fe2, WUSTITE_FE2 * n);
                    add(Comp::H, -2.0 * n);
                    water += n;
                }
                Species::Iron => {
                    add(Comp::Fe2, n);
                    add(Comp::H, -2.0 * n);
                    h2 += n;
                }
                Species::Lime => {
                    add(Comp::Ca, n);
                    add(Comp::H, -2.0 * n);
                    water += n;
                }
                Species::Calcite => {
                    add(Comp::Ca, n);
                    add(Comp::H, -2.0 * n);
                    water += n;
                    co2 += n;
                }
                _ => continue,
            }
            if left > 0.0 {
                out.residue.push((*species, left));
            }
        }
    }
    out.water_formed_mol = water;
    out.hydrogen_mol = h2;
    out.carbon_dioxide_mol = co2;
    Ok(out)
}

/// Mass factor 2 Fe / Fe2O3 of the gravimetric calculation.
pub fn gravimetric_factor(elements: &ElementTable) -> Result<f64, Error> {
    let fe = super::lot::molar_mass("Fe", elements)?;
    Ok(2.0 * fe / species_molar_mass(Species::Hematite, elements)?)
}

/// Lowest ignition temperature accepted as reaching anhydrous Fe2O3 at
/// constant mass [provisional, MET1b-1: no sourced dehydration data yet].
pub const MINIMUM_IGNITION_K: f64 = 873.15;
