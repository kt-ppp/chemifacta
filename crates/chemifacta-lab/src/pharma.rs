//! FERM2 medicinal-chemicals bench: carboxylating sodium phenate (Kolbe, Schmitt),
//! acidifying, crystallising, drying, acetanilide, acetylsalicylic acid, methyl
//! salicylate, ether by Boullay's process, chloroform from alcohol or acetone and
//! bleaching powder, rectifying, and the classical tests of the pharmacopoeia.
//!
//! All chemistry is delegated to `chemifacta_core::pharma`; true compositions and
//! fed-reagent accounting stay in `Warning::Pharma`, redacted by
//! `StepResult::player_view`. Refusals return `LabError::Invalid("pharma:<code>")`.

use std::collections::BTreeMap;

use chemifacta_core::{
    organic::OrganicLot,
    pharma::{
        self as core, PharmaError, Role, Run, Stock, Tables, data, process,
        view::{self, AppearanceCode, Reading, Test, Verdict},
    },
};
use serde::{Deserialize, Serialize};

use crate::{
    Bench, Calibration, Instrument, InstrumentKind, Lab, LabError, Operation, StepResult, Unit,
    instruments::measure,
};

pub const MODEL_TAG: &str = "FERM2-pharma-bench-USP9-Thorpe1912-Barrowcliff1921";

pub const PHENOL: &str = "pharma-phenol";
pub const ANILINE: &str = "pharma-aniline";
pub const ACETIC: &str = "pharma-acetic-acid";
pub const ANHYDRIDE: &str = "pharma-acetic-anhydride";
pub const METHANOL: &str = "pharma-methanol";
pub const ETHANOL: &str = "pharma-ethanol";
pub const ACETONE: &str = "pharma-acetone";
pub const BLEACHING: &str = "pharma-bleaching-powder";

pub const BALANCE: &str = "pharma-balance";
pub const THERMOMETER: &str = "pharma-thermometer";
pub const MELTING_APPARATUS: &str = "pharma-melting-point-apparatus";
pub const BURETTE: &str = "pharma-burette";
pub const HYDROMETER: &str = "pharma-hydrometer";
pub const ASH_BALANCE: &str = "pharma-ash-balance";
pub const CALORIMETER: &str = "pharma-calorimeter";

/// Redacted backend truth of a pharma bench step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PharmaEvaluation {
    pub operation: String,
    pub materials: BTreeMap<String, String>,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

impl PharmaEvaluation {
    /// Positive elemental adjustments for the reagents fed in from outside the
    /// stocked vessels (alkali, acid, water, carbon dioxide, iron of a vessel).
    pub fn atmosphere_exchange(&self) -> impl Iterator<Item = (&String, f64)> {
        self.fed_reagent_elements.iter().map(|(k, v)| (k, *v))
    }
}

/// What the player observes (no composition): the look of a lot, a colour or a
/// precipitate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PharmaObservation {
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
    format!("FERM2-data-fnv1a64:{hash:016x}")
}

pub(crate) fn pharma_err(e: PharmaError) -> LabError {
    let code = match e {
        PharmaError::Refused(c) => c,
        PharmaError::Data(_) | PharmaError::Organic(_) => "bad",
    };
    LabError::Invalid(format!("pharma:{code}"))
}

pub fn refusal_code(error: &LabError) -> Option<&str> {
    match error {
        LabError::Invalid(msg) => msg.strip_prefix("pharma:"),
        _ => None,
    }
}

fn tables() -> Result<Tables, LabError> {
    Tables::builtin().map_err(pharma_err)
}

