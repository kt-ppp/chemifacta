//! ADV1f-1 dry-cell bench: liquid, cell, runs on a load and at rest, ore analysis, readings only,
//! RT1 times, replay, elements and refusals.

use chemifacta_core::{
    electro::leclanche::{DryCellStop, view::DryCellLook},
    element::ElementTable,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Unit, Warning,
    electro::{ElectroEvaluation, ElectroObservation, ElectrodeSide},
    leclanche::{
        CARBON_STOCK, DryCellEvaluation, DryCellEvent, FERRUGINOUS_ORE_STOCK, IRON_ASSAY,
        MANGANESE_ASSAY, ORE_STOCK, SAL_AMMONIAC_STOCK, WATER, ZINC_CHLORIDE_STOCK, ZINC_STOCK,
        leclanche_lab, operation_seconds,
    },
};

const T: f64 = 298.15;

fn truth(r: &StepResult) -> &DryCellEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::Leclanche(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .expect("backend evaluation")
}

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected =
        operation_seconds(&op).or_else(|| chemifacta_lab::electro::operation_seconds(&op));
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    if let Some(expected) = expected {
        let seconds = match &op {
            // A run takes the time the cell was really left closed.
            Operation::RunDryCell { .. } => match truth(&r) {
                DryCellEvaluation::Run { duration_s, .. } => *duration_s,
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

fn readings<'a>(r: &'a StepResult, instrument: &str) -> Vec<&'a Measurement> {
    r.measurements
        .iter()
        .filter(|m| m.instrument == instrument)
        .collect()
}

fn build_cell(lab: &mut Lab, ore: &str) {
    run(
        lab,
        Operation::PrepareDryCellElectrolyte {
            parts: vec![
                (WATER.into(), 0.2),
                (SAL_AMMONIAC_STOCK.into(), 0.05),
                (ZINC_CHLORIDE_STOCK.into(), 0.02),
            ],
            into: "liquid".into(),
        },
    );
    run(
        lab,
        Operation::AssembleDryCell {
            id: "cell".into(),
            zinc: (ZINC_STOCK.into(), 0.2),
            ore: (ore.into(), 0.4),
            carbon: (CARBON_STOCK.into(), 0.08),
            electrolyte: ("liquid".into(), 0.25),
        },
    );
}

fn run_cell(lab: &mut Lab, load: Option<f64>, hours: f64, cutoff: Option<f64>) -> StepResult {
    run(
        lab,
        Operation::RunDryCell {
            cell: "cell".into(),
            load_ohm: load,
            duration_s: hours * 3600.0,
            temperature_k: T,
            cutoff_v: cutoff,
        },
    )
}

fn volts(r: &StepResult) -> Vec<f64> {
    r.measurements
        .iter()
        .filter(|m| m.unit == Unit::Volt)
        .map(|m| m.value)
        .collect()
}

#[test]
fn dry_cell_bench_runs_reads_and_replays() {
    let mut lab = leclanche_lab(11).unwrap();
    build_cell(&mut lab, ORE_STOCK);

    // The voltmeter on open circuit, no time under load.
    let open = run_cell(&mut lab, None, 0.0, None);
    assert!(
        (1.35..1.65).contains(&volts(&open)[0]),
        "{:?}",
        volts(&open)
    );
    assert!(open.measurements.iter().all(|m| m.unit != Unit::Ampere));

    // Closed on 4 ohm: the voltage falls; at rest it comes back.
    let first = run_cell(&mut lab, Some(4.0), 20.0, None);
    assert!(volts(&first)[1] < volts(&first)[0]);
    assert_eq!(
        first
            .measurements
            .iter()
            .filter(|m| m.unit == Unit::Ampere)
            .count(),
        2
    );
    let tired = volts(&run_cell(&mut lab, None, 0.0, None))[0];
    let rested = volts(&run_cell(&mut lab, None, 48.0, None))[1];
    assert!(rested > tired + 0.02, "{tired} {rested}");

    // A cut-off voltage stops the run and is seen.
    let stopped = run_cell(&mut lab, Some(2.0), 200.0, Some(0.9));
    assert!(stopped.observations.iter().any(|o| matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::DryCellEvent(DryCellEvent::RunStopped(
            DryCellStop::VoltageLimit
        )))
    )));

    // The player sees looks and readings, not the truth.
    let seen = serde_json::to_string(&stopped.player_view()).unwrap();
    assert!(
        !seen.contains("surface_reduced") && !seen.contains("hydrogen_mol"),
        "{seen}"
    );
    let look = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "cell".into(),
        },
    );
    assert!(look.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::DryCell(v))
            if v.current_passed && v.paste == DryCellLook::CrystallinePaste
    )));
    let ore = run(
        &mut lab,
        Operation::ObserveElectro {
            target: ORE_STOCK.into(),
        },
    );
    assert!(ore.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::DryCellLot(v))
            if v.look == DryCellLook::BlackOre
    )));

    // The analysis tells the two ores apart.
    let assay = |lab: &mut Lab, lot: &str| {
        let r = run(
            lab,
            Operation::AssayManganeseOre {
                lot: lot.into(),
                sample_kg: 0.01,
            },
        );
        (
            readings(&r, MANGANESE_ASSAY)[0].value,
            readings(&r, IRON_ASSAY)[0].value,
        )
    };
    let good = assay(&mut lab, ORE_STOCK);
    let poor = assay(&mut lab, FERRUGINOUS_ORE_STOCK);
    assert!((good.0 - 0.80).abs() < 0.01 && (poor.0 - 0.65).abs() < 0.01);
    assert!(poor.1 > 3.0 * good.1);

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
        Operation::DisassembleElectroCell {
            cell: "cell".into(),
            anode_out: "can".into(),
            cathode_out: "mix".into(),
            anolyte_out: "paste".into(),
            catholyte_out: None,
        },
    );
    for id in ["can", "mix", "paste"] {
        assert!(lab.state().lots.contains_key(id), "{id}");
    }

    // Save, load and replay (JSON round trip).
    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(replayed.record(), record);
    assert_eq!(serde_json::to_string(&replayed.record()).unwrap(), text);
    let prefix = Lab::replay_prefix(&back, 3).unwrap();
    assert_eq!(prefix.record().steps.len(), 3);
}

