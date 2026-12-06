//! ADV1b lead-acid bench: acid, paste, cell, runs, hydrometer, readings only, RT1 times,
//! replay and refusals.

use chemifacta_core::{
    electro::lead_acid::{AccumulatorStop, Direction, view::AccumulatorLook},
    element::ElementTable,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Unit, Warning,
    electro::{ElectroEvaluation, ElectroObservation, ElectrodeSide},
    lead_acid::{
        self, ACID_TITRATION, AccumulatorEvaluation, AccumulatorEvent, HYDROMETER,
        LEAD_SHEET_STOCK, LITHARGE_STOCK, OIL_OF_VITRIOL_STOCK, WATER, lead_acid_lab,
        operation_seconds,
    },
};

const T: f64 = 298.15;

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected =
        operation_seconds(&op).or_else(|| chemifacta_lab::electro::operation_seconds(&op));
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    if let Some(expected) = expected {
        let seconds = match &op {
            // A run takes the time the current really flowed.
            Operation::RunAccumulator { .. } => match truth(&r) {
                AccumulatorEvaluation::Run { duration_s, .. } => *duration_s,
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

fn truth(r: &StepResult) -> &AccumulatorEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::LeadAcid(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .expect("backend evaluation")
}

fn build_cell(lab: &mut Lab) {
    run(
        lab,
        Operation::PrepareAccumulatorAcid {
            parts: vec![(OIL_OF_VITRIOL_STOCK.into(), 1.0), (WATER.into(), 1.6)],
            into: "acid".into(),
        },
    );
    for plate in ["plate-a", "plate-b"] {
        run(
            lab,
            Operation::PastePlate {
                grid: LEAD_SHEET_STOCK.into(),
                grid_kg: 0.15,
                litharge: LITHARGE_STOCK.into(),
                litharge_kg: 0.25,
                into: plate.into(),
            },
        );
    }
    let (a, pa, pb) = (
        mass(lab, "acid"),
        mass(lab, "plate-a"),
        mass(lab, "plate-b"),
    );
    run(
        lab,
        Operation::AssembleAccumulator {
            cell: "cell".into(),
            negative: "plate-a".into(),
            negative_kg: pa,
            positive: "plate-b".into(),
            positive_kg: pb,
            acid: "acid".into(),
            acid_kg: a - 0.2,
            gap_m: 0.005,
        },
    );
}

fn run_cell(
    lab: &mut Lab,
    direction: Direction,
    amps: f64,
    hours: f64,
    cutoff: Option<f64>,
) -> StepResult {
    run(
        lab,
        Operation::RunAccumulator {
            cell: "cell".into(),
            direction,
            current_a: amps,
            duration_s: hours * 3600.0,
            temperature_k: T,
            cutoff_v: cutoff,
        },
    )
}

#[test]
fn accumulator_bench_runs_reads_and_replays() {
    let mut lab = lead_acid_lab(7).unwrap();
    build_cell(&mut lab);
    // Weighing: the plates and acid are all on the cell now.
    let seen = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "cell".into(),
        },
    );
    assert!(seen.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::AccumulatorCell(c))
            if !c.current_passed && c.positive != AccumulatorLook::DarkBrownPlate
    )));
    // Charge for 28 h at 2 A and look.
    let r = run_cell(&mut lab, Direction::Charge, 2.0, 28.0, None);
    let volts: Vec<f64> = r
        .measurements
        .iter()
        .filter(|m| m.unit == Unit::Volt)
        .map(|m| m.value)
        .collect();
    assert_eq!(volts.len(), 2);
    assert!(volts.iter().all(|v| *v > 1.9 && *v < 3.5), "{volts:?}");
    let AccumulatorEvaluation::Run { report, .. } = truth(&r) else {
        panic!("run truth");
    };
    assert!(report.charge_c > 1.0e5);
    // The positive plate has turned brown.
    let seen = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "cell".into(),
        },
    );
    assert!(seen.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::AccumulatorCell(c))
            if c.positive == AccumulatorLook::DarkBrownPlate && c.current_passed
    )));
    // The hydrometer: higher after charge than before.
    let h = run(
        &mut lab,
        Operation::ReadAccumulatorHydrometer {
            target: "cell".into(),
        },
    );
    let after_charge = reading(&h, HYDROMETER).value;
    assert!(after_charge > 1.20 && after_charge < 1.35, "{after_charge}");
    // Discharge to the cut-off.
    let d = run_cell(&mut lab, Direction::Discharge, 2.0, 40.0, Some(1.75));
    assert!(d.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::AccumulatorEvent(
            AccumulatorEvent::RunStopped(AccumulatorStop::VoltageLimit)
        ))
    )));
    let h2 = run(
        &mut lab,
        Operation::ReadAccumulatorHydrometer {
            target: "cell".into(),
        },
    );
    assert!(reading(&h2, HYDROMETER).value < after_charge);
    // Titrating an acid sample.
    let t = run(
        &mut lab,
        Operation::AssayAccumulatorAcid {
            lot: "acid".into(),
            sample_kg: 0.05,
        },
    );
    let AccumulatorEvaluation::AssayAcid { mass_fraction, .. } = truth(&t) else {
        panic!("assay truth");
    };
    assert!(
        (reading(&t, ACID_TITRATION).value - mass_fraction).abs()
            <= reading(&t, ACID_TITRATION).maximum_error
    );
    // The player sees no truth.
    assert!(
        t.player_view()
            .measurements
            .iter()
            .all(|m| m.instrument != "truth")
    );
    // Weigh the positive plate and take the cell apart.
    run(
        &mut lab,
        Operation::WeighElectroElectrode {
            cell: "cell".into(),
            side: ElectrodeSide::Anode,
        },
    );
    run(
        &mut lab,
        Operation::DisassembleElectroCell {
            cell: "cell".into(),
            anode_out: "pos".into(),
            cathode_out: "neg".into(),
            anolyte_out: "acid-out".into(),
            catholyte_out: None,
        },
    );
    assert!(lab.state().lots.contains_key("acid-out"));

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
    let mut lab = lead_acid_lab(9).unwrap();
    build_cell(&mut lab);
    let e = ElementTable::builtin().unwrap();
    run_cell(&mut lab, Direction::Charge, 2.0, 26.0, None);
    let before = lab.state().electro_cells["cell"].element_mol(&e).unwrap();
    // Overcharge: gas goes out.
    let r = run_cell(&mut lab, Direction::Charge, 2.0, 20.0, None);
    let AccumulatorEvaluation::Run {
        atmosphere_exchange_mol,
        report,
        ..
    } = truth(&r)
    else {
        panic!("run truth");
    };
    assert!(report.hydrogen_mol > 0.0);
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
fn accumulator_refusals() {
    let mut lab = lead_acid_lab(3).unwrap();
    // Running a cell that is not there.
    assert!(
        lab.execute(Operation::RunAccumulator {
            cell: "none".into(),
            direction: Direction::Charge,
            current_a: 1.0,
            duration_s: 10.0,
            temperature_k: T,
            cutoff_v: None,
        })
        .is_err()
    );
    build_cell(&mut lab);
    for (current, duration, temp) in [
        (100.0, 10.0, T),
        (0.0, 10.0, T),
        (1.0, -1.0, T),
        (1.0, 1e9, T),
        (1.0, 10.0, 450.0),
    ] {
        let r = lab.execute(Operation::RunAccumulator {
            cell: "cell".into(),
            direction: Direction::Charge,
            current_a: current,
            duration_s: duration,
            temperature_k: temp,
            cutoff_v: None,
        });
        assert!(r.is_err(), "{current} {duration} {temp}");
    }
    // A discharge of a never-charged cell has nothing to give.
    assert!(
        lab.execute(Operation::RunAccumulator {
            cell: "cell".into(),
            direction: Direction::Discharge,
            current_a: 1.0,
            duration_s: 100.0,
            temperature_k: T,
            cutoff_v: None,
        })
        .is_err()
    );
    // A plate pasted from the wrong stock.
    assert!(
        lab.execute(Operation::PastePlate {
            grid: WATER.into(),
            grid_kg: 0.1,
            litharge: LITHARGE_STOCK.into(),
            litharge_kg: 0.1,
            into: "bad".into(),
        })
        .is_err()
    );
    // Acid out of the model's range (almost no water).
    assert!(
        lab.execute(Operation::PrepareAccumulatorAcid {
            parts: vec![(OIL_OF_VITRIOL_STOCK.into(), 0.5)],
            into: "strong".into(),
        })
        .is_ok()
    );
    assert!(
        lab.execute(Operation::AssembleAccumulator {
            cell: "cell2".into(),
            negative: LEAD_SHEET_STOCK.into(),
            negative_kg: 0.1,
            positive: LEAD_SHEET_STOCK.into(),
            positive_kg: 0.1,
            acid: "strong".into(),
            acid_kg: 0.5,
            gap_m: 0.005,
        })
        .is_err()
    );
    // The bench is the lead-acid one only.
    let mut other = chemifacta_lab::electro::electro_lab(1).unwrap();
    assert!(
        other
            .execute(Operation::PrepareAccumulatorAcid {
                parts: vec![("x".into(), 1.0)],
                into: "a".into(),
            })
            .is_err()
    );
    let _ = lead_acid::MATERIALS;
}
