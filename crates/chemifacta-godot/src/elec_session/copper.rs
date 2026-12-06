//! MET2S-1: the copper items of 「電気の実験」: the wet tank (「浸出と置換の槽」,
//! MET2a), the fire-refining hearth (「火の精製の炉床」, MET2b) and the
//! refining cell (「銅の電解精錬」, ELEC3b), on the electricity bench
//! (`chemifacta_lab::copper_panel`). Returns readings, codes and container IDs
//! only; the true compositions stay in the replay-validated record (AGENTS 3.3:
//! nothing here names a composition before an analysis).
//!
//! Every vessel a step uses is "the newest" of its kind (`auto`), as the
//! battery and the electrolysis cell are in the rest of the panel; a step
//! names a stock or a lot by its ID and an amount in grams.

use chemifacta_core::{
    copper_fire::params::params as fire_params,
    electro::copper_refining::params::params as refining_params,
};
use chemifacta_lab::{
    Lab, LabError, Operation, RecordedStep, Unit, copper_fire as fire, copper_refining as refine,
    copper_wet as wet,
    electro::{self},
};
use serde_json::{Value, json};

use super::{
    ElecFile, Fail, Step, cells_of, execute_on, lot_kg, new_id, reading_json, require_lot_kg,
};

/// The bench's bath is made 2 L at a time [provisional screen setting]; the
/// bath's density is taken as 1.1 kg/L (as the model's looks do).
const BATH_LITRES: f64 = 2.0;
const BATH_KG_PER_LITRE: f64 = 1.1;
/// Dilute hydrochloric acid in every bath, kg [provisional screen setting]:
/// the chloride that carries silver out of solution.
const BATH_HCL_KG: f64 = 0.02;
/// CuSO4·5H2O over Cu, by atomic masses.
const CHALCANTHITE_PER_COPPER: f64 = 249.685 / 63.546;

/// Whether `step` is one of the copper items' (the rest of the panel's steps
/// are run by the parent module).
pub(super) fn is_copper(step: &Step) -> bool {
    matches!(
        step,
        Step::WetCharge { .. }
            | Step::WetAdd { .. }
            | Step::WetRun { .. }
            | Step::WetSeparate
            | Step::WetAssayLiquor { .. }
            | Step::WetAssaySolid { .. }
            | Step::FireCharge { .. }
            | Step::FireAdd { .. }
            | Step::FireBlow { .. }
            | Step::FirePole { .. }
            | Step::FireSkim
            | Step::FireSample { .. }
            | Step::FireCast
            | Step::FireAssay { .. }
            | Step::BathPrepare { .. }
            | Step::CellAssemble { .. }
            | Step::CellRun { .. }
            | Step::CellDisassemble
            | Step::BathAssay { .. }
            | Step::CellSolidAssay { .. }
    )
}

/// The action key of a copper step (the work's name, `saved_text.gd`).
pub(super) fn action(step: &Step) -> Option<&'static str> {
    Some(match step {
        Step::WetCharge { .. } => "wet_charge",
        Step::WetAdd { .. } => "wet_add",
        Step::WetRun { .. } => "wet_run",
        Step::WetSeparate => "wet_separate",
        Step::WetAssayLiquor { .. } => "wet_assay_liquor",
        Step::WetAssaySolid { .. } => "wet_assay_solid",
        Step::FireCharge { .. } => "fire_charge",
        Step::FireAdd { .. } => "fire_add",
        Step::FireBlow { air: true, .. } => "fire_blow",
        Step::FireBlow { air: false, .. } => "fire_hold",
        Step::FirePole { .. } => "fire_pole",
        Step::FireSkim => "fire_skim",
        Step::FireSample { .. } => "fire_sample",
        Step::FireCast => "fire_cast",
        Step::FireAssay { .. } => "fire_assay",
        Step::BathPrepare { .. } => "bath_prepare",
        Step::CellAssemble { .. } => "cell_assemble",
        Step::CellRun { .. } => "cell_run",
        Step::CellDisassemble => "cell_disassemble",
        Step::BathAssay { .. } => "bath_assay",
        Step::CellSolidAssay { .. } => "cell_solid_assay",
        _ => return None,
    })
}

