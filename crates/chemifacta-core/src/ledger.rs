//! Versioned substance identities and evidence. This registry never changes the
//! active species, reaction models, inventory keys, or their numerical results.
use crate::{
    element::ElementTable,
    formula::Formula,
    provenance::Validity,
    species::{Phase, Species},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};
use thiserror::Error;

mod packs;
pub mod polymer;
pub const VERSION: &str = "ledger-1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Cleared,
    OnHold,
    Unconfirmed,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub citation: String,
    pub url: String,
    pub retrieved: String,
    pub revision: String,
    pub sha256: String,
    pub permission: Permission,
    pub terms_quote: String,
    pub terms_url: String,
    pub scope: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Molecule,
    Ion,
    Element,
    Crystal,
    Amorphous,
    Polymer,
    Material,
    NaturalFeed,
    Family,
    Method,
    Grade,
    Formulation,
    Alias,
    /// POLY1a: a repeat unit, end group, bridge or substituent.
    PolymerFragment,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    One,
    Two,
    Three,
    Grade,
    Formulation,
    Duplicate,
}
/// No values in an L0 record. Names cannot make a material visible or reactive.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub kind: Kind,
    pub priority: Priority,
    pub domain: String,
    pub source: String,
    pub duplicate_of: Option<String>,
    pub structure: Option<Structure>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    pub formula: Option<String>,
    pub phase: Option<String>,
    pub description: String,
    /// Unknown composition is explicit; never a fictitious fixed molecular formula.
    pub components: Vec<String>,
    /// Molecular structure graph for canonical chemical identities (ORG1b).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<MolecularGraph>,
    /// POLY1a: the graph of a polymer fragment (records of that kind only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fragment: Option<polymer::Fragment>,
    /// POLY1a: what a polymer is made of (polymer records only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polymer: Option<polymer::PolymerIdentity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AtomStereo {
    TetrahedralCw,
    TetrahedralCcw,
    R,
    S,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BondStereo {
    E,
    Z,
    Cis,
    Trans,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphAtom {
    pub element: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isotope: Option<u16>,
    #[serde(default)]
    pub formal_charge: i32,
    /// Attached natural-abundance neutral hydrogens not listed as separate atom nodes.
    #[serde(default)]
    pub hydrogens: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stereo: Option<AtomStereo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphBond {
    pub atoms: [usize; 2],
    pub order: u8,
    #[serde(default)]
    pub aromatic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stereo: Option<BondStereo>,
}

/// Molecular structure graph attached to a canonical ledger record (ORG1b).
/// SMILES and InChI are cross-check annotations and never alter the canonical record ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MolecularGraph {
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chebi_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smiles: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inchi: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inchi_key: Option<String>,
    pub atoms: Vec<GraphAtom>,
    #[serde(default)]
    pub bonds: Vec<GraphBond>,
}

impl MolecularGraph {
    /// Elemental composition computed directly from the graph's atoms and attached hydrogens.
    pub fn composition(&self) -> Result<BTreeMap<String, u32>, LedgerError> {
        if self.atoms.is_empty() {
            return Err(invalid("molecular graph must have at least one atom"));
        }
        let mut counts: BTreeMap<String, u32> = BTreeMap::new();
        for atom in &self.atoms {
            let entry = counts.entry(atom.element.clone()).or_default();
            *entry = entry
                .checked_add(1)
                .ok_or_else(|| invalid("atom count overflow in molecular graph"))?;
            if atom.hydrogens > 0 {
                let h_entry = counts.entry("H".to_owned()).or_default();
                *h_entry = h_entry
                    .checked_add(atom.hydrogens)
                    .ok_or_else(|| invalid("hydrogen count overflow in molecular graph"))?;
            }
        }
        Ok(counts)
    }

    /// Net integer formal charge computed directly from the graph's atoms.
    pub fn net_charge(&self) -> Result<i32, LedgerError> {
        let mut charge = 0_i32;
        for atom in &self.atoms {
            charge = charge
                .checked_add(atom.formal_charge)
                .ok_or_else(|| invalid("formal charge overflow in molecular graph"))?;
        }
        Ok(charge)
    }

    /// Validate graph topology, element symbols, isotopes, bond orders, stereo,
    /// connectedness, organic valences, and exact match with `expected_formula`.
    pub fn validate(
        &self,
        expected_formula: &Formula,
        elements: &ElementTable,
    ) -> Result<(), LedgerError> {
        self.validate_open(expected_formula, elements, &[])
    }

    /// [`Self::validate`] for a fragment: `open[i]` is the order of the
    /// bonds atom `i` leaves open to other fragments (they count toward its
    /// valence).
    pub(crate) fn validate_open(
        &self,
        expected_formula: &Formula,
        elements: &ElementTable,
        open: &[u32],
    ) -> Result<(), LedgerError> {
        if !text(&self.source) {
            return Err(invalid("molecular graph requires a source ID"));
        }
        for opt in [&self.chebi_id, &self.smiles, &self.inchi, &self.inchi_key]
            .into_iter()
            .flatten()
        {
            if !text(opt) {
                return Err(invalid("empty molecular graph annotation"));
            }
        }
        if self.atoms.is_empty() {
            return Err(invalid("molecular graph must have at least one atom"));
        }
        let n = self.atoms.len();
        for (idx, atom) in self.atoms.iter().enumerate() {
            let el = elements.get(&atom.element).ok_or_else(|| {
                invalid(format!("unknown element {:?} at atom {idx}", atom.element))
            })?;
            if atom.element == "H" && atom.hydrogens > 0 {
                return Err(invalid(format!(
                    "explicit H atom {idx} cannot carry implicit hydrogens"
                )));
            }
            if let Some(mass_number) = atom.isotope
                && (mass_number < u16::from(el.atomic_number) || mass_number > 350)
            {
                return Err(invalid(format!(
                    "invalid isotope mass number {mass_number} for {} at atom {idx}",
                    atom.element
                )));
            }
        }
        let mut seen_edges = BTreeSet::new();
        let mut bond_order_sum = vec![0_u32; n];
        let mut adj = vec![Vec::<usize>::new(); n];
        for (bidx, bond) in self.bonds.iter().enumerate() {
            let [u, v] = bond.atoms;
            if u >= n || v >= n || u == v {
                return Err(invalid(format!(
                    "invalid bond endpoints [{u}, {v}] at bond {bidx} (atom count {n})"
                )));
            }
            if !(1..=3).contains(&bond.order) {
                return Err(invalid(format!(
                    "invalid bond order {} at bond {bidx}",
                    bond.order
                )));
            }
            if bond.stereo.is_some() && bond.order != 2 {
                return Err(invalid(format!(
                    "bond stereo requires a double bond at bond {bidx}"
                )));
            }
            let edge = (u.min(v), u.max(v));
            if !seen_edges.insert(edge) {
                return Err(invalid(format!(
                    "duplicate bond between atoms {} and {}",
                    edge.0, edge.1
                )));
            }
            bond_order_sum[u] += u32::from(bond.order);
            bond_order_sum[v] += u32::from(bond.order);
            adj[u].push(v);
            adj[v].push(u);
        }
        if n > 1 {
            let mut visited = vec![false; n];
            let mut stack = vec![0_usize];
            visited[0] = true;
            let mut count = 1_usize;
            while let Some(u) = stack.pop() {
                for &v in &adj[u] {
                    if !visited[v] {
                        visited[v] = true;
                        count += 1;
                        stack.push(v);
                    }
                }
            }
            if count != n {
                return Err(invalid("disconnected molecular graph"));
            }
        }
        for (idx, atom) in self.atoms.iter().enumerate() {
            let valence =
                bond_order_sum[idx] + atom.hydrogens + open.get(idx).copied().unwrap_or(0);
            let ok = match (atom.element.as_str(), atom.formal_charge) {
                ("H", 0) => valence == 1,
                ("H", 1 | -1) => valence == 0,
                ("C", 0) => valence == 4,
                ("C", 1 | -1) => valence == 3,
                ("N", 0) => valence == 3 || valence == 5,
                ("N", 1) => valence == 4,
                ("N", -1) => valence == 2,
                ("O", 0) => valence == 2,
                ("O", 1) => valence == 3,
                ("O", -1) => valence == 1,
                ("F" | "Cl" | "Br" | "I", 0) => valence == 1,
                ("F" | "Cl" | "Br" | "I", -1) => valence == 0,
                _ => true,
            };
            if !ok {
                return Err(invalid(format!(
                    "invalid valence {valence} for {} (formal_charge {}) at atom {idx}",
                    atom.element, atom.formal_charge
                )));
            }
        }
        let comp = self.composition()?;
        if &comp != expected_formula.composition() {
            return Err(invalid(format!(
                "molecular graph composition {comp:?} does not match formula {:?}",
                expected_formula.composition()
            )));
        }
        let charge = self.net_charge()?;
        if charge != expected_formula.charge_number() {
            return Err(invalid(format!(
                "molecular graph net charge {charge} does not match formula charge {}",
                expected_formula.charge_number()
            )));
        }
        Ok(())
    }

    /// True if `self` and `other` have identical molecular graph connectivity,
    /// atom identities (element, isotope, formal charge, attached hydrogens, atom stereo),
    /// and bond types (aromatic bonds match across Kekule shifts; non-aromatic bonds
    /// match by order and bond stereo), independent of atom index ordering or SMILES/InChI strings.
    pub fn is_isomorphic_to(&self, other: &Self) -> bool {
        let mut a = self.clone();
        let mut b = other.clone();
        a.fold_explicit_hydrogens();
        b.fold_explicit_hydrogens();
        let n = a.atoms.len();
        if n != b.atoms.len() || a.bonds.len() != b.bonds.len() {
            return false;
        }
        if n == 0 {
            return true;
        }
        // Build adjacency signatures per atom: (aromatic_deg, non_arom_order_sum, total_deg)
        let adj_a = a.adjacency_table();
        let adj_b = b.adjacency_table();
        let sig_a: Vec<_> = (0..n).map(|i| a.atom_signature(i, &adj_a[i])).collect();
        let sig_b: Vec<_> = (0..n).map(|i| b.atom_signature(i, &adj_b[i])).collect();
        let mut sorted_a = sig_a.clone();
        let mut sorted_b = sig_b.clone();
        sorted_a.sort();
        sorted_b.sort();
        if sorted_a != sorted_b {
            return false;
        }
        // Order atoms of `a` by rarest signature first for fast backtracking.
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| {
            let matches = sig_b.iter().filter(|&&s| s == sig_a[i]).count();
            (matches, std::cmp::Reverse(adj_a[i].len()), i)
        });
        let mut map_a_to_b = vec![None::<usize>; n];
        let mut used_b = vec![false; n];
        #[allow(clippy::too_many_arguments)]
        fn search(
            step: usize,
            order: &[usize],
            sig_a: &[AtomSig<'_>],
            sig_b: &[AtomSig<'_>],
            adj_a: &[Vec<(usize, EdgeLabel)>],
            adj_b: &[Vec<(usize, EdgeLabel)>],
            map_a_to_b: &mut [Option<usize>],
            used_b: &mut [bool],
        ) -> bool {
            if step == order.len() {
                return true;
            }
            let u = order[step];
            for v in 0..sig_b.len() {
                if used_b[v] || sig_a[u] != sig_b[v] {
                    continue;
                }
                let consistent = adj_a[u].iter().all(|&(u2, edge_label)| {
                    if let Some(v2) = map_a_to_b[u2] {
                        adj_b[v].contains(&(v2, edge_label))
                    } else {
                        true
                    }
                });
                if !consistent {
                    continue;
                }
                map_a_to_b[u] = Some(v);
                used_b[v] = true;
                if search(
                    step + 1,
                    order,
                    sig_a,
                    sig_b,
                    adj_a,
                    adj_b,
                    map_a_to_b,
                    used_b,
                ) {
                    return true;
                }
                map_a_to_b[u] = None;
                used_b[v] = false;
            }
            false
        }
        search(
            0,
            &order,
            &sig_a,
            &sig_b,
            &adj_a,
            &adj_b,
            &mut map_a_to_b,
            &mut used_b,
        )
    }

    fn fold_explicit_hydrogens(&mut self) {
        // Fold explicit natural-abundance neutral H atom nodes bonded by a single bond
        // to a non-H atom into that heavy atom's `hydrogens` count so heavy-atom and
        // explicit-H representations compare identically.
        if self.atoms.iter().all(|a| a.element != "H") {
            return;
        }
        let n = self.atoms.len();
        let mut degree = vec![0_usize; n];
        for b in &self.bonds {
            degree[b.atoms[0]] += 1;
            degree[b.atoms[1]] += 1;
        }
        let mut remove = vec![false; n];
        for b in &self.bonds {
            if b.order != 1 || b.aromatic || b.stereo.is_some() {
                continue;
            }
            let [u, v] = b.atoms;
            for (h_idx, heavy_idx) in [(u, v), (v, u)] {
                let h_atom = &self.atoms[h_idx];
                if h_atom.element == "H"
                    && h_atom.isotope.is_none()
                    && h_atom.formal_charge == 0
                    && h_atom.hydrogens == 0
                    && h_atom.stereo.is_none()
                    && degree[h_idx] == 1
                    && self.atoms[heavy_idx].element != "H"
                {
                    remove[h_idx] = true;
                    self.atoms[heavy_idx].hydrogens += 1;
                }
            }
        }
        if !remove.iter().any(|&r| r) {
            return;
        }
        let mut new_index = vec![None::<usize>; n];
        let mut kept_atoms = Vec::new();
        for (i, atom) in self.atoms.drain(..).enumerate() {
            if !remove[i] {
                new_index[i] = Some(kept_atoms.len());
                kept_atoms.push(atom);
            }
        }
        self.atoms = kept_atoms;
        self.bonds = self
            .bonds
            .drain(..)
            .filter_map(|mut b| {
                let u = new_index[b.atoms[0]]?;
                let v = new_index[b.atoms[1]]?;
                b.atoms = [u, v];
                Some(b)
            })
            .collect();
    }

    fn adjacency_table(&self) -> Vec<Vec<(usize, EdgeLabel)>> {
        let mut adj = vec![Vec::new(); self.atoms.len()];
        for b in &self.bonds {
            let label = EdgeLabel {
                effective_order: if b.aromatic { 0 } else { b.order },
                aromatic: b.aromatic,
                stereo: b.stereo,
            };
            adj[b.atoms[0]].push((b.atoms[1], label));
            adj[b.atoms[1]].push((b.atoms[0], label));
        }
        for list in &mut adj {
            list.sort();
        }
        adj
    }

    fn atom_signature<'a>(&'a self, idx: usize, neighbors: &[(usize, EdgeLabel)]) -> AtomSig<'a> {
        let atom = &self.atoms[idx];
        let arom_count = neighbors.iter().filter(|(_, e)| e.aromatic).count();
        let non_arom_order_sum: u32 = neighbors
            .iter()
            .map(|(_, e)| u32::from(e.effective_order))
            .sum();
        AtomSig {
            element: atom.element.as_str(),
            isotope: atom.isotope,
            formal_charge: atom.formal_charge,
            hydrogens: atom.hydrogens,
            stereo: atom.stereo,
            degree: neighbors.len(),
            arom_count,
            non_arom_order_sum,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct EdgeLabel {
    effective_order: u8,
    aromatic: bool,
    stereo: Option<BondStereo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct AtomSig<'a> {
    element: &'a str,
    isotope: Option<u16>,
    formal_charge: i32,
    hydrogens: u32,
    stereo: Option<AtomStereo>,
    degree: usize,
    arom_count: usize,
    non_arom_order_sum: u32,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub namespace: String,
    pub key: String,
    pub record: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    Measured,
    Empirical,
    Theoretical,
    Estimated,
    Simplification,
    Conventional,
    Unspecified,
}
/// Evaluated editing is distinct from the method that generated a value.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Property {
    pub id: String,
    pub record: String,
    pub quantity: String,
    pub unit: String,
    pub source: String,
    pub locator: String,
    pub permission: Permission,
    pub classification: Evidence,
    pub evaluated: bool,
    pub uncertainty: Option<f64>,
    pub legacy: bool,
    pub model: String,
    pub values: Vec<f64>,
    pub validity: Validity,
    pub notes: String,
}
impl Property {
    /// Exact published samples only. Between-node interpolation is a separate
    /// estimated model; parameter vectors are not scalar observations.
    pub fn tabulated_at(
        &self,
        conditions: crate::provenance::Conditions,
    ) -> Result<Option<f64>, LedgerError> {
        self.validity
            .check(conditions)
            .map_err(|e| invalid(e.to_string()))?;
        Ok(match self.model.as_str() {
            "scalar" => self.values.first().copied(),
            "table" => self
                .values
                .as_chunks::<2>()
                .0
                .iter()
                .find(|point| point[0] == conditions.temperature.0)
                .map(|point| point[1]),
            _ => None,
        })
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerStamp {
    pub version: String,
    pub content_hash: String,
}
impl LedgerStamp {
    pub fn current() -> Self {
        static STAMP: OnceLock<LedgerStamp> = OnceLock::new();
        STAMP
            .get_or_init(|| {
                // Change detector, not authentication. Byte order and pack names
                // are fixed; include inherited data as well as the new registry.
                let mut h = 0xcbf29ce484222325_u64;
                for (name, bytes) in packs::ALL.iter().chain(packs::LEGACY.iter()) {
                    for b in name.bytes().chain([0]).chain(bytes.bytes()).chain([0]) {
                        h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
                    }
                }
                for &b in include_bytes!("../../../data/pitzer.dat") {
                    h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
                Self {
                    version: VERSION.into(),
                    content_hash: format!("fnv1a64:{h:016x}"),
                }
            })
            .clone()
    }
    /// Schema compatibility is independent of dataset identity: stable IDs may
    /// be added without invalidating existing saves. Only ledger-1 exists so far.
    pub fn validate(&self) -> Result<(), LedgerError> {
        let current = Self::current();
        let compatible = self.version == current.version;
        if *self != current {
            eprintln!(
                "ledger save compatibility: saved version={:?}, content_hash={:?}; current version={:?}, content_hash={:?}; {}",
                self.version,
                self.content_hash,
                current.version,
                current.content_hash,
                if compatible { "accepted" } else { "rejected" }
            );
        }
        if !compatible {
            return Err(invalid(format!(
                "unsupported ledger schema {:?}; supported schema {:?}",
                self.version, current.version
            )));
        }
        Ok(())
    }
}
#[derive(Debug, Clone)]
pub struct Ledger {
    inner: Arc<Inner>,
}
#[derive(Debug)]
struct Inner {
    records: BTreeMap<String, Record>,
    sources: BTreeMap<String, Source>,
    properties: BTreeMap<String, Property>,
    bindings: BTreeMap<(String, String), String>,
    species: BTreeMap<Species, String>,
}
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pack {
    schema_version: u32,
    #[serde(default)]
    records: Vec<Record>,
    #[serde(default)]
    sources: Vec<Source>,
    #[serde(default)]
    properties: Vec<Property>,
    #[serde(default)]
    bindings: Vec<Binding>,
}
#[derive(Debug, Error)]
pub enum LedgerError {
    #[error("invalid ledger TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid ledger: {0}")]
    Invalid(String),
}
fn invalid(message: impl Into<String>) -> LedgerError {
    LedgerError::Invalid(message.into())
}
/// POLY1a: fragments and polymer identities belong to records of their own
/// kinds, with cleared graph sources.
fn validate_polymer_parts(
    r: &Record,
    inner: &Inner,
    elements: &ElementTable,
) -> Result<(), LedgerError> {
    let fragment = r.structure.as_ref().and_then(|s| s.fragment.as_ref());
    let identity = r.structure.as_ref().and_then(|s| s.polymer.as_ref());
    let molecular = r
        .structure
        .as_ref()
        .is_some_and(|s| s.formula.is_some() || s.graph.is_some());
    if fragment.is_some() != (r.kind == Kind::PolymerFragment)
        || (identity.is_some() && r.kind != Kind::Polymer)
        || ((fragment.is_some() || identity.is_some()) && molecular)
    {
        return Err(invalid(format!("polymer parts on {}", r.id)));
    }
    if let Some(f) = fragment {
        if let Some(graph) = &f.graph
            && !inner
                .sources
                .get(&graph.source)
                .is_some_and(|s| s.permission == Permission::Cleared)
        {
            return Err(invalid(format!("fragment graph source on {}", r.id)));
        }
        f.validate(elements)
            .map_err(|e| invalid(format!("{}: {e}", r.id)))?;
    }
    if let Some(p) = identity {
        p.validate(|id| {
            inner
                .records
                .get(id)
                .and_then(|r| r.structure.as_ref())
                .and_then(|s| s.fragment.as_ref())
        })
        .map_err(|e| invalid(format!("{}: {e}", r.id)))?;
    }
    Ok(())
}
fn id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 120
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}
fn text(value: &str) -> bool {
    !value.trim().is_empty()
}
impl Ledger {
    pub fn builtin() -> Result<Self, LedgerError> {
        static DB: OnceLock<Result<Ledger, String>> = OnceLock::new();
        DB.get_or_init(|| {
            Self::from_packs(packs::ALL.iter().map(|(_, s)| *s)).map_err(|e| e.to_string())
        })
        .clone()
        .map_err(invalid)
    }
    pub fn from_packs<'a>(packs: impl IntoIterator<Item = &'a str>) -> Result<Self, LedgerError> {
        let mut inner = Inner {
            records: BTreeMap::new(),
            sources: BTreeMap::new(),
            properties: BTreeMap::new(),
            bindings: BTreeMap::new(),
            species: BTreeMap::new(),
        };
        for input in packs {
            let p: Pack = toml::from_str(input)?;
            if p.schema_version != 1 {
                return Err(invalid("pack schema"));
            }
            for r in p.records {
                if !id(&r.id) || inner.records.insert(r.id.clone(), r).is_some() {
                    return Err(invalid("record id/duplicate"));
                }
            }
            for s in p.sources {
                if !id(&s.id) || inner.sources.insert(s.id.clone(), s).is_some() {
                    return Err(invalid("source id/duplicate"));
                }
            }
            for p in p.properties {
                if !id(&p.id) || inner.properties.insert(p.id.clone(), p).is_some() {
                    return Err(invalid("property id/duplicate"));
                }
            }
            for b in p.bindings {
                if !id(&b.namespace)
                    || !text(&b.key)
                    || inner
                        .bindings
                        .insert((b.namespace, b.key), b.record)
                        .is_some()
                {
                    return Err(invalid("binding duplicate"));
                }
            }
        }
        let elements = ElementTable::builtin().map_err(|e| invalid(e.to_string()))?;
        for s in inner.sources.values() {
            if ![
                &s.citation,
                &s.url,
                &s.retrieved,
                &s.revision,
                &s.terms_quote,
                &s.terms_url,
                &s.scope,
            ]
            .into_iter()
            .all(|s| text(s))
                || s.sha256.len() != 64
                || !s.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(invalid(format!("source metadata {}", s.id)));
            }
        }
        for r in inner.records.values() {
            if !text(&r.name)
                || !text(&r.domain)
                || !inner.sources.contains_key(&r.source)
                || r.aliases.iter().any(|s| !text(s))
            {
                return Err(invalid(format!("record metadata {}", r.id)));
            }
            let mut seen = BTreeSet::new();
            let mut cursor = r;
            while let Some(next) = &cursor.duplicate_of {
                if !seen.insert(&cursor.id) {
                    return Err(invalid("alias cycle"));
                }
                cursor = inner
                    .records
                    .get(next)
                    .ok_or_else(|| invalid("missing duplicate target"))?;
            }
            if (r.kind == Kind::Alias) != r.duplicate_of.is_some() {
                return Err(invalid("alias kind/target"));
            }
            if let Some(s) = &r.structure {
                if !text(&s.description)
                    || s.components.iter().any(|c| !inner.records.contains_key(c))
                {
                    return Err(invalid("structure description/components"));
                }
                match (&s.formula, &s.phase) {
                    (Some(f), Some(p)) => {
                        let phase = p.parse::<Phase>().map_err(|e| invalid(e.to_string()))?;
                        let species = Species::parse(f, phase, &elements)
                            .map_err(|e| invalid(e.to_string()))?;
                        if let Some(graph) = &s.graph {
                            let g_source = inner.sources.get(&graph.source).ok_or_else(|| {
                                invalid(format!(
                                    "missing molecular graph source {:?} on {}",
                                    graph.source, r.id
                                ))
                            })?;
                            if g_source.permission != Permission::Cleared {
                                return Err(invalid(format!(
                                    "molecular graph source {:?} on {} must be cleared",
                                    graph.source, r.id
                                )));
                            }
                            graph
                                .validate(species.formula(), &elements)
                                .map_err(|e| invalid(format!("{}: {e}", r.id)))?;
                        }
                        // Only the explicitly selected legacy binding defines the old
                        // species identity; other structural states may share a formula.
                        if inner
                            .bindings
                            .contains_key(&("legacy_species".into(), r.id.clone()))
                            && inner.species.insert(species, r.id.clone()).is_some()
                        {
                            return Err(invalid("ambiguous old species"));
                        }
                    }
                    (None, None) => {
                        if s.graph.is_some() {
                            return Err(invalid(format!(
                                "molecular graph on {} requires formula and phase",
                                r.id
                            )));
                        }
                    }
                    _ => return Err(invalid("formula/phase pair")),
                }
            }
            validate_polymer_parts(r, &inner, &elements)?;
        }
        for ((namespace, key), r) in &inner.bindings {
            if namespace == "legacy_species" && key != r {
                return Err(invalid(
                    "legacy species binding must select its own identity",
                ));
            }
            if !inner.records.contains_key(r) {
                return Err(invalid("missing binding target"));
            }
        }
        for p in inner.properties.values() {
            let source = inner
                .sources
                .get(&p.source)
                .ok_or_else(|| invalid("missing property source"))?;
            if !inner.records.contains_key(&p.record)
                || !text(&p.quantity)
                || !text(&p.unit)
                || !text(&p.locator)
                || !text(&p.notes)
                || p.values.is_empty()
                || p.values.iter().any(|x| !x.is_finite())
                || p.uncertainty.is_some_and(|v| !v.is_finite() || v < 0.0)
            {
                return Err(invalid(format!("property metadata {}", p.id)));
            }
            p.validity.validate().map_err(|e| invalid(e.to_string()))?;
            if p.permission == Permission::Cleared && source.permission != Permission::Cleared {
                return Err(invalid("property cannot promote source permission"));
            }
            if !p.legacy
                && (source.permission != Permission::Cleared || p.permission != Permission::Cleared)
            {
                return Err(invalid("new values require cleared permission"));
            }
            if !matches!(
                p.model.as_str(),
                "scalar" | "table" | "shomate" | "parameters"
            ) {
                return Err(invalid("property model"));
            }
            if p.model == "scalar" && p.values.len() != 1 {
                return Err(invalid("scalar arity"));
            }
            if p.model == "shomate" && p.values.len() != 8 {
                return Err(invalid("Shomate arity"));
            }
            if p.model == "table" {
                if p.values.len() < 4 || !p.values.len().is_multiple_of(2) {
                    return Err(invalid("table arity"));
                }
                let mut last = 0.0;
                for point in p.values.as_chunks::<2>().0 {
                    if point[0] <= last {
                        return Err(invalid("table order"));
                    }
                    last = point[0];
                }
                let range = p
                    .validity
                    .temperature_k
                    .ok_or_else(|| invalid("table needs temperature range"))?;
                if range.min != p.values[0] || range.max != p.values[p.values.len() - 2] {
                    return Err(invalid("table range"));
                }
            }
        }
        Ok(Self {
            inner: Arc::new(inner),
        })
    }
    pub fn records(&self) -> impl Iterator<Item = &Record> {
        self.inner.records.values()
    }
    pub fn sources(&self) -> impl Iterator<Item = &Source> {
        self.inner.sources.values()
    }
    pub fn property(&self, id: &str) -> Option<&Property> {
        self.inner.properties.get(id)
    }
    pub fn properties(&self) -> impl Iterator<Item = &Property> {
        self.inner.properties.values()
    }
    pub fn get(&self, id: &str) -> Option<&Record> {
        self.inner.records.get(id)
    }
    /// POLY1a: the fragment of a record.
    pub fn fragment(&self, id: &str) -> Option<&polymer::Fragment> {
        self.get(id)?.structure.as_ref()?.fragment.as_ref()
    }
    /// POLY1a: the make-up of a polymer record.
    pub fn polymer(&self, id: &str) -> Option<&polymer::PolymerIdentity> {
        self.get(id)?.structure.as_ref()?.polymer.as_ref()
    }
    /// Check IDs actually used by a save, never all IDs from its old dataset.
    /// Current saves still use legacy species; future ID-based loaders must call
    /// this after validating the stamp, even when the content hashes match.
    pub fn validate_references<'a>(
        &self,
        ids: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), LedgerError> {
        for id in ids {
            if self.get(id).is_none() {
                return Err(invalid(format!("unknown saved ledger ID {id:?}")));
            }
        }
        Ok(())
    }
    pub fn resolve(&self, id: &str) -> Option<&Record> {
        let mut r = self.get(id)?;
        while let Some(next) = &r.duplicate_of {
            r = self.get(next)?;
        }
        Some(r)
    }
    pub fn binding(&self, namespace: &str, key: &str) -> Option<&Record> {
        self.inner
            .bindings
            .get(&(namespace.into(), key.into()))
            .and_then(|r| self.get(r))
    }
    pub fn legacy_species(&self, species: &Species) -> Option<&Record> {
        self.inner.species.get(species).and_then(|r| self.get(r))
    }
    /// L0 name stubs deliberately remain unavailable to the game's view layer.
    pub fn has_properties(&self, id: &str) -> bool {
        self.inner.properties.values().any(|p| p.record == id)
    }
    pub fn permission_counts(&self) -> BTreeMap<(Permission, bool), usize> {
        let mut out = BTreeMap::new();
        for p in self.properties() {
            *out.entry((p.permission, p.legacy)).or_default() += p.values.len();
        }
        out
    }
    pub fn shares_storage(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// Missing application headers are upgraded through serde(current_stamp); an explicitly present header
/// must use a supported schema; a different content hash is logged and accepted.
/// Subsequent saves record the current dataset. The registry is not loaded,
/// copied, or recomputed on daily ticks.
pub fn deserialize_stamp<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<LedgerStamp>, D::Error> {
    let stamp = Option::<LedgerStamp>::deserialize(deserializer)?;
    if let Some(value) = &stamp {
        value.validate().map_err(serde::de::Error::custom)?;
    }
    Ok(current_stamp())
}

/// Upgrade a headerless application archive on its next save.
pub fn current_stamp() -> Option<LedgerStamp> {
    Some(LedgerStamp::current())
}
