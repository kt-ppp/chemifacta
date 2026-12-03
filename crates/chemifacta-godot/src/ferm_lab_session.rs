//! FERM1-3 boundary of the fermentation bench: press a sugar root, malt or
//! acid saccharify starch, alcoholic fermentation, acetic fermentation, beer
//! still, classical analyses (polarimeter with Clerget, Fehling, Barfoed,
//! iodine, Balling/hydrometer, acid titration, barium test, methanol colour
//! and refractometer), and per-strain hypothesis/measurement records
//! (docs/design/ferm1-fermentation.md 「FERM1-3 の文言」).
//!
//! Returns numbers, codes, container IDs, ledger material records and what is
//! seen or read, never a lot's composition or a backend result. The complete
//! laboratory record stays in this backend archive and is replay-validated on
//! restore.

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::fermentation::{
    self as core, AceticMethod, AceticStrain, Strain, Tables, data, view::Test,
};
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation,
    RecordedStep,
    fermentation::{self as ferm, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CELSIUS_ZERO_K: f64 = 273.15;
const MAXIMUM_SHOWN_BATCHES: usize = 3;

const CODES: [&str; 17] = [
    "input",
    "short",
    "kind",
    "container",
    "temperature",
    "hours",
    "charge",
    "water",
    "dilution",
    "titre",
    "methanol",
    "no_alcohol",
    "too_strong",
    "too_thick",
    "too_dry",
    "no_enrichment",
    "instrument",
];

const STOCKS: [(&str, &str); 6] = [
    (ferm::GRAIN, "grain"),
    (ferm::MALT, "malt"),
    (ferm::ROOT, "root"),
    (ferm::TUBER, "tuber"),
    (ferm::WOOD_SPIRIT, "wood_spirit"),
    (ferm::WOOD_VINEGAR, "wood_vinegar"),
];

const ALL_STRAINS: [&str; 5] = [
    "brewing_1",
    "brewing_2_cold",
    "wild_monosaccharide",
    "slow_cask",
    "fast_tower",
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StrainHypothesis {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    sugars: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    temperature: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    makes_methanol: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    tar_tolerant: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FermFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    hypotheses: BTreeMap<String, StrainHypothesis>,
}

fn default_dilution() -> f64 {
    1.0
}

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
    ExtractJuice {
        roots: String,
        grams: f64,
        water_grams: f64,
    },
    SaccharifyMalt {
        base: String,
        grams: f64,
        malt: String,
        malt_grams: f64,
        water_grams: f64,
        liquefy_c: f64,
        rest_c: f64,
        rest_hours: f64,
    },
    SaccharifyAcid {
        source: String,
        grams: f64,
        h2so4_grams: f64,
        water_grams: f64,
        temperature_c: f64,
        hours: f64,
        caco3_grams: f64,
    },
    FermentAlcohol {
        must: String,
        grams: f64,
        strain: String,
        temperature_c: f64,
        hours: f64,
    },
    FermentAcetic {
        liquor: String,
        grams: f64,
        strain: String,
        method: String,
        temperature_c: f64,
        hours: f64,
    },
    SendToStill {
        beer: String,
        grams: f64,
    },
    Test {
        lot: String,
        test: String,
        #[serde(default = "default_dilution")]
        dilution: f64,
    },
}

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
pub(crate) struct FermLabSession {
    file: FermFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for FermLabSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: FermFile::default(),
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
        _ => ferm::refusal_code(&error).map(|c| match c {
            "missing" | "insufficient_material" => "short",
            "wrong_material" | "not_a_solution" | "pour" => "kind",
            "temperature_out_of_range" => "temperature",
            "hours_out_of_range" => "hours",
            "charge_out_of_range" => "charge",
            "water_out_of_range" => "water",
            "titre_out_of_range" => "titre",
            "methanol_present" => "methanol",
            "balance" => "input",
            other => CODES
                .iter()
                .copied()
                .find(|known| *known == other)
                .unwrap_or("input"),
        }),
    };
    match code {
        Some(code) => Fail::Code(code),
        None => Fail::Other(error.to_string()),
    }
}

