//! CER1d: the fuel of the industrial kilns from a heat balance
//! (docs/process/CER1d.md; docs/design/cer1-ceramics.md CER1d decision 1;
//! the coordinator's answer Q1 case A). Settings: data/ceramics/kilns.toml.
//!
//! A day of a kiln closes
//!   fuel x (heat of combustion − flue gas heat at its exit)
//!     = process heat + wall loss x 1 day.
//! - **Fuel**: the lot's elements, the blast furnace's convention (MET1d-2):
//!   the organic oxygen counted as CO, the rest of the carbon as graphite,
//!   the hydrogen as H2, moisture as liquid water; burned to CO2 and steam
//!   with stoichiometric dry air at 298.15 K (USGS B2131 enthalpies). The
//!   heat of sulfur and the SO2 sensible heat are not counted
//!   [simplification]; the ash takes no heat.
//! - **Flue gas**: CO2, steam and N2 from 298.15 K to its exit: the furnace
//!   temperature for the direct-fired crucible furnace, the regenerators'
//!   exit for the regenerative furnace (its preheated air is internal), the
//!   kiln top for the lime kiln [provisional settings].
//! - **Process heat**: the glass core's (or the lime core's) reactions at
//!   298.15 K and its off-gas taken to the flue gas exit. Heating the batch,
//!   the melt or the lime is not evaluated (the cores' own limits).
//! - **Wall loss** [provisional: calibrated on one historical point]: the
//!   reference kiln's historical fuel by this same balance leaves W_ref; a
//!   kiln of another throughput loses W_ref (size / size_ref)^(2/3)
//!   (geometric similarity) x (T − 298.15) / (T_ref − 298.15).
use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{
    element::ElementTable,
    glass::{
        self,
        model::{MeltResult, MeltSettings},
    },
    lime::{
        self,
        calcine::{CalcineResult, CalcineSettings, Ventilation},
    },
    metallurgy::{
        Error,
        carbonization::{self, AIR_OXYGEN_FRACTION},
        lot::{Component, Lot, species_molar_mass, species_molar_mass_formula},
        thermo::{Species, Thermochemistry},
    },
};

pub const SOURCE: &str = include_str!("../../../data/ceramics/kilns.toml");
pub const REFERENCE_K: f64 = 298.15;
pub const SECONDS_PER_DAY: f64 = 86_400.0;
const CELSIUS_K: f64 = 273.15;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub schema_version: u32,
    pub classification: String,
    pub glass: GlassSettings,
    pub lime: LimeSettings,
    /// GEO1d-5: the porcelain kiln.
    pub porcelain: PorcelainSettings,
}

