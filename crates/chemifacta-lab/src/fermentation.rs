//! FERM1 sugar, starch and fermentation bench: pressing a sugar root, malt
//! and acid saccharification, yeast alcoholic fermentation, acetic
//! fermentation in a cask or a tower, the beer still, and the classical
//! analyses (polarimeter with Clerget's inversion, Fehling, Barfoed, iodine,
//! hydrometer, acid titration, barium test, methanol colour and
//! refractometer).
//!
//! All chemistry is delegated to `chemifacta_core::fermentation`; true
//! compositions and fed-reagent accounting stay in `Warning::Ferm`, redacted
//! by `StepResult::player_view`. Refusals return `LabError::Invalid("ferm:<code>")`.

use std::collections::BTreeMap;

use chemifacta_core::{
    fermentation::{
        self as core, FermError, Tables, data,
        view::{self, AppearanceCode, Reading, Test, Verdict},
    },
    organic::OrganicLot,
};
use serde::{Deserialize, Serialize};

use crate::{
    Bench, Calibration, Instrument, InstrumentKind, Lab, LabError, Operation, StepResult, Unit,
    instruments::measure,
};

pub const MODEL_TAG: &str = "FERM1-fermentation-bench-Wiley1910-AOAC1912-Thorpe1912-Pasteur1860";

pub const GRAIN: &str = "ferm-grain";
pub const MALT: &str = "ferm-malt";
pub const ROOT: &str = "ferm-root";
pub const TUBER: &str = "ferm-tuber";
pub const WOOD_SPIRIT: &str = "ferm-wood-spirit";
pub const WOOD_VINEGAR: &str = "ferm-wood-vinegar";

pub const BALANCE: &str = "ferm-balance";
pub const THERMOMETER: &str = "ferm-thermometer";
pub const POLARIMETER: &str = "ferm-polarimeter";
pub const BURETTE: &str = "ferm-burette";
pub const HYDROMETER: &str = "ferm-hydrometer";
pub const BALLING: &str = "ferm-balling-scale";
pub const REFRACTOMETER: &str = "ferm-refractometer";
pub const CALORIMETER: &str = "ferm-calorimeter";

// Derived values (instrument names).
pub const ETHANOL_FRACTION: &str = "ferm-ethanol-fraction";
pub const ACETIC_FRACTION: &str = "ferm-acetic-fraction";
pub const REDUCING_SUGAR: &str = "ferm-reducing-sugar";

/// Redacted backend truth of a fermentation bench step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FermEvaluation {
    pub operation: String,
    pub materials: BTreeMap<String, String>,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

impl FermEvaluation {
    /// Positive elemental adjustments for water, acid, chalk and air fed in
    /// from outside the stocked vessels.
    pub fn atmosphere_exchange(&self) -> impl Iterator<Item = (&String, f64)> {
        self.fed_reagent_elements.iter().map(|(k, v)| (k, *v))
    }
}

/// What the player observes (no composition): the look of a lot, a colour or
/// a precipitate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FermObservation {
    pub lot: String,
    pub trial: String,
    pub appearance_code: String,
    pub verdict_code: String,
}

pub fn data_fingerprint() -> String {
    let tables = include_str!("../../../data/ferm1/fermentation-tables.toml");
    let settings = include_str!("../../../data/ferm1/fermentation.toml");
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in tables.bytes().chain(settings.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    format!("FERM1-data-fnv1a64:{hash:016x}")
}

pub(crate) fn ferm_err(e: FermError) -> LabError {
    let code = match e {
        FermError::Refused(c) => c,
        FermError::Data(_) | FermError::Organic(_) => "bad",
    };
    LabError::Invalid(format!("ferm:{code}"))
}

pub fn refusal_code(error: &LabError) -> Option<&str> {
    match error {
        LabError::Invalid(msg) => msg.strip_prefix("ferm:"),
        _ => None,
    }
}

fn tables() -> Result<Tables, LabError> {
    Tables::builtin().map_err(ferm_err)
}

fn settings() -> Result<&'static data::Settings, LabError> {
    Ok(tables()?.settings)
}

