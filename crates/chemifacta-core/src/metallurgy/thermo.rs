//! Standard states at 1 bar from USGS Bulletin 2131. Ideal gas activity
//! corrections are computed separately by the reactor.

use serde::{Deserialize, Serialize};

use crate::ledger::Ledger;

use super::Error;

pub const REFERENCE_K: f64 = 298.15;
pub const STANDARD_PA: f64 = 100_000.0;
pub const R: f64 = 8.314_462_618_153_24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Species {
    Iron,
    FerrousOxide,
    Magnetite,
    Hematite,
    Carbon,
    CarbonMonoxide,
    CarbonDioxide,
    Oxygen,
    Nitrogen,
    Steam,
    Lime,
    Calcite,
    Silica,
}

impl Species {
    pub(crate) const ALL: [Self; 13] = [
        Self::Iron, Self::FerrousOxide, Self::Magnetite, Self::Hematite,
        Self::Carbon, Self::CarbonMonoxide, Self::CarbonDioxide, Self::Oxygen,
        Self::Nitrogen, Self::Steam, Self::Lime, Self::Calcite, Self::Silica,
    ];
    pub const fn formula(self) -> &'static str {
        match self {
            Self::Iron => "Fe", Self::FerrousOxide => "FeO", Self::Magnetite => "Fe3O4",
            Self::Hematite => "Fe2O3", Self::Carbon => "C", Self::CarbonMonoxide => "CO",
            Self::CarbonDioxide => "CO2", Self::Oxygen => "O2", Self::Nitrogen => "N2",
            Self::Steam => "H2O", Self::Lime => "CaO", Self::Calcite => "CaCO3", Self::Silica => "SiO2",
        }
    }
    pub const fn is_gas(self) -> bool {
        matches!(self, Self::CarbonMonoxide | Self::CarbonDioxide | Self::Oxygen | Self::Nitrogen | Self::Steam)
    }
    const fn reference_key(self) -> &'static str {
        match self {
            Self::Iron => "iron", Self::FerrousOxide => "ferrous_oxide",
            Self::Magnetite => "magnetite", Self::Hematite => "hematite",
            Self::Carbon => "graphite", Self::CarbonMonoxide => "carbon_monoxide",
            Self::CarbonDioxide => "carbon_dioxide", Self::Oxygen => "oxygen",
            Self::Nitrogen => "nitrogen", Self::Steam => "steam", Self::Lime => "lime",
            Self::Calcite => "calcite", Self::Silica => "quartz",
        }
    }

    fn phase_key(self, kelvin: f64, lower_at_transition: bool) -> &'static str {
        let high = |transition| kelvin > transition || (kelvin == transition && !lower_at_transition);
        match self {
            Self::Iron if high(1667.0) => "iron_delta",
            Self::Iron if high(1185.0) => "iron_gamma",
            Self::Magnetite if high(845.5) => "magnetite_high",
            Self::Hematite if high(950.0) => "hematite_high",
            Self::Silica if kelvin > 1700.0 => "silica_liquid",
            Self::Silica if high(844.0) => "quartz_beta",
            _ => self.reference_key(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Point {
    pub phase_id: String,
    /// Formation enthalpy at 298.15 K plus specimen's enthalpy increment.
    pub enthalpy_j_per_mol: f64,
    pub entropy_j_per_mol_k: f64,
    pub heat_capacity_j_per_mol_k: f64,
    pub interpolated: bool,
}

impl Point {
    pub fn gibbs_j_per_mol(&self, kelvin: f64) -> f64 {
        self.enthalpy_j_per_mol - kelvin * self.entropy_j_per_mol_k
    }
}

#[derive(Clone)]
pub struct Thermochemistry(Ledger);

impl Thermochemistry {
    pub fn builtin() -> Result<Self, Error> {
        Ledger::builtin().map(Self).map_err(|e| Error::Data(e.to_string()))
    }

    /// At a transition, returns the high-temperature branch. Use
    /// `low_side_at` for the other endpoint of a latent heat calculation.
    pub fn at(&self, species: Species, kelvin: f64) -> Result<Point, Error> {
        self.evaluate(species, kelvin, false)
    }

    pub fn low_side_at(&self, species: Species, kelvin: f64) -> Result<Point, Error> {
        self.evaluate(species, kelvin, true)
    }

    fn evaluate(&self, species: Species, kelvin: f64, lower: bool) -> Result<Point, Error> {
        let phase = species.phase_key(kelvin, lower);
        let mut interpolated = false;
        let mut sample = |quantity| -> Result<_, Error> {
            let property = self.0.property(&format!("usgs.{phase}.{quantity}"))
                .ok_or_else(|| Error::Data(format!("missing {phase}/{quantity}")))?;
            let range = property.validity.temperature_k.ok_or_else(|| Error::Data(property.id.clone()))?;
            if !(range.min..=range.max).contains(&kelvin) {
                return Err(Error::Range(phase));
            }
            if property.model == "scalar" {
                return Ok((property, property.values[0]));
            }
            let rows = property.values.as_chunks::<2>().0;
            let value = match rows.binary_search_by(|row| row[0].total_cmp(&kelvin)) {
                Ok(i) => {
                    interpolated |= kelvin == 844.0 && species == Species::Silica;
                    rows[i][1]
                }
                Err(i) if i > 0 && i < rows.len() => {
                    interpolated = true;
                    let [a, x] = rows[i - 1];
                    let [b, y] = rows[i];
                    x + (y - x) * (kelvin - a) / (b - a)
                }
                _ => return Err(Error::Range(phase)),
            };
            Ok((property, value))
        };
        let (_, increment) = sample("enthalpy_increment")?;
        let (_, entropy) = sample("entropy")?;
        let (cp, heat_capacity) = sample("heat_capacity")?;
        let reference = self.0.property(&format!("usgs.{}.formation_enthalpy", species.reference_key()))
            .ok_or_else(|| Error::Data(species.formula().into()))?;
        Ok(Point {
            phase_id: cp.record.clone(),
            enthalpy_j_per_mol: reference.values[0] + increment,
            entropy_j_per_mol_k: entropy,
            heat_capacity_j_per_mol_k: heat_capacity,
            interpolated,
        })
    }
}
