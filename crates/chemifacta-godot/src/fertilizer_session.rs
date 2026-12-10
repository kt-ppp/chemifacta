//! ACID2b / ACID2c Godot orchestration boundary (`FertilizerSession`):
//! - Generate HCl off-gas from salt and sulfuric acid and absorb it in a
//!   water absorption tower;
//! - Mix bone ash or phosphate rock with sulfuric acid and cure the resulting
//!   superphosphate;
//! - Combine ammonia liquor / mother liquor and crystallize ammonium sulfate;
//! - Run gravimetric phosphorus analysis (water extract, citrate extract or
//!   acid digestion -> magnesia-mixture precipitation -> ignition to
//!   `Mg2P2O7` -> calculation from balance readings only) and acid titration;
//! - Observe physical state and weigh lots;
//! - Draft step execution (`work_now`, `start_work`, `poll_work`,
//!   `start_estimate`, `poll_estimate`, `discard_estimate`), warehouse lot and
//!   survey sample transfer, and notebook claim binding for the ACID2c screen
//!   「酸と肥料の実験」.
//!
//! Returns numbers, codes and container IDs only, plus the operation duration
//! (`seconds`) for the RT1 research-time model. The complete laboratory record
//! stays in the backend archive and is replay-validated on restore; lot
//! compositions and backend evaluations are never returned.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use chemifacta_core::{
    element::ElementTable,
    fertilizer::{
        ammonium_sulfate::AmmoniumSulfateSettings,
        analysis::{self, ExtractionMode},
        hcl::{HclAbsorptionSettings, HclGeneratorSettings},
    },
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation, RecordedStep,
    fertilizer::{self, FertilizerObservation, operation_seconds},
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::background::{Background, Tickets};

type Work = Background<Result<(String, Vec<String>), Fail>>;

const CELSIUS_ZERO_K: f64 = 273.15;
const PREFIX: &str = "fert";
const DEFAULT_ACID_DIGESTION_H_MOL: f64 = 0.25;
const DEFAULT_MAGNESIA_MG_MOL: f64 = 0.05;
const DEFAULT_AMMONIA_NH3_MOL: f64 = 0.10;
const DEFAULT_COOLING_W_PER_K: f64 = 100.0;
const DEFAULT_GENERATOR_HOLD_S: f64 = 3600.0;
const DEFAULT_AMMONIUM_SULFATE_NTU: f64 = 5.0;

