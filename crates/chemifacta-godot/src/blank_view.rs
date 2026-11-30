//! NOTE2d: the blank test screens that show only their newest result put it
//! beside: the readings of the blank run after the newest analysis.
use chemifacta_lab::{Measurement, Operation, RecordedStep};
use serde_json::{Value, json};

/// The readings of the newest blank of an analysis `of` picks, when it ran
/// after the newest such analysis (or on its own); each reading as the
/// screen's `reading` gives it, with its instrument and place. Null without.
pub(crate) fn blank_after(
    steps: &[RecordedStep],
    of: impl Fn(&Operation) -> bool,
    reading: impl Fn(&Measurement) -> Value,
) -> Value {
    let analysis = steps.iter().rposition(|s| of(&s.operation));
    let blank = steps
        .iter()
        .enumerate()
        .rev()
        .find(|(_, s)| matches!(&s.operation, Operation::Blank { of: inner } if of(inner)));
    match blank {
        Some((at, step)) if analysis.is_none_or(|a| at > a) => json!(
            step.result
                .measurements
                .iter()
                .map(|m| {
                    let mut value = reading(m);
                    value["instrument"] = json!(m.instrument);
                    value["vessel"] = json!(m.vessel);
                    value["unit"] = json!(m.unit);
                    value
                })
                .collect::<Vec<_>>()
        ),
        _ => Value::Null,
    }
}
