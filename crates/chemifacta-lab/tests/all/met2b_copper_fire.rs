//! MET2b copper fire-refining bench: charging, blowing, sampling, skimming,
//! poling, casting, assays (readings only), RT1 times, element accounting,
//! replay and refusals.

use std::collections::BTreeMap;

use chemifacta_core::element::ElementTable;
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Warning,
    copper_fire::{
        BLISTER_STOCK, CEMENT_COPPER_STOCK, CHARCOAL_STOCK, CopperFireEvaluation, SAMPLE_COPPER,
        SAMPLE_IRON, SAND_STOCK, WOOD_POLE_STOCK, copper_fire_lab, operation_seconds,
    },
    copper_wet::copper_wet_lab,
    electro::{ElectroEvaluation, ElectroObservation},
};

const T: f64 = 1473.15;
const HOUR: f64 = 3600.0;

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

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

fn reading<'a>(r: &'a StepResult, instrument: &str) -> &'a Measurement {
    r.measurements
        .iter()
        .find(|m| m.instrument == instrument)
        .unwrap_or_else(|| panic!("no reading {instrument}: {:?}", r.measurements))
}

fn truth(r: &StepResult) -> &CopperFireEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::CopperFire(c) => Some(c.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .expect("backend evaluation")
}

/// Elements of everything on the bench.
fn bench_elements(lab: &Lab) -> BTreeMap<String, f64> {
    let e = elements();
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for lot in lab.state().lots.values() {
        for (k, v) in lot.element_mol(&e).unwrap() {
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    for cell in lab.state().electro_cells.values() {
        for (k, v) in cell.element_mol(&e).unwrap() {
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    out
}

/// Run `op`, and check that the bench's elements changed by the operation's
/// own exchange with the air and the flue, no more.
fn run_closed(lab: &mut Lab, op: Operation) -> StepResult {
    let before = bench_elements(lab);
    let r = run(lab, op.clone());
    let exchange = match truth_opt(&r) {
        Some(t) => t.atmosphere_exchange(),
        None => BTreeMap::new(),
    };
    let mut after = bench_elements(lab);
    for (k, v) in &exchange {
        *after.entry(k.clone()).or_insert(0.0) -= v;
    }
    let keys: std::collections::BTreeSet<_> = before.keys().chain(after.keys()).collect();
    for k in keys {
        let (x, y) = (
            before.get(k).copied().unwrap_or(0.0),
            after.get(k).copied().unwrap_or(0.0),
        );
        assert!(
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1e-9),
            "{op:?}: {k}: {x} vs {y}"
        );
    }
    r
}

fn truth_opt(r: &StepResult) -> Option<&CopperFireEvaluation> {
    r.warnings.iter().find_map(|w| match w {
        Warning::Electro(e) => match e.as_ref() {
            ElectroEvaluation::CopperFire(c) => Some(c.as_ref()),
            _ => None,
        },
        _ => None,
    })
}

fn charge(lab: &mut Lab) {
    run_closed(
        lab,
        Operation::ChargeCopperHearth {
            hearth: "hearth".into(),
            stocks: vec![
                (BLISTER_STOCK.into(), 2.0),
                (CEMENT_COPPER_STOCK.into(), 3.0),
                (SAND_STOCK.into(), 0.4),
            ],
            temperature_k: T,
        },
    );
}

#[test]
fn a_whole_heat_from_charge_to_anode_with_replay() {
    let mut lab = copper_fire_lab(11).unwrap();
    charge(&mut lab);
    let seen = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "hearth".into(),
        },
    );
    assert!(seen.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::CopperFireHearth(v)) if v.metal_kg > 4.0
    )));
    // Blow for hours, with a sample of the metal and its assay on the way.
    for _ in 0..3 {
        run_closed(
            &mut lab,
            Operation::BlowCopperHearth {
                hearth: "hearth".into(),
                duration_s: 2.0 * HOUR,
                air: true,
            },
        );
    }
    run_closed(
        &mut lab,
        Operation::SampleCopperHearth {
            hearth: "hearth".into(),
            into: "button".into(),
            kg: 0.02,
        },
    );
    let a = run_closed(
        &mut lab,
        Operation::AssayCopperSample {
            lot: "button".into(),
            sample_kg: 0.01,
        },
    );
    let CopperFireEvaluation::AssaySample { truth: t, .. } = truth(&a) else {
        panic!("assay truth");
    };
    assert!(t.copper > 0.9 && t.oxygen > 0.0);
    let cu = reading(&a, SAMPLE_COPPER);
    assert!((cu.value - t.copper).abs() <= cu.maximum_error);
    let fe = reading(&a, SAMPLE_IRON);
    assert!((fe.value - t.iron).abs() <= fe.maximum_error);
    // The iron is mostly gone from the metal by now.
    assert!(t.iron < 0.005, "iron {}", t.iron);
    let blow = run_closed(
        &mut lab,
        Operation::BlowCopperHearth {
            hearth: "hearth".into(),
            duration_s: HOUR,
            air: true,
        },
    );
    // The player's view of the blow is the thermometer's reading only.
    let seen = blow.player_view();
    assert!(!seen.measurements.is_empty() && seen.observations.is_empty());
    // Skim, pole, cast.
    let sk = run_closed(
        &mut lab,
        Operation::SkimCopperHearth {
            hearth: "hearth".into(),
            slag_into: "slag".into(),
        },
    );
    let CopperFireEvaluation::Skim { slag_kg, .. } = truth(&sk) else {
        panic!("skim truth");
    };
    assert!(*slag_kg > 0.1);
    let slag_assay = run_closed(
        &mut lab,
        Operation::AssayCopperSample {
            lot: "slag".into(),
            sample_kg: 0.02,
        },
    );
    let CopperFireEvaluation::AssaySample { truth: s, .. } = truth(&slag_assay) else {
        panic!("assay truth");
    };
    assert!(s.silicon > 0.01 && s.iron > 0.05, "slag {s:?}");
    for (stock, kg) in [
        (WOOD_POLE_STOCK, 0.5),
        (CHARCOAL_STOCK, 0.2),
        (CHARCOAL_STOCK, 0.2),
    ] {
        run_closed(
            &mut lab,
            Operation::PoleCopperHearth {
                hearth: "hearth".into(),
                stock: stock.into(),
                kg,
            },
        );
    }
    run_closed(
        &mut lab,
        Operation::CastCopperAnode {
            hearth: "hearth".into(),
            anode_into: "anode".into(),
        },
    );
    assert!(!lab.state().electro_cells.contains_key("hearth"));
    let e = elements();
    let anode = &lab.state().lots["anode"];
    assert_eq!(anode.material, chemifacta_core::copper_fire::ANODE);
    assert!(anode.mass_kg(&e).unwrap() > 3.0);

    // Save, load and replay (JSON round trip).
    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(replayed.record(), record);
    let prefix = Lab::replay_prefix(&back, 5).unwrap();
    assert_eq!(prefix.record().steps.len(), 5);
}

