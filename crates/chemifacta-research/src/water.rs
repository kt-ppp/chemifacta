//! RES3b: the materials and the notebook record of an analysis of a water
//! sample done as research work (`work::AnalysisPlan`). The composition of the
//! water never comes here: the record is written from the assay (the value,
//! its uncertainty and the detection limit worked out from the readings).
use std::collections::BTreeMap;

use chemifacta_core::water_analysis::{self as water, Assay, Method};
use chemifacta_lab::{Calibration, Measurement, PlayerReport, Unit};

use crate::work::Materials;
use crate::{
    GameDateTime, NotebookRecord, NotebookStep, PlayerOperation, Quantity, QuantityUnit, RecordId,
    RecordMetadata, ResearchError,
};

const DAY_SECONDS: f64 = 86_400.0;

/// What the analysis uses (`reagent:<formula>` in mol, `raw:fuel` in kg): from
/// the method and the aliquot only. `fuel_effective_j_per_kg` is the work
/// configuration's.
pub fn materials(method: Method, aliquot_ml: f64, fuel_effective_j_per_kg: f64) -> Materials {
    let mut used = Materials::new();
    for (formula, mol) in water::reagent_use(method, aliquot_ml) {
        used.insert(format!("reagent:{formula}"), mol);
    }
    let heat = water::heat_j(method, aliquot_ml);
    if heat > 0.0 && fuel_effective_j_per_kg > 0.0 {
        used.insert("raw:fuel".into(), heat / fuel_effective_j_per_kg);
    }
    used
}

/// The value of a method in the notebook's unit (kg/m3, that is g/L).
fn to_kg_per_m3(method: Method, value: f64) -> f64 {
    match method {
        // g/mL
        Method::Density => value * 1000.0,
        // mg/L
        _ => value / 1000.0,
    }
}

/// The record of an analysis of the water `lot`, with the name `method_name`
/// stored for the method (`saved::work_panel_name`) and `age_days` since the
/// sample was taken. `assay` is `None` when the method could not be done with
/// the aliquot (no measurement is recorded).
pub fn record(
    lot: u64,
    method: Method,
    aliquot_ml: f64,
    seconds: f64,
    age_days: u64,
    assay: Option<&Assay>,
    method_name: String,
) -> Result<NotebookRecord, ResearchError> {
    let vessel = format!("water {lot}");
    let mut measurements = Vec::new();
    let mut conditions = BTreeMap::new();
    if let Some(a) = assay {
        let unc = to_kg_per_m3(method, a.uncertainty).max(1e-12);
        if let Some(value) = a.value {
            measurements.push(Measurement {
                vessel: vessel.clone(),
                instrument: "water-bench".into(),
                time_s: seconds,
                value: to_kg_per_m3(method, value),
                unit: Unit::KilogramPerCubicMetre,
                resolution: unc,
                standard_uncertainty: unc,
                maximum_error: 3.0 * unc,
                calibration: Calibration::Calibrated,
            });
        }
        conditions.insert(
            "detection_limit".to_string(),
            Quantity::exact(
                to_kg_per_m3(method, a.detection_limit),
                QuantityUnit::KilogramPerCubicMetre,
            ),
        );
    }
    conditions.insert(
        "sample_age".to_string(),
        Quantity::exact(age_days as f64 * DAY_SECONDS, QuantityUnit::Second),
    );
    NotebookRecord::from_player_steps(
        RecordMetadata {
            id: RecordId(0),
            date: GameDateTime {
                day: 0,
                second_of_day: 0,
            },
            purpose: String::new(),
            method: method_name,
            aliquot: format!("{}{lot}", crate::saved::WORK_SPECIMEN),
            conditions,
            notes: String::new(),
        },
        vec![NotebookStep {
            operation: PlayerOperation::AnalyzeWater {
                lot: vessel,
                method: method.code().into(),
                aliquot_m3: aliquot_ml * 1e-6,
            },
            report: PlayerReport {
                time_s: seconds,
                measurements,
                indicator: None,
                observations: Vec::new(),
                notices: Vec::new(),
            },
        }],
    )
}
