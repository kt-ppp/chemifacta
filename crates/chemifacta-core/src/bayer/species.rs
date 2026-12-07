//! The chemicals of the Bayer process and their amounts in a lot.

use std::collections::BTreeMap;

use super::Error;
use crate::{
    electro::{
        CL_MINUS_RECORD, NA_PLUS_RECORD, OH_MINUS_RECORD, WATER_RECORD,
        chlor_alkali::{CHLORATE_RECORD, SALT_RECORD},
    },
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sp {
    Gibbsite,
    Boehmite,
    Kaolinite,
    Hematite,
    Anatase,
    Quartz,
    /// The sodalite-type desilication product.
    Dsp,
    Alumina,
    Water,
    Na,
    Hydroxide,
    Aluminate,
    Chloride,
    Chlorate,
    Salt,
    Vapour,
}

impl Sp {
    pub const ALL: [Self; 16] = [
        Self::Gibbsite,
        Self::Boehmite,
        Self::Kaolinite,
        Self::Hematite,
        Self::Anatase,
        Self::Quartz,
        Self::Dsp,
        Self::Alumina,
        Self::Water,
        Self::Na,
        Self::Hydroxide,
        Self::Aluminate,
        Self::Chloride,
        Self::Chlorate,
        Self::Salt,
        Self::Vapour,
    ];

    pub fn formula(self) -> &'static str {
        match self {
            Self::Gibbsite => "Al(OH)3",
            Self::Boehmite => "AlO(OH)",
            Self::Kaolinite => "Al2Si2O5(OH)4",
            Self::Hematite => "Fe2O3",
            Self::Anatase => "TiO2",
            Self::Quartz => "SiO2",
            Self::Dsp => "Na8Al6Si6O24(OH)2·2H2O",
            Self::Alumina => "Al2O3",
            Self::Water | Self::Vapour => "H2O",
            Self::Na => "Na+",
            Self::Hydroxide => "OH-",
            Self::Aluminate => "Al(OH)4-",
            Self::Chloride => "Cl-",
            Self::Chlorate => "ClO3-",
            Self::Salt => "NaCl",
        }
    }

    /// Whether the species stays with the solids of a slurry.
    pub fn is_solid(self) -> bool {
        matches!(
            self,
            Self::Gibbsite
                | Self::Boehmite
                | Self::Kaolinite
                | Self::Hematite
                | Self::Anatase
                | Self::Quartz
                | Self::Dsp
                | Self::Alumina
        )
    }

    fn chemical(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::Gibbsite => ("substance.gibbsite", "s"),
            Self::Boehmite => ("substance.boehmite", "s"),
            Self::Anatase => ("substance.anatase", "s"),
            Self::Dsp => ("substance.sodalite_dsp", "s"),
            Self::Alumina => ("substance.alumina", "s"),
            Self::Water => (WATER_RECORD, "l"),
            Self::Vapour => (WATER_RECORD, "g"),
            Self::Na => (NA_PLUS_RECORD, "aq"),
            Self::Hydroxide => (OH_MINUS_RECORD, "aq"),
            Self::Aluminate => ("aqueous.aluminate", "aq"),
            Self::Chloride => (CL_MINUS_RECORD, "aq"),
            Self::Chlorate => (CHLORATE_RECORD, "aq"),
            Self::Salt => (SALT_RECORD, "s"),
            Self::Kaolinite | Self::Hematite | Self::Quartz => return None,
        })
    }

    fn phase(self) -> Option<Species> {
        match self {
            Self::Kaolinite => Some(Species::Kaolinite),
            Self::Hematite => Some(Species::Hematite),
            Self::Quartz => Some(Species::Quartz),
            _ => None,
        }
    }

    pub fn kg_per_mol(self, e: &ElementTable) -> Result<f64, Error> {
        Ok(species_molar_mass_formula(self.formula(), e)?)
    }
}

/// Amounts by species, mol.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inv(pub BTreeMap<Sp, f64>);

impl Inv {
    pub fn get(&self, s: Sp) -> f64 {
        self.0.get(&s).copied().unwrap_or(0.0)
    }

    pub fn add(&mut self, s: Sp, mol: f64) {
        if mol != 0.0 {
            *self.0.entry(s).or_default() += mol;
        }
    }

    /// Read a lot of the process; anything the model does not know is refused.
    pub fn from_lot(lot: &Lot) -> Result<Self, Error> {
        let mut inv = Self::default();
        for c in &lot.components {
            let (sp, mol) = match c {
                Component::Phase { species, mol } => {
                    let sp = match species {
                        Species::Kaolinite => Sp::Kaolinite,
                        Species::Hematite => Sp::Hematite,
                        Species::Quartz => Sp::Quartz,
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
                        .find(|s| {
                            s.formula() == formula
                                && s.chemical().is_some_and(|(r, p)| r == record && p == phase)
                        })
                        .ok_or(Error::Material)?;
                    (sp, *mol)
                }
                _ => return Err(Error::Material),
            };
            if !(mol.is_finite() && mol >= 0.0) {
                return Err(Error::Input("amounts must be finite and not negative"));
            }
            inv.add(sp, mol);
        }
        Ok(inv)
    }

    pub fn components(&self) -> Vec<Component> {
        self.0
            .iter()
            .filter(|(_, mol)| **mol > 0.0)
            .map(|(sp, mol)| match (sp.phase(), sp.chemical()) {
                (Some(species), _) => Component::Phase { species, mol: *mol },
                (None, chemical) => {
                    let (record, phase) = chemical.unwrap_or((WATER_RECORD, "l"));
                    Component::Chemical {
                        record: record.into(),
                        formula: sp.formula().into(),
                        phase: phase.into(),
                        mol: *mol,
                    }
                }
            })
            .collect()
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        Lot::new(material, origin, self.components())
    }

    pub fn mass_kg(&self, e: &ElementTable) -> Result<f64, Error> {
        let mut kg = 0.0;
        for (sp, mol) in &self.0 {
            kg += mol * sp.kg_per_mol(e)?;
        }
        Ok(kg)
    }

    pub fn solids(&self) -> Self {
        Self(
            self.0
                .iter()
                .filter(|(s, _)| s.is_solid())
                .map(|(s, m)| (*s, *m))
                .collect(),
        )
    }

    /// The kilograms of liquid water.
    pub fn water_kg(&self, e: &ElementTable) -> Result<f64, Error> {
        Ok(self.get(Sp::Water) * Sp::Water.kg_per_mol(e)?)
    }

    /// The caustic of a liquor: hydroxide free and bound in aluminate, mol.
    pub fn caustic_mol(&self) -> f64 {
        self.get(Sp::Hydroxide) + self.get(Sp::Aluminate)
    }

    /// Al/Na of the caustic (0 when there is none).
    pub fn ratio(&self) -> f64 {
        let c = self.caustic_mol();
        if c > 0.0 {
            self.get(Sp::Aluminate) / c
        } else {
            0.0
        }
    }

    /// A liquor as given: its salt dissolved, no solid left.
    pub fn liquor(lot: &Lot) -> Result<Self, Error> {
        let mut inv = Self::from_lot(lot)?;
        let salt = inv.0.remove(&Sp::Salt).unwrap_or(0.0);
        inv.add(Sp::Na, salt);
        inv.add(Sp::Chloride, salt);
        if inv.0.keys().any(|s| s.is_solid() || *s == Sp::Vapour) {
            return Err(Error::Input("a liquor holds no solids"));
        }
        Ok(inv)
    }
}