fn elements() -> &'static ElementTable {
    static TABLE: OnceLock<ElementTable> = OnceLock::new();
    TABLE.get_or_init(|| ElementTable::builtin().expect("bundled element table"))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WarehouseOrigin {
    region: u32,
    key: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FertilizerFile {
    serial: u64,
    #[serde(default, alias = "experiment")]
    fertilizer: Option<ExperimentRecord>,
    #[serde(default)]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    warehouse_origins: BTreeMap<String, WarehouseOrigin>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    warehouse_assays: BTreeMap<String, StoredWarehouseAssay>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredWarehouseAssay {
    region: u32,
    key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    n_percent: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    p2o5_percent: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    p2o5_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    k2o_percent: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WarehouseFertilizerAssay {
    pub(crate) n_percent: Option<f64>,
    pub(crate) p2o5_percent: Option<f64>,
    pub(crate) p2o5_mode: Option<String>,
    pub(crate) k2o_percent: Option<f64>,
}

fn extraction_mode_code(mode: ExtractionMode) -> &'static str {
    match mode {
        ExtractionMode::Water => "water",
        ExtractionMode::Citrate => "citrate",
        ExtractionMode::AcidDigestion { .. } => "acid",
    }
}

fn assay_map_key(region: u32, key: &str) -> String {
    format!("{region}:{key}")
}

fn sync_warehouse_assays(file: &mut FertilizerFile) {
    let mut extract_origin: BTreeMap<String, (WarehouseOrigin, &'static str)> = BTreeMap::new();
    let mut precip_origin: BTreeMap<String, (WarehouseOrigin, &'static str)> = BTreeMap::new();
    let mut ignited_origin: BTreeMap<String, (WarehouseOrigin, &'static str)> = BTreeMap::new();
    let mut latest_ignited: Option<(WarehouseOrigin, &'static str)> = None;

    let mut latest: BTreeMap<String, StoredWarehouseAssay> = BTreeMap::new();
    for s in steps(file) {
        match &s.operation {
            Operation::ExtractPhosphorus {
                sample,
                extract,
                mode,
                ..
            } => {
                if let Some(origin) = file.warehouse_origins.get(sample) {
                    extract_origin.insert(
                        extract.clone(),
                        (origin.clone(), extraction_mode_code(*mode)),
                    );
                }
            }
            Operation::PrecipitatePhosphorus {
                extract,
                precipitate,
                ..
            } => {
                if let Some(pair) = extract_origin.get(extract) {
                    precip_origin.insert(precipitate.clone(), pair.clone());
                }
            }
            Operation::IgnitePyrophosphate {
                precipitate,
                ignited,
                ..
            } => {
                if let Some(pair) = precip_origin.get(precipitate) {
                    ignited_origin.insert(ignited.clone(), pair.clone());
                    latest_ignited = Some(pair.clone());
                } else {
                    latest_ignited = None;
                }
            }
            Operation::WeighLot { lot, .. } => {
                if let Some(pair) = ignited_origin.get(lot) {
                    latest_ignited = Some(pair.clone());
                }
            }
            Operation::CalculatePhosphorusFraction {
                pyrophosphate_kg,
                sample_kg,
                ..
            } => {
                if let Some((origin, mode)) = &latest_ignited
                    && let Some(m) = s.result.measurements.first()
                {
                    let frac = analysis::p2o5_fraction_from_readings(
                        *pyrophosphate_kg,
                        *sample_kg,
                        elements(),
                    )
                    .unwrap_or(m.value);
                    let mk = assay_map_key(origin.region, &origin.key);
                    let entry = latest.entry(mk).or_insert(StoredWarehouseAssay {
                        region: origin.region,
                        key: origin.key.clone(),
                        n_percent: None,
                        p2o5_percent: None,
                        p2o5_mode: None,
                        k2o_percent: None,
                    });
                    entry.p2o5_percent = Some((frac * 100.0).max(0.0));
                    entry.p2o5_mode = Some((*mode).to_owned());
                }
            }
            Operation::AssayAmmonia { lot, sample_kg } => {
                if let Some(origin) = file.warehouse_origins.get(lot)
                    && let (Some(sample_m), Some(burette_m)) =
                        (s.result.measurements.first(), s.result.measurements.get(1))
                    && let Ok(trap_h) = analysis::assay_ammonia_trap_equivalents(*sample_kg)
                    && let Ok(titrant) = analysis::standard_naoh_mol_per_l()
                    && let Ok(n_frac) = analysis::nitrogen_fraction_from_readings(
                        sample_m.value,
                        trap_h,
                        burette_m.value,
                        titrant,
                        elements(),
                    )
                {
                    let mk = assay_map_key(origin.region, &origin.key);
                    let entry = latest.entry(mk).or_insert(StoredWarehouseAssay {
                        region: origin.region,
                        key: origin.key.clone(),
                        n_percent: None,
                        p2o5_percent: None,
                        p2o5_mode: None,
                        k2o_percent: None,
                    });
                    entry.n_percent = Some((n_frac * 100.0).max(0.0));
                }
            }
            _ => {}
        }
    }
    for (mk, val) in latest {
        file.warehouse_assays.insert(mk, val);
    }
}

pub(crate) fn warehouse_assay_in_file(
    file: &FertilizerFile,
    region: u32,
    item_key: &str,
) -> Option<WarehouseFertilizerAssay> {
    let mut copy = file.clone();
    sync_warehouse_assays(&mut copy);
    copy.warehouse_assays
        .get(&assay_map_key(region, item_key))
        .map(|a| WarehouseFertilizerAssay {
            n_percent: a.n_percent,
            p2o5_percent: a.p2o5_percent,
            p2o5_mode: a.p2o5_mode.clone(),
            k2o_percent: a.k2o_percent,
        })
}

/// One step in an ACID2c draft (`work_now`, `start_work`, `start_estimate`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    GenerateHcl {
        salt: String,
        salt_grams: f64,
        acid: String,
        acid_grams: f64,
        temperature_c: f64,
    },
    AbsorbHcl {
        absorbent: String,
        water_grams: f64,
        inlet_temperature_c: f64,
        contact_ntu: f64,
    },
    MixSuperphosphate {
        phosphate: String,
        phosphate_grams: f64,
        acid: String,
        acid_grams: f64,
    },
    CureSuperphosphate {
        days: f64,
    },
    CombineAmmonia {
        into: String,
        grams: f64,
    },
    CrystallizeAmmoniumSulfate {
        liquor: String,
        liquor_grams: f64,
        acid: String,
        acid_grams: f64,
        evaporate_percent: f64,
        temperature_c: f64,
    },
    ExtractPhosphorus {
        sample: String,
        sample_grams: f64,
        mode: String,
    },
    PrecipitatePhosphorus,
    IgnitePyrophosphate {
        temperature_c: f64,
    },
    CalculatePhosphorus,
    /// NOTE2d: 「空試験も行う」: the blank of an analysis step.
    Blank {
        of: Box<Step>,
    },
    TitrateAcid {
        lot: String,
        grams: f64,
    },
    AssayAmmonia {
        lot: String,
        grams: f64,
    },
    Observe {
        lot: String,
    },
    Weigh {
        lot: String,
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

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct FertilizerSession {
    file: FertilizerFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    estimates: Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for FertilizerSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: FertilizerFile::default(),
            live_lab: None,
            work: None,
            estimates: Tickets::default(),
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Map a bench `LabError` to a stable refusal code for ACID2c screens
/// (`None`: internal error).
pub(crate) fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&["requested mass exceeds the lot", "container does not exist"]) {
            "short"
        } else if has(&["outside the salt-cake pan/roaster range"]) {
            "generator_temperature"
        } else if has(&["requires a salt lot with NaCl"]) {
            "not_salt"
        } else if has(&[
            "requires a sulfuric acid lot",
            "sulfuric acid lot contains no H2SO4",
            "neutralization requires a sulfuric acid lot",
        ]) {
            "not_sulfuric_acid"
        } else if has(&["absorber inlet temperature outside the liquid water range"]) {
            "absorber_temperature"
        } else if has(&["feed gas contains no HCl(g)"]) {
            "no_hcl_gas"
        } else if has(&[
            "absorbent must be water or dilute hydrochloric acid",
            "absorbent must contain liquid water",
        ]) {
            "not_absorbent"
        } else if has(&["positive NTU", "contact NTU must be positive"]) {
            "invalid_ntu"
        } else if has(&[
            "superphosphate requires bone ash or phosphate rock",
            "phosphate feed contains no calcium phosphate",
        ]) {
            "not_phosphate_feed"
        } else if has(&["only a superphosphate lot can be cured"]) {
            "not_superphosphate"
        } else if has(&["superphosphate curing days must lie in (0, 365]"]) {
            "curing_days"
        } else if has(&[
            "only ammonia liquor and ammonium sulfate mother liquor",
            "feed must be ammonia liquor",
            "liquor contains no ammonia or ammonium",
        ]) {
            "not_ammonia_liquor"
        } else if has(&["water evaporation share outside the allowed range"]) {
            "evaporate_range"
        } else if has(&["crystallization temperature outside the liquid water range"]) {
            "crystallize_temperature"
        } else if has(&[
            "sample mass outside the analytical assay measure",
            "sample mass outside the titration's measure",
            "sample mass outside the ammonia assay's measure",
        ]) {
            "sample_measure"
        } else if has(&[
            "precipitate from a phosphate analytical extract lot",
            "analytical extract contains no dissolved phosphorus",
        ]) {
            "not_phosphate_extract"
        } else if has(&[
            "ignite a magnesium ammonium phosphate precipitate lot",
            "precipitate lot contains no MgNH4PO4",
        ]) {
            "not_precipitate"
        } else if has(&["ignition temperature outside the Mg2P2O7 gravimetric ignition range"]) {
            "ignition_temperature"
        } else if has(&[
            "exceeds 1; check the weighings",
            "exceeds 1; check the readings",
            "back-titration volume exceeds trap acid equivalents",
        ]) {
            "reading_overflow"
        } else if has(&["component outside the acid and fertilizer model"]) {
            "unsupported"
        } else if has(&["is not empty", "choose distinct containers"]) {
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

/// Parse an extraction mode code (`water`, `citrate`, `acid`).
pub(crate) fn extraction_mode(code: &str, acid_h_mol: f64) -> Option<ExtractionMode> {
    match code {
        "water" => Some(ExtractionMode::Water),
        "citrate" => Some(ExtractionMode::Citrate),
        "acid" => Some(ExtractionMode::AcidDigestion { acid_h_mol }),
        _ => None,
    }
}

fn mode_code(mode: &ExtractionMode) -> &'static str {
    match mode {
        ExtractionMode::Water => "water",
        ExtractionMode::Citrate => "citrate",
        ExtractionMode::AcidDigestion { .. } => "acid",
    }
}

fn ensure_lab<'a>(
    file: &mut FertilizerFile,
    live_lab: &'a mut Option<Lab>,
) -> Result<&'a mut Lab, Fail> {
    if live_lab.is_none() {
        let lab = match &file.fertilizer {
            Some(record) => Lab::replay(record).map_err(reason)?,
            None => {
                let lab = fertilizer::fertilizer_lab(1).map_err(reason)?;
                file.fertilizer = Some(lab.record());
                lab
            }
        };
        *live_lab = Some(lab);
    }
    live_lab
        .as_mut()
        .ok_or_else(|| Fail::Other("no fertilizer bench".into()))
}

fn execute_on(
    file: &mut FertilizerFile,
    live_lab: &mut Option<Lab>,
    op: Operation,
) -> Result<(), Fail> {
    let lab = ensure_lab(file, live_lab)?;
    lab.execute(op).map_err(classify)?;
    file.fertilizer = Some(lab.record());
    if matches!(
        file.fertilizer.as_ref().and_then(|r| r.steps.last()),
        Some(s) if matches!(
            s.operation,
            Operation::GenerateHclGas { .. }
                | Operation::AbsorbHclGas { .. }
                | Operation::MixSuperphosphate { .. }
                | Operation::CrystallizeAmmoniumSulfate { .. }
                | Operation::ExtractPhosphorus { .. }
                | Operation::PrecipitatePhosphorus { .. }
                | Operation::IgnitePyrophosphate { .. }
                | Operation::ReceiveLot { .. }
                | Operation::SampleLot { .. }
        )
    ) {
        file.serial += 1;
    }
    Ok(())
}

fn new_id(file: &FertilizerFile, tag: &str) -> String {
    format!("{PREFIX}-{tag}-{}", file.serial + 1)
}

fn steps(file: &FertilizerFile) -> &[RecordedStep] {
    file.fertilizer.as_ref().map_or(&[], |r| &r.steps)
}

fn lot_kg(lab: &Lab, id: &str) -> Option<f64> {
    let lot = lab.state().lots.get(id)?;
    lot.mass_kg(elements()).ok()
}

/// Tag of a bench container ID (`fert-salt` -> `"salt"`,
/// `fert-superphosphate-5` -> `"superphosphate"`).
fn tag_of(id: &str) -> &str {
    match id {
        fertilizer::SALT => "salt",
        fertilizer::CHAMBER_ACID => "chamber_acid",
        fertilizer::STRONG_ACID => "strong_acid",
        fertilizer::WATER => "water",
        fertilizer::BONE_ASH => "bone_ash",
        fertilizer::SC_PHOSPHATE_ROCK => "sc_phosphate_rock",
        fertilizer::FL_PHOSPHATE_ROCK => "fl_phosphate_rock",
        fertilizer::AMMONIA_LIQUOR => "ammonia_liquor",
        fertilizer::SALT_CAKE => "salt_cake",
        fertilizer::HCL_GAS => "hcl_gas",
        fertilizer::HYDROCHLORIC_ACID => "hydrochloric_acid",
        fertilizer::TAIL_GAS => "tail_gas",
        fertilizer::SUPERPHOSPHATE => "superphosphate",
        fertilizer::AMMONIUM_SULFATE => "ammonium_sulfate",
        fertilizer::MOTHER_LIQUOR => "mother_liquor",
        fertilizer::EXTRACT => "extract",
        fertilizer::PRECIPITATE => "precipitate",
        fertilizer::IGNITED => "ignited",
        _ => {
            let mut parts = id.split('-');
            if parts.next() == Some(PREFIX) {
                parts.next().unwrap_or("")
            } else {
                ""
            }
        }
    }
}

fn serial_of(id: &str) -> u64 {
    id.rsplit('-')
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
}

/// Newest non-empty lot on the bench whose tag is in `tags`.
fn newest(lab: &Lab, tags: &[&str]) -> Option<String> {
    lab.state()
        .lots
        .keys()
        .filter(|id| tags.contains(&tag_of(id)) && lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
        .max_by_key(|id| {
            let pos = tags
                .iter()
                .position(|t| *t == tag_of(id))
                .map_or(0, |i| tags.len() - i);
            (serial_of(id), pos)
        })
        .cloned()
}

fn resolve_target(lab: &Lab, lot: &str, for_titration: bool) -> Result<String, Fail> {
    match lot {
        "auto:hcl" => newest(
            lab,
            if for_titration {
                &["hydrochloric_acid"]
            } else {
                &["hydrochloric_acid", "tail_gas", "hcl_gas", "salt_cake"]
            },
        )
        .ok_or(Fail::Code(if for_titration {
            "not_sulfuric_acid"
        } else {
            "short"
        })),
        "auto:superphosphate" => {
            newest(lab, &["superphosphate"]).ok_or(Fail::Code("not_superphosphate"))
        }
        "auto:ammonium_sulfate" => newest(
            lab,
            if for_titration {
                &["mother_liquor"]
            } else {
                &["ammonium_sulfate", "mother_liquor", "ammonia_liquor"]
            },
        )
        .ok_or(Fail::Code(if for_titration {
            "not_ammonia_liquor"
        } else {
            "short"
        })),
        "auto:analysis" => newest(
            lab,
            if for_titration {
                &["superphosphate"]
            } else {
                &["ignited", "precipitate", "extract", "superphosphate"]
            },
        )
        .ok_or(Fail::Code("short")),
        other => {
            if lot_kg(lab, other).is_some_and(|kg| kg > 0.0) {
                Ok(other.to_string())
            } else {
                Err(Fail::Code("short"))
            }
        }
    }
}

fn positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

fn require_lot_grams(lab: &Lab, id: &str, grams: f64) -> Result<f64, Fail> {
    if !positive(grams) {
        return Err(Fail::Code("input"));
    }
    let available = lot_kg(lab, id).ok_or(Fail::Code("short"))?;
    let kg = grams * 1e-3;
    if kg > available * (1.0 + 1e-9) {
        return Err(Fail::Code("short"));
    }
    Ok(kg.min(available))
}

fn latest_phosphorus_readings(file: &FertilizerFile) -> Option<(f64, f64, &'static str)> {
    let all = steps(file);
    let (ext_idx, sample_kg, mode) = all.iter().enumerate().rev().find_map(|(idx, s)| match &s
        .operation
    {
        Operation::ExtractPhosphorus { mode, .. } => {
            let m = s.result.measurements.first()?;
            Some((idx, m.value, mode_code(mode)))
        }
        _ => None,
    })?;
    let pyro_kg = all[ext_idx + 1..]
        .iter()
        .rev()
        .find_map(|s| match &s.operation {
            Operation::IgnitePyrophosphate { .. } => Some(s.result.measurements.first()?.value),
            _ => None,
        })?;
    Some((pyro_kg, sample_kg, mode))
}

fn run_step(
    file: &mut FertilizerFile,
    live_lab: &mut Option<Lab>,
    step: &Step,
) -> Result<(), Fail> {
    ensure_lab(file, live_lab)?;
    match step {
        Step::GenerateHcl {
            salt,
            salt_grams,
            acid,
            acid_grams,
            temperature_c,
        } => {
            if !temperature_c.is_finite() {
                return Err(Fail::Code("input"));
            }
            let lab = ensure_lab(file, live_lab)?;
            let salt_kg = require_lot_grams(lab, salt, *salt_grams)?;
            let acid_kg = require_lot_grams(lab, acid, *acid_grams)?;
            let base_serial = file.serial + 1;
            let residue = format!("{PREFIX}-salt_cake-{base_serial}");
            let off_gas = format!("{PREFIX}-hcl_gas-{base_serial}");
            execute_on(
                file,
                live_lab,
                Operation::GenerateHclGas {
                    salt: salt.clone(),
                    salt_kg,
                    acid: acid.clone(),
                    acid_kg,
                    residue,
                    off_gas,
                    settings: HclGeneratorSettings {
                        temperature_k: temperature_c + CELSIUS_ZERO_K,
                        hold_s: DEFAULT_GENERATOR_HOLD_S,
                    },
                },
            )?;
        }
        Step::AbsorbHcl {
            absorbent,
            water_grams,
            inlet_temperature_c,
            contact_ntu,
        } => {
            if !inlet_temperature_c.is_finite() || !contact_ntu.is_finite() {
                return Err(Fail::Code("input"));
            }
            if *contact_ntu <= 0.0 {
                return Err(Fail::Code("invalid_ntu"));
            }
            let lab = ensure_lab(file, live_lab)?;
            let gas = newest(lab, &["hcl_gas"]).ok_or(Fail::Code("no_hcl_gas"))?;
            let absorbent_kg = require_lot_grams(lab, absorbent, *water_grams)?;
            let base_serial = file.serial + 1;
            let recovered_acid = format!("{PREFIX}-hydrochloric_acid-{base_serial}");
            let residual_gas = format!("{PREFIX}-tail_gas-{base_serial}");
            execute_on(
                file,
                live_lab,
                Operation::AbsorbHclGas {
                    gas,
                    absorbent: absorbent.clone(),
                    absorbent_kg,
                    recovered_acid,
                    residual_gas,
                    settings: HclAbsorptionSettings {
                        inlet_temperature_k: inlet_temperature_c + CELSIUS_ZERO_K,
                        cooling_conductance_w_per_k: DEFAULT_COOLING_W_PER_K,
                        contact_ntu: *contact_ntu,
                    },
                },
            )?;
        }
        Step::MixSuperphosphate {
            phosphate,
            phosphate_grams,
            acid,
            acid_grams,
        } => {
            let lab = ensure_lab(file, live_lab)?;
            let phosphate_kg = require_lot_grams(lab, phosphate, *phosphate_grams)?;
            let acid_kg = require_lot_grams(lab, acid, *acid_grams)?;
            let product = new_id(file, "superphosphate");
            execute_on(
                file,
                live_lab,
                Operation::MixSuperphosphate {
                    phosphate: phosphate.clone(),
                    phosphate_kg,
                    acid: acid.clone(),
                    acid_kg,
                    product,
                },
            )?;
        }
        Step::CureSuperphosphate { days } => {
            if !days.is_finite() {
                return Err(Fail::Code("input"));
            }
            let lab = ensure_lab(file, live_lab)?;
            let lot = newest(lab, &["superphosphate"]).ok_or(Fail::Code("not_superphosphate"))?;
            execute_on(
                file,
                live_lab,
                Operation::CureSuperphosphate { lot, days: *days },
            )?;
        }
        Step::CombineAmmonia { into, grams } => {
            let lab = ensure_lab(file, live_lab)?;
            let from = newest(lab, &["mother_liquor"]).ok_or(Fail::Code("not_ammonia_liquor"))?;
            let mass_kg = require_lot_grams(lab, &from, *grams)?;
            execute_on(
                file,
                live_lab,
                Operation::CombineAmmoniaFeeds {
                    from,
                    into: into.clone(),
                    mass_kg,
                },
            )?;
        }
        Step::CrystallizeAmmoniumSulfate {
            liquor,
            liquor_grams,
            acid,
            acid_grams,
            evaporate_percent,
            temperature_c,
        } => {
            if !evaporate_percent.is_finite() || !temperature_c.is_finite() {
                return Err(Fail::Code("input"));
            }
            let lab = ensure_lab(file, live_lab)?;
            let liquor_kg = require_lot_grams(lab, liquor, *liquor_grams)?;
            let acid_kg = require_lot_grams(lab, acid, *acid_grams)?;
            let base_serial = file.serial + 1;
            let crystals = format!("{PREFIX}-ammonium_sulfate-{base_serial}");
            let mother_liquor = format!("{PREFIX}-mother_liquor-{base_serial}");
            execute_on(
                file,
                live_lab,
                Operation::CrystallizeAmmoniumSulfate {
                    liquor: liquor.clone(),
                    liquor_kg,
                    acid: acid.clone(),
                    acid_kg,
                    crystals,
                    mother_liquor,
                    settings: AmmoniumSulfateSettings {
                        evaporate_water_share: evaporate_percent / 100.0,
                        crystallization_temperature_k: temperature_c + CELSIUS_ZERO_K,
                        contact_ntu: DEFAULT_AMMONIUM_SULFATE_NTU,
                    },
                },
            )?;
        }
        Step::ExtractPhosphorus {
            sample,
            sample_grams,
            mode,
        } => {
            let mode =
                extraction_mode(mode, DEFAULT_ACID_DIGESTION_H_MOL).ok_or(Fail::Code("input"))?;
            if !(0.1..=50.0).contains(sample_grams) {
                return Err(Fail::Code("sample_measure"));
            }
            let lab = ensure_lab(file, live_lab)?;
            let target = resolve_target(lab, sample, false)?;
            let sample_kg = require_lot_grams(lab, &target, *sample_grams)?;
            let extract = new_id(file, "extract");
            execute_on(
                file,
                live_lab,
                Operation::ExtractPhosphorus {
                    sample: target,
                    sample_kg,
                    extract,
                    mode,
                },
            )?;
        }
        Step::PrecipitatePhosphorus => {
            let lab = ensure_lab(file, live_lab)?;
            let extract = newest(lab, &["extract"]).ok_or(Fail::Code("not_phosphate_extract"))?;
            let precipitate = new_id(file, "precipitate");
            execute_on(
                file,
                live_lab,
                Operation::PrecipitatePhosphorus {
                    extract,
                    precipitate,
                    magnesia_mg_mol: DEFAULT_MAGNESIA_MG_MOL,
                    ammonia_nh3_mol: DEFAULT_AMMONIA_NH3_MOL,
                },
            )?;
        }
        Step::IgnitePyrophosphate { temperature_c } => {
            if !temperature_c.is_finite() {
                return Err(Fail::Code("input"));
            }
            let lab = ensure_lab(file, live_lab)?;
            let precipitate = newest(lab, &["precipitate"]).ok_or(Fail::Code("not_precipitate"))?;
            let ignited = new_id(file, "ignited");
            execute_on(
                file,
                live_lab,
                Operation::IgnitePyrophosphate {
                    precipitate,
                    ignited,
                    temperature_k: temperature_c + CELSIUS_ZERO_K,
                },
            )?;
        }
        Step::CalculatePhosphorus => {
            let (pyrophosphate_kg, sample_kg, _) =
                latest_phosphorus_readings(file).ok_or(Fail::Code("not_precipitate"))?;
            execute_on(
                file,
                live_lab,
                Operation::CalculatePhosphorusFraction {
                    pyrophosphate_kg,
                    sample_kg,
                    as_p2o5: true,
                },
            )?;
        }
        Step::Blank { of } => {
            let of = match of.as_ref() {
                Step::CalculatePhosphorus => {
                    let (pyrophosphate_kg, sample_kg, _) =
                        latest_phosphorus_readings(file).ok_or(Fail::Code("not_precipitate"))?;
                    Operation::CalculatePhosphorusFraction {
                        pyrophosphate_kg,
                        sample_kg,
                        as_p2o5: true,
                    }
                }
                Step::TitrateAcid { lot, grams } => {
                    if !(0.1..=50.0).contains(grams) {
                        return Err(Fail::Code("sample_measure"));
                    }
                    Operation::TitrateFertilizerAcid {
                        lot: lot.clone(),
                        sample_kg: grams * 1e-3,
                    }
                }
                _ => return Err(Fail::Code("input")),
            };
            execute_on(file, live_lab, Operation::Blank { of: Box::new(of) })?;
        }
        Step::TitrateAcid { lot, grams } => {
            if !(0.1..=50.0).contains(grams) {
                return Err(Fail::Code("sample_measure"));
            }
            let lab = ensure_lab(file, live_lab)?;
            let target = resolve_target(lab, lot, true)?;
            let sample_kg = require_lot_grams(lab, &target, *grams)?;
            execute_on(
                file,
                live_lab,
                Operation::TitrateFertilizerAcid {
                    lot: target,
                    sample_kg,
                },
            )?;
        }
        Step::AssayAmmonia { lot, grams } => {
            if !(0.5..=250.0).contains(grams) {
                return Err(Fail::Code("sample_measure"));
            }
            let lab = ensure_lab(file, live_lab)?;
            let target = resolve_target(lab, lot, false)?;
            let sample_kg = require_lot_grams(lab, &target, *grams)?;
            execute_on(
                file,
                live_lab,
                Operation::AssayAmmonia {
                    lot: target,
                    sample_kg,
                },
            )?;
        }
        Step::Observe { lot } => {
            let lab = ensure_lab(file, live_lab)?;
            let target = resolve_target(lab, lot, false)?;
            execute_on(file, live_lab, Operation::ObserveFertilizer { lot: target })?;
        }
        Step::Weigh { lot } => {
            let lab = ensure_lab(file, live_lab)?;
            let target = resolve_target(lab, lot, false)?;
            execute_on(
                file,
                live_lab,
                Operation::WeighLot {
                    lot: target,
                    instrument: fertilizer::BALANCE.into(),
                },
            )?;
        }
    }
    Ok(())
}

fn reading_json(m: &Measurement) -> Value {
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
            let tag = tag_of(id);
            json!({
                "id": id,
                "tag": tag,
                "kg": lot_kg(lab, id),
                "material": if tag == "field" { Value::Null } else { json!(lot.material) },
            })
        })
        .collect()
}

fn seen_view(file: &FertilizerFile) -> Vec<Value> {
    let mut out = Vec::new();
    for s in steps(file).iter().rev() {
        if let Operation::ObserveFertilizer { lot } = &s.operation
            && let Some(o) = s.result.observations.first()
            && let ObservationKind::Fertilizer(FertilizerObservation::Lot(view)) = &o.kind
        {
            let tag = tag_of(lot);
            if !out.iter().any(|v: &Value| v["tag"] == tag) {
                out.push(json!({"id": lot, "tag": tag, "view": view}));
            }
        }
    }
    out
}

fn weighed_view(file: &FertilizerFile) -> Vec<Value> {
    let mut out = Vec::new();
    for s in steps(file).iter().rev() {
        match &s.operation {
            Operation::WeighLot { lot, .. } => {
                if let Some(m) = s.result.measurements.first() {
                    let tag = tag_of(lot);
                    if !out.iter().any(|v: &Value| v["tag"] == tag) {
                        out.push(json!({"id": lot, "tag": tag, "reading": reading_json(m)}));
                    }
                }
            }
            Operation::GenerateHclGas { residue, .. } => {
                if let Some(m) = s.result.measurements.get(2)
                    && !out.iter().any(|v: &Value| v["tag"] == "salt_cake")
                {
                    out.push(
                        json!({"id": residue, "tag": "salt_cake", "reading": reading_json(m)}),
                    );
                }
            }
            Operation::AbsorbHclGas { recovered_acid, .. } => {
                if let Some(m) = s.result.measurements.get(1)
                    && !out.iter().any(|v: &Value| v["tag"] == "hydrochloric_acid")
                {
                    out.push(json!({"id": recovered_acid, "tag": "hydrochloric_acid", "reading": reading_json(m)}));
                }
            }
            Operation::MixSuperphosphate { product, .. } => {
                if let Some(m) = s.result.measurements.get(2)
                    && !out.iter().any(|v: &Value| v["tag"] == "superphosphate")
                {
                    out.push(
                        json!({"id": product, "tag": "superphosphate", "reading": reading_json(m)}),
                    );
                }
            }
            Operation::CrystallizeAmmoniumSulfate { crystals, .. } => {
                if let Some(m) = s.result.measurements.get(2)
                    && !out.iter().any(|v: &Value| v["tag"] == "ammonium_sulfate")
                {
                    out.push(json!({"id": crystals, "tag": "ammonium_sulfate", "reading": reading_json(m)}));
                }
            }
            Operation::IgnitePyrophosphate { ignited, .. } => {
                if let Some(m) = s.result.measurements.first()
                    && !out.iter().any(|v: &Value| v["tag"] == "ignited")
                {
                    out.push(json!({"id": ignited, "tag": "ignited", "reading": reading_json(m)}));
                }
            }
            _ => {}
        }
    }
    out
}

fn titration_view(file: &FertilizerFile) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::TitrateFertilizerAcid { lot, .. } = &s.operation
            && let (Some(sample_m), Some(burette_m)) =
                (s.result.measurements.first(), s.result.measurements.get(1))
        {
            let tag = tag_of(lot);
            let at_once = s.result.observations.iter().any(|o| {
                matches!(
                    o.kind,
                    ObservationKind::Fertilizer(FertilizerObservation::TitratedAtOnce)
                )
            });
            let hcl_percent = if tag == "hydrochloric_acid" && sample_m.value > 0.0 {
                analysis::hcl_mass_fraction_from_readings(
                    sample_m.value,
                    burette_m.value,
                    1.0,
                    elements(),
                )
                .map_or(Value::Null, |f| Value::from(f * 100.0))
            } else {
                Value::Null
            };
            return json!({
                "lot": lot,
                "tag": tag,
                "sample": reading_json(sample_m),
                "burette": reading_json(burette_m),
                "at_once": at_once,
                "hcl_percent": hcl_percent,
            });
        }
    }
    Value::Null
}

