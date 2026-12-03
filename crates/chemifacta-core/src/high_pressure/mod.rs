//! HP1b high-pressure gases and ammonia synthesis (docs/process/HP1b.md):
//! - ideal-gas thermochemistry from USGS B2131, NASA coefficients below
//!   298.15 K and for argon and the nitrogen oxides ([`thermo`]);
//! - Peng-Robinson real-gas fugacities and departures ([`eos`]);
//! - multistage compression with cooling between the stages, electric or
//!   direct steam drive ([`compression`]);
//! - electrolytic hydrogen washed, deoxidized and dried, and nitrogen made
//!   by burning hydrogen in air ([`purification`]);
//! - equilibrium and iron-catalyst kinetics with water poisoning
//!   ([`synthesis`]);
//! - ammonia condensed from the gas ([`separation`]) and the recycle loop
//!   with purge and leaks ([`synthesis_loop`]);
//! - HP1d: the ammonia works' flows per mole of electrolysis hydrogen
//!   ([`plant`]);
//! - HP1f: synthesis gas from coke: the generators, the carbon monoxide
//!   shift, the water wash for carbon dioxide and the copper liquor
//!   ([`coal_gas`]), and the ammonia works that run on it
//!   ([`coal_plant`]).
//!
//! No research flag changes whether anything reacts: research changes which
//! catalyst and apparatus the player has. Amounts are moles, SI units
//! otherwise. Every step conserves elements and energy (heat and work are
//! reported). Outside a model's range the step is refused with a code.

pub mod air_column;
pub mod air_eos;
pub mod air_params;
pub mod air_plant;
pub mod air_separation;
pub mod coal_gas;
pub mod coal_plant;
pub mod coke_oven;
pub mod coke_oven_eos;
pub mod coke_oven_params;
pub mod coke_oven_plant;
pub mod compression;
pub mod eos;
pub mod params;
pub mod plant;
pub mod purification;
pub mod separation;
pub mod synthesis;
pub mod synthesis_loop;
pub mod thermo;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{element::ElementTable, formula::Formula};

pub const GAS_CONSTANT: f64 = crate::thermo::GAS_CONSTANT_J_PER_MOL_K;
pub const ATM_PA: f64 = 101_325.0;
pub const STANDARD_PA: f64 = 100_000.0;
pub const REFERENCE_K: f64 = 298.15;
/// Volume of one mole of ideal gas at 0 C and 1 atm, m^3 (the basis of
/// space velocity).
pub const STP_MOLAR_VOLUME_M3: f64 = GAS_CONSTANT * 273.15 / ATM_PA;

/// The gases of the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gas {
    Hydrogen,
    Nitrogen,
    Argon,
    Oxygen,
    Ammonia,
    Water,
    CarbonDioxide,
    /// HP1f: coal synthesis gas.
    CarbonMonoxide,
    Methane,
    /// HP1f-2b: coke-oven gas.
    Ethylene,
    Ethane,
    HydrogenSulfide,
}

impl Gas {
    pub const ALL: [Gas; 12] = [
        Gas::Hydrogen,
        Gas::Nitrogen,
        Gas::Argon,
        Gas::Oxygen,
        Gas::Ammonia,
        Gas::Water,
        Gas::CarbonDioxide,
        Gas::CarbonMonoxide,
        Gas::Methane,
        Gas::Ethylene,
        Gas::Ethane,
        Gas::HydrogenSulfide,
    ];

    pub fn formula(self) -> &'static str {
        match self {
            Gas::Hydrogen => "H2",
            Gas::Nitrogen => "N2",
            Gas::Argon => "Ar",
            Gas::Oxygen => "O2",
            Gas::Ammonia => "NH3",
            Gas::Water => "H2O",
            Gas::CarbonDioxide => "CO2",
            Gas::CarbonMonoxide => "CO",
            Gas::Methane => "CH4",
            Gas::Ethylene => "C2H4",
            Gas::Ethane => "C2H6",
            Gas::HydrogenSulfide => "H2S",
        }
    }

    /// Ledger record of the gas.
    pub fn record(self) -> &'static str {
        match self {
            Gas::Hydrogen => "substance.hydrogen",
            Gas::Nitrogen => "species.legacy_054",
            Gas::Argon => "element.ar",
            Gas::Oxygen => "species.legacy_053",
            Gas::Ammonia => "species.legacy_032",
            Gas::Water => "species.legacy_002",
            Gas::CarbonDioxide => "species.legacy_015",
            Gas::CarbonMonoxide => "species.legacy_052",
            Gas::Methane => "substance.methane",
            Gas::Ethylene => "substance.ethylene",
            Gas::Ethane => "substance.ethane",
            Gas::HydrogenSulfide => "substance.hydrogen_sulfide",
        }
    }
}

