//! The making of the battery's nickel hydroxide: nickel oxide dissolved in dilute sulfuric acid,
//! the nickel thrown down with caustic soda. What the acid does not take (metal, sulfides, carbon,
//! iron oxide, silica) stays as a residue [simplification]. The washed cake keeps no solution
//! [simplification].

use serde::{Deserialize, Serialize};

use super::{
    params::params,
    species::{FILTRATE, HYDROXIDE_CAKE, Inv, LIQUOR, RESIDUE, SODA_LYE, Sp},
};
use crate::{
    electro::{Error, MATERIAL_DILUTE_H2SO4, ledger_scalar, thermo_298},
    element::ElementTable,
    metallurgy::lot::Lot,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DissolveReport {
    pub liquor: Lot,
    pub residue: Lot,
    /// Nickel oxide dissolved, mol.
    pub dissolved_mol: f64,
    /// Heat given off, J.
    pub heat_j: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrecipitateReport {
    pub cake: Lot,
    pub filtrate: Lot,
    /// Nickel thrown down, mol.
    pub precipitated_mol: f64,
    /// Share of the nickel of the liquor in the cake.
    pub nickel_recovery: f64,
    /// Heat given off, J.
    pub heat_j: f64,
}

const LIQUOR_SPECIES: [Sp; 4] = [Sp::Water, Sp::Hydrogen, Sp::Sulfate, Sp::NickelIon];
const SODA_SPECIES: [Sp; 3] = [Sp::Water, Sp::Sodium, Sp::Hydroxide];
const OXIDE_SPECIES: [Sp; 9] = [
    Sp::NickelOxide,
    Sp::Nickel,
    Sp::Heazlewoodite,
    Sp::Millerite,
    Sp::Troilite,
    Sp::Hematite,
    Sp::Iron,
    Sp::Graphite,
    Sp::Quartz,
];

/// Dissolve the oxide of `oxide` in the sulfuric acid of `acid`.
pub fn dissolve(oxide: &Lot, acid: &Lot, elements: &ElementTable) -> Result<DissolveReport, Error> {
    oxide.validate(elements)?;
    acid.validate(elements)?;
    let mut solid = Inv::from_lot(oxide)?;
    if !solid.only(&OXIDE_SPECIES) || solid.get(Sp::NickelOxide) <= 0.0 {
        return Err(Error::Input("there is no nickel oxide to dissolve"));
    }
    if acid.material != MATERIAL_DILUTE_H2SO4 && acid.material != LIQUOR {
        return Err(Error::Input(
            "the oxide is dissolved in dilute sulfuric acid",
        ));
    }
    let mut solution = Inv::from_lot(acid)?;
    if !solution.only(&LIQUOR_SPECIES) || solution.get(Sp::Hydrogen) <= 0.0 {
        return Err(Error::Input(
            "the oxide is dissolved in dilute sulfuric acid",
        ));
    }
    let x = solid
        .get(Sp::NickelOxide)
        .min(0.5 * solution.get(Sp::Hydrogen));
    // NiO + 2 H+ -> Ni^2+ + H2O.
    solid.take(Sp::NickelOxide, x)?;
    solution.take(Sp::Hydrogen, 2.0 * x)?;
    solution.add(Sp::NickelIon, x);
    solution.add(Sp::Water, x);
    let t = thermo_298()?;
    let reaction = ledger_scalar("usgs.ni_2plus_ion.formation_enthalpy")? + t.water_liquid.df_h_j
        - nickel_oxide_enthalpy()?;
    Ok(DissolveReport {
        liquor: solution.lot(LIQUOR, "nickel-dissolution"),
        residue: solid.lot(RESIDUE, "nickel-dissolution"),
        dissolved_mol: x,
        heat_j: -x * reaction,
    })
}

fn nickel_oxide_enthalpy() -> Result<f64, Error> {
    ledger_scalar("usgs.bunsenite.formation_enthalpy")
}

/// Throw the nickel of `liquor` down with the caustic soda of `soda`.
pub fn precipitate(
    liquor: &Lot,
    soda: &Lot,
    elements: &ElementTable,
) -> Result<PrecipitateReport, Error> {
    liquor.validate(elements)?;
    soda.validate(elements)?;
    if liquor.material != LIQUOR && liquor.material != FILTRATE {
        return Err(Error::Input("there is no nickel liquor to precipitate"));
    }
    let mut solution = Inv::from_lot(liquor)?;
    if !solution.only(&[
        Sp::Water,
        Sp::Hydrogen,
        Sp::Sulfate,
        Sp::NickelIon,
        Sp::Sodium,
    ]) || solution.get(Sp::NickelIon) <= 0.0
    {
        return Err(Error::Input("there is no nickel liquor to precipitate"));
    }
    if soda.material != SODA_LYE {
        return Err(Error::Input("the nickel is thrown down with caustic soda"));
    }
    let lye = Inv::from_lot(soda)?;
    if !lye.only(&SODA_SPECIES) || lye.get(Sp::Hydroxide) <= 0.0 {
        return Err(Error::Input("the nickel is thrown down with caustic soda"));
    }
    let hydroxide = lye.get(Sp::Hydroxide);
    // The free acid is neutralised first, then Ni^2+ + 2 OH- -> Ni(OH)2.
    let neutralised = solution.get(Sp::Hydrogen).min(hydroxide);
    let x = solution
        .get(Sp::NickelIon)
        .min(0.5 * (hydroxide - neutralised));
    let dissolved = solution.get(Sp::NickelIon);
    solution.add(Sp::Water, lye.get(Sp::Water) + neutralised);
    solution.add(Sp::Sodium, lye.get(Sp::Sodium));
    solution.take(Sp::Hydrogen, neutralised)?;
    solution.take(Sp::NickelIon, x)?;
    let excess = hydroxide - neutralised - 2.0 * x;
    if excess > 0.0 {
        solution.add(Sp::Hydroxide, excess);
    }
    let mut cake = Inv::default();
    cake.add(Sp::NickelHydroxide, x);
    let t = thermo_298()?;
    let (h_w, h_oh) = (t.water_liquid.df_h_j, t.hydroxide_ion.df_h_j);
    let precipitation = params()?
        .chemistry
        .nickel_hydroxide_formation_enthalpy_j_per_mol
        - ledger_scalar("usgs.ni_2plus_ion.formation_enthalpy")?
        - 2.0 * h_oh;
    Ok(PrecipitateReport {
        cake: cake.lot(HYDROXIDE_CAKE, "nickel-precipitation"),
        filtrate: solution.lot(FILTRATE, "nickel-precipitation"),
        precipitated_mol: x,
        nickel_recovery: x / dissolved,
        heat_j: -(neutralised * (h_w - h_oh) + x * precipitation),
    })
}
