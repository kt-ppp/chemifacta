//! Bench analyses of the diaphragm cell and the chamber (Sutton 1896):
//!
//! - catholyte: the weighed sample made up to a flask; caustic soda in one
//!   aliquot with normal acid (section 17), salt in another, neutralised, with
//!   decinormal silver nitrate and chromate (Mohr). Chlorate gives no
//!   precipitate;
//! - bleaching powder: the weighed sample rubbed with water and made up to a
//!   litre; an aliquot with potassium iodide and acetic acid, and the iodine
//!   titrated with decinormal thiosulphate and starch (Bunsen's method,
//!   section 55). With acetic acid chlorate does not count, so the result is
//!   the available chlorine;
//! - gas: the holder's volume is read and a sample taken into a burette; the
//!   chlorine is absorbed (potassium iodide), then carbon dioxide (caustic
//!   potash), then oxygen (alkaline pyrogallol); what is left is looked at
//!   with a flame. Water vapour condenses before the reading [simplification:
//!   ideal gases, complete and selective absorption].
//!
//! The `_from_readings` functions use only what was read, so the result carries
//! the readings' errors. The reagents are made up and plentiful and are not
//! stocks.

use serde::{Deserialize, Serialize};

use super::{
    CHLORINE_RECORD, CO2_RECORD, H2_GAS_RECORD, O2_GAS_RECORD, STEAM_RECORD,
    bleach::LimeCharge,
    liquor::Liquor,
    params::{molar_mass, params},
};
use crate::{
    electro::{
        ATMOSPHERIC_PRESSURE_PA, Error, FARADAY_C_PER_MOL, NITROGEN_RECORD,
        conductivity::sodium_solution_volume_m3, gas_volume_dry_m3,
    },
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

fn check_sample(sample_kg: f64) -> Result<(), Error> {
    let b = params()?.bench;
    if sample_kg.is_finite() && (b.minimum_sample_kg..=b.maximum_sample_kg).contains(&sample_kg) {
        Ok(())
    } else {
        Err(Error::Range("sample outside the 1-50 g of the titrations"))
    }
}

/// Burette volumes of the two catholyte titrations, L.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CatholyteTitration {
    pub sample_kg: f64,
    /// Normal acid used by the alkali aliquot.
    pub acid_l: f64,
    /// Decinormal silver nitrate used by the chloride aliquot.
    pub silver_nitrate_l: f64,
}

/// Titrate a whole weighed sample of a sodium chloride-hydroxide liquor.
pub fn titrate_catholyte(
    sample: &Lot,
    elements: &ElementTable,
) -> Result<CatholyteTitration, Error> {
    let sample_kg = sample.mass_kg(elements)?;
    check_sample(sample_kg)?;
    let (l, sludge) = Liquor::from_lot(sample, elements)?;
    if !sludge.is_empty() {
        return Err(Error::Input("filter the sample before titrating"));
    }
    if l.water_mol <= 0.0 {
        return Err(Error::Input("the catholyte titrations need a liquor"));
    }
    let b = params()?.bench;
    let alkali = l.oh_mol * b.alkali_aliquot_l / b.alkali_flask_l;
    // The undissolved salt goes into solution in the flask.
    let chloride = (l.cl_mol + l.salt_solid_mol) * b.chloride_aliquot_l / b.alkali_flask_l;
    Ok(CatholyteTitration {
        sample_kg,
        acid_l: alkali / b.standard_acid_mol_per_l,
        silver_nitrate_l: chloride / b.silver_nitrate_mol_per_l,
    })
}

/// NaOH mass fraction from the weighed sample and the acid burette reading.
pub fn sodium_hydroxide_fraction_from_readings(sample_kg: f64, acid_l: f64) -> Result<f64, Error> {
    let b = params()?.bench;
    let mol = acid_l * b.standard_acid_mol_per_l * b.alkali_flask_l / b.alkali_aliquot_l;
    Ok(mol * molar_mass("NaOH")? / sample_kg)
}

