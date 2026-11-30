//! ORG1d boundary of the dyeing bench (the 「染色」 side of the organic
//! screen, ORG1d-2): cut samples of the same wool and cotton cloth; oil,
//! mordant, dye and soap them by the old recipes; test pieces for light,
//! washing and rubbing; look at cloths and baths (docs/core/ORG1d-1.md).
//!
//! Returns numbers, codes, container IDs, what was done, what is seen and
//! what the old books say, and measured reference values with their papers,
//! never a lot's composition. A colour number is only a reference from a
//! paper, under its own conditions, never the result of the player's recipe;
//! `swatch` marks the only ones that may be drawn as a colour. The complete
//! laboratory record stays in this backend archive and is replay-validated on
//! restore. Experiments are requested as research work (RT1): `work_now` /
//! `start_work` run a list of steps on a replay copy and return exports
//! before and after each step.

use chemifacta_core::{
    dyeing::{
        ClothSample, Dyestuff, Fibre, Mordant, Reagent,
        data::{self, LimeBase},
        view,
    },
    ledger::Ledger,
    organic::OrganicLot,
};
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation,
    RecordedStep,
    dyeing::{self, COTTON_STOCK, WASTE, WOOL_STOCK, operation_seconds, refusal_code},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

/// Works whose results the screen shows.
const MAXIMUM_SHOWN_BATCHES: usize = 3;

/// One delivered or immediate work: the record's steps `start..end` and its
/// name's key.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DyeingFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// The research notebook's claim the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
}

/// One step of the dyeing panel's work (the screen sends a JSON array).
/// `cloth` is a sample's ID or `auto:cloth` (the newest cut sample, also one
/// cut earlier in the same work). Percentages are on weight of fibre, except
/// `lime_percent`, which is on the recipe's `lime_base`.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    Cut {
        fibre: String,
        grams: f64,
    },
    Oil {
        cloth: String,
    },
    Mordant {
        cloth: String,
        mordant: String,
        mordant_percent: f64,
        #[serde(default)]
        tartar_percent: f64,
    },
    Dye {
        cloth: String,
        dyestuff: String,
        percent: f64,
        #[serde(default)]
        lime_percent: f64,
        #[serde(default)]
        low_temperature: bool,
    },
    /// Brighten, soap or clear, as the cloth's recipe says.
    Soap {
        cloth: String,
    },
    LightTest {
        cloth: String,
        grams: f64,
        weeks: u32,
    },
    WashingTest {
        cloth: String,
        grams: f64,
    },
    RubbingTest {
        cloth: String,
        grams: f64,
    },
    Observe {
        target: String,
    },
}

