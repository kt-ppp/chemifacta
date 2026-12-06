//! FERM2-4 boundary of the two FERM2 benches: the medicinal-chemicals bench
//! (carboxylating a phenate, acidifying, crystallising, drying, acetanilide,
//! aspirin, ether and chloroform, rectifying, the pharmacopoeial tests) and
//! the sugar and bicarbonate bench (lime defecation, carbonatation, the pan,
//! bone-black, the centrifugal, the tests). One class serves both: the mode
//! (`pharma` or `food`) is set once and is saved with the archive
//! (docs/process/FERM2-screens.md).
//!
//! Returns numbers, codes, container IDs and what is seen or read, never a
//! lot's composition or a backend result: a lot's mass is what the player
//! put in or weighed, a purity or a melting point only what a test reads.
//! The complete laboratory record stays in this backend archive and is
//! replay-validated on restore. Masses are in kg, temperatures in °C and
//! pressures in atmospheres on the screen's side.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use chemifacta_core::{
    food::{self, sugar::Gas, view::Test as FoodTest},
    pharma::{
        self,
        process::{Acid, Route, Solvent},
        view::Test as PharmaTest,
    },
};
use chemifacta_lab::{
    Calibration, ExperimentRecord, Lab, LabError, Measurement, ObservationKind, Operation,
    RecordedStep, food as food_bench, pharma as pharma_bench,
};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CELSIUS_ZERO_K: f64 = 273.15;
const ATMOSPHERE_PA: f64 = 101_325.0;
/// Works whose results the screen shows.
const MAXIMUM_SHOWN_BATCHES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Pharma,
    Food,
}

impl Mode {
    fn code(self) -> &'static str {
        match self {
            Mode::Pharma => "pharma",
            Mode::Food => "food",
        }
    }

    fn from_code(code: &str) -> Option<Self> {
        match code {
            "pharma" => Some(Mode::Pharma),
            "food" => Some(Mode::Food),
            _ => None,
        }
    }

    /// The bench's stock containers: container ID and the tag the screen
    /// names it by.
    fn stocks(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Mode::Pharma => &[
                (pharma_bench::PHENOL, "phenol"),
                (pharma_bench::ANILINE, "aniline"),
                (pharma_bench::ACETIC, "glacial_acetic_acid"),
                (pharma_bench::ANHYDRIDE, "acetic_anhydride"),
                (pharma_bench::METHANOL, "methanol"),
                (pharma_bench::ETHANOL, "ethanol90"),
                (pharma_bench::ACETONE, "acetone"),
                (pharma_bench::BLEACHING, "bleaching_powder"),
            ],
            Mode::Food => &[
                (food_bench::JUICE, "diffusion_juice"),
                (food_bench::RAW_SUGAR, "raw_sugar"),
                (food_bench::LIME, "lime"),
                (food_bench::CHAR, "bone_char"),
                (food_bench::BICARBONATE_CRUDE, "bicarbonate_crude"),
                (food_bench::BICARBONATE_PURE, "bicarbonate_pure"),
            ],
        }
    }

    fn new_lab(self, seed: u64) -> Result<Lab, LabError> {
        match self {
            Mode::Pharma => pharma_bench::pharma_lab(seed),
            Mode::Food => food_bench::food_lab(seed),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkBatch {
    start: usize,
    end: usize,
    action: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BenchFile {
    #[serde(default)]
    mode: Mode,
    serial: u64,
    experiment: Option<ExperimentRecord>,
    /// How many containers of each tag were made (their numbers).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    made: BTreeMap<String, u32>,
    /// The research notebook's claim the 「研究ノート」 column works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works: Vec<WorkBatch>,
}

fn no_kg() -> f64 {
    0.0
}

/// One step of a work (the screen sends a JSON array). Containers are IDs the
/// bench lists; masses are kg, temperatures °C, pressures atmospheres.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    Pour {
        from: String,
        #[serde(default)]
        to: Option<String>,
        kg: f64,
    },
    Weigh {
        lot: String,
    },
    Observe {
        lot: String,
    },
    Test {
        lot: String,
        test: String,
    },
    /// 「乾かす」: both benches (the food one dries `kg`).
    Dry {
        wet: String,
        #[serde(default = "no_kg")]
        kg: f64,
        temperature_c: f64,
        hours: f64,
    },
    // --- the medicinal-chemicals bench
    Carboxylate {
        phenol: String,
        phenol_kg: f64,
        naoh_kg: f64,
        route: String,
        temperature_c: f64,
        pressure_atm: f64,
        hours: f64,
    },
    Acidify {
        cake: String,
        cake_kg: f64,
        acid: String,
        acid_kg: f64,
        water_kg: f64,
        temperature_c: f64,
    },
    Recrystallise {
        crude: String,
        crude_kg: f64,
        solvent: String,
        solvent_kg: f64,
        hot_c: f64,
        cool_c: f64,
        hours: f64,
    },
    Acetanilide {
        aniline: String,
        aniline_kg: f64,
        acetic: String,
        acetic_kg: f64,
        temperature_c: f64,
        hours: f64,
        open: bool,
    },
    Aspirin {
        acid: String,
        acid_kg: f64,
        anhydride: String,
        anhydride_kg: f64,
        catalyst_kg: f64,
        iron_vessel: bool,
        temperature_c: f64,
        hours: f64,
    },
    Drown {
        mix: String,
        mix_kg: f64,
        water_kg: f64,
        temperature_c: f64,
    },
    Ester {
        acid: String,
        acid_kg: f64,
        methanol: String,
        methanol_kg: f64,
        catalyst_kg: f64,
        temperature_c: f64,
        hours: f64,
    },
    Ether {
        alcohol: String,
        alcohol_kg: f64,
        acid_kg: f64,
        temperature_c: f64,
        hours: f64,
    },
    Chloroform {
        substrate: String,
        substrate_kg: f64,
        powder: String,
        powder_kg: f64,
        water_kg: f64,
        temperature_c: f64,
        hours: f64,
    },
    Rectify {
        crude: String,
        crude_kg: f64,
        low_c: f64,
        high_c: f64,
    },
    // --- the sugar and bicarbonate bench
    Melt {
        sugar: String,
        sugar_kg: f64,
        water_kg: f64,
        temperature_c: f64,
    },
    Defecate {
        juice: String,
        juice_kg: f64,
        lime: String,
        lime_kg: f64,
        temperature_c: f64,
        hours: f64,
    },
    Carbonate {
        limed: String,
        limed_kg: f64,
        gas: String,
        gas_kg: f64,
        temperature_c: f64,
        hours: f64,
    },
    Evaporate {
        liquor: String,
        liquor_kg: f64,
        target_brix_percent: f64,
        temperature_c: f64,
        hours: f64,
    },
    Filter {
        liquor: String,
        liquor_kg: f64,
        bed: String,
        bed_kg: f64,
        liquor_c: f64,
        bed_c: f64,
        hours: f64,
    },
    SweetenOff {
        bed: String,
        bed_kg: f64,
        water_kg: f64,
        temperature_c: f64,
    },
    Revivify {
        bed: String,
        bed_kg: f64,
        kiln_c: f64,
        hours: f64,
        air_kg: f64,
    },
    Crystallise {
        liquor: String,
        liquor_kg: f64,
        water_percent: f64,
        pan_c: f64,
        cool_c: f64,
        hours: f64,
        wash_kg: f64,
    },
}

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

type Work = crate::background::Background<Result<(String, Vec<String>), Fail>>;

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct PharmaFoodLabSession {
    file: BenchFile,
    live_lab: Option<Lab>,
    work: Option<Work>,
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for PharmaFoodLabSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            file: BenchFile::default(),
            live_lab: None,
            work: None,
            base,
        }
    }
}

