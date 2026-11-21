//! Composition-preserving lots of the ACID2b acid and fertilizer bench:
//! common salt, sulfuric acid (chamber and Glover strengths), hydrochloric
//! acid, HCl off-gas, bone ash, phosphate rock (with explicit mineral and
//! gangue/impurity fractions), coke-oven ammonia liquor and water.

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    metallurgy::{lot::Lot, thermo::Species},
};

use super::{
    Amounts, Error, MATERIAL_BONE_ASH, MATERIAL_HCL_GAS, MATERIAL_HYDROCHLORIC_ACID,
    MATERIAL_PHOSPHATE_ROCK, MATERIAL_RETORT_LIQUOR, MATERIAL_SALT, MATERIAL_SULFURIC_ACID,
    MATERIAL_WATER, fm, params::params, sm,
};

fn positive(kg: f64) -> Result<(), Error> {
    if kg.is_finite() && kg > 0.0 {
        Ok(())
    } else {
        Err(Error::Input("lot mass must be positive"))
    }
}

fn check_fractions(fractions: &[f64], what: &str) -> Result<(), Error> {
    if fractions.iter().any(|x| !(x.is_finite() && *x >= 0.0))
        || (fractions.iter().sum::<f64>() - 1.0).abs() > 1e-9
    {
        return Err(Error::Input(match what {
            "bone_ash" => "bone ash fractions must be nonnegative and sum to 1",
            "phosphate_rock" => "phosphate rock fractions must be nonnegative and sum to 1",
            _ => "mass fractions must be nonnegative and sum to 1",
        }));
    }
    Ok(())
}

/// Mass fractions of a bone ash lot (`material.bone_ash`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BoneAshComposition {
    /// Tricalcium phosphate `Ca3(PO4)2` (whitlockite).
    pub whitlockite: f64,
    /// Hydroxyapatite `Ca5(PO4)3OH`.
    pub hydroxyapatite: f64,
    /// Calcium carbonate `CaCO3` (calcite).
    pub calcite: f64,
    /// Silica `SiO2` (quartz).
    pub quartz: f64,
    /// Free moisture `H2O`.
    pub water: f64,
}

impl BoneAshComposition {
    pub fn validate(&self) -> Result<(), Error> {
        check_fractions(
            &[
                self.whitlockite,
                self.hydroxyapatite,
                self.calcite,
                self.quartz,
                self.water,
            ],
            "bone_ash",
        )?;
        if self.whitlockite + self.hydroxyapatite <= 0.0 {
            return Err(Error::Input("bone ash must contain calcium phosphate"));
        }
        Ok(())
    }
}

/// Mass fractions of a phosphate rock lot (`material.phosphate_rock`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhosphateRockComposition {
    /// Fluorapatite `Ca5(PO4)3F`.
    pub fluorapatite: f64,
    /// Tricalcium phosphate `Ca3(PO4)2` (whitlockite).
    pub whitlockite: f64,
    /// Hydroxyapatite `Ca5(PO4)3OH`.
    pub hydroxyapatite: f64,
    /// Calcium carbonate `CaCO3` (calcite).
    pub calcite: f64,
    /// Silica `SiO2` (quartz).
    pub quartz: f64,
    /// Iron(III) oxide `Fe2O3` (hematite).
    pub hematite: f64,
    /// Aluminium oxide `Al2O3` (corundum).
    pub alumina: f64,
    /// Free moisture `H2O`.
    pub water: f64,
}

impl PhosphateRockComposition {
    pub fn validate(&self) -> Result<(), Error> {
        check_fractions(
            &[
                self.fluorapatite,
                self.whitlockite,
                self.hydroxyapatite,
                self.calcite,
                self.quartz,
                self.hematite,
                self.alumina,
                self.water,
            ],
            "phosphate_rock",
        )?;
        if self.fluorapatite + self.whitlockite + self.hydroxyapatite <= 0.0 {
            return Err(Error::Input(
                "phosphate rock must contain phosphate mineral",
            ));
        }
        Ok(())
    }
}

/// Common salt lot of `kg` with `nacl_fraction` NaCl and the remainder moisture.
pub fn common_salt(
    kg: f64,
    nacl_fraction: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    if !(nacl_fraction.is_finite() && (0.5..=1.0).contains(&nacl_fraction)) {
        return Err(Error::Input("salt NaCl mass fraction must lie in [0.5, 1]"));
    }
    let water_fraction = 1.0 - nacl_fraction;
    let a = Amounts {
        halite: kg * nacl_fraction / fm("NaCl", elements)?,
        water: kg * water_fraction / fm("H2O", elements)?,
        ..Amounts::default()
    };
    Ok(a.lot(MATERIAL_SALT, origin))
}

