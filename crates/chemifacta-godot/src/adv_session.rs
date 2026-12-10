//! ADV1S: the Godot boundary (`AdvBenchSession`) of the six field-j benches
//! (lead-acid, dry cell, nickel with the nickel-iron cell, photography,
//! silicon, cuprous oxide) and, FERM3S, of the glue and preserving bench. One class; `configure` says which bench it holds. It works like
//! the other experiment panels (`work_now`, `start_work`, estimates, notebook
//! claim) and returns readings, observation enums, stop keys and container IDs
//! only. Backend evaluations and compositions stay in the replay-validated
//! archive.

use std::{borrow::Cow, sync::OnceLock};

use chemifacta_core::{
    cuprous::cuprous_params,
    electro::{
        lead_acid::{self, electrolyte::hydrometer_reading},
        nickel_iron::NickelIronDirection,
    },
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot},
        nickel,
    },
    photo::{LightSource, Reducer, sheet::Substrate},
    silicon::{furnace::Limit, rectify::Stop},
};
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, LabError, Measurement, Operation, RecordedStep, Warning,
    electro::{ElectroCellSlot, ElectroEvaluation},
    silicon::SiliconEvaluation,
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::background::{Background, Tickets};
use crate::lab_session::dictionary;

mod steps;

use steps::{Step, draft_action, op_action, run_step};

type Work = Background<Result<(String, Vec<String>), Fail>>;

fn elements() -> &'static ElementTable {
    static TABLE: OnceLock<ElementTable> = OnceLock::new();
    TABLE.get_or_init(|| ElementTable::builtin().expect("bundled element table"))
}

/// Which bench a session holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    LeadAcid,
    DryCell,
    Nickel,
    Photo,
    Silicon,
    Cuprous,
    /// FERM3S: glue and gelatin, starch and preserving.
    Provisions,
}

impl Kind {
    const ALL: [Kind; 7] = [
        Kind::LeadAcid,
        Kind::DryCell,
        Kind::Nickel,
        Kind::Photo,
        Kind::Silicon,
        Kind::Cuprous,
        Kind::Provisions,
    ];