/// A refusal the screen words (`code`), or an internal problem.
#[derive(Debug)]
enum Fail {
    Code(String),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

fn code(c: &str) -> Fail {
    Fail::Code(c.to_owned())
}

type Work = crate::background::Background<Result<(String, Vec<String>), Fail>>;

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct DyeingSession {
    file: DyeingFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for DyeingSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: DyeingFile::default(),
            live_lab: None,
            work: None,
            estimates: crate::background::Tickets::default(),
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn elements() -> &'static chemifacta_core::element::ElementTable {
    static E: OnceLock<chemifacta_core::element::ElementTable> = OnceLock::new();
    E.get_or_init(|| chemifacta_core::element::ElementTable::builtin().expect("element table"))
}

fn classify(error: LabError) -> Fail {
    match refusal_code(&error) {
        Some(c) => code(c),
        None => Fail::Other(error.to_string()),
    }
}

fn steps(file: &DyeingFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// A new container `dyeing-<tag>-<n>-<k>`: `n` the 1-based step index, `k`
/// the count of containers of the tag made so far, so the screen and the
/// research notebook number them alike.
fn new_id(file: &DyeingFile, tag: &str) -> String {
    let made: BTreeSet<&str> = steps(file)
        .iter()
        .filter_map(|s| made_container(&s.operation))
        .flatten()
        .filter(|id| tag_of(id) == tag)
        .collect();
    format!("dyeing-{tag}-{}-{}", steps(file).len() + 1, made.len() + 1)
}

/// The containers an operation makes.
fn made_container(op: &Operation) -> Option<Vec<&str>> {
    Some(match op {
        Operation::CutCloth { to, .. } => vec![to],
        Operation::OilCloth { spent, .. }
        | Operation::MordantCloth { spent, .. }
        | Operation::DyeCloth { spent, .. }
        | Operation::SoapCloth { spent, .. } => vec![spent],
        Operation::TestLightFastness { piece, .. }
        | Operation::TestWashingFastness { piece, .. }
        | Operation::TestRubbingFastness { piece, .. } => vec![piece],
        _ => return None,
    })
}

/// The container's role.
fn tag_of(id: &str) -> &str {
    match id {
        WOOL_STOCK => "wool_stock",
        COTTON_STOCK => "cotton_stock",
        WASTE => "waste",
        _ => {
            if let Some(r) = Reagent::ALL.iter().find(|r| r.stock_id() == id) {
                return reagent_code(*r);
            }
            id.strip_prefix("dyeing-")
                .and_then(|rest| rest.split('-').next())
                .unwrap_or("received")
        }
    }
}

fn reagent_code(r: Reagent) -> &'static str {
    match r {
        Reagent::Water => "water",
        Reagent::Madder => "madder",
        Reagent::AlizarinPaste => "alizarin_paste",
        Reagent::AluminiumSulphate => "aluminium_sulphate",
        Reagent::PotashAlum => "potash_alum",
        Reagent::Tartar => "tartar",
        Reagent::GreenVitriol => "green_vitriol",
        Reagent::LimeAcetate => "lime_acetate",
        Reagent::Chalk => "chalk",
        Reagent::SodaCrystals => "soda_crystals",
        Reagent::SodaAsh => "soda_ash",
        Reagent::OliveOil => "olive_oil",
        Reagent::Soap => "soap",
    }
}

/// `k` of `dyeing-<tag>-<n>-<k>`.
fn number_of(id: &str) -> Option<u32> {
    id.strip_prefix("dyeing-")?.split('-').nth(2)?.parse().ok()
}

fn made_in(id: &str) -> usize {
    id.strip_prefix("dyeing-")
        .and_then(|rest| rest.split('-').nth(1))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// The newest cut sample still on the bench.
fn newest_cloth(lab: &Lab) -> Option<String> {
    lab.state()
        .dye_samples
        .keys()
        .filter(|id| tag_of(id) == "cloth")
        .max_by_key(|id| (made_in(id), (*id).clone()))
        .cloned()
}

fn named(id: &str) -> Value {
    json!({"id": id, "tag": tag_of(id), "number": number_of(id)})
}

fn reading(m: &Measurement) -> Value {
    json!({
        "value": m.value,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
        "calibrated": m.calibration == Calibration::Calibrated,
    })
}

/// The step's kind as the screen names it, and the containers it worked.
fn event_of(op: &Operation) -> Option<(&'static str, Vec<&str>)> {
    Some(match op {
        Operation::CutCloth { to, .. } => ("cut", vec![to]),
        Operation::OilCloth { cloth, spent } => ("oil", vec![cloth, spent]),
        Operation::MordantCloth { cloth, spent, .. } => ("mordant", vec![cloth, spent]),
        Operation::DyeCloth { cloth, spent, .. } => ("dye", vec![cloth, spent]),
        Operation::SoapCloth { cloth, spent } => ("soap", vec![cloth, spent]),
        Operation::TestLightFastness { cloth, piece, .. } => ("light_test", vec![cloth, piece]),
        Operation::TestWashingFastness { cloth, piece, .. } => ("washing_test", vec![cloth, piece]),
        Operation::TestRubbingFastness { cloth, piece, .. } => ("rubbing_test", vec![cloth, piece]),
        Operation::ObserveDye { target } => ("observe", vec![target]),
        Operation::ReceiveDyePaste { .. } => ("receive", vec![Reagent::AlizarinPaste.stock_id()]),
        _ => return None,
    })
}

/// What one work did, in order.
fn batch_view(slice: &[RecordedStep]) -> Value {
    let events: Vec<Value> = slice
        .iter()
        .enumerate()
        .filter_map(|(at, s)| {
            let (kind, containers) = event_of(&s.operation)?;
            let balance = s
                .result
                .measurements
                .iter()
                .find(|m| m.instrument == dyeing::BALANCE)
                .map(|m| {
                    let mut v = reading(m);
                    v["container"] = named(&m.vessel);
                    v
                });
            let seen: Vec<Value> = s
                .result
                .observations
                .iter()
                .filter_map(|o| match &o.kind {
                    ObservationKind::Dye(view) => {
                        let mut v = named(&o.vessel);
                        v["view"] = json!(view);
                        Some(v)
                    }
                    _ => None,
                })
                .collect();
            Some(json!({
                "at": at,
                "kind": kind,
                "containers": containers.into_iter().map(named).collect::<Vec<_>>(),
                "balance": balance,
                "seen": seen,
            }))
        })
        .collect();
    json!({"events": events})
}

/// The newest works' results, newest first.
fn batches_view(file: &DyeingFile) -> Vec<Value> {
    let all = steps(file);
    file.works
        .iter()
        .enumerate()
        .rev()
        .take(MAXIMUM_SHOWN_BATCHES)
        .map(|(index, w)| {
            let start = w.start.min(all.len());
            let end = w.end.clamp(start, all.len());
            let mut view = batch_view(&all[start..end]);
            view["batch_index"] = json!(index);
            view["batch_count"] = json!(file.works.len());
            view["action"] = json!(w.action);
            view
        })
        .collect()
}

/// The measured colours and grades of natural madder on this cloth's fibre,
/// mordant and oiling, each with its paper and conditions (empty: nothing was
/// measured). A tested piece shows the grades of its test. For oiled cloth,
/// `unoiled_papers` names the measurements made without oil, whose values are
/// not shown.
fn references(cloth: &ClothSample) -> Value {
    let (Some(dyeing), Ok(refs)) = (&cloth.dyeing, data::references()) else {
        return Value::Null;
    };
    let paper = |study: &data::Study| {
        let mut v = json!(study);
        if let Some(source) = refs.source(&study.source) {
            v["paper"] = json!(source);
        }
        v["swatch"] = json!(study.swatch_allowed());
        v
    };
    let colours: Vec<Value> = refs
        .colours_for(cloth.fibre, cloth.mordant(), dyeing.dyestuff, cloth.oiled)
        .into_iter()
        .map(|(study, colour)| {
            let mut v = json!(colour);
            v["conditions"] = paper(study);
            let swatch = colour.lab.filter(|_| study.swatch_allowed());
            v["swatch"] = json!(swatch.is_some());
            if let Some(lab) = swatch {
                v["srgb"] = json!(data::lab_to_srgb(lab));
            }
            v
        })
        .collect();
    let grades: Vec<Value> = refs
        .grades_for(cloth.fibre, cloth.mordant(), dyeing.dyestuff, cloth.oiled)
        .into_iter()
        .filter_map(|(study, grade)| {
            let items: Vec<&data::GradeItem> = grade
                .items
                .iter()
                .filter(|i| cloth.test.as_ref().is_none_or(|t| t.test == i.test))
                .collect();
            if items.is_empty() {
                return None;
            }
            let mut v = json!(grade);
            v["items"] = json!(items);
            v["conditions"] = paper(study);
            Some(v)
        })
        .collect();
    let unoiled: Vec<&data::PaperSource> = if cloth.oiled {
        refs.unoiled_papers(cloth.fibre, cloth.mordant(), dyeing.dyestuff)
    } else {
        Vec::new()
    };
    json!({
        "colour_measured": !colours.is_empty(),
        "colours": colours,
        "grades": grades,
        "unoiled_papers": unoiled,
    })
}

fn grams(lot: &OrganicLot, ledger: &Ledger) -> Option<f64> {
    lot.mass_kg(ledger, elements()).ok().map(|kg| kg * 1e3)
}

/// Cloth samples and test pieces, then liquors, then stocks.
fn containers_view(lab: &Lab) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let Ok(ledger) = Ledger::builtin() else {
        return (Vec::new(), Vec::new(), Vec::new());
    };
    let mut cloths = Vec::new();
    let mut stocks = Vec::new();
    for (id, cloth) in &lab.state().dye_samples {
        let mut v = named(id);
        v["grams"] = json!(grams(&cloth.lot, &ledger));
        if id == WOOL_STOCK || id == COTTON_STOCK {
            stocks.push(v);
            continue;
        }
        v["fibre_grams"] = json!(cloth.fibre_kg * 1e3);
        v["view"] = view::cloth_view(cloth).map_or(Value::Null, |c| json!(c));
        v["mordanting"] = cloth.mordanting.map_or(Value::Null, |m| {
            json!({
                "mordant_percent": m.mordant_owf * 100.0,
                "tartar_percent": m.tartar_owf * 100.0,
            })
        });
        v["dyeing"] = cloth.dyeing.as_ref().map_or(Value::Null, |d| {
            json!({
                "recipe": d.recipe,
                "percent": d.dye_owf * 100.0,
                "lime_percent": d.lime_share * 100.0,
                "low_temperature": d.low_temperature,
            })
        });
        v["test"] = cloth.test.as_ref().map_or(Value::Null, |t| json!(t));
        v["references"] = references(cloth);
        cloths.push(v);
    }
    cloths.sort_by_key(|v| v["id"].as_str().map_or(0, made_in));
    let mut liquors = Vec::new();
    for (id, lot) in &lab.state().organic_lots {
        let mut v = named(id);
        v["grams"] = json!(grams(lot, &ledger));
        if Reagent::ALL.iter().any(|r| r.stock_id() == id) {
            stocks.push(v);
        } else {
            liquors.push(v);
        }
    }
    liquors.sort_by_key(|v| v["id"].as_str().map_or(0, made_in));
    (cloths, liquors, stocks)
}

/// The recipes' ranges and the bench's limits, for the controls.
fn limits() -> Value {
    let (Ok(recipes), Ok(settings)) = (data::recipes(), data::settings()) else {
        return Value::Null;
    };
    let percent = |r: [f64; 2]| [r[0] * 100.0, r[1] * 100.0];
    let list: Vec<Value> = recipes
        .recipes
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "fibre": r.fibre,
                "mordant": r.mordant,
                "dyestuff": r.dyestuff,
                "oiled": r.oiled,
                "mordant_percent": percent(r.mordant_owf),
                "tartar_percent": percent(r.tartar_owf),
                "mordant_basis": r.mordant_basis,
                "tartar_basis": r.tartar_basis.unwrap_or(r.mordant_basis),
                "dye_percent": percent(r.dye_owf),
                "dye_basis": r.dye_basis,
                "lime": r.lime,
                "lime_base": r.lime_relative_to.map(|b| match b {
                    LimeBase::Fibre => "fibre",
                    LimeBase::Dyestuff => "dyestuff",
                }),
                "lime_reagent": r.lime_reagent.map(reagent_code),
                "lime_percent": r.lime_owf.map(percent),
                "lime_basis": r.lime_basis,
                "low_temperature": r.low_temperature.is_some(),
                "soaping": r.soaping.as_ref().map(|s| json!({"kind": s.kind})),
            })
        })
        .collect();
    json!({
        "recipes": list,
        "sample_grams": [settings.sample.minimum_kg * 1e3, settings.sample.maximum_kg * 1e3],
        "test_piece_grams": [
            settings.sample.minimum_test_piece_kg * 1e3,
            settings.sample.maximum_test_piece_kg * 1e3,
        ],
        "light_weeks": recipes.light_test.weeks,
    })
}

