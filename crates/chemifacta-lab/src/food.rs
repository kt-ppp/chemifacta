//! FERM2-2 sugar-house and bicarbonate bench: melting raw sugar, lime defecation,
//! carbonatation or sulphitation, evaporation, filtering through bone-black, sweetening off,
//! revivifying the black, crystallising, drying, and the tests of the sugar house and of the
//! pharmacopoeia.
//!
//! All chemistry is delegated to `chemifacta_core::food`; true compositions and fed-reagent
//! accounting stay in `Warning::Food`, redacted by `StepResult::player_view`. Refusals
//! return `LabError::Invalid("food:<code>")`.

use std::collections::BTreeMap;

use chemifacta_core::{
    food::{
        self as core, FoodError, Role, Run, Stock, Tables, bed, data, sugar,
        view::{self, AppearanceCode, Reading, Test, Verdict},
    },
    organic::OrganicLot,
};
use serde::{Deserialize, Serialize};

use crate::{
    Bench, Calibration, Instrument, InstrumentKind, Lab, LabError, Operation, StepResult, Unit,
    instruments::measure,
};

pub const MODEL_TAG: &str = "FERM2-food-bench-SpencerMeade1917-Thorpe1913-USP9";

pub const JUICE: &str = "food-diffusion-juice";
pub const RAW_SUGAR: &str = "food-raw-sugar";
pub const LIME: &str = "food-slaked-lime";
pub const CHAR: &str = "food-bone-black";
pub const BICARBONATE_CRUDE: &str = "food-bicarbonate-crude";
pub const BICARBONATE_PURE: &str = "food-bicarbonate-pure";

pub const BALANCE: &str = "food-balance";
pub const THERMOMETER: &str = "food-thermometer";
pub const REFRACTOMETER: &str = "food-refractometer";
pub const POLARIMETER: &str = "food-polarimeter";
pub const ALKALINITY: &str = "food-alkalinity-titration";
pub const REDUCING: &str = "food-reducing-sugar-test";
pub const BURETTE: &str = "food-burette";
pub const COLORIMETER: &str = "food-colorimeter";
pub const ASH_BALANCE: &str = "food-ash-balance";
pub const MOISTURE_BALANCE: &str = "food-moisture-balance";
pub const CHAR_TEST: &str = "food-char-test";
pub const CALORIMETER: &str = "food-calorimeter";

/// Redacted backend truth of a food bench step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoodEvaluation {
    pub operation: String,
    pub materials: BTreeMap<String, String>,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

impl FoodEvaluation {
    /// Positive elemental adjustments for the reagents fed in from outside the stocked
    /// vessels (carbon dioxide, sulphur dioxide, wash and melting water, air).
    pub fn atmosphere_exchange(&self) -> impl Iterator<Item = (&String, f64)> {
        self.fed_reagent_elements.iter().map(|(k, v)| (k, *v))
    }
}

/// What the player observes (no composition): the look of a lot, a colour or a precipitate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodObservation {
    pub lot: String,
    pub trial: String,
    pub appearance_code: String,
    pub verdict_code: String,
}

