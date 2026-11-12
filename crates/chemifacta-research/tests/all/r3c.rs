//! R3c (docs/core/R3c.md): the mother-liquor pilots' recovery, the works'
//! actual limestone and the estimates a works' plan uses.
use chemifacta_lab::{
    Calibration, Measurement, Unit,
    ammonia_recovery::{PILOT_TOTAL_RECOVERY, RecoveryConditions, run_pilot},
    preheater::*,
};
use chemifacta_research::{
    ammonia_recovery::{RecoveryPrediction, RecoveryPredictionQuery, RecoveryPredictionScope},
    preheater::*,
    *,
};
use std::collections::BTreeMap;

fn metadata(id: u64, aliquot: &str) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day: id,
            second_of_day: 0,
        },
        purpose: "アンモニアの回収".into(),
        method: "アンモニアの回収".into(),
        aliquot: aliquot.into(),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}

fn works(trays: u32) -> RecoveryConditions {
    RecoveryConditions {
        lime_stoichiometric_ratio: 1.0,
        preheater_stages: trays,
        ..RecoveryConditions::improved()
    }
}

fn pilot(trays: u32, seed: u64) -> PreheaterPilotRecord {
    run_preheater_pilot(&works(trays), 100.0, seed).unwrap()
}

fn reading(p: &PreheaterPilotRecord, id: &str) -> f64 {
    p.readings()
        .iter()
        .find(|m| m.instrument == id)
        .unwrap()
        .value
}

fn fraction(p: RecoveryPrediction) -> f64 {
    match p {
        RecoveryPrediction::Estimate { fraction, .. } => fraction,
        other => panic!("{other:?}"),
    }
}

fn kg(p: LimestonePrediction) -> f64 {
    match p {
        LimestonePrediction::Estimate {
            limestone_kg_per_t, ..
        } => limestone_kg_per_t,
        other => panic!("{other:?}"),
    }
}

fn factory_limestone(value: f64, day: u64) -> Measurement {
    Measurement {
        vessel: format!("factory-1-day-{day}"),
        instrument: FACTORY_LIMESTONE.into(),
        time_s: 86400.0,
        value,
        unit: Unit::KilogramPerTonne,
        resolution: 0.1,
        standard_uncertainty: 0.1 / 12.0_f64.sqrt(),
        maximum_error: 0.05,
        calibration: Calibration::Calibrated,
    }
}

#[test]
fn liquor_recovery_comes_from_the_mother_liquor_pilots_only() {
    let mut notebook = Notebook::default();
    let mut study = PreheaterStudy::default();
    let query = |trays| PreheaterQuery {
        conditions: works(trays),
    };
    assert_eq!(
        notebook.predict_liquor_recovery(&query(4)),
        RecoveryPrediction::Unmeasured
    );
    // The ammonium chloride standard's pilot (R2 trays, which measure their
    // total recovery) is another liquor: never used.
    let trays = Some(chemifacta_lab::ammonia_recovery::ContactorDesign::BubbleCapTray);
    let standard_conditions = RecoveryConditions {
        contactor: trays,
        absorber: chemifacta_lab::ammonia_recovery::AbsorberConditions {
            contactor: trays,
            ..Default::default()
        },
        ..Default::default()
    };
    let standard = run_pilot(&standard_conditions, 100.0, 3).unwrap();
    notebook
        .insert_recovery_pilot(&standard, metadata(1, "standard-pilot"))
        .unwrap();
    for c in [works(0), standard_conditions] {
        assert_eq!(
            notebook.predict_liquor_recovery(&PreheaterQuery { conditions: c }),
            RecoveryPrediction::Unmeasured
        );
    }
    let (zero, four) = (pilot(0, 11), pilot(4, 12));
    for (id, p) in [(2, &zero), (3, &four)] {
        study
            .record_pilot_run(
                &mut notebook,
                p.record(),
                metadata(id, &format!("pilot-{id}")),
            )
            .unwrap();
    }
    let at_zero = fraction(notebook.predict_liquor_recovery(&query(0)));
    let at_four = fraction(notebook.predict_liquor_recovery(&query(4)));
    assert_eq!(at_zero, reading(&zero, PILOT_TOTAL_RECOVERY));
    assert_eq!(at_four, reading(&four, PILOT_TOTAL_RECOVERY));
    // One-axis interpolation along the pre-heater trays.
    let two = fraction(notebook.predict_liquor_recovery(&query(2)));
    assert!((two - 0.5 * (at_zero + at_four)).abs() < 1e-12);
    // Outside the records: no estimate.
    assert_eq!(
        notebook.predict_liquor_recovery(&query(6)),
        RecoveryPrediction::Unsupported
    );
    // The standard's estimate is untouched by the mother-liquor pilots.
    let standard_query = notebook.recovery_prediction_queries(RecoveryPredictionScope::Total);
    assert_eq!(standard_query.len(), 1);
    assert!(matches!(
        notebook.predict_recovery(&standard_query[0]),
        RecoveryPrediction::Estimate { .. }
    ));
    // A pilot run before R3c (no meter) has no recovery reading.
    let mut old = pilot(4, 13).record().clone();
    for bench in [&mut old.initial, &mut old.final_state] {
        bench.instruments.remove("recovery-concentration-meter");
    }
    old.steps[0].result.measurements.truncate(3);
    let mut only_old = Notebook::default();
    PreheaterStudy::default()
        .record_pilot_run(&mut only_old, &old, metadata(4, "old"))
        .unwrap();
    assert_eq!(
        only_old.predict_liquor_recovery(&query(4)),
        RecoveryPrediction::Unmeasured
    );
}

