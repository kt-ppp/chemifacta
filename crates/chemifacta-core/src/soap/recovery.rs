//! FAT1e (docs/design/fat1-soap.md, "FAT1e の設計"): glycerin recovery from
//! the spent lye under a grained soap. The alkali left is neutralized with
//! hydrochloric acid first and sulfuric acid for the rest, the water is boiled
//! off in open pans, the salt that crystallizes is taken out (to salt the next
//! batch), and crude glycerin is left.
//!
//! Simplifications: the soap left in the lye was parted at take-out (it is in
//! the works' mud and scum), so no further soap is removed; salt dissolves in
//! the crude's water as in water alone (the glycerol does not lower it);
//! sodium sulfate and the other solutes stay dissolved in the crude; the
//! crystals carry no liquor; heats of neutralization, dilution and
//! crystallization are not counted.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use super::{Amounts, Error, Ion, Solid, check_conserved, kettle, molar, works::SoapBatchHeat};
use crate::{
    element::ElementTable,
    fertilizer::{SO4_2MINUS_RECORD, SULFURIC_RECORD},
    metallurgy::lot::{Component, Lot},
};

/// Crude glycerin as it leaves the pans.
pub const MATERIAL_CRUDE_GLYCERIN: &str = "material.crude_glycerin";

/// The bundled provisional settings.
pub const RECOVERY_SOURCE: &str = include_str!("../../../../data/fat/glycerin-recovery.toml");