/// The action key of a recorded operation (a batch with no step list).
pub(super) fn op_action(op: &Operation) -> Option<&'static str> {
    Some(match op {
        Operation::ChargeWetCopperTank { .. } => "wet_charge",
        Operation::AddToWetCopperTank { .. } => "wet_add",
        Operation::RunWetCopperTank { .. } => "wet_run",
        Operation::SeparateWetCopperTank { .. } => "wet_separate",
        Operation::AssayWetCopperLiquor { .. } => "wet_assay_liquor",
        Operation::AssayWetCopperSolid { .. } => "wet_assay_solid",
        Operation::ChargeCopperHearth { .. } => "fire_charge",
        Operation::AddToCopperHearth { .. } => "fire_add",
        Operation::BlowCopperHearth { air: true, .. } => "fire_blow",
        Operation::BlowCopperHearth { air: false, .. } => "fire_hold",
        Operation::PoleCopperHearth { .. } => "fire_pole",
        Operation::SkimCopperHearth { .. } => "fire_skim",
        Operation::SampleCopperHearth { .. } => "fire_sample",
        Operation::CastCopperAnode { .. } => "fire_cast",
        Operation::AssayCopperSample { .. } => "fire_assay",
        Operation::PrepareRefiningBath { .. } => "bath_prepare",
        Operation::AssembleRefiningCell { .. } => "cell_assemble",
        Operation::RunRefiningCell { .. } => "cell_run",
        Operation::AssayRefiningBath { .. } => "bath_assay",
        Operation::AssayRefiningSolid { .. } => "cell_solid_assay",
        _ => return None,
    })
}

/// The screen's code for a copper bench's refusal (`None`: not one of theirs).
pub(super) fn refusal(error: &LabError) -> Option<Fail> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    let code = if has(&["use Lab::new_copper", "use Lab::new_elec_copper"]) {
        "old_bench"
    } else if has(&["slag lies on the metal"]) {
        "slag_left"
    } else if has(&[
        "the metal is more oxide than copper",
        "not enough copper for that much oxygen",
    ]) {
        "too_oxidised"
    } else if has(&["the hearth is empty", "is not a fire-refining hearth"]) {
        "hearth_empty"
    } else if has(&["there is no slag to skim"]) {
        "no_slag"
    } else if has(&[
        "component outside the fire-refining model",
        "the charge must be a neutral material",
        "chlorine without the hydrogen",
        "the hearth cannot hold that much",
        "a reductant is made of carbon",
        "a reductant needs carbon",
    ]) {
        "charge_range"
    } else if has(&[
        "sample outside the",
        "the sample must be less than the metal",
    ]) {
        "sample_big"
    } else if has(&[
        "the sample is not a",
        "the sample has no mass",
        "is not a wet copper tank",
        "is not a copper refining cell",
    ]) {
        "wrong_sample"
    } else if has(&[
        "the anode and cathode must be crude copper",
        "the cathode must be a copper sheet",
    ]) {
        "refine_anode"
    } else if has(&[
        "bath temperature outside the refining range",
        "current density outside the range",
        "electrode gap outside",
        "the bath must be an aqueous solution",
        "the bath left the range",
        "the bath dried up",
        "the cathode current is all taken",
        "current outside the bench supply",
        "the anode is used up",
    ]) {
        "refine_range"
    } else if has(&[
        "the liquor left the range",
        "outside the aqueous",
        "a tank needs a charge",
    ]) {
        "wet_range"
    } else {
        return None;
    };
    Some(Fail::Code(code))
}

fn newest(lab: &Lab, kind: &str, none: &'static str) -> Result<String, Fail> {
    cells_of(lab, kind)
        .into_iter()
        .next()
        .ok_or(Fail::Code(none))
}

fn finite_positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

