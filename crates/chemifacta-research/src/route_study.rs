//! PH3c (docs/process/PH3a.md 3): what the notebook says of each step of the
//! routes: tried on the bench, confirmed by a pilot, and the best record's
//! conditions and results. Only the notebook goes in (the player's own
//! operations and readings), so nothing hidden can come out.

use std::collections::BTreeMap;

use chemifacta_core::routes::{RouteBook, RouteStep, StepOp, StepProgress};
use chemifacta_lab::Unit;
use serde_json::Value;

use crate::{Notebook, NotebookRecord, RecordId};

/// The four columns of the table, all read from one record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResultRow {
    pub record: RecordId,
    pub temperature_k: Option<f64>,
    /// The first amount of the step's ratio over the second.
    pub ratio: Option<f64>,
    /// A yield the player calculated, as a fraction.
    pub yield_fraction: Option<f64>,
    /// Else kg of product weighed per kg fed.
    pub yield_per_kg: Option<f64>,
    pub purity: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StepStudy {
    pub experimented: bool,
    pub piloted: bool,
    pub best: Option<ResultRow>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RouteStudies {
    pub steps: BTreeMap<String, StepStudy>,
}

impl RouteStudies {
    pub fn progress(&self) -> StepProgress {
        let keys = |f: fn(&StepStudy) -> bool| {
            self.steps
                .iter()
                .filter(|(_, s)| f(s))
                .map(|(k, _)| k.clone())
                .collect()
        };
        StepProgress {
            experimented: keys(|s| s.experimented),
            piloted: keys(|s| s.piloted),
        }
    }
}

/// One operation of a record as name and fields, with its readings.
struct Done<'a> {
    name: String,
    fields: Value,
    readings: &'a [chemifacta_lab::Measurement],
}

fn operations(record: &NotebookRecord) -> Vec<Done<'_>> {
    record
        .steps
        .iter()
        .filter_map(|step| {
            let Ok(Value::Object(map)) = serde_json::to_value(&step.operation) else {
                return None;
            };
            let (mut name, mut fields) = map.into_iter().next()?;
            if name == "Provision"
                && let Value::Object(inner) = &fields
                && let Some((kind, value)) = inner.iter().next()
            {
                name = format!("Provision.{kind}");
                fields = value.clone();
            }
            Some(Done {
                name,
                fields,
                readings: &step.report.measurements,
            })
        })
        .collect()
}

fn path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(value, |v, key| v.get(key))
}

fn number(value: &Value, at: &str) -> Option<f64> {
    path(value, at).and_then(Value::as_f64)
}

fn text<'a>(value: &'a Value, at: &str) -> Option<&'a str> {
    path(value, at).and_then(Value::as_str)
}

/// Which lot each sample was taken from.
type Sources = BTreeMap<String, String>;

fn comes_from(sources: &Sources, lot: &str, prefixes: &[String]) -> bool {
    let mut name = lot;
    for _ in 0..8 {
        if prefixes.iter().any(|p| name.starts_with(p.as_str())) {
            return true;
        }
        match sources.get(name) {
            Some(source) => name = source,
            None => return false,
        }
    }
    false
}

fn is_op(done: &Done<'_>, wanted: &StepOp, sources: &Sources) -> bool {
    done.name == wanted.op
        && wanted.field.as_deref().is_none_or(|field| {
            text(&done.fields, field).is_some_and(|lot| comes_from(sources, lot, &wanted.from))
        })
        && wanted
            .positive
            .as_deref()
            .is_none_or(|field| number(&done.fields, field).is_some_and(|v| v > 0.0))
}