pub fn data_fingerprint() -> String {
    let (tables, settings) = data::fingerprint_text();
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in tables.bytes().chain(settings.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    format!("FERM2-food-data-fnv1a64:{hash:016x}")
}

pub(crate) fn food_err(e: FoodError) -> LabError {
    let code = match e {
        FoodError::Refused(c) => c,
        FoodError::Data(_) | FoodError::Organic(_) => "bad",
    };
    LabError::Invalid(format!("food:{code}"))
}

pub fn refusal_code(error: &LabError) -> Option<&str> {
    match error {
        LabError::Invalid(msg) => msg.strip_prefix("food:"),
        _ => None,
    }
}

fn tables() -> Result<Tables, LabError> {
    Tables::builtin().map_err(food_err)
}

fn refusal(code: &'static str) -> LabError {
    food_err(FoodError::Refused(code))
}

fn instrument(kind: InstrumentKind, resolution: f64, random_half_width: f64) -> Instrument {
    Instrument {
        kind,
        resolution,
        random_half_width,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    }
}

const ML: f64 = 1.0e-6;

/// Standard FERM2-2 bench [provisional stocks & instruments].
pub fn standard_bench() -> Result<Bench, LabError> {
    let t = tables()?;
    let st = &t.settings.bench;
    let ins = &t.settings.instruments;
    let mut bench = Bench::default();
    let stocks = [
        (JUICE, Stock::DiffusionJuice, st.juice_kg),
        (RAW_SUGAR, Stock::RawSugar, st.raw_sugar_kg),
        (LIME, Stock::Lime, st.lime_kg),
        (CHAR, Stock::BoneChar, st.char_kg),
        (
            BICARBONATE_CRUDE,
            Stock::BicarbonateCrude,
            st.bicarbonate_crude_kg,
        ),
        (
            BICARBONATE_PURE,
            Stock::BicarbonatePure,
            st.bicarbonate_pure_kg,
        ),
    ];
    for (id, kind, kg) in stocks {
        bench
            .organic_lots
            .insert(id.into(), core::stock(kind, kg, &t).map_err(food_err)?);
    }
    let meters = [
        (
            BALANCE,
            InstrumentKind::Balance,
            ins.balance_resolution_kg,
            ins.balance_random_kg,
        ),
        (
            THERMOMETER,
            InstrumentKind::Thermometer,
            ins.thermometer_resolution_k,
            ins.thermometer_random_k,
        ),
        (
            REFRACTOMETER,
            InstrumentKind::Balance,
            ins.refractometer_resolution,
            ins.refractometer_random,
        ),
        (
            POLARIMETER,
            InstrumentKind::Balance,
            ins.polarimeter_resolution,
            ins.polarimeter_random,
        ),
        (
            ALKALINITY,
            InstrumentKind::Balance,
            ins.alkalinity_resolution,
            ins.alkalinity_random,
        ),
        (
            REDUCING,
            InstrumentKind::Balance,
            ins.reducing_resolution,
            ins.reducing_random,
        ),
        (
            BURETTE,
            InstrumentKind::Volume,
            ins.burette_resolution_ml * ML,
            ins.burette_random_ml * ML,
        ),
        (
            COLORIMETER,
            InstrumentKind::Balance,
            ins.colorimeter_resolution,
            ins.colorimeter_random,
        ),
        (
            ASH_BALANCE,
            InstrumentKind::Balance,
            ins.ash_resolution_fraction,
            ins.ash_random_fraction,
        ),
        (
            MOISTURE_BALANCE,
            InstrumentKind::Balance,
            ins.moisture_resolution_fraction,
            ins.moisture_random_fraction,
        ),
        (
            CHAR_TEST,
            InstrumentKind::Balance,
            ins.char_resolution_fraction,
            ins.char_random_fraction,
        ),
        (
            CALORIMETER,
            InstrumentKind::Balance,
            ins.heat_resolution_kj * 1000.0,
            ins.heat_random_kj * 1000.0,
        ),
    ];
    for (id, kind, resolution, random) in meters {
        bench
            .instruments
            .insert(id.into(), instrument(kind, resolution, random));
    }
    Ok(bench)
}

pub fn food_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_food(standard_bench()?, seed)
}

fn lot<'a>(b: &'a Bench, id: &str) -> Result<&'a OrganicLot, LabError> {
    b.organic_lots.get(id).ok_or_else(|| refusal("missing"))
}

fn empty(b: &Bench, ids: &[&str]) -> Result<(), LabError> {
    for i in 0..ids.len() {
        for j in i + 1..ids.len() {
            if ids[i] == ids[j] {
                return Err(refusal("container"));
            }
        }
    }
    for id in ids {
        if id.trim().is_empty() || b.organic_lots.contains_key(*id) {
            return Err(refusal("container"));
        }
    }
    Ok(())
}

fn meter<'a>(b: &'a Bench, id: &str) -> Result<&'a Instrument, LabError> {
    b.instruments.get(id).ok_or_else(|| refusal("instrument"))
}

struct Plan {
    next: Bench,
    duration_s: f64,
    measurements: Vec<crate::Measurement>,
    observations: Vec<crate::Observation>,
    evaluation: FoodEvaluation,
}

struct BenchBuilder {
    next: Bench,
    materials: BTreeMap<String, String>,
    fed_reagent_elements: BTreeMap<String, f64>,
}

