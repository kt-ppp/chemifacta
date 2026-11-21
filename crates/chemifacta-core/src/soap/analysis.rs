//! Titrations of fats and soaps (FAT1 decision 6). Saponification value
//! (Koettstorfer 1879): the sample boiled with a measured excess of
//! alcoholic potash, the excess titrated back with acid to phenolphthalein,
//! a blank beside it; mg KOH per g. Acid value: the free acid titrated with
//! alkali to phenolphthalein. Free alkali: the hydroxide and carbonate
//! titrated with acid. The boil with potash takes every bound chain and free
//! acid [simplification: the method's excess and boil are taken as
//! sufficient]; the reagents are standardized and do not enter the bench's
//! stocks; the sample leaves the bench. Readings are the burette volumes;
//! values are computed from the readings only (`*_from_readings`).

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{Amounts, Error, molar, params::params, total};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    Saponification,
    Acid,
    FreeAlkali,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Titration {
    pub method: Method,
    pub sample_kg: f64,
    /// Titrant to the end point, m3 (before the burette's reading error).
    pub titre_m3: f64,
    /// The blank (saponification value only), m3.
    pub blank_m3: Option<f64>,
    /// The end point was already passed before any titrant: no alkali left
    /// after the boil (saponification), pink at once (acid value: the
    /// sample is alkaline) or colourless at once (free alkali: none).
    pub at_once: bool,
    pub titrant_mol_per_m3: f64,
    /// The true value, mg KOH per g (free alkali: as KOH too); backend only.
    pub value_mg_koh_per_g: f64,
}

/// Titrate `sample` (all of it) by `method`.
pub fn titrate(sample: &Lot, method: Method, elements: &ElementTable) -> Result<Titration, Error> {
    let p = &params()?.analysis;
    let a = Amounts::of(sample, elements)?;
    let sample_kg = sample.mass_kg(elements)?;
    if !(p.minimum_sample_kg..=p.maximum_sample_kg).contains(&sample_kg) {
        return Err(Error::Input("sample outside the titration's measure"));
    }
    let base = a.phenolphthalein_base();
    let acids = a.phenolphthalein_acid();
    let koh = koh_mg_per_mol(elements)?;
    let per_g = |mol: f64| mol * koh / (sample_kg * 1e3);
    Ok(match method {
        Method::Saponification => {
            let charged = p.potash_mol_per_m3 * p.potash_m3;
            let consumed = total(&a.acyl) + acids - base;
            let left = charged - consumed;
            Titration {
                method,
                sample_kg,
                titre_m3: left.max(0.0) / p.back_acid_mol_per_m3,
                blank_m3: Some(charged / p.back_acid_mol_per_m3),
                at_once: left <= 0.0,
                titrant_mol_per_m3: p.back_acid_mol_per_m3,
                value_mg_koh_per_g: per_g(consumed),
            }
        }
        Method::Acid => {
            let n = acids - base;
            Titration {
                method,
                sample_kg,
                titre_m3: n.max(0.0) / p.acid_value_alkali_mol_per_m3,
                blank_m3: None,
                at_once: n <= 0.0,
                titrant_mol_per_m3: p.acid_value_alkali_mol_per_m3,
                value_mg_koh_per_g: per_g(n),
            }
        }
        Method::FreeAlkali => {
            let n = base - acids;
            Titration {
                method,
                sample_kg,
                titre_m3: n.max(0.0) / p.free_alkali_acid_mol_per_m3,
                blank_m3: None,
                at_once: n <= 0.0,
                titrant_mol_per_m3: p.free_alkali_acid_mol_per_m3,
                value_mg_koh_per_g: per_g(n),
            }
        }
    })
}

/// Time a titration needs (the potash boil for a saponification value), s.
pub fn titrate_seconds(method: Method) -> Result<f64, Error> {
    let p = &params()?.analysis;
    Ok(match method {
        Method::Saponification => p.reflux_s + p.titration_s,
        Method::Acid | Method::FreeAlkali => p.titration_s,
    })
}

pub fn koh_mg_per_mol(elements: &ElementTable) -> Result<f64, Error> {
    Ok(molar("KOH", elements)? * 1e6)
}

pub fn naoh_kg_per_mol(elements: &ElementTable) -> Result<f64, Error> {
    molar("NaOH", elements)
}

/// Saponification value from the readings: (blank - titre) of the back
/// acid, mg KOH per g of the weighed sample.
pub fn saponification_value_from_readings(
    blank_m3: f64,
    titre_m3: f64,
    sample_kg: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    let c = params()?.analysis.back_acid_mol_per_m3;
    readings_value(blank_m3 - titre_m3, c, sample_kg, elements)
}

/// Acid value from the reading, mg KOH per g.
pub fn acid_value_from_reading(
    titre_m3: f64,
    sample_kg: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    let c = params()?.analysis.acid_value_alkali_mol_per_m3;
    readings_value(titre_m3, c, sample_kg, elements)
}

/// Free alkali from the reading, as NaOH, mass fraction of the sample.
pub fn free_alkali_from_reading(
    titre_m3: f64,
    sample_kg: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    let c = params()?.analysis.free_alkali_acid_mol_per_m3;
    if !(titre_m3.is_finite() && sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("readings"));
    }
    Ok(titre_m3 * c * molar("NaOH", elements)? / sample_kg)
}

fn readings_value(
    volume_m3: f64,
    c: f64,
    sample_kg: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    if !(volume_m3.is_finite() && sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("readings"));
    }
    // mg KOH per g of sample.
    Ok(volume_m3 * c * koh_mg_per_mol(elements)? / (sample_kg * 1e3))
}
