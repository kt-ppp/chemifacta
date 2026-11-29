//! The bleaching powder chamber: chlorine passed over slaked lime.
//!
//! `Ca(OH)2 + Cl2 -> CaCl(OCl)·H2O` while the lime has room
//! (`max_chlorine_per_lime`, product about 35-36 % available chlorine), taking
//! `chlorine_recovery` of the chlorine fed [provisional]; the rest leaves with
//! the other gases. Carbon dioxide in the gas then turns free lime into
//! carbonate (`Ca(OH)2 + CO2 -> CaCO3 + H2O`). Above 55 °C the hypochlorite
//! turns into chlorate and chloride
//! (`6 CaCl(OCl)·H2O -> Ca(ClO3)2 + 5 CaCl2 + 6 H2O`) [provisional rate], so
//! the strength falls. The chamber holds the temperature given (the heat of
//! absorption is not evaluated [simplification]); the water vapour of the gas
//! passes on [simplification].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    ANODE_GAS, BLEACHING_POWDER, CALCITE_RECORD, CALCIUM_CHLORATE_RECORD, CALCIUM_CHLORIDE_RECORD,
    CALCIUM_HYDROXIDE_RECORD, CHLORINE_RECORD, CO2_RECORD, HYPOCHLORITE_RECORD, O2_GAS_RECORD,
    STEAM_RECORD, WATER_RECORD,
    params::{molar_mass, params},
};
use crate::{
    electro::{Error, check_conservation},
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BleachSettings {
    pub temperature_k: f64,
    /// Time the lime stands in the gas, s.
    pub exposure_s: f64,
}

/// The solids and water of the chamber's charge, mol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct LimeCharge {
    pub calcium_hydroxide_mol: f64,
    pub hypochlorite_mol: f64,
    pub water_mol: f64,
    pub carbonate_mol: f64,
    pub calcium_chloride_mol: f64,
    pub calcium_chlorate_mol: f64,
}

impl LimeCharge {
    pub fn from_lot(lot: &Lot, elements: &ElementTable) -> Result<Self, Error> {
        lot.validate(elements)?;
        let mut c = Self::default();
        for comp in &lot.components {
            let Component::Chemical {
                record,
                formula,
                phase,
                mol,
            } = comp
            else {
                return Err(Error::Input("not slaked lime or bleaching powder"));
            };
            let slot = match (record.as_str(), formula.as_str(), phase.as_str()) {
                (CALCIUM_HYDROXIDE_RECORD, "Ca(OH)2", "s") => &mut c.calcium_hydroxide_mol,
                (HYPOCHLORITE_RECORD, "CaCl2O.H2O", "s") => &mut c.hypochlorite_mol,
                (WATER_RECORD, "H2O", "l") => &mut c.water_mol,
                (CALCITE_RECORD, "CaCO3", "s") => &mut c.carbonate_mol,
                (CALCIUM_CHLORIDE_RECORD, "CaCl2", "s") => &mut c.calcium_chloride_mol,
                (CALCIUM_CHLORATE_RECORD, "Ca(ClO3)2", "s") => &mut c.calcium_chlorate_mol,
                _ => return Err(Error::Input("not slaked lime or bleaching powder")),
            };
            *slot += mol;
        }
        if c.calcium_hydroxide_mol + c.hypochlorite_mol <= 0.0 {
            return Err(Error::Input("no lime in the charge"));
        }
        Ok(c)
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        let components = [
            (
                HYPOCHLORITE_RECORD,
                "CaCl2O.H2O",
                "s",
                self.hypochlorite_mol,
            ),
            (
                CALCIUM_HYDROXIDE_RECORD,
                "Ca(OH)2",
                "s",
                self.calcium_hydroxide_mol,
            ),
            (WATER_RECORD, "H2O", "l", self.water_mol),
            (CALCITE_RECORD, "CaCO3", "s", self.carbonate_mol),
            (
                CALCIUM_CHLORIDE_RECORD,
                "CaCl2",
                "s",
                self.calcium_chloride_mol,
            ),
            (
                CALCIUM_CHLORATE_RECORD,
                "Ca(ClO3)2",
                "s",
                self.calcium_chlorate_mol,
            ),
        ]
        .into_iter()
        .filter(|x| x.3 > 0.0)
        .map(|(record, formula, phase, mol)| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol,
        })
        .collect();
        Lot::new(material, origin, components)
    }

    /// Chlorine the lime can still take, mol.
    pub fn room_mol(&self) -> Result<f64, Error> {
        let r = params()?.bleach.max_chlorine_per_lime;
        Ok(
            (r * (self.calcium_hydroxide_mol + self.hypochlorite_mol) - self.hypochlorite_mol)
                .clamp(0.0, self.calcium_hydroxide_mol),
        )
    }
}