/// Aqueous sulfuric acid lot of `kg` with `h2so4_fraction` H2SO4(l) and the
/// remainder H2O(l).
pub fn sulfuric_acid(
    kg: f64,
    h2so4_fraction: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    if !(h2so4_fraction.is_finite() && h2so4_fraction > 0.0 && h2so4_fraction <= 1.0) {
        return Err(Error::Input("H2SO4 mass fraction must lie in (0, 1]"));
    }
    let a = Amounts {
        sulfuric_acid: kg * h2so4_fraction / fm("H2SO4", elements)?,
        water: kg * (1.0 - h2so4_fraction) / fm("H2O", elements)?,
        ..Amounts::default()
    };
    Ok(a.lot(MATERIAL_SULFURIC_ACID, origin))
}

/// Aqueous hydrochloric acid lot of `kg` with `hcl_fraction` HCl (represented
/// as equimolar `H+(aq)` and `Cl-(aq)`) and the remainder `H2O(l)`.
pub fn hydrochloric_acid(
    kg: f64,
    hcl_fraction: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    if !(hcl_fraction.is_finite() && (0.0..=0.45).contains(&hcl_fraction)) {
        return Err(Error::Input("HCl mass fraction must lie in [0, 0.45]"));
    }
    let hcl_mol = kg * hcl_fraction / fm("HCl", elements)?;
    let a = Amounts {
        h_plus: hcl_mol,
        cl_minus: hcl_mol,
        water: kg * (1.0 - hcl_fraction) / fm("H2O", elements)?,
        ..Amounts::default()
    };
    Ok(a.lot(MATERIAL_HYDROCHLORIC_ACID, origin))
}

/// Hydrogen chloride gas stream (`material.hcl_generator_gas`) from explicit
/// molar amounts of `HCl(g)`, `H2O(g)` and `N2(g)` carrier.
pub fn hcl_gas_stream(
    hcl_mol: f64,
    steam_mol: f64,
    nitrogen_mol: f64,
    origin: &str,
) -> Result<Lot, Error> {
    if !(hcl_mol.is_finite()
        && hcl_mol > 0.0
        && steam_mol.is_finite()
        && steam_mol >= 0.0
        && nitrogen_mol.is_finite()
        && nitrogen_mol >= 0.0)
    {
        return Err(Error::Input(
            "HCl gas stream amounts must be finite and HCl > 0",
        ));
    }
    let a = Amounts {
        hcl_gas: hcl_mol,
        steam: steam_mol,
        nitrogen: nitrogen_mol,
        ..Amounts::default()
    };
    Ok(a.lot(MATERIAL_HCL_GAS, origin))
}

/// Liquid water lot of `kg`.
pub fn water(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    positive(kg)?;
    let a = Amounts {
        water: kg / fm("H2O", elements)?,
        ..Amounts::default()
    };
    Ok(a.lot(MATERIAL_WATER, origin))
}

/// Bone ash lot of `kg` with explicit mineral and gangue composition.
pub fn bone_ash(
    kg: f64,
    comp: BoneAshComposition,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    comp.validate()?;
    let a = Amounts {
        whitlockite: kg * comp.whitlockite / fm("Ca3(PO4)2", elements)?,
        hydroxyapatite: kg * comp.hydroxyapatite / fm("Ca5(PO4)3OH", elements)?,
        calcite: kg * comp.calcite / sm(Species::Calcite, elements)?,
        quartz: kg * comp.quartz / sm(Species::Quartz, elements)?,
        water: kg * comp.water / fm("H2O", elements)?,
        ..Amounts::default()
    };
    Ok(a.lot(MATERIAL_BONE_ASH, origin))
}

/// Phosphate rock lot of `kg` with explicit mineral and impurity composition.
pub fn phosphate_rock(
    kg: f64,
    comp: PhosphateRockComposition,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    comp.validate()?;
    let a = Amounts {
        fluorapatite: kg * comp.fluorapatite / fm("Ca5(PO4)3F", elements)?,
        whitlockite: kg * comp.whitlockite / fm("Ca3(PO4)2", elements)?,
        hydroxyapatite: kg * comp.hydroxyapatite / fm("Ca5(PO4)3OH", elements)?,
        calcite: kg * comp.calcite / sm(Species::Calcite, elements)?,
        quartz: kg * comp.quartz / sm(Species::Quartz, elements)?,
        hematite: kg * comp.hematite / sm(Species::Hematite, elements)?,
        corundum: kg * comp.alumina / sm(Species::Corundum, elements)?,
        water: kg * comp.water / fm("H2O", elements)?,
        ..Amounts::default()
    };
    Ok(a.lot(MATERIAL_PHOSPHATE_ROCK, origin))
}

