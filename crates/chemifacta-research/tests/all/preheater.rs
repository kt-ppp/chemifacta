//! R3a: the pre-heater study on the shared notebook, and the limestone
//! prediction from pilot records only.
use chemifacta_lab::{
    ExperimentRecord, Lab, Unit, Warning,
    ammonia_recovery::{ContactorDesign, RecoveryConditions},
    preheater::*,
};
use chemifacta_research::{preheater::*, *};
use std::collections::BTreeMap;

fn bench_conditions() -> RecoveryConditions {
    RecoveryConditions {
        temperature_k: 373.15,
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
        purpose: "母液のアンモニア".into(),
        method: "石灰の前後に分けた蒸留と逆滴定".into(),
        aliquot: format!("sample-{id}"),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}

/// The player's procedure: 14 lime-free distillations (gas through barium
/// hydroxide on the first), the free bottle titrated by its pH readings.
fn bench(control: bool, seed: u64) -> ExperimentRecord {
    let mut lab = if control {
        standard_sample_lab(seed)
    } else {
        mother_liquor_lab(seed)
    }
    .unwrap();
    for i in 0..14 {
        distill_without_lime(&mut lab, ABSORBER_FREE, i == 0, &bench_conditions()).unwrap();
    }
    // Large dose from the known acid, then 0.01 mL steps (pH readings only).
    let mut total = 0.012;
    titrate_bottle(&mut lab, ABSORBER_FREE, total * 1e-3).unwrap();
    loop {
        let ph = lab
            .record()
            .steps
            .iter()
            .rev()
            .flat_map(|s| &s.result.measurements)
            .find(|m| m.vessel == ABSORBER_FREE && m.unit == Unit::Ph)
            .unwrap()
            .value;
        if ph >= 3.8 {
            break;
        }
        // 0.1 mL until near, then 0.01 mL.
        let step = if ph < 2.3 { 1e-7 } else { 1e-8 };
        titrate_bottle(&mut lab, ABSORBER_FREE, step).unwrap();
        total += step * 1e3;
    }
    let endpoint = (total * 1e-3 * 1e8).round() / 1e8;
    calculate_ammonia(&mut lab, ABSORBER_FREE, endpoint).unwrap();
    lab.record()
}

fn free_value(record: &ExperimentRecord) -> f64 {
    record
        .steps
        .iter()
        .flat_map(|s| &s.result.measurements)
        .find(|m| m.instrument == AMMONIA_ANALYSIS)
        .unwrap()
        .value
}

fn pilot(stages: u32, seed: u64) -> PreheaterPilotRecord {
    run_preheater_pilot(
        &RecoveryConditions {
            lime_stoichiometric_ratio: 1.0,
            preheater_stages: stages,
            ..RecoveryConditions::improved()
        },
        100.0,
        seed,
    )
    .unwrap()
}

fn limestone(p: &PreheaterPilotRecord) -> f64 {
    p.readings()
        .iter()
        .find(|m| m.instrument == PILOT_LIMESTONE)
        .unwrap()
        .value
}

#[test]
fn free_ammonia_claim_reaches_industrial_with_the_pilot() {
    let mut notebook = Notebook::default();
    let mut study = PreheaterStudy::default();
    let first = bench(false, 1);
    let free = free_value(&first);
    assert!(free > 5.0 && free < 15.0, "{free}");
    study
        .record_lab(&mut notebook, &first, metadata(1), false)
        .unwrap();
    study
        .add_claim(
            &mut notebook,
            "母液のアンモニアには、石灰なしで出るものと、石灰を加えて初めて出るものがある".into(),
        )
        .unwrap();
    study.link_gas_wash(&mut notebook, RecordId(1)).unwrap();
    study
        .predict(&mut notebook, free - 0.5, free + 0.5)
        .unwrap();
    // The saved statement (R2's form, two decimals).
    let claim = notebook.claim(study.claim_id().unwrap()).unwrap();
    let statement = format!("母液の遊離のアンモニア {free:.2} g/L（±0.50）");
    assert!(claim.predictions().any(|p| p.statement == statement));
    // Control: the standard has no free ammonia (zero within error).
    study
        .record_lab(&mut notebook, &bench(true, 2), metadata(2), true)
        .unwrap();
    study
        .record_lab(&mut notebook, &bench(false, 3), metadata(3), false)
        .unwrap();
    study.validate(&mut notebook, RecordId(3)).unwrap();
    assert_eq!(
        study.assessment(&notebook).unwrap().stage,
        KnowledgeStage::Verified
    );
    study
        .record_lab(&mut notebook, &bench(false, 4), metadata(4), false)
        .unwrap();
    study.reproduce(&mut notebook, RecordId(4)).unwrap();
    assert_eq!(
        study.assessment(&notebook).unwrap().stage,
        KnowledgeStage::Reproducible
    );
    // Pilot: a record first (no claim role), then the estimate, the
    // prospective prediction and the predicted batch.
    assert_eq!(
        notebook.predict_limestone(&PreheaterQuery {
            conditions: *pilot(3, 5).conditions().unwrap()
        }),
        LimestonePrediction::Unmeasured
    );
    let basis = pilot(3, 5);
    study
        .record_pilot_run(&mut notebook, basis.record(), metadata(5))
        .unwrap();
    let query = PreheaterQuery {
        conditions: *basis.conditions().unwrap(),
    };
    let LimestonePrediction::Estimate {
        limestone_kg_per_t,
        maximum_error,
        ..
    } = notebook.predict_limestone(&query)
    else {
        panic!("estimate expected")
    };
    // The estimate is the player's reading itself (not the model).
    assert_eq!(limestone_kg_per_t, limestone(&basis));
    study
        .predict_pilot(
            &mut notebook,
            limestone_kg_per_t - maximum_error - 3.0,
            limestone_kg_per_t + maximum_error + 3.0,
        )
        .unwrap();
    study
        .record_pilot(&mut notebook, pilot(3, 6).record(), metadata(6))
        .unwrap();
    assert_eq!(
        study.assessment(&notebook).unwrap().stage,
        KnowledgeStage::IndustrialEstablished
    );
    study.validate_state(&notebook).unwrap();
    // Save round trip keeps the sidecar; tampering is refused.
    let bytes = serde_json::to_vec(&notebook).unwrap();
    let restored: Notebook = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(restored, notebook);
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("preheater_runs"));
    // An older notebook without the sidecar keeps its bytes.
    let old = serde_json::to_string(&Notebook::default()).unwrap();
    assert!(!old.contains("preheater_runs"));
}

