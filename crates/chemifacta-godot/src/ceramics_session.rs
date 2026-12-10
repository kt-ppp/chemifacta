//! CER1c orchestration boundary: the ceramics panel 「窯業の実験」 and its two
//! benches, glass (weigh a batch, melt it in a crucible, form, anneal or
//! cool in the air, observe, weigh) and lime and binders (take a sample,
//! burn, slake, mix a mortar, mould specimens, cure them, test their
//! strength, observe, weigh); docs/design/cer1c-screens.md. The chemistry is
//! `chemifacta_core::glass` and `chemifacta_core::lime` on the CER1b-1 and
//! CER1b-2 benches.
//!
//! Returns numbers, codes, container IDs, ledger material records and what
//! is seen of a lot (the player's observations), never a lot's composition
//! or a model result. The complete laboratory records stay in this backend
//! archive and are replay-validated on restore.
//!
//! The experiments are research work (RT1), as on the metallurgy panel:
//! `work_now` / `start_work` carry out a list of steps on a copy of the
//! benches (replayed from their records) and return the export before and
//! after each step; the research queue hands the last one back when the work
//! has finished. Receiving a sample (from a survey or the warehouse) is
//! immediate (no bench time).
use std::collections::BTreeMap;

use chemifacta_core::{
    glass::model::{Cooling, MeltSettings},
    lime::{
        LimeState,
        calcine::{CalcineSettings, Ventilation},
        mortar::Shape,
        slake::SlakeSettings,
    },
    porcelain::FireSettings,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, glass, lime,
    porcelain,
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::OnceLock;

/// Kelvin at 0 ℃.
const CELSIUS_ZERO_K: f64 = 273.15;
/// The moulds of the panel's specimens other than the briquette, m [provisional:
/// the design has no size inputs; the sizes of the CER1b-2 series and tests:
/// the 40 x 40 x 160 mm prism, Oliveira et al.'s 36 x 72 mm cylinder, an
/// 8 mm slab 38 mm wide].
const PRISM_M: [f64; 3] = [0.04, 0.04, 0.16];
const CYLINDER_M: [f64; 2] = [0.036, 0.072];
const SLAB_M: [f64; 2] = [0.008, 0.038];
/// The glass batch's stocks by their role, for the batch guide: the glass a
/// weighed gram of each leaves when its carbonate is decomposed (sand and
/// cullet as they are, soda ash as Na2O, limestone as CaO; from the named
/// material, never the lot's composition).
const GLASS_ROLES: [&str; 4] = ["sand", "soda_ash", "limestone", "cullet"];
const MORTAR_ROLES: [&str; 3] = ["binder", "sand", "water"];
/// GEO1d-3b: the porcelain bench's rows (the body's and the glaze's stocks by their role).
const BODY_ROLES: [&str; 6] = [
    "kaolin",
    "flint",
    "potash_feldspar",
    "soda_feldspar",
    "mica",
    "whiting",
];
const GLAZE_ROLES: [&str; 5] = [
    "kaolin",
    "flint",
    "potash_feldspar",
    "soda_feldspar",
    "whiting",
];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CeramicsFile {
    serial: u64,
    glass: Option<ExperimentRecord>,
    lime: Option<ExperimentRecord>,
    /// The role of each weighing into a glass batch (batch container ->
    /// roles in the order weighed), for the batch guide.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    batch_roles: BTreeMap<String, Vec<String>>,
    /// The research notebook's claims the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    glass_claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lime_claim: Option<u64>,
    /// GEO1d-3b: the porcelain bench (made on first use) and its notebook claim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    porcelain: Option<ExperimentRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    porcelain_claim: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Glass,
    Lime,
    Porcelain,
}

impl Side {
    fn prefix(self) -> &'static str {
        match self {
            Side::Glass => "cer",
            Side::Lime => "lime",
            Side::Porcelain => "por",
        }
    }
    fn kind(self) -> &'static str {
        match self {
            Side::Glass => "glass",
            Side::Lime => "lime",
            Side::Porcelain => "porcelain",
        }
    }
    fn parse(text: &str) -> Result<Self, Fail> {
        match text {
            "glass" => Ok(Side::Glass),
            "lime" => Ok(Side::Lime),
            "porcelain" => Ok(Side::Porcelain),
            _ => Err(Fail::Code(Side::Glass, "input")),
        }
    }
}

/// One weighing of a batch or a mortar: a lot of the bench, grams, and the
/// row it was weighed in (`GLASS_ROLES`, `MORTAR_ROLES`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    from: String,
    grams: f64,
    role: String,
}

/// One step of the panel's work (the screen sends a JSON array of these).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// 「配合を量る」: each row into a new glass batch.
    Batch {
        rows: Vec<Row>,
    },
    /// 「るつぼで溶かす」 the newest batch.
    Melt {
        temperature_c: f64,
        hold_minutes: f64,
    },
    /// 「成形する」 the newest melt.
    Form {
        temperature_c: f64,
    },
    /// 「徐冷する」 the newest piece (or the melt in its crucible).
    Anneal {
        hold_c: f64,
        hold_minutes: f64,
    },
    /// 「空気中で冷ます」.
    CoolInAir,
    /// 「観察する」「量る」 the newest piece or melt.
    ObserveGlass,
    WeighGlass,
    /// 「試料を量り取る」 from a lime bench lot into a new crucible charge.
    Sample {
        from: String,
        grams: f64,
    },
    /// 「焼く」 the newest charge.
    Calcine {
        temperature_c: f64,
        hold_minutes: f64,
        covered: bool,
    },
    /// 「消化する」 the newest burnt lot (or a quicklime charge).
    Slake {
        water_grams: f64,
        wait_minutes: f64,
    },
    /// 「練る」: each row into a new mortar.
    Mortar {
        rows: Vec<Row>,
    },
    /// 「成形する」 the newest mortar: `shape` is `briquette`, `prism`,
    /// `cylinder`, `slab_one` or `slab_two`.
    Mould {
        shape: String,
        count: u32,
        demould_hours: f64,
    },
    /// 「養生する」 the newest specimens at `place` (`air`, `moist`,
    /// `sealed`, `water`) for `days`.
    Cure {
        place: String,
        days: f64,
    },
    /// 「強度を試す」 the next unbroken specimen (`tension`, `compression`).
    Test {
        mode: String,
    },
    /// 「観察する」「量る」 the newest lime lot (burnt, slaked, a specimen).
    ObserveLime,
    WeighLime,
    /// GEO1d-3b 「素地を量る」: each row into a new body.
    Body {
        rows: Vec<Row>,
    },
    /// 「釉を量る」: each row into a new glaze.
    GlazeMix {
        rows: Vec<Row>,
    },
    /// 「素地を焼く」 the newest body in the kiln.
    FireBody {
        temperature_c: f64,
        hold_minutes: f64,
    },
    /// 「釉をかけて焼く」 the newest glaze on the newest fired piece.
    FireGlaze {
        temperature_c: f64,
        hold_minutes: f64,
    },
    /// 「観察する」「量る」「吸水を試す」 the newest piece.
    ObservePorcelain,
    WeighPorcelain,
    Absorption,
}

impl Step {
    fn side(&self) -> Side {
        match self {
            Step::Batch { .. }
            | Step::Melt { .. }
            | Step::Form { .. }
            | Step::Anneal { .. }
            | Step::CoolInAir
            | Step::ObserveGlass
            | Step::WeighGlass => Side::Glass,
            Step::Body { .. }
            | Step::GlazeMix { .. }
            | Step::FireBody { .. }
            | Step::FireGlaze { .. }
            | Step::ObservePorcelain
            | Step::WeighPorcelain
            | Step::Absorption => Side::Porcelain,
            _ => Side::Lime,
        }
    }
}

