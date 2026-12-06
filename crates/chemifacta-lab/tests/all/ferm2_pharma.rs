//! FERM2-1 lab bench tests: the route from phenol to salicylic acid and aspirin on the
//! bench, ether and chloroform, the classical tests, element conservation through the
//! lab's own check, redaction of `Warning::Pharma`, refusals, and deterministic replay.

use chemifacta_core::pharma::{
    process::{Acid, Route, Solvent},
    view::Test,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning,
    pharma::{
        ACETIC, ANHYDRIDE, ANILINE, BLEACHING, ETHANOL, PHENOL, operation_seconds, pharma_lab,
        refusal_code,
    },
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    lab.execute(op).expect("pharma bench op")
}

fn refused(lab: &mut Lab, op: Operation) -> String {
    let e = lab.execute(op).expect_err("expected a refusal");
    refusal_code(&e).expect("a pharma refusal").to_owned()
}

fn seen(r: &StepResult) -> (&str, &str, &str) {
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Pharma(f) => Some((
                f.trial.as_str(),
                f.appearance_code.as_str(),
                f.verdict_code.as_str(),
            )),
            _ => None,
        })
        .expect("pharma observation")
}

fn reading(r: &StepResult, unit: Unit) -> f64 {
    r.measurements
        .iter()
        .find(|m| m.unit == unit)
        .unwrap_or_else(|| panic!("a {unit:?} reading"))
        .value
}

fn s(x: &str) -> String {
    x.to_owned()
}

/// The whole of a lot, as weighed (a little under, so that the reading's error cannot
/// ask for more than is there).
fn weigh(lab: &mut Lab, id: &str) -> f64 {
    let r = run(lab, Operation::WeighPharma { lot: s(id) });
    reading(&r, Unit::Kilogram) * 0.99
}

fn to_crude_salicylic(lab: &mut Lab) {
    run(
        lab,
        Operation::CarboxylatePharma {
            phenol: s(PHENOL),
            phenol_kg: 9.41,
            naoh_kg: 4.0,
            route: Route::Schmitt,
            temperature_k: 403.15,
            pressure_pa: 500_000.0,
            hours: 6.0,
            cake_to: s("cake"),
            distillate_to: s("water-1"),
        },
    );
    let cake_kg = weigh(lab, "cake");
    run(
        lab,
        Operation::AcidifyPharma {
            cake: s("cake"),
            cake_kg,
            acid: Acid::Hydrochloric,
            acid_kg: 3.65,
            water_kg: 60.0,
            temperature_k: 288.15,
            crystals_to: s("crude"),
            liquor_to: s("liquor-1"),
        },
    );
}