#[test]
fn limestone_predictions_come_from_records_only() {
    let mut notebook = Notebook::default();
    let mut study = PreheaterStudy::default();
    for (id, stages) in [(1, 1), (2, 5)] {
        study
            .record_pilot_run(&mut notebook, pilot(stages, id).record(), metadata(id))
            .unwrap();
    }
    let at = |stages: u32| PreheaterQuery {
        conditions: RecoveryConditions {
            lime_stoichiometric_ratio: 1.0,
            preheater_stages: stages,
            ..RecoveryConditions::improved()
        },
    };
    let value = |p: LimestonePrediction| match p {
        LimestonePrediction::Estimate {
            limestone_kg_per_t, ..
        } => limestone_kg_per_t,
        other => panic!("{other:?}"),
    };
    let one = value(notebook.predict_limestone(&at(1)));
    let five = value(notebook.predict_limestone(&at(5)));
    let three = value(notebook.predict_limestone(&at(3)));
    assert!(five < one);
    assert!((three - 0.5 * (one + five)).abs() < 1e-9);
    // Outside the records, or other internals: no estimate.
    assert_eq!(
        notebook.predict_limestone(&at(8)),
        LimestonePrediction::Unsupported
    );
    let mut packed = at(3);
    packed.conditions.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    assert_eq!(
        notebook.predict_limestone(&packed),
        LimestonePrediction::Unsupported
    );
    // A bench record is not a pilot record; a tampered record is refused.
    let mut tampered = pilot(2, 9).record().clone();
    tampered.steps[0].result.measurements[0].value += 1.0;
    assert!(
        notebook
            .insert_preheater_pilot(&tampered, metadata(9))
            .is_err()
    );
    let bench_record = {
        let mut lab = mother_liquor_lab(3).unwrap();
        distill_without_lime(&mut lab, ABSORBER_FREE, false, &bench_conditions()).unwrap();
        lab.record()
    };
    assert!(
        notebook
            .insert_preheater_pilot(&bench_record, metadata(10))
            .is_err()
    );
    assert!(Lab::replay(&bench_record).is_ok());
    // Model truth never enters the notebook.
    let text = serde_json::to_string(&notebook).unwrap();
    assert!(!text.contains("preheater_co2_mol"));
    let _ = Warning::IdealActivity;
}