fn public_state(file: &DyeingFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => {
            let (cloths, liquors, stocks) = containers_view(lab);
            json!({
                "elapsed_s": lab.state().elapsed_s,
                "cloths": cloths,
                "liquors": liquors,
                "stocks": stocks,
                "newest_cloth": newest_cloth(lab),
                "batches": batches_view(file),
            })
        }
    };
    json!({"ok": true, "bench": bench, "limits": limits(), "claim": file.claim})
}

fn lab_of<'a>(file: &mut DyeingFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = dyeing::dyeing_lab(serial).map_err(reason)?;
                file.serial = serial;
                file.experiment = Some(lab.record());
                lab
            }
        };
        *live = Some(lab);
    }
    live.as_mut()
        .ok_or_else(|| Fail::Other("no active laboratory".to_string()))
}

fn execute(file: &mut DyeingFile, live: &mut Option<Lab>, op: Operation) -> Result<(), Fail> {
    let lab = lab_of(file, live)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    Ok(())
}

/// The operation a step asks for on the bench as it is now.
fn operation(file: &DyeingFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    let positive = |x: f64| -> Result<f64, Fail> {
        if x.is_finite() && x > 0.0 {
            Ok(x)
        } else {
            Err(code("input"))
        }
    };
    let share = |x: f64| -> Result<f64, Fail> {
        if x.is_finite() && x >= 0.0 {
            Ok(x / 100.0)
        } else {
            Err(code("input"))
        }
    };
    let target = |id: &str| -> Result<String, Fail> {
        match id {
            "auto:cloth" => newest_cloth(lab).ok_or_else(|| code("no_cloth")),
            "" => Err(code("no_cloth")),
            _ => Ok(id.to_owned()),
        }
    };
    let fibre = |text: &str| match text {
        "wool" => Ok(Fibre::Wool),
        "cotton" => Ok(Fibre::Cotton),
        _ => Err(code("input")),
    };
    let mordant_of = |text: &str| match text {
        "alum" => Ok(Mordant::Alum),
        "iron" => Ok(Mordant::Iron),
        _ => Err(code("input")),
    };
    let dyestuff_of = |text: &str| match text {
        "madder" => Ok(Dyestuff::Madder),
        "alizarin_paste" => Ok(Dyestuff::AlizarinPaste),
        _ => Err(code("input")),
    };
    Ok(match step {
        Step::Cut { fibre: f, grams } => Operation::CutCloth {
            fibre: fibre(f)?,
            to: new_id(file, "cloth"),
            mass_kg: positive(*grams)? * 1e-3,
        },
        Step::Oil { cloth } => Operation::OilCloth {
            cloth: target(cloth)?,
            spent: new_id(file, "oil"),
        },
        Step::Mordant {
            cloth,
            mordant,
            mordant_percent,
            tartar_percent,
        } => Operation::MordantCloth {
            cloth: target(cloth)?,
            mordant: mordant_of(mordant)?,
            mordant_owf: share(*mordant_percent)?,
            tartar_owf: share(*tartar_percent)?,
            spent: new_id(file, "mordant"),
        },
        Step::Dye {
            cloth,
            dyestuff,
            percent,
            lime_percent,
            low_temperature,
        } => Operation::DyeCloth {
            cloth: target(cloth)?,
            dyestuff: dyestuff_of(dyestuff)?,
            dye_owf: share(*percent)?,
            lime_share: share(*lime_percent)?,
            low_temperature: *low_temperature,
            spent: new_id(file, "bath"),
        },
        Step::Soap { cloth } => Operation::SoapCloth {
            cloth: target(cloth)?,
            spent: new_id(file, "soap"),
        },
        Step::LightTest {
            cloth,
            grams,
            weeks,
        } => Operation::TestLightFastness {
            cloth: target(cloth)?,
            piece: new_id(file, "piece"),
            piece_kg: positive(*grams)? * 1e-3,
            weeks: *weeks,
        },
        Step::WashingTest { cloth, grams } => Operation::TestWashingFastness {
            cloth: target(cloth)?,
            piece: new_id(file, "piece"),
            piece_kg: positive(*grams)? * 1e-3,
        },
        Step::RubbingTest { cloth, grams } => Operation::TestRubbingFastness {
            cloth: target(cloth)?,
            piece: new_id(file, "piece"),
            piece_kg: positive(*grams)? * 1e-3,
        },
        Step::Observe { target: id } => Operation::ObserveDye {
            target: target(id)?,
        },
    })
}