/// Anode gas read as `[Cl2, O2, CO2, H2O]`, mol.
fn chlorine_gas(lot: &Lot, elements: &ElementTable) -> Result<[f64; 4], Error> {
    lot.validate(elements)?;
    let mut g = [0.0; 4];
    for comp in &lot.components {
        let Component::Chemical {
            record,
            formula,
            phase,
            mol,
        } = comp
        else {
            return Err(Error::Input("the gas fed to the chamber is the anode gas"));
        };
        let i = match (record.as_str(), formula.as_str(), phase.as_str()) {
            (CHLORINE_RECORD, "Cl2", "g") => 0,
            (O2_GAS_RECORD, "O2", "g") => 1,
            (CO2_RECORD, "CO2", "g") => 2,
            (STEAM_RECORD, "H2O", "g") => 3,
            _ => return Err(Error::Input("the gas fed to the chamber is the anode gas")),
        };
        g[i] += mol;
    }
    if g[0] <= 0.0 {
        return Err(Error::Input("no chlorine in the gas"));
    }
    Ok(g)
}

/// Backend truth of one pass through the chamber.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BleachReport {
    pub chlorine_fed_mol: f64,
    pub chlorine_taken_mol: f64,
    pub chlorine_left_mol: f64,
    pub carbon_dioxide_taken_mol: f64,
    pub hypochlorite_decomposed_mol: f64,
    /// Chlorine set free by acid per mass of product.
    pub available_chlorine_mass_fraction: f64,
    pub product_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BleachResult {
    pub product: Lot,
    /// The chlorine not taken up and the other gases.
    pub off_gas: Lot,
    pub report: BleachReport,
}

/// Available chlorine (as Cl2) of a lime charge per mass of the charge.
pub fn available_chlorine_fraction(lime: &Lot, elements: &ElementTable) -> Result<f64, Error> {
    let c = LimeCharge::from_lot(lime, elements)?;
    Ok(c.hypochlorite_mol * molar_mass("Cl2")? / lime.mass_kg(elements)?)
}

/// Pass `gas` (anode gas) over `lime`.
pub fn absorb(
    lime: &Lot,
    gas: &Lot,
    settings: BleachSettings,
    elements: &ElementTable,
) -> Result<BleachResult, Error> {
    let p = params()?.bleach;
    let t = settings.temperature_k;
    if !(t.is_finite() && (p.minimum_k..=p.maximum_k).contains(&t)) {
        return Err(Error::Range("chamber temperature outside the model"));
    }
    if !(settings.exposure_s.is_finite() && settings.exposure_s >= 0.0) {
        return Err(Error::Input("exposure time must be nonnegative"));
    }
    let mut c = LimeCharge::from_lot(lime, elements)?;
    let [cl2, o2, co2, steam] = chlorine_gas(gas, elements)?;
    let taken = (p.chlorine_recovery * cl2).min(c.room_mol()?);
    c.calcium_hydroxide_mol -= taken;
    c.hypochlorite_mol += taken;
    let carbonated = co2.min(c.calcium_hydroxide_mol);
    c.calcium_hydroxide_mol -= carbonated;
    c.carbonate_mol += carbonated;
    c.water_mol += carbonated;
    let mut decomposed = 0.0;
    if t > p.decomposition_onset_k {
        let x =
            (t - p.decomposition_onset_k) / (p.decomposition_reference_k - p.decomposition_onset_k);
        let k_per_h = p.decomposition_rate_per_h_at_reference * x * x;
        let share = -(-k_per_h * settings.exposure_s / 3600.0).exp_m1();
        decomposed = share * c.hypochlorite_mol;
        c.hypochlorite_mol -= decomposed;
        c.calcium_chlorate_mol += decomposed / 6.0;
        c.calcium_chloride_mol += 5.0 / 6.0 * decomposed;
        c.water_mol += decomposed;
    }
    let product = c.lot(BLEACHING_POWDER, &lime.origin);
    let off_gas = Lot::new(
        ANODE_GAS,
        "",
        [
            (CHLORINE_RECORD, "Cl2", cl2 - taken),
            (O2_GAS_RECORD, "O2", o2),
            (CO2_RECORD, "CO2", co2 - carbonated),
            (STEAM_RECORD, "H2O", steam),
        ]
        .into_iter()
        .filter(|x| x.2 > 0.0)
        .map(|(record, formula, mol)| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: "g".into(),
            mol,
        })
        .collect(),
    );
    check_conservation(
        &[lime, gas],
        &[&product, &off_gas],
        &BTreeMap::new(),
        "bleaching chamber",
        elements,
    )?;
    let product_kg = product.mass_kg(elements)?;
    let report = BleachReport {
        chlorine_fed_mol: cl2,
        chlorine_taken_mol: taken,
        chlorine_left_mol: cl2 - taken,
        carbon_dioxide_taken_mol: carbonated,
        hypochlorite_decomposed_mol: decomposed,
        available_chlorine_mass_fraction: c.hypochlorite_mol * molar_mass("Cl2")? / product_kg,
        product_kg,
    };
    Ok(BleachResult {
        product,
        off_gas,
        report,
    })
}