const CELSIUS_K: f64 = 273.15;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrudeSection {
    pub glycerol_mass_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryThermal {
    pub ambient_c: f64,
    pub boil_temperature_c: f64,
    pub liquor_cp_j_per_kg_k: f64,
    pub water_latent_j_per_kg: f64,
    pub reference_liquor_kg: f64,
    pub reference_surface_area_m2: f64,
    pub area_exponent: f64,
    pub surface_loss_w_per_m2_k: f64,
    pub boiling_hours: f64,
    pub flue_exit_c: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoverySettings {
    pub schema_version: u32,
    pub classification: String,
    pub crude: CrudeSection,
    pub thermal: RecoveryThermal,
}

impl RecoverySettings {
    pub fn from_toml(source: &str) -> Result<Self, Error> {
        let s: Self = toml::from_str(source).map_err(|e| Error::Data(e.to_string()))?;
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let t = &s.thermal;
        let ok = s.schema_version == 1
            && s.classification == "provisional"
            && (0.5..0.99).contains(&s.crude.glycerol_mass_fraction)
            && t.ambient_c.is_finite()
            && pos(t.boil_temperature_c - t.ambient_c)
            && pos(t.liquor_cp_j_per_kg_k)
            && pos(t.water_latent_j_per_kg)
            && pos(t.reference_liquor_kg)
            && pos(t.reference_surface_area_m2)
            && pos(t.area_exponent)
            && t.area_exponent <= 1.0
            && t.surface_loss_w_per_m2_k.is_finite()
            && t.surface_loss_w_per_m2_k >= 0.0
            && pos(t.boiling_hours)
            && t.flue_exit_c > t.boil_temperature_c;
        if !ok {
            return Err(Error::Data("invalid glycerin recovery settings".into()));
        }
        Ok(s)
    }
}

pub fn recovery_settings() -> Result<&'static RecoverySettings, Error> {
    static S: OnceLock<Result<RecoverySettings, Error>> = OnceLock::new();
    S.get_or_init(|| RecoverySettings::from_toml(RECOVERY_SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}

/// The hydrogen ion the bases of an aqueous liquor take, mol: hydroxide, two
/// per carbonate (to carbon dioxide), one per bicarbonate.
fn base_mol(a: &Amounts) -> f64 {
    a.ion(Ion::Hydroxide)
        + a.ion(Ion::MagnesiumHydroxide)
        + 2.0 * (a.ion(Ion::Carbonate) + a.ion(Ion::MagnesiumCarbonate))
        + a.ion(Ion::Bicarbonate)
}

/// The acid a spent lye takes, mol of H+ (its bases less its own acid; zero
/// for a neutral or acid lye).
pub fn acid_demand_mol(lye: &Lot, elements: &ElementTable) -> Result<f64, Error> {
    let a = liquor_of(lye, elements)?;
    Ok((base_mol(&a) - a.ion(Ion::Hydrogen)).max(0.0))
}

/// A liquor: water, glycerol and ions, nothing else.
fn liquor_of(lye: &Lot, elements: &ElementTable) -> Result<Amounts, Error> {
    let a = Amounts::of(lye, elements)?;
    if a != a.liquor() {
        return Err(Error::Input("glycerin recovery takes a liquor"));
    }
    Ok(a)
}

/// A lot of hydrochloric acid: its hydrogen ion, chloride and water, mol.
fn hydrochloric_parts(acid: &Lot) -> Result<(f64, f64, f64), Error> {
    let (mut h, mut cl, mut water) = (0.0, 0.0, 0.0);
    for c in &acid.components {
        match c {
            Component::Chemical { formula, mol, .. } if formula == "H+" => h += mol,
            Component::Chemical { formula, mol, .. } if formula == "Cl-" => cl += mol,
            Component::Chemical { formula, mol, .. } if formula == "H2O" => water += mol,
            _ => return Err(Error::Input("hydrochloric acid with other matter")),
        }
    }
    Ok((h, cl, water))
}

/// The hydrogen ion a lot of hydrochloric acid brings, mol.
pub fn hydrochloric_h_mol(acid: &Lot) -> Result<f64, Error> {
    Ok(hydrochloric_parts(acid)?.0)
}

/// A lot of sulfuric acid: its H2SO4 and water, mol, and what it holds
/// besides (carried into the crude).
fn sulfuric_parts(acid: &Lot) -> Result<(f64, f64, Vec<Component>), Error> {
    let (mut h2so4, mut water) = (0.0, 0.0);
    let mut other = Vec::new();
    for c in &acid.components {
        match c {
            Component::Chemical {
                record,
                formula,
                mol,
                ..
            } if record == SULFURIC_RECORD && formula == "H2SO4" => h2so4 += mol,
            Component::Chemical { formula, mol, .. } if formula == "H2O" => water += mol,
            Component::Unresolved { .. } => other.push(c.clone()),
            _ => return Err(Error::Input("sulfuric acid with other matter")),
        }
    }
    Ok((h2so4, water, other))
}

#[derive(Debug, Clone, Copy)]
pub struct RecoveryInput<'a> {
    /// The spent lye's liquor (water, glycerol and the soap model's ions).
    pub lye: &'a Lot,
    /// Other dissolved matter of the lye (outside the soap model): it stays
    /// in the crude.
    pub carried: &'a Lot,
    pub hydrochloric: Option<&'a Lot>,
    pub sulfuric: Option<&'a Lot>,
}

#[derive(Debug, Clone)]
pub struct RecoveryOutput {
    pub crude: Lot,
    /// The salt that crystallized out, solid NaCl.
    pub salt: Lot,
    /// The water boiled off and the carbon dioxide, mol by formula.
    pub off_gas_mol: BTreeMap<String, f64>,
    pub glycerol_kg: f64,
    pub crude_kg: f64,
    /// Glycerol share of the crude's mass.
    pub purity: f64,
    pub recovered_salt_kg: f64,
    pub evaporated_water_kg: f64,
    /// The H+ the bases took, mol.
    pub neutralized_h_mol: f64,
    pub heat: SoapBatchHeat,
}

/// Neutralize the lye with the given acids, boil it down and take the salt.
/// The acids must cover the bases (within rounding).
pub fn run_recovery(
    input: RecoveryInput<'_>,
    elements: &ElementTable,
) -> Result<RecoveryOutput, Error> {
    let p = recovery_settings()?;
    let mut a = liquor_of(input.lye, elements)?;
    if a.glycerol <= 0.0 {
        return Err(Error::Input("no glycerol in the lye"));
    }
    // 1. The acids.
    let mut sulfate = 0.0;
    let mut other = input.carried.components.clone();
    if let Some(acid) = input.hydrochloric {
        let (h, cl, water) = hydrochloric_parts(acid)?;
        *a.ion_mut(Ion::Hydrogen) += h;
        *a.ion_mut(Ion::Chloride) += cl;
        a.water += water;
    }
    if let Some(acid) = input.sulfuric {
        let (h2so4, water, rest) = sulfuric_parts(acid)?;
        *a.ion_mut(Ion::Hydrogen) += 2.0 * h2so4;
        sulfate += h2so4;
        a.water += water;
        other.extend(rest);
    }
    // 2. Neutralize: hydroxide, then bicarbonate and carbonate to carbon
    // dioxide, which leaves the boiling pans with any dissolved before.
    let needed = base_mol(&a);
    if a.ion(Ion::Hydrogen) < needed * (1.0 - 1e-9) {
        return Err(Error::Range("not enough acid for the lye"));
    }
    let mut hydrogen = a.ion(Ion::Hydrogen);
    let mut co2 = a.ion(Ion::CarbonDioxide);
    *a.ion_mut(Ion::CarbonDioxide) = 0.0;
    // The magnesium pairs are their ions (as in the kettle).
    let pair = a.ion(Ion::MagnesiumHydroxide);
    *a.ion_mut(Ion::MagnesiumHydroxide) = 0.0;
    *a.ion_mut(Ion::Magnesium) += pair;
    *a.ion_mut(Ion::Hydroxide) += pair;
    let pair = a.ion(Ion::MagnesiumCarbonate);
    *a.ion_mut(Ion::MagnesiumCarbonate) = 0.0;
    *a.ion_mut(Ion::Magnesium) += pair;
    *a.ion_mut(Ion::Carbonate) += pair;
    let mut neutralized = 0.0;
    // H+ + OH- -> H2O.
    let n = a.ion(Ion::Hydroxide).min(hydrogen);
    *a.ion_mut(Ion::Hydroxide) -= n;
    a.water += n;
    hydrogen -= n;
    neutralized += n;
    // H+ + HCO3- -> H2O + CO2.
    let n = a.ion(Ion::Bicarbonate).min(hydrogen);
    *a.ion_mut(Ion::Bicarbonate) -= n;
    a.water += n;
    co2 += n;
    hydrogen -= n;
    neutralized += n;
    // 2 H+ + CO3-- -> H2O + CO2.
    let n = a.ion(Ion::Carbonate).min(0.5 * hydrogen);
    *a.ion_mut(Ion::Carbonate) -= n;
    a.water += n;
    co2 += n;
    hydrogen -= 2.0 * n;
    neutralized += 2.0 * n;
    *a.ion_mut(Ion::Hydrogen) = hydrogen.max(0.0);

    // 3. Boil down: sodium sulfate stays dissolved; the rest of the sodium
    // and the chloride are salt.
    let water_molar = molar("H2O", elements)?;
    let salt_molar = molar("NaCl", elements)?;
    let glycerol_kg = a.glycerol * molar("C3H8O3", elements)?;
    let solubility = kettle::halite_solubility_mol_per_kg(elements)?;
    let water_per_glycerol =
        (1.0 / p.crude.glycerol_mass_fraction - 1.0) / (1.0 + solubility * salt_molar);
    let water_before_kg = a.water * water_molar;
    let water_kg = (water_per_glycerol * glycerol_kg).min(water_before_kg);
    let salt_mol = (a.ion(Ion::Sodium) - 2.0 * sulfate)
        .max(0.0)
        .min(a.ion(Ion::Chloride));
    let crystals = (salt_mol - solubility * water_kg).max(0.0);
    *a.ion_mut(Ion::Sodium) -= crystals;
    *a.ion_mut(Ion::Chloride) -= crystals;
    let evaporated_mol = (a.water - water_kg / water_molar).max(0.0);
    a.water -= evaporated_mol;

    let mut crude = a.components();
    if sulfate > 0.0 {
        crude.push(Component::Chemical {
            record: SO4_2MINUS_RECORD.into(),
            formula: "SO4^2-".into(),
            phase: "aq".into(),
            mol: sulfate,
        });
    }
    crude.extend(other);
    let origin = input.lye.origin.clone();
    let crude = Lot::new(MATERIAL_CRUDE_GLYCERIN, &origin, crude);
    let salt = Amounts {
        solids: {
            let mut x = [0.0; super::SOLIDS.len()];
            x[Solid::Salt as usize] = crystals;
            x
        },
        ..Amounts::default()
    }
    .lot(super::MATERIAL_SALT, &origin);
    let mut off_gas_mol = BTreeMap::new();
    if evaporated_mol > 0.0 {
        off_gas_mol.insert("H2O".to_owned(), evaporated_mol);
    }
    if co2 > 0.0 {
        off_gas_mol.insert("CO2".to_owned(), co2);
    }
    let gone = super::element_mol_of(&off_gas_mol, elements)?;
    let mut before = vec![input.lye, input.carried];
    before.extend(input.hydrochloric);
    before.extend(input.sulfuric);
    check_conserved(
        &before,
        &[&crude, &salt],
        &gone,
        "glycerin recovery",
        elements,
    )?;

    // 4. The open pans' heat.
    let mass = |lot: &Lot| {
        lot.mass_kg(elements)
            .map_err(|e| Error::Data(e.to_string()))
    };
    let crude_kg = mass(&crude)?;
    let mut liquor_kg = 0.0;
    for lot in &before {
        liquor_kg += mass(lot)?;
    }
    let t = &p.thermal;
    let rise = t.boil_temperature_c - t.ambient_c;
    let evaporated_water_kg = evaporated_mol * water_molar;
    let sensible_j = liquor_kg * t.liquor_cp_j_per_kg_k * rise;
    let evap_j = evaporated_water_kg * t.water_latent_j_per_kg;
    let area_m2 =
        t.reference_surface_area_m2 * (liquor_kg / t.reference_liquor_kg).powf(t.area_exponent);
    let wall_j = area_m2 * t.surface_loss_w_per_m2_k * rise * (t.boiling_hours * 3600.0);
    Ok(RecoveryOutput {
        purity: glycerol_kg / crude_kg,
        recovered_salt_kg: crystals * salt_molar,
        crude,
        salt,
        off_gas_mol,
        glycerol_kg,
        crude_kg,
        evaporated_water_kg,
        neutralized_h_mol: neutralized,
        heat: SoapBatchHeat {
            sensible_j,
            evap_j,
            wall_j,
            total_j: sensible_j + evap_j + wall_j,
            exit_k: CELSIUS_K + t.flue_exit_c,
            reaction_heat_evaluated: false,
        },
    })
}

/// The glycerol of a lot of crude glycerin, kg.
pub fn glycerol_kg(crude: &Lot, elements: &ElementTable) -> Result<f64, Error> {
    let mut mol = 0.0;
    for c in &crude.components {
        if let Component::Chemical {
            formula, mol: m, ..
        } = c
            && formula == "C3H8O3"
        {
            mol += m;
        }
    }
    Ok(mol * molar("C3H8O3", elements)?)
}
