//! ADV1c: the photographic bench in the research notebook: the operations pass through the
//! player's record and back without change, and nothing of the truth is in them.

use chemifacta_core::photo::{LightSource, Reducer, Substrate};
use chemifacta_lab::{Operation, photo::photo_lab};
use chemifacta_research::{PlayerOperation, verification::instrument_facts};

fn operations() -> Vec<Operation> {
    vec![
        Operation::MixPhotoSolutions {
            parts: vec![("ph-copperas".into(), 0.2), ("ph-water".into(), 0.2)],
            into: "developer".into(),
        },
        Operation::DissolveSilverInAcid {
            silver: "ph-silver".into(),
            silver_kg: 0.1,
            acid: "ph-nitric-acid".into(),
            acid_kg: 0.25,
            into: "agno3".into(),
        },
        Operation::CoatPhotoSheet {
            sheet: "sheet".into(),
            substrate: Substrate::Paper,
            salt: "salt".into(),
            salt_kg: 0.0005,
            silver: "agno3".into(),
            silver_kg: 0.002,
        },
        Operation::ExposePhotoSheet {
            sheet: "sheet".into(),
            light: LightSource::Candle { distance_m: 0.3 },
            duration_s: 30.0,
            wedge: true,
        },
        Operation::ImmersePhotoSheet {
            sheet: "sheet".into(),
            bath: "developer".into(),
            duration_s: 300.0,
            temperature_k: 298.15,
        },
        Operation::ReadPhotoDensity {
            sheet: "sheet".into(),
            zone: 3,
        },
        Operation::WeighPhotoSheet {
            sheet: "sheet".into(),
        },
        Operation::MakeSilverMirror {
            plate: "plate".into(),
            liquid: "tollens".into(),
            reducer: Reducer::InvertSugar,
            duration_s: 900.0,
            temperature_k: 298.15,
        },
        Operation::ReadMirror {
            plate: "plate".into(),
        },
        Operation::RecoverSilverWithIron {
            bath: "used".into(),
            iron: "ph-iron".into(),
            iron_kg: 0.01,
            duration_s: 3600.0,
            temperature_k: 298.15,
        },
    ]
}

#[test]
fn photo_operations_round_trip_through_the_player_record() {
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
fn photo_instruments_are_in_the_table() {
    let record = photo_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