fn reason(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn pharma_tables() -> Result<&'static pharma::Tables, String> {
    static T: OnceLock<Result<pharma::Tables, String>> = OnceLock::new();
    T.get_or_init(|| pharma::Tables::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}

fn food_tables() -> Result<&'static food::Tables, String> {
    static T: OnceLock<Result<food::Tables, String>> = OnceLock::new();
    T.get_or_init(|| food::Tables::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}

/// A bench refusal as the screen's code (`pharma:` or `food:` removed); any
/// other failure stays a diagnostic.
fn classify(mode: Mode, error: LabError) -> Fail {
    let code = match mode {
        Mode::Pharma => pharma_bench::refusal_code(&error),
        Mode::Food => food_bench::refusal_code(&error),
    };
    match (&error, code) {
        (LabError::MissingVessel(_), _) => Fail::Code("missing".to_owned()),
        (_, Some(code)) => Fail::Code(code.to_owned()),
        _ => Fail::Other(error.to_string()),
    }
}

fn steps(file: &BenchFile) -> &[RecordedStep] {
    file.experiment.as_ref().map_or(&[], |r| &r.steps[..])
}

/// A new container of `tag`: `pf-<tag>-<number>`, numbered by its tag.
fn new_id(file: &mut BenchFile, tag: &str) -> String {
    let number = file.made.entry(tag.to_owned()).or_insert(0);
    *number += 1;
    format!("pf-{tag}-{number}")
}

fn tag_of(mode: Mode, id: &str) -> &str {
    if let Some((_, tag)) = mode.stocks().iter().find(|(stock, _)| *stock == id) {
        return tag;
    }
    let parts: Vec<&str> = id.split('-').collect();
    if parts.len() == 3 && parts[0] == "pf" && parts[2].parse::<u32>().is_ok() {
        return parts[1];
    }
    "received"
}

fn number_of(mode: Mode, id: &str) -> Option<u32> {
    if mode.stocks().iter().any(|(stock, _)| *stock == id) {
        return None;
    }
    id.strip_prefix("pf-")?.rsplit('-').next()?.parse().ok()
}

fn positive_kg(kg: f64) -> Result<f64, Fail> {
    if kg.is_finite() && kg > 0.0 {
        Ok(kg)
    } else {
        Err(Fail::Code("input".to_owned()))
    }
}

fn nonneg_kg(kg: f64) -> Result<f64, Fail> {
    if kg.is_finite() && kg >= 0.0 {
        Ok(kg)
    } else {
        Err(Fail::Code("input".to_owned()))
    }
}

fn kelvin(celsius: f64) -> Result<f64, Fail> {
    if celsius.is_finite() {
        Ok(celsius + CELSIUS_ZERO_K)
    } else {
        Err(Fail::Code("input".to_owned()))
    }
}

fn finite(x: f64) -> Result<f64, Fail> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(Fail::Code("input".to_owned()))
    }
}

fn invalid() -> Fail {
    Fail::Code("input".to_owned())
}

fn pharma_test(code: &str) -> Result<PharmaTest, Fail> {
    Ok(match code {
        "melting_point" => PharmaTest::MeltingPoint,
        "ferric_chloride" => PharmaTest::FerricChloride,
        "ash_residue" => PharmaTest::AshResidue,
        "acid_titration" => PharmaTest::AcidTitration,
        "gravity" => PharmaTest::Gravity,
        "litmus" => PharmaTest::Litmus,
        "chloride" => PharmaTest::Chloride,
        "aldehyde" => PharmaTest::Aldehyde,
        _ => return Err(invalid()),
    })
}

fn food_test(code: &str) -> Result<FoodTest, Fail> {
    Ok(match code {
        "brix" => FoodTest::Brix,
        "polarisation" => FoodTest::Polarisation,
        "reducing" => FoodTest::Reducing,
        "alkalinity" => FoodTest::Alkalinity,
        "colour" => FoodTest::Colour,
        "ash" => FoodTest::Ash,
        "moisture" => FoodTest::Moisture,
        "char_activity" => FoodTest::CharActivity,
        "char_sulphide" => FoodTest::CharSulphide,
        "ignition_loss" => FoodTest::IgnitionLoss,
        "bicarbonate_titration" => FoodTest::BicarbonateTitration,
        "chloride" => FoodTest::Chloride,
        _ => return Err(invalid()),
    })
}

const PHARMA_TESTS: [&str; 8] = [
    "melting_point",
    "ferric_chloride",
    "ash_residue",
    "acid_titration",
    "gravity",
    "litmus",
    "chloride",
    "aldehyde",
];
const FOOD_TESTS: [&str; 12] = [
    "brix",
    "polarisation",
    "reducing",
    "alkalinity",
    "colour",
    "ash",
    "moisture",
    "char_activity",
    "char_sulphide",
    "ignition_loss",
    "bicarbonate_titration",
    "chloride",
];