/// A refusal the screen words (bench and code), or an internal problem.
#[derive(Debug)]
enum Fail {
    Code(Side, &'static str),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

type Work = crate::background::Background<Result<(String, Vec<String>), Fail>>;

/// The benches replayed from their records (made on first use).
#[derive(Default)]
struct Live {
    glass: Option<Lab>,
    lime: Option<Lab>,
    porcelain: Option<Lab>,
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct CeramicsSession {
    file: CeramicsFile,
    live: Live,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for CeramicsSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: CeramicsFile::default(),
            live: Live::default(),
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

fn classify(side: Side, error: LabError) -> Fail {
    let code = match side {
        Side::Glass => crate::glass_session::refusal(&error),
        Side::Lime => crate::lime_session::refusal(&error),
        Side::Porcelain => crate::ceramics_porcelain::refusal(&error),
    };
    match code {
        Some(code) => Fail::Code(side, code),
        None => Fail::Other(error.to_string()),
    }
}

fn record(file: &CeramicsFile, side: Side) -> Option<&ExperimentRecord> {
    match side {
        Side::Glass => file.glass.as_ref(),
        Side::Lime => file.lime.as_ref(),
        Side::Porcelain => file.porcelain.as_ref(),
    }
}

fn steps(file: &CeramicsFile, side: Side) -> &[chemifacta_lab::RecordedStep] {
    record(file, side).map_or(&[], |r| &r.steps[..])
}

fn lab_of<'a>(
    file: &mut CeramicsFile,
    live: &'a mut Live,
    side: Side,
) -> Result<&'a mut Lab, Fail> {
    let slot = match side {
        Side::Glass => &mut live.glass,
        Side::Lime => &mut live.lime,
        Side::Porcelain => &mut live.porcelain,
    };
    if slot.is_none() {
        let lab = match record(file, side) {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = match side {
                    Side::Glass => glass::glass_lab(serial),
                    Side::Lime => lime::lime_lab(serial),
                    Side::Porcelain => porcelain::porcelain_lab(serial),
                }
                .map_err(reason)?;
                file.serial = serial;
                match side {
                    Side::Glass => file.glass = Some(lab.record()),
                    Side::Lime => file.lime = Some(lab.record()),
                    Side::Porcelain => file.porcelain = Some(lab.record()),
                }
                lab
            }
        };
        *slot = Some(lab);
    }
    slot.as_mut()
        .ok_or_else(|| Fail::Other("no laboratory".into()))
}

fn execute(
    file: &mut CeramicsFile,
    live: &mut Live,
    side: Side,
    op: Operation,
) -> Result<(), Fail> {
    let lab = lab_of(file, live, side)?;
    lab.execute(op).map_err(|e| classify(side, e))?;
    let r = lab.record();
    match side {
        Side::Glass => file.glass = Some(r),
        Side::Lime => file.lime = Some(r),
        Side::Porcelain => file.porcelain = Some(r),
    }
    Ok(())
}

/// A new container `<prefix>-<tag>-<n>` (n: the step it is made in).
fn new_id(file: &CeramicsFile, side: Side, tag: &str) -> String {
    format!("{}-{tag}-{}", side.prefix(), steps(file, side).len() + 1)
}

/// The container's role: the standard stocks by name, else the tag of
/// `<prefix>-<tag>-<n>[-<k>]`.
fn tag_of(id: &str) -> &str {
    match id {
        glass::SAND => "sand",
        glass::SODA_ASH => "soda_ash",
        glass::LIMESTONE => "limestone",
        glass::CULLET => "cullet",
        lime::LIMESTONE => "limestone",
        lime::CLAYEY_LIMESTONE => "clayey",
        lime::QUICKLIME => "quicklime",
        lime::HYDRATE => "hydrate",
        lime::SAND => "sand",
        lime::WATER => "water",
        porcelain::KAOLIN => "kaolin",
        porcelain::FLINT => "flint",
        porcelain::POTASH_FELDSPAR => "potash_feldspar",
        porcelain::SODA_FELDSPAR => "soda_feldspar",
        porcelain::MICA => "mica",
        porcelain::WHITING => "whiting",
        porcelain::WATER => "water",
        _ => id
            .strip_prefix("cer-")
            .or_else(|| id.strip_prefix("lime-"))
            .or_else(|| id.strip_prefix("por-"))
            .and_then(|rest| rest.split('-').next())
            .unwrap_or("stock"),
    }
}

/// The step a container was made in (0: a stock).
fn made_in(id: &str) -> usize {
    id.split('-')
        .find_map(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

fn lot_kg(lab: &Lab, id: &str) -> Option<f64> {
    lab.state().lots.get(id)?.mass_kg(elements()).ok()
}

/// The newest container on the bench with one of `tags`.
fn newest(lab: &Lab, tags: &[&str], keep: impl Fn(&str) -> bool) -> Option<String> {
    lab.state()
        .lots
        .keys()
        .filter(|id| tags.contains(&tag_of(id)) && keep(id))
        .max_by_key(|id| (made_in(id), (*id).clone()))
        .cloned()
}

fn specimen_unbroken(lab: &Lab, id: &str) -> bool {
    matches!(&lab.state().lots.get(id).and_then(|l| l.lime.as_ref()),
        Some(LimeState::Specimen(s)) if !s.broken)
}

/// The newest set of specimens (`lime-specimen-<n>-<k>`), in order.
fn specimen_set(lab: &Lab) -> Vec<String> {
    let Some(set) = lab
        .state()
        .lots
        .keys()
        .filter(|id| tag_of(id) == "specimen")
        .map(|id| made_in(id))
        .max()
    else {
        return Vec::new();
    };
    let mut ids: Vec<String> = lab
        .state()
        .lots
        .keys()
        .filter(|id| tag_of(id) == "specimen" && made_in(id) == set)
        .cloned()
        .collect();
    ids.sort_by_key(|id| specimen_number(id));
    ids
}

fn specimen_number(id: &str) -> u32 {
    id.rsplit('-')
        .next()
        .and_then(|k| k.parse().ok())
        .unwrap_or(0)
}

/// The lime lot the screen's 「観察する」「量る」 mean: the newest of the
/// burnt and slaked lots and the newest specimens (the first unbroken one,
/// else the last).
fn lime_target(lab: &Lab) -> Option<String> {
    let set = specimen_set(lab);
    let specimen = set
        .iter()
        .find(|id| specimen_unbroken(lab, id))
        .or(set.last())
        .cloned();
    let other = newest(lab, &["burnt", "slaked"], |_| true);
    match (specimen, other) {
        (Some(s), Some(o)) => Some(if made_in(&s) > made_in(&o) { s } else { o }),
        (s, o) => s.or(o),
    }
}

fn glass_target(lab: &Lab) -> Option<String> {
    newest(lab, &["melt", "piece"], |_| true)
}

fn positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

fn weighings(
    file: &mut CeramicsFile,
    live: &mut Live,
    side: Side,
    rows: &[Row],
    roles: &[&str],
) -> Result<Vec<(String, f64, String)>, Fail> {
    if rows.is_empty() || rows.len() > 8 {
        return Err(Fail::Code(side, "input"));
    }
    let lab = lab_of(file, live, side)?;
    let mut out = Vec::new();
    for row in rows {
        if !roles.contains(&row.role.as_str()) || !row.grams.is_finite() || row.grams < 0.0 {
            return Err(Fail::Code(side, "input"));
        }
        if row.grams == 0.0 {
            continue;
        }
        let available = lot_kg(lab, &row.from).ok_or(Fail::Code(side, "short"))?;
        let kg = row.grams * 1e-3;
        if kg > available * (1.0 + 1e-9) {
            return Err(Fail::Code(side, "short"));
        }
        out.push((row.from.clone(), kg.min(available), row.role.clone()));
    }
    if out.is_empty() {
        return Err(Fail::Code(side, "input"));
    }
    Ok(out)
}

fn run_step(file: &mut CeramicsFile, live: &mut Live, step: &Step) -> Result<(), Fail> {
    let side = step.side();
    let input = || Fail::Code(side, "input");
    lab_of(file, live, side)?;
    match step {
        Step::Batch { rows } => {
            let rows = weighings(file, live, side, rows, &GLASS_ROLES)?;
            let batch = new_id(file, side, "batch");
            for (from, kg, role) in rows {
                execute(
                    file,
                    live,
                    side,
                    Operation::AddToBatch {
                        from,
                        batch: batch.clone(),
                        mass_kg: kg,
                    },
                )?;
                file.batch_roles
                    .entry(batch.clone())
                    .or_default()
                    .push(role);
            }
        }
        Step::Melt {
            temperature_c,
            hold_minutes,
        } => {
            if !temperature_c.is_finite() || !hold_minutes.is_finite() || *hold_minutes < 0.0 {
                return Err(input());
            }
            let lab = lab_of(file, live, side)?;
            let batch = newest(lab, &["batch"], |_| true).ok_or(Fail::Code(side, "short"))?;
            let melt = new_id(file, side, "melt");
            execute(
                file,
                live,
                side,
                Operation::MeltBatch {
                    batch,
                    melt,
                    settings: MeltSettings {
                        temperature_k: temperature_c + CELSIUS_ZERO_K,
                        hold_s: hold_minutes * 60.0,
                    },
                },
            )?;
        }
        Step::Form { temperature_c } => {
            if !temperature_c.is_finite() {
                return Err(input());
            }
            let lab = lab_of(file, live, side)?;
            let Some(target) = glass_target(lab) else {
                return Err(Fail::Code(side, "not_a_melt"));
            };
            if tag_of(&target) == "piece" {
                return Err(Fail::Code(side, "already_worked"));
            }
            let piece = new_id(file, side, "piece");
            execute(
                file,
                live,
                side,
                Operation::FormGlass {
                    melt: target,
                    piece,
                    temperature_k: temperature_c + CELSIUS_ZERO_K,
                },
            )?;
        }
        Step::Anneal {
            hold_c,
            hold_minutes,
        } => {
            if !hold_c.is_finite() || !hold_minutes.is_finite() || *hold_minutes < 0.0 {
                return Err(input());
            }
            let lab = lab_of(file, live, side)?;
            let piece = glass_target(lab).ok_or(Fail::Code(side, "not_a_melt"))?;
            execute(
                file,
                live,
                side,
                Operation::AnnealGlass {
                    piece,
                    cooling: Cooling::Annealed {
                        hold_k: hold_c + CELSIUS_ZERO_K,
                        hold_s: hold_minutes * 60.0,
                    },
                },
            )?;
        }
        Step::CoolInAir => {
            let lab = lab_of(file, live, side)?;
            let piece = glass_target(lab).ok_or(Fail::Code(side, "not_a_melt"))?;
            execute(
                file,
                live,
                side,
                Operation::AnnealGlass {
                    piece,
                    cooling: Cooling::InAir,
                },
            )?;
        }
        Step::ObserveGlass => {
            let lab = lab_of(file, live, side)?;
            let lot = glass_target(lab).ok_or(Fail::Code(side, "not_a_melt"))?;
            execute(file, live, side, Operation::ObserveGlass { lot })?;
        }
        Step::WeighGlass => {
            let lab = lab_of(file, live, side)?;
            let lot = glass_target(lab).ok_or(Fail::Code(side, "not_a_melt"))?;
            execute(
                file,
                live,
                side,
                Operation::WeighLot {
                    lot,
                    instrument: glass::BALANCE.into(),
                },
            )?;
        }
        Step::Sample { from, grams } => {
            if !positive(*grams) {
                return Err(input());
            }
            let lab = lab_of(file, live, side)?;
            let available = lot_kg(lab, from).ok_or(Fail::Code(side, "short"))?;
            let kg = grams * 1e-3;
            if kg > available * (1.0 + 1e-9) {
                return Err(Fail::Code(side, "short"));
            }
            let to = new_id(file, side, "charge");
            execute(
                file,
                live,
                side,
                Operation::SampleLot {
                    from: from.clone(),
                    to,
                    mass_kg: kg.min(available),
                },
            )?;
        }
        Step::Calcine {
            temperature_c,
            hold_minutes,
            covered,
        } => {
            if !temperature_c.is_finite() || !hold_minutes.is_finite() || *hold_minutes < 0.0 {
                return Err(input());
            }
            let lab = lab_of(file, live, side)?;
            let charge = newest(lab, &["charge"], |_| true).ok_or(Fail::Code(side, "short"))?;
            let product = new_id(file, side, "burnt");
            execute(
                file,
                live,
                side,
                Operation::CalcineLot {
                    charge,
                    product,
                    settings: CalcineSettings {
                        temperature_k: temperature_c + CELSIUS_ZERO_K,
                        hold_s: hold_minutes * 60.0,
                        ventilation: if *covered {
                            Ventilation::Covered
                        } else {
                            Ventilation::FurnaceAir
                        },
                    },
                },
            )?;
        }
        Step::Slake {
            water_grams,
            wait_minutes,
        } => {
            if !positive(*water_grams) || !wait_minutes.is_finite() || *wait_minutes < 0.0 {
                return Err(input());
            }
            let lab = lab_of(file, live, side)?;
            let lime_lot = newest(lab, &["burnt", "charge"], |_| true)
                .ok_or(Fail::Code(side, "not_quicklime"))?;
            let available = lot_kg(lab, lime::WATER).unwrap_or(0.0);
            if water_grams * 1e-3 > available * (1.0 + 1e-9) {
                return Err(Fail::Code(side, "short"));
            }
            let product = new_id(file, side, "slaked");
            execute(
                file,
                live,
                side,
                Operation::SlakeLime {
                    lime: lime_lot,
                    water: lime::WATER.into(),
                    water_kg: (water_grams * 1e-3).min(available),
                    product,
                    settings: SlakeSettings {
                        wait_s: wait_minutes * 60.0,
                    },
                },
            )?;
        }
        Step::Mortar { rows } => {
            let rows = weighings(file, live, side, rows, &MORTAR_ROLES)?;
            let mortar = new_id(file, side, "mortar");
            for (from, kg, _) in rows {
                execute(
                    file,
                    live,
                    side,
                    Operation::AddToMortar {
                        from,
                        mortar: mortar.clone(),
                        mass_kg: kg,
                    },
                )?;
            }
        }
        Step::Mould {
            shape,
            count,
            demould_hours,
        } => {
            if !demould_hours.is_finite() || *demould_hours < 0.0 {
                return Err(input());
            }
            let shape = match shape.as_str() {
                "briquette" => Shape::Briquette,
                "prism" => Shape::Prism {
                    a_m: PRISM_M[0],
                    b_m: PRISM_M[1],
                    c_m: PRISM_M[2],
                },
                "cylinder" => Shape::Cylinder {
                    diameter_m: CYLINDER_M[0],
                    height_m: CYLINDER_M[1],
                },
                "slab_one" | "slab_two" => Shape::Slab {
                    thickness_m: SLAB_M[0],
                    side_m: SLAB_M[1],
                    faces: if shape == "slab_one" { 1 } else { 2 },
                },
                _ => return Err(input()),
            };
            let lab = lab_of(file, live, side)?;
            let mortar = newest(lab, &["mortar"], |id| {
                matches!(
                    lab.state().lots.get(id).and_then(|l| l.lime.as_ref()),
                    Some(LimeState::Mortar(_))
                )
            })
            .ok_or(Fail::Code(side, "not_mortar"))?;
            let prefix = new_id(file, side, "specimen");
            execute(
                file,
                live,
                side,
                Operation::MouldSpecimens {
                    mortar,
                    shape,
                    count: *count,
                    demould_s: demould_hours * 3600.0,
                    prefix,
                },
            )?;
        }
        Step::Cure { place, days } => {
            if !days.is_finite() || *days < 0.0 {
                return Err(input());
            }
            let curing = crate::lime_session::place(place)?.ok_or_else(input)?;
            let lab = lab_of(file, live, side)?;
            let specimens: Vec<String> = specimen_set(lab)
                .into_iter()
                .filter(|id| specimen_unbroken(lab, id))
                .collect();
            if specimens.is_empty() {
                return Err(Fail::Code(side, "not_specimen"));
            }
            execute(
                file,
                live,
                side,
                Operation::CureSpecimens {
                    specimens,
                    curing,
                    days: *days,
                },
            )?;
        }
        Step::Test { mode } => {
            let mode = crate::lime_session::mode(mode).ok_or_else(input)?;
            let lab = lab_of(file, live, side)?;
            let set = specimen_set(lab);
            if set.is_empty() {
                return Err(Fail::Code(side, "not_specimen"));
            }
            let specimen = set
                .iter()
                .find(|id| specimen_unbroken(lab, id))
                .cloned()
                .ok_or(Fail::Code(side, "broken"))?;
            execute(file, live, side, Operation::TestStrength { specimen, mode })?;
        }
        Step::ObserveLime => {
            let lab = lab_of(file, live, side)?;
            let lot = lime_target(lab).ok_or(Fail::Code(side, "nothing_to_observe"))?;
            execute(file, live, side, Operation::ObserveLime { lot })?;
        }
        Step::WeighLime => {
            let lab = lab_of(file, live, side)?;
            let lot = lime_target(lab).ok_or(Fail::Code(side, "nothing_to_observe"))?;
            execute(
                file,
                live,
                side,
                Operation::WeighLot {
                    lot,
                    instrument: lime::BALANCE.into(),
                },
            )?;
        }
        Step::Body { rows } => {
            let rows = weighings(file, live, side, rows, &BODY_ROLES)?;
            let body = new_id(file, side, "body");
            for (from, kg, _) in rows {
                execute(
                    file,
                    live,
                    side,
                    Operation::AddToBody {
                        from,
                        body: body.clone(),
                        mass_kg: kg,
                    },
                )?;
            }
        }
        Step::GlazeMix { rows } => {
            let rows = weighings(file, live, side, rows, &GLAZE_ROLES)?;
            let glaze = new_id(file, side, "glaze");
            for (from, kg, _) in rows {
                execute(
                    file,
                    live,
                    side,
                    Operation::AddToGlaze {
                        from,
                        glaze: glaze.clone(),
                        mass_kg: kg,
                    },
                )?;
            }
        }
        Step::FireBody {
            temperature_c,
            hold_minutes,
        } => {
            let settings = kiln(*temperature_c, *hold_minutes).ok_or_else(input)?;
            let lab = lab_of(file, live, side)?;
            let body = newest(lab, &["body"], |_| true).ok_or(Fail::Code(side, "no_body"))?;
            let piece = new_id(file, side, "piece");
            execute(
                file,
                live,
                side,
                Operation::FireBody {
                    body,
                    piece,
                    settings,
                },
            )?;
        }
        Step::FireGlaze {
            temperature_c,
            hold_minutes,
        } => {
            let settings = kiln(*temperature_c, *hold_minutes).ok_or_else(input)?;
            let lab = lab_of(file, live, side)?;
            let piece = newest(lab, &["piece"], |_| true).ok_or(Fail::Code(side, "no_piece"))?;
            let glaze = newest(lab, &["glaze"], |_| true).ok_or(Fail::Code(side, "no_glaze"))?;
            execute(
                file,
                live,
                side,
                Operation::GlazePiece {
                    piece,
                    glaze,
                    settings,
                },
            )?;
        }
        Step::ObservePorcelain => {
            let lab = lab_of(file, live, side)?;
            let lot = newest(lab, &["piece"], |_| true).ok_or(Fail::Code(side, "no_piece"))?;
            execute(file, live, side, Operation::ObservePorcelain { lot })?;
        }
        Step::WeighPorcelain => {
            let lab = lab_of(file, live, side)?;
            let lot = weigh_target(lab).ok_or(Fail::Code(side, "no_piece"))?;
            execute(
                file,
                live,
                side,
                Operation::WeighLot {
                    lot,
                    instrument: porcelain::BALANCE.into(),
                },
            )?;
        }
        Step::Absorption => {
            let lab = lab_of(file, live, side)?;
            let lot = newest(lab, &["piece"], |_| true).ok_or(Fail::Code(side, "no_piece"))?;
            execute(file, live, side, Operation::TestAbsorption { lot })?;
        }
    }
    Ok(())
}

/// The kiln's setting from the screen's ℃ and minutes (`None`: not a finite number or a
/// negative hold).
fn kiln(temperature_c: f64, hold_minutes: f64) -> Option<FireSettings> {
    (temperature_c.is_finite() && hold_minutes.is_finite() && hold_minutes >= 0.0).then_some(
        FireSettings {
            temperature_k: temperature_c + CELSIUS_ZERO_K,
            hold_s: hold_minutes * 60.0,
        },
    )
}

/// What the porcelain screen's 「量る」 weighs: the newer of the newest piece and body.
fn weigh_target(lab: &Lab) -> Option<String> {
    newest(lab, &["piece", "body"], |_| true)
}

fn reading(m: &Measurement) -> Value {
    json!({"value": m.value, "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error, "resolution": m.resolution})
}

/// The glass a weighed gram of a row leaves (named material, not the lot).
fn glass_factor(role: &str) -> Result<f64, Fail> {
    let mass = |formula: &str| -> Result<f64, Fail> {
        Ok(
            chemifacta_core::formula::Formula::parse(formula, elements())
                .map_err(reason)?
                .molar_mass(elements())
                .map_err(reason)?
                .0,
        )
    };
    Ok(match role {
        "soda_ash" => mass("Na2O")? / mass("Na2CO3")?,
        "limestone" => mass("CaO")? / mass("CaCO3")?,
        _ => 1.0,
    })
}

/// 「配合 %s g（炭酸塩が分解すると、ガラスは約 %s g）」 of the newest batch:
/// the balance's readings and the glass they would leave by their rows.
fn batch_view(file: &CeramicsFile, lab: &Lab) -> Result<Value, Fail> {
    let Some(batch) = newest(lab, &["batch"], |_| true) else {
        return Ok(Value::Null);
    };
    let roles = file.batch_roles.get(&batch).cloned().unwrap_or_default();
    let mut grams = 0.0;
    let mut glass_grams = 0.0;
    let mut k = 0;
    for s in steps(file, Side::Glass) {
        if let Operation::AddToBatch { batch: into, .. } = &s.operation
            && *into == batch
        {
            let Some(m) = s.result.measurements.first() else {
                continue;
            };
            let factor = glass_factor(roles.get(k).map_or("sand", String::as_str))?;
            grams += m.value * 1e3;
            glass_grams += m.value * 1e3 * factor;
            k += 1;
        }
    }
    Ok(json!({"id": batch, "grams": grams, "glass_grams": glass_grams}))
}

/// The bench's lots for the screen: container, role, mass, material (a
/// land sample's withheld).
fn lots_view(lab: &Lab) -> Vec<Value> {
    lab.state()
        .lots
        .iter()
        .filter(|(id, _)| lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
        .map(|(id, lot)| {
            let tag = tag_of(id);
            json!({"id": id, "tag": tag, "kg": lot_kg(lab, id),
                "material": if tag == "field" { Value::Null } else { json!(lot.material) }})
        })
        .collect()
}

/// The newest observation and weighing of the lots the steps of `side`
/// made, with the lot's role (what is seen, never the composition).
fn seen_view(file: &CeramicsFile, side: Side, observe: fn(&Operation) -> Option<&str>) -> Value {
    for s in steps(file, side).iter().rev() {
        if let Some(lot) = observe(&s.operation)
            && let Some(o) = s.result.observations.first()
        {
            return json!({"id": lot, "tag": tag_of(lot), "kind": o.kind});
        }
    }
    Value::Null
}

fn weighed_view(file: &CeramicsFile, side: Side) -> Value {
    for s in steps(file, side).iter().rev() {
        if let Operation::WeighLot { lot, .. } = &s.operation
            && let Some(m) = s.result.measurements.first()
        {
            return json!({"id": lot, "tag": tag_of(lot), "reading": reading(m)});
        }
    }
    Value::Null
}

/// The strength tests of the newest specimens (number and observation).
fn strength_view(file: &CeramicsFile, lab: &Lab) -> Vec<Value> {
    let set = specimen_set(lab);
    steps(file, Side::Lime)
        .iter()
        .filter_map(|s| match &s.operation {
            Operation::TestStrength { specimen, .. } if set.contains(specimen) => s
                .result
                .observations
                .iter()
                .find(|o| matches!(o.kind, ObservationKind::Lime(_)))
                .map(|o| json!({"id": specimen, "number": specimen_number(specimen), "kind": o.kind})),
            _ => None,
        })
        .collect()
}

fn public_state(file: &CeramicsFile, live: &Live) -> Result<Value, Fail> {
    let glass = match &live.glass {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "lots": lots_view(lab),
            "batch": batch_view(file, lab)?,
            "current": glass_target(lab).map(|id| json!({"id": id, "tag": tag_of(&id)})),
            "seen": seen_view(file, Side::Glass, |op| match op {
                Operation::ObserveGlass { lot } => Some(lot.as_str()),
                _ => None,
            }),
            "weighed": weighed_view(file, Side::Glass),
        }),
    };
    let lime = match &live.lime {
        None => Value::Null,
        Some(lab) => {
            let set = specimen_set(lab);
            json!({
                "elapsed_s": lab.state().elapsed_s,
                "lots": lots_view(lab),
                "current": lime_target(lab).map(|id| json!({"id": id, "tag": tag_of(&id)})),
                "specimens": set.len(),
                "unbroken": set.iter().filter(|id| specimen_unbroken(lab, id)).count(),
                "seen": seen_view(file, Side::Lime, |op| match op {
                    Operation::ObserveLime { lot } => Some(lot.as_str()),
                    _ => None,
                }),
                "strength": strength_view(file, lab),
                "weighed": weighed_view(file, Side::Lime),
            })
        }
    };
    let porcelain = match &live.porcelain {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "lots": lots_view(lab),
            "body": crate::ceramics_porcelain::mix_view(
                steps(file, Side::Porcelain),
                newest(lab, &["body"], |_| true).as_deref(),
            ),
            "glaze": crate::ceramics_porcelain::mix_view(
                steps(file, Side::Porcelain),
                newest(lab, &["glaze"], |_| true).as_deref(),
            ),
            "current": weigh_target(lab).map(|id| json!({"id": id, "tag": tag_of(&id)})),
            "seen": seen_view(file, Side::Porcelain, |op| match op {
                Operation::ObservePorcelain { lot } => Some(lot.as_str()),
                _ => None,
            }),
            "weighed": weighed_view(file, Side::Porcelain),
            "absorption": crate::ceramics_porcelain::absorption_view(steps(file, Side::Porcelain)),
        }),
    };
    Ok(
        json!({"ok": true, "glass": glass, "lime": lime, "porcelain": porcelain,
        "glass_claim": file.glass_claim, "lime_claim": file.lime_claim,
        "porcelain_claim": file.porcelain_claim}),
    )
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    let refused = || Fail::Code(Side::Glass, "input");
    if input.len() > 64 * 1024 {
        return Err(refused());
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| refused())?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(refused());
    }
    Ok(steps)
}

/// Carry out `steps` on a copy of the file (benches replayed): the export
/// before and after each step.
fn work_on(mut file: CeramicsFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live = Live::default();
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

impl CeramicsSession {
    fn state_value(&self) -> Result<Value, Fail> {
        public_state(&self.file, &self.live)
    }
    /// Make sure both benches exist (fresh standard benches on first use).
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live, Side::Glass)?;
        lab_of(&mut self.file, &mut self.live, Side::Lime)?;
        lab_of(&mut self.file, &mut self.live, Side::Porcelain)?;
        Ok(())
    }
    /// The bench takes `lot` as a new container `<prefix>-<tag>-<n>`.
    fn receive(
        &mut self,
        side: Side,
        tag: &str,
        lot: chemifacta_core::metallurgy::lot::Lot,
    ) -> Result<String, Fail> {
        let to = new_id(&self.file, side, tag);
        execute(
            &mut self.file,
            &mut self.live,
            side,
            Operation::ReceiveLot {
                to: to.clone(),
                lot,
            },
        )?;
        Ok(to)
    }
}