impl BenchBuilder {
    fn new(b: &Bench) -> Self {
        Self {
            next: b.clone(),
            materials: BTreeMap::new(),
            fed_reagent_elements: BTreeMap::new(),
        }
    }
    fn put(&mut self, id: &str, lot: OrganicLot) {
        self.materials.insert(id.into(), lot.material.clone());
        self.next.organic_lots.insert(id.into(), lot);
    }
    fn keep_rest(&mut self, from: &str, used_kg: f64, t: &Tables) -> Result<OrganicLot, LabError> {
        let src = self
            .next
            .organic_lots
            .remove(from)
            .ok_or_else(|| refusal("missing"))?;
        let (taken, rest) = core::take_kg(&src, used_kg, t).map_err(food_err)?;
        if let Some(r) = rest {
            self.put(from, r);
        }
        Ok(taken)
    }
}

fn appearance_token(code: AppearanceCode) -> &'static str {
    match code {
        AppearanceCode::WhiteCrystals => "white_crystals",
        AppearanceCode::TintedCrystals => "tinted_crystals",
        AppearanceCode::BrownCrystals => "brown_crystals",
        AppearanceCode::DampCrystals => "damp_crystals",
        AppearanceCode::WhitePowder => "white_powder",
        AppearanceCode::DampPowder => "damp_powder",
        AppearanceCode::Paste => "paste",
        AppearanceCode::ClearLiquid => "clear_liquid",
        AppearanceCode::AmberLiquid => "amber_liquid",
        AppearanceCode::DarkLiquid => "dark_liquid",
        AppearanceCode::CloudyLiquid => "cloudy_liquid",
        AppearanceCode::BlackGranules => "black_granules",
        AppearanceCode::WetBlackGranules => "wet_black_granules",
        AppearanceCode::Gas => "gas",
    }
}

fn verdict_token(v: Verdict) -> &'static str {
    match v {
        Verdict::PhenolphthaleinRed => "phenolphthalein_red",
        Verdict::PhenolphthaleinColourless => "phenolphthalein_colourless",
        Verdict::ChlorideTurbid => "chloride_turbid",
        Verdict::ChlorideClear => "chloride_clear",
    }
}

fn test_token(t: Test) -> &'static str {
    match t {
        Test::Brix => "brix",
        Test::Polarisation => "polarisation",
        Test::Reducing => "reducing",
        Test::Alkalinity => "alkalinity",
        Test::Colour => "colour",
        Test::Ash => "ash",
        Test::Moisture => "moisture",
        Test::CharActivity => "char_activity",
        Test::CharSulphide => "char_sulphide",
        Test::IgnitionLoss => "ignition_loss",
        Test::BicarbonateTitration => "bicarbonate_titration",
        Test::Chloride => "chloride",
    }
}

fn obs(
    lot_id: &str,
    trial: &str,
    appearance: AppearanceCode,
    verdict: Option<&str>,
) -> crate::Observation {
    crate::Observation {
        vessel: lot_id.into(),
        kind: crate::ObservationKind::Food(FoodObservation {
            lot: lot_id.into(),
            trial: trial.into(),
            appearance_code: appearance_token(appearance).into(),
            verdict_code: verdict.unwrap_or("none").into(),
        }),
    }
}

fn test_seconds(test: Test, s: &data::Times) -> f64 {
    match test {
        Test::Brix => s.brix_s,
        Test::Polarisation => s.polarisation_s,
        Test::Reducing => s.reducing_s,
        Test::Alkalinity => s.alkalinity_s,
        Test::Colour => s.colour_s,
        Test::Ash => s.ash_s,
        Test::Moisture => s.moisture_s,
        Test::CharActivity | Test::CharSulphide => s.char_s,
        Test::IgnitionLoss => s.ignition_s,
        Test::BicarbonateTitration => s.titration_s,
        Test::Chloride => s.chloride_s,
    }
}

/// A run's lots, taken out by role.
fn take(run: &mut Run, role: Role) -> Option<OrganicLot> {
    let i = run.outputs.iter().position(|(r, _)| *r == role)?;
    Some(run.outputs.remove(i).1)
}

/// Where each product of a run goes: a vessel for every role that holds something.
struct Place<'a> {
    role: Role,
    id: Option<&'a str>,
    trial: &'static str,
}

