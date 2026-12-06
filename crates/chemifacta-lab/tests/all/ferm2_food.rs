//! FERM2-2 lab bench tests: the route from juice to sugar through lime, carbon dioxide, the
//! pan, the bone-black and the centrifugal, the sulphite route, the tests of the sugar house
//! and of the bicarbonate, element conservation through the lab's own check, redaction of
//! `Warning::Food`, refusals, and deterministic replay.

use chemifacta_core::food::{sugar::Gas, view::Test};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning,
    food::{
        BICARBONATE_CRUDE, BICARBONATE_PURE, CHAR, JUICE, LIME, RAW_SUGAR, food_lab,
        operation_seconds, refusal_code,
    },
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    lab.execute(op).expect("food bench op")
}

fn refused(lab: &mut Lab, op: Operation) -> String {
    let e = lab.execute(op).expect_err("expected a refusal");
    refusal_code(&e).expect("a food refusal").to_owned()
}

fn seen(r: &StepResult) -> (&str, &str, &str) {
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Food(f) => Some((
                f.trial.as_str(),
                f.appearance_code.as_str(),
                f.verdict_code.as_str(),
            )),
            _ => None,
        })
        .expect("food observation")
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

/// The whole of a lot, as weighed (a little under, so that the reading's error cannot ask for
/// more than is there).
fn weigh(lab: &mut Lab, id: &str) -> f64 {
    let r = run(lab, Operation::WeighFood { lot: s(id) });
    reading(&r, Unit::Kilogram) * 0.99
}

fn test(lab: &mut Lab, id: &str, test: Test) -> StepResult {
    run(lab, Operation::TestFood { lot: s(id), test })
}

/// Juice to a syrup in the pan, through lime, carbon dioxide, evaporation and the black.
fn to_syrup(lab: &mut Lab) {
    let limed = run(
        lab,
        Operation::DefecateFood {
            juice: s(JUICE),
            juice_kg: 100.0,
            lime: s(LIME),
            lime_kg: 1.5,
            temperature_k: 358.15,
            hours: 0.3,
            limed_to: s("limed"),
        },
    );
    assert_eq!(seen(&limed).1, "cloudy_liquid");
    assert!(limed.warnings.iter().any(|w| matches!(w, Warning::Food(_))));
    assert!(
        !serde_json::to_string(&limed.player_view())
            .unwrap()
            .contains("fed_reagent_elements")
    );
    let limed_kg = weigh(lab, "limed");
    let sat = run(
        lab,
        Operation::CarbonateFood {
            limed: s("limed"),
            limed_kg,
            gas: Gas::CarbonDioxide,
            gas_kg: 0.83,
            temperature_k: 358.15,
            hours: 0.3,
            liquor_to: s("clear"),
            scum_to: s("scum"),
            gas_to: Some(s("flue")),
        },
    );
    assert!(matches!(seen(&sat).1, "amber_liquid" | "clear_liquid"));
    assert!(reading(&sat, Unit::Joule) > 1.0e4);
    let clear_kg = weigh(lab, "clear");
    let evap = run(
        lab,
        Operation::EvaporateFood {
            liquor: s("clear"),
            liquor_kg: clear_kg,
            target_brix: 0.55,
            temperature_k: 343.15,
            hours: 1.0,
            syrup_to: s("thin"),
            scale_to: Some(s("scale")),
            vapour_to: Some(s("steam")),
        },
    );
    assert!(
        reading(&evap, Unit::Joule) < -1.0e6,
        "the boil takes heat in"
    );
    let thin_kg = weigh(lab, "thin");
    run(
        lab,
        Operation::FilterCharFood {
            liquor: s("thin"),
            liquor_kg: thin_kg,
            bed: s(CHAR),
            bed_kg: 30.0,
            liquor_k: 353.15,
            bed_k: 353.15,
            hours: 4.0,
            filtrate_to: s("syrup"),
            spent_to: s("spent"),
            gas_to: None,
        },
    );
}

#[test]
fn the_route_from_juice_to_granulated_sugar_conserves_redacts_and_replays() {
    let mut lab = food_lab(7).unwrap();
    to_syrup(&mut lab);
    let brix = test(&mut lab, "syrup", Test::Brix);
    assert!((reading(&brix, Unit::Fraction) - 0.55).abs() < 0.03);
    let syrup_kg = weigh(&mut lab, "syrup");
    let cr = run(
        &mut lab,
        Operation::CrystalliseFood {
            liquor: s("syrup"),
            liquor_kg: syrup_kg,
            water_fraction: 0.10,
            pan_k: 343.15,
            cool_k: 313.15,
            hours: 6.0,
            wash_kg: 0.5,
            crystals_to: s("wet"),
            syrup_to: s("molasses"),
            vapour_to: Some(s("pan-steam")),
        },
    );
    assert!(matches!(seen(&cr).1, "damp_crystals" | "white_crystals"));
    let wet_kg = weigh(&mut lab, "wet");
    let dry = run(
        &mut lab,
        Operation::DryFood {
            wet: s("wet"),
            wet_kg,
            temperature_k: 333.15,
            hours: 2.0,
            dried_to: s("sugar"),
            vapour_to: Some(s("air")),
        },
    );
    assert_eq!(seen(&dry).1, "white_crystals");
    let pol = test(&mut lab, "sugar", Test::Polarisation);
    assert!(reading(&pol, Unit::Fraction) > 0.99);
    let moisture = test(&mut lab, "sugar", Test::Moisture);
    assert!(reading(&moisture, Unit::Fraction) < 0.002);
    let colour = test(&mut lab, "sugar", Test::Colour);
    assert!(reading(&colour, Unit::Fraction) < 0.001);

    // The black is washed and burnt for the next run.
    let spent_kg = weigh(&mut lab, "spent");
    let sweet = run(
        &mut lab,
        Operation::SweetenOffFood {
            bed: s("spent"),
            bed_kg: spent_kg,
            water_kg: 20.0,
            temperature_k: 363.15,
            bed_to: s("washed"),
            sweet_to: s("sweet-water"),
        },
    );
    assert_eq!(seen(&sweet).1, "wet_black_granules");
    let washed_kg = weigh(&mut lab, "washed");
    let rev = run(
        &mut lab,
        Operation::RevivifyFood {
            bed: s("washed"),
            bed_kg: washed_kg,
            kiln_k: 800.0,
            hours: 3.0,
            air_kg: 12.0,
            revived_to: s("black"),
            gas_to: Some(s("kiln-gas")),
        },
    );
    assert_eq!(seen(&rev).1, "black_granules");
    let act = test(&mut lab, "black", Test::CharActivity);
    assert!(reading(&act, Unit::Fraction) > 0.8);

    // The lab's own element check runs inside `execute`; replay reproduces the state.
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let decoded: ExperimentRecord = serde_json::from_str(&json).unwrap();
    let replayed = Lab::replay(&decoded).unwrap();
    assert_eq!(replayed.state(), lab.state());
}