fn refusal(code: &'static str) -> LabError {
    ferm_err(FermError::Refused(code))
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

/// Standard FERM1 bench [provisional stocks & instruments].
pub fn standard_bench() -> Result<Bench, LabError> {
    let t = tables()?;
    let st = &t.settings.bench;
    let ins = &t.settings.instruments;
    let mut bench = Bench::default();
    let stocks = [
        (GRAIN, core::grain_lot(st.grain_kg, "bench-stock", &t)),
        (MALT, core::malt_lot(st.malt_kg, "bench-stock", &t)),
        (ROOT, core::root_lot(st.root_kg, "bench-stock", &t)),
        (TUBER, core::tuber_lot(st.tuber_kg, "bench-stock", &t)),
        (
            WOOD_SPIRIT,
            core::wood_spirit_lot(st.wood_spirit_kg, "bench-stock", &t),
        ),
        (
            WOOD_VINEGAR,
            core::wood_vinegar_lot(st.wood_vinegar_kg, "bench-stock", &t),
        ),
    ];
    for (id, lot) in stocks {
        bench.organic_lots.insert(id.into(), lot.map_err(ferm_err)?);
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
            POLARIMETER,
            InstrumentKind::Balance,
            ins.polarimeter_resolution_deg,
            ins.polarimeter_random_deg,
        ),
        (
            BURETTE,
            InstrumentKind::Volume,
            ins.burette_resolution_ml * ML,
            ins.burette_random_ml * ML,
        ),
        (
            HYDROMETER,
            InstrumentKind::Hydrometer,
            ins.hydrometer_resolution,
            ins.hydrometer_random,
        ),
        (
            BALLING,
            InstrumentKind::Balance,
            ins.balling_resolution,
            ins.balling_random,
        ),
        (
            REFRACTOMETER,
            InstrumentKind::Balance,
            ins.refractometer_resolution / 100.0,
            ins.refractometer_random / 100.0,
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

pub fn ferm_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_ferm(standard_bench()?, seed)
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
    evaluation: FermEvaluation,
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
        let (taken, rest) = core::take_kg(&src, used_kg, t).map_err(ferm_err)?;
        if let Some(r) = rest {
            self.put(from, r);
        }
        Ok(taken)
    }
}

fn appearance_token(code: AppearanceCode) -> &'static str {
    match code {
        AppearanceCode::CerealGrain => "cereal_grain",
        AppearanceCode::MaltedCerealGrain => "malted_cereal_grain",
        AppearanceCode::FreshRoot => "fresh_root",
        AppearanceCode::FreshTuber => "fresh_tuber",
        AppearanceCode::SweetJuice => "sweet_juice",
        AppearanceCode::PressedPulp => "pressed_pulp",
        AppearanceCode::PaleMash => "pale_mash",
        AppearanceCode::CloudyBeer => "cloudy_beer",
        AppearanceCode::ClearSourLiquid => "clear_sour_liquid",
        AppearanceCode::DarkStillage => "dark_stillage",
        AppearanceCode::WhiteSludge => "white_sludge",
        AppearanceCode::ClearSpirit => "clear_spirit",
        AppearanceCode::Gas => "gas",
        AppearanceCode::WoodSpirit => "wood_spirit",
        AppearanceCode::DarkWoodVinegar => "dark_wood_vinegar",
    }
}

fn verdict_token(v: Verdict) -> &'static str {
    match v {
        Verdict::NoReduction => "no_reduction",
        Verdict::BarfoedQuickRed => "barfoed_quick_red",
        Verdict::BarfoedSlowRed => "barfoed_slow_red",
        Verdict::BarfoedNone => "barfoed_none",
        Verdict::IodineBlue => "iodine_blue",
        Verdict::IodineViolet => "iodine_violet",
        Verdict::IodineRedBrown => "iodine_red_brown",
        Verdict::IodineColourless => "iodine_colourless",
        Verdict::BariumPrecipitate => "barium_precipitate",
        Verdict::BariumClear => "barium_clear",
        Verdict::MethanolRed => "methanol_red",
        Verdict::MethanolReddishViolet => "methanol_reddish_violet",
        Verdict::MethanolViolet => "methanol_violet",
    }
}

fn test_token(t: Test) -> &'static str {
    match t {
        Test::Polarimeter { inverted: false } => "polarimeter",
        Test::Polarimeter { inverted: true } => "polarimeter_inverted",
        Test::Fehling { .. } => "fehling",
        Test::Barfoed => "barfoed",
        Test::Iodine => "iodine",
        Test::Gravity => "gravity",
        Test::TotalAcid => "total_acid",
        Test::VolatileAcid => "volatile_acid",
        Test::MineralAcid => "mineral_acid",
        Test::MethanolColour => "methanol_colour",
        Test::MethanolRefractometer => "methanol_refractometer",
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
        kind: crate::ObservationKind::Ferm(FermObservation {
            lot: lot_id.into(),
            trial: trial.into(),
            appearance_code: appearance_token(appearance).into(),
            verdict_code: verdict.unwrap_or("none").into(),
        }),
    }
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

