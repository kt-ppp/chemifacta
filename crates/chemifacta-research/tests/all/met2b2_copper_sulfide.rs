//! MET2b-2: the copper sulfide bench's operations in the research notebook:
//! they survive the player/lab round trip, the lineage knows what they make
//! and use, and the copper balance reads a mass.

use chemifacta_core::metallurgy::copper_sulfide::{MatteSettings, RoastSettings};
use chemifacta_lab::{Operation, copper};
use chemifacta_research::{
    PlayerOperation,
    verification::{OperationKind, instrument_facts, operation_facts},
};

fn roast() -> Operation {
    Operation::FireCopperRoast {
        charge: "charge".into(),
        calcine: copper::CALCINE.into(),
        settings: RoastSettings {
            temperature_k: 790.0,
            air_ratio: 0.5,
            hold_s: 3600.0,
        },
    }
}

fn matte() -> Operation {
    Operation::FireCopperMatteFurnace {
        calcine: copper::CALCINE.into(),
        fluxes: vec!["iron".into(), "lime".into()],
        matte: copper::MATTE.into(),
        slag: copper::MATTE_SLAG.into(),
        settings: MatteSettings { hold_s: 1800.0 },
    }
}

fn converter() -> Operation {
    Operation::BlowCopperConverter {
        matte: copper::MATTE.into(),
        fluxes: vec!["quartz".into()],
        blister: copper::BLISTER.into(),
        slag: copper::CONVERTER_SLAG.into(),
    }
}

#[test]
fn the_copper_operations_round_trip_through_the_player_record() {
    for op in [roast(), matte(), converter()] {
        let player = PlayerOperation::from(&op);
        let json = serde_json::to_string(&player).unwrap();
        let back: PlayerOperation = serde_json::from_str(&json).unwrap();
        assert_eq!(back.to_lab().unwrap(), op);
    }
}

#[test]
fn the_lineage_knows_what_each_furnace_makes_and_uses() {
    let f = operation_facts(&PlayerOperation::from(&roast()));
    assert_eq!(f.kind, OperationKind::Making);
    assert_eq!(f.samples, ["charge"]);
    assert_eq!(f.products, [copper::CALCINE]);
    let f = operation_facts(&PlayerOperation::from(&matte()));
    assert_eq!(f.kind, OperationKind::Making);
    assert_eq!(f.samples, [copper::CALCINE]);
    assert_eq!(f.reagents, ["iron", "lime"]);
    assert_eq!(f.products, [copper::MATTE, copper::MATTE_SLAG]);
    let f = operation_facts(&PlayerOperation::from(&converter()));
    assert_eq!(f.samples, [copper::MATTE]);
    assert_eq!(f.reagents, ["quartz"]);
    assert_eq!(f.products, [copper::BLISTER, copper::CONVERTER_SLAG]);
}

#[test]
fn the_copper_balance_reads_a_mass() {
    let facts = instrument_facts(copper::BALANCE).unwrap();
    assert_eq!(facts.quantity, "mass");
}
