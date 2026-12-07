//! The species of the photographic bench and an amount table (mol) over them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    electro::{Error, fm},
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Sp {
    // Solids.
    Ag,
    AgCl,
    Ag2O,
    Iron,
    // Aqueous ions and molecules.
    AgPlus,
    No3,
    NaPlus,
    ClMinus,
    HPlus,
    OhMinus,
    Nh3,
    Nh4,
    AgNh3Two,
    AgCl2,
    Fe2,
    Fe3,
    So4,
    S2O3,
    AgS2O3Two,
    Formaldehyde,
    Formate,
    Sugar,
    Gluconate,
    // Liquids.
    Water,
    Hno3,
    // ADV1f-3: bromine, potassium bromide and the dry plate. Added at the end so that the
    // order, and so the bytes, of older inventories stay as they were.
    AgBr,
    KBr,
    KCl,
    FeCO3,
    FeC2O4,
    BrMinus,
    Br2,
    KPlus,
    MgTwo,
    Co3,
    Oxalate,
    FeOx2,
    FeOx3,
    Chlorine,
}

/// Material names of the lots of this bench (`data/ledger/adv1c.toml`).
pub const SOLUTION: &str = "material.photo_solution";
pub const SILVER_NITRATE_SOLUTION: &str = "material.silver_nitrate_solution";
pub const AMMONIACAL_SILVER: &str = "material.ammoniacal_silver";
pub const SILVER_SLUDGE: &str = "material.silver_sludge";
pub const IRON_WIRE: &str = "material.photo_iron";
pub const SILVER_MATERIAL: &str = "material.photo_silver";
pub const WATER_MATERIAL: &str = "material.water";
pub const NITRIC_ACID_MATERIAL: &str = "material.nitric_acid";
/// ADV1f-3 (`data/ledger/adv1f.toml`).
pub const BITTERN: &str = "material.bittern";
pub const SPENT_BITTERN: &str = "material.spent_bittern";
pub const FERROUS_BROMIDE_LIQUOR: &str = "material.ferrous_bromide_liquor";
pub const BROMIDE_SALT: &str = "material.potassium_bromide_salt";
pub const IRON_CARBONATE: &str = "material.iron_carbonate_residue";
pub const CHLORINE: &str = "material.chlorine_gas";
pub const GELATIN: &str = "material.photographic_gelatin";
pub const POTASH: &str = "material.potash_solution";

impl Sp {
    pub const ALL: [Sp; 39] = [
        Sp::Ag,
        Sp::AgCl,
        Sp::Ag2O,
        Sp::Iron,
        Sp::AgPlus,
        Sp::No3,
        Sp::NaPlus,
        Sp::ClMinus,
        Sp::HPlus,
        Sp::OhMinus,
        Sp::Nh3,
        Sp::Nh4,
        Sp::AgNh3Two,
        Sp::AgCl2,
        Sp::Fe2,
        Sp::Fe3,
        Sp::So4,
        Sp::S2O3,
        Sp::AgS2O3Two,
        Sp::Formaldehyde,
        Sp::Formate,
        Sp::Sugar,
        Sp::Gluconate,
        Sp::Water,
        Sp::Hno3,
        Sp::AgBr,
        Sp::KBr,
        Sp::KCl,
        Sp::FeCO3,
        Sp::FeC2O4,
        Sp::BrMinus,
        Sp::Br2,
        Sp::KPlus,
        Sp::MgTwo,
        Sp::Co3,
        Sp::Oxalate,
        Sp::FeOx2,
        Sp::FeOx3,
        Sp::Chlorine,
    ];

