//! ACID2b acids and fertilizers (docs/process/ACID2b.md;
//! docs/design/acid2-acids-fertilizer.md decisions 1-5;
//! docs/process/ACID2a.md sections 2-6):
//!
//! 1. **Hydrochloric acid absorption** (`hcl`): generating HCl off-gas from
//!    common salt and sulfuric acid, and capturing it in a water absorption
//!    tower where recovered acid mass/concentration and residual tail gas are
//!    governed by water supply, heat removal/cooling, contact capacity (NTU)
//!    and a temperature-dependent VLE concentration upper bound
//!    [simplification: finite-concentration HCl-H2O VLE tables have
//!    unconfirmed redistribution terms; infinite-dilution absorption heat
//!    -74.8 kJ/mol is from USGS B2131].
//! 2. **Ordinary superphosphate** (`superphosphate`): composition-preserving
//!    lots of bone ash and phosphate rock (whitlockite, fluorapatite,
//!    hydroxyapatite with calcite, quartz, hematite, alumina and moisture)
//!    mixed with sulfuric acid, den solidification (carbonate CO2 loss,
//!    fluorapatite HF loss, steam loss, gypsum hydration) and curing toward
//!    the stoichiometric upper bound [simplification], tracking water-soluble
//!    P2O5, citrate-soluble P2O5, available P2O5, insoluble/reverted P2O5,
//!    free acid and free moisture separately.
//! 3. **Ammonium sulfate** (`ammonium_sulfate`): neutralizing ammonia liquor
//!    (including coke-oven `material.retort_liquor` from MET1b-2 / MET1d-1)
//!    with sulfuric acid, evaporation, crystallization of mascagnite
//!    `(NH4)2SO4(s)`, saturated mother liquor separation (recyclable) and
//!    ammonia volatilization loss.
//! 4. **Analytical chemistry** (`analysis`): gravimetric determination of
//!    phosphorus (water extract, citrate extract or total acid digestion ->
//!    magnesium ammonium phosphate hexahydrate precipitation -> ignition to
//!    magnesium pyrophosphate `Mg2P2O7` -> calculation from balance readings
//!    only) and acid-base titration (calculation from burette and balance
//!    readings only).
//!
//! Lots are the metallurgy lots (`metallurgy::lot::Lot`). True compositions
//! and model evaluations are backend values never exposed directly to the UI.

pub mod ammonium_sulfate;
pub mod analysis;
pub mod hcl;
pub mod lots;
pub mod params;
pub mod superphosphate;
pub mod view;

use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

pub use crate::metallurgy::Error;
use crate::{
    element::ElementTable,
    formula::Formula,
    metallurgy::{
        lot::{Component, Lot, WATER_RECORD, species_molar_mass, species_molar_mass_formula},
        thermo::{Species, Thermochemistry},
    },
};

// Lot material records.
pub const MATERIAL_SALT: &str = "species.legacy_020";
pub const MATERIAL_WATER: &str = WATER_RECORD;
pub const MATERIAL_SULFURIC_ACID: &str = "material.sulfuric_acid";
pub const MATERIAL_HYDROCHLORIC_ACID: &str = "material.hydrochloric_acid";
pub const MATERIAL_HCL_GAS: &str = "material.hcl_generator_gas";
pub const MATERIAL_SALT_CAKE: &str = "material.salt_cake";
pub const MATERIAL_BONE_ASH: &str = "material.bone_ash";
pub const MATERIAL_PHOSPHATE_ROCK: &str = "material.phosphate_rock";
pub const MATERIAL_SUPERPHOSPHATE: &str = "material.superphosphate";
pub const MATERIAL_RETORT_LIQUOR: &str = "material.retort_liquor";
pub const MATERIAL_AMMONIUM_SULFATE: &str = "material.ammonium_sulfate_crystal";
pub const MATERIAL_MOTHER_LIQUOR: &str = "material.ammonium_sulfate_mother_liquor";
pub const MATERIAL_PHOSPHATE_EXTRACT: &str = "material.phosphate_extract";
pub const MATERIAL_PHOSPHATE_PRECIPITATE: &str = "material.phosphate_precipitate";
pub const MATERIAL_IGNITED_PYROPHOSPHATE: &str = "material.ignited_pyrophosphate";

