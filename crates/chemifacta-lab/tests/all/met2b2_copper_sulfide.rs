//! MET2b-2: the copper sulfide bench (roast, matte furnace, converter). The
//! lab checks the element exchange of every step itself; these tests check
//! the route, the clock, the refusals and what the player is shown.

use chemifacta_core::{
    element::ElementTable,
    metallurgy::copper_sulfide::{
        self as cu, MatteSettings, REFUSAL_MATTE_GRADE, REFUSAL_ROAST_TEMPERATURE, RoastSettings,
    },
};
use chemifacta_lab::{
    Lab, Operation, Warning,
    copper::{self, operation_seconds},
    metallurgy::MetallurgyEvaluation,
};

fn roast_settings(air_ratio: f64) -> RoastSettings {
    RoastSettings {
        temperature_k: 790.0,
        air_ratio,
        hold_s: 3600.0,
    }
}

fn sample(lab: &mut Lab, from: &str, to: &str, kg: f64) {
    lab.execute(Operation::SampleLot {
        from: from.into(),
        to: to.into(),
        mass_kg: kg,
    })
    .unwrap();
}

fn roast(lab: &mut Lab, ore: &str, kg: f64, ratio: f64) -> chemifacta_lab::StepResult {
    sample(lab, ore, "charge", kg);
    let op = Operation::FireCopperRoast {
        charge: "charge".into(),
        calcine: copper::CALCINE.into(),
        settings: roast_settings(ratio),
    };
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(&op).unwrap();
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    r
}

fn evaluation(r: &chemifacta_lab::StepResult) -> &MetallurgyEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Metallurgy(e) => Some(e.as_ref()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_route_from_ore_to_blister_closes_the_balances() {
    let e = ElementTable::builtin().unwrap();
    let v = cu::Values::bundled().unwrap();
    let mut lab = copper::copper_lab(3).unwrap();
    let r = roast(&mut lab, copper::ORE_RICH, 0.5, 0.5);
    assert!(matches!(
        evaluation(&r),
        MetallurgyEvaluation::CopperRoast { .. }
    ));
    // The player sees no composition.
    let seen = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!seen.contains("CopperRoast") && !seen.contains("sulfur_removed"));
    assert!(lab.state().lots.contains_key(copper::CALCINE));
    assert!(!lab.state().lots.contains_key("charge"));

    // The fluxes from the flux calculation of the analysed lots.
    let calcine = lab.state().lots[copper::CALCINE].clone();
    let probe = |lab: &Lab, id: &str| lab.state().lots[id].clone();
    let plan = cu::matte_flux_plan(
        Some(&calcine),
        Some(&probe(&lab, copper::FLUX_IRON)),
        Some(&probe(&lab, copper::FLUX_SILICA)),
        Some(&probe(&lab, copper::FLUX_LIMESTONE)),
        &v,
        &e,
    )
    .unwrap();
    let mass = calcine.mass_kg(&e).unwrap();
    sample(
        &mut lab,
        copper::FLUX_IRON,
        "iron",
        plan.iron_flux_kg_per_kg_calcine * mass,
    );
    sample(
        &mut lab,
        copper::FLUX_LIMESTONE,
        "lime",
        plan.limestone_kg_per_kg_calcine * mass + 1e-9,
    );
    let op = Operation::FireCopperMatteFurnace {
        calcine: copper::CALCINE.into(),
        fluxes: vec!["iron".into(), "lime".into()],
        matte: copper::MATTE.into(),
        slag: copper::MATTE_SLAG.into(),
        settings: MatteSettings { hold_s: 1800.0 },
    };
    let expected = operation_seconds(&op).unwrap();
    let before = lab.state().elapsed_s;
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    let MetallurgyEvaluation::CopperMatte { result, .. } = evaluation(&r) else {
        panic!("no matte evaluation");
    };
    assert!(result.slag_checks.iter().all(|c| c.within));
    assert!(lab.state().lots.contains_key(copper::MATTE));
    assert!(lab.state().lots.contains_key(copper::MATTE_SLAG));
    let seen = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!seen.contains("matte_grade") && !seen.contains("CopperMatte"));

    let matte_kg = lab.state().lots[copper::MATTE].mass_kg(&e).unwrap();
    sample(&mut lab, copper::FLUX_SILICA, "quartz", 0.4 * matte_kg);
    let op = Operation::BlowCopperConverter {
        matte: copper::MATTE.into(),
        fluxes: vec!["quartz".into()],
        blister: copper::BLISTER.into(),
        slag: copper::CONVERTER_SLAG.into(),
    };
    let expected = operation_seconds(&op).unwrap();
    let before = lab.state().elapsed_s;
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    let MetallurgyEvaluation::CopperConverter { result, .. } = evaluation(&r) else {
        panic!("no converter evaluation");
    };
    assert!(result.blister_copper_fraction > 0.95);
    assert!(lab.state().lots.contains_key(copper::BLISTER));
    assert!(lab.state().lots.contains_key(copper::CONVERTER_SLAG));
    // The balance reads the blister.
    let r = lab
        .execute(Operation::WeighLot {
            lot: copper::BLISTER.into(),
            instrument: copper::BALANCE.into(),
        })
        .unwrap();
    assert!(!r.measurements.is_empty());
}

#[test]
fn a_refused_setting_leaves_the_bench_unchanged_and_names_the_key() {
    let mut lab = copper::copper_lab(3).unwrap();
    sample(&mut lab, copper::ORE_DEPOSIT, "charge", 0.2);
    let before = lab.state().clone();
    let err = lab
        .execute(Operation::FireCopperRoast {
            charge: "charge".into(),
            calcine: copper::CALCINE.into(),
            settings: RoastSettings {
                temperature_k: 700.0,
                ..roast_settings(0.5)
            },
        })
        .unwrap_err();
    assert!(err.to_string().contains(REFUSAL_ROAST_TEMPERATURE), "{err}");
    assert_eq!(&before, lab.state());
}

#[test]
fn a_matte_outside_the_validity_range_is_not_smelted() {
    let mut lab = copper::copper_lab(3).unwrap();
    // The rich ore roasted hard leaves too little sulfur for the copper.
    roast(&mut lab, copper::ORE_RICH, 0.3, 1.5);
    sample(&mut lab, copper::FLUX_SILICA, "quartz", 0.1);
    let before = lab.state().clone();
    let err = lab
        .execute(Operation::FireCopperMatteFurnace {
            calcine: copper::CALCINE.into(),
            fluxes: vec!["quartz".into()],
            matte: copper::MATTE.into(),
            slag: copper::MATTE_SLAG.into(),
            settings: MatteSettings { hold_s: 600.0 },
        })
        .unwrap_err();
    assert!(err.to_string().contains(REFUSAL_MATTE_GRADE), "{err}");
    assert_eq!(&before, lab.state());
}

#[test]
fn the_bench_is_deterministic() {
    let run = || {
        let mut lab = copper::copper_lab(9).unwrap();
        roast(&mut lab, copper::ORE_DEPOSIT, 0.4, 0.3);
        lab.state().clone()
    };
    assert_eq!(run(), run());
}