    /// The research panel key.
    fn key(self) -> &'static str {
        match self {
            Kind::LeadAcid => "lead-acid",
            Kind::DryCell => "dry-cell",
            Kind::Nickel => "nickel",
            Kind::Photo => "photo",
            Kind::Silicon => "silicon",
            Kind::Cuprous => "cuprous",
            Kind::Provisions => "provisions",
        }
    }

    /// Prefix of the bench's own stock IDs.
    fn prefix(self) -> &'static str {
        match self {
            Kind::LeadAcid => "la",
            Kind::DryCell => "lc",
            Kind::Nickel => "ni",
            Kind::Photo => "ph",
            Kind::Silicon => "si",
            Kind::Cuprous => "cx",
            Kind::Provisions => "pv",
        }
    }

    fn lab(self, seed: u64) -> Result<Lab, LabError> {
        match self {
            Kind::LeadAcid => chemifacta_lab::lead_acid::lead_acid_lab(seed),
            Kind::DryCell => chemifacta_lab::leclanche::leclanche_lab(seed),
            Kind::Nickel => chemifacta_lab::nickel::nickel_lab(seed),
            // ADV1f-3S: a new photographic bench has the dry-plate supplies.
            Kind::Photo => chemifacta_lab::dry_plate::dry_plate_lab(seed),
            Kind::Silicon => chemifacta_lab::silicon::silicon_lab(seed),
            Kind::Cuprous => chemifacta_lab::cuprous::cuprous_lab(seed),
            Kind::Provisions => chemifacta_lab::provisions::provisions_lab(seed),
        }
    }

    /// The ledger material of the ore a bench takes in from mines and surveys.
    fn ore_material(self) -> Option<&'static str> {
        match self {
            Kind::DryCell => Some(chemifacta_core::electro::leclanche::species::MANGANESE_ORE),
            Kind::Nickel => Some(nickel::ORE_RECORD),
            _ => None,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AdvFile {
    serial: u64,
    /// ADV1f-3S: the record of the ADV1c photographic bench from before it
    /// gained the dry-plate supplies (`experiment` goes on from its state).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    earlier: Option<ExperimentRecord>,
    experiment: Option<ExperimentRecord>,
    #[serde(default)]
    claim: Option<u64>,
    #[serde(default)]
    works: Vec<WorkBatch>,
}

#[derive(Debug)]
enum Fail {
    Code(&'static str),
    /// A refusal that names a window of ℃ (`low_c`, `high_c`).
    Window(&'static str, f64, f64),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The nickel refusals by their core keys, with the window they name.
fn nickel_refusal(message: &str) -> Option<Fail> {
    let values = nickel::values().ok()?;
    let window = |code, low_k: f64, high_k: f64| {
        Fail::Window(code, (low_k - 273.15).round(), (high_k - 273.15).round())
    };
    let keys: [(&str, &'static str); 11] = [
        (
            nickel::REFUSAL_ROAST_TEMPERATURE,
            "nickel_roast_temperature",
        ),
        (nickel::REFUSAL_OVER_ROASTED, "nickel_over_roasted"),
        (nickel::REFUSAL_NO_MATTE, "nickel_no_matte"),
        (nickel::REFUSAL_MATTE_GRADE, "nickel_matte_grade"),
        (nickel::REFUSAL_SLAG_RANGE, "nickel_slag_range"),
        (nickel::REFUSAL_CHARGE_ELEMENT, "nickel_charge_element"),
        (nickel::REFUSAL_REFINE_GRADE, "nickel_refine_grade"),
        (
            nickel::REFUSAL_NOTHING_TO_REFINE,
            "nickel_nothing_to_refine",
        ),
        (
            nickel::REFUSAL_DEAD_ROAST_TEMPERATURE,
            "nickel_dead_roast_temperature",
        ),
        (
            nickel::REFUSAL_REDUCTION_TEMPERATURE,
            "nickel_reduction_temperature",
        ),
        (nickel::REFUSAL_REDUCTION_TIME, "nickel_reduction_time"),
    ];
    let code = keys.iter().find(|(key, _)| message.contains(key))?.1;
    Some(match code {
        "nickel_roast_temperature" => window(
            code,
            values.roast.temperature_min_k,
            values.roast.temperature_max_k,
        ),
        "nickel_dead_roast_temperature" => window(
            code,
            values.dead_roast.temperature_min_k,
            values.dead_roast.temperature_max_k,
        ),
        "nickel_reduction_temperature" => window(
            code,
            values.reduction.temperature_min_k,
            values.reduction.temperature_max_k,
        ),
        _ => Fail::Code(code),
    })
}

/// ADV1f-3: the refusals of the dry-plate work, each given the existing
/// sentence of the same meaning. Ranges fall to `invalid_setting`.
fn dry_plate_refusal(message: &str) -> Option<Fail> {
    let has = |parts: &[&str]| parts.iter().any(|p| message.contains(p));
    let code = if has(&["silver with oxalate is outside the model"]) {
        "silver_oxalate"
    } else if has(&["a bromide bath is outside the model of the chloride layer"]) {
        "bromide_bath"
    } else if has(&[
        "not enough iron to take up the bromine",
        "not enough potash for the iron",
        "more emulsion than there is",
    ]) {
        "short"
    } else if has(&[
        "not a bittern the tower takes",
        "the tower takes fresh bittern",
        "chlorine drives out bromine",
        "the steam is raised from water",
        "the vapour is taken up on iron",
        "the salt is made from the iron liquor",
        "the iron is thrown down with potash",
        "only the bromide salt is analysed",
        "the emulsion is made in gelatin",
        "the bromide is potassium bromide",
        "the silver is silver nitrate solution",
        "the gelatin is swollen in water",
        "the jelly is washed in water",
    ]) {
        "unsupported"
    } else if has(&["not a bath for a dry plate"]) {
        "wrong_bath"
    } else {
        return None;
    };
    Some(Fail::Code(code))
}

/// ADV1f-4: the refusals of the cuprous oxide bench. A temperature outside a
/// model names its window of whole ℃, rounded inwards.
fn copper_refusal(message: &str) -> Option<Fail> {
    let p = cuprous_params().ok()?;
    let has = |parts: &[&str]| parts.iter().any(|x| message.contains(x));
    let window = |low_k: f64, high_k: f64| {
        Fail::Window(
            "copper_temperature",
            (low_k - 273.15 - 1e-6).ceil(),
            (high_k - 273.15 + 1e-6).floor(),
        )
    };
    if has(&["furnace temperature outside the copper oxidation model"]) {
        return Some(window(p.oxidation.minimum_k, p.oxidation.maximum_k));
    }
    if has(&["temperature outside the sugar reduction model"]) {
        return Some(window(p.reduction.minimum_k, p.reduction.maximum_k));
    }
    if has(&["temperature outside the hydrogen reduction model"]) {
        return Some(window(p.hydrogen.minimum_k, p.hydrogen.maximum_k));
    }
    let code = if has(&[
        "furnace time outside the copper oxidation model",
        "time outside the sugar reduction model",
    ]) {
        "copper_time"
    } else if has(&["there is no oxide to polish off"]) {
        "copper_no_oxide"
    } else if has(&["there is nothing on the filter"]) {
        "copper_nothing_to_filter"
    } else if has(&[
        "no copper is left in the plate",
        "there is no copper in the solution",
        "the solution has no lye",
    ]) {
        "short"
    } else if has(&[
        "not a copper plate",
        "the test takes a copper powder",
        "hydrogen reduction takes a copper powder",
        "not a precipitate in its liquor",
    ]) {
        "unsupported"
    } else {
        return None;
    };
    Some(Fail::Code(code))
}

/// FERM3S: the refusals of the glue and preserving bench, by their keys.
fn provisions_refusal(message: &str) -> Option<Fail> {
    const CODES: [&str; 29] = [
        "pv_acid_out_of_range",
        "pv_already_dry",
        "pv_already_that_strong",
        "pv_below_plate_standard",
        "pv_charge_out_of_range",
        "pv_days_out_of_range",
        "pv_empty_lot",
        "pv_fineness_out_of_range",
        "pv_hours_out_of_range",
        "pv_jelly_melts",
        "pv_meat_is_salted",
        "pv_no_collagen",
        "pv_no_gelatin",
        "pv_no_phosphate",
        "pv_no_preservative",
        "pv_no_starch",
        "pv_no_water",
        "pv_not_enough_reagent",
        "pv_not_enough_water",
        "pv_not_water",
        "pv_same_lot",
        "pv_solids_out_of_range",
        "pv_spoiled",
        "pv_starch_pastes",
        "pv_temperature_out_of_range",
        "pv_thickness_out_of_range",
        "pv_washings_out_of_range",
        "pv_will_not_set",
        "pv_wrong_material",
    ];
    let key = message.split("provisions:").nth(1)?;
    CODES
        .iter()
        .find(|code| &code[3..] == key)
        .map(|code| Fail::Code(code))
}

/// Map a bench `LabError` to the screen's refusal codes.
fn classify(error: LabError) -> Fail {
    let m = error.to_string();
    let named = nickel_refusal(&m)
        .or_else(|| dry_plate_refusal(&m))
        .or_else(|| copper_refusal(&m))
        .or_else(|| provisions_refusal(&m));
    if let Some(refused) = named {
        return refused;
    }
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    if matches!(error, LabError::MissingVessel(_))
        || has(&["requested mass exceeds the lot", "does not exist"])
    {
        return Fail::Code("short");
    }
    if has(&["is not empty", "already", "distinct destination"]) {
        return Fail::Code("occupied");
    }
    if has(&["current"]) {
        return Fail::Code("current_limit");
    }
    if matches!(error, LabError::Chemistry(_) | LabError::Invalid(_)) {
        return Fail::Code("invalid_setting");
    }
    Fail::Other(m)
}

/// Every operation of the bench in order, over both records of a bench that
/// gained the dry-plate supplies.
fn steps_of(file: &AdvFile) -> Cow<'_, [RecordedStep]> {
    let now: &[RecordedStep] = file.experiment.as_ref().map_or(&[], |r| &r.steps);
    match &file.earlier {
        Some(earlier) => Cow::Owned(earlier.steps.iter().chain(now).cloned().collect()),
        None => Cow::Borrowed(now),
    }
}

/// ADV1f-3S: a photographic bench from before the dry-plate work gains its
/// supplies when a work first uses them (never on loading, so an old save
/// stays as it was).
fn gain_dry_plate_work(
    kind: Kind,
    file: &mut AdvFile,
    live_lab: &mut Option<Lab>,
    steps: &[Step],
) -> Result<(), Fail> {
    if kind != Kind::Photo {
        return Ok(());
    }
    let asked = serde_json::to_string(steps).map_err(reason)?;
    if !(asked.contains("\"dp_") || asked.contains("\"dp-")) {
        return Ok(());
    }
    let lab = ensure_lab(kind, file, live_lab)?;
    if lab.has_dry_plate_work() {
        return Ok(());
    }
    // Another seed than the first record's, so its reading errors do not repeat.
    let next = lab.with_dry_plate_work(2).map_err(classify)?;
    file.earlier = file.experiment.take();
    file.experiment = Some(next.record());
    *live_lab = Some(next);
    Ok(())
}

fn ensure_lab<'a>(
    kind: Kind,
    file: &mut AdvFile,
    live_lab: &'a mut Option<Lab>,
) -> Result<&'a mut Lab, Fail> {
    if live_lab.is_none() {
        let lab = match &file.experiment {
            Some(record) => Lab::replay(record).map_err(reason)?,
            None => {
                let lab = kind.lab(1).map_err(reason)?;
                file.experiment = Some(lab.record());
                lab
            }
        };
        *live_lab = Some(lab);
    }
    live_lab
        .as_mut()
        .ok_or_else(|| Fail::Other("no bench".into()))
}

/// Execute `op`; the IDs it names were made with `file.serial + 1`, which
/// becomes the file's serial.
fn execute_on(
    kind: Kind,
    file: &mut AdvFile,
    live_lab: &mut Option<Lab>,
    op: Operation,
) -> Result<(), Fail> {
    let lab = ensure_lab(kind, file, live_lab)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    file.serial += 1;
    Ok(())
}

/// A new container ID: `<prefix>-m-<tag>-<number>`. Operations that fill
/// several containers append their own suffix after the number.
fn new_id(kind: Kind, file: &AdvFile, tag: &str) -> String {
    format!("{}-m-{tag}-{}", kind.prefix(), file.serial + 1)
}

/// Tag and number of a container ID. A stock's tag is its ID (number 0); a
/// made container's tag is the middle part, with the suffix of operations that
/// fill several (`si-m-furnace-5-metal` -> `("furnace-metal", 5)`).
fn tag_of(kind: Kind, id: &str) -> (String, u64) {
    let Some(rest) = id.strip_prefix(&format!("{}-m-", kind.prefix())) else {
        return (id.to_owned(), 0);
    };
    let mut words = Vec::new();
    let mut number = 0;
    for part in rest.split('-') {
        match part.parse::<u64>() {
            Ok(n) if number == 0 => number = n,
            _ => words.push(part.trim_end_matches(|c: char| c.is_ascii_digit())),
        }
    }
    (words.join("-"), number)
}

/// The stock IDs a mixed liquid was made from, in the order first used.
fn stocks_in(kind: Kind, all: &[RecordedStep], id: &str, depth: usize, out: &mut Vec<String>) {
    if tag_of(kind, id).1 == 0 {
        if !out.iter().any(|x| x == id) {
            out.push(id.to_owned());
        }
        return;
    }
    if depth >= 8 {
        return;
    }
    // The silver dissolved in nitric acid is a part of its own.
    if all
        .iter()
        .any(|s| matches!(&s.operation, Operation::DissolveSilverInAcid { into, .. } if into == id))
    {
        if !out.iter().any(|x| x == "silver-nitrate") {
            out.push("silver-nitrate".to_owned());
        }
        return;
    }
    let parts = all.iter().find_map(|s| match &s.operation {
        Operation::MixPhotoSolutions { parts, into } if into == id => Some(parts),
        Operation::PrepareDryCellElectrolyte { parts, into } if into == id => Some(parts),
        _ => None,
    });
    for (part, _) in parts.into_iter().flatten() {
        stocks_in(kind, all, part, depth + 1, out);
    }
}

/// What the eye sees of a lot (the screen names what was made by it).
fn look(kind: Kind, lot: &chemifacta_core::metallurgy::lot::Lot) -> Value {
    use chemifacta_core::electro::{leclanche, nickel_iron};
    match kind {
        Kind::LeadAcid => lead_acid::view::view_lot(lot, elements())
            .ok()
            .flatten()
            .map(|v| json!(v.look)),
        Kind::DryCell => leclanche::view::view_lot(lot)
            .ok()
            .flatten()
            .map(|v| json!(v.look)),
        Kind::Nickel => nickel_iron::view::view_lot(lot)
            .ok()
            .flatten()
            .map(|v| json!(v.look)),
        Kind::Silicon => chemifacta_core::silicon::view::view_lot(lot)
            .ok()
            .flatten()
            .map(|v| json!(v.kind)),
        Kind::Photo => chemifacta_core::photo::view::view_dry_lot(lot).map(|v| json!(v)),
        Kind::Cuprous => chemifacta_core::cuprous::view::view_lot(lot)
            .ok()
            .flatten()
            .map(|v| json!(v)),
        // The packed photographic gelatin is the plate bench's own material.
        Kind::Provisions if lot.material == chemifacta_core::photo::species::GELATIN => {
            Some(json!("photographic_gelatin"))
        }
        Kind::Provisions => chemifacta_core::provisions::view::appearance(lot)
            .ok()
            .map(|v| json!(v)),
    }
    .unwrap_or(Value::Null)
}

fn lots_view(kind: Kind, lab: &Lab, all: &[RecordedStep]) -> Vec<Value> {
    // A photographic bench of an older save offers the dry-plate supplies too
    // (it gains them when a work first uses them).
    let offered = (kind == Kind::Photo && !lab.has_dry_plate_work())
        .then(|| chemifacta_lab::dry_plate::standard_bench().ok())
        .flatten();
    let supplies = offered
        .iter()
        .flat_map(|bench| bench.lots.iter())
        .filter(|(id, _)| id.starts_with("dp-"));
    lab.state()
        .lots
        .iter()
        .chain(supplies)
        // The glue bench stands on the dry-plate bench: show its own things.
        .filter(|(id, _)| kind != Kind::Provisions || id.starts_with("pv-"))
        .filter_map(|(id, lot)| {
            let kg = lot.mass_kg(elements()).ok().filter(|kg| *kg > 0.0)?;
            let (tag, number) = tag_of(kind, id);
            let mut parts = Vec::new();
            if number > 0 && matches!(tag.as_str(), "mix" | "fix" | "liquid") {
                stocks_in(kind, all, id, 0, &mut parts);
            }
            Some(json!({"id": id, "tag": tag, "number": number, "kg": kg,
                "material": lot.material, "parts": parts, "look": look(kind, lot)}))
        })
        .collect()
}

fn cells_view(kind: Kind, lab: &Lab) -> Vec<Value> {
    let mut out: Vec<(u64, Value)> = lab
        .state()
        .electro_cells
        .iter()
        .filter_map(|(id, slot)| {
            let cell = match slot {
                ElectroCellSlot::Accumulator(_) => "accumulator",
                ElectroCellSlot::DryCell(_) => "dry-cell",
                ElectroCellSlot::NickelIron(_) => "nickel-iron",
                ElectroCellSlot::Photo(s) if s.layer.is_some() => "dry-plate",
                ElectroCellSlot::Photo(s) => match s.substrate {
                    Substrate::Paper => "paper",
                    Substrate::Glass => "glass",
                },
                ElectroCellSlot::Emulsion(_) => "emulsion",
                _ => return None,
            };
            let number = tag_of(kind, id).1;
            Some((number, json!({"id": id, "kind": cell, "number": number})))
        })
        .collect();
    out.sort_by_key(|(number, _)| *number);
    out.into_iter().map(|(_, v)| v).collect()
}

fn reading_json(m: &Measurement) -> Value {
    json!({
        "instrument": m.instrument,
        "unit": m.unit,
        "vessel": m.vessel,
        "value": m.value,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "calibrated": m.calibration == Calibration::Calibrated,
    })
}

/// Why a silicon furnace or column run ended (the operator sees it end); the
/// rest of the evaluation stays hidden.
fn ending(s: &RecordedStep) -> Value {
    for warning in &s.result.warnings {
        let Warning::Electro(e) = warning else {
            continue;
        };
        let ElectroEvaluation::Silicon(e) = e.as_ref() else {
            continue;
        };
        match e.as_ref() {
            SiliconEvaluation::Furnace { report, .. } => {
                return json!(match report.limit {
                    Limit::NotHot => "furnace_not_hot",
                    Limit::Carbon => "furnace_carbon",
                    Limit::Quartz => "furnace_quartz",
                    Limit::Energy => "furnace_energy",
                });
            }
            SiliconEvaluation::Rectify { report, .. } => {
                return json!(match report.stop {
                    Stop::LastCut => "rectify_last_cut",
                    Stop::PotLow => "rectify_pot_low",
                    Stop::Time => "rectify_time",
                    Stop::ColumnDry => "rectify_column_dry",
                });
            }
            _ => {}
        }
    }
    Value::Null
}

/// FERM3S: the grade of dried sheets once their jelly strength and their ash
/// have both been tested, and how a cured piece keeps once its salt, water
/// activity or acidity has been. Neither is told before the analysis.
fn analysed_verdict(all: &[RecordedStep], at: usize) -> Value {
    use chemifacta_core::provisions::view::Test;
    use chemifacta_lab::provisions::ProvisionStep as S;
    let Some(Operation::Provision(S::Examine { lot, test })) = all.get(at).map(|s| &s.operation)
    else {
        return Value::Null;
    };
    let evaluation = |s: &RecordedStep| {
        s.result.warnings.iter().find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::Provision(p) => Some((**p).clone()),
                _ => None,
            },
            _ => None,
        })
    };
    match test {
        Test::Jelly | Test::Ash => {
            let mut tested = [false; 2];
            for s in all[..=at].iter().rev() {
                match &s.operation {
                    Operation::Provision(S::Examine { lot: l, test }) if l == lot => {
                        tested[0] |= *test == Test::Jelly;
                        tested[1] |= *test == Test::Ash;
                    }
                    Operation::Provision(S::DryGelatin { jelly, .. }) if jelly == lot => {
                        return match evaluation(s).and_then(|e| e.grade) {
                            Some(grade) if tested == [true; 2] => json!(grade),
                            _ => Value::Null,
                        };
                    }
                    _ => {}
                }
            }
            Value::Null
        }
        Test::Salt | Test::WaterActivity | Test::Acidity => all[..at]
            .iter()
            .rev()
            .find(|s| matches!(&s.operation, Operation::Provision(S::Cure { into, .. }) if into == lot))
            .and_then(evaluation)
            .and_then(|e| e.outcome)
            .map_or(Value::Null, |outcome| json!(outcome)),
        _ => Value::Null,
    }
}

