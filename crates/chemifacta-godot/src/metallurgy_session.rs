//! MET1b-1 / MET1c orchestration boundary: the metallurgy panel's bench
//! (crucible furnace, laboratory retort, gravimetric iron assay; docs/design/
//! met1c-screens.md). Returns numbers, codes, container IDs and ledger
//! material records only, never a lot's composition or a model result. The
//! complete laboratory record stays in this backend archive and is
//! replay-validated on restore.
//!
//! The panel's experiments are research work (RT1): `work_now` / `start_work`
//! carry out a list of steps on a copy of the bench (replayed from its
//! record) and return the export before and after each step; the research
//! queue hands the last one back when the work has finished. Receiving a
//! sample (from a survey or the warehouse) and calculating the iron fraction
//! from recorded weighings are immediate (no bench time).
use chemifacta_core::metallurgy::{
    amalgam::{BenchHeapSettings, DistilSettings},
    mercury::{MercuryRoastSettings, MercuryValues, SublimeSettings},
    tin::{
        BronzeClass, BronzeSettings, TinCalcineSettings, TinRefineSettings, TinSmeltSettings,
        TinValues, TinplateSettings,
    },
};
use chemifacta_core::metallurgy::{
    carbonization::{self, Branch},
    copper_sulfide::{self as cu, MatteSettings, RoastSettings},
    lead::{self, LeadThermo, ReverbSettings, So2Equilibrium},
    lot::{Component, Lot},
    retort::RetortSettings,
    silver::{self, CupelSettings, PattinsonSettings, ReduceSettings, SilverValues},
    thermo::{Species, Thermochemistry},
    zinc::{ZincRetortSettings, ZincRoastSettings, ZincValues},
};
use chemifacta_lab::{
    ExperimentRecord, Lab, LabError, Measurement, Operation, Selection, StepResult, Warning,
    metallurgy::{
        self as met, FurnaceAtmosphere, FurnaceHeating, FurnaceSettings, MetallurgyEvaluation,
    },
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::OnceLock;

/// Digestion in hydrochloric acid [provisional, as `met::assay_steps`].
const DIGEST_SECONDS: f64 = 3600.0;
/// Ignition at temperature before cooling [provisional, as `assay_steps`].
const IGNITE_SECONDS: f64 = 1800.0;
/// Wash water per wash and its displacement [provisional, the bench's wash].
const WASH_WATER_KG: f64 = 0.02;
const WASH_DISPLACEMENT: f64 = 0.98;
/// Mother liquor left in the filter cake [provisional, the bench's
/// filtration], so washing matters before ignition.
const RETAINED_LIQUID_FRACTION: f64 = 0.05;
/// The retort runs at the room's pressure (the panel has no vacuum pump).
const RETORT_PRESSURE_PA: f64 = 101_325.0;
const REFERENCE_K: f64 = 298.15;
/// One atmosphere in bar (the screen's furnace-gas pressures are in atm).
const ATM_BAR: f64 = 1.01325;
/// MET3S: charcoal taken with a litharge to reduce, as a fraction of the
/// litharge's mass [provisional: about twice the carbon the reduction needs].
const REDUCTION_CHARCOAL_FRACTION: f64 = 0.05;
/// MET4S: reducing charcoal taken per mass of the retort charge (the Engis
/// practice the zinc smelter uses, docs/process/MET4.md 6.2) [historical, OCR].
const ZINC_RETORT_CHARCOAL_FRACTION: f64 = 0.538;
/// MET5S: reducing charcoal taken per mass of the tin charge (the tin furnaces' practice the
/// tin smelter uses, `data/economy/works.toml`: 0.20 kg per kg) [historical, OCR].
const TIN_FUEL_FRACTION: f64 = 0.20;
/// MET5S: what the slag furnace takes per kg of rich slag: scrap iron [provisional, about 5 % of
/// the metal it yields], burnt lime and fuel (the tin smelter's own figures).
const TIN_SLAG_SCRAP_PER_KG: f64 = 0.02;
const TIN_SLAG_LIME_PER_KG: f64 = 0.10;
const TIN_SLAG_FUEL_PER_KG: f64 = 0.20;
/// Ideal-gas molar volume at 0 ℃ and 1 atm, L/mol (gas volumes shown).
const MOLAR_VOLUME_L: f64 = 22.414;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MetallurgyFile {
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// MET1c-2: the research notebook's claim this panel's 「研究ノート」
    /// column works on (its predictions and evidence). Omitted when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
}

/// One step of the panel's work (the screen sends a JSON array of these).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    /// 「試料を量り取る」 from a lot on the bench into 「量り取った試料」.
    Sample {
        from: String,
        grams: f64,
    },
    /// 「るつぼ炉で焼く」: the weighed sample in air or packed in charcoal.
    Fire {
        temperature_c: f64,
        hold_minutes: f64,
        packed: bool,
        #[serde(default)]
        pack_grams: f64,
        #[serde(default)]
        flux_grams: f64,
    },
    /// 「乾留する」: the weighed sample in the retort.
    Carbonize {
        final_c: f64,
        rate_c_per_min: f64,
        hold_minutes: f64,
    },
    Digest {
        acid_ml: f64,
    },
    Ammonia {
        ml: f64,
    },
    Filter,
    Wash,
    Ignite {
        temperature_c: f64,
    },
    Weigh,
    /// 「鉄の割合を計算する」 from this assay's own weighings (no bench time;
    /// in a draft it is recorded with the weighing).
    Calculate,
    /// NOTE2d: 「空試験も行う」: the blank of 「鉄の割合を計算する」.
    Blank {
        of: Box<Step>,
    },
    /// MET1c-2 「器具を洗う」: every used glassware set is washed and back.
    Clean,
    /// MET3S 「鉛の反射炉（焙焼と反応）」: the weighed sample roasted and then
    /// reacted with the air shut (temperatures in ℃, the furnace gas's SO2 in
    /// atmospheres, times in minutes).
    FireLead {
        roast_c: f64,
        air_percent: f64,
        roast_minutes: f64,
        react_c: f64,
        so2_atm: f64,
        react_minutes: f64,
    },
    /// MET3S 「鉛の分析」: the weighed sample's lead as lead sulfate.
    AssayLead,
    /// MET3S 「灰吹き（銀の試金）」.
    Cupel {
        hearth_c: f64,
        air_percent: f64,
    },
    /// MET3S 「リサージの還元」: the weighed sample (litharge) with charcoal.
    ReduceLitharge {
        furnace_c: f64,
    },
    /// MET3S 「Pattinson の鍋」: the weighed sample (a lead with silver).
    Pattinson {
        start_c: f64,
        pot_c: f64,
    },
    /// MET2S-1 「銅の鉱石の焙焼」: the weighed sample roasted in air (the
    /// air as a percentage of what burns the iron's sulfide).
    RoastCopper {
        roast_c: f64,
        air_percent: f64,
        hold_minutes: f64,
    },
    /// MET2S-1 「マットの溶錬（反射炉）」: the newest roasted ore melted with
    /// fluxes taken from the stocks (grams; 0 leaves one out).
    SmeltMatte {
        iron_flux_grams: f64,
        silica_grams: f64,
        limestone_grams: f64,
        hold_minutes: f64,
    },
    /// MET2S-1 「転炉で吹く」: the newest matte with silica (grams).
    ConvertMatte {
        silica_grams: f64,
    },
    /// MET4S 「鉱石を焙焼する」: the weighed sample (blende or calamine).
    RoastZinc {
        furnace_c: f64,
        air_percent: f64,
        hold_hours: f64,
    },
    /// MET4S 「レトルトで蒸留する」: the weighed sample with charcoal.
    DistilZinc {
        charge_c: f64,
        condenser_c: f64,
        hold_hours: f64,
    },
    /// MET4S 「亜鉛を分析する」: the weighed sample, as zinc oxide.
    AssayZinc,
    /// MET4S 「亜鉛で銀を集める」: the weighed bullion with zinc metal.
    Parkes {
        zinc_grams: f64,
    },
    /// MET4S 「泡から亜鉛を蒸留する」: the weighed crust.
    DistilCrust,
    /// MET4S 「鉛から亜鉛を除く」: the weighed lead.
    Dezinc,
    /// MET5S 「鉱石を焙焼する」: the weighed tin concentrate.
    CalcineTin {
        furnace_c: f64,
        air_percent: f64,
        hold_hours: f64,
    },
    /// MET5S 「炭で還元する」: the weighed ore (or dross) with charcoal.
    SmeltTin {
        furnace_c: f64,
        hold_hours: f64,
    },
    /// MET5S 「からみを製錬し直す」: the weighed rich slag with scrap iron, lime and charcoal.
    SmeltTinSlag {
        furnace_c: f64,
        hold_hours: f64,
    },
    /// MET5S 「スズを精錬する」: the weighed crude tin.
    RefineTin {
        bath_c: f64,
        hold_hours: f64,
    },
    /// MET5S 「青銅を鋳込む」: the weighed tin with copper from the stock.
    CastBronze {
        melt_c: f64,
        hold_hours: f64,
        copper_grams: f64,
    },
    /// MET5S 「鉄板をスズに浸す」: the black plate and pickle of the stock into the weighed tin.
    DipTinplate {
        bath_c: f64,
        hold_hours: f64,
    },
    /// MET5S 「スズを分析する」: the weighed sample, as tin dioxide.
    AssayTin,
    /// MET5S 「辰砂を焼いて水銀を集める」: the weighed ore.
    RoastCinnabar {
        furnace_c: f64,
        condenser_c: f64,
        air_percent: f64,
        hold_hours: f64,
    },
    /// MET5S 「水銀を分析する」: the weighed sample, distilled with lime.
    AssayMercury,
    /// MET5S 「水銀と硫黄をすり合わせる」: the weighed mercury with sulfur from the stock.
    GrindEthiops {
        sulfur_grams: f64,
    },
    /// MET5S 「昇華させて朱にする」: the weighed black mass.
    SublimeVermilion {
        retort_c: f64,
        hold_hours: f64,
    },
    /// MET6S 「銀鉱石の山をつくる」: the weighed ore sample with salt, blue vitriol and quicksilver
    /// from the stocks (percent of the ore's mass, and times the silver in it), worked for days
    /// at a temperature in ℃ and then washed.
    PatioHeap {
        days: f64,
        temperature_c: f64,
        salt_percent: f64,
        vitriol_percent: f64,
        mercury_ratio: f64,
    },
    /// MET6S 「アマルガムを蒸留する」: the weighed amalgam in the retort.
    DistilAmalgam {
        retort_c: f64,
    },
}

/// A refusal the screen words (`code`), or an internal problem.
#[derive(Debug)]
enum Fail {
    Code(Value),
    Other(String),
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail::Other(message)
    }
}

fn code(name: &str) -> Fail {
    Fail::Code(json!({ "code": name }))
}

type Work = crate::background::Background<Result<(String, Vec<String>), Fail>>;

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct MetallurgySession {
    file: MetallurgyFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    /// MET1c-2: estimates (the steps on a copy) off the main thread.
    estimates: crate::background::Tickets<Result<(String, Vec<String>), Fail>>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for MetallurgySession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: MetallurgyFile::default(),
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

fn thermo() -> Result<&'static Thermochemistry, Fail> {
    static T: OnceLock<Result<Thermochemistry, String>> = OnceLock::new();
    T.get_or_init(|| Thermochemistry::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| Fail::Other(e.clone()))
}

fn elements() -> &'static chemifacta_core::element::ElementTable {
    static E: OnceLock<chemifacta_core::element::ElementTable> = OnceLock::new();
    E.get_or_init(|| chemifacta_core::element::ElementTable::builtin().expect("element table"))
}

/// The screen's codes for the bench's refusals (met1c-screens.md 断るとき).
fn classify(error: LabError, step: Option<&Step>) -> Fail {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    if has(&[
        "requested mass exceeds the lot",
        "container does not exist",
        "an empty lot cannot be received",
    ]) {
        return code("sample_short");
    }
    if has(&["acid insufficient", "acid volume exceeds the stock"]) {
        return code("acid_short");
    }
    if has(&["too cool to ignite"]) {
        return code("ignition_cool");
    }
    if has(&["wash the precipitate"]) {
        return code("unwashed");
    }
    if has(&[
        "crucible charge must be dry",
        "raw organic matter is not a crucible charge",
        "packing must be carbon",
        "sample phase outside the assay model",
        "stoichiometric FeO",
    ]) {
        return code("unsupported");
    }
    if has(&["coal analysis outside the RI 7561"]) {
        return code("coal_outside");
    }
    if has(&["assay prediction outside the RI 7561 observed range"]) {
        return code("prediction_outside");
    }
    if has(&["cannot be closed in the element balance"]) {
        return code("element_balance");
    }
    if has(&["inconsistent in the source"]) {
        return code("inconsistent");
    }
    if has(&[
        "no pilot test",
        "charge mass outside the pilot test scale",
        "pilot test needs a coal",
    ]) {
        return code("no_pilot");
    }
    if has(&[
        "no carbonization data for this wood",
        "no wood carbonization data",
        "char yield below the ash of the wood",
    ]) {
        return code("wood");
    }
    if has(&[
        "no carbonization table entry",
        "charge mass outside the tabulated",
        "no assay data",
        "charge mass outside the assay scale",
        "lot composition differs",
        "not a coal lot",
        "coal without organic matter",
        "assay needs a coal",
        "assay variables need",
        "retort program must be",
    ]) {
        // A 900 ℃ program at bench scale (or with another coal) has no
        // pilot test: say so rather than the general sentence.
        if let Some(Step::Carbonize { final_c, .. }) = step
            && (final_c + 273.15 - 1173.15).abs() <= 10.0
        {
            return code("no_pilot");
        }
        return code("retort_range");
    }
    // MET2S-1: the copper sulfide route's refusals (keys of the upstream crate).
    if has(&[cu::REFUSAL_ROAST_TEMPERATURE]) {
        let v = cu::Values::bundled()
            .ok()
            .map(|v| (v.roast.temperature_min_k, v.roast.temperature_max_k));
        if let Some((low, high)) = v {
            return Fail::Code(celsius_window(low, high));
        }
    }
    if has(&[cu::REFUSAL_MATTE_GRADE, cu::REFUSAL_CONVERTER_MATTE_GRADE]) {
        return code("matte_grade");
    }
    if has(&[cu::REFUSAL_SLAG_RANGE, cu::REFUSAL_FLUX_UNREACHABLE]) {
        return code("slag_range");
    }
    if has(&["air ratio must be between", "hold time outside the bench"]) {
        return code("input");
    }
    // MET5S: the tin and mercury steps' refusals.
    if let Some(step) = step
        && let Some(refused) = classify_tin_mercury(&m, step)
    {
        return refused;
    }
    // MET4S: the zinc and Parkes steps' refusals.
    if let Some(step) = step
        && let Some(refused) = classify_zinc(&m, step)
    {
        return refused;
    }
    // MET3S: the lead and silver steps' refusals (the ranges in ℃ for the screen).
    if let Some(step) = step
        && let Some(refused) = classify_silver_lead(&m, step)
    {
        return refused;
    }
    Fail::Other(m)
}

