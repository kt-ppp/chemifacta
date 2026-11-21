//! CER1b-2: the lime bench (burn, slake, mix, mould, cure, test).

use chemifacta_core::{
    element::ElementTable,
    lime::{
        Amounts, Level,
        calcine::{CalcineSettings, Ventilation},
        mortar::{Curing, Shape},
        slake::{BinderForm, SlakeSettings},
        strength::{LBF_N, StrengthMode, Unevaluated},
    },
    metallurgy::{
        lot::{Component, Lot, species_molar_mass},
        thermo::Species,
    },
};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Warning,
    lime::{self, LimeEvaluation, LimeObservation, operation_seconds},
};

const DAY: f64 = 86_400.0;

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(&op).expect("a lime operation");
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    r
}

fn seen(r: &StepResult) -> LimeObservation {
    match &r.observations[..] {
        [o] => match &o.kind {
            ObservationKind::Lime(a) => a.clone(),
            other => panic!("{other:?}"),
        },
        _ => panic!("one observation"),
    }
}

fn k(c: f64) -> f64 {
    c + 273.15
}

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn burn(lab: &mut Lab, from: &str, grams: f64, c: f64, hours: f64) -> StepResult {
    lab.execute(Operation::SampleLot {
        from: from.into(),
        to: lime::CHARGE.into(),
        mass_kg: grams * 1e-3,
    })
    .unwrap();
    run(
        lab,
        Operation::CalcineLot {
            charge: lime::CHARGE.into(),
            product: lime::BURNT.into(),
            settings: CalcineSettings {
                temperature_k: k(c),
                hold_s: hours * 3600.0,
                ventilation: Ventilation::Covered,
            },
        },
    )
}

/// An air lime from the standard limestone, slaked to Sabin's paste (twice
/// its lime's weight of water), mixed with Sabin's row-1 sand and moulded
/// into three briquettes (55 h in the mould).
fn sabin_round(lab: &mut Lab) {
    let e = elements();
    let r = burn(lab, lime::LIMESTONE, 100.0, 1000.0, 2.0);
    assert!(matches!(
        seen(&run(
            lab,
            Operation::ObserveLime {
                lot: lime::BURNT.into()
            }
        )),
        LimeObservation::Burnt(v) if v.unburnt == Some(Level::None)
    ));
    let LimeEvaluation::Calcine { result, .. } = r
        .warnings
        .iter()
        .find_map(|w| match w {
            Warning::Lime(e) => Some(&**e),
            _ => None,
        })
        .unwrap()
    else {
        panic!()
    };
    assert!(result.decomposed_mol > 0.98);
    let lime_kg = Amounts::of(&lab.state().lots[lime::BURNT]).unwrap().lime * 56.0774e-3;
    run(
        lab,
        Operation::SlakeLime {
            lime: lime::BURNT.into(),
            water: lime::WATER.into(),
            water_kg: 2.0 * lime_kg,
            product: lime::SLAKED.into(),
            settings: SlakeSettings { wait_s: DAY },
        },
    );
    match seen(&run(
        lab,
        Operation::ObserveLime {
            lot: lime::SLAKED.into(),
        },
    )) {
        LimeObservation::Slaked(v) => {
            assert_eq!(v.form, BinderForm::Putty);
            assert_eq!(v.unslaked, Level::None);
            assert!(v.heated);
        }
        other => panic!("{other:?}"),
    }
    let paste_kg = lab.state().lots[lime::SLAKED].mass_kg(&e).unwrap();
    let lime_cao = {
        let a = Amounts::of(&lab.state().lots[lime::SLAKED]).unwrap();
        a.free_calcium() * 56.0774e-3
    };
    run(
        lab,
        Operation::AddToMortar {
            from: lime::SLAKED.into(),
            mortar: lime::MORTAR.into(),
            mass_kg: paste_kg,
        },
    );
    run(
        lab,
        Operation::AddToMortar {
            from: lime::SAND.into(),
            mortar: lime::MORTAR.into(),
            mass_kg: lime_cao * 700.0 / 238.0,
        },
    );
    run(
        lab,
        Operation::MouldSpecimens {
            mortar: lime::MORTAR.into(),
            shape: Shape::Briquette,
            count: 3,
            demould_s: 55.0 * 3600.0,
            prefix: lime::SPECIMEN.into(),
        },
    );
}