/// Gas amounts, mol (or mol per hour in the loop), in a fixed order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gases {
    pub hydrogen: f64,
    pub nitrogen: f64,
    pub argon: f64,
    pub oxygen: f64,
    pub ammonia: f64,
    pub water: f64,
    pub carbon_dioxide: f64,
    /// HP1f. Left out of records when zero, so the HP1b and HP1d records
    /// stay as they were.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub carbon_monoxide: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub methane: f64,
    /// HP1f-2b. Left out of records when zero, so earlier records keep
    /// their bytes.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ethylene: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ethane: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hydrogen_sulfide: f64,
}

pub(crate) fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

impl Gases {
    pub fn get(&self, g: Gas) -> f64 {
        match g {
            Gas::Hydrogen => self.hydrogen,
            Gas::Nitrogen => self.nitrogen,
            Gas::Argon => self.argon,
            Gas::Oxygen => self.oxygen,
            Gas::Ammonia => self.ammonia,
            Gas::Water => self.water,
            Gas::CarbonDioxide => self.carbon_dioxide,
            Gas::CarbonMonoxide => self.carbon_monoxide,
            Gas::Methane => self.methane,
            Gas::Ethylene => self.ethylene,
            Gas::Ethane => self.ethane,
            Gas::HydrogenSulfide => self.hydrogen_sulfide,
        }
    }

    pub fn get_mut(&mut self, g: Gas) -> &mut f64 {
        match g {
            Gas::Hydrogen => &mut self.hydrogen,
            Gas::Nitrogen => &mut self.nitrogen,
            Gas::Argon => &mut self.argon,
            Gas::Oxygen => &mut self.oxygen,
            Gas::Ammonia => &mut self.ammonia,
            Gas::Water => &mut self.water,
            Gas::CarbonDioxide => &mut self.carbon_dioxide,
            Gas::CarbonMonoxide => &mut self.carbon_monoxide,
            Gas::Methane => &mut self.methane,
            Gas::Ethylene => &mut self.ethylene,
            Gas::Ethane => &mut self.ethane,
            Gas::HydrogenSulfide => &mut self.hydrogen_sulfide,
        }
    }

    pub fn of(list: &[(Gas, f64)]) -> Self {
        let mut out = Self::default();
        for (g, n) in list {
            *out.get_mut(*g) += n;
        }
        out
    }

    pub fn iter(&self) -> impl Iterator<Item = (Gas, f64)> + '_ {
        Gas::ALL.iter().map(|g| (*g, self.get(*g)))
    }

    pub fn total(&self) -> f64 {
        self.iter().map(|(_, n)| n).sum()
    }

    /// Mole fraction (0 for an empty gas).
    pub fn fraction(&self, g: Gas) -> f64 {
        let t = self.total();
        if t > 0.0 { self.get(g) / t } else { 0.0 }
    }

    pub fn scaled(&self, k: f64) -> Self {
        let mut out = *self;
        for g in Gas::ALL {
            *out.get_mut(g) *= k;
        }
        out
    }

    pub fn plus(&self, other: &Self) -> Self {
        let mut out = *self;
        for g in Gas::ALL {
            *out.get_mut(g) += other.get(g);
        }
        out
    }

    pub fn minus(&self, other: &Self) -> Self {
        self.plus(&other.scaled(-1.0))
    }

    /// Amounts finite and nonnegative.
    pub fn validate(&self) -> Result<(), HpError> {
        if self.iter().all(|(_, n)| n.is_finite() && n >= 0.0) {
            Ok(())
        } else {
            Err(refused(Refusal::Input))
        }
    }

    /// Element amounts, mol.
    pub fn element_mol(&self, elements: &ElementTable) -> Result<BTreeMap<String, f64>, HpError> {
        let mut out = BTreeMap::new();
        for (g, n) in self.iter() {
            if n == 0.0 {
                continue;
            }
            let f = Formula::parse(g.formula(), elements).map_err(data_error)?;
            for (e, a) in f.composition() {
                *out.entry(e.clone()).or_insert(0.0) += f64::from(*a) * n;
            }
        }
        Ok(out)
    }

    pub fn mass_kg(&self, elements: &ElementTable) -> Result<f64, HpError> {
        let mut kg = 0.0;
        for (g, n) in self.iter() {
            if n != 0.0 {
                kg += molar_mass_kg(g.formula(), elements)? * n;
            }
        }
        Ok(kg)
    }
}

