//! POLY1b: the rubber bench (latex, milling, measured cures, the sulphur
//! determination and trials), its clock, conservation (checked by the bench
//! on every step), the player's view, replay and refusals.

use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning, organic,
    rubber::{
        self, ACID, LATEX, RubberEvaluation, SULPHUR, SULPHUR_ASSAY, operation_seconds,
        refusal_code,
    },
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(lab.state(), &op).expect("a rubber operation");
    let r = lab.execute(op).unwrap();
    assert!(
        (lab.state().elapsed_s - before - expected).abs() < 1e-6,
        "{expected}"
    );
    r
}

fn reading(r: &StepResult, vessel: &str, unit: Unit) -> f64 {
    r.measurements
        .iter()
        .find(|m| m.vessel == vessel && m.unit == unit)
        .unwrap_or_else(|| panic!("no {unit:?} reading of {vessel}"))
        .value
}

fn seen(r: &StepResult) -> (String, String) {
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Rubber(x) => Some((x.trial.clone(), x.code.clone())),
            _ => None,
        })
        .unwrap()
}

fn coagulate() -> Operation {
    Operation::CoagulateLatex {
        latex: LATEX.into(),
        latex_kg: 1.0,
        acid: ACID.into(),
        acid_kg: 0.005,
        rubber_to: "raw".into(),
        serum_to: "serum".into(),
    }
}

fn mill(rubber_kg: f64, parts: f64, to: &str) -> Operation {
    Operation::MillSulphur {
        rubber: "raw".into(),
        rubber_kg,
        sulphur: SULPHUR.into(),
        sulphur_kg: rubber_kg * parts / 100.0,
        to: to.into(),
    }
}

fn cure(mix: &str, celsius: f64, minutes: f64) -> Operation {
    Operation::CureRubber {
        mix: mix.into(),
        temperature_k: celsius + 273.15,
        minutes,
    }
}

fn pour(from: &str, to: &str, mass_kg: f64) -> Operation {
    Operation::PourRubber {
        from: from.into(),
        to: to.into(),
        mass_kg,
    }
}

fn assay(lot: &str, extract_to: &str) -> Operation {
    Operation::AssayCombinedSulphur {
        lot: lot.into(),
        sample_kg: 0.001,
        extract_to: extract_to.into(),
    }
}

fn swell(lot: &str) -> Operation {
    Operation::SwellRubber { lot: lot.into() }
}

fn stretch(lot: &str) -> Operation {
    Operation::StretchRubber { lot: lot.into() }
}

fn look(lot: &str) -> Operation {
    Operation::ObserveRubber { lot: lot.into() }
}

/// Latex to a soft cured strip and a piece of hard rubber.
fn full_run() -> (Lab, Vec<StepResult>) {
    let mut lab = rubber::rubber_lab(31).unwrap();
    let ops = vec![
        look(LATEX),
        coagulate(),
        stretch("raw"),
        swell("raw"),
        mill(0.2, 10.0, "mix"),
        pour("mix", "strip", 0.05),
        cure("strip", 135.0, 90.0),
        look("strip"),
        stretch("strip"),
        swell("strip"),
        assay("strip", "extract"),
        mill(0.1, 50.0, "hard-mix"),
        cure("hard-mix", 138.0, 720.0),
        look("hard-mix"),
        stretch("hard-mix"),
        swell("hard-mix"),
        assay("hard-mix", "hard-extract"),
        Operation::WeighRubber {
            lot: "extract".into(),
        },
    ];
    let out = ops.into_iter().map(|op| run(&mut lab, op)).collect();
    (lab, out)
}

#[test]
fn a_few_days_at_the_rubber_bench() {
    let (lab, out) = full_run();
    assert_eq!(seen(&out[0]), ("look".into(), "latex".into()));
    let raw = reading(&out[1], "raw", Unit::Kilogram);
    assert!((raw - 0.4328).abs() < 1e-4, "{raw}");
    assert_eq!(seen(&out[2]).1, "plastic_tacky");
    assert_eq!(seen(&out[3]).1, "swells_and_dissolves");
    // The digester's thermometer, to a tenth of a degree.
    let celsius = reading(&out[6], "strip", Unit::Kelvin) - 273.15;
    assert!((celsius - 135.0).abs() <= 0.2, "{celsius}");
    assert_eq!(seen(&out[7]).1, "soft_rubber");
    assert_eq!(seen(&out[8]), ("stretch".into(), "elastic".into()));
    assert_eq!(
        seen(&out[9]),
        ("swelling".into(), "swells_undissolved".into())
    );
    // The determination, read to a few hundredths of a percent.
    let soft = 100.0 * reading(&out[10], "strip", Unit::Fraction);
    assert!((soft - 2.20).abs() <= 0.06, "{soft}");
    assert_eq!(seen(&out[13]).1, "ebonite");
    assert_eq!(seen(&out[14]).1, "hard");
    assert_eq!(seen(&out[15]).1, "hardly_swells");
    let hard = 100.0 * reading(&out[16], "hard-mix", Unit::Fraction);
    assert!(hard > 29.0 && hard < 34.0, "{hard}");
    assert!(
        out[10]
            .measurements
            .iter()
            .any(|m| m.instrument == SULPHUR_ASSAY)
    );
    assert!(out[6].warnings.iter().any(|w| matches!(
        w,
        Warning::Rubber(e) if matches!(**e, RubberEvaluation::Cure { combined_percent, .. } if combined_percent == 2.36)
    )));
    // Everything has a home: the strip lost its gram, the extract stays.
    let state = lab.state();
    for id in ["raw", "serum", "mix", "strip", "extract", "hard-mix"] {
        assert!(state.organic_lots.contains_key(id), "{id}");
    }
    assert!(!state.organic_lots.contains_key(LATEX));
    // A cure of four hours and a half takes its minutes and the setting up.
    assert!((out[6].time_s - out[5].time_s - (90.0 * 60.0 + 900.0)).abs() < 1e-6);
}

