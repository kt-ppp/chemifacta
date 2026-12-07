//! ADV1f-2 nickel bench: the dry route, the hydroxide, the nickel-iron cell and the analysis:
//! readings only, RT1 times, replay, elements and refusals.

use chemifacta_core::electro::nickel_iron::{
    NickelIronDirection as Dir, NickelIronStop, view::NickelLook,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning,
    electro::{ElectroEvaluation, ElectroObservation, ElectrodeSide},
    nickel::{
        CHARCOAL_STOCK, FLAKE_STOCK, IRON_FLUX_STOCK, IRON_STOCK, LIMESTONE_STOCK, NICKEL_ASSAY,
        NickelEvaluation, NickelEvent, ORE_STOCK, POTASH_STOCK, SILICA_STOCK, nickel_lab,
        operation_seconds,
    },
};

fn truth(r: &StepResult) -> &NickelEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::Nickel(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .expect("backend evaluation")
}

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected = operation_seconds(&op);
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    if let Some(expected) = expected {
        let seconds = match &op {
            // A run takes the time the cell really ran.
            Operation::RunNickelIronCell { .. } => match truth(&r) {
                NickelEvaluation::Run { duration_s, .. } => *duration_s,
                _ => expected,
            },
            _ => expected,
        };
        assert!(
            (lab.state().elapsed_s - before - seconds).abs() < 1e-6,
            "{op:?}"
        );
    }
    r
}

fn part(id: &str, kg: f64) -> (String, f64) {
    (id.into(), kg)
}

fn mass(lab: &Lab, id: &str) -> f64 {
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    lab.state().lots[id].mass_kg(&e).unwrap()
}

/// The whole route from the ore to the washed hydroxide and the reduced metal.
fn make_materials(lab: &mut Lab) {
    run(
        lab,
        Operation::RoastNickelOre {
            lot: ORE_STOCK.into(),
            mass_kg: 1.0,
            temperature_k: 900.0,
            air_ratio: 0.7,
            hold_s: 14400.0,
            into: "calcine".into(),
        },
    );
    let calcine = mass(lab, "calcine");
    run(
        lab,
        Operation::SmeltNickelMatte {
            calcine: part("calcine", calcine),
            fluxes: vec![
                part(IRON_FLUX_STOCK, 1.0),
                part(LIMESTONE_STOCK, 0.45),
                part(CHARCOAL_STOCK, 0.06),
            ],
            hold_s: 3600.0,
            matte_out: "matte".into(),
            slag_out: "slag".into(),
        },
    );
    let matte = mass(lab, "matte");
    run(
        lab,
        Operation::RefineNickelMatte {
            matte: part("matte", matte),
            fluxes: vec![part(SILICA_STOCK, 0.013)],
            into: "refined".into(),
            slag_out: "refining-slag".into(),
        },
    );
    let refined = mass(lab, "refined");
    run(
        lab,
        Operation::DeadRoastNickelMatte {
            lot: "refined".into(),
            mass_kg: refined,
            temperature_k: 1273.15,
            air_ratio: 1.2,
            hold_s: 28800.0,
            into: "oxide".into(),
        },
    );
    let oxide = mass(lab, "oxide");
    run(
        lab,
        Operation::ReduceNickelOxide {
            oxide: part("oxide", 0.5 * oxide),
            charcoal: part(CHARCOAL_STOCK, 0.09 * oxide),
            temperature_k: 1423.15,
            hold_s: 14400.0,
            into: "metal".into(),
        },
    );
    let rest = mass(lab, "oxide");
    run(
        lab,
        Operation::DissolveNickelOxide {
            oxide: part("oxide", rest),
            acid: part("ni-acid", 0.5),
            into: "liquor".into(),
            residue_out: "residue".into(),
        },
    );
    let liquor = mass(lab, "liquor");
    run(
        lab,
        Operation::PrecipitateNickelHydroxide {
            liquor: part("liquor", liquor),
            soda: part("ni-soda", 0.6),
            into: "cake".into(),
            filtrate_out: "filtrate".into(),
        },
    );
}

fn cycle(
    lab: &mut Lab,
    direction: Dir,
    current_a: f64,
    hours: f64,
    limit: Option<f64>,
) -> StepResult {
    run(
        lab,
        Operation::RunNickelIronCell {
            cell: "cell".into(),
            direction,
            current_a,
            duration_s: hours * 3600.0,
            temperature_k: 298.15,
            limit_v: limit,
        },
    )
}

