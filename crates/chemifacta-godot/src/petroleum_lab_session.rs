//! PET1c boundary of the petroleum bench: pour, weigh, retort oil shale or
//! cannel coal, distil at the rows of the yield tables, wash with acid and
//! soda, chill and press paraffin, try lamp oil on the fire tester, take a
//! gravity and look; samples come from a region's tanks and rock piles
//! (economy_session/petroleum.rs). Works are grouped, the newest three
//! (docs/process/PET1c.md).
//!
//! Returns numbers, codes, container IDs, ledger material records and what
//! is seen or read, never a lot's composition, the ground of a rock or a
//! backend result. The complete laboratory record stays in this backend
//! archive and is replay-validated on restore. The screen words every code
//! (PET1c-2, game/scripts/petroleum_lab_panel.gd).
use chemifacta_core::petroleum_refining::{Cut, PetroleumSample, data, lamp, retort, treat};
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation,
    RecordedStep, Unit, Warning,
    petroleum::{self, PetroleumEvaluation, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const CELSIUS_ZERO_K: f64 = 273.15;
/// Works whose results the screen shows.
const MAXIMUM_SHOWN_BATCHES: usize = 3;
/// The kinds of made containers.
const MADE_TAGS: [&str; 11] = [
    "flask", "field", "cut", "residue", "oil", "liquor", "spent", "sludge", "waste", "scale",
    "pressed",
];

/// Refusals the screen words: the codes of the bench and the core, plus
/// `input` (a step the screen could not have meant).
const CODES: [&str; 36] = [
    "input",
    "short",
    "composition",
    "charge_range",
    "cut_order",
    "cut_absent",
    "receivers",
    "not_oil",
    "not_liquid",
    "not_rock",
    "rock_yield",
    "not_water",
    "water_short",
    "not_distillate",
    "already_acid_washed",
    "nothing_to_wash",
    "not_acid",
    "acid_weak",
    "acid_dose",
    "acid_first",
    "not_sour",
    "not_soda",
    "soda_dose",
    "soda_short",
    "press_temperature",
    "not_wax_stock",
    // PET1e.
    "no_cracking_record",
    "cracked_wax",
    "no_wax",
    "fire_test_range",
    "not_lamp_oil",
    "fire_test_unmeasured",
    "mix_chemicals",
    "mix_unrefined",
    "same_container",
    "container_busy",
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
struct PetroleumFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// The research notebook's claim the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
    /// PET1c-2: where a received crude came from (the screen names it by its
    /// well's place; rock is named by what it is).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    origins: BTreeMap<String, WellPlace>,
}

/// A well's place on its region's map, m.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WellPlace {
    pub x_m: i64,
    pub z_m: i64,
}

/// One step of a work (the screen sends a JSON array). A container may be an
/// ID or `auto:<tag>` / `auto:<tag>:<number>`: the newest of that kind, also
/// one made earlier in the same work.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// Pour `grams` into `to` (a new flask when none is named).
    Pour {
        from: String,
        #[serde(default)]
        to: Option<String>,
        grams: f64,
    },
    Weigh {
        lot: String,
    },
    /// 「乾留する」: the bench's shale and water unless others are named.
    Retort {
        #[serde(default)]
        rock: Option<String>,
        #[serde(default)]
        water: Option<String>,
        grams: f64,
    },
    /// 「分留する」: `cuts` are the upper rows of the receivers.
    Distill {
        source: String,
        grams: f64,
        cuts: Vec<String>,
        /// PET1e 「ゆっくり蒸留する（分解）」.
        #[serde(default)]
        slow: bool,
    },
    /// 「硫酸で洗う」 with `grams` of the bench's acid, or of `acid` (acid
    /// brought from the region's lead-chamber warehouse); or with
    /// `dose_g_per_l` grams of its H2SO4 per litre of the oil.
    WashAcid {
        oil: String,
        #[serde(default)]
        acid: Option<String>,
        #[serde(default)]
        grams: Option<f64>,
        #[serde(default)]
        dose_g_per_l: Option<f64>,
    },
    /// 「苛性ソーダで洗う」 with `grams` of the bench's soda wash, or with
    /// `dose_g_per_l` grams of its NaOH per litre of the oil.
    WashSoda {
        oil: String,
        #[serde(default)]
        grams: Option<f64>,
        #[serde(default)]
        dose_g_per_l: Option<f64>,
    },
    /// 「冷やして搾る」.
    Press {
        oil: String,
        temperature_c: f64,
    },
    /// 「燃焼点を測る」.
    FireTest {
        oil: String,
    },
    /// 「比重を測る」.
    Gravity {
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
pub(crate) struct PetroleumLabSession {
    file: PetroleumFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for PetroleumLabSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: PetroleumFile::default(),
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
        _ => petroleum::refusal_code(&error)
            .and_then(|c| CODES.iter().copied().find(|known| *known == c)),
    };
    match code {
        Some(code) => Fail::Code(code),
        None => Fail::Other(error.to_string()),
    }
}

