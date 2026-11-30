use chemifacta_lab::{ExperimentRecord, Lab, Warning, ammonia_recovery::*};
use chemifacta_research::{ammonia_recovery::RecoveryStudy, *};
use std::collections::BTreeMap;

fn conditions() -> RecoveryConditions {
    RecoveryConditions {
        lime_stoichiometric_ratio: 1.1,
        temperature_k: 373.15,
        stages: 12,
        stage_efficiency: 0.65,
        steam_ratio_kg_per_kg_water: 1.0,
        contact_time_s: 1800.0,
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
        purpose: "回収条件の検証".into(),
        method: "酸吸収と逆滴定".into(),
        aliquot: format!("batch-{id}"),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}
fn experiment(blank: bool, seed: u64) -> ExperimentRecord {
    let mut lab = if blank {
        recovery_lab_blank(seed)
    } else {
        recovery_lab(seed)
    }
    .unwrap();
    distill(&mut lab, &conditions()).unwrap();
    let fraction = lab
        .record()
        .steps
        .iter()
        .flat_map(|s| &s.result.warnings)
        .find_map(|w| {
            if let Warning::AmmoniaRecovery(e) = w {
                Some(e.recovery_fraction)
            } else {
                None
            }
        })
        .unwrap();
    let dose = (INITIAL_ACID_MOL - fraction * INITIAL_AMMONIUM_MOL - 1e-5) / TITRANT_MOL_PER_M3;
    titrate(&mut lab, dose).unwrap();
    calculate_recovery(&mut lab, (dose * 1e8).round() / 1e8).unwrap();
    lab.record()
}

fn reproducible() -> (Notebook, RecoveryStudy) {
    let mut notebook = Notebook::default();
    let mut study = RecoveryStudy::default();
    study
        .record_lab(&mut notebook, &experiment(false, 1), metadata(1), false)
        .unwrap();
    study
        .add_claim(&mut notebook, "この条件で回収率を再現できる".into())
        .unwrap();
    assert_eq!(
        study.assessment(&notebook).unwrap().stage,
        KnowledgeStage::Candidate
    );
    // This tests prospective evidence and chronology, not a historical
    // numerical yield. NOTE2c refuses predictions wider than 10 % of the
    // value and 5 times the reading's error, so predict around the run's own
    // reading.
    let value = experiment(false, 3)
        .steps
        .iter()
        .flat_map(|s| s.result.measurements.clone())
        .find(|m| m.instrument == chemifacta_lab::ammonia_recovery::ANALYSIS)
        .unwrap()
        .value;
    study
        .predict(&mut notebook, value * 0.95, value * 1.05)
        .unwrap();
    study
        .record_lab(&mut notebook, &experiment(true, 2), metadata(2), true)
        .unwrap();
    study
        .record_lab(&mut notebook, &experiment(false, 3), metadata(3), false)
        .unwrap();
    study.validate(&mut notebook, RecordId(3)).unwrap();
    assert_eq!(
        study.assessment(&notebook).unwrap().stage,
        KnowledgeStage::Verified
    );
    study
        .record_lab(&mut notebook, &experiment(false, 4), metadata(4), false)
        .unwrap();
    study.reproduce(&mut notebook, RecordId(4)).unwrap();
    assert_eq!(
        study.assessment(&notebook).unwrap().stage,
        KnowledgeStage::Reproducible
    );
    (notebook, study)
}

#[test]
fn real_laboratory_and_prospective_pilot_establish_process() {
    let (mut notebook, mut study) = reproducible();
    study.predict(&mut notebook, 0.0, 1.0).unwrap();
    let pilot = run_pilot(&conditions(), 100.0, 5).unwrap();
    study
        .record_pilot(&mut notebook, &pilot, metadata(5))
        .unwrap();
    assert_eq!(
        study.assessment(&notebook).unwrap().stage,
        KnowledgeStage::IndustrialEstablished
    );
    assert!(
        notebook
            .record(RecordId(5))
            .unwrap()
            .steps
            .iter()
            .all(|s| s.report.measurements.is_empty())
    );
    study.validate_state(&notebook).unwrap();
    let n: Notebook = serde_json::from_slice(&serde_json::to_vec(&notebook).unwrap()).unwrap();
    let s: RecoveryStudy = serde_json::from_slice(&serde_json::to_vec(&study).unwrap()).unwrap();
    s.validate_state(&n).unwrap();
    assert_eq!(s.assessment(&n), study.assessment(&notebook));
    assert!(
        !serde_json::to_string(&notebook)
            .unwrap()
            .contains("elements_mol")
    );
}

#[test]
fn late_or_mismatched_pilot_cannot_establish() {
    let (mut notebook, mut study) = reproducible();
    let pilot = run_pilot(&conditions(), 100.0, 5).unwrap();
    study
        .record_pilot(&mut notebook, &pilot, metadata(5))
        .unwrap();
    assert_eq!(
        study.assessment(&notebook).unwrap().stage,
        KnowledgeStage::Reproducible
    );
    assert!(
        study
            .assessment(&notebook)
            .unwrap()
            .explanations
            .iter()
            .any(|e| e
                .limitations
                .contains(&EvidenceLimitation::BaselineNotPrior))
    );
    study.predict(&mut notebook, 0.0, 1.0).unwrap();
    let mut changed = conditions();
    changed.temperature_k = 363.15;
    study
        .record_pilot(
            &mut notebook,
            &run_pilot(&changed, 100.0, 6).unwrap(),
            metadata(6),
        )
        .unwrap();
    assert_eq!(
        study.assessment(&notebook).unwrap().stage,
        KnowledgeStage::Reproducible
    );
    assert!(
        study
            .assessment(&notebook)
            .unwrap()
            .explanations
            .iter()
            .any(|e| e
                .limitations
                .contains(&EvidenceLimitation::ConditionsDiffer))
    );
}

#[test]
fn fabricated_analytical_or_pilot_result_fails_replay_import() {
    let mut notebook = Notebook::default();
    let mut study = RecoveryStudy::default();
    let mut fake = experiment(false, 1);
    fake.steps.last_mut().unwrap().result.measurements[0].value = 0.999;
    assert!(
        study
            .record_lab(&mut notebook, &fake, metadata(1), false)
            .is_err()
    );
    assert_eq!(notebook, Notebook::default());
    assert_eq!(study, RecoveryStudy::default());
    let pilot = run_pilot(&conditions(), 100.0, 10).unwrap();
    let mut serialized = serde_json::to_value(&pilot).unwrap();
    serialized["record"]["steps"][0]["result"]["warnings"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|w| w.get("AmmoniaRecovery").is_some())
        .unwrap()["AmmoniaRecovery"]["recovery_fraction"] = serde_json::json!(0.999);
    let forged: RecoveryPilotRecord = serde_json::from_value(serialized).unwrap();
    assert!(
        notebook
            .insert_recovery_pilot(&forged, metadata(2))
            .is_err()
    );
    assert!(Lab::replay(&fake).is_err());
}
