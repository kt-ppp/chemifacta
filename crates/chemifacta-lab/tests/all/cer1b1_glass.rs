//! CER1b-1: the glass bench (weigh a batch, melt, form, anneal, observe).

use chemifacta_core::glass::model::{Appearance, Cooling, GlassColor, Level, MeltState, Shape};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, Unit, Warning,
    glass::{self, GlassEvaluation, operation_seconds},
};

fn run(lab: &mut Lab, op: Operation) -> chemifacta_lab::StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(&op).expect("a glass operation");
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-9);
    r
}

fn evaluation(r: &chemifacta_lab::StepResult) -> &GlassEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Glass(e) => Some(&**e),
            _ => None,
        })
        .unwrap()
}

fn seen(r: &chemifacta_lab::StepResult) -> Appearance {
    match r.observations[..] {
        [ref o] => match o.kind {
            ObservationKind::Glass(a) => a,
            ref other => panic!("{other:?}"),
        },
        _ => panic!("one observation"),
    }
}

fn k(c: f64) -> f64 {
    c + 273.15
}

/// About 100 g of glass from the standard stocks.
fn weigh_batch(lab: &mut Lab) {
    for (from, grams) in [
        (glass::SAND, 77.0),
        (glass::SODA_ASH, 22.2),
        (glass::LIMESTONE, 24.4),
        (glass::CULLET, 10.0),
    ] {
        let r = run(
            lab,
            Operation::AddToBatch {
                from: from.into(),
                batch: glass::BATCH.into(),
                mass_kg: grams * 1e-3,
            },
        );
        assert_eq!(r.measurements.len(), 1);
        assert_eq!(r.measurements[0].unit, Unit::Kilogram);
    }
}

#[test]
fn a_round_on_the_standard_bench() {
    let mut lab = glass::glass_lab(7).unwrap();
    weigh_batch(&mut lab);
    let elements = chemifacta_core::element::ElementTable::builtin().unwrap();
    let batch_kg = lab.state().lots[glass::BATCH].mass_kg(&elements).unwrap();
    assert!((batch_kg - 0.1336).abs() < 1e-12, "{batch_kg}");
    // CER1b-1.1: the game's glass has no viscosity (Lyon 1974 on hold), so
    // forming it is refused and the bench is unchanged.
    let mut melted = glass::glass_lab(7).unwrap();
    for step in &lab.record().steps {
        melted.execute(step.operation.clone()).unwrap();
    }
    run(
        &mut melted,
        glass::round_steps(k(1450.0), 24.0 * 3600.0, None, Cooling::InAir)[0].clone(),
    );
    let before = melted.state().clone();
    let refused = melted.execute(Operation::FormGlass {
        melt: glass::MELT.into(),
        piece: glass::PIECE.into(),
        temperature_k: k(1000.0),
    });
    assert!(
        matches!(&refused, Err(chemifacta_lab::LabError::Invalid(m)) if m.contains("viscosity outside the data")),
        "{refused:?}"
    );
    assert_eq!(melted.state(), &before);
    let mut last = None;
    for op in glass::round_steps(
        k(1450.0),
        24.0 * 3600.0,
        None,
        Cooling::Annealed {
            hold_k: k(540.0),
            hold_s: 3600.0,
        },
    ) {
        let r = run(&mut lab, op);
        if let GlassEvaluation::Melt { result, .. } = evaluation(&r) {
            // Mass: the batch is the melt plus the CO2 and steam that left.
            let m = |f: &str| {
                chemifacta_core::metallurgy::lot::species_molar_mass_formula(f, &elements).unwrap()
            };
            let gas_kg: f64 = result.off_gas_mol.iter().map(|(f, n)| n * m(f)).sum();
            let glass_kg = result.product.mass_kg(&elements).unwrap();
            assert!((batch_kg - gas_kg - glass_kg).abs() < 1e-15, "{glass_kg}");
            assert!((glass_kg - 0.1138).abs() < 0.0005, "{glass_kg}");
        }
        last = Some(r);
    }
    let a = seen(last.as_ref().unwrap());
    assert_eq!(a.state, MeltState::Melted);
    assert_eq!(a.shape, Shape::Lump);
    assert_eq!(a.color, Some(GlassColor::PaleGreen));
    assert_eq!(a.stones, Some(Level::None));
    assert!(a.cooled && !a.cracked && !a.slumped);
    // The player sees the appearance and readings, never the evaluation.
    let view = last.unwrap().player_view();
    let text = serde_json::to_string(&view).unwrap();
    for secret in ["Na2O", "SiO2", "liquidus", "kelvin", "mol", "stones_left"] {
        assert!(!text.contains(secret), "{secret}");
    }
    // The whole record replays to the same state and readings.
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&json).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(Lab::replay_prefix(&back, 3).unwrap().state().elapsed_s, {
        let mut short = glass::glass_lab(7).unwrap();
        for step in &back.steps[..3] {
            short.execute(step.operation.clone()).unwrap();
        }
        short.state().elapsed_s
    });
}