fn place(
    pb: &mut BenchBuilder,
    run: &mut Run,
    dests: &[Place<'_>],
    observations: &mut Vec<crate::Observation>,
    t: &Tables,
) -> Result<(), LabError> {
    for d in dests {
        let Some(l) = take(run, d.role) else {
            continue;
        };
        if t.mass_kg(&l).map_err(food_err)? <= 1e-12 {
            continue;
        }
        let id = d.id.ok_or_else(|| refusal("container"))?;
        if d.role != Role::Vapour
            && let Ok(a) = view::observe(&l, t)
        {
            observations.push(obs(id, d.trial, a, None));
        }
        pb.put(id, l);
    }
    if !run.outputs.is_empty() {
        return Err(refusal("container"));
    }
    Ok(())
}

fn ids<'a>(dests: &[Place<'a>]) -> Vec<&'a str> {
    dests.iter().filter_map(|d| d.id).collect()
}

fn record_thermometer(
    b: &Bench,
    lot_id: &str,
    temp_k: f64,
    at_s: f64,
    rng: &mut u64,
) -> Result<crate::Measurement, LabError> {
    measure(
        temp_k,
        Unit::Kelvin,
        lot_id,
        THERMOMETER,
        at_s,
        meter(b, THERMOMETER)?,
        rng,
    )
}

fn record_heat(
    b: &Bench,
    lot_id: &str,
    heat_kj: f64,
    at_s: f64,
    rng: &mut u64,
) -> Result<crate::Measurement, LabError> {
    measure(
        heat_kj * 1000.0,
        Unit::Joule,
        lot_id,
        CALORIMETER,
        at_s,
        meter(b, CALORIMETER)?,
        rng,
    )
}

