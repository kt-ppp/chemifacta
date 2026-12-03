//! Assay of a sample of metal, slag or charge by the elements in it. The
//! truth is the sample's own composition; the bench adds the instrument's
//! resolution and spread.

use serde::{Deserialize, Serialize};

use crate::{
    electro::Error,
    element::ElementTable,
    metallurgy::lot::{Lot, species_molar_mass_formula},
};

/// Mass fractions of elements in a sample.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SampleAssay {
    pub copper: f64,
    pub iron: f64,
    pub nickel: f64,
    pub lead: f64,
    pub arsenic: f64,
    pub antimony: f64,
    pub silver: f64,
    pub gold: f64,
    pub silicon: f64,
    pub oxygen: f64,
}

pub fn sample_assay(lot: &Lot, e: &ElementTable) -> Result<SampleAssay, Error> {
    let total = lot.mass_kg(e)?;
    if total <= 0.0 {
        return Err(Error::Input("the sample has no mass"));
    }
    let mol = lot.element_mol(e)?;
    let frac = |sym: &str| -> Result<f64, Error> {
        Ok(mol.get(sym).copied().unwrap_or(0.0) * species_molar_mass_formula(sym, e)? / total)
    };
    Ok(SampleAssay {
        copper: frac("Cu")?,
        iron: frac("Fe")?,
        nickel: frac("Ni")?,
        lead: frac("Pb")?,
        arsenic: frac("As")?,
        antimony: frac("Sb")?,
        silver: frac("Ag")?,
        gold: frac("Au")?,
        silicon: frac("Si")?,
        oxygen: frac("O")?,
    })
}