fn steps(file: &FermFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

fn made(file: &FermFile) -> BTreeSet<&str> {
    steps(file)
        .iter()
        .flat_map(|s| match &s.operation {
            Operation::PourFerm { to, .. } => vec![to.as_str()],
            Operation::PressJuiceFerm {
                juice_to, pulp_to, ..
            } => vec![juice_to.as_str(), pulp_to.as_str()],
            Operation::MashMaltFerm { mash_to, .. } => vec![mash_to.as_str()],
            Operation::CookAcidFerm {
                mash_to,
                sludge_to,
                gas_to,
                ..
            } => {
                let mut v = vec![mash_to.as_str()];
                if let Some(s) = sludge_to {
                    v.push(s.as_str());
                }
                if let Some(g) = gas_to {
                    v.push(g.as_str());
                }
                v
            }
            Operation::FermentAlcoholFerm {
                beer_to, gas_to, ..
            } => vec![beer_to.as_str(), gas_to.as_str()],
            Operation::FermentAceticFerm {
                vinegar_to, gas_to, ..
            } => vec![vinegar_to.as_str(), gas_to.as_str()],
            Operation::StripBeerFerm {
                spirit_to,
                stillage_to,
                ..
            } => vec![spirit_to.as_str(), stillage_to.as_str()],
            _ => Vec::new(),
        })
        .collect()
}

fn new_id(file: &FermFile, tag: &str) -> String {
    let number = made(file).iter().filter(|c| tag_of(c) == tag).count() + 1;
    format!("ferm-{tag}-{}-{number}", steps(file).len() + 1)
}

fn tag_of(id: &str) -> &str {
    if let Some((_, tag)) = STOCKS.iter().find(|(stock, _)| *stock == id) {
        return tag;
    }
    let parts: Vec<&str> = id.split('-').collect();
    if parts.len() == 4
        && parts[0] == "ferm"
        && parts[2].parse::<usize>().is_ok()
        && parts[3].parse::<u32>().is_ok()
    {
        return parts[1];
    }
    "received"
}

fn made_in(id: &str) -> usize {
    if STOCKS.iter().any(|(stock, _)| *stock == id) {
        return 0;
    }
    id.split('-')
        .nth(2)
        .and_then(|part| part.parse::<usize>().ok())
        .unwrap_or(0)
}

fn number_of(id: &str) -> Option<u32> {
    if STOCKS.iter().any(|(stock, _)| *stock == id) {
        return None;
    }
    id.strip_prefix("ferm-")?.split('-').nth(2)?.parse().ok()
}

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
        Err(Fail::Code("charge"))
    }
}

fn nonneg_kg(grams: f64) -> Result<f64, Fail> {
    if grams.is_finite() && grams >= 0.0 {
        Ok(grams * 1e-3)
    } else {
        Err(Fail::Code("water"))
    }
}

fn celsius(c: f64) -> Result<f64, Fail> {
    if c.is_finite() {
        Ok(c + CELSIUS_ZERO_K)
    } else {
        Err(Fail::Code("temperature"))
    }
}

fn strain_of(code: &str) -> Result<Strain, Fail> {
    match code {
        "brewing_1" => Ok(Strain::Brewing1),
        "brewing_2_cold" => Ok(Strain::Brewing2Cold),
        "wild_monosaccharide" => Ok(Strain::WildMonosaccharide),
        _ => Err(Fail::Code("input")),
    }
}

fn strain_code(strain: Strain) -> &'static str {
    match strain {
        Strain::Brewing1 => "brewing_1",
        Strain::Brewing2Cold => "brewing_2_cold",
        Strain::WildMonosaccharide => "wild_monosaccharide",
    }
}

fn acetic_strain_of(code: &str) -> Result<AceticStrain, Fail> {
    match code {
        "slow_cask" => Ok(AceticStrain::SlowCask),
        "fast_tower" => Ok(AceticStrain::FastTower),
        _ => Err(Fail::Code("input")),
    }
}

fn acetic_strain_code(strain: AceticStrain) -> &'static str {
    match strain {
        AceticStrain::SlowCask => "slow_cask",
        AceticStrain::FastTower => "fast_tower",
    }
}

fn acetic_method_of(code: &str) -> Result<AceticMethod, Fail> {
    match code {
        "cask" => Ok(AceticMethod::Cask),
        "tower" => Ok(AceticMethod::Tower),
        _ => Err(Fail::Code("input")),
    }
}

fn acetic_method_code(method: AceticMethod) -> &'static str {
    match method {
        AceticMethod::Cask => "cask",
        AceticMethod::Tower => "tower",
    }
}

fn test_of(code: &str, dilution: f64) -> Result<Test, Fail> {
    match code {
        "polarimeter" => Ok(Test::Polarimeter { inverted: false }),
        "clerget" => Ok(Test::Polarimeter { inverted: true }),
        "fehling" => Ok(Test::Fehling { dilution }),
        "barfoed" => Ok(Test::Barfoed),
        "iodine" => Ok(Test::Iodine),
        "balling" => Ok(Test::Gravity),
        "total_acid" => Ok(Test::TotalAcid),
        "volatile_acid" => Ok(Test::VolatileAcid),
        "barium_ash" => Ok(Test::MineralAcid),
        "methanol_colour" => Ok(Test::MethanolColour),
        "methanol_refractometer" => Ok(Test::MethanolRefractometer),
        _ => Err(Fail::Code("input")),
    }
}