/// GEO1d-5: the porcelain kiln's firing range and heat settings (all
/// [provisional], see data/ceramics/kilns.toml).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PorcelainSettings {
    /// The temperatures (C) and holds (hours) the player may set.
    pub min_c: f64,
    pub max_c: f64,
    pub default_c: f64,
    pub min_hold_hours: f64,
    pub max_hold_hours: f64,
    pub default_hold_hours: f64,
    /// The flue gas leaves at this temperature (C).
    pub exit_gas_c: f64,
    pub wall_exponent: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassSettings {
    pub crucible_c: f64,
    pub regenerative_c: f64,
    pub hold_hours: f64,
    pub regenerator_exit_c: f64,
    pub wall_exponent: f64,
    pub calibration: GlassCalibration,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassCalibration {
    pub source: String,
    pub melt_long_tons_per_week: [f64; 2],
    pub coal_long_tons_per_week: f64,
    pub long_ton_kg: f64,
    pub reference_coal: String,
    pub reference_glass: ReferenceGlass,
}

/// Oxide mass fractions of the calibration glass.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceGlass {
    pub sio2: f64,
    pub na2o: f64,
    pub cao: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimeSettings {
    pub kiln_c: f64,
    pub hold_hours: f64,
    pub exit_gas_c: f64,
    pub wall_exponent: f64,
    pub calibration: LimeCalibration,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimeCalibration {
    pub source: String,
    pub lime_lb_per_lb_coal: f64,
    pub short_tons_per_day: f64,
    pub short_ton_kg: f64,
    pub reference_coal: String,
}

impl Settings {
    pub fn from_toml(text: &str) -> Result<Self, Error> {
        let s: Self = toml::from_str(text).map_err(|e| Error::Data(e.to_string()))?;
        s.validate()?;
        Ok(s)
    }

    fn validate(&self) -> Result<(), Error> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let hot = |c: f64| c.is_finite() && c + CELSIUS_K > REFERENCE_K && c + CELSIUS_K <= 1800.0;
        let g = &self.glass;
        let l = &self.lime;
        let gc = &g.calibration;
        let lc = &l.calibration;
        let r = gc.reference_glass;
        let ok = self.schema_version == 1
            && self.classification == "provisional"
            && hot(g.crucible_c)
            && hot(g.regenerative_c)
            && hot(g.regenerator_exit_c)
            && g.regenerator_exit_c < g.regenerative_c
            && positive(g.hold_hours)
            && positive(g.wall_exponent)
            && g.wall_exponent <= 1.0
            && !gc.source.trim().is_empty()
            && positive(gc.melt_long_tons_per_week[0])
            && gc.melt_long_tons_per_week[0] <= gc.melt_long_tons_per_week[1]
            && positive(gc.coal_long_tons_per_week)
            && positive(gc.long_ton_kg)
            && [r.sio2, r.na2o, r.cao].iter().all(|x| positive(*x))
            && (r.sio2 + r.na2o + r.cao - 1.0).abs() < 1e-9
            && hot(l.kiln_c)
            && hot(l.exit_gas_c)
            && l.exit_gas_c < l.kiln_c
            && positive(l.hold_hours)
            && positive(l.wall_exponent)
            && l.wall_exponent <= 1.0
            && !lc.source.trim().is_empty()
            && positive(lc.lime_lb_per_lb_coal)
            && positive(lc.short_tons_per_day)
            && positive(lc.short_ton_kg)
            && hot(self.porcelain.min_c)
            && hot(self.porcelain.max_c)
            && self.porcelain.min_c < self.porcelain.max_c
            && (self.porcelain.min_c..=self.porcelain.max_c).contains(&self.porcelain.default_c)
            && positive(self.porcelain.min_hold_hours)
            && self.porcelain.min_hold_hours < self.porcelain.max_hold_hours
            && (self.porcelain.min_hold_hours..=self.porcelain.max_hold_hours)
                .contains(&self.porcelain.default_hold_hours)
            && hot(self.porcelain.exit_gas_c)
            && self.porcelain.exit_gas_c < self.porcelain.min_c
            && positive(self.porcelain.wall_exponent)
            && self.porcelain.wall_exponent <= 1.0;
        if !ok {
            return Err(Error::Data("invalid kiln settings".into()));
        }
        Ok(())
    }
}

/// The bundled settings (data/ceramics/kilns.toml).
pub fn settings() -> Result<&'static Settings, Error> {
    static S: OnceLock<Result<Settings, Error>> = OnceLock::new();
    S.get_or_init(|| Settings::from_toml(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}

fn thermo() -> Result<&'static Thermochemistry, Error> {
    static T: OnceLock<Result<Thermochemistry, Error>> = OnceLock::new();
    T.get_or_init(Thermochemistry::builtin)
        .as_ref()
        .map_err(Clone::clone)
}

fn elements() -> Result<&'static ElementTable, Error> {
    static E: OnceLock<Result<ElementTable, Error>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| Error::Data(e.to_string())))
        .as_ref()
        .map_err(Clone::clone)
}

fn h(species: Species, kelvin: f64) -> Result<f64, Error> {
    Ok(thermo()?.at(species, kelvin)?.enthalpy_j_per_mol)
}

fn sensible(species: Species, kelvin: f64) -> Result<f64, Error> {
    Ok(h(species, kelvin)? - h(species, REFERENCE_K)?)
}

/// A fuel per kg (see the module notes).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fuel {
    /// Heat of combustion at 298.15 K, water as vapour, J/kg.
    pub combustion_j_per_kg: f64,
    /// Flue gas per kg of fuel with stoichiometric dry air, mol.
    pub co2_mol_per_kg: f64,
    pub steam_mol_per_kg: f64,
    pub n2_mol_per_kg: f64,
    /// The air's oxygen, mol per kg.
    pub air_o2_mol_per_kg: f64,
    /// Ash (no heat), kg per kg.
    pub ash_kg_per_kg: f64,
}

