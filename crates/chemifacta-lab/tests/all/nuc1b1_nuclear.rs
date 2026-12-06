//! NUC1b.1: the radiation bench through laboratory operations.

use chemifacta_core::nuclear::measure::Setup;
use chemifacta_lab::{
    Bench, Lab, Operation, Unit,
    nuclear::{self, GEIGER_COUNTER, NuclearStock, SEPARATION_S},
};

const DAY: f64 = 86_400.0;

fn run(lab: &mut Lab, op: Operation) -> chemifacta_lab::StepResult {
    lab.execute(op).unwrap()
}

/// Thorium X: separate the thorium by ammonia, count the liquid daily.
fn thorium_x(seed: u64) -> (Lab, Vec<(f64, f64, f64)>) {
    let mut lab = nuclear::nuclear_lab(seed).unwrap();
    run(
        &mut lab,
        Operation::InstallNuclearDetector {
            instrument: GEIGER_COUNTER.into(),
        },
    );
    run(
        &mut lab,
        Operation::ReceiveNuclearSample {
            into: "thorium".into(),
            stock: NuclearStock::Thorium,
            mol: 1e-4,
            age_years: 100.0,
        },
    );
    run(
        &mut lab,
        Operation::SeparateNuclearSample {
            sample: "thorium".into(),
            precipitate: "hydroxide".into(),
            liquid: "thorium-x".into(),
            fractions: vec![("Th".into(), 1.0)],
        },
    );
    let mut points = Vec::new();
    for _ in 0..24 {
        let r = run(
            &mut lab,
            Operation::MeasureNuclearSample {
                instrument: GEIGER_COUNTER.into(),
                sample: "thorium-x".into(),
                setup: Setup::default(),
                seconds: 600.0,
            },
        );
        let m = &r.measurements[0];
        assert_eq!(m.unit, Unit::PerSecond);
        points.push((m.time_s, m.value, m.standard_uncertainty));
        run(
            &mut lab,
            Operation::WaitNuclear {
                seconds: DAY - 600.0,
            },
        );
    }
    (lab, points)
}

#[test]
fn thorium_x_through_operations_replays_and_gives_the_radium_224_half_life() {
    let (lab, points) = thorium_x(1904);
    // The clock: separation, then 24 days of 600 s + wait.
    assert!((lab.state().elapsed_s - (SEPARATION_S + 24.0 * DAY)).abs() < 1e-6);
    // From day 3 on, the player fits the readings with a constant part.
    let t0 = points[0].0;
    let late: Vec<_> = points
        .iter()
        .filter(|p| p.0 - t0 >= 3.0 * DAY - 1.0)
        .map(|p| (p.0 - t0, p.1, p.2))
        .collect();
    let mut lab = lab;
    let r = run(
        &mut lab,
        Operation::FitNuclearHalfLife {
            instrument: GEIGER_COUNTER.into(),
            points: late,
            with_floor: true,
        },
    );
    let fit = &r.measurements[0];
    assert_eq!(fit.unit, Unit::Second);
    let ra224 = 3.6316 * DAY;
    assert!(
        (fit.value / ra224 - 1.0).abs() < 0.05,
        "{} d",
        fit.value / DAY
    );
    // The record replays to the same state and the same bytes.
    let replayed = Lab::replay(&lab.record()).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(
        serde_json::to_string(&replayed.record()).unwrap(),
        serde_json::to_string(&lab.record()).unwrap()
    );
    // Same seed, same record; another seed, other counts.
    let (b, _) = thorium_x(1904);
    let (c, _) = thorium_x(1905);
    let json = |l: &Lab| serde_json::to_string(&l.record()).unwrap();
    let (first, _) = thorium_x(1904);
    assert_eq!(json(&first), json(&b));
    assert_ne!(json(&first), json(&c));
}

#[test]
fn refusals_change_nothing_and_carry_keys() {
    let mut lab = nuclear::nuclear_lab(3).unwrap();
    run(
        &mut lab,
        Operation::ReceiveNuclearSample {
            into: "ore".into(),
            stock: NuclearStock::Uranium,
            mol: 1e-5,
            age_years: 1e7,
        },
    );
    let before = lab.state().clone();
    let measure = |instrument: &str, seconds: f64| Operation::MeasureNuclearSample {
        instrument: instrument.into(),
        sample: "ore".into(),
        setup: Setup::default(),
        seconds,
    };
    for (op, key) in [
        (measure(GEIGER_COUNTER, 60.0), "measure.not_equipped"),
        (
            Operation::ReceiveNuclearSample {
                into: "ore".into(),
                stock: NuclearStock::Uranium,
                mol: 1.0,
                age_years: 0.0,
            },
            "measure.sample_exists",
        ),
        (
            Operation::ReceiveNuclearSample {
                into: "x".into(),
                stock: NuclearStock::Uranium,
                mol: 1.0,
                age_years: -5.0,
            },
            "measure.out_of_range",
        ),
        (
            Operation::SeparateNuclearSample {
                sample: "ore".into(),
                precipitate: "a".into(),
                liquid: "b".into(),
                fractions: vec![("U".into(), 2.0)],
            },
            "nuclear.invalid_amount",
        ),
        (
            Operation::WaitNuclear { seconds: f64::NAN },
            "measure.invalid_parameter",
        ),
        (
            Operation::CalculateNuclearNet {
                instrument: GEIGER_COUNTER.into(),
                gross: 1.0,
                gross_sigma: -1.0,
                background: 0.0,
                background_sigma: 0.0,
            },
            "measure.invalid_parameter",
        ),
    ] {
        let e = lab.execute(op).unwrap_err().to_string();
        assert!(e.contains(key), "{e} vs {key}");
        assert_eq!(lab.state(), &before);
    }
    // A radiation operation on another bench is refused.
    let mut plain = Lab::new(Bench::default(), 1).unwrap();
    assert!(
        plain
            .execute(Operation::WaitNuclear { seconds: 1.0 })
            .is_err()
    );
    // The net of the player's own readings.
    let r = run(
        &mut lab,
        Operation::CalculateNuclearNet {
            instrument: GEIGER_COUNTER.into(),
            gross: 10.0,
            gross_sigma: 0.3,
            background: 2.0,
            background_sigma: 0.4,
        },
    );
    assert_eq!(r.measurements[0].value, 8.0);
    assert!((r.measurements[0].standard_uncertainty - 0.5).abs() < 1e-12);
}

#[test]
fn old_benches_keep_their_bytes() {
    // Without the radiation bench the saved bench has no `nuclear` field.
    let json = serde_json::to_string(&Bench::default()).unwrap();
    assert!(!json.contains("nuclear"));
    let back: Bench = serde_json::from_str(&json).unwrap();
    assert_eq!(back, Bench::default());
    let op = Operation::WaitNuclear { seconds: 1.0 };
    assert_eq!(nuclear::operation_seconds(&op), Some(1.0));
}
