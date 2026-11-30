//! The PET1c data: numbers read from the page images
//! (data/petroleum/refining-tables.toml, used only while their ledger
//! sources are cleared) and the provisional settings
//! (data/petroleum/refining.toml).

use std::{collections::BTreeMap, sync::OnceLock};

use serde::Deserialize;

use super::RefineError;
use crate::ledger::{Ledger, Permission};

pub const TABLES_SOURCE: &str = include_str!("../../../../data/petroleum/refining-tables.toml");
pub const SETTINGS_SOURCE: &str = include_str!("../../../../data/petroleum/refining.toml");

// ------------------------------------------------------------ sourced

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NaphthaPart {
    pub name: String,
    pub percent: f64,
    pub baume: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParaffinicTable {
    pub source: String,
    pub locator: String,
    pub crude_baume: f64,
    pub naphtha: f64,
    pub kerosene: f64,
    pub heavy: f64,
    pub wax: f64,
    pub loss: f64,
    pub naphtha_parts: Vec<NaphthaPart>,
    pub kerosene_baume: f64,
    pub heavy_baume: f64,
    pub coke: f64,
    pub still_loss: f64,
}

/// PET1e: slow (destructive) distillation of the Eastern crude.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrackingTable {
    pub source: String,
    pub locator: String,
    pub crude_baume: f64,
    pub naphtha: f64,
    pub kerosene: f64,
    pub residue_range: [f64; 2],
    pub coke_range: [f64; 2],
    pub kerosene_baume: f64,
    pub residue_baume_range: [f64; 2],
    /// The cracked kerosene's fire test, F.
    pub burning_point_f: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NaphthenicTable {
    pub source: String,
    pub locator: String,
    pub crude_specific_gravity: f64,
    pub naphtha_range: [f64; 2],
    pub kerosene_range: [f64; 2],
    pub middle_range: [f64; 2],
    pub residue_range: [f64; 2],
    pub naphtha_specific_gravity: f64,
    pub kerosene_specific_gravity: f64,
    pub middle_specific_gravity: f64,
    pub residue_specific_gravity: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourHeavyTable {
    pub source: String,
    pub locator: String,
    pub crude_baume: f64,
    pub kerosene: f64,
    pub middle: f64,
    pub residue: f64,
    pub loss: f64,
    pub residue_baume: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortOilTable {
    pub source: String,
    pub locator: String,
    pub naphtha: f64,
    pub kerosene: f64,
    pub heavy: f64,
    pub wax: f64,
    pub loss: f64,
    pub crude_specific_gravity_range: [f64; 2],
    pub naphtha_specific_gravity_range: [f64; 2],
    pub coke_range: [f64; 2],
    pub nitrogen_range: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tables {
    pub paraffinic: ParaffinicTable,
    pub paraffinic_cracking: CrackingTable,
    pub naphthenic: NaphthenicTable,
    pub sour_heavy: SourHeavyTable,
    pub retort_oil: RetortOilTable,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireTestData {
    pub source: String,
    pub locator: String,
    pub added_percent: Vec<f64>,
    pub burning_point_f: Vec<f64>,
    pub flashing_point_f: Vec<f64>,
    pub base_source: String,
    pub base_locator: String,
    pub base_burning_point_f: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TreatmentData {
    pub source: String,
    pub locator: String,
    pub acid_volume_percent_low: f64,
    pub acid_fluid_ounces_per_gallon_high: f64,
    pub soda_volume_percent_low: f64,
    pub soda_volume_percent_high: f64,
    pub soda_baume: f64,
    pub acid_hours: f64,
    pub soda_hours: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaxData {
    pub source: String,
    pub locator: String,
    pub chill_temperature_f: f64,
    pub chill_days: f64,
    pub scale_pounds_per_gallon: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortData {
    pub source: String,
    pub locator: String,
    pub oil_temperature_f: f64,
    pub steam_temperature_f: f64,
    pub passage_hours: f64,
    pub steam_gallons_per_ton: [f64; 2],
    pub condensate_liquor_percent: f64,
}

/// PET1d: the burning point below which lamp oil may not be sold.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LampStandard {
    pub source: String,
    pub locator: String,
    pub burning_point_f: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub broxburn: [f64; 5],
    pub baku_average: [f64; 4],
    pub balakhani_trial: [f64; 2],
    pub white_added_percent: Vec<f64>,
    pub white_flashing_point_f: Vec<f64>,
    pub oil_8_added_percent: Vec<f64>,
    pub oil_8_burning_point_f: Vec<f64>,
    pub removal: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedData {
    schema_version: u32,
    pub sources: Vec<String>,
    pub retrieved: String,
    pub tables: Tables,
    pub fire_test: FireTestData,
    pub treatment: TreatmentData,
    pub wax: WaxData,
    pub retort: RetortData,
    pub lamp_standard: LampStandard,
    pub comparison: Comparison,
}

impl SourcedData {
    fn check(self) -> Result<Self, RefineError> {
        let bad = |m: &str| Err(RefineError::Data(format!("petroleum tables: {m}")));
        if self.schema_version != 1 {
            return bad("schema");
        }
        let ledger = Ledger::builtin().map_err(|e| RefineError::Data(e.to_string()))?;
        let t = &self.tables;
        let used = [
            &t.paraffinic.source,
            &t.paraffinic_cracking.source,
            &t.naphthenic.source,
            &t.sour_heavy.source,
            &t.retort_oil.source,
            &self.fire_test.source,
            &self.fire_test.base_source,
            &self.treatment.source,
            &self.wax.source,
            &self.retort.source,
            &self.lamp_standard.source,
        ];
        for id in self.sources.iter().chain(used) {
            if !self.sources.contains(id)
                || !ledger
                    .sources()
                    .any(|s| &s.id == id && s.permission == Permission::Cleared)
            {
                return bad("a source is not listed or not cleared");
            }
        }
        let p = &t.paraffinic;
        let parts: f64 = p.naphtha_parts.iter().map(|x| x.percent).sum();
        if (p.naphtha + p.kerosene + p.heavy + p.wax + p.loss - 100.0).abs() > 1e-9
            || (parts - p.naphtha).abs() > 1e-9
        {
            return bad("the paraffinic table must close at 100");
        }
        let c = &t.paraffinic_cracking;
        let ordered = |r: [f64; 2]| r[0] > 0.0 && r[0] <= r[1];
        // What the rows leave must hold the acid's share and the gas.
        if !(c.naphtha > 0.0
            && c.kerosene > 0.0
            && ordered(c.residue_range)
            && ordered(c.coke_range)
            && ordered(c.residue_baume_range)
            && c.naphtha + c.kerosene + c.residue_range[1] + c.coke_range[1] < 100.0)
        {
            return bad("the cracking table");
        }
        let s = &t.sour_heavy;
        if (s.kerosene + s.middle + s.residue + s.loss - 100.0).abs() > 1e-9 {
            return bad("the sour heavy table must close at 100");
        }
        let r = &t.retort_oil;
        if (r.naphtha + r.kerosene + r.heavy + r.wax + r.loss - 100.0).abs() > 1e-9 {
            return bad("the retort oil table must close at 100");
        }
        let f = &self.fire_test;
        let n = f.added_percent.len();
        if n < 2
            || f.burning_point_f.len() != n
            || f.flashing_point_f.len() != n
            || f.added_percent[0] != 0.0
            || f.added_percent.windows(2).any(|w| w[1] <= w[0])
            || f.burning_point_f.windows(2).any(|w| w[1] >= w[0])
        {
            return bad("fire test nodes");
        }
        // The standard must lie within what the fire test measures.
        let fall = f.base_burning_point_f - self.lamp_standard.burning_point_f;
        if !(fall > 0.0 && fall <= f.burning_point_f[0] - f.burning_point_f[n - 1]) {
            return bad("lamp standard");
        }
        // The cracked kerosene's fire test lies between the standard and the
        // straight burning oil's.
        let cracked = self.tables.paraffinic_cracking.burning_point_f;
        if !(cracked >= self.lamp_standard.burning_point_f && cracked <= f.base_burning_point_f) {
            return bad("cracked fire test");
        }
        Ok(self)
    }
}

// --------------------------------------------------------- provisional

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gravity {
    pub wax: f64,
    pub sour_kerosene: f64,
    pub sour_middle: f64,
    pub retort_kerosene: f64,
    pub retort_heavy: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Composition {
    pub wax: BTreeMap<String, f64>,
    pub coke: BTreeMap<String, f64>,
    pub retort_oil: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Washable {
    pub paraffinic: Vec<String>,
    pub naphthenic: Vec<String>,
    pub sour_heavy: Vec<String>,
    pub retort: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TreatmentSettings {
    pub minimum_acid_mass_fraction: f64,
    pub source_acid_specific_gravity: f64,
    pub source_acid_mass_fraction: f64,
    pub soda_specific_gravity: f64,
    pub soda_mass_fraction: f64,
    pub residual_acid_share: f64,
    pub dose_tolerance: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortSettings {
    pub water_oxygen_share: f64,
    pub fixed_carbon_share: f64,
    pub charge_range_kg: [f64; 2],
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrackingSettings {
    /// The share of the washable products the acid takes.
    pub acid_tar_share: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressSettings {
    pub temperature_tolerance_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireTestSettings {
    pub sample_kg: f64,
    pub random_half_width_f: f64,
    pub resolution_f: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchRock {
    pub mineral_fraction: f64,
    pub organic: BTreeMap<String, f64>,
    pub oil_l_per_t: f64,
    pub ammonium_sulfate_g_per_t: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchStock {
    pub crude_kg: f64,
    pub shale_kg: f64,
    pub cannel_kg: f64,
    pub acid_kg: f64,
    pub acid_mass_fraction: f64,
    pub soda_kg: f64,
    pub water_kg: f64,
    pub still_charge_range_kg: [f64; 2],
    pub shale: BenchRock,
    pub cannel: BenchRock,
    pub paraffinic: BTreeMap<String, f64>,
    pub naphthenic: BTreeMap<String, f64>,
    pub sour_heavy: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetortOilVolume {
    pub kg_per_l: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeatValues {
    pub oil_heat_capacity_kj_per_kg_k: f64,
    pub gas_heat_capacity_kj_per_kg_k: f64,
    pub rock_heat_capacity_kj_per_kg_k: f64,
    pub water_heat_capacity_kj_per_kg_k: f64,
    pub steam_heat_capacity_kj_per_kg_k: f64,
    pub water_latent_kj_per_kg: f64,
    pub wax_latent_kj_per_kg: f64,
    pub retort_oil_latent_kj_per_kg: f64,
    pub cut_upper_c: BTreeMap<String, f64>,
    pub latent_kj_per_kg: BTreeMap<String, f64>,
}

/// PET1d: the refinery's and the retort works' provisional values.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantValues {
    pub furnace_efficiency: f64,
    pub chiller_coefficient_of_performance: f64,
    pub chill_start_k: f64,
    pub recovery_h2so4_share: f64,
    pub recovery_dilute_mass_fraction: f64,
    pub recovery_product_mass_fraction: f64,
    pub recovery_water_start_k: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Times {
    pub prepare_s: f64,
    pub weigh_s: f64,
    pub gravity_s: f64,
    pub observe_s: f64,
    pub fire_test_s: f64,
    pub still_setup_s: f64,
    pub heater_power_w: f64,
    pub cut_switch_s: f64,
    pub cooling_s: f64,
    pub press_s: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    pub classification: String,
    pub gravity: Gravity,
    pub composition: Composition,
    pub washable: Washable,
    pub treatment: TreatmentSettings,
    pub retort: RetortSettings,
    pub cracking: CrackingSettings,
    pub press: PressSettings,
    pub fire_test: FireTestSettings,
    pub bench: BenchStock,
    pub retort_oil_volume: RetortOilVolume,
    pub heat: HeatValues,
    pub plant: PlantValues,
    pub time: Times,
}

fn sums_to_one(map: &BTreeMap<String, f64>) -> bool {
    (map.values().sum::<f64>() - 1.0).abs() < 1e-9 && map.values().all(|v| *v >= 0.0)
}

impl Settings {
    fn check(self) -> Result<Self, RefineError> {
        let c = &self.composition;
        let b = &self.bench;
        let t = &self.treatment;
        let fraction = |v: f64| v > 0.0 && v <= 1.0;
        let cuts = ["naphtha", "kerosene", "middle", "heavy"];
        let p = &self.plant;
        if !(fraction(p.furnace_efficiency)
            && p.chiller_coefficient_of_performance > 0.0
            && (273.15..=323.15).contains(&p.chill_start_k)
            && fraction(p.recovery_h2so4_share)
            && fraction(p.recovery_dilute_mass_fraction)
            && fraction(p.recovery_product_mass_fraction)
            && p.recovery_dilute_mass_fraction <= p.recovery_product_mass_fraction
            && (273.15..373.15).contains(&p.recovery_water_start_k))
        {
            return Err(RefineError::Data("petroleum plant values".into()));
        }
        if !(self.cracking.acid_tar_share >= 0.0 && self.cracking.acid_tar_share < 0.1) {
            return Err(RefineError::Data("petroleum cracking values".into()));
        }
        if self.schema_version != 1
            || self.classification != "provisional"
            || !sums_to_one(&c.wax)
            || !sums_to_one(&c.coke)
            || !sums_to_one(&c.retort_oil)
            || !sums_to_one(&b.paraffinic)
            || !sums_to_one(&b.naphthenic)
            || !sums_to_one(&b.sour_heavy)
            || !sums_to_one(&b.shale.organic)
            || !sums_to_one(&b.cannel.organic)
            || !fraction(t.minimum_acid_mass_fraction)
            || !fraction(t.source_acid_mass_fraction)
            || !fraction(t.soda_mass_fraction)
            || !(t.residual_acid_share >= 0.0 && t.residual_acid_share < 0.5)
            || !fraction(self.retort.water_oxygen_share)
            || !(self.retort.fixed_carbon_share >= 0.0 && self.retort.fixed_carbon_share < 1.0)
            || cuts.iter().any(|k| {
                !self.heat.cut_upper_c.contains_key(*k)
                    || !self.heat.latent_kj_per_kg.contains_key(*k)
            })
        {
            return Err(RefineError::Data("petroleum settings".into()));
        }
        Ok(self)
    }
}

fn parse<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, RefineError> {
    toml::from_str(text).map_err(|e| RefineError::Data(e.to_string()))
}

pub fn sourced() -> Result<&'static SourcedData, RefineError> {
    static D: OnceLock<Result<SourcedData, RefineError>> = OnceLock::new();
    D.get_or_init(|| parse::<SourcedData>(TABLES_SOURCE)?.check())
        .as_ref()
        .map_err(Clone::clone)
}

pub fn settings() -> Result<&'static Settings, RefineError> {
    static D: OnceLock<Result<Settings, RefineError>> = OnceLock::new();
    D.get_or_init(|| parse::<Settings>(SETTINGS_SOURCE)?.check())
        .as_ref()
        .map_err(Clone::clone)
}

/// Specific gravity of a United States Baume reading for liquids lighter
/// than water: 140 / (130 + degrees) (RW2 p.39: 62 B = 0.729).
pub fn baume_light(degrees: f64) -> f64 {
    140.0 / (130.0 + degrees)
}
