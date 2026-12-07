//! Lots of the dry-cell bench: the salts, water, the liquid made from them, the zinc can, the ores
//! and the carbon.

use std::collections::BTreeMap;

use super::species::{CARBON, Inv, LIQUOR, MANGANESE_ORE, Sp, ZINC_CAN};
use crate::{
    electro::{Error, check_conservation},
    element::ElementTable,
    metallurgy::lot::Lot,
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

pub fn water(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    pure(Sp::Water, "material.water", mass_kg, elements)
}

pub fn sal_ammoniac(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    pure(Sp::SalAmmoniac, Sp::SalAmmoniac.spec().0, mass_kg, elements)
}

pub fn zinc_chloride(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    pure(
        Sp::ZincChloride,
        Sp::ZincChloride.spec().0,
        mass_kg,
        elements,
    )
}

pub fn zinc_can(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    pure(Sp::Zn, ZINC_CAN, mass_kg, elements)
}

pub fn carbon(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    pure(Sp::Carbon, CARBON, mass_kg, elements)
}

/// A manganese ore of the given mass fractions; the rest is quartz.
pub fn manganese_ore(
    mass_kg: f64,
    manganese_dioxide: f64,
    ferric_oxide: f64,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let quartz = 1.0 - manganese_dioxide - ferric_oxide;
    if !(manganese_dioxide > 0.0 && ferric_oxide >= 0.0 && quartz >= 0.0) {
        return Err(Error::Input("ore fractions must add to at most one"));
    }
    let mut inv = Inv::default();
    for (sp, share) in [
        (Sp::MnO2, manganese_dioxide),
        (Sp::Hematite, ferric_oxide),
        (Sp::Quartz, quartz),
    ] {
        inv.add(sp, share * mass_kg / sp.kg_per_mol(elements)?);
    }
    Ok(inv.lot(MANGANESE_ORE, ""))
}

/// The liquid of a cell: water, sal ammoniac, zinc chloride and liquid already made.
pub fn prepare_liquor(parts: &[Lot], elements: &ElementTable) -> Result<Lot, Error> {
    if parts.is_empty() {
        return Err(Error::Input("a liquid is made from at least one lot"));
    }
    let mut total = Inv::default();
    for lot in parts {
        lot.validate(elements)?;
        for (sp, mol) in Inv::from_lot(lot)?.0 {
            match sp {
                Sp::Water | Sp::Ammonium | Sp::Chloride | Sp::ZincIon => total.add(sp, mol),
                Sp::SalAmmoniac => {
                    total.add(Sp::Ammonium, mol);
                    total.add(Sp::Chloride, mol);
                }
                Sp::ZincChloride => {
                    total.add(Sp::ZincIon, mol);
                    total.add(Sp::Chloride, 2.0 * mol);
                }
                _ => {
                    return Err(Error::Input(
                        "a dry-cell liquid is made from water, sal ammoniac and zinc chloride",
                    ));
                }
            }
        }
    }
    if total.get(Sp::Water) <= 0.0 || total.get(Sp::Chloride) <= 0.0 {
        return Err(Error::Input("a dry-cell liquid needs salt and water"));
    }
    let out = total.lot(LIQUOR, "");
    check_conservation(
        &parts.iter().collect::<Vec<_>>(),
        &[&out],
        &BTreeMap::new(),
        "dry-cell liquid",
        elements,
    )?;
    Ok(out)
}
