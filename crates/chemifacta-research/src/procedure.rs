use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    PlayerOperation as Operation, Quantity, QuantityUnit as U, ResearchError, TemplateId, require,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationParameter {
    PackingHeightM,
    LimeRatio,
    Stages,
    SteamRatio,
    EndpointVolumeM3,
    Fraction,
    MassKg,
    TemperatureK,
    PowerW,
    EvaporationFraction,
    Seconds,
    WaterKg,
    WashWaterKg,
    TareKg,
}

impl OperationParameter {
    fn name(self) -> &'static str {
        match self {
            Self::PackingHeightM => "packing_height_m",
            Self::LimeRatio => "lime_ratio",
            Self::Stages => "stages",
            Self::SteamRatio => "steam_ratio",
            Self::EndpointVolumeM3 => "endpoint_volume_m3",
            Self::Fraction => "fraction",
            Self::MassKg => "mass_kg",
            Self::TemperatureK => "temperature_k",
            Self::PowerW => "power_w",
            Self::EvaporationFraction => "evaporation_fraction",
            Self::Seconds => "seconds",
            Self::WaterKg => "water_kg",
            Self::WashWaterKg => "wash_water_kg",
            Self::TareKg => "tare_kg",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub quantity: Quantity,
    /// None denotes a player-declared condition outside the operation list.
    pub operation_parameter: Option<(usize, OperationParameter)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Procedure {
    operations: Vec<Operation>,
    conditions: BTreeMap<String, Condition>,
}

impl Procedure {
    pub fn new(
        operations: Vec<Operation>,
        conditions: BTreeMap<String, Quantity>,
    ) -> Result<Self, ResearchError> {
        let mut all = BTreeMap::new();
        for (key, quantity) in conditions {
            require(
                !key.trim().is_empty() && !key.starts_with("step."),
                "reserved/empty condition name",
            )?;
            quantity.validate()?;
            all.insert(
                key,
                Condition {
                    quantity,
                    operation_parameter: None,
                },
            );
        }
        for (step, op) in operations.iter().enumerate() {
            for (parameter, quantity) in parameters(op)? {
                all.insert(
                    format!("step.{step}.{}", parameter.name()),
                    Condition {
                        quantity,
                        operation_parameter: Some((step, parameter)),
                    },
                );
            }
        }
        Ok(Self {
            operations,
            conditions: all,
        })
    }

    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }
    pub fn lab_operations(&self) -> Result<Vec<chemifacta_lab::Operation>, ResearchError> {
        self.operations.iter().map(Operation::to_lab).collect()
    }
    /// Supply backend apparatus assumptions explicitly for wet separation.
    pub fn lab_operations_with_separation_model(
        &self,
        retained_liquid_fraction: f64,
        displacement_fraction: f64,
    ) -> Result<Vec<chemifacta_lab::Operation>, ResearchError> {
        self.operations
            .iter()
            .map(|op| {
                op.to_lab_with_separation_model(retained_liquid_fraction, displacement_fraction)
            })
            .collect()
    }
    pub fn conditions(&self) -> &BTreeMap<String, Condition> {
        &self.conditions
    }

    pub fn validate(&self) -> Result<(), ResearchError> {
        let declared = self
            .conditions
            .iter()
            .filter(|(_, c)| c.operation_parameter.is_none())
            .map(|(key, c)| (key.clone(), c.quantity))
            .collect();
        require(
            *self == Self::new(self.operations.clone(), declared)?,
            "condition binding mismatch",
        )
    }

    /// Exactly one named scalar changes; a bound operation changes with it.
    pub fn with_condition(
        &self,
        name: &str,
        after: Quantity,
    ) -> Result<(Self, ConditionChange), ResearchError> {
        self.validate()?;
        after.validate()?;
        let before = self
            .conditions
            .get(name)
            .ok_or_else(|| ResearchError::Missing(format!("condition {name}")))?;
        require(
            before.quantity.unit == after.unit,
            "derived condition unit changed",
        )?;
        require(before.quantity != after, "derived condition did not change")?;
        let mut derived = self.clone();
        if let Some((step, parameter)) = before.operation_parameter {
            // Operation settings have no instrument uncertainty of their own.
            require(
                after.standard_uncertainty == 0.0 && after.maximum_error == 0.0,
                "operation parameter cannot have measurement uncertainty",
            )?;
            let op = derived
                .operations
                .get_mut(step)
                .ok_or_else(|| ResearchError::Missing("bound operation".into()))?;
            set_parameter(op, parameter, after.value)?;
        }
        if let Some(c) = derived.conditions.get_mut(name) {
            c.quantity = after;
        }
        derived.validate()?;
        Ok((
            derived,
            ConditionChange {
                name: name.into(),
                before: before.quantity,
                after,
            },
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConditionChange {
    pub name: String,
    pub before: Quantity,
    pub after: Quantity,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDerivation {
    pub parent: TemplateId,
    pub change: ConditionChange,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExperimentTemplate {
    pub id: TemplateId,
    pub title: String,
    pub procedure: Procedure,
    pub derivation: Option<TemplateDerivation>,
}

fn parameters(op: &Operation) -> Result<Vec<(OperationParameter, Quantity)>, ResearchError> {
    use OperationParameter as P;
    if let Operation::RecordAmmoniaFactory {
        feed_water_kg,
        feed_ammonia_mol_per_kg_water,
        ..
    } = op
    {
        require(
            feed_water_kg.is_finite()
                && *feed_water_kg > 0.0
                && feed_ammonia_mol_per_kg_water.is_finite()
                && *feed_ammonia_mol_per_kg_water >= 0.0,
            "invalid recorded factory feed basis",
        )?;
    }
    let list = match op {
        Operation::RunAmmoniaTestTower { conditions, .. }
        | Operation::RecordAmmoniaFactory { conditions, .. }
        | Operation::DistillAmmonia { conditions, .. }
        | Operation::RecoverAmmoniaPilot { conditions, .. } => {
            conditions
                .validate()
                .map_err(|e| ResearchError::Invalid(e.to_string()))?;
            let mut values = vec![
                (
                    P::LimeRatio,
                    conditions.lime_stoichiometric_ratio,
                    U::Fraction,
                ),
                (P::TemperatureK, conditions.temperature_k, U::Kelvin),
                (P::Stages, f64::from(conditions.stages), U::Fraction),
                (
                    P::SteamRatio,
                    conditions.steam_ratio_kg_per_kg_water,
                    U::Fraction,
                ),
                (P::Seconds, conditions.contact_time_s, U::Second),
            ];
            if let Some(chemifacta_lab::ammonia_recovery::ContactorDesign::Packed { height_m }) =
                conditions.contactor
            {
                values.push((P::PackingHeightM, height_m, U::Metre));
            }
            values
        }
        Operation::CalculateAmmoniaRecovery {
            initial_ammonium_mol,
            initial_acid_mol,
            titrant_mol_per_m3,
            endpoint_tolerance_mol,
            endpoint_volume_m3,
            ..
        } => {
            require(
                [
                    *initial_ammonium_mol,
                    *initial_acid_mol,
                    *titrant_mol_per_m3,
                ]
                .into_iter()
                .all(|v| v.is_finite() && v > 0.0)
                    && endpoint_tolerance_mol.is_finite()
                    && *endpoint_tolerance_mol >= 0.0,
                "invalid analytical method inputs",
            )?;
            vec![(P::EndpointVolumeM3, *endpoint_volume_m3, U::CubicMetre)]
        }
        Operation::Transfer { fraction, .. } => {
            require(
                (0.0..=1.0).contains(fraction),
                "transfer fraction outside [0,1]",
            )?;
            vec![(P::Fraction, *fraction, U::Fraction)]
        }
        Operation::WeighAdd { mass_kg, .. } => vec![(P::MassKg, *mass_kg, U::Kilogram)],
        Operation::SetBath {
            temperature_k: Some(t),
            ..
        } => vec![(P::TemperatureK, *t, U::Kelvin)],
        Operation::SetHeater {
            power_w,
            evaporation_fraction,
            ..
        } => {
            require(
                (0.0..=1.0).contains(evaporation_fraction),
                "evaporation fraction outside [0,1]",
            )?;
            vec![
                (P::PowerW, *power_w, U::Watt),
                (P::EvaporationFraction, *evaporation_fraction, U::Fraction),
            ]
        }
        Operation::Advance { seconds } => vec![(P::Seconds, *seconds, U::Second)],
        Operation::Evaporate { water_kg, .. } => vec![(P::WaterKg, *water_kg, U::Kilogram)],
        Operation::EvaporateFor {
            seconds, power_w, ..
        } => {
            require(*seconds <= 86400.0, "timed evaporation exceeds 86400 s")?;
            vec![
                (P::Seconds, *seconds, U::Second),
                (P::PowerW, *power_w, U::Watt),
            ]
        }
        Operation::WashCrystals { wash_water_kg, .. } => {
            require(*wash_water_kg > 0.0, "wash dose must be positive")?;
            vec![(P::WashWaterKg, *wash_water_kg, U::Kilogram)]
        }
        Operation::Measure { tare_kg, .. } => vec![(P::TareKg, *tare_kg, U::Kilogram)],
        // Calibration bias units depend on the instrument; it is intentionally
        // excluded from generic condition/graph axes without a known unit.
        Operation::Calibrate {
            systematic_bias, ..
        } => {
            require(systematic_bias.is_finite(), "nonfinite calibration bias")?;
            Vec::new()
        }
        _ => Vec::new(),
    };
    list.into_iter()
        .map(|(p, value, unit)| {
            let q = Quantity::exact(value, unit);
            q.validate()?;
            require(value >= 0.0, "negative operation setting")?;
            Ok((p, q))
        })
        .collect()
}

fn set_parameter(
    op: &mut Operation,
    parameter: OperationParameter,
    value: f64,
) -> Result<(), ResearchError> {
    use OperationParameter as P;
    let target = match (op, parameter) {
        (
            Operation::RunAmmoniaTestTower { conditions, .. }
            | Operation::RecordAmmoniaFactory { conditions, .. }
            | Operation::DistillAmmonia { conditions, .. }
            | Operation::RecoverAmmoniaPilot { conditions, .. },
            P::PackingHeightM,
        ) => {
            if let Some(chemifacta_lab::ammonia_recovery::ContactorDesign::Packed { height_m }) =
                &mut conditions.contactor
            {
                *height_m = value;
                return Ok(());
            }
            return Err(ResearchError::Invalid(
                "packing height requires a packed tower".into(),
            ));
        }
        (
            Operation::RunAmmoniaTestTower { conditions, .. }
            | Operation::RecordAmmoniaFactory { conditions, .. }
            | Operation::DistillAmmonia { conditions, .. }
            | Operation::RecoverAmmoniaPilot { conditions, .. },
            P::LimeRatio,
        ) => &mut conditions.lime_stoichiometric_ratio,
        (
            Operation::RunAmmoniaTestTower { conditions, .. }
            | Operation::RecordAmmoniaFactory { conditions, .. }
            | Operation::DistillAmmonia { conditions, .. }
            | Operation::RecoverAmmoniaPilot { conditions, .. },
            P::TemperatureK,
        ) => &mut conditions.temperature_k,
        (
            Operation::RunAmmoniaTestTower { conditions, .. }
            | Operation::RecordAmmoniaFactory { conditions, .. }
            | Operation::DistillAmmonia { conditions, .. }
            | Operation::RecoverAmmoniaPilot { conditions, .. },
            P::SteamRatio,
        ) => &mut conditions.steam_ratio_kg_per_kg_water,
        (
            Operation::RunAmmoniaTestTower { conditions, .. }
            | Operation::RecordAmmoniaFactory { conditions, .. }
            | Operation::DistillAmmonia { conditions, .. }
            | Operation::RecoverAmmoniaPilot { conditions, .. },
            P::Seconds,
        ) => &mut conditions.contact_time_s,
        (
            Operation::RunAmmoniaTestTower { conditions, .. }
            | Operation::RecordAmmoniaFactory { conditions, .. }
            | Operation::DistillAmmonia { conditions, .. }
            | Operation::RecoverAmmoniaPilot { conditions, .. },
            P::Stages,
        ) => {
            require(
                value.is_finite() && (0.0..=128.0).contains(&value) && value.fract() == 0.0,
                "stage count must be an integer in 0..128",
            )?;
            conditions.stages = value as u32;
            return Ok(());
        }
        (
            Operation::CalculateAmmoniaRecovery {
                endpoint_volume_m3, ..
            },
            P::EndpointVolumeM3,
        ) => endpoint_volume_m3,
        (Operation::Transfer { fraction, .. }, P::Fraction) => fraction,
        (Operation::WeighAdd { mass_kg, .. }, P::MassKg) => mass_kg,
        (
            Operation::SetBath {
                temperature_k: Some(t),
                ..
            },
            P::TemperatureK,
        ) => t,
        (Operation::SetHeater { power_w, .. }, P::PowerW) => power_w,
        (
            Operation::SetHeater {
                evaporation_fraction,
                ..
            },
            P::EvaporationFraction,
        ) => evaporation_fraction,
        (Operation::Advance { seconds }, P::Seconds) => seconds,
        (Operation::Evaporate { water_kg, .. }, P::WaterKg) => water_kg,
        (Operation::EvaporateFor { seconds, .. }, P::Seconds) => seconds,
        (Operation::EvaporateFor { power_w, .. }, P::PowerW) => power_w,
        (Operation::WashCrystals { wash_water_kg, .. }, P::WashWaterKg) => wash_water_kg,
        (Operation::Measure { tare_kg, .. }, P::TareKg) => tare_kg,
        _ => {
            return Err(ResearchError::Invalid(
                "parameter does not match operation".into(),
            ));
        }
    };
    *target = value;
    Ok(())
}
