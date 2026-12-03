//! Bench stocks of the fire-refining hearth: cement copper as charged,
//! blister, sand, charcoal and a green wood pole.

use std::collections::BTreeMap;

use super::{CEMENT_STOCK, CHARCOAL, FLUX, POLE_WOOD, params::params};
use crate::{
    copper_wet::species::{IRON_RECORD, QUARTZ_RECORD},
    electro::{
        COPPER_RECORD, Error, WATER_RECORD,
        copper_refining::{AnodeGradeName, lots::crude_anode},
    },
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
    },
};

fn positive(kg: f64) -> Result<(), Error> {
    if kg.is_finite() && kg > 0.0 {
        Ok(())
    } else {
        Err(Error::Input("mass must be positive"))
    }
}

fn chem(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

/// Damp cement copper: copper, iron, quartz gangue and water, by the stock's
/// mass fractions.
pub fn cement_copper(mass_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let b = params()?.bench;
    let mol = |share: f64, formula: &str| -> Result<f64, Error> {
        Ok(share * mass_kg / species_molar_mass_formula(formula, e)?)
    };
    Ok(Lot::new(
        CEMENT_STOCK,
        "",
        vec![
            chem(COPPER_RECORD, "Cu", "s", mol(b.cement_copper_cu, "Cu")?),
            chem(IRON_RECORD, "Fe", "s", mol(b.cement_copper_fe, "Fe")?),
            chem(
                QUARTZ_RECORD,
                "SiO2",
                "s",
                mol(b.cement_copper_quartz, "SiO2")?,
            ),
            chem(WATER_RECORD, "H2O", "l", mol(b.cement_copper_water, "H2O")?),
        ],
    ))
}

/// Blister copper of the ELEC3b anode grade (the stock of a later smelter).
pub fn blister(mass_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    crude_anode(AnodeGradeName::Blister, mass_kg, e)
}

pub fn flux_sand(mass_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    Ok(Lot::new(
        FLUX,
        "",
        vec![chem(
            QUARTZ_RECORD,
            "SiO2",
            "s",
            mass_kg / species_molar_mass_formula("SiO2", e)?,
        )],
    ))
}

pub fn charcoal(mass_kg: f64, e: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    Ok(Lot::new(
        CHARCOAL,
        "",
        vec![Component::Phase {
            species: Species::Carbon,
            mol: mass_kg / species_molar_mass_formula("C", e)?,
        }],
    ))
}

/// A green wood pole as carbon, hydrogen and oxygen by mass.
pub fn wood_pole(mass_kg: f64) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let b = params()?.bench;
    let fractions = BTreeMap::from([
        ("C".to_owned(), b.wood_c),
        ("H".to_owned(), b.wood_h),
        ("O".to_owned(), b.wood_o),
    ]);
    Ok(Lot::new(
        POLE_WOOD,
        "",
        vec![Component::Matrix {
            record: POLE_WOOD.into(),
            mass_kg,
            mass_fractions: fractions,
        }],
    ))
}
