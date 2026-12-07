//! The species of the cuprous oxide bench and an amount table (mol) over them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    electro::{Error, fm},
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

/// Material names of the lots of this bench (`data/ledger/adv1f.toml`).
pub const PLATE: &str = "material.cuprous_plate";
pub const POWDER: &str = "material.copper_oxide_powder";
pub const SLURRY: &str = "material.cuprous_slurry";
pub const SOLUTION: &str = "material.cuprous_solution";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Cs {
    // Solids.
    Copper,
    CuprousOxide,
    CupricOxide,
    CuprousHydrate,
    CupricHydroxide,
    CuprousChloride,
    // Dissolved.
    CopperTwo,
    Sulfate,
    SodiumIon,
    PotassiumIon,
    Hydroxide,
    HydrogenIon,
    Chloride,
    Tartrate,
    Sugar,
    Gluconate,
    Glucarate,
    Ammonia,
    CuprousChlorideIon,
    CuprousAmmine,
    CupricAmmine,
    // Liquid.
    Water,
}

impl Cs {
    pub const ALL: [Cs; 22] = [
        Cs::Copper,
        Cs::CuprousOxide,
        Cs::CupricOxide,
        Cs::CuprousHydrate,
        Cs::CupricHydroxide,
        Cs::CuprousChloride,
        Cs::CopperTwo,
        Cs::Sulfate,
        Cs::SodiumIon,
        Cs::PotassiumIon,
        Cs::Hydroxide,
        Cs::HydrogenIon,
        Cs::Chloride,
        Cs::Tartrate,
        Cs::Sugar,
        Cs::Gluconate,
        Cs::Glucarate,
        Cs::Ammonia,
        Cs::CuprousChlorideIon,
        Cs::CuprousAmmine,
        Cs::CupricAmmine,
        Cs::Water,
    ];

    /// Ledger record, formula and phase code.
    pub fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Cs::Copper => ("substance.copper", "Cu", "s"),
            Cs::CuprousOxide => ("substance.cuprite", "Cu2O", "s"),
            Cs::CupricOxide => ("substance.tenorite", "CuO", "s"),
            Cs::CuprousHydrate => ("substance.cuprous_hydroxide", "CuOH", "s"),
            Cs::CupricHydroxide => ("substance.copper_hydroxide", "Cu(OH)2", "s"),
            Cs::CuprousChloride => ("substance.nantokite", "CuCl", "s"),
            Cs::CopperTwo => ("aqueous.cu_2plus", "Cu^2+", "aq"),
            Cs::Sulfate => ("species.legacy_012", "SO4^2-", "aq"),
            Cs::SodiumIon => ("species.legacy_005", "Na+", "aq"),
            Cs::PotassiumIon => ("species.legacy_006", "K+", "aq"),
            Cs::Hydroxide => ("species.legacy_004", "OH-", "aq"),
            Cs::HydrogenIon => ("species.legacy_003", "H+", "aq"),
            Cs::Chloride => ("species.legacy_011", "Cl-", "aq"),
            Cs::Tartrate => ("aqueous.tartrate_2minus", "C4H4O6^2-", "aq"),
            Cs::Sugar => ("aqueous.invert_sugar", "C6H12O6", "aq"),
            Cs::Gluconate => ("aqueous.gluconate", "C6H11O7-", "aq"),
            Cs::Glucarate => ("aqueous.glucarate_2minus", "C6H8O8^2-", "aq"),
            Cs::Ammonia => ("species.legacy_018", "NH3", "aq"),
            Cs::CuprousChlorideIon => ("aqueous.cucl2_minus", "CuCl2-", "aq"),
            Cs::CuprousAmmine => ("aqueous.cu_nh3_2plus", "Cu(NH3)2+", "aq"),
            Cs::CupricAmmine => ("aqueous.cu_nh3_4_2plus", "Cu(NH3)4^2+", "aq"),
            Cs::Water => ("species.legacy_001", "H2O", "l"),
        }
    }

    pub fn from_spec(record: &str, formula: &str, phase: &str) -> Option<Cs> {
        Cs::ALL.into_iter().find(|s| {
            let (r, f, p) = s.spec();
            r == record && f == formula && p == phase
        })
    }

    /// Charge number.
    pub fn charge(self) -> f64 {
        match self {
            Cs::SodiumIon | Cs::PotassiumIon | Cs::HydrogenIon | Cs::CuprousAmmine => 1.0,
            Cs::CopperTwo | Cs::CupricAmmine => 2.0,
            Cs::Hydroxide | Cs::Chloride | Cs::Gluconate | Cs::CuprousChlorideIon => -1.0,
            Cs::Sulfate | Cs::Tartrate | Cs::Glucarate => -2.0,
            _ => 0.0,
        }
    }

    /// Copper atoms of one formula unit.
    pub fn copper(self) -> f64 {
        match self {
            Cs::CuprousOxide => 2.0,
            Cs::Copper
            | Cs::CupricOxide
            | Cs::CuprousHydrate
            | Cs::CupricHydroxide
            | Cs::CuprousChloride
            | Cs::CopperTwo
            | Cs::CuprousChlorideIon
            | Cs::CuprousAmmine
            | Cs::CupricAmmine => 1.0,
            _ => 0.0,
        }
    }

    pub fn kg_per_mol(self, elements: &ElementTable) -> Result<f64, Error> {
        fm(self.spec().1, elements)
    }

    pub fn is_solid(self) -> bool {
        self.spec().2 == "s"
    }
}