#[test]
fn the_player_sees_no_composition() {
    let (_, out) = full_run();
    for r in &out {
        let seen = serde_json::to_string(&r.player_view()).unwrap();
        for secret in [
            "latex_albumen",
            "latex_resin",
            "polymer.",
            "unit.",
            "combined_percent",
            "atmosphere",
            "Rubber(",
        ] {
            assert!(!seen.contains(secret), "{secret} in {seen}");
        }
    }
}

#[test]
fn the_record_replays_exactly_through_json() {
    let (lab, _) = full_run();
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&json).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    let half = Lab::replay_prefix(&back, 7).unwrap();
    assert_eq!(half.record().steps.len(), 7);
    // Same seed and operations, same records.
    let (again, _) = full_run();
    assert_eq!(serde_json::to_string(&again.record()).unwrap(), json);
    // A change of the tables or settings does not pass silently.
    let mut changed = back.clone();
    assert!(
        changed
            .manifest
            .models
            .iter()
            .any(|m| m.starts_with("POLY1b-data-fnv1a64:"))
    );
    changed.manifest.models.last_mut().unwrap().push('0');
    assert!(Lab::replay(&changed).is_err());
}

#[test]
fn a_refused_operation_leaves_the_bench_as_it_was() {
    let start = || {
        let mut lab = rubber::rubber_lab(5).unwrap();
        // Keep some latex back so it can be refused as a piece of rubber.
        let mut op = coagulate();
        if let Operation::CoagulateLatex { latex_kg, .. } = &mut op {
            *latex_kg = 0.9;
        }
        run(&mut lab, op);
        run(&mut lab, mill(0.1, 10.0, "mix"));
        lab
    };
    let mut lab = start();
    let before = lab.state().clone();
    let steps = lab.record().steps.len();
    let refusals: Vec<(Operation, &str)> = vec![
        (cure("raw", 135.0, 90.0), "not_mix"),
        (cure("mix", 150.0, 90.0), "temperature_unmeasured"),
        (cure("mix", 135.0, 100.0), "time_unmeasured"),
        (cure("mix", 135.0, 300.0), "source_conflict"),
        (mill(0.1, 10.0, "mix"), "container_busy"),
        (mill(0.1, 10.0, "raw"), "container_busy"),
        (pour("mix", "raw", 0.01), "mix_rubber"),
        (pour("raw", SULPHUR, 0.01), "mix_rubber"),
        (pour("mix", "mix", 0.01), "same_container"),
        (pour("mix", "piece", 1.0), "short"),
        (assay(SULPHUR, "x"), "not_rubber"),
        (
            Operation::AssayCombinedSulphur {
                lot: "mix".into(),
                sample_kg: 0.01,
                extract_to: "x".into(),
            },
            "sample_range",
        ),
        (
            Operation::CoagulateLatex {
                latex: "serum".into(),
                latex_kg: 0.1,
                acid: ACID.into(),
                acid_kg: 0.0005,
                rubber_to: "r2".into(),
                serum_to: "s2".into(),
            },
            "not_latex",
        ),
        (swell("serum"), "not_rubber"),
        (stretch(LATEX), "not_rubber"),
        (assay(LATEX, "x"), "not_rubber"),
        (stretch(ACID), "not_rubber"),
    ];
    for (op, expected) in refusals {
        assert_eq!(operation_seconds(lab.state(), &op), None, "{expected}");
        let error = lab.execute(op).unwrap_err();
        assert_eq!(refusal_code(&error), Some(expected), "{error}");
        assert_eq!(lab.state(), &before, "{expected}");
        assert_eq!(lab.record().steps.len(), steps, "{expected}");
    }
    // The random stream is untouched too: the next reading (of an uncured
    // mix, which holds no combined sulphur) matches a bench that met no
    // refusal.
    let mut clean = start();
    let read = run(&mut lab, assay("mix", "e"));
    assert_eq!(read, run(&mut clean, assay("mix", "e")));
    assert!(reading(&read, "mix", Unit::Fraction).abs() <= 6e-4);
}

#[test]
fn liquids_pour_back_together_and_other_benches_refuse_rubber() {
    let mut lab = rubber::rubber_lab(9).unwrap();
    run(&mut lab, pour(LATEX, "cup", 0.2));
    run(&mut lab, pour("cup", LATEX, 0.05));
    let latex: f64 = ["cup", LATEX]
        .iter()
        .map(|id| {
            let r = run(&mut lab, Operation::WeighRubber { lot: (*id).into() });
            reading(&r, id, Unit::Kilogram)
        })
        .sum();
    assert!((latex - 1.0).abs() < 1e-4, "{latex}");
    let mut other = organic::organic_lab(1).unwrap();
    assert!(other.execute(look("organic-ethanol")).is_err());
    assert!(other.record().steps.is_empty());
}
