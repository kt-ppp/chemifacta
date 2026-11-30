//! POLY1b boundary of the rubber bench: coagulate latex, mill sulphur into
//! the rubber, cure at the measured points, determine the combined sulphur,
//! try swelling and stretching, pour or cut, weigh and look. Works are
//! grouped, the newest three (docs/core/POLY1b.md).
//!
//! Returns numbers, codes, container IDs, ledger material records and what
//! is seen or read, never a lot's composition or a backend result. The
//! complete laboratory record stays in this backend archive and is
//! replay-validated on restore. There is no screen yet: every word the panel
//! will show is TODO and the coordinator's to write.
use chemifacta_core::rubber::data;
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation,
    RecordedStep,
    rubber::{self, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CELSIUS_ZERO_K: f64 = 273.15;
/// Works whose results the screen shows.
const MAXIMUM_SHOWN_BATCHES: usize = 3;

/// Refusals the screen words: the codes of the bench and the core, plus
/// `input` (a step the screen could not have meant).
const CODES: [&str; 19] = [
    "input",
    "short",
    "charge_range",
    "not_latex",
    "not_acid",
    "acid_dose",
    "not_raw_rubber",
    "not_sulphur",
    "not_mix",
    "already_cured",
    "recipe_unmeasured",
    "temperature_unmeasured",
    "time_unmeasured",
    "source_conflict",
    "not_rubber",
    "sample_range",
    "same_container",
    "container_busy",
    "mix_rubber",
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RubberFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// The research notebook's claim the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
}

/// One step of a work (the screen sends a JSON array). A container may be an
/// ID or `auto:<tag>` / `auto:<tag>:<number>`: the newest of that kind, also
/// one made earlier in the same work.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// Pour or cut off `grams` into `to` (a new numbered piece when none).
    Pour {
        from: String,
        #[serde(default)]
        to: Option<String>,
        grams: f64,
    },
    Weigh {
        lot: String,
    },
    /// 「凝固させる」 with the bench's latex and acid.
    Coagulate {
        grams: f64,
        acid_grams: f64,
    },
    /// 「硫黄を練り込む」 with the bench's sulphur.
    Mill {
        rubber: String,
        grams: f64,
        sulphur_grams: f64,
    },
    /// 「加硫する」.
    Cure {
        mix: String,
        temperature_c: f64,
        minutes: f64,
    },
    /// 「結合した硫黄を量る」 (`grams` defaults to one gram).
    /// NOTE2d: 「空試験も行う」: the blank of an analysis step.
    Blank {
        of: Box<Step>,
    },
    Assay {
        lot: String,
        #[serde(default)]
        grams: Option<f64>,
    },
    /// 「ベンゼンに浸す」.
    Swell {
        lot: String,
    },
    /// 「伸ばしてみる」.
    Stretch {
        lot: String,
    },
    /// 「観察する」.
    Observe {
        lot: String,
    },
}