fn strength(r: &StepResult) -> (Option<f64>, Option<Unevaluated>, Option<f64>) {
    match seen(r) {
        LimeObservation::Strength {
            load_n,
            unevaluated,
            front_mm,
            ..
        } => (load_n, unevaluated, front_mm),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_round_on_the_standard_bench() {
    let mut lab = lime::lime_lab(11).unwrap();
    sabin_round(&mut lab);
    let moulded = lab.state().elapsed_s;
    let ids = |n: usize| format!("{}-{n}", lime::SPECIMEN);
    // One briquette under water, two in room air; 28 days from moulding.
    run(
        &mut lab,
        Operation::CureSpecimens {
            specimens: vec![ids(3)],
            curing: Curing::Water,
            days: 0.0,
        },
    );
    let room = Curing::room().unwrap();
    let wait = 28.0 - (lab.state().elapsed_s - moulded + 600.0) / DAY;
    let r = run(
        &mut lab,
        Operation::CureSpecimens {
            specimens: vec![ids(1), ids(2)],
            curing: room,
            days: wait,
        },
    );
    // The curing took CO2 from the room and gave water to it (conserved by
    // the bench's check on every step).
    let curing = r
        .warnings
        .iter()
        .find_map(|w| match w {
            Warning::Lime(e) => match &**e {
                LimeEvaluation::Curing { aging, .. } => Some(*aging),
                _ => None,
            },
            _ => None,
        })
        .unwrap();
    assert!(curing.co2_from_room_mol > 0.0 && curing.water_to_room_mol > 0.0);
    let tested = run(
        &mut lab,
        Operation::TestStrength {
            specimen: ids(1),
            mode: StrengthMode::Tension,
        },
    );
    let (load, why, front) = strength(&tested);
    assert_eq!(why, None);
    assert!((load.unwrap() - 46.0 * LBF_N).abs() < 1e-9);
    // CER1c-2: the testing machine's reading: Sabin's row 1 (46 lbf, its
    // five briquettes 26-58 lbf) in newtons, read at the end of the test.
    let reading = &tested.measurements[0];
    assert_eq!(reading.instrument, lime::TESTER);
    assert_eq!(reading.unit, chemifacta_lab::Unit::Newton);
    assert_eq!(reading.calibration, chemifacta_lab::Calibration::Calibrated);
    assert!((reading.value - 46.0 * LBF_N).abs() < 1e-9);
    assert!((reading.maximum_error - 20.0 * LBF_N).abs() < 1e-9);
    assert!((reading.standard_uncertainty - 32.0 * LBF_N / 12f64.sqrt()).abs() < 1e-9);
    assert!((reading.resolution - LBF_N).abs() < 1e-12);
    assert_eq!(reading.time_s, tested.time_s);
    assert_eq!(tested.player_view().measurements.len(), 1);
    // A briquette (25.4 mm) is smaller than the carbonation series' cylinders.
    assert_eq!(front, None);
    // Under water: not evaluated, not zero. Broken twice: refused.
    let wet = run(
        &mut lab,
        Operation::TestStrength {
            specimen: ids(3),
            mode: StrengthMode::Tension,
        },
    );
    let (load, why, _) = strength(&wet);
    assert_eq!((load, why), (None, Some(Unevaluated::Curing)));
    // Not evaluated: no reading of the machine either.
    assert!(wet.measurements.is_empty());
    let before = lab.state().clone();
    assert!(
        lab.execute(Operation::TestStrength {
            specimen: ids(1),
            mode: StrengthMode::Tension,
        })
        .is_err()
    );
    assert_eq!(lab.state(), &before);
    // The third at 3 months: Sabin row 7.
    let wait = 91.0 - (lab.state().elapsed_s - moulded + 600.0) / DAY;
    run(
        &mut lab,
        Operation::CureSpecimens {
            specimens: vec![ids(2)],
            curing: room,
            days: wait,
        },
    );
    let (load, why, _) = strength(&run(
        &mut lab,
        Operation::TestStrength {
            specimen: ids(2),
            mode: StrengthMode::Tension,
        },
    ));
    assert_eq!(why, None);
    assert!((load.unwrap() - 47.0 * LBF_N).abs() < 1e-9);
    // The player sees observations and readings, never the evaluation.
    let last = lab.record().steps.last().unwrap().result.clone();
    let text = serde_json::to_string(&last.player_view()).unwrap();
    for secret in ["sabin", "row", "larnite", "mol", "portlandite", "Calcite"] {
        assert!(!text.contains(secret), "{secret}");
    }
    // The whole record replays to the same state; a prefix too.
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&json).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    let prefix = Lab::replay_prefix(&back, 6).unwrap();
    let mut short = lime::lime_lab(11).unwrap();
    for step in &back.steps[..6] {
        short.execute(step.operation.clone()).unwrap();
    }
    assert_eq!(prefix.state(), short.state());
}

#[test]
fn curing_in_one_step_or_several_and_saving_between() {
    let mut one = lime::lime_lab(4).unwrap();
    sabin_round(&mut one);
    let mut several = Lab::replay(&one.record()).unwrap();
    let all = |lab: &Lab| -> Vec<String> {
        lab.state()
            .lots
            .keys()
            .filter(|id| id.starts_with(lime::SPECIMEN))
            .cloned()
            .collect()
    };
    let room = Curing::room().unwrap();
    let specimens = all(&one);
    run(
        &mut one,
        Operation::CureSpecimens {
            specimens: specimens.clone(),
            curing: room,
            days: 30.0,
        },
    );
    for days in [2.0, 3.5, 10.0, 14.5] {
        run(
            &mut several,
            Operation::CureSpecimens {
                specimens: specimens.clone(),
                curing: room,
                days,
            },
        );
        // Saved and read back between the days.
        let json = serde_json::to_string(&several.record()).unwrap();
        several = Lab::replay(&serde_json::from_str(&json).unwrap()).unwrap();
    }
    assert_eq!(one.state().elapsed_s, several.state().elapsed_s);
    for id in all(&one) {
        let (a, b) = (
            Amounts::of(&one.state().lots[&id]).unwrap(),
            Amounts::of(&several.state().lots[&id]).unwrap(),
        );
        assert!((a.calcite - b.calcite).abs() < 1e-15, "{id}");
        assert!((a.portlandite - b.portlandite).abs() < 1e-15);
        assert!((a.water - b.water).abs() < 1e-15);
    }
}

#[test]
fn refusals_change_nothing() {
    let mut lab = lime::lime_lab(2).unwrap();
    lab.execute(Operation::SampleLot {
        from: lime::CLAYEY_LIMESTONE.into(),
        to: lime::CHARGE.into(),
        mass_kg: 0.05,
    })
    .unwrap();
    let before = lab.state().clone();
    for op in [
        // Above the USGS rows; a siliceous charge above the hydraulic data.
        Operation::CalcineLot {
            charge: lime::CHARGE.into(),
            product: lime::BURNT.into(),
            settings: CalcineSettings {
                temperature_k: 1900.0,
                hold_s: 3600.0,
                ventilation: Ventilation::Covered,
            },
        },
        Operation::CalcineLot {
            charge: lime::CHARGE.into(),
            product: lime::BURNT.into(),
            settings: CalcineSettings {
                temperature_k: k(1250.0),
                hold_s: 3600.0,
                ventilation: Ventilation::Covered,
            },
        },
        // Quicklime into a mortar (slake it first); limestone is not a lime.
        Operation::AddToMortar {
            from: lime::QUICKLIME.into(),
            mortar: lime::MORTAR.into(),
            mass_kg: 0.01,
        },
        Operation::SlakeLime {
            lime: lime::LIMESTONE.into(),
            water: lime::WATER.into(),
            water_kg: 0.01,
            product: lime::SLAKED.into(),
            settings: SlakeSettings { wait_s: 60.0 },
        },
    ] {
        assert!(lab.execute(op.clone()).is_err(), "{op:?}");
        assert_eq!(lab.state(), &before);
    }
    // Accelerated curing (4 % CO2) is outside the hardening data.
    for (from, g) in [
        (lime::HYDRATE, 30.0),
        (lime::SAND, 170.0),
        (lime::WATER, 30.0),
    ] {
        lime::add(&mut lab, from, g).unwrap();
    }
    lab.execute(Operation::MouldSpecimens {
        mortar: lime::MORTAR.into(),
        shape: Shape::Briquette,
        count: 1,
        demould_s: DAY,
        prefix: lime::SPECIMEN.into(),
    })
    .unwrap();
    let before = lab.state().clone();
    let accelerated = lab.execute(Operation::CureSpecimens {
        specimens: vec![format!("{}-1", lime::SPECIMEN)],
        curing: Curing::Air {
            temperature_k: 293.15,
            relative_humidity: 0.6,
            co2_fraction: 0.04,
        },
        days: 7.0,
    });
    assert!(accelerated.is_err());
    assert_eq!(lab.state(), &before);
    // Lime operations on the glass bench are refused.
    let mut glass = chemifacta_lab::glass::glass_lab(1).unwrap();
    assert!(
        glass
            .execute(Operation::ObserveLime {
                lot: "cer-sand".into()
            })
            .is_err()
    );
}

#[test]
fn lots_without_lime_history_keep_their_bytes() {
    let met = chemifacta_lab::metallurgy::metallurgy_lab(3).unwrap();
    assert!(
        !serde_json::to_string(&met.record())
            .unwrap()
            .contains("\"lime\":")
    );
    let glass = chemifacta_lab::glass::glass_lab(3).unwrap();
    assert!(
        !serde_json::to_string(&glass.record())
            .unwrap()
            .contains("\"lime\":")
    );
}

/// A survey's limestone sample (calcite, quartz and kaolinite, as
/// `FieldSample::lot` makes it) is received, burnt and slaked.
#[test]
fn a_received_limestone_sample_burns_and_slakes() {
    let e = elements();
    let mol = |s: Species, kg: f64| Component::Phase {
        species: s,
        mol: kg / species_molar_mass(s, &e).unwrap(),
    };
    let sample = Lot::new(
        "material.limestone_ore",
        "field-sample-day-4",
        vec![
            mol(Species::Calcite, 0.85),
            mol(Species::Quartz, 0.10),
            mol(Species::Kaolinite, 0.05),
        ],
    );
    let mut lab = lime::lime_lab(5).unwrap();
    lab.execute(Operation::ReceiveLot {
        to: "lime-field-1".into(),
        lot: sample,
    })
    .unwrap();
    burn(&mut lab, "lime-field-1", 200.0, 1000.0, 3.0);
    let a = Amounts::of(&lab.state().lots[lime::BURNT]).unwrap();
    assert!(a.larnite > 0.0 && a.gehlenite > 0.0 && a.calcite == 0.0);
    run(
        &mut lab,
        Operation::SlakeLime {
            lime: lime::BURNT.into(),
            water: lime::WATER.into(),
            water_kg: 0.05,
            product: lime::SLAKED.into(),
            settings: SlakeSettings { wait_s: 3600.0 },
        },
    );
    assert!(Lab::replay(&lab.record()).is_ok());
}
