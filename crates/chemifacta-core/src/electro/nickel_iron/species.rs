//! The species of the nickel-iron cell and of the making of its hydroxide, and an amount table
//! (mol) over them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    electro::{
        Error, GRAPHITE_RECORD, H_PLUS_RECORD, K_PLUS_RECORD, NA_PLUS_RECORD, OH_MINUS_RECORD,
        SO4_2MINUS_RECORD, WATER_RECORD, fm,
    },
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot},
        thermo::Species,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sp {
    // Solids of the plates and of the products of the dry route.
    NickelHydroxide,
    NickelicHydroxide,
    FerrousHydroxide,
    Iron,
    Nickel,
    NickelOxide,
    Heazlewoodite,
    Millerite,
    Troilite,
    Hematite,
    Graphite,
    Quartz,
    // Liquid and ions.
    Water,
    Hydrogen,
    Sodium,
    Potassium,
    Hydroxide,
    Sulfate,
    NickelIon,
}

pub const NICKEL_HYDROXIDE_RECORD: &str = "substance.nickel_hydroxide";
pub const NICKELIC_HYDROXIDE_RECORD: &str = "substance.nickelic_hydroxide";
pub const FERROUS_HYDROXIDE_RECORD: &str = "substance.ferrous_hydroxide";
pub const NICKEL_ION_RECORD: &str = "aqueous.ni_2plus";

// Materials of the lots.
pub const HYDROXIDE_CAKE: &str = "material.nickel_hydroxide_cake";
pub const POSITIVE: &str = "material.nife_positive";
pub const NEGATIVE: &str = "material.nife_negative";
pub const POTASH_LYE: &str = "material.potash_lye";
pub const SODA_LYE: &str = "material.aqueous_sodium_hydroxide";
pub const LIQUOR: &str = "material.nickel_sulfate_liquor";
pub const RESIDUE: &str = "material.nickel_residue";
pub const FILTRATE: &str = "material.nickel_filtrate";

impl Sp {
    pub const ALL: [Sp; 19] = [
        Sp::NickelHydroxide,
        Sp::NickelicHydroxide,
        Sp::FerrousHydroxide,
        Sp::Iron,
        Sp::Nickel,
        Sp::NickelOxide,
        Sp::Heazlewoodite,
        Sp::Millerite,
        Sp::Troilite,
        Sp::Hematite,
        Sp::Graphite,
        Sp::Quartz,
        Sp::Water,
        Sp::Hydrogen,
        Sp::Sodium,
        Sp::Potassium,
        Sp::Hydroxide,
        Sp::Sulfate,
        Sp::NickelIon,
    ];

    /// Ledger record, formula and phase code.
    pub fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Sp::NickelHydroxide => (NICKEL_HYDROXIDE_RECORD, "Ni(OH)2", "s"),
            Sp::NickelicHydroxide => (NICKELIC_HYDROXIDE_RECORD, "Ni(OH)3", "s"),
            Sp::FerrousHydroxide => (FERROUS_HYDROXIDE_RECORD, "Fe(OH)2", "s"),
            Sp::Iron => ("substance.iron", "Fe", "s"),
            Sp::Nickel => ("substance.nickel", "Ni", "s"),
            Sp::NickelOxide => ("substance.bunsenite", "NiO", "s"),
            Sp::Heazlewoodite => ("substance.heazlewoodite", "Ni3S2", "s"),
            Sp::Millerite => ("substance.millerite", "NiS", "s"),
            Sp::Troilite => ("substance.troilite", "FeS", "s"),
            Sp::Hematite => ("species.legacy_072", "Fe2O3", "s"),
            Sp::Graphite => (GRAPHITE_RECORD, "C", "s"),
            Sp::Quartz => ("substance.quartz", "SiO2", "s"),
            Sp::Water => (WATER_RECORD, "H2O", "l"),
            Sp::Hydrogen => (H_PLUS_RECORD, "H+", "aq"),
            Sp::Sodium => (NA_PLUS_RECORD, "Na+", "aq"),
            Sp::Potassium => (K_PLUS_RECORD, "K+", "aq"),
            Sp::Hydroxide => (OH_MINUS_RECORD, "OH-", "aq"),
            Sp::Sulfate => (SO4_2MINUS_RECORD, "SO4^2-", "aq"),
            Sp::NickelIon => (NICKEL_ION_RECORD, "Ni^2+", "aq"),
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

const OUTSIDE: Error = Error::Input("component outside the nickel-iron model");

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
        if mol > have * (1.0 + 1e-12) + 1e-15 {
            return Err(Error::Range(
                "a species ran out inside the nickel-iron cell",
            ));
        }
        self.0.insert(s, (have - mol).max(0.0));
        Ok(())
    }

    /// Amounts of a lot. The metallurgy phases of a furnace product or a reagent are read as
    /// the same species.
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
                Component::Phase { species, mol } => (
                    match species {
                        Species::Iron => Sp::Iron,
                        Species::Hematite => Sp::Hematite,
                        Species::Carbon => Sp::Graphite,
                        Species::Quartz => Sp::Quartz,
                        _ => return Err(OUTSIDE),
                    },
                    *mol,
                ),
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