impl Fuel {
    /// Heat taken from 298.15 K to `kelvin` by the flue gas of 1 kg, J.
    pub fn flue_sensible_j_per_kg(&self, kelvin: f64) -> Result<f64, Error> {
        Ok(
            self.co2_mol_per_kg * sensible(Species::CarbonDioxide, kelvin)?
                + self.steam_mol_per_kg * sensible(Species::Steam, kelvin)?
                + self.n2_mol_per_kg * sensible(Species::Nitrogen, kelvin)?,
        )
    }

    /// Heat 1 kg leaves in the kiln when its flue gas exits at `exit_k`, J.
    pub fn net_j_per_kg(&self, exit_k: f64) -> Result<f64, Error> {
        Ok(self.combustion_j_per_kg - self.flue_sensible_j_per_kg(exit_k)?)
    }
}

/// The heat of combustion and flue gas of a fuel lot (coal, charcoal, coke,
/// wood), per kg of the lot. Refused for components outside the model
/// (metals, carbonates, ...) and for organic matter with more oxygen than
/// carbon.
pub fn fuel(lot: &Lot, elements: &ElementTable) -> Result<Fuel, Error> {
    lot.validate(elements)?;
    let mass = lot.mass_kg(elements)?;
    if !(mass.is_finite() && mass > 0.0) {
        return Err(Error::Input("fuel lot must have mass"));
    }
    let (mut c_fixed, mut co, mut h2, mut n2, mut s, mut water, mut ash) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for c in &lot.components {
        match c {
            Component::Phase {
                species: Species::Carbon,
                mol,
            } => c_fixed += mol,
            Component::Matrix {
                mass_kg,
                mass_fractions,
                ..
            } => {
                let mut mol: BTreeMap<&str, f64> = BTreeMap::new();
                for (e, x) in mass_fractions {
                    if !matches!(e.as_str(), "C" | "H" | "O" | "N" | "S") {
                        return Err(Error::Range("fuel element outside the kiln model"));
                    }
                    mol.insert(
                        e.as_str(),
                        x * mass_kg / species_molar_mass_formula(e, elements)?,
                    );
                }
                let get = |e: &str| mol.get(e).copied().unwrap_or(0.0);
                if get("O") > get("C") {
                    return Err(Error::Range("fuel with more oxygen than carbon"));
                }
                c_fixed += get("C") - get("O");
                co += get("O");
                h2 += get("H") / 2.0;
                n2 += get("N") / 2.0;
                s += get("S");
            }
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if formula == "H2O" && phase == "l" => water += mol,
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if phase == "s" => ash += mol * species_molar_mass_formula(formula, elements)?,
            Component::Unresolved { mass_kg, .. } => ash += mass_kg,
            _ => return Err(Error::Range("fuel component outside the kiln model")),
        }
    }
    let r = REFERENCE_K;
    let water_l = lime::enthalpy_298()?.water;
    let combustion = c_fixed * (h(Species::Carbon, r)? - h(Species::CarbonDioxide, r)?)
        + co * (h(Species::CarbonMonoxide, r)? - h(Species::CarbonDioxide, r)?)
        + h2 * (h(Species::Hydrogen, r)? - h(Species::Steam, r)?)
        + water * (water_l - h(Species::Steam, r)?);
    let air_o2 = c_fixed + co / 2.0 + h2 / 2.0 + s;
    let air_n2 = air_o2 * (1.0 - AIR_OXYGEN_FRACTION) / AIR_OXYGEN_FRACTION;
    let per = 1.0 / mass;
    let fuel = Fuel {
        combustion_j_per_kg: combustion * per,
        co2_mol_per_kg: (c_fixed + co) * per,
        steam_mol_per_kg: (h2 + water) * per,
        n2_mol_per_kg: (n2 + air_n2) * per,
        air_o2_mol_per_kg: air_o2 * per,
        ash_kg_per_kg: ash * per,
    };
    if !(fuel.combustion_j_per_kg.is_finite() && fuel.combustion_j_per_kg > 0.0) {
        return Err(Error::Range("fuel without heat"));
    }
    Ok(fuel)
}