fn phosphorus_view(file: &FertilizerFile) -> Value {
    let mut latest_calc = None;
    for s in steps(file).iter().rev() {
        if let Operation::CalculatePhosphorusFraction {
            pyrophosphate_kg,
            sample_kg,
            ..
        } = &s.operation
            && let Some(m) = s.result.measurements.first()
        {
            let p2o5 =
                analysis::p2o5_fraction_from_readings(*pyrophosphate_kg, *sample_kg, elements())
                    .unwrap_or(m.value);
            let p = analysis::phosphorus_fraction_from_readings(
                *pyrophosphate_kg,
                *sample_kg,
                elements(),
            )
            .unwrap_or(0.0);
            latest_calc = Some((reading_json(m), p2o5 * 100.0, p * 100.0));
            break;
        }
    }
    let mode = steps(file)
        .iter()
        .rev()
        .find_map(|s| match &s.operation {
            Operation::ExtractPhosphorus { mode, .. } => Some(mode_code(mode)),
            _ => None,
        })
        .unwrap_or("citrate");
    let sample_reading = steps(file).iter().rev().find_map(|s| match &s.operation {
        Operation::ExtractPhosphorus { .. } => s.result.measurements.first().map(reading_json),
        _ => None,
    });
    let ignited_reading = steps(file).iter().rev().find_map(|s| match &s.operation {
        Operation::IgnitePyrophosphate { .. } => s.result.measurements.first().map(reading_json),
        _ => None,
    });
    let precipitated = steps(file)
        .iter()
        .rev()
        .any(|s| matches!(s.operation, Operation::PrecipitatePhosphorus { .. }));
    match latest_calc {
        Some((reading, p2o5_percent, p_percent)) => json!({
            "mode": mode,
            "reading": reading,
            "p2o5_percent": p2o5_percent,
            "p_percent": p_percent,
            "sample": sample_reading,
            "ignited": ignited_reading,
            "precipitated": precipitated,
        }),
        None => json!({
            "mode": mode,
            "reading": Value::Null,
            "p2o5_percent": Value::Null,
            "p_percent": Value::Null,
            "sample": sample_reading,
            "ignited": ignited_reading,
            "precipitated": precipitated,
        }),
    }
}