// Substance and species records.
pub const WHITLOCKITE_RECORD: &str = "substance.whitlockite";
pub const FLUORAPATITE_RECORD: &str = "substance.fluorapatite";
pub const HYDROXYAPATITE_RECORD: &str = "substance.hydroxyapatite";
pub const MCPM_RECORD: &str = "substance.monocalcium_phosphate_monohydrate";
pub const DCPD_RECORD: &str = "substance.dicalcium_phosphate_dihydrate";
pub const STRENGITE_RECORD: &str = "substance.strengite";
pub const BERLINITE_RECORD: &str = "substance.berlinite";
pub const GYPSUM_RECORD: &str = "species.legacy_035";
pub const ANHYDRITE_RECORD: &str = "species.legacy_034";
pub const HALITE_RECORD: &str = "species.legacy_020";
pub const THENARDITE_RECORD: &str = "species.legacy_036";
pub const BISULFATE_RECORD: &str = "species.legacy_046";
pub const MASCAGNITE_RECORD: &str = "substance.mascagnite";
pub const SALAMMONIAC_RECORD: &str = "species.legacy_030";
pub const STRUVITE_RECORD: &str = "substance.magnesium_ammonium_phosphate_hexahydrate";
pub const PYROPHOSPHATE_RECORD: &str = "substance.magnesium_pyrophosphate";
pub const SULFURIC_RECORD: &str = "species.legacy_047";
pub const H_PLUS_RECORD: &str = "species.legacy_003";
pub const CL_MINUS_RECORD: &str = "species.legacy_011";
pub const SO4_2MINUS_RECORD: &str = "species.legacy_012";
pub const NH3_AQ_RECORD: &str = "species.legacy_018";
pub const NH4_PLUS_RECORD: &str = "species.legacy_019";
pub const CA_2PLUS_RECORD: &str = "species.legacy_007";
pub const H2PO4_MINUS_RECORD: &str = "aqueous.h2po4_minus";
pub const HPO4_2MINUS_RECORD: &str = "aqueous.hpo4_2minus";
pub const H3PO4_AQ_RECORD: &str = "aqueous.h3po4_aq";
pub const HCL_GAS_RECORD: &str = "species.legacy_048";
pub const STEAM_RECORD: &str = "species.legacy_002";
pub const NITROGEN_RECORD: &str = "species.legacy_054";
pub const OXYGEN_RECORD: &str = "species.legacy_053";
pub const CO2_GAS_RECORD: &str = "species.legacy_015";
pub const NH3_GAS_RECORD: &str = "species.legacy_032";
pub const HF_GAS_RECORD: &str = "substance.hydrogen_fluoride";

pub const REFERENCE_K: f64 = 298.15;
pub const SECONDS_PER_DAY: f64 = 86_400.0;

/// Component amounts of an ACID2b lot, mol. Every ACID2b lot is made of these
/// definite components and nothing else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Amounts {
    pub whitlockite: f64,
    pub fluorapatite: f64,
    pub hydroxyapatite: f64,
    pub mcpm: f64,
    pub dcpd: f64,
    pub strengite: f64,
    pub berlinite: f64,
    pub calcite: f64,
    pub quartz: f64,
    pub hematite: f64,
    pub corundum: f64,
    pub gypsum: f64,
    pub anhydrite: f64,
    pub halite: f64,
    pub thenardite: f64,
    pub bisulfate: f64,
    pub mascagnite: f64,
    pub salammoniac: f64,
    pub struvite: f64,
    pub pyrophosphate: f64,
    pub water: f64,
    pub sulfuric_acid: f64,
    pub h_plus: f64,
    pub cl_minus: f64,
    pub so4_2minus: f64,
    pub nh3_aq: f64,
    pub nh4_plus: f64,
    pub ca_2plus: f64,
    pub h2po4_minus: f64,
    pub hpo4_2minus: f64,
    pub h3po4_aq: f64,
    pub hcl_gas: f64,
    pub steam: f64,
    pub nitrogen: f64,
    pub oxygen: f64,
    pub co2_gas: f64,
    pub nh3_gas: f64,
    pub hf_gas: f64,
}

const OUTSIDE: Error = Error::Input("component outside the acid and fertilizer model");

