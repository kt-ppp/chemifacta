//! ELEC4b aluminium bench: bath, cell, heating, runs, assays, readings only, replay and
//! refusals.

use chemifacta_core::{
    electro::aluminium::{SmelterStop, view::SmelterLook},
    element::ElementTable,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Unit, Warning,
    aluminium::{
        self, ALF3_STOCK, ALUMINA_STOCK, ASSAY_ALUMINA, ASSAY_RATIO, CARBON_ANODE_STOCK,
        CRYOLITE_STOCK, FLUORSPAR_STOCK, SmelterEvaluation, SmelterEvent, aluminium_lab,
        operation_seconds,
    },
    electro::{ElectroEvaluation, ElectroObservation, ElectrodeSide},
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected =
        operation_seconds(&op).or_else(|| chemifacta_lab::electro::operation_seconds(&op));
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    if let Some(expected) = expected {
        let seconds = match &op {
            // Heating and a run take the time the cell really needed.
            Operation::HeatSmelter { .. } => match truth(&r) {
                SmelterEvaluation::Heat { duration_s, .. } => *duration_s,
                _ => expected,
            },
            Operation::RunSmelter { .. } => match truth(&r) {
                SmelterEvaluation::Run { duration_s, .. } => *duration_s,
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

fn truth(r: &StepResult) -> &SmelterEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::Aluminium(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .expect("backend evaluation")
}

fn build_cell(lab: &mut Lab) {
    run(
        lab,
        Operation::PrepareSmelterBath {
            parts: vec![
                (CRYOLITE_STOCK.into(), 5.0),
                (ALF3_STOCK.into(), 0.62),
                (FLUORSPAR_STOCK.into(), 0.35),
                (ALUMINA_STOCK.into(), 0.25),
            ],
            into: "bath".into(),
        },
    );
    let b = mass(lab, "bath");
    run(
        lab,
        Operation::AssembleSmelter {
            cell: "cell".into(),
            bath: "bath".into(),
            bath_kg: b,
            anode: CARBON_ANODE_STOCK.into(),
            anode_kg: 2.0,
            gap_m: 0.025,
        },
    );
}

fn run_cell(lab: &mut Lab, amps: f64, seconds: f64, furnace_w: f64) -> StepResult {
    run(
        lab,
        Operation::RunSmelter {
            cell: "cell".into(),
            current_a: amps,
            duration_s: seconds,
            furnace_w,
        },
    )
}

#[test]
fn aluminium_bench_heats_runs_reads_and_replays() {
    let mut lab = aluminium_lab(7).unwrap();
    build_cell(&mut lab);
    // The cold cell: a heap of grey-white powder, nothing glowing.
    let seen = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "cell".into(),
        },
    );
    assert!(seen.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::SmelterCell(c))
            if c.bath == SmelterLook::GreyWhiteHeap && !c.metal_pad && !c.current_passed
    )));
    // Heat it: the clock moves by hours of furnace work.
    let t0 = lab.state().elapsed_s;
    let h = run(
        &mut lab,
        Operation::HeatSmelter {
            cell: "cell".into(),
            target_k: 1245.0,
        },
    );
    assert!(lab.state().elapsed_s - t0 > 3600.0);
    let temp = reading(&h, chemifacta_lab::electro::THERMOMETER);
    assert!(
        (temp.value - 1245.0).abs() <= temp.maximum_error + 1e-9,
        "{temp:?}"
    );
    let seen = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "cell".into(),
        },
    );
    assert!(seen.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::SmelterCell(c))
            if c.bath == SmelterLook::GlowingMolten
    )));
    // Run an hour at 40 A with the furnace holding the heat.
    let r = run_cell(&mut lab, 40.0, 3600.0, 900.0);
    let volts: Vec<f64> = r
        .measurements
        .iter()
        .filter(|m| m.unit == Unit::Volt)
        .map(|m| m.value)
        .collect();
    assert_eq!(volts.len(), 2);
    assert!(volts.iter().all(|v| *v > 2.0 && *v < 4.5), "{volts:?}");
    let SmelterEvaluation::Run { report, .. } = truth(&r) else {
        panic!("run truth");
    };
    assert!(report.aluminium_mol > 0.0 && report.stopped.is_none());
    // Weigh the carbon anode, tap the metal and weigh it.
    let w = run(
        &mut lab,
        Operation::WeighElectroElectrode {
            cell: "cell".into(),
            side: ElectrodeSide::Anode,
        },
    );
    assert!(w.measurements.iter().any(|m| m.unit == Unit::Kilogram));
    run(
        &mut lab,
        Operation::TapSmelterMetal {
            cell: "cell".into(),
            into: "metal".into(),
        },
    );
    let kg = mass(&lab, "metal");
    assert!((kg - report.aluminium_mol * 0.026982).abs() < 1e-9);
    // Sample the bath and assay it: the readings are near the truth, no truth in the player view.
    run(
        &mut lab,
        Operation::SampleSmelterBath {
            cell: "cell".into(),
            sample_kg: 0.2,
            into: "sample".into(),
        },
    );
    let a = run(
        &mut lab,
        Operation::AssaySmelterBath {
            lot: "sample".into(),
            sample_kg: 0.1,
        },
    );
    let SmelterEvaluation::Assay { truth: t, .. } = truth(&a) else {
        panic!("assay truth");
    };
    let (m1, m2) = (reading(&a, ASSAY_ALUMINA), reading(&a, ASSAY_RATIO));
    assert!((m1.value - t.alumina_fraction).abs() <= m1.maximum_error + 1e-12);
    assert!((m2.value - t.cryolite_ratio).abs() <= m2.maximum_error + 1e-12);
    assert_eq!(m2.unit, Unit::Ratio);
    assert!(
        a.player_view()
            .measurements
            .iter()
            .all(|m| m.instrument != "truth")
    );
    // Take the cell apart.
    run(
        &mut lab,
        Operation::DisassembleElectroCell {
            cell: "cell".into(),
            anode_out: "anode-out".into(),
            cathode_out: "metal-out".into(),
            anolyte_out: "bath-out".into(),
            catholyte_out: None,
        },
    );
    assert!(lab.state().lots.contains_key("bath-out"));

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
fn run_keeps_elements_apart_from_the_hood() {
    let mut lab = aluminium_lab(9).unwrap();
    build_cell(&mut lab);
    run(
        &mut lab,
        Operation::HeatSmelter {
            cell: "cell".into(),
            target_k: 1245.0,
        },
    );
    let e = ElementTable::builtin().unwrap();
    let before = lab.state().electro_cells["cell"].element_mol(&e).unwrap();
    let r = run_cell(&mut lab, 40.0, 1800.0, 900.0);
    let SmelterEvaluation::Run {
        atmosphere_exchange_mol,
        report,
        ..
    } = truth(&r)
    else {
        panic!("run truth");
    };
    assert!(report.carbon_dioxide_mol > 0.0);
    let after = lab.state().electro_cells["cell"].element_mol(&e).unwrap();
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
fn a_cell_that_freezes_reports_it_as_an_event() {
    let mut lab = aluminium_lab(5).unwrap();
    build_cell(&mut lab);
    run(
        &mut lab,
        Operation::HeatSmelter {
            cell: "cell".into(),
            target_k: 1245.0,
        },
    );
    // No furnace: the cell cools to its liquidus within the run.
    let r = run_cell(&mut lab, 40.0, 20000.0, 0.0);
    assert!(r.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::SmelterEvent(SmelterEvent::RunStopped(
            SmelterStop::Frozen
        )))
    )));
}

