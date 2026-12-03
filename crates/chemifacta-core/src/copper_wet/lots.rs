//! Bench stocks of the wet copper tank and the specific surfaces that the
//! material of an ore or iron lot stands for.

use serde::{Deserialize, Serialize};

use super::{
    params::params,
    species::{
        IRON_LUMP, IRON_POWDER, IRON_SHEET, Inv, OIL_OF_VITRIOL, ORE_CRUSHED, ORE_GROUND, ORE_LUMP,
        Sp,
    },
};
use crate::{
    electro::{Error, MATERIAL_WATER},
    element::ElementTable,
    metallurgy::lot::Lot,
};

/// How finely an ore is broken. The lot's material carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grind {
    Lump,
    Crushed,
    Ground,
}

impl Grind {
    pub const ALL: [Grind; 3] = [Grind::Lump, Grind::Crushed, Grind::Ground];

    pub fn material(self) -> &'static str {
        match self {
            Grind::Lump => ORE_LUMP,
            Grind::Crushed => ORE_CRUSHED,
            Grind::Ground => ORE_GROUND,
        }
    }

    pub fn of_material(material: &str) -> Option<Grind> {
        Grind::ALL.into_iter().find(|g| g.material() == material)
    }

    /// Surface of the atacamite, m2 per kg of atacamite (spheres, 6 / (rho d)).
    pub fn specific_area_m2_per_kg(self) -> Result<f64, Error> {
        let p = params()?;
        let d = match self {
            Grind::Lump => p.grind.lump_diameter_m,
            Grind::Crushed => p.grind.crushed_diameter_m,
            Grind::Ground => p.grind.ground_diameter_m,
        };
        Ok(6.0 / (p.validity.atacamite_density_kg_per_m3 * d))
    }

    /// The grind whose specific surface is nearest (by ratio) to `area`.
    pub fn nearest(area_m2_per_kg: f64) -> Result<Grind, Error> {
        nearest_by_ratio(
            area_m2_per_kg,
            [
                (Grind::Lump, Grind::Lump.specific_area_m2_per_kg()?),
                (Grind::Crushed, Grind::Crushed.specific_area_m2_per_kg()?),
                (Grind::Ground, Grind::Ground.specific_area_m2_per_kg()?),
            ],
        )
    }
}

/// The form of scrap iron. The lot's material carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IronForm {
    Lump,
    Sheet,
    Powder,
}

impl IronForm {
    pub const ALL: [IronForm; 3] = [IronForm::Lump, IronForm::Sheet, IronForm::Powder];

    pub fn material(self) -> &'static str {
        match self {
            IronForm::Lump => IRON_LUMP,
            IronForm::Sheet => IRON_SHEET,
            IronForm::Powder => IRON_POWDER,
        }
    }

    pub fn of_material(material: &str) -> Option<IronForm> {
        IronForm::ALL.into_iter().find(|g| g.material() == material)
    }

    /// Powder is fines; the other forms are pieces that can be picked out.
    pub fn is_coarse(self) -> bool {
        self != IronForm::Powder
    }

    /// Surface, m2 per kg of iron.
    pub fn specific_area_m2_per_kg(self) -> Result<f64, Error> {
        let p = params()?;
        let rho = p.validity.iron_density_kg_per_m3;
        Ok(match self {
            IronForm::Lump => 6.0 / (rho * p.iron.lump_diameter_m),
            // A plate: two faces over the volume, 2 / (rho t).
            IronForm::Sheet => 2.0 / (rho * p.iron.sheet_thickness_m),
            IronForm::Powder => 6.0 / (rho * p.iron.powder_diameter_m),
        })
    }

    pub fn nearest(area_m2_per_kg: f64) -> Result<IronForm, Error> {
        nearest_by_ratio(
            area_m2_per_kg,
            [
                (IronForm::Lump, IronForm::Lump.specific_area_m2_per_kg()?),
                (IronForm::Sheet, IronForm::Sheet.specific_area_m2_per_kg()?),
                (
                    IronForm::Powder,
                    IronForm::Powder.specific_area_m2_per_kg()?,
                ),
            ],
        )
    }
}

fn nearest_by_ratio<T: Copy>(area: f64, options: [(T, f64); 3]) -> Result<T, Error> {
    if !(area.is_finite() && area > 0.0) {
        return Err(Error::Input("a surface must be positive"));
    }
    let mut best = options[0];
    let mut best_distance = (area / best.1).ln().abs();
    for o in options {
        let d = (area / o.1).ln().abs();
        if d < best_distance {
            best = o;
            best_distance = d;
        }
    }
    Ok(best.0)
}

/// Specific surface of precipitated copper, m2 per kg (spheres).
pub fn cement_copper_area_m2_per_kg() -> Result<f64, Error> {
    let p = params()?;
    Ok(6.0 / (p.validity.copper_density_kg_per_m3 * p.cement_copper.diameter_m))
}

fn positive(kg: f64) -> Result<(), Error> {
    if kg.is_finite() && kg > 0.0 {
        Ok(())
    } else {
        Err(Error::Input("mass must be positive"))
    }
}

/// An ore of `atacamite_fraction` atacamite by mass in quartz gangue.
pub fn ore(
    grind: Grind,
    atacamite_fraction: f64,
    mass_kg: f64,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(mass_kg)?;
    if !(atacamite_fraction.is_finite() && (0.0..=1.0).contains(&atacamite_fraction)) {
        return Err(Error::Input("an ore grade lies between 0 and 1"));
    }
    let mut inv = Inv::default();
    inv.add(
        Sp::Atacamite,
        atacamite_fraction * mass_kg / Sp::Atacamite.kg_per_mol(elements)?,
    );
    inv.add(
        Sp::Quartz,
        (1.0 - atacamite_fraction) * mass_kg / Sp::Quartz.kg_per_mol(elements)?,
    );
    Ok(inv.lot(grind.material(), ""))
}

pub fn scrap_iron(form: IronForm, mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(Sp::Fe, mass_kg / Sp::Fe.kg_per_mol(elements)?);
    Ok(inv.lot(form.material(), ""))
}

pub fn water(mass_kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
    positive(mass_kg)?;
    let mut inv = Inv::default();
    inv.add(Sp::Water, mass_kg / Sp::Water.kg_per_mol(elements)?);
    Ok(inv.lot(MATERIAL_WATER, ""))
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
