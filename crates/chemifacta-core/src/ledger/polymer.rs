//! POLY1a (docs/core/POLY1a.md, docs/process/PET1a.md 5.2): the identities
//! polymers are built from. A fragment is a repeat unit, a chain end, a
//! bridge between units or a substituent on one, kept as a structure graph
//! with the bonds it leaves open (its attachment points) and the places on it
//! where bridges and substituents can replace a hydrogen. A polymer identity
//! lists the units, ends and links one polymer may be made of. Nothing here
//! says anything reacts.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{GraphAtom, GraphBond, LedgerError, MolecularGraph, invalid, text};
use crate::{element::ElementTable, formula::Formula};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FragmentRole {
    /// Counted by the mole in a polymer.
    RepeatUnit,
    /// Closes an open backbone bond of a chain.
    EndGroup,
    /// Joins two units: a fixed one replaces a hydrogen on each; one of a
    /// varying number of atoms may instead add.
    Bridge,
    /// Hangs on one unit in place of a hydrogen.
    Substituent,
}

/// Where an attachment bond goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Port {
    /// The backbone bond to the unit before.
    Head,
    /// The backbone bond to the unit after.
    Tail,
    /// An open bond of an end group, bridge or substituent.
    Bond,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    pub atom: usize,
    pub order: u8,
    pub port: Port,
}

/// A hydrogen that a bridge or substituent can replace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteKind {
    /// A C=C double bond (no hydrogen is counted; for later addition).
    Alkene,
    /// A carbon next to a C=C that holds a hydrogen (where sulfur bridges
    /// are placed).
    Allylic,
    /// An aromatic C-H ortho or para to a phenolic hydroxyl.
    AromaticOrthoPara,
    /// A side-chain N-H hydrogen (e.g. lysine amine or amide/guanidino NH).
    Amine,
    /// An alcoholic or phenolic O-H.
    Hydroxyl,
    /// An S-H.
    Thiol,
}

/// One replaceable place: the atom it is on. An atom with several such
/// places (not used yet) is listed once for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub kind: SiteKind,
    pub atom: usize,
}

/// How a bridge or substituent joins units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkRule {
    /// The places it takes up.
    pub site: SiteKind,
    /// A bridge of a varying number of atoms of one element (sulfur
    /// bridges), at least one each; it then has no graph.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variable_element: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fragment {
    pub role: FragmentRole,
    /// The formula of its own atoms; absent for a bridge without a graph (a
    /// direct bond, or a bridge of a varying number of atoms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    /// Configuration that the graph does not carry (e.g. the anomer of a
    /// sugar unit, L amino acid residues); part of the identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configuration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<MolecularGraph>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<Site>,
    /// For bridges and substituents only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkRule>,
}

impl Fragment {
    /// The units one bridge or substituent joins (a fixed one takes a
    /// hydrogen from each).
    pub fn joins(&self) -> u32 {
        match self.role {
            FragmentRole::Bridge => 2,
            FragmentRole::Substituent => 1,
            FragmentRole::RepeatUnit | FragmentRole::EndGroup => 0,
        }
    }

    /// Element counts of the fragment's own atoms (empty without a graph).
    pub fn composition(&self) -> Result<BTreeMap<String, u32>, LedgerError> {
        match &self.graph {
            Some(g) => g.composition(),
            None => Ok(BTreeMap::new()),
        }
    }

    pub fn site_count(&self, kind: SiteKind) -> u32 {
        self.sites.iter().filter(|s| s.kind == kind).count() as u32
    }