#[test]
fn the_route_from_phenol_to_aspirin_conserves_redacts_and_replays() {
    let mut lab = pharma_lab(7).unwrap();
    let carb = run(
        &mut lab,
        Operation::CarboxylatePharma {
            phenol: s(PHENOL),
            phenol_kg: 9.41,
            naoh_kg: 4.0,
            route: Route::Schmitt,
            temperature_k: 403.15,
            pressure_pa: 500_000.0,
            hours: 6.0,
            cake_to: s("cake"),
            distillate_to: s("water-1"),
        },
    );
    assert!(
        carb.warnings
            .iter()
            .any(|w| matches!(w, Warning::Pharma(_)))
    );
    assert!(
        !serde_json::to_string(&carb.player_view())
            .unwrap()
            .contains("fed_reagent_elements")
    );
    assert_eq!(seen(&carb).1, "brown_cake");
    assert!(reading(&carb, Unit::Joule) > 1.0e5);
    assert!((carb.time_s - (600.0 + 6.0 * 3600.0)).abs() < 1.0);

    let cake_kg = weigh(&mut lab, "cake");
    let acid = run(
        &mut lab,
        Operation::AcidifyPharma {
            cake: s("cake"),
            cake_kg,
            acid: Acid::Hydrochloric,
            acid_kg: 3.65,
            water_kg: 60.0,
            temperature_k: 288.15,
            crystals_to: s("crude"),
            liquor_to: s("liquor-1"),
        },
    );
    assert!(matches!(
        seen(&acid).1,
        "damp_crystals" | "paste" | "tinted_crystals"
    ));
    let before = run(
        &mut lab,
        Operation::TestPharma {
            lot: s("crude"),
            test: Test::MeltingPoint,
        },
    );
    let crude_kg = weigh(&mut lab, "crude");
    run(
        &mut lab,
        Operation::RecrystallisePharma {
            crude: s("crude"),
            crude_kg,
            solvent: Solvent::Water,
            solvent_kg: 250.0,
            hot_k: 368.15,
            cool_k: 278.15,
            hours: 0.5,
            crystals_to: s("wet"),
            liquor_to: s("liquor-2"),
            residue_to: Some(s("filter")),
        },
    );
    let dry = run(
        &mut lab,
        Operation::DryPharma {
            wet: s("wet"),
            temperature_k: 333.15,
            hours: 12.0,
            dried_to: s("acid"),
            vapour_to: Some(s("air")),
        },
    );
    assert_eq!(seen(&dry).1, "white_crystals");
    let mp = run(
        &mut lab,
        Operation::TestPharma {
            lot: s("acid"),
            test: Test::MeltingPoint,
        },
    );
    let t_mp = reading(&mp, Unit::Kelvin) - 273.15;
    assert!((t_mp - 157.5).abs() < 2.5, "melting point {t_mp}");
    assert!(reading(&mp, Unit::Kelvin) > reading(&before, Unit::Kelvin));
    let iron = run(
        &mut lab,
        Operation::TestPharma {
            lot: s("acid"),
            test: Test::FerricChloride,
        },
    );
    assert_eq!(seen(&iron).2, "ferric_violet");

    // Aspirin from a part of it, drowned and recrystallised from alcohol.
    run(
        &mut lab,
        Operation::AcetylateSalicylicPharma {
            acid: s("acid"),
            acid_kg: 5.0,
            anhydride: s(ANHYDRIDE),
            anhydride_kg: 5.0,
            catalyst_kg: 0.01,
            iron_vessel: false,
            temperature_k: 323.15,
            hours: 8.0,
            mix_to: s("mix"),
            vapour_to: None,
        },
    );
    let mix_kg = weigh(&mut lab, "mix");
    run(
        &mut lab,
        Operation::DrownPharma {
            mix: s("mix"),
            mix_kg,
            water_kg: 100.0,
            temperature_k: 278.15,
            crystals_to: s("aspirin-crude"),
            liquor_to: s("liquor-3"),
        },
    );
    let test = run(
        &mut lab,
        Operation::TestPharma {
            lot: s("aspirin-crude"),
            test: Test::FerricChloride,
        },
    );
    assert!(seen(&test).2.starts_with("ferric_"));

    // The lab's own element check runs inside `execute`; replay reproduces the state.
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let decoded: ExperimentRecord = serde_json::from_str(&json).unwrap();
    let replayed = Lab::replay(&decoded).unwrap();
    assert_eq!(replayed.state(), lab.state());
}

