//! NOTE2c: the lineage of the samples a record read, worked out from the
//! experiment's operations and reports — only what the player did and saw —
//! when the record is made (docs/design/note2-verification.md 決定 2・3).
//!
//! Each operation gets an execution ID from the history up to it (the
//! experiment's serial, then every operation and report), so the same
//! execution is recognised across records of one experiment, and different
//! runs, even of identical operations on rebuilt apparatus, differ. The
//! serial only numbers the measurement noise; no true composition is read.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::operations::{OperationKind, operation_facts};
use crate::{NotebookStep, PlayerOperation, ResearchError, require};

/// The sample one step of a record read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleLineage {
    /// The executions of the making operations in its history.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub preparations: BTreeSet<String>,
    /// The latest of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_preparation: Option<String>,
    /// Aliquots taken from untouched stocks.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub draws: BTreeSet<String>,
    /// The untouched stocks in its history.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub stocks: BTreeSet<String>,
    /// The making conditions: the history's operations that shaped it, with
    /// the containers it made renumbered in the order of that history.
    pub conditions: String,
    /// What an analysis did to it before reading (an extraction's solvent).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub treatments: BTreeSet<String>,
}

impl SampleLineage {
    /// The same sample (a repeat of it measures it again).
    pub fn same_sample(&self, other: &Self) -> bool {
        self.preparations == other.preparations
            && self.draws == other.draws
            && self.stocks == other.stocks
            && self.treatments == other.treatments
    }

    /// `other` is a sample independent of this one (決定 2): where either was
    /// made, `other` has a making of its own, run apart from this one's; where
    /// neither was, `other` is a separate aliquot taken from stock.
    pub fn independent(&self, other: &Self) -> bool {
        if !self.preparations.is_empty() || !other.preparations.is_empty() {
            other
                .latest_preparation
                .as_ref()
                .is_some_and(|p| !self.preparations.contains(p))
        } else {
            !other.draws.is_empty() && other.draws.is_disjoint(&self.draws)
        }
    }
}

/// The sample lineage of each step of a record that read something, keyed by
/// the step's index in the record.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordLineage {
    pub steps: BTreeMap<usize, SampleLineage>,
}

/// One operation that shaped a material.
#[derive(Debug, Clone)]
struct Link {
    operation: Value,
    /// The containers it names, in the table's order.
    containers: Vec<String>,
    /// Those of them that were untouched stocks (their names stay).
    stocks: BTreeSet<String>,
}

/// What a container holds.
#[derive(Debug, Clone, Default)]
struct Material {
    /// An untouched stock: nothing was made, poured in or handled.
    untouched: bool,
    empty: bool,
    stocks: BTreeSet<String>,
    /// Making executions -> the step that ran them.
    preparations: BTreeMap<String, usize>,
    draws: BTreeSet<String>,
    shaped: BTreeMap<usize, Link>,
    treatments: BTreeSet<String>,
}

impl Material {
    fn stock(name: &str) -> Self {
        Self {
            untouched: true,
            stocks: [name.to_owned()].into(),
            ..Self::default()
        }
    }
    fn empty() -> Self {
        Self {
            empty: true,
            ..Self::default()
        }
    }
    fn join(mut self, other: Self) -> Self {
        if other.empty {
            return self;
        }
        if self.empty {
            return other;
        }
        self.untouched = false;
        self.stocks.extend(other.stocks);
        self.preparations.extend(other.preparations);
        self.draws.extend(other.draws);
        self.shaped.extend(other.shaped);
        self.treatments.extend(other.treatments);
        self
    }
    fn joined(parts: impl IntoIterator<Item = Self>) -> Self {
        parts.into_iter().fold(Self::empty(), Self::join)
    }
    fn view(&self) -> SampleLineage {
        let latest = self
            .preparations
            .iter()
            .max_by_key(|(id, step)| (**step, (*id).clone()))
            .map(|(id, _)| id.clone());
        SampleLineage {
            preparations: self.preparations.keys().cloned().collect(),
            latest_preparation: latest,
            draws: self.draws.clone(),
            stocks: self.stocks.clone(),
            conditions: conditions_of(&self.shaped),
            treatments: self.treatments.clone(),
        }
    }
}

fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        hash = (hash ^ u64::from(*b)).wrapping_mul(0x100000001b3);
    }
    hash
}

const FNV_START: u64 = 0xcbf29ce484222325;

fn json<T: Serialize>(value: &T) -> Result<Value, ResearchError> {
    serde_json::to_value(value).map_err(|e| ResearchError::Invalid(format!("lineage: {e}")))
}

/// A value with container names renumbered and numbers kept to 12 digits.
fn canonical(value: &Value, names: &BTreeMap<String, String>) -> Value {
    match value {
        Value::String(s) => Value::String(names.get(s).cloned().unwrap_or_else(|| s.clone())),
        Value::Number(n) => match n.as_f64() {
            Some(x) => Value::String(format!("{x:.11e}")),
            None => value.clone(),
        },
        Value::Array(items) => Value::Array(items.iter().map(|v| canonical(v, names)).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                // A mould's naming prefix is a container name.
                .filter(|(k, _)| k.as_str() != "prefix")
                .map(|(k, v)| (k.clone(), canonical(v, names)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The history's shaping operations in the order they ran, with the
/// containers they made renumbered in order, as a hash.
fn conditions_of(shaped: &BTreeMap<usize, Link>) -> String {
    let mut names = BTreeMap::new();
    let mut hash = FNV_START;
    for link in shaped.values() {
        for name in &link.containers {
            if !link.stocks.contains(name) && !names.contains_key(name) {
                let next = format!("#{}", names.len() + 1);
                names.insert(name.clone(), next);
            }
        }
        let text = canonical(&link.operation, &names).to_string();
        hash = fnv(hash, text.as_bytes());
        hash = fnv(hash, b"\n");
    }
    format!("{hash:016x}")
}

/// What an operation did to a sample before an analysis reads it.
fn treatment(op: &PlayerOperation) -> Option<String> {
    use chemifacta_core::fertilizer::analysis::ExtractionMode;
    match op {
        PlayerOperation::ExtractPhosphorus { mode, .. } => Some(
            match mode {
                ExtractionMode::Water => "extraction:water",
                ExtractionMode::Citrate => "extraction:citrate",
                ExtractionMode::AcidDigestion { .. } => "extraction:acid",
            }
            .to_owned(),
        ),
        _ => None,
    }
}

fn reads(step: &NotebookStep) -> bool {
    let r = &step.report;
    !r.measurements.is_empty() || !r.observations.is_empty() || r.indicator.is_some()
}

/// A kind of reading a worked result is worked from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    Weighing,
    SpiritStrength,
}

impl Input {
    fn of(m: &chemifacta_lab::Measurement) -> Option<Self> {
        if m.unit == chemifacta_lab::Unit::Kilogram {
            Some(Self::Weighing)
        } else if m.instrument == chemifacta_lab::organic::STRENGTH {
            Some(Self::SpiritStrength)
        } else {
            None
        }
    }
}

/// The readings a worked result uses, by the values it was worked from.
fn worked_from(op: &PlayerOperation) -> Vec<(Input, f64)> {
    match op {
        PlayerOperation::CalculateIronFraction { residue_kg, .. } => {
            vec![(Input::Weighing, *residue_kg)]
        }
        PlayerOperation::CalculateLeadFraction { pbso4_kg, .. } => {
            vec![(Input::Weighing, *pbso4_kg)]
        }
        PlayerOperation::CalculateSilverFraction { bead_kg, .. } => {
            vec![(Input::Weighing, *bead_kg)]
        }
        PlayerOperation::CalculateTinFraction { sno2_kg, .. } => {
            vec![(Input::Weighing, *sno2_kg)]
        }
        PlayerOperation::CalculateMercuryFraction { hg_kg, .. } => {
            vec![(Input::Weighing, *hg_kg)]
        }
        PlayerOperation::CalculateZincFraction { zno_kg, .. } => {
            vec![(Input::Weighing, *zno_kg)]
        }
        PlayerOperation::CalculateElectrodeMassChange {
            before_kg,
            after_kg,
            ..
        } => vec![(Input::Weighing, *before_kg), (Input::Weighing, *after_kg)],
        PlayerOperation::CalculateCurrentEfficiency { gain_kg, .. } => {
            vec![(Input::Weighing, *gain_kg)]
        }
        PlayerOperation::CalculatePhosphorusFraction {
            pyrophosphate_kg, ..
        } => vec![(Input::Weighing, *pyrophosphate_kg)],
        PlayerOperation::CalculateStillStages {
            pot_fraction,
            distillate_fraction,
        } => vec![
            (Input::SpiritStrength, *pot_fraction),
            (Input::SpiritStrength, *distillate_fraction),
        ],
        _ => Vec::new(),
    }
}

/// The lineage of the steps `from..` of an experiment's whole history (from
/// its first operation), numbered by `seed`.
pub fn record_lineage(
    seed: u64,
    history: &[NotebookStep],
    from: usize,
) -> Result<RecordLineage, ResearchError> {
    require(from <= history.len(), "lineage range")?;
    let mut state: BTreeMap<String, Material> = BTreeMap::new();
    let mut execution = fnv(FNV_START, &seed.to_le_bytes());
    let mut last = Material::empty();
    // What each reading a result may be worked from read, by its value.
    let mut inputs: Vec<(Input, u64, Material)> = Vec::new();
    let mut out = RecordLineage::default();
    for (index, step) in history.iter().enumerate() {
        let operation = json(&step.operation)?;
        execution = fnv(execution, operation.to_string().as_bytes());
        execution = fnv(execution, json(&step.report)?.to_string().as_bytes());
        let id = format!("{execution:016x}");
        let facts = operation_facts(&step.operation);
        // A container never seen before is an untouched stock.
        for name in facts.samples.iter().chain(&facts.reagents) {
            state
                .entry(name.clone())
                .or_insert_with(|| Material::stock(name));
        }
        let held = |names: &[String]| -> Vec<Material> {
            names
                .iter()
                .map(|n| state.get(n).cloned().unwrap_or_else(Material::empty))
                .collect()
        };
        let containers: Vec<String> = facts
            .samples
            .iter()
            .chain(&facts.reagents)
            .chain(&facts.products)
            .cloned()
            .collect();
        let link = Link {
            operation,
            stocks: containers
                .iter()
                .filter(|n| state.get(*n).is_some_and(|m| m.untouched))
                .cloned()
                .collect(),
            containers,
        };
        // An aliquot of an untouched stock is a draw of its own.
        let drawn = |mut m: Material| {
            if m.untouched {
                m.untouched = false;
                m.draws.insert(id.clone());
            }
            m
        };
        let existing = |name: &String| state.get(name).filter(|m| !m.empty).cloned();
        let mut written: Vec<(String, Material)> = Vec::new();
        let specimen = match facts.kind {
            OperationKind::Making => {
                let mut made = Material::joined(
                    held(&facts.samples)
                        .into_iter()
                        .chain(held(&facts.reagents)),
                );
                made.empty = false;
                made.untouched = false;
                made.preparations.insert(id.clone(), index);
                made.shaped.insert(index, link);
                for product in &facts.products {
                    let in_place = facts.samples.contains(product);
                    let into = match existing(product) {
                        Some(content) if !in_place && !content.untouched => {
                            content.join(made.clone())
                        }
                        _ => made.clone(),
                    };
                    written.push((product.clone(), into));
                }
                made
            }
            OperationKind::Moving => {
                let from_stock = held(&facts.samples).iter().any(|m| m.untouched);
                let mut moved = Material::joined(held(&facts.samples).into_iter().map(&drawn));
                // Taking from stock sets how much: a making condition.
                if from_stock {
                    moved.shaped.insert(index, link.clone());
                }
                let mut result = moved.clone();
                for product in &facts.products {
                    let into = match existing(product) {
                        // Poured onto something: the mixing is a condition.
                        Some(content) => {
                            let mut mixed = content.join(moved.clone());
                            mixed.untouched = false;
                            mixed.shaped.insert(index, link.clone());
                            mixed
                        }
                        None => moved.clone(),
                    };
                    result = into.clone();
                    written.push((product.clone(), into));
                }
                if facts.samples.is_empty() {
                    // A lot received from outside: an aliquot of its own.
                    let mut received = Material {
                        draws: [id.clone()].into(),
                        ..Material::default()
                    };
                    received.empty = false;
                    for product in &facts.products {
                        written.push((product.clone(), received.clone()));
                    }
                    result = received;
                }
                result
            }
            OperationKind::Handling => {
                let mut handled = Material::joined(
                    held(&facts.samples)
                        .into_iter()
                        .map(&drawn)
                        .chain(held(&facts.reagents)),
                );
                handled.empty = false;
                handled.untouched = false;
                handled.shaped.insert(index, link);
                handled.treatments.extend(treatment(&step.operation));
                for product in &facts.products {
                    let in_place = facts.samples.contains(product);
                    let into = match existing(product) {
                        Some(content) if !in_place && !content.untouched => {
                            content.join(handled.clone())
                        }
                        _ => handled.clone(),
                    };
                    written.push((product.clone(), into));
                }
                handled
            }
            OperationKind::Reading { portion } => {
                let samples = held(&facts.samples);
                let mut read = Material::joined(
                    samples
                        .into_iter()
                        .map(|m| if portion { drawn(m) } else { m }),
                );
                read.treatments.extend(treatment(&step.operation));
                for product in &facts.products {
                    let mut into = read.clone();
                    into.untouched = false;
                    written.push((product.clone(), into));
                }
                read
            }
            OperationKind::Working => {
                // The materials of the readings it is worked from (the newest
                // of each value): a result's own vessel name does not say them
                // (the iron and phosphorus results name the first glassware
                // whatever set was used, a stage count names a calculation),
                // and other samples may have been handled since.
                let traced: Vec<Material> = worked_from(&step.operation)
                    .into_iter()
                    .filter_map(|(input, value)| {
                        inputs
                            .iter()
                            .rev()
                            .find(|(i, bits, _)| *i == input && *bits == value.to_bits())
                            .map(|(_, _, material)| material.clone())
                    })
                    .collect();
                let named: Vec<Material> = step
                    .report
                    .measurements
                    .iter()
                    .filter_map(|m| state.get(&m.vessel).cloned())
                    .collect();
                if !traced.is_empty() {
                    Material::joined(traced)
                } else if named.is_empty() {
                    last.clone()
                } else {
                    Material::joined(named)
                }
            }
            OperationKind::Setup => Material::empty(),
            // The analysis' treatment, as the sample it goes with had.
            OperationKind::Blank => Material {
                treatments: last.treatments.clone(),
                ..Material::default()
            },
        };
        for (name, material) in written {
            state.insert(name, material);
        }
        for name in &facts.emptied {
            state.insert(name.clone(), Material::empty());
        }
        if index >= from && reads(step) {
            out.steps.insert(index - from, specimen.view());
        }
        if !matches!(facts.kind, OperationKind::Working | OperationKind::Blank) {
            for m in &step.report.measurements {
                if let Some(input) = Input::of(m) {
                    inputs.push((input, m.value.to_bits(), specimen.clone()));
                }
            }
        }
        if !matches!(
            facts.kind,
            OperationKind::Setup | OperationKind::Working | OperationKind::Blank
        ) {
            last = specimen;
        }
    }
    Ok(out)
}