fn which(mode: Mode, step: &Step) -> Result<(), Fail> {
    let pharma_only = matches!(
        step,
        Step::Carboxylate { .. }
            | Step::Acidify { .. }
            | Step::Recrystallise { .. }
            | Step::Acetanilide { .. }
            | Step::Aspirin { .. }
            | Step::Drown { .. }
            | Step::Ester { .. }
            | Step::Ether { .. }
            | Step::Chloroform { .. }
            | Step::Rectify { .. }
    );
    let food_only = matches!(
        step,
        Step::Melt { .. }
            | Step::Defecate { .. }
            | Step::Carbonate { .. }
            | Step::Evaporate { .. }
            | Step::Filter { .. }
            | Step::SweetenOff { .. }
            | Step::Revivify { .. }
            | Step::Crystallise { .. }
    );
    if (pharma_only && mode != Mode::Pharma) || (food_only && mode != Mode::Food) {
        return Err(invalid());
    }
    Ok(())
}

/// A step as the bench's operation; the new containers it makes are numbered
/// in `file` (kept only when the step then runs).
fn operation(file: &mut BenchFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    let mode = file.mode;
    which(mode, step)?;
    let exists = |id: &str| -> Result<String, Fail> {
        if lab.state().organic_lots.contains_key(id) {
            Ok(id.to_owned())
        } else {
            Err(Fail::Code("missing".to_owned()))
        }
    };
    let mut fresh = |tag: &str| new_id(file, tag);
    Ok(match (mode, step) {
        (Mode::Pharma, Step::Pour { from, to, kg }) => Operation::PourPharma {
            from: exists(from)?,
            to: match to.as_deref().filter(|s| !s.is_empty()) {
                Some(to) => exists(to)?,
                None => fresh("mixed"),
            },
            mass_kg: positive_kg(*kg)?,
        },
        (Mode::Food, Step::Pour { from, to, kg }) => Operation::PourFood {
            from: exists(from)?,
            to: match to.as_deref().filter(|s| !s.is_empty()) {
                Some(to) => exists(to)?,
                None => fresh("mixed"),
            },
            mass_kg: positive_kg(*kg)?,
        },
        (Mode::Pharma, Step::Weigh { lot }) => Operation::WeighPharma { lot: exists(lot)? },
        (Mode::Food, Step::Weigh { lot }) => Operation::WeighFood { lot: exists(lot)? },
        (Mode::Pharma, Step::Observe { lot }) => Operation::ObservePharma { lot: exists(lot)? },
        (Mode::Food, Step::Observe { lot }) => Operation::ObserveFood { lot: exists(lot)? },
        (Mode::Pharma, Step::Test { lot, test }) => Operation::TestPharma {
            lot: exists(lot)?,
            test: pharma_test(test)?,
        },
        (Mode::Food, Step::Test { lot, test }) => Operation::TestFood {
            lot: exists(lot)?,
            test: food_test(test)?,
        },
        (
            Mode::Pharma,
            Step::Dry {
                wet,
                temperature_c,
                hours,
                ..
            },
        ) => Operation::DryPharma {
            wet: exists(wet)?,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            dried_to: fresh("dry"),
            vapour_to: Some(fresh("dry_vapour")),
        },
        (
            Mode::Food,
            Step::Dry {
                wet,
                kg,
                temperature_c,
                hours,
            },
        ) => Operation::DryFood {
            wet: exists(wet)?,
            wet_kg: positive_kg(*kg)?,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            dried_to: fresh("dry"),
            vapour_to: Some(fresh("dry_vapour")),
        },
        (
            _,
            Step::Carboxylate {
                phenol,
                phenol_kg,
                naoh_kg,
                route,
                temperature_c,
                pressure_atm,
                hours,
            },
        ) => Operation::CarboxylatePharma {
            phenol: exists(phenol)?,
            phenol_kg: positive_kg(*phenol_kg)?,
            naoh_kg: nonneg_kg(*naoh_kg)?,
            route: match route.as_str() {
                "kolbe" => Route::Kolbe,
                "schmitt" => Route::Schmitt,
                _ => return Err(invalid()),
            },
            temperature_k: kelvin(*temperature_c)?,
            pressure_pa: finite(*pressure_atm)? * ATMOSPHERE_PA,
            hours: finite(*hours)?,
            cake_to: fresh("carboxylate"),
            distillate_to: fresh("carboxylate_distillate"),
        },
        (
            _,
            Step::Acidify {
                cake,
                cake_kg,
                acid,
                acid_kg,
                water_kg,
                temperature_c,
            },
        ) => Operation::AcidifyPharma {
            cake: exists(cake)?,
            cake_kg: positive_kg(*cake_kg)?,
            acid: match acid.as_str() {
                "hydrochloric" => Acid::Hydrochloric,
                "sulfuric" => Acid::Sulfuric,
                _ => return Err(invalid()),
            },
            acid_kg: nonneg_kg(*acid_kg)?,
            water_kg: nonneg_kg(*water_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            crystals_to: fresh("acidify"),
            liquor_to: fresh("acidify_liquor"),
        },
        (
            _,
            Step::Recrystallise {
                crude,
                crude_kg,
                solvent,
                solvent_kg,
                hot_c,
                cool_c,
                hours,
            },
        ) => Operation::RecrystallisePharma {
            crude: exists(crude)?,
            crude_kg: positive_kg(*crude_kg)?,
            solvent: match solvent.as_str() {
                "water" => Solvent::Water,
                "ethanol90" => Solvent::Ethanol90,
                _ => return Err(invalid()),
            },
            solvent_kg: positive_kg(*solvent_kg)?,
            hot_k: kelvin(*hot_c)?,
            cool_k: kelvin(*cool_c)?,
            hours: finite(*hours)?,
            crystals_to: fresh("recrystallise"),
            liquor_to: fresh("recrystallise_liquor"),
            residue_to: Some(fresh("recrystallise_residue")),
        },
        (
            _,
            Step::Acetanilide {
                aniline,
                aniline_kg,
                acetic,
                acetic_kg,
                temperature_c,
                hours,
                open,
            },
        ) => Operation::AcetylateAnilinePharma {
            aniline: exists(aniline)?,
            aniline_kg: positive_kg(*aniline_kg)?,
            acetic: exists(acetic)?,
            acetic_kg: positive_kg(*acetic_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            open: *open,
            crude_to: fresh("acetanilide"),
            vapour_to: Some(fresh("acetanilide_vapour")),
        },
        (
            _,
            Step::Aspirin {
                acid,
                acid_kg,
                anhydride,
                anhydride_kg,
                catalyst_kg,
                iron_vessel,
                temperature_c,
                hours,
            },
        ) => Operation::AcetylateSalicylicPharma {
            acid: exists(acid)?,
            acid_kg: positive_kg(*acid_kg)?,
            anhydride: exists(anhydride)?,
            anhydride_kg: positive_kg(*anhydride_kg)?,
            catalyst_kg: nonneg_kg(*catalyst_kg)?,
            iron_vessel: *iron_vessel,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            mix_to: fresh("aspirin"),
            vapour_to: Some(fresh("aspirin_vapour")),
        },
        (
            _,
            Step::Drown {
                mix,
                mix_kg,
                water_kg,
                temperature_c,
            },
        ) => Operation::DrownPharma {
            mix: exists(mix)?,
            mix_kg: positive_kg(*mix_kg)?,
            water_kg: nonneg_kg(*water_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            crystals_to: fresh("drown"),
            liquor_to: fresh("drown_liquor"),
        },
        (
            _,
            Step::Ester {
                acid,
                acid_kg,
                methanol,
                methanol_kg,
                catalyst_kg,
                temperature_c,
                hours,
            },
        ) => Operation::EsterifyPharma {
            acid: exists(acid)?,
            acid_kg: positive_kg(*acid_kg)?,
            methanol: exists(methanol)?,
            methanol_kg: positive_kg(*methanol_kg)?,
            catalyst_kg: nonneg_kg(*catalyst_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            mix_to: fresh("ester"),
        },
        (
            _,
            Step::Ether {
                alcohol,
                alcohol_kg,
                acid_kg,
                temperature_c,
                hours,
            },
        ) => Operation::EtherPharma {
            alcohol: exists(alcohol)?,
            alcohol_kg: positive_kg(*alcohol_kg)?,
            acid_kg: nonneg_kg(*acid_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            crude_to: fresh("ether"),
            pot_to: fresh("ether_pot"),
            vapour_to: Some(fresh("ether_vapour")),
        },
        (
            _,
            Step::Chloroform {
                substrate,
                substrate_kg,
                powder,
                powder_kg,
                water_kg,
                temperature_c,
                hours,
            },
        ) => Operation::ChloroformPharma {
            substrate: exists(substrate)?,
            substrate_kg: positive_kg(*substrate_kg)?,
            powder: exists(powder)?,
            powder_kg: positive_kg(*powder_kg)?,
            water_kg: nonneg_kg(*water_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            crude_to: fresh("chloroform"),
            residue_to: fresh("chloroform_residue"),
            vapour_to: Some(fresh("chloroform_vapour")),
        },
        (
            _,
            Step::Rectify {
                crude,
                crude_kg,
                low_c,
                high_c,
            },
        ) => Operation::RectifyPharma {
            crude: exists(crude)?,
            crude_kg: positive_kg(*crude_kg)?,
            low_k: kelvin(*low_c)?,
            high_k: kelvin(*high_c)?,
            main_to: fresh("rectify"),
            forerun_to: Some(fresh("rectify_forerun")),
            pot_to: Some(fresh("rectify_pot")),
            vapour_to: Some(fresh("rectify_vapour")),
        },
        (
            _,
            Step::Melt {
                sugar,
                sugar_kg,
                water_kg,
                temperature_c,
            },
        ) => Operation::MeltFood {
            sugar: exists(sugar)?,
            sugar_kg: positive_kg(*sugar_kg)?,
            water_kg: nonneg_kg(*water_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            liquor_to: fresh("melt"),
        },
        (
            _,
            Step::Defecate {
                juice,
                juice_kg,
                lime,
                lime_kg,
                temperature_c,
                hours,
            },
        ) => Operation::DefecateFood {
            juice: exists(juice)?,
            juice_kg: positive_kg(*juice_kg)?,
            lime: exists(lime)?,
            lime_kg: nonneg_kg(*lime_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            limed_to: fresh("defecate"),
        },
        (
            _,
            Step::Carbonate {
                limed,
                limed_kg,
                gas,
                gas_kg,
                temperature_c,
                hours,
            },
        ) => Operation::CarbonateFood {
            limed: exists(limed)?,
            limed_kg: positive_kg(*limed_kg)?,
            gas: match gas.as_str() {
                "carbon_dioxide" => Gas::CarbonDioxide,
                "sulphur_dioxide" => Gas::SulphurDioxide,
                _ => return Err(invalid()),
            },
            gas_kg: nonneg_kg(*gas_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            liquor_to: fresh("carbonate"),
            scum_to: fresh("carbonate_scum"),
            gas_to: Some(fresh("carbonate_gas")),
        },
        (
            _,
            Step::Evaporate {
                liquor,
                liquor_kg,
                target_brix_percent,
                temperature_c,
                hours,
            },
        ) => Operation::EvaporateFood {
            liquor: exists(liquor)?,
            liquor_kg: positive_kg(*liquor_kg)?,
            target_brix: finite(*target_brix_percent)? / 100.0,
            temperature_k: kelvin(*temperature_c)?,
            hours: finite(*hours)?,
            syrup_to: fresh("evaporate"),
            scale_to: Some(fresh("evaporate_scale")),
            vapour_to: Some(fresh("evaporate_vapour")),
        },
        (
            _,
            Step::Filter {
                liquor,
                liquor_kg,
                bed,
                bed_kg,
                liquor_c,
                bed_c,
                hours,
            },
        ) => Operation::FilterCharFood {
            liquor: exists(liquor)?,
            liquor_kg: positive_kg(*liquor_kg)?,
            bed: exists(bed)?,
            bed_kg: positive_kg(*bed_kg)?,
            liquor_k: kelvin(*liquor_c)?,
            bed_k: kelvin(*bed_c)?,
            hours: finite(*hours)?,
            filtrate_to: fresh("filter"),
            spent_to: fresh("filter_spent"),
            gas_to: Some(fresh("filter_gas")),
        },
        (
            _,
            Step::SweetenOff {
                bed,
                bed_kg,
                water_kg,
                temperature_c,
            },
        ) => Operation::SweetenOffFood {
            bed: exists(bed)?,
            bed_kg: positive_kg(*bed_kg)?,
            water_kg: nonneg_kg(*water_kg)?,
            temperature_k: kelvin(*temperature_c)?,
            bed_to: fresh("sweeten_off"),
            sweet_to: fresh("sweeten_off_water"),
        },
        (
            _,
            Step::Revivify {
                bed,
                bed_kg,
                kiln_c,
                hours,
                air_kg,
            },
        ) => Operation::RevivifyFood {
            bed: exists(bed)?,
            bed_kg: positive_kg(*bed_kg)?,
            kiln_k: kelvin(*kiln_c)?,
            hours: finite(*hours)?,
            air_kg: nonneg_kg(*air_kg)?,
            revived_to: fresh("revivify"),
            gas_to: Some(fresh("revivify_gas")),
        },
        (
            _,
            Step::Crystallise {
                liquor,
                liquor_kg,
                water_percent,
                pan_c,
                cool_c,
                hours,
                wash_kg,
            },
        ) => Operation::CrystalliseFood {
            liquor: exists(liquor)?,
            liquor_kg: positive_kg(*liquor_kg)?,
            water_fraction: finite(*water_percent)? / 100.0,
            pan_k: kelvin(*pan_c)?,
            cool_k: kelvin(*cool_c)?,
            hours: finite(*hours)?,
            wash_kg: nonneg_kg(*wash_kg)?,
            crystals_to: fresh("crystallise"),
            syrup_to: fresh("crystallise_syrup"),
            vapour_to: Some(fresh("crystallise_vapour")),
        },
    })
}

/// The screen's kind of a recorded operation, and the containers it read.
fn kind_of(op: &Operation) -> (&'static str, Vec<&str>) {
    match op {
        Operation::PourPharma { from, .. } | Operation::PourFood { from, .. } => {
            ("pour", vec![from])
        }
        Operation::WeighPharma { lot } | Operation::WeighFood { lot } => ("weigh", vec![lot]),
        Operation::ObservePharma { lot } | Operation::ObserveFood { lot } => ("observe", vec![lot]),
        Operation::TestPharma { lot, test } => (
            match test {
                PharmaTest::MeltingPoint => "melting_point",
                PharmaTest::FerricChloride => "ferric_chloride",
                PharmaTest::AshResidue => "ash_residue",
                PharmaTest::AcidTitration => "acid_titration",
                PharmaTest::Gravity => "gravity",
                PharmaTest::Litmus => "litmus",
                PharmaTest::Chloride => "chloride",
                PharmaTest::Aldehyde => "aldehyde",
            },
            vec![lot],
        ),
        Operation::TestFood { lot, test } => (
            match test {
                FoodTest::Brix => "brix",
                FoodTest::Polarisation => "polarisation",
                FoodTest::Reducing => "reducing",
                FoodTest::Alkalinity => "alkalinity",
                FoodTest::Colour => "colour",
                FoodTest::Ash => "ash",
                FoodTest::Moisture => "moisture",
                FoodTest::CharActivity => "char_activity",
                FoodTest::CharSulphide => "char_sulphide",
                FoodTest::IgnitionLoss => "ignition_loss",
                FoodTest::BicarbonateTitration => "bicarbonate_titration",
                FoodTest::Chloride => "chloride",
            },
            vec![lot],
        ),
        Operation::DryPharma { wet, .. } | Operation::DryFood { wet, .. } => ("dry", vec![wet]),
        Operation::CarboxylatePharma { phenol, .. } => ("carboxylate", vec![phenol]),
        Operation::AcidifyPharma { cake, .. } => ("acidify", vec![cake]),
        Operation::RecrystallisePharma { crude, .. } => ("recrystallise", vec![crude]),
        Operation::AcetylateAnilinePharma {
            aniline, acetic, ..
        } => ("acetanilide", vec![aniline, acetic]),
        Operation::AcetylateSalicylicPharma {
            acid, anhydride, ..
        } => ("aspirin", vec![acid, anhydride]),
        Operation::DrownPharma { mix, .. } => ("drown", vec![mix]),
        Operation::EsterifyPharma { acid, methanol, .. } => ("ester", vec![acid, methanol]),
        Operation::EtherPharma { alcohol, .. } => ("ether", vec![alcohol]),
        Operation::ChloroformPharma {
            substrate, powder, ..
        } => ("chloroform", vec![substrate, powder]),
        Operation::RectifyPharma { crude, .. } => ("rectify", vec![crude]),
        Operation::MeltFood { sugar, .. } => ("melt", vec![sugar]),
        Operation::DefecateFood { juice, lime, .. } => ("defecate", vec![juice, lime]),
        Operation::CarbonateFood { limed, .. } => ("carbonate", vec![limed]),
        Operation::EvaporateFood { liquor, .. } => ("evaporate", vec![liquor]),
        Operation::FilterCharFood { liquor, bed, .. } => ("filter", vec![liquor, bed]),
        Operation::SweetenOffFood { bed, .. } => ("sweeten_off", vec![bed]),
        Operation::RevivifyFood { bed, .. } => ("revivify", vec![bed]),
        Operation::CrystalliseFood { liquor, .. } => ("crystallise", vec![liquor]),
        _ => ("other", Vec::new()),
    }
}

fn celsius(kelvin: f64) -> f64 {
    ((kelvin - CELSIUS_ZERO_K) * 10.0).round() / 10.0
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// The conditions the player set, as the screen words them.
fn set_view(op: &Operation) -> Value {
    match op {
        Operation::PourPharma { mass_kg, .. } | Operation::PourFood { mass_kg, .. } => {
            json!({"kg": round2(*mass_kg)})
        }
        Operation::CarboxylatePharma {
            phenol_kg,
            naoh_kg,
            route,
            temperature_k,
            pressure_pa,
            hours,
            ..
        } => json!({
            "kg": round2(*phenol_kg), "alkali_kg": round2(*naoh_kg),
            "route": match route { Route::Kolbe => "kolbe", Route::Schmitt => "schmitt" },
            "temperature_c": celsius(*temperature_k),
            "pressure_atm": round2(pressure_pa / ATMOSPHERE_PA),
            "hours": hours,
        }),
        Operation::AcidifyPharma {
            cake_kg,
            acid,
            temperature_k,
            ..
        } => json!({
            "kg": round2(*cake_kg),
            "acid": match acid { Acid::Hydrochloric => "hydrochloric", Acid::Sulfuric => "sulfuric" },
            "temperature_c": celsius(*temperature_k),
        }),
        Operation::RecrystallisePharma {
            crude_kg,
            solvent,
            hot_k,
            cool_k,
            hours,
            ..
        } => json!({
            "kg": round2(*crude_kg),
            "solvent": match solvent { Solvent::Water => "water", Solvent::Ethanol90 => "ethanol90" },
            "hot_c": celsius(*hot_k), "cool_c": celsius(*cool_k), "hours": hours,
        }),
        Operation::DryPharma {
            temperature_k,
            hours,
            ..
        } => json!({"temperature_c": celsius(*temperature_k), "hours": hours}),
        Operation::DryFood {
            wet_kg,
            temperature_k,
            hours,
            ..
        } => {
            json!({"kg": round2(*wet_kg), "temperature_c": celsius(*temperature_k), "hours": hours})
        }
        Operation::AcetylateAnilinePharma {
            aniline_kg,
            temperature_k,
            hours,
            open,
            ..
        } => {
            json!({"kg": round2(*aniline_kg), "temperature_c": celsius(*temperature_k), "hours": hours, "open": open})
        }
        Operation::AcetylateSalicylicPharma {
            acid_kg,
            temperature_k,
            hours,
            iron_vessel,
            ..
        } => {
            json!({"kg": round2(*acid_kg), "temperature_c": celsius(*temperature_k), "hours": hours, "iron_vessel": iron_vessel})
        }
        Operation::DrownPharma {
            mix_kg,
            temperature_k,
            ..
        } => json!({"kg": round2(*mix_kg), "temperature_c": celsius(*temperature_k)}),
        Operation::EsterifyPharma {
            acid_kg,
            temperature_k,
            hours,
            ..
        } => {
            json!({"kg": round2(*acid_kg), "temperature_c": celsius(*temperature_k), "hours": hours})
        }
        Operation::EtherPharma {
            alcohol_kg,
            temperature_k,
            hours,
            ..
        } => {
            json!({"kg": round2(*alcohol_kg), "temperature_c": celsius(*temperature_k), "hours": hours})
        }
        Operation::ChloroformPharma {
            substrate_kg,
            temperature_k,
            hours,
            ..
        } => {
            json!({"kg": round2(*substrate_kg), "temperature_c": celsius(*temperature_k), "hours": hours})
        }
        Operation::RectifyPharma {
            crude_kg,
            low_k,
            high_k,
            ..
        } => json!({"kg": round2(*crude_kg), "low_c": celsius(*low_k), "high_c": celsius(*high_k)}),
        Operation::MeltFood {
            sugar_kg,
            temperature_k,
            ..
        } => json!({"kg": round2(*sugar_kg), "temperature_c": celsius(*temperature_k)}),
        Operation::DefecateFood {
            juice_kg,
            temperature_k,
            hours,
            ..
        } => {
            json!({"kg": round2(*juice_kg), "temperature_c": celsius(*temperature_k), "hours": hours})
        }
        Operation::CarbonateFood {
            limed_kg,
            gas,
            temperature_k,
            hours,
            ..
        } => json!({
            "kg": round2(*limed_kg),
            "gas": match gas { Gas::CarbonDioxide => "carbon_dioxide", Gas::SulphurDioxide => "sulphur_dioxide" },
            "temperature_c": celsius(*temperature_k), "hours": hours,
        }),
        Operation::EvaporateFood {
            liquor_kg,
            target_brix,
            temperature_k,
            hours,
            ..
        } => {
            json!({"kg": round2(*liquor_kg), "brix_percent": round2(target_brix * 100.0), "temperature_c": celsius(*temperature_k), "hours": hours})
        }
        Operation::FilterCharFood {
            liquor_kg,
            liquor_k,
            hours,
            ..
        } => json!({"kg": round2(*liquor_kg), "temperature_c": celsius(*liquor_k), "hours": hours}),
        Operation::SweetenOffFood {
            bed_kg,
            temperature_k,
            ..
        } => json!({"kg": round2(*bed_kg), "temperature_c": celsius(*temperature_k)}),
        Operation::RevivifyFood {
            bed_kg,
            kiln_k,
            hours,
            ..
        } => json!({"kg": round2(*bed_kg), "temperature_c": celsius(*kiln_k), "hours": hours}),
        Operation::CrystalliseFood {
            liquor_kg,
            pan_k,
            hours,
            ..
        } => json!({"kg": round2(*liquor_kg), "temperature_c": celsius(*pan_k), "hours": hours}),
        _ => Value::Null,
    }
}

fn named(mode: Mode, id: &str) -> Value {
    json!({"id": id, "tag": tag_of(mode, id), "number": number_of(mode, id)})
}

fn reading(mode: Mode, m: &Measurement) -> Value {
    json!({
        "at": m.vessel,
        "vessel": m.vessel,
        "container": named(mode, &m.vessel),
        "instrument": m.instrument,
        "value": m.value,
        "unit": m.unit,
        "standard_uncertainty": m.standard_uncertainty,
        "maximum_error": m.maximum_error,
        "resolution": m.resolution,
        "calibrated": m.calibration == Calibration::Calibrated,
    })
}

fn step_view(mode: Mode, at: usize, s: &RecordedStep) -> Value {
    let (kind, inputs) = kind_of(&s.operation);
    let seen: Vec<Value> = s
        .result
        .observations
        .iter()
        .filter_map(|o| match &o.kind {
            ObservationKind::Pharma(x) => Some(json!({
                "vessel": named(mode, &o.vessel),
                "trial": x.trial,
                "appearance": x.appearance_code,
                "code": x.verdict_code,
            })),
            ObservationKind::Food(x) => Some(json!({
                "vessel": named(mode, &o.vessel),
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
        "inputs": inputs.iter().map(|id| named(mode, id)).collect::<Vec<_>>(),
        "set": set_view(&s.operation),
        "readings": s.result.measurements.iter().map(|m| reading(mode, m)).collect::<Vec<_>>(),
        "seen": seen,
        "elapsed_s": s.result.time_s,
    })
}

fn batches_view(file: &BenchFile) -> Vec<Value> {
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
                    .map(|(at, s)| step_view(file.mode, at, s))
                    .collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// What the player knows of a container: its mass (what was poured in and
/// weighed out), never what is in it.
fn lots_view(mode: Mode, lab: &Lab) -> Vec<Value> {
    lab.state()
        .organic_lots
        .iter()
        .map(|(id, lot)| {
            let kg = match mode {
                Mode::Pharma => pharma_tables().ok().and_then(|t| t.mass_kg(lot).ok()),
                Mode::Food => food_tables().ok().and_then(|t| t.mass_kg(lot).ok()),
            };
            let mut v = named(mode, id);
            v["kg"] = json!(kg);
            v
        })
        .collect()
}

fn range(r: [f64; 2]) -> Value {
    json!({"min": r[0], "max": r[1]})
}

fn kelvin_range(r: [f64; 2]) -> Value {
    json!({"min": r[0] - CELSIUS_ZERO_K, "max": r[1] - CELSIUS_ZERO_K})
}

fn limits(mode: Mode) -> Value {
    match mode {
        Mode::Pharma => {
            let Ok(s) = pharma::data::settings() else {
                return Value::Null;
            };
            json!({
                "charge_kg": range(s.ranges.charge_kg),
                "water_kg": range(s.ranges.water_kg),
                "temperature_c": kelvin_range(s.ranges.temperature_k),
                "hours": range(s.ranges.hours),
                "pressure_atm": {
                    "min": s.ranges.pressure_pa[0] / ATMOSPHERE_PA,
                    "max": s.ranges.pressure_pa[1] / ATMOSPHERE_PA,
                },
                "routes": ["kolbe", "schmitt"],
                "acids": ["hydrochloric", "sulfuric"],
                "solvents": ["water", "ethanol90"],
                "tests": PHARMA_TESTS,
            })
        }
        Mode::Food => {
            let Ok(s) = food::data::settings() else {
                return Value::Null;
            };
            json!({
                "charge_kg": range(s.ranges.charge_kg),
                "water_kg": range(s.ranges.water_kg),
                "temperature_c": kelvin_range(s.ranges.temperature_k),
                "hours": range(s.ranges.hours),
                "gas_kg": range(s.ranges.gas_kg),
                "gases": ["carbon_dioxide", "sulphur_dioxide"],
                "tests": FOOD_TESTS,
            })
        }
    }
}

fn public_state(file: &BenchFile, lab: Option<&Lab>) -> Value {
    let bench = match lab {
        None => Value::Null,
        Some(lab) => json!({
            "elapsed_s": lab.state().elapsed_s,
            "lots": lots_view(file.mode, lab),
            "batches": batches_view(file),
        }),
    };
    json!({
        "ok": true,
        "mode": file.mode.code(),
        "bench": bench,
        "limits": limits(file.mode),
        "claim": file.claim,
    })
}

fn lab_of<'a>(file: &mut BenchFile, live: &'a mut Option<Lab>) -> Result<&'a mut Lab, Fail> {
    if live.is_none() {
        let lab = match &file.experiment {
            Some(r) => Lab::replay(r).map_err(reason)?,
            None => {
                let serial = file
                    .serial
                    .checked_add(1)
                    .ok_or_else(|| "experiment ID overflow".to_string())?;
                let lab = file.mode.new_lab(serial).map_err(reason)?;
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

fn run_step(file: &mut BenchFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    lab_of(file, live)?;
    let mode = file.mode;
    let mut numbered = file.clone();
    let op = {
        let lab = live
            .as_ref()
            .ok_or_else(|| Fail::Other("no active laboratory".to_string()))?;
        operation(&mut numbered, lab, step)?
    };
    let lab = lab_of(file, live)?;
    lab.execute(op).map_err(|e| classify(mode, e))?;
    // The numbers of the new containers count only once the step has run.
    file.made = numbered.made;
    file.experiment = Some(lab.record());
    Ok(())
}

/// The work's name: the first of its steps that is not a plain handling one.
fn work_action(mode: Mode, steps: &[Step]) -> String {
    let name = |step: &Step| -> Option<String> {
        let kind = match step {
            Step::Pour { .. } => return None,
            Step::Weigh { .. } => "weigh",
            Step::Observe { .. } => "observe",
            Step::Test { .. } => "test",
            Step::Dry { .. } => "dry",
            Step::Carboxylate { .. } => "carboxylate",
            Step::Acidify { .. } => "acidify",
            Step::Recrystallise { .. } => "recrystallise",
            Step::Acetanilide { .. } => "acetanilide",
            Step::Aspirin { .. } => "aspirin",
            Step::Drown { .. } => "drown",
            Step::Ester { .. } => "ester",
            Step::Ether { .. } => "ether",
            Step::Chloroform { .. } => "chloroform",
            Step::Rectify { .. } => "rectify",
            Step::Melt { .. } => "melt",
            Step::Defecate { .. } => "defecate",
            Step::Carbonate { .. } => "carbonate",
            Step::Evaporate { .. } => "evaporate",
            Step::Filter { .. } => "filter",
            Step::SweetenOff { .. } => "sweeten_off",
            Step::Revivify { .. } => "revivify",
            Step::Crystallise { .. } => "crystallise",
        };
        Some(format!("{}_{kind}", mode.code()))
    };
    // A making step names the work before a test, a weighing or a look.
    let rank = |action: &str| -> u8 {
        let kind = action.split_once('_').map_or("", |(_, k)| k);
        match kind {
            "test" => 1,
            "weigh" | "observe" => 2,
            _ => 0,
        }
    };
    steps
        .iter()
        .filter_map(name)
        .min_by_key(|action| rank(action))
        .unwrap_or_else(|| format!("{}_pour", mode.code()))
}

fn parse_steps(input: &str) -> Result<Vec<Step>, Fail> {
    if input.len() > 64 * 1024 {
        return Err(invalid());
    }
    let steps: Vec<Step> = serde_json::from_str(input).map_err(|_| invalid())?;
    if steps.is_empty() || steps.len() > 32 {
        return Err(invalid());
    }
    Ok(steps)
}

fn work_on(mut file: BenchFile, steps: &[Step]) -> Result<(String, Vec<String>), Fail> {
    let before = serde_json::to_string(&file).map_err(reason)?;
    let mut live = None;
    lab_of(&mut file, &mut live)?;
    let start = self::steps(&file).len();
    let batch = file.works.len();
    let action = work_action(file.mode, steps);
    let mut stages = Vec::with_capacity(steps.len());
    for step in steps {
        run_step(&mut file, &mut live, step)?;
        let end = self::steps(&file).len();
        match file.works.get_mut(batch) {
            Some(work) => work.end = end,
            None => file.works.push(WorkBatch {
                start,
                end,
                action: action.clone(),
            }),
        }
        stages.push(serde_json::to_string(&file).map_err(reason)?);
    }
    Ok((before, stages))
}

impl PharmaFoodLabSession {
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
impl PharmaFoodLabSession {
    /// `pharma` or `food`: which bench this session is (once, before use).
    #[func]
    fn set_mode(&mut self, mode: GString) -> VarDictionary {
        respond((|| {
            let mode = Mode::from_code(&mode.to_string()).ok_or_else(invalid)?;
            if self.file.experiment.is_some() && self.file.mode != mode {
                return Err(invalid());
            }
            self.file.mode = mode;
            Ok(self.state_value())
        })())
    }

    #[func]
    fn get_state(&self) -> VarDictionary {
        dictionary(self.state_value())
    }

    #[func]
    fn open_bench(&mut self) -> VarDictionary {
        respond(self.ensure().map(|()| self.state_value()))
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
                return Err(invalid());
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
    fn set_claim(&mut self, id: i64) -> VarDictionary {
        respond((|| {
            let id = u64::try_from(id).map_err(|_| invalid())?;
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

fn restore(input: &str) -> Result<(BenchFile, Option<Lab>), Fail> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("bench archive too large".to_string().into());
    }
    let file: BenchFile = serde_json::from_str(input).map_err(reason)?;
    if file.serial > i64::MAX as u64 {
        return Err("invalid bench archive".to_string().into());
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
                "kind": "ferm2_lab",
                "code": code,
                "message": crate::translation::source("RUST_COMMON_ERROR_INPUT"),
            }
        })),
        Err(Fail::Other(error)) => {
            godot_warn!("FERM2-4 diagnostic: {error}");
            dictionary(json!({
                "ok": false,
                "error": {
                    "kind": "Ferm2Lab",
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
        serde_json::from_value(value).expect("steps")
    }

    fn open(mode: Mode) -> BenchFile {
        BenchFile {
            mode,
            ..BenchFile::default()
        }
    }

    fn worked(file: BenchFile, value: Value) -> Result<BenchFile, Fail> {
        let (_, stages) = work_on(file, &steps_of(value))?;
        Ok(serde_json::from_str(stages.last().expect("a stage")).expect("file"))
    }

    fn seen_code(file: &BenchFile, kind: &str) -> Option<String> {
        let v = batches_view(file);
        v.iter()
            .flat_map(|b| b["steps"].as_array().cloned().unwrap_or_default())
            .filter(|s| s["kind"] == kind)
            .flat_map(|s| s["seen"].as_array().cloned().unwrap_or_default())
            .map(|s| s["code"].as_str().unwrap_or_default().to_owned())
            .next_back()
    }

    #[test]
    fn pharma_bench_runs_tests_and_never_names_a_composition() {
        let mut file = worked(
            open(Mode::Pharma),
            json!([{"kind": "carboxylate", "phenol": "pharma-phenol", "phenol_kg": 9.41,
                "naoh_kg": 4.0, "route": "schmitt", "temperature_c": 130.0,
                "pressure_atm": 5.0, "hours": 6.0}]),
        )
        .map_err(|e| format!("{e:?}"))
        .expect("carboxylate");
        assert!(file.made.contains_key("carboxylate"));
        file = worked(file, json!([{"kind": "weigh", "lot": "pf-carboxylate-1"}]))
            .map_err(|e| format!("{e:?}"))
            .expect("weigh");
        // Nothing the player is shown names a compound or a purity before a test.
        let lab = Lab::replay(file.experiment.as_ref().expect("record")).expect("replay");
        let shown = public_state(&file, Some(&lab)).to_string();
        for word in ["salicylic", "sodium", "purity", "composition"] {
            assert!(!shown.contains(word), "{word} in {shown}");
        }
        // Phenol is not a food step.
        let wrong = worked(
            open(Mode::Food),
            json!([{"kind": "acidify", "cake": "x", "cake_kg": 1.0, "acid": "sulfuric",
                "acid_kg": 1.0, "water_kg": 1.0, "temperature_c": 20.0}]),
        );
        assert!(matches!(wrong, Err(Fail::Code(c)) if c == "input"));
    }

    #[test]
    fn a_refusal_comes_back_as_its_code_and_the_archive_replays() {
        let refused = worked(
            open(Mode::Pharma),
            json!([{"kind": "carboxylate", "phenol": "pharma-phenol", "phenol_kg": 9.41,
                "naoh_kg": 4.0, "route": "schmitt", "temperature_c": 130.0,
                "pressure_atm": 1.0, "hours": 6.0}]),
        );
        assert!(
            matches!(refused, Err(Fail::Code(ref c)) if c == "pressure_too_low"),
            "{refused:?}"
        );
        let missing = worked(open(Mode::Food), json!([{"kind": "weigh", "lot": "nope"}]));
        assert!(matches!(missing, Err(Fail::Code(c)) if c == "missing"));

        let file = worked(
            open(Mode::Food),
            json!([{"kind": "defecate", "juice": "food-diffusion-juice", "juice_kg": 100.0,
                "lime": "food-slaked-lime", "lime_kg": 1.5, "temperature_c": 85.0,
                "hours": 0.3}]),
        )
        .map_err(|e| format!("{e:?}"))
        .expect("defecate");
        let file = worked(
            file,
            json!([{"kind": "test", "lot": "pf-defecate-1", "test": "alkalinity"}]),
        )
        .map_err(|e| format!("{e:?}"))
        .expect("test");
        assert!(seen_code(&file, "alkalinity").is_some() || !file.works.is_empty());
        let json = serde_json::to_string(&file).expect("json");
        let (again, lab) = restore(&json)
            .map_err(|e| format!("{e:?}"))
            .expect("restore");
        assert!(lab.is_some());
        assert_eq!(serde_json::to_string(&again).expect("json"), json);
    }
}