#[test]
fn raw_sugar_is_melted_and_sulphited_and_bicarbonate_is_tested() {
    let mut lab = food_lab(11).unwrap();
    let melt = run(
        &mut lab,
        Operation::MeltFood {
            sugar: s(RAW_SUGAR),
            sugar_kg: 40.0,
            water_kg: 20.0,
            temperature_k: 353.15,
            liquor_to: s("melt"),
        },
    );
    assert!(matches!(
        seen(&melt).1,
        "amber_liquid" | "dark_liquid" | "cloudy_liquid"
    ));
    let kg = weigh(&mut lab, "melt");
    run(
        &mut lab,
        Operation::DefecateFood {
            juice: s("melt"),
            juice_kg: kg,
            lime: s(LIME),
            lime_kg: 0.5,
            temperature_k: 353.15,
            hours: 0.3,
            limed_to: s("limed"),
        },
    );
    let kg = weigh(&mut lab, "limed");
    let sul = run(
        &mut lab,
        Operation::CarbonateFood {
            limed: s("limed"),
            limed_kg: kg,
            gas: Gas::SulphurDioxide,
            gas_kg: 0.2,
            temperature_k: 343.15,
            hours: 0.3,
            liquor_to: s("sulphited"),
            scum_to: s("scum"),
            gas_to: Some(s("gas")),
        },
    );
    assert!(sul.warnings.iter().any(|w| matches!(w, Warning::Food(_))));
    let alk = test(&mut lab, "sulphited", Test::Alkalinity);
    assert!(reading(&alk, Unit::Fraction) < 0.002);

    let bad = test(&mut lab, BICARBONATE_CRUDE, Test::Alkalinity);
    assert_eq!(seen(&bad).2, "phenolphthalein_red");
    let good = test(&mut lab, BICARBONATE_PURE, Test::Alkalinity);
    assert_eq!(seen(&good).2, "phenolphthalein_colourless");
    let loss = test(&mut lab, BICARBONATE_PURE, Test::IgnitionLoss);
    assert!((reading(&loss, Unit::Fraction) - 0.369).abs() < 0.01);
    let titre = test(&mut lab, BICARBONATE_PURE, Test::BicarbonateTitration);
    assert!(reading(&titre, Unit::CubicMetre) > 10.0e-6);
    let cl = test(&mut lab, BICARBONATE_CRUDE, Test::Chloride);
    assert_eq!(seen(&cl).2, "chloride_turbid");
}

#[test]
fn refusals_have_codes_and_times_are_known() {
    let mut lab = food_lab(9).unwrap();
    assert_eq!(
        refused(
            &mut lab,
            Operation::DefecateFood {
                juice: s(JUICE),
                juice_kg: 10.0,
                lime: s(LIME),
                lime_kg: 2.0,
                temperature_k: 358.15,
                hours: 0.3,
                limed_to: s("limed"),
            }
        ),
        "lime_out_of_range"
    );
    assert_eq!(
        refused(
            &mut lab,
            Operation::DefecateFood {
                juice: s(JUICE),
                juice_kg: 100.0,
                lime: s(LIME),
                lime_kg: 1.5,
                temperature_k: 358.15,
                hours: 0.3,
                limed_to: s(JUICE),
            }
        ),
        "container"
    );
    assert_eq!(
        refused(&mut lab, Operation::ObserveFood { lot: s("nothing") }),
        "missing"
    );
    assert_eq!(
        refused(
            &mut lab,
            Operation::TestFood {
                lot: s(JUICE),
                test: Test::CharActivity
            }
        ),
        "wrong_material"
    );
    assert_eq!(
        refused(
            &mut lab,
            Operation::EvaporateFood {
                liquor: s(JUICE),
                liquor_kg: 50.0,
                target_brix: 0.05,
                temperature_k: 343.15,
                hours: 1.0,
                syrup_to: s("syrup"),
                scale_to: None,
                vapour_to: Some(s("steam")),
            }
        ),
        "brix_out_of_range"
    );
    assert!(operation_seconds(lab.state(), &Operation::WeighFood { lot: s(JUICE) }).is_some());
    assert!(
        operation_seconds(
            lab.state(),
            &Operation::TestFood {
                lot: s(JUICE),
                test: Test::Brix
            }
        )
        .is_some()
    );
}

#[test]
fn the_same_seed_gives_the_same_record() {
    let go = || {
        let mut lab = food_lab(21).unwrap();
        to_syrup(&mut lab);
        serde_json::to_string(&lab.record()).unwrap()
    };
    assert_eq!(go(), go());
}