/// Gas held at a pressure and temperature (a holder or a cylinder).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GasCharge {
    pub amounts: Gases,
    pub pressure_pa: f64,
    pub temperature_k: f64,
}

impl GasCharge {
    pub fn new(amounts: Gases, pressure_pa: f64, temperature_k: f64) -> Result<Self, HpError> {
        amounts.validate()?;
        if !(pressure_pa.is_finite() && pressure_pa > 0.0) {
            return Err(refused(Refusal::PressureRange));
        }
        if !(temperature_k.is_finite() && temperature_k > 0.0) {
            return Err(refused(Refusal::TemperatureRange));
        }
        Ok(Self {
            amounts,
            pressure_pa,
            temperature_k,
        })
    }

    /// Taken out `fraction` of the charge; both keep pressure and
    /// temperature (a cylinder's remaining pressure is not recalculated).
    pub fn split(&self, fraction: f64) -> Result<(Self, Self), HpError> {
        if !(0.0..=1.0).contains(&fraction) {
            return Err(refused(Refusal::Input));
        }
        let mut taken = self.clone();
        taken.amounts = self.amounts.scaled(fraction);
        let mut rest = self.clone();
        rest.amounts = self.amounts.minus(&taken.amounts);
        Ok((taken, rest))
    }
}

/// Why a step is refused; [`Refusal::code`] is what screens word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    Input,
    PressureRange,
    TemperatureRange,
    SpaceVelocityRange,
    CompositionRange,
    ExplosiveMixture,
    DeoxidizerOverheats,
    OxygenLeft,
    WashWaterShort,
    DesiccantShort,
    DischargeTooHot,
    StagesRange,
    AmmoniaCondenses,
    CarbonDioxide,
    NoGas,
    InertsAccumulate,
    NotConverged,
    /// HP1f: carbon monoxide above what the synthesis catalyst takes.
    CarbonMonoxide,
    /// HP1f: the shift bed's exit would pass its highest temperature.
    ShiftOverheats,
    /// HP1f: steam per volume of dry gas outside the model's range.
    SteamRange,
    /// HP1f: the copper liquor cannot take up the carbon monoxide.
    CopperLiquorShort,
    /// HP1f-2: the plant cannot keep itself cold at this pressure.
    ColdShort,
    /// HP1f-2: the exchangers' hot and cold streams would cross.
    ExchangerPinch,
    /// HP1f-2: liquid would form in the engine.
    ExpanderWet,
    /// HP1f-2: the double column's condenser would not be hotter than its
    /// reboiler.
    CondenserPinch,
    /// HP1f-2b: water left in the gas would freeze in the cold box.
    WaterFreezes,
    /// HP1f-2b: hydrogen sulfide remains in the gas.
    HydrogenSulfide,
    /// HP1f-2b: ammonia remains in the gas.
    AmmoniaLeft,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Refusal::Input => "input",
            Refusal::PressureRange => "pressure_range",
            Refusal::TemperatureRange => "temperature_range",
            Refusal::SpaceVelocityRange => "space_velocity_range",
            Refusal::CompositionRange => "composition_range",
            Refusal::ExplosiveMixture => "explosive_mixture",
            Refusal::DeoxidizerOverheats => "deoxidizer_overheats",
            Refusal::OxygenLeft => "oxygen_left",
            Refusal::WashWaterShort => "wash_water_short",
            Refusal::DesiccantShort => "desiccant_short",
            Refusal::DischargeTooHot => "discharge_too_hot",
            Refusal::StagesRange => "stages_range",
            Refusal::AmmoniaCondenses => "ammonia_condenses",
            Refusal::CarbonDioxide => "carbon_dioxide",
            Refusal::NoGas => "no_gas",
            Refusal::InertsAccumulate => "inerts_accumulate",
            Refusal::NotConverged => "unsolved",
            Refusal::CarbonMonoxide => "carbon_monoxide",
            Refusal::ShiftOverheats => "shift_overheats",
            Refusal::SteamRange => "steam_range",
            Refusal::CopperLiquorShort => "copper_liquor_short",
            Refusal::ColdShort => "cold_short",
            Refusal::ExchangerPinch => "exchanger_pinch",
            Refusal::ExpanderWet => "expander_wet",
            Refusal::CondenserPinch => "condenser_pinch",
            Refusal::WaterFreezes => "water_freezes",
            Refusal::HydrogenSulfide => "hydrogen_sulfide",
            Refusal::AmmoniaLeft => "ammonia_left",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [
            Refusal::Input,
            Refusal::PressureRange,
            Refusal::TemperatureRange,
            Refusal::SpaceVelocityRange,
            Refusal::CompositionRange,
            Refusal::ExplosiveMixture,
            Refusal::DeoxidizerOverheats,
            Refusal::OxygenLeft,
            Refusal::WashWaterShort,
            Refusal::DesiccantShort,
            Refusal::DischargeTooHot,
            Refusal::StagesRange,
            Refusal::AmmoniaCondenses,
            Refusal::CarbonDioxide,
            Refusal::NoGas,
            Refusal::InertsAccumulate,
            Refusal::NotConverged,
            Refusal::CarbonMonoxide,
            Refusal::ShiftOverheats,
            Refusal::SteamRange,
            Refusal::CopperLiquorShort,
            Refusal::ColdShort,
            Refusal::ExchangerPinch,
            Refusal::ExpanderWet,
            Refusal::CondenserPinch,
            Refusal::WaterFreezes,
            Refusal::HydrogenSulfide,
            Refusal::AmmoniaLeft,
        ]
        .into_iter()
        .find(|r| r.code() == code)
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum HpError {
    #[error("high-pressure step refused: {}", .0.code())]
    Refused(Refusal),
    #[error("high-pressure source data: {0}")]
    Data(String),
    #[error("high-pressure balance did not close: {0}")]
    Balance(String),
}

