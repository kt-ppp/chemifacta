//! ELEC2d: the first-generation cell house, per mole of electrons.
//!
//! Brine is fed into the cathode chamber and flows along it, growing stronger
//! until it is drawn off (plug flow, coordinator's decision 1 of 2026-11-29;
//! Allmand p.364 draws the liquor off when it has the strength). A parcel of
//! catholyte therefore goes through the course of one batch: crude brine of
//! 170 g/L to the draw-off strength. The template runs that batch on one
//! square metre at the design current density and temperature, then returns
//! the anode box to its starting state: it is fed solid salt and water, and
//! the chlorate (as NaClO3) and any acid or caustic gathered in it are drawn
//! off [simplification]. Everything is divided by the electrons passed, so a
//! works multiplies it by the charge of its day.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};

use super::{
    AnodeMaterial, DiaphragmCell,
    liquor::Liquor,
    lots,
    params::{inputs, params},
};
use crate::{
    electro::{ATMOSPHERIC_PRESSURE_PA, Error, FARADAY_C_PER_MOL},
    element::ElementTable,
};

pub const WORKS_SOURCE: &str = include_str!("../../../../../data/elec/chlor-alkali-works.toml");

/// Sizes and prices of the cell house and the chamber [provisional].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellHouseSettings {
    /// Diaphragm area of one cell, m2 (about 137 A at 150 A/m2).
    pub cell_area_m2: f64,
    pub minimum_draw_mol_per_l: f64,
    pub maximum_draw_mol_per_l: f64,
    /// Catholyte water of the template batch, kg per m2 (only sets the
    /// batch's length).
    pub template_water_kg_per_m2: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    classification: String,
    cell_house: CellHouseSettings,
}

