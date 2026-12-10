//! GEO1d: the porcelain bench (weigh a body and a glaze, fire, glaze, observe, test absorption).

use chemifacta_core::porcelain::{Condition, FireSettings, Gloss, Ring};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, Unit, Warning,
    porcelain::{self, PorcelainEvaluation, operation_seconds},
};

fn run(lab: &mut Lab, op: Operation) -> chemifacta_lab::StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(&op).expect("a porcelain operation");
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-9);
    // A record's validation needs every measurement to carry the step's own time.
    assert!(r.measurements.iter().all(|m| m.time_s == r.time_s));
    r
}

fn evaluation(r: &chemifacta_lab::StepResult) -> &PorcelainEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Porcelain(e) => Some(&**e),
            _ => None,
        })
        .unwrap()
}

fn at(k: f64, h: f64) -> FireSettings {
    FireSettings {
        temperature_k: k,
        hold_s: h * 3600.0,
    }
}

fn weigh(lab: &mut Lab, mix: &str, glaze: bool, parts: &[(&str, f64)]) {
    for (from, grams) in parts {
        let mass_kg = grams * 1e-3;
        let op = if glaze {
            Operation::AddToGlaze {
                from: (*from).into(),
                glaze: mix.into(),
                mass_kg,
            }
        } else {
            Operation::AddToBody {
                from: (*from).into(),
                body: mix.into(),
                mass_kg,
            }
        };
        let r = run(lab, op);
        assert_eq!(r.measurements.len(), 1);
        assert_eq!(r.measurements[0].unit, Unit::Kilogram);
    }
}

/// About 1 kg of body: kaolin 50, flint 25, potash feldspar 25 (mass) and water.
fn weigh_body(lab: &mut Lab) {
    weigh(
        lab,
        porcelain::BODY,
        false,
        &[
            (porcelain::KAOLIN, 500.0),
            (porcelain::FLINT, 250.0),
            (porcelain::POTASH_FELDSPAR, 250.0),
            (porcelain::WATER, 100.0),
        ],
    );
}

fn elements() -> chemifacta_core::element::ElementTable {
    chemifacta_core::element::ElementTable::builtin().unwrap()
}

#[test]
fn a_round_on_the_standard_bench_conserves_elements_and_hides_the_pores() {
    let mut lab = porcelain::porcelain_lab(7).unwrap();
    weigh_body(&mut lab);
    let body_kg = lab.state().lots[porcelain::BODY]
        .mass_kg(&elements())
        .unwrap();
    assert!((body_kg - 1.1).abs() < 1e-9, "{body_kg}");
    // The biscuit.
    let fire = Operation::FireBody {
        body: porcelain::BODY.into(),
        piece: porcelain::PIECE.into(),
        settings: at(1273.15, 3.0),
    };
    let r = run(&mut lab, fire);
    let PorcelainEvaluation::Fire {
        released_mol,
        state,
        ..
    } = evaluation(&r)
    else {
        panic!()
    };
    assert_eq!(state.condition, Condition::Underfired);
    // The mass left is the body less the water and nothing else (no carbonate here: the clay's
    // hydroxyl water counts).
    let piece_kg = lab.state().lots[porcelain::PIECE]
        .mass_kg(&elements())
        .unwrap();
    let gas_kg: f64 = released_mol
        .iter()
        .map(|(f, n)| {
            n * chemifacta_core::metallurgy::lot::species_molar_mass_formula(f, &elements())
                .unwrap()
        })
        .sum();
    assert!((body_kg - gas_kg - piece_kg).abs() < 1e-9, "{piece_kg}");
    // The glaze.
    weigh(
        &mut lab,
        porcelain::GLAZE,
        true,
        &[
            (porcelain::POTASH_FELDSPAR, 40.0),
            (porcelain::FLINT, 15.0),
            (porcelain::WHITING, 8.0),
        ],
    );
    let r = run(
        &mut lab,
        Operation::GlazePiece {
            piece: porcelain::PIECE.into(),
            glaze: porcelain::GLAZE.into(),
            settings: at(1573.15, 2.0),
        },
    );
    let PorcelainEvaluation::Glaze { state, .. } = evaluation(&r) else {
        panic!()
    };
    assert!(state.glaze.unwrap().seal > 0.9, "{state:?}");
    // The look: a glossy ringing piece; the player view carries no pores, no composition.
    let r = run(
        &mut lab,
        Operation::ObservePorcelain {
            lot: porcelain::PIECE.into(),
        },
    );
    let ObservationKind::Porcelain(a) = &r.observations[0].kind else {
        panic!()
    };
    assert_eq!(a.gloss, Gloss::Glossy);
    assert_eq!(a.ring, Ring::Clear);
    let text = serde_json::to_string(&r.player_view()).unwrap();
    for secret in [
        "porosity",
        "mullite",
        "liquid_volume",
        "melt_share",
        "kelvin",
    ] {
        assert!(!text.contains(secret), "{secret}");
    }
    // The absorption test: two readings of the balance, the glazed piece far tighter than the
    // biscuit was.
    let r = run(
        &mut lab,
        Operation::TestAbsorption {
            lot: porcelain::PIECE.into(),
        },
    );
    assert_eq!(r.measurements.len(), 2);
    let (dry, wet) = (r.measurements[0].value, r.measurements[1].value);
    let percent = 100.0 * (wet - dry) / dry;
    assert!(percent > -0.01 && percent < 1.0, "{percent}");
    let PorcelainEvaluation::Absorption { percent: truth, .. } = evaluation(&r) else {
        panic!()
    };
    assert!((truth - percent).abs() < 0.01, "{truth} {percent}");
    // The whole record replays to the same state and readings.
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&json).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
}