/// Amounts of species, mol.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Amounts(pub BTreeMap<Cs, f64>);

impl Amounts {
    pub fn get(&self, s: Cs) -> f64 {
        self.0.get(&s).copied().unwrap_or(0.0)
    }

    pub fn add(&mut self, s: Cs, mol: f64) {
        let v = self.0.entry(s).or_insert(0.0);
        *v += mol;
        // Rounding only: an amount may not be left a hair below zero.
        if *v < 0.0 && *v > -1e-12 {
            *v = 0.0;
        }
    }

    pub fn from_lot(lot: &Lot) -> Result<Self, Error> {
        let mut a = Amounts::default();
        for c in &lot.components {
            let Component::Chemical {
                record,
                formula,
                phase,
                mol,
            } = c
            else {
                return Err(Error::Input("component outside the cuprous oxide model"));
            };
            if !(mol.is_finite() && *mol >= 0.0) {
                return Err(Error::Input("component amount must be nonnegative"));
            }
            let s = Cs::from_spec(record, formula, phase)
                .ok_or(Error::Input("component outside the cuprous oxide model"))?;
            a.add(s, *mol);
        }
        Ok(a)
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let components = self
            .0
            .iter()
            .filter(|(_, mol)| **mol > 0.0)
            .map(|(s, mol)| {
                let (record, formula, phase) = s.spec();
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

    pub fn merge(&mut self, other: &Amounts) {
        for (s, n) in &other.0 {
            self.add(*s, *n);
        }
    }

    pub fn solids(&self) -> Amounts {
        Amounts(
            self.0
                .iter()
                .filter(|(s, _)| s.is_solid())
                .map(|(s, n)| (*s, *n))
                .collect(),
        )
    }

    pub fn liquid(&self) -> Amounts {
        Amounts(
            self.0
                .iter()
                .filter(|(s, _)| !s.is_solid())
                .map(|(s, n)| (*s, *n))
                .collect(),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.0.values().all(|v| *v <= 0.0)
    }

    /// Copper atoms, mol.
    pub fn copper(&self) -> f64 {
        self.0.iter().map(|(s, n)| s.copper() * n).sum()
    }

    pub fn net_charge(&self) -> f64 {
        self.0.iter().map(|(s, n)| s.charge() * n).sum()
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut m = 0.0;
        for (s, n) in &self.0 {
            m += n * s.kg_per_mol(elements)?;
        }
        Ok(m)
    }

    /// Element amounts, mol.
    pub fn element_mol(&self, elements: &ElementTable) -> Result<BTreeMap<String, f64>, Error> {
        self.lot("", "").element_mol(elements)
    }
}
