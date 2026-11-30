//! FAT1c / FAT1b orchestration boundary: the soap bench (weigh into a pot,
//! kettle or test bottle; causticize; saponify; salt out; take out soap;
//! test hard water a dose at a time by Clark's method; titrate for
//! saponification value, acid value or free alkali; observe; weigh;
//! docs/design/fat1c-screens.md, docs/process/FAT1b.md).
//!
//! Returns numbers, codes, container IDs, ledger material records and what
//! is seen or read, never a lot's composition or a backend result. The
//! complete laboratory record stays in this backend archive and is
//! replay-validated on restore. Experiments are requested as research work
//! (RT1): `work_now` / `start_work` run a list of steps on a replay copy
//! and return exports before and after each step.
use chemifacta_core::soap::{
    causticize::CausticizeSettings,
    hardness::{self, Lather},
    kettle::{SaltSettings, SaponifySettings},
    params::params,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, Unit,
    soap::{self, SoapObservation, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::OnceLock;

/// Kelvin at 0 ℃.
const CELSIUS_ZERO_K: f64 = 273.15;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SoapFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// The research notebook's claim the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
}

/// One step of the soap panel's work (the screen sends a JSON array of these).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// 「量る」 into `pot`, `kettle`, or `bottle`.
    Weigh {
        from: String,
        into: String,
        grams: f64,
    },
    /// 「苛性化する」 the active pot.
    Causticize {
        temperature_c: f64,
        stir_minutes: f64,
    },
    /// 「けん化する」 the active kettle.
    Saponify {
        temperature_c: f64,
        hold_minutes: f64,
    },
    /// 「塩析する」 the active kettle.
    SaltOut {
        #[serde(default)]
        salt: Option<String>,
        grams: f64,
        rest_minutes: f64,
    },
    /// 「石けんを取り出す」 from the active kettle.
    TakeOut,
    /// 「硬水で試す」: add one dose of soap solution to the active bottle.
    Dose {
        millilitres: f64,
        #[serde(default)]
        solution: Option<String>,
    },
    /// NOTE2d: 「空試験も行う」: the blank of a titration step.
    Blank { of: Box<Step> },
    /// 「滴定する」 `grams` of a lot (`lot` or newest working lot).
    Titrate {
        #[serde(default)]
        lot: Option<String>,
        grams: f64,
        method: String,
    },
    /// 「観察する」 (`lot` or newest working lot).
    Observe {
        #[serde(default)]
        lot: Option<String>,
    },
    /// 「量る」 a whole lot on the balance (`lot` or newest working lot).
    WeighLot {
        #[serde(default)]
        lot: Option<String>,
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
pub(crate) struct SoapSession {
    file: SoapFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for SoapSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: SoapFile::default(),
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

/// The screen's code of a soap bench refusal (`None`: an internal problem).
pub(crate) fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&["requested mass exceeds the lot", "container does not exist"]) {
            "short"
        } else if has(&["causticizing outside the lime equilibrium data"]) {
            "causticize_temperature"
        } else if has(&["lye outside the aqueous equilibrium data"]) {
            "lye_too_strong"
        } else if has(&["the lye's equilibrium did not converge"]) {
            "lye_unsolved"
        } else if has(&["not a causticizing charge"]) {
            "not_causticizing_charge"
        } else if has(&["causticize in water", "not enough water to slake the lime"]) {
            "no_water"
        } else if has(&["kettle temperature outside the liquid lye"]) {
            "kettle_temperature"
        } else if has(&["salt out with common salt"]) {
            "not_salt"
        } else if has(&["nothing to salt out"]) {
            "nothing_to_salt_out"
        } else if has(&["no soap in the kettle"]) {
            "no_soap"
        } else if has(&["water in the bottle outside the test's measure"]) {
            "bottle_measure"
        } else if has(&["dose a soap solution"]) {
            "not_soap_solution"
        } else if has(&["sample outside the titration's measure"]) {
            "sample_measure"
        } else if has(&[
            "stirring time must be nonnegative",
            "hold must be nonnegative",
            "rest must be nonnegative",
        ]) {
            "time"
        } else if has(&["component outside the soap model"]) {
            "unsupported"
        } else if has(&["is not empty", "another container", "other containers"]) {
            "occupied"
        } else {
            return None;
        },
    )
}

