//! POLY1a (docs/core/POLY1a.md): the polymer components of organic lots.
//!
//! No chain is an object. A component holds amounts that add: the moles of
//! each repeat unit, the moles of chains N and the sum over chains of the
//! square of their degree of polymerization Q (so mixing and splitting are
//! exact, and the number and weight averages follow), the atoms of the chain
//! ends it counts, the bridges and substituents on its units, and any other
//! atoms bound to it. What was not measured is typed as unmeasured and never
//! filled in. A gelled network has no chain count; it keeps its units and
//! crosslinks, and the soluble part is a measurement.
//!
//! The elements of a component are those of its units, end atoms, link
//! atoms and bound atoms, less the hydrogens its links took from the units.
//! Nothing here reacts: a reaction moves these amounts, and the lots of what
//! leaves.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    ledger::{
        Ledger,
        polymer::{Architecture, Fragment, FragmentRole, PolymerIdentity, SiteKind},
    },
    organic::{OrganicError, element_molar_mass_kg},
};

/// Relative tolerance of the checks between amounts.
const TOLERANCE: f64 = 1e-9;

fn bad<T>(message: impl Into<String>) -> Result<T, OrganicError> {
    Err(OrganicError::InvalidInput(message.into()))
}

/// A value that may not have been measured.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    Unmeasured,
    Known(f64),
}

impl Measure {
    pub fn known(self) -> Option<f64> {
        match self {
            Self::Known(v) => Some(v),
            Self::Unmeasured => None,
        }
    }
    /// The sum of amounts: unmeasured if either is.
    fn plus(self, other: Self) -> Self {
        match (self, other) {
            (Self::Known(a), Self::Known(b)) => Self::Known(a + b),
            _ => Self::Unmeasured,
        }
    }
    fn map(self, f: impl FnOnce(f64) -> f64) -> Self {
        match self {
            Self::Known(v) => Self::Known(f(v)),
            Self::Unmeasured => Self::Unmeasured,
        }
    }
    fn zip(self, other: Self, f: impl FnOnce(f64, f64) -> Option<f64>) -> Self {
        match (self, other) {
            (Self::Known(a), Self::Known(b)) => f(a, b).map_or(Self::Unmeasured, Self::Known),
            _ => Self::Unmeasured,
        }
    }
    fn valid(self) -> bool {
        self.known().is_none_or(|v| v.is_finite() && v >= 0.0)
    }
}

/// How the units are held together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "form", rename_all = "snake_case", deny_unknown_fields)]
pub enum Topology {
    /// Separate molecules, linear or branched: the moles of molecules N and
    /// Q = sum over molecules (moles x DP squared).
    Chains {
        chains: Measure,
        dp_square_sum: Measure,
    },
    /// A gel: no molecules to count. The soluble mass fraction is measured.
    Network { soluble_fraction: Measure },
}

impl Topology {
    pub const UNMEASURED_CHAINS: Self = Self::Chains {
        chains: Measure::Unmeasured,
        dp_square_sum: Measure::Unmeasured,
    };
    fn form(&self) -> u8 {
        match self {
            Self::Chains { .. } => 0,
            Self::Network { .. } => 1,
        }
    }
}

/// The atoms of chain ends the component counts, mol.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ends {
    pub atoms: BTreeMap<String, f64>,
    /// True when `atoms` holds every chain end; otherwise ends are neglected
    /// or partly counted [simplification].
    pub complete: bool,
}

impl Ends {
    fn is_default(&self) -> bool {
        self.atoms.is_empty() && !self.complete
    }
}

/// Bridges or substituents of one kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    /// A bridge or substituent fragment record.
    pub record: String,
    /// Moles of bridges or groups. Only a bridge of a varying number of atoms
    /// may leave it unmeasured.
    pub count: Measure,
    /// The atoms they added, mol (the sulfur inside sulfur bridges).
    pub atoms: BTreeMap<String, f64>,
    /// Hydrogens they took from the units, mol.
    pub hydrogen_removed_mol: f64,
}

