//! FAT1e (docs/design/fat1-soap.md, "FAT1e の設計"): glycerin recovery from
//! the spent lye under a grained soap. The alkali left is neutralized with
//! hydrochloric acid first and sulfuric acid for the rest, the water is boiled
//! off in open pans, the salt that crystallizes is taken out (to salt the next
//! batch), and crude glycerin is left.
//!
//! FAT1e.1: the sodium sulfate of sulfuric acid beyond what the crude's water
//! holds crystallizes with the salt as the pans boil, solved with the bundled
//! Pitzer model with both halite and thenardite (a salt lowers the other's
//! solubility). The salt goes back to the next salting; the sulfate leaves
//! with the mud and scum.
//!
//! Simplifications: the soap left in the lye was parted at take-out (it is in
//! the works' mud and scum), so no further soap is removed; salts dissolve in
//! the crude's water as in water alone (the glycerol does not lower them) at
//! the model's upper limit of 100 C (the liquor boils above it); the two
//! crystals part cleanly and carry no liquor; other solutes stay dissolved in
//! the crude; heats of neutralization, dilution and crystallization are not
//! counted.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use super::{Amounts, Error, Ion, Solid, causticize, check_conserved, molar, works::SoapBatchHeat};
use crate::{
    brine::{self, BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG, BrineInput, BrineOptions, GasBoundary},
    brine_purification::chained_charge_bound,
    element::ElementTable,
    fertilizer::{SO4_2MINUS_RECORD, SULFURIC_RECORD, THENARDITE_RECORD},
    metallurgy::lot::{Component, Lot},
    mixture::Mixture,
    species::Phase,
    units::Temperature,
};

/// Crude glycerin as it leaves the pans.
pub const MATERIAL_CRUDE_GLYCERIN: &str = "material.crude_glycerin";

/// The bundled provisional settings.
pub const RECOVERY_SOURCE: &str = include_str!("../../../../data/fat/glycerin-recovery.toml");

const CELSIUS_K: f64 = 273.15;
/// The temperature the salts crystallize at: the upper limit of the bundled
/// Pitzer model [simplification: the pans boil above it].
pub const CRYSTALLIZING_K: f64 = 373.15;
/// A salt beyond this many times its solubility alone crystallizes whatever
/// else is in the water, so it is held out of the solve.
const SOLVE_EXCESS: f64 = 1.05;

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

/// The halite and thenardite left solid, mol of NaCl and Na2SO4, when `nacl`
/// and `na2so4` mol share `water_mol` of water at the boil.
fn solve_salts(
    nacl: f64,
    na2so4: f64,
    water_mol: f64,
    elements: &ElementTable,
) -> Result<(f64, f64), Error> {
    let (db, pitzer) = causticize::databases()?;
    let mut inventory = Mixture::new();
    for (formula, phase, n) in [
        ("H2O", Phase::Liquid, water_mol),
        ("Na+", Phase::Aqueous, nacl + 2.0 * na2so4),
        ("Cl-", Phase::Aqueous, nacl),
        ("SO4^2-", Phase::Aqueous, na2so4),
    ] {
        if n > 0.0 {
            causticize::put(
                &mut inventory,
                causticize::species(formula, phase, elements)?,
                n,
            )?;
        }
    }
    let bound = chained_charge_bound(&inventory).map_err(|x| Error::Data(x.to_string()))?;
    let result = brine::equilibrate(
        &BrineInput {
            inventory,
            temperature: Temperature(CRYSTALLIZING_K),
            gas: GasBoundary::None,
        },
        db,
        pitzer,
        elements,
        &BrineOptions {
            enabled_solids: ["halite", "thenardite"].map(str::to_owned).to_vec(),
            tolerance: 1e-13,
            reuse_activity_state: true,
            input_charge_tolerance_c: bound.max(1e-8),
            ..BrineOptions::default()
        },
    )
    .map_err(|_| Error::Solve("the salts' equilibrium did not converge"))?;
    if result.ionic_strength_mol_per_kg > BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG {
        return Err(Error::Range("lye outside the aqueous equilibrium data"));
    }
    let solid = |formula: &str| -> Result<f64, Error> {
        let s = causticize::species(formula, Phase::Solid, elements)?;
        Ok(result.inventory.amount(&s).0)
    };
    Ok((solid("NaCl")?, solid("Na2SO4")?))
}

