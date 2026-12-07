//! ELEC1b electrochemistry core:
//! - Standard half-cell thermodynamics and Nernst potentials from USGS B2131;
//! - Aqueous speciation, viscosity, density, and specific conductance via USGS
//!   PHREEQC `phreeqc.dat` (`calc_SC` / Appelo 2017 / Jones-Dole-Falkenhagen);
//! - Electrode overpotentials (Butler-Volmer / Tafel with limiting current
//!   mass transport and competing reactions `[provisional]`);
//! - Daniell cell (single, series, parallel), water electrolysis, and copper
//!   deposition / coulometer closed in elements, charge, electric charge Q, and
//!   first-law energy.
//!
//! ELEC2b adds the diaphragm salt cell and the bleaching powder chamber
//! ([`chlor_alkali`]) with the ICT conductivity tables ([`ict`]). The ELEC1b
//! cells above still refuse chloride and concentrated liquors.

pub mod aluminium;
pub mod cell;
pub mod chlor_alkali;
pub mod conductivity;
pub mod copper_refining;
pub mod ict;
pub mod kinetics;
pub mod lead_acid;
pub mod leclanche;
pub mod lots;
pub mod nickel_iron;
pub mod params;
pub mod thermo;
pub mod view;

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

pub use crate::metallurgy::Error;
use crate::{
    element::ElementTable,
    formula::Formula,
    metallurgy::lot::{Component, Lot, species_molar_mass_formula},
    thermo::GAS_CONSTANT_J_PER_MOL_K,
    units::FARADAY_CONSTANT_C_PER_MOL,
};

pub const REFERENCE_K: f64 = 298.15;
pub const STANDARD_PRESSURE_PA: f64 = 100_000.0;
pub const ATMOSPHERIC_PRESSURE_PA: f64 = 101_325.0;
pub const FARADAY_C_PER_MOL: f64 = FARADAY_CONSTANT_C_PER_MOL;
pub const GAS_CONSTANT: f64 = GAS_CONSTANT_J_PER_MOL_K;

// Record IDs in `data/ledger/`.
pub const WATER_RECORD: &str = "species.legacy_001";
pub const STEAM_RECORD: &str = "species.legacy_002";
pub const H_PLUS_RECORD: &str = "species.legacy_003";
pub const OH_MINUS_RECORD: &str = "species.legacy_004";
pub const NA_PLUS_RECORD: &str = "species.legacy_005";
pub const K_PLUS_RECORD: &str = "species.legacy_006";
pub const CL_MINUS_RECORD: &str = "species.legacy_011";
pub const SO4_2MINUS_RECORD: &str = "species.legacy_012";
pub const SULFURIC_RECORD: &str = "species.legacy_047";
pub const O2_GAS_RECORD: &str = "species.legacy_053";
pub const NITROGEN_RECORD: &str = "species.legacy_054";
pub const GRAPHITE_RECORD: &str = "species.legacy_056";
pub const COPPER_RECORD: &str = "substance.copper";
pub const ZINC_RECORD: &str = "substance.zinc";
pub const PLATINUM_RECORD: &str = "substance.platinum";
pub const H2_GAS_RECORD: &str = "substance.hydrogen";
pub const CU_2PLUS_RECORD: &str = "aqueous.cu_2plus";
pub const ZN_2PLUS_RECORD: &str = "aqueous.zn_2plus";
pub const CHALCOCYANITE_RECORD: &str = "substance.chalcocyanite";
pub const CHALCANTHITE_RECORD: &str = "substance.chalcanthite";
pub const ZINKOSITE_RECORD: &str = "substance.zinkosite";
pub const GOSLARITE_RECORD: &str = "substance.goslarite";

