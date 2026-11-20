//! Crucible reduction and roasting tests, MET1a case A: the declared reaction
//! set, each step limited by its equilibrium direction and bound, by the
//! amounts in the crucible (charge, packing carbon, the air or gas that
//! reaches it) and by the heat supplied, with closed element and enthalpy
//! balances.
//!
//! Rates are not modelled: no rate coefficient has been confirmed for these
//! steps, so the result is the equilibrium *upper bound* of the test
//! (`equilibrium_bound`), and how far a real test gets in the given time is an
//! unverified estimate that this model does not make. The gas is equilibrated
//! with the charge at the furnace temperature and the solids are taken out
//! quenched (no re-equilibration on cooling).
//!
//! Heat: an isothermal test returns the external heat it needs; a fuel-fired
//! test (fixed heat input, usually zero) returns the temperature. The two are
//! never free together.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::element::ElementTable;

use super::{
    Error,
    equilibrium::{Equilibrium, element_totals, equilibrate},
    lot::{Component, Lot},
    thermo::{REFERENCE_K, Reaction, STANDARD_PA, Species, Thermochemistry, reaction_set},
};

/// Same estimate as `data/ch1a-sulfuric.toml` `air_oxygen_mole_fraction`;
/// the rest of the air is counted as N2 [simplification: argon as N2].
pub const AIR_OXYGEN_MOLE_FRACTION: f64 = 0.21;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrucibleCharge {
    /// Contents of the crucible.
    pub charge: Lot,
    /// Carbon packed around the crucible ("in charcoal"), if any.
    pub pack: Option<Lot>,
    /// Air that reaches the charge during the test, mol.
    pub air_mol: f64,
    /// Other supplied gas at 298.15 K (e.g. CO for a reduction test), mol.
    pub gas_mol: BTreeMap<Species, f64>,
    pub pressure_pa: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Heating {
    /// The furnace holds the temperature; the external heat is the result.
    Isothermal { temperature_k: f64 },
    /// The heat input is fixed (0 = only the charge's own fuel); the
    /// temperature is the result.
    FuelFired { external_heat_j: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReactionReport {
    pub id: String,
    pub delta_h_j_per_mol: f64,
    pub delta_g_j_per_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FurnaceResult {
    pub temperature_k: f64,
    pub equilibrium: Equilibrium,
    /// Solids taken out of the crucible (and pack residue), quenched.
    pub product: Lot,
    pub pack_residue: Option<Lot>,
    pub off_gas_mol: BTreeMap<Species, f64>,
    /// Charge + pack + air/gas at 298.15 K, J.
    pub enthalpy_in_j: f64,
    /// Products at the test temperature, J.
    pub enthalpy_out_j: f64,
    pub external_heat_j: f64,
    pub residual_j: f64,
    pub reactions: Vec<ReactionReport>,
    /// Always true: this is the equilibrium bound, rates are not modelled.
    pub equilibrium_bound: bool,
    /// Some property was interpolated between printed rows or estimated.
    pub estimated_data: bool,
    /// Unresolved materials (e.g. coke ash) passed through without heat data.
    pub inert_without_heat_data_kg: BTreeMap<String, f64>,
}

fn charge_species(lot: &Lot, into: &mut BTreeMap<Species, f64>) -> Result<Vec<Component>, Error> {
    let mut inert = Vec::new();
    for c in &lot.components {
        match c {
            Component::Phase { species, mol } => *into.entry(*species).or_insert(0.0) += mol,
            Component::Unresolved { .. } => inert.push(c.clone()),
            Component::Chemical { .. } => {
                return Err(Error::Input(
                    "crucible charge must be dry oxides, carbon and flux (dry the sample first)",
                ));
            }
            Component::Matrix { .. } => {
                return Err(Error::Input(
                    "raw organic matter is not a crucible charge (carbonize it first)",
                ));
            }
        }
    }
    if into.contains_key(&Species::FerrousOxide) {
        return Err(Error::Input(
            "stoichiometric FeO (fictive) is not a real phase; use wustite",
        ));
    }
    Ok(inert)
}

fn enthalpy(
    thermo: &Thermochemistry,
    amounts: &BTreeMap<Species, f64>,
    kelvin: f64,
) -> Result<(f64, bool), Error> {
    let mut h = 0.0;
    let mut estimated = false;
    for (s, n) in amounts {
        if *n == 0.0 {
            continue;
        }
        let p = thermo.at(*s, kelvin)?;
        estimated |= p.estimated;
        h += n * p.enthalpy_j_per_mol;
    }
    Ok((h, estimated))
}

/// Equilibrium at T with the calcite rule: above its printed range (1200 K)
/// calcite is left out when the total pressure is below its own
/// decomposition pressure at 1200 K (K > 1 there and rising, since the
/// decomposition is endothermic): it cannot be stable.
fn equilibrium_at(
    thermo: &Thermochemistry,
    amounts: &BTreeMap<Species, f64>,
    kelvin: f64,
    pressure_pa: f64,
) -> Result<Equilibrium, Error> {
    let (_, calcite_max) = thermo.range(Species::Calcite);
    if kelvin > calcite_max && element_totals(amounts).get("Ca").copied().unwrap_or(0.0) > 0.0 {
        let decomposition = Reaction {
            id: "calcite_decomposition",
            terms: vec![
                (Species::Calcite, -1.0),
                (Species::Lime, 1.0),
                (Species::CarbonDioxide, 1.0),
            ],
        };
        let k = decomposition.equilibrium_constant(thermo, calcite_max)?;
        let dh = decomposition.delta_h(thermo, calcite_max)?;
        if k * STANDARD_PA <= pressure_pa || dh <= 0.0 {
            return Err(Error::Range("calcite above its printed range"));
        }
        let mut without = amounts.clone();
        if let Some(n) = without.remove(&Species::Calcite) {
            // Convert to CaO + CO2 element-wise before equilibrating.
            *without.entry(Species::Lime).or_insert(0.0) += n;
            *without.entry(Species::CarbonDioxide).or_insert(0.0) += n;
        }
        return super::equilibrium::equilibrate_excluding(
            thermo,
            &without,
            kelvin,
            pressure_pa,
            &[Species::Calcite],
        );
    }
    equilibrate(thermo, amounts, kelvin, pressure_pa)
}

pub fn fire(
    thermo: &Thermochemistry,
    charge: &CrucibleCharge,
    heating: Heating,
    elements: &ElementTable,
) -> Result<FurnaceResult, Error> {
    if !super::nonnegative(charge.air_mol)
        || !(charge.pressure_pa.is_finite() && charge.pressure_pa > 0.0)
    {
        return Err(Error::Input(
            "air and pressure must be finite and nonnegative",
        ));
    }
    charge.charge.validate(elements)?;
    let mut amounts = BTreeMap::new();
    let mut inert = charge_species(&charge.charge, &mut amounts)?;
    let mut pack_amounts = BTreeMap::new();
    if let Some(pack) = &charge.pack {
        pack.validate(elements)?;
        inert.extend(charge_species(pack, &mut pack_amounts)?);
        if pack_amounts.keys().any(|s| *s != Species::Carbon) {
            return Err(Error::Input("packing must be carbon"));
        }
        for (s, n) in &pack_amounts {
            *amounts.entry(*s).or_insert(0.0) += n;
        }
    }
    for (s, n) in &charge.gas_mol {
        if !s.is_gas() || !super::nonnegative(*n) {
            return Err(Error::Input(
                "supplied gas must be gas species in nonnegative amounts",
            ));
        }
        *amounts.entry(*s).or_insert(0.0) += n;
    }
    *amounts.entry(Species::Oxygen).or_insert(0.0) += charge.air_mol * AIR_OXYGEN_MOLE_FRACTION;
    *amounts.entry(Species::Nitrogen).or_insert(0.0) +=
        charge.air_mol * (1.0 - AIR_OXYGEN_MOLE_FRACTION);
    amounts.retain(|_, n| *n > 0.0);
    let (h_in, mut estimated) = enthalpy(thermo, &amounts, REFERENCE_K)?;
    let state = |kelvin: f64| -> Result<(Equilibrium, f64, bool), Error> {
        let eq = equilibrium_at(thermo, &amounts, kelvin, charge.pressure_pa)?;
        let (h, est) = enthalpy(thermo, &eq.amounts_mol, kelvin)?;
        Ok((eq, h, est))
    };
    let (temperature_k, eq, h_out, est, external) = match heating {
        Heating::Isothermal { temperature_k } => {
            if !(temperature_k.is_finite() && temperature_k >= REFERENCE_K) {
                return Err(Error::Input("furnace temperature below room temperature"));
            }
            let (eq, h, est) = state(temperature_k)?;
            (temperature_k, eq, h, est, h - h_in)
        }
        Heating::FuelFired { external_heat_j } => {
            if !external_heat_j.is_finite() {
                return Err(Error::Input("heat input must be finite"));
            }
            let target = h_in + external_heat_j;
            let species: Vec<Species> = Species::EQUILIBRIUM
                .into_iter()
                .filter(|s| {
                    s.composition().iter().all(|(e, _)| {
                        element_totals(&amounts).get(*e).copied().unwrap_or(0.0) > 0.0
                    })
                })
                .filter(|s| *s != Species::Calcite)
                .collect();
            let mut high = thermo.common_maximum(species);
            let mut low = REFERENCE_K;
            let f = |k: f64| state(k).map(|(_, h, _)| h - target);
            if f(low)? > 0.0 {
                return Err(Error::Range(
                    "heat input too small for any equilibrium state",
                ));
            }
            if f(high)? < 0.0 {
                return Err(Error::Range(
                    "temperature would exceed the printed data range",
                ));
            }
            for _ in 0..80 {
                let mid = 0.5 * (low + high);
                if f(mid)? < 0.0 {
                    low = mid;
                } else {
                    high = mid;
                }
                if high - low < 1e-7 {
                    break;
                }
            }
            // The upper end of the bracket: enthalpy at or just above target.
            let (eq, h, est) = state(high)?;
            (high, eq, h, est, h - h_in)
        }
    };
    estimated |= est | eq.estimated_data;
    let residual = h_in + external - h_out;
    if residual.abs() > 1e-9 * h_in.abs().max(h_out.abs()).max(1.0) {
        return Err(Error::Balance(format!("enthalpy residual {residual} J")));
    }
    let before = element_totals(&amounts);
    let after = element_totals(&eq.amounts_mol);
    for (e, v) in &before {
        if (after.get(e).copied().unwrap_or(0.0) - v).abs() > 1e-9 * v.max(1e-12) {
            return Err(Error::Balance(format!("element {e} not conserved")));
        }
    }
    // Pack carbon that was not consumed stays as the pack residue; the
    // charge's own solids are the product.
    let charge_carbon = charge.charge.phase_mol(Species::Carbon);
    let pack_carbon: f64 = pack_amounts.values().sum();
    let carbon_left = eq.amount(Species::Carbon);
    let pack_left = if pack_carbon > 0.0 {
        // Carbon is consumed from the pack in proportion to what was there.
        carbon_left * pack_carbon / (pack_carbon + charge_carbon)
    } else {
        0.0
    };
    let mut product_components: Vec<Component> = eq
        .amounts_mol
        .iter()
        .filter(|(s, n)| !s.is_gas() && **n > 0.0)
        .map(|(s, n)| Component::Phase {
            species: *s,
            mol: if *s == Species::Carbon {
                n - pack_left
            } else {
                *n
            },
        })
        .filter(|c| !matches!(c, Component::Phase { mol, .. } if *mol <= 0.0))
        .collect();
    let mut pack_inert = Vec::new();
    let charge_inert = charge_species(&charge.charge, &mut BTreeMap::new())?;
    for c in &inert {
        if charge_inert.contains(c) {
            product_components.push(c.clone());
        } else {
            pack_inert.push(c.clone());
        }
    }
    let pack_residue = charge.pack.as_ref().map(|pack| {
        let mut components = vec![Component::Phase {
            species: Species::Carbon,
            mol: pack_left,
        }];
        components.extend(pack_inert);
        Lot::new(&pack.material, &pack.origin, components)
    });
    let product = Lot::new(
        "material.crucible_product",
        &charge.charge.origin,
        product_components,
    );
    let mut inert_kg = BTreeMap::new();
    for c in &inert {
        if let Component::Unresolved { record, mass_kg } = c {
            *inert_kg.entry(record.clone()).or_insert(0.0) += mass_kg;
        }
    }
    let present: Vec<Species> = eq.amounts_mol.keys().copied().collect();
    let mut reactions = Vec::new();
    for r in reaction_set() {
        if r.terms.iter().all(|(s, _)| present.contains(s)) {
            reactions.push(ReactionReport {
                id: r.id.into(),
                delta_h_j_per_mol: r.delta_h(thermo, temperature_k)?,
                delta_g_j_per_mol: r.delta_g(thermo, temperature_k)?,
            });
        }
    }
    Ok(FurnaceResult {
        temperature_k,
        off_gas_mol: eq
            .amounts_mol
            .iter()
            .filter(|(s, n)| s.is_gas() && **n > 0.0)
            .map(|(s, n)| (*s, *n))
            .collect(),
        equilibrium: eq,
        product,
        pack_residue,
        enthalpy_in_j: h_in,
        enthalpy_out_j: h_out,
        external_heat_j: external,
        residual_j: residual,
        reactions,
        equilibrium_bound: true,
        estimated_data: estimated,
        inert_without_heat_data_kg: inert_kg,
    })
}

/// pCO2/pCO of a gas in equilibrium with both solids of a CO reduction step
/// (one CO in, one CO2 out per formula as written): K of the step.
pub fn co2_to_co_ratio(
    thermo: &Thermochemistry,
    reaction: &Reaction,
    kelvin: f64,
) -> Result<f64, Error> {
    let co: f64 = reaction
        .terms
        .iter()
        .filter(|(s, _)| *s == Species::CarbonMonoxide)
        .map(|(_, n)| -n)
        .sum();
    let k = reaction.equilibrium_constant(thermo, kelvin)?;
    if co <= 0.0 {
        return Err(Error::Input("reaction does not consume CO"));
    }
    Ok(k.powf(1.0 / co))
}

/// Temperature at which calcite decomposes under the given CO2 partial
/// pressure (K = pCO2/P0), within the printed range; None if outside.
pub fn calcite_decomposition_temperature(
    thermo: &Thermochemistry,
    co2_pa: f64,
) -> Result<Option<f64>, Error> {
    let r = Reaction {
        id: "calcite_decomposition",
        terms: vec![
            (Species::Calcite, -1.0),
            (Species::Lime, 1.0),
            (Species::CarbonDioxide, 1.0),
        ],
    };
    let target = co2_pa / STANDARD_PA;
    let (mut low, mut high) = thermo.range(Species::Calcite);
    let f = |k: f64| r.equilibrium_constant(thermo, k).map(|v| v - target);
    if f(low)? > 0.0 || f(high)? < 0.0 {
        return Ok(None);
    }
    for _ in 0..100 {
        let mid = 0.5 * (low + high);
        if f(mid)? < 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(Some(0.5 * (low + high)))
}