fn run_step(file: &mut DyeingFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    lab_of(file, live)?;
    let lab = live
        .as_ref()
        .ok_or_else(|| Fail::Other("no active laboratory".to_string()))?;
    let op = operation(file, lab, step)?;
    execute(file, live, op)
}

/// The name key of a work: its main step (a dyeing, else a test, a mordant,
/// the oiling, a soaping, a cut, looking).
fn work_action(steps: &[Step]) -> &'static str {
    let rank = |step: &Step| match step {
        Step::Dye { .. } => (0, "dyeing_dye"),
        Step::LightTest { .. } | Step::WashingTest { .. } | Step::RubbingTest { .. } => {
            (1, "dyeing_test")
        }
        Step::Mordant { .. } => (2, "dyeing_mordant"),
        Step::Oil { .. } => (3, "dyeing_oil"),
        Step::Soap { .. } => (4, "dyeing_soap"),
        Step::Cut { .. } => (5, "dyeing_cut"),
        Step::Observe { .. } => (6, "dyeing_observe"),
    };
    steps
        .iter()
        .map(rank)
        .min_by_key(|(r, _)| *r)
        .map_or("dyeing_observe", |(_, key)| key)
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    let refused = || code("input");
    if input.len() > 64 * 1024 {
        return Err(refused());
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| refused())?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(refused());
    }
    Ok(steps)
}