impl Amounts {
    /// Read a lot into [`Amounts`]. Any component outside the ACID2b model is
    /// refused.
    pub fn of(lot: &Lot) -> Result<Self, Error> {
        let mut a = Self::default();
        for c in &lot.components {
            match c {
                Component::Phase { species, mol } => {
                    if !(mol.is_finite() && *mol >= 0.0) {
                        return Err(Error::Input("component amount must be nonnegative"));
                    }
                    match species {
                        Species::Calcite => a.calcite += mol,
                        Species::Quartz => a.quartz += mol,
                        Species::Hematite => a.hematite += mol,
                        Species::Corundum => a.corundum += mol,
                        Species::Steam => a.steam += mol,
                        Species::Nitrogen => a.nitrogen += mol,
                        Species::Oxygen => a.oxygen += mol,
                        Species::CarbonDioxide => a.co2_gas += mol,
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
                        (WHITLOCKITE_RECORD, "Ca3(PO4)2", "s") => a.whitlockite += mol,
                        (FLUORAPATITE_RECORD, "Ca5(PO4)3F", "s") => a.fluorapatite += mol,
                        (HYDROXYAPATITE_RECORD, "Ca5(PO4)3OH", "s") => a.hydroxyapatite += mol,
                        (MCPM_RECORD, "Ca(H2PO4)2·H2O", "s") => a.mcpm += mol,
                        (DCPD_RECORD, "CaHPO4·2H2O", "s") => a.dcpd += mol,
                        (STRENGITE_RECORD, "FePO4·2H2O", "s") => a.strengite += mol,
                        (BERLINITE_RECORD, "AlPO4", "s") => a.berlinite += mol,
                        ("species.legacy_023", "CaCO3", "s") => a.calcite += mol,
                        ("substance.quartz", "SiO2", "s") => a.quartz += mol,
                        ("species.legacy_072", "Fe2O3", "s") => a.hematite += mol,
                        ("substance.alumina", "Al2O3", "s") => a.corundum += mol,
                        (GYPSUM_RECORD, "CaSO4·2H2O", "s") => a.gypsum += mol,
                        (ANHYDRITE_RECORD, "CaSO4", "s") => a.anhydrite += mol,
                        (HALITE_RECORD, "NaCl", "s") => a.halite += mol,
                        (THENARDITE_RECORD, "Na2SO4", "s") => a.thenardite += mol,
                        (BISULFATE_RECORD, "NaHSO4", "s") => a.bisulfate += mol,
                        (MASCAGNITE_RECORD, "(NH4)2SO4", "s") => a.mascagnite += mol,
                        (SALAMMONIAC_RECORD, "NH4Cl", "s") => a.salammoniac += mol,
                        (STRUVITE_RECORD, "MgNH4PO4·6H2O", "s") => a.struvite += mol,
                        (PYROPHOSPHATE_RECORD, "Mg2P2O7", "s") => a.pyrophosphate += mol,
                        (WATER_RECORD, "H2O", "l") => a.water += mol,
                        (SULFURIC_RECORD, "H2SO4", "l") | ("species.legacy_060", "H2SO4", "aq") => {
                            a.sulfuric_acid += mol;
                        }
                        (H_PLUS_RECORD, "H+", "aq") => a.h_plus += mol,
                        (CL_MINUS_RECORD, "Cl-", "aq") => a.cl_minus += mol,
                        (SO4_2MINUS_RECORD, "SO4^2-", "aq") => a.so4_2minus += mol,
                        (NH3_AQ_RECORD, "NH3", "aq") => a.nh3_aq += mol,
                        (NH4_PLUS_RECORD, "NH4+", "aq") => a.nh4_plus += mol,
                        ("species.legacy_059", "NH4Cl", "aq") => {
                            a.nh4_plus += mol;
                            a.cl_minus += mol;
                        }
                        ("species.legacy_057", "HCl", "aq") => {
                            a.h_plus += mol;
                            a.cl_minus += mol;
                        }
                        (CA_2PLUS_RECORD, "Ca^2+", "aq") => a.ca_2plus += mol,
                        (H2PO4_MINUS_RECORD, "H2PO4-", "aq") => a.h2po4_minus += mol,
                        (HPO4_2MINUS_RECORD, "HPO4^2-", "aq") => a.hpo4_2minus += mol,
                        (H3PO4_AQ_RECORD, "H3PO4", "aq") => a.h3po4_aq += mol,
                        (HCL_GAS_RECORD, "HCl", "g") => a.hcl_gas += mol,
                        (STEAM_RECORD, "H2O", "g") => a.steam += mol,
                        (NITROGEN_RECORD, "N2", "g") => a.nitrogen += mol,
                        (OXYGEN_RECORD, "O2", "g") => a.oxygen += mol,
                        (CO2_GAS_RECORD, "CO2", "g") => a.co2_gas += mol,
                        (NH3_GAS_RECORD, "NH3", "g") => a.nh3_gas += mol,
                        (HF_GAS_RECORD, "HF", "g") => a.hf_gas += mol,
                        _ => return Err(OUTSIDE),
                    }
                }
                Component::Matrix { .. } | Component::Unresolved { .. } => return Err(OUTSIDE),
            }
        }
        Ok(a)
    }

