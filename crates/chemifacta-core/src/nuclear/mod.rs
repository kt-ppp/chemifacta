//! NUC1a: radioactive decay core. A table of selected natural nuclides
//! (NUBASE2020, CC BY 3.0), exact decay of nuclide inventories, and the
//! conserved quantities (mass number, nuclei, charge, mass-energy).
//!
//! Scope (docs/design/nuc1-nuclear.md): decay of the natural series plus K-40,
//! Rb-87 and C-14. The table holds no fission, neutron-reaction, enrichment or
//! Z > 92 data, and nothing here can be asked about them: such nuclides are
//! refused with [`NuclearError::OutOfScope`].
//!
//! Decay is the exact solution of the linear decay equations (Bateman),
//! evaluated as a matrix exponential in double-double arithmetic, so a
//! one-year step and 365 one-day steps agree and populations far below the
//! `f64` noise floor of the chain are still resolved.

mod bench;
mod dd;
pub mod dose;
mod inventory;
pub mod measure;
pub mod ore;
mod propagator;
pub mod radiation;
pub mod radiochem;
pub mod works;

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use thiserror::Error;

use crate::element::ElementTable;

pub use bench::{
    ExposureEntry, ExposureLog, Measurement, NuclearBench, scale_dose_rate_by_distance,
};
pub use inventory::{Emissions, NuclideInventory};
pub use propagator::DecayPropagator;

/// Avogadro constant (SI 2019, exact), 1/mol.
pub const AVOGADRO: f64 = 6.022_140_76e23;
/// Atomic mass unit in keV/c², CODATA 2018.
pub const ATOMIC_MASS_UNIT_KEV: f64 = 931_494.102_42;
/// Longest step the propagator accepts (about 3×10¹² years).
pub const MAX_DURATION_S: f64 = 1e20;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum NuclearError {
    #[error("{0:?} is not a nuclide name (expected such as \"U-238\" or \"Pa-234m\")")]
    InvalidId(String),
    #[error(
        "nuclide {0} is outside the NUC1 table (only the natural decay series, K-40, Rb-87 and C-14 are modelled)"
    )]
    OutOfScope(String),
    #[error("amount must be a finite, non-negative number of moles")]
    InvalidAmount,
    #[error("duration must be finite, not negative and at most 1e20 s")]
    InvalidDuration,
    #[error("not enough {0} in the inventory")]
    Insufficient(String),
    #[error("element {0} has no complete natural isotopic composition in the table")]
    NoNaturalComposition(String),
    #[error("invalid nuclear data: {0}")]
    InvalidData(String),
    #[error("invalid nuclear TOML: {0}")]
    Toml(String),
}

