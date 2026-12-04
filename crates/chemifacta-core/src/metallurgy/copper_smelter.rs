//! MET2b-3: the gases and the fuel of the dry copper works
//! (docs/process/MET2b-3.md).
//!
//! The roast, the matte smelting and the converter of MET2b-2 give the sulfur
//! that left as SO2 and the oxygen the air gave. The furnace's gas is that
//! SO2 with the air it left with: the process air that did not burn
//! anything, and the air that leaks into the furnace (roaster) or the hood
//! (converter) [暫定, `[gas]` of `copper-sulfide.toml`]. **The SO2 share of a
//! gas is calculated from the mole balance of the day, never set**: a leaner
//! furnace gives a leaner gas.
//!
//! [簡略化] No SO3 is formed (printed gases hold 3 to 10 % of the SO2 as SO3,
//! Lunge 1891 p.319); the dry air is 21 % O2 and 79 % N2.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    electro::copper_refining::species::{Inv, Sp},
    element::ElementTable,
};

use super::{
    Error,
    copper_sulfide::{BLISTER_RECORD, ConverterResult, FuelValues, GasValues, RoastResult},
    lot::Lot,
};

/// A furnace gas: formula -> mol (SO2, O2, N2, CO2, CO, H2O).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GasStream {
    pub mol: BTreeMap<String, f64>,
}

impl GasStream {
    pub fn total_mol(&self) -> f64 {
        self.mol.values().sum()
    }

    pub fn amount(&self, formula: &str) -> f64 {
        self.mol.get(formula).copied().unwrap_or(0.0)
    }

    /// The mole fraction of SO2 in the gas (0 for an empty gas).
    pub fn so2_fraction(&self) -> f64 {
        let total = self.total_mol();
        if total > 0.0 {
            self.amount("SO2") / total
        } else {
            0.0
        }
    }

    fn put(&mut self, formula: &str, mol: f64) {
        if mol > 0.0 && mol.is_finite() {
            *self.mol.entry(formula.to_owned()).or_default() += mol;
        }
    }
}

/// Mol of N2 that come with 1 mol of O2 of dry air.
fn n2_per_o2(g: &GasValues) -> f64 {
    (1.0 - g.air_oxygen_mole_fraction) / g.air_oxygen_mole_fraction
}

/// The gas of a roast: the SO2 made, the oxygen that burned nothing, and the
/// nitrogen of the process air and of the air that leaked in.
pub fn roaster_gas(r: &RoastResult, g: &GasValues) -> GasStream {
    let air_o2 = r.o2_supplied_mol * (1.0 + g.roaster_leak_air_ratio);
    let mut gas = GasStream::default();
    gas.put("SO2", r.so2_mol);
    gas.put("O2", (air_o2 - r.o2_consumed_mol).max(0.0));
    gas.put("N2", air_o2 * n2_per_o2(g));
    gas
}

/// The gas of a converter: its SO2, CO2 and steam (and the SO2 of the
/// blister's residual sulfur, `finish_so2_mol`, which burns off as the copper
/// is poured), the oxygen of the hood's air that burned nothing, and the
/// nitrogen of the blast and of that air.
pub fn converter_gas(r: &ConverterResult, finish_so2_mol: f64, g: &GasValues) -> GasStream {
    let air_o2 = (r.air_o2_mol + finish_so2_mol) * (1.0 + g.converter_hood_leak_air_ratio);
    let mut gas = GasStream::default();
    for (formula, mol) in &r.gas_mol {
        gas.put(formula, *mol);
    }
    gas.put("SO2", finish_so2_mol);
    gas.put("O2", air_o2 - r.air_o2_mol - finish_so2_mol);
    gas.put("N2", air_o2 * n2_per_o2(g));
    gas
}

/// The converter's blister as the copper refining cell takes it (its species:
/// solid Cu, Ag and Fe), with the sulfur it still holds burnt off to SO2 as
/// the copper is poured [簡略化: the cell has no sulfide species, and the
/// residual sulfur of a blister, about 0.1 %, leaves with the gas]: (the
/// refinery-ready lot, mol SO2 burnt off).
pub fn finished_blister(r: &ConverterResult, e: &ElementTable) -> Result<(Lot, f64), Error> {
    let mol = r.blister.element_mol(e)?;
    let get = |el: &str| mol.get(el).copied().unwrap_or(0.0);
    if mol
        .keys()
        .any(|k| !matches!(k.as_str(), "Cu" | "Ag" | "Fe" | "S"))
    {
        return Err(Error::Input(
            "the blister holds an element the cell has no species for",
        ));
    }
    let mut inv = Inv::default();
    inv.add(Sp::Cu, get("Cu"));
    inv.add(Sp::Ag, get("Ag"));
    inv.add(Sp::Fe, get("Fe"));
    let lot = inv.lot(BLISTER_RECORD, "copper-converter");
    Ok((lot, get("S")))
}