fn ammonium_sulfate_view(file: &FertilizerFile) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::CrystallizeAmmoniumSulfate {
            crystals,
            mother_liquor,
            ..
        } = &s.operation
        {
            let undersaturated = s.result.observations.iter().any(|o| {
                matches!(
                    o.kind,
                    ObservationKind::Fertilizer(FertilizerObservation::UndersaturatedMotherLiquor)
                )
            });
            let crystal_reading = s.result.measurements.get(2).map(reading_json);
            return json!({
                "crystals": crystals,
                "mother_liquor": mother_liquor,
                "undersaturated": undersaturated,
                "crystal_reading": crystal_reading,
            });
        }
    }
    Value::Null
}

fn ammonia_assay_view(file: &FertilizerFile) -> Value {
    for s in steps(file).iter().rev() {
        if let Operation::AssayAmmonia { lot, sample_kg } = &s.operation
            && let (Some(sample_m), Some(burette_m)) =
                (s.result.measurements.first(), s.result.measurements.get(1))
        {
            let trap_h = analysis::assay_ammonia_trap_equivalents(*sample_kg).ok();
            let titrant = analysis::standard_naoh_mol_per_l().ok();
            let nh3_percent = trap_h
                .zip(titrant)
                .and_then(|(trap, t)| {
                    analysis::nh3_fraction_from_readings(
                        sample_m.value,
                        trap,
                        burette_m.value,
                        t,
                        elements(),
                    )
                    .ok()
                })
                .map_or(Value::Null, |f| Value::from(f * 100.0));
            let n_percent = trap_h
                .zip(titrant)
                .and_then(|(trap, t)| {
                    analysis::nitrogen_fraction_from_readings(
                        sample_m.value,
                        trap,
                        burette_m.value,
                        t,
                        elements(),
                    )
                    .ok()
                })
                .map_or(Value::Null, |f| Value::from(f * 100.0));
            return json!({
                "lot": lot,
                "tag": tag_of(lot),
                "sample": reading_json(sample_m),
                "burette": reading_json(burette_m),
                "nh3_percent": nh3_percent,
                "n_percent": n_percent,
            });
        }
    }
    Value::Null
}

