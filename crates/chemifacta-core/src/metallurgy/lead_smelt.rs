//! MET3a-2: the lead blast furnace (溶鉱炉), operating-value model. No
//! equilibrium is computed (PbO has no printed liquid rows above 1000 K, so
//! the furnace's reactions are not evaluated); the element destinations, the
//! coke ratio and the slag composition are the source's operating values in
//! `data/metallurgy/lead-smelting.toml`, and the lead and silver balances
//! close by construction (docs/process/MET3a-2.md).
//!
//! The three sourced slag fractions (SiO2, FeO, CaO) are of the base slag;
//! the zinc oxide and the lead oxide that go to the slag are added on top.
//!
//! Charge: galena ore (PbS, sphalerite ZnS, pyrite FeS2, silver sulfide Ag2S,
//! quartz gangue) with the hematite and limestone flux that the slag
//! composition needs, and coke at 12 % of the charge. Products: lead bullion
//! (lead and silver, the silver is kept in the lot), a slag (SiO2, FeO, CaO,
//! ZnO and the lead oxide that went to it), dust and matte (lead, silver and
//! sulfur), and the top gas (SO2, CO, CO2 and the nitrogen of the blast air).
//! The blast air's oxygen is the balance of oxygen atoms; it must be
//! nonnegative. No heat is reported [simplification: not evaluated].
//! Deterministic: fixed orders, no randomness.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{
    element::ElementTable,
    metallurgy::{
        Error,
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
    },
};

pub const SMELT_SOURCE: &str = include_str!("../../../../data/metallurgy/lead-smelting.toml");

/// Ledger records of the furnace's materials and products.
pub const BULLION_RECORD: &str = "material.lead_bullion";
pub const SLAG_RECORD: &str = "material.lead_blast_slag";
pub const DUST_RECORD: &str = "material.lead_furnace_dust";

/// The operating values of the blast furnace (data/metallurgy/lead-smelting.toml).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmeltValues {
    pub schema_version: u32,
    pub classification: String,
    pub coke_share_of_charge: f64,
    pub lead_to_bullion: f64,
    pub lead_to_slag: f64,
    pub lead_to_dust_matte: f64,
    pub silver_to_bullion: f64,
    pub silver_to_slag: f64,
    pub silver_to_dust_matte: f64,
    pub sulfur_to_so2: f64,
    pub sulfur_to_dust_matte: f64,
    pub slag_sio2_fraction: f64,
    pub slag_feo_fraction: f64,
    pub slag_cao_fraction: f64,
}

impl SmeltValues {
    pub fn bundled() -> Result<Self, Error> {
        let v: Self = toml::from_str(SMELT_SOURCE)
            .map_err(|e| Error::Data(format!("lead smelting values: {e}")))?;
        v.validate()?;
        Ok(v)
    }

    pub fn validate(&self) -> Result<(), Error> {
        let frac = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let sums = (self.lead_to_bullion + self.lead_to_slag + self.lead_to_dust_matte - 1.0).abs()
            < 1e-9
            && (self.silver_to_bullion + self.silver_to_slag + self.silver_to_dust_matte - 1.0)
                .abs()
                < 1e-9
            && (self.sulfur_to_so2 + self.sulfur_to_dust_matte - 1.0).abs() < 1e-9;
        let slag = (self.slag_sio2_fraction + self.slag_feo_fraction + self.slag_cao_fraction)
            <= 1.0 + 1e-9
            && self.slag_sio2_fraction > 0.0;
        if self.schema_version != 1
            || !(0.0..=1.0).contains(&self.coke_share_of_charge)
            || ![
                self.lead_to_bullion,
                self.lead_to_slag,
                self.lead_to_dust_matte,
                self.silver_to_bullion,
                self.silver_to_slag,
                self.silver_to_dust_matte,
                self.sulfur_to_so2,
                self.sulfur_to_dust_matte,
                self.slag_sio2_fraction,
                self.slag_feo_fraction,
                self.slag_cao_fraction,
            ]
            .iter()
            .all(|x| frac(*x))
            || !sums
            || !slag
        {
            return Err(Error::Data("lead smelting values are inconsistent".into()));
        }
        Ok(())
    }
}

/// Mol of each element-bearing item of a charge, read from its components.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Charge {
    pb: f64,
    ag: f64,
    s: f64,
    zn: f64,
    fe_pyrite: f64,
    sio2: f64,
}

