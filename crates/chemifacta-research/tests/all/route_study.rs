//! PH3c: what the notebook says of the routes' steps: only the steps whose
//! operations were run count, the table reads the player's own conditions and
//! weighings, and the names in `data/process/routes.toml` are real ones.

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::routes::RouteBook;
use chemifacta_lab::{
    Calibration, Measurement, Operation, PlayerReport, Unit,
    metallurgy::{self as met, FurnaceAtmosphere, FurnaceHeating, FurnaceSettings},
    provisions::{ProvisionStep, provisions_lab},
};
use chemifacta_research::{
    GameDateTime, Notebook, NotebookRecord, NotebookStep, PlayerOperation, RecordId,
    RecordMetadata, route_study::route_studies,
};

fn metadata(id: u64, day: u64, purpose: &str, notes: &str) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day,
            second_of_day: 0,
        },
        purpose: purpose.into(),
        method: "PH3c".into(),
        aliquot: "PH3c".into(),
        conditions: BTreeMap::new(),
        notes: notes.into(),
    }
}

fn notebook(records: Vec<NotebookRecord>) -> Notebook {
    let mut out = Notebook::default();
    for record in records {
        out.insert_record(record).unwrap();
    }
    out
}

fn experimented(notebook: &Notebook) -> BTreeSet<String> {
    route_studies(notebook, RouteBook::bundled())
        .progress()
        .experimented
}

fn keys(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// Runs `ops` on `lab` and returns the player's side of each step.
fn run(lab: &mut chemifacta_lab::Lab, ops: Vec<Operation>) -> Vec<NotebookStep> {
    let done = lab.record().steps.len();
    for op in ops {
        lab.execute(op.clone())
            .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    }
    lab.record().steps[done..]
        .iter()
        .map(|s| NotebookStep {
            operation: PlayerOperation::from(&s.operation),
            report: s.result.player_view(),
        })
        .collect()
}

fn s(x: &str) -> String {
    x.into()
}

fn cure(liquid: &str, liquid_kg: f64, salt_kg: f64, into: &str) -> Operation {
    Operation::Provision(ProvisionStep::Cure {
        food: s("pv-meat"),
        food_kg: 5.0,
        salt: s("pv-common-salt"),
        salt_kg,
        liquid: s(liquid),
        liquid_kg,
        thickness_m: 0.05,
        temperature_k: 283.15,
        days: 30.0,
        into: s(into),
    })
}

#[test]
fn an_empty_notebook_has_tried_nothing() {
    let studies = route_studies(&Notebook::default(), RouteBook::bundled());
    assert_eq!(studies.steps.len(), RouteBook::bundled().steps.len());
    assert!(
        studies
            .steps
            .values()
            .all(|s| !s.experimented && !s.piloted && s.best.is_none())
    );
}

#[test]
fn a_salt_cure_is_the_salted_step_and_not_the_pickled_one() {
    let mut lab = provisions_lab(1).unwrap();
    let steps = run(&mut lab, vec![cure("", 0.0, 2.0, "salted")]);
    let record = NotebookRecord::from_player_steps(metadata(1, 1, "", ""), steps).unwrap();
    let book = notebook(vec![record]);
    assert_eq!(experimented(&book), keys(&["preserve_salt"]));
    let studies = route_studies(&book, RouteBook::bundled());
    let best = studies.steps["preserve_salt"].best.unwrap();
    assert_eq!(best.record, RecordId(1));
    assert_eq!(best.temperature_k, Some(283.15));
    assert_eq!(best.ratio, Some(0.4));
    // Nothing was weighed or assayed: those stay 「？」.
    assert_eq!(
        (best.yield_fraction, best.yield_per_kg, best.purity),
        (None, None, None)
    );
    assert!(studies.steps["preserve_vinegar"].best.is_none());
}

fn measurement(unit: Unit, value: f64, time_s: f64) -> Measurement {
    Measurement {
        vessel: "met-beaker".into(),
        instrument: "met-balance".into(),
        time_s,
        value,
        unit,
        resolution: 1e-6,
        standard_uncertainty: 1e-6,
        maximum_error: 2e-6,
        calibration: Calibration::Calibrated,
    }
}

/// An assay of `sample` as two steps of a record: the digestion that names it
/// and the fraction the player calculated from the weighings.
fn assay(sample: &str, fraction: f64, time_s: f64) -> [NotebookStep; 2] {
    let report = |measurements| PlayerReport {
        time_s,
        measurements,
        observations: Vec::new(),
        indicator: None,
        notices: Vec::new(),
    };
    [
        NotebookStep {
            operation: PlayerOperation::DigestInAcid {
                sample: sample.into(),
                acid: met::ACID.into(),
                beaker: met::BEAKER.into(),
                acid_m3: 2e-5,
                seconds: 600.0,
            },
            report: report(Vec::new()),
        },
        NotebookStep {
            operation: PlayerOperation::CalculateIronFraction {
                balance: met::BALANCE.into(),
                residue_kg: 0.001,
                sample_kg: 0.001,
            },
            report: report(vec![measurement(Unit::Fraction, fraction, time_s)]),
        },
    ]
}

fn firing() -> Vec<NotebookStep> {
    let mut lab = met::metallurgy_panel_lab(1).unwrap();
    run(
        &mut lab,
        vec![
            Operation::SampleLot {
                from: met::ORE.into(),
                to: "met-sample-1".into(),
                mass_kg: 0.002,
            },
            Operation::SampleLot {
                from: met::CHARCOAL.into(),
                to: "met-pack-2".into(),
                mass_kg: 0.01,
            },
            Operation::WeighLot {
                lot: "met-sample-1".into(),
                instrument: met::BALANCE.into(),
            },
            Operation::FireCrucible {
                charge: "met-sample-1".into(),
                pack: Some("met-pack-2".into()),
                product: "met-product-3".into(),
                pack_residue: Some("met-residue-3".into()),
                settings: FurnaceSettings {
                    heating: FurnaceHeating::Temperature { kelvin: 1273.15 },
                    atmosphere: FurnaceAtmosphere::Charcoal,
                    hold_s: 3600.0,
                },
                flux: None,
            },
            Operation::WeighLot {
                lot: "met-product-3".into(),
                instrument: met::BALANCE.into(),
            },
        ],
    )
}

#[test]
fn a_crucible_firing_of_ore_fills_the_iron_steps_from_the_weighings() {
    let iron = keys(&["iron_smelt_charcoal", "iron_smelt_coke", "iron_smelt_hot"]);
    let best = |steps: Vec<NotebookStep>| {
        let record = NotebookRecord::from_player_steps(metadata(1, 1, "", ""), steps).unwrap();
        let book = notebook(vec![record]);
        assert_eq!(experimented(&book), iron);
        route_studies(&book, RouteBook::bundled()).steps["iron_smelt_charcoal"]
            .best
            .unwrap()
    };
    let plain = best(firing());
    assert_eq!(plain.temperature_k, Some(1273.15));
    let per_kg = plain.yield_per_kg.unwrap();
    assert!(per_kg > 0.2 && per_kg < 1.0, "{per_kg}");
    assert_eq!(plain.purity, None);
    // An assay of the ore is not the purity of the metal made from it.
    let mut ore = firing();
    let end = ore.last().unwrap().report.time_s;
    ore.extend(assay("met-ore", 0.28, end));
    assert_eq!(best(ore).purity, None);
    let mut metal = firing();
    metal.extend(assay("met-product-3", 0.93, end));
    assert_eq!(best(metal).purity, Some(0.93));
}

/// The facility screen's process record: no steps, the calculation in notes.
#[test]
fn a_pilot_process_record_confirms_the_saltworks_step() {
    let notes = r#"計算
{"balances":{"closes":true},"metrics":{"purity":0.97,"recovery":0.8}}"#;
    let record = |id, purpose| {
        NotebookRecord::from_player_steps(metadata(id, id, purpose, notes), vec![]).unwrap()
    };
    let lab_scale = route_studies(&notebook(vec![record(1, "工程 LAB")]), RouteBook::bundled());
    assert!(!lab_scale.steps["salt_evaporate"].piloted);
    let pilot = route_studies(
        &notebook(vec![record(1, "工程 PILOT")]),
        RouteBook::bundled(),
    );
    let step = &pilot.steps["salt_evaporate"];
    assert!(step.piloted && !step.experimented);
    let best = step.best.unwrap();
    assert_eq!((best.purity, best.yield_fraction), (Some(0.97), Some(0.8)));
}

/// The named blocks `    Name {` of an enum's source.
fn variant<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let at = source.find(&format!("\n    {name} {{"))?;
    let rest = &source[at + 1..];
    Some(&rest[..rest.find("\n    }").unwrap_or(rest.len())])
}

