//! MET2a wet copper bench: charging, running, separating, analyses (readings
//! only), RT1 times, replay and refusals.

use chemifacta_core::{
    copper_wet::{WetLook, assay::SolidAssay},
    element::ElementTable,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Warning,
    copper_wet::{
        self, IRON_SHEET_STOCK, LIQUOR_ACID, LIQUOR_COPPER, LIQUOR_IRON_II, OIL_OF_VITRIOL_STOCK,
        ORE_PICKED_STOCK, SOLID_COPPER, SOLID_SILICON, WATER, WetCopperEvaluation, copper_wet_lab,
        operation_seconds,
    },
    electro::{ElectroEvaluation, ElectroObservation, electro_lab},
};

const T: f64 = 323.15;
const HOUR: f64 = 3600.0;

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

fn truth(r: &StepResult) -> &WetCopperEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::WetCopper(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .expect("backend evaluation")
}

fn leach(lab: &mut Lab) {
    run(
        lab,
        Operation::ChargeWetCopperTank {
            tank: "leach".into(),
            solids: vec![(ORE_PICKED_STOCK.into(), 0.5)],
            liquids: vec![(WATER.into(), 3.0), (OIL_OF_VITRIOL_STOCK.into(), 0.3)],
        },
    );
    run(
        lab,
        Operation::RunWetCopperTank {
            tank: "leach".into(),
            duration_s: 6.0 * HOUR,
            temperature_k: T,
            aerated: false,
        },
    );
    run(
        lab,
        Operation::SeparateWetCopperTank {
            tank: "leach".into(),
            liquor_into: "pls".into(),
            solids_into: "residue".into(),
            iron_into: None,
        },
    );
}

#[test]
fn leach_then_cement_assays_and_replay() {
    let mut lab = copper_wet_lab(5).unwrap();
    run(
        &mut lab,
        Operation::ChargeWetCopperTank {
            tank: "leach".into(),
            solids: vec![(ORE_PICKED_STOCK.into(), 0.5)],
            liquids: vec![(WATER.into(), 3.0), (OIL_OF_VITRIOL_STOCK.into(), 0.3)],
        },
    );
    let seen = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "leach".into(),
        },
    );
    assert!(seen.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::WetCopperTank(v))
            if v.solids == WetLook::GreenSpeckledRock && v.liquor == WetLook::ColorlessLiquid
    )));
    let r = run(
        &mut lab,
        Operation::RunWetCopperTank {
            tank: "leach".into(),
            duration_s: 6.0 * HOUR,
            temperature_k: T,
            aerated: false,
        },
    );
    let WetCopperEvaluation::Run { report, .. } = truth(&r) else {
        panic!("run truth");
    };
    assert!(report.atacamite_dissolved_kg > 0.01);
    // The player's view carries no truth.
    assert!(r.player_view().observations.iter().all(|o| !matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::WetCopperEvent(_))
    )));
    run(
        &mut lab,
        Operation::SeparateWetCopperTank {
            tank: "leach".into(),
            liquor_into: "pls".into(),
            solids_into: "residue".into(),
            iron_into: None,
        },
    );
    let a = run(
        &mut lab,
        Operation::AssayWetCopperLiquor {
            lot: "pls".into(),
            sample_kg: 0.02,
        },
    );
    let WetCopperEvaluation::AssayLiquor { truth: t, .. } = truth(&a) else {
        panic!("assay truth");
    };
    let cu = reading(&a, LIQUOR_COPPER);
    assert!((cu.value - t.copper_g_per_l).abs() <= cu.maximum_error);
    assert!(cu.value > 5.0, "{cu:?}");
    let acid = reading(&a, LIQUOR_ACID);
    assert!((acid.value - t.acid_g_per_l).abs() <= acid.maximum_error);
    let res = run(
        &mut lab,
        Operation::AssayWetCopperSolid {
            lot: "residue".into(),
            sample_kg: 0.02,
        },
    );
    let WetCopperEvaluation::AssaySolid { truth: t, .. } = truth(&res) else {
        panic!("assay truth");
    };
    let fraction: &SolidAssay = t;
    assert!(fraction.silicon > 0.2);
    let si = reading(&res, SOLID_SILICON);
    assert!((si.value - fraction.silicon).abs() <= si.maximum_error);

    // Second tank: the pregnant liquor on scrap iron.
    let pls_kg = mass(&lab, "pls");
    run(
        &mut lab,
        Operation::ChargeWetCopperTank {
            tank: "cement".into(),
            solids: vec![(IRON_SHEET_STOCK.into(), 0.5)],
            liquids: vec![("pls".into(), pls_kg)],
        },
    );
    let c = run(
        &mut lab,
        Operation::RunWetCopperTank {
            tank: "cement".into(),
            duration_s: 8.0 * HOUR,
            temperature_k: 308.15,
            aerated: false,
        },
    );
    let WetCopperEvaluation::Run { report, .. } = truth(&c) else {
        panic!("run truth");
    };
    assert!(report.copper_solid_change_kg > 0.01);
    assert!(report.iron_dissolved_kg / report.copper_solid_change_kg > 0.878);
    run(
        &mut lab,
        Operation::SeparateWetCopperTank {
            tank: "cement".into(),
            liquor_into: "spent".into(),
            solids_into: "cement-copper".into(),
            iron_into: Some("iron-left".into()),
        },
    );
    let s = run(
        &mut lab,
        Operation::AssayWetCopperSolid {
            lot: "cement-copper".into(),
            sample_kg: 0.01,
        },
    );
    assert!(
        reading(&s, SOLID_COPPER).value > 0.2,
        "{:?}",
        s.measurements
    );
    let sp = run(
        &mut lab,
        Operation::AssayWetCopperLiquor {
            lot: "spent".into(),
            sample_kg: 0.02,
        },
    );
    // The spent liquor holds the iron(II) that took the copper's place.
    assert!(reading(&sp, LIQUOR_IRON_II).value > 5.0);
    let look = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "cement-copper".into(),
        },
    );
    assert!(
        look.observations.iter().any(|o| matches!(
            &o.kind,
            ObservationKind::Electro(ElectroObservation::WetCopperLot(v))
                if v.look == WetLook::RedBrownSpongyPowder
        )),
        "{:?}",
        look.observations
    );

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
fn a_run_keeps_the_elements_apart_from_the_hood_and_the_air() {
    let mut lab = copper_wet_lab(9).unwrap();
    leach(&mut lab);
    let pls_kg = mass(&lab, "pls");
    run(
        &mut lab,
        Operation::ChargeWetCopperTank {
            tank: "cement".into(),
            solids: vec![(IRON_SHEET_STOCK.into(), 0.5)],
            liquids: vec![("pls".into(), pls_kg)],
        },
    );
    let e = ElementTable::builtin().unwrap();
    let before = lab.state().electro_cells["cement"].element_mol(&e).unwrap();
    let r = run(
        &mut lab,
        Operation::RunWetCopperTank {
            tank: "cement".into(),
            duration_s: 6.0 * HOUR,
            temperature_k: 308.15,
            aerated: true,
        },
    );
    let WetCopperEvaluation::Run {
        atmosphere_exchange_mol,
        report,
        ..
    } = truth(&r)
    else {
        panic!("run truth");
    };
    assert!(report.hydrogen_mol > 0.0);
    assert!(report.oxygen_taken_mol > 0.0);
    let mut after = lab.state().electro_cells["cement"].element_mol(&e).unwrap();
    for (k, v) in atmosphere_exchange_mol {
        *after.entry(k.clone()).or_insert(0.0) -= v;
    }
    for (k, v) in &before {
        let a = after.get(k).copied().unwrap_or(0.0);
        assert!((a - v).abs() <= 1e-9 * v.abs().max(1.0), "{k}: {v} {a}");
    }
}

