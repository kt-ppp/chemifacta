//! Opt-in M3a adapter. Diagnostics are backend records; player_view redacts them.
use chemifacta_core::{
    brine::{self, BrineInput, BrineOptions, BrineResult, GasBoundary},
    units::{Pressure, Temperature},
};
use serde::{Deserialize, Serialize};

use crate::{LabError, Phase, chemistry::Chemistry};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LabActivityModel {
    #[default]
    Auto,
    Ideal,
    Davies,
    Pitzer,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub enum AtmosphereBoundary {
    #[default]
    NoExchange,
    /// Specified CO2 partial pressure, not a fixed pH or total carbon content.
    OpenCo2 {
        partial_pressure_pa: f64,
        source: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EquilibriumSettings {
    pub activity_model: LabActivityModel,
    pub enabled_solids: Vec<String>,
    pub atmosphere: AtmosphereBoundary,
}

impl Default for EquilibriumSettings {
    fn default() -> Self {
        Self {
            activity_model: LabActivityModel::Auto,
            enabled_solids: ["halite", "sylvite", "gypsum", "anhydrite"]
                .map(str::to_owned)
                .to_vec(),
            atmosphere: AtmosphereBoundary::NoExchange,
        }
    }
}

impl EquilibriumSettings {
    pub(crate) fn validate(&self, chemistry: &Chemistry) -> Result<(), LabError> {
        if let AtmosphereBoundary::OpenCo2 {
            partial_pressure_pa,
            source,
        } = &self.atmosphere
            && (!partial_pressure_pa.is_finite()
                || *partial_pressure_pa <= 0.0
                || *partial_pressure_pa > 101325.0
                || source.trim().is_empty())
        {
            return Err(LabError::Invalid(
                "CO2 boundary requires 0 < pressure <= 101325 Pa and a source".into(),
            ));
        }
        for id in &self.enabled_solids {
            if chemistry.brine.phase(id).is_none() {
                return Err(LabError::Invalid(format!("unknown brine solid {id}")));
            }
        }
        Ok(())
    }
}

/// Validity limits are software/model envelopes, not guaranteed accuracy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EquilibriumEvaluation {
    pub vessel: String,
    pub settings: EquilibriumSettings,
    pub selected_model: LabActivityModel,
    pub temperature_k: f64,
    pub temperature_range_k: [f64; 2],
    pub input_ionic_strength_mol_per_kg: f64,
    pub ionic_strength_limit_mol_per_kg: f64,
    pub evaluated: bool,
    pub output_ionic_strength_mol_per_kg: Option<f64>,
    pub water_activity: Option<f64>,
    pub warnings: Vec<String>,
    /// Positive = CO2 entered the vessel. The external reservoir changes by -n.
    pub co2_exchange_mol: f64,
    /// Known reference formation-H change, or None when heat is unevaluated.
    pub reaction_enthalpy_change_j: Option<f64>,
    pub unevaluated_heat_terms: Vec<String>,
}

pub(crate) fn evaluate(
    chemistry: &Chemistry,
    id: &str,
    vessel: &crate::Vessel,
    settings: &EquilibriumSettings,
) -> Result<(EquilibriumEvaluation, Result<BrineResult, String>), LabError> {
    settings.validate(chemistry)?;
    let inventory = chemistry.mixture(&vessel.inventory)?;
    let water = chemistry.species("H2O", Phase::Liquid)?;
    let kg = inventory.amount(&water).0
        * water
            .formula()
            .molar_mass(&chemistry.elements)
            .map_err(crate::chemistry::core_error)?
            .0;
    if !kg.is_finite() || kg <= 0.0 {
        return Err(LabError::Invalid(
            "solvent mass is not representable".into(),
        ));
    }
    let mut ionic = 0.0;
    for (species, amount) in inventory.amounts() {
        if species.phase() == chemifacta_core::species::Phase::Aqueous {
            ionic += 0.5 * amount.0 * f64::from(species.formula().charge_number()).powi(2) / kg;
        }
    }
    crate::chemistry::finite(ionic, "input ionic strength")?;
    let has_solid = vessel
        .inventory
        .iter()
        .any(|a| a.phase == Phase::Solid && a.mol > 0.0);
    let auto = |i: f64| {
        if has_solid || i > 0.5 || vessel.temperature_k != 298.15 {
            LabActivityModel::Pitzer
        } else if i <= 1e-4 {
            LabActivityModel::Ideal
        } else {
            LabActivityModel::Davies
        }
    };
    let selected = if settings.activity_model == LabActivityModel::Auto {
        auto(ionic)
    } else {
        settings.activity_model
    };
    let mut report = EquilibriumEvaluation {
        vessel: id.into(),
        settings: settings.clone(),
        selected_model: selected,
        temperature_k: vessel.temperature_k,
        temperature_range_k: [273.15, 373.15],
        input_ionic_strength_mol_per_kg: ionic,
        ionic_strength_limit_mol_per_kg: limit(selected),
        evaluated: false,
        output_ionic_strength_mol_per_kg: None,
        water_activity: None,
        warnings: vec!["Instant equilibrium; no kinetics or nucleation delay".into()],
        co2_exchange_mol: 0.0,
        reaction_enthalpy_change_j: None,
        unevaluated_heat_terms: Vec::new(),
    };
    if selected == LabActivityModel::Davies {
        report.temperature_range_k = [298.15, 298.15];
    }
    for id in &settings.enabled_solids {
        let range = chemistry
            .brine
            .temperature_range(id)
            .map_err(crate::chemistry::core_error)?;
        report.temperature_range_k[0] = report.temperature_range_k[0].max(range.min);
        report.temperature_range_k[1] = report.temperature_range_k[1].min(range.max);
    }
    if vessel.temperature_k < report.temperature_range_k[0]
        || vessel.temperature_k > report.temperature_range_k[1]
    {
        return Ok((
            report,
            Err("temperature outside selected equilibrium data/model range".into()),
        ));
    }
    let input = BrineInput {
        inventory,
        temperature: Temperature(vessel.temperature_k),
        gas: match &settings.atmosphere {
            AtmosphereBoundary::NoExchange => GasBoundary::None,
            AtmosphereBoundary::OpenCo2 {
                partial_pressure_pa,
                ..
            } => GasBoundary::Open {
                co2: Some(Pressure(*partial_pressure_pa)),
                nh3: None,
            },
        },
    };
    let solve = |model| {
        let options = BrineOptions {
            activity_model: match model {
                LabActivityModel::Ideal => brine::ActivityModel::Ideal,
                LabActivityModel::Davies => brine::ActivityModel::Davies,
                _ => brine::ActivityModel::Pitzer,
            },
            enabled_solids: settings.enabled_solids.clone(),
            ..BrineOptions::default()
        };
        brine::equilibrate(
            &input,
            &chemistry.brine,
            &chemistry.pitzer,
            &chemistry.elements,
            &options,
        )
        .map_err(|e| e.to_string())
    };
    let mut result = solve(selected);
    // Solids, dissociation and the open atmosphere can change I. Re-select on
    // the solved composition before accepting an automatic dilute model.
    for _ in 0..2 {
        if settings.activity_model != LabActivityModel::Auto {
            break;
        }
        let Ok(solution) = &result else {
            break;
        };
        if solution.ionic_strength_mol_per_kg <= limit(report.selected_model)
            || report.selected_model == LabActivityModel::Pitzer
        {
            break;
        }
        report.selected_model =
            if solution.ionic_strength_mol_per_kg <= 0.5 && vessel.temperature_k == 298.15 {
                LabActivityModel::Davies
            } else {
                LabActivityModel::Pitzer
            };
        report.ionic_strength_limit_mol_per_kg = limit(report.selected_model);
        if report.selected_model == LabActivityModel::Davies {
            report.temperature_range_k = [298.15, 298.15];
        }
        report
            .warnings
            .push("Automatic model promoted after equilibrium changed ionic strength".into());
        result = solve(report.selected_model);
    }
    if let Ok(solution) = &result {
        if solution.ionic_strength_mol_per_kg > report.ionic_strength_limit_mol_per_kg {
            report.warnings.push(
                "Ionic strength outside the selected activity model envelope; result rejected"
                    .into(),
            );
            result = Err("activity model outside ionic strength range".into());
        } else {
            report.evaluated = true;
            report.output_ionic_strength_mol_per_kg = Some(solution.ionic_strength_mol_per_kg);
            report.water_activity = Some(solution.water_activity);
            report.co2_exchange_mol = solution
                .reservoir_exchange_mol
                .get("CO2")
                .copied()
                .unwrap_or(0.0);
            report.warnings.extend(solution.warnings.clone());
            for (constant, warnings) in &solution.data_warnings {
                report
                    .warnings
                    .extend(warnings.iter().map(|w| format!("{constant}: {w:?}")));
            }
        }
    }
    Ok((report, result))
}

fn limit(model: LabActivityModel) -> f64 {
    match model {
        LabActivityModel::Ideal => 1e-4, // conservative LAB selection policy
        LabActivityModel::Davies => 0.5,
        _ => 12.0, // M3a software guard; total solute molality also <=24
    }
}
