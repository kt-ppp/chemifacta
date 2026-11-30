//! The nitric acid work's materials as composition-preserving lots (the
//! bench's and the works').

use crate::metallurgy::lot::{Component, Lot};

use super::{NitreCake, NitricAcidSolution, SodaLiquor, SodaNitre, SulfuricAcid};

pub const NITRIC_ACID_MATERIAL: &str = "material.nitric_acid";
pub const NITRE_MATERIAL: &str = "material.dried_soda_nitre";
pub const NITRE_CAKE_MATERIAL: &str = "material.nitre_cake";
pub const SODA_LIQUOR_MATERIAL: &str = "material.nitrite_nitrate_liquor";
pub const SULFURIC_ACID_MATERIAL: &str = "material.sulfuric_acid";
pub const WATER_RECORD: &str = "species.legacy_001";

/// A lot of definite chemicals (record, formula, phase, mol); amounts of
/// zero are left out.
pub fn lot_of(material: &str, parts: &[(&str, &str, &str, f64)]) -> Lot {
    Lot::new(
        material,
        "",
        parts
            .iter()
            .filter(|p| p.3 > 0.0)
            .map(|(record, formula, phase, mol)| Component::Chemical {
                record: (*record).into(),
                formula: (*formula).into(),
                phase: (*phase).into(),
                mol: *mol,
            })
            .collect(),
    )
}

pub fn water_lot(mol: f64) -> Lot {
    lot_of(WATER_RECORD, &[(WATER_RECORD, "H2O", "l", mol)])
}

pub fn nitre_lot(n: &SodaNitre) -> Lot {
    lot_of(
        NITRE_MATERIAL,
        &[
            ("species.legacy_070", "NaNO3", "s", n.sodium_nitrate),
            (WATER_RECORD, "H2O", "l", n.water),
            ("species.legacy_036", "Na2SO4", "s", n.sodium_sulfate),
        ],
    )
}

pub fn sulfuric_lot(a: &SulfuricAcid) -> Lot {
    lot_of(
        SULFURIC_ACID_MATERIAL,
        &[
            ("species.legacy_047", "H2SO4", "l", a.sulfuric_acid),
            (WATER_RECORD, "H2O", "l", a.water),
        ],
    )
}

pub fn nitric_lot(a: &NitricAcidSolution) -> Lot {
    lot_of(
        NITRIC_ACID_MATERIAL,
        &[
            ("species.legacy_069", "HNO3", "l", a.nitric_acid),
            (WATER_RECORD, "H2O", "l", a.water),
        ],
    )
}

pub fn cake_lot(c: &NitreCake) -> Lot {
    lot_of(
        NITRE_CAKE_MATERIAL,
        &[
            (
                "species.legacy_046",
                "NaHSO4",
                "s",
                c.sodium_hydrogen_sulfate,
            ),
            ("species.legacy_036", "Na2SO4", "s", c.sodium_sulfate),
            ("species.legacy_047", "H2SO4", "l", c.sulfuric_acid),
            ("species.legacy_070", "NaNO3", "s", c.sodium_nitrate),
        ],
    )
}

pub fn liquor_lot(l: &SodaLiquor) -> Lot {
    lot_of(
        SODA_LIQUOR_MATERIAL,
        &[
            ("species.legacy_027", "Na2CO3", "aq", l.sodium_carbonate),
            ("substance.sodium_nitrite", "NaNO2", "aq", l.sodium_nitrite),
            ("species.legacy_070", "NaNO3", "aq", l.sodium_nitrate),
            (WATER_RECORD, "H2O", "l", l.water),
        ],
    )
}

/// Moles of `formula` in a lot's definite chemicals.
pub fn formula_mol(lot: &Lot, formula: &str) -> f64 {
    lot.components
        .iter()
        .map(|c| match c {
            Component::Chemical {
                formula: f, mol, ..
            } if f == formula => *mol,
            _ => 0.0,
        })
        .sum()
}
