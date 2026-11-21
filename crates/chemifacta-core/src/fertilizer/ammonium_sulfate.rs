//! ACID2b Decision 4: Ammonium sulfate (`(NH4)2SO4`, mascagnite) from
//! coal-carbonization ammonia liquor (`material.retort_liquor`) or recycled
//! mother liquor and sulfuric acid — neutralization, ammonia volatilization
//! loss, evaporation, crystallization and saturated mother liquor separation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    Amounts, Error, MATERIAL_AMMONIUM_SULFATE, MATERIAL_MOTHER_LIQUOR, MATERIAL_RETORT_LIQUOR,
    MATERIAL_SULFURIC_ACID, add, check_conservation, enthalpy_298, fm, params::params,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AmmoniumSulfateSettings {
    /// Share of liquid water evaporated to concentrate the solution before
    /// cooling/crystallization, in `[0, maximum_evaporate_share]`.
    pub evaporate_water_share: f64,
    /// Temperature at which crystals are separated from the saturated mother
    /// liquor, K (`273.15..=373.15 K`).
    pub crystallization_temperature_k: f64,
    /// Number of transfer units (NTU > 0) of the ammonia-acid saturator /
    /// absorber contact.
    pub contact_ntu: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmmoniumSulfateResult {
    /// Separated crystalline ammonium sulfate lot
    /// (`material.ammonium_sulfate_crystal`), `None` if the solution remained
    /// undersaturated.
    pub crystals: Option<Lot>,
    /// Remaining saturated (or undersaturated) aqueous mother liquor
    /// (`material.ammonium_sulfate_mother_liquor`).
    pub mother_liquor: Lot,
    /// Off-gas evolved during neutralization and evaporation (`NH3`, `H2O`),
    /// mol.
    pub off_gas_mol: BTreeMap<String, f64>,
    pub crystallized_mol: f64,
    pub crystallized_kg: f64,
    pub dissolved_ammonium_sulfate_mol: f64,
    pub volatilized_nh3_mol: f64,
    pub evaporated_water_mol: f64,
    pub crystal_nitrogen_mass_fraction: f64,
    /// Standard enthalpy change at 298.15 K for crystallization of
    /// `(NH4)2SO4(s)` and water vaporization (USGS B2131), J.
    pub evaluated_heat_298_j: f64,
}

/// Mix an ammonia liquor lot with a recycled mother liquor lot into a single
/// feed lot before neutralization/crystallization.
pub fn combine_ammonia_feeds(
    first: &Lot,
    second: &Lot,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    first.validate(elements)?;
    second.validate(elements)?;
    for lot in [first, second] {
        if lot.material != MATERIAL_RETORT_LIQUOR && lot.material != MATERIAL_MOTHER_LIQUOR {
            return Err(Error::Input(
                "only ammonia liquor and ammonium sulfate mother liquor can be combined",
            ));
        }
    }
    let a = Amounts::of(first)?.plus(&Amounts::of(second)?);
    let combined = a.lot(MATERIAL_RETORT_LIQUOR, &first.origin);
    check_conservation(
        &[first, second],
        &[&combined],
        &BTreeMap::new(),
        "combine ammonia feeds",
        elements,
    )?;
    Ok(combined)
}

/// Neutralize an ammonia liquor (or mother liquor) lot with sulfuric acid,
/// evaporate `evaporate_water_share` of the water, and crystallize ammonium
/// sulfate at `crystallization_temperature_k`.
pub fn crystallize_ammonium_sulfate(
    liquor: &Lot,
    sulfuric_acid: &Lot,
    settings: AmmoniumSulfateSettings,
    elements: &ElementTable,
) -> Result<AmmoniumSulfateResult, Error> {
    let p = &params()?.ammonium_sulfate;
    if !(settings.evaporate_water_share.is_finite()
        && (0.0..=p.maximum_evaporate_share).contains(&settings.evaporate_water_share))
    {
        return Err(Error::Range(
            "water evaporation share outside the allowed range [0, 0.98]",
        ));
    }
    if !(settings.crystallization_temperature_k.is_finite()
        && settings.crystallization_temperature_k >= p.minimum_k
        && settings.crystallization_temperature_k <= p.maximum_k)
    {
        return Err(Error::Range(
            "crystallization temperature outside the liquid water range [273.15, 373.15] K",
        ));
    }
    if !(settings.contact_ntu.is_finite() && settings.contact_ntu > 0.0) {
        return Err(Error::Input("saturator contact NTU must be positive"));
    }
    liquor.validate(elements)?;
    sulfuric_acid.validate(elements)?;
    if liquor.material != MATERIAL_RETORT_LIQUOR && liquor.material != MATERIAL_MOTHER_LIQUOR {
        return Err(Error::Input(
            "feed must be ammonia liquor (retort liquor) or ammonium sulfate mother liquor",
        ));
    }
    if sulfuric_acid.material != MATERIAL_SULFURIC_ACID {
        return Err(Error::Input("neutralization requires a sulfuric acid lot"));
    }
    let l_in = Amounts::of(liquor)?;
    let a_in = Amounts::of(sulfuric_acid)?;
    if l_in.nh3_aq + l_in.nh4_plus + l_in.mascagnite <= 0.0 {
        return Err(Error::Input("liquor contains no ammonia or ammonium"));
    }
    if l_in.water + a_in.water <= 0.0 {
        return Err(Error::Input("crystallization requires liquid water"));
    }

    let mut tot = l_in.plus(&a_in);
    // Dissolve any pre-existing mascagnite or salammoniac crystals and
    // dissociate added H2SO4(l) into 2 H+(aq) + SO4^2-(aq).
    if tot.mascagnite > 0.0 {
        tot.nh4_plus += 2.0 * tot.mascagnite;
        tot.so4_2minus += tot.mascagnite;
        tot.mascagnite = 0.0;
    }
    if tot.salammoniac > 0.0 {
        tot.nh4_plus += tot.salammoniac;
        tot.cl_minus += tot.salammoniac;
        tot.salammoniac = 0.0;
    }
    if tot.sulfuric_acid > 0.0 {
        tot.h_plus += 2.0 * tot.sulfuric_acid;
        tot.so4_2minus += tot.sulfuric_acid;
        tot.sulfuric_acid = 0.0;
    }

    // Saturator contact and acid-base neutralization:
    // NH3(aq) + H+(aq) -> NH4+(aq).
    let capture_eta = 1.0 - (-settings.contact_ntu).exp();
    let capturable_nh3 = tot.nh3_aq * capture_eta;
    let neutralized_nh3 = capturable_nh3.min(tot.h_plus);
    tot.nh3_aq -= neutralized_nh3;
    tot.h_plus -= neutralized_nh3;
    tot.nh4_plus += neutralized_nh3;

    // Any uncaptured NH3 (from finite contact NTU) plus a share of
    // unneutralized free NH3 (when H2SO4 is deficient) volatilizes as NH3(g)
    // during heating and evaporation.
    let uncaptured_nh3 = (l_in.nh3_aq - capturable_nh3).max(0.0);
    let unneutralized_captured = (capturable_nh3 - neutralized_nh3).max(0.0);
    let evap_vol_share = p.base_unneutralized_volatilization_share
        + (1.0 - p.base_unneutralized_volatilization_share) * settings.evaporate_water_share;
    let volatilized_nh3 =
        (uncaptured_nh3 + unneutralized_captured * evap_vol_share).min(tot.nh3_aq);
    tot.nh3_aq = (tot.nh3_aq - volatilized_nh3).max(0.0);

    // Water evaporation.
    let evaporated_water = tot.water * settings.evaporate_water_share;
    tot.water = (tot.water - evaporated_water).max(0.0);

    let mut off_gas_mol = BTreeMap::new();
    if volatilized_nh3 > 0.0 {
        add(&mut off_gas_mol, "NH3", volatilized_nh3);
    }
    if evaporated_water > 0.0 {
        add(&mut off_gas_mol, "H2O", evaporated_water);
    }

    // Crystallization of (NH4)2SO4(s) above saturation in the remaining
    // mother-liquor water.
    let h2o_m = fm("H2O", elements)?;
    let as_m = fm("(NH4)2SO4", elements)?;
    let remaining_water_kg = tot.water * h2o_m;
    let max_dissolved_as_kg =
        p.solubility_kg_per_kg_water(settings.crystallization_temperature_k) * remaining_water_kg;
    let max_dissolved_as_mol = max_dissolved_as_kg / as_m;

    // Available ammonium sulfate ion pairs in solution (accounting for any
    // chloride that pairs with ammonium in the mother liquor).
    let available_as_mol = ((tot.nh4_plus - tot.cl_minus).max(0.0) / 2.0).min(tot.so4_2minus);
    let dissolved_as_mol = available_as_mol.min(max_dissolved_as_mol);
    let crystallized_mol = (available_as_mol - dissolved_as_mol).max(0.0);

    tot.nh4_plus = (tot.nh4_plus - 2.0 * crystallized_mol).max(0.0);
    tot.so4_2minus = (tot.so4_2minus - crystallized_mol).max(0.0);

    let crystals = if crystallized_mol > 0.0 {
        let c = Amounts {
            mascagnite: crystallized_mol,
            ..Amounts::default()
        };
        Some(c.lot(MATERIAL_AMMONIUM_SULFATE, &liquor.origin))
    } else {
        None
    };
    let mother_liquor = tot.lot(MATERIAL_MOTHER_LIQUOR, &liquor.origin);

    let mut after_lots: Vec<&Lot> = vec![&mother_liquor];
    if let Some(c) = &crystals {
        after_lots.push(c);
    }
    check_conservation(
        &[liquor, sulfuric_acid],
        &after_lots,
        &off_gas_mol,
        "ammonium sulfate crystallization",
        elements,
    )?;

    let crystallized_kg = crystallized_mol * as_m;
    let n_m = fm("N", elements)?;
    let crystal_nitrogen_mass_fraction = if crystallized_kg > 0.0 {
        (2.0 * crystallized_mol * n_m) / crystallized_kg
    } else {
        0.0
    };

    let h = enthalpy_298()?;
    let d_cryst = h.mascagnite - 2.0 * h.ammonium_ion_aq - h.sulfate_ion_aq;
    let evaluated_heat_298_j =
        crystallized_mol * d_cryst + evaporated_water * h.water_vaporization();

    Ok(AmmoniumSulfateResult {
        crystals,
        mother_liquor,
        off_gas_mol,
        crystallized_mol,
        crystallized_kg,
        dissolved_ammonium_sulfate_mol: dissolved_as_mol,
        volatilized_nh3_mol: volatilized_nh3,
        evaporated_water_mol: evaporated_water,
        crystal_nitrogen_mass_fraction,
        evaluated_heat_298_j,
    })
}

pub fn crystallize_ammonium_sulfate_seconds() -> Result<f64, Error> {
    Ok(params()?.ammonium_sulfate.crystallize_s)
}