/// The vessel an operation's result is about (for the heading of its lines).
fn target_of(s: &RecordedStep) -> Option<&str> {
    s.result
        .measurements
        .first()
        .map(|m| m.vessel.as_str())
        .or_else(|| s.result.observations.first().map(|o| o.vessel.as_str()))
}

fn entry(kind: Kind, all: &[RecordedStep], at: usize) -> Value {
    let s = &all[at];
    let target = target_of(s).unwrap_or("");
    let (tag, number) = tag_of(kind, target);
    let seen: Vec<Value> = s
        .result
        .observations
        .iter()
        .filter_map(|o| match &o.kind {
            chemifacta_lab::ObservationKind::Electro(view) => {
                Some(json!({"vessel": o.vessel, "view": view}))
            }
            _ => None,
        })
        .collect();
    json!({
        "action": op_action(&s.operation),
        "target": target,
        "tag": tag,
        "number": number,
        "readings": s.result.measurements.iter().map(reading_json).collect::<Vec<_>>(),
        "seen": seen,
        "ending": ending(s),
        "verdict": analysed_verdict(all, at),
    })
}

/// The characteristic curve of the most recently read wedge-exposed sheet:
/// the known exposure of each step (light, time, wedge) against the densities
/// read from it.
fn curve(all: &[RecordedStep]) -> Value {
    let Ok(p) = chemifacta_core::photo::params::params() else {
        return Value::Null;
    };
    let Some(sheet) = all.iter().rev().find_map(|s| match &s.operation {
        Operation::ReadPhotoDensity { sheet, .. } => Some(sheet.as_str()),
        _ => None,
    }) else {
        return Value::Null;
    };
    let mut exposure = None;
    let mut readings: Vec<Option<f64>> = vec![None; p.sheet.zones];
    for s in all {
        match &s.operation {
            Operation::ExposePhotoSheet {
                sheet: id,
                light,
                duration_s,
                wedge,
            } if id == sheet => {
                exposure = wedge
                    .then(|| light.illuminance_lx(p).ok())
                    .flatten()
                    .map(|lx| lx * duration_s);
            }
            Operation::ReadPhotoDensity { sheet: id, zone } if id == sheet => {
                if let (Some(slot), Some(m)) =
                    (readings.get_mut(*zone), s.result.measurements.first())
                {
                    *slot = Some(m.value);
                }
            }
            _ => {}
        }
    }
    let Some(e0) = exposure else {
        return Value::Null;
    };
    let points: Vec<(f64, f64)> = readings
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(i, d)| Some((e0.log10() - p.sheet.wedge_density_step * i as f64, (*d)?)))
        .collect();
    match chemifacta_core::photo::sheet::characteristic_curve(&points) {
        Some(fit) => {
            json!({"sheet": sheet, "dry_plate": tag_of(Kind::Photo, sheet).0 == "dryplate",
            "fog": fit.fog, "d_max": fit.d_max,
            "gamma": fit.gamma, "speed_log_e": fit.speed_log_e, "points": points})
        }
        None => Value::Null,
    }
}