/// The gas of the matte furnace: its smelting gas and the fuel's flue gas,
/// with the nitrogen of the air that burns the sulfur and the fuel and of the
/// excess air [暫定]. Reported only: this gas is too lean to feed a chamber
/// (Hofman 1914 p.70: the reverberatory gases hold under 1 % SO2).
pub fn furnace_gas(
    smelting_gas_mol: &BTreeMap<String, f64>,
    smelting_air_o2_mol: f64,
    fuel_gas_mol: &BTreeMap<String, f64>,
    fuel_air_o2_mol: f64,
    g: &GasValues,
) -> GasStream {
    let mut gas = GasStream::default();
    for (formula, mol) in smelting_gas_mol.iter().chain(fuel_gas_mol) {
        if formula != "N2" && formula != "O2" {
            gas.put(formula, *mol);
        }
    }
    let air_o2 = (smelting_air_o2_mol + fuel_air_o2_mol) * (1.0 + g.furnace_excess_air_ratio);
    gas.put("O2", air_o2 - smelting_air_o2_mol - fuel_air_o2_mol);
    gas.put("N2", air_o2 * n2_per_o2(g));
    gas
}

/// Coal of the roast, kg per kg of ore, by the ore's sulfur (mass fraction):
/// none for an ore that burns by itself, the lean ore's figure below, a
/// straight line between [暫定; H: an ore of 28 % S or more burns alone, one
/// below 15 % takes fuel].
pub fn roast_coal_kg_per_kg_ore(sulfur_mass_fraction: f64, f: &FuelValues) -> f64 {
    let (rich, lean) = (
        f.roast_coal_rich_sulfur_fraction,
        f.roast_coal_lean_sulfur_fraction,
    );
    if sulfur_mass_fraction >= rich {
        0.0
    } else if sulfur_mass_fraction <= lean {
        f.roast_coal_kg_per_kg_ore_lean
    } else {
        f.roast_coal_kg_per_kg_ore_lean * (rich - sulfur_mass_fraction) / (rich - lean)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metallurgy::copper_sulfide::Values;

    #[test]
    fn roast_coal_follows_the_ore_sulfur() {
        let v = Values::bundled().unwrap();
        let f = &v.fuel;
        assert_eq!(roast_coal_kg_per_kg_ore(0.30, f), 0.0);
        assert_eq!(roast_coal_kg_per_kg_ore(0.10, f), 0.09);
        let mid = roast_coal_kg_per_kg_ore(0.215, f);
        assert!((mid - 0.045).abs() < 1e-12);
    }

    #[test]
    fn a_leaky_furnace_gives_a_leaner_gas() {
        let v = Values::bundled().unwrap();
        let mut leak = v.gas.clone();
        let r = RoastResult {
            calcine: crate::metallurgy::lot::Lot::new("m", "o", Vec::new()),
            so2_mol: 1.0,
            o2_supplied_mol: 1.0,
            o2_consumed_mol: 1.0,
            o2_unreacted_mol: 0.0,
            pyrite_burnt: 0.0,
            chalcopyrite_burnt: 0.0,
            cu2s_oxidised: 0.0,
            sulfur_removed: 0.0,
            reaction_enthalpy_j: None,
            heat_requirement_j: None,
            duration_s: 0.0,
            atmosphere_exchange_mol: BTreeMap::new(),
        };
        leak.roaster_leak_air_ratio = 0.0;
        let tight = roaster_gas(&r, &leak).so2_fraction();
        let loose = roaster_gas(&r, &v.gas).so2_fraction();
        assert!(tight > loose);
        // All the oxygen used, no leak: SO2 over SO2 and its air's nitrogen.
        assert!((tight - 1.0 / (1.0 + 79.0 / 21.0)).abs() < 1e-12);
    }
}
