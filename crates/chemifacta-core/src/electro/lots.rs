//! Bench electrode stocks, aqueous electrolyte stocks, crystalline sulfates,
//! and solution preparation helpers.

use super::{
    Amounts, Error, MATERIAL_CHALCANTHITE, MATERIAL_COPPER_ELECTRODE, MATERIAL_CUSO4_SOLUTION,
    MATERIAL_DILUTE_H2SO4, MATERIAL_GOSLARITE, MATERIAL_GRAPHITE_ELECTRODE,
    MATERIAL_K2SO4_SOLUTION, MATERIAL_KCL_SOLUTION, MATERIAL_NA2SO4_SOLUTION,
    MATERIAL_PLATINUM_ELECTRODE, MATERIAL_WATER, MATERIAL_ZINC_ELECTRODE, MATERIAL_ZNSO4_SOLUTION,
    check_conservation, fm,
    params::{ElectrodeMaterial, params},
};
use crate::{element::ElementTable, metallurgy::lot::Lot};
use std::collections::BTreeMap;

fn check_positive(value: f64, what: &'static str) -> Result<(), Error> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(Error::Input(what))
    }
}

pub fn metal_plate(
    material: ElectrodeMaterial,
    mass_kg: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    check_positive(mass_kg, "electrode mass must be positive")?;
    let mut a = Amounts::default();
    let (mat_record, formula) = match material {
        ElectrodeMaterial::Zinc => (MATERIAL_ZINC_ELECTRODE, "Zn"),
        ElectrodeMaterial::Copper => (MATERIAL_COPPER_ELECTRODE, "Cu"),
        ElectrodeMaterial::Platinum => (MATERIAL_PLATINUM_ELECTRODE, "Pt"),
        ElectrodeMaterial::Graphite => (MATERIAL_GRAPHITE_ELECTRODE, "C"),
    };
    let mol = mass_kg / fm(formula, elements)?;
    match material {
        ElectrodeMaterial::Zinc => a.zinc = mol,
        ElectrodeMaterial::Copper => a.copper = mol,
        ElectrodeMaterial::Platinum => a.platinum = mol,
        ElectrodeMaterial::Graphite => a.graphite = mol,
    }
    Ok(a.lot(mat_record, origin))
}

pub fn electrode_material(lot: &Lot, elements: &ElementTable) -> Result<ElectrodeMaterial, Error> {
    lot.validate(elements)?;
    let a = Amounts::of(lot)?;
    let kinds = [
        (a.platinum > 0.0, ElectrodeMaterial::Platinum),
        (a.copper > 0.0, ElectrodeMaterial::Copper),
        (a.zinc > 0.0, ElectrodeMaterial::Zinc),
        (a.graphite > 0.0, ElectrodeMaterial::Graphite),
    ];
    let present: Vec<ElectrodeMaterial> = kinds
        .into_iter()
        .filter_map(|(has, mat)| has.then_some(mat))
        .collect();
    if present.len() != 1
        || a.water > 0.0
        || a.cu_2plus > 0.0
        || a.zn_2plus > 0.0
        || a.h_plus > 0.0
        || a.so4_2minus > 0.0
        || a.hydrogen > 0.0
        || a.oxygen > 0.0
    {
        return Err(Error::Input(
            "electrode lot must be a single pure solid electrode material",
        ));
    }
    Ok(present[0])
}

pub fn aqueous_salt_solution(
    material: &str,
    water_kg: f64,
    salt_mol_per_kgw: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    check_positive(water_kg, "water mass must be positive")?;
    if !(salt_mol_per_kgw.is_finite() && salt_mol_per_kgw >= 0.0) {
        return Err(Error::Input("solute molality must be nonnegative"));
    }
    let solute_mol = salt_mol_per_kgw * water_kg;
    let mut a = Amounts {
        water: water_kg / fm("H2O", elements)?,
        ..Amounts::default()
    };
    match material {
        MATERIAL_CUSO4_SOLUTION => {
            a.cu_2plus = solute_mol;
            a.so4_2minus = solute_mol;
        }
        MATERIAL_ZNSO4_SOLUTION => {
            a.zn_2plus = solute_mol;
            a.so4_2minus = solute_mol;
        }
        MATERIAL_DILUTE_H2SO4 => {
            a.h_plus = 2.0 * solute_mol;
            a.so4_2minus = solute_mol;
        }
        MATERIAL_NA2SO4_SOLUTION => {
            a.na_plus = 2.0 * solute_mol;
            a.so4_2minus = solute_mol;
        }
        MATERIAL_K2SO4_SOLUTION => {
            a.k_plus = 2.0 * solute_mol;
            a.so4_2minus = solute_mol;
        }
        MATERIAL_KCL_SOLUTION => {
            a.k_plus = solute_mol;
            a.cl_minus = solute_mol;
        }
        MATERIAL_WATER => {
            if solute_mol > 0.0 {
                return Err(Error::Input("pure water cannot have nonzero solute"));
            }
        }
        _ => return Err(Error::Input("unsupported electrolyte solution material")),
    }
    Ok(a.lot(material, origin))
}