#[test]
fn the_works_limestone_comes_from_its_own_days_before_the_pilots() {
    let mut notebook = Notebook::default();
    let mut study = PreheaterStudy::default();
    let query = |trays| PreheaterQuery {
        conditions: works(trays),
    };
    assert_eq!(
        notebook.predict_works_limestone(&query(4)),
        LimestonePrediction::Unmeasured
    );
    let (zero, four) = (pilot(0, 21), pilot(4, 22));
    for (id, p) in [(1, &zero), (2, &four)] {
        study
            .record_pilot_run(
                &mut notebook,
                p.record(),
                metadata(id, &format!("pilot-{id}")),
            )
            .unwrap();
    }
    // Pilots only: the works' estimate is the pilots'.
    assert_eq!(
        notebook.predict_works_limestone(&query(4)),
        notebook.predict_limestone(&query(4))
    );
    // Two production days of a works with 4 trays.
    for day in [3, 4] {
        let id = notebook
            .insert_limestone_factory(
                works(4),
                factory_limestone(1000.0, day),
                metadata(day, &format!("factory-1-day-{day}")),
            )
            .unwrap();
        assert_eq!(notebook.limestone_factory_conditions(id), Some(&works(4)));
        assert_eq!(notebook.preheater_pilot_conditions(id), None);
    }
    // The works' days alone at their point, never averaged with the pilot.
    match notebook.predict_works_limestone(&query(4)) {
        LimestonePrediction::Estimate {
            limestone_kg_per_t,
            records,
            ..
        } => {
            assert_eq!(limestone_kg_per_t, 1000.0);
            assert_eq!(records, vec![RecordId(3), RecordId(4)]);
        }
        other => panic!("{other:?}"),
    }
    // Where the works has no estimate, the pilots' (not interpolated
    // between a works' point and a pilot's).
    assert_eq!(
        kg(notebook.predict_works_limestone(&query(2))),
        kg(notebook.predict_limestone(&query(2)))
    );
    assert_eq!(
        kg(notebook.predict_works_limestone(&query(0))),
        reading(&zero, PILOT_LIMESTONE)
    );
    // The pilot estimate ignores the works' records.
    assert_eq!(
        kg(notebook.predict_limestone(&query(4))),
        reading(&four, PILOT_LIMESTONE)
    );
    // Works' records but no pilot and no matching works' point.
    let mut works_only = Notebook::default();
    works_only
        .insert_limestone_factory(works(4), factory_limestone(990.0, 1), metadata(1, "f"))
        .unwrap();
    assert_eq!(
        works_only.predict_works_limestone(&query(2)),
        LimestonePrediction::Unsupported
    );
    // Invalid readings are refused; the notebook keeps its records on a
    // round trip and validates.
    for bad in [
        Measurement {
            instrument: lab_limestone(),
            ..factory_limestone(1000.0, 9)
        },
        Measurement {
            calibration: Calibration::Uncalibrated,
            ..factory_limestone(1000.0, 9)
        },
        factory_limestone(-1.0, 9),
    ] {
        assert!(
            notebook
                .clone()
                .insert_limestone_factory(works(4), bad, metadata(9, "bad"))
                .is_err()
        );
    }
    let text = serde_json::to_string(&notebook).unwrap();
    let back: Notebook = serde_json::from_str(&text).unwrap();
    back.validate().unwrap();
    assert_eq!(back, notebook);
    // A factory record is not executable in the laboratory.
    assert!(
        PlayerOperation::RecordLimestoneFactory {
            conditions: works(4)
        }
        .to_lab()
        .is_err()
    );
}

fn lab_limestone() -> String {
    PILOT_LIMESTONE.into()
}

/// The R2 recovery estimate has the pre-heater trays as an axis: a works'
/// record with a pre-heater is not the point of a still without one.
#[test]
fn pre_heater_trays_are_an_axis_of_the_recovery_estimate() {
    let mut notebook = Notebook::default();
    let reading = |value, day: u64| Measurement {
        vessel: format!("factory-1-day-{day}"),
        instrument: FACTORY_RECOVERY.into(),
        time_s: 86400.0,
        value,
        unit: Unit::Fraction,
        resolution: 0.001,
        standard_uncertainty: 0.001 / 12.0_f64.sqrt(),
        maximum_error: 0.0005,
        calibration: Calibration::Calibrated,
    };
    notebook
        .insert_recovery_factory(works(4), 1000.0, 6.0, reading(0.9, 1), metadata(1, "a"))
        .unwrap();
    let query = |trays| RecoveryPredictionQuery {
        conditions: works(trays),
        scope: RecoveryPredictionScope::Total,
        feed_water_kg: 1000.0,
        feed_ammonia_mol_per_kg_water: 6.0,
    };
    assert_eq!(fraction(notebook.predict_recovery(&query(4))), 0.9);
    assert_eq!(
        notebook.predict_recovery(&query(0)),
        RecoveryPrediction::Unsupported
    );
    notebook
        .insert_recovery_factory(works(0), 1000.0, 6.0, reading(0.8, 2), metadata(2, "b"))
        .unwrap();
    assert_eq!(fraction(notebook.predict_recovery(&query(0))), 0.8);
    assert!((fraction(notebook.predict_recovery(&query(2))) - 0.85).abs() < 1e-12);
}