fn classify(error: LabError) -> Fail {
    match refusal(&error) {
        Some(code) => Fail::Code(code),
        None => Fail::Other(error.to_string()),
    }
}

/// 「けん化価」「酸価」「遊離アルカリ」 by the screen's keys.
pub(crate) fn method(code: &str) -> Option<chemifacta_core::soap::analysis::Method> {
    use chemifacta_core::soap::analysis::Method;
    match code {
        "saponification" => Some(Method::Saponification),
        "acid" => Some(Method::Acid),
        "free_alkali" => Some(Method::FreeAlkali),
        _ => None,
    }
}

fn method_code(m: chemifacta_core::soap::analysis::Method) -> &'static str {
    use chemifacta_core::soap::analysis::Method;
    match m {
        Method::Saponification => "saponification",
        Method::Acid => "acid",
        Method::FreeAlkali => "free_alkali",
    }
}

fn steps(file: &SoapFile) -> &[chemifacta_lab::RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// A new container `soap-<tag>-<n>` (`n`: 1-based step index).
fn new_id(file: &SoapFile, tag: &str) -> String {
    format!("soap-{tag}-{}", steps(file).len() + 1)
}

/// The container's role: standard stocks by name, else `<tag>` in `soap-<tag>-<n>`.
fn tag_of(id: &str) -> &str {
    match id {
        soap::TALLOW => "tallow",
        soap::OLIVE_OIL => "olive_oil",
        soap::COCONUT_OIL => "coconut_oil",
        soap::SODA_ASH => "soda_ash",
        soap::SLAKED_LIME => "slaked_lime",
        soap::SALT => "salt",
        soap::WATER => "water",
        soap::HARD_WATER => "hard_water",
        soap::MAGNESIA_WATER => "magnesia_water",
        soap::SOAP_TEST => "soap_test",
        _ => id
            .strip_prefix("soap-")
            .and_then(|rest| rest.split('-').next())
            .unwrap_or("stock"),
    }
}

fn made_in(id: &str) -> usize {
    id.split('-')
        .find_map(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

fn lot_kg(lab: &Lab, id: &str) -> Option<f64> {
    lab.state().lots.get(id)?.mass_kg(elements()).ok()
}

fn newest(lab: &Lab, tags: &[&str], keep: impl Fn(&str) -> bool) -> Option<String> {
    lab.state()
        .lots
        .keys()
        .filter(|id| tags.contains(&tag_of(id)) && keep(id))
        .max_by_key(|id| (made_in(id), (*id).clone()))
        .cloned()
}

fn dosed_bottle(file: &SoapFile, bottle: &str) -> bool {
    steps(file).iter().any(
        |s| matches!(&s.operation, Operation::DoseSoapSolution { bottle: b, .. } if b == bottle),
    )
}

fn tag_priority(tag: &str) -> u8 {
    match tag {
        "soap" => 8,
        "kettle" => 7,
        "lye" => 6,
        "pot" => 5,
        "bottle" => 4,
        "received" => 3,
        "spent" => 2,
        "mud" => 1,
        _ => 0,
    }
}

fn default_target(lab: &Lab) -> Option<String> {
    let tags = [
        "soap", "kettle", "lye", "pot", "bottle", "mud", "spent", "received",
    ];
    lab.state()
        .lots
        .keys()
        .filter(|id| tags.contains(&tag_of(id)))
        .max_by_key(|id| (made_in(id), tag_priority(tag_of(id)), (*id).clone()))
        .cloned()
}

fn reading(m: &Measurement) -> Value {
    json!({
        "value": m.value,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
    })
}

fn lots_view(lab: &Lab) -> Vec<Value> {
    lab.state()
        .lots
        .iter()
        .filter(|(id, _)| lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
        .map(|(id, lot)| {
            json!({
                "id": id,
                "tag": tag_of(id),
                "kg": lot_kg(lab, id),
                "material": lot.material,
            })
        })
        .collect()
}

fn seen_view(file: &SoapFile, lab: &Lab) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::ObserveSoap { lot } = &s.operation
            && let Some(o) = s.result.observations.first()
            && (lab.state().lots.contains_key(lot) || matches!(o.kind, ObservationKind::Soap(_)))
        {
            return json!({"id": lot, "tag": tag_of(lot), "kind": o.kind});
        }
    }
    Value::Null
}

fn weighed_view(file: &SoapFile) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::WeighLot { lot, .. } = &s.operation
            && let Some(m) = s.result.measurements.first()
        {
            return json!({"id": lot, "tag": tag_of(lot), "reading": reading(m)});
        }
    }
    Value::Null
}