/// The common tail of a run: thermometer and calorimeter readings on the main vessel, the
/// reagents fed, and the products placed.
#[allow(clippy::too_many_arguments)]
fn finish_run(
    pb: &mut BenchBuilder,
    b: &Bench,
    mut run: Run,
    dests: &[Place<'_>],
    temp_k: f64,
    at: f64,
    measurements: &mut Vec<crate::Measurement>,
    observations: &mut Vec<crate::Observation>,
    t: &Tables,
    rng: &mut u64,
) -> Result<(), LabError> {
    let main = dests
        .iter()
        .find_map(|d| d.id)
        .ok_or_else(|| refusal("container"))?;
    measurements.push(record_thermometer(b, main, temp_k, at, rng)?);
    measurements.push(record_heat(b, main, run.heat_kj, at, rng)?);
    pb.fed_reagent_elements = std::mem::take(&mut run.fed);
    place(pb, &mut run, dests, observations, t)
}

fn plan(b: &Bench, op: &Operation, rng: &mut u64) -> Result<Plan, LabError> {
    let t = tables()?;
    let s = &t.settings;
    let mut pb = BenchBuilder::new(b);
    let mut measurements = Vec::new();
    let mut observations = Vec::new();
    let duration_s;

    match op {
        Operation::PourFood { from, to, mass_kg } => {
            if from == to || to.trim().is_empty() {
                return Err(refusal("container"));
            }
            lot(b, from)?;
            let dest = b.organic_lots.get(to).cloned();
            let taken = pb.keep_rest(from, *mass_kg, &t)?;
            let taken_kg = t.mass_kg(&taken).map_err(food_err)?;
            let out = core::pour_onto(dest.as_ref(), taken, &t).map_err(food_err)?;
            pb.put(to, out);
            duration_s = s.time.pour_s;
            measurements.push(measure(
                taken_kg,
                Unit::Kilogram,
                to,
                BALANCE,
                b.elapsed_s + duration_s,
                meter(b, BALANCE)?,
                rng,
            )?);
        }
        Operation::WeighFood { lot: id } => {
            let kg = t.mass_kg(lot(b, id)?).map_err(food_err)?;
            duration_s = s.time.weigh_s;
            measurements.push(measure(
                kg,
                Unit::Kilogram,
                id,
                BALANCE,
                b.elapsed_s + duration_s,
                meter(b, BALANCE)?,
                rng,
            )?);
        }
        Operation::MeltFood {
            sugar: src,
            sugar_kg,
            water_kg,
            temperature_k,
            liquor_to,
        } => {
            let dests = [Place {
                role: Role::Main,
                id: Some(liquor_to),
                trial: "melt",
            }];
            empty(b, &ids(&dests))?;
            let (taken, _) = core::take_kg(lot(b, src)?, *sugar_kg, &t).map_err(food_err)?;
            let run = sugar::melt(&taken, *water_kg, *temperature_k, &t).map_err(food_err)?;
            let _ = pb.keep_rest(src, *sugar_kg, &t)?;
            duration_s = s.time.setup_s + 1800.0;
            let at = b.elapsed_s + duration_s;
            finish_run(
                &mut pb,
                b,
                run,
                &dests,
                *temperature_k,
                at,
                &mut measurements,
                &mut observations,
                &t,
                rng,
            )?;
        }
        Operation::DefecateFood {
            juice,
            juice_kg,
            lime,
            lime_kg,
            temperature_k,
            hours,
            limed_to,
        } => {
            let dests = [Place {
                role: Role::Main,
                id: Some(limed_to),
                trial: "defecate",
            }];
            empty(b, &ids(&dests))?;
            let (j, _) = core::take_kg(lot(b, juice)?, *juice_kg, &t).map_err(food_err)?;
            let (l, _) = core::take_kg(lot(b, lime)?, *lime_kg, &t).map_err(food_err)?;
            let run = sugar::defecate(&j, &l, *temperature_k, *hours, &t).map_err(food_err)?;
            let _ = pb.keep_rest(juice, *juice_kg, &t)?;
            let _ = pb.keep_rest(lime, *lime_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            finish_run(
                &mut pb,
                b,
                run,
                &dests,
                *temperature_k,
                at,
                &mut measurements,
                &mut observations,
                &t,
                rng,
            )?;
        }
        Operation::CarbonateFood {
            limed,
            limed_kg,
            gas,
            gas_kg,
            temperature_k,
            hours,
            liquor_to,
            scum_to,
            gas_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(liquor_to),
                    trial: "carbonate",
                },
                Place {
                    role: Role::Residue,
                    id: Some(scum_to),
                    trial: "carbonate_scum",
                },
                Place {
                    role: Role::Vapour,
                    id: gas_to.as_deref(),
                    trial: "carbonate_gas",
                },
            ];
            empty(b, &ids(&dests))?;
            let (l, _) = core::take_kg(lot(b, limed)?, *limed_kg, &t).map_err(food_err)?;
            let run = sugar::carbonate(&l, *gas, *gas_kg, *temperature_k, *hours, &t)
                .map_err(food_err)?;
            let _ = pb.keep_rest(limed, *limed_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            finish_run(
                &mut pb,
                b,
                run,
                &dests,
                *temperature_k,
                at,
                &mut measurements,
                &mut observations,
                &t,
                rng,
            )?;
        }
        Operation::EvaporateFood {
            liquor,
            liquor_kg,
            target_brix,
            temperature_k,
            hours,
            syrup_to,
            scale_to,
            vapour_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(syrup_to),
                    trial: "evaporate",
                },
                Place {
                    role: Role::Residue,
                    id: scale_to.as_deref(),
                    trial: "evaporate_scale",
                },
                Place {
                    role: Role::Vapour,
                    id: vapour_to.as_deref(),
                    trial: "evaporate_vapour",
                },
            ];
            empty(b, &ids(&dests))?;
            let (l, _) = core::take_kg(lot(b, liquor)?, *liquor_kg, &t).map_err(food_err)?;
            let run =
                sugar::evaporate(&l, *target_brix, *temperature_k, *hours, &t).map_err(food_err)?;
            let _ = pb.keep_rest(liquor, *liquor_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            finish_run(
                &mut pb,
                b,
                run,
                &dests,
                *temperature_k,
                at,
                &mut measurements,
                &mut observations,
                &t,
                rng,
            )?;
        }
        Operation::FilterCharFood {
            liquor,
            liquor_kg,
            bed: bed_id,
            bed_kg,
            liquor_k,
            bed_k,
            hours,
            filtrate_to,
            spent_to,
            gas_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(filtrate_to),
                    trial: "filter",
                },
                Place {
                    role: Role::Residue,
                    id: Some(spent_to),
                    trial: "filter_spent",
                },
                Place {
                    role: Role::Vapour,
                    id: gas_to.as_deref(),
                    trial: "filter_gas",
                },
            ];
            empty(b, &ids(&dests))?;
            let (l, _) = core::take_kg(lot(b, liquor)?, *liquor_kg, &t).map_err(food_err)?;
            let (bd, _) = core::take_kg(lot(b, bed_id)?, *bed_kg, &t).map_err(food_err)?;
            let run = bed::char_filter(&l, &bd, *liquor_k, *bed_k, *hours, &t).map_err(food_err)?;
            let _ = pb.keep_rest(liquor, *liquor_kg, &t)?;
            let _ = pb.keep_rest(bed_id, *bed_kg, &t)?;
            duration_s = s.time.setup_s + hours * s.time.filter_hour_s;
            let at = b.elapsed_s + duration_s;
            finish_run(
                &mut pb,
                b,
                run,
                &dests,
                *liquor_k,
                at,
                &mut measurements,
                &mut observations,
                &t,
                rng,
            )?;
        }
        Operation::SweetenOffFood {
            bed: bed_id,
            bed_kg,
            water_kg,
            temperature_k,
            bed_to,
            sweet_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(bed_to),
                    trial: "sweeten_off",
                },
                Place {
                    role: Role::Liquor,
                    id: Some(sweet_to),
                    trial: "sweeten_off_water",
                },
            ];
            empty(b, &ids(&dests))?;
            let (bd, _) = core::take_kg(lot(b, bed_id)?, *bed_kg, &t).map_err(food_err)?;
            let run = bed::sweeten_off(&bd, *water_kg, *temperature_k, &t).map_err(food_err)?;
            let _ = pb.keep_rest(bed_id, *bed_kg, &t)?;
            duration_s = s.time.setup_s + 3600.0;
            let at = b.elapsed_s + duration_s;
            finish_run(
                &mut pb,
                b,
                run,
                &dests,
                *temperature_k,
                at,
                &mut measurements,
                &mut observations,
                &t,
                rng,
            )?;
        }
        Operation::RevivifyFood {
            bed: bed_id,
            bed_kg,
            kiln_k,
            hours,
            air_kg,
            revived_to,
            gas_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(revived_to),
                    trial: "revivify",
                },
                Place {
                    role: Role::Vapour,
                    id: gas_to.as_deref(),
                    trial: "revivify_gas",
                },
            ];
            empty(b, &ids(&dests))?;
            let (bd, _) = core::take_kg(lot(b, bed_id)?, *bed_kg, &t).map_err(food_err)?;
            let run = bed::revivify(&bd, *kiln_k, *hours, *air_kg, &t).map_err(food_err)?;
            let _ = pb.keep_rest(bed_id, *bed_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            finish_run(
                &mut pb,
                b,
                run,
                &dests,
                *kiln_k,
                at,
                &mut measurements,
                &mut observations,
                &t,
                rng,
            )?;
        }
        Operation::CrystalliseFood {
            liquor,
            liquor_kg,
            water_fraction,
            pan_k,
            cool_k,
            hours,
            wash_kg,
            crystals_to,
            syrup_to,
            vapour_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(crystals_to),
                    trial: "crystallise",
                },
                Place {
                    role: Role::Liquor,
                    id: Some(syrup_to),
                    trial: "crystallise_syrup",
                },
                Place {
                    role: Role::Vapour,
                    id: vapour_to.as_deref(),
                    trial: "crystallise_vapour",
                },
            ];
            empty(b, &ids(&dests))?;
            let (l, _) = core::take_kg(lot(b, liquor)?, *liquor_kg, &t).map_err(food_err)?;
            let run =
                sugar::crystallise(&l, *water_fraction, *pan_k, *cool_k, *hours, *wash_kg, &t)
                    .map_err(food_err)?;
            let _ = pb.keep_rest(liquor, *liquor_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            finish_run(
                &mut pb,
                b,
                run,
                &dests,
                *cool_k,
                at,
                &mut measurements,
                &mut observations,
                &t,
                rng,
            )?;
        }
        Operation::DryFood {
            wet,
            wet_kg,
            temperature_k,
            hours,
            dried_to,
            vapour_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(dried_to),
                    trial: "dry",
                },
                Place {
                    role: Role::Vapour,
                    id: vapour_to.as_deref(),
                    trial: "dry_vapour",
                },
            ];
            empty(b, &ids(&dests))?;
            let (w, _) = core::take_kg(lot(b, wet)?, *wet_kg, &t).map_err(food_err)?;
            let run = sugar::dry(&w, *temperature_k, *hours, &t).map_err(food_err)?;
            let _ = pb.keep_rest(wet, *wet_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            finish_run(
                &mut pb,
                b,
                run,
                &dests,
                *temperature_k,
                at,
                &mut measurements,
                &mut observations,
                &t,
                rng,
            )?;
        }
        Operation::TestFood { lot: id, test } => {
            let l = lot(b, id)?;
            let out = view::run_test(l, *test, &t).map_err(food_err)?;
            duration_s = test_seconds(*test, &s.time);
            let at = b.elapsed_s + duration_s;
            for (reading, value) in &out.readings {
                let (name, unit, scale) = match reading {
                    Reading::BrixFraction => (REFRACTOMETER, Unit::Fraction, 1.0),
                    Reading::PolarisationFraction => (POLARIMETER, Unit::Fraction, 1.0),
                    Reading::ReducingFraction => (REDUCING, Unit::Fraction, 1.0),
                    Reading::AlkalinityCao => (ALKALINITY, Unit::Fraction, 1.0),
                    Reading::ColourFraction => (COLORIMETER, Unit::Fraction, 1.0),
                    Reading::AshFraction => (ASH_BALANCE, Unit::Fraction, 1.0),
                    Reading::MoistureFraction | Reading::IgnitionLossFraction => {
                        (MOISTURE_BALANCE, Unit::Fraction, 1.0)
                    }
                    Reading::CharActivityFraction | Reading::CharSulphideFraction => {
                        (CHAR_TEST, Unit::Fraction, 1.0)
                    }
                    Reading::TitreMl => (BURETTE, Unit::CubicMetre, ML),
                };
                measurements.push(measure(
                    value * scale,
                    unit,
                    id,
                    name,
                    at,
                    meter(b, name)?,
                    rng,
                )?);
            }
            observations.push(obs(
                id,
                test_token(*test),
                view::observe(l, &t).map_err(food_err)?,
                out.verdict.map(verdict_token),
            ));
        }
        Operation::ObserveFood { lot: id } => {
            let l = lot(b, id)?;
            duration_s = s.time.observe_s;
            observations.push(obs(
                id,
                "look",
                view::observe(l, &t).map_err(food_err)?,
                None,
            ));
        }
        _ => {
            return Err(LabError::Invalid("not a food bench operation".into()));
        }
    }

    Ok(Plan {
        next: pb.next,
        duration_s,
        measurements,
        observations,
        evaluation: FoodEvaluation {
            operation: format!("{op:?}")
                .split('{')
                .next()
                .unwrap_or("food")
                .trim()
                .into(),
            materials: pb.materials,
            fed_reagent_elements: pb.fed_reagent_elements,
        },
    })
}

