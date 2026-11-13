//! R3c (docs/core/R3c.md 3 章, 13 章): what the mother-liquor pilot reads and
//! what the works makes of the same conditions (model values: for this
//! document only, never on a screen). Prints, per still configuration: the
//! pilot's recovery and limestone readings (± maximum error), the pilot's
//! model recovery, the works' model recovery and limestone, and (R3c.1) the
//! gap taken apart on the works' own liquor with the shared core still:
//! without the lime milk's water, then also with the pilot's lime (the
//! ratio times the stoichiometric lime, dry, no unburnt core).
//!
//! `lime=1.0,1.1,1.2,1.35,1.5` scans pilot readings at the screen's standard
//! and mother-liquor defaults, plus the R2 packed apparatus (pre-heater 0/4).
//! No argument retains the original comparison rows and columns.
use chemifacta_core::{
    ammonia_recovery::{
        AbsorberConditions, AmmoniaRecoveryModel, ContactorDesign, RecoveryConditions,
        lime_stoichiometric_mol,
    },
    species::Phase,
    units::AmountOfSubstance,
};
use chemifacta_lab::{
    Warning,
    ammonia_recovery::{self as recovery_lab, PILOT_TOTAL_RECOVERY, run_pilot},
    preheater::{PILOT_LIMESTONE, run_preheater_pilot},
};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};