fn refusal(code: &'static str) -> LabError {
    pharma_err(PharmaError::Refused(code))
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

/// Standard FERM2 bench [provisional stocks & instruments].
pub fn standard_bench() -> Result<Bench, LabError> {
    let t = tables()?;
    let st = &t.settings.bench;
    let ins = &t.settings.instruments;
    let mut bench = Bench::default();
    let stocks = [
        (PHENOL, Stock::Phenol, st.phenol_kg),
        (ANILINE, Stock::Aniline, st.aniline_kg),
        (ACETIC, Stock::GlacialAceticAcid, st.acetic_kg),
        (ANHYDRIDE, Stock::AceticAnhydride, st.anhydride_kg),
        (METHANOL, Stock::Methanol, st.methanol_kg),
        (ETHANOL, Stock::Ethanol90, st.ethanol_kg),
        (ACETONE, Stock::Acetone, st.acetone_kg),
        (BLEACHING, Stock::BleachingPowder, st.bleaching_kg),
    ];
    for (id, kind, kg) in stocks {
        bench
            .organic_lots
            .insert(id.into(), core::stock(kind, kg, &t).map_err(pharma_err)?);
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
            MELTING_APPARATUS,
            InstrumentKind::Thermometer,
            ins.melting_resolution_k,
            ins.melting_random_k,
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
            ASH_BALANCE,
            InstrumentKind::Balance,
            ins.ash_resolution_fraction,
            ins.ash_random_fraction,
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

pub fn pharma_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_pharma(standard_bench()?, seed)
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
    evaluation: PharmaEvaluation,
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
        let (taken, rest) = core::take_kg(&src, used_kg, t).map_err(pharma_err)?;
        if let Some(r) = rest {
            self.put(from, r);
        }
        Ok(taken)
    }
}

fn appearance_token(code: AppearanceCode) -> &'static str {
    match code {
        AppearanceCode::WhitePowder => "white_powder",
        AppearanceCode::BrownCake => "brown_cake",
        AppearanceCode::WhiteCrystals => "white_crystals",
        AppearanceCode::TintedCrystals => "tinted_crystals",
        AppearanceCode::DampCrystals => "damp_crystals",
        AppearanceCode::Paste => "paste",
        AppearanceCode::ClearMobileLiquid => "clear_mobile_liquid",
        AppearanceCode::ClearLiquid => "clear_liquid",
        AppearanceCode::ClearHeavyLiquid => "clear_heavy_liquid",
        AppearanceCode::CloudyLiquid => "cloudy_liquid",
        AppearanceCode::DarkLiquid => "dark_liquid",
        AppearanceCode::Gas => "gas",
    }
}

fn verdict_token(v: Verdict) -> &'static str {
    match v {
        Verdict::FerricViolet => "ferric_violet",
        Verdict::FerricFaintViolet => "ferric_faint_violet",
        Verdict::FerricNoColour => "ferric_no_colour",
        Verdict::LitmusAcid => "litmus_acid",
        Verdict::LitmusAlkaline => "litmus_alkaline",
        Verdict::LitmusNeutral => "litmus_neutral",
        Verdict::ChlorideTurbid => "chloride_turbid",
        Verdict::ChlorideClear => "chloride_clear",
        Verdict::AldehydeReduces => "aldehyde_reduces",
        Verdict::AldehydeNoReaction => "aldehyde_no_reaction",
    }
}

fn test_token(t: Test) -> &'static str {
    match t {
        Test::MeltingPoint => "melting_point",
        Test::FerricChloride => "ferric_chloride",
        Test::AshResidue => "ash_residue",
        Test::AcidTitration => "acid_titration",
        Test::Gravity => "gravity",
        Test::Litmus => "litmus",
        Test::Chloride => "chloride",
        Test::Aldehyde => "aldehyde",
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
        kind: crate::ObservationKind::Pharma(PharmaObservation {
            lot: lot_id.into(),
            trial: trial.into(),
            appearance_code: appearance_token(appearance).into(),
            verdict_code: verdict.unwrap_or("none").into(),
        }),
    }
}

