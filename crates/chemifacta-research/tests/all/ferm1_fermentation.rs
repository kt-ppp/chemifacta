//! FERM1-1 research notebook integration: the fermentation panel can be
//! queued, every bench instrument has a measurand, the record's lineage
//! checks out, and the player operations mirror the lab's.

use std::collections::BTreeMap;

use chemifacta_core::fermentation::{Strain, view::Test};
use chemifacta_lab::{
    ExperimentRecord, Operation,
    fermentation::{
        ACETIC_FRACTION, BALANCE, BALLING, BURETTE, CALORIMETER, ETHANOL_FRACTION, HYDROMETER,
        POLARIMETER, REDUCING_SUGAR, REFRACTOMETER, ROOT, THERMOMETER, ferm_lab,
    },
};
use chemifacta_research::{
    verification::{instrument_facts, operation_facts, record_lineage},
    work::{PanelWork, WorkConfig, WorkState, checkpoints},
    *,
};

fn ferment_record(seed: u64) -> ExperimentRecord {
    let mut lab = ferm_lab(seed).unwrap();
    let ops = [
        Operation::PressJuiceFerm {
            roots: ROOT.into(),
            root_kg: 20.0,
            water_kg: 20.0,
            juice_to: "juice".into(),
            pulp_to: "pulp".into(),
        },
        Operation::FermentAlcoholFerm {
            must: "juice".into(),
            kg: 30.0,
            strain: Strain::Brewing1,
            temperature_k: 300.65,
            hours: 120.0,
            beer_to: "beer".into(),
            gas_to: "co2".into(),
        },
        Operation::TestFerm {
            lot: "beer".into(),
            test: Test::Gravity,
        },
    ];
    for op in ops {
        lab.execute(op).unwrap();
    }
    lab.record()
}

#[test]
fn every_bench_instrument_has_a_measurand_and_the_panel_queues() {
    for id in [
        BALANCE,
        THERMOMETER,
        POLARIMETER,
        BURETTE,
        HYDROMETER,
        BALLING,
        REFRACTOMETER,
        CALORIMETER,
        ETHANOL_FRACTION,
        ACETIC_FRACTION,
        REDUCING_SUGAR,
    ] {
        assert!(instrument_facts(id).is_some(), "{id}");
    }
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut ws = WorkState::new(1, WorkConfig::bundled().unwrap()).unwrap();
    let mut lab = ferm_lab(4).unwrap();
    let before = export(&lab.record());
    lab.execute(Operation::ObserveFerm { lot: ROOT.into() })
        .unwrap();
    let after = export(&lab.record());
    ws.enqueue_panel(
        1,
        PanelWork {
            panel: "fermentation".into(),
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
    let record = ferment_record(5);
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
                    purpose: "root-like root beer".into(),
                    method: "press, ferment and weigh the gravity".into(),
                    aliquot: "beer".into(),
                    conditions: BTreeMap::new(),
                    notes: String::new(),
                },
            )
            .unwrap(),
        )
        .unwrap();
    let rec = notebook.record(RecordId(1)).unwrap();
    assert!(record_lineage(record.seed, &rec.steps, 0).is_ok());
    // Each step's operation reads and makes what the facts say.
    let ferment = rec
        .steps
        .iter()
        .find(|s| matches!(s.operation, PlayerOperation::FermentAlcoholFerm { .. }))
        .unwrap();
    let facts = operation_facts(&ferment.operation);
    assert_eq!(facts.samples, vec!["juice".to_owned()]);
    assert_eq!(facts.products, vec!["beer".to_owned(), "co2".to_owned()]);
}
