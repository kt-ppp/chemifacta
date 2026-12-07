//! The species of the Leclanche cell and an amount table (mol) over them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    electro::{
        CL_MINUS_RECORD, Error, GRAPHITE_RECORD, H2_GAS_RECORD, WATER_RECORD, ZINC_RECORD,
        ZN_2PLUS_RECORD, fm,
    },
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot},
        thermo::Species,
    },
};

/// Species of the can, the mix, the liquid and the gas of a Leclanche cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sp {
    // Solids.
    Zn,
    MnO2,
    Mn2O3,
    Carbon,
    Quartz,
    Hematite,
    /// ZnCl2.2NH3, laid down by the discharge.
    Diammine,
    /// The salts of the bench, before they are dissolved.
    SalAmmoniac,
    ZincChloride,
    // Liquid and ions.
    Water,
    Ammonium,
    Chloride,
    ZincIon,
    // Gas.
    H2,
}

pub const PYROLUSITE_RECORD: &str = "substance.pyrolusite";
pub const BIXBYITE_RECORD: &str = "substance.bixbyite";
pub const QUARTZ_RECORD: &str = "substance.quartz";
pub const HEMATITE_RECORD: &str = "species.legacy_072";
pub const DIAMMINE_RECORD: &str = "substance.zinc_diammine_chloride";
pub const SAL_AMMONIAC_RECORD: &str = "species.legacy_030";
pub const ZINC_CHLORIDE_RECORD: &str = "substance.zinc_chloride";
pub const AMMONIUM_RECORD: &str = "species.legacy_019";

// Materials of the lots.
pub const MANGANESE_ORE: &str = "material.manganese_ore";
pub const CARBON: &str = "material.dry_cell_carbon";
pub const LIQUOR: &str = "material.dry_cell_liquor";
pub const DEPOLARIZER: &str = "material.dry_cell_depolarizer";
pub const PASTE: &str = "material.dry_cell_paste";
/// The zinc of the can is the electrochemistry bench's zinc electrode.
pub const ZINC_CAN: &str = crate::electro::MATERIAL_ZINC_ELECTRODE;

impl Sp {
    pub const ALL: [Sp; 14] = [
        Sp::Zn,
        Sp::MnO2,
        Sp::Mn2O3,
        Sp::Carbon,
        Sp::Quartz,
        Sp::Hematite,
        Sp::Diammine,
        Sp::SalAmmoniac,
        Sp::ZincChloride,
        Sp::Water,
        Sp::Ammonium,
        Sp::Chloride,
        Sp::ZincIon,
        Sp::H2,
    ];

    /// Ledger record, formula and phase code.
    pub fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Sp::Zn => (ZINC_RECORD, "Zn", "s"),
            Sp::MnO2 => (PYROLUSITE_RECORD, "MnO2", "s"),
            Sp::Mn2O3 => (BIXBYITE_RECORD, "Mn2O3", "s"),
            Sp::Carbon => (GRAPHITE_RECORD, "C", "s"),
            Sp::Quartz => (QUARTZ_RECORD, "SiO2", "s"),
            Sp::Hematite => (HEMATITE_RECORD, "Fe2O3", "s"),
            Sp::Diammine => (DIAMMINE_RECORD, "ZnCl2·2NH3", "s"),
            Sp::SalAmmoniac => (SAL_AMMONIAC_RECORD, "NH4Cl", "s"),
            Sp::ZincChloride => (ZINC_CHLORIDE_RECORD, "ZnCl2", "s"),
            Sp::Water => (WATER_RECORD, "H2O", "l"),
            Sp::Ammonium => (AMMONIUM_RECORD, "NH4+", "aq"),
            Sp::Chloride => (CL_MINUS_RECORD, "Cl-", "aq"),
            Sp::ZincIon => (ZN_2PLUS_RECORD, "Zn^2+", "aq"),
            Sp::H2 => (H2_GAS_RECORD, "H2", "g"),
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
}

/// Amounts of species, mol.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Inv(pub BTreeMap<Sp, f64>);

const OUTSIDE: Error = Error::Input("component outside the dry-cell model");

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
            return Err(Error::Range("a species ran out inside the dry cell"));
        }
        self.0.insert(s, (have - mol).max(0.0));
        Ok(())
    }

    /// Amounts of a lot. The ore of a mine carries its quartz and hematite as
    /// the metallurgy phases; they are read as the same species.
    pub fn from_lot(lot: &Lot) -> Result<Self, Error> {
        let mut inv = Inv::default();
        for c in &lot.components {
            let (sp, mol) = match c {
                Component::Chemical {
                    record,
                    formula,
                    phase,
                    mol,
                } => (Sp::from_spec(record, formula, phase).ok_or(OUTSIDE)?, *mol),
                Component::Phase {
                    species: Species::Quartz,
                    mol,
                } => (Sp::Quartz, *mol),
                Component::Phase {
                    species: Species::Hematite,
                    mol,
                } => (Sp::Hematite, *mol),
                _ => return Err(OUTSIDE),
            };
            if !(mol.is_finite() && mol >= 0.0) {
                return Err(Error::Input("component amount must be nonnegative"));
            }
            inv.add(sp, mol);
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

    pub fn kg_of(&self, sp: Sp, elements: &ElementTable) -> Result<f64, Error> {
        Ok(self.get(sp) * sp.kg_per_mol(elements)?)
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (sp, mol) in &self.0 {
            m += mol * sp.kg_per_mol(elements)?;
        }
        Ok(m)
    }

    /// Whether only the listed species are present.
    pub fn only(&self, allowed: &[Sp]) -> bool {
        self.0.iter().all(|(s, n)| *n == 0.0 || allowed.contains(s))
    }
}
