//! Provisional and simplified settings of the ELEC1b electrochemistry model
//! (`data/elec/electro.toml`) and adapted USGS PHREEQC conductivity constants
//! (`data/elec/phreeqc-conductivity.toml`).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::Error;

pub const ELECTRO_SOURCE: &str = include_str!("../../../../data/elec/electro.toml");
pub const PHREEQC_SOURCE: &str = include_str!("../../../../data/elec/phreeqc-conductivity.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ElectrodeMaterial {
    Platinum,
    Copper,
    Zinc,
    Graphite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HalfReaction {
    HydrogenEvolution,
    OxygenEvolution,
    CopperRedox,
    ZincRedox,
    /// ELEC2b: 2 Cl- -> Cl2 + 2 e- (diaphragm salt cell only).
    ChlorineEvolution,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub classification: String,
    pub validity: Validity,
    pub thermal: Thermal,
    pub cell_defaults: CellDefaults,
    pub kinetics: Kinetics,
    pub instruments: Instruments,
    pub bench: Bench,
    pub timing: Timing,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub minimum_k: f64,
    pub maximum_k: f64,
    pub minimum_pa: f64,
    pub maximum_pa: f64,
    pub max_molality_mol_per_kgw: f64,
    pub divalent_viscosity_warn_molality: f64,
    pub max_substep_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thermal {
    pub solution_cp_j_per_kg_k: f64,
    pub cu_cp_j_per_mol_k: f64,
    pub zn_cp_j_per_mol_k: f64,
    pub pt_cp_j_per_mol_k: f64,
    pub graphite_cp_j_per_mol_k: f64,
    pub h2_cp_j_per_mol_k: f64,
    pub o2_cp_j_per_mol_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellDefaults {
    pub daniell_area_m2: f64,
    pub daniell_gap_m: f64,
    pub daniell_diaphragm_ohm: f64,
    pub electrolysis_area_m2: f64,
    pub electrolysis_gap_m: f64,
    pub electrolysis_diaphragm_ohm: f64,
    pub km_unstirred_m_per_s: f64,
    pub km_stirred_m_per_s: f64,
    pub default_ambient_ua_w_per_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinetics {
    pub alpha_default: f64,
    pub her_j0_pt_a_per_m2: f64,
    pub her_j0_cu_a_per_m2: f64,
    pub her_j0_zn_a_per_m2: f64,
    pub her_j0_graphite_a_per_m2: f64,
    pub oer_j0_pt_a_per_m2: f64,
    pub oer_j0_graphite_a_per_m2: f64,
    pub oer_j0_cu_passivated_a_per_m2: f64,
    pub cu_j0_a_per_m2: f64,
    pub zn_j0_a_per_m2: f64,
    pub trace_ion_molality: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instruments {
    pub voltmeter_resolution_v: f64,
    pub voltmeter_half_width_v: f64,
    pub voltmeter_uncalibrated_bias_v: f64,
    pub ammeter_resolution_a: f64,
    pub ammeter_half_width_a: f64,
    pub ammeter_uncalibrated_bias_a: f64,
    pub balance_resolution_kg: f64,
    pub balance_half_width_kg: f64,
    pub thermometer_resolution_k: f64,
    pub thermometer_half_width_k: f64,
    pub gas_burette_resolution_m3: f64,
    pub gas_burette_half_width_m3: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub zinc_plate_kg: f64,
    pub copper_plate_kg: f64,
    pub platinum_strip_kg: f64,
    pub graphite_rod_kg: f64,
    pub cuso4_1m_kg: f64,
    pub cuso4_05m_kg: f64,
    pub cuso4_005m_kg: f64,
    pub znso4_1m_kg: f64,
    pub h2so4_1m_kg: f64,
    pub na2so4_05m_kg: f64,
    pub k2so4_05m_kg: f64,
    pub kcl_1m_kg: f64,
    pub water_kg: f64,
    pub chalcanthite_kg: f64,
    pub goslarite_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub assemble_cell_s: f64,
    pub disassemble_cell_s: f64,
    pub weigh_electrode_s: f64,
    pub measure_voltage_s: f64,
    pub measure_gas_volume_s: f64,
    pub prepare_solution_s: f64,
    pub observe_s: f64,
    pub calibrate_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhreeqcConductivityData {
    pub schema_version: u32,
    pub source: String,
    pub phreeqc_viscosity_0_25_mpa_s: f64,
    pub equilibria: PhreeqcEquilibria,
    pub species: Vec<PhreeqcSpecies>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhreeqcEquilibria {
    pub h2o_log_k: f64,
    pub h2o_delta_h_j: f64,
    pub hso4_log_k: f64,
    pub hso4_delta_h_j: f64,
    pub naso4_log_k: f64,
    pub naso4_delta_h_j: f64,
    pub kso4_log_k: f64,
    pub kso4_delta_h_j: f64,
    pub cuso4_log_k: f64,
    pub cuso4_delta_h_j: f64,
    pub znso4_log_k: f64,
    pub znso4_delta_h_j: f64,
    pub znso4_2_log_k: f64,
    pub znso4_2_delta_h_j: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhreeqcSpecies {
    pub name: String,
    pub charge: i32,
    pub gfw: f64,
    pub gamma: [f64; 2],
    #[serde(default)]
    pub vm: Option<[f64; 10]>,
    #[serde(default)]
    pub dw: Option<[f64; 7]>,
    #[serde(default)]
    pub viscosity: Option<[f64; 7]>,
}

pub fn params() -> Result<&'static Params, Error> {
    static P: OnceLock<Result<Params, String>> = OnceLock::new();
    P.get_or_init(|| {
        let p: Params = toml::from_str(ELECTRO_SOURCE).map_err(|e| e.to_string())?;
        if p.schema_version != 1 {
            return Err("unsupported electro.toml schema".into());
        }
        Ok(p)
    })
    .as_ref()
    .map_err(|e| Error::Data(e.clone()))
}

pub fn phreeqc_data() -> Result<&'static PhreeqcConductivityData, Error> {
    static D: OnceLock<Result<PhreeqcConductivityData, String>> = OnceLock::new();
    D.get_or_init(|| {
        let d: PhreeqcConductivityData =
            toml::from_str(PHREEQC_SOURCE).map_err(|e| e.to_string())?;
        if d.schema_version != 1 {
            return Err("unsupported phreeqc-conductivity.toml schema".into());
        }
        Ok(d)
    })
    .as_ref()
    .map_err(|e| Error::Data(e.clone()))
}

pub(crate) fn check_temperature(temperature_k: f64) -> Result<(), Error> {
    if !temperature_k.is_finite() {
        return Err(Error::Input("temperature must be finite"));
    }
    let v = &params()?.validity;
    if temperature_k < v.minimum_k || temperature_k > v.maximum_k {
        return Err(Error::Range(
            "temperature outside the aqueous electrochemical cell range",
        ));
    }
    Ok(())
}

pub(crate) fn check_temperature_pressure(
    temperature_k: f64,
    pressure_pa: f64,
) -> Result<(), Error> {
    check_temperature(temperature_k)?;
    if !pressure_pa.is_finite() {
        return Err(Error::Input("pressure must be finite"));
    }
    let v = &params()?.validity;
    if pressure_pa < v.minimum_pa || pressure_pa > v.maximum_pa {
        return Err(Error::Range(
            "pressure outside the laboratory gas/electrolyte range",
        ));
    }
    Ok(())
}

impl ElectrodeMaterial {
    pub fn j0_her(self, k: &Kinetics) -> f64 {
        match self {
            Self::Platinum => k.her_j0_pt_a_per_m2,
            Self::Copper => k.her_j0_cu_a_per_m2,
            Self::Zinc => k.her_j0_zn_a_per_m2,
            Self::Graphite => k.her_j0_graphite_a_per_m2,
        }
    }

    pub fn j0_oer(self, k: &Kinetics) -> f64 {
        match self {
            Self::Platinum => k.oer_j0_pt_a_per_m2,
            Self::Graphite => k.oer_j0_graphite_a_per_m2,
            Self::Copper | Self::Zinc => k.oer_j0_cu_passivated_a_per_m2,
        }
    }
}
