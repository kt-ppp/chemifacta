//! ADV1d silicon bench: the electric furnace, the alkali assay, chlorination, rectification and analysis; readings only,
//! element balance across the hood, RT1 times, replay and refusals.

use std::collections::BTreeMap;

use chemifacta_core::element::ElementTable;
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, Operation, StepResult, Unit, Warning,
    electro::ElectroEvaluation,
    silicon::{
        self, CHARCOAL, CHLORINE, COKE, ENERGY_METER, GAS_BURETTE, HEAD_THERMOMETER,
        HYDROGEN_CHLORIDE, LYE, QUARTZ, SAND, SiliconEvaluation, operation_seconds, silicon_lab,
    },
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected = operation_seconds(&op);
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    if let Some(expected) = expected {
        assert!(
            (lab.state().elapsed_s - before - expected).abs() < 1e-6,
            "{op:?}"
        );
    }
    r
}

fn truth(r: &StepResult) -> &SiliconEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::Silicon(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .expect("backend evaluation")
}

fn reading<'a>(r: &'a StepResult, instrument: &str) -> &'a Measurement {
    r.measurements
        .iter()
        .find(|m| m.instrument == instrument)
        .unwrap_or_else(|| panic!("no reading {instrument}: {:?}", r.measurements))
}

fn bench_elements(lab: &Lab) -> BTreeMap<String, f64> {
    let e = ElementTable::builtin().unwrap();
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for lot in lab.state().lots.values() {
        for (k, v) in lot.element_mol(&e).unwrap() {
            *out.entry(k).or_default() += v;
        }
    }
    for cell in lab.state().electro_cells.values() {
        for (k, v) in cell.element_mol(&e).unwrap() {
            *out.entry(k).or_default() += v;
        }
    }
    out
}

fn assert_balanced(
    before: &BTreeMap<String, f64>,
    after: &BTreeMap<String, f64>,
    exchange: &BTreeMap<String, f64>,
) {
    for k in before.keys().chain(after.keys()).chain(exchange.keys()) {
        let b = before.get(k).copied().unwrap_or(0.0);
        let a = after.get(k).copied().unwrap_or(0.0) - exchange.get(k).copied().unwrap_or(0.0);
        assert!(
            (a - b).abs() <= 1e-9 * b.abs().max(a.abs()).max(1e-12),
            "{k}: {b} vs {a}"
        );
    }
}

fn add(total: &mut BTreeMap<String, f64>, r: &StepResult) {
    for (k, v) in truth(r).atmosphere_exchange() {
        *total.entry(k).or_default() += v;
    }
}

fn furnace(lab: &mut Lab) -> StepResult {
    run(
        lab,
        Operation::RunElectricFurnace {
            quartz: QUARTZ.into(),
            quartz_kg: 10.0,
            carbon: COKE.into(),
            carbon_kg: 3.6,
            power_w: 60_000.0,
            duration_s: 3.0 * 3600.0,
            operating_k: 2250.0,
            into: "run1".into(),
        },
    )
}

fn column(feed: &str, into: &str) -> Operation {
    Operation::RectifyChlorosilane {
        feed: feed.into(),
        stages: 15,
        reflux_ratio: 8.0,
        heater_w: 600.0,
        condenser_k: 275.0,
        equilibrate_s: 1800.0,
        head_limits_k: vec![304.2, 306.0],
        max_duration_s: 24.0 * 3600.0,
        into: into.into(),
    }
}

