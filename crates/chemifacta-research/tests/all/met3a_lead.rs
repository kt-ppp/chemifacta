//! MET3a-1: the lead bench's operations in the research notebook: they
//! survive the player/lab round trip, the lineage knows what they make and
//! use up, and the balance's reading is a mass.

use chemifacta_core::metallurgy::lead::ReverbSettings;
use chemifacta_lab::{Operation, lead};
use chemifacta_research::{
    PlayerOperation,
    verification::{OperationKind, instrument_facts, operation_facts},
};

fn furnace() -> Operation {
    Operation::FireLeadFurnace {
        charge: lead::CHARGE.into(),
        bullion: lead::BULLION.into(),
        residue: lead::RESIDUE.into(),
        dust: lead::DUST.into(),
        settings: ReverbSettings {
            roast_k: 850.0,
            air_ratio: 0.45,
            roast_hold_s: 3600.0,
            react_k: 940.0,
            so2_bar: 0.05,
            react_hold_s: 3600.0,
        },
    }
}

fn assay() -> Operation {
    Operation::AssayLead {
        sample: lead::ASSAY_SAMPLE.into(),
        instrument: lead::BALANCE.into(),
    }
}

#[test]
fn the_lead_operations_round_trip_through_the_player_record() {
    for op in [furnace(), assay()] {
        let player = PlayerOperation::from(&op);
        let json = serde_json::to_string(&player).unwrap();
        let back: PlayerOperation = serde_json::from_str(&json).unwrap();
        assert_eq!(back.to_lab().unwrap(), op);
    }
}

#[test]
fn the_lineage_knows_what_the_furnace_makes_and_the_assay_uses_up() {
    let f = operation_facts(&PlayerOperation::from(&furnace()));
    assert_eq!(f.kind, OperationKind::Making);
    assert_eq!(f.samples, [lead::CHARGE]);
    assert_eq!(f.products, [lead::BULLION, lead::RESIDUE, lead::DUST]);
    let a = operation_facts(&PlayerOperation::from(&assay()));
    assert_eq!(a.kind, OperationKind::Reading { portion: true });
    assert_eq!(a.emptied, [lead::ASSAY_SAMPLE]);
}

#[test]
fn the_lead_balance_reads_a_mass() {
    let facts = instrument_facts(lead::BALANCE).unwrap();
    assert_eq!(facts.quantity, "mass");
}