#[test]
fn refusals_leave_the_bench_alone() {
    let mut lab = copper_wet_lab(3).unwrap();
    // No tank yet.
    assert!(
        lab.execute(Operation::RunWetCopperTank {
            tank: "none".into(),
            duration_s: HOUR,
            temperature_k: T,
            aerated: false,
        })
        .is_err()
    );
    // A tank needs water.
    assert!(
        lab.execute(Operation::ChargeWetCopperTank {
            tank: "dry".into(),
            solids: vec![(ORE_PICKED_STOCK.into(), 0.5)],
            liquids: vec![],
        })
        .is_err()
    );
    // More stock than there is.
    assert!(
        lab.execute(Operation::ChargeWetCopperTank {
            tank: "big".into(),
            solids: vec![],
            liquids: vec![(WATER.into(), 100.0)],
        })
        .is_err()
    );
    // An analysis of the wrong kind of lot.
    assert!(
        lab.execute(Operation::AssayWetCopperLiquor {
            lot: ORE_PICKED_STOCK.into(),
            sample_kg: 0.01,
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::AssayWetCopperSolid {
            lot: WATER.into(),
            sample_kg: 0.01,
        })
        .is_err()
    );
    // Out-of-range runs.
    run(
        &mut lab,
        Operation::ChargeWetCopperTank {
            tank: "t".into(),
            solids: vec![],
            liquids: vec![(WATER.into(), 1.0)],
        },
    );
    assert!(
        lab.execute(Operation::RunWetCopperTank {
            tank: "t".into(),
            duration_s: 1.0e9,
            temperature_k: T,
            aerated: false,
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::RunWetCopperTank {
            tank: "t".into(),
            duration_s: HOUR,
            temperature_k: 500.0,
            aerated: false,
        })
        .is_err()
    );
    // The electro bench has no wet copper operations.
    let mut other = electro_lab(1).unwrap();
    assert!(
        other
            .execute(Operation::ChargeWetCopperTank {
                tank: "t".into(),
                solids: vec![],
                liquids: vec![(WATER.into(), 1.0)],
            })
            .is_err()
    );
}

#[test]
fn the_bench_stocks_are_what_the_files_say() {
    let lab = copper_wet_lab(1).unwrap();
    let ore = mass(&lab, ORE_PICKED_STOCK);
    assert!((ore - 1.0).abs() < 1e-9);
    let t = chemifacta_core::copper_wet::params::params().unwrap().bench;
    assert!((mass(&lab, WATER) - t.water_kg).abs() < 1e-9);
    let _ = copper_wet::MATERIALS;
}