    /// Combine two [`Amounts`] component by component.
    pub fn plus(&self, other: &Self) -> Self {
        Self {
            whitlockite: self.whitlockite + other.whitlockite,
            fluorapatite: self.fluorapatite + other.fluorapatite,
            hydroxyapatite: self.hydroxyapatite + other.hydroxyapatite,
            mcpm: self.mcpm + other.mcpm,
            dcpd: self.dcpd + other.dcpd,
            strengite: self.strengite + other.strengite,
            berlinite: self.berlinite + other.berlinite,
            calcite: self.calcite + other.calcite,
            quartz: self.quartz + other.quartz,
            hematite: self.hematite + other.hematite,
            corundum: self.corundum + other.corundum,
            gypsum: self.gypsum + other.gypsum,
            anhydrite: self.anhydrite + other.anhydrite,
            halite: self.halite + other.halite,
            thenardite: self.thenardite + other.thenardite,
            bisulfate: self.bisulfate + other.bisulfate,
            mascagnite: self.mascagnite + other.mascagnite,
            salammoniac: self.salammoniac + other.salammoniac,
            struvite: self.struvite + other.struvite,
            pyrophosphate: self.pyrophosphate + other.pyrophosphate,
            water: self.water + other.water,
            sulfuric_acid: self.sulfuric_acid + other.sulfuric_acid,
            h_plus: self.h_plus + other.h_plus,
            cl_minus: self.cl_minus + other.cl_minus,
            so4_2minus: self.so4_2minus + other.so4_2minus,
            nh3_aq: self.nh3_aq + other.nh3_aq,
            nh4_plus: self.nh4_plus + other.nh4_plus,
            ca_2plus: self.ca_2plus + other.ca_2plus,
            h2po4_minus: self.h2po4_minus + other.h2po4_minus,
            hpo4_2minus: self.hpo4_2minus + other.hpo4_2minus,
            h3po4_aq: self.h3po4_aq + other.h3po4_aq,
            hcl_gas: self.hcl_gas + other.hcl_gas,
            steam: self.steam + other.steam,
            nitrogen: self.nitrogen + other.nitrogen,
            oxygen: self.oxygen + other.oxygen,
            co2_gas: self.co2_gas + other.co2_gas,
            nh3_gas: self.nh3_gas + other.nh3_gas,
            hf_gas: self.hf_gas + other.hf_gas,
        }
    }