fn classify_zinc(m: &str, step: &Step) -> Option<Fail> {
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    let values = || ZincValues::bundled().ok();
    let window = |low: f64, high: f64| Some(Fail::Code(celsius_window(low, high)));
    if !matches!(
        step,
        Step::RoastZinc { .. }
            | Step::DistilZinc { .. }
            | Step::AssayZinc
            | Step::Parkes { .. }
            | Step::DistilCrust
            | Step::Dezinc
    ) {
        return None;
    }
    if has(&["the calcination is outside"]) {
        let r = values()?.calcine;
        return window(r.min_k, r.max_k);
    }
    if has(&["the blende roast is outside"]) {
        let r = values()?.roast;
        return window(r.min_k, r.max_k);
    }
    if has(&["the retort charge is outside"]) {
        let r = values()?.retort;
        return window(r.charge_min_k, r.charge_max_k);
    }
    if has(&["the condenser is outside"]) {
        let r = values()?.retort;
        return window(r.condenser_min_k, r.condenser_max_k);
    }
    if has(&["air ratio", "hold times"]) {
        return Some(code("input"));
    }
    if has(&["needs carbon"]) {
        return Some(code("no_carbon"));
    }
    if matches!(step, Step::Parkes { .. }) && has(&["table"]) {
        return Some(code("parkes_silver_range"));
    }
    if has(&["of zinc in one treatment"]) {
        return Some(code("parkes_zinc_much"));
    }
    if has(&[
        "does not take",
        "holds no zinc",
        "holds zinc",
        "takes metal only",
        "needs lead bullion",
        "zinc added is zinc metal",
        "zinc blende or calamine",
    ]) {
        return Some(code("unsupported"));
    }
    None
}

/// MET5S: the tin and mercury steps' refusals (the ranges in ℃ for the screen).
fn classify_tin_mercury(m: &str, step: &Step) -> Option<Fail> {
    // MET6S: the patio steps' refusals.
    if matches!(step, Step::PatioHeap { .. } | Step::DistilAmalgam { .. }) {
        let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
        if has(&["263 to 318 K"]) {
            return Some(Fail::Code(celsius_window(-10.0, 45.0)));
        }
        if has(&["673 and 1073 K"]) {
            return Some(Fail::Code(celsius_window(400.0, 800.0)));
        }
        if has(&[
            "between 1 and 90 days",
            "positive number of days",
            "above 10 % of the ore",
            "above 1 % of the ore",
            "nonnegative",
            "needs quicksilver",
        ]) {
            return Some(code("input"));
        }
        if has(&[
            "stock holds less",
            "holds no ore",
            "holds no silver",
            "does not take",
            "takes silver amalgam",
        ]) {
            return Some(code("unsupported"));
        }
        return None;
    }
    if !matches!(
        step,
        Step::CalcineTin { .. }
            | Step::SmeltTin { .. }
            | Step::SmeltTinSlag { .. }
            | Step::RefineTin { .. }
            | Step::CastBronze { .. }
            | Step::DipTinplate { .. }
            | Step::AssayTin
            | Step::RoastCinnabar { .. }
            | Step::AssayMercury
            | Step::GrindEthiops { .. }
            | Step::SublimeVermilion { .. }
    ) {
        return None;
    }
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    let window = |low: f64, high: f64| Some(Fail::Code(celsius_window(low, high)));
    let tin = || TinValues::bundled().ok();
    let hg = || MercuryValues::bundled().ok();
    if has(&["the tin calciner is outside"]) {
        let r = tin()?.calcine;
        return window(r.min_k, r.max_k);
    }
    if has(&["the tin furnace is outside"]) {
        let r = tin()?.smelt;
        return window(r.min_k, r.max_k);
    }
    if has(&["the slag furnace is outside"]) {
        let r = tin()?.slag;
        return window(r.min_k, r.max_k);
    }
    if has(&["liquation is outside"]) {
        let r = tin()?.refine;
        return window(r.min_k, r.max_k);
    }
    if has(&["bronze is melted between"]) {
        let r = tin()?.bronze;
        return window(r.min_k, r.max_k);
    }
    if has(&["the tin pot is outside"]) {
        let r = tin()?.tinplate;
        return window(r.min_k, r.max_k);
    }
    if has(&["the mercury furnace is outside"]) {
        let r = hg()?.roast;
        return window(r.min_k, r.max_k);
    }
    if has(&["the condenser is outside"]) {
        let r = hg()?.roast;
        return window(r.condenser_min_k, r.condenser_max_k);
    }
    if has(&["vermilion is sublimed between"]) {
        let r = hg()?.vermilion;
        return window(r.min_k, r.max_k);
    }
    if has(&["more tin than 35 %"]) {
        return Some(code("bronze_tin_much"));
    }
    if has(&["air ratio", "hold times"]) {
        return Some(code("input"));
    }
    if has(&[
        "the charge holds no",
        "the slag holds no tin",
        "nothing for the calciner",
        "the scrap must be iron",
        "the flux must be burnt lime",
        "liquation takes crude tin",
        "bronze takes copper metal",
        "the pickle is sulfuric acid",
        "the plate must be iron",
        "the pot takes tin metal",
        "vermilion is made from",
        "there is no mercury sulfide",
        "does not take",
        "a substance the",
        "the fuel holds",
        "an empty sample",
        "unknown tin ore",
        "unknown mercury ore",
    ]) {
        return Some(code("unsupported"));
    }
    None
}

/// ℃ bounds of a K window for the screen (rounded inward).
fn celsius_window(low_k: f64, high_k: f64) -> Value {
    json!({"code": "temperature_range", "low_c": (low_k - 273.15).ceil(), "high_c": (high_k - 273.15).floor()})
}

fn so2_equilibrium() -> Result<&'static So2Equilibrium, Fail> {
    static E: OnceLock<Result<So2Equilibrium, String>> = OnceLock::new();
    E.get_or_init(|| So2Equilibrium::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| Fail::Other(e.clone()))
}

fn lead_thermo() -> Result<&'static LeadThermo, Fail> {
    static T: OnceLock<Result<LeadThermo, String>> = OnceLock::new();
    T.get_or_init(|| LeadThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| Fail::Other(e.clone()))
}

fn silver_values() -> Result<&'static SilverValues, Fail> {
    static V: OnceLock<Result<SilverValues, String>> = OnceLock::new();
    V.get_or_init(|| SilverValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| Fail::Other(e.clone()))
}

/// The measured SO2 pressures' temperature window (both reactions), K.
fn equilibrium_window() -> Result<(f64, f64), Fail> {
    let e = so2_equilibrium()?;
    let (a, b) = (
        e.range(lead::Reaction::LeadOxideAndSulfide),
        e.range(lead::Reaction::LeadSulfateAndSulfide),
    );
    Ok((a.0.min(b.0), a.1.max(b.1)))
}

fn classify_silver_lead(m: &str, step: &Step) -> Option<Fail> {
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    let fail = |v: Value| Some(Fail::Code(v));
    match step {
        Step::FireLead { .. } => {
            if has(&["roast temperature outside"]) {
                return fail(celsius_window(lead::ROAST_MIN_K, lead::ROAST_MAX_K));
            }
            if has(&["reaction temperature outside"]) {
                return fail(celsius_window(lead::REACT_MIN_K, lead::REACT_MAX_K));
            }
            if has(&["measured SO2 pressures", "printed"]) {
                let (low, high) = equilibrium_window().ok()?;
                let mut v = celsius_window(low, high);
                v["code"] = json!("equilibrium_range");
                return fail(v);
            }
            if has(&["SO2 pressure outside", "air ratio", "hold times"]) {
                return Some(code("input"));
            }
            None
        }
        Step::Cupel { .. } => {
            if has(&["outside the cupellation range"]) {
                let c = &silver_values().ok()?.cupellation;
                return fail(celsius_window(c.hearth_min_k, c.hearth_max_k));
            }
            if has(&["oxygen ratio"]) {
                return Some(code("input"));
            }
            if has(&["lead and silver metal only"]) {
                return Some(code("metal_only"));
            }
            None
        }
        Step::ReduceLitharge { .. } => {
            if has(&["reduction furnace is outside"]) {
                let r = &silver_values().ok()?.reduction;
                return fail(celsius_window(r.furnace_min_k, r.furnace_max_k));
            }
            if has(&["needs carbon"]) {
                return Some(code("no_carbon"));
            }
            if has(&["litharge (with its lead and silver) only"]) {
                return Some(code("litharge_only"));
            }
            None
        }
        Step::Pattinson { pot_c, .. } => {
            if has(&["more silver than the 2.25"]) {
                return Some(code("pattinson_rich"));
            }
            if has(&["lead and silver metal only"]) {
                return Some(code("metal_only"));
            }
            if has(&["the pot is between"]) {
                let (limit, melt) = pattinson_window().ok()?;
                if pot_c + 273.15 < limit {
                    return fail(json!({"code": "pot_cold", "above_c": (limit - 273.15).ceil()}));
                }
                return fail(celsius_window(limit, melt));
            }
            if has(&["the melt is charged between"]) {
                let melt = lead_thermo().ok()?.lead_fusion().ok()?.0;
                let high = lead_thermo().ok()?.range(lead::LeadSpecies::Lead).1;
                return fail(celsius_window(melt, high));
            }
            None
        }
        _ => None,
    }
}

/// The Pattinson pot's window, K: the 2.25 % limit's temperature to the
/// melting point of lead.
fn pattinson_window() -> Result<(f64, f64), Fail> {
    silver::pattinson_pot_window(silver_values()?, lead_thermo()?, elements())
        .map_err(|e| Fail::Other(e.to_string()))
}

fn lab_of<'a>(file: &mut MetallurgyFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(record) => Lab::replay(record).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = met::metallurgy_panel_lab(serial).map_err(reason)?;
                file.serial = serial;
                file.experiment = Some(lab.record());
                lab
            }
        };
        *live = Some(lab);
    }
    live.as_mut()
        .ok_or_else(|| Fail::Other("no laboratory".into()))
}

fn execute(
    file: &mut MetallurgyFile,
    live: &mut Option<Lab>,
    op: Operation,
    step: Option<&Step>,
) -> Result<StepResult, Fail> {
    let lab = lab_of(file, live)?;
    let result = lab.execute(op).map_err(|e| classify(e, step))?;
    file.experiment = Some(lab.record());
    Ok(result)
}

fn steps(file: &MetallurgyFile) -> &[chemifacta_lab::RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// A new lot container: tag and the step it is made in (never reused).
/// MET1d-1 (MET1c's leftover): the retort's solid is named by what it is in
/// the notebook (its container's id `met-<tag>-<n>`): charcoal from wood,
/// semicoke from the 500 C assay, else coke.
fn solid_tag(charge: Option<&Lot>, final_c: f64) -> &'static str {
    if charge.is_some_and(|lot| lot.wood_analysis.is_some()) {
        "woodchar"
    } else if (final_c - 500.0).abs() <= carbonization::ASSAY_FINAL_TOLERANCE_K {
        "semicoke"
    } else {
        "coke"
    }
}

fn new_id(file: &MetallurgyFile, tag: &str) -> String {
    format!("met-{tag}-{}", steps(file).len() + 1)
}

fn tag_of(id: &str) -> &str {
    match id {
        met::ORE => "ore",
        met::COAL => "coal",
        met::CHARCOAL => "charcoal",
        // MET2S-1: the copper bench's ores and fluxes on the panel's bench.
        chemifacta_lab::copper::ORE_DEPOSIT
        | chemifacta_lab::copper::ORE_RICH
        | chemifacta_lab::copper::ORE_PYRITIC => "copperore",
        chemifacta_lab::copper::FLUX_IRON
        | chemifacta_lab::copper::FLUX_SILICA
        | chemifacta_lab::copper::FLUX_LIMESTONE => "copperflux",
        // MET3S: the silver bench's two bullions on the panel's bench.
        chemifacta_lab::silver::BULLION_POOR => "poorlead",
        chemifacta_lab::silver::BULLION_RICH => "richlead",
        // MET4S: the zinc bench's stocks on the panel's bench.
        zn_stock::BLENDE
        | zn_stock::BLENDE_POOR
        | zn_stock::CALAMINE
        | zn_stock::CHARCOAL
        | zn_stock::SPELTER_STOCK
        | zn_stock::PARKES_BULLION => "zincstock",
        // MET5S: the tin and mercury benches' stocks on the panel's bench.
        tin_stock::STREAM_TIN
        | tin_stock::LODE
        | tin_stock::CHARCOAL
        | tin_stock::SCRAP
        | tin_stock::LIME
        | tin_stock::COPPER
        | tin_stock::BLACK_PLATE
        | tin_stock::PICKLE => "tinstock",
        hg_stock::RICH_ORE
        | hg_stock::POOR_ORE
        | hg_stock::QUICKSILVER_STOCK
        | hg_stock::SULFUR
        | patio_stock::SULFIDE_ORE
        | patio_stock::HORN_ORE
        | patio_stock::MIXED_ORE
        | patio_stock::SALT
        | patio_stock::VITRIOL
        | patio_stock::QUICKSILVER_STOCK => "mercurystock",
        _ => id
            .strip_prefix("met-")
            .and_then(|rest| rest.rsplit_once('-'))
            .map_or("stock", |(tag, _)| tag),
    }
}

fn lot_kg(lab: &Lab, id: &str) -> Option<f64> {
    lab.state().lots.get(id)?.mass_kg(elements()).ok()
}

/// 「量り取った試料」: the latest weighed sample still on the bench.
fn weighed(file: &MetallurgyFile, lab: &Lab) -> Option<String> {
    steps(file).iter().rev().find_map(|s| match &s.operation {
        Operation::SampleLot { to, .. }
            if tag_of(to) == "sample" && lab.state().lots.contains_key(to) =>
        {
            Some(to.clone())
        }
        _ => None,
    })
}

/// The balance reading of the weighing that made lot `id`.
fn weighing_of(file: &MetallurgyFile, id: &str) -> Option<Measurement> {
    steps(file).iter().rev().find_map(|s| match &s.operation {
        Operation::SampleLot { to, .. } if to == id => s.result.measurements.first().cloned(),
        _ => None,
    })
}

/// The iron assay in progress: its glassware and where the work stands.
struct Assay {
    set: usize,
    glass: met::AssaySet,
    sample: String,
    /// Vessel holding the solution (none once it went to the waste).
    liquid: Option<String>,
    /// Filter paper of the latest filtration.
    paper: Option<String>,
    filtrations: usize,
    ignited: bool,
    /// The crucible's latest weighing, and the iron fraction calculated.
    residue: Option<Measurement>,
    iron: Option<Measurement>,
    ammonia_ml: f64,
    washed: usize,
    /// Its glassware has been washed since (the assay is over).
    cleaned: bool,
}

fn set_of_beaker(beaker: &str) -> Option<usize> {
    (1..=met::ASSAY_SETS).find(|n| met::assay_set(*n).beaker == beaker)
}

/// MET1c-2: the glassware sets used by an assay and not washed since.
fn used_sets(file: &MetallurgyFile) -> std::collections::BTreeSet<usize> {
    let mut used = std::collections::BTreeSet::new();
    for s in steps(file) {
        match &s.operation {
            Operation::DigestInAcid { beaker, .. } => {
                used.extend(set_of_beaker(beaker));
            }
            Operation::WashGlassware { vessels, .. } => {
                used.retain(|n| !vessels.contains(&met::assay_set(*n).beaker));
            }
            _ => {}
        }
    }
    used
}

/// The vessels of a glassware set (all of them are washed).
fn set_vessels(n: usize) -> Vec<String> {
    let g = met::assay_set(n);
    vec![
        g.beaker,
        g.filtrate,
        g.residue_paper,
        g.precipitate_paper,
        g.waste,
        g.crucible,
    ]
}