/// Containers and cells on the bench (IDs, tags and materials; amounts as the
/// balance shows them), plus the latest readings and observations. Never
/// compositions or concentrations.
fn public_state(kind: Kind, file: &AdvFile, lab: Option<&Lab>) -> Value {
    const MAX_SHOWN_BATCHES: usize = 3;
    let Some(lab) = lab else {
        return json!({"ok": true, "bench": null, "claim": file.claim});
    };
    let all = &steps_of(file)[..];
    let calibrated: serde_json::Map<String, Value> = lab
        .state()
        .instruments
        .iter()
        .map(|(id, i)| (id.clone(), json!(i.calibration == Calibration::Calibrated)))
        .collect();
    let batches: Vec<Value> = file
        .works
        .iter()
        .enumerate()
        .rev()
        .take(MAX_SHOWN_BATCHES)
        .filter_map(|(index, w)| {
            let slice = all.get(w.start..w.end)?;
            Some(
                json!({"batch_index": index, "batch_count": file.works.len(),
                "action": w.action,
                "entries": (w.start..w.start + slice.len())
                    .map(|at| entry(kind, all, at))
                    .collect::<Vec<_>>()}),
            )
        })
        .collect();
    let mut bench = json!({
        "elapsed_s": lab.state().elapsed_s,
        "lots": lots_view(kind, lab, all),
        "cells": cells_view(kind, lab),
        "calibrated": calibrated,
        "batches": batches,
    });
    if kind == Kind::Photo {
        bench["curve"] = curve(all);
    }
    json!({"ok": true, "claim": file.claim, "bench": bench})
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    if input.len() > 64 * 1024 {
        return Err(Fail::Code("invalid_setting"));
    }
    let parsed: Vec<Step> =
        serde_json::from_str(input).map_err(|_| Fail::Code("invalid_setting"))?;
    if parsed.is_empty() || parsed.len() > 32 {
        return Err(Fail::Code("invalid_setting"));
    }
    Ok(parsed)
}

