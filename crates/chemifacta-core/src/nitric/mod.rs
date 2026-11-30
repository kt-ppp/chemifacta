//! HP1e nitric acid (docs/process/HP1e.md), at about 1 atm with ideal gases:
//! - soda nitre distilled with sulfuric acid in a retort ([`retort`]);
//! - ammonia oxidized with air on platinum gauze ([`oxidation`]);
//! - the nitrogen oxides absorbed in water towers, and what is left in a
//!   soda tower ([`absorption`]);
//! - the nitrogen oxides that could take the place of a lead chamber's nitre
//!   pot ([`oxidation::nitre_equivalent`]);
//! - HP1e-2: the nitric acid works' flows per kg of acid ([`plant`]).
//!
//! Nitric acid here is an industrial material (dyes, nitrates, metallurgy);
//! no nitration of any kind is modelled.
//!
//! Thermochemistry: NASA Glenn fits for the gases and the sodium salts and
//! sulfuric acid; NBS Circular 500 for sodium hydrogen sulfate, the heats of
//! solution of both acids and the soda tower's aqueous salts; ICT vol. III
//! for the density and partial pressures of aqueous nitric acid. No research
//! flag changes whether anything reacts. Amounts are moles, SI units
//! otherwise. Every step conserves elements (all lots are neutral compounds;
//! ions are not tracked) and reports its heat. Outside a model's range the
//! step is refused with a code.

pub mod absorption;
pub mod density;
pub mod lots;
pub mod oxidation;
pub mod params;
pub mod plant;
pub mod retort;
pub mod thermo;
pub mod vle;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{element::ElementTable, formula::Formula, high_pressure::HpError};

pub const ATM_PA: f64 = crate::high_pressure::ATM_PA;
pub const STANDARD_PA: f64 = crate::high_pressure::STANDARD_PA;
pub const GAS_CONSTANT: f64 = crate::high_pressure::GAS_CONSTANT;
pub const REFERENCE_K: f64 = 298.15;

/// The gases and vapours of the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Species {
    Nitrogen,
    Oxygen,
    Argon,
    CarbonDioxide,
    Water,
    Ammonia,
    NitricOxide,
    NitrogenDioxide,
    DinitrogenTetroxide,
    NitricAcid,
}

impl Species {
    pub const ALL: [Species; 10] = [
        Species::Nitrogen,
        Species::Oxygen,
        Species::Argon,
        Species::CarbonDioxide,
        Species::Water,
        Species::Ammonia,
        Species::NitricOxide,
        Species::NitrogenDioxide,
        Species::DinitrogenTetroxide,
        Species::NitricAcid,
    ];

    pub fn formula(self) -> &'static str {
        match self {
            Species::Nitrogen => "N2",
            Species::Oxygen => "O2",
            Species::Argon => "Ar",
            Species::CarbonDioxide => "CO2",
            Species::Water => "H2O",
            Species::Ammonia => "NH3",
            Species::NitricOxide => "NO",
            Species::NitrogenDioxide => "NO2",
            Species::DinitrogenTetroxide => "N2O4",
            Species::NitricAcid => "HNO3",
        }
    }

    /// Ledger record of the gas.
    pub fn record(self) -> &'static str {
        match self {
            Species::Nitrogen => "species.legacy_054",
            Species::Oxygen => "species.legacy_053",
            Species::Argon => "element.ar",
            Species::CarbonDioxide => "species.legacy_015",
            Species::Water => "species.legacy_002",
            Species::Ammonia => "species.legacy_032",
            Species::NitricOxide => "species.legacy_065",
            Species::NitrogenDioxide => "species.legacy_066",
            Species::DinitrogenTetroxide => "substance.dinitrogen_tetroxide",
            Species::NitricAcid => "species.legacy_067",
        }
    }

    /// Slug of the NASA fit (data/ledger/hp1b.toml).
    pub(crate) fn nasa(self) -> &'static str {
        match self {
            Species::Nitrogen => "nitrogen",
            Species::Oxygen => "oxygen",
            Species::Argon => "argon",
            Species::CarbonDioxide => "carbon_dioxide",
            Species::Water => "water_vapour",
            Species::Ammonia => "ammonia",
            Species::NitricOxide => "nitric_oxide",
            Species::NitrogenDioxide => "nitrogen_dioxide",
            Species::DinitrogenTetroxide => "dinitrogen_tetroxide",
            Species::NitricAcid => "nitric_acid_vapour",
        }
    }
}

