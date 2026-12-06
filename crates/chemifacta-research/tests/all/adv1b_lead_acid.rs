//! ADV1b: the lead-acid bench in the research notebook: the operations pass through the
//! player's record and back without change, and nothing of the truth is in them.

use chemifacta_core::electro::lead_acid::Direction;
use chemifacta_lab::{Operation, lead_acid::lead_acid_lab};
use chemifacta_research::{PlayerOperation, verification::instrument_facts};

fn operations() -> Vec<Operation> {
    vec![
        Operation::PrepareAccumulatorAcid {
            parts: vec![("la-oil-of-vitriol".into(), 1.0), ("la-water".into(), 1.6)],
            into: "acid".into(),
        },
        Operation::PastePlate {
            grid: "la-lead-sheet".into(),
            grid_kg: 0.15,
            litharge: "la-litharge".into(),
            litharge_kg: 0.25,
            into: "plate".into(),
        },
        Operation::AssembleAccumulator {
            cell: "cell".into(),
            negative: "plate".into(),
            negative_kg: 0.2,
            positive: "plate".into(),
            positive_kg: 0.2,
            acid: "acid".into(),
            acid_kg: 2.0,
            gap_m: 0.005,
        },
        Operation::RunAccumulator {
            cell: "cell".into(),
            direction: Direction::Discharge,
            current_a: 1.5,
            duration_s: 3600.0,
            temperature_k: 298.15,
            cutoff_v: Some(1.75),
        },
        Operation::ReadAccumulatorHydrometer {
            target: "cell".into(),
        },
        Operation::AssayAccumulatorAcid {
            lot: "acid".into(),
            sample_kg: 0.05,
        },
    ]
}

#[test]
fn lead_acid_operations_round_trip_through_the_player_record() {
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
fn lead_acid_instruments_are_in_the_table() {
    let record = lead_acid_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
