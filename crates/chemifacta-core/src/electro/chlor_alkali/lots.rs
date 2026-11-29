//! Bench stocks of the diaphragm cell and the chamber, and brine made from
//! solid salt and water.

use std::collections::BTreeMap;

use super::{
    BRINE, CALCIUM_HYDROXIDE_RECORD, CARBON_ELECTRODE, GRAPHITE_RECORD, IRON_ELECTRODE,
    IRON_RECORD, MAGNETITE_ELECTRODE, MAGNETITE_RECORD, SALT_RECORD, SLAKED_LIME, WATER_RECORD,
    liquor::{Liquor, Sludge, settle_salt},
    params::{molar_mass, params},
};
use crate::{
    electro::{Error, check_conservation},
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

fn positive(mass_kg: f64) -> Result<(), Error> {
    if mass_kg.is_finite() && mass_kg > 0.0 {
        Ok(())
    } else {
        Err(Error::Input("mass must be positive"))
    }
}

fn chemical(record: &str, formula: &str, phase: &str, mol: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    }
}

fn solid(material: &str, record: &str, formula: &str, mass_kg: f64) -> Result<Lot, Error> {
    positive(mass_kg)?;
    Ok(Lot::new(
        material,
        "",
        vec![chemical(
            record,
            formula,
            "s",
            mass_kg / molar_mass(formula)?,
        )],
    ))
}

pub fn salt(mass_kg: f64) -> Result<Lot, Error> {
    solid(SALT_RECORD, SALT_RECORD, "NaCl", mass_kg)
}

pub fn water(mass_kg: f64) -> Result<Lot, Error> {
    positive(mass_kg)?;
    Ok(Lot::new(
        WATER_RECORD,
        "",
        vec![chemical(
            WATER_RECORD,
            "H2O",
            "l",
            mass_kg / molar_mass("H2O")?,
        )],
    ))
}

/// Slaked lime as bought: Ca(OH)2 with 4 % more water than the compound
/// (historical, `slaked_lime_free_water_per_hydroxide_mass`).
pub fn slaked_lime(mass_kg: f64) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let share = params()?.bleach.slaked_lime_free_water_per_hydroxide_mass;
    let hydroxide_kg = mass_kg / (1.0 + share);
    Ok(Lot::new(
        SLAKED_LIME,
        "",
        vec![
            chemical(
                CALCIUM_HYDROXIDE_RECORD,
                "Ca(OH)2",
                "s",
                hydroxide_kg / molar_mass("Ca(OH)2")?,
            ),
            chemical(
                WATER_RECORD,
                "H2O",
                "l",
                (mass_kg - hydroxide_kg) / molar_mass("H2O")?,
            ),
        ],
    ))
}

pub fn magnetite_anode(mass_kg: f64) -> Result<Lot, Error> {
    solid(MAGNETITE_ELECTRODE, MAGNETITE_RECORD, "Fe3O4", mass_kg)
}

pub fn carbon_anode(mass_kg: f64) -> Result<Lot, Error> {
    solid(CARBON_ELECTRODE, GRAPHITE_RECORD, "C", mass_kg)
}

pub fn iron_cathode(mass_kg: f64) -> Result<Lot, Error> {
    solid(IRON_ELECTRODE, IRON_RECORD, "Fe", mass_kg)
}

/// Dissolve salt in water (or more salt in brine) at `temperature_k`; what
/// does not dissolve stays as solid in the brine lot.
pub fn prepare_brine(
    solvent: &Lot,
    salt: &Lot,
    temperature_k: f64,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    let (mut liq, s1) = Liquor::from_lot(solvent, elements)?;
    let (solid, s2) = Liquor::from_lot(salt, elements)?;
    if !s1.is_empty()
        || !s2.is_empty()
        || liq.oh_mol > 0.0
        || liq.h_mol > 0.0
        || liq.chlorate_mol > 0.0
        || liq.water_mol <= 0.0
    {
        return Err(Error::Input("brine is made from water or brine and salt"));
    }
    if solid.water_mol > 0.0 || solid.na_mol > 0.0 || solid.salt_solid_mol <= 0.0 {
        return Err(Error::Input("brine is made with solid salt"));
    }
    liq.salt_solid_mol += solid.salt_solid_mol;
    settle_salt(&mut liq, temperature_k)?;
    let out = liq.lot(BRINE, "", &Sludge::default());
    check_conservation(
        &[solvent, salt],
        &[&out],
        &BTreeMap::new(),
        "brine",
        elements,
    )?;
    Ok(out)
}
