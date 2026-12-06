//! The species of the silicon bench and an amount table (mol) over them.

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
    Quartz,
    Carbon,
    Si,
    SiC,
    Fe,
    Al,
    Ca,
    B,
    P,
    Fe2O3,
    Al2O3,
    CaO,
    B2O3,
    P2O5,
    AlCl3,
    FeCl2,
    FeCl3,
    CaCl2,
    CaOH2,
    // Liquids.
    SiHCl3,
    SiCl4,
    BCl3,
    PCl3,
    Water,
    // Gases kept in a lot (cylinders).
    Hcl,
    H2,
    Cl2,
    // Dissolved.
    NaPlus,
    OhMinus,
    SiO3,
    AlOH4,
}

/// Material names of the lots of this bench (`data/ledger/adv1d.toml`).
pub const QUARTZ_STOCK: &str = "material.furnace_quartz";
pub const SAND_STOCK: &str = "material.furnace_sand";
pub const COKE_STOCK: &str = "material.furnace_coke";
pub const CHARCOAL_STOCK: &str = "material.furnace_charcoal";
pub const SILICON_METAL: &str = "material.crude_silicon";
pub const CARBIDE_LUMP: &str = "material.silicon_carbide_lump";
pub const FURNACE_RESIDUE: &str = "material.furnace_residue";
pub const SILICA_FUME: &str = "material.silica_fume";
pub const LYE_STOCK: &str = "material.si_alkali_lye";
pub const ASSAY_SLURRY: &str = "material.silicon_assay_slurry";
pub const HCL_STOCK: &str = "material.si_hydrogen_chloride";
pub const CHLORINE_STOCK: &str = "material.si_chlorine";
pub const CRUDE_CHLOROSILANE: &str = "material.crude_chlorosilane";
pub const CHLORINATION_RESIDUE: &str = "material.chlorination_residue";
pub const CHLOROSILANE_CUT: &str = "material.chlorosilane_cut";
pub const POT_RESIDUE: &str = "material.chlorosilane_pot_residue";

impl Sp {
    pub const ALL: [Sp; 31] = [
        Sp::Quartz,
        Sp::Carbon,
        Sp::Si,
        Sp::SiC,
        Sp::Fe,
        Sp::Al,
        Sp::Ca,
        Sp::B,
        Sp::P,
        Sp::Fe2O3,
        Sp::Al2O3,
        Sp::CaO,
        Sp::B2O3,
        Sp::P2O5,
        Sp::AlCl3,
        Sp::FeCl2,
        Sp::FeCl3,
        Sp::CaCl2,
        Sp::CaOH2,
        Sp::SiHCl3,
        Sp::SiCl4,
        Sp::BCl3,
        Sp::PCl3,
        Sp::Water,
        Sp::Hcl,
        Sp::H2,
        Sp::Cl2,
        Sp::NaPlus,
        Sp::OhMinus,
        Sp::SiO3,
        Sp::AlOH4,
    ];

    /// Ledger record, formula and phase code.
    pub fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Sp::Quartz => ("substance.quartz", "SiO2", "s"),
            Sp::Carbon => ("species.legacy_056", "C", "s"),
            Sp::Si => ("substance.silicon", "Si", "s"),
            Sp::SiC => ("substance.silicon_carbide", "SiC", "s"),
            Sp::Fe => ("substance.iron", "Fe", "s"),
            Sp::Al => ("substance.aluminium", "Al", "s"),
            Sp::Ca => ("substance.calcium", "Ca", "s"),
            Sp::B => ("substance.boron", "B", "s"),
            Sp::P => ("substance.phosphorus", "P", "s"),
            Sp::Fe2O3 => ("species.legacy_072", "Fe2O3", "s"),
            Sp::Al2O3 => ("substance.alumina", "Al2O3", "s"),
            Sp::CaO => ("species.legacy_024", "CaO", "s"),
            Sp::B2O3 => ("substance.boron_oxide", "B2O3", "s"),
            Sp::P2O5 => ("substance.phosphorus_pentoxide", "P2O5", "s"),
            Sp::AlCl3 => ("substance.aluminium_chloride", "AlCl3", "s"),
            Sp::FeCl2 => ("substance.ferrous_chloride", "FeCl2", "s"),
            Sp::FeCl3 => ("substance.ferric_chloride", "FeCl3", "s"),
            Sp::CaCl2 => ("species.legacy_026", "CaCl2", "s"),
            Sp::CaOH2 => ("species.legacy_025", "Ca(OH)2", "s"),
            Sp::SiHCl3 => ("substance.trichlorosilane", "SiHCl3", "l"),
            Sp::SiCl4 => ("substance.silicon_tetrachloride", "SiCl4", "l"),
            Sp::BCl3 => ("substance.boron_trichloride", "BCl3", "l"),
            Sp::PCl3 => ("substance.phosphorus_trichloride", "PCl3", "l"),
            Sp::Water => ("species.legacy_001", "H2O", "l"),
            Sp::Hcl => ("species.legacy_048", "HCl", "g"),
            Sp::H2 => ("substance.hydrogen", "H2", "g"),
            Sp::Cl2 => ("substance.chlorine", "Cl2", "g"),
            Sp::NaPlus => ("species.legacy_005", "Na+", "aq"),
            Sp::OhMinus => ("species.legacy_004", "OH-", "aq"),
            Sp::SiO3 => ("aqueous.silicate", "SiO3^2-", "aq"),
            Sp::AlOH4 => ("aqueous.aluminate", "Al(OH)4-", "aq"),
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
            Sp::NaPlus => 1.0,
            Sp::OhMinus | Sp::AlOH4 => -1.0,
            Sp::SiO3 => -2.0,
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
                        .ok_or(Error::Input("component outside the silicon model"))?;
                    inv.add(sp, *mol);
                }
                _ => return Err(Error::Input("component outside the silicon model")),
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

/// Element amounts of an amount table from a map of species to mol (convenience for gases that never become a lot).
pub fn add_elements(
    out: &mut BTreeMap<String, f64>,
    formula: &str,
    mol: f64,
    elements: &ElementTable,
) -> Result<(), Error> {
    let f = crate::formula::Formula::parse(formula, elements)
        .map_err(|_| Error::Input("formula outside the element table"))?;
    for (e, k) in f.composition() {
        *out.entry(e.to_string()).or_insert(0.0) += f64::from(*k) * mol;
    }
    Ok(())
}