    pub fn validate(&self, elements: &ElementTable) -> Result<(), LedgerError> {
        if self.configuration.as_ref().is_some_and(|c| !text(c)) {
            return Err(invalid("empty fragment configuration"));
        }
        let graph_atoms = self.graph.as_ref().map_or(0, |g| g.atoms.len());
        let mut open = vec![0_u32; graph_atoms];
        for a in &self.attachments {
            if a.atom >= graph_atoms || !(1..=3).contains(&a.order) {
                return Err(invalid("attachment atom or order"));
            }
            open[a.atom] += u32::from(a.order);
        }
        match (&self.graph, &self.formula) {
            (Some(graph), Some(formula)) => {
                let formula =
                    Formula::parse(formula, elements).map_err(|e| invalid(e.to_string()))?;
                if formula.charge_number() != 0 {
                    return Err(invalid("fragments are neutral"));
                }
                graph.validate_open(&formula, elements, &open)?;
            }
            (None, None) => {
                if !self.attachments.is_empty() || !self.sites.is_empty() {
                    return Err(invalid("attachments or sites without a graph"));
                }
            }
            _ => return Err(invalid("fragment graph and formula go together")),
        }
        let single = |port| self.attachments.iter().filter(|a| a.port == port).count();
        match self.role {
            FragmentRole::RepeatUnit => {
                let backbone = single(Port::Head) == 1
                    && single(Port::Tail) == 1
                    && self.attachments.len() == 2
                    && self.attachments.iter().all(|a| a.order == 1);
                if self.graph.is_none()
                    || self.link.is_some()
                    || !(backbone || self.attachments.is_empty())
                {
                    return Err(invalid(
                        "a repeat unit has a graph and a head and tail, or no open bonds",
                    ));
                }
            }
            FragmentRole::EndGroup => {
                if self.graph.is_none()
                    || self.link.is_some()
                    || !self.sites.is_empty()
                    || self.attachments.len() != 1
                    || single(Port::Bond) != 1
                    || self.attachments[0].order != 1
                {
                    return Err(invalid("an end group has one single open bond"));
                }
            }
            FragmentRole::Bridge | FragmentRole::Substituent => {
                let Some(link) = &self.link else {
                    return Err(invalid("a bridge or substituent needs a link rule"));
                };
                if !self.sites.is_empty() {
                    return Err(invalid("links have no sites of their own"));
                }
                if let Some(element) = &link.variable_element
                    && (elements.get(element).is_none()
                        || self.graph.is_some()
                        || self.role != FragmentRole::Bridge)
                {
                    return Err(invalid("a varying link is a bridge of one element"));
                }
                // A substituent has atoms; a bridge may be a bare bond.
                if self.role == FragmentRole::Substituent && self.graph.is_none() {
                    return Err(invalid("a substituent has a graph"));
                }
                if self.graph.is_some()
                    && (self.attachments.len() != self.joins() as usize
                        || single(Port::Bond) != self.attachments.len()
                        || self.attachments.iter().any(|a| a.order != 1))
                {
                    return Err(invalid("a link's open bonds match what it joins"));
                }
            }
        }
        let mut seen = Vec::new();
        for site in &self.sites {
            self.check_site(site)?;
            if seen.contains(site) {
                return Err(invalid("a site listed twice"));
            }
            seen.push(*site);
        }
        Ok(())
    }

    /// A declared site has to be there in the graph.
    fn check_site(&self, site: &Site) -> Result<(), LedgerError> {
        let graph = self
            .graph
            .as_ref()
            .ok_or_else(|| invalid("site without a graph"))?;
        let atom = graph
            .atoms
            .get(site.atom)
            .ok_or_else(|| invalid("site atom out of range"))?;
        let neighbours = |i: usize| {
            graph.bonds.iter().filter_map(move |b| match b.atoms {
                [u, v] if u == i => Some((v, b)),
                [u, v] if v == i => Some((u, b)),
                _ => None,
            })
        };
        let alkene_carbon = |i: usize| {
            graph.atoms[i].element == "C"
                && neighbours(i)
                    .any(|(j, b)| b.order == 2 && !b.aromatic && graph.atoms[j].element == "C")
        };
        let phenolic_carbon =
            |i: usize| neighbours(i).any(|(j, b)| b.order == 1 && graph.atoms[j].element == "O");
        let aromatic_neighbours = |i: usize| -> Vec<usize> {
            neighbours(i)
                .filter(|(_, b)| b.aromatic)
                .map(|(j, _)| j)
                .collect()
        };
        let ok = match site.kind {
            SiteKind::Thiol => atom.element == "S" && atom.hydrogens >= 1,
            SiteKind::Amine => {
                atom.element == "N"
                    && atom.hydrogens >= 1
                    && !self.attachments.iter().any(|a| a.atom == site.atom)
            }
            SiteKind::Hydroxyl => atom.element == "O" && atom.hydrogens >= 1,
            SiteKind::Alkene => alkene_carbon(site.atom),
            SiteKind::Allylic => {
                atom.element == "C"
                    && atom.hydrogens >= 1
                    && !alkene_carbon(site.atom)
                    && neighbours(site.atom).any(|(j, _)| alkene_carbon(j))
            }
            SiteKind::AromaticOrthoPara => {
                // Next to the carbon bearing O (ortho), or three aromatic
                // bonds away from it (para).
                let ring = aromatic_neighbours(site.atom);
                let ortho = ring.iter().any(|&j| phenolic_carbon(j));
                let para = ring.iter().any(|&j| {
                    aromatic_neighbours(j)
                        .into_iter()
                        .filter(|&k| k != site.atom)
                        .any(|k| {
                            aromatic_neighbours(k)
                                .into_iter()
                                .any(|l| l != j && l != site.atom && phenolic_carbon(l))
                        })
                });
                atom.element == "C" && atom.hydrogens >= 1 && (ortho || para)
            }
        };
        if ok {
            Ok(())
        } else {
            Err(invalid(format!(
                "site {:?} is not at atom {}",
                site.kind, site.atom
            )))
        }
    }