fn assay(file: &MetallurgyFile) -> Option<Assay> {
    let all = steps(file);
    let start = all
        .iter()
        .rposition(|s| matches!(s.operation, Operation::DigestInAcid { .. }))?;
    let Operation::DigestInAcid { sample, beaker, .. } = &all[start].operation else {
        return None;
    };
    let set = set_of_beaker(beaker)?;
    let glass = met::assay_set(set);
    let mut a = Assay {
        set,
        sample: sample.clone(),
        liquid: Some(glass.beaker.clone()),
        paper: None,
        filtrations: 0,
        ignited: false,
        residue: None,
        iron: None,
        ammonia_ml: 0.0,
        washed: 0,
        cleaned: false,
        glass,
    };
    let mut stock = met::AMMONIA_STOCK_M3;
    for s in &all[..start] {
        if let Operation::Transfer { from, fraction, .. } = &s.operation
            && from == met::AMMONIA
        {
            stock *= 1.0 - fraction;
        }
    }
    for s in &all[start + 1..] {
        match &s.operation {
            Operation::FilterWet { from, paper, .. } => {
                a.liquid = (*from == a.glass.beaker).then(|| a.glass.filtrate.clone());
                a.paper = Some(paper.clone());
                a.filtrations += 1;
            }
            Operation::Transfer { from, fraction, .. } if from == met::AMMONIA => {
                a.ammonia_ml += stock * fraction * 1e6;
                stock *= 1.0 - fraction;
            }
            Operation::WashCrystals { .. } => a.washed += 1,
            Operation::IgnitePrecipitate { .. } => a.ignited = true,
            Operation::Measure { vessel, .. } if *vessel == a.glass.crucible => {
                a.residue = s.result.measurements.first().cloned();
            }
            Operation::CalculateIronFraction { .. } => {
                a.iron = s.result.measurements.first().cloned();
            }
            Operation::WashGlassware { vessels, .. } if vessels.contains(&a.glass.beaker) => {
                a.cleaned = true;
            }
            _ => {}
        }
    }
    Some(a)
}

/// The assay steps can still be taken on (its glassware not washed yet).
fn open_assay(file: &MetallurgyFile) -> Result<Assay, Fail> {
    assay(file)
        .filter(|a| !a.cleaned)
        .ok_or_else(|| code("order"))
}

/// Aqueous ammonia left in its stock, m³ (from every earlier transfer).
fn ammonia_left(file: &MetallurgyFile) -> f64 {
    let mut stock = met::AMMONIA_STOCK_M3;
    for s in steps(file) {
        if let Operation::Transfer { from, fraction, .. } = &s.operation
            && from == met::AMMONIA
        {
            stock *= 1.0 - fraction;
        }
    }
    stock
}

/// Elements a crucible test brings together (charge, flux, packing carbon,
/// air), for the furnace's temperature range.
fn furnace_range(lab: &Lab, lots: &[&str]) -> Result<(f64, f64), Fail> {
    let mut present: std::collections::BTreeSet<&str> = ["O", "N", "C"].into_iter().collect();
    for id in lots {
        if let Some(lot) = lab.state().lots.get(*id) {
            for c in &lot.components {
                if let Component::Phase { species, .. } = c {
                    for (e, _) in species.composition() {
                        present.insert(e);
                    }
                }
            }
        }
    }
    let t = thermo()?;
    let species = Species::EQUILIBRIUM
        .into_iter()
        .filter(|s| s.composition().iter().all(|(e, _)| present.contains(e)));
    Ok((REFERENCE_K, t.common_maximum(species)))
}