/// NaCl mass fraction from the weighed sample and the silver nitrate reading.
pub fn sodium_chloride_fraction_from_readings(
    sample_kg: f64,
    silver_nitrate_l: f64,
) -> Result<f64, Error> {
    let b = params()?.bench;
    let mol =
        silver_nitrate_l * b.silver_nitrate_mol_per_l * b.alkali_flask_l / b.chloride_aliquot_l;
    Ok(mol * molar_mass("NaCl")? / sample_kg)
}

/// ELEC2c [推算]: bench temperature at which the screen's volume
/// concentrations are stated, K.
pub const CONCENTRATION_TEMPERATURE_K: f64 = 298.15;

/// ELEC2c [推算]: NaOH (mol/L) and NaCl (g/L) of a liquor at 25 C from the
/// two mass fractions read by the titrations. The volume is that of Na+, Cl-
/// and OH- in the rest taken as water, with the PHREEQC molar volumes used by
/// the diaphragm cell; chlorate is not read and counts as water
/// [simplification].
pub fn catholyte_concentrations_from_readings(
    naoh_fraction: f64,
    nacl_fraction: f64,
) -> Result<(f64, f64), Error> {
    let (w1, w2) = (naoh_fraction, nacl_fraction);
    let water_kg = 1.0 - w1 - w2;
    if !(w1.is_finite() && w2.is_finite() && w1 >= 0.0 && w2 >= 0.0 && water_kg > 0.0) {
        return Err(Error::Input("mass fractions out of range"));
    }
    // Per kg of liquor.
    let hydroxide = w1 / molar_mass("NaOH")?;
    let chloride = w2 / molar_mass("NaCl")?;
    let litres = 1000.0
        * sodium_solution_volume_m3(
            water_kg,
            hydroxide + chloride,
            chloride,
            hydroxide,
            0.0,
            CONCENTRATION_TEMPERATURE_K,
            ATMOSPHERIC_PRESSURE_PA,
        )?;
    Ok((hydroxide / litres, 1000.0 * w2 / litres))
}

/// ELEC2c: cathode current efficiency from readings: the caustic soda in the
/// whole weighed catholyte over that of the charge the ammeter and the clock
/// counted. The catholyte must have been charged without caustic soda.
pub fn current_efficiency_from_readings(
    naoh_fraction: f64,
    catholyte_kg: f64,
    charge_c: f64,
) -> Result<f64, Error> {
    if !(naoh_fraction.is_finite() && catholyte_kg > 0.0 && charge_c > 0.0) {
        return Err(Error::Input(
            "current efficiency needs a weighing and a charge",
        ));
    }
    Ok(naoh_fraction * catholyte_kg / molar_mass("NaOH")? / (charge_c / FARADAY_C_PER_MOL))
}

/// Burette volume of the bleaching powder titration, L.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BleachTitration {
    pub sample_kg: f64,
    pub thiosulfate_l: f64,
}

/// Bunsen's iodine method on a whole weighed sample.
pub fn titrate_bleach(sample: &Lot, elements: &ElementTable) -> Result<BleachTitration, Error> {
    let sample_kg = sample.mass_kg(elements)?;
    check_sample(sample_kg)?;
    let c = LimeCharge::from_lot(sample, elements)?;
    let b = params()?.bench;
    // CaCl(OCl) -> I2, and each I2 takes two thiosulphate.
    let thio = 2.0 * c.hypochlorite_mol * b.bleach_aliquot_l / b.bleach_flask_l;
    Ok(BleachTitration {
        sample_kg,
        thiosulfate_l: thio / b.thiosulfate_mol_per_l,
    })
}

