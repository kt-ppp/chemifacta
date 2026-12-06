//! NUC1b.1: the radiation bench in the research notebook: its operations pass
//! through the player's record and back unchanged, its detectors are in the
//! instrument table, and a reading carries no truth.

use chemifacta_core::nuclear::measure::Setup;
use chemifacta_lab::{
    Operation,
    nuclear::{ELECTROSCOPE, GEIGER_COUNTER, IONIZATION_CHAMBER, NuclearStock},
};
use chemifacta_research::{PlayerOperation, verification::instrument_facts};

fn operations() -> Vec<Operation> {
    vec![
        Operation::InstallNuclearDetector {
            instrument: GEIGER_COUNTER.into(),
        },
        Operation::ReceiveNuclearSample {
            into: "ore".into(),
            stock: NuclearStock::Uranium,
            mol: 1e-5,
            age_years: 1e7,
        },
        Operation::SeparateNuclearSample {
            sample: "ore".into(),
            precipitate: "a".into(),
            liquid: "b".into(),
            fractions: vec![("Th".into(), 0.9)],
        },
        Operation::WaitNuclear { seconds: 86_400.0 },
        // NUC1d: an ore lot and a step of the ore chemistry.
        Operation::ReceiveNuclearLot {
            into: "ore2".into(),
            lot: Box::new(chemifacta_core::metallurgy::lot::Lot::new(
                "material.uraninite_ore",
                "test",
                Vec::new(),
            )),
        },
        Operation::RunOreStep {
            step: chemifacta_core::nuclear::radiochem::OreStep::CrystalliseChloride {
                crystallised: 0.5,
                water_kg: 0.0,
                evaporate_kg: 0.1,
            },
            from: "ore2".into(),
            liquid: "x".into(),
            solid: "y".into(),
            gas: "z".into(),
        },
        Operation::MeasureNuclearBackground {
            instrument: GEIGER_COUNTER.into(),
            setup: Setup::default(),
            seconds: 600.0,
        },
        Operation::MeasureNuclearSample {
            instrument: GEIGER_COUNTER.into(),
            sample: "b".into(),
            setup: Setup::default(),
            seconds: 600.0,
        },
        Operation::CalculateNuclearNet {
            instrument: GEIGER_COUNTER.into(),
            gross: 10.0,
            gross_sigma: 0.3,
            background: 1.0,
            background_sigma: 0.1,
        },
        Operation::FitNuclearHalfLife {
            instrument: GEIGER_COUNTER.into(),
            points: vec![(0.0, 100.0, 1.0), (1.0, 50.0, 1.0), (2.0, 25.0, 1.0)],
            with_floor: false,
        },
    ]
}

#[test]
fn radiation_operations_round_trip_through_the_player_record() {
    for op in operations() {
        let player = PlayerOperation::from(&op);
        assert_ne!(player, PlayerOperation::ModelConfiguration, "{op:?}");
        assert_eq!(player.to_lab().unwrap(), op);
        let json = serde_json::to_string(&player).unwrap();
        assert_eq!(
            serde_json::from_str::<PlayerOperation>(&json).unwrap(),
            player
        );
    }
}

#[test]
fn radiation_detectors_are_in_the_instrument_table() {
    for id in [ELECTROSCOPE, IONIZATION_CHAMBER, GEIGER_COUNTER] {
        assert!(instrument_facts(id).is_some(), "{id}");
    }
}
