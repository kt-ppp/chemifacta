//! The data of the ORG1c still: the measured coal-tar cuts and component
//! yields (data/organic/coal-tar-fractions.toml), Rayleigh's ethanol-water
//! measurements (ethanol-water-vle.toml), the Smithsonian heat values
//! (thermal.toml) and the provisional settings (organic.toml). Measured files
//! are used only while their ledger sources are cleared.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::Deserialize;

use super::StillError;
use crate::ledger::{Ledger, Permission};

pub const TAR_SOURCE: &str = include_str!("../../../../data/organic/coal-tar-fractions.toml");
pub const VLE_SOURCE: &str = include_str!("../../../../data/organic/ethanol-water-vle.toml");
pub const THERMAL_SOURCE: &str = include_str!("../../../../data/organic/thermal.toml");
pub const DENSITY_SOURCE: &str = include_str!("../../../../data/organic/ethanol-density.toml");
pub const SETTINGS_SOURCE: &str = include_str!("../../../../data/organic/organic.toml");

const CELSIUS_ZERO_K: f64 = 273.15;

fn cleared(ids: &[&str]) -> Result<(), StillError> {
    let ledger = Ledger::builtin().map_err(|e| StillError::Data(e.to_string()))?;
    for id in ids {
        if !ledger
            .sources()
            .any(|s| s.id == *id && s.permission == Permission::Cleared)
        {
            return Err(StillError::Data(format!("source {id} is not cleared")));
        }
    }
    Ok(())
}

fn parse<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, StillError> {
    toml::from_str(text).map_err(|e| StillError::Data(e.to_string()))
}

fn cached<T: Clone + Send + Sync + 'static>(
    slot: &'static OnceLock<Result<T, StillError>>,
    load: impl FnOnce() -> Result<T, StillError>,
) -> Result<&'static T, StillError> {
    slot.get_or_init(load).as_ref().map_err(Clone::clone)
}

// ------------------------------------------------------------- coal tar

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarCut {
    pub id: String,
    pub record: String,
    pub upper_temperature_c: f64,
    pub percent: f64,
    pub specific_gravity_min: f64,
    pub specific_gravity_max: f64,
}

