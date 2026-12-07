//! ELEC4e: the anode and fluoride bench in the research notebook: the operations pass through
//! the player's record and back without change, and its instruments are known.

use chemifacta_lab::{Operation, potmaterials::potmaterials_lab};
use chemifacta_research::{PlayerOperation, verification::instrument_facts};

#[test]
fn potmaterial_operations_round_trip_through_the_player_record() {
    let s = String::from;
    for op in [
        Operation::CalcineCoke {
            lot: s("potm-oven-coke"),
            lot_kg: 1.0,
            temperature_k: 1473.15,
            duration_s: 14_400.0,
            into: s("filler"),
        },
        Operation::MixAnodePaste {
            filler: s("filler"),
            filler_kg: 0.9,
            pitch: s("potm-pitch"),
            pitch_kg: 0.16,
            into: s("green"),
        },
        Operation::BakeAnode {
            lot: s("green"),
            temperature_k: 1473.15,
            duration_s: 86_400.0,
            into: s("anode"),
        },
        Operation::AssayAnodeCarbon {
            lot: s("anode"),
            sample_kg: 0.01,
        },
        Operation::MakeHydrofluoricAcid {
            spar: s("potm-fluorspar"),
            spar_kg: 0.5,
            acid: s("potm-sulfuric-acid"),
            acid_kg: 0.75,
            water: s("potm-water"),
            water_kg: 1.5,
            temperature_k: 503.15,
            duration_s: 14_400.0,
            acid_into: s("hf"),
            residue_into: s("gypsum"),
        },
        Operation::PrecipitateCryolite {
            acid: s("hf"),
            acid_kg: 1.7,
            alumina: s("potm-alumina"),
            alumina_kg: 0.1,
            soda: s("potm-soda-ash"),
            soda_kg: 0.3,
            cryolite_into: s("cryolite"),
            liquor_into: s("liquor"),
        },
        Operation::FluorinateAlumina {
            spar: s("potm-fluorspar"),
            spar_kg: 0.5,
            acid: s("potm-sulfuric-acid"),
            acid_kg: 0.75,
            alumina: s("potm-alumina"),
            alumina_kg: 0.18,
            temperature_k: 873.15,
            duration_s: 28_800.0,
            solid_into: s("alf3"),
            residue_into: s("gypsum-2"),
        },
        Operation::AssayFluorideSolid {
            lot: s("alf3"),
            sample_kg: 0.01,
        },
        Operation::AssayHydrofluoricAcid {
            lot: s("hf"),
            sample_kg: 0.02,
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
fn potmaterial_instruments_are_in_the_table() {
    let record = potmaterials_lab(1).unwrap().record();
    let missing: Vec<&String> = record
        .initial
        .instruments
        .keys()
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