fn operation(file: &FermFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    Ok(match step {
        Step::Pour { from, to, grams } => Operation::PourFerm {
            from: target(lab, from)?,
            to: match to.as_deref().filter(|s| !s.is_empty()) {
                Some(to) => target(lab, to)?,
                None => new_id(file, "mixed"),
            },
            mass_kg: kg(*grams)?,
        },
        Step::Weigh { lot } => Operation::WeighFerm {
            lot: target(lab, lot)?,
        },
        Step::Observe { lot } => Operation::ObserveFerm {
            lot: target(lab, lot)?,
        },
        Step::ExtractJuice {
            roots,
            grams,
            water_grams,
        } => Operation::PressJuiceFerm {
            roots: target(lab, roots)?,
            root_kg: kg(*grams)?,
            water_kg: nonneg_kg(*water_grams)?,
            juice_to: new_id(file, "juice"),
            pulp_to: new_id(file, "pulp"),
        },
        Step::SaccharifyMalt {
            base,
            grams,
            malt,
            malt_grams,
            water_grams,
            liquefy_c,
            rest_c,
            rest_hours,
        } => Operation::MashMaltFerm {
            base: target(lab, base)?,
            base_kg: kg(*grams)?,
            malt: target(lab, malt)?,
            malt_kg: kg(*malt_grams)?,
            water_kg: nonneg_kg(*water_grams)?,
            liquefy_k: celsius(*liquefy_c)?,
            rest_k: celsius(*rest_c)?,
            rest_hours: *rest_hours,
            mash_to: new_id(file, "mash"),
        },
        Step::SaccharifyAcid {
            source,
            grams,
            h2so4_grams,
            water_grams,
            temperature_c,
            hours,
            caco3_grams,
        } => Operation::CookAcidFerm {
            source: target(lab, source)?,
            kg: kg(*grams)?,
            h2so4_kg: nonneg_kg(*h2so4_grams)?,
            water_kg: nonneg_kg(*water_grams)?,
            temperature_k: celsius(*temperature_c)?,
            hours: *hours,
            caco3_kg: nonneg_kg(*caco3_grams)?,
            mash_to: new_id(file, "mash"),
            sludge_to: (*caco3_grams > 0.0).then(|| new_id(file, "sludge")),
            gas_to: (*caco3_grams > 0.0 && *h2so4_grams > 0.0).then(|| new_id(file, "gas")),
        },
        Step::FermentAlcohol {
            must,
            grams,
            strain,
            temperature_c,
            hours,
        } => Operation::FermentAlcoholFerm {
            must: target(lab, must)?,
            kg: kg(*grams)?,
            strain: strain_of(strain)?,
            temperature_k: celsius(*temperature_c)?,
            hours: *hours,
            beer_to: new_id(file, "beer"),
            gas_to: new_id(file, "gas"),
        },
        Step::FermentAcetic {
            liquor,
            grams,
            strain,
            method,
            temperature_c,
            hours,
        } => Operation::FermentAceticFerm {
            liquor: target(lab, liquor)?,
            kg: kg(*grams)?,
            strain: acetic_strain_of(strain)?,
            method: acetic_method_of(method)?,
            temperature_k: celsius(*temperature_c)?,
            hours: *hours,
            vinegar_to: new_id(file, "vinegar"),
            gas_to: new_id(file, "gas"),
        },
        Step::SendToStill { beer, grams } => Operation::StripBeerFerm {
            beer: target(lab, beer)?,
            kg: kg(*grams)?,
            spirit_to: new_id(file, "spirit"),
            stillage_to: new_id(file, "stillage"),
        },
        Step::Test {
            lot,
            test,
            dilution,
        } => Operation::TestFerm {
            lot: target(lab, lot)?,
            test: test_of(test, *dilution)?,
        },
    })
}

fn kind_of(op: &Operation) -> (&'static str, Vec<&str>) {
    match op {
        Operation::PourFerm { from, .. } => ("pour", vec![from]),
        Operation::WeighFerm { lot } => ("weigh", vec![lot]),
        Operation::ObserveFerm { lot } => ("observe", vec![lot]),
        Operation::PressJuiceFerm { roots, .. } => ("extract_juice", vec![roots]),
        Operation::MashMaltFerm { base, malt, .. } => ("saccharify_malt", vec![base, malt]),
        Operation::CookAcidFerm { source, .. } => ("saccharify_acid", vec![source]),
        Operation::FermentAlcoholFerm { must, .. } => ("ferment_alcohol", vec![must]),
        Operation::FermentAceticFerm { liquor, .. } => ("ferment_acetic", vec![liquor]),
        Operation::StripBeerFerm { beer, .. } => ("send_to_still", vec![beer]),
        Operation::TestFerm { lot, test } => (
            match test {
                Test::Polarimeter { inverted: false } => "polarimeter",
                Test::Polarimeter { inverted: true } => "clerget",
                Test::Fehling { .. } => "fehling",
                Test::Barfoed => "barfoed",
                Test::Iodine => "iodine",
                Test::Gravity => "balling",
                Test::TotalAcid => "total_acid",
                Test::VolatileAcid => "volatile_acid",
                Test::MineralAcid => "barium_ash",
                Test::MethanolColour => "methanol_colour",
                Test::MethanolRefractometer => "methanol_refractometer",
            },
            vec![lot],
        ),
        _ => ("other", Vec::new()),
    }
}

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