/// Gas amounts, mol, in a fixed order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mixture {
    pub nitrogen: f64,
    pub oxygen: f64,
    pub argon: f64,
    pub carbon_dioxide: f64,
    pub water: f64,
    pub ammonia: f64,
    pub nitric_oxide: f64,
    pub nitrogen_dioxide: f64,
    pub dinitrogen_tetroxide: f64,
    pub nitric_acid: f64,
}

impl Mixture {
    pub fn get(&self, s: Species) -> f64 {
        match s {
            Species::Nitrogen => self.nitrogen,
            Species::Oxygen => self.oxygen,
            Species::Argon => self.argon,
            Species::CarbonDioxide => self.carbon_dioxide,
            Species::Water => self.water,
            Species::Ammonia => self.ammonia,
            Species::NitricOxide => self.nitric_oxide,
            Species::NitrogenDioxide => self.nitrogen_dioxide,
            Species::DinitrogenTetroxide => self.dinitrogen_tetroxide,
            Species::NitricAcid => self.nitric_acid,
        }
    }

    pub fn get_mut(&mut self, s: Species) -> &mut f64 {
        match s {
            Species::Nitrogen => &mut self.nitrogen,
            Species::Oxygen => &mut self.oxygen,
            Species::Argon => &mut self.argon,
            Species::CarbonDioxide => &mut self.carbon_dioxide,
            Species::Water => &mut self.water,
            Species::Ammonia => &mut self.ammonia,
            Species::NitricOxide => &mut self.nitric_oxide,
            Species::NitrogenDioxide => &mut self.nitrogen_dioxide,
            Species::DinitrogenTetroxide => &mut self.dinitrogen_tetroxide,
            Species::NitricAcid => &mut self.nitric_acid,
        }
    }

    pub fn of(list: &[(Species, f64)]) -> Self {
        let mut out = Self::default();
        for (s, n) in list {
            *out.get_mut(*s) += n;
        }
        out
    }

    pub fn iter(&self) -> impl Iterator<Item = (Species, f64)> + '_ {
        Species::ALL.iter().map(|s| (*s, self.get(*s)))
    }

    pub fn total(&self) -> f64 {
        self.iter().map(|(_, n)| n).sum()
    }

    /// Mole fraction (0 for an empty gas).
    pub fn fraction(&self, s: Species) -> f64 {
        let t = self.total();
        if t > 0.0 { self.get(s) / t } else { 0.0 }
    }

    pub fn scaled(&self, k: f64) -> Self {
        let mut out = *self;
        for s in Species::ALL {
            *out.get_mut(s) *= k;
        }
        out
    }

    pub fn plus(&self, other: &Self) -> Self {
        let mut out = *self;
        for s in Species::ALL {
            *out.get_mut(s) += other.get(s);
        }
        out
    }

    /// Nitrogen atoms held as NO, NO2 or N2O4, mol.
    pub fn nitrogen_oxide_n(&self) -> f64 {
        self.nitric_oxide + self.nitrogen_dioxide + 2.0 * self.dinitrogen_tetroxide
    }

    /// Amounts finite and nonnegative.
    pub fn validate(&self) -> Result<(), NitricError> {
        if self.iter().all(|(_, n)| n.is_finite() && n >= 0.0) {
            Ok(())
        } else {
            Err(refused(Refusal::Input))
        }
    }

    pub fn element_mol(
        &self,
        elements: &ElementTable,
    ) -> Result<BTreeMap<String, f64>, NitricError> {
        let list: Vec<(&str, f64)> = self.iter().map(|(s, n)| (s.formula(), n)).collect();
        element_totals(&list, elements)
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, NitricError> {
        let list: Vec<(&str, f64)> = self.iter().map(|(s, n)| (s.formula(), n)).collect();
        mass_of(&list, elements)
    }
}

/// Gas held at about 1 atm and a temperature (a holder or a gas jar).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GasLot {
    pub amounts: Mixture,
    pub temperature_k: f64,
}