fn titration_view(file: &SoapFile) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::TitrateLot { lot, method, .. } = &s.operation {
            let mut balance = Value::Null;
            let mut burette = Value::Null;
            let mut blank = Value::Null;
            let mut sv = Value::Null;
            let mut av = Value::Null;
            let mut free_alkali = Value::Null;
            for m in &s.result.measurements {
                match (m.instrument.as_str(), m.vessel.as_str()) {
                    (soap::BALANCE, soap::TITRATION) => balance = reading(m),
                    (soap::BURETTE, soap::TITRATION) => burette = reading(m),
                    (soap::BURETTE, soap::BLANK) => blank = reading(m),
                    (soap::SAPONIFICATION_VALUE, _) => sv = reading(m),
                    (soap::ACID_VALUE, _) => av = reading(m),
                    (soap::FREE_ALKALI, _) => free_alkali = reading(m),
                    _ => {}
                }
            }
            let at_once_kind = s
                .result
                .observations
                .iter()
                .find(|o| {
                    matches!(
                        o.kind,
                        ObservationKind::Soap(SoapObservation::TitratedAtOnce { .. })
                    )
                })
                .map(|o| json!(o.kind));
            return json!({
                "lot": lot,
                "tag": tag_of(lot),
                "method": method_code(*method),
                "at_once": at_once_kind.is_some(),
                "kind": at_once_kind.unwrap_or(Value::Null),
                "balance": balance,
                "burette": burette,
                "blank": blank,
                "sv": sv,
                "av": av,
                "free_alkali": free_alkali,
            });
        }
    }
    Value::Null
}

fn hardness_view(file: &SoapFile, lab: &Lab) -> Value {
    let Some(bottle) = newest(lab, &["bottle"], |_| true) else {
        return Value::Null;
    };
    let mut water_kg = 0.0_f64;
    let mut total_m3 = 0.0_f64;
    let mut doses = 0_usize;
    let mut last_burette = Value::Null;
    let mut last_lather: Option<(Lather, bool)> = None;
    for s in steps(file) {
        match &s.operation {
            Operation::AddToSoapPot { pot, .. } if pot == &bottle => {
                if let Some(m) = s
                    .result
                    .measurements
                    .iter()
                    .find(|m| m.unit == Unit::Kilogram)
                {
                    water_kg += m.value;
                }
            }
            Operation::DoseSoapSolution { bottle: b, .. } if b == &bottle => {
                if let Some(m) = s
                    .result
                    .measurements
                    .iter()
                    .find(|m| m.unit == Unit::CubicMetre)
                {
                    total_m3 += m.value;
                    last_burette = reading(m);
                }
                if let Some(o) = s.result.observations.iter().find_map(|o| match o.kind {
                    ObservationKind::Soap(SoapObservation::Lather { lather, curd }) => {
                        Some((lather, curd))
                    }
                    _ => None,
                }) {
                    last_lather = Some(o);
                }
                doses += 1;
            }
            _ => {}
        }
    }
    if doses == 0 {
        return Value::Null;
    }
    let Some((lather, curd)) = last_lather else {
        return Value::Null;
    };
    let total_ml = total_m3 * 1e6;
    let water_g = water_kg * 1e3;
    let clark = if lather == Lather::Persists && water_g > 0.0 {
        hardness::clark_degrees(total_ml * 100.0 / water_g, elements())
            .ok()
            .flatten()
    } else {
        None
    };
    let lather_code = match lather {
        Lather::None => "none",
        Lather::Breaks => "breaks",
        Lather::Persists => "persists",
    };
    json!({
        "bottle": bottle,
        "doses": doses,
        "water_g": water_g,
        "total_ml": total_ml,
        "last_burette": last_burette,
        "lather": lather_code,
        "curd": curd,
        "clark_degrees": clark,
    })
}

