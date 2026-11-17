//! Deterministic backend values under the M6 salt-by-difference convention.
//!
//! The conversion formula deliberately duplicates the noise-free part of
//! `chemifacta-challenge/src/assay.rs` to keep the process model independent of
//! both challenge and LAB. The soluble registry and conversion salts are shared
//! data: both implementations embed `data/challenges/salt_lake.toml`.
//! Formula changes must be reviewed in both implementations. This convention is
//! a game simplification, not salt speciation or an analytical measurement.

use std::collections::BTreeMap;

use chemifacta_core::{element::ElementTable, formula::Formula, mixture::Mixture, species::Phase};
use serde::Deserialize;

/// Backend truth under the declared convention, without measurement noise or
/// rounding. These values are not player-known analytics; expose them to a
/// player only through an appropriate measurement/knowledge boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct SaltAssay {
    /// Full dry residue mass, including bound crystal water, in kg.
    pub dry_mass_kg: f64,
    /// Dry mass times convention purity; not the identified NaCl phase mass.
    pub nacl_equivalent_kg: f64,
    /// Dimensionless mass fraction, clipped to [0, 1] by the M6 convention.
    pub purity: f64,
}

// Read only the shared assay subset. Other fields describe the client, player
// inspection errors and rewards, and intentionally do not affect backend truth.
#[derive(Deserialize)]
struct ChallengeData {
    schema_version: u32,
    inspection: InspectionData,
}

#[derive(Deserialize)]
struct InspectionData {
    assay: Settings,
}