fn steps(file: &PetroleumFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// The containers a step made.
fn made_by(op: &Operation) -> Vec<&String> {
    match op {
        Operation::ReceivePetroleum { to, .. } => vec![to],
        Operation::PourPetroleum { to, .. } if tag_of(to) == "flask" => vec![to],
        Operation::RetortShale {
            oil_to,
            liquor_to,
            spent_to,
            ..
        } => vec![oil_to, liquor_to, spent_to],
        Operation::DistillPetroleum {
            receivers, residue, ..
        } => receivers.iter().chain([residue]).collect(),
        Operation::WashOilAcid { sludge_to, .. } => vec![sludge_to],
        Operation::WashOilSoda { spent_to, .. } => vec![spent_to],
        Operation::PressParaffin { wax_to, oil_to, .. } => vec![wax_to, oil_to],
        _ => Vec::new(),
    }
}

/// The number the next container of `tag` gets: containers are numbered by
/// kind in the order made, through every work (an emptied one keeps its
/// number; a flask poured onto is not a new one).
fn next_number(file: &PetroleumFile, tag: &str) -> usize {
    let made: BTreeSet<&String> = steps(file)
        .iter()
        .flat_map(|s| made_by(&s.operation))
        .filter(|id| tag_of(id) == tag)
        .collect();
    made.len() + 1
}

/// A new container `petroleum-<tag>-<step>-<number>` (`step`: 1-based).
fn new_id(file: &PetroleumFile, tag: &str) -> String {
    numbered_id(file, tag, 0)
}

/// The `k`th (from 0) new container of `tag` one step makes.
fn numbered_id(file: &PetroleumFile, tag: &str, k: usize) -> String {
    format!(
        "petroleum-{tag}-{}-{}",
        steps(file).len() + 1,
        next_number(file, tag) + k
    )
}

/// The container's role: the bench stocks by name, else `<tag>` of
/// `petroleum-<tag>-<step>-<number>`.
fn tag_of(id: &str) -> &str {
    match id {
        petroleum::CRUDE_PARAFFINIC => "crude_paraffinic",
        petroleum::CRUDE_NAPHTHENIC => "crude_naphthenic",
        petroleum::CRUDE_SOUR => "crude_sour",
        petroleum::ROCK_SHALE => "rock_shale",
        petroleum::ROCK_CANNEL => "rock_cannel",
        petroleum::ACID => "acid",
        petroleum::SODA => "soda",
        petroleum::WATER => "water",
        _ => id
            .strip_prefix("petroleum-")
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

/// The number of a made container `petroleum-<tag>-<step>-<number>`.
fn number_of(id: &str) -> Option<u32> {
    id.strip_prefix("petroleum-")?
        .split('-')
        .nth(2)?
        .parse()
        .ok()
}

/// Every container on the bench.
fn containers(lab: &Lab) -> impl Iterator<Item = &String> {
    let state = lab.state();
    state
        .petroleum_lots
        .keys()
        .chain(state.petroleum_rocks.keys())
        .chain(state.lots.keys())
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
    containers(lab)
        .filter(|c| tag_of(c) == tag && number.is_none_or(|k| number_of(c) == Some(k)))
        .max_by_key(|c| (made_in(c), number_of(c), (*c).clone()))
        .cloned()
        .ok_or(Fail::Code("short"))
}

/// The operation a step asks for on the bench as it is now.
fn operation(file: &PetroleumFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    let kg = |grams: f64| -> Result<f64, Fail> {
        if grams.is_finite() && grams > 0.0 {
            Ok(grams * 1e-3)
        } else {
            Err(Fail::Code("input"))
        }
    };
    let named = |id: &Option<String>, otherwise: &str| -> Result<String, Fail> {
        match id.as_deref().filter(|s| !s.is_empty()) {
            Some(id) => target(lab, id),
            None => Ok(otherwise.to_owned()),
        }
    };
    Ok(match step {
        Step::Pour { from, to, grams } => Operation::PourPetroleum {
            from: target(lab, from)?,
            to: match to.as_deref().filter(|s| !s.is_empty()) {
                Some(to) => target(lab, to)?,
                None => new_id(file, "flask"),
            },
            mass_kg: kg(*grams)?,
        },
        Step::Weigh { lot } => Operation::WeighPetroleum {
            lot: target(lab, lot)?,
        },
        Step::Retort { rock, water, grams } => Operation::RetortShale {
            rock: named(rock, petroleum::ROCK_SHALE)?,
            charge_kg: kg(*grams)?,
            water: named(water, petroleum::WATER)?,
            oil_to: new_id(file, "oil"),
            liquor_to: new_id(file, "liquor"),
            // 「乾留の残り」 (waste).
            spent_to: new_id(file, "waste"),
        },
        Step::Distill {
            source,
            grams,
            cuts,
            slow,
        } => {
            if cuts.is_empty() || cuts.len() > Cut::DISTILLABLE.len() {
                return Err(Fail::Code("cut_order"));
            }
            let cuts = cuts
                .iter()
                .map(|c| Cut::parse(c).ok_or(Fail::Code("input")))
                .collect::<Result<Vec<_>, _>>()?;
            let receivers = (0..cuts.len())
                .map(|k| numbered_id(file, "cut", k))
                .collect();
            Operation::DistillPetroleum {
                source: target(lab, source)?,
                charge_kg: kg(*grams)?,
                cuts,
                receivers,
                residue: new_id(file, "residue"),
                slow: *slow,
            }
        }
        Step::WashAcid {
            oil,
            acid,
            grams,
            dose_g_per_l,
        } => {
            let oil = target(lab, oil)?;
            let acid = named(acid, petroleum::ACID)?;
            let acid_kg = wash_kg(
                lab,
                (*grams, *dose_g_per_l),
                &oil,
                &acid,
                "H2SO4",
                "not_acid",
            )?;
            Operation::WashOilAcid {
                oil,
                acid,
                acid_kg,
                sludge_to: new_id(file, "sludge"),
            }
        }
        Step::WashSoda {
            oil,
            grams,
            dose_g_per_l,
        } => {
            let oil = target(lab, oil)?;
            let soda = petroleum::SODA.to_owned();
            let soda_kg = wash_kg(
                lab,
                (*grams, *dose_g_per_l),
                &oil,
                &soda,
                "NaOH",
                "not_soda",
            )?;
            Operation::WashOilSoda {
                oil,
                soda,
                soda_kg,
                // 「使った液」 (spent).
                spent_to: new_id(file, "spent"),
            }
        }
        Step::Press { oil, temperature_c } => {
            if !temperature_c.is_finite() {
                return Err(Fail::Code("input"));
            }
            Operation::PressParaffin {
                oil: target(lab, oil)?,
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                wax_to: new_id(file, "scale"),
                oil_to: new_id(file, "pressed"),
            }
        }
        Step::FireTest { oil } => Operation::FireTestOil {
            oil: target(lab, oil)?,
        },
        Step::Gravity { lot } => Operation::MeasureOilGravity {
            lot: target(lab, lot)?,
        },
        Step::Observe { lot } => Operation::ObservePetroleum {
            lot: target(lab, lot)?,
        },
    })
}

/// The mass of a wash liquor a step uses, kg: its grams, or enough of
/// `liquor` to give the dose of `reagent` per litre of the oil (the volume
/// the core checks the dose against).
fn wash_kg(
    lab: &Lab,
    amount: (Option<f64>, Option<f64>),
    oil: &str,
    liquor: &str,
    reagent: &str,
    not_reagent: &'static str,
) -> Result<f64, Fail> {
    let positive = |v: f64| {
        if v.is_finite() && v > 0.0 {
            Ok(v)
        } else {
            Err(Fail::Code("input"))
        }
    };
    match amount {
        (Some(grams), None) => Ok(positive(grams)? * 1e-3),
        (None, Some(dose)) => {
            let lots = &lab.state().petroleum_lots;
            let oil = lots.get(oil).ok_or(Fail::Code("short"))?;
            let liquor = lots.get(liquor).ok_or(Fail::Code("short"))?;
            let share = liquor.chemical_kg(reagent) / liquor.mass_kg();
            if share.is_nan() || share <= 0.0 {
                return Err(Fail::Code(not_reagent));
            }
            let litres = lamp::volume_l(oil).map_err(|_| Fail::Code("not_oil"))?;
            Ok(positive(dose)? * 1e-3 * litres / share)
        }
        _ => Err(Fail::Code("input")),
    }
}

/// The kind of a recorded operation and the containers it drew on.
fn kind_of(op: &Operation) -> (&'static str, Vec<&str>) {
    match op {
        Operation::ReceivePetroleum { .. } => ("receive", Vec::new()),
        Operation::PourPetroleum { from, .. } => ("pour", vec![from]),
        Operation::WeighPetroleum { lot } => ("weigh", vec![lot]),
        Operation::RetortShale { rock, water, .. } => ("retort", vec![rock, water]),
        Operation::DistillPetroleum { source, .. } => ("distill", vec![source]),
        Operation::WashOilAcid { oil, acid, .. } => ("wash_acid", vec![oil, acid]),
        Operation::WashOilSoda { oil, soda, .. } => ("wash_soda", vec![oil, soda]),
        Operation::PressParaffin { oil, .. } => ("press", vec![oil]),
        Operation::FireTestOil { oil } => ("fire_test", vec![oil]),
        Operation::MeasureOilGravity { lot } => ("gravity", vec![lot]),
        Operation::ObservePetroleum { lot } => ("observe", vec![lot]),
        _ => ("other", Vec::new()),
    }
}

fn meter(instrument: &str) -> &'static str {
    match instrument {
        petroleum::BALANCE => "balance",
        petroleum::HYDROMETER => "hydrometer",
        petroleum::FIRE_TESTER => "fire_tester",
        _ => "thermometer",
    }
}

fn unit_code(unit: Unit) -> &'static str {
    match unit {
        Unit::Kilogram => "kg",
        Unit::Kelvin => "k",
        Unit::SpecificGravity => "specific_gravity",
        _ => "other",
    }
}

fn reading(m: &Measurement) -> Value {
    json!({
        "vessel": m.vessel,
        "meter": meter(&m.instrument),
        "unit": unit_code(m.unit),
        "value": m.value,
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
/// and seen, and the burner's heat of a still or retort.
fn step_view(at: usize, s: &RecordedStep) -> Value {
    let (kind, inputs) = kind_of(&s.operation);
    let evaluation = s.result.warnings.iter().find_map(|w| match w {
        Warning::Petroleum(e) => Some(&**e),
        _ => None,
    });
    let heat_kj = match evaluation {
        Some(e @ (PetroleumEvaluation::Retort { .. } | PetroleumEvaluation::Distill { .. })) => {
            json!(e.burner_j() / 1e3)
        }
        _ => Value::Null,
    };
    let seen: Vec<Value> = s
        .result
        .observations
        .iter()
        .filter_map(|o| match &o.kind {
            ObservationKind::Petroleum(x) => Some(json!({
                "vessel": named(&o.vessel),
                "codes": x.codes,
            })),
            _ => None,
        })
        .collect();
    let cuts = match &s.operation {
        Operation::DistillPetroleum {
            cuts, receivers, ..
        } => cuts
            .iter()
            .zip(receivers)
            .map(|(cut, id)| json!({"id": id, "upper": cut.code()}))
            .collect(),
        _ => Vec::new(),
    };
    json!({
        "at": at,
        "kind": kind,
        "inputs": inputs.iter().map(|id| named(id)).collect::<Vec<_>>(),
        "cuts": cuts,
        "readings": s.result.measurements.iter().map(reading).collect::<Vec<_>>(),
        "seen": seen,
        "heat_kj": heat_kj,
        "elapsed_s": s.result.time_s,
    })
}

/// The newest works' steps, newest work first.
fn batches_view(file: &PetroleumFile) -> Vec<Value> {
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

/// Containers with their ledger material and the mass in them (a received
/// crude with its well's place).
fn lots_view(file: &PetroleumFile, lab: &Lab) -> Vec<Value> {
    let state = lab.state();
    let table = chemifacta_core::element::ElementTable::builtin().ok();
    let entry = |id: &str, form: &str, material: &str, kg: Option<f64>| {
        let mut v = named(id);
        v["form"] = json!(form);
        v["material"] = json!(material);
        v["kg"] = json!(kg);
        if let Some(place) = file.origins.get(id) {
            v["well"] = json!(place);
        }
        v
    };
    let oils = state.petroleum_lots.iter().map(|(id, lot)| {
        let form = if lot.parts.is_empty() {
            "chemical"
        } else {
            "oil"
        };
        entry(id, form, &lot.record, Some(lot.mass_kg()))
    });
    let rocks = state.petroleum_rocks.iter().map(|(id, rock)| {
        let kg = table.as_ref().and_then(|t| rock.mass_kg(t).ok());
        entry(id, "rock", &rock.lot.material, kg)
    });
    let solids = state.lots.iter().map(|(id, lot)| {
        let kg = table.as_ref().and_then(|t| lot.mass_kg(t).ok());
        entry(id, "solid", &lot.material, kg)
    });
    oils.chain(rocks).chain(solids).collect()
}

/// What the panel needs to set up a step: the sourced and provisional limits.
fn limits() -> Value {
    let (Ok(s), Ok(sourced), Ok(acid), Ok(soda), Ok(chill)) = (
        data::settings(),
        data::sourced(),
        treat::acid_dose_range(),
        treat::soda_dose_range(),
        treat::chill_temperature_k(),
    ) else {
        return Value::Null;
    };
    let nodes = &sourced.fire_test.added_percent;
    json!({
        "still_charge_g": s.bench.still_charge_range_kg.map(|kg| kg * 1e3),
        "retort_charge_g": s.retort.charge_range_kg.map(|kg| kg * 1e3),
        "cuts": Cut::DISTILLABLE.map(Cut::code),
        // kg of H2SO4 and NaOH per litre of oil.
        "acid_dose_kg_per_l": acid,
        "soda_dose_kg_per_l": soda,
        "acid_mass_fraction": s.bench.acid_mass_fraction,
        "soda_mass_fraction": s.treatment.soda_mass_fraction,
        "chill_c": chill - CELSIUS_ZERO_K,
        "chill_tolerance_k": s.press.temperature_tolerance_k,
        "fire_test_sample_g": s.fire_test.sample_kg * 1e3,
        "fire_test_naphtha_percent": nodes.last(),
        // The retort's steam water, g per kg of rock.
        "steam_g_per_kg_rock": retort::steam_kg_per_kg_rock().ok().map(|x| x * 1e3),
    })
}

fn public_state(file: &PetroleumFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "lots": lots_view(file, lab),
            "batches": batches_view(file),
            "next": MADE_TAGS
                .iter()
                .map(|tag| (tag.to_string(), json!(next_number(file, tag))))
                .collect::<serde_json::Map<_, _>>(),
        }),
    };
    json!({"ok": true, "bench": bench, "limits": limits(), "claim": file.claim})
}

fn lab_of<'a>(file: &mut PetroleumFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = petroleum::petroleum_lab(serial).map_err(reason)?;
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

fn execute(file: &mut PetroleumFile, live: &mut Option<Lab>, op: Operation) -> Result<(), Fail> {
    let lab = lab_of(file, live)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    Ok(())
}

fn run_step(file: &mut PetroleumFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    lab_of(file, live)?;
    let lab = live
        .as_ref()
        .ok_or_else(|| Fail::Other("no active laboratory".to_string()))?;
    let op = operation(file, lab, step)?;
    execute(file, live, op)
}

/// The name key of a work: its main step.
fn work_action(steps: &[Step]) -> &'static str {
    let rank = |step: &Step| match step {
        Step::Retort { .. } => (0, "petroleum_retort"),
        Step::Distill { .. } => (1, "petroleum_distill"),
        Step::Press { .. } => (2, "petroleum_press"),
        Step::WashAcid { .. } | Step::WashSoda { .. } => (3, "petroleum_wash"),
        Step::FireTest { .. } => (4, "petroleum_fire_test"),
        Step::Gravity { .. } => (5, "petroleum_gravity"),
        Step::Pour { .. } => (6, "petroleum_pour"),
        Step::Weigh { .. } => (7, "petroleum_weigh"),
        Step::Observe { .. } => (8, "petroleum_observe"),
    };
    steps
        .iter()
        .map(rank)
        .min_by_key(|(r, _)| *r)
        .map_or("petroleum_observe", |(_, key)| key)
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

fn work_on(mut file: PetroleumFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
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

/// Take a sample into a new container of the bench in `file`; the archive and
/// the live bench change only if the bench takes it.
fn receive_into(
    file: &mut PetroleumFile,
    live: &mut Option<Lab>,
    sample: PetroleumSample,
    well: Option<WellPlace>,
) -> Result<String, Fail> {
    let mut next = file.clone();
    let mut lab = None;
    lab_of(&mut next, &mut lab)?;
    let to = new_id(&next, "field");
    let start = steps(&next).len();
    execute(
        &mut next,
        &mut lab,
        Operation::ReceivePetroleum {
            to: to.clone(),
            sample: Box::new(sample),
        },
    )?;
    next.works.push(WorkBatch {
        start,
        end: start + 1,
        action: "petroleum_receive".to_owned(),
    });
    if let Some(well) = well {
        next.origins.insert(to.clone(), well);
    }
    *file = next;
    *live = lab;
    Ok(to)
}

impl PetroleumLabSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn state_value(&self) -> Value {
        public_state(&self.file, self.live_lab.as_ref())
    }

    /// A sample from a region (called by the economy session while it holds
    /// the world, which changes only if this succeeds); `well` is a crude's
    /// well. Returns the new container's ID, or a refusal code or diagnostic.
    pub(crate) fn receive_sample(
        &mut self,
        sample: PetroleumSample,
        well: Option<WellPlace>,
    ) -> Result<String, String> {
        if self.work.is_some() {
            return Err(crate::translation::source("RUST_PROCESS_ERROR_BUSY").into());
        }
        receive_into(&mut self.file, &mut self.live_lab, sample, well).map_err(|e| match e {
            Fail::Code(code) => code.to_owned(),
            Fail::Other(message) => message,
        })
    }

    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.live_lab = lab;
        self.file = file;
        Ok(self.state_value())
    }
}

#[godot_api]
impl PetroleumLabSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the standard petroleum bench.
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
fn restore(input: &str) -> Result<(PetroleumFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("petroleum archive too large".to_string().into());
    }
    let file: PetroleumFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid petroleum archive".to_string().into());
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
                "kind": "petroleum_lab",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("PET1c diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "PetroleumLab",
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
pub(crate) mod tests {
    use super::*;

    /// A bench that has taken `sample`, for the economy session's tests:
    /// its public state, or the refusal.
    pub(crate) fn bench_taking(sample: PetroleumSample) -> Result<Value, String> {
        let mut file = PetroleumFile::default();
        let mut live = None;
        receive_into(&mut file, &mut live, sample, None).map_err(|e| format!("{e:?}"))?;
        // The archive restores to the same bench.
        let (back, restored) =
            restore(&serde_json::to_string(&file).unwrap()).map_err(|e| format!("{e:?}"))?;
        assert_eq!(
            restored.as_ref().map(Lab::state),
            live.as_ref().map(Lab::state)
        );
        Ok(public_state(&back, restored.as_ref()))
    }

    fn steps_of(value: Value) -> Vec<Step> {
        parse_steps(&value.to_string()).unwrap()
    }

    fn worked(file: PetroleumFile, value: Value) -> PetroleumFile {
        let (_, stages) = work_on(file, &steps_of(value)).unwrap();
        serde_json::from_str(stages.last().unwrap()).unwrap()
    }

    fn live_of(file: &PetroleumFile) -> Lab {
        Lab::replay(file.experiment.as_ref().unwrap()).unwrap()
    }

    fn state(file: &PetroleumFile) -> Value {
        public_state(file, Some(&live_of(file)))
    }

    fn refused(file: &PetroleumFile, value: Value) -> &'static str {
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

    fn open_file() -> PetroleumFile {
        let mut file = PetroleumFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        file
    }

    #[test]
    fn petroleum_bench_works_refusals_views_and_restore() {
        let file = open_file();
        let st = state(&file);
        assert_eq!(st["bench"]["lots"].as_array().unwrap().len(), 8);
        assert_eq!(st["limits"]["still_charge_g"], json!([50.0, 5000.0]));
        let chill = st["limits"]["chill_c"].as_f64().unwrap();
        assert!((chill + 3.33).abs() < 0.01, "{chill}");

        let distill = |source: &str, grams: f64, cuts: Value| json!({"kind": "distill", "source": source, "grams": grams, "cuts": cuts});
        for (value, code) in [
            (
                json!([distill(petroleum::CRUDE_SOUR, 1000.0, json!(["naphtha"]))]),
                "cut_absent",
            ),
            (
                json!([distill(petroleum::CRUDE_SOUR, 1000.0, json!([]))]),
                "cut_order",
            ),
            (
                json!([distill(petroleum::CRUDE_SOUR, 1000.0, json!(["gasoline"]))]),
                "input",
            ),
            (
                json!([distill(petroleum::CRUDE_SOUR, 9000.0, json!(["kerosene"]))]),
                "short",
            ),
            (json!([{"kind": "weigh", "lot": "auto:cut"}]), "short"),
            (
                json!([{"kind": "pour", "from": petroleum::ACID, "to": petroleum::SODA, "grams": 10.0}]),
                "mix_chemicals",
            ),
            (json!([{"kind": "retort", "grams": 6000.0}]), "short"),
            (
                json!([{"kind": "fire_test", "oil": petroleum::CRUDE_PARAFFINIC}]),
                "not_lamp_oil",
            ),
            (
                json!([{"kind": "gravity", "lot": petroleum::WATER}]),
                "not_oil",
            ),
            // A work with one refused step does nothing.
            (
                json!([
                    distill(petroleum::CRUDE_PARAFFINIC, 1000.0, json!(["naphtha", "kerosene"])),
                    {"kind": "wash_soda", "oil": "auto:cut:2", "grams": 20.0}
                ]),
                "acid_first",
            ),
        ] {
            assert_eq!(refused(&file, value.clone()), code, "{value}");
        }
        for code in CODES {
            assert_eq!(CODES.iter().filter(|c| **c == code).count(), 1, "{code}");
        }

        // Crude to lamp oil in one work, with the earlier products named
        // by `auto:`.
        let file = worked(
            file,
            json!([
                distill(petroleum::CRUDE_PARAFFINIC, 2000.0, json!(["naphtha", "kerosene", "heavy"])),
                {"kind": "gravity", "lot": "auto:cut:2"},
                {"kind": "wash_acid", "oil": "auto:cut:2", "grams": 60.0},
                {"kind": "wash_soda", "oil": "auto:cut:2", "grams": 25.0},
                {"kind": "fire_test", "oil": "auto:cut:2"},
                {"kind": "press", "oil": "auto:cut:3", "temperature_c": -3.3},
                {"kind": "observe", "lot": "auto:scale"}
            ]),
        );
        let st = state(&file);
        let batch = &st["bench"]["batches"][0];
        assert_eq!(batch["action"], "petroleum_distill");
        let done = batch["steps"].as_array().unwrap();
        assert_eq!(done.len(), 7);
        assert_eq!(done[0]["cuts"][2]["upper"], "heavy");
        assert!(done[0]["heat_kj"].as_f64().unwrap() > 1000.0);
        let gravity = done[1]["readings"][0]["value"].as_f64().unwrap();
        assert!((gravity - 0.80).abs() < 0.003, "{gravity}");
        assert_eq!(done[4]["readings"][0]["meter"], "fire_tester");
        assert_eq!(done[6]["seen"][0]["codes"], json!(["wax_scale"]));

        // A retort and a pour in later works.
        let file = worked(file, json!([{"kind": "retort", "grams": 2000.0}]));
        let file = worked(
            file,
            json!([{"kind": "pour", "from": "auto:oil", "grams": 100.0}]),
        );
        let file = worked(
            file,
            json!([{"kind": "pour", "from": "auto:oil", "to": "auto:flask", "grams": 50.0}]),
        );
        let st = state(&file);
        let batches = st["bench"]["batches"].as_array().unwrap();
        assert_eq!(batches.len(), 3);
        assert_eq!(batches[2]["action"], "petroleum_retort");
        let flask = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["tag"] == "flask")
            .unwrap();
        assert_eq!(flask["number"], 1);
        assert!((flask["kg"].as_f64().unwrap() - 0.15).abs() < 1e-9);
        let second = worked(
            file.clone(),
            json!([{"kind": "pour", "from": petroleum::WATER, "grams": 100.0}]),
        );
        assert!(
            state(&second)["bench"]["lots"]
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l["tag"] == "flask" && l["number"] == 2)
        );

        // No composition and nothing of the ground on the screen.
        let text = st.to_string();
        for hidden in [
            "elements_kg",
            "chemicals_kg",
            "fractions",
            "oil_l_per_t",
            "ammonium_sulfate",
            "ground",
            "atmosphere",
            "naphtha_added",
            "H2SO4",
        ] {
            assert!(!text.contains(hidden), "{hidden} in {text}");
        }

        // Round trip; a step's time is known before it is run.
        let exported = serde_json::to_string(&file).unwrap();
        let (back, restored) = restore(&exported).unwrap();
        let lab = restored.unwrap();
        assert_eq!(public_state(&back, Some(&lab)), st);
        let step: Step = serde_json::from_value(json!({"kind": "retort", "grams": 500.0})).unwrap();
        let op = operation(&back, &lab, &step).unwrap();
        assert!(operation_seconds(lab.state(), &op).unwrap() > 86_400.0);
    }

    /// PET1c-2: the screen sets a wash by its dose; containers are numbered
    /// by kind through every work, the retort's residue is 「乾留の残り」 and
    /// the soda wash's liquor 「使った液」; a received crude keeps its well's
    /// place.
    #[test]
    fn doses_numbers_and_a_wells_place() {
        let distill = json!({"kind": "distill", "source": petroleum::CRUDE_PARAFFINIC, "grams": 1000.0, "cuts": ["naphtha", "kerosene"]});
        let mut file = worked(open_file(), json!([distill.clone()]));
        let st = state(&file);
        assert_eq!(st["bench"]["next"]["cut"], 3);
        assert!(st["limits"]["steam_g_per_kg_rock"].as_f64().unwrap() > 400.0);
        for (value, code) in [
            (
                json!([{"kind": "wash_acid", "oil": "auto:cut:2", "dose_g_per_l": 80.0}]),
                "acid_dose",
            ),
            (
                json!([{"kind": "wash_acid", "oil": "auto:cut:2", "acid": petroleum::WATER, "dose_g_per_l": 30.0}]),
                "not_acid",
            ),
            (
                json!([{"kind": "wash_acid", "oil": "auto:cut:2", "grams": 60.0, "dose_g_per_l": 30.0}]),
                "input",
            ),
            (json!([{"kind": "wash_acid", "oil": "auto:cut:2"}]), "input"),
        ] {
            assert_eq!(refused(&file, value.clone()), code, "{value}");
        }
        file = worked(
            file,
            json!([
                {"kind": "wash_acid", "oil": "auto:cut:2", "dose_g_per_l": 30.0},
                {"kind": "wash_soda", "oil": "auto:cut:2", "dose_g_per_l": 1.3},
                {"kind": "fire_test", "oil": "auto:cut:2"}
            ]),
        );
        // A second run's receivers are numbered on.
        file = worked(file, json!([distill]));
        file = worked(file, json!([{"kind": "retort", "grams": 500.0}]));
        let st = state(&file);
        let ids: Vec<&str> = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["id"].as_str().unwrap())
            .collect();
        for (tag, number) in [
            ("cut", 3),
            ("cut", 4),
            ("spent", 1),
            ("sludge", 1),
            ("waste", 1),
        ] {
            assert!(
                ids.iter()
                    .any(|id| tag_of(id) == tag && number_of(id) == Some(number)),
                "{tag} {number}: {ids:?}"
            );
        }
        let spent_shale = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["tag"] == "waste")
            .unwrap();
        assert_eq!(spent_shale["material"], "material.spent_shale");

        // A well's place stays with its crude, through a save.
        let mut file = open_file();
        let mut live = None;
        let sample = PetroleumSample::Crude {
            origin: chemifacta_core::petroleum_refining::OilOrigin::Paraffinic,
            mass_kg: 0.5,
            fractions: data::settings().unwrap().bench.paraffinic.clone(),
        };
        let to = receive_into(
            &mut file,
            &mut live,
            sample,
            Some(WellPlace {
                x_m: 21_250,
                z_m: 7_500,
            }),
        )
        .unwrap();
        let (back, restored) = restore(&serde_json::to_string(&file).unwrap()).unwrap();
        let view = public_state(&back, restored.as_ref());
        let field = view["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["id"] == to.as_str())
            .unwrap();
        assert_eq!(field["well"], json!({"x_m": 21_250, "z_m": 7_500}));
        // A bench saved without the place reads as before.
        let mut old: Value = serde_json::to_value(&file).unwrap();
        old.as_object_mut().unwrap().remove("origins");
        restore(&old.to_string()).unwrap();
    }
}
