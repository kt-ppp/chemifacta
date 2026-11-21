//! FAT1b lots of the soap bench: tallow, olive oil and coconut oil from the
//! USDA records (FAT1 decision 1), soda ash, slaked lime, salt, water, the
//! standard hard waters and Clark's soap test.

use std::collections::BTreeMap;

use crate::{
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

use super::{
    Amounts, Chain, Error, FAT_ASH_RECORD, Ion, MATERIAL_SALT, MATERIAL_SLAKED_LIME,
    MATERIAL_SOAP_SOLUTION, MATERIAL_TEST_WATER, MATERIAL_WATER, Solid, UNIDENTIFIED_RECORD,
    UNSAPONIFIABLE_RECORD, data, molar, params::params,
};

fn positive(kg: f64) -> Result<(), Error> {
    if kg.is_finite() && kg > 0.0 {
        Ok(())
    } else {
        Err(Error::Input("lot mass must be positive"))
    }
}

/// How a USDA record becomes a lot, per 100 g of food.
#[derive(Debug, Clone, PartialEq)]
pub struct FatBuild {
    /// Chains, mol per 100 g (all measured fatty acid columns).
    pub chains_mol: f64,
    /// Mass identified: glycerides and free acids, water, ash and reported
    /// unsaponifiable matter, g per 100 g.
    pub identified_g: f64,
    /// Total lipid less the lipid identified, g per 100 g (negative when the
    /// measured acids exceed the stated total lipid; then not carried).
    pub remainder_g: f64,
}

/// A fat of `kg` from its USDA record `id` (`tallow`, `olive_oil`,
/// `coconut_oil`) with `free_share` of its chains as free acid
/// [provisional]. The chains are every measured fatty acid column; the rest
/// of the stated total lipid, if positive, is carried as unidentified lipid
/// (mass only); reported sterols and tocopherols as unsaponifiable matter;
/// water and ash as reported.
pub fn fat(
    id: &str,
    kg: f64,
    free_share: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<(Lot, FatBuild), Error> {
    positive(kg)?;
    if !(free_share.is_finite() && (0.0..=1.0).contains(&free_share)) {
        return Err(Error::Input("free acid share must lie in [0, 1]"));
    }
    let r = data::fat(id)?;
    let mut a = Amounts::default();
    let mut chains_mol = 0.0;
    let mut identified_g = 0.0;
    for (chain, g) in r.acids()? {
        let n = g * 1e-3 / molar(&chain.acid_formula(), elements)?;
        chains_mol += n;
        let free = n * free_share;
        let bound = n - free;
        if bound > 0.0 {
            super::add_to(&mut a.acyl, chain, bound);
            identified_g += bound * molar(&chain.acyl_formula(), elements)? * 1e3;
        }
        if free > 0.0 {
            super::add_to(&mut a.acid, chain, free);
            identified_g += free * molar(&chain.acid_formula(), elements)? * 1e3;
        }
    }
    a.glyceryl = super::total(&a.acyl) / 3.0;
    identified_g += a.glyceryl * molar("C3H5O3", elements)? * 1e3;
    a.water = r.water_g * 1e-3 / molar("H2O", elements)?;
    identified_g += r.water_g + r.ash_g + r.unsaponifiable_g();
    let lipid_identified = identified_g - r.water_g - r.ash_g;
    let remainder_g = r.total_lipid_g - lipid_identified;
    let unresolved = |record: &str, g: f64| Component::Unresolved {
        record: record.into(),
        mass_kg: g * 1e-3,
    };
    if r.unsaponifiable_g() > 0.0 {
        a.inert
            .push(unresolved(UNSAPONIFIABLE_RECORD, r.unsaponifiable_g()));
    }
    if remainder_g > 0.0 {
        a.inert.push(unresolved(UNIDENTIFIED_RECORD, remainder_g));
    }
    if r.ash_g > 0.0 {
        a.inert.push(unresolved(FAT_ASH_RECORD, r.ash_g));
    }
    let per_100g = a.lot(&r.material, origin);
    let mass = per_100g.mass_kg(elements)?;
    Ok((
        per_100g.scaled(kg / mass),
        FatBuild {
            chains_mol,
            identified_g,
            remainder_g,
        },
    ))
}

/// Soda ash of `kg` (Na2CO3).
pub fn soda_ash(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    crate::glass::lots::soda_ash(kg, origin, elements)
}

fn solid_lot(
    material: &str,
    solid: Solid,
    kg: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    let mut a = Amounts::default();
    *a.solid_mut(solid) = kg / molar(solid.formula(), elements)?;
    Ok(a.lot(material, origin))
}

/// Dry slaked lime of `kg` (Ca(OH)2, bought).
pub fn slaked_lime(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    solid_lot(
        MATERIAL_SLAKED_LIME,
        Solid::Portlandite,
        kg,
        origin,
        elements,
    )
}

/// Common salt of `kg` (NaCl).
pub fn salt(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    solid_lot(MATERIAL_SALT, Solid::Salt, kg, origin, elements)
}

/// Distilled water of `kg`.
pub fn water(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    positive(kg)?;
    let a = Amounts {
        water: kg / molar("H2O", elements)?,
        ..Amounts::default()
    };
    Ok(a.lot(MATERIAL_WATER, origin))
}

/// A water of `kg_water` with calcium and magnesium chlorides, each in mol
/// per kg of water (Clark's standards were calcium chloride, p.2).
pub fn hard_water(
    kg_water: f64,
    calcium_mol_per_kg: f64,
    magnesium_mol_per_kg: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg_water)?;
    let ok = |x: f64| x.is_finite() && x >= 0.0;
    if !(ok(calcium_mol_per_kg) && ok(magnesium_mol_per_kg)) {
        return Err(Error::Input("hardness must be nonnegative"));
    }
    let mut a = Amounts {
        water: kg_water / molar("H2O", elements)?,
        ..Amounts::default()
    };
    *a.ion_mut(Ion::Calcium) = calcium_mol_per_kg * kg_water;
    *a.ion_mut(Ion::Magnesium) = magnesium_mol_per_kg * kg_water;
    *a.ion_mut(Ion::Chloride) = 2.0 * (calcium_mol_per_kg + magnesium_mol_per_kg) * kg_water;
    Ok(a.lot(MATERIAL_TEST_WATER, origin))
}

/// Clark's soap test of `kg` [estimate: Castile soap taken as sodium
/// oleate in water at the strength standardized from Clark's table; the
/// alcohol of the original is not modelled].
pub fn soap_test(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    positive(kg)?;
    let clark = data::clark(elements)?;
    let oleate = Chain::new(18, 1)?;
    let mut a = Amounts {
        water: kg * clark.water_per_kg_solution / molar("H2O", elements)?,
        ..Amounts::default()
    };
    a.soap = BTreeMap::from([(oleate, clark.soap_mol_per_kg_solution * kg)]);
    Ok(a.lot(MATERIAL_SOAP_SOLUTION, origin))
}

/// The standard bench's stocks, in a fixed order: tallow, olive oil, coconut
/// oil, soda ash, slaked lime, salt, water, calcium hard water, magnesium
/// hard water, soap test [provisional amounts, data/fat/fat.toml].
pub fn standard_stocks(elements: &ElementTable) -> Result<[Lot; 10], Error> {
    let b = &params()?.bench;
    let clark = data::clark(elements)?;
    let degree = b.hard_water_degrees * clark.degree_mol_per_kg;
    Ok([
        fat(
            "tallow",
            b.tallow_kg,
            b.tallow_free_share,
            "bench-stock",
            elements,
        )?
        .0,
        fat(
            "olive_oil",
            b.olive_oil_kg,
            b.olive_oil_free_share,
            "bench-stock",
            elements,
        )?
        .0,
        fat(
            "coconut_oil",
            b.coconut_oil_kg,
            b.coconut_oil_free_share,
            "bench-stock",
            elements,
        )?
        .0,
        soda_ash(b.soda_ash_kg, "bench-stock", elements)?,
        slaked_lime(b.slaked_lime_kg, "bench-stock", elements)?,
        salt(b.salt_kg, "bench-stock", elements)?,
        water(b.water_kg, "bench-stock", elements)?,
        hard_water(b.hard_water_kg, degree, 0.0, "bench-stock", elements)?,
        hard_water(b.hard_water_kg, 0.0, degree, "bench-stock", elements)?,
        soap_test(b.soap_test_kg, "bench-stock", elements)?,
    ])
}