/// Dried soda nitre, mol; the sodium sulfate stands for the other salts and
/// takes no part.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SodaNitre {
    pub sodium_nitrate: f64,
    pub water: f64,
    pub sodium_sulfate: f64,
}

/// Sulfuric acid of any strength, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SulfuricAcid {
    pub sulfuric_acid: f64,
    pub water: f64,
}

/// Aqueous nitric acid, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitricAcidSolution {
    pub nitric_acid: f64,
    pub water: f64,
}

/// The retort's residue, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitreCake {
    pub sodium_hydrogen_sulfate: f64,
    pub sodium_sulfate: f64,
    pub sulfuric_acid: f64,
    pub sodium_nitrate: f64,
}

/// A soda tower's liquor, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SodaLiquor {
    pub sodium_carbonate: f64,
    pub sodium_nitrite: f64,
    pub sodium_nitrate: f64,
    pub water: f64,
}

macro_rules! compound {
    ($name:ident, [$(($field:ident, $formula:literal)),+]) => {
        impl $name {
            pub fn parts(&self) -> Vec<(&'static str, f64)> {
                vec![$(($formula, self.$field)),+]
            }

            pub fn validate(&self) -> Result<(), NitricError> {
                if self.parts().iter().all(|(_, n)| n.is_finite() && *n >= 0.0) {
                    Ok(())
                } else {
                    Err(refused(Refusal::Input))
                }
            }

            pub fn element_mol(
                &self,
                elements: &ElementTable,
            ) -> Result<BTreeMap<String, f64>, NitricError> {
                element_totals(&self.parts(), elements)
            }

            pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, NitricError> {
                mass_of(&self.parts(), elements)
            }

            pub fn total_mol(&self) -> f64 {
                self.parts().iter().map(|(_, n)| n).sum()
            }

            pub fn scaled(&self, k: f64) -> Self {
                Self { $($field: self.$field * k),+ }
            }

            pub fn plus(&self, other: &Self) -> Self {
                Self { $($field: self.$field + other.$field),+ }
            }
        }
    };
}

compound!(
    SodaNitre,
    [
        (sodium_nitrate, "NaNO3"),
        (water, "H2O"),
        (sodium_sulfate, "Na2SO4")
    ]
);
compound!(SulfuricAcid, [(sulfuric_acid, "H2SO4"), (water, "H2O")]);
compound!(NitricAcidSolution, [(nitric_acid, "HNO3"), (water, "H2O")]);
compound!(
    NitreCake,
    [
        (sodium_hydrogen_sulfate, "NaHSO4"),
        (sodium_sulfate, "Na2SO4"),
        (sulfuric_acid, "H2SO4"),
        (sodium_nitrate, "NaNO3")
    ]
);
compound!(
    SodaLiquor,
    [
        (sodium_carbonate, "Na2CO3"),
        (sodium_nitrite, "NaNO2"),
        (sodium_nitrate, "NaNO3"),
        (water, "H2O")
    ]
);

impl NitricAcidSolution {
    /// Mass fraction of HNO3 (0 for no liquid).
    pub fn mass_fraction(&self, elements: &ElementTable) -> Result<f64, NitricError> {
        let acid = self.nitric_acid * molar_mass_kg("HNO3", elements)?;
        let total = self.mass_kg(elements)?;
        Ok(if total > 0.0 { acid / total } else { 0.0 })
    }
}

impl SulfuricAcid {
    pub fn mass_fraction(&self, elements: &ElementTable) -> Result<f64, NitricError> {
        let acid = self.sulfuric_acid * molar_mass_kg("H2SO4", elements)?;
        let total = self.mass_kg(elements)?;
        Ok(if total > 0.0 { acid / total } else { 0.0 })
    }
}

impl NitreCake {
    /// "Free sulfuric acid" as the works analyses report it: the acid an
    /// alkali titration finds (both H of H2SO4, the one of NaHSO4), counted
    /// as H2SO4, as a mass fraction of the cake.
    pub fn free_acid_fraction(&self, elements: &ElementTable) -> Result<f64, NitricError> {
        let total = self.mass_kg(elements)?;
        if total <= 0.0 {
            return Ok(0.0);
        }
        let as_acid = self.sulfuric_acid + 0.5 * self.sodium_hydrogen_sulfate;
        Ok(as_acid * molar_mass_kg("H2SO4", elements)? / total)
    }
}

