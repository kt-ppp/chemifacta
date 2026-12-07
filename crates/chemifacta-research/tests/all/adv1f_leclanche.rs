//! ADV1f-1: the dry-cell bench in the research notebook: the operations pass through the player's
//! record and back without change, and its instruments are in the table.

use chemifacta_lab::{Operation, leclanche::leclanche_lab};
use chemifacta_research::{PlayerOperation, verification::instrument_facts};

#[test]
fn dry_cell_operations_round_trip_through_the_player_record() {
    let operations = [
        Operation::PrepareDryCellElectrolyte {
            parts: vec![("lc-water".into(), 0.2), ("lc-sal-ammoniac".into(), 0.05)],
            into: "liquid".into(),
        },
        Operation::AssembleDryCell {
            id: "cell".into(),
            zinc: ("lc-zinc".into(), 0.2),
            ore: ("lc-ore".into(), 0.4),
            carbon: ("lc-carbon".into(), 0.08),
            electrolyte: ("liquid".into(), 0.25),
        },
        Operation::RunDryCell {
            cell: "cell".into(),
            load_ohm: Some(4.0),
            duration_s: 3600.0,
            temperature_k: 298.15,
            cutoff_v: Some(0.75),
        },
        Operation::RunDryCell {
            cell: "cell".into(),
            load_ohm: None,
            duration_s: 0.0,
            temperature_k: 298.15,
            cutoff_v: None,
        },
        Operation::AssayManganeseOre {
            lot: "lc-ore".into(),
            sample_kg: 0.01,
        },
    ];
    for op in operations {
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
fn dry_cell_instruments_are_in_the_table() {
    let record = leclanche_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
