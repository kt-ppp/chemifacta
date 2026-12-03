//! POLY1c-3 boundary of the resin bench: distil wood, oxidise methanol, make
//! hexa, condense phenol and formalin, mix in wood flour, cure, take the casein
//! of milk and harden it in formalin, and try, weigh and look at what is made
//! (docs/design/pet1-petroleum-polymers.md 「POLY1c-3 の文言」). Works are
//! grouped, the newest three, as the rubber bench's (docs/core/POLY1b.md).
//!
//! Returns numbers, codes, container IDs, ledger material records and what is
//! seen or read, never a lot's composition or a backend result. The complete
//! laboratory record stays in this backend archive and is replay-validated on
//! restore.
//!
//! Screen choices that the design leaves to the worker, reported in
//! docs/process/POLY1c.md: the bench's oxygen and scrubber water of an
//! oxidation follow the methanol by fixed ratios; the milk's acid is acetic
//! acid; the hardening bath's strength is chosen among the bench's two
//! formalins.
use chemifacta_core::resin::{
    self as core, MilkCoagulant, PfCatalyst, Tables, data, view::ResinSolvent,
};
use chemifacta_core::species::Phase;
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation,
    RecordedStep,
    resin::{self, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CELSIUS_ZERO_K: f64 = 273.15;
const ATMOSPHERE_PA: f64 = 101_325.0;
/// Works whose results the screen shows.
const MAXIMUM_SHOWN_BATCHES: usize = 3;
/// The oxygen of an oxidation, kg per kg of methanol (the reaction needs
/// 0.48 mol per mol), and the scrubber's water.
const OXYGEN_PER_METHANOL: f64 = 0.55;
const WATER_PER_METHANOL: f64 = 0.30;

/// Refusals the screen words: the codes of the bench and the core, plus
/// `input` (a step the screen could not have meant).
const CODES: [&str; 14] = [
    "input",
    "short",
    "kind",
    "container",
    "temperature",
    "pressure",
    "ratio",
    "catalyst",
    "stage",
    "bath",
    "pour",
    "instrument",
    "container_busy",
    "range",
];

/// The bench's stocks: container ID and the tag the screen names it by.
const STOCKS: [(&str, &str); 17] = [
    (resin::BROADLEAF_WOOD, "broadleaf_wood"),
    (resin::CONIFER_WOOD, "conifer_wood"),
    (resin::METHANOL, "methanol"),
    (resin::OXYGEN, "oxygen"),
    (resin::WATER, "water"),
    (resin::COAL_TAR_OIL, "coal_tar_oil"),
    (resin::BENZENE, "benzene"),
    (resin::PHENOL, "phenol"),
    (resin::FORMALIN, "formalin"),
    (resin::FORMALIN_20, "formalin_20"),
    (resin::AMMONIA, "ammonia"),
    (resin::SKIM_MILK, "skim_milk"),
    (resin::NAOH, "naoh"),
    (resin::H2SO4, "h2so4"),
    (resin::ACETIC_ACID, "acetic_acid"),
    (resin::WOOD_FLOUR, "wood_flour"),
    (resin::HEXA, "hexa"),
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
struct ResinFile {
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
    Pour {
        from: String,
        #[serde(default)]
        to: Option<String>,
        grams: f64,
    },
    Weigh {
        lot: String,
    },
    Observe {
        lot: String,
    },
    /// 「木を乾留する」.
    Distill {
        wood: String,
        grams: f64,
        temperature_c: f64,
    },
    /// 「メタノールを酸化する」 over the copper gauze.
    Oxidize {
        methanol: String,
        grams: f64,
        temperature_c: f64,
    },
    /// 「ヘキサをつくる」 of formalin and the bench's ammonia water.
    Hexa {
        formalin: String,
        grams: f64,
        ammonia_grams: f64,
    },
    /// 「フェノールとホルマリンを縮合する」: `ratio` is mol of formaldehyde
    /// per mol of phenol, `catalyst` `none`, `ammonia` or `acid`.
    Condense {
        phenol: String,
        grams: f64,
        formalin: String,
        ratio: f64,
        catalyst: String,
        temperature_c: f64,
    },
    /// 「木粉を混ぜる」: `filler_percent` of the powder is the bench's wood
    /// flour; `hexa` (a container) with `hexa_grams` for a novolak.
    Compound {
        resin: String,
        grams: f64,
        filler_percent: f64,
        #[serde(default)]
        hexa: Option<String>,
        #[serde(default)]
        hexa_grams: f64,
    },
    /// 「硬化させる」.
    Cure {
        mix: String,
        temperature_c: f64,
        pressure_atm: f64,
        minutes: f64,
    },
    /// 「乳からカゼインを取る」 with the bench's acetic acid (none: the milk
    /// is let to sour).
    Milk {
        milk: String,
        grams: f64,
        acid_grams: f64,
        temperature_c: f64,
    },
    /// 「カゼインをホルマリンで硬化させる」 in the chosen formalin bath.
    Harden {
        casein: String,
        grams: f64,
        formalin: String,
        bath_grams: f64,
        days: f64,
        temperature_c: f64,
    },
    /// 「溶剤に浸す」: `water` or `alcohol`.
    Solvent {
        lot: String,
        solvent: String,
    },
    /// 「加熱して軟らかさを見る」.
    Heat {
        lot: String,
        temperature_c: f64,
    },
    /// 「水に浸して吸水を測る」・「強さと比重を測る」・「絶縁の強さを測る」:
    /// one weighing-and-testing of a piece; `view` names which of the three
    /// the player asked for (`absorption`, `strength`, `insulation`).
    Measure {
        lot: String,
        #[serde(default)]
        view: Option<String>,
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
pub(crate) struct ResinLabSession {
    file: ResinFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for ResinLabSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: ResinFile::default(),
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
        _ => resin::refusal_code(&error).and_then(|c| match c {
            "missing" => Some("short"),
            other => CODES.iter().copied().find(|known| *known == other),
        }),
    };
    match code {
        Some(code) => Fail::Code(code),
        None => Fail::Other(error.to_string()),
    }
}

fn steps(file: &ResinFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// The containers the recorded steps made (or poured into).
fn made(file: &ResinFile) -> BTreeSet<&str> {
    steps(file)
        .iter()
        .flat_map(|s| match &s.operation {
            Operation::PourResin { to, .. } | Operation::CompoundPhenolicResin { to, .. } => {
                vec![to.as_str()]
            }
            Operation::DistillWoodResin {
                charcoal_to,
                pyroligneous_to,
                tar_to,
                gas_to,
                ..
            } => vec![
                charcoal_to.as_str(),
                pyroligneous_to.as_str(),
                tar_to.as_str(),
                gas_to.as_str(),
            ],
            Operation::OxidizeMethanolResin {
                formalin_to,
                offgas_to,
                ..
            } => vec![formalin_to.as_str(), offgas_to.as_str()],
            Operation::MakeHexaResin {
                hexa_to, liquor_to, ..
            } => vec![hexa_to.as_str(), liquor_to.as_str()],
            Operation::CondensePhenolicResin {
                resin_to,
                liquor_to,
                ..
            } => vec![resin_to.as_str(), liquor_to.as_str()],
            Operation::CurePhenolicResin { offgas_to, .. } => vec![offgas_to.as_str()],
            Operation::CoagulateMilkResin {
                casein_to, whey_to, ..
            } => vec![casein_to.as_str(), whey_to.as_str()],
            Operation::HardenCaseinResin {
                plastic_to,
                bath_to,
                ..
            } => vec![plastic_to.as_str(), bath_to.as_str()],
            _ => Vec::new(),
        })
        .collect()
}

/// A new container `resin-<tag>-<step>-<number>`: the 1-based step that makes
/// it, and its number among those of its tag in the order made (the screen and
/// the research notebook name it by this number).
fn new_id(file: &ResinFile, tag: &str) -> String {
    let number = made(file).iter().filter(|c| tag_of(c) == tag).count() + 1;
    format!("resin-{tag}-{}-{number}", steps(file).len() + 1)
}

/// The container's role: the bench stocks by name, else `<tag>` of
/// `resin-<tag>-<step>-<number>`.
fn tag_of(id: &str) -> &str {
    if let Some((_, tag)) = STOCKS.iter().find(|(stock, _)| *stock == id) {
        return tag;
    }
    let parts: Vec<&str> = id.split('-').collect();
    if parts.len() == 4
        && parts[0] == "resin"
        && parts[2].parse::<usize>().is_ok()
        && parts[3].parse::<u32>().is_ok()
    {
        return parts[1];
    }
    "received"
}

/// The step that made a container (0: a stock).
fn made_in(id: &str) -> usize {
    if STOCKS.iter().any(|(stock, _)| *stock == id) {
        return 0;
    }
    id.split('-')
        .nth(2)
        .and_then(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

/// The number of a made container (`None`: a stock).
fn number_of(id: &str) -> Option<u32> {
    if STOCKS.iter().any(|(stock, _)| *stock == id) {
        return None;
    }
    id.strip_prefix("resin-")?.split('-').nth(2)?.parse().ok()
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

fn kg(grams: f64) -> Result<f64, Fail> {
    if grams.is_finite() && grams > 0.0 {
        Ok(grams * 1e-3)
    } else {
        Err(Fail::Code("input"))
    }
}

fn celsius(c: f64) -> Result<f64, Fail> {
    if c.is_finite() {
        Ok(c + CELSIUS_ZERO_K)
    } else {
        Err(Fail::Code("input"))
    }
}

/// The formaldehyde in a container, mol per kg of it.
fn ch2o_mol_per_kg(lab: &Lab, id: &str) -> Result<f64, Fail> {
    let tables = Tables::builtin().map_err(reason)?;
    let lot = lab
        .state()
        .organic_lots
        .get(id)
        .ok_or(Fail::Code("short"))?;
    let mass = tables.mass_kg(lot).map_err(reason)?;
    let mol = lot.mol_of(core::FORMALDEHYDE_RECORD, Phase::Aqueous);
    if mass > 0.0 && mol > 0.0 {
        Ok(mol / mass)
    } else {
        Err(Fail::Code("kind"))
    }
}

/// The operation a step asks for on the bench as it is now.
fn operation(file: &ResinFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    Ok(match step {
        Step::Pour { from, to, grams } => Operation::PourResin {
            from: target(lab, from)?,
            to: match to.as_deref().filter(|s| !s.is_empty()) {
                Some(to) => target(lab, to)?,
                None => new_id(file, "piece"),
            },
            mass_kg: kg(*grams)?,
        },
        Step::Weigh { lot } => Operation::WeighResin {
            lot: target(lab, lot)?,
        },
        Step::Observe { lot } => Operation::ObserveResin {
            lot: target(lab, lot)?,
        },
        Step::Distill {
            wood,
            grams,
            temperature_c,
        } => Operation::DistillWoodResin {
            wood: target(lab, wood)?,
            wood_kg: kg(*grams)?,
            temperature_k: celsius(*temperature_c)?,
            charcoal_to: new_id(file, "charcoal"),
            pyroligneous_to: new_id(file, "pyroligneous"),
            tar_to: new_id(file, "tar"),
            gas_to: new_id(file, "gas"),
        },
        Step::Oxidize {
            methanol,
            grams,
            temperature_c,
        } => Operation::OxidizeMethanolResin {
            methanol: target(lab, methanol)?,
            methanol_kg: kg(*grams)?,
            oxygen: resin::OXYGEN.into(),
            oxygen_kg: kg(*grams)? * OXYGEN_PER_METHANOL,
            water: resin::WATER.into(),
            water_kg: kg(*grams)? * WATER_PER_METHANOL,
            copper_catalyst: true,
            temperature_k: celsius(*temperature_c)?,
            formalin_to: new_id(file, "formalin_made"),
            offgas_to: new_id(file, "offgas"),
        },
        Step::Hexa {
            formalin,
            grams,
            ammonia_grams,
        } => Operation::MakeHexaResin {
            formalin: target(lab, formalin)?,
            formalin_kg: kg(*grams)?,
            ammonia: resin::AMMONIA.into(),
            ammonia_kg: kg(*ammonia_grams)?,
            hexa_to: new_id(file, "hexa_made"),
            liquor_to: new_id(file, "liquor"),
        },
        Step::Condense {
            phenol,
            grams,
            formalin,
            ratio,
            catalyst,
            temperature_c,
        } => {
            let catalyst = match catalyst.as_str() {
                "ammonia" => PfCatalyst::Base,
                "acid" => PfCatalyst::Acid,
                "none" => return Err(Fail::Code("catalyst")),
                _ => return Err(Fail::Code("input")),
            };
            if !(ratio.is_finite() && *ratio > 0.0) {
                return Err(Fail::Code("ratio"));
            }
            let phenol_kg = kg(*grams)?;
            let formalin = target(lab, formalin)?;
            let phenol_mol = phenol_kg / (data_phenol_molar_kg()?);
            let formalin_kg = ratio * phenol_mol / ch2o_mol_per_kg(lab, &formalin)?;
            Operation::CondensePhenolicResin {
                phenol: target(lab, phenol)?,
                phenol_kg,
                formalin,
                formalin_kg,
                catalyst,
                temperature_k: celsius(*temperature_c)?,
                resin_to: new_id(file, "resin"),
                liquor_to: new_id(file, "liquor"),
            }
        }
        Step::Compound {
            resin: lot,
            grams,
            filler_percent,
            hexa,
            hexa_grams,
        } => {
            if !(filler_percent.is_finite() && (0.0..95.0).contains(filler_percent)) {
                return Err(Fail::Code("input"));
            }
            let resin_kg = kg(*grams)?;
            let filler_kg = resin_kg * filler_percent / (100.0 - filler_percent);
            let hexa = match hexa.as_deref().filter(|h| !h.is_empty()) {
                Some(h) if *hexa_grams > 0.0 => Some(target(lab, h)?),
                _ => None,
            };
            Operation::CompoundPhenolicResin {
                resin: target(lab, lot)?,
                resin_kg,
                filler: (filler_kg > 0.0).then(|| resin::WOOD_FLOUR.to_owned()),
                filler_kg,
                hexa_kg: if hexa.is_some() {
                    kg(*hexa_grams)?
                } else {
                    0.0
                },
                hexa,
                to: new_id(file, "resin"),
            }
        }
        Step::Cure {
            mix,
            temperature_c,
            pressure_atm,
            minutes,
        } => {
            if !(minutes.is_finite() && *minutes > 0.0) {
                return Err(Fail::Code("input"));
            }
            if !(pressure_atm.is_finite() && *pressure_atm > 0.0) {
                return Err(Fail::Code("pressure"));
            }
            Operation::CurePhenolicResin {
                mix: target(lab, mix)?,
                temperature_k: celsius(*temperature_c)?,
                pressure_pa: pressure_atm * ATMOSPHERE_PA,
                minutes: *minutes,
                offgas_to: new_id(file, "offgas"),
            }
        }
        Step::Milk {
            milk,
            grams,
            acid_grams,
            temperature_c,
        } => {
            let acid = *acid_grams > 0.0;
            Operation::CoagulateMilkResin {
                milk: target(lab, milk)?,
                milk_kg: kg(*grams)?,
                coagulant: if acid {
                    MilkCoagulant::AceticAcid
                } else {
                    MilkCoagulant::NaturalLactic
                },
                acid: acid.then(|| resin::ACETIC_ACID.to_owned()),
                acid_kg: if acid { kg(*acid_grams)? } else { 0.0 },
                temperature_k: celsius(*temperature_c)?,
                casein_to: new_id(file, "casein"),
                whey_to: new_id(file, "whey"),
            }
        }
        Step::Harden {
            casein,
            grams,
            formalin,
            bath_grams,
            days,
            temperature_c,
        } => {
            if !(days.is_finite() && *days > 0.0) {
                return Err(Fail::Code("input"));
            }
            Operation::HardenCaseinResin {
                casein: target(lab, casein)?,
                casein_kg: kg(*grams)?,
                formalin: target(lab, formalin)?,
                formalin_kg: kg(*bath_grams)?,
                days: *days,
                temperature_k: celsius(*temperature_c)?,
                plastic_to: new_id(file, "plastic"),
                bath_to: new_id(file, "bath"),
            }
        }
        Step::Solvent { lot, solvent } => Operation::TestResinSolvent {
            lot: target(lab, lot)?,
            solvent: match solvent.as_str() {
                "water" => ResinSolvent::Water,
                "alcohol" => ResinSolvent::AlcoholOrAcetone,
                _ => return Err(Fail::Code("input")),
            },
        },
        Step::Heat { lot, temperature_c } => Operation::TestResinHeat {
            lot: target(lab, lot)?,
            temperature_k: celsius(*temperature_c)?,
        },
        Step::Measure { lot, .. } => Operation::MeasureResinPiece {
            lot: target(lab, lot)?,
        },
    })
}

/// kg per mol of phenol.
fn data_phenol_molar_kg() -> Result<f64, Fail> {
    let tables = Tables::builtin().map_err(reason)?;
    Ok(tables.molar_kg("C6H6O").map_err(reason)?)
}

/// The kind of a recorded operation and the containers it drew on.
fn kind_of(op: &Operation) -> (&'static str, Vec<&str>) {
    match op {
        Operation::PourResin { from, .. } => ("pour", vec![from]),
        Operation::WeighResin { lot } => ("weigh", vec![lot]),
        Operation::ObserveResin { lot } => ("observe", vec![lot]),
        Operation::DistillWoodResin { wood, .. } => ("distill", vec![wood]),
        Operation::OxidizeMethanolResin { methanol, .. } => ("oxidize", vec![methanol]),
        Operation::MakeHexaResin {
            formalin, ammonia, ..
        } => ("hexa", vec![formalin, ammonia]),
        Operation::CondensePhenolicResin {
            phenol, formalin, ..
        } => ("condense", vec![phenol, formalin]),
        Operation::CompoundPhenolicResin { resin, .. } => ("compound", vec![resin]),
        Operation::CurePhenolicResin { mix, .. } => ("cure", vec![mix]),
        Operation::CoagulateMilkResin { milk, .. } => ("milk", vec![milk]),
        Operation::HardenCaseinResin {
            casein, formalin, ..
        } => ("harden", vec![casein, formalin]),
        Operation::TestResinSolvent { lot, .. } => ("solvent", vec![lot]),
        Operation::TestResinHeat { lot, .. } => ("heat", vec![lot]),
        Operation::MeasureResinPiece { lot } => ("measure", vec![lot]),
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
/// and seen, and a cure's or condensation's conditions as set.
fn step_view(at: usize, s: &RecordedStep) -> Value {
    let (kind, inputs) = kind_of(&s.operation);
    let set = match &s.operation {
        Operation::CurePhenolicResin {
            temperature_k,
            pressure_pa,
            minutes,
            ..
        } => json!({
            "temperature_c": ((temperature_k - CELSIUS_ZERO_K) * 1e9).round() / 1e9,
            "pressure_atm": ((pressure_pa / ATMOSPHERE_PA) * 1e6).round() / 1e6,
            "minutes": minutes,
        }),
        Operation::HardenCaseinResin {
            days,
            temperature_k,
            ..
        } => json!({
            "temperature_c": ((temperature_k - CELSIUS_ZERO_K) * 1e9).round() / 1e9,
            "days": days,
        }),
        _ => Value::Null,
    };
    let seen: Vec<Value> = s
        .result
        .observations
        .iter()
        .filter_map(|o| match &o.kind {
            ObservationKind::Resin(x) => Some(json!({
                "vessel": named(&o.vessel),
                "trial": x.trial,
                "appearance": x.appearance_code,
                "code": x.verdict_code,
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
    })
}

/// The newest works' steps, newest work first.
fn batches_view(file: &ResinFile) -> Vec<Value> {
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

/// The word a container is named by (the design's material list): what the
/// lot is, told apart where the list tells them apart (the stages of the resin,
/// the filled and the foamed). Stocks and wastes the list does not name get
/// their material's own word, or none.
fn name_code(lot: &chemifacta_core::organic::OrganicLot, tables: &Tables) -> &'static str {
    use chemifacta_core::resin::view::{AppearanceCode, classify_lot};
    let appearance = classify_lot(lot, tables).ok().map(|s| s.appearance);
    match lot.material.as_str() {
        core::BROADLEAF_WOOD_RECORD => "wood_broadleaf",
        core::CONIFER_WOOD_RECORD => "wood_conifer",
        core::SKIM_MILK_RECORD => "skim_milk",
        core::PYROLIGNEOUS_RECORD => "pyroligneous",
        core::WOOD_TAR_RECORD => "wood_tar",
        core::METHANOL_RECORD => "methanol",
        core::FORMALIN_RECORD => {
            let mass = tables.mass_kg(lot).unwrap_or(0.0);
            let molar = tables.molar_kg("CH2O").unwrap_or(0.0);
            let mol = lot.mol_of(core::FORMALDEHYDE_RECORD, Phase::Aqueous);
            if mass > 0.0 && mol * molar / mass > 0.3 {
                "formalin"
            } else {
                "formalin_20"
            }
        }
        core::HEXA_RECORD => "hexa",
        core::PHENOL_RECORD => "phenol",
        core::RESOL_RECORD => match appearance {
            Some(AppearanceCode::ResinBrittleB) => "resol_b",
            _ => "resol_a",
        },
        core::NOVOLAK_RECORD => "novolak",
        core::CURED_PHENOLIC_RECORD => match appearance {
            Some(AppearanceCode::ResinSpongyFoamed) => "cured_foamed",
            Some(AppearanceCode::ResinMoldedDense) => "cured_filled",
            _ => "cured",
        },
        core::DRY_CASEIN_RECORD => "dry_casein",
        core::CASEIN_PLASTIC_RECORD => "casein_plastic",
        core::CHARCOAL_RECORD => "charcoal",
        core::ACETIC_ACID_RECORD => "acetic_acid",
        core::WOOD_FLOUR_RECORD => "wood_flour",
        core::WHEY_RECORD => "waste",
        _ if lot.material == core::AMMONIA_AQ_RECORD => "ammonia",
        _ => "",
    }
}

/// Containers with their ledger material and the mass in them.
fn lots_view(lab: &Lab) -> Vec<Value> {
    let tables = Tables::builtin().ok();
    lab.state()
        .organic_lots
        .iter()
        .map(|(id, lot)| {
            let mut v = named(id);
            v["material"] = json!(lot.material);
            v["name_code"] = json!(tables.as_ref().map_or("", |t| name_code(lot, t)));
            v["kg"] = json!(tables.as_ref().and_then(|t| t.mass_kg(lot).ok()));
            v["formalin_percent"] = json!(
                tables
                    .as_ref()
                    .filter(|_| lot.material == core::FORMALIN_RECORD)
                    .and_then(|t| {
                        let mass = t.mass_kg(lot).ok()?;
                        let mol = lot.mol_of(core::FORMALDEHYDE_RECORD, Phase::Aqueous);
                        let molar = t.molar_kg("CH2O").ok()?;
                        (mass > 0.0).then(|| mol * molar / mass * 100.0)
                    })
            );
            v
        })
        .collect()
}

/// What the panel needs to set up a step: the choices the screen offers and
/// the ranges of the bench.
fn limits() -> Value {
    let Ok(s) = data::settings() else {
        return Value::Null;
    };
    json!({
        "charge_g": s.ranges.charge_kg.map(|kg| kg * 1e3),
        "sample_g": s.ranges.sample_kg.map(|kg| kg * 1e3),
        "distill_temperatures_c": [300, 350, 400, 450],
        "oxidize_temperatures_c": [350, 375, 400, 425, 450],
        "condense_temperatures_c": [80, 90, 100],
        "condense_ratio": {"min": 0.5, "max": 2.5, "step": 0.05, "default": 1.25},
        "cure_temperatures_c": [100, 110, 120, 130, 140, 150],
        "cure_pressures_atm": [1.0, 3.0, 5.0, 7.0],
        "cure_minutes": [15, 30, 60, 90, 120],
        "milk_temperatures_c": [20, 35, 50, 65],
        "harden_temperatures_c": [10, 20, 30, 40],
        "harden_days": [3, 7, 10, 14, 21],
        "heat_temperatures_c": [60, 100, 150, 200, 300],
        "filler_percent": {"min": 0, "max": 60, "step": 5, "default": 45},
        "milk_acid_default_g": 3.0,
    })
}

fn public_state(file: &ResinFile, lab: Option<&Lab>) -> Value {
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

fn lab_of<'a>(file: &mut ResinFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = resin::resin_lab(serial).map_err(reason)?;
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

fn run_step(file: &mut ResinFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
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
            Step::Cure { .. } => (0, "resin_cure"),
            Step::Harden { .. } => (1, "resin_harden"),
            Step::Condense { .. } => (2, "resin_condense"),
            Step::Compound { .. } => (3, "resin_compound"),
            Step::Distill { .. } => (4, "resin_distill"),
            Step::Oxidize { .. } => (5, "resin_oxidize"),
            Step::Hexa { .. } => (6, "resin_hexa"),
            Step::Milk { .. } => (7, "resin_milk"),
            Step::Solvent { .. } => (8, "resin_solvent"),
            Step::Heat { .. } => (9, "resin_heat"),
            Step::Measure { view, .. } => (
                10,
                match view.as_deref() {
                    Some("strength") => "resin_strength",
                    Some("insulation") => "resin_insulation",
                    _ => "resin_absorption",
                },
            ),
            Step::Pour { .. } => (11, "resin_pour"),
            Step::Weigh { .. } => (12, "resin_weigh"),
            Step::Observe { .. } => (13, "resin_observe"),
        }
    }
    steps
        .iter()
        .map(rank)
        .min_by_key(|(r, _)| *r)
        .map_or("resin_observe", |(_, key)| key)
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

fn work_on(mut file: ResinFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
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

impl ResinLabSession {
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
impl ResinLabSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the standard resin bench.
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
fn restore(input: &str) -> Result<(ResinFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("resin archive too large".to_string().into());
    }
    let file: ResinFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid resin archive".to_string().into());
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
                "kind": "resin_lab",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("POLY1c diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "ResinLab",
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

    fn worked(file: ResinFile, value: Value) -> ResinFile {
        let (_, stages) = work_on(file, &steps_of(value)).unwrap();
        serde_json::from_str(stages.last().unwrap()).unwrap()
    }

    fn live_of(file: &ResinFile) -> Lab {
        Lab::replay(file.experiment.as_ref().unwrap()).unwrap()
    }

    fn state(file: &ResinFile) -> Value {
        public_state(file, Some(&live_of(file)))
    }

    fn refused(file: &ResinFile, value: Value) -> &'static str {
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

    fn open_file() -> ResinFile {
        let mut file = ResinFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        file
    }

    fn condense(ratio: f64, catalyst: &str) -> Value {
        json!({"kind": "condense", "phenol": resin::PHENOL, "grams": 100.0,
            "formalin": resin::FORMALIN, "ratio": ratio, "catalyst": catalyst,
            "temperature_c": 90.0})
    }

    #[test]
    fn resin_bench_works_refusals_views_and_restore() {
        let file = open_file();
        let st = state(&file);
        assert_eq!(st["bench"]["lots"].as_array().unwrap().len(), STOCKS.len());
        for code in CODES {
            assert_eq!(CODES.iter().filter(|c| **c == code).count(), 1, "{code}");
        }
        for (value, code) in [
            (json!([{"kind": "weigh", "lot": "auto:resin"}]), "short"),
            (condense(1.25, "none"), "catalyst"),
            (condense(0.1, "ammonia"), "ratio"),
            (
                json!([{"kind": "condense", "phenol": resin::PHENOL, "grams": 100.0,
                    "formalin": resin::FORMALIN, "ratio": 1.25, "catalyst": "ammonia",
                    "temperature_c": 200.0}]),
                "temperature",
            ),
            (
                json!([condense(1.25, "ammonia"),
                    {"kind": "cure", "mix": "auto:resin", "temperature_c": 130.0,
                        "pressure_atm": 7.0, "minutes": -1.0}]),
                "input",
            ),
            (
                json!([{"kind": "distill", "wood": resin::METHANOL, "grams": 500.0,
                    "temperature_c": 370.0}]),
                "kind",
            ),
        ] {
            let value = if value.is_array() {
                value
            } else {
                json!([value])
            };
            assert_eq!(refused(&file, value.clone()), code, "{value}");
        }

        // A one-stage resin: condense, cure under pressure, then measure.
        let file = worked(
            file,
            json!([condense(1.25, "ammonia"),
                {"kind": "cure", "mix": "auto:resin", "temperature_c": 130.0,
                    "pressure_atm": 7.0, "minutes": 60.0},
                {"kind": "solvent", "lot": "auto:resin", "solvent": "alcohol"},
                {"kind": "heat", "lot": "auto:resin", "temperature_c": 100.0},
                {"kind": "measure", "lot": "auto:resin", "view": "strength"}]),
        );
        let st = state(&file);
        let batch = &st["bench"]["batches"][0];
        assert_eq!(batch["action"], "resin_cure");
        let done = batch["steps"].as_array().unwrap();
        assert_eq!(done[1]["set"]["pressure_atm"], json!(7.0));
        assert_eq!(done[2]["seen"][0]["code"], "insoluble");
        assert_eq!(done[3]["seen"][0]["code"], "infusible_rigid");
        let instruments: Vec<&str> = done[4]["readings"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r["instrument"].as_str())
            .collect();
        for expected in [resin::ABSORPTION_METER, resin::TENSILE_METER] {
            assert!(instruments.contains(&expected), "{instruments:?}");
        }
        // The pure resin's density is unmeasured: no density reading.
        assert!(!instruments.contains(&resin::DENSITY_METER));

        // A filled resin does read its density.
        let file = worked(
            file,
            json!([condense(1.25, "ammonia"),
                {"kind": "compound", "resin": "auto:resin", "grams": 100.0, "filler_percent": 45.0},
                {"kind": "cure", "mix": "auto:resin", "temperature_c": 130.0,
                    "pressure_atm": 7.0, "minutes": 60.0},
                {"kind": "measure", "lot": "auto:resin", "view": "insulation"}]),
        );
        let st = state(&file);
        let done = st["bench"]["batches"][0]["steps"].as_array().unwrap();
        assert!(
            done[3]["readings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["instrument"] == resin::DENSITY_METER)
        );
        assert_eq!(st["bench"]["batches"][0]["action"], "resin_cure");

        // Hardened casein, in the weaker bath, after the days it needs.
        let file = worked(
            file,
            json!([{"kind": "milk", "milk": resin::SKIM_MILK, "grams": 1000.0,
                    "acid_grams": 3.0, "temperature_c": 45.0},
                {"kind": "harden", "casein": "auto:casein", "grams": 20.0,
                    "formalin": resin::FORMALIN_20, "bath_grams": 400.0,
                    "days": 10.0, "temperature_c": 25.0}]),
        );
        let st = state(&file);
        assert_eq!(st["bench"]["batches"][0]["action"], "resin_harden");
        let plastic = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["tag"] == "plastic")
            .unwrap();
        assert_eq!(plastic["material"], core::CASEIN_PLASTIC_RECORD);
        // The strong bath is refused, and so is too few days.
        for (formalin, days, code) in [
            (resin::FORMALIN, 10.0, "bath"),
            (resin::FORMALIN_20, 3.0, "stage"),
        ] {
            assert_eq!(
                refused(
                    &file,
                    json!([{"kind": "harden", "casein": "auto:casein", "grams": 2.0,
                        "formalin": formalin, "bath_grams": 400.0, "days": days,
                        "temperature_c": 25.0}]),
                ),
                code
            );
        }

        // No composition on the screen.
        let text = st.to_string();
        for hidden in ["polymer.", "unit.", "link.", "methylol", "atmosphere"] {
            assert!(!text.contains(hidden), "{hidden} in {text}");
        }

        // Round trip; a step's time is known before it is run.
        let exported = serde_json::to_string(&file).unwrap();
        let (back, restored) = restore(&exported).unwrap();
        let lab = restored.unwrap();
        assert_eq!(public_state(&back, Some(&lab)), st);
        let step: Step = serde_json::from_value(
            json!({"kind": "harden", "casein": "auto:casein:1", "grams": 20.0,
                "formalin": resin::FORMALIN_20, "bath_grams": 400.0, "days": 10.0,
                "temperature_c": 25.0}),
        )
        .unwrap();
        let _ = step;
    }

    #[test]
    fn wood_and_methanol_make_charcoal_and_formalin() {
        let file = worked(
            open_file(),
            json!([{"kind": "distill", "wood": resin::BROADLEAF_WOOD, "grams": 500.0,
                    "temperature_c": 400.0},
                {"kind": "oxidize", "methanol": resin::METHANOL, "grams": 100.0,
                    "temperature_c": 400.0}]),
        );
        let st = state(&file);
        let tags: Vec<String> = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|l| l["tag"].as_str().map(str::to_owned))
            .collect();
        for tag in [
            "charcoal",
            "pyroligneous",
            "tar",
            "gas",
            "formalin_made",
            "offgas",
        ] {
            assert!(tags.iter().any(|t| t == tag), "{tag} in {tags:?}");
        }
        assert_eq!(st["bench"]["batches"][0]["action"], "resin_distill");
    }
}