#[test]
fn nickel_bench_makes_the_cell_and_replays() {
    let mut lab = nickel_lab(7).unwrap();
    make_materials(&mut lab);
    let (cake, metal) = (mass(&lab, "cake"), mass(&lab, "metal"));
    let hydroxide = cake.min(0.05);
    run(
        &mut lab,
        Operation::AssembleNickelIronCell {
            id: "cell".into(),
            hydroxide: part("cake", hydroxide),
            conductor: part("metal", metal.min(0.2 * hydroxide)),
            iron: part(IRON_STOCK, hydroxide),
            electrolyte: part(POTASH_STOCK, 0.3),
        },
    );
    // The capacity of this small cell, from the nickel it holds.
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    let capacity = match &lab.state().electro_cells["cell"] {
        chemifacta_lab::electro::ElectroCellSlot::NickelIron(c) => c.capacity_ah().unwrap(),
        _ => panic!("cell"),
    };
    let current = capacity / 5.0;
    let charge = cycle(&mut lab, Dir::Charge, current, 7.0, None);
    assert!(charge.measurements.iter().any(|m| m.unit == Unit::Volt));
    let out = cycle(&mut lab, Dir::Discharge, current, 10.0, Some(0.9));
    assert!(out.observations.iter().any(|o| matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::NickelEvent(NickelEvent::RunStopped(
            NickelIronStop::VoltageLimit
        )))
    )));
    // The player sees looks and readings, not the truth.
    let seen = serde_json::to_string(&out.player_view()).unwrap();
    assert!(
        !seen.contains("nickel_filled") && !seen.contains("hydrogen_mol"),
        "{seen}"
    );
    assert!(lab.state().electro_cells["cell"].charge(&e).unwrap().abs() < 1e-9);
    for side in [ElectrodeSide::Anode, ElectrodeSide::Cathode] {
        run(
            &mut lab,
            Operation::WeighElectroElectrode {
                cell: "cell".into(),
                side,
            },
        );
    }
    run(
        &mut lab,
        Operation::ObserveElectro {
            target: "cell".into(),
        },
    );
    run(
        &mut lab,
        Operation::DisassembleElectroCell {
            cell: "cell".into(),
            anode_out: "positive".into(),
            cathode_out: "negative".into(),
            anolyte_out: "lye".into(),
            catholyte_out: None,
        },
    );
    // The used materials fill a cell again.
    let (positive, negative, lye) = (
        mass(&lab, "positive"),
        mass(&lab, "negative"),
        mass(&lab, "lye"),
    );
    run(
        &mut lab,
        Operation::AssembleNickelIronCell {
            id: "cell-2".into(),
            hydroxide: part("positive", positive),
            conductor: part(FLAKE_STOCK, 0.001),
            iron: part("negative", negative),
            electrolyte: part("lye", lye),
        },
    );
    let look = run(
        &mut lab,
        Operation::ObserveElectro {
            target: ORE_STOCK.into(),
        },
    );
    assert!(look.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::NickelLot(v))
            if v.look == NickelLook::SulfideOre
    )));
    let assay = run(
        &mut lab,
        Operation::AssayNickelSample {
            lot: ORE_STOCK.into(),
            sample_kg: 0.01,
        },
    );
    let nickel = assay
        .measurements
        .iter()
        .find(|m| m.instrument == NICKEL_ASSAY)
        .unwrap()
        .value;
    // 5 % millerite is 3.2 % nickel.
    assert!((nickel - 0.0323).abs() < 0.006, "{nickel}");

    // Save, load and replay (JSON round trip).
    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(serde_json::to_string(&replayed.record()).unwrap(), text);
    let prefix = Lab::replay_prefix(&back, 3).unwrap();
    assert_eq!(prefix.record().steps.len(), 3);
}

#[test]
fn a_refused_step_changes_nothing() {
    let mut lab = nickel_lab(8).unwrap();
    let before = lab.state().clone();
    for op in [
        Operation::RoastNickelOre {
            lot: ORE_STOCK.into(),
            mass_kg: 1.0,
            temperature_k: 1200.0,
            air_ratio: 0.7,
            hold_s: 0.0,
            into: "x".into(),
        },
        // Silica alone makes no slag inside the model.
        Operation::SmeltNickelMatte {
            calcine: part(ORE_STOCK, 1.0),
            fluxes: vec![part(SILICA_STOCK, 0.5)],
            hold_s: 0.0,
            matte_out: "m".into(),
            slag_out: "s".into(),
        },
        // One container for two products.
        Operation::SmeltNickelMatte {
            calcine: part(ORE_STOCK, 1.0),
            fluxes: vec![part(IRON_FLUX_STOCK, 1.0)],
            hold_s: 0.0,
            matte_out: "m".into(),
            slag_out: "m".into(),
        },
        Operation::AssayNickelSample {
            lot: ORE_STOCK.into(),
            sample_kg: 1.0,
        },
    ] {
        assert!(lab.execute(op.clone()).is_err(), "{op:?}");
        assert_eq!(lab.state(), &before);
    }
    // The nickel steps belong to the nickel bench.
    let mut other = chemifacta_lab::leclanche::leclanche_lab(1).unwrap();
    assert!(
        other
            .execute(Operation::AssayNickelSample {
                lot: "lc-ore".into(),
                sample_kg: 0.01,
            })
            .is_err()
    );
}