/// Containers on the bench: IDs and material records only (never amounts or
/// compositions), plus the latest readings and observations.
fn public_state(file: &FertilizerFile, lab: Option<&Lab>) -> Value {
    let Some(lab) = lab else {
        return json!({"ok": true, "bench": null, "claim": file.claim});
    };
    let state = lab.state();
    let lots = lots_view(lab);
    json!({
        "ok": true,
        "claim": file.claim,
        "bench": {
            "elapsed_s": state.elapsed_s,
            "lots": lots,
            "seen": seen_view(file),
            "weighed": weighed_view(file),
            "titration": titration_view(file),
            "titration_blank": crate::blank_view::blank_after(
                steps(file),
                |o| matches!(o, Operation::TitrateFertilizerAcid { .. }),
                reading_json,
            ),
            "phosphorus": phosphorus_view(file),
            "phosphorus_blank": crate::blank_view::blank_after(
                steps(file),
                |o| matches!(o, Operation::CalculatePhosphorusFraction { .. }),
                reading_json,
            ),
            "ammonium_sulfate": ammonium_sulfate_view(file),
            "ammonia_assay": ammonia_assay_view(file),
        }
    })
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    if input.len() > 64 * 1024 {
        return Err(Fail::Code("input"));
    }
    let parsed: Vec<Step> = serde_json::from_str(input).map_err(|_| Fail::Code("input"))?;
    if parsed.is_empty() || parsed.len() > 32 {
        return Err(Fail::Code("input"));
    }
    Ok(parsed)
}

fn work_on(mut file: FertilizerFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live_lab = None;
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live_lab, step)?;
        sync_warehouse_assays(&mut file);
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

impl FertilizerSession {
    fn ensure(&mut self) -> Result<(), Fail> {
        ensure_lab(&mut self.file, &mut self.live_lab)?;
        Ok(())
    }

    fn fresh_bench(&mut self) -> Result<(), Fail> {
        let serial = self
            .file
            .serial
            .checked_add(1)
            .ok_or_else(|| "experiment ID overflow".to_string())?;
        let lab = fertilizer::fertilizer_lab(serial).map_err(reason)?;
        self.file.serial = serial;
        self.file.fertilizer = Some(lab.record());
        self.file.warehouse_origins.clear();
        self.live_lab = Some(lab);
        Ok(())
    }

