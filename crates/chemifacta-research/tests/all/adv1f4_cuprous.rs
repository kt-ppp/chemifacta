//! ADV1f-4: the cuprous oxide bench in the research notebook: the operations pass through the
//! player's record and back without change, and its instruments are in the table.

use chemifacta_lab::{Operation, cuprous::cuprous_lab};
use chemifacta_research::{
    GameDateTime, NotebookRecord, NotebookStep, PlayerOperation, RecordId, RecordMetadata,
    verification::{instrument_facts, operation_facts},
};

fn operations() -> Vec<Operation> {
    vec![
        Operation::WeighCopperSample {
            lot: "cx-plate".into(),
        },
        Operation::OxidizeCopperPlate {
            plate: "cx-plate".into(),
            temperature_k: 1273.15,
            duration_s: 600.0,
            water_quench: true,
        },
        Operation::PolishCopperPlate {
            plate: "cx-plate".into(),
            into: "skin".into(),
        },
        Operation::ReduceCopperSolution {
            vitriol: "cx-vitriol".into(),
            vitriol_kg: 0.05,
            rochelle: "cx-rochelle".into(),
            rochelle_kg: 0.05,
            lye: "cx-lye".into(),
            lye_kg: 0.05,
            sugar: "cx-sugar".into(),
            sugar_kg: 0.01,
            temperature_k: 353.15,
            duration_s: 600.0,
            into: "red".into(),
        },
        Operation::FilterCopperPrecipitate {
            slurry: "red".into(),
            water: "cx-water".into(),
            water_kg: 0.2,
            into: "red".into(),
        },
        Operation::TestCopperPowder {
            sample: "red-solid".into(),
            sample_kg: 2.0e-4,
            reagent: "cx-hydrochloric".into(),
            reagent_kg: 0.02,
            water: "cx-water".into(),
            water_kg: 0.1,
            into: "tube".into(),
        },
        Operation::ReduceCopperInHydrogen {
            sample: "red-solid".into(),
            sample_kg: 3.0e-4,
            temperature_k: 723.15,
            into: "boat".into(),
        },
    ]
}

#[test]
fn cuprous_operations_round_trip_through_the_player_record() {
    for op in operations() {
        let player = PlayerOperation::from(&op);
        assert_ne!(
            player,
            PlayerOperation::ModelConfiguration,
            "{op:?} must not be redacted"
        );
        assert_eq!(player.to_lab().unwrap(), op);
        let json = serde_json::to_string(&player).unwrap();
        let back: PlayerOperation = serde_json::from_str(&json).unwrap();
        assert_eq!(back, player);
    }
}

#[test]
fn cuprous_instruments_are_in_the_table() {
    let record = cuprous_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_copper_lots_keep_their_lineage() {
    let facts: Vec<_> = operations()
        .iter()
        .map(|op| operation_facts(&PlayerOperation::from(op)))
        .collect();
    // The names the bench gives: the precipitate goes on to the tube and to the boat.
    assert_eq!(facts[2].products, ["cx-plate", "skin"]);
    assert_eq!(facts[3].products, ["red"]);
    assert_eq!(facts[4].samples, ["red"]);
    assert_eq!(facts[4].products, ["red-solid", "red-filtrate"]);
    assert_eq!(facts[5].samples, ["red-solid"]);
    assert_eq!(facts[6].samples, ["red-solid"]);
}

/// Every operation's readings carry the end of its step, so the notebook takes the record.
#[test]
fn the_notebook_takes_a_record_of_every_operation() {
    let mut lab = cuprous_lab(1).unwrap();
    for op in operations() {
        lab.execute(op).unwrap();
    }
    let steps = lab
        .record()
        .steps
        .iter()
        .map(|s| NotebookStep {
            operation: PlayerOperation::from(&s.operation),
            report: s.result.player_view(),
        })
        .collect();
    NotebookRecord::from_player_steps(
        RecordMetadata {
            id: RecordId(0),
            date: GameDateTime {
                day: 1,
                second_of_day: 0,
            },
            purpose: String::new(),
            method: "cuprous".into(),
            aliquot: "cuprous".into(),
            conditions: Default::default(),
            notes: String::new(),
        },
        steps,
    )
    .unwrap();
}
