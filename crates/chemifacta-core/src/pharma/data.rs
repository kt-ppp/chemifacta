//! Cleared tables and provisional settings for `chemifacta_core::pharma`
//! (FERM2: medicinal chemicals).

use std::{collections::BTreeMap, sync::OnceLock};

use serde::Deserialize;

use super::PharmaError;
use crate::ledger::{Ledger, Permission};

const TABLES_TOML: &str = include_str!("../../../../data/ferm2/pharma-tables.toml");
const SETTINGS_TOML: &str = include_str!("../../../../data/ferm2/pharma.toml");

fn bad(msg: impl Into<String>) -> PharmaError {
    PharmaError::Data(msg.into())
}

/// The measured and empirical figures, equal to the ledger properties.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedData {
    schema_version: u32,
    classification: String,
    pub sources: Vec<String>,
    pub salicylic: Salicylic,
    pub acetanilide: Acetanilide,
    pub aspirin: Aspirin,
    pub ether: Ether,
    pub chloroform: Chloroform,
    pub phenol: Phenol,
    pub bicarbonate: Bicarbonate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Salicylic {
    /// melting point min, max (degC), assay min, ash max, mL water per g cold, mL boiling water per g.
    pub spec: [f64; 6],
    /// Schmitt low, high (degC), only-salicylate limit, para-main temperature, regulated para share.
    pub carboxylation: [f64; 5],
    /// Kolbe start, middle, final (degC), hours low, high, phenol share distilled back.
    pub kolbe: [f64; 6],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acetanilide {
    pub spec: [f64; 5],
    pub practice: [f64; 4],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aspirin {
    pub spec: [f64; 4],
    pub charge: [f64; 6],
    pub equilibrium: [f64; 6],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ether {
    pub practice: [f64; 7],
    pub spec: [f64; 5],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chloroform {
    pub practice: [f64; 8],
    pub spec: [f64; 7],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phenol {
    pub spec: [f64; 4],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bicarbonate {
    pub spec: [f64; 3],
}

impl SourcedData {
    fn check(self, ledger: &Ledger) -> Result<Self, PharmaError> {
        if self.schema_version != 1 || self.classification != "empirical" {
            return Err(bad("pharma-tables header"));
        }
        for id in &self.sources {
            let src = ledger
                .sources()
                .find(|s| &s.id == id)
                .ok_or_else(|| bad(format!("missing ledger source {id}")))?;
            if src.permission != Permission::Cleared {
                return Err(bad(format!("uncleared source {id}")));
            }
        }
        let check = |id: &str, expected: &[f64]| -> Result<(), PharmaError> {
            let prop = ledger
                .property(id)
                .ok_or_else(|| bad(format!("missing ledger property {id}")))?;
            if prop.values.as_slice() != expected {
                return Err(bad(format!("table mismatch with ledger property {id}")));
            }
            Ok(())
        };
        check("ferm2.salicylic.spec", &self.salicylic.spec)?;
        check(
            "ferm2.salicylic.carboxylation",
            &self.salicylic.carboxylation,
        )?;
        check("ferm2.salicylic.kolbe", &self.salicylic.kolbe)?;
        check("ferm2.acetanilide.spec", &self.acetanilide.spec)?;
        check("ferm2.acetanilide.practice", &self.acetanilide.practice)?;
        check("ferm2.aspirin.spec", &self.aspirin.spec)?;
        check("ferm2.aspirin.charge", &self.aspirin.charge)?;
        check("ferm2.aspirin.equilibrium", &self.aspirin.equilibrium)?;
        check("ferm2.ether.practice", &self.ether.practice)?;
        check("ferm2.ether.spec", &self.ether.spec)?;
        check("ferm2.chloroform.practice", &self.chloroform.practice)?;
        check("ferm2.chloroform.spec", &self.chloroform.spec)?;
        check("ferm2.phenol.spec", &self.phenol.spec)?;
        check("ferm2.bicarbonate.spec", &self.bicarbonate.spec)?;
        Ok(self)
    }
}

pub fn sourced(ledger: &Ledger) -> Result<SourcedData, PharmaError> {
    let parsed: SourcedData = toml::from_str(TABLES_TOML).map_err(|e| bad(e.to_string()))?;
    parsed.check(ledger)
}

// ---------------------------------------------------------------- settings

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ranges {
    pub charge_kg: [f64; 2],
    pub water_kg: [f64; 2],
    pub temperature_k: [f64; 2],
    pub hours: [f64; 2],
    pub pressure_pa: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carboxylation {
    pub alkali_ratio: [f64; 2],
    pub schmitt_min_pa: f64,
    pub schmitt_full_pa: f64,
    pub kolbe_max_pa: f64,
    pub schmitt_tau_h: f64,
    pub schmitt_ref_k: f64,
    pub kolbe_tau_h: f64,
    pub kolbe_ref_k: f64,
    pub kolbe_min_k: f64,
    pub q10: f64,
    pub para_at_493k: f64,
    pub para_exponent: f64,
    pub para_per_excess_alkali: f64,
    pub resin_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crystals {
    pub entrainment: f64,
    pub resin_kept_on_recrystallisation: f64,
    pub cold_k: f64,
    pub hot_k: f64,
    pub ethanol_hot_k: f64,
    pub min_cool_k: f64,
    pub hydrolysis_per_h: f64,
    pub hydrolysis_q10: f64,
    pub dry_per_h: f64,
    pub dry_scale_k: f64,
    pub dry_max_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcetanilideSettings {
    pub open_loss: f64,
    pub open_conversion: f64,
    pub closed_k: f64,
    pub tau_h: f64,
    pub tau_ref_k: f64,
    pub q10: f64,
    pub min_k: f64,
    pub max_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AspirinSettings {
    pub catalyst_factor: f64,
    pub max_catalyst_fraction: f64,
    pub tau_ref_h: f64,
    pub tau_ref_k: f64,
    pub min_k: f64,
    pub max_k: f64,
    pub salsalate_limit_k: f64,
    pub salsalate_per_h: f64,
    pub salsalate_scale_k: f64,
    pub iron_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EsterSettings {
    pub k_eq: f64,
    pub tau_h: f64,
    pub tau_ref_k: f64,
    pub catalyst_gain: f64,
    pub q10: f64,
    pub min_k: f64,
    pub max_k: f64,
    pub max_catalyst_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EtherSettings {
    pub low_k: f64,
    pub high_k: f64,
    pub full_conversion_k: f64,
    pub no_conversion_k: f64,
    pub base_ethylene: f64,
    pub base_aldehyde: f64,
    pub ethylene_per_k: f64,
    pub aldehyde_per_k: f64,
    pub max_side: f64,
    pub acid_capacity_ratio: f64,
    pub max_feed_per_acid_h: f64,
    pub water_retained: f64,
    pub so2_dissolved: f64,
    pub evaporation_loss: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChloroformSettings {
    pub cooling_k: f64,
    pub loss_start_k: f64,
    pub loss_full_k: f64,
    pub loss_max: f64,
    pub ethanol_yield: f64,
    pub acetone_yield: f64,
    pub tau_h: f64,
    pub tau_ref_k: f64,
    pub q10: f64,
    pub min_k: f64,
    pub max_k: f64,
    pub available_chlorine: f64,
    pub water_carry: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rectify {
    pub width_k: f64,
    pub azeotrope_k: f64,
    pub azeotrope_ethanol_fraction: f64,
    pub condenser_loss: f64,
    pub loss_below_k: f64,
    pub min_cut_k: f64,
    pub max_cut_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Melting {
    pub depression_k: f64,
    pub pure_c: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tests {
    pub iron_faint: f64,
    pub iron_violet: f64,
    pub acid_reaction_mmol_per_kg: f64,
    pub aldehyde_mmol_per_kg: f64,
    pub chloride_mmol_per_kg: f64,
    pub titration_sample_g: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub phenol_kg: f64,
    pub aniline_kg: f64,
    pub acetic_kg: f64,
    pub anhydride_kg: f64,
    pub methanol_kg: f64,
    pub ethanol_kg: f64,
    pub acetone_kg: f64,
    pub bleaching_kg: f64,
    pub sulfuric_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instruments {
    pub balance_resolution_kg: f64,
    pub balance_random_kg: f64,
    pub thermometer_resolution_k: f64,
    pub thermometer_random_k: f64,
    pub melting_resolution_k: f64,
    pub melting_random_k: f64,
    pub burette_resolution_ml: f64,
    pub burette_random_ml: f64,
    pub hydrometer_resolution: f64,
    pub hydrometer_random: f64,
    pub ash_resolution_fraction: f64,
    pub ash_random_fraction: f64,
    pub heat_resolution_kj: f64,
    pub heat_random_kj: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Times {
    pub setup_s: f64,
    pub pour_s: f64,
    pub weigh_s: f64,
    pub observe_s: f64,
    pub melting_s: f64,
    pub iron_s: f64,
    pub ash_s: f64,
    pub titration_s: f64,
    pub gravity_s: f64,
    pub acid_s: f64,
    pub chloride_s: f64,
    pub aldehyde_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solubility {
    pub cold_water: f64,
    pub hot_water: f64,
    pub cold_ethanol: f64,
    pub hot_ethanol: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enthalpies {
    pub schmitt: f64,
    pub kolbe: f64,
    pub neutralisation_strong: f64,
    pub acetanilide: f64,
    pub aspirin: f64,
    pub salsalate: f64,
    pub hydrolysis_aspirin: f64,
    pub hydrolysis_anhydride: f64,
    pub ester: f64,
    pub ether: f64,
    pub ethylene: f64,
    pub aldehyde_so2: f64,
    pub chloroform_from_ethanol: f64,
    pub chloroform_from_acetone: f64,
    pub chloroform_side: f64,
    pub hypochlorite_loss: f64,
    pub iron: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    classification: String,
    pub ranges: Ranges,
    pub carboxylation: Carboxylation,
    pub crystals: Crystals,
    pub acetanilide: AcetanilideSettings,
    pub aspirin: AspirinSettings,
    pub ester: EsterSettings,
    pub ether: EtherSettings,
    pub chloroform: ChloroformSettings,
    pub rectify: Rectify,
    pub melting: Melting,
    pub tests: Tests,
    pub bench: Bench,
    pub instruments: Instruments,
    pub time: Times,
    pub density: BTreeMap<String, f64>,
    pub boiling_point_k: BTreeMap<String, f64>,
    pub solubility: BTreeMap<String, Solubility>,
    pub enthalpy_kj_per_mol: Enthalpies,
}

static SETTINGS: OnceLock<Result<Settings, String>> = OnceLock::new();

pub fn settings() -> Result<&'static Settings, PharmaError> {
    SETTINGS
        .get_or_init(|| {
            let s: Settings = toml::from_str(SETTINGS_TOML).map_err(|e| e.to_string())?;
            if s.schema_version != 1 || s.classification != "provisional" {
                return Err("pharma settings header".to_owned());
            }
            Ok(s)
        })
        .as_ref()
        .map_err(|e| bad(e.clone()))
}

/// The settings text, for the data fingerprint of an experiment record.
pub fn fingerprint_text() -> (&'static str, &'static str) {
    (TABLES_TOML, SETTINGS_TOML)
}
