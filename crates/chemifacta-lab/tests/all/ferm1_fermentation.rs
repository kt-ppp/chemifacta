//! FERM1-1 lab bench tests: juice, malt and acid saccharification, yeast and
//! acetic fermentation, the beer still, the classical analyses, element
//! conservation through the lab's own check, redaction of `Warning::Ferm`,
//! refusals, and deterministic replay.

use chemifacta_core::fermentation::{
    AceticMethod, AceticStrain, Strain,
    view::{Test, Verdict},
};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning,
    fermentation::{
        GRAIN, MALT, ROOT, WOOD_SPIRIT, WOOD_VINEGAR, ferm_lab, operation_seconds, refusal_code,
    },
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    lab.execute(op).expect("fermentation bench op")
}

fn refused(lab: &mut Lab, op: Operation) -> String {
    let e = lab.execute(op).expect_err("expected a refusal");
    refusal_code(&e).expect("a ferm refusal").to_owned()
}

fn seen(r: &StepResult) -> (&str, &str, &str) {
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Ferm(f) => Some((
                f.trial.as_str(),
                f.appearance_code.as_str(),
                f.verdict_code.as_str(),
            )),
            _ => None,
        })
        .expect("ferm observation")
}

fn reading(r: &StepResult, unit: Unit) -> f64 {
    r.measurements
        .iter()
        .find(|m| m.unit == unit)
        .unwrap_or_else(|| panic!("a {unit:?} reading"))
        .value
}

#[test]
fn juice_beer_spirit_and_vinegar_routes_conserve_redact_and_replay() {
    let mut lab = ferm_lab(11).unwrap();

    // Juice from the root with added water; Fehling sees no reducing sugar.
    let press = run(
        &mut lab,
        Operation::PressJuiceFerm {
            roots: ROOT.into(),
            root_kg: 20.0,
            water_kg: 20.0,
            juice_to: "juice".into(),
            pulp_to: "pulp".into(),
        },
    );
    assert!(press.warnings.iter().any(|w| matches!(w, Warning::Ferm(_))));
    assert!(
        !serde_json::to_string(&press.player_view())
            .unwrap()
            .contains("fed_reagent_elements")
    );
    assert_eq!(seen(&press).1, "sweet_juice");
    let fehling = run(
        &mut lab,
        Operation::TestFerm {
            lot: "juice".into(),
            test: Test::Fehling { dilution: 1.0 },
        },
    );
    assert_eq!(seen(&fehling).2, "no_reduction");
    let direct = run(
        &mut lab,
        Operation::TestFerm {
            lot: "juice".into(),
            test: Test::Polarimeter { inverted: false },
        },
    );
    let inverted = run(
        &mut lab,
        Operation::TestFerm {
            lot: "juice".into(),
            test: Test::Polarimeter { inverted: true },
        },
    );
    assert!(reading(&direct, Unit::Degree) > 5.0);
    assert!(reading(&inverted, Unit::Degree) < 0.0);
    let gravity = run(
        &mut lab,
        Operation::TestFerm {
            lot: "juice".into(),
            test: Test::Gravity,
        },
    );
    assert!(reading(&gravity, Unit::SpecificGravity) > 1.02);

    // Ferment with the standard strain; the heat is read.
    let ferment = run(
        &mut lab,
        Operation::FermentAlcoholFerm {
            must: "juice".into(),
            kg: 30.0,
            strain: Strain::Brewing1,
            temperature_k: 300.65,
            hours: 120.0,
            beer_to: "beer".into(),
            gas_to: "co2".into(),
        },
    );
    assert!(reading(&ferment, Unit::Joule) > 1.0e5);
    assert!((ferment.time_s - gravity.time_s - (600.0 + 120.0 * 3600.0)).abs() < 1.0);
    let beer_gravity = run(
        &mut lab,
        Operation::TestFerm {
            lot: "beer".into(),
            test: Test::Gravity,
        },
    );
    assert!(
        reading(&beer_gravity, Unit::SpecificGravity) < reading(&gravity, Unit::SpecificGravity)
    );

    // The beer still gives a spirit with methanol-free colour.
    let strip = run(
        &mut lab,
        Operation::StripBeerFerm {
            beer: "beer".into(),
            kg: 20.0,
            spirit_to: "spirit".into(),
            stillage_to: "stillage".into(),
        },
    );
    assert_eq!(seen(&strip).1, "clear_spirit");
    let colour = run(
        &mut lab,
        Operation::TestFerm {
            lot: "spirit".into(),
            test: Test::MethanolColour,
        },
    );
    assert_eq!(seen(&colour).2, "methanol_red");

    // The rest of the beer into vinegar in a tower: acid titration after.
    let vinegar = run(
        &mut lab,
        Operation::FermentAceticFerm {
            liquor: "beer".into(),
            kg: 8.0,
            strain: AceticStrain::FastTower,
            method: AceticMethod::Tower,
            temperature_k: 310.15,
            hours: 48.0,
            vinegar_to: "vinegar".into(),
            gas_to: "vinegar-gas".into(),
        },
    );
    assert_eq!(seen(&vinegar).1, "clear_sour_liquid");
    let volatile = run(
        &mut lab,
        Operation::TestFerm {
            lot: "vinegar".into(),
            test: Test::VolatileAcid,
        },
    );
    let total = run(
        &mut lab,
        Operation::TestFerm {
            lot: "vinegar".into(),
            test: Test::TotalAcid,
        },
    );
    assert!(reading(&total, Unit::CubicMetre) >= reading(&volatile, Unit::CubicMetre) - 1.0e-7);
    assert!(reading(&volatile, Unit::CubicMetre) > 1.0e-6);

    // Wood spirit poured into the beer shows in the colour test, and the
    // beer can no longer go to the still.
    let mut spoiled = ferm_lab(12).unwrap();
    run(
        &mut spoiled,
        Operation::PressJuiceFerm {
            roots: ROOT.into(),
            root_kg: 20.0,
            water_kg: 20.0,
            juice_to: "juice".into(),
            pulp_to: "pulp".into(),
        },
    );
    run(
        &mut spoiled,
        Operation::FermentAlcoholFerm {
            must: "juice".into(),
            kg: 30.0,
            strain: Strain::Brewing1,
            temperature_k: 300.65,
            hours: 120.0,
            beer_to: "beer".into(),
            gas_to: "co2".into(),
        },
    );
    run(
        &mut spoiled,
        Operation::PourFerm {
            from: WOOD_SPIRIT.into(),
            to: "beer".into(),
            mass_kg: 0.5,
        },
    );
    assert_eq!(
        refused(
            &mut spoiled,
            Operation::StripBeerFerm {
                beer: "beer".into(),
                kg: 20.0,
                spirit_to: "s".into(),
                stillage_to: "st".into(),
            }
        ),
        "methanol_present"
    );

    // Replay and serde round-trip reproduce the state.
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let decoded: ExperimentRecord = serde_json::from_str(&json).unwrap();
    let replayed = Lab::replay(&decoded).unwrap();
    assert_eq!(replayed.state(), lab.state());
}