fn run_step(file: &mut MetallurgyFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    let positive = |x: f64| x.is_finite() && x > 0.0;
    lab_of(file, live)?;
    match step {
        Step::Sample { from, grams } => {
            if !positive(*grams) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let available = lot_kg(lab, from).ok_or_else(|| code("sample_short"))?;
            let kg = grams * 1e-3;
            if kg > available * (1.0 + 1e-9) {
                return Err(code("sample_short"));
            }
            let to = new_id(file, "sample");
            execute(
                file,
                live,
                Operation::SampleLot {
                    from: from.clone(),
                    to,
                    mass_kg: kg.min(available),
                },
                Some(step),
            )?;
        }
        Step::Fire {
            temperature_c,
            hold_minutes,
            packed,
            pack_grams,
            flux_grams,
        } => {
            if !temperature_c.is_finite() || !hold_minutes.is_finite() || *hold_minutes < 0.0 {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            // Sources of the packing carbon and the flux on the bench.
            let source = |lab: &Lab, material: &str, grams: f64| -> Result<String, Fail> {
                let mut ids: Vec<&String> = lab
                    .state()
                    .lots
                    .iter()
                    .filter(|(_, l)| l.material == material)
                    .map(|(id, _)| id)
                    .collect();
                ids.sort_by_key(|id| (id.as_str() != met::CHARCOAL, id.as_str().to_owned()));
                ids.into_iter()
                    .find(|id| lot_kg(lab, id).is_some_and(|kg| kg * (1.0 + 1e-9) >= grams * 1e-3))
                    .cloned()
                    .ok_or_else(|| code("sample_short"))
            };
            let pack_from = if *packed {
                if !positive(*pack_grams) {
                    return Err(code("input"));
                }
                Some(source(lab, "material.charcoal", *pack_grams)?)
            } else {
                None
            };
            let flux_from = if *flux_grams > 0.0 {
                Some(source(lab, "material.limestone_ore", *flux_grams)?)
            } else if *flux_grams < 0.0 || !flux_grams.is_finite() {
                return Err(code("input"));
            } else {
                None
            };
            let mut together = vec![charge.as_str()];
            together.extend(flux_from.as_deref());
            let (low, high) = furnace_range(lab, &together)?;
            let kelvin = temperature_c + 273.15;
            if kelvin < low || kelvin > high {
                return Err(Fail::Code(json!({"code": "temperature_range",
                    "low_c": (low - 273.15).ceil(), "high_c": (high - 273.15).floor()})));
            }
            let weigh_into = |file: &mut MetallurgyFile,
                              live: &mut Option<Lab>,
                              from: &str,
                              tag: &str,
                              grams: f64|
             -> Result<String, Fail> {
                let to = new_id(file, tag);
                let available = lot_kg(lab_of(file, live)?, from).unwrap_or(0.0);
                execute(
                    file,
                    live,
                    Operation::SampleLot {
                        from: from.into(),
                        to: to.clone(),
                        mass_kg: (grams * 1e-3).min(available),
                    },
                    Some(step),
                )?;
                Ok(to)
            };
            let pack = match &pack_from {
                Some(from) => Some(weigh_into(file, live, from, "pack", *pack_grams)?),
                None => None,
            };
            let flux = match &flux_from {
                Some(from) => Some(weigh_into(file, live, from, "flux", *flux_grams)?),
                None => None,
            };
            let product = new_id(file, "product");
            let residue = packed.then(|| new_id(file, "residue"));
            let settings = FurnaceSettings {
                heating: FurnaceHeating::Temperature { kelvin },
                atmosphere: if *packed {
                    FurnaceAtmosphere::Charcoal
                } else {
                    FurnaceAtmosphere::Air
                },
                hold_s: hold_minutes * 60.0,
            };
            execute(
                file,
                live,
                Operation::FireCrucible {
                    charge,
                    pack,
                    product: product.clone(),
                    pack_residue: residue.clone(),
                    settings,
                    flux,
                },
                Some(step),
            )
            .map_err(|e| match e {
                Fail::Other(m) if m.contains("printed") => {
                    Fail::Code(json!({"code": "temperature_range",
                        "low_c": (low - 273.15).ceil(), "high_c": (high - 273.15).floor()}))
                }
                other => other,
            })?;
            for lot in std::iter::once(product).chain(residue) {
                execute(
                    file,
                    live,
                    Operation::WeighLot {
                        lot,
                        instrument: met::BALANCE.into(),
                    },
                    Some(step),
                )?;
            }
        }
        Step::Carbonize {
            final_c,
            rate_c_per_min,
            hold_minutes,
        } => {
            if !final_c.is_finite()
                || !positive(*rate_c_per_min)
                || !hold_minutes.is_finite()
                || *hold_minutes < 0.0
            {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let solid = solid_tag(lab.state().lots.get(&charge), *final_c);
            let ids = [solid, "tar", "liquor", "gas"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::CarbonizeInRetort {
                    charge,
                    coke: ids[0].clone(),
                    tar: ids[1].clone(),
                    liquor: ids[2].clone(),
                    gas: ids[3].clone(),
                    settings: RetortSettings {
                        heating_rate_k_per_min: *rate_c_per_min,
                        final_temperature_k: final_c + 273.15,
                        hold_minutes: *hold_minutes,
                        pressure_pa: RETORT_PRESSURE_PA,
                    },
                },
                Some(step),
            )?;
            for lot in ids {
                execute(
                    file,
                    live,
                    Operation::WeighLot {
                        lot,
                        instrument: met::BALANCE.into(),
                    },
                    Some(step),
                )?;
            }
        }
        Step::Digest { acid_ml } => {
            if !positive(*acid_ml) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let sample = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let used = used_sets(file);
            let set = (1..=met::ASSAY_SETS)
                .find(|n| !used.contains(n))
                .ok_or_else(|| code("glassware"))?;
            execute(
                file,
                live,
                Operation::DigestInAcid {
                    sample,
                    acid: met::ACID.into(),
                    beaker: met::assay_set(set).beaker,
                    acid_m3: acid_ml * 1e-6,
                    seconds: DIGEST_SECONDS,
                },
                Some(step),
            )?;
        }
        Step::Ammonia { ml } => {
            if !positive(*ml) {
                return Err(code("input"));
            }
            let a = open_assay(file)?;
            let to = a.liquid.ok_or_else(|| code("order"))?;
            let left = ammonia_left(file);
            if ml * 1e-6 > left {
                return Err(code("ammonia_short"));
            }
            execute(
                file,
                live,
                Operation::Transfer {
                    from: met::AMMONIA.into(),
                    to,
                    fraction: (ml * 1e-6 / left).min(1.0),
                    selection: Selection::Liquid,
                },
                Some(step),
            )?;
        }
        Step::Filter => {
            let a = open_assay(file)?;
            let from = a.liquid.ok_or_else(|| code("order"))?;
            let (filtrate, paper) = if from == a.glass.beaker {
                (a.glass.filtrate.clone(), a.glass.residue_paper.clone())
            } else {
                (a.glass.waste.clone(), a.glass.precipitate_paper.clone())
            };
            execute(
                file,
                live,
                Operation::FilterWet {
                    from,
                    filtrate,
                    paper,
                    retained_liquid_fraction: RETAINED_LIQUID_FRACTION,
                },
                Some(step),
            )?;
        }
        Step::Wash => {
            let a = open_assay(file)?;
            let paper = a.paper.ok_or_else(|| code("order"))?;
            // The insoluble residue's washings join the filtrate (its iron is
            // kept); the precipitate's go to the waste.
            let waste = if paper == a.glass.residue_paper {
                a.glass.filtrate.clone()
            } else {
                a.glass.waste.clone()
            };
            execute(
                file,
                live,
                Operation::WashCrystals {
                    paper,
                    wash: met::WASH_WATER.into(),
                    waste,
                    wash_water_kg: WASH_WATER_KG,
                    displacement_fraction: WASH_DISPLACEMENT,
                },
                Some(step),
            )?;
        }
        Step::Ignite { temperature_c } => {
            if !temperature_c.is_finite() {
                return Err(code("input"));
            }
            let a = open_assay(file)?;
            if a.ignited {
                return Err(code("order"));
            }
            let paper = a.paper.ok_or_else(|| code("order"))?;
            execute(
                file,
                live,
                Operation::IgnitePrecipitate {
                    paper,
                    crucible: a.glass.crucible.clone(),
                    temperature_k: temperature_c + 273.15,
                    seconds: IGNITE_SECONDS,
                },
                Some(step),
            )?;
        }
        Step::Weigh => {
            let a = open_assay(file)?;
            if !a.ignited {
                return Err(code("order"));
            }
            let tare = lab_of(file, live)?
                .state()
                .vessels
                .get(&a.glass.crucible)
                .map(|v| v.spec.tare_kg)
                .ok_or_else(|| code("order"))?;
            execute(
                file,
                live,
                Operation::Measure {
                    vessel: a.glass.crucible.clone(),
                    instrument: met::BALANCE.into(),
                    tare_kg: tare,
                },
                Some(step),
            )?;
        }
        Step::Calculate => {
            let a = open_assay(file)?;
            let residue = a.residue.ok_or_else(|| code("order"))?;
            let sample = weighing_of(file, &a.sample).ok_or_else(|| code("order"))?;
            execute(
                file,
                live,
                Operation::CalculateIronFraction {
                    balance: met::BALANCE.into(),
                    residue_kg: residue.value,
                    sample_kg: sample.value,
                },
                Some(step),
            )?;
        }
        Step::Blank { of } => {
            let Step::Calculate = of.as_ref() else {
                return Err(code("input"));
            };
            let a = open_assay(file)?;
            let sample = weighing_of(file, &a.sample).ok_or_else(|| code("order"))?;
            execute(
                file,
                live,
                Operation::Blank {
                    of: Box::new(Operation::CalculateIronFraction {
                        balance: met::BALANCE.into(),
                        residue_kg: 0.0,
                        sample_kg: sample.value,
                    }),
                },
                Some(step),
            )?;
        }
        Step::Clean => {
            let used = used_sets(file);
            if used.is_empty() {
                return Err(code("order"));
            }
            let vessels: Vec<String> = used.iter().flat_map(|n| set_vessels(*n)).collect();
            let water_kg = met::GLASS_WASH_WATER_KG * vessels.len() as f64;
            execute(
                file,
                live,
                Operation::WashGlassware {
                    vessels,
                    water: met::WASH_WATER.into(),
                    water_kg,
                },
                Some(step),
            )
            .map_err(|e| match e {
                Fail::Other(m) if m.contains("not enough wash water") => code("water_short"),
                other => other,
            })?;
        }
        Step::FireLead {
            roast_c,
            air_percent,
            roast_minutes,
            react_c,
            so2_atm,
            react_minutes,
        } => {
            if ![
                roast_c,
                air_percent,
                roast_minutes,
                react_c,
                so2_atm,
                react_minutes,
            ]
            .iter()
            .all(|x| x.is_finite())
            {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let settings = ReverbSettings {
                roast_k: roast_c + 273.15,
                air_ratio: air_percent / 100.0,
                roast_hold_s: roast_minutes * 60.0,
                react_k: react_c + 273.15,
                so2_bar: so2_atm * ATM_BAR,
                react_hold_s: react_minutes * 60.0,
            };
            let ids = ["lbullion", "lresidue", "ldust"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::FireLeadFurnace {
                    charge,
                    bullion: ids[0].clone(),
                    residue: ids[1].clone(),
                    dust: ids[2].clone(),
                    settings,
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
        Step::AssayLead => {
            let lab = lab_of(file, live)?;
            let sample = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let sample_weighing = weighing_of(file, &sample);
            let result = execute(
                file,
                live,
                Operation::AssayLead {
                    sample,
                    instrument: met::BALANCE.into(),
                },
                Some(step),
            )?;
            // MET3S.1: the lead fraction is worked from the player's own two
            // weighings and recorded as a reading, as the iron fraction is.
            if let (Some(pbso4), Some(sample)) = (result.measurements.first(), sample_weighing) {
                execute(
                    file,
                    live,
                    Operation::CalculateLeadFraction {
                        balance: met::BALANCE.into(),
                        pbso4_kg: pbso4.value,
                        sample_kg: sample.value,
                    },
                    Some(step),
                )?;
            }
        }
        Step::Cupel {
            hearth_c,
            air_percent,
        } => {
            if !hearth_c.is_finite() || !air_percent.is_finite() {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let ids = ["ldore", "llitharge", "lhearth"].map(|t| new_id(file, t));
            let sample_weighing = weighing_of(file, &charge);
            execute(
                file,
                live,
                Operation::Cupel {
                    charge,
                    dore: ids[0].clone(),
                    litharge: ids[1].clone(),
                    hearth: ids[2].clone(),
                    settings: CupelSettings {
                        hearth_k: hearth_c + 273.15,
                        oxygen_ratio: air_percent / 100.0,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
            // MET3S.1: the silver fraction from the weighed bead and the
            // weighed sample, recorded as a reading.
            let bead = steps(file).iter().rev().find_map(|s| match &s.operation {
                Operation::WeighLot { lot, .. } if *lot == ids[0] => {
                    s.result.measurements.first().cloned()
                }
                _ => None,
            });
            if let (Some(bead), Some(sample)) = (bead, sample_weighing) {
                execute(
                    file,
                    live,
                    Operation::CalculateSilverFraction {
                        balance: met::BALANCE.into(),
                        bead_kg: bead.value,
                        sample_kg: sample.value,
                    },
                    Some(step),
                )?;
            }
        }
        Step::ReduceLitharge { furnace_c } => {
            if !furnace_c.is_finite() {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let litharge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let wanted = lot_kg(lab, &litharge).unwrap_or(0.0) * REDUCTION_CHARCOAL_FRACTION;
            // The bench's charcoal (the standard stock first), as much as is
            // taken for this litharge.
            let mut ids: Vec<&String> = lab
                .state()
                .lots
                .iter()
                .filter(|(_, l)| l.material == "material.charcoal")
                .map(|(id, _)| id)
                .collect();
            ids.sort_by_key(|id| (id.as_str() != met::CHARCOAL, id.as_str().to_owned()));
            let from = ids
                .into_iter()
                .find(|id| lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
                .cloned()
                .ok_or_else(|| code("no_carbon"))?;
            let available = lot_kg(lab, &from).unwrap_or(0.0);
            let fuel = new_id(file, "fuel");
            execute(
                file,
                live,
                Operation::SampleLot {
                    from,
                    to: fuel.clone(),
                    mass_kg: wanted.min(available),
                },
                Some(step),
            )?;
            let ids = ["lreduced", "lredresidue"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::ReduceLitharge {
                    litharge,
                    fuel,
                    lead: ids[0].clone(),
                    residue: ids[1].clone(),
                    settings: ReduceSettings {
                        furnace_k: furnace_c + 273.15,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
        Step::Pattinson { start_c, pot_c } => {
            if !start_c.is_finite() || !pot_c.is_finite() {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let melt = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let ids = ["lcrystal", "lenriched", "lskim"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::PattinsonStep {
                    melt,
                    crystals: ids[0].clone(),
                    enriched: ids[1].clone(),
                    skimmings: ids[2].clone(),
                    settings: PattinsonSettings {
                        start_k: start_c + 273.15,
                        pot_k: pot_c + 273.15,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
        Step::RoastCopper {
            roast_c,
            air_percent,
            hold_minutes,
        } => {
            if ![roast_c, air_percent, hold_minutes]
                .iter()
                .all(|x| x.is_finite())
            {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let calcine = new_id(file, "calcine");
            execute(
                file,
                live,
                Operation::FireCopperRoast {
                    charge,
                    calcine: calcine.clone(),
                    settings: RoastSettings {
                        temperature_k: roast_c + 273.15,
                        air_ratio: air_percent / 100.0,
                        hold_s: hold_minutes * 60.0,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &[calcine], step)?;
        }
        Step::SmeltMatte {
            iron_flux_grams,
            silica_grams,
            limestone_grams,
            hold_minutes,
        } => {
            if ![iron_flux_grams, silica_grams, limestone_grams, hold_minutes]
                .iter()
                .all(|x| x.is_finite() && **x >= 0.0)
            {
                return Err(code("input"));
            }
            let calcine = newest_lot(file, live, "calcine")?.ok_or_else(|| code("no_calcine"))?;
            // The fluxes are weighed out of the stocks and the furnace is fired;
            // a refusal leaves the bench as it was.
            let (saved_file, saved_live) = (file.experiment.clone(), live.clone());
            let result = (|| {
                let mut fluxes = Vec::new();
                for (tag, from, grams) in [
                    ("mfluxiron", cu_stock::FLUX_IRON, *iron_flux_grams),
                    ("mfluxsilica", cu_stock::FLUX_SILICA, *silica_grams),
                    ("mfluxlime", cu_stock::FLUX_LIMESTONE, *limestone_grams),
                ] {
                    if grams > 0.0 {
                        fluxes.push(take_sample(file, live, from, grams, tag, step)?);
                    }
                }
                let ids = ["matte", "mslag"].map(|t| new_id(file, t));
                execute(
                    file,
                    live,
                    Operation::FireCopperMatteFurnace {
                        calcine,
                        fluxes,
                        matte: ids[0].clone(),
                        slag: ids[1].clone(),
                        settings: MatteSettings {
                            hold_s: hold_minutes * 60.0,
                        },
                    },
                    Some(step),
                )?;
                weigh_products(file, live, &ids, step)
            })();
            if result.is_err() {
                file.experiment = saved_file;
                *live = saved_live;
            }
            result?;
        }
        Step::ConvertMatte { silica_grams } => {
            if !silica_grams.is_finite() || *silica_grams < 0.0 {
                return Err(code("input"));
            }
            let matte = newest_lot(file, live, "matte")?.ok_or_else(|| code("no_matte"))?;
            let (saved_file, saved_live) = (file.experiment.clone(), live.clone());
            let result = (|| {
                let mut fluxes = Vec::new();
                if *silica_grams > 0.0 {
                    fluxes.push(take_sample(
                        file,
                        live,
                        cu_stock::FLUX_SILICA,
                        *silica_grams,
                        "cflux",
                        step,
                    )?);
                }
                let ids = ["blister", "cslag"].map(|t| new_id(file, t));
                execute(
                    file,
                    live,
                    Operation::BlowCopperConverter {
                        matte,
                        fluxes,
                        blister: ids[0].clone(),
                        slag: ids[1].clone(),
                    },
                    Some(step),
                )?;
                weigh_products(file, live, &ids, step)
            })();
            if result.is_err() {
                file.experiment = saved_file;
                *live = saved_live;
            }
            result?;
        }
        Step::RoastZinc {
            furnace_c,
            air_percent,
            hold_hours,
        } => {
            if ![furnace_c, air_percent, hold_hours]
                .iter()
                .all(|x| x.is_finite())
            {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let product = new_id(file, "zroasted");
            execute(
                file,
                live,
                Operation::RoastZincOre {
                    charge,
                    product: product.clone(),
                    settings: ZincRoastSettings {
                        furnace_k: furnace_c + 273.15,
                        air_ratio: air_percent / 100.0,
                        hold_s: hold_hours * 3600.0,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &[product], step)?;
        }
        Step::DistilZinc {
            charge_c,
            condenser_c,
            hold_hours,
        } => {
            if ![charge_c, condenser_c, hold_hours]
                .iter()
                .all(|x| x.is_finite())
            {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let wanted = lot_kg(lab, &charge).unwrap_or(0.0) * ZINC_RETORT_CHARCOAL_FRACTION;
            let from = stock_of(lab, "material.charcoal", zn_stock::CHARCOAL)
                .ok_or_else(|| code("no_carbon"))?;
            let available = lot_kg(lab, &from).unwrap_or(0.0);
            // A refusal leaves the bench as it was (the charcoal stays).
            let (saved_file, saved_live) = (file.experiment.clone(), live.clone());
            let result = (|| {
                let fuel =
                    take_sample(file, live, &from, wanted.min(available) * 1e3, "fuel", step)?;
                let ids = ["zspelter", "zpowder", "zresidue"].map(|t| new_id(file, t));
                execute(
                    file,
                    live,
                    Operation::DistilZinc {
                        charge,
                        fuel,
                        spelter: ids[0].clone(),
                        blue_powder: ids[1].clone(),
                        residue: ids[2].clone(),
                        settings: ZincRetortSettings {
                            charge_k: charge_c + 273.15,
                            condenser_k: condenser_c + 273.15,
                            hold_s: hold_hours * 3600.0,
                        },
                    },
                    Some(step),
                )?;
                weigh_products(file, live, &ids, step)
            })();
            if result.is_err() {
                file.experiment = saved_file;
                *live = saved_live;
            }
            result?;
        }
        Step::AssayZinc => {
            let lab = lab_of(file, live)?;
            let sample = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let sample_weighing = weighing_of(file, &sample);
            let assayed = execute(
                file,
                live,
                Operation::AssayZinc {
                    sample,
                    instrument: met::BALANCE.into(),
                },
                Some(step),
            )?;
            // The zinc fraction from the two weighings, recorded as a reading.
            if let (Some(zno), Some(sample)) = (assayed.measurements.first(), sample_weighing) {
                execute(
                    file,
                    live,
                    Operation::CalculateZincFraction {
                        balance: met::BALANCE.into(),
                        zno_kg: zno.value,
                        sample_kg: sample.value,
                    },
                    Some(step),
                )?;
            }
        }
        Step::Parkes { zinc_grams } => {
            if !positive(*zinc_grams) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let bullion = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let from = stock_of(lab, "material.spelter", zn_stock::SPELTER_STOCK)
                .ok_or_else(|| code("sample_short"))?;
            let (saved_file, saved_live) = (file.experiment.clone(), live.clone());
            let result = (|| {
                let zinc = take_sample(file, live, &from, *zinc_grams, "zcharge", step)?;
                let ids = ["zcrust", "zlead"].map(|t| new_id(file, t));
                execute(
                    file,
                    live,
                    Operation::ParkesDesilver {
                        bullion,
                        zinc,
                        crust: ids[0].clone(),
                        lead: ids[1].clone(),
                    },
                    Some(step),
                )?;
                weigh_products(file, live, &ids, step)
            })();
            if result.is_err() {
                file.experiment = saved_file;
                *live = saved_live;
            }
            result?;
        }
        Step::DistilCrust => {
            let lab = lab_of(file, live)?;
            let crust = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let ids = ["zrecovered", "zrecpowder", "zbullion", "zdross"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::DistilZincCrust {
                    crust,
                    zinc: ids[0].clone(),
                    blue_powder: ids[1].clone(),
                    bullion: ids[2].clone(),
                    dross: ids[3].clone(),
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
        Step::Dezinc => {
            let lab = lab_of(file, live)?;
            let lead = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let ids = ["zrefined", "zskim"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::DezincLead {
                    lead,
                    refined: ids[0].clone(),
                    skimmings: ids[1].clone(),
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
        Step::CalcineTin {
            furnace_c,
            air_percent,
            hold_hours,
        } => {
            if ![furnace_c, air_percent, hold_hours]
                .iter()
                .all(|x| x.is_finite())
            {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let product = new_id(file, "tinroasted");
            execute(
                file,
                live,
                Operation::CalcineTinOre {
                    charge,
                    product: product.clone(),
                    settings: TinCalcineSettings {
                        furnace_k: furnace_c + 273.15,
                        air_ratio: air_percent / 100.0,
                        hold_s: hold_hours * 3600.0,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &[product], step)?;
        }
        Step::SmeltTin {
            furnace_c,
            hold_hours,
        } => {
            if ![furnace_c, hold_hours].iter().all(|x| x.is_finite()) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let wanted = lot_kg(lab, &charge).unwrap_or(0.0) * TIN_FUEL_FRACTION;
            let available = lot_kg(lab, tin_stock::CHARCOAL).unwrap_or(0.0);
            if available <= 0.0 {
                return Err(code("no_carbon"));
            }
            // A refusal leaves the bench as it was (the charcoal stays).
            let (saved_file, saved_live) = (file.experiment.clone(), live.clone());
            let result = (|| {
                let fuel = take_sample(
                    file,
                    live,
                    tin_stock::CHARCOAL,
                    wanted.min(available) * 1e3,
                    "tinfuel",
                    step,
                )?;
                let ids = ["tincrude", "tinslag"].map(|t| new_id(file, t));
                execute(
                    file,
                    live,
                    Operation::SmeltTin {
                        charge,
                        fuel,
                        metal: ids[0].clone(),
                        slag: ids[1].clone(),
                        settings: TinSmeltSettings {
                            furnace_k: furnace_c + 273.15,
                            hold_s: hold_hours * 3600.0,
                        },
                    },
                    Some(step),
                )?;
                weigh_products(file, live, &ids, step)
            })();
            if result.is_err() {
                file.experiment = saved_file;
                *live = saved_live;
            }
            result?;
        }
        Step::SmeltTinSlag {
            furnace_c,
            hold_hours,
        } => {
            if ![furnace_c, hold_hours].iter().all(|x| x.is_finite()) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let slag = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let kg = lot_kg(lab, &slag).unwrap_or(0.0);
            let stock = |id: &str, per_kg: f64| {
                let have = lot_kg(lab, id).unwrap_or(0.0);
                (have > 0.0).then(|| (id.to_owned(), (kg * per_kg).min(have) * 1e3))
            };
            let scrap = stock(tin_stock::SCRAP, TIN_SLAG_SCRAP_PER_KG);
            let lime = stock(tin_stock::LIME, TIN_SLAG_LIME_PER_KG);
            let fuel = stock(tin_stock::CHARCOAL, TIN_SLAG_FUEL_PER_KG);
            let (Some(scrap), Some(fuel)) = (scrap, fuel) else {
                return Err(code("sample_short"));
            };
            let (saved_file, saved_live) = (file.experiment.clone(), live.clone());
            let result = (|| {
                let scrap = take_sample(file, live, &scrap.0, scrap.1, "tinscrap", step)?;
                let lime = match &lime {
                    Some((id, grams)) => {
                        Some(take_sample(file, live, id, *grams, "tinlime", step)?)
                    }
                    None => None,
                };
                let fuel = take_sample(file, live, &fuel.0, fuel.1, "tinfuel", step)?;
                let ids = ["tinrough", "tinwaste"].map(|t| new_id(file, t));
                execute(
                    file,
                    live,
                    Operation::SmeltTinSlag {
                        slag,
                        scrap,
                        lime,
                        fuel,
                        metal: ids[0].clone(),
                        residue: ids[1].clone(),
                        settings: TinSmeltSettings {
                            furnace_k: furnace_c + 273.15,
                            hold_s: hold_hours * 3600.0,
                        },
                    },
                    Some(step),
                )?;
                weigh_products(file, live, &ids, step)
            })();
            if result.is_err() {
                file.experiment = saved_file;
                *live = saved_live;
            }
            result?;
        }
        Step::RefineTin { bath_c, hold_hours } => {
            if ![bath_c, hold_hours].iter().all(|x| x.is_finite()) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let crude = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let ids = ["tinrefined", "tindross"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::RefineTin {
                    crude,
                    refined: ids[0].clone(),
                    dross: ids[1].clone(),
                    settings: TinRefineSettings {
                        bath_k: bath_c + 273.15,
                        hold_s: hold_hours * 3600.0,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
        Step::CastBronze {
            melt_c,
            hold_hours,
            copper_grams,
        } => {
            if !positive(*copper_grams) || ![melt_c, hold_hours].iter().all(|x| x.is_finite()) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let tin = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let (saved_file, saved_live) = (file.experiment.clone(), live.clone());
            let result = (|| {
                let copper = take_sample(
                    file,
                    live,
                    tin_stock::COPPER,
                    *copper_grams,
                    "tincopper",
                    step,
                )?;
                let ids = ["tinbronze", "tinskim"].map(|t| new_id(file, t));
                execute(
                    file,
                    live,
                    Operation::CastBronze {
                        copper,
                        tin,
                        bronze: ids[0].clone(),
                        skimmings: ids[1].clone(),
                        settings: BronzeSettings {
                            melt_k: melt_c + 273.15,
                            hold_s: hold_hours * 3600.0,
                        },
                    },
                    Some(step),
                )?;
                weigh_products(file, live, &ids, step)
            })();
            if result.is_err() {
                file.experiment = saved_file;
                *live = saved_live;
            }
            result?;
        }
        Step::DipTinplate { bath_c, hold_hours } => {
            if ![bath_c, hold_hours].iter().all(|x| x.is_finite()) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let pot = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            // The whole of the black plate and of the pickle stands in the bench's stock.
            let plate_grams = lot_kg(lab, tin_stock::BLACK_PLATE).unwrap_or(0.0) * 1e3;
            let pickle_grams = lot_kg(lab, tin_stock::PICKLE).unwrap_or(0.0) * 1e3;
            if plate_grams <= 0.0 || pickle_grams <= 0.0 {
                return Err(code("sample_short"));
            }
            let (saved_file, saved_live) = (file.experiment.clone(), live.clone());
            let result = (|| {
                let plate = take_sample(
                    file,
                    live,
                    tin_stock::BLACK_PLATE,
                    plate_grams,
                    "tinblack",
                    step,
                )?;
                let pickle = take_sample(
                    file,
                    live,
                    tin_stock::PICKLE,
                    pickle_grams,
                    "tinpickle",
                    step,
                )?;
                let ids = ["tinplate", "tinpot", "tinliquor"].map(|t| new_id(file, t));
                execute(
                    file,
                    live,
                    Operation::DipTinplate {
                        plate,
                        pickle,
                        tin: pot.clone(),
                        tinplate: ids[0].clone(),
                        liquor: ids[2].clone(),
                        settings: TinplateSettings {
                            bath_k: bath_c + 273.15,
                            hold_s: hold_hours * 3600.0,
                        },
                    },
                    Some(step),
                )?;
                // The tin left in the pot stays in the sampled container: weigh it too.
                weigh_products(file, live, &[ids[0].clone(), pot, ids[2].clone()], step)
            })();
            if result.is_err() {
                file.experiment = saved_file;
                *live = saved_live;
            }
            result?;
        }
        Step::AssayTin => {
            let lab = lab_of(file, live)?;
            let sample = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let sample_weighing = weighing_of(file, &sample);
            let assayed = execute(
                file,
                live,
                Operation::AssayTin {
                    sample,
                    instrument: met::BALANCE.into(),
                },
                Some(step),
            )?;
            if let (Some(sno2), Some(sample)) = (assayed.measurements.first(), sample_weighing) {
                execute(
                    file,
                    live,
                    Operation::CalculateTinFraction {
                        balance: met::BALANCE.into(),
                        sno2_kg: sno2.value,
                        sample_kg: sample.value,
                    },
                    Some(step),
                )?;
            }
        }
        Step::RoastCinnabar {
            furnace_c,
            condenser_c,
            air_percent,
            hold_hours,
        } => {
            if ![furnace_c, condenser_c, air_percent, hold_hours]
                .iter()
                .all(|x| x.is_finite())
            {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let charge = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let ids = ["hgquick", "hgsoot", "hgburnt"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::RoastCinnabar {
                    charge,
                    quicksilver: ids[0].clone(),
                    soot: ids[1].clone(),
                    residue: ids[2].clone(),
                    settings: MercuryRoastSettings {
                        furnace_k: furnace_c + 273.15,
                        condenser_k: condenser_c + 273.15,
                        air_ratio: air_percent / 100.0,
                        hold_s: hold_hours * 3600.0,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
        Step::AssayMercury => {
            let lab = lab_of(file, live)?;
            let sample = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let sample_weighing = weighing_of(file, &sample);
            let assayed = execute(
                file,
                live,
                Operation::AssayMercury {
                    sample,
                    instrument: met::BALANCE.into(),
                },
                Some(step),
            )?;
            if let (Some(hg), Some(sample)) = (assayed.measurements.first(), sample_weighing) {
                execute(
                    file,
                    live,
                    Operation::CalculateMercuryFraction {
                        balance: met::BALANCE.into(),
                        hg_kg: hg.value,
                        sample_kg: sample.value,
                    },
                    Some(step),
                )?;
            }
        }
        Step::GrindEthiops { sulfur_grams } => {
            if !positive(*sulfur_grams) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let mercury = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let (saved_file, saved_live) = (file.experiment.clone(), live.clone());
            let result = (|| {
                let sulfur = take_sample(
                    file,
                    live,
                    hg_stock::SULFUR,
                    *sulfur_grams,
                    "hgsulfur",
                    step,
                )?;
                let ethiops = new_id(file, "hgethiops");
                execute(
                    file,
                    live,
                    Operation::GrindEthiops {
                        mercury,
                        sulfur,
                        ethiops: ethiops.clone(),
                    },
                    Some(step),
                )?;
                weigh_products(file, live, &[ethiops], step)
            })();
            if result.is_err() {
                file.experiment = saved_file;
                *live = saved_live;
            }
            result?;
        }
        Step::PatioHeap {
            days,
            temperature_c,
            salt_percent,
            vitriol_percent,
            mercury_ratio,
        } => {
            if ![
                days,
                temperature_c,
                salt_percent,
                vitriol_percent,
                mercury_ratio,
            ]
            .iter()
            .all(|x| x.is_finite())
            {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let ore = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let ids = ["patioamalgam", "patioquick", "patiotailings"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::PatioHeap {
                    ore,
                    salt: patio_stock::SALT.into(),
                    vitriol: patio_stock::VITRIOL.into(),
                    mercury: patio_stock::QUICKSILVER_STOCK.into(),
                    amalgam: ids[0].clone(),
                    quicksilver: ids[1].clone(),
                    tailings: ids[2].clone(),
                    settings: BenchHeapSettings {
                        days: *days,
                        temperature_k: temperature_c + 273.15,
                        salt_share: salt_percent / 100.0,
                        vitriol_share: vitriol_percent / 100.0,
                        mercury_per_silver: *mercury_ratio,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
        Step::DistilAmalgam { retort_c } => {
            if !retort_c.is_finite() {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let amalgam = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let ids = ["patiodistilled", "patiosilver"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::DistilAmalgam {
                    amalgam,
                    quicksilver: ids[0].clone(),
                    silver: ids[1].clone(),
                    settings: DistilSettings {
                        retort_k: retort_c + 273.15,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
        Step::SublimeVermilion {
            retort_c,
            hold_hours,
        } => {
            if ![retort_c, hold_hours].iter().all(|x| x.is_finite()) {
                return Err(code("input"));
            }
            let lab = lab_of(file, live)?;
            let ethiops = weighed(file, lab).ok_or_else(|| code("sample_short"))?;
            let ids = ["hgvermilion", "hgquick", "hgresidue"].map(|t| new_id(file, t));
            execute(
                file,
                live,
                Operation::SublimeVermilion {
                    ethiops,
                    vermilion: ids[0].clone(),
                    quicksilver: ids[1].clone(),
                    residue: ids[2].clone(),
                    settings: SublimeSettings {
                        retort_k: retort_c + 273.15,
                        hold_s: hold_hours * 3600.0,
                    },
                },
                Some(step),
            )?;
            weigh_products(file, live, &ids, step)?;
        }
    }
    Ok(())
}

/// MET4S: a lot of `material` on the bench to take from, the zinc bench's own
/// stock first.
fn stock_of(lab: &Lab, material: &str, preferred: &str) -> Option<String> {
    let mut ids: Vec<&String> = lab
        .state()
        .lots
        .iter()
        .filter(|(_, l)| l.material == material)
        .map(|(id, _)| id)
        .collect();
    ids.sort_by_key(|id| (id.as_str() != preferred, id.as_str().to_owned()));
    ids.into_iter()
        .find(|id| lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
        .cloned()
}

use chemifacta_lab::copper as cu_stock;
use chemifacta_lab::mercury as hg_stock;
use chemifacta_lab::patio as patio_stock;
use chemifacta_lab::tin as tin_stock;
use chemifacta_lab::zinc as zn_stock;

/// The newest lot of `tag` still on the bench (a product of the run before).
fn newest_lot(
    file: &mut MetallurgyFile,
    live: &mut Option<Lab>,
    tag: &str,
) -> Result<Option<String>, Fail> {
    let lab = lab_of(file, live)?;
    Ok(steps(file)
        .iter()
        .rev()
        .find_map(|s| match &s.operation {
            Operation::FireCopperRoast { calcine: id, .. } if tag == "calcine" => Some(id),
            Operation::FireCopperMatteFurnace { matte: id, .. } if tag == "matte" => Some(id),
            _ => None,
        })
        .filter(|id| lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
        .cloned())
}

/// A sample of `grams` of a stock into a new container named by `tag`.
fn take_sample(
    file: &mut MetallurgyFile,
    live: &mut Option<Lab>,
    from: &str,
    grams: f64,
    tag: &str,
    step: &Step,
) -> Result<String, Fail> {
    let lab = lab_of(file, live)?;
    let available = lot_kg(lab, from).ok_or_else(|| code("sample_short"))?;
    let kg = grams * 1e-3;
    if kg > available * (1.0 + 1e-9) {
        return Err(code("sample_short"));
    }
    let to = new_id(file, tag);
    execute(
        file,
        live,
        Operation::SampleLot {
            from: from.into(),
            to: to.clone(),
            mass_kg: kg.min(available),
        },
        Some(step),
    )?;
    Ok(to)
}

/// MET3S: the products of a lead or silver operation that exist are weighed
/// on the balance (an absent one, such as no skimmings, is skipped).
fn weigh_products(
    file: &mut MetallurgyFile,
    live: &mut Option<Lab>,
    ids: &[String],
    step: &Step,
) -> Result<(), Fail> {
    for id in ids {
        if lot_kg(lab_of(file, live)?, id).is_some_and(|kg| kg > 0.0) {
            execute(
                file,
                live,
                Operation::WeighLot {
                    lot: id.clone(),
                    instrument: met::BALANCE.into(),
                },
                Some(step),
            )?;
        }
    }
    Ok(())
}

/// The lot a weighed sample was taken from.
fn source_of(file: &MetallurgyFile, sample: &str) -> Option<String> {
    steps(file).iter().find_map(|s| match &s.operation {
        Operation::SampleLot { from, to, .. } if to == sample => Some(from.clone()),
        _ => None,
    })
}

/// MET3S: the lead of an assay, as a mass fraction, from the player's own
/// readings: the lead in the weighed lead sulfate over the weighed sample.
fn lead_fraction(pbso4_kg: f64, sample_kg: f64) -> Option<f64> {
    let e = elements();
    let pb = chemifacta_core::metallurgy::lot::species_molar_mass_formula("Pb", e).ok()?;
    let sulfate = chemifacta_core::metallurgy::lot::species_molar_mass_formula("PbSO4", e).ok()?;
    (sample_kg > 0.0 && pbso4_kg.is_finite()).then(|| pbso4_kg * pb / sulfate / sample_kg)
}

/// The assays of lead the player has made, newest first: the lot the sample
/// was taken from, and the readings.
fn lead_assays(file: &MetallurgyFile) -> Vec<(String, Measurement, Measurement)> {
    let mut found = Vec::new();
    for s in steps(file).iter().rev() {
        let Operation::AssayLead { sample, .. } = &s.operation else {
            continue;
        };
        let (Some(pbso4), Some(weighed)) = (
            s.result.measurements.first().cloned(),
            weighing_of(file, sample),
        ) else {
            continue;
        };
        found.push((source_of(file, sample).unwrap_or_default(), weighed, pbso4));
    }
    found
}

/// The lead fraction the player's latest assay of a sample of lot `lot` gave.
fn assayed_lead_fraction(file: &MetallurgyFile, lot: &str) -> Option<f64> {
    lead_assays(file)
        .into_iter()
        .find(|(from, _, _)| from == lot)
        .and_then(|(_, sample, pbso4)| lead_fraction(pbso4.value, sample.value))
}

/// MET3S-2.1: the latest 灰吹き of a sample of the player's own lead furnace bullion
/// (`met-lbullion-*`), as the silver of the raw lead: the weighed bead over the weighed sample.
fn silver_assay_value(file: &MetallurgyFile) -> Value {
    for s in steps(file).iter().rev() {
        let Operation::Cupel { charge, dore, .. } = &s.operation else {
            continue;
        };
        let from_bullion =
            source_of(file, charge).is_some_and(|from| from.starts_with("met-lbullion-"));
        if !from_bullion {
            continue;
        }
        let bead = steps(file).iter().rev().find_map(|t| match &t.operation {
            Operation::WeighLot { lot, .. } if lot == dore => {
                t.result.measurements.first().cloned()
            }
            _ => None,
        });
        if let (Some(bead), Some(sample)) = (bead, weighing_of(file, charge))
            && sample.value > 0.0
            && bead.value.is_finite()
        {
            let fraction = bead.value / sample.value;
            return json!({"found": true, "percent": fraction * 100.0, "silver_g_per_t": fraction * 1.0e6});
        }
    }
    json!({"found": false})
}

fn reading(m: &Measurement) -> Value {
    json!({"value": m.value, "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error, "resolution": m.resolution})
}

fn evaluation(result: &StepResult) -> Option<&MetallurgyEvaluation> {
    result.warnings.iter().find_map(|w| match w {
        Warning::Metallurgy(e) => Some(&**e),
        _ => None,
    })
}

fn gas_litres(lot: &Lot) -> Option<f64> {
    let mut mol = 0.0;
    let mut any = false;
    for c in &lot.components {
        match c {
            Component::Phase { species, mol: n } if species.is_gas() => {
                mol += n;
                any = true;
            }
            Component::Chemical { phase, mol: n, .. } if phase == "g" => {
                mol += n;
                any = true;
            }
            Component::Phase { .. } | Component::Chemical { .. } => {}
            Component::Matrix { .. } | Component::Unresolved { .. } => return None,
        }
    }
    any.then_some(mol * MOLAR_VOLUME_L)
}

/// The latest furnace or retort run: its products (container tag, material
/// record, the balance reading of each, a gas's volume) and its notes.
fn last_run(file: &MetallurgyFile) -> Value {
    let all = steps(file);
    let Some(at) = all.iter().rposition(|s| {
        matches!(
            s.operation,
            Operation::FireCrucible { .. }
                | Operation::CarbonizeInRetort { .. }
                | Operation::FireLeadFurnace { .. }
                | Operation::Cupel { .. }
                | Operation::ReduceLitharge { .. }
                | Operation::PattinsonStep { .. }
                | Operation::FireCopperRoast { .. }
                | Operation::FireCopperMatteFurnace { .. }
                | Operation::BlowCopperConverter { .. }
                | Operation::RoastZincOre { .. }
                | Operation::DistilZinc { .. }
                | Operation::ParkesDesilver { .. }
                | Operation::DistilZincCrust { .. }
                | Operation::DezincLead { .. }
                | Operation::CalcineTinOre { .. }
                | Operation::SmeltTin { .. }
                | Operation::SmeltTinSlag { .. }
                | Operation::RefineTin { .. }
                | Operation::CastBronze { .. }
                | Operation::DipTinplate { .. }
                | Operation::RoastCinnabar { .. }
                | Operation::GrindEthiops { .. }
                | Operation::SublimeVermilion { .. }
                | Operation::PatioHeap { .. }
                | Operation::DistilAmalgam { .. }
        )
    }) else {
        return Value::Null;
    };
    let weighed = |id: &str| {
        all[at + 1..].iter().find_map(|s| match &s.operation {
            Operation::WeighLot { lot, .. } if lot == id => {
                s.result.measurements.first().map(reading)
            }
            _ => None,
        })
    };
    // MET1c-2: what was seen of a solid product when it was weighed.
    let seen = |id: &str| {
        all[at + 1..].iter().find_map(|s| match &s.operation {
            Operation::WeighLot { lot, .. } if lot == id => {
                s.result.observations.iter().find_map(|o| match &o.kind {
                    chemifacta_lab::ObservationKind::LotAppearance { color, magnetic } => {
                        Some(json!({"color": color, "magnetic": magnetic}))
                    }
                    _ => None,
                })
            }
            _ => None,
        })
    };
    let step = &all[at];
    match (&step.operation, evaluation(&step.result)) {
        (
            Operation::FireCrucible {
                product,
                pack_residue,
                ..
            },
            Some(MetallurgyEvaluation::Furnace { result, .. }),
        ) => {
            let mut products = vec![
                json!({"tag": "product", "material": result.product.material,
                "reading": weighed(product), "appearance": seen(product)}),
            ];
            if let (Some(id), Some(lot)) = (pack_residue, &result.pack_residue) {
                products.push(json!({"tag": "residue", "material": lot.material,
                    "reading": weighed(id), "appearance": seen(id)}));
            }
            json!({"kind": "furnace", "products": products})
        }
        (
            Operation::CarbonizeInRetort {
                coke,
                tar,
                liquor,
                gas,
                ..
            },
            Some(MetallurgyEvaluation::Retort { result, .. }),
        ) => {
            let products: Vec<Value> = [
                ("coke", coke, &result.coke),
                ("tar", tar, &result.tar_and_loss),
                ("liquor", liquor, &result.liquor),
                ("gas", gas, &result.gas),
            ]
            .into_iter()
            .map(|(tag, id, lot)| {
                json!({"tag": tag, "material": lot.material, "reading": weighed(id),
                    "appearance": seen(id),
                    "litres": if tag == "gas" { gas_litres(lot) } else { None }})
            })
            .collect();
            let branch = match result.fit.as_ref().map(|f| f.branch) {
                Some(Branch::Assay500) => "assay500",
                Some(Branch::Pilot900) => "pilot900",
                Some(Branch::Wood) => "wood",
                None => "tp140",
            };
            // 500 ℃: the regression's standard error of each yield, g.
            let errors: Vec<Value> = result
                .fit
                .iter()
                .filter(|f| f.branch == Branch::Assay500)
                .flat_map(|f| &f.residuals)
                .filter_map(|r| {
                    let tag = match r.label.as_str() {
                        "char (maf), RI 7561" => "coke",
                        "tar plus light oil, RI 7561" => "tar",
                        "liquor (water of decomposition), RI 7561" => "liquor",
                        "gas plus H2S, RI 7561" => "gas",
                        _ => return None,
                    };
                    Some(json!({"tag": tag, "grams": r.sigma * 1e3}))
                })
                .collect();
            json!({"kind": "retort", "products": products, "branch": branch,
                "standard_errors": errors})
        }
        // MET3S: the lead and silver benches' runs. A product shows by the
        // role of its container (its tag) and the balance's reading only.
        (
            Operation::FireLeadFurnace {
                charge,
                bullion,
                residue,
                dust,
                ..
            },
            Some(MetallurgyEvaluation::LeadFurnace { result, .. }),
        ) => {
            let products = role_products(
                &[
                    ("lbullion", bullion),
                    ("lresidue", residue),
                    ("ldust", dust),
                ],
                &weighed,
            );
            let eq = so2_equilibrium().ok();
            let reactions: Vec<Value> = [
                ("a", result.react.verdict_a, lead::Reaction::LeadOxideAndSulfide),
                ("b", result.react.verdict_b, lead::Reaction::LeadSulfateAndSulfide),
            ]
            .into_iter()
            .filter_map(|(id, verdict, reaction)| {
                let verdict = verdict?;
                Some(json!({"id": id, "runs": verdict == lead::Verdict::Runs,
                    "equilibrium_bar": eq.and_then(|e| e.pressure_bar(reaction, result.settings.react_k).ok())}))
            })
            .collect();
            // 鉛の回収: only from the player's own assays of the ore and of the bullion.
            let recovery = (|| {
                let ore = assayed_lead_fraction(file, &source_of(file, charge)?)?;
                let made = assayed_lead_fraction(file, bullion)?;
                let m_charge = weighing_of(file, charge)?.value;
                let m_bullion = all[at + 1..].iter().find_map(|s| match &s.operation {
                    Operation::WeighLot { lot, .. } if lot == bullion => {
                        s.result.measurements.first().map(|m| m.value)
                    }
                    _ => None,
                })?;
                (ore > 0.0 && m_charge > 0.0).then(|| m_bullion * made / (m_charge * ore) * 100.0)
            })();
            json!({"kind": "lead_furnace", "products": products,
                "so2_litres": (result.roast.so2_out_mol + result.react.so2_out_mol) * MOLAR_VOLUME_L,
                "react_c": result.settings.react_k - 273.15,
                "furnace_so2_bar": result.settings.so2_bar,
                "reactions": reactions, "recovery_percent": recovery})
        }
        (
            Operation::Cupel {
                charge,
                dore,
                litharge,
                hearth,
                ..
            },
            Some(MetallurgyEvaluation::Cupellation { .. }),
        ) => {
            let products = role_products(
                &[
                    ("ldore", dore),
                    ("llitharge", litharge),
                    ("lhearth", hearth),
                ],
                &weighed,
            );
            // 銀の割合: the bead's weight over the sample's, the player's own reading.
            let bead = weighed(dore);
            let sample = weighing_of(file, charge);
            let percent = match (&bead, &sample) {
                (Some(b), Some(m)) if m.value > 0.0 => {
                    b["value"].as_f64().map(|v| v / m.value * 100.0)
                }
                _ => None,
            };
            json!({"kind": "cupel", "products": products, "silver_percent": percent})
        }
        (
            Operation::ReduceLitharge { lead, residue, .. },
            Some(MetallurgyEvaluation::LithargeReduction { .. }),
        ) => json!({"kind": "reduce", "products":
            role_products(&[("lreduced", lead), ("lredresidue", residue)], &weighed)}),
        (
            Operation::PattinsonStep {
                crystals,
                enriched,
                skimmings,
                ..
            },
            Some(MetallurgyEvaluation::Pattinson { .. }),
        ) => json!({"kind": "pattinson", "products": role_products(&[
            ("lcrystal", crystals), ("lenriched", enriched), ("lskim", skimmings)], &weighed)}),
        // MET2S-1: the copper sulfide route's runs. A product shows by the role
        // of its container and the balance's reading only; the furnace gas is
        // not shown as an amount (nothing here names a composition).
        (
            Operation::FireCopperRoast { calcine, .. },
            Some(MetallurgyEvaluation::CopperRoast { .. }),
        ) => json!({"kind": "copper_roast",
            "products": role_products(&[("calcine", calcine)], &weighed)}),
        (
            Operation::FireCopperMatteFurnace { matte, slag, .. },
            Some(MetallurgyEvaluation::CopperMatte { .. }),
        ) => json!({"kind": "copper_matte",
            "products": role_products(&[("matte", matte), ("mslag", slag)], &weighed)}),
        (
            Operation::BlowCopperConverter { blister, slag, .. },
            Some(MetallurgyEvaluation::CopperConverter { .. }),
        ) => json!({"kind": "copper_converter",
            "products": role_products(&[("blister", blister), ("cslag", slag)], &weighed)}),
        // MET4S: the zinc and Parkes runs, by role and balance reading only.
        (Operation::RoastZincOre { product, .. }, _) => json!({"kind": "zinc",
            "products": role_products(&[("zroasted", product)], &weighed)}),
        (
            Operation::DistilZinc {
                spelter,
                blue_powder,
                residue,
                ..
            },
            _,
        ) => json!({"kind": "zinc", "products": role_products(&[
            ("zspelter", spelter), ("zpowder", blue_powder), ("zresidue", residue)], &weighed)}),
        (Operation::ParkesDesilver { crust, lead, .. }, _) => json!({"kind": "zinc",
            "products": role_products(&[("zcrust", crust), ("zlead", lead)], &weighed)}),
        (
            Operation::DistilZincCrust {
                zinc,
                blue_powder,
                bullion,
                dross,
                ..
            },
            _,
        ) => json!({"kind": "zinc", "products": role_products(&[
            ("zrecovered", zinc), ("zrecpowder", blue_powder),
            ("zbullion", bullion), ("zdross", dross)], &weighed)}),
        (
            Operation::DezincLead {
                refined, skimmings, ..
            },
            _,
        ) => json!({"kind": "zinc",
            "products": role_products(&[("zrefined", refined), ("zskim", skimmings)], &weighed)}),
        // MET5S: the tin and mercury runs, by role and balance reading only.
        (Operation::CalcineTinOre { product, .. }, _) => json!({"kind": "tin",
            "products": role_products(&[("tinroasted", product)], &weighed)}),
        (Operation::SmeltTin { metal, slag, .. }, _) => json!({"kind": "tin",
            "products": role_products(&[("tincrude", metal), ("tinslag", slag)], &weighed)}),
        (Operation::SmeltTinSlag { metal, residue, .. }, _) => {
            json!({"kind": "tin", "products": role_products(&[
            ("tinrough", metal), ("tinwaste", residue)], &weighed)})
        }
        (Operation::RefineTin { refined, dross, .. }, _) => {
            json!({"kind": "tin", "products": role_products(&[
            ("tinrefined", refined), ("tindross", dross)], &weighed)})
        }
        (
            Operation::CastBronze {
                bronze, skimmings, ..
            },
            _,
        ) => json!({"kind": "tin", "products": role_products(&[
            ("tinbronze", bronze), ("tinskim", skimmings)], &weighed)}),
        (
            Operation::DipTinplate {
                tinplate, liquor, ..
            },
            _,
        ) => json!({"kind": "tin", "products": role_products(&[
            ("tinplate", tinplate), ("tinliquor", liquor)], &weighed)}),
        (
            Operation::RoastCinnabar {
                quicksilver,
                soot,
                residue,
                ..
            },
            _,
        ) => json!({"kind": "mercury", "products": role_products(&[
            ("hgquick", quicksilver), ("hgsoot", soot), ("hgburnt", residue)], &weighed)}),
        (Operation::GrindEthiops { ethiops, .. }, _) => json!({"kind": "mercury",
            "products": role_products(&[("hgethiops", ethiops)], &weighed)}),
        (
            Operation::SublimeVermilion {
                vermilion,
                quicksilver,
                residue,
                ..
            },
            _,
        ) => json!({"kind": "mercury", "products": role_products(&[
            ("hgvermilion", vermilion), ("hgquick", quicksilver), ("hgresidue", residue)], &weighed)}),
        (
            Operation::PatioHeap {
                amalgam,
                quicksilver,
                tailings,
                ..
            },
            _,
        ) => json!({"kind": "mercury", "products": role_products(&[
            ("patioamalgam", amalgam), ("patioquick", quicksilver), ("patiotailings", tailings)], &weighed)}),
        (
            Operation::DistilAmalgam {
                quicksilver,
                silver,
                ..
            },
            _,
        ) => json!({"kind": "mercury", "products": role_products(&[
            ("patiodistilled", quicksilver), ("patiosilver", silver)], &weighed)}),
        _ => Value::Null,
    }
}

/// MET5S: the newest tin assay as the player's readings. The class of a bronze comes from the
/// player's own tin fraction, not from the model result.
fn tin_assay_view(file: &MetallurgyFile) -> Value {
    let all = steps(file);
    let Some(at) = all
        .iter()
        .rposition(|s| matches!(s.operation, Operation::CalculateTinFraction { .. }))
    else {
        return Value::Null;
    };
    let Some(m) = all[at].result.measurements.first() else {
        return Value::Null;
    };
    // The sample of that assay and the lot it was taken from.
    let source = all[..at].iter().rev().find_map(|s| match &s.operation {
        Operation::AssayTin { sample, .. } => Some(sample.clone()),
        _ => None,
    });
    let from = source.and_then(|id| source_of(file, &id));
    let is_bronze = from.is_some_and(|from| {
        all.iter().any(
            |s| matches!(&s.operation, Operation::CastBronze { bronze, .. } if *bronze == from),
        )
    });
    let class = if is_bronze {
        TinValues::bundled()
            .ok()
            .map(|v| BronzeClass::of(m.value, &v.bronze).key())
    } else {
        None
    };
    json!({"fraction_percent": m.value * 100.0, "bronze_class": class})
}

/// MET5S: the newest mercury assay as the player's readings.
fn mercury_assay_view(file: &MetallurgyFile) -> Value {
    steps(file)
        .iter()
        .rev()
        .find_map(|s| match &s.operation {
            Operation::CalculateMercuryFraction { .. } => s.result.measurements.first(),
            _ => None,
        })
        .map(|m| json!({"fraction_percent": m.value * 100.0}))
        .unwrap_or(Value::Null)
}

/// MET4S: the newest zinc assay as the player's readings.
fn zinc_assay_view(file: &MetallurgyFile) -> Value {
    steps(file)
        .iter()
        .rev()
        .find_map(|s| match &s.operation {
            Operation::CalculateZincFraction { .. } => s.result.measurements.first(),
            _ => None,
        })
        .map(|m| json!({"fraction_percent": m.value * 100.0}))
        .unwrap_or(Value::Null)
}

/// The products of a lead or silver run that were weighed (those that exist).
fn role_products(roles: &[(&str, &String)], weighed: &dyn Fn(&str) -> Option<Value>) -> Vec<Value> {
    roles
        .iter()
        .filter_map(|(tag, id)| {
            let reading = weighed(id)?;
            Some(json!({"tag": tag, "material": Value::Null, "reading": reading}))
        })
        .collect()
}

/// MET3S 「鉛の分析」: the newest assay of lead as the player's readings.
fn lead_assay_view(file: &MetallurgyFile) -> Value {
    lead_assays(file)
        .into_iter()
        .next()
        .map(|(_, sample, pbso4)| {
            json!({"fraction_percent": lead_fraction(pbso4.value, sample.value).map(|f| f * 100.0),
                "pbso4": reading(&pbso4), "sample": reading(&sample)})
        })
        .unwrap_or(Value::Null)
}

fn assay_view(file: &MetallurgyFile) -> Value {
    let Some(a) = assay(file) else {
        return Value::Null;
    };
    json!({
        "set": a.set,
        "liquid": a.liquid.as_ref().map(|l| if *l == a.glass.beaker { "beaker" } else { "filtrate" }),
        "paper": a.paper.as_ref().map(|p| if *p == a.glass.residue_paper { "residue" } else { "precipitate" }),
        "filtrations": a.filtrations,
        "ammonia_ml": a.ammonia_ml,
        "washed": a.washed,
        "ignited": a.ignited,
        "residue": a.residue.as_ref().map(reading),
        "sample": weighing_of(file, &a.sample).as_ref().map(reading),
        "iron": a.iron.as_ref().map(reading),
        "blank_test": crate::blank_view::blank_after(
            steps(file),
            |o| matches!(o, Operation::CalculateIronFraction { .. }),
            reading,
        ),
    })
}

/// The bench for the panel: lots (container ID, tag, ledger material; a
/// land sample's material is withheld), the weighed sample, the latest run
/// and the assay. No amounts of matter other than the player's weighings.
fn public_state(file: &MetallurgyFile, lab: Option<&Lab>) -> Value {
    let Some(lab) = lab else {
        return json!({"ok": true, "bench": null, "last_run": null, "assay": null,
            "lead_assay": null, "zinc_assay": null, "tin_assay": null, "mercury_assay": null,
            "sets_left": met::ASSAY_SETS, "claim": file.claim});
    };
    let state = lab.state();
    let lots: Vec<Value> = state
        .lots
        .iter()
        .filter(|(id, _)| lot_kg(lab, id).is_some_and(|kg| kg > 0.0))
        .map(|(id, lot)| {
            let tag = tag_of(id);
            json!({"id": id, "tag": tag, "kg": lot_kg(lab, id),
                "material": if tag == "field" { Value::Null } else { json!(lot.material) }})
        })
        .collect();
    let sample = weighed(file, lab);
    json!({"ok": true,
        "bench": {"elapsed_s": state.elapsed_s, "lots": lots},
        "weighed": sample.as_ref().map(|id| json!({"id": id,
            "reading": weighing_of(file, id).as_ref().map(reading)})),
        "last_run": last_run(file),
        "assay": assay_view(file),
        "lead_assay": lead_assay_view(file),
        "zinc_assay": zinc_assay_view(file),
        "tin_assay": tin_assay_view(file),
        "mercury_assay": mercury_assay_view(file),
        "sets_left": met::ASSAY_SETS.saturating_sub(used_sets(file).len()),
        "claim": file.claim,
        "ammonia_left_ml": ammonia_left(file) * 1e6,
    })
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    if input.len() > 64 * 1024 {
        return Err(code("input"));
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| code("input"))?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(code("input"));
    }
    Ok(steps)
}

/// Carry out `steps` on a copy of the file (bench replayed): the export
/// before and after each step.
fn work_on(mut file: MetallurgyFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live = None;
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

impl MetallurgySession {
    fn state_value(&self) -> Value {
        public_state(&self.file, self.live_lab.as_ref())
    }
    /// Make sure the bench exists (a fresh panel bench on first use).
    fn ensure(&mut self) -> Result<(), Fail> {
        lab_of(&mut self.file, &mut self.live_lab).map(|_| ())
    }
}

/// MET1d-3 (Q2 b): the woods the panel's retort has carbonized
/// (`wood:<sample>`, the USGS sample of the wood branch), for the location
/// comparison's charcoal.
fn carbonized_woods(file: &MetallurgyFile) -> std::collections::BTreeSet<String> {
    steps(file)
        .iter()
        .filter_map(|s| match (&s.operation, evaluation(&s.result)) {
            (
                Operation::CarbonizeInRetort { .. },
                Some(MetallurgyEvaluation::Retort { result, .. }),
            ) if result
                .fit
                .as_ref()
                .is_some_and(|f| f.branch == Branch::Wood) =>
            {
                result.entry.split(':').next().map(|w| format!("wood:{w}"))
            }
            _ => None,
        })
        .collect()
}

#[godot_api]
impl MetallurgySession {
    /// MET3S-2.1: the silver of the raw lead the player last cupelled from the bullion of their own
    /// lead furnace: `found`, `percent` and `silver_g_per_t`, from the bead's weighing over the
    /// sample's (the player's own readings). The location comparison of silver bullion uses it.
    #[func]
    fn silver_assay(&self) -> VarDictionary {
        dictionary(silver_assay_value(&self.file))
    }

    /// MET1d-3: `carbonized_woods` of this panel's record.
    #[func]
    fn carbonized_samples(&self) -> PackedStringArray {
        carbonized_woods(&self.file)
            .iter()
            .map(|s| GString::from(s.as_str()))
            .collect()
    }
    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    /// The bench's lot containers (a fresh bench is made on first use).
    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
    }

    /// RT1: carry out `steps_json` (an array of steps) on a copy of the bench:
    /// `{"before", "stages"}` (one export per step) for the research queue,
    /// or the first refusal. The bench itself is unchanged.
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

    /// MET1c-2: `work_now` for an estimate, off the main thread: a ticket for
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

    /// `pending` until the estimate's steps are done; then what `work_now`
    /// returns (once).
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

    /// 「調査の試料を受け取る」: survey `survey_id` of `world` (a land sample
    /// whose report has arrived) is put on the bench as 「地面の試料」.
    /// Refusals: `not_reported`, `already_received`, `water`, `unsupported`.
    #[func]
    fn receive_survey_sample(
        &mut self,
        mut world: Gd<crate::world_session::WorldSession>,
        survey_id: i64,
    ) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(survey_id).map_err(|_| code("not_reported"))?;
            let lot = world.bind().bench_sample_lot(id).map_err(code)?;
            self.ensure()?;
            let to = new_id(&self.file, "field");
            execute(
                &mut self.file,
                &mut self.live_lab,
                Operation::ReceiveLot {
                    to: to.clone(),
                    lot,
                },
                None,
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
            let lot = economy
                .bind()
                .remote_sample_lot(region, survey_id)
                .map_err(code)?;
            self.ensure()?;
            let to = new_id(&self.file, "field");
            execute(
                &mut self.file,
                &mut self.live_lab,
                Operation::ReceiveLot {
                    to: to.clone(),
                    lot,
                },
                None,
            )?;
            economy
                .bind_mut()
                .mark_remote_sample_transferred(region, survey_id)?;
            let mut out = self.state_value();
            out["lot"] = json!(to);
            Ok(out)
        })())
    }

    /// 「試料を量り取る」 from the warehouse: `grams` of the warehouse lot `key`
    /// (`mine:<id>` or `cinder`) of region `region` go to the bench (they
    /// leave the regional account here). Returns the new lot container
    /// (`lot`); the weighing itself is the following research work.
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
                return Err(code("input"));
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
                    None,
                ) {
                    Ok(_) => Ok(()),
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
                    code("sample_short")
                } else {
                    Fail::Other(m)
                }
            })?;
            let mut out = self.state_value();
            out["lot"] = json!(to);
            Ok(out)
        })())
    }

    /// 「鉄の割合を計算する」 from the assay's own weighings (the ignited
    /// residue and the weighed sample). Immediate: no bench time.
    #[func]
    fn calculate_iron(&mut self) -> VarDictionary {
        respond((|| {
            self.ensure()?;
            run_step(&mut self.file, &mut self.live_lab, &Step::Calculate)?;
            Ok(self.state_value())
        })())
    }

    /// MET1c-2: the notebook claim of the 「研究ノート」 column (0: none).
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

    /// The notebook is accepted for the panels' common call; the bench keeps
    /// no notebook references.
    #[func]
    fn restore_json(
        &mut self,
        input: GString,
        _notebook: Gd<crate::notebook_session::NotebookSession>,
    ) -> VarDictionary {
        respond((|| {
            let input = input.to_string();
            if input.len() > 8 * 1024 * 1024 {
                return Err(Fail::Other("metallurgy archive too large".into()));
            }
            let file: MetallurgyFile = serde_json::from_str(&input).map_err(reason)?;
            if file.serial > i64::MAX as u64 {
                return Err(Fail::Other("invalid metallurgy archive".into()));
            }
            let live = file
                .experiment
                .as_ref()
                .map(Lab::replay)
                .transpose()
                .map_err(reason)?;
            self.live_lab = live;
            self.file = file;
            Ok(self.state_value())
        })())
    }
}

fn respond(value: Result<Value, Fail>) -> VarDictionary {
    match value {
        Ok(value) => dictionary(value),
        Err(Fail::Code(mut refusal)) => {
            refusal["kind"] = json!("metallurgy");
            refusal["message"] = json!(crate::translation::source("RUST_COMMON_ERROR_INPUT"));
            dictionary(json!({"ok": false, "error": refusal}))
        }
        Err(Fail::Other(error)) => {
            godot_warn!("MET1c diagnostic: {error}");
            dictionary(json!({"ok": false, "error": {"kind": "Metallurgy",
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

    fn file() -> (MetallurgyFile, Option<Lab>) {
        let mut file = MetallurgyFile::default();
        let mut live = None;
        lab_of(&mut file, &mut live).unwrap();
        (file, live)
    }

    #[test]
    fn public_state_holds_no_lot_composition_and_reports_time() {
        let (mut file, mut live) = file();
        run_step(
            &mut file,
            &mut live,
            &Step::Sample {
                from: met::ORE.into(),
                grams: 0.5,
            },
        )
        .unwrap();
        let state = public_state(&file, live.as_ref()).to_string();
        for secret in ["Hematite", "Quartz", "mol", "mass_fractions", "Carbon"] {
            assert!(!state.contains(secret), "{secret}");
        }
        let text = serde_json::to_string(&file).unwrap();
        let back: MetallurgyFile = serde_json::from_str(&text).unwrap();
        assert!(Lab::replay(back.experiment.as_ref().unwrap()).is_ok());
    }

    /// MET1c: the whole panel assay as research steps on a copy (one export
    /// per step), the iron fraction from the player's weighings, the furnace
    /// and retort products weighed, and the refusal codes the screen words.
    #[test]
    fn met1c_panel_steps_assay_furnace_retort_and_refusals() {
        let (file, _) = file();
        let steps: Vec<Step> = serde_json::from_str(
            r#"[{"kind":"sample","from":"met-ore","grams":0.5},
                {"kind":"digest","acid_ml":10},{"kind":"filter"},{"kind":"wash"},
                {"kind":"ammonia","ml":6},{"kind":"filter"},{"kind":"wash"},
                {"kind":"ignite","temperature_c":900},{"kind":"weigh"}]"#,
        )
        .unwrap();
        let (before, stages) = work_on(file.clone(), &steps).unwrap();
        assert_eq!(before, serde_json::to_string(&file).unwrap());
        assert_eq!(stages.len(), steps.len());
        let mut done: MetallurgyFile = serde_json::from_str(stages.last().unwrap()).unwrap();
        let mut live = Some(Lab::replay(done.experiment.as_ref().unwrap()).unwrap());
        let a = assay(&done).unwrap();
        assert_eq!(a.set, 1);
        assert!(a.residue.is_some() && a.ignited && a.washed == 2);
        let residue = a.residue.unwrap().value;
        let sample = weighing_of(&done, &a.sample).unwrap().value;
        let r = execute(
            &mut done,
            &mut live,
            Operation::CalculateIronFraction {
                balance: met::BALANCE.into(),
                residue_kg: residue,
                sample_kg: sample,
            },
            None,
        )
        .unwrap();
        let fe = &r.measurements[0];
        let truth = 0.4 * 2.0 * 55.845 / 159.687;
        assert!(
            (fe.value - truth).abs() <= fe.maximum_error + 1e-3,
            "{}",
            fe.value
        );
        // A second assay takes the next glassware set.
        let again: Vec<Step> = serde_json::from_str(
            r#"[{"kind":"sample","from":"met-ore","grams":0.5},{"kind":"digest","acid_ml":10}]"#,
        )
        .unwrap();
        let (_, stages) = work_on(done.clone(), &again).unwrap();
        let next: MetallurgyFile = serde_json::from_str(stages.last().unwrap()).unwrap();
        assert_eq!(assay(&next).unwrap().set, 2);
        // MET1c-2 「器具を洗う」: both used sets are washed and set 1 is used
        // again; the washed assay takes no more steps.
        let washed: Vec<Step> = serde_json::from_str(r#"[{"kind":"clean"}]"#).unwrap();
        let (_, stages) = work_on(next.clone(), &washed).unwrap();
        let clean: MetallurgyFile = serde_json::from_str(stages.last().unwrap()).unwrap();
        assert!(used_sets(&clean).is_empty());
        let Operation::WashGlassware { vessels, .. } =
            &super::steps(&clean).last().unwrap().operation
        else {
            panic!()
        };
        assert_eq!(vessels.len(), 12);
        match work_on(
            clean.clone(),
            &serde_json::from_str::<Vec<Step>>(r#"[{"kind":"filter"}]"#).unwrap(),
        ) {
            Err(Fail::Code(c)) => assert_eq!(c["code"], "order"),
            other => panic!("{:?}", other.err()),
        }
        match work_on(clean.clone(), &washed) {
            Err(Fail::Code(c)) => assert_eq!(c["code"], "order"),
            other => panic!("{:?}", other.err()),
        }
        let (_, stages) = work_on(clean, &again).unwrap();
        let reused: MetallurgyFile = serde_json::from_str(stages.last().unwrap()).unwrap();
        assert_eq!(assay(&reused).unwrap().set, 1);
        // Crucible furnace in charcoal: product and residue weighed.
        let fire: Vec<Step> = serde_json::from_str(
            r#"[{"kind":"sample","from":"met-ore","grams":2},
                {"kind":"fire","temperature_c":1000,"hold_minutes":60,"packed":true,"pack_grams":10}]"#,
        )
        .unwrap();
        let (_, stages) = work_on(file.clone(), &fire).unwrap();
        let fired: MetallurgyFile = serde_json::from_str(stages.last().unwrap()).unwrap();
        let run = last_run(&fired);
        assert_eq!(run["kind"], "furnace");
        assert_eq!(run["products"].as_array().unwrap().len(), 2);
        // MET1c-2: reduced to iron in charcoal at 1000 C: grey and magnetic;
        // the packing carbon left is black and not magnetic.
        assert_eq!(
            run["products"][0]["appearance"],
            json!({"color": "Grey", "magnetic": true})
        );
        assert_eq!(
            run["products"][1]["appearance"],
            json!({"color": "Black", "magnetic": false})
        );
        assert!(run["products"][0]["reading"]["value"].as_f64().unwrap() > 0.0);
        let text = run.to_string();
        assert!(!text.contains("Iron") && !text.contains("mol"), "{text}");
        // Out of the printed range: the range is given in ℃.
        let hot: Vec<Step> = serde_json::from_str(
            r#"[{"kind":"sample","from":"met-ore","grams":2},
                {"kind":"fire","temperature_c":1500,"hold_minutes":60,"packed":false}]"#,
        )
        .unwrap();
        match work_on(file.clone(), &hot) {
            Err(Fail::Code(c)) => {
                assert_eq!(c["code"], "temperature_range");
                assert_eq!(c["low_c"], 25.0);
                assert_eq!(c["high_c"], 1326.0);
            }
            other => panic!("{:?}", other.err()),
        }
        // No weighed sample, too little sample, acid, ignition, wash.
        let refused = |json: &str| match work_on(
            file.clone(),
            &serde_json::from_str::<Vec<Step>>(json).unwrap(),
        ) {
            Err(Fail::Code(c)) => c["code"].as_str().unwrap().to_owned(),
            other => panic!("{json}: {:?}", other.err()),
        };
        assert_eq!(
            refused(r#"[{"kind":"digest","acid_ml":10}]"#),
            "sample_short"
        );
        assert_eq!(
            refused(r#"[{"kind":"sample","from":"met-ore","grams":500}]"#),
            "sample_short"
        );
        assert_eq!(
            refused(
                r#"[{"kind":"sample","from":"met-ore","grams":0.5},{"kind":"digest","acid_ml":0.01}]"#
            ),
            "acid_short"
        );
        assert_eq!(
            refused(
                r#"[{"kind":"sample","from":"met-ore","grams":0.5},{"kind":"digest","acid_ml":10},
                    {"kind":"filter"},{"kind":"ammonia","ml":6},{"kind":"filter"},
                    {"kind":"ignite","temperature_c":300}]"#
            ),
            "ignition_cool"
        );
        // MET1d-1: the retort's solid is named by what it is (the notebook
        // reads its container's id): semicoke at 500 ℃, charcoal from wood.
        let e = elements();
        let wood = carbonization::wood_data().unwrap().woods[0].analysis();
        let wood = Lot::wood(&wood, 0.02, e).unwrap();
        assert_eq!(solid_tag(None, 500.0), "semicoke");
        assert_eq!(solid_tag(None, 900.0), "coke");
        assert_eq!(solid_tag(Some(&wood), 500.0), "woodchar");
        assert_eq!(tag_of("met-semicoke-3"), "semicoke");
        // Retort: the standard coal (5 g) at 500 ℃ is below the assay scale,
        // and 900 ℃ at bench scale has no pilot test.
        assert_eq!(
            refused(
                r#"[{"kind":"sample","from":"met-coal","grams":5},
                    {"kind":"carbonize","final_c":500,"rate_c_per_min":10,"hold_minutes":60}]"#
            ),
            "retort_range"
        );
        assert_eq!(
            refused(
                r#"[{"kind":"sample","from":"met-coal","grams":5},
                    {"kind":"carbonize","final_c":900,"rate_c_per_min":10,"hold_minutes":60}]"#
            ),
            "no_pilot"
        );
    }

    /// MET2S-1: the copper sulfide route on the panel's bench: roast, matte and
    /// converter as steps, the products weighed, a refused furnace leaving the
    /// bench as it was, the codes the screen words, and no composition shown.
    #[test]
    fn met2s_copper_sulfide_steps_products_and_refusals() {
        let (file, _) = file();
        let run = |file: &MetallurgyFile, json: &str| {
            let steps: Vec<Step> = serde_json::from_str(json).unwrap();
            work_on(file.clone(), &steps).map(|(_, stages)| {
                serde_json::from_str::<MetallurgyFile>(stages.last().unwrap()).unwrap()
            })
        };
        let refused = |file: &MetallurgyFile, json: &str| match run(file, json) {
            Err(Fail::Code(c)) => c,
            other => panic!("{json}: {:?}", other.err()),
        };
        let roasted = run(
            &file,
            r#"[{"kind":"sample","from":"copper-ore-rich","grams":300},
                {"kind":"roast_copper","roast_c":517,"air_percent":50,"hold_minutes":60}]"#,
        )
        .unwrap();
        let last = last_run(&roasted);
        assert_eq!(last["kind"], "copper_roast");
        assert_eq!(last["products"][0]["tag"], "calcine");
        assert!(last["products"][0]["reading"]["value"].as_f64().unwrap() > 0.0);
        // The flux amounts from the flux plan of the calcine and the stocks.
        let e = elements();
        let v = cu::Values::bundled().unwrap();
        let lab = Lab::replay(roasted.experiment.as_ref().unwrap()).unwrap();
        let lot = |id: &str| lab.state().lots[id].clone();
        let calcine_id = newest_lot_of(&roasted, &lab, "calcine");
        let calcine = lot(&calcine_id);
        let plan = cu::matte_flux_plan(
            Some(&calcine),
            Some(&lot(chemifacta_lab::copper::FLUX_IRON)),
            Some(&lot(chemifacta_lab::copper::FLUX_SILICA)),
            Some(&lot(chemifacta_lab::copper::FLUX_LIMESTONE)),
            &v,
            e,
        )
        .unwrap();
        let mass = calcine.mass_kg(e).unwrap();
        let smelt = format!(
            r#"[{{"kind":"smelt_matte","iron_flux_grams":{},"silica_grams":0,
                 "limestone_grams":{},"hold_minutes":30}}]"#,
            plan.iron_flux_kg_per_kg_calcine * mass * 1e3,
            plan.limestone_kg_per_kg_calcine * mass * 1e3 + 1e-6
        );
        let smelted = run(&roasted, &smelt).unwrap();
        let last = last_run(&smelted);
        assert_eq!(last["kind"], "copper_matte");
        assert_eq!(last["products"].as_array().unwrap().len(), 2);
        let blown = run(&smelted, r#"[{"kind":"convert_matte","silica_grams":150}]"#).unwrap();
        let last = last_run(&blown);
        assert_eq!(last["kind"], "copper_converter");
        let tags: Vec<&str> = last["products"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["tag"].as_str().unwrap())
            .collect();
        assert_eq!(tags, ["blister", "cslag"]);
        // No composition in the state.
        let lab = Lab::replay(blown.experiment.as_ref().unwrap()).unwrap();
        let shown = public_state(&blown, Some(&lab)).to_string();
        for secret in ["Cu2S", "CuFeS2", "mol", "mass_fractions", "copper_fraction"] {
            assert!(!shown.contains(secret), "{secret}");
        }
        // Refusals: a temperature outside the roast's window, a matte before
        // a roast, a converter before a matte, flux not on the bench.
        let hot = refused(
            &file,
            r#"[{"kind":"sample","from":"copper-ore-rich","grams":100},
                {"kind":"roast_copper","roast_c":300,"air_percent":50,"hold_minutes":60}]"#,
        );
        assert_eq!(
            hot,
            json!({"code":"temperature_range","low_c":500.0,"high_c":726.0})
        );
        assert_eq!(
            refused(
                &file,
                r#"[{"kind":"smelt_matte","iron_flux_grams":10,"silica_grams":0,"limestone_grams":0,"hold_minutes":30}]"#
            ),
            json!({"code":"no_calcine"})
        );
        assert_eq!(
            refused(&roasted, r#"[{"kind":"convert_matte","silica_grams":10}]"#),
            json!({"code":"no_matte"})
        );
        assert_eq!(
            refused(
                &roasted,
                r#"[{"kind":"smelt_matte","iron_flux_grams":5000,"silica_grams":0,"limestone_grams":0,"hold_minutes":30}]"#
            ),
            json!({"code":"sample_short"})
        );
        // A hard roast leaves a matte outside the model's range; the bench
        // keeps the calcine and no flux sample.
        let hard = run(
            &file,
            r#"[{"kind":"sample","from":"copper-ore-rich","grams":300},
                {"kind":"roast_copper","roast_c":517,"air_percent":150,"hold_minutes":60}]"#,
        )
        .unwrap();
        assert_eq!(
            refused(
                &hard,
                r#"[{"kind":"smelt_matte","iron_flux_grams":0,"silica_grams":100,"limestone_grams":0,"hold_minutes":30}]"#
            ),
            json!({"code":"matte_grade"})
        );
    }

    fn newest_lot_of(file: &MetallurgyFile, lab: &Lab, tag: &str) -> String {
        steps(file)
            .iter()
            .rev()
            .find_map(|s| match &s.operation {
                Operation::FireCopperRoast { calcine, .. } if tag == "calcine" => {
                    Some(calcine.clone())
                }
                _ => None,
            })
            .filter(|id| lab.state().lots.contains_key(id))
            .unwrap()
    }

    /// MET3S: the lead and silver items as research steps on the panel's
    /// bench: the reverberatory furnace and its readings, the assay of lead,
    /// a cupellation, the litharge's reduction and a Pattinson pot, the codes
    /// the screen words, and nothing of a lot's composition in the state.
    #[test]
    fn met3s_lead_and_silver_steps_readings_and_refusals() {
        let (mut file, mut live) = file();
        let e = elements();
        let ore = lead::ore_lot("ordinary", 1.0, e).unwrap();
        execute(
            &mut file,
            &mut live,
            Operation::ReceiveLot {
                to: "met-received-1".into(),
                lot: ore,
            },
            None,
        )
        .unwrap();
        let run = |file: &MetallurgyFile, json: &str| {
            let steps: Vec<Step> = serde_json::from_str(json).unwrap();
            work_on(file.clone(), &steps).map(|(_, stages)| {
                serde_json::from_str::<MetallurgyFile>(stages.last().unwrap()).unwrap()
            })
        };
        let refused = |file: &MetallurgyFile, json: &str| match run(file, json) {
            Err(Fail::Code(c)) => c,
            other => panic!("{json}: {:?}", other.err()),
        };
        // 鉛の分析 of the ore, then the furnace on another sample of it.
        let assayed = run(
            &file,
            r#"[{"kind":"sample","from":"met-received-1","grams":0.5},{"kind":"assay_lead"}]"#,
        )
        .unwrap();
        let view = lead_assay_view(&assayed);
        let percent = view["fraction_percent"].as_f64().unwrap();
        assert!((20.0..90.0).contains(&percent), "{percent}");
        let fired = run(
            &assayed,
            r#"[{"kind":"sample","from":"met-received-1","grams":20},
                {"kind":"fire_lead","roast_c":580,"air_percent":50,"roast_minutes":60,
                 "react_c":800,"so2_atm":0.05,"react_minutes":60}]"#,
        )
        .unwrap();
        let last = last_run(&fired);
        assert_eq!(last["kind"], "lead_furnace");
        let tags: Vec<&str> = last["products"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["tag"].as_str().unwrap())
            .collect();
        assert!(tags.contains(&"lbullion"), "{tags:?}");
        assert!(last["so2_litres"].as_f64().unwrap() > 0.0);
        assert!(last["reactions"].as_array().is_some_and(|r| !r.is_empty()));
        // No recovery before the bullion is assayed too; the state names no
        // composition.
        assert!(last["recovery_percent"].is_null());
        let lab = Lab::replay(fired.experiment.as_ref().unwrap()).unwrap();
        let state = public_state(&fired, Some(&lab)).to_string() + &last.to_string();
        for secret in ["Pb", "Ag", "PbS", "mol", "mass_fractions", "Galena"] {
            assert!(!state.contains(secret), "{secret}");
        }
        // The bullion's assay (a sample of the bullion lot) gives the recovery.
        let bullion_id = lab
            .state()
            .lots
            .keys()
            .find(|id| id.starts_with("met-lbullion-"))
            .unwrap()
            .clone();
        let recovered = run(
            &fired,
            &format!(
                r#"[{{"kind":"sample","from":"{bullion_id}","grams":0.5}},{{"kind":"assay_lead"}}]"#
            ),
        )
        .unwrap();
        // The run's recovery reads the assays of the charge's lot and of the bullion.
        let again = last_run(&recovered)["recovery_percent"].as_f64();
        assert!(
            again.is_some_and(|r| (30.0..=110.0).contains(&r)),
            "{again:?}"
        );
        // MET3S-2.1: no 灰吹き of the furnace's bullion yet: no assay; after one, the bead's
        // weight over the sample's, and a cupelled stock lot is no assay of raw lead.
        assert_eq!(silver_assay_value(&recovered)["found"], false);
        let stock = run(
            &recovered,
            r#"[{"kind":"sample","from":"silver-bullion-rich","grams":1},
                {"kind":"cupel","hearth_c":950,"air_percent":120}]"#,
        )
        .unwrap();
        assert_eq!(silver_assay_value(&stock)["found"], false);
        let cupelled_bullion = run(
            &recovered,
            &format!(
                r#"[{{"kind":"sample","from":"{bullion_id}","grams":1}},
                    {{"kind":"cupel","hearth_c":950,"air_percent":120}}]"#
            ),
        )
        .unwrap();
        let assay = silver_assay_value(&cupelled_bullion);
        assert_eq!(assay["found"], true, "{assay}");
        let g = assay["silver_g_per_t"].as_f64().unwrap();
        assert!((0.0..50_000.0).contains(&g), "{g}");
        // Out of range: the roast, the reaction and the data's window.
        let c = refused(
            &file,
            r#"[{"kind":"sample","from":"met-received-1","grams":5},
                {"kind":"fire_lead","roast_c":900,"air_percent":50,"roast_minutes":60,
                 "react_c":800,"so2_atm":0.05,"react_minutes":60}]"#,
        );
        assert_eq!(c["code"], "temperature_range");
        assert_eq!(c["low_c"], 500.0);
        // 灰吹き of the rich bullion: the bead and the percent from the readings.
        let cupelled = run(
            &file,
            r#"[{"kind":"sample","from":"silver-bullion-rich","grams":1},
                {"kind":"cupel","hearth_c":950,"air_percent":120}]"#,
        )
        .unwrap();
        let last = last_run(&cupelled);
        assert_eq!(last["kind"], "cupel");
        let silver = last["silver_percent"].as_f64().unwrap();
        assert!((1.0..2.0).contains(&silver), "{silver}");
        assert_eq!(last["products"][0]["tag"], "ldore");
        // The litharge goes back to lead with the bench's charcoal.
        let reduced = run(
            &cupelled,
            &format!(
                r#"[{{"kind":"sample","from":"{}","grams":0.5}},{{"kind":"reduce_litharge","furnace_c":650}}]"#,
                lot_of_tag(&cupelled, "llitharge")
            ),
        )
        .unwrap();
        assert_eq!(last_run(&reduced)["kind"], "reduce");
        // A Pattinson pot of the rich lead; the window and the 2.25 % limit.
        let pot = run(
            &file,
            r#"[{"kind":"sample","from":"silver-bullion-rich","grams":100},
                {"kind":"pattinson","start_c":400,"pot_c":315}]"#,
        )
        .unwrap();
        assert_eq!(last_run(&pot)["kind"], "pattinson");
        let cold = refused(
            &file,
            r#"[{"kind":"sample","from":"silver-bullion-rich","grams":100},
                {"kind":"pattinson","start_c":400,"pot_c":250}]"#,
        );
        assert_eq!(cold["code"], "pot_cold");
        assert!(cold["above_c"].as_f64().unwrap() > 290.0);
        let hot = refused(
            &file,
            r#"[{"kind":"sample","from":"silver-bullion-rich","grams":100},
                {"kind":"pattinson","start_c":400,"pot_c":330}]"#,
        );
        assert_eq!(hot["code"], "temperature_range");
        // Not litharge, and no weighed sample.
        let c = refused(
            &file,
            r#"[{"kind":"sample","from":"silver-bullion-rich","grams":1},
                {"kind":"reduce_litharge","furnace_c":650}]"#,
        );
        assert_eq!(c["code"], "litharge_only");
        let c = refused(
            &file,
            r#"[{"kind":"cupel","hearth_c":950,"air_percent":120}]"#,
        );
        assert_eq!(c["code"], "sample_short");
        assert_eq!(tag_of("silver-bullion-poor"), "poorlead");
    }

    fn lot_of_tag(file: &MetallurgyFile, tag: &str) -> String {
        let lab = Lab::replay(file.experiment.as_ref().unwrap()).unwrap();
        lab.state()
            .lots
            .keys()
            .find(|id| tag_of(id) == tag)
            .unwrap()
            .clone()
    }
}
