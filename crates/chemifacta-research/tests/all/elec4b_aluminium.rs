//! ELEC4b: the aluminium bench in the research notebook: the operations pass through the
//! player's record and back without change, and nothing of the truth is in them.

use chemifacta_lab::{Operation, aluminium::aluminium_lab};
use chemifacta_research::{PlayerOperation, verification::instrument_facts};

fn operations() -> Vec<Operation> {
    vec![
        Operation::PrepareSmelterBath {
            parts: vec![("al-cryolite".into(), 5.0), ("al-alumina".into(), 0.25)],
            into: "bath".into(),
        },
        Operation::AssembleSmelter {
            cell: "cell".into(),
            bath: "bath".into(),
            bath_kg: 5.0,
            anode: "al-carbon-anode".into(),
            anode_kg: 2.0,
            gap_m: 0.025,
        },
        Operation::HeatSmelter {
            cell: "cell".into(),
            target_k: 1245.0,
        },
        Operation::RunSmelter {
            cell: "cell".into(),
            current_a: 40.0,
            duration_s: 3600.0,
            furnace_w: 900.0,
        },
        Operation::FeedSmelter {
            cell: "cell".into(),
            lot: "al-alumina".into(),
            lot_kg: 0.1,
        },
        Operation::TapSmelterMetal {
            cell: "cell".into(),
            into: "metal".into(),
        },
        Operation::SampleSmelterBath {
            cell: "cell".into(),
            sample_kg: 0.2,
            into: "sample".into(),
        },
        Operation::AssaySmelterBath {
            lot: "sample".into(),
            sample_kg: 0.1,
        },
    ]
}

#[test]
fn aluminium_operations_round_trip_through_the_player_record() {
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
fn aluminium_instruments_are_in_the_table() {
    let record = aluminium_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