impl NuclearError {
    /// Stable key for the UI text layer (upstream crates carry no Japanese text).
    pub fn key(&self) -> &'static str {
        match self {
            NuclearError::InvalidId(_) => "nuclear.invalid_id",
            NuclearError::OutOfScope(_) => "nuclear.out_of_scope",
            NuclearError::InvalidAmount => "nuclear.invalid_amount",
            NuclearError::InvalidDuration => "nuclear.invalid_duration",
            NuclearError::Insufficient(_) => "nuclear.insufficient",
            NuclearError::NoNaturalComposition(_) => "nuclear.no_natural_composition",
            NuclearError::InvalidData(_) => "nuclear.invalid_data",
            NuclearError::Toml(_) => "nuclear.invalid_data",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecayKind {
    Alpha,
    BetaMinus,
    /// Electron capture (and the rare β⁺ branch, not told apart: simplification).
    ElectronCapture,
    IsomericTransition,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecayMode {
    pub kind: DecayKind,
    /// Branching fraction, renormalised so the modes of a nuclide sum to 1.
    pub fraction: f64,
    /// Index of the daughter in [`NuclideTable::nuclides`].
    pub daughter: usize,
    /// Total decay energy (neutrino share included), keV, from atomic mass excesses.
    pub q_kev: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Nuclide {
    pub id: String,
    pub z: u8,
    pub a: u16,
    pub isomer: bool,
    pub mass_excess_kev: f64,
    pub mass_excess_unc_kev: f64,
    pub excitation_kev: Option<f64>,
    pub abundance_percent: Option<f64>,
    pub half_life_s: Option<f64>,
    pub half_life_unc_s: Option<f64>,
    /// Percent of decays in modes the table does not follow (daughter outside
    /// the table, fission, cluster emission, double beta decay).
    pub omitted_percent: f64,
    pub modes: Vec<DecayMode>,
}

impl Nuclide {
    pub fn is_stable(&self) -> bool {
        self.half_life_s.is_none()
    }

    /// Decay constant, 1/s.
    pub fn decay_constant(&self) -> Option<f64> {
        self.half_life_s.map(|t| std::f64::consts::LN_2 / t)
    }

    /// Atomic mass in g/mol: (A + mass excess / u). The tiny difference of the
    /// molar mass constant from 1 g/mol (3.5×10⁻¹⁰) is ignored (simplification).
    pub fn molar_mass_g(&self) -> f64 {
        f64::from(self.a) + self.mass_excess_kev / ATOMIC_MASS_UNIT_KEV
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMode {
    kind: DecayKind,
    fraction: f64,
    daughter: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNuclide {
    id: String,
    atomic_number: u8,
    mass_number: u16,
    isomer: u8,
    mass_excess_kev: f64,
    mass_excess_unc_kev: f64,
    excitation_kev: Option<f64>,
    abundance_percent: Option<f64>,
    stable: bool,
    half_life_s: Option<f64>,
    half_life_unc_s: Option<f64>,
    omitted_percent: Option<f64>,
    modes: Vec<RawMode>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: u32,
    dataset: String,
    source: String,
    accessed: String,
    citation: String,
    license: String,
    year_seconds: f64,
    nuclides: Vec<RawNuclide>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NuclideTable {
    pub dataset: String,
    pub source: String,
    pub accessed: String,
    pub citation: String,
    pub license: String,
    nuclides: Vec<Nuclide>,
    index: BTreeMap<String, usize>,
    /// Connected groups of nuclides linked by decay (He-4 is not a daughter).
    components: Vec<Vec<usize>>,
}

/// Splits `Sym-A` or `Sym-Am` into (symbol, mass number, isomer).
fn parse_id(id: &str) -> Option<(&str, u16, bool)> {
    let (sym, rest) = id.split_once('-')?;
    if sym.is_empty() || sym.len() > 2 || !sym.chars().next()?.is_ascii_uppercase() {
        return None;
    }
    if !sym.chars().skip(1).all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let (digits, isomer) = match rest.strip_suffix('m') {
        Some(d) => (d, true),
        None => (rest, false),
    };
    if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((sym, digits.parse().ok()?, isomer))
}

fn invalid(msg: impl Into<String>) -> NuclearError {
    NuclearError::InvalidData(msg.into())
}

impl NuclideTable {
    pub fn builtin() -> Result<Arc<NuclideTable>, NuclearError> {
        static TABLE: OnceLock<Result<Arc<NuclideTable>, NuclearError>> = OnceLock::new();
        TABLE
            .get_or_init(|| {
                Self::from_toml(include_str!("../../../../data/nuclear/nuclides.toml"))
                    .map(Arc::new)
            })
            .clone()
    }

    pub fn from_toml(input: &str) -> Result<NuclideTable, NuclearError> {
        let doc: Document = toml::from_str(input).map_err(|e| NuclearError::Toml(e.to_string()))?;
        if doc.schema_version != 1 {
            return Err(invalid("unsupported nuclide table schema"));
        }
        if doc.year_seconds != 31_557_600.0 {
            return Err(invalid("half-lives must use the Julian year"));
        }
        let elements = ElementTable::builtin().map_err(|e| invalid(e.to_string()))?;
        let mut raws = doc.nuclides;
        raws.sort_by_key(|r| (r.atomic_number, r.mass_number, r.isomer));
        let mut index = BTreeMap::new();
        for (i, r) in raws.iter().enumerate() {
            let (sym, a, isomer) =
                parse_id(&r.id).ok_or_else(|| NuclearError::InvalidId(r.id.clone()))?;
            let element = elements
                .get(sym)
                .ok_or_else(|| NuclearError::InvalidId(r.id.clone()))?;
            if element.atomic_number != r.atomic_number
                || a != r.mass_number
                || isomer != (r.isomer == 1)
                || r.isomer > 1
            {
                return Err(invalid(format!("{} does not match its numbers", r.id)));
            }
            if r.atomic_number > 92 {
                return Err(NuclearError::OutOfScope(r.id.clone()));
            }
            if index.insert(r.id.clone(), i).is_some() {
                return Err(invalid(format!("duplicate nuclide {}", r.id)));
            }
        }
        let helium_excess = index
            .get("He-4")
            .map(|&i| raws[i].mass_excess_kev)
            .ok_or_else(|| invalid("He-4 is required for alpha decay"))?;
        let mut nuclides = Vec::with_capacity(raws.len());
        for r in &raws {
            let stable_ok = r.stable == r.half_life_s.is_none() && r.stable == r.modes.is_empty();
            if !stable_ok {
                return Err(invalid(format!(
                    "{}: stability, half-life and modes disagree",
                    r.id
                )));
            }
            if let Some(t) = r.half_life_s
                && !(t.is_finite() && t > 0.0)
            {
                return Err(invalid(format!("{}: bad half-life", r.id)));
            }
            let omitted = r.omitted_percent.unwrap_or(0.0);
            if !(0.0..=0.1).contains(&omitted) {
                return Err(invalid(format!("{}: omitted branches exceed 0.1 %", r.id)));
            }
            let sum: f64 = r.modes.iter().map(|m| m.fraction).sum();
            if !r.modes.is_empty() && (sum - 1.0).abs() > 1e-9 {
                return Err(invalid(format!(
                    "{}: branching fractions sum to {sum}",
                    r.id
                )));
            }
            let mut modes = Vec::new();
            for m in &r.modes {
                let d = *index
                    .get(&m.daughter)
                    .ok_or_else(|| NuclearError::OutOfScope(m.daughter.clone()))?;
                let dr = &raws[d];
                let (dz, da, parent_iso, daughter_iso) = (
                    dr.atomic_number,
                    dr.mass_number,
                    r.isomer == 1,
                    dr.isomer == 1,
                );
                let (z, a) = (r.atomic_number, r.mass_number);
                let (ok, q) = match m.kind {
                    DecayKind::Alpha => (
                        dz + 2 == z && da + 4 == a,
                        r.mass_excess_kev - dr.mass_excess_kev - helium_excess,
                    ),
                    DecayKind::BetaMinus => (
                        dz == z + 1 && da == a,
                        r.mass_excess_kev - dr.mass_excess_kev,
                    ),
                    DecayKind::ElectronCapture => (
                        dz + 1 == z && da == a,
                        r.mass_excess_kev - dr.mass_excess_kev,
                    ),
                    DecayKind::IsomericTransition => (
                        dz == z && da == a && parent_iso && !daughter_iso,
                        r.mass_excess_kev - dr.mass_excess_kev,
                    ),
                };
                if !ok {
                    return Err(invalid(format!(
                        "{} -> {}: numbers do not balance",
                        r.id, m.daughter
                    )));
                }
                // Q > 0 for every branch also makes the decay graph acyclic: the
                // mass excess strictly decreases along every edge.
                if !(q > 0.0 && q.is_finite()) {
                    return Err(invalid(format!(
                        "{} -> {}: Q is not positive",
                        r.id, m.daughter
                    )));
                }
                modes.push(DecayMode {
                    kind: m.kind,
                    fraction: m.fraction / sum,
                    daughter: d,
                    q_kev: q,
                });
            }
            nuclides.push(Nuclide {
                id: r.id.clone(),
                z: r.atomic_number,
                a: r.mass_number,
                isomer: r.isomer == 1,
                mass_excess_kev: r.mass_excess_kev,
                mass_excess_unc_kev: r.mass_excess_unc_kev,
                excitation_kev: r.excitation_kev,
                abundance_percent: r.abundance_percent,
                half_life_s: r.half_life_s,
                half_life_unc_s: r.half_life_unc_s,
                omitted_percent: omitted,
                modes,
            });
        }
        let components = components_of(&nuclides);
        Ok(NuclideTable {
            dataset: doc.dataset,
            source: doc.source,
            accessed: doc.accessed,
            citation: doc.citation,
            license: doc.license,
            nuclides,
            index,
            components,
        })
    }

    pub fn nuclides(&self) -> &[Nuclide] {
        &self.nuclides
    }

    pub fn len(&self) -> usize {
        self.nuclides.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nuclides.is_empty()
    }

    /// Looks a nuclide up by name. A well-formed nuclide that the table does
    /// not hold (any Z > 92, fission products, other isotopes) is
    /// [`NuclearError::OutOfScope`], never a guessed value.
    pub fn index_of(&self, id: &str) -> Result<usize, NuclearError> {
        if let Some(&i) = self.index.get(id) {
            return Ok(i);
        }
        let (sym, _, _) = parse_id(id).ok_or_else(|| NuclearError::InvalidId(id.to_string()))?;
        let known = ElementTable::builtin()
            .map(|t| t.get(sym).is_some())
            .unwrap_or(false);
        if known {
            Err(NuclearError::OutOfScope(id.to_string()))
        } else {
            Err(NuclearError::InvalidId(id.to_string()))
        }
    }

    pub fn get(&self, id: &str) -> Result<&Nuclide, NuclearError> {
        self.index_of(id).map(|i| &self.nuclides[i])
    }

    pub(crate) fn components(&self) -> &[Vec<usize>] {
        &self.components
    }

    /// Total decay energy along the main decay chain from `from` to the stable
    /// end, following the most probable branch at each step, keV.
    pub fn main_chain_q_kev(&self, from: &str) -> Result<f64, NuclearError> {
        let mut i = self.index_of(from)?;
        let mut q = 0.0;
        loop {
            let n = &self.nuclides[i];
            let Some(best) = n.modes.iter().fold(None::<&DecayMode>, |acc, m| match acc {
                Some(b) if b.fraction >= m.fraction => Some(b),
                _ => Some(m),
            }) else {
                return Ok(q);
            };
            q += best.q_kev;
            i = best.daughter;
        }
    }
}

fn components_of(nuclides: &[Nuclide]) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..nuclides.len()).collect();
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    for (i, n) in nuclides.iter().enumerate() {
        for m in &n.modes {
            let (a, b) = (find(&mut parent, i), find(&mut parent, m.daughter));
            if a != b {
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..nuclides.len() {
        let r = find(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    groups.into_values().filter(|g| g.len() > 1).collect()
}