fn test_seconds(test: Test, s: &data::Times) -> f64 {
    match test {
        Test::MeltingPoint => s.melting_s,
        Test::FerricChloride => s.iron_s,
        Test::AshResidue => s.ash_s,
        Test::AcidTitration => s.titration_s,
        Test::Gravity => s.gravity_s,
        Test::Litmus => s.acid_s,
        Test::Chloride => s.chloride_s,
        Test::Aldehyde => s.aldehyde_s,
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
        if t.mass_kg(&l).map_err(pharma_err)? <= 1e-12 {
            continue;
        }
        let id = d.id.ok_or_else(|| refusal("container"))?;
        if matches!(
            d.role,
            Role::Main | Role::Liquor | Role::Distillate | Role::Residue | Role::Forerun
        ) && let Ok(a) = view::observe(&l, t)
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

fn require_hours(hours: f64) -> Result<(), LabError> {
    if hours.is_finite() && hours > 0.0 {
        Ok(())
    } else {
        Err(refusal("hours_out_of_range"))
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

fn plan(b: &Bench, op: &Operation, rng: &mut u64) -> Result<Plan, LabError> {
    let t = tables()?;
    let s = &t.settings;
    let mut pb = BenchBuilder::new(b);
    let mut measurements = Vec::new();
    let mut observations = Vec::new();
    let duration_s;

    match op {
        Operation::PourPharma { from, to, mass_kg } => {
            if from == to || to.trim().is_empty() {
                return Err(refusal("container"));
            }
            lot(b, from)?;
            let dest = b.organic_lots.get(to).cloned();
            let taken = pb.keep_rest(from, *mass_kg, &t)?;
            let taken_kg = t.mass_kg(&taken).map_err(pharma_err)?;
            let out = core::pour_onto(dest.as_ref(), taken, &t).map_err(pharma_err)?;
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
        Operation::WeighPharma { lot: id } => {
            let kg = t.mass_kg(lot(b, id)?).map_err(pharma_err)?;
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
        Operation::CarboxylatePharma {
            phenol,
            phenol_kg,
            naoh_kg,
            route,
            temperature_k,
            pressure_pa,
            hours,
            cake_to,
            distillate_to,
        } => {
            require_hours(*hours)?;
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(cake_to),
                    trial: "carboxylate",
                },
                Place {
                    role: Role::Distillate,
                    id: Some(distillate_to),
                    trial: "carboxylate_distillate",
                },
            ];
            empty(b, &ids(&dests))?;
            let (taken, _) = core::take_kg(lot(b, phenol)?, *phenol_kg, &t).map_err(pharma_err)?;
            let mut run = process::carboxylate(
                &taken,
                *naoh_kg,
                *route,
                *temperature_k,
                *pressure_pa,
                *hours,
                &t,
            )
            .map_err(pharma_err)?;
            let _ = pb.keep_rest(phenol, *phenol_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, cake_to, *temperature_k, at, rng)?);
            measurements.push(record_heat(b, cake_to, run.heat_kj, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::AcidifyPharma {
            cake,
            cake_kg,
            acid,
            acid_kg,
            water_kg,
            temperature_k,
            crystals_to,
            liquor_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(crystals_to),
                    trial: "acidify",
                },
                Place {
                    role: Role::Liquor,
                    id: Some(liquor_to),
                    trial: "acidify_liquor",
                },
            ];
            empty(b, &ids(&dests))?;
            let (taken, _) = core::take_kg(lot(b, cake)?, *cake_kg, &t).map_err(pharma_err)?;
            let mut run = process::acidify(&taken, *acid, *acid_kg, *water_kg, *temperature_k, &t)
                .map_err(pharma_err)?;
            let _ = pb.keep_rest(cake, *cake_kg, &t)?;
            duration_s = s.time.setup_s + 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, crystals_to, *temperature_k, at, rng)?);
            measurements.push(record_heat(b, crystals_to, run.heat_kj, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::RecrystallisePharma {
            crude,
            crude_kg,
            solvent,
            solvent_kg,
            hot_k,
            cool_k,
            hours,
            crystals_to,
            liquor_to,
            residue_to,
        } => {
            require_hours(*hours)?;
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(crystals_to),
                    trial: "recrystallise",
                },
                Place {
                    role: Role::Liquor,
                    id: Some(liquor_to),
                    trial: "recrystallise_liquor",
                },
                Place {
                    role: Role::Residue,
                    id: residue_to.as_deref(),
                    trial: "recrystallise_residue",
                },
            ];
            empty(b, &ids(&dests))?;
            let (taken, _) = core::take_kg(lot(b, crude)?, *crude_kg, &t).map_err(pharma_err)?;
            let mut run =
                process::recrystallise(&taken, *solvent, *solvent_kg, *hot_k, *cool_k, *hours, &t)
                    .map_err(pharma_err)?;
            let _ = pb.keep_rest(crude, *crude_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, crystals_to, *hot_k, at, rng)?);
            measurements.push(record_thermometer(b, crystals_to, *cool_k, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::DryPharma {
            wet,
            temperature_k,
            hours,
            dried_to,
            vapour_to,
        } => {
            require_hours(*hours)?;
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
            let mut run =
                process::dry(lot(b, wet)?, *temperature_k, *hours, &t).map_err(pharma_err)?;
            pb.next.organic_lots.remove(wet);
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, dried_to, *temperature_k, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::AcetylateAnilinePharma {
            aniline,
            aniline_kg,
            acetic,
            acetic_kg,
            temperature_k,
            hours,
            open,
            crude_to,
            vapour_to,
        } => {
            require_hours(*hours)?;
            if aniline == acetic {
                return Err(refusal("container"));
            }
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(crude_to),
                    trial: "acetanilide",
                },
                Place {
                    role: Role::Vapour,
                    id: vapour_to.as_deref(),
                    trial: "acetanilide_vapour",
                },
            ];
            empty(b, &ids(&dests))?;
            let (a, _) = core::take_kg(lot(b, aniline)?, *aniline_kg, &t).map_err(pharma_err)?;
            let (c, _) = core::take_kg(lot(b, acetic)?, *acetic_kg, &t).map_err(pharma_err)?;
            let mut run = process::acetylate_aniline(&a, &c, *temperature_k, *hours, *open, &t)
                .map_err(pharma_err)?;
            let _ = pb.keep_rest(aniline, *aniline_kg, &t)?;
            let _ = pb.keep_rest(acetic, *acetic_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, crude_to, *temperature_k, at, rng)?);
            measurements.push(record_heat(b, crude_to, run.heat_kj, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::AcetylateSalicylicPharma {
            acid,
            acid_kg,
            anhydride,
            anhydride_kg,
            catalyst_kg,
            iron_vessel,
            temperature_k,
            hours,
            mix_to,
            vapour_to,
        } => {
            require_hours(*hours)?;
            if acid == anhydride {
                return Err(refusal("container"));
            }
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(mix_to),
                    trial: "aspirin",
                },
                Place {
                    role: Role::Vapour,
                    id: vapour_to.as_deref(),
                    trial: "aspirin_vapour",
                },
            ];
            empty(b, &ids(&dests))?;
            let (a, _) = core::take_kg(lot(b, acid)?, *acid_kg, &t).map_err(pharma_err)?;
            let (c, _) =
                core::take_kg(lot(b, anhydride)?, *anhydride_kg, &t).map_err(pharma_err)?;
            let mut run = process::acetylate_salicylic(
                &a,
                &c,
                *catalyst_kg,
                *iron_vessel,
                *temperature_k,
                *hours,
                &t,
            )
            .map_err(pharma_err)?;
            let _ = pb.keep_rest(acid, *acid_kg, &t)?;
            let _ = pb.keep_rest(anhydride, *anhydride_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, mix_to, *temperature_k, at, rng)?);
            measurements.push(record_heat(b, mix_to, run.heat_kj, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::DrownPharma {
            mix,
            mix_kg,
            water_kg,
            temperature_k,
            crystals_to,
            liquor_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(crystals_to),
                    trial: "drown",
                },
                Place {
                    role: Role::Liquor,
                    id: Some(liquor_to),
                    trial: "drown_liquor",
                },
            ];
            empty(b, &ids(&dests))?;
            let (taken, _) = core::take_kg(lot(b, mix)?, *mix_kg, &t).map_err(pharma_err)?;
            let mut run =
                process::drown(&taken, *water_kg, *temperature_k, &t).map_err(pharma_err)?;
            let _ = pb.keep_rest(mix, *mix_kg, &t)?;
            duration_s = s.time.setup_s + 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, crystals_to, *temperature_k, at, rng)?);
            measurements.push(record_heat(b, crystals_to, run.heat_kj, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::EsterifyPharma {
            acid,
            acid_kg,
            methanol,
            methanol_kg,
            catalyst_kg,
            temperature_k,
            hours,
            mix_to,
        } => {
            require_hours(*hours)?;
            if acid == methanol {
                return Err(refusal("container"));
            }
            let dests = [Place {
                role: Role::Main,
                id: Some(mix_to),
                trial: "ester",
            }];
            empty(b, &ids(&dests))?;
            let (a, _) = core::take_kg(lot(b, acid)?, *acid_kg, &t).map_err(pharma_err)?;
            let (m, _) = core::take_kg(lot(b, methanol)?, *methanol_kg, &t).map_err(pharma_err)?;
            let mut run = process::esterify(&a, &m, *catalyst_kg, *temperature_k, *hours, &t)
                .map_err(pharma_err)?;
            let _ = pb.keep_rest(acid, *acid_kg, &t)?;
            let _ = pb.keep_rest(methanol, *methanol_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, mix_to, *temperature_k, at, rng)?);
            measurements.push(record_heat(b, mix_to, run.heat_kj, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::EtherPharma {
            alcohol,
            alcohol_kg,
            acid_kg,
            temperature_k,
            hours,
            crude_to,
            pot_to,
            vapour_to,
        } => {
            require_hours(*hours)?;
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(crude_to),
                    trial: "ether",
                },
                Place {
                    role: Role::Residue,
                    id: Some(pot_to),
                    trial: "ether_pot",
                },
                Place {
                    role: Role::Vapour,
                    id: vapour_to.as_deref(),
                    trial: "ether_vapour",
                },
            ];
            empty(b, &ids(&dests))?;
            let (taken, _) =
                core::take_kg(lot(b, alcohol)?, *alcohol_kg, &t).map_err(pharma_err)?;
            let mut run = process::etherify(&taken, *acid_kg, *temperature_k, *hours, &t)
                .map_err(pharma_err)?;
            let _ = pb.keep_rest(alcohol, *alcohol_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, crude_to, *temperature_k, at, rng)?);
            measurements.push(record_heat(b, crude_to, run.heat_kj, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::ChloroformPharma {
            substrate,
            substrate_kg,
            powder,
            powder_kg,
            water_kg,
            temperature_k,
            hours,
            crude_to,
            residue_to,
            vapour_to,
        } => {
            require_hours(*hours)?;
            if substrate == powder {
                return Err(refusal("container"));
            }
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(crude_to),
                    trial: "chloroform",
                },
                Place {
                    role: Role::Residue,
                    id: Some(residue_to),
                    trial: "chloroform_residue",
                },
                Place {
                    role: Role::Vapour,
                    id: vapour_to.as_deref(),
                    trial: "chloroform_vapour",
                },
            ];
            empty(b, &ids(&dests))?;
            let (a, _) =
                core::take_kg(lot(b, substrate)?, *substrate_kg, &t).map_err(pharma_err)?;
            let (p, _) = core::take_kg(lot(b, powder)?, *powder_kg, &t).map_err(pharma_err)?;
            let mut run = process::chloroform_run(&a, &p, *water_kg, *temperature_k, *hours, &t)
                .map_err(pharma_err)?;
            let _ = pb.keep_rest(substrate, *substrate_kg, &t)?;
            let _ = pb.keep_rest(powder, *powder_kg, &t)?;
            duration_s = s.time.setup_s + hours * 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, crude_to, *temperature_k, at, rng)?);
            measurements.push(record_heat(b, crude_to, run.heat_kj, at, rng)?);
            pb.fed_reagent_elements = std::mem::take(&mut run.fed);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::RectifyPharma {
            crude,
            crude_kg,
            low_k,
            high_k,
            main_to,
            forerun_to,
            pot_to,
            vapour_to,
        } => {
            let dests = [
                Place {
                    role: Role::Main,
                    id: Some(main_to),
                    trial: "rectify",
                },
                Place {
                    role: Role::Forerun,
                    id: forerun_to.as_deref(),
                    trial: "rectify_forerun",
                },
                Place {
                    role: Role::Residue,
                    id: pot_to.as_deref(),
                    trial: "rectify_pot",
                },
                Place {
                    role: Role::Vapour,
                    id: vapour_to.as_deref(),
                    trial: "rectify_vapour",
                },
            ];
            empty(b, &ids(&dests))?;
            let (taken, _) = core::take_kg(lot(b, crude)?, *crude_kg, &t).map_err(pharma_err)?;
            let mut run = process::rectify(&taken, *low_k, *high_k, &t).map_err(pharma_err)?;
            let _ = pb.keep_rest(crude, *crude_kg, &t)?;
            duration_s = s.time.setup_s + 3600.0;
            let at = b.elapsed_s + duration_s;
            measurements.push(record_thermometer(b, main_to, *low_k, at, rng)?);
            measurements.push(record_thermometer(b, main_to, *high_k, at, rng)?);
            place(&mut pb, &mut run, &dests, &mut observations, &t)?;
        }
        Operation::TestPharma { lot: id, test } => {
            let l = lot(b, id)?;
            let out = view::run_test(l, *test, &t).map_err(pharma_err)?;
            duration_s = test_seconds(*test, &s.time);
            let at = b.elapsed_s + duration_s;
            for (reading, value) in &out.readings {
                let (name, unit, scale) = match reading {
                    Reading::MeltingPointKelvin => (MELTING_APPARATUS, Unit::Kelvin, 1.0),
                    Reading::AshFraction => (ASH_BALANCE, Unit::Fraction, 1.0),
                    Reading::AcidTitreMl => (BURETTE, Unit::CubicMetre, ML),
                    Reading::SpecificGravity => (HYDROMETER, Unit::SpecificGravity, 1.0),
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
                view::observe(l, &t).map_err(pharma_err)?,
                out.verdict.map(verdict_token),
            ));
        }
        Operation::ObservePharma { lot: id } => {
            let l = lot(b, id)?;
            duration_s = s.time.observe_s;
            observations.push(obs(
                id,
                "look",
                view::observe(l, &t).map_err(pharma_err)?,
                None,
            ));
        }
        _ => {
            return Err(LabError::Invalid("not a pharma bench operation".into()));
        }
    }

    Ok(Plan {
        next: pb.next,
        duration_s,
        measurements,
        observations,
        evaluation: PharmaEvaluation {
            operation: format!("{op:?}")
                .split('{')
                .next()
                .unwrap_or("pharma")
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
        Operation::PourPharma { .. } => s.time.pour_s,
        Operation::WeighPharma { .. } => s.time.weigh_s,
        Operation::CarboxylatePharma { hours, .. }
        | Operation::RecrystallisePharma { hours, .. }
        | Operation::DryPharma { hours, .. }
        | Operation::AcetylateAnilinePharma { hours, .. }
        | Operation::AcetylateSalicylicPharma { hours, .. }
        | Operation::EsterifyPharma { hours, .. }
        | Operation::EtherPharma { hours, .. }
        | Operation::ChloroformPharma { hours, .. } => s.time.setup_s + hours * 3600.0,
        Operation::AcidifyPharma { .. }
        | Operation::DrownPharma { .. }
        | Operation::RectifyPharma { .. } => s.time.setup_s + 3600.0,
        Operation::TestPharma { test, .. } => test_seconds(*test, &s.time),
        Operation::ObservePharma { .. } => s.time.observe_s,
        _ => return None,
    })
}

impl Lab {
    /// FERM2 apparatus: medicinal-chemicals bench.
    pub fn new_pharma(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new(bench, seed)?;
        lab.pharma_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-19-pharma".into();
        lab.manifest.models.push(data_fingerprint());
        lab.manifest.models.push(MODEL_TAG.into());
        Ok(lab)
    }

    pub(crate) fn apply_pharma(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.pharma_mode {
            return Err(LabError::Invalid(
                "use Lab::new_pharma for the medicinal-chemicals bench".into(),
            ));
        }
        let mut p = plan(b, op, rng)?;
        p.next.elapsed_s += p.duration_s;
        *b = p.next;
        r.time_s = p.duration_s;
        r.measurements.extend(p.measurements);
        r.observations.extend(p.observations);
        r.warnings
            .push(crate::Warning::Pharma(Box::new(p.evaluation)));
        Ok(())
    }
}