/// One polymer's part of an organic lot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolymerComponent {
    /// A polymer record.
    pub record: String,
    /// Repeat unit record -> mol of units.
    pub units: BTreeMap<String, f64>,
    pub topology: Topology,
    #[serde(default, skip_serializing_if = "Ends::is_default")]
    pub ends: Ends,
    /// Sorted by record, one each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// Atoms bound otherwise than as ends or links (sulfur bound in rings or
    /// hanging from the chain), mol.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bound_atoms: BTreeMap<String, f64>,
}

/// A population of like molecules, for building a lot of known make-up.
#[derive(Debug, Clone, PartialEq)]
pub struct ChainPopulation {
    pub mol: f64,
    /// Repeat unit record -> units in one molecule.
    pub units: BTreeMap<String, u32>,
    /// Fixed bridge or substituent record -> how many in one molecule (a
    /// molecule of a network polymer is held together by its bridges).
    pub links: BTreeMap<String, u32>,
}

/// Averages of the molecules (absent for a network).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainStatistics {
    /// n / N.
    pub number_average_dp: Measure,
    /// Q / n.
    pub weight_average_dp: Measure,
    /// Weight average over number average degree of polymerization.
    pub dispersity: Measure,
    /// Mass / N, kg/mol (exact: all atoms belong to the molecules).
    pub number_average_molar_mass: Measure,
    /// kg/mol. Exact for like units with complete ends; with several kinds
    /// of unit their mean molar mass is used, and neglected ends count in it
    /// [simplification].
    pub weight_average_molar_mass: Measure,
}

/// Crosslinking of a component.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crosslinking {
    /// Moles of bridges (substituents do not join units).
    pub bridges_mol: Measure,
    pub bridges_per_unit: Measure,
    pub bridges_per_kg: Measure,
    /// Mass over twice the bridges: the mean mass of a strand between four
    /// armed junctions, end strands not corrected [simplification].
    /// Unmeasured when there are no bridges.
    pub molar_mass_between_bridges: Measure,
}

fn clamp_small(v: f64, scale: f64) -> f64 {
    if v < 0.0 && -v <= 1e-12 * scale {
        0.0
    } else {
        v
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE * a.abs().max(b.abs())
}

fn add_atoms(into: &mut BTreeMap<String, f64>, from: &BTreeMap<String, f64>, factor: f64) {
    for (e, n) in from {
        *into.entry(e.clone()).or_default() += n * factor;
    }
}

fn scale_atoms(atoms: &BTreeMap<String, f64>, factor: f64) -> BTreeMap<String, f64> {
    atoms.iter().map(|(e, n)| (e.clone(), n * factor)).collect()
}

struct Parts<'a> {
    identity: &'a PolymerIdentity,
    ledger: &'a Ledger,
}

impl<'a> Parts<'a> {
    fn of(record: &str, ledger: &'a Ledger) -> Result<Self, OrganicError> {
        match ledger.polymer(record) {
            Some(identity) => Ok(Self { identity, ledger }),
            None => bad(format!("{record} is not a polymer record")),
        }
    }
    fn fragment(&self, id: &str) -> Result<&'a Fragment, OrganicError> {
        match self.ledger.fragment(id) {
            Some(f) => Ok(f),
            None => bad(format!("{id} is not a polymer fragment")),
        }
    }
    /// The atoms of one chain's ends.
    fn end_atoms(&self) -> Result<BTreeMap<String, f64>, OrganicError> {
        let mut out = BTreeMap::new();
        for end in &self.identity.ends {
            for (e, n) in self.fragment(&end.record)?.composition()? {
                *out.entry(e).or_default() += f64::from(n * end.per_chain);
            }
        }
        Ok(out)
    }
}

impl PolymerComponent {
    pub fn units_mol(&self) -> f64 {
        self.units.values().sum()
    }