fn r2_best(lime: f64, trays: u32) -> RecoveryConditions {
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    RecoveryConditions {
        lime_stage: Default::default(),
        contactor: packed,
        lime_stoichiometric_ratio: lime,
        temperature_k: 373.15,
        stages: 0,
        stage_efficiency: 0.65,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 1800.0,
        absorber: AbsorberConditions {
            contactor: packed,
            stages: 0,
            ..AbsorberConditions::default()
        },
        preheater_stages: trays,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(ratios) = std::env::args()
        .skip(1)
        .find_map(|a| a.strip_prefix("lime=").map(str::to_owned))
    {
        return scan_pilots(&ratios);
    }
    let model = ProcessModel::soda()?;
    println!(
        "still,trays,pilot_recovery,pilot_recovery_max_error,pilot_model_recovery,works_recovery,pilot_limestone_kg_t,pilot_limestone_max_error,works_limestone_kg_t,works_without_milk_water,works_dry_pilot_lime"
    );
    let core = AmmoniaRecoveryModel::builtin()?;
    let water = model.species("H2O", Phase::Liquid)?;
    let lime = model.species("Ca(OH)2", Phase::Solid)?;
    let calcite = model.species("CaCO3", Phase::Solid)?;
    let improved = |lime: f64, trays: u32| RecoveryConditions {
        lime_stoichiometric_ratio: lime,
        preheater_stages: trays,
        ..RecoveryConditions::improved()
    };
    let default = |trays: u32| RecoveryConditions {
        preheater_stages: trays,
        ..RecoveryConditions::default()
    };
    let mut rows: Vec<(&str, RecoveryConditions)> = Vec::new();
    for trays in [0, 4] {
        rows.push(("R1 default", default(trays)));
        rows.push(("R1 improved, lime 1.0", improved(1.0, trays)));
        rows.push(("R1 improved, lime 1.1", improved(1.1, trays)));
        rows.push(("R2 best, lime 1.0", r2_best(1.0, trays)));
        rows.push(("R2 best, lime 1.1", r2_best(1.1, trays)));
    }
    for (name, c) in rows {
        let pilot = run_preheater_pilot(&c, 100.0, 1)?;
        let reading = |id: &str| {
            pilot
                .readings()
                .iter()
                .find(|m| m.instrument == id)
                .map(|m| (m.value, m.maximum_error))
                .ok_or("pilot reading")
        };
        let (recovery, recovery_error) = reading(PILOT_TOTAL_RECOVERY)?;
        let (limestone, limestone_error) = reading(PILOT_LIMESTONE)?;
        let model_recovery = pilot.record().steps[0]
            .result
            .warnings
            .iter()
            .find_map(|w| match w {
                Warning::AmmoniaRecovery(e) => Some(e.recovery_fraction),
                _ => None,
            })
            .ok_or("pilot model result")?;
        let (_, state, works) = SodaSettings {
            ammonia_recovery_conditions: Some(c),
            ..SodaSettings::default()
        }
        .solve(&model, SodaRoute::Solvay)?;
        // The works' liquor (after the limestone meter) and lime milk.
        let liquor = &state.streams["mother-liquor-metered"].rates;
        let milk = &state.streams["slaked-lime"].rates;
        let still =
            |milk: &chemifacta_core::mixture::Mixture| -> Result<f64, Box<dyn std::error::Error>> {
                Ok(if c.preheater_stages > 0 {
                    core.recover_with_lime_milk(liquor, milk, &c)?
                } else {
                    let mut feed = liquor.clone();
                    for (s, n) in milk.amounts() {
                        feed.set_amount(s.clone(), AmountOfSubstance(feed.amount(s).0 + n.0))?;
                    }
                    core.recover(&feed, &c)?
                }
                .recovery_fraction)
            };
        let mut dry = milk.clone();
        dry.set_amount(water.clone(), AmountOfSubstance(0.0))?;
        let without_water = still(&dry)?;
        // The pilot's charge: ratio x the stoichiometric lime of the liquor
        // that meets it, dry, without the kiln's unburnt core.
        let preheated = if c.preheater_stages > 0 {
            core.preheat(liquor, &c)?.liquor
        } else {
            liquor.clone()
        };
        let mut pilot_lime = dry.clone();
        pilot_lime.set_amount(
            lime.clone(),
            AmountOfSubstance(
                lime_stoichiometric_mol(&preheated, &model.elements)? * c.lime_stoichiometric_ratio,
            ),
        )?;
        pilot_lime.set_amount(calcite.clone(), AmountOfSubstance(0.0))?;
        let with_pilot_lime = still(&pilot_lime)?;
        println!(
            "{name},{},{recovery:.4},{recovery_error:.5},{model_recovery:.4},{:.4},{limestone:.1},{limestone_error:.1},{:.1},{without_water:.4},{with_pilot_lime:.4}",
            c.preheater_stages,
            works.ammonia_recovery_fraction.ok_or("works recovery")?,
            works.raw_materials_kg_per_t["CaCO3"],
        );
    }
    Ok(())
}

fn scan_pilots(ratios: &str) -> Result<(), Box<dyn std::error::Error>> {
    let ratios: Vec<f64> = ratios
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    if ratios.is_empty() || ratios.iter().any(|r| !r.is_finite() || *r < 0.0) {
        return Err("finite nonnegative lime ratios required".into());
    }
    let initial = RecoveryConditions {
        contactor: Some(ContactorDesign::SieveTray),
        absorber: AbsorberConditions {
            contactor: Some(ContactorDesign::SieveTray),
            ..Default::default()
        },
        ..Default::default()
    };
    println!(
        "profile,sample,lime,trays,measured_recovery,maximum_error,limestone_kg_t,limestone_max_error"
    );
    for (name, base) in [
        ("screen-initial", initial),
        ("mother-opens-improved", RecoveryConditions::improved()),
        ("R2-packed4", r2_best(1.1, 0)),
    ] {
        for &ratio in &ratios {
            for trays in [0, 4] {
                let c = RecoveryConditions {
                    lime_stoichiometric_ratio: ratio,
                    preheater_stages: trays,
                    ..base
                };
                // Standard-sample readings at its actual screen default.
                // The old `contactor=None` improved demonstration has no
                // concentration assay; never replace a missing reading by truth.
                if trays == 0 && name == "screen-initial" {
                    let (value, error) = bench_reading(&c)?;
                    println!("screen-lab-initial,standard,{ratio},0,{value:.8},{error:.8},,");
                    let standard = run_pilot(&c, 100.0, 1)?;
                    let reading = standard
                        .record()
                        .steps
                        .iter()
                        .flat_map(|s| &s.result.measurements)
                        .find(|m| m.instrument == PILOT_TOTAL_RECOVERY)
                        .ok_or("standard pilot reading")?;
                    println!(
                        "{name},standard,{ratio},0,{:.8},{:.8},,",
                        reading.value, reading.maximum_error
                    );
                }
                let mother = run_preheater_pilot(&c, 100.0, 1)?;
                let read = |id| {
                    mother
                        .readings()
                        .iter()
                        .find(|m| m.instrument == id)
                        .map(|m| (m.value, m.maximum_error))
                        .ok_or("mother pilot reading")
                };
                let (recovery, error) = read(PILOT_TOTAL_RECOVERY)?;
                let (limestone, lime_error) = read(PILOT_LIMESTONE)?;
                println!(
                    "{name},mother,{ratio},{trays},{recovery:.8},{error:.8},{limestone:.3},{lime_error:.3}"
                );
            }
        }
    }
    Ok(())
}

/// The same pH-only endpoint search as the R1 screen smoke test; no hidden
/// inventory or model recovery enters the doses or the analytical result.
fn bench_reading(c: &RecoveryConditions) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let mut lab = recovery_lab::recovery_lab(1)?;
    recovery_lab::distill(&mut lab, c)?;
    let mut ph = 0.0;
    for _ in 0..120 {
        let ml = if ph < 2.4 {
            5.0
        } else if ph < 3.0 {
            1.0
        } else {
            0.05
        };
        recovery_lab::titrate(&mut lab, ml / 1e6)?;
        ph = lab
            .record()
            .steps
            .iter()
            .rev()
            .flat_map(|s| s.result.measurements.iter().rev())
            .find(|m| m.unit == chemifacta_lab::Unit::Ph && m.vessel == recovery_lab::ABSORBER)
            .ok_or("pH reading")?
            .value;
        if ph >= 3.8 {
            break;
        }
    }
    if !(3.8..=5.5).contains(&ph) {
        return Err("endpoint not found from pH readings".into());
    }
    let record = lab.record();
    let volumes: Vec<f64> = record
        .steps
        .iter()
        .flat_map(|s| &s.result.measurements)
        .filter(|m| m.unit == chemifacta_lab::Unit::CubicMetre && m.vessel == recovery_lab::TITRANT)
        .map(|m| m.value)
        .collect();
    let used = volumes
        .first()
        .zip(volumes.last())
        .map(|(first, last)| first - last)
        .ok_or("burette readings")?;
    let result = recovery_lab::calculate_recovery(&mut lab, used)?;
    let reading = result
        .measurements
        .iter()
        .find(|m| m.instrument == recovery_lab::ANALYSIS)
        .ok_or("bench recovery reading")?;
    Ok((reading.value, reading.maximum_error))
}