// Lot material records (`data/ledger/elec1b.toml`).
pub const MATERIAL_ZINC_ELECTRODE: &str = "material.zinc_electrode";
pub const MATERIAL_COPPER_ELECTRODE: &str = "material.copper_electrode";
pub const MATERIAL_PLATINUM_ELECTRODE: &str = "material.platinum_electrode";
pub const MATERIAL_GRAPHITE_ELECTRODE: &str = "material.graphite_electrode";
pub const MATERIAL_CUSO4_SOLUTION: &str = "material.copper_sulfate_solution";
pub const MATERIAL_ZNSO4_SOLUTION: &str = "material.zinc_sulfate_solution";
pub const MATERIAL_DILUTE_H2SO4: &str = "material.dilute_sulfuric_acid";
pub const MATERIAL_NA2SO4_SOLUTION: &str = "material.sodium_sulfate_solution";
pub const MATERIAL_K2SO4_SOLUTION: &str = "material.potassium_sulfate_solution";
pub const MATERIAL_KCL_SOLUTION: &str = "material.potassium_chloride_solution";
pub const MATERIAL_ELECTROLYSIS_GAS: &str = "material.electrolysis_gas";
pub const MATERIAL_WATER: &str = WATER_RECORD;
pub const MATERIAL_CHALCANTHITE: &str = CHALCANTHITE_RECORD;
pub const MATERIAL_GOSLARITE: &str = GOSLARITE_RECORD;

const OUTSIDE: Error = Error::Input("component outside the electrochemistry model");

/// Definite component amounts in an ELEC1b electrode, electrolyte, salt, or
/// gas lot (mol).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Amounts {
    pub copper: f64,
    pub zinc: f64,
    pub platinum: f64,
    pub graphite: f64,
    pub chalcocyanite: f64,
    pub chalcanthite: f64,
    pub zinkosite: f64,
    pub goslarite: f64,
    pub water: f64,
    pub sulfuric_acid: f64,
    pub h_plus: f64,
    pub oh_minus: f64,
    pub cu_2plus: f64,
    pub zn_2plus: f64,
    pub na_plus: f64,
    pub k_plus: f64,
    pub cl_minus: f64,
    pub so4_2minus: f64,
    pub hydrogen: f64,
    pub oxygen: f64,
    pub steam: f64,
    pub nitrogen: f64,
}

impl Amounts {
    /// Parse a validated [`Lot`] into [`Amounts`]. Any component outside the
    /// ELEC1b model is rejected rather than silently ignored.
    pub fn of(lot: &Lot) -> Result<Self, Error> {
        let mut a = Self::default();
        for c in &lot.components {
            match c {
                Component::Phase { species, mol } => {
                    if !(mol.is_finite() && *mol >= 0.0) {
                        return Err(Error::Input("component amount must be nonnegative"));
                    }
                    use crate::metallurgy::thermo::Species as MS;
                    match species {
                        MS::Carbon => a.graphite += mol,
                        MS::Hydrogen => a.hydrogen += mol,
                        MS::Oxygen => a.oxygen += mol,
                        MS::Steam => a.steam += mol,
                        MS::Nitrogen => a.nitrogen += mol,
                        _ => return Err(OUTSIDE),
                    }
                }
                Component::Chemical {
                    record,
                    formula,
                    phase,
                    mol,
                } => {
                    if !(mol.is_finite() && *mol >= 0.0) {
                        return Err(Error::Input("component amount must be nonnegative"));
                    }
                    match (record.as_str(), formula.as_str(), phase.as_str()) {
                        (COPPER_RECORD, "Cu", "s") => a.copper += mol,
                        (ZINC_RECORD, "Zn", "s") => a.zinc += mol,
                        (PLATINUM_RECORD, "Pt", "s") => a.platinum += mol,
                        (GRAPHITE_RECORD, "C", "s") => a.graphite += mol,
                        (CHALCOCYANITE_RECORD, "CuSO4", "s") => a.chalcocyanite += mol,
                        (CHALCANTHITE_RECORD, "CuSO4·5H2O", "s") => a.chalcanthite += mol,
                        (ZINKOSITE_RECORD, "ZnSO4", "s") => a.zinkosite += mol,
                        (GOSLARITE_RECORD, "ZnSO4·7H2O", "s") => a.goslarite += mol,
                        (WATER_RECORD, "H2O", "l") => a.water += mol,
                        (SULFURIC_RECORD, "H2SO4", "l") | ("species.legacy_060", "H2SO4", "aq") => {
                            a.sulfuric_acid += mol;
                        }
                        (H_PLUS_RECORD, "H+", "aq") => a.h_plus += mol,
                        (OH_MINUS_RECORD, "OH-", "aq") => a.oh_minus += mol,
                        (CU_2PLUS_RECORD, "Cu^2+", "aq") => a.cu_2plus += mol,
                        (ZN_2PLUS_RECORD, "Zn^2+", "aq") => a.zn_2plus += mol,
                        (NA_PLUS_RECORD, "Na+", "aq") => a.na_plus += mol,
                        (K_PLUS_RECORD, "K+", "aq") => a.k_plus += mol,
                        (CL_MINUS_RECORD, "Cl-", "aq") => a.cl_minus += mol,
                        (SO4_2MINUS_RECORD, "SO4^2-", "aq") => a.so4_2minus += mol,
                        (H2_GAS_RECORD, "H2", "g") => a.hydrogen += mol,
                        (O2_GAS_RECORD, "O2", "g") => a.oxygen += mol,
                        (STEAM_RECORD, "H2O", "g") => a.steam += mol,
                        (NITROGEN_RECORD, "N2", "g") => a.nitrogen += mol,
                        _ => return Err(OUTSIDE),
                    }
                }
                Component::Matrix { .. } | Component::Unresolved { .. } => return Err(OUTSIDE),
            }
        }
        Ok(a)
    }

