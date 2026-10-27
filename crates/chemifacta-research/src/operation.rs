use chemifacta_lab::{Indicator, Operation, Selection};
use serde::{Deserialize, Serialize};

use crate::ResearchError;

/// Explicit allowlist of player actions. Lab's backend configuration is not
/// stored here: enabled solid identities and solver settings are not observations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlayerOperation {
    Transfer {
        from: String,
        to: String,
        fraction: f64,
        selection: Selection,
    },
    WeighAdd {
        from: String,
        to: String,
        mass_kg: f64,
        selection: Selection,
    },
    Mix {
        vessel: String,
    },
    SetBath {
        vessel: String,
        temperature_k: Option<f64>,
    },
    SetHeater {
        heater: String,
        vessel: String,
        power_w: f64,
        evaporation_fraction: f64,
    },
    Advance {
        seconds: f64,
    },
    Evaporate {
        vessel: String,
        water_kg: f64,
    },
    EvaporateFor {
        vessel: String,
        seconds: f64,
        power_w: f64,
    },
    Dry {
        vessel: String,
    },
    Filter {
        from: String,
        filtrate: String,
        paper: String,
    },
    /// Retained-liquid fraction is backend apparatus configuration, omitted.
    FilterWet {
        from: String,
        filtrate: String,
        paper: String,
    },
    /// Displacement efficiency is backend configuration, omitted.
    WashCrystals {
        paper: String,
        wash: String,
        waste: String,
        wash_water_kg: f64,
    },
    Measure {
        vessel: String,
        instrument: String,
        tare_kg: f64,
    },
    Calibrate {
        instrument: String,
        systematic_bias: f64,
    },
    Indicate {
        vessel: String,
        indicator: Indicator,
    },
    Observe {
        vessel: String,
    },
    FlameTest {
        vessel: String,
    },
    /// Redacted placeholder, preserving step indices without backend parameters.
    /// An application may hide it in the displayed action history.
    ModelConfiguration,
}

impl From<&Operation> for PlayerOperation {
    fn from(op: &Operation) -> Self {
        match op {
            Operation::Transfer {
                from,
                to,
                fraction,
                selection,
            } => Self::Transfer {
                from: from.clone(),
                to: to.clone(),
                fraction: *fraction,
                selection: *selection,
            },
            Operation::WeighAdd {
                from,
                to,
                mass_kg,
                selection,
            } => Self::WeighAdd {
                from: from.clone(),
                to: to.clone(),
                mass_kg: *mass_kg,
                selection: *selection,
            },
            Operation::Mix { vessel } => Self::Mix {
                vessel: vessel.clone(),
            },
            Operation::SetBath {
                vessel,
                temperature_k,
            } => Self::SetBath {
                vessel: vessel.clone(),
                temperature_k: *temperature_k,
            },
            Operation::SetHeater {
                heater,
                vessel,
                power_w,
                evaporation_fraction,
            } => Self::SetHeater {
                heater: heater.clone(),
                vessel: vessel.clone(),
                power_w: *power_w,
                evaporation_fraction: *evaporation_fraction,
            },
            Operation::Advance { seconds } => Self::Advance { seconds: *seconds },
            Operation::Evaporate { vessel, water_kg } => Self::Evaporate {
                vessel: vessel.clone(),
                water_kg: *water_kg,
            },
            Operation::EvaporateFor {
                vessel,
                seconds,
                power_w,
            } => Self::EvaporateFor {
                vessel: vessel.clone(),
                seconds: *seconds,
                power_w: *power_w,
            },
            Operation::FilterWet {
                from,
                filtrate,
                paper,
                ..
            } => Self::FilterWet {
                from: from.clone(),
                filtrate: filtrate.clone(),
                paper: paper.clone(),
            },
            Operation::WashCrystals {
                paper,
                wash,
                waste,
                wash_water_kg,
                ..
            } => Self::WashCrystals {
                paper: paper.clone(),
                wash: wash.clone(),
                waste: waste.clone(),
                wash_water_kg: *wash_water_kg,
            },
            Operation::FlameTest { vessel } => Self::FlameTest {
                vessel: vessel.clone(),
            },
            Operation::Dry { vessel } => Self::Dry {
                vessel: vessel.clone(),
            },
            Operation::Filter {
                from,
                filtrate,
                paper,
            } => Self::Filter {
                from: from.clone(),
                filtrate: filtrate.clone(),
                paper: paper.clone(),
            },
            Operation::Measure {
                vessel,
                instrument,
                tare_kg,
            } => Self::Measure {
                vessel: vessel.clone(),
                instrument: instrument.clone(),
                tare_kg: *tare_kg,
            },
            Operation::Calibrate {
                instrument,
                systematic_bias,
            } => Self::Calibrate {
                instrument: instrument.clone(),
                systematic_bias: *systematic_bias,
            },
            Operation::Indicate { vessel, indicator } => Self::Indicate {
                vessel: vessel.clone(),
                indicator: *indicator,
            },
            Operation::Observe { vessel } => Self::Observe {
                vessel: vessel.clone(),
            },
            // New backend operations are redacted until explicitly reviewed.
            _ => Self::ModelConfiguration,
        }
    }
}