fn work_on(mut file: DyeingFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live = None;
    lab_of(&mut file, &mut live)?;
    let start = self::steps(&file).len();
    let batch = file.works.len();
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        let end = self::steps(&file).len();
        match file.works.get_mut(batch) {
            Some(work) => work.end = end,
            None => file.works.push(WorkBatch {
                start,
                end,
                action: work_action(steps).to_owned(),
            }),
        }
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

/// ORG1f: take a works' paste onto the bench of `file`; the archive and the
/// live bench change only if the bench takes it.
fn receive_into(
    file: &mut DyeingFile,
    live: &mut Option<Lab>,
    alizarin_mol: f64,
    water_mol: f64,
) -> Result<(), Fail> {
    let mut next = file.clone();
    let mut lab = None;
    lab_of(&mut next, &mut lab)?;
    let start = steps(&next).len();
    execute(
        &mut next,
        &mut lab,
        Operation::ReceiveDyePaste {
            alizarin_mol,
            water_mol,
        },
    )?;
    next.works.push(WorkBatch {
        start,
        end: start + 1,
        action: "dyeing_receive".to_owned(),
    });
    *file = next;
    *live = lab;
    Ok(())
}

impl DyeingSession {
    /// A works' paste (called by the economy session while it holds the
    /// world, which changes only if this succeeds): a refusal code or
    /// diagnostic otherwise.
    pub(crate) fn receive_paste(
        &mut self,
        alizarin_mol: f64,
        water_mol: f64,
    ) -> Result<(), String> {
        if self.work.is_some() {
            return Err(crate::translation::source("RUST_PROCESS_ERROR_BUSY").into());
        }
        receive_into(&mut self.file, &mut self.live_lab, alizarin_mol, water_mol).map_err(|e| {
            match e {
                Fail::Code(code) => code,
                Fail::Other(message) => message,
            }
        })
    }

    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn state_value(&self) -> Value {
        public_state(&self.file, self.live_lab.as_ref())
    }

    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.live_lab = lab;
        self.file = file;
        Ok(self.state_value())
    }
}