fn derived(
    lot_id: &str,
    instrument: &str,
    value: f64,
    unit: Unit,
    scale: f64,
    source: &crate::Measurement,
    at_s: f64,
) -> crate::Measurement {
    let resolution = (source.resolution * scale).max(f64::MIN_POSITIVE);
    let standard_uncertainty = (source.standard_uncertainty * scale).max(resolution / 12.0_f64.sqrt());
    let maximum_error = (source.maximum_error * scale).max(standard_uncertainty);
    crate::Measurement {
        vessel: lot_id.into(),
        instrument: instrument.into(),
        time_s: at_s,
        value,
        unit,
        resolution,
        standard_uncertainty,
        maximum_error,
        calibration: source.calibration,
    }
}

fn test_seconds(test: Test, s: &data::Times) -> f64 {
    match test {
        Test::Polarimeter { inverted: false } => s.polarimeter_s,
        Test::Polarimeter { inverted: true } => s.clerget_s,
        Test::Fehling { .. } => s.fehling_s,
        Test::Barfoed => s.barfoed_s,
        Test::Iodine => s.iodine_s,
        Test::Gravity => s.gravity_s,
        Test::TotalAcid => s.titration_s,
        Test::VolatileAcid => s.titration_s + s.steam_distillation_s,
        Test::MineralAcid => s.mineral_s,
        Test::MethanolColour => s.methanol_colour_s,
        Test::MethanolRefractometer => s.refractometer_s,
    }
}

fn require_hours(hours: f64) -> Result<(), LabError> {
    if hours.is_finite() && hours > 0.0 {
        Ok(())
    } else {
        Err(refusal("hours_out_of_range"))
    }
}