#[test]
fn cement_copper_from_the_wet_bench_goes_on_to_the_hearth() {
    use chemifacta_lab::copper_wet::{
        IRON_SHEET_STOCK, OIL_OF_VITRIOL_STOCK, ORE_PICKED_STOCK, WATER,
    };
    // The wet bench's lab is a different mode; the fire bench holds both.
    let mut lab = copper_fire_lab(4).unwrap();
    run_wet(
        &mut lab,
        Operation::ChargeWetCopperTank {
            tank: "leach".into(),
            solids: vec![(ORE_PICKED_STOCK.into(), 0.5)],
            liquids: vec![(WATER.into(), 3.0), (OIL_OF_VITRIOL_STOCK.into(), 0.3)],
        },
    );
    run_wet(
        &mut lab,
        Operation::RunWetCopperTank {
            tank: "leach".into(),
            duration_s: 6.0 * HOUR,
            temperature_k: 323.15,
            aerated: false,
        },
    );
    run_wet(
        &mut lab,
        Operation::SeparateWetCopperTank {
            tank: "leach".into(),
            liquor_into: "pls".into(),
            solids_into: "residue".into(),
            iron_into: None,
        },
    );
    let pls_kg = lab.state().lots["pls"].mass_kg(&elements()).unwrap();
    run_wet(
        &mut lab,
        Operation::ChargeWetCopperTank {
            tank: "cement".into(),
            solids: vec![(IRON_SHEET_STOCK.into(), 0.5)],
            liquids: vec![("pls".into(), pls_kg)],
        },
    );
    run_wet(
        &mut lab,
        Operation::RunWetCopperTank {
            tank: "cement".into(),
            duration_s: 8.0 * HOUR,
            temperature_k: 308.15,
            aerated: false,
        },
    );
    run_wet(
        &mut lab,
        Operation::SeparateWetCopperTank {
            tank: "cement".into(),
            liquor_into: "spent".into(),
            solids_into: "cement-copper".into(),
            iron_into: Some("iron-left".into()),
        },
    );
    let kg = lab.state().lots["cement-copper"]
        .mass_kg(&elements())
        .unwrap();
    let r = run_closed(
        &mut lab,
        Operation::ChargeCopperHearth {
            hearth: "hearth".into(),
            stocks: vec![("cement-copper".into(), kg), (SAND_STOCK.into(), 0.1)],
            temperature_k: T,
        },
    );
    let CopperFireEvaluation::Charge { report, .. } = truth(&r) else {
        panic!("charge truth");
    };
    // The damp cake's chloride and sulphate leave as gas.
    assert!(report.gas_mol.contains_key("HCl") && report.gas_mol.contains_key("SO2"));
}

