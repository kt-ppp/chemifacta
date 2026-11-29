//! ACID2b Decision 5: Analytical chemistry of acids and phosphorus
//! fertilizers:
//!
//! 1. **Gravimetric determination of phosphorus** (classic 19th-century
//!    magnesia-mixture method, weighed as anhydrous magnesium pyrophosphate
//!    `Mg2P2O7`):
//!    - **Extraction / digestion** (`extract_phosphorus`):
//!      - `ExtractionMode::Water`: leaches water-soluble phosphorus
//!        (`Ca(H2PO4)2·H2O` and aqueous phosphate) only.
//!      - `ExtractionMode::Citrate`: leaches water-soluble plus
//!        citrate-soluble phosphorus (`Ca(H2PO4)2·H2O` and `CaHPO4·2H2O`,
//!        giving available P2O5).
//!      - `ExtractionMode::AcidDigestion`: digests all phosphate phases
//!        (including unreacted whitlockite, fluorapatite, hydroxyapatite,
//!        strengite and berlinite) in strong acid, proportional to acid
//!        sufficiency.
//!    - **Precipitation** (`precipitate_magnesium_ammonium_phosphate`):
//!      throws down dissolved phosphate with magnesia mixture (`Mg^2+` +
//!      `NH4+` + `NH3`) as crystalline `MgNH4PO4·6H2O(s)`.
//!    - **Ignition** (`ignite_pyrophosphate`):
//!      ignites `2 MgNH4PO4·6H2O(s) -> Mg2P2O7(s) + 2 NH3(g) + 13 H2O(g)`
//!      above 873.15 K (`MINIMUM_IGNITION_K`) to constant mass.
//!    - **Calculation from balance readings only**
//!      (`p2o5_fraction_from_readings`, `p_fraction_from_readings`): computes
//!      P2O5 or elemental P mass fraction solely from the weighed `Mg2P2O7`
//!      and sample masses, never reading the true inventory.
//! 2. **Acid-base titration** (`titrate_acid`):
//!    - Measures total titratable acid equivalents (`H+`) of a hydrochloric
//!      acid, sulfuric acid, superphosphate (free acid) or mother-liquor
//!      sample with standardized NaOH, and computes acid equivalents or single
//!      acid mass fraction from the balance and burette readings only.
//! 3. **Ammonia determination** (`assay_ammonia`):
//!    - Distills free NH3 and lime-liberated ammonium salts (`NH4+`,
//!      `(NH4)2SO4`, `NH4Cl`, `MgNH4PO4·6H2O`) into a known aliquot of
//!      standardized sulfuric acid and back-titrates excess acid with NaOH,
//!      computing NH3 and N mass fractions solely from readings.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    Amounts, Error, MATERIAL_IGNITED_PYROPHOSPHATE, MATERIAL_PHOSPHATE_EXTRACT,
    MATERIAL_PHOSPHATE_PRECIPITATE, add, check_conservation, fm, params::params,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ExtractionMode {
    /// Leaches water-soluble phosphate (`Ca(H2PO4)2·H2O`, aqueous phosphate)
    /// only.
    Water,
    /// Leaches water-soluble plus citrate-soluble phosphate (`Ca(H2PO4)2·H2O`
    /// and `CaHPO4·2H2O`), measuring available P2O5.
    Citrate,
    /// Strong-acid total digestion dissolving all phosphate phases in
    /// `acid_h_mol` of H+.
    AcidDigestion { acid_h_mol: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhosphorusExtractionResult {
    /// Filtered aqueous extract (`material.phosphate_extract`) holding the
    /// extracted phosphorus as `H3PO4(aq)`.
    pub extract: Lot,
    pub mode: ExtractionMode,
    pub extracted_p_mol: f64,
    pub undissolved_p_mol: f64,
    pub fraction_extracted: f64,
}

/// Extract or digest a phosphate/fertilizer sample lot into an analytical
/// extract lot (`material.phosphate_extract`). The undissolved filter residue
/// leaves the analytical funnel to waste; every extracted mole of P enters
/// `extract` as `H3PO4(aq)`.
pub fn extract_phosphorus(
    sample: &Lot,
    mode: ExtractionMode,
    elements: &ElementTable,
) -> Result<PhosphorusExtractionResult, Error> {
    let p = &params()?.analysis;
    sample.validate(elements)?;
    let mass_kg = sample.mass_kg(elements)?;
    if !(mass_kg >= p.minimum_sample_kg && mass_kg <= p.maximum_sample_kg) {
        return Err(Error::Range(
            "sample mass outside the analytical assay measure",
        ));
    }
    let a = Amounts::of(sample)?;
    let water_p = 2.0 * a.mcpm + a.h2po4_minus + a.hpo4_2minus + a.h3po4_aq;
    let citrate_p = a.dcpd;
    let insoluble_p = 2.0 * a.whitlockite
        + 3.0 * a.fluorapatite
        + 3.0 * a.hydroxyapatite
        + a.strengite
        + a.berlinite;
    let total_p = water_p + citrate_p + insoluble_p;

    let (extracted_p, fraction) = match mode {
        ExtractionMode::Water => {
            let f = if total_p > 0.0 {
                water_p / total_p
            } else {
                0.0
            };
            (water_p, f)
        }
        ExtractionMode::Citrate => {
            let avail = water_p + citrate_p;
            let f = if total_p > 0.0 { avail / total_p } else { 0.0 };
            (avail, f)
        }
        ExtractionMode::AcidDigestion { acid_h_mol } => {
            if !(acid_h_mol.is_finite() && acid_h_mol > 0.0) {
                return Err(Error::Input("digestion acid H+ amount must be positive"));
            }
            // Acid demand to dissolve basic/phosphate phases into H3PO4(aq).
            let demand = 2.0 * a.calcite
                + 6.0 * a.whitlockite
                + 10.0 * a.fluorapatite
                + 10.0 * a.hydroxyapatite
                + 2.0 * a.mcpm
                + 2.0 * a.dcpd
                + 3.0 * (a.strengite + a.berlinite)
                + 6.0 * (a.hematite + a.corundum);
            let f = if demand > acid_h_mol {
                acid_h_mol / demand
            } else {
                1.0
            };
            (total_p * f, f)
        }
    };

    // Place extracted P in 0.100 kg of analytical extract water.
    let extract_water_mol = 0.100 / fm("H2O", elements)?;
    let ext = Amounts {
        water: extract_water_mol,
        h3po4_aq: extracted_p,
        ..Amounts::default()
    };
    let extract = ext.lot(MATERIAL_PHOSPHATE_EXTRACT, &sample.origin);

    Ok(PhosphorusExtractionResult {
        extract,
        mode,
        extracted_p_mol: extracted_p,
        undissolved_p_mol: (total_p - extracted_p).max(0.0),
        fraction_extracted: fraction,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhosphorusPrecipitationResult {
    /// Filtered precipitate lot (`material.phosphate_precipitate`) holding
    /// `MgNH4PO4·6H2O(s)`.
    pub precipitate: Lot,
    pub precipitated_mol: f64,
    pub unprecipitated_p_mol: f64,
}

/// Precipitate dissolved phosphate from an analytical extract with magnesia
/// mixture (`magnesia_mg_mol` of `Mg^2+` and `ammonia_nh3_mol` of `NH3`) as
/// `MgNH4PO4·6H2O(s)`.
pub fn precipitate_magnesium_ammonium_phosphate(
    extract: &Lot,
    magnesia_mg_mol: f64,
    ammonia_nh3_mol: f64,
    elements: &ElementTable,
) -> Result<PhosphorusPrecipitationResult, Error> {
    if !(magnesia_mg_mol.is_finite()
        && magnesia_mg_mol > 0.0
        && ammonia_nh3_mol.is_finite()
        && ammonia_nh3_mol > 0.0)
    {
        return Err(Error::Input(
            "magnesia mixture Mg and NH3 amounts must be positive",
        ));
    }
    extract.validate(elements)?;
    if extract.material != MATERIAL_PHOSPHATE_EXTRACT {
        return Err(Error::Input(
            "precipitate from a phosphate analytical extract lot",
        ));
    }
    let a = Amounts::of(extract)?;
    let dissolved_p = a.h3po4_aq + a.h2po4_minus + a.hpo4_2minus;
    if dissolved_p <= 0.0 {
        return Err(Error::Input(
            "analytical extract contains no dissolved phosphorus to precipitate",
        ));
    }
    // Stoichiometry: H3PO4 + Mg^2+ + 3 NH3 + 6 H2O -> MgNH4PO4·6H2O(s) + 2 NH4+
    // (at least 1 mol Mg and 1 mol NH3 enter the crystal per mol P).
    let precipitated = dissolved_p
        .min(magnesia_mg_mol)
        .min(ammonia_nh3_mol)
        .min(a.water / 6.0);
    let unprecipitated = (dissolved_p - precipitated).max(0.0);

    let out = Amounts {
        struvite: precipitated,
        ..Amounts::default()
    };
    let precipitate = out.lot(MATERIAL_PHOSPHATE_PRECIPITATE, &extract.origin);

    Ok(PhosphorusPrecipitationResult {
        precipitate,
        precipitated_mol: precipitated,
        unprecipitated_p_mol: unprecipitated,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PyrophosphateIgnitionResult {
    /// Ignited residue lot (`material.ignited_pyrophosphate`) holding
    /// anhydrous `Mg2P2O7(s)`.
    pub ignited: Lot,
    /// Off-gas evolved during ignition (`NH3` and `H2O`), mol.
    pub off_gas_mol: BTreeMap<String, f64>,
    pub pyrophosphate_mol: f64,
    pub pyrophosphate_kg: f64,
}

/// Ignite a filtered `MgNH4PO4·6H2O` precipitate lot in a crucible at
/// `temperature_k` (`>= 873.15 K`) to anhydrous `Mg2P2O7(s)`:
/// `2 MgNH4PO4·6H2O(s) -> Mg2P2O7(s) + 2 NH3(g) + 13 H2O(g)`.
pub fn ignite_pyrophosphate(
    precipitate: &Lot,
    temperature_k: f64,
    elements: &ElementTable,
) -> Result<PyrophosphateIgnitionResult, Error> {
    let p = &params()?.analysis;
    if !temperature_k.is_finite() {
        return Err(Error::Input("ignition temperature must be finite"));
    }
    if temperature_k < p.minimum_ignition_k || temperature_k > p.maximum_ignition_k {
        return Err(Error::Range(
            "ignition temperature outside the Mg2P2O7 gravimetric ignition range [873.15, 1473.15] K",
        ));
    }
    precipitate.validate(elements)?;
    if precipitate.material != MATERIAL_PHOSPHATE_PRECIPITATE {
        return Err(Error::Input(
            "ignite a magnesium ammonium phosphate precipitate lot",
        ));
    }
    let a = Amounts::of(precipitate)?;
    if a.struvite <= 0.0 {
        return Err(Error::Input("precipitate lot contains no MgNH4PO4·6H2O"));
    }
    let pyro_mol = 0.5 * a.struvite;
    let nh3_mol = a.struvite;
    let steam_mol = 6.5 * a.struvite + a.water;

    let mut off_gas_mol = BTreeMap::new();
    add(&mut off_gas_mol, "NH3", nh3_mol);
    add(&mut off_gas_mol, "H2O", steam_mol);

    let out = Amounts {
        pyrophosphate: pyro_mol,
        ..Amounts::default()
    };
    let ignited = out.lot(MATERIAL_IGNITED_PYROPHOSPHATE, &precipitate.origin);

    check_conservation(
        &[precipitate],
        &[&ignited],
        &off_gas_mol,
        "Mg2P2O7 gravimetric ignition",
        elements,
    )?;

    let pyrophosphate_kg = pyro_mol * fm("Mg2P2O7", elements)?;

    Ok(PyrophosphateIgnitionResult {
        ignited,
        off_gas_mol,
        pyrophosphate_mol: pyro_mol,
        pyrophosphate_kg,
    })
}

/// Gravimetric conversion factor `M(P2O5) / M(Mg2P2O7)` (~0.63780).
pub fn p2o5_gravimetric_factor(elements: &ElementTable) -> Result<f64, Error> {
    Ok(fm("P2O5", elements)? / fm("Mg2P2O7", elements)?)
}

/// Gravimetric conversion factor `2 M(P) / M(Mg2P2O7)` (~0.27835).
pub fn phosphorus_gravimetric_factor(elements: &ElementTable) -> Result<f64, Error> {
    Ok(2.0 * fm("P", elements)? / fm("Mg2P2O7", elements)?)
}

/// Calculate the P2O5 mass fraction of a sample solely from the player's two
/// analytical balance readings (`pyrophosphate_reading_kg` and
/// `sample_reading_kg`), never from the true inventory.
pub fn p2o5_fraction_from_readings(
    pyrophosphate_reading_kg: f64,
    sample_reading_kg: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    if !(pyrophosphate_reading_kg.is_finite()
        && pyrophosphate_reading_kg >= 0.0
        && sample_reading_kg.is_finite()
        && sample_reading_kg > 0.0)
    {
        return Err(Error::Input(
            "gravimetric balance readings must be finite with positive sample mass",
        ));
    }
    let frac = (pyrophosphate_reading_kg * p2o5_gravimetric_factor(elements)?) / sample_reading_kg;
    if frac > 1.05 {
        return Err(Error::Range(
            "calculated P2O5 fraction exceeds 1; check the weighings",
        ));
    }
    Ok(frac)
}

/// Calculate the elemental P mass fraction of a sample solely from the
/// player's two analytical balance readings.
pub fn phosphorus_fraction_from_readings(
    pyrophosphate_reading_kg: f64,
    sample_reading_kg: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    if !(pyrophosphate_reading_kg.is_finite()
        && pyrophosphate_reading_kg >= 0.0
        && sample_reading_kg.is_finite()
        && sample_reading_kg > 0.0)
    {
        return Err(Error::Input(
            "gravimetric balance readings must be finite with positive sample mass",
        ));
    }
    let frac =
        (pyrophosphate_reading_kg * phosphorus_gravimetric_factor(elements)?) / sample_reading_kg;
    if frac > 1.05 {
        return Err(Error::Range(
            "calculated phosphorus fraction exceeds 1; check the weighings",
        ));
    }
    Ok(frac)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcidTitrationResult {
    pub sample_kg: f64,
    pub acid_equivalents_mol: f64,
    pub titrant_mol_per_l: f64,
    /// True equivalence volume of standardized NaOH titrant, m3.
    pub titre_m3: f64,
    /// True when the sample contained zero titratable free acid (end point
    /// passed immediately).
    pub at_once: bool,
}

/// Titrate `sample` with standardized NaOH (`standard_naoh_mol_per_l` in
/// `data/fertilizer/fertilizer.toml`). Measures total free strong-acid
/// equivalents (`H+(aq) + 2 H2SO4(l) + NaHSO4(s)`).
pub fn titrate_acid(sample: &Lot, elements: &ElementTable) -> Result<AcidTitrationResult, Error> {
    let p = &params()?.analysis;
    sample.validate(elements)?;
    let sample_kg = sample.mass_kg(elements)?;
    if !(sample_kg >= p.minimum_sample_kg && sample_kg <= p.maximum_sample_kg) {
        return Err(Error::Range("sample mass outside the titration's measure"));
    }
    let a = Amounts::of(sample)?;
    let eq_mol = a.h_plus + 2.0 * a.sulfuric_acid + a.bisulfate;
    // titrant_mol_per_l is mol/L = 1000 mol/m3.
    let titrant_mol_per_m3 = p.standard_naoh_mol_per_l * 1000.0;
    let titre_m3 = eq_mol / titrant_mol_per_m3;
    Ok(AcidTitrationResult {
        sample_kg,
        acid_equivalents_mol: eq_mol,
        titrant_mol_per_l: p.standard_naoh_mol_per_l,
        titre_m3,
        at_once: eq_mol <= 0.0,
    })
}

/// Calculate total acid equivalents per kg of sample (`mol H+ / kg`) from the
/// player's balance (`sample_reading_kg`) and burette (`titre_reading_m3`)
/// readings only.
pub fn acid_equivalents_per_kg_from_readings(
    sample_reading_kg: f64,
    titre_reading_m3: f64,
    titrant_mol_per_l: f64,
) -> Result<f64, Error> {
    if !(sample_reading_kg.is_finite()
        && sample_reading_kg > 0.0
        && titre_reading_m3.is_finite()
        && titre_reading_m3 >= 0.0
        && titrant_mol_per_l.is_finite()
        && titrant_mol_per_l > 0.0)
    {
        return Err(Error::Input(
            "titration readings must be finite with positive sample mass and titrant concentration",
        ));
    }
    let eq_mol = titre_reading_m3 * (titrant_mol_per_l * 1000.0);
    Ok(eq_mol / sample_reading_kg)
}

/// Calculate apparent HCl mass fraction from the player's balance and burette
/// readings only (for a hydrochloric acid sample where `1 mol H+ = 1 mol HCl`).
pub fn hcl_mass_fraction_from_readings(
    sample_reading_kg: f64,
    titre_reading_m3: f64,
    titrant_mol_per_l: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    let eq_per_kg = acid_equivalents_per_kg_from_readings(
        sample_reading_kg,
        titre_reading_m3,
        titrant_mol_per_l,
    )?;
    let frac = eq_per_kg * fm("HCl", elements)?;
    if frac > 1.05 {
        return Err(Error::Range(
            "calculated HCl mass fraction exceeds 1; check the readings",
        ));
    }
    Ok(frac)
}

/// Calculate apparent H2SO4 mass fraction from the player's balance and
/// burette readings only (for a sulfuric acid or superphosphate free-acid
/// sample where `2 mol H+ = 1 mol H2SO4`).
pub fn h2so4_mass_fraction_from_readings(
    sample_reading_kg: f64,
    titre_reading_m3: f64,
    titrant_mol_per_l: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    let eq_per_kg = acid_equivalents_per_kg_from_readings(
        sample_reading_kg,
        titre_reading_m3,
        titrant_mol_per_l,
    )?;
    let frac = 0.5 * eq_per_kg * fm("H2SO4", elements)?;
    if frac > 1.05 {
        return Err(Error::Range(
            "calculated H2SO4 mass fraction exceeds 1; check the readings",
        ));
    }
    Ok(frac)
}

pub fn titrate_seconds() -> Result<f64, Error> {
    Ok(params()?.analysis.titrate_s)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AmmoniaAssayResult {
    pub sample_kg: f64,
    /// Total releasable NH3 (free `NH3` plus lime-liberated ammonium), mol.
    pub ammonia_mol: f64,
    /// Standardized H2SO4 receiver acid aliquot charged before distillation, mol H+.
    pub trap_acid_equivalents_mol: f64,
    /// Remaining acid equivalents left in the trap after ammonia absorption, mol H+.
    pub remaining_acid_equivalents_mol: f64,
    pub titrant_mol_per_l: f64,
    /// True equivalence volume of standardized NaOH titrant to neutralize the
    /// remaining acid, m3.
    pub titre_m3: f64,
}

/// Standardized receiver acid aliquot (mol H+) charged before lime
/// distillation of an ammonia/ammonium sample of `sample_kg` kg [provisional:
/// exceeds maximum 100 % pure NH3 equivalence (~58.7 mol/kg)].
pub fn assay_ammonia_trap_equivalents(sample_kg: f64) -> Result<f64, Error> {
    if !(sample_kg.is_finite() && sample_kg > 0.0) {
        return Err(Error::Input("sample mass must be finite and positive"));
    }
    Ok((sample_kg * 60.0).max(0.05))
}

/// Standard NaOH titrant concentration from `data/fertilizer/fertilizer.toml`,
/// mol/L.
pub fn standard_naoh_mol_per_l() -> Result<f64, Error> {
    Ok(params()?.analysis.standard_naoh_mol_per_l)
}

/// Determine total ammonia (free `NH3` + ammonium salts released with lime) by
/// distilling into standardized sulfuric acid and back-titrating remaining acid
/// with standardized NaOH (`standard_naoh_mol_per_l`) [simplification:
/// quantitative lime liberation].
pub fn assay_ammonia(sample: &Lot, elements: &ElementTable) -> Result<AmmoniaAssayResult, Error> {
    let p = &params()?.analysis;
    sample.validate(elements)?;
    let sample_kg = sample.mass_kg(elements)?;
    if !(sample_kg >= p.minimum_sample_kg && sample_kg <= p.maximum_sample_kg) {
        return Err(Error::Range(
            "sample mass outside the ammonia assay's measure",
        ));
    }
    let a = Amounts::of(sample)?;
    let ammonia_mol =
        a.nh3_aq + a.nh4_plus + 2.0 * a.mascagnite + a.salammoniac + a.struvite + a.nh3_gas;
    let trap_acid_equivalents_mol = assay_ammonia_trap_equivalents(sample_kg)?;
    if ammonia_mol > trap_acid_equivalents_mol {
        return Err(Error::Range(
            "sample ammonia exceeds the standardized receiver acid aliquot",
        ));
    }
    let remaining_acid_equivalents_mol = trap_acid_equivalents_mol - ammonia_mol;
    let titrant_mol_per_m3 = p.standard_naoh_mol_per_l * 1000.0;
    let titre_m3 = remaining_acid_equivalents_mol / titrant_mol_per_m3;
    Ok(AmmoniaAssayResult {
        sample_kg,
        ammonia_mol,
        trap_acid_equivalents_mol,
        remaining_acid_equivalents_mol,
        titrant_mol_per_l: p.standard_naoh_mol_per_l,
        titre_m3,
    })
}

/// Calculate total ammonia (as NH3) mass fraction solely from balance
/// (`sample_reading_kg`), trap aliquot (`trap_acid_equivalents_mol`), and
/// back-titration burette (`back_titre_reading_m3`) readings.
pub fn nh3_fraction_from_readings(
    sample_reading_kg: f64,
    trap_acid_equivalents_mol: f64,
    back_titre_reading_m3: f64,
    titrant_mol_per_l: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    if !(sample_reading_kg.is_finite()
        && sample_reading_kg > 0.0
        && trap_acid_equivalents_mol.is_finite()
        && trap_acid_equivalents_mol > 0.0
        && back_titre_reading_m3.is_finite()
        && back_titre_reading_m3 >= 0.0
        && titrant_mol_per_l.is_finite()
        && titrant_mol_per_l > 0.0)
    {
        return Err(Error::Input(
            "ammonia assay readings must be finite with positive sample mass, trap acid and titrant concentration",
        ));
    }
    let titrated_h_mol = back_titre_reading_m3 * (titrant_mol_per_l * 1000.0);
    if titrated_h_mol > trap_acid_equivalents_mol + 1e-3 {
        return Err(Error::Range(
            "back-titration volume exceeds trap acid equivalents; check the readings",
        ));
    }
    let nh3_mol = (trap_acid_equivalents_mol - titrated_h_mol).max(0.0);
    let frac = (nh3_mol * fm("NH3", elements)?) / sample_reading_kg;
    if frac > 1.05 {
        return Err(Error::Range(
            "calculated NH3 mass fraction exceeds 1; check the readings",
        ));
    }
    Ok(frac)
}

/// Calculate ammoniacal nitrogen (`N`) mass fraction solely from the player's
/// distillation back-titration readings.
pub fn nitrogen_fraction_from_readings(
    sample_reading_kg: f64,
    trap_acid_equivalents_mol: f64,
    back_titre_reading_m3: f64,
    titrant_mol_per_l: f64,
    elements: &ElementTable,
) -> Result<f64, Error> {
    let nh3_frac = nh3_fraction_from_readings(
        sample_reading_kg,
        trap_acid_equivalents_mol,
        back_titre_reading_m3,
        titrant_mol_per_l,
        elements,
    )?;
    Ok(nh3_frac * (fm("N", elements)? / fm("NH3", elements)?))
}

pub fn assay_ammonia_seconds() -> Result<f64, Error> {
    let a = &params()?.analysis;
    Ok(a.extract_s + a.titrate_s)
}

pub fn extract_seconds() -> Result<f64, Error> {
    Ok(params()?.analysis.extract_s)
}

pub fn precipitate_seconds() -> Result<f64, Error> {
    Ok(params()?.analysis.precipitate_s)
}

pub fn ignite_seconds() -> Result<f64, Error> {
    Ok(params()?.analysis.ignite_s)
}
