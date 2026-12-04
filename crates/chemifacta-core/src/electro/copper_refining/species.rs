//! The species of the copper refining cell and an amount table (mol) over them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    electro::{
        CHALCANTHITE_RECORD, CL_MINUS_RECORD, COPPER_RECORD, CU_2PLUS_RECORD, Error, H_PLUS_RECORD,
        H2_GAS_RECORD, O2_GAS_RECORD, SO4_2MINUS_RECORD, SULFURIC_RECORD, WATER_RECORD, fm,
    },
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

/// Species of the anode, cathode, slime, bath and the gases of a refining cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sp {
    // Solids.
    Cu,
    Cu2O,
    Ag,
    Au,
    Ni,
    Fe,
    Pb,
    As,
    As2O3,
    Sb,
    Sb2O3,
    PbSO4,
    /// Crystalline copper sulphate pentahydrate (a stock being dissolved, or the
    /// bluestone crystallised from the bath's bleed).
    Chalcanthite,
    /// ELEC3d: crystalline nickel sulphate heptahydrate (nickel vitriol) from the bleed.
    Morenosite,
    // Aqueous.
    Water,
    HPlus,
    So4,
    Cu2Plus,
    Cl,
    Ni2Plus,
    Fe2Plus,
    H3AsO3,
    /// Liquid sulphuric acid (only in a stock being diluted).
    SulfuricAcid,
    // Gases.
    H2,
    O2,
}

pub const NI_2PLUS_RECORD: &str = "aqueous.ni_2plus";
pub const FE_2PLUS_RECORD: &str = "aqueous.fe_2plus";
pub const ARSENIOUS_ACID_RECORD: &str = "aqueous.arsenious_acid";
pub const ARSENIC_TRIOXIDE_RECORD: &str = "substance.arsenic_trioxide";
pub const ANTIMONY_TRIOXIDE_RECORD: &str = "substance.antimony_trioxide";
pub const CUPRITE_RECORD: &str = "substance.cuprite";
pub const SILVER_RECORD: &str = "element.ag";
pub const GOLD_RECORD: &str = "element.au";
pub const NICKEL_RECORD: &str = "element.ni";
pub const IRON_SOLID_RECORD: &str = "substance.iron";
pub const LEAD_RECORD: &str = "substance.lead";
pub const ARSENIC_RECORD: &str = "element.as";
pub const ANTIMONY_RECORD: &str = "element.sb";
pub const ANGLESITE_RECORD: &str = "substance.anglesite";
pub const MORENOSITE_RECORD: &str = "substance.morenosite";

// Materials of the lots (`data/ledger/elec3b.toml`).
pub const CRUDE_ANODE: &str = "material.crude_copper_anode";
pub const BATH: &str = "material.copper_refining_bath";
pub const SLIME: &str = "material.anode_slime";
pub const STARTER_SHEET: &str = "material.copper_starter_sheet";
pub const OIL_OF_VITRIOL: &str = "material.oil_of_vitriol_66be";
pub const HYDROCHLORIC_ACID: &str = "material.dilute_hydrochloric_acid_1m";
pub const CATHODE_DEPOSIT: &str = "material.copper_starter_sheet";

impl Sp {
    pub const ALL: [Sp; 25] = [
        Sp::Cu,
        Sp::Cu2O,
        Sp::Ag,
        Sp::Au,
        Sp::Ni,
        Sp::Fe,
        Sp::Pb,
        Sp::As,
        Sp::As2O3,
        Sp::Sb,
        Sp::Sb2O3,
        Sp::PbSO4,
        Sp::Chalcanthite,
        Sp::Morenosite,
        Sp::Water,
        Sp::HPlus,
        Sp::So4,
        Sp::Cu2Plus,
        Sp::Cl,
        Sp::Ni2Plus,
        Sp::Fe2Plus,
        Sp::H3AsO3,
        Sp::SulfuricAcid,
        Sp::H2,
        Sp::O2,
    ];

    /// Ledger record, formula and phase code.
    pub fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Sp::Cu => (COPPER_RECORD, "Cu", "s"),
            Sp::Cu2O => (CUPRITE_RECORD, "Cu2O", "s"),
            Sp::Ag => (SILVER_RECORD, "Ag", "s"),
            Sp::Au => (GOLD_RECORD, "Au", "s"),
            Sp::Ni => (NICKEL_RECORD, "Ni", "s"),
            Sp::Fe => (IRON_SOLID_RECORD, "Fe", "s"),
            Sp::Pb => (LEAD_RECORD, "Pb", "s"),
            Sp::As => (ARSENIC_RECORD, "As", "s"),
            Sp::As2O3 => (ARSENIC_TRIOXIDE_RECORD, "As2O3", "s"),
            Sp::Sb => (ANTIMONY_RECORD, "Sb", "s"),
            Sp::Sb2O3 => (ANTIMONY_TRIOXIDE_RECORD, "Sb2O3", "s"),
            Sp::PbSO4 => (ANGLESITE_RECORD, "PbSO4", "s"),
            Sp::Chalcanthite => (CHALCANTHITE_RECORD, "CuSO4·5H2O", "s"),
            Sp::Morenosite => (MORENOSITE_RECORD, "NiSO4·7H2O", "s"),
            Sp::Water => (WATER_RECORD, "H2O", "l"),
            Sp::HPlus => (H_PLUS_RECORD, "H+", "aq"),
            Sp::So4 => (SO4_2MINUS_RECORD, "SO4^2-", "aq"),
            Sp::Cu2Plus => (CU_2PLUS_RECORD, "Cu^2+", "aq"),
            Sp::Cl => (CL_MINUS_RECORD, "Cl-", "aq"),
            Sp::Ni2Plus => (NI_2PLUS_RECORD, "Ni^2+", "aq"),
            Sp::Fe2Plus => (FE_2PLUS_RECORD, "Fe^2+", "aq"),
            Sp::H3AsO3 => (ARSENIOUS_ACID_RECORD, "H3AsO3", "aq"),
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

    pub fn set(&mut self, s: Sp, mol: f64) {
        self.0.insert(s, mol);
    }

    /// Remove `mol` of `s`; the amount may not go below zero by more than
    /// rounding.
    pub fn take(&mut self, s: Sp, mol: f64) -> Result<(), Error> {
        let have = self.get(s);
        if mol > have * (1.0 + 1e-12) + 1e-18 {
            return Err(Error::Range("a species ran out inside the refining cell"));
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
                        .ok_or(Error::Input("component outside the copper refining model"))?;
                    inv.add(sp, *mol);
                }
                _ => {
                    return Err(Error::Input("component outside the copper refining model"));
                }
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