fn run_wet(lab: &mut Lab, op: Operation) -> StepResult {
    let expected = chemifacta_lab::copper_wet::operation_seconds(&op)
        .or_else(|| chemifacta_lab::electro::operation_seconds(&op));
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    let expected = expected.expect("a duration");
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    r
}

#[test]
fn refusals_leave_the_bench_alone() {
    let mut lab = copper_fire_lab(3).unwrap();
    // No hearth yet.
    assert!(
        lab.execute(Operation::BlowCopperHearth {
            hearth: "hearth".into(),
            duration_s: HOUR,
            air: true,
        })
        .is_err()
    );
    // Wrong temperature, unknown stock, empty charge.
    for bad in [
        Operation::ChargeCopperHearth {
            hearth: "hearth".into(),
            stocks: vec![(BLISTER_STOCK.into(), 1.0)],
            temperature_k: 1000.0,
        },
        Operation::ChargeCopperHearth {
            hearth: "hearth".into(),
            stocks: vec![("nothing".into(), 1.0)],
            temperature_k: T,
        },
        Operation::ChargeCopperHearth {
            hearth: "hearth".into(),
            stocks: vec![],
            temperature_k: T,
        },
    ] {
        let state = lab.state().clone();
        assert!(lab.execute(bad).is_err());
        assert_eq!(lab.state(), &state);
    }
    charge(&mut lab);
    for bad in [
        Operation::BlowCopperHearth {
            hearth: "hearth".into(),
            duration_s: 1.0e9,
            air: true,
        },
        // Slag on the metal: no cast.
        Operation::CastCopperAnode {
            hearth: "hearth".into(),
            anode_into: "anode".into(),
        },
        Operation::PoleCopperHearth {
            hearth: "hearth".into(),
            stock: SAND_STOCK.into(),
            kg: 0.1,
        },
        Operation::SampleCopperHearth {
            hearth: "hearth".into(),
            into: "button".into(),
            kg: 1.0e3,
        },
        Operation::AssayCopperSample {
            lot: SAND_STOCK.into(),
            sample_kg: 1.0,
        },
    ] {
        // A cast right after charging has slag (the sand and the iron's oxide).
        let state = lab.state().clone();
        if lab.execute(bad.clone()).is_ok() {
            // Only the cast of a slag-free metal may succeed; it did not.
            panic!("{bad:?} should be refused");
        }
        assert_eq!(lab.state(), &state, "{bad:?}");
    }
    // The wet bench has no hearth.
    let mut wet = copper_wet_lab(3).unwrap();
    assert!(
        wet.execute(Operation::ChargeCopperHearth {
            hearth: "hearth".into(),
            stocks: vec![("cw-water".into(), 0.1)],
            temperature_k: T,
        })
        .is_err()
    );
}

#[test]
fn the_bench_stocks_are_what_the_files_say() {
    let lab = copper_fire_lab(1).unwrap();
    let e = elements();
    let cement = &lab.state().lots[CEMENT_COPPER_STOCK];
    let el = cement.element_mol(&e).unwrap();
    assert!(el["Cu"] > el["Fe"] && el.contains_key("Si") && el.contains_key("H"));
    assert!(lab.state().lots.contains_key(BLISTER_STOCK));
    assert!(lab.state().lots.contains_key(WOOD_POLE_STOCK));
}
