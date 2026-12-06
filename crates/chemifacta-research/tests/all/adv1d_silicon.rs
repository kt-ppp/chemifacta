//! ADV1d: the silicon bench in the research notebook: the operations pass through the player's record and back without
//! change, and nothing of the truth is in them.

use chemifacta_lab::{Operation, silicon::silicon_lab};
use chemifacta_research::{PlayerOperation, verification::instrument_facts};

fn operations() -> Vec<Operation> {
    vec![
        Operation::RunElectricFurnace {
            quartz: "si-quartz".into(),
            quartz_kg: 10.0,
            carbon: "si-coke".into(),
            carbon_kg: 3.6,
            power_w: 60_000.0,
            duration_s: 10_800.0,
            operating_k: 2250.0,
            into: "run1".into(),
        },
        Operation::AssaySilicon {
            sample: "run1-metal".into(),
            sample_kg: 0.005,
            lye: "si-lye".into(),
            lye_kg: 0.5,
            duration_s: 3600.0,
            temperature_k: 363.15,
            into: "assay1".into(),
        },
        Operation::ChlorinateSilicon {
            sample: "run1-metal".into(),
            sample_kg: 0.6,
            reagent: "si-hydrogen-chloride".into(),
            reagent_kg: 2.4,
            reactor_k: 600.0,
            duration_s: 7200.0,
            trap_k: 273.15,
            into: "crude".into(),
        },
        Operation::RectifyChlorosilane {
            feed: "crude".into(),
            stages: 15,
            reflux_ratio: 8.0,
            heater_w: 600.0,
            condenser_k: 275.0,
            equilibrate_s: 1800.0,
            head_limits_k: vec![304.2, 306.0],
            max_duration_s: 86_400.0,
            into: "col1".into(),
        },
        Operation::AnalyseChlorosilane {
            lot: "col1-cut2".into(),
            sample_kg: 0.01,
        },
    ]
}

#[test]
fn silicon_operations_round_trip_through_the_player_record() {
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
fn silicon_instruments_are_in_the_table() {
    let record = silicon_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
