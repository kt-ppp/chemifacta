//! Lots of the nickel bench's supplies: the ore, the fluxes and charcoal of the furnaces, the acid
//! and lyes, and the materials of the cell.

use super::species::{HYDROXIDE_CAKE, Inv, NEGATIVE, POTASH_LYE, SODA_LYE, Sp};
use crate::{
    electro::{Error, MATERIAL_DILUTE_H2SO4, fm},
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot},
        nickel,
        thermo::Species,
    },
};

fn positive(x: f64) -> Result<(), Error> {
    if x.is_finite() && x > 0.0 {
        Ok(())
    } else {
        Err(Error::Input("an amount must be positive"))
    }
}

fn pure(sp: Sp, material: &str, mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(sp, mass_kg / sp.kg_per_mol(elements)?);
    Ok(inv.lot(material, ""))
}

/// A nickel ore of the given mass fractions of millerite and pyrite; the rest is quartz.
pub fn nickel_ore(
    mass_kg: f64,
    millerite: f64,
    pyrite: f64,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let quartz = 1.0 - millerite - pyrite;
    if !(millerite > 0.0 && pyrite >= 0.0 && quartz >= 0.0) {
        return Err(Error::Input("ore fractions must add to at most one"));
    }
    let components = [
        (nickel::MILLERITE, millerite),
        (nickel::PYRITE, pyrite),
        (("substance.quartz", "SiO2"), quartz),
    ]
    .into_iter()
    .filter(|(_, share)| *share > 0.0)
    .map(|((record, formula), share)| {
        Ok(Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: "s".into(),
            mol: share * mass_kg / fm(formula, elements)?,
        })
    })
    .collect::<Result<Vec<_>, Error>>()?;
    Ok(Lot::new(nickel::ORE_RECORD, "", components))
}

fn phase(
    species: Species,
    formula: &str,
    material: &str,
    mass_kg: f64,
    e: &ElementTable,
) -> Result<Lot, Error> {
    positive(mass_kg)?;
    Ok(Lot::new(
        material,
        "",
        vec![Component::Phase {
            species,
            mol: mass_kg / fm(formula, e)?,
        }],
    ))
}

pub fn silica(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    pure(Sp::Quartz, "material.furnace_quartz", mass_kg, elements)
}

pub fn iron_flux(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    phase(
        Species::Hematite,
        "Fe2O3",
        "material.hematite_ore",
        mass_kg,
        elements,
    )
}

pub fn limestone(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    phase(
        Species::Calcite,
        "CaCO3",
        "material.limestone_ore",
        mass_kg,
        elements,
    )
}

pub fn charcoal(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    phase(
        Species::Carbon,
        "C",
        "material.furnace_charcoal",
        mass_kg,
        elements,
    )
}

/// Flake nickel bought for the conductor.
pub fn nickel_flake(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    pure(Sp::Nickel, nickel::METAL_RECORD, mass_kg, elements)
}

pub fn iron_powder(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    pure(Sp::Iron, NEGATIVE, mass_kg, elements)
}

pub fn nickel_hydroxide(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    pure(Sp::NickelHydroxide, HYDROXIDE_CAKE, mass_kg, elements)
}

/// A solution of `water_kg` of water and `solute_kg` of the solute, as its ions.
fn solution(
    water_kg: f64,
    solute_kg: f64,
    solute: &str,
    ions: [(Sp, f64); 2],
    material: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(water_kg)?;
    positive(solute_kg)?;
    let mol = solute_kg / fm(solute, elements)?;
    let mut inv = Inv::default();
    inv.add(Sp::Water, water_kg / Sp::Water.kg_per_mol(elements)?);
    for (sp, n) in ions {
        inv.add(sp, n * mol);
    }
    Ok(inv.lot(material, ""))
}

/// Dilute sulfuric acid, its two protons taken as ions [simplification].
pub fn dilute_acid(water_kg: f64, acid_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    solution(
        water_kg,
        acid_kg,
        "H2SO4",
        [(Sp::Hydrogen, 2.0), (Sp::Sulfate, 1.0)],
        MATERIAL_DILUTE_H2SO4,
        elements,
    )
}

pub fn soda_lye(water_kg: f64, soda_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    solution(
        water_kg,
        soda_kg,
        "NaOH",
        [(Sp::Sodium, 1.0), (Sp::Hydroxide, 1.0)],
        SODA_LYE,
        elements,
    )
}

pub fn potash_lye(water_kg: f64, potash_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    solution(
        water_kg,
        potash_kg,
        "KOH",
        [(Sp::Potassium, 1.0), (Sp::Hydroxide, 1.0)],
        POTASH_LYE,
        elements,
    )
}