fn public_state(file: &SoapFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "lots": lots_view(lab),
            "pot": newest(lab, &["pot"], |_| true),
            "kettle": newest(lab, &["kettle"], |_| true),
            "bottle": newest(lab, &["bottle"], |_| true),
            "current": default_target(lab).map(|id| json!({"id": id, "tag": tag_of(&id)})),
            "seen": seen_view(file, lab),
            "weighed": weighed_view(file),
            "titration": titration_view(file),
            "blank_test": crate::blank_view::blank_after(
                steps(file),
                |o| matches!(o, Operation::TitrateLot { .. }),
                reading,
            ),
            "hardness": hardness_view(file, lab),
        }),
    };
    json!({
        "ok": true,
        "bench": bench,
        "claim": file.claim,
    })
}

fn lab_of<'a>(file: &mut SoapFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = soap::soap_lab(serial).map_err(reason)?;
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

fn execute(file: &mut SoapFile, live: &mut Option<Lab>, op: Operation) -> Result<(), Fail> {
    let lab = lab_of(file, live)?;
    lab.execute(op).map_err(classify)?;
    file.experiment = Some(lab.record());
    Ok(())
}

fn run_step(file: &mut SoapFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    let input = || Fail::Code("input");
    let lab = lab_of(file, live)?;
    match step {
        Step::Weigh { from, into, grams } => {
            if !matches!(into.as_str(), "pot" | "kettle" | "bottle")
                || !grams.is_finite()
                || *grams <= 0.0
            {
                return Err(input());
            }
            let available = lot_kg(lab, from).ok_or(Fail::Code("short"))?;
            let requested = grams * 1e-3;
            if requested > available * (1.0 + 1e-9) {
                return Err(Fail::Code("short"));
            }
            let pot = match into.as_str() {
                "bottle" => newest(lab, &["bottle"], |id| !dosed_bottle(file, id))
                    .unwrap_or_else(|| new_id(file, "bottle")),
                tag => newest(lab, &[tag], |_| true).unwrap_or_else(|| new_id(file, tag)),
            };
            execute(
                file,
                live,
                Operation::AddToSoapPot {
                    from: from.clone(),
                    pot,
                    mass_kg: requested.min(available),
                },
            )?;
        }
        Step::Causticize {
            temperature_c,
            stir_minutes,
        } => {
            if !temperature_c.is_finite() || !stir_minutes.is_finite() {
                return Err(input());
            }
            let pot =
                newest(lab, &["pot"], |_| true).ok_or(Fail::Code("not_causticizing_charge"))?;
            let lye = new_id(file, "lye");
            let mud = new_id(file, "mud");
            execute(
                file,
                live,
                Operation::CausticizeLye {
                    pot,
                    lye,
                    mud,
                    settings: CausticizeSettings {
                        temperature_k: temperature_c + CELSIUS_ZERO_K,
                        stir_s: stir_minutes * 60.0,
                    },
                },
            )?;
        }
        Step::Saponify {
            temperature_c,
            hold_minutes,
        } => {
            if !temperature_c.is_finite() || !hold_minutes.is_finite() {
                return Err(input());
            }
            let kettle = newest(lab, &["kettle"], |_| true).ok_or(Fail::Code("short"))?;
            execute(
                file,
                live,
                Operation::SaponifyKettle {
                    kettle,
                    settings: SaponifySettings {
                        temperature_k: temperature_c + CELSIUS_ZERO_K,
                        hold_s: hold_minutes * 60.0,
                    },
                },
            )?;
        }
        Step::SaltOut {
            salt,
            grams,
            rest_minutes,
        } => {
            if !grams.is_finite() || *grams <= 0.0 || !rest_minutes.is_finite() {
                return Err(input());
            }
            let kettle =
                newest(lab, &["kettle"], |_| true).ok_or(Fail::Code("nothing_to_salt_out"))?;
            let salt = salt
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| soap::SALT.into());
            execute(
                file,
                live,
                Operation::SaltOutSoap {
                    kettle,
                    salt,
                    salt_kg: grams * 1e-3,
                    settings: SaltSettings {
                        rest_s: rest_minutes * 60.0,
                    },
                },
            )?;
        }
        Step::TakeOut => {
            let kettle = newest(lab, &["kettle"], |_| true).ok_or(Fail::Code("no_soap"))?;
            let soap = new_id(file, "soap");
            let spent_lye = new_id(file, "spent");
            execute(
                file,
                live,
                Operation::TakeOutSoap {
                    kettle,
                    soap,
                    spent_lye,
                },
            )?;
        }
        Step::Dose {
            millilitres,
            solution,
        } => {
            if !millilitres.is_finite() || *millilitres <= 0.0 {
                return Err(input());
            }
            let bottle = newest(lab, &["bottle"], |_| true).ok_or(Fail::Code("bottle_measure"))?;
            let solution = solution
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| soap::SOAP_TEST.into());
            execute(
                file,
                live,
                Operation::DoseSoapSolution {
                    bottle,
                    solution,
                    mass_kg: millilitres * 1e-6 * soap::SOLUTION_DENSITY_KG_PER_M3,
                },
            )?;
        }
        Step::Blank { of } => {
            let Step::Titrate {
                lot,
                grams,
                method: method_key,
            } = of.as_ref()
            else {
                return Err(input());
            };
            if !grams.is_finite() || *grams <= 0.0 {
                return Err(input());
            }
            let method = method(method_key).ok_or(Fail::Code("unknown_method"))?;
            execute(
                file,
                live,
                Operation::Blank {
                    of: Box::new(Operation::TitrateLot {
                        lot: lot.clone().unwrap_or_default(),
                        sample_kg: grams * 1e-3,
                        method,
                    }),
                },
            )?;
        }
        Step::Titrate {
            lot,
            grams,
            method: method_key,
        } => {
            if !grams.is_finite() || *grams <= 0.0 {
                return Err(input());
            }
            let method = method(method_key).ok_or(Fail::Code("unknown_method"))?;
            let target = lot
                .clone()
                .filter(|s| !s.is_empty())
                .or_else(|| default_target(lab))
                .ok_or(Fail::Code("short"))?;
            execute(
                file,
                live,
                Operation::TitrateLot {
                    lot: target,
                    sample_kg: grams * 1e-3,
                    method,
                },
            )?;
        }
        Step::Observe { lot } => {
            let target = lot
                .clone()
                .filter(|s| !s.is_empty())
                .or_else(|| default_target(lab))
                .ok_or(Fail::Code("short"))?;
            execute(file, live, Operation::ObserveSoap { lot: target })?;
        }
        Step::WeighLot { lot } => {
            let target = lot
                .clone()
                .filter(|s| !s.is_empty())
                .or_else(|| default_target(lab))
                .ok_or(Fail::Code("short"))?;
            execute(
                file,
                live,
                Operation::WeighLot {
                    lot: target,
                    instrument: soap::BALANCE.into(),
                },
            )?;
        }
    }
    Ok(())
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