    pub fn is_empty(&self) -> bool {
        self.units_mol() == 0.0
            && self.ends.atoms.values().all(|v| *v == 0.0)
            && self
                .links
                .iter()
                .all(|l| l.atoms.values().all(|v| *v == 0.0))
            && self.bound_atoms.values().all(|v| *v == 0.0)
    }

    /// The order and identity of components in a lot.
    pub fn key(&self) -> (&str, u8) {
        (&self.record, self.topology.form())
    }

    /// Atoms of the repeat units alone, mol.
    fn unit_atoms(&self, ledger: &Ledger) -> Result<BTreeMap<String, f64>, OrganicError> {
        let mut out = BTreeMap::new();
        for (unit, mol) in &self.units {
            let Some(fragment) = ledger.fragment(unit) else {
                return bad(format!("unknown repeat unit {unit}"));
            };
            for (e, n) in fragment.composition()? {
                *out.entry(e).or_default() += f64::from(n) * mol;
            }
        }
        Ok(out)
    }

    pub fn element_mol(&self, ledger: &Ledger) -> Result<BTreeMap<String, f64>, OrganicError> {
        let mut out = self.unit_atoms(ledger)?;
        add_atoms(&mut out, &self.ends.atoms, 1.0);
        let mut removed = 0.0;
        for link in &self.links {
            add_atoms(&mut out, &link.atoms, 1.0);
            removed += link.hydrogen_removed_mol;
        }
        add_atoms(&mut out, &self.bound_atoms, 1.0);
        if removed > 0.0 {
            let h = out.entry("H".to_owned()).or_default();
            *h = clamp_small(*h - removed, removed);
        }
        if out.values().any(|v| *v < 0.0) {
            return bad("links take more hydrogen than the units have");
        }
        out.retain(|_, v| *v > 0.0);
        Ok(out)
    }

    pub fn mass_kg(&self, ledger: &Ledger, elements: &ElementTable) -> Result<f64, OrganicError> {
        atoms_kg(&self.element_mol(ledger)?, elements)
    }