/// Qualitative phenomenon alerts and per-strain measurement summaries derived
/// purely from observed step outcomes (never disclosing hidden lot compositions).
struct ObservedSummary {
    alerts_by_step: BTreeMap<usize, Vec<&'static str>>,
    strains: Value,
}

#[derive(Default)]
struct StrainMeasured {
    trials: usize,
    temps_c: Vec<f64>,
    substrates: BTreeSet<String>,
    worked_substrates: BTreeSet<String>,
    failed_substrates: BTreeSet<String>,
    max_heat_kj: Option<f64>,
    max_ethanol_pct: Option<f64>,
    max_acetic_pct: Option<f64>,
    temperature_too_high: bool,
    stopped_by_alcohol: bool,
    tar_poisoned: bool,
    methanol_verdicts: BTreeSet<String>,
}

fn observe_experiment(file: &FermFile) -> ObservedSummary {
    let mut alerts_by_step: BTreeMap<usize, Vec<&'static str>> = BTreeMap::new();
    let mut by_strain: BTreeMap<&'static str, StrainMeasured> = BTreeMap::new();
    for s in ALL_STRAINS {
        by_strain.insert(s, StrainMeasured::default());
    }
    let Some(record) = &file.experiment else {
        return ObservedSummary {
            alerts_by_step,
            strains: strain_summary_json(&by_strain),
        };
    };
    let Ok(t) = Tables::builtin() else {
        return ObservedSummary {
            alerts_by_step,
            strains: strain_summary_json(&by_strain),
        };
    };
    // Track which strain produced each fermented vessel (beer / vinegar / spirit).
    let mut vessel_strain: BTreeMap<String, &'static str> = BTreeMap::new();
    // Replay step-by-step to catch qualitative biological limits (heat kill,
    // ethanol inhibition, wood tar poisoning) without exposing compositions.
    let mut lab = Lab::replay_prefix(record, 0).ok();

    for (idx, step) in record.steps.iter().enumerate() {
        let mut step_alerts: Vec<&'static str> = Vec::new();
        match &step.operation {
            Operation::FermentAlcoholFerm {
                must,
                kg,
                strain,
                temperature_k,
                hours,
                beer_to,
                ..
            } => {
                let sc = strain_code(*strain);
                let temp_c = ((temperature_k - CELSIUS_ZERO_K) * 10.0).round() / 10.0;
                let heat_kj = step
                    .result
                    .measurements
                    .iter()
                    .find(|m| m.instrument == ferm::CALORIMETER)
                    .map(|m| m.value / 1000.0)
                    .unwrap_or(0.0);
                let mut stopped = false;
                let mut hexose = 0.0;
                if let Some(l) = lab.as_ref()
                    && let Some(lot) = l.state().organic_lots.get(must)
                    && let Ok(res) =
                        core::ferment_alcohol(lot, *kg, *strain, *temperature_k, *hours, &t)
                {
                    stopped = res.stopped_by_alcohol;
                    hexose = res.hexose_mol;
                }
                let killed = *temperature_k >= strain.settings(&t).t_kill_k;
                if killed {
                    step_alerts.push("temperature_too_high");
                } else if stopped {
                    step_alerts.push("ethanol_too_strong");
                }
                vessel_strain.insert(beer_to.clone(), sc);
                if let Some(m) = by_strain.get_mut(sc) {
                    m.trials += 1;
                    m.temps_c.push(temp_c);
                    let sub = tag_of(must).to_owned();
                    m.substrates.insert(sub.clone());
                    if hexose > 1e-6 {
                        m.worked_substrates.insert(sub);
                    } else if !killed && !stopped {
                        m.failed_substrates.insert(sub);
                    }
                    if heat_kj > 0.0 {
                        m.max_heat_kj = Some(m.max_heat_kj.map_or(heat_kj, |v| v.max(heat_kj)));
                    }
                    if killed {
                        m.temperature_too_high = true;
                    }
                    if stopped {
                        m.stopped_by_alcohol = true;
                    }
                }
            }
            Operation::FermentAceticFerm {
                liquor,
                kg,
                strain,
                method,
                temperature_k,
                hours,
                vinegar_to,
                ..
            } => {
                let sc = acetic_strain_code(*strain);
                let temp_c = ((temperature_k - CELSIUS_ZERO_K) * 10.0).round() / 10.0;
                let sset = match strain {
                    AceticStrain::SlowCask => &t.settings.acetic.slow_cask,
                    AceticStrain::FastTower => &t.settings.acetic.fast_tower,
                };
                let mut poisoned = false;
                let mut converted = 0.0;
                let mut strong_ethanol = false;
                if let Some(l) = lab.as_ref()
                    && let Some(lot) = l.state().organic_lots.get(liquor)
                    && let Ok(res) =
                        core::ferment_acetic(lot, *kg, *strain, *method, *temperature_k, *hours, &t)
                {
                    poisoned = res.poisoned;
                    converted = res.converted;
                    let content = core::Content::of(lot);
                    if let Ok(total_kg) = t.mass_kg(lot)
                        && total_kg > 0.0
                        && content.ethanol * t.mm.ethanol / total_kg
                            >= t.settings.acetic.hard_ethanol_fraction
                    {
                        strong_ethanol = true;
                    }
                }
                let killed = *temperature_k >= sset.t_max_k;
                if poisoned {
                    step_alerts.push("tar_poisoned");
                } else if killed {
                    step_alerts.push("temperature_too_high");
                } else if strong_ethanol {
                    step_alerts.push("ethanol_too_strong");
                }
                vessel_strain.insert(vinegar_to.clone(), sc);
                if let Some(m) = by_strain.get_mut(sc) {
                    m.trials += 1;
                    m.temps_c.push(temp_c);
                    let sub = tag_of(liquor).to_owned();
                    m.substrates.insert(sub.clone());
                    if converted > 1e-4 {
                        m.worked_substrates.insert(sub);
                    }
                    if poisoned {
                        m.tar_poisoned = true;
                    }
                    if killed {
                        m.temperature_too_high = true;
                    }
                }
            }
            Operation::StripBeerFerm {
                beer, spirit_to, ..
            } => {
                if let Some(&sc) = vessel_strain.get(beer) {
                    vessel_strain.insert(spirit_to.clone(), sc);
                }
            }
            Operation::TestFerm { lot, .. } => {
                if let Some(&sc) = vessel_strain.get(lot)
                    && let Some(entry) = by_strain.get_mut(sc)
                {
                    for meas in &step.result.measurements {
                        if meas.instrument == ferm::ETHANOL_FRACTION {
                            let pct = meas.value * 100.0;
                            entry.max_ethanol_pct =
                                Some(entry.max_ethanol_pct.map_or(pct, |v| v.max(pct)));
                        }
                        if meas.instrument == ferm::ACETIC_FRACTION {
                            let pct = meas.value * 100.0;
                            entry.max_acetic_pct =
                                Some(entry.max_acetic_pct.map_or(pct, |v| v.max(pct)));
                        }
                    }
                    for obs in &step.result.observations {
                        if let ObservationKind::Ferm(seen) = &obs.kind
                            && seen.trial == "methanol_colour"
                            && seen.verdict_code != "none"
                        {
                            entry.methanol_verdicts.insert(seen.verdict_code.clone());
                        }
                    }
                }
            }
            _ => {}
        }
        if !step_alerts.is_empty() {
            alerts_by_step.insert(idx, step_alerts);
        }
        if let Some(l) = lab.as_mut() {
            let _ = l.execute(step.operation.clone());
        }
    }
    ObservedSummary {
        alerts_by_step,
        strains: strain_summary_json(&by_strain),
    }
}