fn chemical(lot: &Lot, formula: &str) -> f64 {
    lot.components
        .iter()
        .filter_map(|c| match c {
            Component::Chemical {
                formula: f, mol, ..
            } if f == formula => Some(*mol),
            _ => None,
        })
        .sum()
}

fn phase(lot: &Lot, species: Species) -> f64 {
    lot.phase_mol(species)
}

fn read_ore(ore: &Lot) -> Result<Charge, Error> {
    for c in &ore.components {
        match c {
            Component::Chemical { formula, .. }
                if matches!(formula.as_str(), "PbS" | "ZnS" | "FeS2" | "Ag2S" | "SiO2") => {}
            Component::Phase {
                species: Species::Quartz,
                ..
            } => {}
            _ => return Err(Error::Input("the lead blast furnace takes galena ore only")),
        }
    }
    let pbs = chemical(ore, "PbS");
    let ag2s = chemical(ore, "Ag2S");
    Ok(Charge {
        pb: pbs + 0.0,
        ag: 2.0 * ag2s,
        s: pbs + ag2s + 2.0 * chemical(ore, "FeS2") + chemical(ore, "ZnS"),
        zn: chemical(ore, "ZnS"),
        fe_pyrite: chemical(ore, "FeS2"),
        sio2: chemical(ore, "SiO2") + phase(ore, Species::Quartz),
    })
}

/// The flux and coke a charge of `ore` needs (mol, and the coke in kg).
#[derive(Debug, Clone, PartialEq)]
pub struct Needs {
    pub hematite_mol: f64,
    pub calcite_mol: f64,
    pub coke_mol: f64,
    /// Mass of the charge the coke is a share of (ore + flux), kg.
    pub charge_kg: f64,
}

/// The hematite, limestone and coke the slag composition needs for this ore.
pub fn needs(ore: &Lot, values: &SmeltValues, e: &ElementTable) -> Result<Needs, Error> {
    values.validate()?;
    let c = read_ore(ore)?;
    let m = |f: &str| species_molar_mass_formula(f, e);
    let slag_kg = c.sio2 * m("SiO2")? / values.slag_sio2_fraction;
    let feo_kg = values.slag_feo_fraction * slag_kg;
    let cao_kg = values.slag_cao_fraction * slag_kg;
    let feo_mol = feo_kg / m("FeO")?;
    // Iron from pyrite is the first iron of the slag; hematite gives the rest.
    let hematite_mol = (feo_mol - c.fe_pyrite).max(0.0) / 2.0;
    let calcite_mol = cao_kg / m("CaO")?;
    let flux_kg = hematite_mol * m("Fe2O3")? + calcite_mol * m("CaCO3")?;
    let charge_kg = ore_mass_kg(ore, e)? + flux_kg;
    let coke_mol = values.coke_share_of_charge * charge_kg / m("C")?;
    Ok(Needs {
        hematite_mol,
        calcite_mol,
        coke_mol,
        charge_kg,
    })
}

fn ore_mass_kg(ore: &Lot, e: &ElementTable) -> Result<f64, Error> {
    ore.mass_kg(e)
}

/// A furnace day's products and gases.
#[derive(Debug, Clone, PartialEq)]
pub struct SmeltResult {
    pub bullion: Lot,
    pub slag: Lot,
    pub dust: Lot,
    /// Gases to the top: formula -> mol (SO2, CO, CO2, N2).
    pub gas_mol: BTreeMap<String, f64>,
    /// Oxygen of the blast air, mol O2 (the balance of oxygen atoms).
    pub air_o2_mol: f64,
    pub lead_recovery: f64,
    pub silver_recovery: f64,
    /// Heat is not evaluated (no PbO liquid rows above 1000 K).
    pub heat_evaluated: bool,
}