pub(crate) fn refused(r: Refusal) -> HpError {
    HpError::Refused(r)
}

pub(crate) fn data_error(e: impl std::fmt::Display) -> HpError {
    HpError::Data(e.to_string())
}

pub fn molar_mass_kg(formula: &str, elements: &ElementTable) -> Result<f64, HpError> {
    crate::metallurgy::lot::species_molar_mass_formula(formula, elements).map_err(data_error)
}

/// A finite number above zero.
pub(crate) fn positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

/// A finite residual no larger than `limit` in size.
pub(crate) fn within(residual: f64, limit: f64) -> bool {
    residual.is_finite() && residual.abs() <= limit
}

/// Checks that the elements entering equal those leaving, to `tolerance`
/// relative to the largest element amount (and 1 mol).
pub(crate) fn check_elements(
    before: &BTreeMap<String, f64>,
    after: &BTreeMap<String, f64>,
    tolerance: f64,
    what: &str,
) -> Result<(), HpError> {
    let scale = before
        .values()
        .chain(after.values())
        .fold(1.0_f64, |m, v| m.max(v.abs()));
    for e in before.keys().chain(after.keys()) {
        let d = after.get(e).unwrap_or(&0.0) - before.get(e).unwrap_or(&0.0);
        if !within(d, tolerance * scale) {
            return Err(HpError::Balance(format!(
                "{what}: element {e} off by {d} mol"
            )));
        }
    }
    Ok(())
}

/// Sum of element maps.
pub(crate) fn add_elements(into: &mut BTreeMap<String, f64>, other: &BTreeMap<String, f64>) {
    for (e, n) in other {
        *into.entry(e.clone()).or_insert(0.0) += n;
    }
}