impl TarCut {
    pub fn upper_k(&self) -> f64 {
        self.upper_temperature_c + CELSIUS_ZERO_K
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceTar {
    pub id: String,
    pub locator: String,
    pub water_percent: f64,
    pub loss_percent_by_difference: f64,
    pub pitch_percent: f64,
    pub light_oil_start_temperature_c: f64,
    pub cuts: Vec<TarCut>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roscoe {
    pub tar_pounds: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarComponent {
    pub record: String,
    pub roscoe_pounds: f64,
    pub boiling_point_c: f64,
    /// Cut ID -> relative amount (normalized by the model).
    pub cut_shares: BTreeMap<String, f64>,
}

/// A tar measured elsewhere, percent of raw tar (comparison only).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoricalTar {
    pub id: String,
    pub locator: String,
    pub water: f64,
    pub light_oil: f64,
    pub middle_oil: f64,
    pub heavy_oil: f64,
    pub anthracene_oil: f64,
    pub pitch: f64,
    pub loss: f64,
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NormalTarRanges {
    pub locator: String,
    pub light_oil: [f64; 2],
    pub middle_oil: [f64; 2],
    pub heavy_oil: [f64; 2],
    pub anthracene_oil: [f64; 2],
}

/// Final products of a works, percent of tar (comparison only).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoricalProducts {
    pub id: String,
    pub locator: String,
    #[serde(default)]
    pub benzene: Option<[f64; 2]>,
    #[serde(default)]
    pub toluene: Option<[f64; 2]>,
    #[serde(default)]
    pub benzene_and_toluene: Option<[f64; 2]>,
    #[serde(default)]
    pub naphthalene: Option<[f64; 2]>,
    #[serde(default)]
    pub phenol: Option<[f64; 2]>,
    #[serde(default)]
    pub anthracene: Option<[f64; 2]>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnthraceneInCrude {
    pub id: String,
    pub locator: String,
    pub crude_percent_of_tar: f64,
    pub pure_percent_of_crude: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarData {
    schema_version: u32,
    source: String,
    secondary_sources: Vec<String>,
    pub retrieved: String,
    pub reference_tar: ReferenceTar,
    pub roscoe_1886: Roscoe,
    pub components: Vec<TarComponent>,
    pub historical_tars: Vec<HistoricalTar>,
    pub normal_tar_ranges: NormalTarRanges,
    pub historical_products: Vec<HistoricalProducts>,
    pub historical_anthracene_in_crude: Vec<AnthraceneInCrude>,
}

impl TarData {
    /// Dry-tar mass fraction of a share given in percent of raw tar: the
    /// reference tar's water is removed (MET1b-2 keeps water in the liquor).
    pub fn dry_fraction(&self, raw_percent: f64) -> f64 {
        raw_percent / (100.0 - self.reference_tar.water_percent)
    }

    /// Recovered mass of a component per mass of dry tar [simplification].
    pub fn recovered_fraction(&self, component: &TarComponent) -> f64 {
        component.roscoe_pounds / self.roscoe_1886.tar_pounds
    }

    fn check(self) -> Result<Self, StillError> {
        let bad = |m: &str| Err(StillError::Data(format!("coal tar data: {m}")));
        if self.schema_version != 1 {
            return bad("schema");
        }
        let mut ids = vec![self.source.as_str()];
        ids.extend(self.secondary_sources.iter().map(String::as_str));
        cleared(&ids)?;
        let t = &self.reference_tar;
        if t.cuts.len() != 4
            || t.cuts
                .windows(2)
                .any(|w| w[0].upper_temperature_c >= w[1].upper_temperature_c)
        {
            return bad("four cuts in rising temperature");
        }
        let sum = t.water_percent
            + t.loss_percent_by_difference
            + t.pitch_percent
            + t.cuts.iter().map(|c| c.percent).sum::<f64>();
        if (sum - 100.0).abs() > 1e-9 {
            return bad("the reference row must add to 100 %");
        }
        for c in &self.components {
            let shares: f64 = c.cut_shares.values().sum();
            if !(c.roscoe_pounds > 0.0 && shares > 0.0)
                || c.cut_shares
                    .iter()
                    .any(|(id, v)| *v < 0.0 || !t.cuts.iter().any(|x| x.id == *id))
            {
                return bad("component yield or cut shares");
            }
        }
        // Each cut must be able to hold its identified components.
        for cut in &t.cuts {
            let identified: f64 = self
                .components
                .iter()
                .map(|c| {
                    let total: f64 = c.cut_shares.values().sum();
                    self.recovered_fraction(c) * c.cut_shares.get(&cut.id).copied().unwrap_or(0.0)
                        / total
                })
                .sum();
            if identified > self.dry_fraction(cut.percent) {
                return bad("a cut is smaller than its identified components");
            }
        }
        Ok(self)
    }
}

pub fn tar() -> Result<&'static TarData, StillError> {
    static D: OnceLock<Result<TarData, StillError>> = OnceLock::new();
    cached(&D, || parse::<TarData>(TAR_SOURCE)?.check())
}

// ------------------------------------------------------- ethanol-water

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EquilibriumPoint {
    pub day: String,
    pub liquid: f64,
    pub vapour: f64,
    pub used: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpiralBenchmark {
    pub feed_ethanol_mass_fractions: Vec<f64>,
    pub weakest_top_mass_fraction: f64,
    pub strongest_top_mass_fraction: f64,
    pub maximum_bottom_mass_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VleData {
    schema_version: u32,
    source: String,
    pub retrieved: String,
    pub volatile_record: String,
    pub heavy_record: String,
    pub pressure_pa: f64,
    pub azeotrope_ethanol_mass_fraction: f64,
    pub dilute_mass_enrichment_slope: f64,
    pub equilibrium_points: Vec<EquilibriumPoint>,
    /// [alcohol mass percent, boiling point C].
    pub boiling_points_c: Vec<[f64; 2]>,
    pub spiral_benchmark: SpiralBenchmark,
}

impl VleData {
    fn check(self) -> Result<Self, StillError> {
        let bad = |m: &str| Err(StillError::Data(format!("ethanol-water data: {m}")));
        if self.schema_version != 1 {
            return bad("schema");
        }
        cleared(&[self.source.as_str()])?;
        let az = self.azeotrope_ethanol_mass_fraction;
        let mut previous = (0.0, 0.0);
        for p in self.equilibrium_points.iter().filter(|p| p.used) {
            if !(p.liquid > previous.0 && p.vapour > previous.1 && p.liquid < az)
                || p.vapour <= p.liquid
                || p.vapour >= az
            {
                return bad("used equilibrium points must rise and enrich below the azeotrope");
            }
            previous = (p.liquid, p.vapour);
        }
        if self
            .boiling_points_c
            .windows(2)
            .any(|w| w[0][0] >= w[1][0] || (w[1][0] <= az * 100.0 && w[0][1] <= w[1][1]))
            || self.boiling_points_c.first().map(|p| p[0]) != Some(0.0)
            || !self
                .boiling_points_c
                .iter()
                .any(|p| (p[0] - az * 100.0).abs() < 1e-9)
        {
            return bad("boiling points must fall to the azeotrope");
        }
        Ok(self)
    }
}

pub fn vle() -> Result<&'static VleData, StillError> {
    static D: OnceLock<Result<VleData, StillError>> = OnceLock::new();
    cached(&D, || parse::<VleData>(VLE_SOURCE)?.check())
}

// --------------------------------------------------------- heat values

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct EthanolHeat {
    liquid_heat_capacity_cal_per_g_k: f64,
    heat_capacity_locator: String,
    latent_heat_cal_per_g: f64,
    latent_heat_locator: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct WaterHeat {
    heat_of_liquid_25_c_cal_per_g: f64,
    heat_of_liquid_100_c_cal_per_g: f64,
    heat_capacity_locator: String,
    latent_heat_cal_per_g: f64,
    latent_heat_locator: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThermalFile {
    schema_version: u32,
    source: String,
    retrieved: String,
    joule_per_calorie: f64,
    ethanol: EthanolHeat,
    water: WaterHeat,
}

/// Liquid heat capacity (J/kg/K) and heat of vaporization (J/kg).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Liquid {
    pub cp_j_per_kg_k: f64,
    pub latent_j_per_kg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thermal {
    pub ethanol: Liquid,
    pub water: Liquid,
}

pub fn thermal() -> Result<&'static Thermal, StillError> {
    static D: OnceLock<Result<Thermal, StillError>> = OnceLock::new();
    cached(&D, || {
        let f: ThermalFile = parse(THERMAL_SOURCE)?;
        if f.schema_version != 1
            || f.retrieved.is_empty()
            || [
                &f.ethanol.heat_capacity_locator,
                &f.ethanol.latent_heat_locator,
                &f.water.heat_capacity_locator,
                &f.water.latent_heat_locator,
            ]
            .iter()
            .any(|l| l.is_empty())
        {
            return Err(StillError::Data("thermal data".into()));
        }
        cleared(&[f.source.as_str()])?;
        // cal/g -> J/kg and cal/g/K -> J/kg/K share one factor.
        let j = f.joule_per_calorie * 1000.0;
        let water_cp =
            (f.water.heat_of_liquid_100_c_cal_per_g - f.water.heat_of_liquid_25_c_cal_per_g) / 75.0;
        Ok(Thermal {
            ethanol: Liquid {
                cp_j_per_kg_k: f.ethanol.liquid_heat_capacity_cal_per_g_k * j,
                latent_j_per_kg: f.ethanol.latent_heat_cal_per_g * j,
            },
            water: Liquid {
                cp_j_per_kg_k: water_cp * j,
                latent_j_per_kg: f.water.latent_heat_cal_per_g * j,
            },
        })
    })
}

// ----------------------------------------------------- specific gravity

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DensityData {
    schema_version: u32,
    source: String,
    pub retrieved: String,
    /// The temperature of the gravities (sample and water), C.
    pub temperature_c: f64,
    /// Specific gravity at 0, 1, ... 100 % ethanol by weight.
    pub specific_gravity: Vec<f64>,
}

pub fn density() -> Result<&'static DensityData, StillError> {
    static D: OnceLock<Result<DensityData, StillError>> = OnceLock::new();
    cached(&D, || {
        let d: DensityData = parse(DENSITY_SOURCE)?;
        if d.schema_version != 1
            || d.specific_gravity.len() != 101
            || d.specific_gravity.windows(2).any(|w| w[0] <= w[1])
        {
            return Err(StillError::Data("specific gravity table".into()));
        }
        cleared(&[d.source.as_str()])?;
        Ok(d)
    })
}

// ------------------------------------------------- provisional settings

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TarSettingsData {
    pub oil_heat_capacity_j_per_kg_k: f64,
    pub pitch_heat_capacity_j_per_kg_k: f64,
    pub oil_latent_heat_j_per_kg: f64,
    pub feed_temperature_k: f64,
    pub receiver_temperature_k: f64,
    pub holdup_fraction: f64,
    pub solids_on_cooling_fraction: f64,
    pub minimum_charge_kg: f64,
    pub maximum_charge_kg: f64,
    pub minimum_pressure_pa: f64,
    pub maximum_pressure_pa: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BinarySettingsData {
    pub minimum_pressure_pa: f64,
    pub maximum_pressure_pa: f64,
    pub minimum_cut_temperature_k: f64,
    pub maximum_cut_temperature_k: f64,
    pub minimum_charge_kg: f64,
    pub maximum_charge_kg: f64,
    pub simple_retort_stages: f64,
    pub fractionating_column_stages: f64,
    pub maximum_stages: f64,
    pub holdup_fraction: f64,
    pub vent_fraction: f64,
    pub integration_steps: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefluxSettingsData {
    pub minimum_reflux_s: f64,
    pub maximum_reflux_s: f64,
    pub maximum_sample_fraction: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrengthSettingsData {
    pub resolution: f64,
    pub random_half_width: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeSettingsData {
    pub prepare_s: f64,
    pub still_setup_s: f64,
    pub cut_switch_s: f64,
    pub cooling_s: f64,
    pub strength_s: f64,
    pub observe_s: f64,
    pub heater_power_w: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchSettingsData {
    pub tar_coal_sample: String,
    pub tar_coal_charge_kg: f64,
    pub ethanol_kg: f64,
    pub water_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    classification: String,
    pub tar: TarSettingsData,
    pub binary: BinarySettingsData,
    pub reflux: RefluxSettingsData,
    pub strength: StrengthSettingsData,
    pub time: TimeSettingsData,
    pub bench: BenchSettingsData,
}

pub fn settings() -> Result<&'static Settings, StillError> {
    static D: OnceLock<Result<Settings, StillError>> = OnceLock::new();
    cached(&D, || {
        let s: Settings = parse(SETTINGS_SOURCE)?;
        let share = |v: f64| (0.0..0.5).contains(&v);
        if s.schema_version != 1
            || s.classification != "provisional"
            || !share(s.tar.holdup_fraction)
            || !share(s.binary.holdup_fraction + s.binary.vent_fraction)
            || s.binary.integration_steps < 2
            || !(s.binary.simple_retort_stages >= 1.0
                && s.binary.fractionating_column_stages >= 1.0
                && s.binary.fractionating_column_stages <= s.binary.maximum_stages)
            || !s.time.heater_power_w.is_finite()
            || s.time.heater_power_w <= 0.0
        {
            return Err(StillError::Data("organic still settings".into()));
        }
        Ok(s)
    })
}