fn work_on(
    kind: Kind,
    mut file: AdvFile,
    mut live_lab: Option<Lab>,
    steps: &[Step],
) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let start = steps_of(&file).len();
    gain_dry_plate_work(kind, &mut file, &mut live_lab, steps)?;
    let action = draft_action(steps);
    let batch = file.works.len();
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(kind, &mut file, &mut live_lab, step)?;
        let end = steps_of(&file).len();
        if file.works.len() == batch {
            file.works.push(WorkBatch {
                start,
                end,
                action: action.to_owned(),
            });
        } else {
            file.works[batch].end = end;
        }
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

/// FIX5: what a component is, whatever its amount.
fn constituent(component: &Component) -> (u8, String) {
    match component {
        Component::Phase { species, .. } => (0, format!("{species:?}")),
        Component::Chemical {
            record,
            formula,
            phase,
            ..
        } => (1, format!("{record} {formula} {phase}")),
        Component::Matrix { record, .. } => (2, record.clone()),
        Component::Unresolved { record, .. } => (3, record.clone()),
    }
}

/// FIX5: whether the bench's model handles the lot: one of the bench's own
/// supplies is of the same material and holds every constituent of the lot
/// [simplification: a lot the model could also take may be refused].
fn handles(kind: Kind, lot: &Lot) -> Result<bool, Fail> {
    let supplies = kind.lab(1).map_err(reason)?;
    Ok(supplies
        .state()
        .lots
        .iter()
        .filter(|(id, _)| kind != Kind::Provisions || id.starts_with("pv-"))
        .any(|(_, supply)| {
            supply.material == lot.material
                && lot.components.iter().all(|c| {
                    supply
                        .components
                        .iter()
                        .any(|s| constituent(s) == constituent(c))
                })
        }))
}