    /// Mass of the repeat units alone (the "rubber" of a vulcanizate), kg.
    pub fn unit_mass_kg(
        &self,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<f64, OrganicError> {
        atoms_kg(&self.unit_atoms(ledger)?, elements)
    }

    /// Moles of an element the links and bound atoms added (combined sulfur
    /// of a vulcanizate).
    pub fn added_element_mol(&self, element: &str) -> f64 {
        self.links
            .iter()
            .map(|l| l.atoms.get(element).copied().unwrap_or(0.0))
            .sum::<f64>()
            + self.bound_atoms.get(element).copied().unwrap_or(0.0)
    }

    /// Molecules of known populations: units, links, N, Q and complete ends.
    pub fn from_chains(
        record: &str,
        populations: &[ChainPopulation],
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        let parts = Parts::of(record, ledger)?;
        let mut units: BTreeMap<String, f64> = BTreeMap::new();
        let mut per_link: BTreeMap<&str, f64> = BTreeMap::new();
        let (mut chains, mut squares) = (0.0, 0.0);
        for p in populations {
            let dp: u64 = p.units.values().map(|n| u64::from(*n)).sum();
            if !(p.mol.is_finite() && p.mol > 0.0) || dp == 0 {
                return bad("a chain population needs molecules and units");
            }
            for (unit, count) in &p.units {
                if *count > 0 {
                    *units.entry(unit.clone()).or_default() += p.mol * f64::from(*count);
                }
            }
            for (link, count) in &p.links {
                if *count > 0 {
                    *per_link.entry(link).or_default() += p.mol * f64::from(*count);
                }
            }
            let dp = dp as f64;
            chains += p.mol;
            squares += p.mol * dp * dp;
        }
        let mut links = Vec::with_capacity(per_link.len());
        for (id, count) in per_link {
            let fragment = parts.fragment(id)?;
            if fragment.graph.is_none()
                && fragment
                    .link
                    .as_ref()
                    .is_some_and(|rule| rule.variable_element.is_some())
            {
                return bad(format!(
                    "{id}: the atoms of a varying bridge are not counted"
                ));
            }
            links.push(Link {
                record: id.to_owned(),
                count: Measure::Known(count),
                atoms: fragment
                    .composition()?
                    .into_iter()
                    .map(|(e, n)| (e, f64::from(n) * count))
                    .collect(),
                hydrogen_removed_mol: f64::from(fragment.joins()) * count,
            });
        }
        let ends = if parts.identity.architecture == Architecture::Network {
            Ends::default()
        } else {
            let mut atoms = BTreeMap::new();
            add_atoms(&mut atoms, &parts.end_atoms()?, chains);
            Ends {
                atoms,
                complete: true,
            }
        };
        let component = Self {
            record: record.to_owned(),
            units,
            topology: Topology::Chains {
                chains: Measure::Known(chains),
                dp_square_sum: Measure::Known(squares),
            },
            ends,
            links,
            bound_atoms: BTreeMap::new(),
        };
        component.validate(ledger, elements)?;
        Ok(component)
    }

    /// `mass_kg` of units in these mole fractions, with the molecules not
    /// measured and the ends neglected [simplification]: a natural raw
    /// material as it arrives.
    pub fn from_unit_mass(
        record: &str,
        mole_fractions: &BTreeMap<String, f64>,
        mass_kg: f64,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        let sum: f64 = mole_fractions.values().sum();
        if !(mass_kg.is_finite() && mass_kg > 0.0)
            || mole_fractions.values().any(|x| !x.is_finite() || *x < 0.0)
            || (sum - 1.0).abs() > TOLERANCE
        {
            return bad("unit mole fractions must sum to one, with a positive mass");
        }
        let mut one = Self {
            record: record.to_owned(),
            units: mole_fractions
                .iter()
                .filter(|(_, x)| **x > 0.0)
                .map(|(u, x)| (u.clone(), *x))
                .collect(),
            topology: Topology::UNMEASURED_CHAINS,
            ends: Ends::default(),
            links: Vec::new(),
            bound_atoms: BTreeMap::new(),
        };
        let factor = mass_kg / one.unit_mass_kg(ledger, elements)?;
        for mol in one.units.values_mut() {
            *mol *= factor;
        }
        one.validate(ledger, elements)?;
        Ok(one)
    }

    pub fn validate(&self, ledger: &Ledger, elements: &ElementTable) -> Result<(), OrganicError> {
        let parts = Parts::of(&self.record, ledger)?;
        let identity = parts.identity;
        let positive = |v: f64| v.is_finite() && v > 0.0;
        let amount = |v: f64| v.is_finite() && v >= 0.0;
        let atoms_ok = |atoms: &BTreeMap<String, f64>| {
            atoms
                .iter()
                .all(|(e, n)| elements.get(e).is_some() && amount(*n))
        };
        if self.units.is_empty()
            || self
                .units
                .iter()
                .any(|(u, n)| !identity.units.contains(u) || !positive(*n))
        {
            return bad(format!("{}: repeat units", self.record));
        }
        let n = self.units_mol();
        match &self.topology {
            Topology::Chains {
                chains,
                dp_square_sum,
            } => {
                if !chains.valid() || !dp_square_sum.valid() {
                    return bad("chain moments must be nonnegative");
                }
                // Every molecule holds at least one unit, so N <= n and
                // Q >= n; and Q N >= n^2 (Cauchy-Schwarz).
                if chains
                    .known()
                    .is_some_and(|c| c <= 0.0 || c > n * (1.0 + TOLERANCE))
                {
                    return bad("moles of chains outside (0, units]");
                }
                if dp_square_sum
                    .known()
                    .is_some_and(|q| q < n * (1.0 - TOLERANCE))
                {
                    return bad("the DP square sum is below the units");
                }
                if let (Some(c), Some(q)) = (chains.known(), dp_square_sum.known())
                    && q * c < n * n * (1.0 - TOLERANCE)
                {
                    return bad("the weight average would be below the number average");
                }
            }
            Topology::Network { soluble_fraction } => {
                if !soluble_fraction.valid() || soluble_fraction.known().is_some_and(|s| s > 1.0) {
                    return bad("soluble fraction outside [0, 1]");
                }
            }
        }
        if !atoms_ok(&self.ends.atoms) || !atoms_ok(&self.bound_atoms) {
            return bad("end or bound atoms");
        }
        if self.ends.complete {
            let wanted = match (&self.topology, identity.architecture) {
                (_, Architecture::Network) => BTreeMap::new(),
                (
                    Topology::Chains {
                        chains: Measure::Known(c),
                        ..
                    },
                    _,
                ) => {
                    let mut atoms = BTreeMap::new();
                    add_atoms(&mut atoms, &parts.end_atoms()?, *c);
                    atoms
                }
                _ => return bad("complete ends need the number of chains"),
            };
            let keys = wanted.keys().chain(self.ends.atoms.keys());
            for e in keys {
                let a = wanted.get(e).copied().unwrap_or(0.0);
                let b = self.ends.atoms.get(e).copied().unwrap_or(0.0);
                if !close(a, b) {
                    return bad(format!("end atoms {e} do not match the chains"));
                }
            }
        }
        if !self.links.windows(2).all(|w| w[0].record < w[1].record) {
            return bad("links sorted, one of each");
        }
        let mut used: BTreeMap<SiteKind, f64> = BTreeMap::new();
        for link in &self.links {
            if !identity.links.contains(&link.record) {
                return bad(format!("{} does not join {}", link.record, self.record));
            }
            let fragment = parts.fragment(&link.record)?;
            let Some(rule) = &fragment.link else {
                return bad(format!("{} is not a link", link.record));
            };
            if !link.count.valid() || !atoms_ok(&link.atoms) || !amount(link.hydrogen_removed_mol) {
                return bad(format!("{}: amounts", link.record));
            }
            let joins = f64::from(fragment.joins());
            if let Some(count) = link.count.known() {
                // A fixed link replaces a hydrogen on each unit it joins. A
                // varying bridge may also add (sulfur across double bonds),
                // taking none.
                let most = joins * count;
                let fits = if rule.variable_element.is_some() {
                    link.hydrogen_removed_mol <= most * (1.0 + TOLERANCE)
                } else {
                    close(link.hydrogen_removed_mol, most)
                };
                if !fits {
                    return bad(format!("{}: hydrogen taken per link", link.record));
                }
            }
            match &rule.variable_element {
                Some(element) => {
                    let inside = link.atoms.get(element).copied().unwrap_or(0.0);
                    if link.atoms.keys().any(|e| e != element)
                        || link
                            .count
                            .known()
                            .is_some_and(|c| inside < c * (1.0 - TOLERANCE))
                    {
                        return bad(format!("{}: at least one {element} each", link.record));
                    }
                }
                None => {
                    let Some(count) = link.count.known() else {
                        return bad(format!("{}: a fixed link is counted", link.record));
                    };
                    let one = fragment.composition()?;
                    let keys = link.atoms.keys().chain(one.keys());
                    for e in keys {
                        let a = link.atoms.get(e).copied().unwrap_or(0.0);
                        let b = f64::from(one.get(e).copied().unwrap_or(0)) * count;
                        if !close(a, b) {
                            return bad(format!("{}: atoms per link", link.record));
                        }
                    }
                }
            }
            // The places taken: one on each unit a counted link joins; an
            // uncounted one is known only by the hydrogens it took.
            *used.entry(rule.site).or_default() += link
                .count
                .known()
                .map_or(link.hydrogen_removed_mol, |c| joins * c);
        }
        // A network polymer's units have no backbone: n units in N molecules
        // need at least n - N bridges.
        if identity.architecture == Architecture::Network
            && let Topology::Chains {
                chains: Measure::Known(molecules),
                ..
            } = self.topology
            && let Measure::Known(bridges) = self.bridges(ledger)
            && bridges < (n - molecules) * (1.0 - TOLERANCE) - TOLERANCE * n
        {
            return bad("too few bridges to hold the molecules together");
        }
        // No more places than the units offer.
        for (kind, taken) in used {
            let mut offered = 0.0;
            for (unit, mol) in &self.units {
                offered += f64::from(parts.fragment(unit)?.site_count(kind)) * mol;
            }
            if taken > offered * (1.0 + TOLERANCE) {
                return bad(format!("{kind:?} sites exhausted"));
            }
        }
        self.element_mol(ledger)?;
        Ok(())
    }

    /// Every extensive amount times `factor`; averages and the soluble
    /// fraction stay.
    fn scaled(&self, factor: f64) -> Self {
        let measure = |m: Measure| m.map(|v| v * factor);
        Self {
            record: self.record.clone(),
            units: scale_atoms(&self.units, factor),
            topology: match self.topology {
                Topology::Chains {
                    chains,
                    dp_square_sum,
                } => Topology::Chains {
                    chains: measure(chains),
                    dp_square_sum: measure(dp_square_sum),
                },
                ref network @ Topology::Network { .. } => network.clone(),
            },
            ends: Ends {
                atoms: scale_atoms(&self.ends.atoms, factor),
                complete: self.ends.complete,
            },
            links: self
                .links
                .iter()
                .map(|l| Link {
                    record: l.record.clone(),
                    count: measure(l.count),
                    atoms: scale_atoms(&l.atoms, factor),
                    hydrogen_removed_mol: l.hydrogen_removed_mol * factor,
                })
                .collect(),
            bound_atoms: scale_atoms(&self.bound_atoms, factor),
        }
    }

    /// `(fraction, rest)`. Both are the whole times their share, so the
    /// ratios between their amounts (N, Q, link counts) hold even when one
    /// share is a trace; their sum is the whole to rounding.
    pub fn split(&self, fraction: f64) -> Result<(Self, Self), OrganicError> {
        if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return bad("split fraction must lie in [0, 1]");
        }
        Ok((self.scaled(fraction), self.scaled(1.0 - fraction)))
    }