fn grams_kg(grams: f64) -> Result<f64, Fail> {
    if finite_positive(grams) {
        Ok(grams * 1e-3)
    } else {
        Err(Fail::Code("invalid_setting"))
    }
}

/// The fire hearth's temperature window in ℃ (rounded inward).
fn fire_window() -> Result<(f64, f64), Fail> {
    let v = fire_params()
        .map_err(|e| Fail::Other(e.to_string()))?
        .validity;
    Ok((
        (v.minimum_k - 273.15).ceil(),
        (v.maximum_k - 273.15).floor(),
    ))
}

/// The run of a copper step. The bench's own refusal text is mapped by
/// [`refusal`] in the parent's `classify`.
pub(super) fn run(file: &mut ElecFile, live: &mut Option<Lab>, step: &Step) -> Result<(), Fail> {
    let lab = super::ensure_lab(file, live)?;
    let ambient_k = lab.state().ambient_temperature_k;
    let op = match step {
        // --- 浸出と置換の槽 -----------------------------------------------
        Step::WetCharge { solids, liquids } => {
            let kg = |parts: &[(String, f64)]| -> Result<Vec<(String, f64)>, Fail> {
                let mut out = Vec::new();
                for (id, grams) in parts {
                    if *grams > 0.0 {
                        out.push((id.clone(), require_lot_kg(lab, id, *grams)?));
                    }
                }
                Ok(out)
            };
            let (solids, liquids) = (kg(solids)?, kg(liquids)?);
            if solids.is_empty() && liquids.is_empty() {
                return Err(Fail::Code("invalid_setting"));
            }
            Operation::ChargeWetCopperTank {
                tank: new_id(file, "tank"),
                solids,
                liquids,
            }
        }
        Step::WetAdd { stock, grams } => Operation::AddToWetCopperTank {
            tank: newest(lab, "wet-copper", "no_tank")?,
            stock: stock.clone(),
            kg: require_lot_kg(lab, stock, *grams)?,
        },
        Step::WetRun { hours } => {
            let tank = newest(lab, "wet-copper", "no_tank")?;
            if !(finite_positive(*hours) && *hours <= 72.0) {
                return Err(Fail::Code("invalid_setting"));
            }
            Operation::RunWetCopperTank {
                tank,
                duration_s: hours * 3600.0,
                temperature_k: ambient_k,
                aerated: true,
            }
        }
        Step::WetSeparate => Operation::SeparateWetCopperTank {
            tank: newest(lab, "wet-copper", "no_tank")?,
            liquor_into: new_id(file, "liquor"),
            solids_into: new_id(file, "cement"),
            iron_into: Some(new_id(file, "ironpieces")),
        },
        Step::WetAssayLiquor { lot, grams } => Operation::AssayWetCopperLiquor {
            lot: lot.clone(),
            sample_kg: assay_kg(lab, lot, *grams)?,
        },
        Step::WetAssaySolid { lot, grams } => Operation::AssayWetCopperSolid {
            lot: lot.clone(),
            sample_kg: assay_kg(lab, lot, *grams)?,
        },
        // --- 火の精製の炉床 -------------------------------------------------
        Step::FireCharge {
            stock,
            grams,
            sand_grams,
            temperature_c,
        } => {
            let (low, high) = fire_window()?;
            if !temperature_c.is_finite() || *temperature_c < low || *temperature_c > high {
                return Err(Fail::Window("temperature_range", low, high));
            }
            let mut stocks = vec![(stock.clone(), require_lot_kg(lab, stock, *grams)?)];
            if *sand_grams > 0.0 {
                stocks.push((
                    fire::SAND_STOCK.to_owned(),
                    require_lot_kg(lab, fire::SAND_STOCK, *sand_grams)?,
                ));
            }
            Operation::ChargeCopperHearth {
                hearth: new_id(file, "hearth"),
                stocks,
                temperature_k: temperature_c + 273.15,
            }
        }
        Step::FireAdd { stock, grams } => Operation::AddToCopperHearth {
            hearth: newest(lab, "copper-fire", "hearth_empty")?,
            stock: stock.clone(),
            kg: require_lot_kg(lab, stock, *grams)?,
        },
        Step::FireBlow { minutes, air } => {
            let hearth = newest(lab, "copper-fire", "hearth_empty")?;
            if !(finite_positive(*minutes) && *minutes <= 8.0 * 60.0) {
                return Err(Fail::Code("invalid_setting"));
            }
            Operation::BlowCopperHearth {
                hearth,
                duration_s: minutes * 60.0,
                air: *air,
            }
        }
        Step::FirePole { grams } => Operation::PoleCopperHearth {
            hearth: newest(lab, "copper-fire", "hearth_empty")?,
            stock: fire::WOOD_POLE_STOCK.to_owned(),
            kg: require_lot_kg(lab, fire::WOOD_POLE_STOCK, *grams)?,
        },
        Step::FireSkim => Operation::SkimCopperHearth {
            hearth: newest(lab, "copper-fire", "hearth_empty")?,
            slag_into: new_id(file, "slag"),
        },
        Step::FireSample { grams } => Operation::SampleCopperHearth {
            hearth: newest(lab, "copper-fire", "hearth_empty")?,
            into: new_id(file, "sample"),
            kg: grams_kg(*grams)?,
        },
        Step::FireCast => Operation::CastCopperAnode {
            hearth: newest(lab, "copper-fire", "hearth_empty")?,
            anode_into: new_id(file, "anode"),
        },
        Step::FireAssay { lot, grams } => Operation::AssayCopperSample {
            lot: lot.clone(),
            sample_kg: assay_kg(lab, lot, *grams)?,
        },
        // --- 銅の電解精錬 ---------------------------------------------------
        Step::BathPrepare {
            copper_g_per_l,
            acid_g_per_l,
        } => {
            if !(copper_g_per_l.is_finite() && *copper_g_per_l >= 0.0)
                || !(acid_g_per_l.is_finite() && *acid_g_per_l >= 0.0)
                || *copper_g_per_l + *acid_g_per_l <= 0.0
            {
                return Err(Fail::Code("invalid_setting"));
            }
            let p = refining_params().map_err(|e| Fail::Other(e.to_string()))?;
            let chalcanthite = copper_g_per_l * BATH_LITRES * 1e-3 * CHALCANTHITE_PER_COPPER;
            let oil =
                acid_g_per_l * BATH_LITRES * 1e-3 / p.bench.oil_of_vitriol_h2so4_mass_fraction;
            let water = BATH_LITRES * BATH_KG_PER_LITRE - chalcanthite - oil - BATH_HCL_KG;
            if water <= 0.1 {
                return Err(Fail::Code("invalid_setting"));
            }
            let mut parts = Vec::new();
            for (id, kg) in [
                (refine::WATER, water),
                (refine::CHALCANTHITE, chalcanthite),
                (refine::OIL_OF_VITRIOL_STOCK, oil),
                (refine::HYDROCHLORIC_ACID_STOCK, BATH_HCL_KG),
            ] {
                if kg > 0.0 {
                    let available = lot_kg(lab, id).ok_or(Fail::Code("short"))?;
                    if kg > available * (1.0 + 1e-9) {
                        return Err(Fail::Code("short"));
                    }
                    parts.push((id.to_owned(), kg.min(available)));
                }
            }
            Operation::PrepareRefiningBath {
                parts,
                into: new_id(file, "bath"),
            }
        }
        Step::CellAssemble {
            anode,
            anode_grams,
            gap_cm,
        } => {
            let bath = super::newest_lot(lab, "bath").ok_or(Fail::Code("short"))?;
            let bath_kg = lot_kg(lab, &bath).ok_or(Fail::Code("short"))?;
            let cathode_kg = lot_kg(lab, refine::STARTER_SHEET_STOCK).ok_or(Fail::Code("short"))?;
            if !gap_cm.is_finite() {
                return Err(Fail::Code("invalid_setting"));
            }
            Operation::AssembleRefiningCell {
                cell: new_id(file, "refcell"),
                anode: anode.clone(),
                anode_kg: require_lot_kg(lab, anode, *anode_grams)?,
                cathode: refine::STARTER_SHEET_STOCK.to_owned(),
                cathode_kg,
                bath,
                bath_kg,
                gap_m: gap_cm / 100.0,
            }
        }
        Step::CellRun {
            density_a_per_m2,
            hours,
            temperature_c,
        } => {
            let cell = newest(lab, "refining", "no_cell")?;
            let p = refining_params().map_err(|e| Fail::Other(e.to_string()))?;
            if !(finite_positive(*density_a_per_m2)
                && finite_positive(*hours)
                && temperature_c.is_finite())
            {
                return Err(Fail::Code("invalid_setting"));
            }
            Operation::RunRefiningCell {
                cell,
                current_a: density_a_per_m2 * p.bench.electrode_area_m2,
                duration_s: hours * 3600.0,
                temperature_k: temperature_c + 273.15,
            }
        }
        Step::CellDisassemble => {
            let cell = newest(lab, "refining", "no_cell")?;
            let slime = new_id(file, "slime");
            let op = Operation::DisassembleElectroCell {
                cell,
                anode_out: new_id(file, "refanode"),
                cathode_out: new_id(file, "refcathode"),
                anolyte_out: new_id(file, "refbath"),
                catholyte_out: Some(slime.clone()),
            };
            execute_on(file, live, op)?;
            // The slime is weighed on the balance (the reading 「陽極の泥」).
            let lab = super::ensure_lab(file, live)?;
            if lot_kg(lab, &slime).is_some_and(|kg| kg > 0.0) {
                execute_on(
                    file,
                    live,
                    Operation::WeighLot {
                        lot: slime,
                        instrument: electro::BALANCE.to_owned(),
                    },
                )?;
            }
            return Ok(());
        }
        Step::BathAssay { lot, grams } => Operation::AssayRefiningBath {
            lot: lot.clone(),
            sample_kg: assay_kg(lab, lot, *grams)?,
        },
        Step::CellSolidAssay { lot, grams } => Operation::AssayRefiningSolid {
            lot: lot.clone(),
            sample_kg: assay_kg(lab, lot, *grams)?,
        },
        _ => return Err(Fail::Code("unknown_mode")),
    };
    execute_on(file, live, op)
}

