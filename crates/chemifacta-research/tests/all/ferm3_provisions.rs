//! FERM3: the provisions bench in the research notebook: the steps pass through the player's
//! record and back, the lots keep their lineage, and the instruments are in the table.

use chemifacta_core::provisions::view::Test;
use chemifacta_lab::{
    Operation,
    provisions::{ProvisionStep as S, provisions_lab},
};
use chemifacta_research::{
    GameDateTime, NotebookRecord, NotebookStep, PlayerOperation, RecordId, RecordMetadata,
    verification::{instrument_facts, operation_facts},
};

fn s(x: &str) -> String {
    x.into()
}

fn operations() -> Vec<Operation> {
    [
        S::Demineralise {
            bone: s("pv-bone"),
            acid: s("pv-acid"),
            acid_kg: 21.0,
            water: s("pv-water"),
            water_kg: 130.0,
            temperature_k: 288.15,
            days: 14.0,
            into: s("leach"),
        },
        S::Wash {
            stock: s("pv-bone"),
            water: s("pv-water"),
            water_kg: 100.0,
            into: s("wash"),
        },
        S::Lime {
            stock: s("pv-bone"),
            lime: s("pv-lime"),
            lime_kg: 1.5,
            water: s("pv-water"),
            water_kg: 40.0,
            temperature_k: 283.15,
            days: 30.0,
            into: s("lime-liquor"),
        },
        S::Delime {
            stock: s("pv-bone"),
            acid: s("pv-acid"),
            acid_kg: 1.0,
            water: s("pv-water"),
            water_kg: 200.0,
            into: s("wash-2"),
        },
        S::Boil {
            stock: s("pv-bone"),
            water: s("pv-water"),
            water_kg: 30.0,
            temperature_k: 338.15,
            hours: 6.0,
            into: s("first"),
        },
        S::Boil {
            stock: s("pv-bone"),
            water: s("pv-water"),
            water_kg: 30.0,
            temperature_k: 348.15,
            hours: 4.0,
            into: s("second"),
        },
        S::Blend {
            first: s("first"),
            second: s("second"),
        },
        S::Clarify {
            liquor: s("first"),
            acid: s(""),
            acid_kg: 0.0,
            into: s("cake"),
        },
        S::Evaporate {
            liquor: s("first"),
            solids_fraction: 0.3,
            temperature_k: 328.15,
        },
        S::DryGelatin {
            jelly: s("first"),
            air_k: 291.15,
        },
        S::Examine {
            lot: s("first"),
            test: Test::Jelly,
        },
        S::Examine {
            lot: s("first"),
            test: Test::Ash,
        },
        S::PrecipitatePhosphate {
            leach: s("leach"),
            lime: s("pv-lime"),
            lime_kg: 3.0,
            into: s("manure"),
        },
        S::Rasp {
            tuber: s("pv-tuber"),
            tuber_kg: 10.0,
            water: s("pv-water"),
            water_kg: 20.0,
            fineness: 0.7,
            into: s("rasped"),
        },
        S::Settle {
            milk: s("rasped-milk"),
            water: s("pv-water"),
            water_kg: 30.0,
            hours: 4.0,
            washings: 2,
            into: s("starch-water"),
        },
        S::DryStarch {
            cake: s("rasped-milk"),
            air_k: 313.15,
        },
        S::Cure {
            food: s("pv-meat"),
            food_kg: 5.0,
            salt: s("pv-common-salt"),
            salt_kg: 2.0,
            liquid: s(""),
            liquid_kg: 0.0,
            thickness_m: 0.05,
            temperature_k: 283.15,
            days: 30.0,
            into: s("salted"),
        },
        S::Examine {
            lot: s("salted"),
            test: Test::WaterActivity,
        },
    ]
    .into_iter()
    .map(Operation::Provision)
    .collect()
}

#[test]
fn provision_steps_round_trip_through_the_player_record() {
    for op in operations() {
        let player = PlayerOperation::from(&op);
        assert_ne!(player, PlayerOperation::ModelConfiguration, "{op:?}");
        assert_eq!(player.to_lab().unwrap(), op);
        let json = serde_json::to_string(&player).unwrap();
        let back: PlayerOperation = serde_json::from_str(&json).unwrap();
        assert_eq!(back, player);
    }
}

#[test]
fn the_instruments_are_in_the_table() {
    let record = provisions_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_lots_keep_their_lineage() {
    let facts: Vec<_> = operations()
        .iter()
        .map(|op| operation_facts(&PlayerOperation::from(op)))
        .collect();
    assert_eq!(facts[0].products, ["pv-bone", "leach"]);
    assert_eq!(facts[6].samples, ["first", "second"]);
    assert_eq!(facts[13].products, ["rasped-milk", "rasped-pulp"]);
    assert_eq!(facts[16].products, ["salted", "salted-liquor"]);
    assert_eq!(facts[16].reagents, ["pv-common-salt"]);
}

#[test]
fn the_notebook_takes_a_record_of_every_step() {
    let mut lab = provisions_lab(1).unwrap();
    for op in operations() {
        lab.execute(op.clone())
            .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    }
    let steps = lab
        .record()
        .steps
        .iter()
        .map(|s| NotebookStep {
            operation: PlayerOperation::from(&s.operation),
            report: s.result.player_view(),
        })
        .collect();
    NotebookRecord::from_player_steps(
        RecordMetadata {
            id: RecordId(0),
            date: GameDateTime {
                day: 1,
                second_of_day: 0,
            },
            purpose: String::new(),
            method: "provisions".into(),
            aliquot: "provisions".into(),
            conditions: Default::default(),
            notes: String::new(),
        },
        steps,
    )
    .unwrap();
}