fn strain_summary_json(map: &BTreeMap<&'static str, StrainMeasured>) -> Value {
    let mut out = serde_json::Map::new();
    for (k, v) in map {
        let min_t = v.temps_c.iter().copied().reduce(f64::min);
        let max_t = v.temps_c.iter().copied().reduce(f64::max);
        out.insert(
            (*k).to_owned(),
            json!({
                "trials": v.trials,
                "min_temp_c": min_t,
                "max_temp_c": max_t,
                "substrates": v.substrates.iter().cloned().collect::<Vec<_>>(),
                "worked_substrates": v.worked_substrates.iter().cloned().collect::<Vec<_>>(),
                "failed_substrates": v.failed_substrates.iter().cloned().collect::<Vec<_>>(),
                "max_heat_kj": v.max_heat_kj,
                "max_ethanol_pct": v.max_ethanol_pct,
                "max_acetic_pct": v.max_acetic_pct,
                "temperature_too_high": v.temperature_too_high,
                "stopped_by_alcohol": v.stopped_by_alcohol,
                "tar_poisoned": v.tar_poisoned,
                "methanol_verdicts": v.methanol_verdicts.iter().cloned().collect::<Vec<_>>(),
            }),
        );
    }
    Value::Object(out)
}

fn step_view(at: usize, global_idx: usize, s: &RecordedStep, summary: &ObservedSummary) -> Value {
    let (kind, inputs) = kind_of(&s.operation);
    let set = match &s.operation {
        Operation::MashMaltFerm {
            liquefy_k,
            rest_k,
            rest_hours,
            ..
        } => json!({
            "liquefy_c": ((liquefy_k - CELSIUS_ZERO_K) * 10.0).round() / 10.0,
            "temperature_c": ((rest_k - CELSIUS_ZERO_K) * 10.0).round() / 10.0,
            "hours": rest_hours,
        }),
        Operation::CookAcidFerm {
            temperature_k,
            hours,
            ..
        } => json!({
            "temperature_c": ((temperature_k - CELSIUS_ZERO_K) * 10.0).round() / 10.0,
            "hours": hours,
        }),
        Operation::FermentAlcoholFerm {
            strain,
            temperature_k,
            hours,
            ..
        } => json!({
            "strain": strain_code(*strain),
            "temperature_c": ((temperature_k - CELSIUS_ZERO_K) * 10.0).round() / 10.0,
            "hours": hours,
        }),
        Operation::FermentAceticFerm {
            strain,
            method,
            temperature_k,
            hours,
            ..
        } => json!({
            "strain": acetic_strain_code(*strain),
            "method": acetic_method_code(*method),
            "temperature_c": ((temperature_k - CELSIUS_ZERO_K) * 10.0).round() / 10.0,
            "hours": hours,
        }),
        Operation::TestFerm {
            test: Test::Fehling { dilution },
            ..
        } => json!({ "dilution": dilution }),
        _ => Value::Null,
    };
    let seen: Vec<Value> = s
        .result
        .observations
        .iter()
        .filter_map(|o| match &o.kind {
            ObservationKind::Ferm(x) => Some(json!({
                "vessel": named(&o.vessel),
                "trial": x.trial,
                "appearance": x.appearance_code,
                "code": x.verdict_code,
            })),
            _ => None,
        })
        .collect();
    let alerts: Vec<&'static str> = summary
        .alerts_by_step
        .get(&global_idx)
        .cloned()
        .unwrap_or_default();
    json!({
        "at": at,
        "kind": kind,
        "inputs": inputs.iter().map(|id| named(id)).collect::<Vec<_>>(),
        "set": set,
        "readings": s.result.measurements.iter().map(reading).collect::<Vec<_>>(),
        "seen": seen,
        "alerts": alerts,
        "elapsed_s": s.result.time_s,
    })
}