    /// Ledger record, formula and phase code.
    pub fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Sp::Ag => ("substance.silver", "Ag", "s"),
            Sp::AgCl => ("substance.chlorargyrite", "AgCl", "s"),
            Sp::Ag2O => ("substance.argentous_oxide", "Ag2O", "s"),
            Sp::Iron => ("substance.iron", "Fe", "s"),
            Sp::AgPlus => ("species.legacy_010", "Ag+", "aq"),
            Sp::No3 => ("species.legacy_017", "NO3-", "aq"),
            Sp::NaPlus => ("species.legacy_005", "Na+", "aq"),
            Sp::ClMinus => ("species.legacy_011", "Cl-", "aq"),
            Sp::HPlus => ("species.legacy_003", "H+", "aq"),
            Sp::OhMinus => ("species.legacy_004", "OH-", "aq"),
            Sp::Nh3 => ("species.legacy_018", "NH3", "aq"),
            Sp::Nh4 => ("species.legacy_019", "NH4+", "aq"),
            Sp::AgNh3Two => ("aqueous.ag_nh3_2plus", "Ag(NH3)2+", "aq"),
            Sp::AgCl2 => ("aqueous.agcl2_minus", "AgCl2-", "aq"),
            Sp::Fe2 => ("aqueous.fe_2plus", "Fe^2+", "aq"),
            Sp::Fe3 => ("aqueous.fe_3plus", "Fe^3+", "aq"),
            Sp::So4 => ("species.legacy_012", "SO4^2-", "aq"),
            Sp::S2O3 => ("aqueous.s2o3_2minus", "S2O3^2-", "aq"),
            Sp::AgS2O3Two => ("aqueous.ag_s2o3_2_3minus", "Ag(S2O3)2^3-", "aq"),
            Sp::Formaldehyde => ("aqueous.formaldehyde", "CH2O", "aq"),
            Sp::Formate => ("aqueous.formate", "HCOO-", "aq"),
            Sp::Sugar => ("aqueous.invert_sugar", "C6H12O6", "aq"),
            Sp::Gluconate => ("aqueous.gluconate", "C6H11O7-", "aq"),
            Sp::Water => ("species.legacy_001", "H2O", "l"),
            Sp::Hno3 => ("species.legacy_069", "HNO3", "l"),
            Sp::AgBr => ("substance.bromargyrite", "AgBr", "s"),
            Sp::KBr => ("substance.potassium_bromide", "KBr", "s"),
            Sp::KCl => ("species.legacy_033", "KCl", "s"),
            Sp::FeCO3 => ("substance.siderite_precipitate", "FeCO3", "s"),
            Sp::FeC2O4 => ("substance.ferrous_oxalate", "FeC2O4", "s"),
            Sp::BrMinus => ("aqueous.br_minus", "Br-", "aq"),
            Sp::Br2 => ("aqueous.br2", "Br2", "aq"),
            Sp::KPlus => ("species.legacy_006", "K+", "aq"),
            Sp::MgTwo => ("species.legacy_008", "Mg^2+", "aq"),
            Sp::Co3 => ("species.legacy_013", "CO3^2-", "aq"),
            Sp::Oxalate => ("aqueous.oxalate_2minus", "C2O4^2-", "aq"),
            Sp::FeOx2 => ("aqueous.fe_oxalate_2_2minus", "Fe(C2O4)2^2-", "aq"),
            Sp::FeOx3 => ("aqueous.fe_oxalate_3_3minus", "Fe(C2O4)3^3-", "aq"),
            Sp::Chlorine => ("substance.chlorine", "Cl2", "g"),
        }
    }

    pub fn from_spec(record: &str, formula: &str, phase: &str) -> Option<Sp> {
        Sp::ALL.into_iter().find(|s| {
            let (r, f, p) = s.spec();
            r == record && f == formula && p == phase
        })
    }

    /// Charge number.
    pub fn charge(self) -> f64 {
        match self {
            Sp::AgPlus | Sp::NaPlus | Sp::HPlus | Sp::Nh4 | Sp::AgNh3Two | Sp::KPlus => 1.0,
            Sp::Fe2 | Sp::MgTwo => 2.0,
            Sp::Fe3 => 3.0,
            Sp::No3
            | Sp::ClMinus
            | Sp::OhMinus
            | Sp::AgCl2
            | Sp::Formate
            | Sp::Gluconate
            | Sp::BrMinus => -1.0,
            Sp::So4 | Sp::S2O3 | Sp::Co3 | Sp::Oxalate | Sp::FeOx2 => -2.0,
            Sp::AgS2O3Two | Sp::FeOx3 => -3.0,
            _ => 0.0,
        }
    }

    pub fn kg_per_mol(self, elements: &ElementTable) -> Result<f64, Error> {
        fm(self.spec().1, elements)
    }

    pub fn is_solid(self) -> bool {
        self.spec().2 == "s"
    }

    /// In the liquid of a bath or a layer (dissolved or the water itself).
    pub fn is_liquid(self) -> bool {
        !self.is_solid() && self.spec().2 != "g"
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
        let v = self.0.entry(s).or_insert(0.0);
        *v += mol;
        // Rounding only: an amount may not be left a hair below zero.
        if *v < 0.0 && *v > -1e-15 {
            *v = 0.0;
        }
    }

    pub fn set(&mut self, s: Sp, mol: f64) {
        self.0.insert(s, mol.max(0.0));
    }

    /// Remove `mol` of `s`; the amount may not go below zero by more than rounding.
    pub fn take(&mut self, s: Sp, mol: f64) -> Result<(), Error> {
        let have = self.get(s);
        if mol > have * (1.0 + 1e-12) + 1e-18 {
            return Err(Error::Range(
                "a species ran out inside the photographic bench",
            ));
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
                        .ok_or(Error::Input("component outside the photographic model"))?;
                    inv.add(sp, *mol);
                }
                _ => return Err(Error::Input("component outside the photographic model")),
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

    pub fn merge(&mut self, other: &Inv) {
        for (s, n) in &other.0 {
            self.add(*s, *n);
        }
    }

    pub fn scaled(&self, f: f64) -> Inv {
        Inv(self.0.iter().map(|(s, n)| (*s, n * f)).collect())
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (sp, mol) in &self.0 {
            m += mol * sp.kg_per_mol(elements)?;
        }
        Ok(m)
    }

    /// Mass of the liquid (water and everything dissolved), kg.
    pub fn liquid_mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (sp, mol) in &self.0 {
            if sp.is_liquid() {
                m += mol * sp.kg_per_mol(elements)?;
            }
        }
        Ok(m)
    }

    pub fn net_charge(&self) -> f64 {
        self.0.iter().map(|(s, n)| s.charge() * n).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.0.values().all(|v| *v <= 0.0)
    }

    /// Element amounts (mol), for balance checks without going through a lot.
    pub fn element_mol(&self, elements: &ElementTable) -> Result<BTreeMap<String, f64>, Error> {
        self.lot("", "").element_mol(elements)
    }
}