/// The glass furnace of a glassworks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlassFurnace {
    /// 「るつぼ窯」: direct-fired pots.
    Crucible,
    /// 「蓄熱式」: a Siemens regenerative tank furnace.
    Regenerative,
}

impl GlassFurnace {
    pub fn code(self) -> &'static str {
        match self {
            Self::Crucible => "crucible",
            Self::Regenerative => "regenerative",
        }
    }
    /// The melt's temperature, K.
    pub fn temperature_k(self) -> Result<f64, Error> {
        let g = &settings()?.glass;
        Ok(CELSIUS_K
            + match self {
                Self::Crucible => g.crucible_c,
                Self::Regenerative => g.regenerative_c,
            })
    }
    /// Where the flue gas leaves, K.
    pub fn exit_k(self) -> Result<f64, Error> {
        let g = &settings()?.glass;
        Ok(match self {
            Self::Crucible => self.temperature_k()?,
            Self::Regenerative => CELSIUS_K + g.regenerator_exit_c,
        })
    }
    pub fn melt_settings(self) -> Result<MeltSettings, Error> {
        Ok(MeltSettings {
            temperature_k: self.temperature_k()?,
            hold_s: settings()?.glass.hold_hours * 3600.0,
        })
    }
}

/// The lime kiln's burning zone and gas exit, K.
pub fn lime_kiln_k() -> Result<(f64, f64), Error> {
    let l = &settings()?.lime;
    Ok((CELSIUS_K + l.kiln_c, CELSIUS_K + l.exit_gas_c))
}

/// The calibration of one kind of kiln's wall loss.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Calibration {
    /// The reference kiln's throughput (glass: batch, lime: limestone), t/day.
    pub size_t_per_day: f64,
    /// Its product (glass, quicklime), t/day.
    pub product_t_per_day: f64,
    pub fuel_kg_per_day: f64,
    pub process_j_per_day: f64,
    pub net_j_per_kg: f64,
    pub wall_w: f64,
    /// The temperature of the wall loss's reference, K.
    pub temperature_k: f64,
}

fn reference_coal(sample: &str, elements: &ElementTable) -> Result<Lot, Error> {
    let entry = carbonization::pilot()?
        .entries
        .iter()
        .find(|e| e.sample == sample)
        .ok_or_else(|| Error::Data(format!("no pilot coal {sample}")))?;
    Lot::coal(&entry.analysis(), 1.0, elements)
}

/// The batch of pure quartz, soda ash and calcite that melts to `glass_kg`
/// of the reference glass (no cullet).
pub fn reference_batch(
    glass_kg: f64,
    g: ReferenceGlass,
    elements: &ElementTable,
) -> Result<Lot, Error> {
    let m = |f: &str| species_molar_mass_formula(f, elements);
    let sand = glass::lots::river_sand(glass_kg * g.sio2, [1.0, 0.0, 0.0], "reference", elements)?;
    let soda = glass::lots::soda_ash(
        glass_kg * g.na2o * m("Na2CO3")? / m("Na2O")?,
        "reference",
        elements,
    )?;
    let lime = glass::lots::limestone(
        glass_kg * g.cao * species_molar_mass(Species::Calcite, elements)?
            / species_molar_mass(Species::Lime, elements)?,
        1.0,
        "reference",
        elements,
    )?;
    let batch = glass::lots::add_to_batch(None, sand)?;
    let batch = glass::lots::add_to_batch(Some(batch), soda)?;
    glass::lots::add_to_batch(Some(batch), lime)
}

fn off_gas_sensible(off_gas: &BTreeMap<String, f64>, exit_k: f64) -> Result<f64, Error> {
    let mut j = 0.0;
    for (formula, mol) in off_gas {
        let s = match formula.as_str() {
            "CO2" => Species::CarbonDioxide,
            "H2O" => Species::Steam,
            _ => return Err(Error::Range("off-gas outside the kiln model")),
        };
        j += mol * sensible(s, exit_k)?;
    }
    Ok(j)
}