#[test]
fn the_bench_refuses_what_it_should_and_changes_nothing() {
    let mut lab = porcelain::porcelain_lab(3).unwrap();
    weigh_body(&mut lab);
    let before = lab.state().clone();
    // Out of the kiln's range; a stock is not a body; the empty container does not exist.
    for op in [
        Operation::FireBody {
            body: porcelain::BODY.into(),
            piece: porcelain::PIECE.into(),
            settings: at(2000.0, 1.0),
        },
        Operation::FireBody {
            body: porcelain::KAOLIN.into(),
            piece: porcelain::PIECE.into(),
            settings: at(1500.0, 1.0),
        },
        Operation::FireBody {
            body: "nothing".into(),
            piece: porcelain::PIECE.into(),
            settings: at(1500.0, 1.0),
        },
        Operation::ObservePorcelain {
            lot: porcelain::BODY.into(),
        },
        Operation::TestAbsorption {
            lot: porcelain::BODY.into(),
        },
        Operation::AddToBody {
            from: porcelain::KAOLIN.into(),
            body: porcelain::BODY.into(),
            mass_kg: 1000.0,
        },
    ] {
        assert!(lab.execute(op).is_err());
        assert_eq!(lab.state(), &before);
    }
    // A glaze weighed into a body is refused; another bench's operations are refused here and
    // porcelain operations on another bench too.
    assert!(
        lab.execute(Operation::AddToGlaze {
            from: porcelain::FLINT.into(),
            glaze: porcelain::BODY.into(),
            mass_kg: 0.001,
        })
        .is_err()
    );
    let mut other = chemifacta_lab::glass::glass_lab(1).unwrap();
    assert!(
        other
            .execute(Operation::AddToBody {
                from: chemifacta_lab::glass::SAND.into(),
                body: porcelain::BODY.into(),
                mass_kg: 0.001,
            })
            .is_err()
    );
}

#[test]
fn other_benches_keep_their_bytes() {
    let lab = porcelain::porcelain_lab(3).unwrap();
    let json = serde_json::to_string(&lab.record()).unwrap();
    assert!(json.contains("GEO1d-porcelain"));
    for other in [
        serde_json::to_string(&chemifacta_lab::glass::glass_lab(3).unwrap().record()).unwrap(),
        serde_json::to_string(
            &chemifacta_lab::metallurgy::metallurgy_lab(3)
                .unwrap()
                .record(),
        )
        .unwrap(),
    ] {
        assert!(!other.contains("\"porcelain\":"));
    }
}