    /// Components in a fixed deterministic order (zero amounts omitted).
    pub fn components(&self) -> Vec<Component> {
        let phase = |species, mol| Component::Phase { species, mol };
        let chem = |record: &str, formula: &str, phase: &str, mol| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: phase.into(),
            mol,
        };
        [
            chem(WHITLOCKITE_RECORD, "Ca3(PO4)2", "s", self.whitlockite),
            chem(FLUORAPATITE_RECORD, "Ca5(PO4)3F", "s", self.fluorapatite),
            chem(
                HYDROXYAPATITE_RECORD,
                "Ca5(PO4)3OH",
                "s",
                self.hydroxyapatite,
            ),
            chem(MCPM_RECORD, "Ca(H2PO4)2·H2O", "s", self.mcpm),
            chem(DCPD_RECORD, "CaHPO4·2H2O", "s", self.dcpd),
            chem(STRENGITE_RECORD, "FePO4·2H2O", "s", self.strengite),
            chem(BERLINITE_RECORD, "AlPO4", "s", self.berlinite),
            phase(Species::Calcite, self.calcite),
            phase(Species::Quartz, self.quartz),
            phase(Species::Hematite, self.hematite),
            phase(Species::Corundum, self.corundum),
            chem(GYPSUM_RECORD, "CaSO4·2H2O", "s", self.gypsum),
            chem(ANHYDRITE_RECORD, "CaSO4", "s", self.anhydrite),
            chem(HALITE_RECORD, "NaCl", "s", self.halite),
            chem(THENARDITE_RECORD, "Na2SO4", "s", self.thenardite),
            chem(BISULFATE_RECORD, "NaHSO4", "s", self.bisulfate),
            chem(MASCAGNITE_RECORD, "(NH4)2SO4", "s", self.mascagnite),
            chem(SALAMMONIAC_RECORD, "NH4Cl", "s", self.salammoniac),
            chem(STRUVITE_RECORD, "MgNH4PO4·6H2O", "s", self.struvite),
            chem(PYROPHOSPHATE_RECORD, "Mg2P2O7", "s", self.pyrophosphate),
            chem(WATER_RECORD, "H2O", "l", self.water),
            chem(SULFURIC_RECORD, "H2SO4", "l", self.sulfuric_acid),
            chem(H_PLUS_RECORD, "H+", "aq", self.h_plus),
            chem(CL_MINUS_RECORD, "Cl-", "aq", self.cl_minus),
            chem(SO4_2MINUS_RECORD, "SO4^2-", "aq", self.so4_2minus),
            chem(NH3_AQ_RECORD, "NH3", "aq", self.nh3_aq),
            chem(NH4_PLUS_RECORD, "NH4+", "aq", self.nh4_plus),
            chem(CA_2PLUS_RECORD, "Ca^2+", "aq", self.ca_2plus),
            chem(H2PO4_MINUS_RECORD, "H2PO4-", "aq", self.h2po4_minus),
            chem(HPO4_2MINUS_RECORD, "HPO4^2-", "aq", self.hpo4_2minus),
            chem(H3PO4_AQ_RECORD, "H3PO4", "aq", self.h3po4_aq),
            chem(HCL_GAS_RECORD, "HCl", "g", self.hcl_gas),
            chem(STEAM_RECORD, "H2O", "g", self.steam),
            chem(NITROGEN_RECORD, "N2", "g", self.nitrogen),
            chem(OXYGEN_RECORD, "O2", "g", self.oxygen),
            chem(CO2_GAS_RECORD, "CO2", "g", self.co2_gas),
            chem(NH3_GAS_RECORD, "NH3", "g", self.nh3_gas),
            chem(HF_GAS_RECORD, "HF", "g", self.hf_gas),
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

pub(crate) fn thermo() -> Result<&'static Thermochemistry, Error> {
    static T: OnceLock<Result<Thermochemistry, Error>> = OnceLock::new();
    T.get_or_init(Thermochemistry::builtin)
        .as_ref()
        .map_err(Clone::clone)
}

pub(crate) fn ledger_scalar(id: &str) -> Result<f64, Error> {
    let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
    ledger
        .property(id)
        .filter(|p| p.values.len() == 1 && p.values[0].is_finite())
        .map(|p| p.values[0])
        .ok_or_else(|| Error::Data(format!("missing {id}")))
}

/// Standard formation enthalpies at 298.15 K (USGS B2131), J/mol.
#[derive(Debug, Clone, Copy)]
pub struct Enthalpy298 {
    pub water_liquid: f64,
    pub steam: f64,
    pub carbon_dioxide: f64,
    pub calcite: f64,
    pub quartz: f64,
    pub hematite: f64,
    pub corundum: f64,
    pub hcl_gas: f64,
    pub cl_minus_aq: f64,
    pub halite: f64,
    pub thenardite: f64,
    pub sulfuric_acid_liquid: f64,
    pub sulfate_ion_aq: f64,
    pub ammonia_gas: f64,
    pub ammonium_ion_aq: f64,
    pub mascagnite: f64,
    pub anhydrite: f64,
    pub gypsum: f64,
    pub whitlockite: f64,
    pub fluorapatite: f64,
    pub hydroxyapatite: f64,
    pub strengite: f64,
    pub hydrogen_fluoride: f64,
    pub phosphorus_pentoxide: f64,
}

pub fn enthalpy_298() -> Result<&'static Enthalpy298, Error> {
    static H: OnceLock<Result<Enthalpy298, Error>> = OnceLock::new();
    H.get_or_init(|| {
        let t = thermo()?;
        let h = |s: Species| t.at(s, REFERENCE_K).map(|p| p.enthalpy_j_per_mol);
        Ok(Enthalpy298 {
            water_liquid: ledger_scalar("usgs.water.formation_enthalpy")?,
            steam: h(Species::Steam)?,
            carbon_dioxide: h(Species::CarbonDioxide)?,
            calcite: h(Species::Calcite)?,
            quartz: h(Species::Quartz)?,
            hematite: h(Species::Hematite)?,
            corundum: h(Species::Corundum)?,
            hcl_gas: ledger_scalar("usgs.hydrogen_chloride.formation_enthalpy")?,
            cl_minus_aq: ledger_scalar("usgs.chloride_ion.formation_enthalpy")?,
            halite: ledger_scalar("usgs.halite.formation_enthalpy")?,
            thenardite: ledger_scalar("usgs.thenardite.formation_enthalpy")?,
            sulfuric_acid_liquid: ledger_scalar("usgs.sulfuric_acid_liquid.formation_enthalpy")?,
            sulfate_ion_aq: ledger_scalar("usgs.sulfate_ion.formation_enthalpy")?,
            ammonia_gas: ledger_scalar("usgs.ammonia_gas.formation_enthalpy")?,
            ammonium_ion_aq: ledger_scalar("usgs.ammonium_ion.formation_enthalpy")?,
            mascagnite: ledger_scalar("usgs.mascagnite.formation_enthalpy")?,
            anhydrite: ledger_scalar("usgs.anhydrite.formation_enthalpy")?,
            gypsum: ledger_scalar("usgs.gypsum.formation_enthalpy")?,
            whitlockite: ledger_scalar("usgs.whitlockite.formation_enthalpy")?,
            fluorapatite: ledger_scalar("usgs.fluorapatite.formation_enthalpy")?,
            hydroxyapatite: ledger_scalar("usgs.hydroxyapatite.formation_enthalpy")?,
            strengite: ledger_scalar("usgs.strengite.formation_enthalpy")?,
            hydrogen_fluoride: ledger_scalar("usgs.hydrogen_fluoride.formation_enthalpy")?,
            phosphorus_pentoxide: ledger_scalar("usgs.phosphorus_pentoxide.formation_enthalpy")?,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

impl Enthalpy298 {
    /// Infinite-dilution heat of absorption HCl(g) -> H+(aq) + Cl-(aq) at
    /// 298.15 K, J/mol (-74.8 kJ/mol).
    pub fn hcl_absorption(&self) -> f64 {
        self.cl_minus_aq - self.hcl_gas
    }

    /// Water vaporization H2O(l) -> H2O(g) at 298.15 K, J/mol (+44.0 kJ/mol).
    pub fn water_vaporization(&self) -> f64 {
        self.steam - self.water_liquid
    }

    /// Full salt-cake reaction 2 NaCl(s) + H2SO4(l) -> Na2SO4(s) + 2 HCl(g)
    /// at 298.15 K, J per mol Na2SO4 formed (+69.4 kJ/mol).
    pub fn salt_cake_reaction(&self) -> f64 {
        self.thenardite + 2.0 * self.hcl_gas - 2.0 * self.halite - self.sulfuric_acid_liquid
    }

    /// Gypsum hydration CaSO4(s) + 2 H2O(l) -> CaSO4·2H2O(s) at 298.15 K,
    /// J/mol (-17.0 kJ/mol).
    pub fn gypsum_hydration(&self) -> f64 {
        self.gypsum - self.anhydrite - 2.0 * self.water_liquid
    }

    /// Carbonate acidulation CaCO3(s) + H2SO4(l) -> CaSO4(s) + CO2(g) + H2O(l)
    /// at 298.15 K, J/mol.
    pub fn carbonate_acidulation(&self) -> f64 {
        self.anhydrite + self.carbon_dioxide + self.water_liquid
            - self.calcite
            - self.sulfuric_acid_liquid
    }
}

pub(crate) fn add(map: &mut BTreeMap<String, f64>, key: &str, n: f64) {
    if n != 0.0 {
        *map.entry(key.to_owned()).or_insert(0.0) += n;
    }
}

/// Verify element and charge conservation between input lots (`before`),
/// output lots (`after`) and off-gas/exchange formulas (`gone`).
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

/// Element moles of a gas or reagent exchange given by chemical formula.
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

pub(crate) fn fm(formula: &str, elements: &ElementTable) -> Result<f64, Error> {
    species_molar_mass_formula(formula, elements)
}

pub(crate) fn sm(species: Species, elements: &ElementTable) -> Result<f64, Error> {
    species_molar_mass(species, elements)
}