#[godot_api]
impl CeramicsSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        respond(self.state_value())
    }

    /// Both benches (fresh standard benches on first use).
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().and_then(|()| self.state_value()))
    }

    /// RT1: carry out `steps_json` (an array of steps) on a copy of the
    /// benches: `{"before", "stages"}` (one export per step) for the research
    /// queue, or the first refusal. The benches themselves are unchanged.
    #[func]
    fn work_now(&mut self, steps_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let steps = parse_steps(&steps_json.to_string())?;
            let (before, stages) = work_on(self.file.clone(), &steps)?;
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
                return Err(Fail::Code(Side::Glass, "input"));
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

    /// `work_now` for an estimate, off the main thread: a ticket for
    /// `poll_estimate` (several estimates may be calculated at once).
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

    /// 「調査の試料を受け取る」: survey `survey_id` of `world` (a land sample
    /// whose report has arrived) onto the `bench` (`glass`, `lime`) as a
    /// 「地面の試料」. Refusals: `not_reported`, `already_received`, `water`,
    /// and the bench's own (`unsupported`). Returns the container (`lot`).
    #[func]
    fn receive_survey_sample(
        &mut self,
        mut world: Gd<crate::world_session::WorldSession>,
        survey_id: i64,
        bench: GString,
    ) -> VarDictionary {
        respond((|| {
            let side = Side::parse(&bench.to_string())?;
            let id = u64::try_from(survey_id).map_err(|_| Fail::Code(side, "not_reported"))?;
            let lot = world
                .bind()
                .bench_sample_lot(id)
                .map_err(|c| Fail::Code(side, c))?;
            self.ensure()?;
            let to = self.receive(side, "field", lot)?;
            world.bind_mut().mark_sample_transferred(id)?;
            let mut out = self.state_value()?;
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
        bench: GString,
    ) -> VarDictionary {
        respond((|| {
            let side = Side::parse(&bench.to_string())?;
            let lot = economy
                .bind()
                .remote_sample_lot(region, survey_id)
                .map_err(|c| Fail::Code(side, c))?;
            self.ensure()?;
            let to = self.receive(side, "field", lot)?;
            economy
                .bind_mut()
                .mark_remote_sample_transferred(region, survey_id)?;
            let mut out = self.state_value()?;
            out["lot"] = json!(to);
            Ok(out)
        })())
    }

    /// `grams` of the warehouse lot `key` of region `region` onto the `bench`
    /// (they leave the regional account here). Returns the container (`lot`);
    /// weighing it into a batch or a charge is the following research work.
    #[func]
    fn receive_warehouse_lot(
        &mut self,
        mut economy: Gd<crate::economy_session::EconomySession>,
        world: Gd<crate::world_session::WorldSession>,
        region: i64,
        key: GString,
        grams: f64,
        bench: GString,
    ) -> VarDictionary {
        respond((|| {
            let side = Side::parse(&bench.to_string())?;
            if !(grams.is_finite() && grams > 0.0 && grams < 1e9) {
                return Err(Fail::Code(side, "input"));
            }
            self.ensure()?;
            let micrograms = (grams * 1e6).round() as u128;
            let to = new_id(&self.file, side, "received");
            let (file, live) = (&mut self.file, &mut self.live);
            let mut refused = None;
            let issued = economy.bind_mut().issue_warehouse_lot(
                world,
                region,
                &key.to_string(),
                micrograms,
                |lot| match execute(
                    file,
                    live,
                    side,
                    Operation::ReceiveLot {
                        to: to.clone(),
                        lot,
                    },
                ) {
                    Ok(()) => Ok(()),
                    Err(e) => {
                        refused = Some(e);
                        Err("bench refused the lot".into())
                    }
                },
            );
            if let Some(e) = refused {
                return Err(e);
            }
            issued.map_err(|m| {
                if m.contains("exceeds") || m.contains("no such") {
                    Fail::Code(side, "short")
                } else {
                    Fail::Other(m)
                }
            })?;
            let mut out = self.state_value()?;
            out["lot"] = json!(to);
            Ok(out)
        })())
    }

    /// The notebook claim of the 「研究ノート」 column of `bench` (0: none).
    #[func]
    fn set_claim(&mut self, bench: GString, id: i64) -> VarDictionary {
        respond((|| {
            let side = Side::parse(&bench.to_string())?;
            let id = u64::try_from(id).map_err(|_| Fail::Code(side, "input"))?;
            let claim = (id > 0).then_some(id);
            match side {
                Side::Glass => self.file.glass_claim = claim,
                Side::Lime => self.file.lime_claim = claim,
                Side::Porcelain => self.file.porcelain_claim = claim,
            }
            self.state_value()
        })())
    }

    #[func]
    fn export_json(&self) -> GString {
        GString::from(&serde_json::to_string(&self.file).unwrap_or_default())
    }

    /// The notebook is accepted for the panels' common call; the benches
    /// keep no notebook references.
    #[func]
    fn restore_json(
        &mut self,
        input: GString,
        _notebook: Gd<crate::notebook_session::NotebookSession>,
    ) -> VarDictionary {
        respond((|| {
            let input = input.to_string();
            if input.len() > 8 * 1024 * 1024 {
                return Err(Fail::Other("ceramics archive too large".into()));
            }
            let file: CeramicsFile = serde_json::from_str(&input).map_err(reason)?;
            if file.serial > i64::MAX as u64 {
                return Err(Fail::Other("invalid ceramics archive".into()));
            }
            let live = Live {
                glass: file
                    .glass
                    .as_ref()
                    .map(Lab::replay)
                    .transpose()
                    .map_err(reason)?,
                lime: file
                    .lime
                    .as_ref()
                    .map(Lab::replay)
                    .transpose()
                    .map_err(reason)?,
                porcelain: file
                    .porcelain
                    .as_ref()
                    .map(Lab::replay)
                    .transpose()
                    .map_err(reason)?,
            };
            self.live = live;
            self.file = file;
            self.state_value()
        })())
    }
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(side, code)) => dictionary(json!({"ok": false, "error": {
            "kind": side.kind(), "code": code,
            "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}})),
        Err(Fail::Other(error)) => {
            godot_warn!("CER1c diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Ceramics",
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}}))
        }
    }
}

fn dictionary(value: Value) -> VarDictionary {
    crate::lab_session::dictionary(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps_of(text: &str) -> Vec<Step> {
        parse_steps(text).unwrap()
    }

    /// The steps on the file (as the research queue would hand them back).
    fn worked(file: CeramicsFile, text: &str) -> CeramicsFile {
        let (_, stages) =
            work_on(file, &steps_of(text)).unwrap_or_else(|e| panic!("{e:?}: {text}"));
        serde_json::from_str(stages.last().unwrap()).unwrap()
    }

    fn live_of(file: &CeramicsFile) -> Live {
        Live {
            glass: file.glass.as_ref().map(|r| Lab::replay(r).unwrap()),
            lime: file.lime.as_ref().map(|r| Lab::replay(r).unwrap()),
            porcelain: file.porcelain.as_ref().map(|r| Lab::replay(r).unwrap()),
        }
    }

    fn state(file: &CeramicsFile) -> Value {
        public_state(file, &live_of(file)).unwrap()
    }

    fn refused(file: &CeramicsFile, text: &str) -> (Side, &'static str) {
        match work_on(file.clone(), &steps_of(text)) {
            Err(Fail::Code(side, code)) => (side, code),
            Err(Fail::Other(m)) => panic!("{m}"),
            Ok(_) => panic!("not refused: {text}"),
        }
    }

    #[test]
    fn glass_round_on_a_copy_holds_no_composition_and_replays() {
        let file = CeramicsFile::default();
        let batch = r#"[{"kind": "batch", "rows": [
            {"from": "cer-sand", "grams": 77, "role": "sand"},
            {"from": "cer-soda-ash", "grams": 22.2, "role": "soda_ash"},
            {"from": "cer-limestone", "grams": 24.4, "role": "limestone"},
            {"from": "cer-cullet", "grams": 10, "role": "cullet"}]},
            {"kind": "melt", "temperature_c": 1450, "hold_minutes": 2880},
            {"kind": "form", "temperature_c": 1000},
            {"kind": "anneal", "hold_c": 550, "hold_minutes": 60},
            {"kind": "observe_glass"}, {"kind": "weigh_glass"}]"#;
        // One export per step; the file the work starts from is unchanged.
        let (before, stages) = work_on(file.clone(), &steps_of(batch)).unwrap();
        assert_eq!(stages.len(), 6);
        assert_eq!(before, serde_json::to_string(&file).unwrap());
        let done: CeramicsFile = serde_json::from_str(stages.last().unwrap()).unwrap();
        let view = state(&done);
        let text = view.to_string();
        for secret in [
            "Quartz",
            "Na2O",
            "SiO2",
            "mol",
            "liquidus",
            "Calcite",
            "Kaolinite",
        ] {
            assert!(!text.contains(secret), "{secret}: {text}");
        }
        // The batch guide: the readings, and the glass by their rows
        // (Na2O/Na2CO3 0.585, CaO/CaCO3 0.560): about 113.7 g.
        let batch = &view["glass"]["batch"];
        assert!(batch.is_null(), "the batch was melted: {batch}");
        let seen = &view["glass"]["seen"];
        assert_eq!(seen["tag"], "piece");
        let kind = &seen["kind"]["Glass"];
        assert_eq!(kind["state"], "Melted");
        assert_eq!(kind["shape"], "Formed");
        assert_eq!(kind["color"], "PaleGreen");
        assert_eq!(kind["cracked"], false);
        let weighed = view["glass"]["weighed"]["reading"]["value"]
            .as_f64()
            .unwrap();
        // CER1b-1 6章: 113.8 g of glass from this batch.
        assert!((weighed - 0.1138).abs() < 0.0005, "{weighed}");
        // The batch guide of a weighed batch.
        let weighed_only = worked(
            CeramicsFile::default(),
            r#"[{"kind": "batch", "rows": [
            {"from": "cer-sand", "grams": 77, "role": "sand"},
            {"from": "cer-soda-ash", "grams": 22.2, "role": "soda_ash"},
            {"from": "cer-limestone", "grams": 24.4, "role": "limestone"},
            {"from": "cer-cullet", "grams": 0, "role": "cullet"}]}]"#,
        );
        let guide = &state(&weighed_only)["glass"]["batch"];
        let grams = guide["grams"].as_f64().unwrap();
        let glass_grams = guide["glass_grams"].as_f64().unwrap();
        assert!((grams - 123.6).abs() < 0.01, "{grams}");
        let expected = 77.0 + 22.2 * 61.979 / 105.989 + 24.4 * 56.077 / 100.087;
        assert!(
            (glass_grams - expected).abs() < 0.01,
            "{glass_grams} {expected}"
        );
        // The archive restores by replay.
        let text = serde_json::to_string(&done).unwrap();
        let back: CeramicsFile = serde_json::from_str(&text).unwrap();
        assert_eq!(state(&back), view);
    }

    #[test]
    fn glass_refusals_are_the_screens_codes() {
        let file = CeramicsFile::default();
        let melt = r#"{"kind": "melt", "temperature_c": 1450, "hold_minutes": 60}"#;
        assert_eq!(refused(&file, &format!("[{melt}]")), (Side::Glass, "short"));
        assert_eq!(
            refused(&file, r#"[{"kind": "form", "temperature_c": 1000}]"#),
            (Side::Glass, "not_a_melt")
        );
        let batch = r#"{"kind": "batch", "rows": [
            {"from": "cer-sand", "grams": 77, "role": "sand"},
            {"from": "cer-soda-ash", "grams": 22.2, "role": "soda_ash"},
            {"from": "cer-limestone", "grams": 24.4, "role": "limestone"}]}"#;
        assert_eq!(
            refused(
                &file,
                r#"[{"kind": "batch", "rows": [{"from": "cer-sand", "grams": 900, "role": "sand"}]}]"#
            ),
            (Side::Glass, "short")
        );
        assert_eq!(
            refused(
                &file,
                &format!(
                    r#"[{batch}, {{"kind": "melt", "temperature_c": 1600, "hold_minutes": 60}}]"#
                )
            ),
            (Side::Glass, "furnace_range")
        );
        // Melted at 1000 C: not fully melted, so not formed.
        assert_eq!(
            refused(
                &file,
                &format!(
                    r#"[{batch}, {{"kind": "melt", "temperature_c": 1000, "hold_minutes": 60}},
                    {{"kind": "form", "temperature_c": 950}}]"#
                )
            ),
            (Side::Glass, "not_melted")
        );
        let hot = format!(r#"[{batch}, {melt}]"#);
        let melted = worked(file.clone(), &hot);
        assert_eq!(
            refused(&melted, r#"[{"kind": "form", "temperature_c": 500}]"#),
            (Side::Glass, "viscosity_outside")
        );
        assert_eq!(
            refused(&melted, r#"[{"kind": "form", "temperature_c": 1500}]"#),
            (Side::Glass, "above_furnace")
        );
        let formed = worked(melted, r#"[{"kind": "form", "temperature_c": 1000}]"#);
        assert_eq!(
            refused(&formed, r#"[{"kind": "form", "temperature_c": 1000}]"#),
            (Side::Glass, "already_worked")
        );
        let cooled = worked(
            formed,
            r#"[{"kind": "cool_in_air"}, {"kind": "observe_glass"}]"#,
        );
        assert_eq!(
            refused(&cooled, r#"[{"kind": "cool_in_air"}]"#),
            (Side::Glass, "already_cooled")
        );
        // Cooled in the air: cracked, seen once cooled.
        assert_eq!(
            state(&cooled)["glass"]["seen"]["kind"]["Glass"]["cracked"],
            true
        );
        assert!(matches!(
            parse_steps(r#"[{"kind": "fly"}]"#),
            Err(Fail::Code(Side::Glass, "input"))
        ));
    }

    #[test]
    fn lime_round_returns_strength_codes_and_refusals() {
        let file = CeramicsFile::default();
        // Sabin's row 1 on the bench (CER1b-2 6章): limestone burnt, slaked
        // with twice its lime of water for a day, sand, briquettes 55 h in
        // the mould, room air 28 days: the breaking load, not a stress.
        let burnt = worked(
            file.clone(),
            r#"[{"kind": "sample", "from": "lime-limestone", "grams": 100},
            {"kind": "calcine", "temperature_c": 1000, "hold_minutes": 120, "covered": false},
            {"kind": "observe_lime"}, {"kind": "weigh_lime"}]"#,
        );
        let view = state(&burnt);
        assert_eq!(view["lime"]["seen"]["tag"], "burnt");
        assert_eq!(
            view["lime"]["seen"]["kind"]["Lime"]["Burnt"]["unburnt"],
            "None"
        );
        let lime_g = view["lime"]["weighed"]["reading"]["value"]
            .as_f64()
            .unwrap()
            * 1e3;
        assert!((lime_g - 56.47).abs() < 0.05, "{lime_g}");
        let text = view.to_string();
        for secret in ["Calcite", "CaO", "mol", "Larnite", "Quartz"] {
            assert!(!text.contains(secret), "{secret}: {text}");
        }
        let slaked = worked(
            burnt,
            &format!(
                r#"[{{"kind": "slake", "water_grams": {}, "wait_minutes": 1440}},
                {{"kind": "observe_lime"}}]"#,
                2.0 * lime_g
            ),
        );
        let seen = &state(&slaked)["lime"]["seen"]["kind"]["Lime"]["Slaked"];
        assert_eq!(seen["unslaked"], "None");
        assert_eq!(seen["form"], "Putty");
        assert_eq!(seen["heated"], true);
        let paste = state(&slaked)["lime"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["tag"] == "slaked")
            .cloned()
            .unwrap();
        let paste_g = paste["kg"].as_f64().unwrap() * 1e3;
        // Sabin's sand: 700/238 of the lime (the burnt lot weighed above).
        let moulded = worked(
            slaked,
            &format!(
                r#"[{{"kind": "mortar", "rows": [
                {{"from": "{}", "grams": {paste_g}, "role": "binder"}},
                {{"from": "lime-sand", "grams": {}, "role": "sand"}}]}},
                {{"kind": "mould", "shape": "briquette", "count": 3, "demould_hours": 55}},
                {{"kind": "cure", "place": "air", "days": 28}},
                {{"kind": "test", "mode": "tension"}},
                {{"kind": "test", "mode": "compression"}}]"#,
                paste["id"].as_str().unwrap(),
                lime_g * 700.0 / 238.0
            ),
        );
        let strength = state(&moulded)["lime"]["strength"].clone();
        let tests = strength.as_array().unwrap();
        assert_eq!(tests.len(), 2, "{strength}");
        let tension = &tests[0]["kind"]["Lime"]["Strength"];
        let compression = &tests[1]["kind"]["Lime"]["Strength"];
        // Sabin row 1: 46 lbf, a load in newtons (the briquette's section
        // is not given with the table), never a stress.
        assert!(tension["stress_mpa"].is_null(), "{tension}");
        let load = tension["load_n"].as_f64().unwrap();
        assert!((load - 46.0 * 4.448_221_6).abs() < 1e-6, "{load}");
        assert_eq!(compression["unevaluated"], "NoSeries");
        assert_eq!(tests[1]["number"], 2);
        assert_eq!(state(&moulded)["lime"]["unbroken"], 1);
        // CER1c-2: the tension test is read by the testing machine (N, the
        // spread of Sabin's five briquettes); compression, not evaluated, is
        // not read.
        let tests: Vec<_> = steps(&moulded, Side::Lime)
            .iter()
            .filter(|s| matches!(s.operation, Operation::TestStrength { .. }))
            .collect();
        let reading = &tests[0].result.measurements[0];
        assert_eq!(reading.instrument, lime::TESTER);
        assert_eq!(reading.unit, chemifacta_lab::Unit::Newton);
        assert!((reading.value - load).abs() < 1e-9);
        assert!(tests[1].result.measurements.is_empty());
        // A cylinder (Oliveira's 36 mm) in the room's air: its broken face
        // shows the carbonated depth; its strength is not evaluated.
        let cylinder = worked(
            moulded.clone(),
            r#"[{"kind": "mortar", "rows": [
            {"from": "lime-hydrate", "grams": 30, "role": "binder"},
            {"from": "lime-sand", "grams": 170, "role": "sand"},
            {"from": "lime-water", "grams": 30, "role": "water"}]},
            {"kind": "mould", "shape": "cylinder", "count": 1, "demould_hours": 24},
            {"kind": "cure", "place": "air", "days": 10},
            {"kind": "test", "mode": "compression"}]"#,
        );
        let face = &state(&cylinder)["lime"]["strength"][0]["kind"]["Lime"]["Strength"];
        assert_eq!(face["unevaluated"], "NoSeries");
        let depth = face["front_mm"].as_f64().unwrap();
        assert!(depth > 1.0 && depth < 18.0, "{depth}");
        // Refusals.
        assert_eq!(
            refused(
                &file,
                r#"[{"kind": "calcine", "temperature_c": 1000, "hold_minutes": 60, "covered": true}]"#
            ),
            (Side::Lime, "short")
        );
        assert_eq!(
            refused(
                &file,
                r#"[{"kind": "sample", "from": "lime-clayey-limestone", "grams": 50},
                {"kind": "calcine", "temperature_c": 1250, "hold_minutes": 60, "covered": true}]"#
            ),
            (Side::Lime, "siliceous_too_hot")
        );
        assert_eq!(
            refused(
                &file,
                r#"[{"kind": "sample", "from": "lime-limestone", "grams": 50},
                {"kind": "slake", "water_grams": 50, "wait_minutes": 60}]"#
            ),
            (Side::Lime, "not_quicklime")
        );
        assert_eq!(
            refused(
                &file,
                r#"[{"kind": "mortar", "rows": [{"from": "lime-quicklime", "grams": 10, "role": "binder"}]}]"#
            ),
            (Side::Lime, "slake_first")
        );
        assert_eq!(
            refused(
                &file,
                r#"[{"kind": "mould", "shape": "briquette", "count": 1, "demould_hours": 24}]"#
            ),
            (Side::Lime, "not_mortar")
        );
        assert_eq!(
            refused(&file, r#"[{"kind": "test", "mode": "tension"}]"#),
            (Side::Lime, "not_specimen")
        );
        assert_eq!(
            refused(&file, r#"[{"kind": "observe_lime"}]"#),
            (Side::Lime, "nothing_to_observe")
        );
        assert_eq!(
            refused(
                &moulded,
                r#"[{"kind": "cure", "place": "oven", "days": 1}]"#
            ),
            (Side::Lime, "input")
        );
        // The archive restores by replay.
        let text = serde_json::to_string(&moulded).unwrap();
        let back: CeramicsFile = serde_json::from_str(&text).unwrap();
        assert_eq!(state(&back), state(&moulded));
    }

    const BODY_STEPS: &str = r#"{"kind": "body", "rows": [
        {"from": "por-kaolin", "grams": 500, "role": "kaolin"},
        {"from": "por-flint", "grams": 250, "role": "flint"},
        {"from": "por-potash-feldspar", "grams": 250, "role": "potash_feldspar"}]}"#;
    const GLAZE_STEPS: &str = r#"{"kind": "glaze_mix", "rows": [
        {"from": "por-potash-feldspar", "grams": 40, "role": "potash_feldspar"},
        {"from": "por-flint", "grams": 15, "role": "flint"},
        {"from": "por-whiting", "grams": 8, "role": "whiting"}]}"#;

    #[test]
    fn porcelain_round_shows_readings_and_looks_but_no_model_numbers() {
        let file = worked(
            CeramicsFile::default(),
            &format!(
                r#"[{BODY_STEPS},
                {{"kind": "fire_body", "temperature_c": 1000, "hold_minutes": 180}},
                {GLAZE_STEPS},
                {{"kind": "fire_glaze", "temperature_c": 1300, "hold_minutes": 120}},
                {{"kind": "observe_porcelain"}}, {{"kind": "weigh_porcelain"}},
                {{"kind": "absorption"}}]"#
            ),
        );
        let view = state(&file);
        let text = view.to_string();
        for secret in [
            "porosity",
            "mullite",
            "liquid",
            "melt_share",
            "Kaolinite",
            "Microcline",
            "Quartz",
            "kelvin",
            "SiO2",
        ] {
            assert!(!text.contains(secret), "{secret}: {text}");
        }
        let p = &view["porcelain"];
        assert_eq!(p["current"]["tag"], "piece");
        let seen = &p["seen"]["kind"]["Porcelain"];
        assert_eq!(seen["gloss"], "Glossy");
        assert_eq!(seen["ring"], "Clear");
        // The piece was weighed and then soaked: the percent comes from the two readings.
        let weighed = p["weighed"]["reading"]["value"].as_f64().unwrap();
        let dry = p["absorption"]["dry"]["value"].as_f64().unwrap();
        let wet = p["absorption"]["wet"]["value"].as_f64().unwrap();
        assert!((weighed - dry).abs() < 1e-6, "{weighed} {dry}");
        let percent = p["absorption"]["percent"].as_f64().unwrap();
        assert!((percent - 100.0 * (wet - dry) / dry).abs() < 1e-9);
        assert!(percent < 1.0, "{percent}");
        // Fired, the body's water is gone: less than the 1 kg weighed.
        assert!(dry < 1.0 && dry > 0.8, "{dry}");
        // The newest body and glaze were used up; the stock is what is left.
        assert!(p["body"].is_null() && p["glaze"].is_null());
        // The archive restores by replay and the old files keep their bytes.
        let back: CeramicsFile =
            serde_json::from_str(&serde_json::to_string(&file).unwrap()).unwrap();
        assert_eq!(state(&back), view);
        let old = serde_json::to_value(CeramicsFile::default()).unwrap();
        assert!(old.get("porcelain").is_none() && old.get("porcelain_claim").is_none());
    }

    #[test]
    fn porcelain_guides_and_refusals_are_the_screens_codes() {
        let file = CeramicsFile::default();
        let weighed = worked(file.clone(), &format!("[{BODY_STEPS}]"));
        let guide = &state(&weighed)["porcelain"]["body"];
        assert!(
            (guide["grams"].as_f64().unwrap() - 1000.0).abs() < 0.01,
            "{guide}"
        );
        let kiln = |k: f64, h: f64| {
            format!(r#"{{"kind": "fire_body", "temperature_c": {k}, "hold_minutes": {h}}}"#)
        };
        let por = Side::Porcelain;
        // Nothing weighed, nothing fired.
        assert_eq!(
            refused(&file, &format!("[{}]", kiln(1200.0, 60.0))),
            (por, "no_body")
        );
        for step in ["observe_porcelain", "weigh_porcelain", "absorption"] {
            assert_eq!(
                refused(&file, &format!(r#"[{{"kind": "{step}"}}]"#)),
                (por, "no_piece")
            );
        }
        assert_eq!(
            refused(
                &file,
                r#"[{"kind": "fire_glaze", "temperature_c": 1300, "hold_minutes": 60}]"#
            ),
            (por, "no_piece")
        );
        // The kiln's range; the stock's.
        assert_eq!(
            refused(&weighed, &format!("[{}]", kiln(1600.0, 60.0))),
            (por, "kiln_range")
        );
        assert_eq!(
            refused(
                &file,
                r#"[{"kind": "body", "rows": [{"from": "por-kaolin", "grams": 99999, "role": "kaolin"}]}]"#
            ),
            (por, "short")
        );
        // A body is weighed from the body's rows only.
        assert_eq!(
            refused(
                &file,
                r#"[{"kind": "body", "rows": [{"from": "por-kaolin", "grams": 10, "role": "water"}]}]"#
            ),
            (por, "input")
        );
        // Glaze: too much runs off; a glazed piece takes no second glaze.
        let fired = worked(weighed, &format!("[{}]", kiln(1000.0, 60.0)));
        let heavy = r#"{"kind": "glaze_mix", "rows": [{"from": "por-potash-feldspar", "grams": 400, "role": "potash_feldspar"}]}"#;
        let glaze = r#"{"kind": "fire_glaze", "temperature_c": 1300, "hold_minutes": 60}"#;
        assert_eq!(
            refused(&fired, &format!("[{heavy}, {glaze}]")),
            (por, "too_much_glaze")
        );
        assert_eq!(refused(&fired, &format!("[{glaze}]")), (por, "no_glaze"));
        let twice = format!("[{GLAZE_STEPS}, {glaze}, {GLAZE_STEPS}, {glaze}]");
        assert_eq!(refused(&fired, &twice), (por, "not_glazable"));
    }
}