/// Smelt a charge of `ore` with the exact flux and coke of [`needs`]. The
/// flux lots must hold exactly those amounts (within 1e-9 relative).
pub fn smelt(
    ore: &Lot,
    hematite: &Lot,
    calcite: &Lot,
    coke: &Lot,
    values: &SmeltValues,
    e: &ElementTable,
) -> Result<SmeltResult, Error> {
    let need = needs(ore, values, e)?;
    let c = read_ore(ore)?;
    let exact = |lot: &Lot, species: Species, mol: f64| -> Result<(), Error> {
        let have = phase(lot, species);
        let other: f64 = lot
            .components
            .iter()
            .filter(|x| !matches!(x, Component::Phase { species: s, .. } if *s == species))
            .map(|x| match x {
                Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol,
                _ => 0.0,
            })
            .sum();
        if other > 0.0 || (have - mol).abs() > 1e-9 * (1.0 + mol) {
            return Err(Error::Input("the flux does not match the charge"));
        }
        Ok(())
    };
    exact(hematite, Species::Hematite, need.hematite_mol)?;
    exact(calcite, Species::Calcite, need.calcite_mol)?;
    exact(coke, Species::Carbon, need.coke_mol)?;

    let v = values;
    // Destinations of the metals and sulfur.
    let pb_bullion = v.lead_to_bullion * c.pb;
    let pb_slag = v.lead_to_slag * c.pb;
    let pb_dust = v.lead_to_dust_matte * c.pb;
    let ag_bullion = v.silver_to_bullion * c.ag;
    let ag_slag = v.silver_to_slag * c.ag;
    let ag_dust = v.silver_to_dust_matte * c.ag;
    let s_so2 = v.sulfur_to_so2 * c.s;
    let s_dust = v.sulfur_to_dust_matte * c.s;
    // Slag oxides: SiO2 (all the gangue), FeO, CaO, ZnO, and the PbO.
    let sio2 = c.sio2;
    let feo = need.hematite_mol * 2.0 + c.fe_pyrite;
    let cao = need.calcite_mol;
    let zno = c.zn;
    // Gases: CO from all the coke carbon, CO2 from the limestone, SO2.
    let co = need.coke_mol;
    let co2 = need.calcite_mol;
    // Oxygen atoms: out (products) minus in (charge oxides).
    let o_out = 2.0 * s_so2 + co + 2.0 * co2 + 2.0 * sio2 + feo + cao + zno + pb_slag;
    let o_in = 3.0 * need.hematite_mol + 3.0 * need.calcite_mol + 2.0 * sio2;
    let o_air = o_out - o_in;
    if o_air < -1e-9 {
        return Err(Error::Balance(
            "the charge gives more oxygen than it takes".into(),
        ));
    }
    let air_o2 = o_air.max(0.0) / 2.0;
    let n2 = air_o2 * 79.0 / 21.0;

    let slag = Lot::new(
        SLAG_RECORD,
        "lead-blast-furnace",
        [
            ("substance.quartz", "SiO2", "s", sio2),
            ("substance.ferrous_oxide", "FeO", "s", feo),
            ("species.legacy_024", "CaO", "s", cao),
            ("substance.zincite", "ZnO", "s", zno),
            ("substance.lead_oxide", "PbO", "s", pb_slag),
            ("substance.silver", "Ag", "s", ag_slag),
        ]
        .into_iter()
        .filter(|(_, _, _, mol)| *mol > 0.0)
        .map(|(record, formula, phase, mol)| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol,
        })
        .collect(),
    );
    let bullion = Lot::new(
        BULLION_RECORD,
        "lead-blast-furnace",
        [
            ("substance.lead", "Pb", "l", pb_bullion),
            ("substance.silver", "Ag", "s", ag_bullion),
        ]
        .into_iter()
        .filter(|(_, _, _, mol)| *mol > 0.0)
        .map(|(record, formula, phase, mol)| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol,
        })
        .collect(),
    );
    let dust = Lot::new(
        DUST_RECORD,
        "lead-blast-furnace",
        [
            ("substance.lead", "Pb", "s", pb_dust),
            ("substance.silver", "Ag", "s", ag_dust),
            ("element.s", "S", "s", s_dust),
        ]
        .into_iter()
        .filter(|(_, _, _, mol)| *mol > 0.0)
        .map(|(record, formula, phase, mol)| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol,
        })
        .collect(),
    );
    let mut gas_mol = BTreeMap::new();
    for (formula, mol) in [("SO2", s_so2), ("CO", co), ("CO2", co2), ("N2", n2)] {
        if mol > 0.0 {
            gas_mol.insert(formula.to_owned(), mol);
        }
    }
    let lead_in = c.pb;
    let silver_in = c.ag;
    Ok(SmeltResult {
        bullion,
        slag,
        dust,
        gas_mol,
        air_o2_mol: air_o2,
        lead_recovery: if lead_in > 0.0 {
            pb_bullion / lead_in
        } else {
            0.0
        },
        silver_recovery: if silver_in > 0.0 {
            ag_bullion / silver_in
        } else {
            0.0
        },
        heat_evaluated: false,
    })
}