pub(crate) fn element_totals(
    list: &[(&str, f64)],
    elements: &ElementTable,
) -> Result<BTreeMap<String, f64>, NitricError> {
    let mut out = BTreeMap::new();
    for (formula, n) in list {
        if *n == 0.0 {
            continue;
        }
        let f = Formula::parse(formula, elements).map_err(data_error)?;
        for (e, a) in f.composition() {
            *out.entry(e.clone()).or_insert(0.0) += f64::from(*a) * n;
        }
    }
    Ok(out)
}

pub(crate) fn mass_of(list: &[(&str, f64)], elements: &ElementTable) -> Result<f64, NitricError> {
    let mut kg = 0.0;
    for (formula, n) in list {
        if *n != 0.0 {
            kg += molar_mass_kg(formula, elements)? * n;
        }
    }
    Ok(kg)
}

pub fn molar_mass_kg(formula: &str, elements: &ElementTable) -> Result<f64, NitricError> {
    Ok(crate::high_pressure::molar_mass_kg(formula, elements)?)
}

/// Why a step is refused; [`Refusal::code`] is what screens word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    Input,
    TemperatureRange,
    CompositionRange,
    ExplosiveMixture,
    OxygenShort,
    TowersRange,
    AcidTooStrong,
    NoNitrogenOxides,
    SodaShort,
    NotConverged,
}

impl Refusal {
    pub const ALL: [Refusal; 10] = [
        Refusal::Input,
        Refusal::TemperatureRange,
        Refusal::CompositionRange,
        Refusal::ExplosiveMixture,
        Refusal::OxygenShort,
        Refusal::TowersRange,
        Refusal::AcidTooStrong,
        Refusal::NoNitrogenOxides,
        Refusal::SodaShort,
        Refusal::NotConverged,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Refusal::Input => "input",
            Refusal::TemperatureRange => "temperature_range",
            Refusal::CompositionRange => "composition_range",
            Refusal::ExplosiveMixture => "explosive_mixture",
            Refusal::OxygenShort => "oxygen_short",
            Refusal::TowersRange => "towers_range",
            Refusal::AcidTooStrong => "acid_too_strong",
            Refusal::NoNitrogenOxides => "no_nitrogen_oxides",
            Refusal::SodaShort => "soda_short",
            Refusal::NotConverged => "unsolved",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Refusal::ALL.into_iter().find(|r| r.code() == code)
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum NitricError {
    #[error("nitric acid step refused: {}", .0.code())]
    Refused(Refusal),
    #[error("nitric acid source data: {0}")]
    Data(String),
    #[error("nitric acid balance did not close: {0}")]
    Balance(String),
}

impl From<HpError> for NitricError {
    fn from(e: HpError) -> Self {
        match e {
            HpError::Refused(crate::high_pressure::Refusal::TemperatureRange) => {
                NitricError::Refused(Refusal::TemperatureRange)
            }
            HpError::Refused(_) => NitricError::Refused(Refusal::Input),
            HpError::Data(s) => NitricError::Data(s),
            HpError::Balance(s) => NitricError::Balance(s),
        }
    }
}

pub(crate) fn refused(r: Refusal) -> NitricError {
    NitricError::Refused(r)
}

pub(crate) fn data_error(e: impl std::fmt::Display) -> NitricError {
    NitricError::Data(e.to_string())
}

/// Checks that the elements entering equal those leaving.
pub(crate) fn check_elements(
    before: &[BTreeMap<String, f64>],
    after: &[BTreeMap<String, f64>],
    what: &str,
) -> Result<(), NitricError> {
    let sum = |maps: &[BTreeMap<String, f64>]| {
        let mut out = BTreeMap::new();
        for m in maps {
            crate::high_pressure::add_elements(&mut out, m);
        }
        out
    };
    Ok(crate::high_pressure::check_elements(
        &sum(before),
        &sum(after),
        1e-10,
        what,
    )?)
}

pub(crate) fn in_range(x: f64, min: f64, max: f64) -> bool {
    x.is_finite() && x >= min - 1e-9 && x <= max + 1e-9
}