    fn step(&mut self, op: Operation) -> Result<Value, Fail> {
        if self.live_lab.is_none() {
            self.fresh_bench()?;
        }
        let lab = self
            .live_lab
            .as_mut()
            .ok_or_else(|| "no active laboratory".to_string())?;
        let out = step(&self.file, lab, op)?;
        self.file.fertilizer = Some(lab.record());
        sync_warehouse_assays(&mut self.file);
        Ok(out)
    }

    fn receive(
        &mut self,
        tag: &str,
        lot: chemifacta_core::metallurgy::lot::Lot,
    ) -> Result<String, Fail> {
        let to = new_id(&self.file, tag);
        execute_on(
            &mut self.file,
            &mut self.live_lab,
            Operation::ReceiveLot {
                to: to.clone(),
                lot,
            },
        )?;
        Ok(to)
    }

    pub(crate) fn warehouse_assay_for(
        &self,
        region: u32,
        item_key: &str,
    ) -> Option<WarehouseFertilizerAssay> {
        warehouse_assay_in_file(&self.file, region, item_key)
    }

    pub(crate) fn analyzed_feedstock_keys(&self) -> std::collections::BTreeSet<String> {
        let mut out = std::collections::BTreeSet::new();
        for assay in self.file.warehouse_assays.values() {
            if assay.p2o5_percent.is_some() {
                if assay.key.contains("phosphate_rock") {
                    out.insert("phosphate_rock".into());
                } else if assay.key.contains("bone_ash") {
                    out.insert("bone_ash".into());
                }
            }
            if assay.n_percent.is_some() && assay.key.contains("ammonia_liquor") {
                out.insert("ammonia_liquor".into());
            }
        }
        let mut last_extract: Option<String> = None;
        for s in steps(&self.file) {
            match &s.operation {
                Operation::ExtractPhosphorus { sample, .. } => {
                    last_extract = Some(sample.clone());
                }
                Operation::CalculatePhosphorusFraction { .. } => {
                    if let Some(lot) = last_extract.take() {
                        if lot.contains("bone_ash") {
                            out.insert("bone_ash".into());
                        } else if lot.contains("phosphate_rock")
                            || lot.contains("phosphate-rock")
                            || lot.contains("rock")
                        {
                            out.insert("phosphate_rock".into());
                        }
                    }
                }
                Operation::AssayAmmonia { lot, .. } => {
                    let is_liquor = lot.contains("ammonia_liquor")
                        || lot.contains("ammonia-liquor")
                        || self
                            .file
                            .warehouse_origins
                            .get(lot)
                            .is_some_and(|o| o.key.contains("ammonia_liquor"));
                    if is_liquor {
                        out.insert("ammonia_liquor".into());
                    }
                }
                _ => {}
            }
        }
        out
    }
}

fn step(file: &FertilizerFile, lab: &mut Lab, op: Operation) -> Result<Value, Fail> {
    let seconds = operation_seconds(&op);
    let result = lab.execute(op).map_err(classify)?;
    let view = result.player_view();
    let measurements: Vec<Value> = view
        .measurements
        .iter()
        .map(|m| {
            json!({"container": m.vessel, "instrument": m.instrument, "value": m.value,
                "unit": m.unit, "standard_uncertainty": m.standard_uncertainty,
                "maximum_error": m.maximum_error, "resolution": m.resolution})
        })
        .collect();
    let mut updated = file.clone();
    updated.fertilizer = Some(lab.record());
    let mut out = public_state(&updated, Some(lab));
    out["seconds"] = json!(seconds);
    out["measurements"] = json!(measurements);
    out["notices"] = json!(view.notices);
    out["observations"] = json!(view.observations);
    Ok(out)
}

