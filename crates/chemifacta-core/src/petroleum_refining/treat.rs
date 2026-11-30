//! The sulphuric acid and caustic soda treatment (Redwood II pp.41 and 44)
//! and the pressing of paraffin from chilled heavy oil (pp.44-45).
//!
//! The acid takes the tar of the unwashed distillate into its sludge and
//! leaves a little acid in the oil; the soda neutralizes it
//! (2 NaOH + H2SO4 -> Na2SO4 + 2 H2O) and leaves with the rest of the wash.
//! The dose is that of the sources, counted as H2SO4 and NaOH per litre of
//! oil, so that a weaker acid takes more of it [simplification].

use serde::{Deserialize, Serialize};

use super::{
    Class, Cut, Heat, PetroleumLot, REFERENCE_K, RefineError, audit, data, lamp, refused, require,
    totals,
};
use crate::{element::ElementTable, metallurgy::lot::species_molar_mass_formula};

pub const SLUDGE_RECORD: &str = "material.petroleum_acid_sludge";
pub const SPENT_SODA_RECORD: &str = "material.petroleum_spent_soda";
pub const SCALE_RECORD: &str = "material.paraffin_scale";
pub const PRESSED_RECORD: &str = "material.pressed_heavy_oil";

/// Litres of a United States gallon, for "ounces a gallon".
const FLUID_OUNCES_PER_GALLON: f64 = 128.0;

fn elements() -> Result<ElementTable, RefineError> {
    ElementTable::builtin().map_err(|e| RefineError::Data(e.to_string()))
}

fn molar(formula: &str, table: &ElementTable) -> Result<f64, RefineError> {
    species_molar_mass_formula(formula, table).map_err(|e| RefineError::Data(e.to_string()))
}

/// The acid doses the sources used, kg H2SO4 per litre of oil.
pub fn acid_dose_range() -> Result<[f64; 2], RefineError> {
    let source = &data::sourced()?.treatment;
    let s = &data::settings()?.treatment;
    // Litres of source acid per litre of oil -> kg H2SO4.
    let h2so4 = s.source_acid_specific_gravity * s.source_acid_mass_fraction;
    Ok([
        source.acid_volume_percent_low / 100.0 * h2so4,
        source.acid_fluid_ounces_per_gallon_high / FLUID_OUNCES_PER_GALLON * h2so4,
    ])
}

/// The soda doses the sources used, kg NaOH per litre of oil.
pub fn soda_dose_range() -> Result<[f64; 2], RefineError> {
    let source = &data::sourced()?.treatment;
    let s = &data::settings()?.treatment;
    let naoh = s.soda_specific_gravity * s.soda_mass_fraction;
    Ok([
        source.soda_volume_percent_low / 100.0 * naoh,
        source.soda_volume_percent_high / 100.0 * naoh,
    ])
}

fn within(dose: f64, range: [f64; 2], tolerance: f64) -> bool {
    dose >= range[0] * (1.0 - tolerance) && dose <= range[1] * (1.0 + tolerance)
}

fn chemicals_only(lot: &PetroleumLot, allowed: &[&str]) -> bool {
    lot.parts.is_empty()
        && !lot.chemicals_kg.is_empty()
        && lot
            .chemicals_kg
            .keys()
            .all(|f| allowed.contains(&f.as_str()))
}