pub fn settings() -> Result<&'static CellHouseSettings, Error> {
    static S: OnceLock<Result<CellHouseSettings, Error>> = OnceLock::new();
    S.get_or_init(|| {
        let f: File = toml::from_str(WORKS_SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let c = f.cell_house;
        if f.schema_version != 1
            || f.classification != "provisional"
            || !(c.cell_area_m2 > 0.0
                && c.template_water_kg_per_m2 > 0.0
                && 0.0 < c.minimum_draw_mol_per_l
                && c.minimum_draw_mol_per_l < c.maximum_draw_mol_per_l)
        {
            return Err(Error::Data("invalid cell house settings".into()));
        }
        Ok(c)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Current through one cell at the design current density, A.
pub fn cell_current_a() -> Result<f64, Error> {
    Ok(settings()?.cell_area_m2 * params()?.first_generation.current_density_a_per_m2)
}

/// Amounts per mole of electrons, mol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerFaraday {
    /// Salt fed to the cathode brine and the anode box.
    pub feed_salt: f64,
    pub feed_water: f64,
    /// The drawn catholyte.
    pub product: Liquor,
    pub h2: f64,
    pub cathode_steam: f64,
    pub cl2: f64,
    pub o2: f64,
    pub co2: f64,
    pub anode_steam: f64,
    /// Drawn off the anode box as NaClO3.
    pub chlorate_purge: f64,
    /// Acid and caustic drawn off the anode box (HCl, NaOH).
    pub acid_purge: f64,
    pub caustic_purge: f64,
    /// Anode used (C or Fe3O4), part of it as crumbs.
    pub anode_used: f64,
    pub sludge_carbon: f64,
    pub sludge_magnetite: f64,
    /// Direct current and heat to take out, J.
    pub electric_j: f64,
    pub heat_released_j: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellHouseTemplate {
    pub anode: AnodeMaterial,
    pub draw_mol_per_l: f64,
    pub current_density_a_per_m2: f64,
    pub temperature_k: f64,
    pub mean_voltage_v: f64,
    pub current_efficiency: f64,
    pub per_faraday: PerFaraday,
}

impl CellHouseTemplate {
    /// Direct current per kg of NaOH made, J/kg.
    pub fn electric_j_per_naoh_kg(&self) -> Result<f64, Error> {
        Ok(self.per_faraday.electric_j
            / (self.per_faraday.product.oh_mol * super::params::molar_mass("NaOH")?))
    }
}

/// Molality of a brine of `mol_per_l` at `temperature_k` (fixed point with
/// the liquor's volume).
fn brine_molality(mol_per_l: f64, temperature_k: f64) -> Result<f64, Error> {
    let mut m = mol_per_l;
    for _ in 0..20 {
        let litres = crate::electro::conductivity::sodium_solution_volume_m3(
            1.0,
            m,
            m,
            0.0,
            0.0,
            temperature_k,
            ATMOSPHERIC_PRESSURE_PA,
        )? * 1000.0;
        m = mol_per_l * litres;
    }
    Ok(m)
}

fn build(
    anode: AnodeMaterial,
    draw_mol_per_l: f64,
    elements: &ElementTable,
) -> Result<CellHouseTemplate, Error> {
    let s = settings()?;
    let g = params()?.first_generation;
    let t = g.temperature_k;
    let molar = super::params::molar_mass;
    let water_kg = s.template_water_kg_per_m2;
    let salt_molality = brine_molality(
        inputs()?.catholyte_salt_kg_per_m3 / (molar("NaCl")? * 1000.0),
        t,
    )?;
    let catholyte = lots::prepare_brine(
        &lots::water(water_kg)?,
        &lots::salt(water_kg * salt_molality * molar("NaCl")?)?,
        t,
        elements,
    )?;
    let anolyte =
        lots::prepare_brine(&lots::water(water_kg)?, &lots::salt(water_kg)?, t, elements)?;
    let anode_lot = match anode {
        AnodeMaterial::Carbon => lots::carbon_anode(water_kg * 5.0)?,
        AnodeMaterial::Magnetite => lots::magnetite_anode(water_kg * 10.0)?,
    };
    let mut cell = DiaphragmCell::new(
        &anode_lot,
        &lots::iron_cathode(water_kg)?,
        &catholyte,
        &anolyte,
        Some(&lots::salt(water_kg * 2.0)?),
        1.0,
        t,
        ATMOSPHERIC_PRESSURE_PA,
        elements,
    )?;
    let current = g.current_density_a_per_m2;
    // Saturate the anode box at the working temperature.
    cell.run(current, 0.0, t, elements)?;
    let start_anolyte = cell.anolyte.clone();
    let feed_catholyte = cell.catholyte.clone();
    let strength =
        |c: &DiaphragmCell| -> Result<f64, Error> { Ok(c.catholyte_state()?.hydroxide_mol_per_l) };
    let step = params()?.validity.max_substep_s;
    let mut reports = Vec::new();
    for i in 0.. {
        if i > 5000 {
            return Err(Error::Solve(
                "the cell house batch did not reach its strength",
            ));
        }
        let before = strength(&cell)?;
        let mut next = cell.clone();
        let r = next.run(current, step, t, elements)?;
        if r.stopped.is_some() {
            return Err(Error::Range(
                "the draw-off strength is outside the cell's range",
            ));
        }
        let after = strength(&next)?;
        if after >= draw_mol_per_l {
            // The last part of the step that reaches the strength.
            let share = ((draw_mol_per_l - before) / (after - before)).clamp(0.0, 1.0);
            reports.push(cell.run(current, step * share, t, elements)?);
            break;
        }
        cell = next;
        reports.push(r);
    }
    let sum = |f: &dyn Fn(&super::DiaphragmRunReport) -> f64| reports.iter().map(f).sum::<f64>();
    let electrons = sum(&|r| r.electrons_mol);
    if electrons <= 0.0 || !electrons.is_finite() {
        return Err(Error::Solve("the cell house batch passed no charge"));
    }
    let end = &cell.anolyte;
    let chlorate = end.chlorate_mol - start_anolyte.chlorate_mol;
    let acid = end.h_mol - start_anolyte.h_mol;
    let caustic = end.oh_mol - start_anolyte.oh_mol;
    // Salt and water that return the anode box to its start once the
    // chlorate, acid and caustic are drawn off.
    let anode_salt = start_anolyte.na_mol + start_anolyte.salt_solid_mol
        - (end.na_mol + end.salt_solid_mol - chlorate - caustic);
    let anode_water = start_anolyte.water_mol - end.water_mol;
    let brine_salt = feed_catholyte.na_mol + feed_catholyte.salt_solid_mol;
    let per = |x: f64| x / electrons;
    let product = &cell.catholyte;
    let per_faraday = PerFaraday {
        feed_salt: per(brine_salt + anode_salt),
        feed_water: per(feed_catholyte.water_mol + anode_water),
        product: Liquor {
            water_mol: per(product.water_mol),
            na_mol: per(product.na_mol),
            cl_mol: per(product.cl_mol),
            oh_mol: per(product.oh_mol),
            h_mol: per(product.h_mol),
            chlorate_mol: per(product.chlorate_mol),
            salt_solid_mol: per(product.salt_solid_mol),
        },
        h2: per(sum(&|r| r.h2_mol)),
        cathode_steam: per(sum(&|r| r.cathode_steam_mol)),
        cl2: per(sum(&|r| r.cl2_mol)),
        o2: per(sum(&|r| r.o2_mol)),
        co2: per(sum(&|r| r.co2_mol)),
        anode_steam: per(sum(&|r| r.anode_steam_mol)),
        chlorate_purge: per(chlorate),
        acid_purge: per(acid),
        caustic_purge: per(caustic),
        anode_used: per(sum(&|r| r.anode_used_mol)),
        sludge_carbon: per(cell.sludge.carbon_mol),
        sludge_magnetite: per(cell.sludge.magnetite_mol),
        electric_j: per(sum(&|r| r.electric_energy_j)),
        heat_released_j: per(sum(&|r| r.heat_released_j)),
    };
    let efficiency = per_faraday.product.oh_mol;
    Ok(CellHouseTemplate {
        anode,
        draw_mol_per_l,
        current_density_a_per_m2: current,
        temperature_k: t,
        mean_voltage_v: per_faraday.electric_j / FARADAY_C_PER_MOL,
        current_efficiency: efficiency,
        per_faraday,
    })
}

/// The cell house's template (cached; a pure function of its arguments and
/// the bundled data). The draw-off strength is rounded to 0.01 mol/L.
pub fn template(
    anode: AnodeMaterial,
    draw_mol_per_l: f64,
) -> Result<Arc<CellHouseTemplate>, Error> {
    let s = settings()?;
    if !(draw_mol_per_l.is_finite()
        && (s.minimum_draw_mol_per_l - 1e-9..=s.maximum_draw_mol_per_l + 1e-9)
            .contains(&draw_mol_per_l))
    {
        return Err(Error::Range("draw-off strength outside 1-2 mol/L"));
    }
    let hundredths = (draw_mol_per_l * 100.0).round() as u32;
    let key = (matches!(anode, AnodeMaterial::Magnetite), hundredths);
    type Cache = Mutex<BTreeMap<(bool, u32), Arc<CellHouseTemplate>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache
        .lock()
        .map_err(|_| Error::Solve("cell house cache"))?
        .get(&key)
    {
        return Ok(t.clone());
    }
    let elements = ElementTable::builtin().map_err(|e| Error::Data(e.to_string()))?;
    let t = Arc::new(build(anode, f64::from(hundredths) / 100.0, &elements)?);
    cache
        .lock()
        .map_err(|_| Error::Solve("cell house cache"))?
        .insert(key, t.clone());
    Ok(t)
}
