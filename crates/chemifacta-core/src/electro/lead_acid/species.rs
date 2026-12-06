//! The species of the lead-acid cell and an amount table (mol) over them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    electro::{
        Error, H_PLUS_RECORD, H2_GAS_RECORD, O2_GAS_RECORD, SO4_2MINUS_RECORD, SULFURIC_RECORD,
        WATER_RECORD, fm,
    },
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

/// Species of the plates, the acid and the gases of a lead-acid cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sp {
    // Solids.
    Pb,
    PbO,
    PbSO4,
    PbO2,
    // Aqueous.
    Water,
    HPlus,
    So4,
    /// Liquid sulphuric acid (only in a stock being diluted).
    SulfuricAcid,
    // Gases.
    H2,
    O2,
}

pub const LEAD_RECORD: &str = "substance.lead";
pub const LITHARGE_RECORD: &str = "substance.lead_oxide";
pub const ANGLESITE_RECORD: &str = "substance.anglesite";
pub const PLATTNERITE_RECORD: &str = "substance.plattnerite";

// Materials of the lots (`data/ledger/adv1b.toml`; the oil of vitriol is ELEC3b's).
pub const LEAD_SHEET: &str = "material.lead_sheet";
pub const PASTED_PLATE: &str = "material.accumulator_pasted_plate";
pub const ACID: &str = "material.accumulator_acid";
pub const OIL_OF_VITRIOL: &str = "material.oil_of_vitriol_66be";
/// The bench's litharge stock is the ledger's litharge material.
pub const LITHARGE: &str = "material.litharge";

impl Sp {
    pub const ALL: [Sp; 10] = [
        Sp::Pb,
        Sp::PbO,
        Sp::PbSO4,
        Sp::PbO2,
        Sp::Water,
        Sp::HPlus,
        Sp::So4,
        Sp::SulfuricAcid,
        Sp::H2,
        Sp::O2,
    ];

    /// Ledger record, formula and phase code.
    pub fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Sp::Pb => (LEAD_RECORD, "Pb", "s"),
            Sp::PbO => (LITHARGE_RECORD, "PbO", "s"),
            Sp::PbSO4 => (ANGLESITE_RECORD, "PbSO4", "s"),
            Sp::PbO2 => (PLATTNERITE_RECORD, "PbO2", "s"),
            Sp::Water => (WATER_RECORD, "H2O", "l"),
            Sp::HPlus => (H_PLUS_RECORD, "H+", "aq"),
            Sp::So4 => (SO4_2MINUS_RECORD, "SO4^2-", "aq"),
            Sp::SulfuricAcid => (SULFURIC_RECORD, "H2SO4", "l"),
            Sp::H2 => (H2_GAS_RECORD, "H2", "g"),
            Sp::O2 => (O2_GAS_RECORD, "O2", "g"),
        }
    }

    pub fn from_spec(record: &str, formula: &str, phase: &str) -> Option<Sp> {
        Sp::ALL.into_iter().find(|s| {
            let (r, f, p) = s.spec();
            r == record && f == formula && p == phase
        })
    }

    pub fn kg_per_mol(self, elements: &ElementTable) -> Result<f64, Error> {
        fm(self.spec().1, elements)
    }

    pub fn is_solid(self) -> bool {
        self.spec().2 == "s"
    }
}

/// Amounts of species, mol. Keys with zero are dropped when a lot is made.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Inv(pub BTreeMap<Sp, f64>);

impl Inv {
    pub fn get(&self, s: Sp) -> f64 {
        self.0.get(&s).copied().unwrap_or(0.0)
    }

    pub fn add(&mut self, s: Sp, mol: f64) {
        *self.0.entry(s).or_insert(0.0) += mol;
    }

    /// Remove `mol` of `s`; the amount may not go below zero by more than rounding.
    pub fn take(&mut self, s: Sp, mol: f64) -> Result<(), Error> {
        let have = self.get(s);
        if mol > have * (1.0 + 1e-12) + 1e-18 {
            return Err(Error::Range("a species ran out inside the accumulator"));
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
                        .ok_or(Error::Input("component outside the lead-acid model"))?;
                    inv.add(sp, *mol);
                }
                _ => return Err(Error::Input("component outside the lead-acid model")),
            }
        }
        Ok(inv)
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let components = self
            .0
            .iter()
            .filter(|(_, mol)| **mol > 0.0)
            .map(|(sp, mol)| {
                let (record, formula, phase) = sp.spec();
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
