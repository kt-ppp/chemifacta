//! NOTE2c (docs/research/NOTE2c.md): what a claim of rule version 2 is
//! judged on, worked out from what the notebook's records hold — what was
//! measured and how, and which sample was read and how it was made.

pub mod lineage;
pub mod measurands;
pub mod operations;
pub mod rules;

use serde_json::Value;

pub use lineage::{RecordLineage, SampleLineage, record_lineage};
pub use measurands::{Check, InstrumentFacts, Technique, instrument_facts};
pub use operations::{OperationFacts, OperationKind, operation_facts};

use chemifacta_lab::ObservationKind;

use crate::{DatumRef, NotebookRecord, PlayerOperation};

/// What a piece of evidence measured: the quantity, and whatever makes it
/// that quantity (the operation that read a physical instrument, an
/// analysis's treatment, the bottle).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurand {
    pub quantity: String,
    pub context: Vec<String>,
}

/// The operation's name as the record holds it.
pub fn operation_name(op: &PlayerOperation) -> String {
    match serde_json::to_value(op) {
        Ok(Value::Object(map)) => map.keys().next().cloned().unwrap_or_default(),
        Ok(Value::String(name)) => name,
        _ => String::new(),
    }
}

/// What the datum of a record's step measured, and how. `None` for a reading
/// of an instrument the table does not know (it then counts for nothing).
pub fn measurand(
    record: &NotebookRecord,
    step: usize,
    datum: DatumRef,
) -> Option<(Measurand, Technique)> {
    let entry = record.steps.get(step)?;
    let op = operation_name(&entry.operation);
    let treatments: Vec<String> = record
        .lineage
        .as_ref()
        .and_then(|l| l.steps.get(&step))
        .map(|s| s.treatments.iter().cloned().collect())
        .unwrap_or_default();
    match datum {
        DatumRef::Measurement(index) => {
            let reading = entry.report.measurements.get(index)?;
            let facts = instrument_facts(&reading.instrument)?;
            let mut context = treatments;
            if facts.by_operation {
                context.push(format!("operation:{op}"));
            }
            if facts.by_vessel {
                context.push(format!("vessel:{}", reading.vessel));
            }
            // The phosphorus sum is stated as P or as P2O5.
            if let PlayerOperation::CalculatePhosphorusFraction { as_p2o5, .. } = &entry.operation {
                context.push(if *as_p2o5 { "as:P2O5" } else { "as:P" }.to_owned());
            }
            Some((
                Measurand {
                    quantity: facts.quantity.to_owned(),
                    context,
                },
                facts.technique,
            ))
        }
        DatumRef::Observation(index) => {
            let observation = entry.report.observations.get(index)?;
            let mut context = treatments;
            context.push(format!("operation:{op}"));
            // A rubber piece's soaking and stretching are two looks.
            if let ObservationKind::Rubber(seen) = &observation.kind {
                context.push(format!("trial:{}", seen.trial));
            }
            Some((
                Measurand {
                    quantity: "observed".to_owned(),
                    context,
                },
                Technique::Sight,
            ))
        }
        DatumRef::Indicator => {
            let reading = entry.report.indicator.as_ref()?;
            Some((
                Measurand {
                    quantity: "indicator".to_owned(),
                    context: vec![format!("indicator:{:?}", reading.indicator)],
                },
                Technique::Indicator,
            ))
        }
        DatumRef::PilotRecovery => Some((
            Measurand {
                quantity: "pilot_recovery_estimate".to_owned(),
                context: Vec::new(),
            },
            Technique::PlantReadout,
        )),
        DatumRef::PilotTowerPerformance => Some((
            Measurand {
                quantity: "pilot_tower_estimate".to_owned(),
                context: Vec::new(),
            },
            Technique::PlantReadout,
        )),
    }
}
