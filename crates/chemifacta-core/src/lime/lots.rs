//! CER1b-2 lots of the lime bench: limestone, clayey limestone, quicklime,
//! slaked lime (dry hydrate), sand and water (CER1a decision 1: experimental
//! lots first; quarrying comes with industrialization). Survey samples of
//! limestone deposits (`material.limestone_ore`) are taken as they come.

use crate::{
    element::ElementTable,
    metallurgy::{lot::Lot, thermo::Species},
};

use super::{
    Amounts, Error, LimeState, MATERIAL_CLAYEY_LIMESTONE, MATERIAL_LIMESTONE, MATERIAL_QUICKLIME,
    MATERIAL_SAND, MATERIAL_SLAKED_LIME, MATERIAL_WATER, calcine::Burn, params::params,
    slake::Slaked,
};
use crate::metallurgy::lot::{species_molar_mass, species_molar_mass_formula};

fn positive(kg: f64) -> Result<(), Error> {
    if kg.is_finite() && kg > 0.0 {
        Ok(())
    } else {
        Err(Error::Input("lot mass must be positive"))
    }
}

fn mol(species: Species, kg: f64, elements: &ElementTable) -> Result<f64, Error> {
    Ok(kg / species_molar_mass(species, elements)?)
}

/// Limestone of `kg`: calcite by mass fraction, the rest quartz.
pub fn limestone(
    kg: f64,
    calcite: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    if !(calcite.is_finite() && (0.0..=1.0).contains(&calcite)) {
        return Err(Error::Input("calcite fraction must lie in [0, 1]"));
    }
    let a = Amounts {
        calcite: mol(Species::Calcite, kg * calcite, elements)?,
        quartz: mol(Species::Quartz, kg * (1.0 - calcite), elements)?,
        ..Amounts::default()
    };
    Ok(Lot::new(MATERIAL_LIMESTONE, origin, a.components()))
}

/// Clayey (siliceous) limestone of `kg`: calcite, quartz (fine silica),
/// kaolinite and hematite by mass fraction, summing to 1.
pub fn clayey_limestone(
    kg: f64,
    fractions: [f64; 4],
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    if fractions.iter().any(|x| !(x.is_finite() && *x >= 0.0))
        || (fractions.iter().sum::<f64>() - 1.0).abs() > 1e-9
    {
        return Err(Error::Input(
            "limestone fractions must be nonnegative and sum to 1",
        ));
    }
    let [calcite, quartz, kaolinite, hematite] = fractions;
    let a = Amounts {
        calcite: mol(Species::Calcite, kg * calcite, elements)?,
        quartz: mol(Species::Quartz, kg * quartz, elements)?,
        kaolinite: mol(Species::Kaolinite, kg * kaolinite, elements)?,
        hematite: mol(Species::Hematite, kg * hematite, elements)?,
        ..Amounts::default()
    };
    Ok(Lot::new(MATERIAL_CLAYEY_LIMESTONE, origin, a.components()))
}

/// Quicklime of `kg` (CaO) burnt at `burn_k`.
pub fn quicklime(
    kg: f64,
    burn_k: f64,
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    if !(burn_k.is_finite() && burn_k > 0.0) {
        return Err(Error::Input("burn temperature must be positive"));
    }
    let a = Amounts {
        lime: mol(Species::Lime, kg, elements)?,
        ..Amounts::default()
    };
    let mut lot = Lot::new(MATERIAL_QUICKLIME, origin, a.components());
    lot.lime = Some(LimeState::Burnt(Burn {
        temperature_k: burn_k,
        hold_s: 0.0,
        stone_calcite_mol: 0.0,
    }));
    Ok(lot)
}

/// Dry hydrated lime of `kg` (Ca(OH)2), as bought.
pub fn dry_hydrate(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    positive(kg)?;
    let a = Amounts {
        portlandite: kg / species_molar_mass_formula("Ca(OH)2", elements)?,
        ..Amounts::default()
    };
    let mut lot = Lot::new(MATERIAL_SLAKED_LIME, origin, a.components());
    lot.lime = Some(LimeState::Slaked(Slaked {
        burn_k: params()?.bench.quicklime_burn_k,
        lime_before_mol: 0.0,
        wait_s: 0.0,
        heat_298_j: 0.0,
    }));
    Ok(lot)
}

/// Quartz sand of `kg` for mortars.
pub fn sand(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    positive(kg)?;
    let a = Amounts {
        quartz: mol(Species::Quartz, kg, elements)?,
        ..Amounts::default()
    };
    Ok(Lot::new(MATERIAL_SAND, origin, a.components()))
}

/// Water of `kg`.
pub fn water(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    positive(kg)?;
    let a = Amounts {
        water: kg / species_molar_mass_formula("H2O", elements)?,
        ..Amounts::default()
    };
    Ok(Lot::new(MATERIAL_WATER, origin, a.components()))
}

/// The standard lime bench's stocks [provisional]: limestone, clayey
/// limestone, quicklime, dry hydrated lime, sand and water
/// (data/lime/lime.toml).
pub fn standard_stocks(elements: &ElementTable) -> Result<[Lot; 6], Error> {
    let b = &params()?.bench;
    Ok([
        limestone(
            b.limestone_kg,
            b.limestone_calcite,
            "cer1b2-standard-limestone",
            elements,
        )?,
        clayey_limestone(
            b.clayey_kg,
            [
                b.clayey_calcite,
                b.clayey_quartz,
                b.clayey_kaolinite,
                b.clayey_hematite,
            ],
            "cer1b2-standard-clayey-limestone",
            elements,
        )?,
        quicklime(
            b.quicklime_kg,
            b.quicklime_burn_k,
            "cer1b2-standard-quicklime",
            elements,
        )?,
        dry_hydrate(b.hydrate_kg, "cer1b2-standard-hydrate", elements)?,
        sand(b.sand_kg, "cer1b2-standard-sand", elements)?,
        water(b.water_kg, "cer1b2-standard-water", elements)?,
    ])
}