#[test]
fn only_the_hydrogen_of_local_action_leaves_the_cell() {
    let mut lab = leclanche_lab(9).unwrap();
    build_cell(&mut lab, FERRUGINOUS_ORE_STOCK);
    let e = ElementTable::builtin().unwrap();
    let before = lab.state().electro_cells["cell"].element_mol(&e).unwrap();
    let r = run_cell(&mut lab, None, 24.0 * 90.0, None);
    let DryCellEvaluation::Run {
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
fn dry_cell_refusals_leave_the_bench_as_it_was() {
    let mut lab = leclanche_lab(3).unwrap();
    let none = Operation::RunDryCell {
        cell: "none".into(),
        load_ohm: Some(4.0),
        duration_s: 10.0,
        temperature_k: T,
        cutoff_v: None,
    };
    assert!(lab.execute(none).is_err());
    build_cell(&mut lab, ORE_STOCK);
    let state = lab.state().clone();
    for (load, duration, temp, cut) in [
        (Some(0.001), 10.0, T, None),
        (Some(1e9), 10.0, T, None),
        (Some(4.0), -1.0, T, None),
        (Some(4.0), 1e9, T, None),
        (Some(4.0), 10.0, 450.0, None),
        (Some(4.0), 10.0, T, Some(2.0)),
        (None, 10.0, T, Some(1.0)),
    ] {
        let r = lab.execute(Operation::RunDryCell {
            cell: "cell".into(),
            load_ohm: load,
            duration_s: duration,
            temperature_k: temp,
            cutoff_v: cut,
        });
        assert!(r.is_err(), "{load:?} {duration} {temp} {cut:?}");
    }
    // The carbon where the ore belongs.
    assert!(
        lab.execute(Operation::AssembleDryCell {
            id: "bad".into(),
            zinc: (ZINC_STOCK.into(), 0.1),
            ore: (CARBON_STOCK.into(), 0.1),
            carbon: (CARBON_STOCK.into(), 0.05),
            electrolyte: (WATER.into(), 0.1),
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::AssayManganeseOre {
            lot: CARBON_STOCK.into(),
            sample_kg: 0.01,
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::AssayManganeseOre {
            lot: ORE_STOCK.into(),
            sample_kg: 1.0,
        })
        .is_err()
    );
    assert_eq!(lab.state(), &state);
    // The dry-cell operations belong to the dry-cell bench.
    let mut other = chemifacta_lab::lead_acid::lead_acid_lab(3).unwrap();
    assert!(
        other
            .execute(Operation::PrepareDryCellElectrolyte {
                parts: vec![("la-water".into(), 0.1)],
                into: "x".into(),
            })
            .is_err()
    );
}