/// One side of a transfer: the bench, its archive and its live state.
type Side<'a> = (Kind, &'a mut AdvFile, &'a mut Option<Lab>);

/// FIX5: the archives of both benches before and after the whole lot `id` is
/// carried from the first to the second.
struct Carried {
    before: String,
    after: String,
    peer_before: String,
    peer_after: String,
}

/// Neither bench is changed beyond being opened. Only what the bench made or
/// took in is carried: the supply jars stay where they are.
fn carry(from: Side<'_>, to: Side<'_>, id: &str) -> Result<Carried, Fail> {
    let (from_kind, from_file, from_lab) = from;
    let (to_kind, to_file, to_lab) = to;
    if from_kind == to_kind || tag_of(from_kind, id).1 == 0 {
        return Err(Fail::Code("invalid_setting"));
    }
    let lot = ensure_lab(from_kind, from_file, from_lab)?
        .state()
        .lots
        .get(id)
        .cloned()
        .ok_or(Fail::Code("short"))?;
    if !handles(to_kind, &lot)? {
        return Err(Fail::Code("unsupported"));
    }
    ensure_lab(to_kind, to_file, to_lab)?;
    // The bench the lot leaves shows the work as a result group (and writes
    // its record); the other one just holds the lot, as one from the warehouse.
    let done = |kind: Kind, file: &AdvFile, lab: &Option<Lab>, op: Operation, shown: bool| {
        let (mut file, mut lab) = (file.clone(), lab.clone());
        let start = steps_of(&file).len();
        execute_on(kind, &mut file, &mut lab, op)?;
        if shown {
            file.works.push(WorkBatch {
                start,
                end: steps_of(&file).len(),
                action: "bench_transfer".to_owned(),
            });
        }
        serde_json::to_string(&file).map_err(|e| Fail::Other(e.to_string()))
    };
    let into = new_id(to_kind, to_file, "moved");
    Ok(Carried {
        before: serde_json::to_string(from_file).map_err(reason)?,
        peer_before: serde_json::to_string(to_file).map_err(reason)?,
        after: done(
            from_kind,
            from_file,
            from_lab,
            Operation::HandOverLot {
                from: id.to_owned(),
            },
            true,
        )?,
        peer_after: done(
            to_kind,
            to_file,
            to_lab,
            Operation::ReceiveLot { to: into, lot },
            false,
        )?,
    })
}

