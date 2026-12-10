//! FERM2-2 research notebook integration: the food panel can be queued, every bench
//! instrument has a measurand, the record's lineage checks out, and the player operations
//! mirror the lab's.

use std::collections::BTreeMap;

use chemifacta_core::food::{sugar::Gas, view::Test};
use chemifacta_lab::{
    ExperimentRecord, Operation,
    food::{
        ALKALINITY, ASH_BALANCE, BALANCE, BURETTE, CALORIMETER, CHAR_TEST, COLORIMETER, JUICE,
        LIME, MOISTURE_BALANCE, POLARIMETER, REDUCING, REFRACTOMETER, THERMOMETER, food_lab,
    },
};
use chemifacta_research::{
    verification::{instrument_facts, operation_facts, record_lineage},
    work::{PanelWork, WorkConfig, WorkState, checkpoints},
    *,
};

fn liming_record(seed: u64) -> ExperimentRecord {
    let mut lab = food_lab(seed).unwrap();
    lab.execute(Operation::DefecateFood {
        juice: JUICE.into(),
        juice_kg: 100.0,
        lime: LIME.into(),
        lime_kg: 1.5,
        temperature_k: 358.15,
        hours: 0.3,
        limed_to: "limed".into(),
    })
    .unwrap();
    let weighed = lab
        .execute(Operation::WeighFood {
            lot: "limed".into(),
        })
        .unwrap();
    let limed_kg = weighed
        .measurements
        .iter()
        .find(|m| m.unit == chemifacta_lab::Unit::Kilogram)
        .unwrap()
        .value
        * 0.99;
    lab.execute(Operation::CarbonateFood {
        limed: "limed".into(),
        limed_kg,
        gas: Gas::CarbonDioxide,
        gas_kg: 0.83,
        temperature_k: 358.15,
        hours: 0.3,
        liquor_to: "clear".into(),
        scum_to: "scum".into(),
        gas_to: Some("flue".into()),
    })
    .unwrap();
    lab.execute(Operation::TestFood {
        lot: "clear".into(),
        test: Test::Brix,
    })
    .unwrap();
    lab.record()
}

#[test]
fn every_bench_instrument_has_a_measurand_and_the_panel_queues() {
    for id in [
        BALANCE,
        THERMOMETER,
        REFRACTOMETER,
        POLARIMETER,
        ALKALINITY,
        REDUCING,
        BURETTE,
        COLORIMETER,
        ASH_BALANCE,
        MOISTURE_BALANCE,
        CHAR_TEST,
        CALORIMETER,
    ] {
        assert!(instrument_facts(id).is_some(), "{id}");
    }
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut ws = WorkState::new(1, WorkConfig::bundled().unwrap()).unwrap();
    let mut lab = food_lab(4).unwrap();
    let before = export(&lab.record());
    lab.execute(Operation::ObserveFood { lot: JUICE.into() })
        .unwrap();
    let after = export(&lab.record());
    ws.enqueue_panel(
        1,
        PanelWork {
            panel: "food".into(),
            before: before.clone(),
            checkpoints: checkpoints(&before, vec![after]).unwrap(),
            action: "observe".into(),
            analysis: None,
        },
        String::new(),
    )
    .unwrap();
}

#[test]
fn player_operations_mirror_the_lab_and_the_lineage_checks_out() {
    let record = liming_record(5);
    let mut notebook = Notebook::default();
    notebook
        .insert_record(
            NotebookRecord::from_lab(
                &record,
                RecordMetadata {
                    id: RecordId(1),
                    date: GameDateTime {
                        day: 1,
                        second_of_day: 0,
                    },
                    purpose: "clarify diffusion juice".into(),
                    method: "lime, then carbon dioxide to the end point".into(),
                    aliquot: "clear".into(),
                    conditions: BTreeMap::new(),
                    notes: String::new(),
                },
            )
            .unwrap(),
        )
        .unwrap();
    let rec = notebook.record(RecordId(1)).unwrap();
    assert!(record_lineage(record.seed, &rec.steps, 0).is_ok());
    let carbonate = rec
        .steps
        .iter()
        .find(|s| matches!(s.operation, PlayerOperation::CarbonateFood { .. }))
        .unwrap();
    let facts = operation_facts(&carbonate.operation);
    assert_eq!(facts.samples, vec!["limed".to_owned()]);
    assert_eq!(
        facts.products,
        vec!["clear".to_owned(), "scum".to_owned(), "flue".to_owned()]
    );
    let lab_op = carbonate.operation.to_lab().unwrap();
    assert!(matches!(lab_op, Operation::CarbonateFood { .. }));
}
