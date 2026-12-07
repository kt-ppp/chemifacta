//! ADV1f-3: the dry-plate bench in the research notebook: the operations pass through the
//! player's record and back without change, and its instruments are in the table.

use chemifacta_lab::{Operation, dry_plate::dry_plate_lab};
use chemifacta_research::{
    PlayerOperation,
    verification::{instrument_facts, operation_facts},
};

fn operations() -> Vec<Operation> {
    vec![
        Operation::StripBromine {
            bittern: "dp-bittern".into(),
            bittern_kg: 10.0,
            chlorine: "dp-chlorine".into(),
            chlorine_kg: 0.0025,
            water: "ph-water".into(),
            steam_kg: 2.0,
            iron: "ph-iron".into(),
            iron_kg: 0.006,
            into: "tower".into(),
        },
        Operation::MakePotassiumBromide {
            liquor: "tower-liquor".into(),
            potash: "dp-potash".into(),
            into: "kbr".into(),
        },
        Operation::AssayBromideSalt {
            lot: "kbr-salt".into(),
            sample_kg: 0.0005,
        },
        Operation::MakeEmulsion {
            gelatin: "dp-gelatin".into(),
            gelatin_kg: 0.003,
            bromide: "kbr-salt".into(),
            bromide_kg: 0.003,
            silver: "agno3".into(),
            silver_kg: 0.01,
            water: "ph-water".into(),
            water_kg: 0.07,
            temperature_k: 318.15,
            into: "emulsion".into(),
        },
        Operation::RipenEmulsion {
            emulsion: "emulsion".into(),
            temperature_k: 373.15,
            duration_s: 2700.0,
        },
        Operation::WashEmulsion {
            emulsion: "emulsion".into(),
            water: "ph-water".into(),
            water_kg: 1.0,
            duration_s: 10800.0,
            into: "washings".into(),
        },
        Operation::CoatDryPlate {
            plate: "plate".into(),
            emulsion: "emulsion".into(),
            emulsion_kg: 0.002,
        },
    ]
}

#[test]
fn dry_plate_operations_round_trip_through_the_player_record() {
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
fn dry_plate_instruments_are_in_the_table() {
    let record = dry_plate_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_bromide_lots_keep_their_lineage() {
    let facts: Vec<_> = operations()
        .iter()
        .map(|op| operation_facts(&PlayerOperation::from(op)))
        .collect();
    // The names the bench gives: the liquor goes on to the salt, the salt to the emulsion.
    assert_eq!(facts[0].products, ["tower-liquor", "tower-spent"]);
    assert_eq!(facts[1].samples, ["tower-liquor"]);
    assert_eq!(facts[1].products, ["kbr-salt", "kbr-residue"]);
    assert_eq!(facts[2].samples, ["kbr-salt"]);
    assert_eq!(facts[3].samples, ["kbr-salt"]);
}