    pub fn plus(&self, other: &Self) -> Self {
        Self {
            copper: self.copper + other.copper,
            zinc: self.zinc + other.zinc,
            platinum: self.platinum + other.platinum,
            graphite: self.graphite + other.graphite,
            chalcocyanite: self.chalcocyanite + other.chalcocyanite,
            chalcanthite: self.chalcanthite + other.chalcanthite,
            zinkosite: self.zinkosite + other.zinkosite,
            goslarite: self.goslarite + other.goslarite,
            water: self.water + other.water,
            sulfuric_acid: self.sulfuric_acid + other.sulfuric_acid,
            h_plus: self.h_plus + other.h_plus,
            oh_minus: self.oh_minus + other.oh_minus,
            cu_2plus: self.cu_2plus + other.cu_2plus,
            zn_2plus: self.zn_2plus + other.zn_2plus,
            na_plus: self.na_plus + other.na_plus,
            k_plus: self.k_plus + other.k_plus,
            cl_minus: self.cl_minus + other.cl_minus,
            so4_2minus: self.so4_2minus + other.so4_2minus,
            hydrogen: self.hydrogen + other.hydrogen,
            oxygen: self.oxygen + other.oxygen,
            steam: self.steam + other.steam,
            nitrogen: self.nitrogen + other.nitrogen,
        }
    }

    pub fn net_charge_eq(&self) -> f64 {
        2.0 * (self.cu_2plus + self.zn_2plus) + self.h_plus + self.na_plus + self.k_plus
            - 2.0 * self.so4_2minus
            - self.cl_minus
            - self.oh_minus
    }

    /// Recombine any coexisting `H+` and `OH-` into `H2O(l)` on the total
    /// ionic basis (exact element and charge conservation).
    pub fn neutralize_water_ions(&mut self) {
        let pair = self.h_plus.min(self.oh_minus);
        if pair > 0.0 {
            self.h_plus -= pair;
            self.oh_minus -= pair;
            self.water += pair;
        }
        if self.h_plus < 1e-18 {
            self.h_plus = 0.0;
        }
        if self.oh_minus < 1e-18 {
            self.oh_minus = 0.0;
        }
    }

