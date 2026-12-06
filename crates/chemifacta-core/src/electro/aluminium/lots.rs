//! Lots for the aluminium bench: powders of cryolite, aluminium fluoride, fluorspar and
//! alumina, carbon anodes, and the bath mixed from them.

use std::collections::BTreeMap;

use super::{
    bath::{check_range, composition},
    species::{
        ALF3_POWDER, ALUMINA_POWDER, CARBON_ANODE, CRYOLITE_POWDER, FLUORSPAR_POWDER, Inv,
        SMELTER_BATH, Sp,
    },
};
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

fn powder(sp: Sp, material: &str, mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(sp, mass_kg / sp.kg_per_mol(elements)?);
    Ok(inv.lot(material, "", false))
}

pub fn cryolite_powder(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    powder(Sp::Cryolite, CRYOLITE_POWDER, mass_kg, elements)
}

pub fn aluminium_fluoride_powder(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    powder(Sp::AlF3, ALF3_POWDER, mass_kg, elements)
}

pub fn fluorspar_powder(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    powder(Sp::CaF2, FLUORSPAR_POWDER, mass_kg, elements)
}

pub fn alumina_powder(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    powder(Sp::Alumina, ALUMINA_POWDER, mass_kg, elements)
}

pub fn carbon_anode(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    powder(Sp::Carbon, CARBON_ANODE, mass_kg, elements)
}

/// The bath of a cell: the fluorides and alumina mixed. Nothing else; the mixture must be
/// inside the range of the bath model (cryolite ratio and calcium fluoride).
pub fn prepare_bath(parts: &[Lot], elements: &ElementTable) -> Result<Lot, Error> {
    if parts.is_empty() {
        return Err(Error::Input("a bath is mixed from at least one lot"));
    }
    let mut total = Inv::default();
    for lot in parts {
        lot.validate(elements)?;
        for (sp, mol) in Inv::from_lot(lot)?.0 {
            if matches!(sp, Sp::Carbon | Sp::Al) {
                return Err(Error::Input(
                    "a smelter bath is made from fluorides and alumina",
                ));
            }
            total.add(sp, mol);
        }
    }
    if total.get(Sp::Cryolite) + total.get(Sp::AlF3) <= 0.0 {
        return Err(Error::Input("a bath needs cryolite or aluminium fluoride"));
    }
    check_range(&composition(&total, elements)?)?;
    let out = total.lot(SMELTER_BATH, "", false);
    check_conservation(
        &parts.iter().collect::<Vec<_>>(),
        &[&out],
        &BTreeMap::new(),
        "smelter bath",
        elements,
    )?;
    Ok(out)
}