#[test]
fn from_quartz_to_rectified_trichlorosilane_balanced_with_readings_and_replay() {
    let mut lab = silicon_lab(7).unwrap();
    let start = bench_elements(&lab);
    let mut exchange = BTreeMap::new();

    let f = furnace(&mut lab);
    add(&mut exchange, &f);
    let SiliconEvaluation::Furnace { report, .. } = truth(&f) else {
        panic!("furnace truth");
    };
    assert!(report.silicon_mol > 50.0);
    // The energy meter reads in joules; the player calculates the kWh per kg from it and the metal's weight.
    let e = reading(&f, ENERGY_METER);
    assert_eq!(e.unit, Unit::Joule);
    assert!(e.value > 1e8);
    assert!(lab.state().lots.contains_key("run1-metal"));
    assert_balanced(&start, &bench_elements(&lab), &exchange);

    // The assay of a 5 g sample.
    let a = run(
        &mut lab,
        Operation::AssaySilicon {
            sample: "run1-metal".into(),
            sample_kg: 0.005,
            lye: LYE.into(),
            lye_kg: 0.5,
            duration_s: 3600.0,
            temperature_k: 363.15,
            into: "assay1".into(),
        },
    );
    add(&mut exchange, &a);
    assert_eq!(reading(&a, GAS_BURETTE).unit, Unit::CubicMetre);
    assert!(reading(&a, GAS_BURETTE).value > 1e-4);
    assert_balanced(&start, &bench_elements(&lab), &exchange);

    // Chlorinate 0.6 kg of the metal with hydrogen chloride.
    let c = run(
        &mut lab,
        Operation::ChlorinateSilicon {
            sample: "run1-metal".into(),
            sample_kg: 0.6,
            reagent: HYDROGEN_CHLORIDE.into(),
            reagent_kg: 2.4,
            reactor_k: 600.0,
            duration_s: 7200.0,
            trap_k: 273.15,
            into: "crude".into(),
        },
    );
    add(&mut exchange, &c);
    let SiliconEvaluation::Chlorinate { report, .. } = truth(&c) else {
        panic!("chlorination truth");
    };
    assert!(report.trichlorosilane_mol > 5.0 && report.tcs_share > 0.5);
    assert!(lab.state().lots.contains_key("crude"));
    assert!(lab.state().lots.contains_key("crude-residue"));
    assert_balanced(&start, &bench_elements(&lab), &exchange);

    // The analysis takes a sample; the boiling point is that of mostly trichlorosilane.
    let n = run(
        &mut lab,
        Operation::AnalyseChlorosilane {
            lot: "crude".into(),
            sample_kg: 0.01,
        },
    );
    add(&mut exchange, &n);
    let bp = reading(&n, HEAD_THERMOMETER);
    assert!((300.0..315.0).contains(&bp.value), "{}", bp.value);
    assert_balanced(&start, &bench_elements(&lab), &exchange);

    // Rectify.
    let before = lab.state().elapsed_s;
    let d = run(&mut lab, column("crude", "col1"));
    add(&mut exchange, &d);
    assert!(lab.state().elapsed_s > before + 1800.0);
    assert!(!lab.state().lots.contains_key("crude"));
    assert!(
        lab.state().lots.contains_key("col1-cut2") || lab.state().lots.contains_key("col1-cut1")
    );
    assert_balanced(&start, &bench_elements(&lab), &exchange);

    // The player sees no truth.
    assert!(
        d.player_view()
            .measurements
            .iter()
            .all(|m| m.instrument != "truth")
    );

    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(replayed.record(), record);
}

#[test]
fn same_seed_same_readings() {
    let go = || {
        let mut lab = silicon_lab(11).unwrap();
        let f = furnace(&mut lab);
        (f.measurements.clone(), lab.state().clone())
    };
    let (m1, s1) = go();
    let (m2, s2) = go();
    assert_eq!(m1, m2);
    assert_eq!(s1, s2);
}

#[test]
fn silicon_refusals_and_other_benches() {
    let mut lab = silicon_lab(3).unwrap();
    let bad_furnace = |q: &str, c: &str, p: f64, t: f64, k: f64| Operation::RunElectricFurnace {
        quartz: q.into(),
        quartz_kg: 5.0,
        carbon: c.into(),
        carbon_kg: 2.0,
        power_w: p,
        duration_s: t,
        operating_k: k,
        into: "x".into(),
    };
    for op in [
        bad_furnace(QUARTZ, COKE, 1.0, 3600.0, 2100.0),
        bad_furnace(QUARTZ, COKE, 5e5, 3600.0, 2100.0),
        bad_furnace(QUARTZ, COKE, 5e4, 0.0, 2100.0),
        bad_furnace(QUARTZ, COKE, 5e4, 3600.0, 1500.0),
        bad_furnace(QUARTZ, COKE, 5e4, 3600.0, 3000.0),
        // A coke where quartz goes, and lye as carbon.
        bad_furnace(COKE, COKE, 5e4, 3600.0, 2100.0),
        bad_furnace(QUARTZ, LYE, 5e4, 3600.0, 2100.0),
        // More than the stock holds.
        Operation::RunElectricFurnace {
            quartz: SAND.into(),
            quartz_kg: 500.0,
            carbon: CHARCOAL.into(),
            carbon_kg: 2.0,
            power_w: 5e4,
            duration_s: 3600.0,
            operating_k: 2100.0,
            into: "x".into(),
        },
    ] {
        assert!(lab.execute(op.clone()).is_err(), "{op:?}");
    }
    // Nothing was taken by the refusals.
    let e = ElementTable::builtin().unwrap();
    assert!((lab.state().lots[QUARTZ].mass_kg(&e).unwrap() - 60.0).abs() < 1e-9);
    // Chlorine and lye are not metal; the metal is not there yet.
    assert!(
        lab.execute(Operation::ChlorinateSilicon {
            sample: LYE.into(),
            sample_kg: 0.1,
            reagent: CHLORINE.into(),
            reagent_kg: 0.5,
            reactor_k: 600.0,
            duration_s: 3600.0,
            trap_k: 273.15,
            into: "y".into(),
        })
        .is_err()
    );
    assert!(lab.execute(column("nothing", "z")).is_err());
    // Another bench refuses these operations.
    let mut plain = chemifacta_lab::electro::electro_lab(1).unwrap();
    assert!(plain.execute(furnace_op()).is_err());
    let _ = silicon::MODEL_TAG;
}

fn furnace_op() -> Operation {
    Operation::RunElectricFurnace {
        quartz: QUARTZ.into(),
        quartz_kg: 5.0,
        carbon: COKE.into(),
        carbon_kg: 2.0,
        power_w: 5e4,
        duration_s: 3600.0,
        operating_k: 2100.0,
        into: "x".into(),
    }
}