/// An analysis' sample in kg: the lot must exist and hold the sample.
fn assay_kg(lab: &Lab, lot: &str, grams: f64) -> Result<f64, Fail> {
    require_lot_kg(lab, lot, grams)
}

// --- what the player reads -----------------------------------------------------

/// The balance is read for every sample (the screen shows the analysis' own
/// readings, not the sample's mass).
fn is_analysis_reading(instrument: &str) -> bool {
    instrument.starts_with("cw-")
        || instrument.starts_with("cf-sample")
        || instrument.starts_with("cr-bath")
        || instrument.starts_with("cr-solid")
}

/// The copper items' readings of a slice of steps: analyses (each with the
/// lot it was taken from), the refining cell's run and what stopped a run.
pub(super) fn slice_view(slice: &[RecordedStep]) -> Value {
    let mut assays = Vec::new();
    let mut refining_run = Value::Null;
    let mut stopped: Vec<&'static str> = Vec::new();
    let mut wet_run = Value::Null;
    for s in slice {
        let kind = match &s.operation {
            Operation::AssayWetCopperLiquor { .. } => Some("wet_liquor"),
            Operation::AssayWetCopperSolid { .. } => Some("wet_solid"),
            Operation::AssayCopperSample { .. } => Some("fire"),
            Operation::AssayRefiningBath { .. } => Some("bath"),
            Operation::AssayRefiningSolid { .. } => Some("solid"),
            _ => None,
        };
        if let Some(kind) = kind {
            let lot = match &s.operation {
                Operation::AssayWetCopperLiquor { lot, .. }
                | Operation::AssayWetCopperSolid { lot, .. }
                | Operation::AssayCopperSample { lot, .. }
                | Operation::AssayRefiningBath { lot, .. }
                | Operation::AssayRefiningSolid { lot, .. } => lot.clone(),
                _ => String::new(),
            };
            let readings: Vec<Value> = s
                .result
                .measurements
                .iter()
                .filter(|m| is_analysis_reading(&m.instrument))
                .map(|m| json!({"instrument": m.instrument, "reading": reading_json(m)}))
                .collect();
            assays.push(json!({"bench": kind, "lot": lot, "readings": readings}));
        }
        match &s.operation {
            Operation::RunRefiningCell { duration_s, .. } => {
                let volts: Vec<&chemifacta_lab::Measurement> = s
                    .result
                    .measurements
                    .iter()
                    .filter(|m| m.unit == Unit::Volt)
                    .collect();
                let find = |unit: Unit| s.result.measurements.iter().find(|m| m.unit == unit);
                refining_run = json!({
                    "voltage": volts.last().map(|m| reading_json(m)),
                    "current": find(Unit::Ampere).map(reading_json),
                    "temperature": find(Unit::Kelvin).map(reading_json),
                    "hours": duration_s / 3600.0,
                });
            }
            Operation::RunWetCopperTank { duration_s, .. } => {
                wet_run = json!({"hours": duration_s / 3600.0});
            }
            _ => {}
        }
        for o in &s.result.observations {
            if let chemifacta_lab::ObservationKind::Electro(e) = &o.kind {
                match e {
                    electro::ElectroObservation::RefiningEvent(
                        refine::RefiningEvent::SupplyStopped(stop),
                    ) => stopped.push(match stop {
                        chemifacta_core::electro::copper_refining::RefiningStop::AnodeConsumed => {
                            "refining_anode"
                        }
                        chemifacta_core::electro::copper_refining::RefiningStop::BathRange => {
                            "refining_bath"
                        }
                    }),
                    electro::ElectroObservation::WetCopperEvent(
                        wet::WetCopperEvent::RunStopped(_),
                    ) => {
                        stopped.push("wet_range");
                    }
                    _ => {}
                }
            }
        }
    }
    json!({
        "assays": assays,
        "refining_run": refining_run,
        "wet_run": wet_run,
        "stopped": stopped,
    })
}