#[godot_api]
impl FertilizerSession {
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(public_state(&self.file, self.live_lab.as_ref()))
    }

    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(
            self.ensure()
                .map(|()| public_state(&self.file, self.live_lab.as_ref())),
        )
    }

    #[func]
    fn new_bench(&mut self) -> VarDictionary {
        respond(
            self.fresh_bench()
                .map(|()| public_state(&self.file, self.live_lab.as_ref())),
        )
    }

    /// RT1: carry out `steps_json` on a copy of the bench: `{"before", "stages"}`
    /// for the research queue, or the first refusal. The bench itself is unchanged.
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

    /// 「調査の試料を受け取る」: survey `survey_id` of `world` onto the bench.
    #[func]
    fn receive_survey_sample(
        &mut self,
        mut world: Gd<crate::world_session::WorldSession>,
        survey_id: i64,
    ) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(survey_id).map_err(|_| Fail::Code("not_reported"))?;
            let lot = world.bind().bench_sample_lot(id).map_err(Fail::Code)?;
            self.ensure()?;
            let to = self.receive("field", lot)?;
            world.bind_mut().mark_sample_transferred(id)?;
            let mut out = public_state(&self.file, self.live_lab.as_ref());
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
            let lot = economy
                .bind()
                .remote_sample_lot(region, survey_id)
                .map_err(Fail::Code)?;
            self.ensure()?;
            let to = self.receive("field", lot)?;
            economy
                .bind_mut()
                .mark_remote_sample_transferred(region, survey_id)?;
            let mut out = public_state(&self.file, self.live_lab.as_ref());
            out["lot"] = json!(to);
            Ok(out)
        })())
    }

    /// `grams` of the warehouse lot `key` of region `region` onto the bench.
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
            let (file, live_lab) = (&mut self.file, &mut self.live_lab);
            let mut refused = None;
            let issued = economy.bind_mut().issue_warehouse_lot(
                world,
                region,
                &key.to_string(),
                micrograms,
                |lot| match execute_on(
                    file,
                    live_lab,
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
            if let Ok(r) = u32::try_from(region) {
                self.file.warehouse_origins.insert(
                    to.clone(),
                    WarehouseOrigin {
                        region: r,
                        key: key.to_string(),
                    },
                );
            }
            let mut out = public_state(&self.file, self.live_lab.as_ref());
            out["lot"] = json!(to);
            Ok(out)
        })())
    }

    #[func]
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| Fail::Code("input"))?;
            self.file.claim = (id > 0).then_some(id);
            Ok(public_state(&self.file, self.live_lab.as_ref()))
        })())
    }

    #[func]
    fn operation_seconds(&self, operation: GString) -> VarDictionary {
        respond((|| {
            let op: Operation = serde_json::from_str(&operation.to_string()).map_err(reason)?;
            Ok(json!({"ok": true, "seconds": operation_seconds(&op)}))
        })())
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn generate_hcl_gas(
        &mut self,
        salt: GString,
        salt_grams: f64,
        acid: GString,
        acid_grams: f64,
        residue: GString,
        off_gas: GString,
        temperature_c: f64,
        hold_minutes: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::GenerateHclGas {
            salt: salt.to_string(),
            salt_kg: salt_grams * 1e-3,
            acid: acid.to_string(),
            acid_kg: acid_grams * 1e-3,
            residue: residue.to_string(),
            off_gas: off_gas.to_string(),
            settings: HclGeneratorSettings {
                temperature_k: temperature_c + CELSIUS_ZERO_K,
                hold_s: hold_minutes * 60.0,
            },
        }))
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn absorb_hcl_gas(
        &mut self,
        gas: GString,
        absorbent: GString,
        absorbent_grams: f64,
        recovered_acid: GString,
        residual_gas: GString,
        inlet_temperature_c: f64,
        cooling_conductance_w_per_k: f64,
        contact_ntu: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::AbsorbHclGas {
            gas: gas.to_string(),
            absorbent: absorbent.to_string(),
            absorbent_kg: absorbent_grams * 1e-3,
            recovered_acid: recovered_acid.to_string(),
            residual_gas: residual_gas.to_string(),
            settings: HclAbsorptionSettings {
                inlet_temperature_k: inlet_temperature_c + CELSIUS_ZERO_K,
                cooling_conductance_w_per_k,
                contact_ntu,
            },
        }))
    }

    #[func]
    fn mix_superphosphate(
        &mut self,
        phosphate: GString,
        phosphate_grams: f64,
        acid: GString,
        acid_grams: f64,
        product: GString,
    ) -> VarDictionary {
        respond(self.step(Operation::MixSuperphosphate {
            phosphate: phosphate.to_string(),
            phosphate_kg: phosphate_grams * 1e-3,
            acid: acid.to_string(),
            acid_kg: acid_grams * 1e-3,
            product: product.to_string(),
        }))
    }

    #[func]
    fn cure_superphosphate(&mut self, lot: GString, days: f64) -> VarDictionary {
        respond(self.step(Operation::CureSuperphosphate {
            lot: lot.to_string(),
            days,
        }))
    }

    #[func]
    fn combine_ammonia_feeds(&mut self, from: GString, into: GString, grams: f64) -> VarDictionary {
        respond(self.step(Operation::CombineAmmoniaFeeds {
            from: from.to_string(),
            into: into.to_string(),
            mass_kg: grams * 1e-3,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn crystallize_ammonium_sulfate(
        &mut self,
        liquor: GString,
        liquor_grams: f64,
        acid: GString,
        acid_grams: f64,
        crystals: GString,
        mother_liquor: GString,
        evaporate_water_share: f64,
        crystallization_temperature_c: f64,
        contact_ntu: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::CrystallizeAmmoniumSulfate {
            liquor: liquor.to_string(),
            liquor_kg: liquor_grams * 1e-3,
            acid: acid.to_string(),
            acid_kg: acid_grams * 1e-3,
            crystals: crystals.to_string(),
            mother_liquor: mother_liquor.to_string(),
            settings: AmmoniumSulfateSettings {
                evaporate_water_share,
                crystallization_temperature_k: crystallization_temperature_c + CELSIUS_ZERO_K,
                contact_ntu,
            },
        }))
    }

    #[func]
    fn extract_phosphorus(
        &mut self,
        sample: GString,
        sample_grams: f64,
        extract: GString,
        mode_code: GString,
        acid_h_mol: f64,
    ) -> VarDictionary {
        respond((|| {
            let mode =
                extraction_mode(&mode_code.to_string(), acid_h_mol).ok_or(Fail::Code("input"))?;
            self.step(Operation::ExtractPhosphorus {
                sample: sample.to_string(),
                sample_kg: sample_grams * 1e-3,
                extract: extract.to_string(),
                mode,
            })
        })())
    }

    #[func]
    fn precipitate_phosphorus(
        &mut self,
        extract: GString,
        precipitate: GString,
        magnesia_mg_mol: f64,
        ammonia_nh3_mol: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::PrecipitatePhosphorus {
            extract: extract.to_string(),
            precipitate: precipitate.to_string(),
            magnesia_mg_mol,
            ammonia_nh3_mol,
        }))
    }

    #[func]
    fn ignite_pyrophosphate(
        &mut self,
        precipitate: GString,
        ignited: GString,
        temperature_c: f64,
    ) -> VarDictionary {
        respond(self.step(Operation::IgnitePyrophosphate {
            precipitate: precipitate.to_string(),
            ignited: ignited.to_string(),
            temperature_k: temperature_c + CELSIUS_ZERO_K,
        }))
    }

    #[func]
    fn calculate_phosphorus_fraction(
        &mut self,
        pyrophosphate_grams: f64,
        sample_grams: f64,
        as_p2o5: bool,
    ) -> VarDictionary {
        respond(self.step(Operation::CalculatePhosphorusFraction {
            pyrophosphate_kg: pyrophosphate_grams * 1e-3,
            sample_kg: sample_grams * 1e-3,
            as_p2o5,
        }))
    }

    #[func]
    fn titrate_acid(&mut self, lot: GString, sample_grams: f64) -> VarDictionary {
        respond(self.step(Operation::TitrateFertilizerAcid {
            lot: lot.to_string(),
            sample_kg: sample_grams * 1e-3,
        }))
    }

    #[func]
    fn assay_ammonia(&mut self, lot: GString, sample_grams: f64) -> VarDictionary {
        respond(self.step(Operation::AssayAmmonia {
            lot: lot.to_string(),
            sample_kg: sample_grams * 1e-3,
        }))
    }

    #[func]
    fn observe(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::ObserveFertilizer {
            lot: lot.to_string(),
        }))
    }

    #[func]
    fn weigh(&mut self, lot: GString) -> VarDictionary {
        respond(self.step(Operation::WeighLot {
            lot: lot.to_string(),
            instrument: fertilizer::BALANCE.into(),
        }))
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

impl FertilizerSession {
    fn restore(&mut self, input: &str) -> Result<Value, Fail> {
        let (file, lab) = restore(input)?;
        self.work = None;
        self.estimates = Tickets::default();
        self.live_lab = lab;
        self.file = file;
        Ok(public_state(&self.file, self.live_lab.as_ref()))
    }
}

fn restore(input: &str) -> Result<(FertilizerFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("fertilizer archive too large".to_string().into());
    }
    let mut file: FertilizerFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid fertilizer archive".to_string().into());
    }
    sync_warehouse_assays(&mut file);
    let lab = file
        .fertilizer
        .as_ref()
        .map(Lab::replay)
        .transpose()
        .map_err(reason)?;
    Ok((file, lab))
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(code)) => dictionary(json!({"ok": false, "error": {"kind": "fertilizer",
            "code": code,
            "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}})),
        Err(Fail::Other(error)) => {
            godot_warn!("ACID2c diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Fertilizer",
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

    fn run(file: &FertilizerFile, lab: &mut Lab, op: Operation) -> Value {
        step(file, lab, op).unwrap()
    }

    fn code(file: &FertilizerFile, lab: &mut Lab, op: Operation) -> &'static str {
        let before = lab.state().clone();
        match step(file, lab, op) {
            Err(Fail::Code(c)) => {
                assert_eq!(lab.state(), &before, "a refusal leaves the bench unchanged");
                c
            }
            Err(Fail::Other(m)) => panic!("internal: {m}"),
            Ok(v) => panic!("unexpectedly succeeded: {v}"),
        }
    }

    #[test]
    fn public_state_holds_no_composition_codes_refusals_and_restores() {
        let mut lab = fertilizer::fertilizer_lab(11).unwrap();
        let file = FertilizerFile::default();

        // Out-of-range generator temperature -> refusal code, bench unchanged.
        assert_eq!(
            code(
                &file,
                &mut lab,
                Operation::GenerateHclGas {
                    salt: fertilizer::SALT.into(),
                    salt_kg: 0.10,
                    acid: fertilizer::CHAMBER_ACID.into(),
                    acid_kg: 0.14,
                    residue: fertilizer::SALT_CAKE.into(),
                    off_gas: fertilizer::HCL_GAS.into(),
                    settings: HclGeneratorSettings {
                        temperature_k: 25.0 + CELSIUS_ZERO_K,
                        hold_s: 1800.0,
                    },
                },
            ),
            "generator_temperature"
        );

        // Run valid HCl generation and absorption.
        run(
            &file,
            &mut lab,
            Operation::GenerateHclGas {
                salt: fertilizer::SALT.into(),
                salt_kg: 0.10,
                acid: fertilizer::CHAMBER_ACID.into(),
                acid_kg: 0.14,
                residue: fertilizer::SALT_CAKE.into(),
                off_gas: fertilizer::HCL_GAS.into(),
                settings: HclGeneratorSettings {
                    temperature_k: 550.0 + CELSIUS_ZERO_K,
                    hold_s: 3600.0,
                },
            },
        );
        let abs_out = run(
            &file,
            &mut lab,
            Operation::AbsorbHclGas {
                gas: fertilizer::HCL_GAS.into(),
                absorbent: fertilizer::WATER.into(),
                absorbent_kg: 0.15,
                recovered_acid: fertilizer::HYDROCHLORIC_ACID.into(),
                residual_gas: fertilizer::TAIL_GAS.into(),
                settings: HclAbsorptionSettings {
                    inlet_temperature_k: 20.0 + CELSIUS_ZERO_K,
                    cooling_conductance_w_per_k: 50.0,
                    contact_ntu: 4.0,
                },
            },
        );
        let state_text = serde_json::to_string(&abs_out).unwrap();
        // Public output never discloses chemical formulas or true compositions.
        for forbidden in ["Ca5(PO4)3F", "H2SO4", "Na2SO4", "(NH4)2SO4", "Mg2P2O7"] {
            assert!(
                !state_text.contains(forbidden),
                "leaked {forbidden}: {state_text}"
            );
        }

        // Superphosphate mixing and curing refusal vs success.
        assert_eq!(
            code(
                &file,
                &mut lab,
                Operation::MixSuperphosphate {
                    phosphate: fertilizer::SALT.into(),
                    phosphate_kg: 0.10,
                    acid: fertilizer::CHAMBER_ACID.into(),
                    acid_kg: 0.10,
                    product: fertilizer::SUPERPHOSPHATE.into(),
                },
            ),
            "not_phosphate_feed"
        );
        run(
            &file,
            &mut lab,
            Operation::MixSuperphosphate {
                phosphate: fertilizer::FL_PHOSPHATE_ROCK.into(),
                phosphate_kg: 0.20,
                acid: fertilizer::CHAMBER_ACID.into(),
                acid_kg: 0.20,
                product: fertilizer::SUPERPHOSPHATE.into(),
            },
        );
        assert_eq!(
            code(
                &file,
                &mut lab,
                Operation::CureSuperphosphate {
                    lot: fertilizer::SUPERPHOSPHATE.into(),
                    days: 0.0,
                },
            ),
            "curing_days"
        );
        run(
            &file,
            &mut lab,
            Operation::CureSuperphosphate {
                lot: fertilizer::SUPERPHOSPHATE.into(),
                days: 14.0,
            },
        );

        // Gravimetric phosphorus analysis and ignition temperature check.
        run(
            &file,
            &mut lab,
            Operation::ExtractPhosphorus {
                sample: fertilizer::SUPERPHOSPHATE.into(),
                sample_kg: 0.010,
                extract: fertilizer::EXTRACT.into(),
                mode: ExtractionMode::Citrate,
            },
        );
        run(
            &file,
            &mut lab,
            Operation::PrecipitatePhosphorus {
                extract: fertilizer::EXTRACT.into(),
                precipitate: fertilizer::PRECIPITATE.into(),
                magnesia_mg_mol: 0.10,
                ammonia_nh3_mol: 0.20,
            },
        );
        assert_eq!(
            code(
                &file,
                &mut lab,
                Operation::IgnitePyrophosphate {
                    precipitate: fertilizer::PRECIPITATE.into(),
                    ignited: fertilizer::IGNITED.into(),
                    temperature_k: 400.0 + CELSIUS_ZERO_K,
                },
            ),
            "ignition_temperature"
        );
        run(
            &file,
            &mut lab,
            Operation::IgnitePyrophosphate {
                precipitate: fertilizer::PRECIPITATE.into(),
                ignited: fertilizer::IGNITED.into(),
                temperature_k: 700.0 + CELSIUS_ZERO_K,
            },
        );

        // Archive round-trip and replay verification.
        let mut file = FertilizerFile {
            serial: 1,
            fertilizer: Some(lab.record()),
            claim: Some(3),
            warehouse_origins: BTreeMap::new(),
            warehouse_assays: BTreeMap::new(),
        };
        assert_eq!(
            warehouse_assay_in_file(&file, 1, "works:superphosphate"),
            None
        );
        file.warehouse_origins.insert(
            fertilizer::SUPERPHOSPHATE.into(),
            WarehouseOrigin {
                region: 1,
                key: "works:superphosphate".into(),
            },
        );
        // Simulate CalculatePhosphorusFraction reading after ignition of warehouse sample.
        run(
            &file,
            &mut lab,
            Operation::CalculatePhosphorusFraction {
                pyrophosphate_kg: 0.0031,
                sample_kg: 0.010,
                as_p2o5: true,
            },
        );
        file.fertilizer = Some(lab.record());
        sync_warehouse_assays(&mut file);
        let assay = warehouse_assay_in_file(&file, 1, "works:superphosphate").unwrap();
        assert_eq!(assay.p2o5_mode.as_deref(), Some("citrate"));
        assert!(assay.p2o5_percent.unwrap() > 15.0);
        // Survives clearing bench (`new_bench()` equivalent: cleared fertilizer & origins).
        file.fertilizer = None;
        file.warehouse_origins.clear();
        assert_eq!(
            warehouse_assay_in_file(&file, 1, "works:superphosphate"),
            Some(assay.clone())
        );

        assert!(warehouse_assay_in_file(&file, 1, "works:superphosphate").is_some());

        // Warehouse ammonia liquor & ammonium sulfate assay via AssayAmmonia.
        let mut lab2 = fertilizer::fertilizer_lab(13).unwrap();
        let mut file2 = FertilizerFile {
            serial: 13,
            fertilizer: None,
            claim: Some(4),
            warehouse_origins: BTreeMap::new(),
            warehouse_assays: BTreeMap::new(),
        };
        file2.warehouse_origins.insert(
            fertilizer::AMMONIA_LIQUOR.into(),
            WarehouseOrigin {
                region: 2,
                key: "works:ammonia_liquor".into(),
            },
        );
        run(
            &file2,
            &mut lab2,
            Operation::AssayAmmonia {
                lot: fertilizer::AMMONIA_LIQUOR.into(),
                sample_kg: 0.010,
            },
        );
        file2.fertilizer = Some(lab2.record());
        sync_warehouse_assays(&mut file2);
        let liq_assay = warehouse_assay_in_file(&file2, 2, "works:ammonia_liquor").unwrap();
        assert!(liq_assay.n_percent.unwrap() > 1.0);
        let encoded = serde_json::to_string(&file).unwrap();
        let (decoded, restored) = restore(&encoded).unwrap();
        assert_eq!(decoded.claim, Some(3));
        assert!(restored.is_none());
    }

    #[test]
    fn draft_work_steps_run_all_four_tabs_and_restore() {
        let mut file = FertilizerFile::default();
        let mut live = None;
        ensure_lab(&mut file, &mut live).unwrap();
        let draft = serde_json::to_string(&vec![
            Step::GenerateHcl {
                salt: fertilizer::SALT.into(),
                salt_grams: 120.0,
                acid: fertilizer::STRONG_ACID.into(),
                acid_grams: 130.0,
                temperature_c: 550.0,
            },
            Step::AbsorbHcl {
                absorbent: fertilizer::WATER.into(),
                water_grams: 200.0,
                inlet_temperature_c: 20.0,
                contact_ntu: 5.0,
            },
            Step::TitrateAcid {
                lot: "auto:hcl".into(),
                grams: 5.0,
            },
            Step::MixSuperphosphate {
                phosphate: fertilizer::FL_PHOSPHATE_ROCK.into(),
                phosphate_grams: 250.0,
                acid: fertilizer::CHAMBER_ACID.into(),
                acid_grams: 250.0,
            },
            Step::CureSuperphosphate { days: 14.0 },
            Step::Observe {
                lot: "auto:superphosphate".into(),
            },
            Step::ExtractPhosphorus {
                sample: "auto:superphosphate".into(),
                sample_grams: 10.0,
                mode: "citrate".into(),
            },
            Step::PrecipitatePhosphorus,
            Step::IgnitePyrophosphate {
                temperature_c: 700.0,
            },
            Step::CalculatePhosphorus,
            Step::CrystallizeAmmoniumSulfate {
                liquor: fertilizer::AMMONIA_LIQUOR.into(),
                liquor_grams: 800.0,
                acid: fertilizer::CHAMBER_ACID.into(),
                acid_grams: 95.0,
                evaporate_percent: 90.0,
                temperature_c: 20.0,
            },
            Step::CombineAmmonia {
                into: fertilizer::AMMONIA_LIQUOR.into(),
                grams: 20.0,
            },
            Step::AssayAmmonia {
                lot: "auto:ammonium_sulfate".into(),
                grams: 5.0,
            },
        ])
        .unwrap();
        let steps = parse_steps(&draft).unwrap();
        let (_, stages) = work_on(file, &steps).unwrap();
        assert_eq!(stages.len(), steps.len());
        let (final_file, final_lab) = restore(stages.last().unwrap()).unwrap();
        let view = public_state(&final_file, final_lab.as_ref());
        assert!(
            view["bench"]["phosphorus"]["p2o5_percent"]
                .as_f64()
                .unwrap()
                > 15.0
        );
        assert!(view["bench"]["titration"]["hcl_percent"].as_f64().unwrap() > 15.0);
        assert!(
            view["bench"]["ammonia_assay"]["n_percent"]
                .as_f64()
                .unwrap()
                > 18.0
        );
    }
}