pub fn salt_crystal_lot(
    material: &str,
    mass_kg: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    check_positive(mass_kg, "salt mass must be positive")?;
    let mut a = Amounts::default();
    match material {
        MATERIAL_CHALCANTHITE => a.chalcanthite = mass_kg / fm("CuSO4·5H2O", elements)?,
        MATERIAL_GOSLARITE => a.goslarite = mass_kg / fm("ZnSO4·7H2O", elements)?,
        _ => return Err(Error::Input("unsupported crystalline salt lot")),
    }
    Ok(a.lot(material, origin))
}

/// Dissolve solid copper(II) or zinc sulfate crystal (`CuSO4·5H2O`, `CuSO4`,
/// `ZnSO4·7H2O`, `ZnSO4`) into an aqueous water or sulfate solution lot, checking
/// conservation and molality range.
pub fn dissolve_sulfate_crystal(
    solvent_or_solution: &Lot,
    crystal: &Lot,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    solvent_or_solution.validate(elements)?;
    crystal.validate(elements)?;
    let sol = Amounts::of(solvent_or_solution)?;
    let cr = Amounts::of(crystal)?;
    if sol.water <= 0.0 {
        return Err(Error::Input(
            "dissolution solvent must contain liquid water",
        ));
    }
    if cr.chalcanthite == 0.0
        && cr.chalcocyanite == 0.0
        && cr.goslarite == 0.0
        && cr.zinkosite == 0.0
    {
        return Err(Error::Input(
            "dissolution solute must contain a sulfate salt crystal",
        ));
    }
    let mut out = Amounts {
        water: sol.water + cr.water + 5.0 * cr.chalcanthite + 7.0 * cr.goslarite,
        h_plus: sol.h_plus + 2.0 * sol.sulfuric_acid,
        oh_minus: sol.oh_minus,
        cu_2plus: sol.cu_2plus + cr.chalcanthite + cr.chalcocyanite,
        zn_2plus: sol.zn_2plus + cr.goslarite + cr.zinkosite,
        na_plus: sol.na_plus,
        k_plus: sol.k_plus,
        cl_minus: sol.cl_minus,
        so4_2minus: sol.so4_2minus
            + sol.sulfuric_acid
            + cr.chalcanthite
            + cr.chalcocyanite
            + cr.goslarite
            + cr.zinkosite,
        ..Amounts::default()
    };
    out.neutralize_water_ions();
    let material = if out.cu_2plus > 0.0 {
        MATERIAL_CUSO4_SOLUTION
    } else if out.zn_2plus > 0.0 {
        MATERIAL_ZNSO4_SOLUTION
    } else {
        solvent_or_solution.material.as_str()
    };
    let product = out.lot(material, "prepared-electrolyte");
    check_conservation(
        &[solvent_or_solution, crystal],
        &[&product],
        &BTreeMap::new(),
        "electrolyte dissolution",
        elements,
    )?;
    Ok(product)
}

/// Standard ELEC1b bench stocks in deterministic order:
/// `[zinc, copper, platinum, graphite, cuso4_1m, cuso4_05m, cuso4_005m, znso4_1m,
///   h2so4_1m, na2so4_05m, k2so4_05m, kcl_1m, water, chalcanthite, goslarite]`.
pub fn standard_stocks(elements: &ElementTable) -> Result<Vec<Lot>, Error> {
    let b = &params()?.bench;
    let o = "bench-stock";
    Ok(vec![
        metal_plate(ElectrodeMaterial::Zinc, b.zinc_plate_kg, o, elements)?,
        metal_plate(ElectrodeMaterial::Copper, b.copper_plate_kg, o, elements)?,
        metal_plate(
            ElectrodeMaterial::Platinum,
            b.platinum_strip_kg,
            o,
            elements,
        )?,
        metal_plate(ElectrodeMaterial::Graphite, b.graphite_rod_kg, o, elements)?,
        aqueous_salt_solution(MATERIAL_CUSO4_SOLUTION, b.cuso4_1m_kg, 1.0, o, elements)?,
        aqueous_salt_solution(MATERIAL_CUSO4_SOLUTION, b.cuso4_05m_kg, 0.5, o, elements)?,
        aqueous_salt_solution(MATERIAL_CUSO4_SOLUTION, b.cuso4_005m_kg, 0.05, o, elements)?,
        aqueous_salt_solution(MATERIAL_ZNSO4_SOLUTION, b.znso4_1m_kg, 1.0, o, elements)?,
        aqueous_salt_solution(MATERIAL_DILUTE_H2SO4, b.h2so4_1m_kg, 1.0, o, elements)?,
        aqueous_salt_solution(MATERIAL_NA2SO4_SOLUTION, b.na2so4_05m_kg, 0.5, o, elements)?,
        aqueous_salt_solution(MATERIAL_K2SO4_SOLUTION, b.k2so4_05m_kg, 0.5, o, elements)?,
        aqueous_salt_solution(MATERIAL_KCL_SOLUTION, b.kcl_1m_kg, 1.0, o, elements)?,
        aqueous_salt_solution(MATERIAL_WATER, b.water_kg, 0.0, o, elements)?,
        salt_crystal_lot(MATERIAL_CHALCANTHITE, b.chalcanthite_kg, o, elements)?,
        salt_crystal_lot(MATERIAL_GOSLARITE, b.goslarite_kg, o, elements)?,
    ])
}
