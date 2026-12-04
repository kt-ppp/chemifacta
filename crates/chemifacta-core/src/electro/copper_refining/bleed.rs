//! ELEC3d: keeping the refining bath. The anode dissolves a little more copper than the
//! cathode takes (the cuprous powder, the oxide dissolved by the acid), so the bath gains
//! copper and loses acid. The works draws off a part of the bath, crystallises its copper as
//! bluestone (and, of what is left, the nickel as nickel vitriol), and makes the bath up again
//! with acid and water (Ulke 1903 pp.27-31). Every function closes the elements and the
//! charge (`check_conservation`).
//!
//! [simplification] A crystallising plant takes a fixed share of the copper (and of the nickel in
//! the mother liquor): no solubility curve is used. The mother liquor keeps the rest, the iron,
//! the arsenic and the acid; the works sends it on.

use std::collections::BTreeMap;

use super::{
    params::params,
    species::{BATH, Inv, MORENOSITE_RECORD, Sp},
};
use crate::{
    electro::{Error, check_conservation},
    element::ElementTable,
    metallurgy::lot::Lot,
};

/// The bleed's three products and what is left of the bath.
#[derive(Debug, Clone, PartialEq)]
pub struct BleedParts {
    /// Bluestone, CuSO4·5H2O crystals.
    pub bluestone: Lot,
    /// Nickel vitriol, NiSO4·7H2O crystals.
    pub nickel_vitriol: Lot,
    /// What is left of the bleed.
    pub mother_liquor: Lot,
}

fn aqueous(inv: &Inv) -> bool {
    inv.0.iter().all(|(s, n)| {
        *n == 0.0
            || matches!(
                s,
                Sp::Water
                    | Sp::HPlus
                    | Sp::So4
                    | Sp::Cu2Plus
                    | Sp::Cl
                    | Sp::Ni2Plus
                    | Sp::Fe2Plus
                    | Sp::H3AsO3
            )
    })
}

/// The share of the bath whose copper, crystallised, is `copper_mol` (capped by the day's
/// largest share). Zero when the bath holds no copper.
pub fn bleed_fraction_for_copper(bath: &Lot, copper_mol: f64) -> Result<f64, Error> {
    let p = params()?.bleed;
    let inv = Inv::from_lot(bath)?;
    let cu = inv.get(Sp::Cu2Plus);
    if !(copper_mol.is_finite() && copper_mol >= 0.0) {
        return Err(Error::Input("copper to draw off must be nonnegative"));
    }
    if cu <= 0.0 {
        return Ok(0.0);
    }
    Ok((copper_mol / (p.copper_crystal_recovery * cu)).min(p.max_daily_fraction))
}

/// Draw `fraction` of the bath off and crystallise it. Returns the bath that stays and the
/// parts of the bleed.
pub fn bleed_bath(
    bath: &Lot,
    fraction: f64,
    elements: &ElementTable,
) -> Result<(Lot, BleedParts), Error> {
    let p = params()?.bleed;
    bath.validate(elements)?;
    if !(fraction.is_finite() && (0.0..=p.max_daily_fraction + 1e-12).contains(&fraction)) {
        return Err(Error::Range(
            "the bleed is outside the share the works draws",
        ));
    }
    let inv = Inv::from_lot(bath)?;
    if !aqueous(&inv) || inv.get(Sp::Water) <= 0.0 {
        return Err(Error::Input("the bath must be an aqueous solution"));
    }
    let mut kept = Inv::default();
    let mut drawn = Inv::default();
    for (&sp, &mol) in &inv.0 {
        kept.add(sp, mol * (1.0 - fraction));
        drawn.add(sp, mol * fraction);
    }
    // Bluestone: a share of the copper with its sulphate and five waters.
    let cu_mol = (p.copper_crystal_recovery * drawn.get(Sp::Cu2Plus))
        .min(drawn.get(Sp::So4))
        .min(drawn.get(Sp::Water) / 5.0);
    let mut blue = Inv::default();
    if cu_mol > 0.0 {
        drawn.take(Sp::Cu2Plus, cu_mol)?;
        drawn.take(Sp::So4, cu_mol)?;
        drawn.take(Sp::Water, 5.0 * cu_mol)?;
        blue.add(Sp::Chalcanthite, cu_mol);
    }
    // Nickel vitriol from what is left.
    let ni_mol = (p.nickel_crystal_recovery * drawn.get(Sp::Ni2Plus))
        .min(drawn.get(Sp::So4))
        .min(drawn.get(Sp::Water) / 7.0);
    let mut ni = Inv::default();
    if ni_mol > 0.0 {
        drawn.take(Sp::Ni2Plus, ni_mol)?;
        drawn.take(Sp::So4, ni_mol)?;
        drawn.take(Sp::Water, 7.0 * ni_mol)?;
        ni.add(Sp::Morenosite, ni_mol);
    }
    let parts = BleedParts {
        bluestone: blue.lot(crate::electro::MATERIAL_CHALCANTHITE, ""),
        nickel_vitriol: ni.lot(MORENOSITE_RECORD, ""),
        mother_liquor: drawn.lot(BATH, ""),
    };
    let stays = kept.lot(BATH, "");
    check_conservation(
        &[bath],
        &[
            &stays,
            &parts.bluestone,
            &parts.nickel_vitriol,
            &parts.mother_liquor,
        ],
        &BTreeMap::new(),
        "copper refining bleed",
        elements,
    )?;
    Ok((stays, parts))
}

/// What a bath is made up with: sulphuric acid (H2SO4 mol) and water (mol).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MakeUp {
    pub sulfuric_acid_mol: f64,
    pub water_mol: f64,
}

/// The make-up that brings `bath` back to the acid (H+) and the water of `target`; never a
/// negative amount (a bath over its target is left as it is). The copper of the bath is not
/// touched: the bleed has taken it.
pub fn make_up_to(bath: &Lot, target: &Lot) -> Result<MakeUp, Error> {
    let (now, aim) = (Inv::from_lot(bath)?, Inv::from_lot(target)?);
    let acid = ((aim.get(Sp::HPlus) - now.get(Sp::HPlus)) / 2.0).max(0.0);
    // The water of the acid is counted by the caller (it is the acid's own); the rest is water.
    let water = (aim.get(Sp::Water) - now.get(Sp::Water)).max(0.0);
    Ok(MakeUp {
        sulfuric_acid_mol: acid,
        water_mol: water,
    })
}

/// Add acid (as H+ and sulphate) and water to a bath.
pub fn add_to_bath(
    bath: &Lot,
    acid_mol: f64,
    water_mol: f64,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    if !(acid_mol.is_finite() && acid_mol >= 0.0 && water_mol.is_finite() && water_mol >= 0.0) {
        return Err(Error::Input("make-up must be nonnegative"));
    }
    bath.validate(elements)?;
    let mut inv = Inv::from_lot(bath)?;
    if !aqueous(&inv) {
        return Err(Error::Input("the bath must be an aqueous solution"));
    }
    inv.add(Sp::HPlus, 2.0 * acid_mol);
    inv.add(Sp::So4, acid_mol);
    inv.add(Sp::Water, water_mol);
    Ok(inv.lot(BATH, ""))
}

/// The elements and charge of the added acid and water, for the caller's own account.
pub fn make_up_elements(acid_mol: f64, water_mol: f64) -> BTreeMap<String, f64> {
    let mut m = BTreeMap::new();
    m.insert("H".to_owned(), 2.0 * acid_mol + 2.0 * water_mol);
    m.insert("S".to_owned(), acid_mol);
    m.insert("O".to_owned(), 4.0 * acid_mol + water_mol);
    m
}