#[test]
fn ether_and_chloroform_and_the_other_syntheses_run_on_the_bench() {
    let mut lab = pharma_lab(8).unwrap();
    let ether = run(
        &mut lab,
        Operation::EtherPharma {
            alcohol: s(ETHANOL),
            alcohol_kg: 10.0,
            acid_kg: 2.0,
            temperature_k: 413.15,
            hours: 5.0,
            crude_to: s("crude-ether"),
            pot_to: s("pot"),
            vapour_to: Some(s("ethylene")),
        },
    );
    assert_eq!(seen(&ether).1, "clear_mobile_liquid");
    let crude_kg = weigh(&mut lab, "crude-ether");
    let rect = run(
        &mut lab,
        Operation::RectifyPharma {
            crude: s("crude-ether"),
            crude_kg,
            low_k: 300.0,
            high_k: 318.0,
            main_to: s("ether"),
            forerun_to: Some(s("fore")),
            pot_to: Some(s("water")),
            vapour_to: Some(s("loss")),
        },
    );
    assert_eq!(seen(&rect).1, "clear_mobile_liquid");
    let gravity = run(
        &mut lab,
        Operation::TestPharma {
            lot: s("ether"),
            test: Test::Gravity,
        },
    );
    assert!((reading(&gravity, Unit::SpecificGravity) - 0.71).abs() < 0.02);

    let chl = run(
        &mut lab,
        Operation::ChloroformPharma {
            substrate: s(ETHANOL),
            substrate_kg: 2.0,
            powder: s(BLEACHING),
            powder_kg: 20.0,
            water_kg: 60.0,
            temperature_k: 313.15,
            hours: 8.0,
            crude_to: s("crude-chl"),
            residue_to: s("sludge"),
            vapour_to: Some(s("oxygen")),
        },
    );
    assert!(chl.warnings.iter().any(|w| matches!(w, Warning::Pharma(_))));
    let kg = weigh(&mut lab, "crude-chl");
    let cut = run(
        &mut lab,
        Operation::RectifyPharma {
            crude: s("crude-chl"),
            crude_kg: kg,
            low_k: 330.0,
            high_k: 337.0,
            main_to: s("chloroform"),
            forerun_to: Some(s("fore-2")),
            pot_to: Some(s("pot-2")),
            vapour_to: Some(s("loss-2")),
        },
    );
    assert_eq!(seen(&cut).1, "clear_heavy_liquid");

    let acetanilide = run(
        &mut lab,
        Operation::AcetylateAnilinePharma {
            aniline: s(ANILINE),
            aniline_kg: 9.31,
            acetic: s(ACETIC),
            acetic_kg: 6.6,
            temperature_k: 433.15,
            hours: 12.0,
            open: true,
            crude_to: s("crude-acetanilide"),
            vapour_to: Some(s("steam")),
        },
    );
    assert_eq!(seen(&acetanilide).1, "damp_crystals");
}

#[test]
fn refusals_have_codes_and_times_are_known() {
    let mut lab = pharma_lab(9).unwrap();
    assert_eq!(
        refused(
            &mut lab,
            Operation::CarboxylatePharma {
                phenol: s(PHENOL),
                phenol_kg: 9.41,
                naoh_kg: 4.0,
                route: Route::Schmitt,
                temperature_k: 403.15,
                pressure_pa: 101_325.0,
                hours: 6.0,
                cake_to: s("cake"),
                distillate_to: s("w"),
            }
        ),
        "pressure_too_low"
    );
    assert_eq!(
        refused(
            &mut lab,
            Operation::CarboxylatePharma {
                phenol: s(PHENOL),
                phenol_kg: 9.41,
                naoh_kg: 4.0,
                route: Route::Schmitt,
                temperature_k: 403.15,
                pressure_pa: 500_000.0,
                hours: 6.0,
                cake_to: s(PHENOL),
                distillate_to: s("w"),
            }
        ),
        "container"
    );
    assert_eq!(
        refused(&mut lab, Operation::ObservePharma { lot: s("nothing") }),
        "missing"
    );
    assert_eq!(
        refused(
            &mut lab,
            Operation::TestPharma {
                lot: s(BLEACHING),
                test: Test::Gravity
            }
        ),
        "not_a_liquid"
    );
    assert!(operation_seconds(lab.state(), &Operation::WeighPharma { lot: s(PHENOL) }).is_some());
}

#[test]
fn the_same_seed_gives_the_same_record() {
    let go = || {
        let mut lab = pharma_lab(21).unwrap();
        to_crude_salicylic(&mut lab);
        serde_json::to_string(&lab.record()).unwrap()
    };
    assert_eq!(go(), go());
}