/// An oil to be treated: distillates only, nothing but the acid left in it.
fn distillate(oil: &PetroleumLot) -> Result<(), RefineError> {
    require(!oil.parts.is_empty(), "not_oil")?;
    require(
        oil.parts.iter().all(|p| p.cut.is_distillable()),
        "not_distillate",
    )?;
    require(oil.chemicals_kg.keys().all(|f| f == "H2SO4"), "not_oil")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcidWash {
    pub oil: PetroleumLot,
    pub sludge: PetroleumLot,
    /// What is left of the acid charge.
    pub acid_left: PetroleumLot,
}

/// Treat `oil` with `acid_kg` of `acid`.
pub fn wash_acid(
    oil: &PetroleumLot,
    acid: &PetroleumLot,
    acid_kg: f64,
) -> Result<AcidWash, RefineError> {
    let s = &data::settings()?.treatment;
    distillate(oil)?;
    require(oil.chemical_kg("H2SO4") == 0.0, "already_acid_washed")?;
    require(oil.class_kg(Class::Tar) > 0.0, "nothing_to_wash")?;
    require(
        chemicals_only(acid, &["H2SO4", "H2O"]) && acid.chemical_kg("H2SO4") > 0.0,
        "not_acid",
    )?;
    let strength = acid.chemical_kg("H2SO4") / acid.mass_kg();
    require(strength >= s.minimum_acid_mass_fraction - 1e-9, "acid_weak")?;
    let (used, acid_left) = acid.take_kg(acid_kg)?;
    let dose = used.chemical_kg("H2SO4") / lamp::volume_l(oil)?;
    require(
        within(dose, acid_dose_range()?, s.dose_tolerance),
        "acid_dose",
    )?;

    let mut washed = PetroleumLot::new(&oil.record);
    let mut sludge = PetroleumLot::new(SLUDGE_RECORD);
    for part in &oil.parts {
        if part.class == Class::Tar {
            sludge.add_part(part.clone());
        } else {
            washed.add_part(part.clone());
        }
    }
    require(!washed.is_empty(), "nothing_to_wash")?;
    let residual = used.chemical_kg("H2SO4") * s.residual_acid_share;
    washed.add_chemical("H2SO4", residual);
    sludge.add_chemical("H2SO4", used.chemical_kg("H2SO4") - residual);
    sludge.add_chemical("H2O", used.chemical_kg("H2O"));
    let table = elements()?;
    audit(
        &totals(&[oil, &used], &[], &table)?,
        &totals(&[&washed, &sludge], &[], &table)?,
    )?;
    Ok(AcidWash {
        oil: washed,
        sludge,
        acid_left,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SodaWash {
    pub oil: PetroleumLot,
    pub spent: PetroleumLot,
    pub soda_left: PetroleumLot,
}

/// Neutralize the acid left in `oil` with `soda_kg` of caustic soda wash.
pub fn wash_soda(
    oil: &PetroleumLot,
    soda: &PetroleumLot,
    soda_kg: f64,
) -> Result<SodaWash, RefineError> {
    let s = &data::settings()?.treatment;
    distillate(oil)?;
    if oil.chemical_kg("H2SO4") == 0.0 {
        return refused(if oil.class_kg(Class::Tar) > 0.0 {
            "acid_first"
        } else {
            "not_sour"
        });
    }
    require(
        chemicals_only(soda, &["NaOH", "H2O"]) && soda.chemical_kg("NaOH") > 0.0,
        "not_soda",
    )?;
    let (used, soda_left) = soda.take_kg(soda_kg)?;
    let dose = used.chemical_kg("NaOH") / lamp::volume_l(oil)?;
    require(
        within(dose, soda_dose_range()?, s.dose_tolerance),
        "soda_dose",
    )?;
    let table = elements()?;
    let acid_mol = oil.chemical_kg("H2SO4") / molar("H2SO4", &table)?;
    let soda_used = 2.0 * acid_mol * molar("NaOH", &table)?;
    require(soda_used <= used.chemical_kg("NaOH"), "soda_short")?;

    let mut washed = oil.clone();
    washed.chemicals_kg.clear();
    let mut spent = PetroleumLot::new(SPENT_SODA_RECORD);
    spent.add_chemical("NaOH", used.chemical_kg("NaOH") - soda_used);
    spent.add_chemical("Na2SO4", acid_mol * molar("Na2SO4", &table)?);
    spent.add_chemical(
        "H2O",
        used.chemical_kg("H2O") + 2.0 * acid_mol * molar("H2O", &table)?,
    );
    audit(
        &totals(&[oil, &used], &[], &table)?,
        &totals(&[&washed, &spent], &[], &table)?,
    )?;
    Ok(SodaWash {
        oil: washed,
        spent,
        soda_left,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pressing {
    pub scale: PetroleumLot,
    pub oil: PetroleumLot,
    pub heat: Heat,
}

/// The sourced chilling temperature, K.
pub fn chill_temperature_k() -> Result<f64, RefineError> {
    let f = data::sourced()?.wax.chill_temperature_f;
    Ok((f - 32.0) * 5.0 / 9.0 + 273.15)
}

/// Chill heavy oil a week at `temperature_k` and press its paraffin out.
pub fn press(oil: &PetroleumLot, temperature_k: f64) -> Result<Pressing, RefineError> {
    let s = data::settings()?;
    require(
        temperature_k.is_finite()
            && (temperature_k - chill_temperature_k()?).abs() <= s.press.temperature_tolerance_k,
        "press_temperature",
    )?;
    // PET1e: no record of pressing the paraffin of cracked heavy oil.
    require(
        !oil.parts
            .iter()
            .any(|p| p.cracked && matches!(p.cut, Cut::Heavy | Cut::Residue)),
        "cracked_wax",
    )?;
    require(
        !oil.parts.is_empty() && oil.parts.iter().all(|p| p.cut == Cut::Heavy),
        "not_wax_stock",
    )?;
    require(oil.chemicals_kg.keys().all(|f| f == "H2SO4"), "not_oil")?;
    require(oil.class_kg(Class::Wax) > 0.0, "no_wax")?;
    let mut scale = PetroleumLot::new(SCALE_RECORD);
    let mut pressed = PetroleumLot::new(PRESSED_RECORD);
    for part in &oil.parts {
        if part.class == Class::Wax {
            scale.add_part(part.clone());
        } else {
            pressed.add_part(part.clone());
        }
    }
    require(!pressed.is_empty(), "not_wax_stock")?;
    for (formula, &kg) in &oil.chemicals_kg {
        pressed.add_chemical(formula, kg);
    }
    let cooling = oil.mass_kg()
        * 1000.0
        * s.heat.oil_heat_capacity_kj_per_kg_k
        * (REFERENCE_K - temperature_k)
        + scale.mass_kg() * 1000.0 * s.heat.wax_latent_kj_per_kg;
    let table = elements()?;
    audit(
        &totals(&[oil], &[], &table)?,
        &totals(&[&scale, &pressed], &[], &table)?,
    )?;
    Ok(Pressing {
        scale,
        oil: pressed,
        heat: Heat {
            cooling_j: cooling,
            ..Heat::default()
        },
    })
}

/// Bench time of each treatment, s.
pub fn acid_seconds() -> Result<f64, RefineError> {
    Ok(data::sourced()?.treatment.acid_hours * 3600.0)
}
pub fn soda_seconds() -> Result<f64, RefineError> {
    Ok(data::sourced()?.treatment.soda_hours * 3600.0)
}
pub fn press_seconds() -> Result<f64, RefineError> {
    Ok(data::sourced()?.wax.chill_days * 86_400.0 + data::settings()?.time.press_s)
}