#[test]
fn air_cooling_cracks_and_refusals_change_nothing() {
    let mut lab = glass::glass_lab(1).unwrap();
    weigh_batch(&mut lab);
    // Too cool to melt (below the liquidus, about 1060 C): crystals remain,
    // and forming is refused without changing the bench.
    run(
        &mut lab,
        Operation::MeltBatch {
            batch: glass::BATCH.into(),
            melt: glass::MELT.into(),
            settings: chemifacta_core::glass::model::MeltSettings {
                temperature_k: k(1000.0),
                hold_s: 3600.0,
            },
        },
    );
    let before = lab.state().clone();
    assert!(
        lab.execute(Operation::FormGlass {
            melt: glass::MELT.into(),
            piece: glass::PIECE.into(),
            temperature_k: k(950.0),
        })
        .is_err()
    );
    assert_eq!(lab.state(), &before);
    let r = run(
        &mut lab,
        Operation::ObserveGlass {
            lot: glass::MELT.into(),
        },
    );
    assert_eq!(seen(&r).state, MeltState::PartlyMelted);
    assert_eq!(seen(&r).stones, Some(Level::Many));
    // Remelted hotter, then left in its crucible to cool in the air (it
    // cannot be formed while Lyon 1974 is on hold): it cracks.
    for op in [
        Operation::MeltBatch {
            batch: glass::MELT.into(),
            melt: "cer-melt-2".into(),
            settings: chemifacta_core::glass::model::MeltSettings {
                temperature_k: k(1450.0),
                hold_s: 12.0 * 3600.0,
            },
        },
        Operation::AnnealGlass {
            piece: "cer-melt-2".into(),
            cooling: Cooling::InAir,
        },
    ] {
        run(&mut lab, op);
    }
    let r = run(
        &mut lab,
        Operation::ObserveGlass {
            lot: "cer-melt-2".into(),
        },
    );
    let a = seen(&r);
    assert!(a.cracked && a.cooled);
    assert_eq!(a.shape, Shape::Lump);
    // Weighing the glass on the balance works as for any lot.
    let r = lab
        .execute(Operation::WeighLot {
            lot: "cer-melt-2".into(),
            instrument: glass::BALANCE.into(),
        })
        .unwrap();
    assert!((r.measurements[0].value - 0.1138).abs() < 0.0005);
    // Not a glass operation on another bench; a furnace above the data.
    let mut met = chemifacta_lab::metallurgy::metallurgy_lab(1).unwrap();
    assert!(
        met.execute(Operation::ObserveGlass {
            lot: "met-ore".into()
        })
        .is_err()
    );
    let mut lab = glass::glass_lab(2).unwrap();
    weigh_batch(&mut lab);
    assert!(
        lab.execute(Operation::MeltBatch {
            batch: glass::BATCH.into(),
            melt: glass::MELT.into(),
            settings: chemifacta_core::glass::model::MeltSettings {
                temperature_k: 1900.0,
                hold_s: 0.0,
            },
        })
        .is_err()
    );
}

#[test]
fn lots_without_glass_history_keep_their_bytes() {
    let lab = glass::glass_lab(3).unwrap();
    let json = serde_json::to_string(&lab.record()).unwrap();
    assert!(!json.contains("\"glass\":"));
    let met = chemifacta_lab::metallurgy::metallurgy_lab(3).unwrap();
    assert!(
        !serde_json::to_string(&met.record())
            .unwrap()
            .contains("\"glass\":")
    );
}

/// A survey's river-sand sample (quartz and kaolinite, as `FieldSample::lot`
/// makes it; no iron in the world's sand) melts to a colourless glass.
#[test]
fn a_received_sand_sample_makes_colourless_glass() {
    use chemifacta_core::metallurgy::{
        lot::{Component, Lot, species_molar_mass},
        thermo::Species,
    };
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    let mol = |s: Species, kg: f64| Component::Phase {
        species: s,
        mol: kg / species_molar_mass(s, &e).unwrap(),
    };
    let sample = Lot::new(
        "material.field_sample",
        "field-sample-day-3",
        vec![mol(Species::Quartz, 0.85), mol(Species::Kaolinite, 0.15)],
    );
    let mut lab = glass::glass_lab(5).unwrap();
    lab.execute(Operation::ReceiveLot {
        to: "cer-field-1".into(),
        lot: sample,
    })
    .unwrap();
    for (from, grams) in [
        ("cer-field-1", 80.0),
        (glass::SODA_ASH, 24.0),
        (glass::LIMESTONE, 24.0),
    ] {
        run(
            &mut lab,
            Operation::AddToBatch {
                from: from.into(),
                batch: glass::BATCH.into(),
                mass_kg: grams * 1e-3,
            },
        );
    }
    let mut last = None;
    for op in glass::round_steps(k(1450.0), 48.0 * 3600.0, None, Cooling::InAir) {
        last = Some(run(&mut lab, op));
    }
    let a = seen(last.as_ref().unwrap());
    assert_eq!(a.state, MeltState::Melted);
    assert_eq!(a.color, Some(GlassColor::Colorless));
    assert!(a.cracked);
    assert!(Lab::replay(&lab.record()).is_ok());
}
