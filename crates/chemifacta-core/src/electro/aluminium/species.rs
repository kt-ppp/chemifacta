//! The species of the aluminium cell and an amount table (mol) over them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    electro::{Error, GRAPHITE_RECORD, fm},
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

/// Species of the bench stocks, the bath, the anode and the metal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sp {
    /// Na3AlF6 (stock; in a cell it is held as 3 NaF + AlF3).
    Cryolite,
    AlF3,
    NaF,
    CaF2,
    /// Al2O3, dissolved or not (the cell works out how much is dissolved).
    Alumina,
    /// Carbon of the anodes.
    Carbon,
    /// Aluminium metal, liquid in a hot cell.
    Al,
}

pub const CRYOLITE_RECORD: &str = "substance.cryolite";
pub const ALF3_RECORD: &str = "substance.aluminium_fluoride";
pub const NAF_RECORD: &str = "substance.sodium_fluoride";
pub const FLUORITE_RECORD: &str = "substance.fluorite";
pub const ALUMINA_RECORD: &str = "substance.alumina";
pub const AL_SOLID_RECORD: &str = "substance.aluminium";
pub const AL_LIQUID_RECORD: &str = "phase.aluminium_liquid";

// Materials of the lots (`data/ledger/elec4b.toml`).
pub const CRYOLITE_POWDER: &str = "material.cryolite_powder";
pub const ALF3_POWDER: &str = "material.aluminium_fluoride_powder";
pub const FLUORSPAR_POWDER: &str = "material.fluorspar_powder";
pub const ALUMINA_POWDER: &str = "material.alumina_powder";
pub const CARBON_ANODE: &str = "material.carbon_anode";
pub const SMELTER_BATH: &str = "material.smelter_bath";
pub const ALUMINIUM_INGOT: &str = "material.aluminium_ingot";

impl Sp {
    pub const ALL: [Sp; 7] = [
        Sp::Cryolite,
        Sp::AlF3,
        Sp::NaF,
        Sp::CaF2,
        Sp::Alumina,
        Sp::Carbon,
        Sp::Al,
    ];

    /// Ledger record, formula and phase code (`molten` for the species that melt in a hot cell).
    pub fn spec(self, molten: bool) -> (&'static str, &'static str, &'static str) {
        let ph = if molten { "l" } else { "s" };
        match self {
            Sp::Cryolite => (CRYOLITE_RECORD, "Na3AlF6", ph),
            Sp::AlF3 => (ALF3_RECORD, "AlF3", ph),
            Sp::NaF => (NAF_RECORD, "NaF", ph),
            Sp::CaF2 => (FLUORITE_RECORD, "CaF2", ph),
            Sp::Alumina => (ALUMINA_RECORD, "Al2O3", "s"),
            Sp::Carbon => (GRAPHITE_RECORD, "C", "s"),
            Sp::Al if molten => (AL_LIQUID_RECORD, "Al", "l"),
            Sp::Al => (AL_SOLID_RECORD, "Al", "s"),
        }
    }

    pub fn from_spec(record: &str, formula: &str, phase: &str) -> Option<Sp> {
        Sp::ALL.into_iter().find(|s| {
            [false, true].into_iter().any(|molten| {
                let (r, f, p) = s.spec(molten);
                r == record && f == formula && p == phase
            })
        })
    }

    pub fn kg_per_mol(self, elements: &ElementTable) -> Result<f64, Error> {
        fm(self.spec(false).1, elements)
    }

    /// Atoms per formula unit (the heat capacity of a fluoride is taken per atom).
    pub fn atoms(self) -> f64 {
        match self {
            Sp::Cryolite => 10.0,
            Sp::AlF3 => 4.0,
            Sp::NaF => 2.0,
            Sp::CaF2 => 3.0,
            Sp::Alumina => 5.0,
            Sp::Carbon | Sp::Al => 1.0,
        }
    }

    pub fn is_fluoride(self) -> bool {
        matches!(self, Sp::Cryolite | Sp::AlF3 | Sp::NaF | Sp::CaF2)
    }
}

/// Amounts of species, mol.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Inv(pub BTreeMap<Sp, f64>);

impl Inv {
    pub fn get(&self, s: Sp) -> f64 {
        self.0.get(&s).copied().unwrap_or(0.0)
    }

    pub fn add(&mut self, s: Sp, mol: f64) {
        *self.0.entry(s).or_insert(0.0) += mol;
    }

    pub fn take(&mut self, s: Sp, mol: f64) -> Result<(), Error> {
        let have = self.get(s);
        if mol > have * (1.0 + 1e-12) + 1e-18 {
            return Err(Error::Range("a species ran out inside the smelter"));
        }
        self.0.insert(s, (have - mol).max(0.0));
        Ok(())
    }

    pub fn from_lot(lot: &Lot) -> Result<Self, Error> {
        let mut inv = Inv::default();
        for c in &lot.components {
            match c {
                Component::Chemical {
                    record,
                    formula,
                    phase,
                    mol,
                } => {
                    if !(mol.is_finite() && *mol >= 0.0) {
                        return Err(Error::Input("component amount must be nonnegative"));
                    }
                    let sp = Sp::from_spec(record, formula, phase)
                        .ok_or(Error::Input("component outside the aluminium model"))?;
                    inv.add(sp, *mol);
                }
                _ => return Err(Error::Input("component outside the aluminium model")),
            }
        }
        Ok(inv)
    }

    pub fn lot(&self, material: &str, origin: &str, molten: bool) -> Lot {
        let components = self
            .0
            .iter()
            .filter(|(_, mol)| **mol > 0.0)
            .map(|(sp, mol)| {
                let (record, formula, phase) = sp.spec(molten);
                Component::Chemical {
                    record: record.into(),
                    formula: formula.into(),
                    phase: phase.into(),
                    mol: *mol,
                }
            })
            .collect();
        Lot::new(material, origin, components)
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (sp, mol) in &self.0 {
            m += mol * sp.kg_per_mol(elements)?;
        }
        Ok(m)
    }

    pub fn is_empty(&self) -> bool {
        self.0.values().all(|v| *v <= 0.0)
    }
}
