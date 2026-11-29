//! Model constants of `data/hp/hp1b.toml` and the steam engine of
//! `data/process/fuel.toml` (the same engine form as the engine house).

use std::sync::OnceLock;

use serde::Deserialize;

use super::{HpError, data_error};

pub const HP1B_SOURCE: &str = include_str!("../../../../data/hp/hp1b.toml");
const FUEL_SOURCE: &str = include_str!("../../../../data/process/fuel.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub schema_version: u32,
    pub kinetics: Kinetics,
    pub poison: Poison,
    pub catalyst: Catalyst,
    pub equilibrium: Equilibrium,
    pub eos: Eos,
    pub compression: Compression,
    pub water: Water,
    pub purification: Purification,
    pub desiccant: Desiccant,
    pub separation: Separation,
    #[serde(rename = "loop")]
    pub recycle: Recycle,
    pub bench: Bench,
    pub timing: Timing,
    pub instruments: Instruments,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinetics {
    pub alpha: f64,
    pub pre_exponential_mol_per_m3_s: f64,
    pub activation_energy_j_per_mol: f64,
    pub minimum_temperature_k: f64,
    pub maximum_temperature_k: f64,
    pub minimum_pressure_pa: f64,
    pub maximum_pressure_pa: f64,
    pub minimum_space_velocity_per_h: f64,
    pub maximum_space_velocity_per_h: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Poison {
    pub k0: f64,
    pub adsorption_enthalpy_j_per_mol: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalyst {
    pub bulk_density_kg_per_m3: f64,
    pub unpromoted_activity: f64,
    pub fused_iron_fraction: f64,
    pub fused_potash_fraction: f64,
    pub fused_alumina_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equilibrium {
    pub minimum_temperature_k: f64,
    pub maximum_temperature_k: f64,
    pub maximum_pressure_pa: f64,
    pub maximum_carbon_dioxide_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eos {
    pub maximum_ideal_species_fraction: f64,
    pub ideal_below_pa: f64,
    pub maximum_pressure_pa: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compression {
    pub isentropic_efficiency: f64,
    pub mechanical_efficiency: f64,
    pub motor_efficiency: f64,
    pub maximum_discharge_k: f64,
    pub maximum_stages: u32,
    pub maximum_outlet_pa: f64,
    pub minimum_cooling_k: f64,
    pub maximum_cooling_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    pub liquid_heat_capacity_j_per_mol_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Purification {
    pub wash_maximum_water_rise_k: f64,
    pub deoxidizer_minimum_k: f64,
    pub deoxidizer_maximum_k: f64,
    pub deoxidizer_maximum_o2_fraction: f64,
    pub explosive_fraction: f64,
    pub burner_minimum_h2_per_o2: f64,
    pub plant_hydrogen_recovery: f64,
    pub collection_air_leak_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Desiccant {
    pub quicklime_residual_pa: f64,
    pub caustic_soda_residual_pa: f64,
    pub caustic_soda_water_per_hydroxide: f64,
    pub minimum_temperature_k: f64,
    pub maximum_temperature_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Separation {
    pub refrigeration_carnot_fraction: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recycle {
    pub maximum_iterations: u32,
    pub tolerance: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub maximum_rig_pressure_pa: f64,
    pub maximum_catalyst_kg: f64,
    pub maximum_gas_mol: f64,
    pub electrolytic_hydrogen_mol: f64,
    pub air_mol: f64,
    pub water_kg: f64,
    pub quicklime_kg: f64,
    pub caustic_soda_kg: f64,
    pub fused_catalyst_kg: f64,
    pub unpromoted_catalyst_kg: f64,
    pub collection_k: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub wash_s: f64,
    pub deoxidize_s: f64,
    pub burn_s: f64,
    pub mix_s: f64,
    pub dry_s: f64,
    pub compress_setup_s: f64,
    pub compress_s_per_mol: f64,
    pub synthesis_setup_s: f64,
    pub titrate_ammonia_s: f64,
    pub weigh_liquid_s: f64,
    pub moisture_s: f64,
    pub gas_analysis_s: f64,
    pub observe_s: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instruments {
    pub analytical_balance_resolution_kg: f64,
    pub analytical_balance_half_width_kg: f64,
    pub gas_meter_resolution_m3: f64,
    pub gas_meter_half_width_m3: f64,
    pub burette_resolution_m3: f64,
    pub burette_half_width_m3: f64,
    pub electricity_meter_resolution_kwh: f64,
    pub electricity_meter_half_width_kwh: f64,
    pub steam_meter_resolution_kg: f64,
    pub steam_meter_half_width_kg: f64,
}

impl Params {
    fn validate(&self) -> Result<(), HpError> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let share = |x: f64| positive(x) && x <= 1.0;
        let ordered = |a: f64, b: f64| positive(a) && b.is_finite() && a < b;
        let k = &self.kinetics;
        let c = &self.compression;
        let cat = &self.catalyst;
        let ok = self.schema_version == 1
            && share(k.alpha)
            && positive(k.pre_exponential_mol_per_m3_s)
            && positive(k.activation_energy_j_per_mol)
            && ordered(k.minimum_temperature_k, k.maximum_temperature_k)
            && ordered(k.minimum_pressure_pa, k.maximum_pressure_pa)
            && ordered(
                k.minimum_space_velocity_per_h,
                k.maximum_space_velocity_per_h,
            )
            && positive(self.poison.k0)
            && self.poison.adsorption_enthalpy_j_per_mol.is_finite()
            && positive(cat.bulk_density_kg_per_m3)
            && share(cat.unpromoted_activity)
            && (cat.fused_iron_fraction + cat.fused_potash_fraction + cat.fused_alumina_fraction
                - 1.0)
                .abs()
                < 1e-12
            && share(c.isentropic_efficiency)
            && share(c.mechanical_efficiency)
            && share(c.motor_efficiency)
            && positive(c.maximum_discharge_k)
            && c.maximum_stages >= 1
            && ordered(c.minimum_cooling_k, c.maximum_cooling_k)
            && positive(self.water.liquid_heat_capacity_j_per_mol_k)
            && share(self.purification.plant_hydrogen_recovery)
            && self.purification.burner_minimum_h2_per_o2 >= 2.0
            && positive(self.desiccant.quicklime_residual_pa)
            && positive(self.desiccant.caustic_soda_residual_pa)
            && share(self.separation.refrigeration_carnot_fraction)
            && positive(self.recycle.tolerance)
            && self.recycle.maximum_iterations > 0;
        if ok {
            Ok(())
        } else {
            Err(HpError::Data("data/hp/hp1b.toml".into()))
        }
    }
}

pub fn params() -> Result<&'static Params, HpError> {
    static PARAMS: OnceLock<Result<Params, String>> = OnceLock::new();
    PARAMS
        .get_or_init(|| {
            let p: Params = toml::from_str(HP1B_SOURCE).map_err(|e| e.to_string())?;
            p.validate().map_err(|e| e.to_string())?;
            Ok(p)
        })
        .as_ref()
        .map_err(data_error)
}

/// The engine house's steam engine (`data/process/fuel.toml`).
#[derive(Debug, Clone, Copy)]
pub struct SteamEngine {
    /// Boiler steam per joule of steam-side indicated work, kg/J.
    pub steam_kg_per_indicated_j: f64,
    /// Indicated gas work / indicated steam work of a blowing engine.
    pub gas_per_steam_work: f64,
}

pub fn steam_engine() -> Result<SteamEngine, HpError> {
    #[derive(Deserialize)]
    struct Fuel {
        ammonia: Ammonia,
        engine: Engine,
    }
    #[derive(Deserialize)]
    struct Ammonia {
        blowing_engine_efficiency: f64,
    }
    #[derive(Deserialize)]
    struct Engine {
        steam_lb_per_indicated_horsepower_hour: f64,
    }
    /// kg per lb and J per horsepower hour.
    const POUND_KG: f64 = 0.453_592_37;
    const HORSEPOWER_HOUR_J: f64 = 2_684_519.537_696_173;
    static ENGINE: OnceLock<Result<SteamEngine, String>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            let f: Fuel = toml::from_str(FUEL_SOURCE).map_err(|e| e.to_string())?;
            let rate = f.engine.steam_lb_per_indicated_horsepower_hour;
            let eta = f.ammonia.blowing_engine_efficiency;
            if !(rate > 0.0 && eta > 0.0 && eta <= 1.0) {
                return Err("steam engine of data/process/fuel.toml".to_owned());
            }
            Ok(SteamEngine {
                steam_kg_per_indicated_j: rate * POUND_KG / HORSEPOWER_HOUR_J,
                gas_per_steam_work: eta,
            })
        })
        .as_ref()
        .copied()
        .map_err(data_error)
}
