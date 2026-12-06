//! ELEC4d Bayer bench: liquor, digestion, washing, precipitation, calcination and the two
//! analyses; every element is accounted (the tap's water and the kiln's steam are the
//! exchange), the truth stays in the redacted warnings, and the record replays.

use std::collections::BTreeMap;

use chemifacta_core::{bayer::view::BayerAppearance, element::ElementTable};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning,
    bayer::{
        ASSAY_LIQUOR_CAUSTIC, ASSAY_LIQUOR_RATIO, ASSAY_SOLID_ALUMINA, ASSAY_SOLID_IRON,
        ASSAY_SOLID_SILICA, BAUXITE_STOCK, BayerEvaluation, CAUSTIC_STOCK, SEED_STOCK, WATER_STOCK,
        bayer_lab, operation_seconds,
    },
    electro::{ElectroEvaluation, ElectroObservation},
};

fn truth(r: &StepResult) -> Option<&BayerEvaluation> {
    r.warnings.iter().find_map(|w| match w {
        Warning::Electro(e) => match e.as_ref() {
            ElectroEvaluation::Bayer(c) => Some(c.as_ref()),
            _ => None,
        },
        _ => None,
    })
}

fn elements(lab: &Lab) -> BTreeMap<String, f64> {
    let e = ElementTable::builtin().unwrap();
    let mut out = BTreeMap::new();
    for lot in lab.state().lots.values() {
        for (k, v) in lot.element_mol(&e).unwrap() {
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    out
}

/// Run an operation: the clock moves by its time and the bench's elements change only by
/// what the operation exchanges with the surroundings.
fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let seconds =
        operation_seconds(&op).or_else(|| chemifacta_lab::electro::operation_seconds(&op));
    let (before_s, before) = (lab.state().elapsed_s, elements(lab));
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    if let Some(s) = seconds {
        assert!(
            (lab.state().elapsed_s - before_s - s).abs() < 1e-6,
            "{op:?}"
        );
    }
    let exchange = truth(&r)
        .map(|t| t.atmosphere_exchange())
        .unwrap_or_default();
    let after = elements(lab);
    for k in before.keys().chain(after.keys()).chain(exchange.keys()) {
        let x = before.get(k).copied().unwrap_or(0.0) + exchange.get(k).copied().unwrap_or(0.0);
        let y = after.get(k).copied().unwrap_or(0.0);
        assert!(
            (x - y).abs() <= 1e-8 * x.abs().max(1.0),
            "{op:?} {k}: {x} {y}"
        );
    }
    r
}

fn mass(lab: &Lab, id: &str) -> f64 {
    let e = ElementTable::builtin().unwrap();
    lab.state().lots[id].mass_kg(&e).unwrap()
}

fn read(r: &StepResult, instrument: &str) -> f64 {
    r.measurements
        .iter()
        .find(|m| m.instrument == instrument)
        .unwrap_or_else(|| panic!("no reading {instrument}"))
        .value
}

fn look(lab: &mut Lab, target: &str) -> BayerAppearance {
    let r = run(
        lab,
        Operation::ObserveElectro {
            target: target.into(),
        },
    );
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Electro(ElectroObservation::BayerLot(l)) => Some(l.appearance),
            _ => None,
        })
        .expect("a Bayer lot")
}

fn prepare() -> Operation {
    Operation::PrepareBayerLiquor {
        caustic: CAUSTIC_STOCK.into(),
        caustic_kg: 2.4,
        water: WATER_STOCK.into(),
        water_kg: 3.8,
        into: "liquor".into(),
    }
}

fn digest(ore_kg: f64, liquor_kg: f64) -> Operation {
    Operation::DigestBauxite {
        ore: BAUXITE_STOCK.into(),
        ore_kg,
        liquor: "liquor".into(),
        liquor_kg,
        temperature_k: 418.15,
        duration_s: 5400.0,
        liquor_into: "pregnant".into(),
        residue_into: "residue".into(),
    }
}