impl From<Operation> for PlayerOperation {
    fn from(op: Operation) -> Self {
        Self::from(&op)
    }
}

impl PlayerOperation {
    /// Backend adapter: apparatus calibration is supplied by the application,
    /// never recovered from or serialized into the public notebook.
    pub fn to_lab_with_separation_model(
        &self,
        retained_liquid_fraction: f64,
        displacement_fraction: f64,
    ) -> Result<Operation, ResearchError> {
        if !(0.0..=1.0).contains(&retained_liquid_fraction)
            || !(0.0..=1.0).contains(&displacement_fraction)
        {
            return Err(ResearchError::Invalid(
                "invalid separation apparatus fractions".into(),
            ));
        }
        match self {
            Self::FilterWet {
                from,
                filtrate,
                paper,
            } => Ok(Operation::FilterWet {
                from: from.clone(),
                filtrate: filtrate.clone(),
                paper: paper.clone(),
                retained_liquid_fraction,
            }),
            Self::WashCrystals {
                paper,
                wash,
                waste,
                wash_water_kg,
            } => Ok(Operation::WashCrystals {
                paper: paper.clone(),
                wash: wash.clone(),
                waste: waste.clone(),
                wash_water_kg: *wash_water_kg,
                displacement_fraction,
            }),
            _ => self.to_lab(),
        }
    }

    /// Reuse a public procedure on an app-provided backend bench. Redacted model
    /// settings require the app's separate replay/configuration store.
    pub fn to_lab(&self) -> Result<Operation, ResearchError> {
        Ok(match self {
            Self::Transfer {
                from,
                to,
                fraction,
                selection,
            } => Operation::Transfer {
                from: from.clone(),
                to: to.clone(),
                fraction: *fraction,
                selection: *selection,
            },
            Self::WeighAdd {
                from,
                to,
                mass_kg,
                selection,
            } => Operation::WeighAdd {
                from: from.clone(),
                to: to.clone(),
                mass_kg: *mass_kg,
                selection: *selection,
            },
            Self::Mix { vessel } => Operation::Mix {
                vessel: vessel.clone(),
            },
            Self::SetBath {
                vessel,
                temperature_k,
            } => Operation::SetBath {
                vessel: vessel.clone(),
                temperature_k: *temperature_k,
            },
            Self::SetHeater {
                heater,
                vessel,
                power_w,
                evaporation_fraction,
            } => Operation::SetHeater {
                heater: heater.clone(),
                vessel: vessel.clone(),
                power_w: *power_w,
                evaporation_fraction: *evaporation_fraction,
            },
            Self::Advance { seconds } => Operation::Advance { seconds: *seconds },
            Self::Evaporate { vessel, water_kg } => Operation::Evaporate {
                vessel: vessel.clone(),
                water_kg: *water_kg,
            },
            Self::EvaporateFor {
                vessel,
                seconds,
                power_w,
            } => Operation::EvaporateFor {
                vessel: vessel.clone(),
                seconds: *seconds,
                power_w: *power_w,
            },
            Self::FlameTest { vessel } => Operation::FlameTest {
                vessel: vessel.clone(),
            },
            Self::FilterWet { .. } | Self::WashCrystals { .. } => {
                return Err(ResearchError::Invalid(
                    "wet separation requires backend apparatus configuration".into(),
                ));
            }
            Self::Dry { vessel } => Operation::Dry {
                vessel: vessel.clone(),
            },
            Self::Filter {
                from,
                filtrate,
                paper,
            } => Operation::Filter {
                from: from.clone(),
                filtrate: filtrate.clone(),
                paper: paper.clone(),
            },
            Self::Measure {
                vessel,
                instrument,
                tare_kg,
            } => Operation::Measure {
                vessel: vessel.clone(),
                instrument: instrument.clone(),
                tare_kg: *tare_kg,
            },
            Self::Calibrate {
                instrument,
                systematic_bias,
            } => Operation::Calibrate {
                instrument: instrument.clone(),
                systematic_bias: *systematic_bias,
            },
            Self::Indicate { vessel, indicator } => Operation::Indicate {
                vessel: vessel.clone(),
                indicator: *indicator,
            },
            Self::Observe { vessel } => Operation::Observe {
                vessel: vessel.clone(),
            },
            Self::ModelConfiguration => {
                return Err(ResearchError::Invalid(
                    "redacted model configuration requires backend settings".into(),
                ));
            }
        })
    }
}