fn batches_view(file: &FermFile, summary: &ObservedSummary) -> Vec<Value> {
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
                    .map(|(at, s)| step_view(at, start + at, s, summary))
                    .collect::<Vec<_>>(),
            })
        })
        .collect()
}

fn name_code(lot: &chemifacta_core::organic::OrganicLot) -> &'static str {
    match lot.material.as_str() {
        core::GRAIN_RECORD => "grain",
        core::MALT_RECORD => "malt",
        core::ROOT_RECORD => "root",
        core::TUBER_RECORD => "tuber",
        core::JUICE_RECORD => "sweet_juice",
        core::PULP_RECORD => "pulp",
        core::MASH_RECORD => "mash",
        core::BEER_RECORD => "beer",
        core::VINEGAR_RECORD => "vinegar",
        core::STILLAGE_RECORD => "stillage",
        core::SLUDGE_RECORD => "sludge",
        core::GAS_RECORD => "gas",
        core::WOOD_SPIRIT_RECORD => "wood_spirit",
        core::PYROLIGNEOUS_RECORD => "pyroligneous",
        core::SPIRIT_RECORD => "spirit",
        _ => "",
    }
}

fn lots_view(lab: &Lab) -> Vec<Value> {
    let tables = Tables::builtin().ok();
    lab.state()
        .organic_lots
        .iter()
        .map(|(id, lot)| {
            let mut v = named(id);
            v["material"] = json!(lot.material);
            v["name_code"] = json!(name_code(lot));
            v["kg"] = json!(tables.as_ref().and_then(|t| t.mass_kg(lot).ok()));
            v
        })
        .collect()
}

fn limits() -> Value {
    let Ok(s) = data::settings() else {
        return Value::Null;
    };
    json!({
        "charge_g": s.ranges.charge_kg.map(|kg| kg * 1e3),
        "water_g": s.ranges.water_kg.map(|kg| kg * 1e3),
        "temperature_c": s.ranges.temperature_k.map(|k| k - CELSIUS_ZERO_K),
        "acid_temperature_c": s.acid.temperature_k.map(|k| k - CELSIUS_ZERO_K),
        "hours": s.ranges.hours,
        "strains": ["brewing_1", "brewing_2_cold", "wild_monosaccharide"],
        "acetic_strains": ["slow_cask", "fast_tower"],
        "acetic_methods": ["cask", "tower"],
        "liquefy_temperatures_c": [60, 65, 70, 75, 80, 95],
        "rest_temperatures_c": [40, 50, 55, 60, 65, 75],
        "ferment_temperatures_c": [15, 20, 25, 27.5, 30, 35, 42],
        "acetic_temperatures_c": [20, 25, 30, 37, 45],
        "acid_cook_temperatures_c": [125, 135, 140, 148],
    })
}