/// The player's weighings of the newest refining cell around its latest run:
/// `(index of the run, cell, side -> (index before, kg before, index after,
/// kg after))`.
struct RunWeighings {
    run_at: usize,
    cell: String,
    anode: Option<(usize, f64, usize, f64)>,
    cathode: Option<(usize, f64, usize, f64)>,
}

fn run_weighings(steps: &[RecordedStep]) -> Option<RunWeighings> {
    let run_at = steps
        .iter()
        .rposition(|s| matches!(s.operation, Operation::RunRefiningCell { .. }))?;
    let Operation::RunRefiningCell { cell, .. } = &steps[run_at].operation else {
        return None;
    };
    let weighings = |side: electro::ElectrodeSide| -> Vec<(usize, f64)> {
        steps
            .iter()
            .enumerate()
            .filter_map(|(i, s)| match &s.operation {
                Operation::WeighElectroElectrode { cell: c, side: sd }
                    if c == cell && *sd == side =>
                {
                    s.result
                        .measurements
                        .iter()
                        .find(|m| m.unit == Unit::Kilogram)
                        .map(|m| (i, m.value))
                }
                _ => None,
            })
            .collect()
    };
    // The last weighing after the run and the one before it, with the run
    // between them.
    let pair = |side: electro::ElectrodeSide| -> Option<(usize, f64, usize, f64)> {
        let all = weighings(side);
        let after = all.iter().rev().find(|(i, _)| *i > run_at)?;
        let before = all.iter().rev().find(|(i, _)| *i < run_at)?;
        Some((before.0, before.1, after.0, after.1))
    };
    Some(RunWeighings {
        run_at,
        cell: cell.clone(),
        anode: pair(electro::ElectrodeSide::Anode),
        cathode: pair(electro::ElectrodeSide::Cathode),
    })
}