/// The weight read of `lot` among `ops`, kg (the last weighing).
fn weighed(ops: &[Done<'_>], lot: &str) -> Option<f64> {
    ops.iter().rev().find_map(|done| {
        let named = text(&done.fields, "lot").or_else(|| text(&done.fields, "vessel")) == Some(lot);
        if !named {
            return None;
        }
        let reading = done.readings.iter().find(|m| m.unit == Unit::Kilogram)?;
        let mass = reading.value - number(&done.fields, "tare_kg").unwrap_or(0.0);
        (mass > 0.0).then_some(mass)
    })
}

/// Whether `lot` is `product` or was taken from it.
fn taken_from(sources: &Sources, lot: &str, product: &str) -> bool {
    let mut name = lot;
    for _ in 0..8 {
        if name == product {
            return true;
        }
        match sources.get(name) {
            Some(source) => name = source,
            None => return false,
        }
    }
    false
}

/// The lot operation `at` reads: named by it, else the sample prepared by the
/// nearest operation before it (a calculation names only its weighings).
fn assayed<'a>(ops: &'a [Done<'_>], at: usize) -> Option<&'a str> {
    ["sample", "lot", "gas"]
        .iter()
        .find_map(|field| text(&ops[at].fields, field))
        .or_else(|| {
            ops[..at]
                .iter()
                .rev()
                .find_map(|d| text(&d.fields, "sample"))
        })
}

/// The first fraction read by one of `names`; with a `product`, only one read
/// on that lot (an assay of the ore is not the purity of the metal).
fn fraction(
    ops: &[Done<'_>],
    names: &[String],
    product: Option<&str>,
    sources: &Sources,
) -> Option<f64> {
    ops.iter()
        .enumerate()
        .filter(|(at, d)| {
            names.contains(&d.name)
                && product.is_none_or(|product| {
                    assayed(ops, *at).is_some_and(|lot| taken_from(sources, lot, product))
                })
        })
        .flat_map(|(_, d)| d.readings)
        .find_map(|m| match m.unit {
            Unit::Fraction => Some(m.value),
            _ => None,
        })
}

fn row(step: &RouteStep, record: RecordId, ops: &[Done<'_>], sources: &Sources) -> ResultRow {
    // The step's own operations.
    let own: Vec<&Done<'_>> = ops
        .iter()
        .filter(|d| step.bench.iter().any(|w| is_op(d, w, sources)) || step.pilot.contains(&d.name))
        .collect();
    let measure = &step.measure;
    let temperature_k = own.iter().find_map(|d| {
        measure
            .temperature
            .iter()
            .find_map(|at| number(&d.fields, at))
    });
    let ratio = measure.ratio.as_ref().and_then(|[first, second]| {
        own.iter().find_map(|d| {
            let (a, b) = (number(&d.fields, first)?, number(&d.fields, second)?);
            (a > 0.0 && b > 0.0).then(|| a / b)
        })
    });
    let product = measure
        .product
        .as_deref()
        .and_then(|field| own.iter().find_map(|d| text(&d.fields, field)));
    let yield_fraction = fraction(ops, &measure.yield_ops, None, sources);
    let yield_per_kg = if yield_fraction.is_some() {
        None
    } else {
        product.and_then(|product| {
            let out = weighed(ops, product)?;
            let fed = own.iter().find_map(|d| {
                if let Some(at) = measure.feed_kg.as_deref() {
                    return number(&d.fields, at);
                }
                let lot = text(&d.fields, measure.feed_lot.as_deref()?)?;
                weighed(ops, lot)
            })?;
            (fed > 0.0).then(|| out / fed)
        })
    };
    ResultRow {
        record,
        temperature_k,
        ratio,
        yield_fraction,
        yield_per_kg,
        purity: fraction(ops, &measure.purity_ops, product, sources),
    }
}

/// The metrics of a process record of the facility screen on the pilot's
/// scale (the saltworks): the calculation the player kept in the notes.
fn process_pilot(record: &NotebookRecord) -> Option<ResultRow> {
    if !record.steps.is_empty() || !record.metadata.purpose.contains("PILOT") {
        return None;
    }
    let notes = &record.metadata.notes;
    let at = notes.rfind("{\"balances\"")?;
    let written: Value = serde_json::from_str(&notes[at..]).ok()?;
    let metrics = written.get("metrics")?;
    Some(ResultRow {
        record: record.metadata.id,
        temperature_k: None,
        ratio: None,
        yield_fraction: number(metrics, "recovery"),
        yield_per_kg: None,
        purity: number(metrics, "purity"),
    })
}

/// Whether `new` is a better row than `old`: the purer, else the larger
/// yield, else the newer (records are looked at oldest first).
fn better(new: &ResultRow, old: &ResultRow) -> bool {
    let rank = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => a.partial_cmp(&b),
        (Some(_), None) => Some(std::cmp::Ordering::Greater),
        (None, Some(_)) => Some(std::cmp::Ordering::Less),
        (None, None) => Some(std::cmp::Ordering::Equal),
    };
    let amount = |r: &ResultRow| r.yield_fraction.or(r.yield_per_kg);
    rank(new.purity, old.purity)
        .filter(|o| o.is_ne())
        .or_else(|| rank(amount(new), amount(old)).filter(|o| o.is_ne()))
        .is_none_or(std::cmp::Ordering::is_gt)
}

/// What the notebook says of every step of `book`.
pub fn route_studies(notebook: &Notebook, book: &RouteBook) -> RouteStudies {
    let mut records: Vec<&NotebookRecord> = notebook.records().collect();
    records.sort_by_key(|r| (r.metadata.date, r.metadata.id));
    let done: Vec<(&NotebookRecord, Vec<Done<'_>>)> =
        records.into_iter().map(|r| (r, operations(r))).collect();
    let mut sources = Sources::new();
    for (_, ops) in &done {
        for op in ops
            .iter()
            .filter(|o| o.name == "SampleLot" || o.name == "WeighAdd")
        {
            if let (Some(from), Some(to)) = (text(&op.fields, "from"), text(&op.fields, "to"))
                && from != to
            {
                sources.insert(to.to_owned(), from.to_owned());
            }
        }
    }
    let mut out = RouteStudies::default();
    for step in &book.steps {
        let mut study = StepStudy::default();
        for (record, ops) in &done {
            let bench = ops
                .iter()
                .any(|d| step.bench.iter().any(|w| is_op(d, w, &sources)));
            let pilot = ops.iter().any(|d| step.pilot.contains(&d.name));
            let found = if bench || pilot {
                Some(row(step, record.metadata.id, ops, &sources))
            } else if step.process_pilot {
                process_pilot(record)
            } else {
                None
            };
            let Some(found) = found else { continue };
            study.experimented |= bench;
            study.piloted |= pilot || !bench;
            if study.best.as_ref().is_none_or(|old| better(&found, old)) {
                study.best = Some(found);
            }
        }
        out.steps.insert(step.key.clone(), study);
    }
    out
}