    pub fn components(&self) -> Vec<Component> {
        let chem = |record: &str, formula: &str, phase: &str, mol| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol,
        };
        [
            chem(COPPER_RECORD, "Cu", "s", self.copper),
            chem(ZINC_RECORD, "Zn", "s", self.zinc),
            chem(PLATINUM_RECORD, "Pt", "s", self.platinum),
            chem(GRAPHITE_RECORD, "C", "s", self.graphite),
            chem(CHALCOCYANITE_RECORD, "CuSO4", "s", self.chalcocyanite),
            chem(CHALCANTHITE_RECORD, "CuSO4·5H2O", "s", self.chalcanthite),
            chem(ZINKOSITE_RECORD, "ZnSO4", "s", self.zinkosite),
            chem(GOSLARITE_RECORD, "ZnSO4·7H2O", "s", self.goslarite),
            chem(WATER_RECORD, "H2O", "l", self.water),
            chem(SULFURIC_RECORD, "H2SO4", "l", self.sulfuric_acid),
            chem(H_PLUS_RECORD, "H+", "aq", self.h_plus),
            chem(OH_MINUS_RECORD, "OH-", "aq", self.oh_minus),
            chem(CU_2PLUS_RECORD, "Cu^2+", "aq", self.cu_2plus),
            chem(ZN_2PLUS_RECORD, "Zn^2+", "aq", self.zn_2plus),
            chem(NA_PLUS_RECORD, "Na+", "aq", self.na_plus),
            chem(K_PLUS_RECORD, "K+", "aq", self.k_plus),
            chem(CL_MINUS_RECORD, "Cl-", "aq", self.cl_minus),
            chem(SO4_2MINUS_RECORD, "SO4^2-", "aq", self.so4_2minus),
            chem(H2_GAS_RECORD, "H2", "g", self.hydrogen),
            chem(O2_GAS_RECORD, "O2", "g", self.oxygen),
            chem(STEAM_RECORD, "H2O", "g", self.steam),
            chem(NITROGEN_RECORD, "N2", "g", self.nitrogen),
        ]
        .into_iter()
        .filter(|c| match c {
            Component::Phase { mol, .. } | Component::Chemical { mol, .. } => *mol > 0.0,
            _ => true,
        })
        .collect()
    }

    pub fn lot(&self, material: &str, origin: &str) -> Lot {
        Lot::new(material, origin, self.components())
    }
}

/// 298.15 K scalar thermodynamic properties (J/mol, J/(mol K)) read strictly
/// from cleared USGS B2131 ledger records.
#[derive(Debug, Clone, Copy)]
pub struct Thermo298 {
    pub copper: SpeciesThermo,
    pub cu_2plus: SpeciesThermo,
    pub zinc: SpeciesThermo,
    pub zn_2plus: SpeciesThermo,
    pub platinum: SpeciesThermo,
    pub water_liquid: SpeciesThermo,
    pub hydrogen_gas: SpeciesThermo,
    pub oxygen_gas: SpeciesThermo,
    pub hydrogen_ion: SpeciesThermo,
    pub hydroxide_ion: SpeciesThermo,
    pub sulfate_ion: SpeciesThermo,
    pub chloride_ion: SpeciesThermo,
    pub chalcocyanite: SpeciesThermo,
    pub chalcanthite: SpeciesThermo,
    pub zinkosite: SpeciesThermo,
    pub goslarite: SpeciesThermo,
}

#[derive(Debug, Clone, Copy)]
pub struct SpeciesThermo {
    pub df_h_j: f64,
    pub df_g_j: Option<f64>,
    pub s_j_k: Option<f64>,
}

pub(crate) fn ledger_scalar(id: &str) -> Result<f64, Error> {
    let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
    ledger
        .property(id)
        .filter(|p| p.values.len() == 1 && p.values[0].is_finite())
        .map(|p| p.values[0])
        .ok_or_else(|| Error::Data(format!("missing ledger property {id}")))
}

