//! MET3b-1: the silver bench's operations in the research notebook: they
//! survive the player/lab round trip, the lineage knows what they make and
//! use up, and the old records keep their bytes.

use chemifacta_core::metallurgy::silver::{CupelSettings, PattinsonSettings, ReduceSettings};
use chemifacta_lab::{Operation, silver};
use chemifacta_research::{
    PlayerOperation,
    verification::{OperationKind, operation_facts},
};

fn cupel() -> Operation {
    Operation::Cupel {
        charge: silver::CUPEL_CHARGE.into(),
        dore: silver::DORE.into(),
        litharge: silver::LITHARGE.into(),
        hearth: silver::HEARTH_LEAD.into(),
        settings: CupelSettings {
            hearth_k: 1223.15,
            oxygen_ratio: 1.5,
        },
    }
}

fn reduce() -> Operation {
    Operation::ReduceLitharge {
        litharge: silver::LITHARGE.into(),
        fuel: silver::FURNACE_FUEL.into(),
        lead: silver::REDUCED_LEAD.into(),
        residue: silver::REDUCTION_RESIDUE.into(),
        settings: ReduceSettings { furnace_k: 950.0 },
    }
}

fn pot() -> Operation {
    Operation::PattinsonStep {
        melt: silver::POT_MELT.into(),
        crystals: silver::POT_CRYSTALS.into(),
        enriched: silver::POT_ENRICHED.into(),
        skimmings: silver::POT_SKIMMINGS.into(),
        settings: PattinsonSettings {
            start_k: 700.0,
            pot_k: 590.0,
        },
    }
}

#[test]
fn the_silver_operations_round_trip_through_the_player_record() {
    for op in [cupel(), reduce(), pot()] {
        let player = PlayerOperation::from(&op);
        let json = serde_json::to_string(&player).unwrap();
        let back: PlayerOperation = serde_json::from_str(&json).unwrap();
        assert_eq!(back.to_lab().unwrap(), op);
    }
}

#[test]
fn the_lineage_knows_what_each_silver_operation_makes_and_uses() {
    let c = operation_facts(&PlayerOperation::from(&cupel()));
    assert_eq!(c.kind, OperationKind::Making);
    assert_eq!(c.samples, [silver::CUPEL_CHARGE]);
    assert_eq!(
        c.products,
        [silver::DORE, silver::LITHARGE, silver::HEARTH_LEAD]
    );
    let r = operation_facts(&PlayerOperation::from(&reduce()));
    assert_eq!(r.samples, [silver::LITHARGE]);
    assert_eq!(r.reagents, [silver::FURNACE_FUEL]);
    assert_eq!(
        r.products,
        [silver::REDUCED_LEAD, silver::REDUCTION_RESIDUE]
    );
    let p = operation_facts(&PlayerOperation::from(&pot()));
    assert_eq!(p.samples, [silver::POT_MELT]);
    assert_eq!(
        p.products,
        [
            silver::POT_CRYSTALS,
            silver::POT_ENRICHED,
            silver::POT_SKIMMINGS
        ]
    );
}

#[test]
fn the_player_record_names_the_operations_by_the_same_tags_as_the_lab() {
    // The notebook's text is the lab's: a record written now reads back the
    // same, and the older operations' records are not touched.
    let json = serde_json::to_string(&PlayerOperation::from(&cupel())).unwrap();
    assert!(json.contains("Cupel"), "{json}");
    let old = serde_json::to_string(&PlayerOperation::from(&Operation::AssayLead {
        sample: "s".into(),
        instrument: "i".into(),
    }))
    .unwrap();
    assert!(old.contains("AssayLead") && !old.contains("Cupel"));
}