#[test]
fn bauxite_goes_to_alumina_and_red_mud_and_replays() {
    let mut lab = bayer_lab(11).unwrap();
    assert_eq!(look(&mut lab, BAUXITE_STOCK), BayerAppearance::Bauxite);
    let ore = run(
        &mut lab,
        Operation::AssayBayerSolid {
            lot: BAUXITE_STOCK.into(),
            sample_kg: 0.01,
        },
    );
    assert!((read(&ore, ASSAY_SOLID_ALUMINA) - 0.53).abs() < 0.03);
    assert!((read(&ore, ASSAY_SOLID_SILICA) - 0.023).abs() < 0.01);
    assert!((read(&ore, ASSAY_SOLID_IRON) - 0.18).abs() < 0.01);
    run(&mut lab, prepare());
    let liquor_kg = mass(&lab, "liquor");
    run(&mut lab, digest(1.5, liquor_kg));
    assert_eq!(look(&mut lab, "residue"), BayerAppearance::RedMud);
    run(
        &mut lab,
        Operation::WashRedMud {
            liquor: "pregnant".into(),
            residue: "residue".into(),
            stages: 3,
            liquor_into: "clear".into(),
            mud_into: "mud".into(),
        },
    );
    let a = run(
        &mut lab,
        Operation::AssayBayerLiquor {
            lot: "clear".into(),
            sample_kg: 0.05,
        },
    );
    assert!(read(&a, ASSAY_LIQUOR_RATIO) > 0.25);
    assert!(read(&a, ASSAY_LIQUOR_CAUSTIC) > 2.0);
    assert!(a.measurements.iter().any(|m| m.unit == Unit::Ratio));
    let clear_kg = mass(&lab, "clear");
    let grown = run(
        &mut lab,
        Operation::PrecipitateHydrate {
            liquor: "clear".into(),
            liquor_kg: clear_kg,
            seed: Some((SEED_STOCK.into(), 0.8)),
            temperature_k: 308.15,
            duration_s: 3.0 * 86_400.0,
            liquor_into: "spent".into(),
            hydrate_into: "hydrate".into(),
        },
    );
    let Some(BayerEvaluation::Precipitate { report, .. }) = truth(&grown) else {
        panic!("precipitation truth");
    };
    assert!(report.precipitated_mol > 0.0, "{report:?}");
    assert!(mass(&lab, "hydrate") > 0.8);
    assert_eq!(look(&mut lab, "hydrate"), BayerAppearance::Hydrate);
    let hydrate_kg = mass(&lab, "hydrate");
    run(
        &mut lab,
        Operation::CalcineHydrate {
            lot: "hydrate".into(),
            lot_kg: hydrate_kg,
            temperature_k: 1373.15,
            duration_s: 3600.0,
            into: "alumina".into(),
        },
    );
    assert!((mass(&lab, "alumina") / hydrate_kg - 0.654).abs() < 0.003);

    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(replayed.record(), record);
    assert_eq!(
        Lab::replay_prefix(&back, 4).unwrap().record().steps.len(),
        4
    );
}

#[test]
fn bayer_refusals() {
    let mut lab = bayer_lab(3).unwrap();
    run(&mut lab, prepare());
    let state = lab.state().clone();
    // Too cold, the same container twice, a sample too large, a liquor with no soda.
    let mut cold = digest(1.0, 2.0);
    if let Operation::DigestBauxite { temperature_k, .. } = &mut cold {
        *temperature_k = 300.0;
    }
    let mut same = digest(1.0, 2.0);
    if let Operation::DigestBauxite { residue_into, .. } = &mut same {
        *residue_into = "pregnant".into();
    }
    for op in [
        cold,
        same,
        Operation::AssayBayerSolid {
            lot: BAUXITE_STOCK.into(),
            sample_kg: 1.0,
        },
        Operation::PrepareBayerLiquor {
            caustic: WATER_STOCK.into(),
            caustic_kg: 1.0,
            water: WATER_STOCK.into(),
            water_kg: 1.0,
            into: "plain".into(),
        },
    ] {
        assert!(lab.execute(op.clone()).is_err(), "{op:?}");
        assert_eq!(lab.state(), &state, "{op:?}");
    }
    // The operations belong to their own bench.
    let mut other = chemifacta_lab::aluminium::aluminium_lab(3).unwrap();
    assert!(other.execute(prepare()).is_err());
}