    /// Mix with another part of the same polymer and form. Amounts add; what
    /// either did not measure stays unmeasured; a network's soluble fraction
    /// is the mass-weighted mean.
    pub fn merged(
        &self,
        other: &Self,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Self, OrganicError> {
        if self.key() != other.key() {
            return bad("only the same polymer in the same form combines");
        }
        let topology = match (&self.topology, &other.topology) {
            (
                Topology::Chains {
                    chains: a,
                    dp_square_sum: qa,
                },
                Topology::Chains {
                    chains: b,
                    dp_square_sum: qb,
                },
            ) => Topology::Chains {
                chains: a.plus(*b),
                dp_square_sum: qa.plus(*qb),
            },
            (
                Topology::Network {
                    soluble_fraction: a,
                },
                Topology::Network {
                    soluble_fraction: b,
                },
            ) => {
                let (ma, mb) = (
                    self.mass_kg(ledger, elements)?,
                    other.mass_kg(ledger, elements)?,
                );
                Topology::Network {
                    soluble_fraction: a.zip(*b, |a, b| Some((a * ma + b * mb) / (ma + mb))),
                }
            }
            _ => return bad("chains and network do not combine"),
        };
        let mut out = self.clone();
        out.topology = topology;
        add_atoms(&mut out.units, &other.units, 1.0);
        add_atoms(&mut out.ends.atoms, &other.ends.atoms, 1.0);
        add_atoms(&mut out.bound_atoms, &other.bound_atoms, 1.0);
        out.ends.complete = self.ends.complete && other.ends.complete;
        // A bridge or group only one side holds: the other held none, so its
        // count is still the sum.
        for link in &other.links {
            match out.links.iter_mut().find(|l| l.record == link.record) {
                Some(own) => {
                    own.count = own.count.plus(link.count);
                    add_atoms(&mut own.atoms, &link.atoms, 1.0);
                    own.hydrogen_removed_mol += link.hydrogen_removed_mol;
                }
                None => out.links.push(link.clone()),
            }
        }
        out.links.sort_by(|a, b| a.record.cmp(&b.record));
        Ok(out)
    }

    /// Chain scission or coupling of an unmeasured distribution: the units
    /// stay, N and Q become unmeasured, and the ends are no longer complete.
    /// No theory fills them in; what was observed is for the caller to keep.
    pub fn forget_chains(&mut self) {
        if matches!(self.topology, Topology::Chains { .. }) {
            self.topology = Topology::UNMEASURED_CHAINS;
            self.ends.complete = false;
        }
    }

    /// A measurement of the molecules (N, Q or both).
    pub fn measure_chains(
        &mut self,
        chains: Measure,
        dp_square_sum: Measure,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<(), OrganicError> {
        if !matches!(self.topology, Topology::Chains { .. }) {
            return bad("a network has no molecules to measure");
        }
        let mut next = self.clone();
        next.topology = Topology::Chains {
            chains,
            dp_square_sum,
        };
        next.ends.complete = false;
        next.validate(ledger, elements)?;
        *self = next;
        Ok(())
    }

    /// The gel point has been observed: the molecules are no longer counted.
    pub fn gel(&mut self, soluble_fraction: Measure) -> Result<(), OrganicError> {
        if !soluble_fraction.valid() || soluble_fraction.known().is_some_and(|s| s > 1.0) {
            return bad("soluble fraction outside [0, 1]");
        }
        self.topology = Topology::Network { soluble_fraction };
        self.ends.complete = false;
        Ok(())
    }

    /// The averages of separate molecules; `None` for a network.
    pub fn chain_statistics(
        &self,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Option<ChainStatistics>, OrganicError> {
        let Topology::Chains {
            chains,
            dp_square_sum,
        } = self.topology
        else {
            return Ok(None);
        };
        let n = self.units_mol();
        let mass = self.mass_kg(ledger, elements)?;
        let positive = |v: f64| (v > 0.0).then_some(v);
        let number_average_dp = chains.zip(Measure::Known(n), |c, n| positive(c).map(|c| n / c));
        let weight_average_dp = dp_square_sum.map(|q| q / n);
        let dispersity = weight_average_dp.zip(number_average_dp, |w, x| Some(w / x));
        let number_average_molar_mass = chains.map(|c| mass / c);
        // With every end counted, each molecule is DP units of the mean
        // unit mass m0 plus its own ends me: sum N M^2 / sum N M.
        let weight_average_molar_mass = match (self.ends.complete, chains.known()) {
            (true, Some(c)) => {
                let ends = atoms_kg(&self.ends.atoms, elements)?;
                let (m0, me) = ((mass - ends) / n, ends / c);
                dp_square_sum.map(|q| (m0 * m0 * q + 2.0 * m0 * me * n + me * me * c) / mass)
            }
            _ => weight_average_dp.map(|w| mass / n * w),
        };
        Ok(Some(ChainStatistics {
            number_average_dp,
            weight_average_dp,
            dispersity,
            number_average_molar_mass,
            weight_average_molar_mass,
        }))
    }

    /// Moles of bridges of every kind (unmeasured if any is).
    fn bridges(&self, ledger: &Ledger) -> Measure {
        self.links
            .iter()
            .filter(|l| {
                ledger
                    .fragment(&l.record)
                    .is_some_and(|f| f.role == FragmentRole::Bridge)
            })
            .fold(Measure::Known(0.0), |sum, l| sum.plus(l.count))
    }

    pub fn crosslinking(
        &self,
        ledger: &Ledger,
        elements: &ElementTable,
    ) -> Result<Crosslinking, OrganicError> {
        let bridges_mol = self.bridges(ledger);
        let n = self.units_mol();
        let mass = self.mass_kg(ledger, elements)?;
        Ok(Crosslinking {
            bridges_mol,
            bridges_per_unit: bridges_mol.map(|b| b / n),
            bridges_per_kg: bridges_mol.map(|b| b / mass),
            molar_mass_between_bridges: bridges_mol.zip(Measure::Known(mass), |b, m| {
                (b > 0.0).then(|| m / (2.0 * b))
            }),
        })
    }

    /// The canonical TOML tables of this component under `[[polymers]]`.
    pub(crate) fn encode_toml(&self, out: &mut String) {
        use std::fmt::Write;
        let measure = |m: Measure| match m {
            Measure::Unmeasured => "\"unmeasured\"".to_owned(),
            Measure::Known(v) => format!("{{ known = {v:?} }}"),
        };
        let table = |out: &mut String, name: &str, atoms: &BTreeMap<String, f64>| {
            let _ = writeln!(out, "[{name}]");
            for (key, v) in atoms {
                let _ = writeln!(out, "{key:?} = {v:?}");
            }
        };
        let inline = |atoms: &BTreeMap<String, f64>| {
            let entries: Vec<String> = atoms
                .iter()
                .map(|(e, v)| format!("{e:?} = {v:?}"))
                .collect();
            format!("{{ {} }}", entries.join(", "))
        };
        let _ = writeln!(out, "\n[[polymers]]");
        let _ = writeln!(out, "record = {:?}", self.record);
        table(out, "polymers.units", &self.units);
        let _ = writeln!(out, "[polymers.topology]");
        match &self.topology {
            Topology::Chains {
                chains,
                dp_square_sum,
            } => {
                let _ = writeln!(out, "form = \"chains\"");
                let _ = writeln!(out, "chains = {}", measure(*chains));
                let _ = writeln!(out, "dp_square_sum = {}", measure(*dp_square_sum));
            }
            Topology::Network { soluble_fraction } => {
                let _ = writeln!(out, "form = \"network\"");
                let _ = writeln!(out, "soluble_fraction = {}", measure(*soluble_fraction));
            }
        }
        if !self.ends.is_default() {
            let _ = writeln!(out, "[polymers.ends]");
            let _ = writeln!(out, "atoms = {}", inline(&self.ends.atoms));
            let _ = writeln!(out, "complete = {}", self.ends.complete);
        }
        for link in &self.links {
            let _ = writeln!(out, "[[polymers.links]]");
            let _ = writeln!(out, "record = {:?}", link.record);
            let _ = writeln!(out, "count = {}", measure(link.count));
            let _ = writeln!(out, "atoms = {}", inline(&link.atoms));
            let _ = writeln!(
                out,
                "hydrogen_removed_mol = {:?}",
                link.hydrogen_removed_mol
            );
        }
        if !self.bound_atoms.is_empty() {
            table(out, "polymers.bound_atoms", &self.bound_atoms);
        }
    }
}

fn atoms_kg(atoms: &BTreeMap<String, f64>, elements: &ElementTable) -> Result<f64, OrganicError> {
    let mut kg = 0.0;
    for (e, n) in atoms {
        kg += n * element_molar_mass_kg(e, elements)?;
    }
    Ok(kg)
}

/// The components of a lot in their canonical order: one of each polymer and
/// form, the empty ones dropped.
pub fn combine(
    components: Vec<PolymerComponent>,
    ledger: &Ledger,
    elements: &ElementTable,
) -> Result<Vec<PolymerComponent>, OrganicError> {
    let mut out: Vec<PolymerComponent> = Vec::new();
    for mut c in components {
        if c.is_empty() {
            continue;
        }
        c.links.sort_by(|a, b| a.record.cmp(&b.record));
        match out.iter().position(|x| x.key() == c.key()) {
            Some(i) => out[i] = out[i].merged(&c, ledger, elements)?,
            None => out.push(c),
        }
    }
    out.sort_by(|a, b| a.key().cmp(&b.key()));
    Ok(out)
}