/// MET2S-1.1: 「陽極の減り」「陰極の増え」「電流効率」 worked as the lab's own
/// calculation operations from the player's weighings of the newest refining
/// cell before and after a run and the charge of the run's readings (as the
/// iron fraction is worked from its weighings), so the notebook holds them as
/// readings. Nothing is recorded where the weighings are not there.
pub(super) fn record_refining_readings(
    file: &mut ElecFile,
    live: &mut Option<Lab>,
) -> Result<(), Fail> {
    let Some(w) = run_weighings(super::steps(file)) else {
        return Ok(());
    };
    let mut ops = Vec::new();
    if let Some((_, before, _, after)) = w.anode {
        ops.push(Operation::CalculateElectrodeMassChange {
            balance: electro::BALANCE.into(),
            side: electro::ElectrodeSide::Anode,
            before_kg: before,
            after_kg: after,
        });
    }
    if let Some((b_i, before, a_i, after)) = w.cathode {
        ops.push(Operation::CalculateElectrodeMassChange {
            balance: electro::BALANCE.into(),
            side: electro::ElectrodeSide::Cathode,
            before_kg: before,
            after_kg: after,
        });
        let charge_c: f64 = super::steps(file)[b_i..a_i]
            .iter()
            .map(|s| match &s.operation {
                Operation::RunRefiningCell {
                    cell: c,
                    duration_s,
                    ..
                } if *c == w.cell => s
                    .result
                    .measurements
                    .iter()
                    .find(|m| m.unit == Unit::Ampere)
                    .map_or(0.0, |m| m.value * duration_s),
                _ => 0.0,
            })
            .sum();
        if charge_c > 0.0 {
            ops.push(Operation::CalculateCurrentEfficiency {
                balance: electro::BALANCE.into(),
                gain_kg: after - before,
                charge_c,
            });
        }
    }
    for op in ops {
        execute_on(file, live, op)?;
    }
    Ok(())
}