fn plan(b: &Bench, op: &Operation, rng: &mut u64) -> Result<Plan, LabError> {
    let t = tables()?;
    let s = &t.settings;
    let mut pb = BenchBuilder::new(b);
    let mut measurements = Vec::new();
    let mut observations = Vec::new();
    let duration_s;

    match op {
        Operation::PourFerm { from, to, mass_kg } => {
            if from == to || to.trim().is_empty() {
                return Err(refusal("container"));
            }
            lot(b, from)?;
            let dest = b.organic_lots.get(to).cloned();
            let taken = pb.keep_rest(from, *mass_kg, &t)?;
            let taken_kg = t.mass_kg(&taken).map_err(ferm_err)?;
            let out = core::pour_onto(dest.as_ref(), taken, &t).map_err(ferm_err)?;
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
        Operation::WeighFerm { lot: id } => {
            let kg = t.mass_kg(lot(b, id)?).map_err(ferm_err)?;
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
        Operation::PressJuiceFerm {
            roots,
            root_kg,
            water_kg,
            juice_to,
            pulp_to,
        } => {
            empty(b, &[juice_to, pulp_to])?;
            let res =
                core::extract_juice(lot(b, roots)?, *root_kg, *water_kg, &t).map_err(ferm_err)?;
            let _ = pb.keep_rest(roots, *root_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            observations.push(obs(
                juice_to,
                "press_juice",
                view::observe(&res.juice),
                None,
            ));
            pb.put(juice_to, res.juice);
            pb.put(pulp_to, res.pulp);
            duration_s = s.time.setup_s + s.time.extract_s;
        }
        Operation::MashMaltFerm {
            base,
            base_kg,
            malt,
            malt_kg,
            water_kg,
            liquefy_k,
            rest_k,
            rest_hours,
            mash_to,
        } => {
            empty(b, &[mash_to])?;
            if base == malt {
                return Err(refusal("container"));
            }
            require_hours(*rest_hours)?;
            let res = core::saccharify_malt(
                lot(b, base)?,
                *base_kg,
                lot(b, malt)?,
                *malt_kg,
                *water_kg,
                *liquefy_k,
                *rest_k,
                *rest_hours,
                &t,
            )
            .map_err(ferm_err)?;
            let _ = pb.keep_rest(base, *base_kg, &t)?;
            let _ = pb.keep_rest(malt, *malt_kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            observations.push(obs(mash_to, "mash", view::observe(&res.mash), None));
            pb.put(mash_to, res.mash);
            duration_s = s.time.setup_s + (s.mash.liquefy_hours + rest_hours) * 3600.0;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, mash_to, *liquefy_k, t_at, rng)?);
            measurements.push(record_thermometer(b, mash_to, *rest_k, t_at, rng)?);
        }
        Operation::CookAcidFerm {
            source,
            kg,
            h2so4_kg,
            water_kg,
            temperature_k,
            hours,
            caco3_kg,
            mash_to,
            sludge_to,
            gas_to,
        } => {
            empty(b, &[mash_to])?;
            require_hours(*hours)?;
            let res = core::saccharify_acid(
                lot(b, source)?,
                *kg,
                *h2so4_kg,
                *water_kg,
                *temperature_k,
                *hours,
                *caco3_kg,
                &t,
            )
            .map_err(ferm_err)?;
            let mut others: Vec<&str> = vec![mash_to];
            if res.sludge.is_some() {
                others.push(sludge_to.as_deref().ok_or_else(|| refusal("container"))?);
            }
            if res.gas.is_some() {
                others.push(gas_to.as_deref().ok_or_else(|| refusal("container"))?);
            }
            empty(b, &others)?;
            let _ = pb.keep_rest(source, *kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            observations.push(obs(mash_to, "acid_cook", view::observe(&res.mash), None));
            pb.put(mash_to, res.mash);
            if let (Some(l), Some(id)) = (res.sludge, sludge_to.as_deref()) {
                pb.put(id, l);
            }
            if let (Some(l), Some(id)) = (res.gas, gas_to.as_deref()) {
                pb.put(id, l);
            }
            duration_s = s.time.setup_s + hours * 3600.0;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, mash_to, *temperature_k, t_at, rng)?);
        }
        Operation::FermentAlcoholFerm {
            must,
            kg,
            strain,
            temperature_k,
            hours,
            beer_to,
            gas_to,
        } => {
            empty(b, &[beer_to, gas_to])?;
            require_hours(*hours)?;
            let res =
                core::ferment_alcohol(lot(b, must)?, *kg, *strain, *temperature_k, *hours, &t)
                    .map_err(ferm_err)?;
            let _ = pb.keep_rest(must, *kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            observations.push(obs(beer_to, "ferment", view::observe(&res.beer), None));
            pb.put(beer_to, res.beer);
            pb.put(gas_to, res.gas);
            duration_s = s.time.setup_s + hours * 3600.0;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, beer_to, *temperature_k, t_at, rng)?);
            measurements.push(measure(
                res.heat_kj * 1000.0,
                Unit::Joule,
                beer_to,
                CALORIMETER,
                t_at,
                meter(b, CALORIMETER)?,
                rng,
            )?);
        }
        Operation::FermentAceticFerm {
            liquor,
            kg,
            strain,
            method,
            temperature_k,
            hours,
            vinegar_to,
            gas_to,
        } => {
            empty(b, &[vinegar_to, gas_to])?;
            require_hours(*hours)?;
            let res = core::ferment_acetic(
                lot(b, liquor)?,
                *kg,
                *strain,
                *method,
                *temperature_k,
                *hours,
                &t,
            )
            .map_err(ferm_err)?;
            let _ = pb.keep_rest(liquor, *kg, &t)?;
            pb.fed_reagent_elements = res.fed_reagent_elements;
            observations.push(obs(vinegar_to, "acetic", view::observe(&res.vinegar), None));
            pb.put(vinegar_to, res.vinegar);
            pb.put(gas_to, res.gas);
            duration_s = s.time.setup_s + hours * 3600.0;
            let t_at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(
                b,
                vinegar_to,
                *temperature_k,
                t_at,
                rng,
            )?);
        }
        Operation::StripBeerFerm {
            beer,
            kg,
            spirit_to,
            stillage_to,
        } => {
            empty(b, &[spirit_to, stillage_to])?;
            let res = core::strip_beer(lot(b, beer)?, *kg, &t).map_err(ferm_err)?;
            let _ = pb.keep_rest(beer, *kg, &t)?;
            observations.push(obs(spirit_to, "strip", view::observe(&res.spirit), None));
            pb.put(spirit_to, res.spirit);
            pb.put(stillage_to, res.stillage);
            duration_s = s.time.setup_s + s.time.strip_s;
        }
        Operation::TestFerm { lot: id, test } => {
            let l = lot(b, id)?;
            let out = view::run_test(l, *test, &t).map_err(ferm_err)?;
            duration_s = test_seconds(*test, &s.time);
            let t_at = b.elapsed_s + duration_s;
            for (reading, value) in &out.readings {
                let (name, unit, scale) = match reading {
                    Reading::RotationDegrees => (POLARIMETER, Unit::Degree, 1.0),
                    Reading::FehlingTitreMl | Reading::AcidTitreMl => {
                        (BURETTE, Unit::CubicMetre, ML)
                    }
                    Reading::SpecificGravity => (HYDROMETER, Unit::SpecificGravity, 1.0),
                    Reading::BallingFraction => (BALLING, Unit::Fraction, 1.0),
                    Reading::RefractometerScale => (REFRACTOMETER, Unit::Fraction, 0.01),
                };
                let m = measure(
                    value * scale,
                    unit,
                    id,
                    name,
                    t_at,
                    meter(b, name)?,
                    rng,
                )?;
                match reading {
                    Reading::SpecificGravity
                        if l.material == core::SPIRIT_RECORD
                            || l.material == core::BEER_RECORD =>
                    {
                        if let Ok((strength, per_gravity)) =
                            chemifacta_core::organic_still::binary::strength_from_gravity(m.value)
                        {
                            measurements.push(derived(
                                id,
                                ETHANOL_FRACTION,
                                strength,
                                Unit::Fraction,
                                per_gravity,
                                &m,
                                t_at,
                            ));
                        }
                    }
                    Reading::AcidTitreMl => {
                        let per_m3 = (1.0 / ML) * 0.1e-3 * t.mm.acetic * 1000.0
                            / t.settings.analysis.titration_sample_g;
                        measurements.push(derived(
                            id,
                            ACETIC_FRACTION,
                            m.value * per_m3,
                            Unit::Fraction,
                            per_m3,
                            &m,
                            t_at,
                        ));
                    }
                    Reading::FehlingTitreMl => {
                        if let Test::Fehling { dilution } = *test
                            && m.value > 0.0
                        {
                            let k =
                                (t.sourced.sugars.fehling_ratios[0] / 10.0) * dilution * 1000.0;
                            let sugar_kg_m3 = (k * ML) / m.value;
                            let slope = sugar_kg_m3 / m.value;
                            measurements.push(derived(
                                id,
                                REDUCING_SUGAR,
                                sugar_kg_m3,
                                Unit::KilogramPerCubicMetre,
                                slope,
                                &m,
                                t_at,
                            ));
                        }
                    }
                    _ => {}
                }
                measurements.push(m);
            }
            observations.push(obs(
                id,
                test_token(*test),
                view::observe(l),
                out.verdict.map(verdict_token),
            ));
        }
        Operation::ObserveFerm { lot: id } => {
            let l = lot(b, id)?;
            duration_s = s.time.observe_s;
            observations.push(obs(id, "look", view::observe(l), None));
        }
        _ => {
            return Err(LabError::Invalid(
                "not a fermentation bench operation".into(),
            ));
        }
    }

    Ok(Plan {
        next: pb.next,
        duration_s,
        measurements,
        observations,
        evaluation: FermEvaluation {
            operation: format!("{op:?}")
                .split('{')
                .next()
                .unwrap_or("ferm")
                .trim()
                .into(),
            materials: pb.materials,
            fed_reagent_elements: pb.fed_reagent_elements,
        },
    })
}