fn restore(kind: Kind, input: &str) -> Result<(AdvFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("bench archive too large".to_string().into());
    }
    let file: AdvFile = serde_json::from_str(input).map_err(reason)?;
    let length = steps_of(&file).len();
    if file.serial > i64::MAX as u64 || file.works.iter().any(|w| w.start > w.end || w.end > length)
    {
        return Err("invalid bench archive".to_string().into());
    }
    let lab = file
        .experiment
        .as_ref()
        .map(Lab::replay)
        .transpose()
        .map_err(reason)?;
    // The archive must be this bench's, not another bench's valid record.
    // The photographic panel also holds the ADV1c bench of older saves.
    let version = |lab: &Lab| lab.record().manifest.model_version;
    let own = |found: String| -> Result<bool, Fail> {
        Ok(found == version(&kind.lab(1).map_err(reason)?)
            || (kind == Kind::Photo
                && found == version(&chemifacta_lab::photo::photo_lab(1).map_err(reason)?)))
    };
    if let Some(lab) = &lab
        && !own(version(lab))?
    {
        return Err("bench archive of another bench".to_string().into());
    }
    if let Some(earlier) = &file.earlier {
        let earlier = Lab::replay(earlier).map_err(reason)?;
        if kind != Kind::Photo || !own(version(&earlier))? {
            return Err("bench archive of another bench".to_string().into());
        }
    }
    Ok((file, lab))
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    let refused = |code: &str, window: Option<(f64, f64)>| {
        let mut error = json!({
            "kind": "adv_bench",
            "code": code,
            "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")
        });
        if let Some((low, high)) = window {
            error["low_c"] = json!(low);
            error["high_c"] = json!(high);
        }
        dictionary(json!({"ok": false, "error": error}))
    };
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(code)) => refused(code, None),
        Err(Fail::Window(code, low, high)) => refused(code, Some((low, high))),
        Err(Fail::Other(message)) => {
            dictionary(json!({"ok": false, "error": {"kind": "other", "message": message}}))
        }
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct AdvBenchSession {
    kind: Kind,
    file: AdvFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for AdvBenchSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            kind: Kind::default(),
            file: AdvFile::default(),
            live_lab: None,
            work: None,
            estimates: Tickets::default(),
            base,
        }
    }
}

impl AdvBenchSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        ensure_lab(self.kind, &mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn state_value(&self) -> Value {
        public_state(self.kind, &self.file, self.live_lab.as_ref())
    }
}

