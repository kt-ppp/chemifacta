//! Lots for the lead-acid bench: water, oil of vitriol, the acid made from them, lead sheet,
//! litharge and the plates made from them.

use std::collections::BTreeMap;

use super::{
    params::params,
    species::{ACID, Inv, LEAD_SHEET, LITHARGE, OIL_OF_VITRIOL, PASTED_PLATE, Sp},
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

pub fn water(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(Sp::Water, mass_kg / Sp::Water.kg_per_mol(elements)?);
    Ok(inv.lot("material.water", ""))
}

/// Concentrated acid: the share of H2SO4 is the bench setting.
pub fn oil_of_vitriol(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let share = params()?.bench.oil_of_vitriol_h2so4_mass_fraction;
    let mut inv = Inv::default();
    inv.add(
        Sp::SulfuricAcid,
        share * mass_kg / Sp::SulfuricAcid.kg_per_mol(elements)?,
    );
    inv.add(
        Sp::Water,
        (1.0 - share) * mass_kg / Sp::Water.kg_per_mol(elements)?,
    );
    Ok(inv.lot(OIL_OF_VITRIOL, ""))
}

/// A rolled sheet of lead.
pub fn lead_sheet(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(Sp::Pb, mass_kg / Sp::Pb.kg_per_mol(elements)?);
    Ok(inv.lot(LEAD_SHEET, ""))
}

/// Litharge (lead monoxide) powder.
pub fn litharge(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(Sp::PbO, mass_kg / Sp::PbO.kg_per_mol(elements)?);
    Ok(inv.lot(LITHARGE, ""))
}

/// The acid of a cell: water, oil of vitriol and acid already made. Nothing else.
pub fn prepare_acid(parts: &[Lot], elements: &ElementTable) -> Result<Lot, Error> {
    if parts.is_empty() {
        return Err(Error::Input("an acid is made from at least one lot"));
    }
    let mut total = Inv::default();
    for lot in parts {
        lot.validate(elements)?;
        for (sp, mol) in Inv::from_lot(lot)?.0 {
            match sp {
                Sp::Water | Sp::HPlus | Sp::So4 => total.add(sp, mol),
                Sp::SulfuricAcid => {
                    total.add(Sp::HPlus, 2.0 * mol);
                    total.add(Sp::So4, mol);
                }
                _ => {
                    return Err(Error::Input(
                        "an accumulator acid is made from water and sulphuric acid",
                    ));
                }
            }
        }
    }
    if total.get(Sp::Water) <= 0.0 || total.get(Sp::So4) <= 0.0 {
        return Err(Error::Input("an accumulator acid needs acid and water"));
    }
    let out = total.lot(ACID, "");
    check_conservation(
        &parts.iter().collect::<Vec<_>>(),
        &[&out],
        &BTreeMap::new(),
        "accumulator acid",
        elements,
    )?;
    Ok(out)
}

/// A plate for a Faure cell: a lead grid with a paste of litharge. The paste turns to lead
/// sulphate when the plate meets the acid (done when the cell is assembled).
pub fn pasted_plate(grid_kg: f64, litharge_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(grid_kg)?;
    positive(litharge_kg)?;
    let mut inv = Inv::default();
    inv.add(Sp::Pb, grid_kg / Sp::Pb.kg_per_mol(elements)?);
    inv.add(Sp::PbO, litharge_kg / Sp::PbO.kg_per_mol(elements)?);
    Ok(inv.lot(PASTED_PLATE, ""))
}