#[derive(Deserialize)]
struct Settings {
    mode: String,
    conversions: Conversions,
    soluble_components: Vec<SolubleComponent>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Conversions {
    calcium_salt: String,
    magnesium_sulfate: String,
    magnesium_remainder: String,
    potassium_salt: String,
    sulfate_remainder: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SolubleComponent {
    formula: String,
    sulfate_groups: u32,
    hydration_water: u32,
}

fn parsed(formula: &str, elements: &ElementTable) -> Result<Formula, String> {
    Formula::parse(formula, elements).map_err(|e| e.to_string())
}

fn mass(formula: &str, elements: &ElementTable) -> Result<f64, String> {
    let mass = parsed(formula, elements)?
        .molar_mass(elements)
        .map_err(|e| e.to_string())?
        .0;
    if !mass.is_finite() || mass <= 0.0 {
        return Err(format!("invalid assay molar mass for {formula}"));
    }
    Ok(mass)
}

fn count(formula: &Formula, symbol: &str) -> u32 {
    formula.composition().get(symbol).copied().unwrap_or(0)
}

/// Apply the same salt-by-difference convention as M6, without any simulated
/// measurement error. Aqueous ions left after drying remain unchanged; hydrated
/// solids include crystal water in dry mass and in the other-impurity fraction.
/// Unsupported identities count entirely as other residue, not as NaCl.
///
/// Rejects empty/zero-mass products, any positive liquid or gas inventory, free
/// H2O regardless of its phase flag, charged solids, undefined molar masses and
/// numeric overflow. Even trace free water prevents a dry assay. The input
/// mixture is never modified. Iteration follows core's stable species ordering.
pub fn salt_assay(product: &Mixture, elements: &ElementTable) -> Result<SaltAssay, String> {
    let data: ChallengeData =
        toml::from_str(include_str!("../../../data/challenges/salt_lake.toml"))
            .map_err(|e| format!("invalid shared M6 assay data: {e}"))?;
    if data.schema_version != 1 || data.inspection.assay.mode != "salt_convention" {
        return Err("unsupported shared M6 assay convention".into());
    }
    let settings = data.inspection.assay;
    let basis = [
        mass("Ca", elements)?,
        mass("Mg", elements)?,
        mass("K", elements)?,
        mass("SO4", elements)?,
    ];
    let c = &settings.conversions;
    let salts = [
        mass(&c.calcium_salt, elements)?,
        mass(&c.magnesium_sulfate, elements)?,
        mass(&c.magnesium_remainder, elements)?,
        mass(&c.potassium_salt, elements)?,
        mass(&c.sulfate_remainder, elements)?,
    ];
    let calcium_sulfates = f64::from(count(&parsed(&c.calcium_salt, elements)?, "S"));
    let registry = settings
        .soluble_components
        .into_iter()
        .map(|entry| Ok((parsed(&entry.formula, elements)?, entry)))
        .collect::<Result<BTreeMap<_, _>, String>>()?;
    let water_mass = mass("H2O", elements)?;
    let mut dry_mass_kg = 0.0;
    let mut totals = [0.0; 5];
    for (species, amount) in product.amounts() {
        let formula = species.formula();
        if matches!(species.phase(), Phase::Liquid | Phase::Gas)
            || (formula.composition().len() == 2
                && count(formula, "H") == 2
                && count(formula, "O") == 1)
        {
            return Err("salt assay requires dry residue without free water, liquid or gas".into());
        }
        if species.phase() == Phase::Solid && formula.charge_number() != 0 {
            return Err("charged species cannot be dry solids".into());
        }
        // Mixture already guarantees finite, strictly positive stored amounts.
        let species_mass = amount.0 * formula.molar_mass(elements).map_err(|e| e.to_string())?.0;
        dry_mass_kg += species_mass;
        if !dry_mass_kg.is_finite() {
            return Err("dry assay mass overflow".into());
        }
        if let Some(entry) = registry.get(formula) {
            for (i, symbol) in ["Ca", "Mg", "K"].into_iter().enumerate() {
                totals[i] += amount.0 * f64::from(count(formula, symbol)) * basis[i];
            }
            totals[3] += amount.0 * f64::from(entry.sulfate_groups) * basis[3];
            totals[4] += amount.0 * f64::from(entry.hydration_water) * water_mass;
        } else {
            totals[4] += species_mass;
        }
    }
    if dry_mass_kg <= 0.0 {
        return Err("salt assay requires positive dry mass".into());
    }
    if totals.iter().any(|value| !value.is_finite()) {
        return Err("salt assay component mass overflow".into());
    }
    let values = totals.map(|value| value / dry_mass_kg);
    let purity = converted_purity(values, basis, salts, calcium_sulfates)?;
    Ok(SaltAssay {
        dry_mass_kg,
        nacl_equivalent_kg: dry_mass_kg * purity,
        purity,
    })
}

// Duplicated noise-free M6 formula: Ca first, then Mg/SO4 pairing, remaining
// Mg, K, remaining SO4 and other residue. This does not transform material.
fn converted_purity(
    values: [f64; 5],
    basis: [f64; 4],
    salts: [f64; 5],
    calcium_sulfates: f64,
) -> Result<f64, String> {
    let [ca, mg, k, so4, other] = values.map(|value| value.max(0.0));
    let ca = ca / basis[0];
    let mg = mg / basis[1];
    let k = k / basis[2];
    let sulfate = so4 / basis[3] - calcium_sulfates * ca;
    if [ca, mg, k, sulfate, other]
        .iter()
        .any(|value| !value.is_finite())
    {
        return Err("salt assay conversion overflow".into());
    }
    let sulfate = sulfate.max(0.0);
    let magnesium_sulfate = mg.min(sulfate);
    let magnesium_remainder = (mg - magnesium_sulfate).max(0.0);
    let sulfate_remainder = (sulfate - magnesium_sulfate).max(0.0);
    let impurity = ca * salts[0]
        + magnesium_sulfate * salts[1]
        + magnesium_remainder * salts[2]
        + k * salts[3]
        + sulfate_remainder * salts[4]
        + other;
    if !impurity.is_finite() {
        return Err("salt assay impurity conversion overflow".into());
    }
    Ok((1.0 - impurity).clamp(0.0, 1.0))
}

/// Salt product inspection extending `salt_assay` to undried/damp products
/// (such as traditional pan-boiled salt) while preserving M6's dry-basis convention.
#[derive(Debug, Clone, PartialEq)]
pub struct MoistureSaltAssay {
    pub wet_mass_kg: f64,
    pub free_water_kg: f64,
    pub moisture_mass_fraction: f64,
    pub nacl_mass_fraction_wet: f64,
    pub dry_basis: SaltAssay,
}

/// Evaluate wet product moisture alongside M6 dry-basis salt assay by stripping
/// only free `H2O(l)` prior to `salt_assay`. Returns error if gas or non-water liquids remain.
pub fn salt_assay_with_moisture(
    product: &chemifacta_core::mixture::Mixture,
    elements: &chemifacta_core::element::ElementTable,
) -> Result<MoistureSaltAssay, String> {
    use chemifacta_core::{
        species::{Phase, Species},
        units::AmountOfSubstance,
    };

    let wet_mass_kg = product.total_mass(elements).map_err(|e| e.to_string())?.0;
    if !wet_mass_kg.is_finite() || wet_mass_kg <= 0.0 {
        return Err("empty salt product".into());
    }
    let water = Species::parse("H2O", Phase::Liquid, elements).map_err(|e| e.to_string())?;
    let free_water_moles = product.amount(&water).0;
    let mw_water = water
        .formula()
        .molar_mass(elements)
        .map_err(|e| e.to_string())?
        .0;
    let free_water_kg = free_water_moles * mw_water;

    let mut dry = product.clone();
    if free_water_moles > 0.0 {
        dry.set_amount(water, AmountOfSubstance(0.0))
            .map_err(|e| e.to_string())?;
    }
    let dry_basis = salt_assay(&dry, elements)?;
    Ok(MoistureSaltAssay {
        wet_mass_kg,
        free_water_kg,
        moisture_mass_fraction: (free_water_kg / wet_mass_kg).clamp(0.0, 1.0),
        nacl_mass_fraction_wet: (dry_basis.nacl_equivalent_kg / wet_mass_kg).clamp(0.0, 1.0),
        dry_basis,
    })
}