/// Available chlorine (mass fraction) from the weighed sample and the
/// thiosulphate reading: one thiosulphate is one equivalent, half a Cl2.
pub fn available_chlorine_from_readings(sample_kg: f64, thiosulfate_l: f64) -> Result<f64, Error> {
    let b = params()?.bench;
    let equivalents =
        thiosulfate_l * b.thiosulfate_mol_per_l * b.bleach_flask_l / b.bleach_aliquot_l;
    Ok(equivalents * 0.5 * molar_mass("Cl2")? / sample_kg)
}

/// True burette volumes of the gas analysis, m3 at the bench temperature.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GasAbsorption {
    /// Dry volume of the whole holder.
    pub holder_m3: f64,
    pub sample_m3: f64,
    pub after_chlorine_m3: f64,
    pub after_carbon_dioxide_m3: f64,
    pub after_oxygen_m3: f64,
    /// The residue takes fire (hydrogen).
    pub residue_burns: bool,
    /// Share of the holder taken as the sample.
    pub sample_share: f64,
}

/// Dry composition of a cell gas, mol: `[Cl2, CO2, O2, H2, N2]`.
fn dry_gas(lot: &Lot, elements: &ElementTable) -> Result<[f64; 5], Error> {
    lot.validate(elements)?;
    let mut g = [0.0; 5];
    for comp in &lot.components {
        let Component::Chemical {
            record,
            formula,
            phase,
            mol,
        } = comp
        else {
            return Err(Error::Input("not a cell gas"));
        };
        let i = match (record.as_str(), formula.as_str(), phase.as_str()) {
            (CHLORINE_RECORD, "Cl2", "g") => 0,
            (CO2_RECORD, "CO2", "g") => 1,
            (O2_GAS_RECORD, "O2", "g") => 2,
            (H2_GAS_RECORD, "H2", "g") => 3,
            (NITROGEN_RECORD, "N2", "g") => 4,
            (STEAM_RECORD, "H2O", "g") => continue,
            _ => return Err(Error::Input("not a cell gas")),
        };
        g[i] += mol;
    }
    if g.iter().sum::<f64>() <= 0.0 {
        return Err(Error::Input("the holder holds no gas"));
    }
    Ok(g)
}

pub fn analyse_gas(
    gas: &Lot,
    temperature_k: f64,
    pressure_pa: f64,
    elements: &ElementTable,
) -> Result<GasAbsorption, Error> {
    let g = dry_gas(gas, elements)?;
    let total: f64 = g.iter().sum();
    let holder_m3 = gas_volume_dry_m3(total, temperature_k, pressure_pa)?;
    let sample_m3 = params()?.bench.gas_sample_m3.min(holder_m3);
    let share = |x: f64| x / total;
    let after_chlorine_m3 = sample_m3 * (1.0 - share(g[0]));
    let after_carbon_dioxide_m3 = after_chlorine_m3 - sample_m3 * share(g[1]);
    let after_oxygen_m3 = (after_carbon_dioxide_m3 - sample_m3 * share(g[2])).max(0.0);
    let residue = g[3] + g[4];
    Ok(GasAbsorption {
        holder_m3,
        sample_m3,
        after_chlorine_m3,
        after_carbon_dioxide_m3,
        after_oxygen_m3,
        residue_burns: residue > 0.0 && g[3] / residue > 0.5,
        sample_share: sample_m3 / holder_m3,
    })
}

/// Volume fractions of the dry sample `[Cl2, CO2, O2, rest]` from the four
/// burette readings.
pub fn gas_fractions_from_readings(
    sample_m3: f64,
    after_chlorine_m3: f64,
    after_carbon_dioxide_m3: f64,
    after_oxygen_m3: f64,
) -> [f64; 4] {
    [
        (sample_m3 - after_chlorine_m3) / sample_m3,
        (after_chlorine_m3 - after_carbon_dioxide_m3) / sample_m3,
        (after_carbon_dioxide_m3 - after_oxygen_m3) / sample_m3,
        after_oxygen_m3 / sample_m3,
    ]
}
