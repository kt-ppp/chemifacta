//! Settings of `data/elec/chlor-alkali.toml` (provisional) and the measured
//! inputs of the ledger (`data/ledger/elec2b.toml`).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::electro::{Error, FARADAY_C_PER_MOL, GAS_CONSTANT, fm};

pub const CHLOR_ALKALI_SOURCE: &str = include_str!("../../../../../data/elec/chlor-alkali.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub kinetics: Kinetics,
    pub diaphragm: Diaphragm,
    pub first_generation: FirstGeneration,
    pub anode: Anodes,
    pub bleach: Bleach,
    pub bench: Bench,
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub minimum_pa: f64,
    pub maximum_pa: f64,
    pub max_substep_s: f64,
    pub max_run_s: f64,
    pub max_vapor_share: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinetics {
    pub alpha: f64,
    pub activation_energy_j_per_mol: f64,
    pub reference_k: f64,
    pub chlorine_j0_graphite_a_per_m2: f64,
    pub chlorine_j0_magnetite_a_per_m2: f64,
    pub oxygen_j0_graphite_a_per_m2: f64,
    pub oxygen_j0_magnetite_a_per_m2: f64,
    pub chloride_mass_transfer_m_per_s: f64,
    pub anolyte_ph: f64,
}

impl Kinetics {
    /// An exchange current density given at `reference_k`, at `t`.
    pub fn j0_at(&self, j0_reference: f64, reference_k: f64, t: f64) -> f64 {
        j0_reference
            * (-self.activation_energy_j_per_mol / GAS_CONSTANT * (1.0 / t - 1.0 / reference_k))
                .exp()
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diaphragm {
    pub formation_factor: f64,
    pub naoh_diffusivity_298_m2_per_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirstGeneration {
    pub temperature_k: f64,
    pub current_density_a_per_m2: f64,
    pub anode_gap_m: f64,
    pub cathode_gap_m: f64,
    pub contact_resistance_ohm_m2: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anodes {
    pub carbon: AnodeParams,
    pub magnetite: AnodeParams,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnodeParams {
    pub body_resistance_ohm_m2: f64,
    pub oxygen_burn_share: f64,
    pub crumble_per_burnt: f64,
    pub chlorate_share: f64,
    pub wear_mol_per_faraday: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bleach {
    pub max_chlorine_per_lime: f64,
    pub chlorine_recovery: f64,
    pub decomposition_onset_k: f64,
    pub decomposition_reference_k: f64,
    pub decomposition_rate_per_h_at_reference: f64,
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub slaked_lime_free_water_per_hydroxide_mass: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub salt_kg: f64,
    pub water_kg: f64,
    pub slaked_lime_kg: f64,
    pub magnetite_anode_kg: f64,
    pub carbon_anode_kg: f64,
    pub iron_cathode_kg: f64,
    pub cell_area_m2: f64,
    pub max_current_a: f64,
    pub standard_acid_mol_per_l: f64,
    pub silver_nitrate_mol_per_l: f64,
    pub thiosulfate_mol_per_l: f64,
    pub alkali_flask_l: f64,
    pub alkali_aliquot_l: f64,
    pub chloride_aliquot_l: f64,
    pub bleach_flask_l: f64,
    pub bleach_aliquot_l: f64,
    pub minimum_sample_kg: f64,
    pub maximum_sample_kg: f64,
    pub gas_sample_m3: f64,
    pub burette_resolution_m3: f64,
    pub burette_half_width_m3: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub prepare_brine_s: f64,
    pub assemble_s: f64,
    pub heat_s: f64,
    pub analyse_gas_s: f64,
    pub titrate_catholyte_s: f64,
    pub absorb_setup_s: f64,
    pub assay_bleach_s: f64,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, String>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(CHLOR_ALKALI_SOURCE).map_err(|e| e.to_string())?;
        if p.schema_version != 1 {
            return Err("unsupported chlor-alkali.toml schema".into());
        }
        Ok(p)
    })
    .as_ref()
    .map_err(|e| Error::Data(e.clone()))
}

/// Historical and measured inputs read from the ledger.
#[derive(Debug, Clone, Copy)]
pub struct Inputs {
    /// Cement diaphragm of the Griesheim cell, m (Allmand p.363).
    pub diaphragm_thickness_m: f64,
    /// Salt brine the cathode compartment starts with, kg/m3 (p.364).
    pub catholyte_salt_kg_per_m3: f64,
    /// Hydrogen on iron: (current density A/m2, overvoltage V, K), p.119.
    pub iron_hydrogen_point: (f64, f64, f64),
    /// Formation enthalpies at 298.15 K, J/mol.
    pub dfh_na_ion: f64,
    pub dfh_cl_ion: f64,
    pub dfh_oh_ion: f64,
    pub dfh_chlorate_ion: f64,
    pub dfh_halite: f64,
    pub dfh_water: f64,
    pub dfh_steam: f64,
    pub dfh_co2: f64,
    pub s_chlorine: f64,
    pub cp_chlorine: f64,
}

pub fn inputs() -> Result<&'static Inputs, Error> {
    static I: OnceLock<Result<Inputs, Error>> = OnceLock::new();
    I.get_or_init(|| {
        let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let get = |id: &str| -> Result<&crate::ledger::Property, Error> {
            ledger
                .property(id)
                .ok_or_else(|| Error::Data(format!("missing ledger property {id}")))
        };
        let scalar = |id: &str| -> Result<f64, Error> { Ok(get(id)?.values[0]) };
        let at_298 = |id: &str| -> Result<f64, Error> {
            get(id)?
                .values
                .as_chunks::<2>()
                .0
                .iter()
                .find(|r| (r[0] - 298.15).abs() < 1e-6)
                .map(|r| r[1])
                .ok_or_else(|| Error::Data(format!("missing 298.15 K row in {id}")))
        };
        let point = &get("allmand.iron.hydrogen_overpotential_point")?.values;
        let thermo = crate::electro::thermo_298()?;
        Ok(Inputs {
            diaphragm_thickness_m: scalar("allmand.griesheim.diaphragm_thickness")?,
            catholyte_salt_kg_per_m3: scalar("allmand.griesheim.starting_catholyte_salt")?,
            iron_hydrogen_point: (point[0], point[1], point[2]),
            dfh_na_ion: scalar("usgs.sodium_ion.formation_enthalpy")?,
            dfh_cl_ion: thermo.chloride_ion.df_h_j,
            dfh_oh_ion: thermo.hydroxide_ion.df_h_j,
            dfh_chlorate_ion: scalar("llnl.chlorate_ion.formation_enthalpy")?,
            dfh_halite: scalar("usgs.halite.formation_enthalpy")?,
            dfh_water: thermo.water_liquid.df_h_j,
            dfh_steam: scalar("usgs.steam.formation_enthalpy")?,
            dfh_co2: scalar("usgs.carbon_dioxide.formation_enthalpy")?,
            s_chlorine: at_298("usgs.chlorine.entropy")?,
            cp_chlorine: at_298("usgs.chlorine.heat_capacity")?,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Exchange current density of hydrogen on iron at the measured point's
/// temperature, from the one measured point and the assumed transfer
/// coefficient [estimate].
pub fn iron_hydrogen_j0() -> Result<(f64, f64), Error> {
    let (j, eta, t) = inputs()?.iron_hydrogen_point;
    let alpha = params()?.kinetics.alpha;
    Ok((
        j * (-alpha * FARADAY_C_PER_MOL * eta / (GAS_CONSTANT * t)).exp(),
        t,
    ))
}

/// Molar mass of a formula with the bundled element table, kg/mol.
pub(crate) fn molar_mass(formula: &str) -> Result<f64, Error> {
    static E: OnceLock<Result<crate::element::ElementTable, String>> = OnceLock::new();
    let elements = E
        .get_or_init(|| crate::element::ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| Error::Data(e.clone()))?;
    fm(formula, elements)
}