/// 「陽極の減り」「陰極の増え」「陽極の泥」「電流効率」 as the screen shows
/// them: the calculation readings recorded after the newest run (and the
/// slime the player weighed). `Null` when there is none.
pub(super) fn refining_summary(steps: &[RecordedStep]) -> Value {
    let Some(w) = run_weighings(steps) else {
        return Value::Null;
    };
    let reading = |instrument: &str| -> Option<f64> {
        steps[w.run_at..].iter().rev().find_map(|s| {
            s.result
                .measurements
                .iter()
                .find(|m| m.instrument == instrument)
                .map(|m| m.value)
        })
    };
    let slime = steps.iter().rev().find_map(|s| match &s.operation {
        Operation::WeighLot { lot, .. } if lot.starts_with("elec-slime-") => {
            s.result.measurements.first().map(|m| m.value)
        }
        _ => None,
    });
    let anode_loss = reading(refine::ANODE_LOSS).map(|kg| kg * 1000.0);
    let cathode_gain = reading(refine::CATHODE_GAIN).map(|kg| kg * 1000.0);
    let efficiency = reading(refine::CURRENT_EFFICIENCY).map(|f| f * 100.0);
    if anode_loss.is_none() && cathode_gain.is_none() && slime.is_none() {
        return Value::Null;
    }
    json!({
        "anode_loss_g": anode_loss,
        "cathode_gain_g": cathode_gain,
        "slime_g": slime.map(|kg| kg * 1000.0),
        "efficiency_percent": efficiency,
    })
}

/// Whether a slice weighed or ran the refining cell or weighed its slime.
pub(super) fn touches_refining(slice: &[RecordedStep]) -> bool {
    slice.iter().any(|s| match &s.operation {
        Operation::RunRefiningCell { .. } => true,
        Operation::WeighElectroElectrode { cell, .. } => cell.contains("-refcell-"),
        Operation::WeighLot { lot, .. } => lot.starts_with("elec-slime-"),
        Operation::CalculateElectrodeMassChange { .. }
        | Operation::CalculateCurrentEfficiency { .. } => true,
        _ => false,
    })
}
