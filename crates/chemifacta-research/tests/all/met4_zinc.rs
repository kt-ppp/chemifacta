//! MET4: the zinc and Parkes operations in the research notebook: they survive the player/lab
//! round trip, the lineage knows what they make and use up, and the balance reads a mass.

use chemifacta_core::metallurgy::zinc::{ZincRetortSettings, ZincRoastSettings};
use chemifacta_lab::{Operation, zinc};
use chemifacta_research::{
    PlayerOperation,
    verification::{OperationKind, instrument_facts, operation_facts},
};

fn operations() -> Vec<Operation> {
    vec![
        Operation::RoastZincOre {
            charge: zinc::BLENDE.into(),
            product: zinc::ROASTED.into(),
            settings: ZincRoastSettings {
                furnace_k: 1173.15,
                air_ratio: 1.2,
                hold_s: 3600.0,
            },
        },
        Operation::DistilZinc {
            charge: zinc::ROASTED.into(),
            fuel: zinc::CHARCOAL.into(),
            spelter: zinc::SPELTER.into(),
            blue_powder: zinc::BLUE_POWDER.into(),
            residue: zinc::RETORT_RESIDUE.into(),
            settings: ZincRetortSettings {
                charge_k: 1373.15,
                condenser_k: 773.15,
                hold_s: 3600.0,
            },
        },
        Operation::AssayZinc {
            sample: zinc::SPELTER.into(),
            instrument: zinc::BALANCE.into(),
        },
        Operation::CalculateZincFraction {
            balance: zinc::BALANCE.into(),
            zno_kg: 0.001,
            sample_kg: 0.002,
        },
        Operation::ParkesDesilver {
            bullion: zinc::PARKES_BULLION.into(),
            zinc: zinc::ZINC_CHARGE.into(),
            crust: zinc::CRUST.into(),
            lead: zinc::DESILVERED.into(),
        },
        Operation::DistilZincCrust {
            crust: zinc::CRUST.into(),
            zinc: zinc::RECOVERED.into(),
            blue_powder: zinc::RECOVERED_POWDER.into(),
            bullion: zinc::RETORT_BULLION.into(),
            dross: zinc::DROSS.into(),
        },
        Operation::DezincLead {
            lead: zinc::DESILVERED.into(),
            refined: zinc::REFINED_LEAD.into(),
            skimmings: zinc::SKIMMINGS.into(),
        },
    ]
}

#[test]
fn the_zinc_operations_round_trip_through_the_player_record() {
    for op in operations() {
        let player = PlayerOperation::from(&op);
        let json = serde_json::to_string(&player).unwrap();
        let back: PlayerOperation = serde_json::from_str(&json).unwrap();
        assert_eq!(back.to_lab().unwrap(), op);
    }
}

#[test]
fn the_lineage_knows_what_the_zinc_operations_make_and_use_up() {
    let ops = operations();
    let facts = |i: usize| operation_facts(&PlayerOperation::from(&ops[i]));
    let retort = facts(1);
    assert_eq!(retort.kind, OperationKind::Making);
    assert_eq!(retort.samples, [zinc::ROASTED]);
    assert_eq!(
        retort.products,
        [zinc::SPELTER, zinc::BLUE_POWDER, zinc::RETORT_RESIDUE]
    );
    assert_eq!(facts(2).emptied, [zinc::SPELTER]);
    assert_eq!(facts(3).kind, OperationKind::Working);
    assert_eq!(facts(4).products, [zinc::CRUST, zinc::DESILVERED]);
    assert_eq!(instrument_facts(zinc::BALANCE).unwrap().quantity, "mass");
}
