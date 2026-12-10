//! GEO1d-3b: the porcelain bench of the ceramics panel (「磁器」): the bench's refusals as the
//! screen's codes and what the screen is shown of the body, the glaze and the absorption test.
//! The bench itself is driven by `ceramics_session`, which returns numbers, codes and container
//! IDs only: never a lot's composition or a model result (porosity, melt, liquid share).
use chemifacta_lab::{LabError, Operation, RecordedStep};
use serde_json::{Value, json};

/// The screen's code of a porcelain bench refusal (`None`: an internal problem).
pub(crate) fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&["requested mass exceeds the lot", "container does not exist"]) {
            "short"
        } else if has(&["the kiln runs above"]) {
            "kiln_range"
        } else if has(&["bloats beyond the model"]) {
            "bloats"
        } else if has(&["too much glaze"]) {
            "too_much_glaze"
        } else if has(&["glaze a fired, unglazed piece"]) {
            "not_glazable"
        } else if has(&["a body holds clay, quartz, feldspar and mica"]) {
            "unsupported"
        } else if has(&["not a fired piece"]) {
            "no_piece"
        } else if has(&["not a body", "the body is empty"]) {
            "no_body"
        } else if has(&["not a glaze", "the glaze is empty"]) {
            "no_glaze"
        } else if has(&["weigh into an unfired mix", "is not empty"]) {
            "occupied"
        } else {
            return None;
        },
    )
}

/// 「素地 %s g」「釉 %s g」: what the balance read for the newest body (or glaze) `id`, grams.
pub(crate) fn mix_view(steps: &[RecordedStep], id: Option<&str>) -> Value {
    let Some(id) = id else {
        return Value::Null;
    };
    let grams: f64 = steps
        .iter()
        .filter(|s| match &s.operation {
            Operation::AddToBody { body: into, .. } => into == id,
            Operation::AddToGlaze { glaze: into, .. } => into == id,
            _ => false,
        })
        .filter_map(|s| s.result.measurements.first())
        .map(|m| m.value * 1e3)
        .sum();
    json!({"id": id, "grams": grams})
}

/// The newest absorption test: the two balance readings (dry, then boiled and soaked) and the
/// absorption they give, mass % (from the readings only, never the model's number).
pub(crate) fn absorption_view(steps: &[RecordedStep]) -> Value {
    for s in steps.iter().rev() {
        if let Operation::TestAbsorption { lot } = &s.operation
            && let [dry, wet] = &s.result.measurements[..]
            && dry.value > 0.0
        {
            return json!({
                "id": lot,
                "dry": {"value": dry.value, "standard_uncertainty": dry.standard_uncertainty,
                    "maximum_error": dry.maximum_error, "resolution": dry.resolution},
                "wet": {"value": wet.value, "standard_uncertainty": wet.standard_uncertainty,
                    "maximum_error": wet.maximum_error, "resolution": wet.resolution},
                "percent": 100.0 * (wet.value - dry.value) / dry.value,
            });
        }
    }
    Value::Null
}