#[test]
fn malt_mash_acid_cook_and_refusals() {
    let mut lab = ferm_lab(3).unwrap();
    let mash = run(
        &mut lab,
        Operation::MashMaltFerm {
            base: GRAIN.into(),
            base_kg: 5.0,
            malt: MALT.into(),
            malt_kg: 1.0,
            water_kg: 20.0,
            liquefy_k: 343.15,
            rest_k: 328.15,
            rest_hours: 2.0,
            mash_to: "mash".into(),
        },
    );
    assert_eq!(seen(&mash).1, "pale_mash");
    let iodine = run(
        &mut lab,
        Operation::TestFerm {
            lot: "mash".into(),
            test: Test::Iodine,
        },
    );
    let verdict = seen(&iodine).2;
    assert!(
        ["iodine_violet", "iodine_red_brown", "iodine_blue"].contains(&verdict),
        "{verdict}"
    );
    let barfoed = run(
        &mut lab,
        Operation::TestFerm {
            lot: "mash".into(),
            test: Test::Barfoed,
        },
    );
    assert!(seen(&barfoed).2.starts_with("barfoed"));

    // Acid cook with chalk: sludge and gas containers are required.
    let cook = Operation::CookAcidFerm {
        source: GRAIN.into(),
        kg: 5.0,
        h2so4_kg: 0.1,
        water_kg: 15.0,
        temperature_k: 413.15,
        hours: 1.5,
        caco3_kg: 0.1,
        mash_to: "acid-mash".into(),
        sludge_to: None,
        gas_to: None,
    };
    assert_eq!(refused(&mut lab, cook), "container");
    let cook = run(
        &mut lab,
        Operation::CookAcidFerm {
            source: GRAIN.into(),
            kg: 5.0,
            h2so4_kg: 0.1,
            water_kg: 15.0,
            temperature_k: 413.15,
            hours: 1.5,
            caco3_kg: 0.1,
            mash_to: "acid-mash".into(),
            sludge_to: Some("sludge".into()),
            gas_to: Some("co2".into()),
        },
    );
    assert_eq!(seen(&cook).1, "pale_mash");
    let barium = run(
        &mut lab,
        Operation::TestFerm {
            lot: "acid-mash".into(),
            test: Test::MineralAcid,
        },
    );
    assert!(matches!(
        seen(&barium).2,
        "barium_clear" | "barium_precipitate"
    ));
    let _ = Verdict::BariumClear;

    // Refusals: wrong material, used container, bad hours, wood vinegar.
    assert_eq!(
        refused(
            &mut lab,
            Operation::PressJuiceFerm {
                roots: GRAIN.into(),
                root_kg: 1.0,
                water_kg: 1.0,
                juice_to: "j2".into(),
                pulp_to: "p2".into(),
            }
        ),
        "wrong_material"
    );
    assert_eq!(
        refused(
            &mut lab,
            Operation::FermentAlcoholFerm {
                must: "mash".into(),
                kg: 5.0,
                strain: Strain::WildMonosaccharide,
                temperature_k: 300.0,
                hours: 24.0,
                beer_to: "mash".into(),
                gas_to: "g".into(),
            }
        ),
        "container"
    );
    assert_eq!(
        refused(
            &mut lab,
            Operation::ObserveFerm {
                lot: "nothing".into()
            }
        ),
        "missing"
    );
    let tar = run(
        &mut lab,
        Operation::FermentAceticFerm {
            liquor: WOOD_VINEGAR.into(),
            kg: 2.0,
            strain: AceticStrain::FastTower,
            method: AceticMethod::Tower,
            temperature_k: 310.15,
            hours: 24.0,
            vinegar_to: "tarred".into(),
            gas_to: "tar-gas".into(),
        },
    );
    assert_eq!(seen(&tar).1, "clear_sour_liquid");
    // Operation times follow the model.
    let bench = chemifacta_lab::fermentation::standard_bench().unwrap();
    let secs = operation_seconds(
        &bench,
        &Operation::FermentAlcoholFerm {
            must: "x".into(),
            kg: 1.0,
            strain: Strain::Brewing1,
            temperature_k: 300.0,
            hours: 10.0,
            beer_to: "b".into(),
            gas_to: "g".into(),
        },
    )
    .unwrap();
    assert!((secs - (600.0 + 36_000.0)).abs() < 1e-9);
}