pub fn operation_seconds(_bench: &Bench, op: &Operation) -> Option<f64> {
    let s = data::settings().ok()?;
    Some(match op {
        Operation::PourFood { .. } => s.time.pour_s,
        Operation::WeighFood { .. } => s.time.weigh_s,
        Operation::MeltFood { .. } => s.time.setup_s + 1800.0,
        Operation::DefecateFood { hours, .. }
        | Operation::CarbonateFood { hours, .. }
        | Operation::EvaporateFood { hours, .. }
        | Operation::RevivifyFood { hours, .. }
        | Operation::CrystalliseFood { hours, .. }
        | Operation::DryFood { hours, .. } => s.time.setup_s + hours * 3600.0,
        Operation::FilterCharFood { hours, .. } => s.time.setup_s + hours * s.time.filter_hour_s,
        Operation::SweetenOffFood { .. } => s.time.setup_s + 3600.0,
        Operation::TestFood { test, .. } => test_seconds(*test, &s.time),
        Operation::ObserveFood { .. } => s.time.observe_s,
        _ => return None,
    })
}

impl Lab {
    /// FERM2-2 apparatus: sugar-house and bicarbonate bench.
    pub fn new_food(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new(bench, seed)?;
        lab.food_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-20-food".into();
        lab.manifest.models.push(data_fingerprint());
        lab.manifest.models.push(MODEL_TAG.into());
        Ok(lab)
    }

    pub(crate) fn apply_food(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.food_mode {
            return Err(LabError::Invalid(
                "use Lab::new_food for the sugar-house bench".into(),
            ));
        }
        let mut p = plan(b, op, rng)?;
        p.next.elapsed_s += p.duration_s;
        *b = p.next;
        r.time_s = p.duration_s;
        r.measurements.extend(p.measurements);
        r.observations.extend(p.observations);
        r.warnings
            .push(crate::Warning::Food(Box::new(p.evaluation)));
        Ok(())
    }
}
