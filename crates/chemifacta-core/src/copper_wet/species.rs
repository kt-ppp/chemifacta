//! The species of the wet copper tank and an amount table (mol) over them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    electro::{
        CL_MINUS_RECORD, COPPER_RECORD, CU_2PLUS_RECORD, Error, H_PLUS_RECORD, SO4_2MINUS_RECORD,
        SULFURIC_RECORD, WATER_RECORD, fm,
    },
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

/// Species of the tank's solids and liquor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sp {
    // Solids.
    Atacamite,
    Quartz,
    Cu,
    Fe,
    // Aqueous.
    Water,
    HPlus,
    So4,
    Cu2Plus,
    Cl,
    Fe2Plus,
    Fe3Plus,
    /// Liquid sulphuric acid (only in a stock being diluted).
    SulfuricAcid,
}

pub const ATACAMITE_RECORD: &str = "substance.atacamite";
pub const QUARTZ_RECORD: &str = "substance.quartz";
pub const IRON_RECORD: &str = "substance.iron";
pub const FE_2PLUS_RECORD: &str = "aqueous.fe_2plus";
pub const FE_3PLUS_RECORD: &str = "aqueous.fe_3plus";

// Materials of the lots (`data/ledger/met2a.toml`).
pub const ORE_LUMP: &str = "material.atacamite_ore_lump";
pub const ORE_CRUSHED: &str = "material.atacamite_ore_crushed";
pub const ORE_GROUND: &str = "material.atacamite_ore_ground";
pub const IRON_LUMP: &str = "material.scrap_iron_lump";
pub const IRON_SHEET: &str = "material.scrap_iron_sheet";
pub const IRON_POWDER: &str = "material.scrap_iron_powder";
pub const LIQUOR: &str = "material.copper_leach_liquor";
pub const WET_SOLIDS: &str = "material.copper_wet_solids";
pub use crate::electro::copper_refining::species::OIL_OF_VITRIOL;

impl Sp {
    pub const ALL: [Sp; 12] = [
        Sp::Atacamite,
        Sp::Quartz,
        Sp::Cu,
        Sp::Fe,
        Sp::Water,
        Sp::HPlus,
        Sp::So4,
        Sp::Cu2Plus,
        Sp::Cl,
        Sp::Fe2Plus,
        Sp::Fe3Plus,
        Sp::SulfuricAcid,
    ];

    /// Ledger record, formula and phase code.
    pub fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Sp::Atacamite => (ATACAMITE_RECORD, "Cu2Cl(OH)3", "s"),
            Sp::Quartz => (QUARTZ_RECORD, "SiO2", "s"),
            Sp::Cu => (COPPER_RECORD, "Cu", "s"),
            Sp::Fe => (IRON_RECORD, "Fe", "s"),
            Sp::Water => (WATER_RECORD, "H2O", "l"),
            Sp::HPlus => (H_PLUS_RECORD, "H+", "aq"),
            Sp::So4 => (SO4_2MINUS_RECORD, "SO4^2-", "aq"),
            Sp::Cu2Plus => (CU_2PLUS_RECORD, "Cu^2+", "aq"),
            Sp::Cl => (CL_MINUS_RECORD, "Cl-", "aq"),
            Sp::Fe2Plus => (FE_2PLUS_RECORD, "Fe^2+", "aq"),
            Sp::Fe3Plus => (FE_3PLUS_RECORD, "Fe^3+", "aq"),
            Sp::SulfuricAcid => (SULFURIC_RECORD, "H2SO4", "l"),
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

    /// Dissolved in the liquor (water counts).
    pub fn is_liquor(self) -> bool {
        !self.is_solid() && self != Sp::SulfuricAcid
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

    pub fn set(&mut self, s: Sp, mol: f64) {
        self.0.insert(s, mol);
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
                        .ok_or(Error::Input("component outside the wet copper model"))?;
                    inv.add(sp, *mol);
                }
                _ => return Err(Error::Input("component outside the wet copper model")),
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

    /// Net charge, mol of elementary charge (liquor species only).
    pub fn charge(&self) -> f64 {
        self.get(Sp::HPlus)
            + 2.0 * (self.get(Sp::Cu2Plus) + self.get(Sp::Fe2Plus))
            + 3.0 * self.get(Sp::Fe3Plus)
            - 2.0 * self.get(Sp::So4)
            - self.get(Sp::Cl)
    }
}