fn ledger_species_thermo(prefix: &str, need_g_s: bool) -> Result<SpeciesThermo, Error> {
    let df_h_j = ledger_scalar(&format!("usgs.{prefix}.formation_enthalpy"))?;
    let df_g_j = if need_g_s {
        Some(ledger_scalar(&format!(
            "usgs.{prefix}.gibbs_formation_energy"
        ))?)
    } else {
        None
    };
    let s_j_k = if need_g_s {
        Some(ledger_scalar(&format!("usgs.{prefix}.entropy"))?)
    } else {
        None
    };
    Ok(SpeciesThermo {
        df_h_j,
        df_g_j,
        s_j_k,
    })
}

pub fn thermo_298() -> Result<&'static Thermo298, Error> {
    static T: OnceLock<Result<Thermo298, Error>> = OnceLock::new();
    T.get_or_init(|| {
        let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let table_at_298 = |id: &str| -> Result<f64, Error> {
            let prop = ledger
                .property(id)
                .ok_or_else(|| Error::Data(format!("missing ledger property {id}")))?;
            prop.values
                .as_chunks::<2>()
                .0
                .iter()
                .find(|row| (row[0] - REFERENCE_K).abs() < 1e-6)
                .map(|row| row[1])
                .ok_or_else(|| Error::Data(format!("missing 298.15 K row in {id}")))
        };
        Ok(Thermo298 {
            copper: ledger_species_thermo("copper", true)?,
            cu_2plus: ledger_species_thermo("cu_2plus_ion", true)?,
            zinc: ledger_species_thermo("zinc", true)?,
            zn_2plus: ledger_species_thermo("zn_2plus_ion", true)?,
            platinum: ledger_species_thermo("platinum", true)?,
            water_liquid: ledger_species_thermo("water", true)?,
            hydrogen_gas: SpeciesThermo {
                df_h_j: ledger_scalar("usgs.hydrogen.formation_enthalpy")?,
                df_g_j: Some(ledger_scalar("usgs.hydrogen.gibbs_formation_energy")?),
                s_j_k: Some(table_at_298("usgs.hydrogen.entropy")?),
            },
            oxygen_gas: SpeciesThermo {
                df_h_j: ledger_scalar("usgs.oxygen.formation_enthalpy")?,
                df_g_j: Some(ledger_scalar("usgs.oxygen.gibbs_formation_energy")?),
                s_j_k: Some(table_at_298("usgs.oxygen.entropy")?),
            },
            hydrogen_ion: ledger_species_thermo("hydrogen_ion", true)?,
            hydroxide_ion: ledger_species_thermo("hydroxide_ion", true)?,
            sulfate_ion: ledger_species_thermo("sulfate_ion", true)?,
            chloride_ion: ledger_species_thermo("chloride_ion", true)?,
            chalcocyanite: SpeciesThermo {
                df_h_j: ledger_scalar("usgs.chalcocyanite.formation_enthalpy")?,
                df_g_j: Some(ledger_scalar("usgs.chalcocyanite.gibbs_formation_energy")?),
                s_j_k: None,
            },
            chalcanthite: SpeciesThermo {
                df_h_j: ledger_scalar("usgs.chalcanthite.formation_enthalpy")?,
                df_g_j: Some(ledger_scalar("usgs.chalcanthite.gibbs_formation_energy")?),
                s_j_k: None,
            },
            zinkosite: SpeciesThermo {
                df_h_j: ledger_scalar("usgs.zinkosite.formation_enthalpy")?,
                df_g_j: Some(ledger_scalar("usgs.zinkosite.gibbs_formation_energy")?),
                s_j_k: None,
            },
            goslarite: SpeciesThermo {
                df_h_j: ledger_scalar("usgs.goslarite.formation_enthalpy")?,
                df_g_j: Some(ledger_scalar("usgs.goslarite.gibbs_formation_energy")?),
                s_j_k: None,
            },
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Pure water saturation vapor pressure (Pa) from PHREEQC (`calc_rho_0`),
/// valid over the liquid range `[273.15, 373.15]` K.
pub fn water_saturation_pressure_pa(temperature_k: f64) -> Result<f64, Error> {
    params::check_temperature(temperature_k)?;
    let p_atm = (11.6702 - 3816.44 / (temperature_k - 46.13)).exp();
    Ok(p_atm * ATMOSPHERIC_PRESSURE_PA)
}

/// Ideal gas volume on a dry basis (`n R T / P`), m^3.
pub fn gas_volume_dry_m3(mol: f64, temperature_k: f64, pressure_pa: f64) -> Result<f64, Error> {
    if !(mol.is_finite() && mol >= 0.0) {
        return Err(Error::Input("gas amount must be nonnegative"));
    }
    params::check_temperature_pressure(temperature_k, pressure_pa)?;
    Ok(mol * GAS_CONSTANT * temperature_k / pressure_pa)
}

/// Ideal gas volume collected over liquid water (`n R T / (P - p_sat(T))`), m^3.
pub fn gas_volume_wet_m3(mol: f64, temperature_k: f64, pressure_pa: f64) -> Result<f64, Error> {
    if !(mol.is_finite() && mol >= 0.0) {
        return Err(Error::Input("gas amount must be nonnegative"));
    }
    params::check_temperature_pressure(temperature_k, pressure_pa)?;
    let p_sat = water_saturation_pressure_pa(temperature_k)?;
    let p_dry = pressure_pa - p_sat;
    if p_dry <= 0.0 {
        return Err(Error::Range(
            "total pressure does not exceed water saturation vapor pressure",
        ));
    }
    Ok(mol * GAS_CONSTANT * temperature_k / p_dry)
}

pub(crate) fn fm(formula: &str, elements: &ElementTable) -> Result<f64, Error> {
    species_molar_mass_formula(formula, elements)
}

pub(crate) fn add(map: &mut BTreeMap<String, f64>, key: &str, n: f64) {
    if n != 0.0 {
        *map.entry(key.to_owned()).or_insert(0.0) += n;
    }
}

/// Verify element and charge conservation between input lots (`before`),
/// output lots (`after`), and gas/stream exchange formulas (`gone`).
pub fn check_conservation(
    before: &[&Lot],
    after: &[&Lot],
    gone: &BTreeMap<String, f64>,
    what: &str,
    elements: &ElementTable,
) -> Result<(), Error> {
    let mut a = BTreeMap::new();
    let mut q_before = 0.0;
    for lot in before {
        for (k, n) in lot.element_mol(elements)? {
            add(&mut a, &k, n);
        }
        q_before += lot.charge(elements)?;
    }
    let mut b = BTreeMap::new();
    let mut q_after = 0.0;
    for lot in after {
        for (k, n) in lot.element_mol(elements)? {
            add(&mut b, &k, n);
        }
        q_after += lot.charge(elements)?;
    }
    for (k, n) in element_mol_of(gone, elements)? {
        add(&mut b, &k, n);
    }
    if (q_before - q_after).abs() > 1e-9 {
        return Err(Error::Balance(format!(
            "{what} charge imbalance: before={q_before}, after={q_after}"
        )));
    }
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for k in keys {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        if (x - y).abs() > 1e-9 * x.abs().max(y.abs()).max(1e-12) {
            return Err(Error::Balance(format!(
                "{what} element {k}: before={x}, after={y}"
            )));
        }
    }
    Ok(())
}

pub fn element_mol_of(
    formulas: &BTreeMap<String, f64>,
    elements: &ElementTable,
) -> Result<BTreeMap<String, f64>, Error> {
    let mut out = BTreeMap::new();
    for (formula, n) in formulas {
        if *n == 0.0 {
            continue;
        }
        let f = Formula::parse(formula, elements).map_err(|e| Error::Data(e.to_string()))?;
        for (e, k) in f.composition() {
            add(&mut out, e, f64::from(*k) * n);
        }
    }
    Ok(out)
}
