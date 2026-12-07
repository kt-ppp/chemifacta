//! ADV1f-2: the nickel bench in the research notebook: the operations pass through the player's
//! record and back without change, and its instruments are in the table.

use chemifacta_core::electro::nickel_iron::NickelIronDirection;
use chemifacta_lab::{Operation, nickel::nickel_lab};
use chemifacta_research::{PlayerOperation, verification::instrument_facts};

fn part(id: &str, kg: f64) -> (String, f64) {
    (id.into(), kg)
}

#[test]
fn nickel_operations_round_trip_through_the_player_record() {
    let operations = [
        Operation::RoastNickelOre {
            lot: "ni-ore".into(),
            mass_kg: 1.0,
            temperature_k: 900.0,
            air_ratio: 0.7,
            hold_s: 3600.0,
            into: "calcine".into(),
        },
        Operation::SmeltNickelMatte {
            calcine: part("calcine", 0.9),
            fluxes: vec![part("ni-iron-ore", 1.0), part("ni-limestone", 0.4)],
            hold_s: 3600.0,
            matte_out: "matte".into(),
            slag_out: "slag".into(),
        },
        Operation::RefineNickelMatte {
            matte: part("matte", 0.1),
            fluxes: vec![part("ni-silica", 0.03)],
            into: "refined".into(),
            slag_out: "slag-2".into(),
        },
        Operation::DeadRoastNickelMatte {
            lot: "refined".into(),
            mass_kg: 0.04,
            temperature_k: 1273.15,
            air_ratio: 1.2,
            hold_s: 3600.0,
            into: "oxide".into(),
        },
        Operation::ReduceNickelOxide {
            oxide: part("oxide", 0.03),
            charcoal: part("ni-charcoal", 0.006),
            temperature_k: 1423.15,
            hold_s: 14400.0,
            into: "metal".into(),
        },
        Operation::DissolveNickelOxide {
            oxide: part("oxide", 0.01),
            acid: part("ni-acid", 0.2),
            into: "liquor".into(),
            residue_out: "residue".into(),
        },
        Operation::PrecipitateNickelHydroxide {
            liquor: part("liquor", 0.2),
            soda: part("ni-soda", 0.1),
            into: "cake".into(),
            filtrate_out: "filtrate".into(),
        },
        Operation::AssembleNickelIronCell {
            id: "cell".into(),
            hydroxide: part("ni-hydroxide", 0.1),
            conductor: part("ni-flake", 0.02),
            iron: part("ni-iron-powder", 0.1),
            electrolyte: part("ni-potash", 0.5),
        },
        Operation::RunNickelIronCell {
            cell: "cell".into(),
            direction: NickelIronDirection::Charge,
            current_a: 1.0,
            duration_s: 3600.0,
            temperature_k: 298.15,
            limit_v: None,
        },
        Operation::RunNickelIronCell {
            cell: "cell".into(),
            direction: NickelIronDirection::Discharge,
            current_a: 1.0,
            duration_s: 3600.0,
            temperature_k: 298.15,
            limit_v: Some(0.9),
        },
        Operation::AssayNickelSample {
            lot: "ni-ore".into(),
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
fn nickel_instruments_are_in_the_table() {
    let record = nickel_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
