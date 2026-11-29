//! ELEC2d: the physics of an on-site power house (POW1a option B, ELEC2a 4
//! and 5.3): a steam engine or a run-of-river water wheel on a shaft driving
//! a direct current generator. The works' accounts (fuel, water, emissions)
//! are the economy's.
//!
//! Steam engines take `steam_kg_per_kwh` at full load. At a part load `L`
//! the engine's whole steam use, as a share of its full-load use, is linear
//! between the points `L x (rate ratio) x eta(1) / eta(L)` of the settings'
//! table (the engine's steam rate and the engine-generator efficiency) and
//! continues with the lowest segment's slope below the first point (the
//! engine's no-load steam) [provisional]. A water wheel gives
//! `rho g Q H eta_turbine eta_generator`.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

pub use crate::metallurgy::Error;

pub const SOURCE: &str = include_str!("../../../data/power/power-house.toml");
/// Standard gravity, m/s2.
const GRAVITY: f64 = 9.80665;
const WATER_KG_PER_M3: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    /// A: single cylinder, exhausting to air.
    SingleExhaust,
    /// B: Corliss single cylinder, exhausting to air.
    Corliss,
    /// C: compound, condensing.
    Compound,
    /// D: run-of-river water wheel.
    WaterWheel,
}

impl Engine {
    pub const ALL: [Self; 4] = [
        Self::SingleExhaust,
        Self::Corliss,
        Self::Compound,
        Self::WaterWheel,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::SingleExhaust => "single_exhaust",
            Self::Corliss => "corliss",
            Self::Compound => "compound",
            Self::WaterWheel => "water_wheel",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.code() == code)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boiler {
    pub efficiency: f64,
    pub steam_enthalpy_j_per_kg: f64,
    pub exhaust_latent_j_per_kg: f64,
    pub exhaust_usable_share: f64,
    pub blowdown_share: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineSettings {
    pub minimum_kw: u64,
    pub maximum_kw: u64,
    pub steam_kg_per_kwh: f64,
    pub cooling_water_m3_per_kwh: f64,
    /// Share of the steam drawn from the river as new feed water.
    pub makeup_share: f64,
    /// Whether the exhaust steam can heat an evaporating pan.
    pub exhaust_heat: bool,
    pub silver_per_kw: u64,
    pub crew: u64,
    /// `[load, steam rate ratio, efficiency]`, ascending in load, ending at 1.
    pub part_load: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Engines {
    pub single_exhaust: EngineSettings,
    pub corliss: EngineSettings,
    pub compound: EngineSettings,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterWheel {
    pub minimum_kw: u64,
    pub maximum_kw: u64,
    pub machine_silver_per_kw: u64,
    pub civil_base_silver_per_kw: u64,
    pub civil_silver_per_kw_times_slope: u64,
    pub civil_maximum_silver_per_kw: u64,
    pub crew: u64,
    pub turbine_efficiency: f64,
    pub generator_efficiency: f64,
    pub reach_cells: u32,
    pub head_share: f64,
    pub intake_share: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub schema_version: u32,
    pub classification: String,
    pub boiler: Boiler,
    pub engine: Engines,
    pub water_wheel: WaterWheel,
}

impl Settings {
    fn validate(&self) -> Result<(), Error> {
        let pos = |x: f64| x.is_finite() && x > 0.0;
        let share = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
        let engine = |e: &EngineSettings| {
            e.minimum_kw > 0
                && e.minimum_kw < e.maximum_kw
                && pos(e.steam_kg_per_kwh)
                && share(e.makeup_share)
                && e.cooling_water_m3_per_kwh >= 0.0
                && e.crew > 0
                && e.part_load.len() >= 2
                && e.part_load.windows(2).all(|w| w[0][0] < w[1][0])
                && e.part_load
                    .iter()
                    .all(|p| pos(p[0]) && pos(p[1]) && pos(p[2]))
                && e.part_load
                    .last()
                    .is_some_and(|p| (p[0] - 1.0).abs() < 1e-12)
        };
        let w = &self.water_wheel;
        if self.schema_version != 1
            || self.classification != "provisional"
            || !(share(self.boiler.efficiency)
                && pos(self.boiler.efficiency)
                && pos(self.boiler.steam_enthalpy_j_per_kg)
                && pos(self.boiler.exhaust_latent_j_per_kg)
                && share(self.boiler.exhaust_usable_share)
                && share(self.boiler.blowdown_share))
            || ![
                &self.engine.single_exhaust,
                &self.engine.corliss,
                &self.engine.compound,
            ]
            .into_iter()
            .all(engine)
            || !(w.minimum_kw > 0
                && w.minimum_kw < w.maximum_kw
                && w.reach_cells > 0
                && share(w.head_share)
                && share(w.intake_share)
                && share(w.turbine_efficiency)
                && share(w.generator_efficiency))
        {
            return Err(Error::Data("invalid power house settings".into()));
        }
        Ok(())
    }

    /// The steam engine's settings (`None` for the water wheel).
    pub fn engine(&self, e: Engine) -> Option<&EngineSettings> {
        match e {
            Engine::SingleExhaust => Some(&self.engine.single_exhaust),
            Engine::Corliss => Some(&self.engine.corliss),
            Engine::Compound => Some(&self.engine.compound),
            Engine::WaterWheel => None,
        }
    }

    /// The allowed ratings, kW of direct current.
    pub fn rating_range(&self, e: Engine) -> (u64, u64) {
        match self.engine(e) {
            Some(s) => (s.minimum_kw, s.maximum_kw),
            None => (self.water_wheel.minimum_kw, self.water_wheel.maximum_kw),
        }
    }

    pub fn crew(&self, e: Engine) -> u64 {
        self.engine(e).map_or(self.water_wheel.crew, |s| s.crew)
    }
}

pub fn settings() -> Result<&'static Settings, Error> {
    static S: OnceLock<Result<Settings, Error>> = OnceLock::new();
    S.get_or_init(|| {
        let s: Settings = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        s.validate()?;
        Ok(s)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The engine's whole steam use at load `load` (0 < load <= 1) as a share of
/// its use at full load.
pub fn steam_share(engine: &EngineSettings, load: f64) -> f64 {
    if load <= 0.0 {
        return 0.0;
    }
    let full_efficiency = engine.part_load.last().map_or(1.0, |p| p[2]);
    let points: Vec<(f64, f64)> = engine
        .part_load
        .iter()
        .map(|p| (p[0], p[0] * p[1] * full_efficiency / p[2]))
        .collect();
    let load = load.min(1.0);
    let i = points
        .windows(2)
        .position(|w| load <= w[1].0)
        .unwrap_or(points.len() - 2);
    let (a, b) = (points[i], points[i + 1]);
    a.1 + (load - a.0) * (b.1 - a.1) / (b.0 - a.0)
}

/// Steam for `kwh` of direct current made over `hours` by an engine rated
/// `rated_kw`, kg. The load is the mean power over those hours.
pub fn steam_kg(
    engine: &EngineSettings,
    rated_kw: f64,
    kwh: f64,
    hours: f64,
) -> Result<f64, Error> {
    if !(rated_kw > 0.0 && kwh >= 0.0 && (0.0..=24.0).contains(&hours)) {
        return Err(Error::Input("power house load"));
    }
    if kwh == 0.0 {
        return Ok(0.0);
    }
    let load = kwh / (rated_kw * hours);
    if load > 1.0 + 1e-9 || load.is_nan() {
        return Err(Error::Range("the engine cannot give more than its rating"));
    }
    Ok(steam_share(engine, load) * engine.steam_kg_per_kwh * rated_kw * hours)
}

/// Heat of combustion the boiler needs for `steam_kg`, J.
pub fn boiler_heat_j(steam_kg: f64) -> Result<f64, Error> {
    let b = &settings()?.boiler;
    Ok(steam_kg * b.steam_enthalpy_j_per_kg / b.efficiency)
}

/// Direct current power of a water wheel taking `flow_m3_s` through `head_m`,
/// kW.
pub fn water_power_kw(flow_m3_s: f64, head_m: f64) -> Result<f64, Error> {
    let w = &settings()?.water_wheel;
    if !(flow_m3_s >= 0.0 && head_m >= 0.0) {
        return Err(Error::Input("flow and head must be nonnegative"));
    }
    Ok(WATER_KG_PER_M3
        * GRAVITY
        * flow_m3_s
        * head_m
        * w.turbine_efficiency
        * w.generator_efficiency
        / 1000.0)
}

/// Flow a water wheel needs for `kw` at `head_m`, m3/s.
pub fn water_flow_m3_s(kw: f64, head_m: f64) -> Result<f64, Error> {
    let per_m3 = water_power_kw(1.0, head_m)?;
    if per_m3 <= 0.0 || per_m3.is_nan() {
        return Err(Error::Range("no head for a water wheel"));
    }
    Ok(kw / per_m3)
}

/// Weir and canal, silver per rated kW, from the reach's slope (fall over
/// distance).
pub fn water_civil_silver_per_kw(slope: f64) -> Result<u64, Error> {
    let w = &settings()?.water_wheel;
    if !(slope.is_finite() && slope > 0.0) {
        return Err(Error::Range("no head for a water wheel"));
    }
    let silver =
        w.civil_base_silver_per_kw as f64 + w.civil_silver_per_kw_times_slope as f64 / slope;
    Ok((silver.round() as u64).min(w.civil_maximum_silver_per_kw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_load_follows_the_tables_and_idles() {
        let s = settings().unwrap();
        let a = &s.engine.single_exhaust;
        assert!((steam_share(a, 1.0) - 1.0).abs() < 1e-12);
        // At half load: engine and generator 69 % against 83 %, steam rate
        // 1.055 times.
        assert!((steam_share(a, 0.5) - 0.5 * 1.055 * 0.83 / 0.69).abs() < 1e-12);
        assert!((steam_share(a, 0.25) - 0.25 * 1.493 * 0.83 / 0.53).abs() < 1e-12);
        let idle = steam_share(a, 1e-9);
        assert!(idle > 0.5 && idle < steam_share(a, 0.25));
        // Full load coal per kWh: ELEC2a 5.3 about 4.6 kg of 25.8 MJ coal.
        let coal = boiler_heat_j(a.steam_kg_per_kwh).unwrap() / 25.8e6;
        assert!((coal - 4.55).abs() < 0.05, "{coal}");
        assert!(steam_kg(a, 15.0, 15.0 * 24.0 * 1.01, 24.0).is_err());
    }

    #[test]
    fn water_wheel_power_and_civil_works() {
        // 10 m of head, 0.22 m3/s, 0.702 overall: about 15 kW (ELEC2a 7).
        let kw = water_power_kw(0.22, 10.0).unwrap();
        assert!((kw - 15.15).abs() < 0.1, "{kw}");
        assert!((water_flow_m3_s(kw, 10.0).unwrap() - 0.22).abs() < 1e-12);
        assert_eq!(water_civil_silver_per_kw(0.02).unwrap(), 11_500);
        assert_eq!(water_civil_silver_per_kw(0.001).unwrap(), 34_000);
        assert!(water_civil_silver_per_kw(0.0).is_err());
    }
}
