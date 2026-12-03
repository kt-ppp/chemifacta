//! ELEC3b copper refining bench: bath, cell, run, analyses, readings only,
//! RT1 times, replay and old records.

use chemifacta_core::{
    electro::copper_refining::{RefiningLook, RefiningStop, assay::SolidAssay},
    element::ElementTable,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Unit, Warning,
    copper_refining::{
        self, ANODE_BLISTER, BATH_ACID, BATH_COPPER, BATH_NICKEL, CHALCANTHITE,
        HYDROCHLORIC_ACID_STOCK, OIL_OF_VITRIOL_STOCK, RefiningEvaluation, RefiningEvent,
        SOLID_COPPER, SOLID_SILVER, STARTER_SHEET_STOCK, WATER, copper_refining_lab,
        operation_seconds,
    },
    electro::{ElectroEvaluation, ElectroObservation, ElectrodeSide, electro_lab},
};

const T: f64 = 318.15;

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected =
        operation_seconds(&op).or_else(|| chemifacta_lab::electro::operation_seconds(&op));
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    let expected = expected.expect("every operation has a duration");
    assert!(
        (lab.state().elapsed_s - before - expected).abs() < 1e-6,
        "{op:?}"
    );
    r
}

fn mass(lab: &Lab, id: &str) -> f64 {
    let e = ElementTable::builtin().unwrap();
    lab.state().lots[id].mass_kg(&e).unwrap()
}

fn reading<'a>(r: &'a StepResult, instrument: &str) -> &'a Measurement {
    r.measurements
        .iter()
        .find(|m| m.instrument == instrument)
        .unwrap_or_else(|| panic!("no reading {instrument}: {:?}", r.measurements))
}

fn truth(r: &StepResult) -> &RefiningEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::CopperRefining(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .expect("backend evaluation")
}

fn charge_cell(lab: &mut Lab) {
    run(
        lab,
        Operation::PrepareRefiningBath {
            parts: vec![
                (WATER.into(), 4.0),
                (CHALCANTHITE.into(), 0.6),
                (OIL_OF_VITRIOL_STOCK.into(), 0.2),
                (HYDROCHLORIC_ACID_STOCK.into(), 0.05),
            ],
            into: "bath".into(),
        },
    );
    let bath_kg = mass(lab, "bath");
    run(
        lab,
        Operation::AssembleRefiningCell {
            cell: "refining-cell".into(),
            anode: ANODE_BLISTER.into(),
            anode_kg: 0.2,
            cathode: STARTER_SHEET_STOCK.into(),
            cathode_kg: 0.02,
            bath: "bath".into(),
            bath_kg,
            gap_m: 0.04,
        },
    );
}

fn electrolyse(lab: &mut Lab, hours: f64) -> StepResult {
    run(
        lab,
        Operation::RunRefiningCell {
            cell: "refining-cell".into(),
            current_a: 1.5,
            duration_s: hours * 3600.0,
            temperature_k: T,
        },
    )
}

#[test]
fn refining_cell_assays_and_replay() {
    let mut lab = copper_refining_lab(5).unwrap();
    charge_cell(&mut lab);
    let seen = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "refining-cell".into(),
        },
    );
    assert!(seen.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::RefiningCell(c))
            if !c.current_passed && c.bath == RefiningLook::BlueLiquid
    )));

    let r = electrolyse(&mut lab, 48.0);
    let volts: Vec<f64> = r
        .measurements
        .iter()
        .filter(|m| m.unit == Unit::Volt)
        .map(|m| m.value)
        .collect();
    assert_eq!(volts.len(), 2);
    assert!(volts.iter().all(|v| *v > 0.05 && *v < 2.0), "{volts:?}");
    let RefiningEvaluation::Run { report, .. } = truth(&r) else {
        panic!("run truth");
    };
    assert!(report.cathode_copper_efficiency > 0.9);
    // The player sees none of the truth.
    let view = r.player_view();
    assert!(view.observations.iter().all(|o| !matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::RefiningEvent(
            RefiningEvent::SupplyStopped(_)
        ))
    )));

    // Weighing the cathode shows copper has gone onto it.
    let w = run(
        &mut lab,
        Operation::WeighElectroElectrode {
            cell: "refining-cell".into(),
            side: ElectrodeSide::Cathode,
        },
    );
    let cathode_kg = w
        .measurements
        .iter()
        .find(|m| m.unit == Unit::Kilogram)
        .unwrap()
        .value;
    assert!(cathode_kg > 0.02 + 0.5 * report.cathode_gain_kg);

    // Take apart; analyse the bath, the cathode and the slime.
    run(
        &mut lab,
        Operation::DisassembleElectroCell {
            cell: "refining-cell".into(),
            anode_out: "anode-used".into(),
            cathode_out: "cathode-out".into(),
            anolyte_out: "bath-used".into(),
            catholyte_out: Some("slime".into()),
        },
    );
    let a = run(
        &mut lab,
        Operation::AssayRefiningBath {
            lot: "bath-used".into(),
            sample_kg: 0.02,
        },
    );
    let RefiningEvaluation::AssayBath { truth: t, .. } = truth(&a) else {
        panic!("assay truth");
    };
    let copper = reading(&a, BATH_COPPER);
    let acid = reading(&a, BATH_ACID);
    assert!((copper.value - t.copper_g_per_l).abs() <= copper.maximum_error);
    assert!((acid.value - t.acid_g_per_l).abs() <= acid.maximum_error);
    assert!(copper.value > 20.0, "{copper:?}");
    assert!(reading(&a, BATH_NICKEL).value < 0.5);

    let c = run(
        &mut lab,
        Operation::AssayRefiningSolid {
            lot: "cathode-out".into(),
            sample_kg: 0.01,
        },
    );
    let RefiningEvaluation::AssaySolid { truth: t, .. } = truth(&c) else {
        panic!("assay truth");
    };
    let fraction: &SolidAssay = t;
    let cu = reading(&c, SOLID_COPPER);
    assert!((cu.value - fraction.copper).abs() <= cu.maximum_error);
    assert!(cu.value > 0.99);
    let s = run(
        &mut lab,
        Operation::AssayRefiningSolid {
            lot: "slime".into(),
            sample_kg: 0.001,
        },
    );
    assert!(reading(&s, SOLID_SILVER).value > 0.05);
    assert!(s.player_view().measurements.len() >= 8);

    // Save, load and replay (JSON round trip).
    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(replayed.record(), record);
    let prefix = Lab::replay_prefix(&back, 4).unwrap();
    assert_eq!(prefix.record().steps.len(), 4);
}