/// The solubilities of sodium chloride and of sodium sulfate, each alone, at
/// the boil, mol per kg of water.
pub fn solubilities_at_boil(elements: &ElementTable) -> Result<(f64, f64), Error> {
    static S: OnceLock<Result<(f64, f64), Error>> = OnceLock::new();
    S.get_or_init(|| {
        let water = 1.0 / molar("H2O", elements)?;
        let (salt, _) = solve_salts(8.0, 0.0, water, elements)?;
        let (_, sulfate) = solve_salts(0.0, 4.0, water, elements)?;
        if salt <= 0.0 || sulfate <= 0.0 {
            return Err(Error::Data("salt solubilities at the boil".into()));
        }
        Ok((8.0 - salt, 4.0 - sulfate))
    })
    .as_ref()
    .copied()
    .map_err(Clone::clone)
}

/// What crystallizes, mol of NaCl and of Na2SO4, when the salts are boiled
/// down to `water_mol` of water.
fn crystallize(
    nacl: f64,
    na2so4: f64,
    water_mol: f64,
    elements: &ElementTable,
) -> Result<(f64, f64), Error> {
    if water_mol <= 0.0 {
        return Ok((nacl, na2so4));
    }
    let water_kg = water_mol * molar("H2O", elements)?;
    let (salt, sulfate) = solubilities_at_boil(elements)?;
    let nacl_in = nacl.min(SOLVE_EXCESS * salt * water_kg);
    let na2so4_in = na2so4.min(SOLVE_EXCESS * sulfate * water_kg);
    if nacl_in <= 0.0 && na2so4_in <= 0.0 {
        return Ok((0.0, 0.0));
    }
    let (solid_nacl, solid_na2so4) = solve_salts(nacl_in, na2so4_in, water_mol, elements)?;
    Ok((
        (nacl - nacl_in + solid_nacl).clamp(0.0, nacl),
        (na2so4 - na2so4_in + solid_na2so4).clamp(0.0, na2so4),
    ))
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
    /// The sodium sulfate that crystallized out with it, solid Na2SO4.
    pub sulfate: Lot,
    /// The water boiled off and the carbon dioxide, mol by formula.
    pub off_gas_mol: BTreeMap<String, f64>,
    pub glycerol_kg: f64,
    pub crude_kg: f64,
    /// Glycerol share of the crude's mass.
    pub purity: f64,
    pub recovered_salt_kg: f64,
    pub recovered_sulfate_kg: f64,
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

    // 3. Boil down to the water per glycerol that gives the target purity
    // with only salt saturated in it; the salt and the sodium sulfate the
    // water cannot hold crystallize. The sulfate takes its sodium first; the
    // rest of the sodium goes with the chloride.
    let water_molar = molar("H2O", elements)?;
    let salt_molar = molar("NaCl", elements)?;
    let glycerol_kg = a.glycerol * molar("C3H8O3", elements)?;
    let (solubility, _) = solubilities_at_boil(elements)?;
    let water_per_glycerol =
        (1.0 / p.crude.glycerol_mass_fraction - 1.0) / (1.0 + solubility * salt_molar);
    let water_before_kg = a.water * water_molar;
    let water_kg = (water_per_glycerol * glycerol_kg).min(water_before_kg);
    let sulfate_salt = sulfate.min(0.5 * a.ion(Ion::Sodium));
    let salt_mol = (a.ion(Ion::Sodium) - 2.0 * sulfate_salt)
        .max(0.0)
        .min(a.ion(Ion::Chloride));
    let (crystals, sulfate_crystals) =
        crystallize(salt_mol, sulfate_salt, water_kg / water_molar, elements)?;
    *a.ion_mut(Ion::Sodium) -= crystals + 2.0 * sulfate_crystals;
    *a.ion_mut(Ion::Chloride) -= crystals;
    sulfate -= sulfate_crystals;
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
    let sulfate_solid = (sulfate_crystals > 0.0).then(|| Component::Chemical {
        record: THENARDITE_RECORD.into(),
        formula: "Na2SO4".into(),
        phase: "s".into(),
        mol: sulfate_crystals,
    });
    let sulfate_lot = Lot::new(
        THENARDITE_RECORD,
        &origin,
        sulfate_solid.into_iter().collect(),
    );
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
        &[&crude, &salt, &sulfate_lot],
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
        recovered_sulfate_kg: sulfate_crystals * molar("Na2SO4", elements)?,
        crude,
        salt,
        sulfate: sulfate_lot,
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