fn work_on(mut file: SoapFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live = None;
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

impl SoapSession {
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
impl SoapSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// Open (or create) the standard soap bench.
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// Time an operation needs, s, without running it (operation as JSON).
    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        respond((|| {
            let op: Operation = serde_json::from_str(&operation.to_string()).map_err(reason)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(&op)}))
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

    /// Take `grams` of warehouse lot `key` in `region` onto the soap bench.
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
            if !(grams.is_finite() && grams > 0.0 && grams < 1e9) {
                return Err(Fail::Code("input"));
            }
            self.ensure()?;
            let micrograms = (grams * 1e6).round() as u128;
            let to = new_id(&self.file, "received");
            let (file, live) = (&mut self.file, &mut self.live_lab);
            let mut refused = None;
            let issued = economy.bind_mut().issue_warehouse_lot(
                world,
                region,
                &key.to_string(),
                micrograms,
                |lot| match execute(
                    file,
                    live,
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
fn restore(input: &str) -> Result<(SoapFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("soap archive too large".to_string().into());
    }
    let file: SoapFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid soap archive".to_string().into());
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
        Err(Fail::Code(code)) => {
            let mut err = json!({
                "kind": "soap",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            });
            if code == "causticize_temperature"
                && let Ok(p) = params()
            {
                err["low_c"] = json!((p.causticize.minimum_k - CELSIUS_ZERO_K).round() as i64);
                err["high_c"] = json!((p.causticize.maximum_k - CELSIUS_ZERO_K).round() as i64);
            }
            dictionary(json!({"ok": false, "error": err}))
        }
        Err(Fail::Other(error)) => {
            godot_warn!("FAT1c diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "Soap",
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

    fn steps_of(text: &str) -> Vec<Step> {
        parse_steps(text).unwrap()
    }

    fn worked(file: SoapFile, text: &str) -> SoapFile {
        let (_, stages) = work_on(file, &steps_of(text)).unwrap();
        serde_json::from_str(stages.last().unwrap()).unwrap()
    }

    fn live_of(file: &SoapFile) -> Option<Lab> {
        file.experiment.as_ref().map(|r| Lab::replay(r).unwrap())
    }

    fn state(file: &SoapFile) -> Value {
        let live = live_of(file);
        public_state(file, live.as_ref())
    }

    fn refused(file: &SoapFile, text: &str) -> &'static str {
        let before = serde_json::to_string(file).unwrap();
        match work_on(file.clone(), &steps_of(text)) {
            Err(Fail::Code(code)) => {
                assert_eq!(serde_json::to_string(file).unwrap(), before);
                code
            }
            Err(Fail::Other(m)) => panic!("internal error: {m}"),
            Ok(_) => panic!("unexpectedly succeeded: {text}"),
        }
    }

    fn open_file() -> SoapFile {
        let mut file = SoapFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        file
    }

    #[test]
    fn soap_work_causticize_saponify_salt_clark_titrate_refusals_and_restore() {
        let file = open_file();
        // Temperature refusal for causticizing (> 100 C) keeps file unchanged.
        assert_eq!(
            refused(
                &file,
                &json!([
                    {"kind": "weigh", "from": soap::SODA_ASH, "into": "pot", "grams": 40.0},
                    {"kind": "weigh", "from": soap::SLAKED_LIME, "into": "pot", "grams": 32.0},
                    {"kind": "weigh", "from": soap::WATER, "into": "pot", "grams": 400.0},
                    {"kind": "causticize", "temperature_c": 110.0, "stir_minutes": 60.0}
                ])
                .to_string(),
            ),
            "causticize_temperature"
        );
        // Unknown titration method and empty bottle dosing refuse cleanly.
        assert_eq!(
            refused(
                &file,
                &json!([{"kind": "titrate", "lot": soap::TALLOW, "grams": 2.0, "method": "iodine"}])
                    .to_string(),
            ),
            "unknown_method"
        );
        assert_eq!(
            refused(
                &file,
                &json!([{"kind": "dose", "millilitres": 5.0}]).to_string(),
            ),
            "bottle_measure"
        );
        // Titrate raw tallow for saponification value.
        let file = worked(
            file,
            &json!([{"kind": "titrate", "lot": soap::TALLOW, "grams": 2.0, "method": "saponification"}])
                .to_string(),
        );
        let st = state(&file);
        let sv = st["bench"]["titration"]["sv"]["value"].as_f64().unwrap();
        assert!((sv - 195.0).abs() < 15.0, "sv={sv}");
        // Full causticizing -> saponification -> salt out -> take out flow.
        let file = worked(
            file,
            &json!([
                {"kind": "weigh", "from": soap::SODA_ASH, "into": "pot", "grams": 40.0},
                {"kind": "weigh", "from": soap::SLAKED_LIME, "into": "pot", "grams": 32.0},
                {"kind": "weigh", "from": soap::WATER, "into": "pot", "grams": 400.0},
                {"kind": "causticize", "temperature_c": 25.0, "stir_minutes": 60.0}
            ])
            .to_string(),
        );
        let st = state(&file);
        let lye_id = st["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["tag"] == "lye")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        // Wrong kettle charge in pot refuses as not_causticizing_charge.
        assert_eq!(
            refused(
                &file,
                &json!([
                    {"kind": "weigh", "from": soap::TALLOW, "into": "pot", "grams": 20.0},
                    {"kind": "causticize", "temperature_c": 25.0, "stir_minutes": 30.0}
                ])
                .to_string(),
            ),
            "not_causticizing_charge"
        );
        // Weigh tallow + lye into kettle, saponify, salt out, take out, observe & titrate.
        let file = worked(
            file,
            &json!([
                {"kind": "weigh", "from": soap::TALLOW, "into": "kettle", "grams": 50.0},
                {"kind": "weigh", "from": lye_id, "into": "kettle", "grams": 200.0},
                {"kind": "saponify", "temperature_c": 100.0, "hold_minutes": 120.0},
                {"kind": "salt_out", "grams": 30.0, "rest_minutes": 1440.0},
                {"kind": "take_out"},
                {"kind": "observe"},
                {"kind": "titrate", "grams": 2.0, "method": "free_alkali"}
            ])
            .to_string(),
        );
        let st = state(&file);
        let st_json = st.to_string();
        for secret in ["C18H", "Na+", "OH-", "mol", "CaCO3", "formula"] {
            assert!(!st_json.contains(secret), "{secret} in {st_json}");
        }
        assert_eq!(st["bench"]["seen"]["tag"], "soap");
        assert_eq!(st["bench"]["titration"]["tag"], "soap");
        assert_eq!(st["bench"]["titration"]["method"], "free_alkali");
        // Clark's hard-water test on diluted 8-degree hard water (within the table's 1.4..=32 measures).
        let file = worked(
            file,
            &json!([
                {"kind": "weigh", "from": soap::HARD_WATER, "into": "bottle", "grams": 50.0},
                {"kind": "weigh", "from": soap::WATER, "into": "bottle", "grams": 50.0},
                {"kind": "dose", "millilitres": 17.5}
            ])
            .to_string(),
        );
        let st = state(&file);
        assert_eq!(st["bench"]["hardness"]["lather"], "persists");
        assert_eq!(st["bench"]["hardness"]["curd"], true);
        let clark = st["bench"]["hardness"]["clark_degrees"].as_f64().unwrap();
        assert!((clark - 8.0).abs() < 0.6, "clark={clark}");
        // Weighing another hard water after a dosed bottle starts a new bottle.
        let first_bottle = st["bench"]["bottle"].as_str().unwrap().to_owned();
        let file = worked(
            file,
            &json!([
                {"kind": "weigh", "from": soap::MAGNESIA_WATER, "into": "bottle", "grams": 100.0},
                {"kind": "dose", "millilitres": 5.0}
            ])
            .to_string(),
        );
        let st = state(&file);
        let second_bottle = st["bench"]["bottle"].as_str().unwrap().to_owned();
        assert_ne!(second_bottle, first_bottle);
        assert_eq!(st["bench"]["hardness"]["curd"], true);
        // Round-trip save & replay restore.
        let exported = serde_json::to_string(&file).unwrap();
        let (back, restored) = restore(&exported).unwrap();
        assert_eq!(back.serial, file.serial);
        assert_eq!(restored.unwrap().state(), live_of(&file).unwrap().state());
        assert!(
            method("iodine").is_none()
                && method("acid") == Some(chemifacta_core::soap::analysis::Method::Acid)
        );
    }
}
