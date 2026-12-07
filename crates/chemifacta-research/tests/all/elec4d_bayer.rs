//! ELEC4d: the Bayer bench in the research notebook: the operations pass through the
//! player's record and back without change, and its instruments are known.

use chemifacta_lab::{Operation, bayer::bayer_lab};
use chemifacta_research::{PlayerOperation, verification::instrument_facts};

#[test]
fn bayer_operations_round_trip_through_the_player_record() {
    let s = String::from;
    for op in [
        Operation::PrepareBayerLiquor {
            caustic: s("bayer-caustic"),
            caustic_kg: 2.4,
            water: s("bayer-water"),
            water_kg: 3.8,
            into: s("liquor"),
        },
        Operation::DigestBauxite {
            ore: s("bayer-bauxite"),
            ore_kg: 1.5,
            liquor: s("liquor"),
            liquor_kg: 6.2,
            temperature_k: 418.15,
            duration_s: 5400.0,
            liquor_into: s("pregnant"),
            residue_into: s("residue"),
        },
        Operation::WashRedMud {
            liquor: s("pregnant"),
            residue: s("residue"),
            stages: 3,
            liquor_into: s("clear"),
            mud_into: s("mud"),
        },
        Operation::PrecipitateHydrate {
            liquor: s("clear"),
            liquor_kg: 5.0,
            seed: Some((s("bayer-seed"), 0.8)),
            temperature_k: 308.15,
            duration_s: 86_400.0,
            liquor_into: s("spent"),
            hydrate_into: s("hydrate"),
        },
        Operation::CalcineHydrate {
            lot: s("hydrate"),
            lot_kg: 1.0,
            temperature_k: 1373.15,
            duration_s: 3600.0,
            into: s("alumina"),
        },
        Operation::AssayBayerSolid {
            lot: s("mud"),
            sample_kg: 0.05,
        },
        Operation::AssayBayerLiquor {
            lot: s("spent"),
            sample_kg: 0.05,
        },
    ] {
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
fn bayer_instruments_are_in_the_table() {
    let record = bayer_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