#[godot_api]
impl DyeingSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the standard dyeing bench.
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// Time one step needs on the bench as it is, s, without running it
    /// (null when the step has no recipe on this cloth).
    #[func]
    fn step_seconds(&mut self, step_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let step: Step =
                serde_json::from_str(&step_json.to_string()).map_err(|_| code("input"))?;
            let lab = self
                .live_lab
                .as_ref()
                .ok_or_else(|| Fail::Other("no active laboratory".to_string()))?;
            let op = operation(&self.file, lab, &step)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(lab.state(), &op)}))
        })())
    }

    /// RT1: carry out `steps_json` on a replay copy of the bench.
    #[func]
    fn work_now(&mut self, steps_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let steps = parse_steps(&steps_json.to_string())?;
            let (before, stages) = work_on(self.file.clone(), &steps)?;
            Ok(json!({"ok": true, "before": before, "stages": stages}))
        })())
    }

    /// UI3: `work_now` off the main thread (`action` is `steps`).
    #[func]
    fn start_work(&mut self, action: GString, args: VarArray, _days: i64) -> VarDictionary {
        if self.work.is_some() {
            return respond(Err(Fail::Other(
                crate::translation::source("RUST_PROCESS_ERROR_BUSY").into(),
            )));
        }
        let steps = (|| {
            if action != "steps" {
                return Err(code("input"));
            }
            self.ensure()?;
            let args = crate::background::Arguments::read(&args)?;
            parse_steps(&args.text(0)?)
        })();
        let steps = match steps {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let file = self.file.clone();
        match Work::spawn("panel", move || work_on(file, &steps)) {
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

    /// UI3: `work_now` for an estimate, off the main thread.
    #[func]
    fn start_estimate(&mut self, steps_json: GString) -> VarDictionary {
        let steps = match self
            .ensure()
            .and_then(|()| parse_steps(&steps_json.to_string()))
        {
            Ok(steps) => steps,
            Err(e) => return respond(Err(e)),
        };
        let file = self.file.clone();
        match Work::spawn("estimate", move || work_on(file, &steps)) {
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

    /// The notebook claim the 「研究ノート」 column works on (`0`: none).
    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| code("input"))?;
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
        respond(self.restore(&input.to_string()))
    }
}

/// Read an archive: the record is replayed step by step.
fn restore(input: &str) -> Result<(DyeingFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("dyeing archive too large".to_string().into());
    }
    let file: DyeingFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid dyeing archive".to_string().into());
    }
    let lab = file
        .experiment
        .as_ref()
        .map(Lab::replay)
        .transpose()
        .map_err(reason)?;
    Ok((file, lab))
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(code)) => dictionary(json!({
            "ok": false,
            "error": {
                "kind": "dyeing",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("ORG1d diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "Dyeing",
                    "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
                }
            }))
        }
    }
}

