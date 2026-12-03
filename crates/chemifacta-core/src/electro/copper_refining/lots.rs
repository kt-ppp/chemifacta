//! Bench stocks of the copper refining cell (anodes of three grades, starter
//! sheets, acids, crystals) and the bath made from them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    params::{AnodeGrade, params},
    species::{BATH, CRUDE_ANODE, HYDROCHLORIC_ACID, Inv, OIL_OF_VITRIOL, STARTER_SHEET, Sp},
};
use crate::{
    electro::{Error, MATERIAL_CHALCANTHITE, check_conservation, fm},
    element::ElementTable,
    metallurgy::lot::Lot,
};

/// The three grades of crude copper on the bench.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnodeGradeName {
    /// Fire-refined blister: nearly pure.
    FireRefined,
    /// Blister rich in silver, oxygen and arsenic.
    Blister,
    /// Nickeliferous copper (the Sault Ste. Marie design anodes).
    Nickeliferous,
}

fn positive(kg: f64) -> Result<(), Error> {
    if kg.is_finite() && kg > 0.0 {
        Ok(())
    } else {
        Err(Error::Input("mass must be positive"))
    }
}

fn grade_params(grade: AnodeGradeName) -> Result<AnodeGrade, Error> {
    let a = &params()?.anodes;
    Ok(match grade {
        AnodeGradeName::FireRefined => a.fire_refined,
        AnodeGradeName::Blister => a.blister,
        AnodeGradeName::Nickeliferous => a.nickeliferous,
    })
}

/// A crude copper plate of `mass_kg`. Copper is the balance of the grade's
/// species fractions.
pub fn crude_anode(
    grade: AnodeGradeName,
    mass_kg: f64,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let g = grade_params(grade)?;
    let parts = [
        (Sp::Cu2O, g.cu2o),
        (Sp::Ag, g.ag),
        (Sp::Au, g.au),
        (Sp::Ni, g.ni),
        (Sp::Fe, g.fe),
        (Sp::Pb, g.pb),
        (Sp::As, g.as_metal),
        (Sp::As2O3, g.as2o3),
        (Sp::Sb, g.sb_metal),
        (Sp::Sb2O3, g.sb2o3),
    ];
    let others: f64 = parts.iter().map(|(_, x)| x).sum();
    if parts.iter().any(|(_, x)| !(x.is_finite() && *x >= 0.0)) || others >= 1.0 {
        return Err(Error::Data("anode grade fractions are not valid".into()));
    }
    let mut inv = Inv::default();
    inv.add(
        Sp::Cu,
        (1.0 - others) * mass_kg / Sp::Cu.kg_per_mol(elements)?,
    );
    for (sp, x) in parts {
        if x > 0.0 {
            inv.add(sp, x * mass_kg / sp.kg_per_mol(elements)?);
        }
    }
    Ok(inv.lot(CRUDE_ANODE, ""))
}

/// A thin sheet of electrolytic copper.
pub fn starter_sheet(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(Sp::Cu, mass_kg / Sp::Cu.kg_per_mol(elements)?);
    Ok(inv.lot(STARTER_SHEET, ""))
}

pub fn water(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(Sp::Water, mass_kg / Sp::Water.kg_per_mol(elements)?);
    Ok(inv.lot(crate::electro::MATERIAL_WATER, ""))
}

pub fn chalcanthite(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(Sp::Chalcanthite, mass_kg / fm("CuSO4·5H2O", elements)?);
    Ok(inv.lot(MATERIAL_CHALCANTHITE, ""))
}

/// Oil of vitriol (66 degrees Baume): 93.2 % H2SO4 by mass.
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

/// Dilute hydrochloric acid, `hydrochloric_acid_mol_per_kgw` mol HCl per kg
/// of water.
pub fn hydrochloric_acid(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let m = params()?.bench.hydrochloric_acid_mol_per_kgw;
    let hcl = fm("HCl", elements)?;
    let water_kg = mass_kg / (1.0 + m * hcl);
    let mut inv = Inv::default();
    inv.add(Sp::Water, water_kg / Sp::Water.kg_per_mol(elements)?);
    inv.add(Sp::HPlus, m * water_kg);
    inv.add(Sp::Cl, m * water_kg);
    Ok(inv.lot(HYDROCHLORIC_ACID, ""))
}

/// A bath made by mixing aqueous lots, water, copper sulphate crystals and
/// liquid sulphuric acid. Nothing else may go into it.
pub fn prepare_bath(parts: &[Lot], elements: &ElementTable) -> Result<Lot, Error> {
    if parts.is_empty() {
        return Err(Error::Input("a bath is made from at least one lot"));
    }
    let mut total = Inv::default();
    for lot in parts {
        lot.validate(elements)?;
        for (sp, mol) in Inv::from_lot(lot)?.0 {
            match sp {
                Sp::Water | Sp::HPlus | Sp::So4 | Sp::Cu2Plus | Sp::Cl => total.add(sp, mol),
                Sp::Chalcanthite => {
                    total.add(Sp::Cu2Plus, mol);
                    total.add(Sp::So4, mol);
                    total.add(Sp::Water, 5.0 * mol);
                }
                Sp::SulfuricAcid => {
                    total.add(Sp::HPlus, 2.0 * mol);
                    total.add(Sp::So4, mol);
                }
                _ => {
                    return Err(Error::Input(
                        "a bath is made from water, copper sulphate, sulphuric acid and chloride",
                    ));
                }
            }
        }
    }
    if total.get(Sp::Water) <= 0.0 {
        return Err(Error::Input("a bath needs water"));
    }
    let out = total.lot(BATH, "");
    check_conservation(
        &parts.iter().collect::<Vec<_>>(),
        &[&out],
        &BTreeMap::new(),
        "copper refining bath",
        elements,
    )?;
    Ok(out)
}