#[test]
fn aluminium_refusals() {
    let mut lab = aluminium_lab(3).unwrap();
    assert!(
        lab.execute(Operation::RunSmelter {
            cell: "none".into(),
            current_a: 10.0,
            duration_s: 10.0,
            furnace_w: 0.0,
        })
        .is_err()
    );
    // Too much aluminium fluoride for the data: refused at mixing.
    assert!(
        lab.execute(Operation::PrepareSmelterBath {
            parts: vec![(CRYOLITE_STOCK.into(), 1.0), (ALF3_STOCK.into(), 1.0)],
            into: "bad".into(),
        })
        .is_err()
    );
    build_cell(&mut lab);
    // Running before heating, and out of range.
    assert!(
        lab.execute(Operation::RunSmelter {
            cell: "cell".into(),
            current_a: 40.0,
            duration_s: 100.0,
            furnace_w: 0.0,
        })
        .is_err()
    );
    for (current, duration, furnace) in [
        (-1.0, 10.0, 0.0),
        (500.0, 10.0, 0.0),
        (10.0, 0.0, 0.0),
        (10.0, 1e9, 0.0),
        (10.0, 10.0, -5.0),
        (10.0, 10.0, 1e6),
    ] {
        let r = lab.execute(Operation::RunSmelter {
            cell: "cell".into(),
            current_a: current,
            duration_s: duration,
            furnace_w: furnace,
        });
        assert!(r.is_err(), "{current} {duration} {furnace}");
    }
    for target in [100.0, 1500.0, f64::NAN] {
        assert!(
            lab.execute(Operation::HeatSmelter {
                cell: "cell".into(),
                target_k: target,
            })
            .is_err()
        );
    }
    // Wrong things fed or assayed.
    assert!(
        lab.execute(Operation::FeedSmelter {
            cell: "cell".into(),
            lot: CARBON_ANODE_STOCK.into(),
            lot_kg: 0.1,
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::AssaySmelterBath {
            lot: ALUMINA_STOCK.into(),
            sample_kg: 0.05,
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::TapSmelterMetal {
            cell: "cell".into(),
            into: "m".into(),
        })
        .is_err(),
        "no metal yet"
    );
    // The bench is the aluminium one only.
    let mut other = chemifacta_lab::electro::electro_lab(1).unwrap();
    assert!(
        other
            .execute(Operation::PrepareSmelterBath {
                parts: vec![("x".into(), 1.0)],
                into: "a".into(),
            })
            .is_err()
    );
    let _ = aluminium::MATERIALS;
}