pub fn operation_seconds(_bench: &Bench, op: &Operation) -> Option<f64> {
    let s = settings().ok()?;
    Some(match op {
        Operation::PourFerm { .. } => s.time.pour_s,
        Operation::WeighFerm { .. } => s.time.weigh_s,
        Operation::PressJuiceFerm { .. } => s.time.setup_s + s.time.extract_s,
        Operation::MashMaltFerm { rest_hours, .. } => {
            s.time.setup_s + (s.mash.liquefy_hours + rest_hours) * 3600.0
        }
        Operation::CookAcidFerm { hours, .. }
        | Operation::FermentAlcoholFerm { hours, .. }
        | Operation::FermentAceticFerm { hours, .. } => s.time.setup_s + hours * 3600.0,
        Operation::StripBeerFerm { .. } => s.time.setup_s + s.time.strip_s,
        Operation::TestFerm { test, .. } => test_seconds(*test, &s.time),
        Operation::ObserveFerm { .. } => s.time.observe_s,
        _ => return None,
    })
}

impl Lab {
    /// FERM1 apparatus: sugar, starch and fermentation bench.
    pub fn new_ferm(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new(bench, seed)?;
        lab.ferm_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-18-ferm".into();
        lab.manifest.models.push(data_fingerprint());
        lab.manifest.models.push(MODEL_TAG.into());
        Ok(lab)
    }

    pub(crate) fn apply_ferm(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.ferm_mode {
            return Err(LabError::Invalid(
                "use Lab::new_ferm for the fermentation bench".into(),
            ));
        }
        let mut p = plan(b, op, rng)?;
        p.next.elapsed_s += p.duration_s;
        *b = p.next;
        r.time_s = p.duration_s;
        r.measurements.extend(p.measurements);
        r.observations.extend(p.observations);
        r.warnings
            .push(crate::Warning::Ferm(Box::new(p.evaluation)));
        Ok(())
    }
}