#[test]
fn every_operation_and_field_of_the_routes_exists() {
    let operations = include_str!("../../src/operation.rs");
    let provisions = include_str!("../../../chemifacta-lab/src/provisions.rs");
    let panel = include_str!("../../../chemifacta-godot/src/metallurgy_session.rs");
    let lab = [
        include_str!("../../../chemifacta-lab/src/metallurgy.rs"),
        include_str!("../../../chemifacta-lab/src/lead.rs"),
        provisions,
    ]
    .concat();
    let find = |op: &str| match op.strip_prefix("Provision.") {
        Some(name) => variant(provisions, name),
        None => variant(operations, op),
    };
    for step in &RouteBook::bundled().steps {
        let mut blocks = Vec::new();
        for op in step
            .bench
            .iter()
            .map(|b| b.op.as_str())
            .chain(step.pilot.iter().map(String::as_str))
        {
            blocks.push(find(op).unwrap_or_else(|| panic!("{}: no operation {op}", step.key)));
        }
        for wanted in &step.bench {
            let block = find(&wanted.op).unwrap();
            for field in wanted.field.iter().chain(&wanted.positive) {
                assert!(
                    block.contains(&format!("{field}:")),
                    "{}: no field {field} in {}",
                    step.key,
                    wanted.op
                );
            }
            // A lot named by prefix is a stock the lab really has, or a
            // product the panel names `met-<tag>-<n>`.
            for prefix in &wanted.from {
                let tagged = prefix
                    .strip_prefix("met-")
                    .and_then(|rest| rest.strip_suffix('-'))
                    .is_some_and(|tag| panel.contains(&format!("\"{tag}\"")));
                assert!(
                    tagged || lab.contains(&format!("\"{prefix}")),
                    "{}: no stock {prefix}",
                    step.key
                );
            }
        }
        let measure = &step.measure;
        for path in measure
            .temperature
            .iter()
            .chain(measure.ratio.iter().flatten())
            .chain(&measure.product)
            .chain(&measure.feed_kg)
            .chain(&measure.feed_lot)
        {
            let field = path.split('.').next().unwrap();
            assert!(
                blocks.iter().any(|b| b.contains(&format!("{field}:"))),
                "{}: no field {field}",
                step.key
            );
        }
        for op in measure.yield_ops.iter().chain(&measure.purity_ops) {
            assert!(find(op).is_some(), "{}: no operation {op}", step.key);
        }
    }
}