/// A refusal the screen words (`code`), or an internal problem.
#[derive(Debug)]
enum Fail {
    Code(&'static str),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

type Work = crate::background::Background<Result<(String, Vec<String>), Fail>>;

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct RubberLabSession {
    file: RubberFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for RubberLabSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: RubberFile::default(),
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

fn classify(error: LabError) -> Fail {
    let code = match &error {
        LabError::MissingVessel(_) => Some("short"),
        _ => rubber::refusal_code(&error)
            .and_then(|c| CODES.iter().copied().find(|known| *known == c)),
    };
    match code {
        Some(code) => Fail::Code(code),
        None => Fail::Other(error.to_string()),
    }
}

fn steps(file: &RubberFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// The containers the recorded steps made (or poured into).
fn made(file: &RubberFile) -> BTreeSet<&str> {
    steps(file)
        .iter()
        .flat_map(|s| match &s.operation {
            Operation::PourRubber { to, .. }
            | Operation::MillSulphur { to, .. }
            | Operation::AssayCombinedSulphur { extract_to: to, .. } => vec![to.as_str()],
            Operation::CoagulateLatex {
                rubber_to,
                serum_to,
                ..
            } => vec![rubber_to.as_str(), serum_to.as_str()],
            _ => Vec::new(),
        })
        .collect()
}

/// A new container `rubber-<tag>-<step>-<number>`: the 1-based step that
/// makes it, and its number among those of its tag in the order made (the
/// screen and the research notebook name it by this number).
fn new_id(file: &RubberFile, tag: &str) -> String {
    let number = made(file).iter().filter(|c| tag_of(c) == tag).count() + 1;
    format!("rubber-{tag}-{}-{number}", steps(file).len() + 1)
}

/// The container's role: the bench stocks by name, else `<tag>` of
/// `rubber-<tag>-<step>-<number>`.
fn tag_of(id: &str) -> &str {
    match id {
        rubber::LATEX => "latex_stock",
        rubber::ACID => "acid_stock",
        rubber::SULPHUR => "sulphur_stock",
        _ => id
            .strip_prefix("rubber-")
            .and_then(|rest| rest.split('-').next())
            .unwrap_or("received"),
    }
}

/// The step that made a container (0: a stock).
fn made_in(id: &str) -> usize {
    id.split('-')
        .find_map(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

/// The number of a made container (`None`: a stock).
fn number_of(id: &str) -> Option<u32> {
    id.strip_prefix("rubber-")?.split('-').nth(2)?.parse().ok()
}

/// A container by ID, or `auto:<tag>[:<number>]`.
fn target(lab: &Lab, id: &str) -> Result<String, Fail> {
    let Some(wanted) = id.strip_prefix("auto:") else {
        return if id.is_empty() {
            Err(Fail::Code("short"))
        } else {
            Ok(id.to_owned())
        };
    };
    let (tag, number) = match wanted.split_once(':') {
        Some((tag, k)) => (
            tag,
            Some(k.parse::<u32>().map_err(|_| Fail::Code("input"))?),
        ),
        None => (wanted, None),
    };
    lab.state()
        .organic_lots
        .keys()
        .filter(|c| tag_of(c) == tag && number.is_none_or(|k| number_of(c) == Some(k)))
        .max_by_key(|c| (made_in(c), (*c).clone()))
        .cloned()
        .ok_or(Fail::Code("short"))
}

/// The operation a step asks for on the bench as it is now.
fn operation(file: &RubberFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    let kg = |grams: f64| -> Result<f64, Fail> {
        if grams.is_finite() && grams > 0.0 {
            Ok(grams * 1e-3)
        } else {
            Err(Fail::Code("input"))
        }
    };
    Ok(match step {
        Step::Blank { of } => {
            let Step::Assay { lot, grams } = of.as_ref() else {
                return Err(Fail::Code("input"));
            };
            let grams = match grams {
                Some(g) => *g,
                None => data::sourced().map_err(reason)?.para_curve.sample_grams,
            };
            Operation::Blank {
                of: Box::new(Operation::AssayCombinedSulphur {
                    lot: lot.clone(),
                    sample_kg: kg(grams)?,
                    extract_to: "blank".into(),
                }),
            }
        }
        Step::Pour { from, to, grams } => Operation::PourRubber {
            from: target(lab, from)?,
            to: match to.as_deref().filter(|s| !s.is_empty()) {
                Some(to) => target(lab, to)?,
                None => new_id(file, "piece"),
            },
            mass_kg: kg(*grams)?,
        },
        Step::Weigh { lot } => Operation::WeighRubber {
            lot: target(lab, lot)?,
        },
        Step::Coagulate { grams, acid_grams } => Operation::CoagulateLatex {
            latex: rubber::LATEX.into(),
            latex_kg: kg(*grams)?,
            acid: rubber::ACID.into(),
            acid_kg: kg(*acid_grams)?,
            rubber_to: new_id(file, "raw"),
            serum_to: new_id(file, "serum"),
        },
        Step::Mill {
            rubber: raw,
            grams,
            sulphur_grams,
        } => Operation::MillSulphur {
            rubber: target(lab, raw)?,
            rubber_kg: kg(*grams)?,
            sulphur: rubber::SULPHUR.into(),
            sulphur_kg: kg(*sulphur_grams)?,
            to: new_id(file, "mix"),
        },
        Step::Cure {
            mix,
            temperature_c,
            minutes,
        } => {
            if !(temperature_c.is_finite() && minutes.is_finite() && *minutes > 0.0) {
                return Err(Fail::Code("input"));
            }
            Operation::CureRubber {
                mix: target(lab, mix)?,
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                minutes: *minutes,
            }
        }
        Step::Assay { lot, grams } => {
            let grams = match grams {
                Some(g) => *g,
                None => data::sourced().map_err(reason)?.para_curve.sample_grams,
            };
            Operation::AssayCombinedSulphur {
                lot: target(lab, lot)?,
                sample_kg: kg(grams)?,
                extract_to: new_id(file, "extract"),
            }
        }
        Step::Swell { lot } => Operation::SwellRubber {
            lot: target(lab, lot)?,
        },
        Step::Stretch { lot } => Operation::StretchRubber {
            lot: target(lab, lot)?,
        },
        Step::Observe { lot } => Operation::ObserveRubber {
            lot: target(lab, lot)?,
        },
    })
}

/// The kind of a recorded operation and the containers it drew on.
fn kind_of(op: &Operation) -> (&'static str, Vec<&str>) {
    match op {
        Operation::Blank { of } => (kind_of(of).0, Vec::new()),
        Operation::PourRubber { from, .. } => ("pour", vec![from]),
        Operation::WeighRubber { lot } => ("weigh", vec![lot]),
        Operation::CoagulateLatex { latex, acid, .. } => ("coagulate", vec![latex, acid]),
        Operation::MillSulphur {
            rubber, sulphur, ..
        } => ("mill", vec![rubber, sulphur]),
        Operation::CureRubber { mix, .. } => ("cure", vec![mix]),
        Operation::AssayCombinedSulphur { lot, .. } => ("assay", vec![lot]),
        Operation::SwellRubber { lot } => ("swell", vec![lot]),
        Operation::StretchRubber { lot } => ("stretch", vec![lot]),
        Operation::ObserveRubber { lot } => ("observe", vec![lot]),
        _ => ("other", Vec::new()),
    }
}

/// A reading as the research notebook holds it, with the container it names.
fn reading(m: &Measurement) -> Value {
    json!({
        "at": m.vessel,
        "vessel": m.vessel,
        "container": named(&m.vessel),
        "instrument": m.instrument,
        "value": m.value,
        "unit": m.unit,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
        "calibrated": m.calibration == Calibration::Calibrated,
    })
}

fn named(id: &str) -> Value {
    json!({"id": id, "tag": tag_of(id), "number": number_of(id)})
}

/// One step as the screen shows it: what was done, from what, what was read
/// and seen, and a cure's temperature and time as set.
fn step_view(at: usize, s: &RecordedStep) -> Value {
    let (kind, inputs) = kind_of(&s.operation);
    let set = match &s.operation {
        Operation::CureRubber {
            temperature_k,
            minutes,
            ..
        } => json!({
            "temperature_c": ((temperature_k - CELSIUS_ZERO_K) * 1e9).round() / 1e9,
            "minutes": minutes,
        }),
        _ => Value::Null,
    };
    let seen: Vec<Value> = s
        .result
        .observations
        .iter()
        .filter_map(|o| match &o.kind {
            ObservationKind::Rubber(x) => Some(json!({
                "vessel": named(&o.vessel),
                "trial": x.trial,
                "code": x.code,
            })),
            _ => None,
        })
        .collect();
    json!({
        "at": at,
        "kind": kind,
        "inputs": inputs.iter().map(|id| named(id)).collect::<Vec<_>>(),
        "set": set,
        "readings": s.result.measurements.iter().map(reading).collect::<Vec<_>>(),
        "seen": seen,
        "elapsed_s": s.result.time_s,
        "blank": matches!(s.operation, Operation::Blank { .. }),
    })
}

/// The newest works' steps, newest work first.
fn batches_view(file: &RubberFile) -> Vec<Value> {
    let all = steps(file);
    file.works
        .iter()
        .enumerate()
        .rev()
        .take(MAXIMUM_SHOWN_BATCHES)
        .map(|(index, w)| {
            let start = w.start.min(all.len());
            let end = w.end.clamp(start, all.len());
            json!({
                "batch_index": index,
                "batch_count": file.works.len(),
                "action": w.action,
                "steps": all[start..end]
                    .iter()
                    .enumerate()
                    .map(|(at, s)| step_view(at, s))
                    .collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// Containers with their ledger material and the mass in them.
fn lots_view(lab: &Lab) -> Vec<Value> {
    let tables = chemifacta_core::rubber::Tables::builtin().ok();
    lab.state()
        .organic_lots
        .iter()
        .map(|(id, lot)| {
            let mut v = named(id);
            v["material"] = json!(lot.material);
            v["kg"] = json!(tables.as_ref().and_then(|t| t.mass_kg(lot).ok()));
            v
        })
        .collect()
}

/// The conditions a cure was measured at (not their results), without the
/// disputed ones.
fn cure_points() -> Option<Vec<Value>> {
    let sourced = data::sourced().ok()?;
    let curve = &sourced.para_curve;
    let soft = curve.series.iter().flat_map(|s| {
        s.points
            .iter()
            .filter(|p| {
                !curve
                    .conflicts
                    .iter()
                    .any(|c| c[0] == s.temperature_c && c[1] == p[0])
            })
            .map(|p| {
                json!({"sulphur_parts": curve.sulphur_parts,
                    "temperature_c": s.temperature_c, "minutes": p[0]})
            })
    });
    let hard = sourced.ebonite.nodes.iter().map(|n| {
        json!({"sulphur_parts": n.sulphur_parts,
            "temperature_c": n.temperature_c, "minutes": n.hours * 60.0})
    });
    Some(soft.chain(hard).collect())
}

/// Every temperature and time anything was measured at, the disputed ones
/// included (the screen offers them; a disputed one is refused with its
/// reason), sorted.
fn cure_conditions() -> Option<Vec<Value>> {
    let sourced = data::sourced().ok()?;
    let mut conditions: Vec<(f64, f64)> = sourced
        .para_curve
        .series
        .iter()
        .flat_map(|s| s.points.iter().map(|p| (s.temperature_c, p[0])))
        .chain(
            sourced
                .ebonite
                .nodes
                .iter()
                .map(|n| (n.temperature_c, n.hours * 60.0)),
        )
        .collect();
    conditions.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    conditions.dedup();
    Some(
        conditions
            .into_iter()
            .map(|(temperature_c, minutes)| {
                json!({"temperature_c": temperature_c, "minutes": minutes})
            })
            .collect(),
    )
}

/// What the panel needs to set up a step.
fn limits() -> Value {
    let (Ok(s), Ok(sourced), Some(points)) = (data::settings(), data::sourced(), cure_points())
    else {
        return Value::Null;
    };
    json!({
        "latex_charge_g": s.coagulation.latex_charge_range_kg.map(|kg| kg * 1e3),
        "acid_fraction": s.coagulation.acid_fraction_range,
        "mill_charge_g": s.mixing.rubber_charge_range_kg.map(|kg| kg * 1e3),
        "cure_charge_g": s.cure.charge_range_kg.map(|kg| kg * 1e3),
        "cure_points": points,
        "cure_conditions": cure_conditions(),
        "cure_tolerance": {
            "temperature_k": s.cure.temperature_tolerance_k,
            "minutes": s.cure.time_tolerance_minutes,
            "sulphur_parts": s.cure.sulphur_parts_tolerance,
        },
        "assay_sample_g": s.assay.sample_range_kg.map(|kg| kg * 1e3),
        "assay_default_g": sourced.para_curve.sample_grams,
    })
}

fn public_state(file: &RubberFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "lots": lots_view(lab),
            "batches": batches_view(file),
            "next_piece": made(file).iter().filter(|c| tag_of(c) == "piece").count() + 1,
        }),
    };
    json!({"ok": true, "bench": bench, "limits": limits(), "claim": file.claim})
}

fn lab_of<'a>(file: &mut RubberFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = rubber::rubber_lab(serial).map_err(reason)?;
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

fn run_step(file: &mut RubberFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    lab_of(file, live)?;
    let lab = live
        .as_ref()
        .ok_or_else(|| Fail::Other("no active laboratory".to_string()))?;
    let op = operation(file, lab, step)?;
    let lab = lab_of(file, live)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    Ok(())
}

/// The name key of a work: its main step.
fn work_action(steps: &[Step]) -> &'static str {
    fn rank(step: &Step) -> (u8, &'static str) {
        match step {
            Step::Blank { of } => rank(of),
            Step::Cure { .. } => (0, "rubber_cure"),
            Step::Assay { .. } => (1, "rubber_assay"),
            Step::Mill { .. } => (2, "rubber_mill"),
            Step::Coagulate { .. } => (3, "rubber_coagulate"),
            Step::Swell { .. } | Step::Stretch { .. } => (4, "rubber_trial"),
            Step::Pour { .. } => (5, "rubber_pour"),
            Step::Weigh { .. } => (6, "rubber_weigh"),
            Step::Observe { .. } => (7, "rubber_observe"),
        }
    }
    steps
        .iter()
        .map(rank)
        .min_by_key(|(r, _)| *r)
        .map_or("rubber_observe", |(_, key)| key)
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    let refused = || Fail::Code("input");
    if input.len() > 64 * 1024 {
        return Err(refused());
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| refused())?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(refused());
    }
    Ok(steps)
}

fn work_on(mut file: RubberFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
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

impl RubberLabSession {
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
impl RubberLabSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the standard rubber bench.
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// Time one step needs on the bench as it is, s, without running it
    /// (`null` for a step the bench would refuse).
    #[func]
    fn step_seconds(&mut self, step_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let step: Step =
                serde_json::from_str(&step_json.to_string()).map_err(|_| Fail::Code("input"))?;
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
                return Err(Fail::Code("input"));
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
            let id = u64::try_from(id).map_err(|_| Fail::Code("input"))?;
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
fn restore(input: &str) -> Result<(RubberFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("rubber archive too large".to_string().into());
    }
    let file: RubberFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid rubber archive".to_string().into());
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
                "kind": "rubber_lab",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("POLY1b diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "RubberLab",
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

    fn worked(file: RubberFile, value: Value) -> RubberFile {
        let (_, stages) = work_on(file, &steps_of(value)).unwrap();
        serde_json::from_str(stages.last().unwrap()).unwrap()
    }

    fn live_of(file: &RubberFile) -> Lab {
        Lab::replay(file.experiment.as_ref().unwrap()).unwrap()
    }

    fn state(file: &RubberFile) -> Value {
        public_state(file, Some(&live_of(file)))
    }

    fn refused(file: &RubberFile, value: Value) -> &'static str {
        let before = serde_json::to_string(file).unwrap();
        match work_on(file.clone(), &steps_of(value.clone())) {
            Err(Fail::Code(code)) => {
                assert_eq!(serde_json::to_string(file).unwrap(), before);
                code
            }
            Err(Fail::Other(m)) => panic!("internal error: {m}"),
            Ok(_) => panic!("unexpectedly succeeded: {value}"),
        }
    }

    fn open_file() -> RubberFile {
        let mut file = RubberFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        file
    }

    #[test]
    fn rubber_bench_works_refusals_views_and_restore() {
        let file = open_file();
        let st = state(&file);
        assert_eq!(st["bench"]["lots"].as_array().unwrap().len(), 3);
        // 43 points of the table less the two disputed, and three ebonites.
        assert_eq!(st["limits"]["cure_points"].as_array().unwrap().len(), 44);
        // The disputed points are offered too: the table's 43 conditions and
        // the three ebonites, none alike.
        let conditions = st["limits"]["cure_conditions"].as_array().unwrap();
        assert_eq!(conditions.len(), 46);
        for c in [(135.0, 300.0), (138.0, 720.0), (140.0, 480.0)] {
            assert!(
                conditions.contains(&json!({"temperature_c": c.0, "minutes": c.1})),
                "{c:?}"
            );
        }
        assert_eq!(st["limits"]["assay_default_g"], json!(1.0));

        let coagulate = json!({"kind": "coagulate", "grams": 1000.0, "acid_grams": 5.0});
        let mill =
            json!({"kind": "mill", "rubber": "auto:raw", "grams": 100.0, "sulphur_grams": 10.0});
        let cure = |celsius: f64, minutes: f64| json!({"kind": "cure", "mix": "auto:mix", "temperature_c": celsius, "minutes": minutes});
        for (value, code) in [
            (json!([{"kind": "weigh", "lot": "auto:mix"}]), "short"),
            (
                json!([{"kind": "coagulate", "grams": 1000.0, "acid_grams": 50.0}]),
                "acid_dose",
            ),
            (
                json!([coagulate, mill, cure(135.0, 300.0)]),
                "source_conflict",
            ),
            (
                json!([coagulate, mill, cure(135.0, 100.0)]),
                "time_unmeasured",
            ),
            (json!([coagulate, mill, cure(135.0, -1.0)]), "input"),
            (
                json!([coagulate, {"kind": "mill", "rubber": rubber::LATEX, "grams": 100.0, "sulphur_grams": 10.0}]),
                "short",
            ),
            (
                json!([{"kind": "stretch", "lot": rubber::ACID}]),
                "not_rubber",
            ),
            (
                json!([{"kind": "pour", "from": rubber::SULPHUR, "to": rubber::LATEX, "grams": 1.0}]),
                "mix_rubber",
            ),
        ] {
            assert_eq!(refused(&file, value.clone()), code, "{value}");
        }
        for code in CODES {
            assert_eq!(CODES.iter().filter(|c| **c == code).count(), 1, "{code}");
        }

        let file = worked(
            file,
            json!([coagulate, mill, cure(135.0, 90.0), {"kind": "assay", "lot": "auto:mix"},
                {"kind": "stretch", "lot": "auto:mix"}, {"kind": "swell", "lot": "auto:mix"}]),
        );
        let st = state(&file);
        let batch = &st["bench"]["batches"][0];
        assert_eq!(batch["action"], "rubber_cure");
        let done = batch["steps"].as_array().unwrap();
        assert_eq!(done[2]["set"]["temperature_c"], json!(135.0));
        let read = done[3]["readings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["instrument"] == rubber::SULPHUR_ASSAY)
            .unwrap();
        assert!((read["value"].as_f64().unwrap() - 0.022).abs() <= 6e-4);
        assert_eq!(done[4]["seen"][0]["code"], "elastic");
        assert_eq!(done[5]["seen"][0]["code"], "swells_undissolved");

        // Containers are numbered by their kind in the order made; works come
        // newest first.
        assert_eq!(state(&file)["bench"]["next_piece"], json!(1));
        let file = worked(
            file,
            json!([{"kind": "pour", "from": "auto:mix", "grams": 20.0}]),
        );
        let file = worked(
            file,
            json!([{"kind": "pour", "from": "auto:mix", "grams": 20.0}]),
        );
        let st = state(&file);
        let numbers: Vec<u64> = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["tag"] == "piece")
            .filter_map(|l| l["number"].as_u64())
            .collect();
        assert_eq!(numbers, [1, 2]);
        assert_eq!(st["bench"]["next_piece"], json!(3));
        let named: Vec<(&str, u64)> = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["tag"] != "piece")
            .filter_map(|l| Some((l["tag"].as_str()?, l["number"].as_u64()?)))
            .collect();
        for kind in [("raw", 1), ("serum", 1), ("mix", 1), ("extract", 1)] {
            assert!(named.contains(&kind), "{kind:?} in {named:?}");
        }
        assert_eq!(st["bench"]["batches"][0]["action"], "rubber_pour");

        // No composition on the screen.
        let text = st.to_string();
        for hidden in [
            "latex_albumen",
            "latex_resin",
            "polymer.",
            "unit.",
            "combined_percent",
            "atmosphere",
        ] {
            assert!(!text.contains(hidden), "{hidden} in {text}");
        }

        // Round trip; a step's time is known before it is run.
        let exported = serde_json::to_string(&file).unwrap();
        let (back, restored) = restore(&exported).unwrap();
        let lab = restored.unwrap();
        assert_eq!(public_state(&back, Some(&lab)), st);
        let step: Step =
            serde_json::from_value(json!({"kind": "assay", "lot": "auto:piece:1"})).unwrap();
        let op = operation(&back, &lab, &step).unwrap();
        assert!((operation_seconds(lab.state(), &op).unwrap() - 4.0 * 86_400.0).abs() < 1e-9);
    }
}
