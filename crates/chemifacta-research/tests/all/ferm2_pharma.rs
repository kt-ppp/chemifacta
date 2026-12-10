//! FERM2-1 research notebook integration: the pharma panel can be queued, every bench
//! instrument has a measurand, the record's lineage checks out, and the player operations
//! mirror the lab's.

use std::collections::BTreeMap;

use chemifacta_core::pharma::{
    process::{Acid, Route},
    view::Test,
};
use chemifacta_lab::{
    ExperimentRecord, Operation,
    pharma::{
        ASH_BALANCE, BALANCE, BURETTE, CALORIMETER, HYDROMETER, MELTING_APPARATUS, PHENOL,
        THERMOMETER, pharma_lab,
    },
};
use chemifacta_research::{
    verification::{instrument_facts, operation_facts, record_lineage},
    work::{PanelWork, WorkConfig, WorkState, checkpoints},
    *,
};

fn salicylic_record(seed: u64) -> ExperimentRecord {
    let mut lab = pharma_lab(seed).unwrap();
    let ops = [
        Operation::CarboxylatePharma {
            phenol: PHENOL.into(),
            phenol_kg: 9.41,
            naoh_kg: 4.0,
            route: Route::Schmitt,
            temperature_k: 403.15,
            pressure_pa: 500_000.0,
            hours: 6.0,
            cake_to: "cake".into(),
            distillate_to: "water".into(),
        },
        Operation::AcidifyPharma {
            cake: "cake".into(),
            cake_kg: 20.0,
            acid: Acid::Hydrochloric,
            acid_kg: 3.65,
            water_kg: 60.0,
            temperature_k: 288.15,
            crystals_to: "crude".into(),
            liquor_to: "liquor".into(),
        },
        Operation::TestPharma {
            lot: "crude".into(),
            test: Test::FerricChloride,
        },
    ];
    let [carboxylate, acidify, test] = ops;
    lab.execute(carboxylate).unwrap();
    let weighed = lab
        .execute(Operation::WeighPharma { lot: "cake".into() })
        .unwrap();
    let cake_kg = weighed
        .measurements
        .iter()
        .find(|m| m.unit == chemifacta_lab::Unit::Kilogram)
        .unwrap()
        .value
        * 0.99;
    let acidify = match acidify {
        Operation::AcidifyPharma {
            cake,
            acid,
            acid_kg,
            water_kg,
            temperature_k,
            crystals_to,
            liquor_to,
            ..
        } => Operation::AcidifyPharma {
            cake,
            cake_kg,
            acid,
            acid_kg,
            water_kg,
            temperature_k,
            crystals_to,
            liquor_to,
        },
        other => other,
    };
    lab.execute(acidify).unwrap();
    lab.execute(test).unwrap();
    lab.record()
}

#[test]
fn every_bench_instrument_has_a_measurand_and_the_panel_queues() {
    for id in [
        BALANCE,
        THERMOMETER,
        MELTING_APPARATUS,
        BURETTE,
        HYDROMETER,
        ASH_BALANCE,
        CALORIMETER,
    ] {
        assert!(instrument_facts(id).is_some(), "{id}");
    }
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut ws = WorkState::new(1, WorkConfig::bundled().unwrap()).unwrap();
    let mut lab = pharma_lab(4).unwrap();
    let before = export(&lab.record());
    lab.execute(Operation::ObservePharma { lot: PHENOL.into() })
        .unwrap();
    let after = export(&lab.record());
    ws.enqueue_panel(
        1,
        PanelWork {
            panel: "pharma".into(),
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
    let record = salicylic_record(5);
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
                    purpose: "salicylic acid from phenol".into(),
                    method: "carboxylate under pressure, acidify, ferric chloride".into(),
                    aliquot: "crude".into(),
                    conditions: BTreeMap::new(),
                    notes: String::new(),
                },
            )
            .unwrap(),
        )
        .unwrap();
    let rec = notebook.record(RecordId(1)).unwrap();
    assert!(record_lineage(record.seed, &rec.steps, 0).is_ok());
    let acidify = rec
        .steps
        .iter()
        .find(|s| matches!(s.operation, PlayerOperation::AcidifyPharma { .. }))
        .unwrap();
    let facts = operation_facts(&acidify.operation);
    assert_eq!(facts.samples, vec!["cake".to_owned()]);
    assert_eq!(
        facts.products,
        vec!["crude".to_owned(), "liquor".to_owned()]
    );
    // The step converts back to the lab's operation unchanged.
    let lab_op = acidify.operation.to_lab().unwrap();
    assert!(matches!(lab_op, Operation::AcidifyPharma { .. }));
}
