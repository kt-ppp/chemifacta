//! CER1b-1 lots of the glass bench: river sand, soda ash, limestone, cullet,
//! and the batch they are weighed into (CER1a decision 1: experimental lots
//! first; mining, washing and sorting come with industrialization).

use crate::{
    element::ElementTable,
    metallurgy::{
        lot::{
            ASH_COMPONENT_OXIDES, Component, Lot, species_molar_mass, species_molar_mass_formula,
        },
        thermo::Species,
    },
};

use super::{
    Error,
    model::{GLASS_PHASE, MATERIAL_BATCH, MATERIAL_GLASS},
    params::params,
};

pub const MATERIAL_SAND: &str = "material.river_sand";
pub const MATERIAL_SODA_ASH: &str = "material.soda_ash";
pub const MATERIAL_LIMESTONE: &str = "material.limestone_ore";

fn positive(kg: f64) -> Result<(), Error> {
    if kg.is_finite() && kg > 0.0 {
        Ok(())
    } else {
        Err(Error::Input("lot mass must be positive"))
    }
}

fn phase(species: Species, kg: f64, elements: &ElementTable) -> Result<Component, Error> {
    Ok(Component::Phase {
        species,
        mol: kg / species_molar_mass(species, elements)?,
    })
}

/// River sand of `kg`: quartz, kaolinite and hematite by mass fraction
/// (summing to 1). Components with a zero share are left out.
pub fn river_sand(
    kg: f64,
    fractions: [f64; 3],
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    if fractions.iter().any(|x| !(x.is_finite() && *x >= 0.0))
        || (fractions.iter().sum::<f64>() - 1.0).abs() > 1e-9
    {
        return Err(Error::Input(
            "sand fractions must be nonnegative and sum to 1",
        ));
    }
    let mut components = Vec::new();
    for (species, x) in [Species::Quartz, Species::Kaolinite, Species::Hematite]
        .into_iter()
        .zip(fractions)
    {
        if x > 0.0 {
            components.push(phase(species, kg * x, elements)?);
        }
    }
    Ok(Lot::new(MATERIAL_SAND, origin, components))
}

/// Soda ash of `kg`: its Na2CO3 (the warehouse item counts that component).
pub fn soda_ash(kg: f64, origin: &str, elements: &ElementTable) -> Result<Lot, Error> {
    positive(kg)?;
    Ok(Lot::new(
        MATERIAL_SODA_ASH,
        origin,
        vec![Component::Chemical {
            record: "species.legacy_027".into(),
            formula: "Na2CO3".into(),
            phase: "s".into(),
            mol: kg / species_molar_mass_formula("Na2CO3", elements)?,
        }],
    ))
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
    let mut components = vec![phase(Species::Calcite, kg * calcite, elements)?];
    if calcite < 1.0 {
        components.push(phase(Species::Quartz, kg * (1.0 - calcite), elements)?);
    }
    Ok(Lot::new(MATERIAL_LIMESTONE, origin, components))
}

/// A glass (cullet) of `kg` from oxide mass fractions (formula, fraction),
/// summing to 1, on the oxide basis. It carries no melting history.
pub fn glass(
    kg: f64,
    fractions: &[(&str, f64)],
    origin: &str,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    positive(kg)?;
    if fractions.iter().any(|(_, x)| !(x.is_finite() && *x >= 0.0))
        || (fractions.iter().map(|(_, x)| x).sum::<f64>() - 1.0).abs() > 1e-9
    {
        return Err(Error::Input(
            "glass fractions must be nonnegative and sum to 1",
        ));
    }
    let mut components = Vec::new();
    for (formula, record) in ASH_COMPONENT_OXIDES {
        let x: f64 = fractions
            .iter()
            .filter(|(f, _)| *f == formula)
            .map(|(_, x)| x)
            .sum();
        if x > 0.0 {
            components.push(Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: GLASS_PHASE.into(),
                mol: kg * x / species_molar_mass_formula(formula, elements)?,
            });
        }
    }
    if fractions
        .iter()
        .any(|(f, _)| !ASH_COMPONENT_OXIDES.iter().any(|(x, _)| x == f))
    {
        return Err(Error::Input("not a glass oxide"));
    }
    Ok(Lot::new(MATERIAL_GLASS, origin, components))
}

/// Weigh `part` into a batch (a new one when `batch` is None): the
/// components are added (composition-preserving); the part's melting
/// history and analyses are dropped (a cullet is remelted).
pub fn add_to_batch(batch: Option<Lot>, part: Lot) -> Result<Lot, Error> {
    let mut part = part;
    part.material = MATERIAL_BATCH.into();
    part.glass = None;
    part.coal_analysis = None;
    part.wood_analysis = None;
    part.ash_analysis = None;
    match batch {
        None => {
            part.origin = "glass-batch".into();
            Ok(part)
        }
        Some(mut b) => {
            if b.material != MATERIAL_BATCH || b.glass.is_some() {
                return Err(Error::Input("weigh into an unfired batch"));
            }
            b.origin = "glass-batch".into();
            part.origin = b.origin.clone();
            b.merged(&part)
        }
    }
}

/// The standard glass bench's stocks [provisional]: sand, soda ash,
/// limestone and cullet (data/glass/glass.toml).
pub fn standard_stocks(elements: &ElementTable) -> Result<[Lot; 4], Error> {
    let b = &params()?.bench;
    Ok([
        river_sand(
            b.sand_kg,
            [b.sand_quartz, b.sand_kaolinite, b.sand_hematite],
            "cer1b1-standard-sand",
            elements,
        )?,
        soda_ash(b.soda_ash_kg, "cer1b1-standard-soda-ash", elements)?,
        limestone(
            b.limestone_kg,
            b.limestone_calcite,
            "cer1b1-standard-limestone",
            elements,
        )?,
        glass(
            b.cullet_kg,
            &[
                ("SiO2", b.cullet_sio2),
                ("Na2O", b.cullet_na2o),
                ("CaO", b.cullet_cao),
            ],
            "cer1b1-standard-cullet",
            elements,
        )?,
    ])
}
