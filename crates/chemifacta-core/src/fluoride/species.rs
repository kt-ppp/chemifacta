//! The chemicals of the fluoride works and their amounts in a lot.

use std::collections::BTreeMap;

use super::Error;
use crate::{
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sp {
    Fluorite,
    Quartz,
    Calcite,
    Anhydrite,
    SulfuricAcid,
    Water,
    Steam,
    HydrogenFluoride,
    HydrofluoricAcid,
    SiliconTetrafluoride,
    CarbonDioxide,
    Alumina,
    SodaAsh,
    Cryolite,
    CryoliteDissolved,
    AluminiumFluoride,
    SodiumFluorideDissolved,
    SodaDissolved,
}

impl Sp {
    pub const ALL: [Self; 18] = [
        Self::Fluorite,
        Self::Quartz,
        Self::Calcite,
        Self::Anhydrite,
        Self::SulfuricAcid,
        Self::Water,
        Self::Steam,
        Self::HydrogenFluoride,
        Self::HydrofluoricAcid,
        Self::SiliconTetrafluoride,
        Self::CarbonDioxide,
        Self::Alumina,
        Self::SodaAsh,
        Self::Cryolite,
        Self::CryoliteDissolved,
        Self::AluminiumFluoride,
        Self::SodiumFluorideDissolved,
        Self::SodaDissolved,
    ];

    /// Ledger record, formula and phase code.
    pub fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Fluorite => ("substance.fluorite", "CaF2", "s"),
            Self::Quartz => ("substance.quartz", "SiO2", "s"),
            Self::Calcite => ("species.legacy_023", "CaCO3", "s"),
            Self::Anhydrite => ("species.legacy_034", "CaSO4", "s"),
            Self::SulfuricAcid => ("species.legacy_047", "H2SO4", "l"),
            Self::Water => ("species.legacy_001", "H2O", "l"),
            Self::Steam => ("species.legacy_001", "H2O", "g"),
            Self::HydrogenFluoride => ("substance.hydrogen_fluoride", "HF", "g"),
            Self::HydrofluoricAcid => ("aqueous.hydrofluoric_acid", "HF", "aq"),
            Self::SiliconTetrafluoride => ("substance.silicon_tetrafluoride", "SiF4", "g"),
            Self::CarbonDioxide => ("species.legacy_015", "CO2", "g"),
            Self::Alumina => ("substance.alumina", "Al2O3", "s"),
            Self::SodaAsh => ("species.legacy_027", "Na2CO3", "s"),
            Self::Cryolite => ("substance.cryolite", "Na3AlF6", "s"),
            Self::CryoliteDissolved => ("substance.cryolite", "Na3AlF6", "aq"),
            Self::AluminiumFluoride => ("substance.aluminium_fluoride", "AlF3", "s"),
            Self::SodiumFluorideDissolved => ("substance.sodium_fluoride", "NaF", "aq"),
            Self::SodaDissolved => ("species.legacy_027", "Na2CO3", "aq"),
        }
    }

    pub fn is_gas(self) -> bool {
        self.spec().2 == "g"
    }

    pub fn kg_per_mol(self, e: &ElementTable) -> Result<f64, Error> {
        Ok(species_molar_mass_formula(self.spec().1, e)?)
    }
}

/// Amounts by species (mol), with the unnamed impurities of the bought stocks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inv {
    pub mol: BTreeMap<Sp, f64>,
    /// Impurities nothing here reacts with, by record, kg.
    pub other: BTreeMap<String, f64>,
}

impl Inv {
    pub fn get(&self, s: Sp) -> f64 {
        self.mol.get(&s).copied().unwrap_or(0.0)
    }

    pub fn add(&mut self, s: Sp, mol: f64) {
        if mol != 0.0 {
            *self.mol.entry(s).or_default() += mol;
        }
    }

    pub fn take(&mut self, s: Sp) -> f64 {
        self.mol.remove(&s).unwrap_or(0.0)
    }

    /// Read a lot of the process; anything the model does not know is refused.
    pub fn from_lot(lot: &Lot) -> Result<Self, Error> {
        let mut inv = Self::default();
        for c in &lot.components {
            let (sp, mol) = match c {
                Component::Phase { species, mol } => {
                    let sp = match species {
                        Species::Quartz => Sp::Quartz,
                        Species::Calcite => Sp::Calcite,
                        Species::Corundum => Sp::Alumina,
                        _ => return Err(Error::Material),
                    };
                    (sp, *mol)
                }
                Component::Chemical {
                    record,
                    formula,
                    phase,
                    mol,
                } => {
                    let sp = Sp::ALL
                        .into_iter()
                        .find(|s| s.spec() == (record.as_str(), formula.as_str(), phase.as_str()))
                        .ok_or(Error::Material)?;
                    (sp, *mol)
                }
                Component::Unresolved { record, mass_kg } => {
                    if !(mass_kg.is_finite() && *mass_kg >= 0.0) {
                        return Err(Error::Input("amounts must be finite and not negative"));
                    }
                    *inv.other.entry(record.clone()).or_default() += mass_kg;
                    continue;
                }
                Component::Matrix { .. } => return Err(Error::Material),
            };
            if !(mol.is_finite() && mol >= 0.0) {
                return Err(Error::Input("amounts must be finite and not negative"));
            }
            inv.add(sp, mol);
        }
        Ok(inv)
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let mut components: Vec<Component> = self
            .mol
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
        components.extend(
            self.other
                .iter()
                .filter(|(_, kg)| **kg > 0.0)
                .map(|(record, kg)| Component::Unresolved {
                    record: record.clone(),
                    mass_kg: *kg,
                }),
        );
        Lot::new(material, origin, components)
    }

    pub fn mass_kg(&self, e: &ElementTable) -> Result<f64, Error> {
        let mut kg: f64 = self.other.values().sum();
        for (sp, mol) in &self.mol {
            kg += mol * sp.kg_per_mol(e)?;
        }
        Ok(kg)
    }

    pub fn kg_of(&self, s: Sp, e: &ElementTable) -> Result<f64, Error> {
        Ok(self.get(s) * s.kg_per_mol(e)?)
    }

    /// Whether only these species (and no impurity) are held.
    pub fn only(&self, allowed: &[Sp]) -> bool {
        self.other.values().all(|kg| *kg <= 0.0)
            && self
                .mol
                .iter()
                .all(|(s, m)| *m <= 0.0 || allowed.contains(s))
    }
}