/// The glass furnace's calibration (Marson's old English furnace).
pub fn glass_calibration() -> Result<&'static Calibration, Error> {
    static C: OnceLock<Result<Calibration, Error>> = OnceLock::new();
    C.get_or_init(|| {
        let e = elements()?;
        let c = &settings()?.glass.calibration;
        let glass_kg =
            0.5 * (c.melt_long_tons_per_week[0] + c.melt_long_tons_per_week[1]) * c.long_ton_kg
                / 7.0;
        let fuel_kg = c.coal_long_tons_per_week * c.long_ton_kg / 7.0;
        let batch = reference_batch(glass_kg, c.reference_glass, e)?;
        let furnace = GlassFurnace::Crucible;
        let melt = glass::model::melt(&batch, furnace.melt_settings()?, e)?;
        let exit = furnace.exit_k()?;
        let process = melt.heat.decomposition_298_j + off_gas_sensible(&melt.off_gas_mol, exit)?;
        let coal = fuel(&reference_coal(&c.reference_coal, e)?, e)?;
        let net = coal.net_j_per_kg(exit)?;
        let wall_w = (fuel_kg * net - process) / SECONDS_PER_DAY;
        if !(wall_w.is_finite() && wall_w > 0.0) {
            return Err(Error::Data("glass furnace calibration".into()));
        }
        Ok(Calibration {
            size_t_per_day: batch.mass_kg(e)? / 1000.0,
            product_t_per_day: melt.product.mass_kg(e)? / 1000.0,
            fuel_kg_per_day: fuel_kg,
            process_j_per_day: process,
            net_j_per_kg: net,
            wall_w,
            temperature_k: furnace.temperature_k()?,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The lime kiln's calibration (NBS's natural-draft kiln).
pub fn lime_calibration() -> Result<&'static Calibration, Error> {
    static C: OnceLock<Result<Calibration, Error>> = OnceLock::new();
    C.get_or_init(|| {
        let e = elements()?;
        let c = &settings()?.lime.calibration;
        let lime_kg = c.short_tons_per_day * c.short_ton_kg;
        let fuel_kg = lime_kg / c.lime_lb_per_lb_coal;
        let stone_kg = lime_kg * species_molar_mass(Species::Calcite, e)?
            / species_molar_mass(Species::Lime, e)?;
        let charge = lime::lots::limestone(stone_kg, 1.0, "reference", e)?;
        let (result, _) = calcine(&charge)?;
        let (_, exit) = lime_kiln_k()?;
        let process = lime_process_j(&result, exit)?;
        let coal = fuel(&reference_coal(&c.reference_coal, e)?, e)?;
        let net = coal.net_j_per_kg(exit)?;
        let wall_w = (fuel_kg * net - process) / SECONDS_PER_DAY;
        if !(wall_w.is_finite() && wall_w > 0.0) {
            return Err(Error::Data("lime kiln calibration".into()));
        }
        Ok(Calibration {
            size_t_per_day: stone_kg / 1000.0,
            product_t_per_day: result.product.mass_kg(e)? / 1000.0,
            fuel_kg_per_day: fuel_kg,
            process_j_per_day: process,
            net_j_per_kg: net,
            wall_w,
            temperature_k: lime_kiln_k()?.0,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn wall_w(c: &Calibration, exponent: f64, size_t_per_day: f64, kelvin: f64) -> Result<f64, Error> {
    if !(size_t_per_day.is_finite() && size_t_per_day > 0.0) {
        return Err(Error::Input("kiln size must be positive"));
    }
    Ok(
        c.wall_w * (size_t_per_day / c.size_t_per_day).powf(exponent) * (kelvin - REFERENCE_K)
            / (c.temperature_k - REFERENCE_K),
    )
}

/// The wall loss of a glass furnace melting `batch_t_per_day` of batch, W.
pub fn glass_wall_w(furnace: GlassFurnace, batch_t_per_day: f64) -> Result<f64, Error> {
    wall_w(
        glass_calibration()?,
        settings()?.glass.wall_exponent,
        batch_t_per_day,
        furnace.temperature_k()?,
    )
}

/// The wall loss of a lime kiln burning `limestone_t_per_day`, W.
pub fn lime_wall_w(limestone_t_per_day: f64) -> Result<f64, Error> {
    wall_w(
        lime_calibration()?,
        settings()?.lime.wall_exponent,
        limestone_t_per_day,
        lime_kiln_k()?.0,
    )
}

/// One day's heat of a kiln.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KilnHeat {
    /// Process heat of the day's charge (to the flue gas exit), J.
    pub process_j: f64,
    /// The wall loss of the day (the kiln's size), J.
    pub wall_j: f64,
    /// Heat 1 kg of the fuel leaves in the kiln, J/kg.
    pub net_j_per_kg: f64,
    /// The flue gas exit, K.
    pub exit_k: f64,
    /// Fuel the day needs, kg.
    pub fuel_kg: f64,
}

impl KilnHeat {
    fn of(process_j: f64, wall_j: f64, net_j_per_kg: f64, exit_k: f64) -> Result<Self, Error> {
        if !(net_j_per_kg.is_finite() && net_j_per_kg > 0.0) {
            return Err(Error::Range("the fuel's flue gas takes all its heat"));
        }
        let fuel_kg = (process_j + wall_j) / net_j_per_kg;
        if !(fuel_kg.is_finite() && fuel_kg >= 0.0) {
            return Err(Error::Balance("kiln fuel".into()));
        }
        Ok(Self {
            process_j,
            wall_j,
            net_j_per_kg,
            exit_k,
            fuel_kg,
        })
    }

    /// The share of the day's charge that `fuel_kg` keeps hot: the wall loss
    /// is paid first (0 when the fuel does not cover it).
    pub fn charge_share(&self, fuel_kg: f64) -> f64 {
        if fuel_kg >= self.fuel_kg {
            return 1.0;
        }
        if self.process_j <= 0.0 {
            return 0.0;
        }
        ((fuel_kg * self.net_j_per_kg - self.wall_j) / self.process_j).clamp(0.0, 1.0)
    }
}

/// A day of a glass furnace (rated at `rated_batch_t_per_day`) on `batch`:
/// the glass core's melt at the furnace temperature and hold, and the day's
/// fuel heat.
pub fn glass_day(
    batch: &Lot,
    furnace: GlassFurnace,
    rated_batch_t_per_day: f64,
    fuel: &Fuel,
    elements: &ElementTable,
) -> Result<(MeltResult, KilnHeat), Error> {
    let melt = glass::model::melt(batch, furnace.melt_settings()?, elements)?;
    let exit = furnace.exit_k()?;
    let process = melt.heat.decomposition_298_j + off_gas_sensible(&melt.off_gas_mol, exit)?;
    let wall = glass_wall_w(furnace, rated_batch_t_per_day)? * SECONDS_PER_DAY;
    let heat = KilnHeat::of(process, wall, fuel.net_j_per_kg(exit)?, exit)?;
    Ok((melt, heat))
}

fn calcine(charge: &Lot) -> Result<(CalcineResult, f64), Error> {
    let (kiln, _) = lime_kiln_k()?;
    let r = lime::calcine::calcine(
        charge,
        CalcineSettings {
            temperature_k: kiln,
            hold_s: settings()?.lime.hold_hours * 3600.0,
            ventilation: Ventilation::FurnaceAir,
        },
        elements()?,
    )?;
    Ok((r, kiln))
}

/// The quicklime the lime kiln's burn makes of `charge`, whatever its
/// size.
pub fn burnt_lime(charge: &Lot) -> Result<Lot, Error> {
    Ok(calcine(charge)?.0.product)
}

fn lime_process_j(r: &CalcineResult, exit_k: f64) -> Result<f64, Error> {
    Ok(r.heat.decomposition_298_j
        + r.heat.phase_formation_298_j
        + off_gas_sensible(&r.off_gas_mol, exit_k)?)
}

/// A day of a lime kiln (rated at `rated_limestone_t_per_day`) on `charge`:
/// the lime core's burn at the kiln temperature and hold, and the day's
/// fuel heat.
pub fn lime_day(
    charge: &Lot,
    rated_limestone_t_per_day: f64,
    fuel: &Fuel,
) -> Result<(CalcineResult, KilnHeat), Error> {
    let (result, _) = calcine(charge)?;
    let (_, exit) = lime_kiln_k()?;
    let process = lime_process_j(&result, exit)?;
    let wall = lime_wall_w(rated_limestone_t_per_day)? * SECONDS_PER_DAY;
    let heat = KilnHeat::of(process, wall, fuel.net_j_per_kg(exit)?, exit)?;
    Ok((result, heat))
}

/// GEO1d-5: the wall loss of a porcelain kiln firing `body_t_per_day` of body
/// at `kiln_c`, W [provisional: the lime kiln's calibration (a shaft kiln of
/// the same brick construction) scaled by the kiln's size and temperature; no
/// porcelain kiln's fuel record was read].
pub fn porcelain_wall_w(body_t_per_day: f64, kiln_c: f64) -> Result<f64, Error> {
    wall_w(
        lime_calibration()?,
        settings()?.porcelain.wall_exponent,
        body_t_per_day,
        kiln_c + CELSIUS_K,
    )
}

/// Whether `kiln_c` and `hold_hours` are inside the porcelain kiln's range.
pub fn porcelain_in_range(kiln_c: f64, hold_hours: f64) -> Result<bool, Error> {
    let p = &settings()?.porcelain;
    Ok((p.min_c..=p.max_c).contains(&kiln_c)
        && (p.min_hold_hours..=p.max_hold_hours).contains(&hold_hours))
}

/// The heat of the firing's reactions at 298.15 K (kaolinite to metakaolin
/// oxides and mullite, calcite to lime, free water to steam), J. The melting
/// of the flux and the mica's hydroxyl are not counted [simplification: the
/// porcelain core gives no heat for them].
fn porcelain_reaction_j(body: &Lot, state: &crate::porcelain::FiredState) -> Result<f64, Error> {
    let (mut kaolinite, mut calcite, mut water) = (0.0, 0.0, 0.0);
    for c in &body.components {
        match c {
            Component::Phase {
                species: Species::Kaolinite,
                mol,
            } => kaolinite += mol,
            Component::Phase {
                species: Species::Calcite,
                mol,
            } => calcite += mol,
            Component::Chemical {
                formula,
                phase,
                mol,
                ..
            } if formula == "H2O" && phase == "l" => water += mol,
            _ => {}
        }
    }
    let r = REFERENCE_K;
    let hs = |s| h(s, r);
    let steam = hs(Species::Steam)?;
    let quartz = hs(Species::Quartz)?;
    let kaol = hs(Species::Kaolinite)?;
    let to_oxides = hs(Species::Corundum)? + 2.0 * quartz + 2.0 * steam - kaol;
    let to_mullite = hs(Species::Mullite)? + 4.0 * quartz + 6.0 * steam - 3.0 * kaol;
    let share = state.mullite_share;
    let mut j = (1.0 - share) * kaolinite * to_oxides + share * kaolinite / 3.0 * to_mullite;
    // The calcite burns when the kiln is above its 1 bar point (the core's rule).
    if state.settings.temperature_k
        >= crate::porcelain::params::params()?
            .firing
            .calcite_decomposition_k
    {
        j += calcite * (hs(Species::Lime)? + hs(Species::CarbonDioxide)? - hs(Species::Calcite)?);
    }
    j += water * (steam - lime::enthalpy_298()?.water);
    Ok(j)
}

/// A day of a porcelain kiln (rated at `rated_body_t_per_day`) on `body`: the
/// porcelain core's firing at the set temperature and hold, and the day's fuel
/// heat. The flue gas leaves at the kiln's exit setting.
pub fn porcelain_day(
    body: &Lot,
    kiln_c: f64,
    hold_hours: f64,
    rated_body_t_per_day: f64,
    fuel: &Fuel,
    elements: &ElementTable,
) -> Result<(crate::porcelain::FireResult, KilnHeat), Error> {
    if !porcelain_in_range(kiln_c, hold_hours)? {
        return Err(Error::Range("the porcelain kiln's temperature or hold"));
    }
    let fired = crate::porcelain::fire(
        body,
        &crate::porcelain::FireSettings {
            temperature_k: kiln_c + CELSIUS_K,
            hold_s: hold_hours * 3600.0,
        },
        elements,
    )?;
    let exit = settings()?.porcelain.exit_gas_c + CELSIUS_K;
    let process =
        porcelain_reaction_j(body, &fired.state)? + off_gas_sensible(&fired.released_mol, exit)?;
    let wall = porcelain_wall_w(rated_body_t_per_day, kiln_c)? * SECONDS_PER_DAY;
    let heat = KilnHeat::of(process, wall, fuel.net_j_per_kg(exit)?, exit)?;
    Ok((fired, heat))
}