/// Coke-oven / retort ammonia liquor lot (`material.retort_liquor`) of `kg`
/// with `nh3_fraction` aqueous NH3 and the remainder liquid water. Matches the
/// component representation produced by `metallurgy::carbonization`.
pub fn ammonia_liquor(
    kg: f64,
    nh3_fraction: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    if !(nh3_fraction.is_finite() && nh3_fraction > 0.0 && nh3_fraction <= 0.35) {
        return Err(Error::Input(
            "ammonia liquor NH3 mass fraction must lie in (0, 0.35]",
        ));
    }
    let a = Amounts {
        nh3_aq: kg * nh3_fraction / fm("NH3", elements)?,
        water: kg * (1.0 - nh3_fraction) / fm("H2O", elements)?,
        ..Amounts::default()
    };
    Ok(a.lot(MATERIAL_RETORT_LIQUOR, origin))
}

/// Standard ACID2b bench stocks [provisional, `data/fertilizer/fertilizer.toml`]:
/// 1. Common salt (`salt`)
/// 2. 50 deg Be chamber sulfuric acid (`chamber_acid`, 62.3 % H2SO4)
/// 3. 60 deg Be strong sulfuric acid (`strong_acid`, 77.7 % H2SO4)
/// 4. Water (`water`)
/// 5. Bone ash (`bone_ash`, ~35.7 % P2O5)
/// 6. South Carolina phosphate rock (`sc_phosphate_rock`, ~27.5 % P2O5)
/// 7. High-grade Florida phosphate rock (`fl_phosphate_rock`, 32.0 % P2O5)
/// 8. Coke-oven ammonia liquor (`ammonia_liquor`, 2.5 % NH3)
pub fn standard_stocks(elements: &ElementTable) -> Result<[Lot; 8], Error> {
    let b = &params()?.bench;
    Ok([
        common_salt(
            b.salt_kg,
            b.salt_nacl_fraction,
            "acid2b-standard-salt",
            elements,
        )?,
        sulfuric_acid(
            b.chamber_acid_kg,
            b.chamber_acid_h2so4_fraction,
            "acid2b-standard-chamber-acid",
            elements,
        )?,
        sulfuric_acid(
            b.strong_acid_kg,
            b.strong_acid_h2so4_fraction,
            "acid2b-standard-strong-acid",
            elements,
        )?,
        water(b.water_kg, "acid2b-standard-water", elements)?,
        bone_ash(
            b.bone_ash_kg,
            BoneAshComposition {
                whitlockite: b.bone_ash_whitlockite,
                hydroxyapatite: 0.0,
                calcite: b.bone_ash_calcite,
                quartz: b.bone_ash_quartz,
                water: b.bone_ash_water,
            },
            "acid2b-standard-bone-ash",
            elements,
        )?,
        phosphate_rock(
            b.sc_rock_kg,
            PhosphateRockComposition {
                fluorapatite: b.sc_rock_fluorapatite,
                whitlockite: 0.0,
                hydroxyapatite: 0.0,
                calcite: b.sc_rock_calcite,
                quartz: b.sc_rock_quartz,
                hematite: b.sc_rock_hematite,
                alumina: b.sc_rock_alumina,
                water: b.sc_rock_water,
            },
            "acid2b-standard-sc-phosphate-rock",
            elements,
        )?,
        phosphate_rock(
            b.fl_rock_kg,
            PhosphateRockComposition {
                fluorapatite: b.fl_rock_fluorapatite,
                whitlockite: 0.0,
                hydroxyapatite: 0.0,
                calcite: b.fl_rock_calcite,
                quartz: b.fl_rock_quartz,
                hematite: b.fl_rock_hematite,
                alumina: b.fl_rock_alumina,
                water: b.fl_rock_water,
            },
            "acid2b-standard-fl-phosphate-rock",
            elements,
        )?,
        ammonia_liquor(
            b.ammonia_liquor_kg,
            b.ammonia_liquor_nh3_fraction,
            "acid2b-standard-ammonia-liquor",
            elements,
        )?,
    ])
}
