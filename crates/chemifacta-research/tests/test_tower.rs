use chemifacta_lab::{ExperimentRecord, Lab, Unit, ammonia_recovery::*};
use chemifacta_research::{ammonia_recovery::RecoveryStudy, *};
use std::collections::BTreeMap;

fn conditions(design: ContactorDesign) -> RecoveryConditions {
    RecoveryConditions {
        contactor: Some(design),
        stages: 4,
        temperature_k: 363.15,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 600.0,
        lime_stoichiometric_ratio: 1.1,
        absorber: AbsorberConditions {
            contactor: Some(ContactorDesign::BubbleCapTray),
            stages: 4,
            ..Default::default()
        },
        ..Default::default()
    }
}
fn metadata(id: u64) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day: id,
            second_of_day: 0,
        },
        purpose: "tower test".into(),
        method: "concentration assay".into(),
        aliquot: format!("aliquot-{id}"),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}
fn experiment(c: &RecoveryConditions, seed: u64, blank: bool) -> ExperimentRecord {
    let mut lab = if blank {
        recovery_lab_blank(seed)
    } else {
        recovery_lab(seed)
    }
    .unwrap();
    run_test_tower(&mut lab, c).unwrap();
    lab.record()
}
fn interval(n: &Notebook, study: &RecoveryStudy) -> (f64, f64) {
    let source = study.reading(study.latest_record().unwrap()).unwrap();
    let DatumRef::Measurement(index) = source.datum else {
        panic!()
    };
    let m = &n.record(source.record).unwrap().steps[source.step]
        .report
        .measurements[index];
    (
        (m.value - 5.0 * m.maximum_error).max(0.0),
        m.value + 5.0 * m.maximum_error,
    )
}

#[test]
fn tower_efficiency_and_hetp_use_observation_prediction_validation_reproduction_and_pilot() {
    for design in [
        ContactorDesign::BubbleCapTray,
        ContactorDesign::Packed { height_m: 2.0 },
    ] {
        let c = conditions(design);
        let mut n = Notebook::default();
        let mut study = RecoveryStudy::default();
        let baseline = experiment(&c, 10, false);
        study
            .record_lab(&mut n, &baseline, metadata(1), false)
            .unwrap();
        let claim = study
            .add_claim(&mut n, "この塔の性能を独立に確かめる".into())
            .unwrap();
        assert_eq!(
            study.assessment(&n).unwrap().stage,
            KnowledgeStage::Candidate
        );
        // M4 still has the explicit observed state before a hypothesis.
        n.set_hypothesis(claim, None).unwrap();
        assert_eq!(
            study.assessment(&n).unwrap().stage,
            KnowledgeStage::Observed
        );
        n.set_hypothesis(claim, Some("同じ形式・条件で性能を再現できる".into()))
            .unwrap();
        let (low, high) = interval(&n, &study);
        study.predict(&mut n, low, high).unwrap();
        study
            .record_lab(&mut n, &experiment(&c, 11, true), metadata(2), true)
            .unwrap();
        let blank_source = study.reading(RecordId(2)).unwrap();
        let DatumRef::Measurement(blank_index) = blank_source.datum else {
            panic!()
        };
        let blank = &n.record(RecordId(2)).unwrap().steps[blank_source.step]
            .report
            .measurements[blank_index];
        assert_eq!(blank.instrument, TOWER_INLET_CONCENTRATION);
        assert_eq!(blank.unit, Unit::MolPerKilogramWater);
        study
            .record_lab(&mut n, &experiment(&c, 12, false), metadata(3), false)
            .unwrap();
        study.validate(&mut n, RecordId(3)).unwrap();
        assert_eq!(
            study.assessment(&n).unwrap().stage,
            KnowledgeStage::Verified,
            "{:?}",
            study.assessment(&n)
        );
        study
            .record_lab(&mut n, &experiment(&c, 13, false), metadata(4), false)
            .unwrap();
        study.reproduce(&mut n, RecordId(4)).unwrap();
        assert_eq!(
            study.assessment(&n).unwrap().stage,
            KnowledgeStage::Reproducible
        );
        let (low, high) = interval(&n, &study);
        study.predict(&mut n, low, high).unwrap();
        let pilot = run_pilot(&c, 100.0, 14).unwrap();
        study.record_pilot(&mut n, &pilot, metadata(5)).unwrap();
        assert_eq!(
            study.assessment(&n).unwrap().stage,
            KnowledgeStage::IndustrialEstablished,
            "{:?}",
            study.assessment(&n)
        );
        assert!(
            n.claim(claim)
                .unwrap()
                .evidence()
                .any(|e| e.source.datum == DatumRef::PilotTowerPerformance)
        );
        let q = RecoveryPredictionQuery {
            conditions: c,
            scope: RecoveryPredictionScope::Total,
            feed_water_kg: 10.0,
            feed_ammonia_mol_per_kg_water: 0.1,
        };
        assert!(matches!(
            n.predict_recovery(&q),
            RecoveryPrediction::Estimate { .. }
        ));
        study.validate_state(&n).unwrap();
        let bytes = serde_json::to_vec(&n).unwrap();
        let restored: Notebook = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(bytes, serde_json::to_vec(&restored).unwrap());
        assert_eq!(n.assess_claim(claim), restored.assess_claim(claim));
        assert_eq!(n.predict_recovery(&q), restored.predict_recovery(&q));
        let mut forged = baseline.clone();
        forged.steps[0].result.measurements[0].value += 1.0;
        assert!(Lab::replay(&forged).is_err());
        let before = n.clone();
        assert!(n.insert_recovery_lab(&forged, metadata(6)).is_err());
        assert_eq!(n, before);
    }
}

#[test]
fn posterior_tower_prediction_and_changed_format_do_not_verify() {
    let c = conditions(ContactorDesign::SieveTray);
    let mut n = Notebook::default();
    let mut study = RecoveryStudy::default();
    study
        .record_lab(&mut n, &experiment(&c, 20, false), metadata(1), false)
        .unwrap();
    study.add_claim(&mut n, "塔の性能の仮説".into()).unwrap();
    study
        .record_lab(&mut n, &experiment(&c, 21, false), metadata(2), false)
        .unwrap();
    study.predict(&mut n, 0.0, 1.0).unwrap();
    study.validate(&mut n, RecordId(2)).unwrap();
    assert_eq!(
        study.assessment(&n).unwrap().stage,
        KnowledgeStage::Candidate
    );
    assert!(study.assessment(&n).unwrap().explanations.iter().any(|e| {
        e.limitations
            .contains(&EvidenceLimitation::PredictionNotPrior)
    }));
    study.predict(&mut n, 0.0, 1.0).unwrap();
    study
        .record_lab(&mut n, &experiment(&c, 22, true), metadata(3), true)
        .unwrap();
    let changed = conditions(ContactorDesign::BubbleCapTray);
    study
        .record_lab(&mut n, &experiment(&changed, 23, false), metadata(4), false)
        .unwrap();
    study.validate(&mut n, RecordId(4)).unwrap();
    assert_eq!(
        study.assessment(&n).unwrap().stage,
        KnowledgeStage::Candidate
    );
    assert!(study.assessment(&n).unwrap().explanations.iter().any(|e| {
        e.limitations
            .contains(&EvidenceLimitation::ConditionsDiffer)
    }));
}