fn dictionary(value: Value) -> VarDictionary {
    crate::lab_session::dictionary(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps_of(value: Value) -> Vec<Step> {
        parse_steps(&value.to_string()).unwrap()
    }

    fn work(file: &DyeingFile, steps: Value) -> Result<DyeingFile, Fail> {
        let (_, stages) = work_on(file.clone(), &steps_of(steps))?;
        Ok(serde_json::from_str(stages.last().unwrap()).unwrap())
    }

    fn state(file: &DyeingFile) -> Value {
        let (file, lab) = restore(&serde_json::to_string(file).unwrap()).unwrap();
        public_state(&file, lab.as_ref())
    }

    fn cloth<'a>(state: &'a Value, id: &str) -> &'a Value {
        state["bench"]["cloths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == json!(id))
            .unwrap()
    }

    #[test]
    fn dyeing_work_shows_what_was_done_seen_and_measured_without_compositions() {
        let file = work(
            &DyeingFile::default(),
            json!([
                {"kind": "cut", "fibre": "wool", "grams": 5},
                {"kind": "mordant", "cloth": "auto:cloth", "mordant": "alum",
                 "mordant_percent": 7, "tartar_percent": 6},
                {"kind": "dye", "cloth": "auto:cloth", "dyestuff": "madder", "percent": 70},
                {"kind": "soap", "cloth": "auto:cloth"},
                {"kind": "washing_test", "cloth": "auto:cloth", "grams": 1},
            ]),
        )
        .unwrap();
        let s = state(&file);
        let bench = &s["bench"];
        let sample = bench["newest_cloth"].as_str().unwrap().to_owned();
        assert_eq!(sample, "dyeing-cloth-1-1");
        let c = cloth(&s, &sample);
        assert_eq!(c["view"]["shade"]["shade"], "brownish_red");
        assert_eq!(c["view"]["shade"]["brightened"], true);
        assert_eq!(c["dyeing"]["percent"], 70.0);
        // Wool with alum and natural madder: measured references from two
        // kinds of papers, only the D65 / 10 degree one as a swatch.
        assert_eq!(c["references"]["colour_measured"], true);
        let colours = c["references"]["colours"].as_array().unwrap();
        assert!(colours.iter().any(|x| x["swatch"] == true));
        assert!(colours.iter().any(|x| x["swatch"] == false));
        assert!(colours.iter().all(|x| {
            x["conditions"]["paper"]["licence"]
                .as_str()
                .unwrap()
                .starts_with("CC BY")
        }));
        let piece = bench["cloths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["tag"] == "piece")
            .unwrap();
        assert_eq!(piece["number"], 1);
        assert_eq!(piece["test"]["test"], "washing");
        let grades = piece["references"]["grades"].as_array().unwrap();
        assert!(grades.iter().all(|g| {
            g["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|i| i["test"] == "washing")
        }));
        let events = bench["batches"][0]["events"].as_array().unwrap();
        let kinds: Vec<&str> = events.iter().map(|e| e["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["cut", "mordant", "dye", "soap", "washing_test"]);
        assert_eq!(bench["batches"][0]["action"], "dyeing_dye");
        let text = s.to_string();
        for hidden in [
            "substance.",
            "species.",
            "reagent:",
            "fixed:",
            "madder_root_matter",
        ] {
            assert!(!text.contains(hidden), "{hidden}");
        }
        // The synthetic paste: no colour numbers at all.
        let paste = work(
            &file,
            json!([
                {"kind": "cut", "fibre": "wool", "grams": 2},
                {"kind": "mordant", "cloth": "auto:cloth", "mordant": "alum",
                 "mordant_percent": 8, "tartar_percent": 7},
                {"kind": "dye", "cloth": "auto:cloth", "dyestuff": "alizarin_paste",
                 "percent": 10, "lime_percent": 4.5},
            ]),
        )
        .unwrap();
        let s = state(&paste);
        let sample = s["bench"]["newest_cloth"].as_str().unwrap().to_owned();
        let c = cloth(&s, &sample);
        assert_eq!(c["references"]["colour_measured"], false);
        assert_eq!(c["references"]["colours"].as_array().unwrap().len(), 0);
        assert_eq!(c["view"]["shade"]["shade"], "very_bluish_red");
    }

    #[test]
    fn a_turkey_red_gets_no_value_measured_without_oil() {
        let file = work(
            &DyeingFile::default(),
            json!([
                {"kind": "cut", "fibre": "cotton", "grams": 5},
                {"kind": "dye", "cloth": "auto:cloth", "dyestuff": "madder", "percent": 70},
                {"kind": "cut", "fibre": "cotton", "grams": 5},
                {"kind": "oil", "cloth": "auto:cloth"},
                {"kind": "mordant", "cloth": "auto:cloth", "mordant": "alum",
                 "mordant_percent": 20},
                {"kind": "dye", "cloth": "auto:cloth", "dyestuff": "madder",
                 "percent": 80, "lime_percent": 1.5},
                {"kind": "soap", "cloth": "auto:cloth"},
            ]),
        )
        .unwrap();
        let s = state(&file);
        let cloths: Vec<&Value> = s["bench"]["cloths"].as_array().unwrap().iter().collect();
        // Direct cotton: Cai's measurement, drawn as a colour.
        let direct = &cloths[0]["references"];
        assert_eq!(direct["colour_measured"], true);
        assert_eq!(direct["colours"][0]["swatch"], true);
        assert!(direct["colours"][0]["srgb"].as_array().unwrap().len() == 3);
        assert_eq!(direct["unoiled_papers"], json!([]));
        // The Turkey red: none of the unoiled alum cotton's values, only the
        // paper that measured it.
        let red = &cloths[1]["references"];
        assert_eq!(cloths[1]["view"]["shade"]["shade"], "turkey_red");
        assert_eq!(red["colour_measured"], false);
        assert_eq!(red["colours"], json!([]));
        assert_eq!(red["grades"], json!([]));
        let named: Vec<&str> = red["unoiled_papers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect();
        assert_eq!(named, ["cai-2021"]);
        assert_eq!(limits()["recipes"][5]["tartar_basis"], "provisional");
        assert_eq!(limits()["recipes"][5]["id"], "wool_iron_alizarin");
    }

    #[test]
    fn limits_refusals_estimates_and_restore() {
        let limits = limits();
        assert_eq!(limits["recipes"].as_array().unwrap().len(), 12);
        assert_eq!(limits["light_weeks"], json!([1, 2, 4]));
        let fails = |steps: Value| match work(&DyeingFile::default(), steps) {
            Err(Fail::Code(c)) => c,
            other => panic!("{other:?}", other = other.map(|_| ())),
        };
        assert_eq!(
            fails(json!([{"kind": "oil", "cloth": "auto:cloth"}])),
            "no_cloth"
        );
        assert_eq!(
            fails(json!([{"kind": "cut", "fibre": "silk", "grams": 5}])),
            "input"
        );
        assert_eq!(
            fails(json!([
                {"kind": "cut", "fibre": "cotton", "grams": 5},
                {"kind": "mordant", "cloth": "auto:cloth", "mordant": "alum", "mordant_percent": 20},
            ])),
            "not_a_recipe"
        );
        assert_eq!(
            fails(json!([
                {"kind": "cut", "fibre": "wool", "grams": 5},
                {"kind": "dye", "cloth": "auto:cloth", "dyestuff": "madder", "percent": 500},
            ])),
            "dye_range"
        );
        // A step's time without running it; none without a recipe.
        let mut file = DyeingFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        let before = serde_json::to_string(&file).unwrap();
        let lab = live.as_ref().unwrap();
        let seconds = |step: Value| {
            let step: Step = serde_json::from_value(step).unwrap();
            operation_seconds(lab.state(), &operation(&file, lab, &step).unwrap())
        };
        assert_eq!(
            seconds(json!({"kind": "cut", "fibre": "wool", "grams": 5})),
            Some(300.0)
        );
        assert_eq!(seconds(json!({"kind": "soap", "cloth": "dye-wool"})), None);
        assert_eq!(serde_json::to_string(&file).unwrap(), before);
        // Restore replays the record and keeps the works.
        let file = work(
            &DyeingFile::default(),
            json!([{"kind": "cut", "fibre": "cotton", "grams": 3}]),
        )
        .unwrap();
        let text = serde_json::to_string(&file).unwrap();
        let (back, lab) = restore(&text).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), text);
        assert_eq!(
            lab.unwrap().state().dye_samples.len(),
            3,
            "two stocks and the sample"
        );
        assert!(restore(&text.replace("\"mass_kg\":0.003", "\"mass_kg\":0.004")).is_err());
    }
}