    /// The same structure: graphs isomorphic with their open bonds (head and
    /// tail told apart), the same role and the same configuration.
    pub fn is_same_structure(&self, other: &Self) -> bool {
        self.role == other.role
            && self.configuration == other.configuration
            && self.link == other.link
            && match (self.with_ports(), other.with_ports()) {
                (Some(a), Some(b)) => a.is_isomorphic_to(&b),
                (None, None) => true,
                _ => false,
            }
    }

    /// The graph with each open bond drawn to a marker atom naming its port.
    fn with_ports(&self) -> Option<MolecularGraph> {
        let mut graph = self.graph.clone()?;
        for a in &self.attachments {
            let marker = graph.atoms.len();
            graph.atoms.push(GraphAtom {
                element: match a.port {
                    Port::Head => "*head",
                    Port::Tail => "*tail",
                    Port::Bond => "*bond",
                }
                .to_owned(),
                isotope: None,
                formal_charge: 0,
                hydrogens: 0,
                stereo: None,
            });
            graph.bonds.push(GraphBond {
                atoms: [a.atom, marker],
                order: a.order,
                aromatic: false,
                stereo: None,
            });
        }
        Some(graph)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Architecture {
    /// Chains of backbone units.
    Linear,
    /// Chains of amino acid residues in a composition.
    Protein,
    /// Units joined only by bridges (they may branch and gel).
    Network,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndCount {
    pub record: String,
    pub per_chain: u32,
}

/// The make-up one polymer may have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolymerIdentity {
    pub architecture: Architecture,
    /// Repeat unit records.
    pub units: Vec<String>,
    /// The ends of one unbroken chain (none for a network).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ends: Vec<EndCount>,
    /// Bridge and substituent records that may join its units.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
}

impl PolymerIdentity {
    /// Check against the fragments it names.
    pub(super) fn validate<'a>(
        &self,
        fragment: impl Fn(&str) -> Option<&'a Fragment>,
    ) -> Result<(), LedgerError> {
        let named = |id: &str| fragment(id).ok_or_else(|| invalid(format!("no fragment {id}")));
        let unique = |ids: Vec<&str>| {
            let n = ids.len();
            ids.into_iter().collect::<BTreeSet<_>>().len() == n
        };
        if self.units.is_empty()
            || !unique(self.units.iter().map(String::as_str).collect())
            || !unique(self.ends.iter().map(|e| e.record.as_str()).collect())
            || !unique(self.links.iter().map(String::as_str).collect())
        {
            return Err(invalid("polymer units, ends and links: each once"));
        }
        for id in &self.units {
            let unit = named(id)?;
            let backbone = !unit.attachments.is_empty();
            if unit.role != FragmentRole::RepeatUnit
                || backbone != (self.architecture != Architecture::Network)
            {
                return Err(invalid(format!("{id} is not a unit of this polymer")));
            }
        }
        for end in &self.ends {
            if named(&end.record)?.role != FragmentRole::EndGroup || end.per_chain == 0 {
                return Err(invalid(format!("{} is not an end group", end.record)));
            }
        }
        let ends: u32 = self.ends.iter().map(|e| e.per_chain).sum();
        let wanted = if self.architecture == Architecture::Network {
            0
        } else {
            2
        };
        if ends != wanted {
            return Err(invalid(
                "a chain has two ends; a network's ends are not counted",
            ));
        }
        for id in &self.links {
            let link = named(id)?;
            let Some(rule) = &link.link else {
                return Err(invalid(format!("{id} is not a link")));
            };
            // Some unit must offer the place it takes.
            if !self
                .units
                .iter()
                .filter_map(|u| fragment(u))
                .any(|u| u.site_count(rule.site) > 0)
            {
                return Err(invalid(format!("no unit has a site for {id}")));
            }
        }
        Ok(())
    }
}