#[test]
fn run_keeps_elements_apart_from_the_hood_and_the_air() {
    let mut lab = copper_refining_lab(9).unwrap();
    charge_cell(&mut lab);
    let e = ElementTable::builtin().unwrap();
    let before = lab.state().electro_cells["refining-cell"]
        .element_mol(&e)
        .unwrap();
    let r = electrolyse(&mut lab, 24.0);
    let RefiningEvaluation::Run {
        atmosphere_exchange_mol,
        ..
    } = truth(&r)
    else {
        panic!("run truth");
    };
    let after = lab.state().electro_cells["refining-cell"]
        .element_mol(&e)
        .unwrap();
    for (k, v) in &before {
        let a = after.get(k).copied().unwrap_or(0.0)
            - atmosphere_exchange_mol.get(k).copied().unwrap_or(0.0);
        assert!(
            (a - v).abs() <= 1e-9 * v.abs().max(1e-12),
            "{k}: {v} vs {a}"
        );
    }
}

#[test]
fn the_anode_runs_out_and_the_supply_stops() {
    let mut lab = copper_refining_lab(3).unwrap();
    charge_cell(&mut lab);
    let r = run(
        &mut lab,
        Operation::RunRefiningCell {
            cell: "refining-cell".into(),
            current_a: 5.0,
            duration_s: 6.0 * 86_400.0,
            temperature_k: T,
        },
    );
    assert!(r.observations.iter().any(|o| matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::RefiningEvent(
            RefiningEvent::SupplyStopped(RefiningStop::AnodeConsumed)
        ))
    )));
    // A supply that cuts out is seen by the player, with no cause given.
    assert!(r.player_view().observations.iter().any(|o| matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::RefiningEvent(_))
    )));
}

#[test]
fn refining_refusals() {
    // The ELEC1b bench has no refining cell.
    let mut plain = electro_lab(1).unwrap();
    assert!(
        plain
            .execute(Operation::AssayRefiningBath {
                lot: "x".into(),
                sample_kg: 0.01
            })
            .is_err()
    );
    let mut lab = copper_refining_lab(2).unwrap();
    charge_cell(&mut lab);
    for op in [
        // Current above the supply.
        Operation::RunRefiningCell {
            cell: "refining-cell".into(),
            current_a: 50.0,
            duration_s: 3600.0,
            temperature_k: T,
        },
        // Too cold a bath.
        Operation::RunRefiningCell {
            cell: "refining-cell".into(),
            current_a: 1.5,
            duration_s: 3600.0,
            temperature_k: 280.0,
        },
        // Not a refining cell.
        Operation::RunRefiningCell {
            cell: "nowhere".into(),
            current_a: 1.5,
            duration_s: 3600.0,
            temperature_k: T,
        },
        // A sample too large for the analysis.
        Operation::AssayRefiningSolid {
            lot: ANODE_BLISTER.into(),
            sample_kg: 0.1,
        },
        // A bath analysis of a solid.
        Operation::AssayRefiningBath {
            lot: ANODE_BLISTER.into(),
            sample_kg: 0.01,
        },
    ] {
        let state = lab.state().clone();
        assert!(lab.execute(op.clone()).is_err(), "{op:?}");
        assert_eq!(lab.state(), &state, "{op:?} must leave the bench alone");
    }
}

#[test]
fn nickel_stays_in_the_used_bath() {
    let mut lab = copper_refining_lab(11).unwrap();
    run(
        &mut lab,
        Operation::PrepareRefiningBath {
            parts: vec![
                (WATER.into(), 4.0),
                (CHALCANTHITE.into(), 0.6),
                (OIL_OF_VITRIOL_STOCK.into(), 0.2),
            ],
            into: "bath".into(),
        },
    );
    let bath_kg = mass(&lab, "bath");
    run(
        &mut lab,
        Operation::AssembleRefiningCell {
            cell: "refining-cell".into(),
            anode: copper_refining::ANODE_NICKELIFEROUS.into(),
            anode_kg: 0.2,
            cathode: STARTER_SHEET_STOCK.into(),
            cathode_kg: 0.02,
            bath: "bath".into(),
            bath_kg,
            gap_m: 0.04,
        },
    );
    run(
        &mut lab,
        Operation::RunRefiningCell {
            cell: "refining-cell".into(),
            current_a: 1.5,
            duration_s: 4.0 * 86_400.0,
            temperature_k: T,
        },
    );
    run(
        &mut lab,
        Operation::DisassembleElectroCell {
            cell: "refining-cell".into(),
            anode_out: "anode-used".into(),
            cathode_out: "cathode-out".into(),
            anolyte_out: "bath-used".into(),
            catholyte_out: Some("slime".into()),
        },
    );
    let a = run(
        &mut lab,
        Operation::AssayRefiningBath {
            lot: "bath-used".into(),
            sample_kg: 0.02,
        },
    );
    assert!(reading(&a, BATH_NICKEL).value > 2.0);
}