#[godot_api]
impl AdvBenchSession {
    /// Choose the bench (`lead-acid`, `dry-cell`, `nickel`, `photo`,
    /// `silicon`, `cuprous`, `provisions`); a fresh, empty session only.
    #[func]
    fn configure(&mut self, key: GString) -> bool {
        let key = key.to_string();
        match Kind::ALL.into_iter().find(|k| k.key() == key) {
            Some(kind) if self.file.experiment.is_none() => {
                self.kind = kind;
                true
            }
            _ => false,
        }
    }

    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// RT1: carry out `steps_json` on a copy of the bench: `{"before", "stages"}`
    /// for the research queue, or the first refusal. The bench itself is unchanged.
    #[func]
    fn work_now(&mut self, steps_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let steps = parse_steps(&steps_json.to_string())?;
            let (before, stages) =
                work_on(self.kind, self.file.clone(), self.live_lab.clone(), &steps)?;
            Ok(json!({"ok": true, "before": before, "stages": stages}))
        })())
    }

    /// UI3: `work_now` off the main thread (`action` is `steps`, `args` the
    /// steps' JSON). `poll_work` returns what `work_now` returns.
    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, _days: i64) -> VarDictionary {
        if self.work.is_some() {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into(),
            )));
        }
        let steps = (|| {
            if action != "steps" {
                return Err(Fail::Code("invalid_setting"));
            }
            self.ensure()?;
            let args = crate::background::Arguments::read(&args)?;
            parse_steps(&args.text(0)?)
        })();
        let steps = match steps {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let (kind, file, live_lab) = (self.kind, self.file.clone(), self.live_lab.clone());
        match Work::spawn("panel", move || work_on(kind, file, live_lab, &steps)) {
            Ok(work) => {
                self.work = Some(work);
                dictionary(json!({"ok": true}))
            }
            Err(e) => respond(Err(Fail::Other(e))),
        }
    }

    #[func]
    fn poll_work(&mut self) -> VarDictionary {
        let Some(work) = self.work.as_mut() else {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_WORKER_MISSING").into(),
            )));
        };
        match work.poll() {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                self.work = None;
                respond(result.map_err(Fail::Other).and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    /// `work_now` for an estimate, off the main thread.
    #[func]
    fn start_estimate(&mut self, steps_json: GString) -> VarDictionary {
        let steps = match self
            .ensure()
            .and_then(|()| parse_steps(&steps_json.to_string()))
        {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let (kind, file, live_lab) = (self.kind, self.file.clone(), self.live_lab.clone());
        match Work::spawn("estimate", move || work_on(kind, file, live_lab, &steps)) {
            Ok(work) => dictionary(json!({"ok": true, "ticket": self.estimates.insert(work)})),
            Err(e) => respond(Err(Fail::Other(e))),
        }
    }

    #[func]
    fn poll_estimate(&mut self, ticket: i64) -> VarDictionary {
        match self.estimates.poll(ticket) {
            None => dictionary(json!({"ok": true, "pending": true})),
            Some(result) => {
                respond(result.map_err(Fail::Other).and_then(|r| r).map(
                    |(before, stages)| json!({"ok": true, "before": before, "stages": stages}),
                ))
            }
        }
    }

    #[func]
    fn discard_estimate(&mut self, ticket: i64) {
        self.estimates.discard(ticket);
    }

    /// FIX5「ほかの実験台へ移す」: both benches' archives before and after the
    /// lot `id` goes from this bench to `destination`: `{"before", "stages",
    /// "peer_panel", "peer_before", "peer_after"}`, or the refusal. Neither
    /// bench is changed.
    #[func]
    fn transfer_now(&mut self, id: GString, mut destination: Gd<AdvBenchSession>) -> VarDictionary {
        if destination.instance_id() == self.base().instance_id() {
            return respond(Err(Fail::Code("invalid_setting")));
        }
        respond((|| {
            let mut peer = destination.bind_mut();
            let peer = &mut *peer;
            let carried = carry(
                (self.kind, &mut self.file, &mut self.live_lab),
                (peer.kind, &mut peer.file, &mut peer.live_lab),
                &id.to_string(),
            )?;
            Ok(
                json!({"ok": true, "before": carried.before, "stages": [carried.after],
                "peer_panel": peer.kind.key(), "peer_before": carried.peer_before,
                "peer_after": carried.peer_after}),
            )
        })())
    }

    /// 「調査の試料を持ち込む」: a reported land sample of the bench's ore.
    /// Refusals as the metallurgy bench's; a sample of another rock stays in
    /// the survey's keeping (`unsupported`).
    #[func]
    fn receive_survey_sample(
        &mut self,
        mut world: Gd<crate::world_session::WorldSession>,
        survey_id: i64,
    ) -> VarDictionary {
        respond((|| {
            let ore = self.kind.ore_material().ok_or(Fail::Code("unsupported"))?;
            let id = u64::try_from(survey_id).map_err(|_| Fail::Code("not_reported"))?;
            let lot = world.bind().bench_sample_lot(id).map_err(Fail::Code)?;
            if lot.material != ore {
                return Err(Fail::Code("unsupported"));
            }
            self.ensure()?;
            let to = new_id(self.kind, &self.file, "field");
            execute_on(
                self.kind,
                &mut self.file,
                &mut self.live_lab,
                Operation::ReceiveLot {
                    to: to.clone(),
                    lot,
                },
            )?;
            world.bind_mut().mark_sample_transferred(id)?;
            let mut out = self.state_value();
            out["lot"] = json!(to);
            Ok(out)
        })())
    }

    /// RES2 「ほかの地域の試料を受け取る」: survey `survey_id` of region
    /// `region` (2..) that has reached the central laboratory. Refusals as
    /// `receive_survey_sample`'s plus `at_station` and `in_transit`.
    #[func]
    fn receive_remote_sample(
        &mut self,
        mut economy: Gd<crate::economy_session::EconomySession>,
        region: i64,
        survey_id: i64,
    ) -> VarDictionary {
        respond((|| {
            let ore = self.kind.ore_material().ok_or(Fail::Code("unsupported"))?;
            let lot = economy
                .bind()
                .remote_sample_lot(region, survey_id)
                .map_err(Fail::Code)?;
            if lot.material != ore {
                return Err(Fail::Code("unsupported"));
            }
            self.ensure()?;
            let to = new_id(self.kind, &self.file, "field");
            execute_on(
                self.kind,
                &mut self.file,
                &mut self.live_lab,
                Operation::ReceiveLot {
                    to: to.clone(),
                    lot,
                },
            )?;
            economy
                .bind_mut()
                .mark_remote_sample_transferred(region, survey_id)?;
            let mut out = self.state_value();
            out["lot"] = json!(to);
            Ok(out)
        })())
    }

    /// 「倉庫から鉱石を持ち込む」: `grams` of the warehouse lot `key` of region
    /// `region` go to the bench (they leave the regional account here).
    #[func]
    fn receive_warehouse_lot(
        &mut self,
        mut economy: Gd<crate::economy_session::EconomySession>,
        world: Gd<crate::world_session::WorldSession>,
        region: i64,
        key: GString,
        grams: f64,
    ) -> VarDictionary {
        respond((|| {
            let ore = self.kind.ore_material().ok_or(Fail::Code("unsupported"))?;
            if !(grams.is_finite() && grams > 0.0 && grams < 1e9) {
                return Err(Fail::Code("invalid_setting"));
            }
            self.ensure()?;
            let micrograms = (grams * 1e6).round() as u128;
            let kind = self.kind;
            let to = new_id(kind, &self.file, "received");
            let (file, live) = (&mut self.file, &mut self.live_lab);
            let mut refused = None;
            let issued = economy.bind_mut().issue_warehouse_lot(
                world,
                region,
                &key.to_string(),
                micrograms,
                |lot| {
                    let result = if lot.material == ore {
                        execute_on(
                            kind,
                            file,
                            live,
                            Operation::ReceiveLot {
                                to: to.clone(),
                                lot,
                            },
                        )
                    } else {
                        Err(Fail::Code("unsupported"))
                    };
                    result.map_err(|e| {
                        refused = Some(e);
                        "bench refused the lot".into()
                    })
                },
            );
            if let Some(e) = refused {
                return Err(e);
            }
            issued.map_err(|m| {
                if m.contains("exceeds") || m.contains("no such") {
                    Fail::Code("short")
                } else {
                    Fail::Other(m)
                }
            })?;
            let mut out = self.state_value();
            out["lot"] = json!(to);
            Ok(out)
        })())
    }

    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| Fail::Code("invalid_setting"))?;
            self.file.claim = (id > 0).then_some(id);
            Ok(self.state_value())
        })())
    }

    #[func]
    fn export_json(&self) -> GString {
        GString::from(&serde_json::to_string(&self.file).unwrap_or_default())
    }

    #[func]
    fn restore_json(
        &mut self,
        input: GString,
        _notebook: Gd<crate::notebook_session::NotebookSession>,
    ) -> VarDictionary {
        respond((|| {
            let (file, lab) = restore(self.kind, &input.to_string())?;
            self.work = None;
            self.estimates = Tickets::default();
            self.live_lab = lab;
            self.file = file;
            Ok(self.state_value())
        })())
    }
}

#[cfg(test)]
mod tests;
