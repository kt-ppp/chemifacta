//! Hard water and Clark's soap test (FAT1 decision 5): a soap solution is
//! added to a measured water a dose at a time and shaken; calcium and
//! magnesium take the soap 1:2 as a curd [simplification: a stoichiometric
//! precipitate]; the lather lasts five minutes once the soap left dissolved
//! reaches the lather point standardized from Clark's table (data.rs).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    Amounts, Error, MATERIAL_MIX, check_conserved, data,
    kettle::{Reaction, dissolve, precipitate_hardness},
    params::params,
    total,
};

/// The lather after shaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lather {
    /// No lather (or none that holds a moment).
    None,
    /// A lather that breaks before five minutes.
    Breaks,
    /// A lather all over the surface for five minutes (Clark's end point).
    Persists,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DoseResult {
    pub bottle: Lot,
    pub lather: Lather,
    /// Calcium or magnesium soap in the bottle (a curd, scum).
    pub curd: bool,
    /// Soap left dissolved, mol of chains per kg of water.
    pub free_soap_mol_per_kg: f64,
    pub lather_point_mol_per_kg: f64,
    pub reaction: Reaction,
}

/// Add a dose (a soap solution) to the bottle and shake.
pub fn dose(bottle: &Lot, dose: &Lot, elements: &ElementTable) -> Result<DoseResult, Error> {
    let p = &params()?.hardness;
    let b = Amounts::of(bottle, elements)?;
    let water_kg = b.water_kg(elements)?;
    if !(p.minimum_water_kg..=p.maximum_water_kg).contains(&water_kg) {
        return Err(Error::Input(
            "water in the bottle outside the test's measure",
        ));
    }
    let d = Amounts::of(dose, elements)?;
    if total(&d.soap) <= 0.0 {
        return Err(Error::Input("dose a soap solution"));
    }
    let mut a = b.plus(&d);
    let mut r = Reaction::default();
    dissolve(&mut a, &mut r, elements)?;
    precipitate_hardness(&mut a, &mut r);
    let product = a.lot(MATERIAL_MIX, "soap-test");
    check_conserved(
        &[bottle, dose],
        &[&product],
        &BTreeMap::new(),
        "soap test",
        elements,
    )?;
    let clark = data::clark(elements)?;
    let free = total(&a.soap) / a.water_kg(elements)?;
    let point = clark.lather_mol_per_kg;
    Ok(DoseResult {
        bottle: product,
        lather: if free >= point {
            Lather::Persists
        } else if free >= p.lather_breaks_from * point {
            Lather::Breaks
        } else {
            Lather::None
        },
        curd: total(&a.calcium_soap) + total(&a.magnesium_soap) > 0.0,
        free_soap_mol_per_kg: free,
        lather_point_mol_per_kg: point,
        reaction: r,
    })
}

/// Time one dose needs (shaking and watching the lather), s.
pub fn dose_seconds() -> Result<f64, Error> {
    Ok(params()?.hardness.dose_s)
}

/// Clark's degrees from the soap test measures per 100 measures of water,
/// read from his table as he directs (the integer of the next lower row and
/// the excess over the difference); None outside the table. This uses the
/// reading only.
pub fn clark_degrees(measures: f64, elements: &ElementTable) -> Result<Option<f64>, Error> {
    let t = &data::clark(elements)?.points;
    if !measures.is_finite() {
        return Ok(None);
    }
    for w in t.windows(2) {
        let ([d0, s0], [d1, s1]) = (w[0], w[1]);
        if (s0..=s1).contains(&measures) {
            return Ok(Some(d0 + (d1 - d0) * (measures - s0) / (s1 - s0)));
        }
    }
    Ok(None)
}