fn hypotheses_view(file: &FermFile) -> Value {
    let mut map = serde_json::Map::new();
    for s in ALL_STRAINS {
        let h = file.hypotheses.get(s).cloned().unwrap_or_default();
        map.insert(
            s.to_owned(),
            json!({
                "sugars": h.sugars,
                "temperature": h.temperature,
                "makes_methanol": h.makes_methanol,
                "tar_tolerant": h.tar_tolerant,
            }),
        );
    }
    Value::Object(map)
}

fn public_state(file: &FermFile, lab: Option<&Lab>) -> Value {
    let summary = observe_experiment(file);
    let bench = match lab {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "lots": lots_view(lab),
            "batches": batches_view(file, &summary),
        }),
    };
    json!({
        "ok": true,
        "bench": bench,
        "limits": limits(),
        "claim": file.claim,
        "hypotheses": hypotheses_view(file),
        "strain_measurements": summary.strains,
    })
}

fn lab_of<'a>(file: &mut FermFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = ferm::ferm_lab(serial).map_err(reason)?;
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

fn run_step(file: &mut FermFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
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

fn work_action(steps: &[Step]) -> &'static str {
    fn rank(step: &Step) -> (u8, &'static str) {
        match step {
            Step::FermentAlcohol { .. } => (0, "ferm_alcohol"),
            Step::FermentAcetic { .. } => (1, "ferm_acetic"),
            Step::SendToStill { .. } => (2, "ferm_still"),
            Step::SaccharifyMalt { .. } => (3, "ferm_saccharify_malt"),
            Step::SaccharifyAcid { .. } => (4, "ferm_saccharify_acid"),
            Step::ExtractJuice { .. } => (5, "ferm_extract_juice"),
            Step::Test { test, .. } => (
                6,
                match test.as_str() {
                    "polarimeter" => "ferm_polarimeter",
                    "clerget" => "ferm_clerget",
                    "fehling" => "ferm_fehling",
                    "barfoed" => "ferm_barfoed",
                    "iodine" => "ferm_iodine",
                    "balling" => "ferm_balling",
                    "total_acid" | "volatile_acid" => "ferm_acid_titrate",
                    "barium_ash" => "ferm_barium_ash",
                    _ => "ferm_methanol_test",
                },
            ),
            Step::Pour { .. } => (7, "ferm_pour"),
            Step::Weigh { .. } => (8, "ferm_weigh"),
            Step::Observe { .. } => (9, "ferm_observe"),
        }
    }
    steps
        .iter()
        .map(rank)
        .min_by_key(|(r, _)| *r)
        .map_or("ferm_observe", |(_, key)| key)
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

fn work_on(mut file: FermFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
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

impl FermLabSession {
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
impl FermLabSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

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

    #[func]
    fn work_now(&mut self, steps_json: GString) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            let steps = parse_steps(&steps_json.to_string())?;
            let (before, stages) = work_on(self.file.clone(), &steps)?;
            Ok(json!({"ok": true, "before": before, "stages": stages}))
        })())
    }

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

    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| Fail::Code("input"))?;
            self.file.claim = (id > 0).then_some(id);
            Ok(self.state_value())
        })())
    }

    /// Record or clear the player's hypothesis for a microbial strain.
    #[func]
    fn set_hypothesis(
        &mut self,
        strain: GString,
        sugars: GString,
        temperature: GString,
        makes_methanol: GString,
        tar_tolerant: GString,
    ) -> VarDictionary {
        respond((|| {
            let key = strain.to_string();
            if !ALL_STRAINS.contains(&key.as_str()) {
                return Err(Fail::Code("input"));
            }
            let h = StrainHypothesis {
                sugars: sugars.to_string().trim().to_owned(),
                temperature: temperature.to_string().trim().to_owned(),
                makes_methanol: makes_methanol.to_string().trim().to_owned(),
                tar_tolerant: tar_tolerant.to_string().trim().to_owned(),
            };
            if h == StrainHypothesis::default() {
                self.file.hypotheses.remove(&key);
            } else {
                self.file.hypotheses.insert(key, h);
            }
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

fn restore(input: &str) -> Result<(FermFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("fermentation archive too large".to_string().into());
    }
    let file: FermFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid fermentation archive".to_string().into());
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
                "kind": "ferm_lab",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("FERM1-3 diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "FermLab",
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

    fn worked(file: FermFile, value: Value) -> FermFile {
        let (_, stages) = work_on(file, &steps_of(value)).unwrap();
        serde_json::from_str(stages.last().unwrap()).unwrap()
    }

    fn live_of(file: &FermFile) -> Lab {
        Lab::replay(file.experiment.as_ref().unwrap()).unwrap()
    }

    fn state(file: &FermFile) -> Value {
        public_state(file, Some(&live_of(file)))
    }

    fn refused(file: &FermFile, value: Value) -> &'static str {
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

    fn open_file() -> FermFile {
        let mut file = FermFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        file
    }

    #[test]
    fn ferm_bench_works_hypotheses_alerts_refusals_and_restore() {
        let file = open_file();
        let st = state(&file);
        assert_eq!(st["bench"]["lots"].as_array().unwrap().len(), STOCKS.len());
        for code in CODES {
            assert_eq!(CODES.iter().filter(|c| **c == code).count(), 1, "{code}");
        }

        // Refusals: missing lot, bad material, bad temperature.
        for (value, code) in [
            (json!([{"kind": "weigh", "lot": "auto:beer"}]), "short"),
            (
                json!([{"kind": "extract_juice", "roots": ferm::GRAIN, "grams": 5000.0, "water_grams": 5000.0}]),
                "kind",
            ),
            (
                json!([{"kind": "saccharify_acid", "source": ferm::GRAIN, "grams": 5000.0, "h2so4_grams": 100.0, "water_grams": 15000.0, "temperature_c": 200.0, "hours": 1.5, "caco3_grams": 100.0}]),
                "temperature",
            ),
        ] {
            assert_eq!(refused(&file, value.clone()), code, "{value}");
        }

        // Extract juice, ferment, strip, and measure ethanol.
        let file = worked(
            file,
            json!([
                {"kind": "extract_juice", "roots": ferm::ROOT, "grams": 20000.0, "water_grams": 20000.0},
                {"kind": "ferment_alcohol", "must": "auto:juice", "grams": 30000.0, "strain": "brewing_1", "temperature_c": 27.5, "hours": 120.0},
                {"kind": "send_to_still", "beer": "auto:beer", "grams": 20000.0},
                {"kind": "test", "lot": "auto:spirit", "test": "balling"},
                {"kind": "test", "lot": "auto:spirit", "test": "methanol_colour"}
            ]),
        );
        let st = state(&file);
        let batch = &st["bench"]["batches"][0];
        assert_eq!(batch["action"], "ferm_alcohol");
        let done = batch["steps"].as_array().unwrap();
        let spirit_readings = done[3]["readings"].as_array().unwrap();
        assert!(
            spirit_readings
                .iter()
                .any(|r| r["instrument"] == ferm::ETHANOL_FRACTION
                    && r["value"].as_f64().unwrap() > 0.05),
            "{spirit_readings:?}"
        );
        assert_eq!(done[4]["seen"][0]["code"], "methanol_red");
        assert!(
            st["strain_measurements"]["brewing_1"]["max_ethanol_pct"]
                .as_f64()
                .unwrap()
                > 5.0
        );
        assert_eq!(
            st["strain_measurements"]["brewing_1"]["methanol_verdicts"],
            json!(["methanol_red"])
        );

        // Temperature too high alerts and wood tar poisoning alerts.
        let file = worked(
            file,
            json!([
                {"kind": "ferment_alcohol", "must": "auto:juice", "grams": 5000.0, "strain": "brewing_1", "temperature_c": 42.0, "hours": 24.0},
                {"kind": "ferment_acetic", "liquor": ferm::WOOD_VINEGAR, "grams": 2000.0, "strain": "fast_tower", "method": "tower", "temperature_c": 37.0, "hours": 24.0}
            ]),
        );
        let st = state(&file);
        let done = st["bench"]["batches"][0]["steps"].as_array().unwrap();
        assert_eq!(done[0]["alerts"], json!(["temperature_too_high"]));
        assert_eq!(done[1]["alerts"], json!(["tar_poisoned"]));
        assert_eq!(
            st["strain_measurements"]["brewing_1"]["temperature_too_high"],
            true
        );
        assert_eq!(
            st["strain_measurements"]["fast_tower"]["tar_poisoned"],
            true
        );

        // No hidden composition fields leak.
        let text = st.to_string();
        for hidden in [
            "substance.",
            "polymer.",
            "species.",
            "unidentified",
            "fed_reagent",
        ] {
            assert!(!text.contains(hidden), "{hidden} in {text}");
        }

        // Round-trip save and restore.
        let exported = serde_json::to_string(&file).unwrap();
        let (back, restored) = restore(&exported).unwrap();
        assert_eq!(public_state(&back, restored.as_ref()), st);
    }
}
