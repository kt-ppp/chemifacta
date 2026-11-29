//! ORG1c: the organic bench (retort tar into cuts, the ethanol-water still
//! and its calibration), its clock, conservation (checked by the bench on
//! every step), the player's view, replay and old records.

use chemifacta_core::{
    element::ElementTable,
    ledger::Ledger,
    metallurgy::{
        carbonization,
        lot::Lot,
        retort::{self, RetortSettings},
    },
    organic_still::{
        binary::{self, BinaryStillSettings, RefluxSettings, StillKind},
        data, tar,
        tar::TarStillSettings,
        view::AppearanceKind,
    },
};
use chemifacta_lab::{
    Bench, ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning,
    organic::{self, OrganicEvaluation, operation_seconds},
    soap,
};

const ATM: f64 = 101_325.0;

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn ledger() -> Ledger {
    Ledger::builtin().unwrap()
}

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let before = lab.state().elapsed_s;
    let expected = match op {
        // Weighing is the metallurgy bench's operation (no time).
        Operation::WeighLot { .. } => 0.0,
        _ => operation_seconds(lab.state(), &op).expect("an organic operation"),
    };
    let r = lab.execute(op).unwrap();
    assert!(
        (lab.state().elapsed_s - before - expected).abs() < 1e-6,
        "{expected}"
    );
    r
}

fn evaluation(r: &StepResult) -> &OrganicEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Organic(e) => Some(&**e),
            _ => None,
        })
        .unwrap()
}

fn reading(r: &StepResult, vessel: &str, instrument: &str) -> f64 {
    r.measurements
        .iter()
        .find(|m| m.vessel == vessel && m.instrument == instrument)
        .unwrap_or_else(|| panic!("no {instrument} reading of {vessel}: {:?}", r.measurements))
        .value
}

fn mass(lab: &Lab, id: &str) -> f64 {
    match lab.state().organic_lots.get(id) {
        Some(lot) => lot.mass_kg(&ledger(), &elements()).unwrap(),
        None => lab.state().lots[id].mass_kg(&elements()).unwrap(),
    }
}

fn strength(lab: &Lab, id: &str) -> f64 {
    binary::spirit_of(&lab.state().organic_lots[id], &ledger(), &elements())
        .unwrap()
        .strength()
}

fn cuts(celsius: &[f64]) -> Vec<f64> {
    celsius.iter().map(|t| t + 273.15).collect()
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| (*s).to_owned()).collect()
}

fn tar_op(kg: f64, receivers: &[&str], celsius: &[f64], residue: &str) -> Operation {
    Operation::DistillCoalTar {
        source: organic::TAR.into(),
        charge_kg: kg,
        receivers: ids(receivers),
        residue: residue.into(),
        settings: TarStillSettings {
            still: StillKind::SimpleRetort,
            cut_temperatures_k: cuts(celsius),
            pressure_pa: ATM,
        },
    }
}

fn spirit_op(
    charge: &str,
    still: StillKind,
    receivers: &[&str],
    celsius: &[f64],
    residue: &str,
) -> Operation {
    Operation::DistillSpirit {
        charge: charge.into(),
        receivers: ids(receivers),
        residue: residue.into(),
        settings: BinaryStillSettings {
            still,
            cut_temperatures_k: cuts(celsius),
            pressure_pa: ATM,
        },
    }
}

fn pour(from: &str, to: &str, kg: f64) -> Operation {
    Operation::PourOrganic {
        from: from.into(),
        to: to.into(),
        mass_kg: kg,
    }
}

/// The whole day: tar into its cuts, a 5 % wash, the column's calibration
/// by a total-reflux sample, and the wash distilled.
fn full_run() -> (Lab, Vec<StepResult>) {
    let mut lab = organic::organic_lab(7).unwrap();
    let mut out = Vec::new();
    for op in [
        Operation::ObserveOrganic {
            lot: organic::TAR.into(),
        },
        tar_op(
            1.5,
            &["light", "middle", "heavy", "anthracene"],
            &[170.0, 230.0, 270.0, 360.0],
            "pitch",
        ),
        Operation::WeighLot {
            lot: "pitch".into(),
            instrument: organic::BALANCE.into(),
        },
        Operation::ObserveOrganic {
            lot: "light".into(),
        },
        Operation::ObserveOrganic {
            lot: "anthracene".into(),
        },
        pour(organic::ETHANOL, "wash", 0.05),
        pour(organic::WATER, "wash", 0.95),
        Operation::MeasureSpiritStrength { lot: "wash".into() },
        Operation::SampleAtTotalReflux {
            charge: "wash".into(),
            sample: "head".into(),
            settings: RefluxSettings {
                still: StillKind::FractionatingColumn,
                sample_kg: 0.01,
                reflux_s: 1800.0,
                pressure_pa: ATM,
            },
        },
        Operation::MeasureSpiritStrength { lot: "head".into() },
    ] {
        out.push(run(&mut lab, op));
    }
    let pot = reading(&out[7], "wash", organic::STRENGTH);
    let head = reading(&out[9], "head", organic::STRENGTH);
    out.push(run(
        &mut lab,
        Operation::CalculateStillStages {
            pot_fraction: pot,
            distillate_fraction: head,
        },
    ));
    out.push(run(
        &mut lab,
        spirit_op(
            "wash",
            StillKind::FractionatingColumn,
            &["spirit-1", "spirit-2"],
            &[82.0, 95.0],
            "spent-wash",
        ),
    ));
    (lab, out)
}

#[test]
fn a_day_at_the_organic_bench() {
    let start = organic::standard_bench().unwrap();
    assert!(tar::tar_mass_kg(&start.lots[organic::TAR]) > 1.5);
    let (lab, out) = full_run();

    // The tar vessel keeps the pilot's gas-side light oil, loss and the tar
    // not charged.
    assert!(
        (tar::tar_mass_kg(&lab.state().lots[organic::TAR])
            - (tar::tar_mass_kg(&start.lots[organic::TAR]) - 1.5))
            .abs()
            < 1e-9
    );
    for id in ["light", "middle", "heavy", "anthracene", "pitch"] {
        assert!(lab.state().organic_lots.contains_key(id), "{id}");
        // Nothing was taken from these products after they were weighed.
        let read = reading(&out[1], id, organic::BALANCE);
        assert!((read - mass(&lab, id)).abs() < 5e-5, "{id}");
    }
    assert!(lab.state().organic_lots.contains_key(organic::HOLDUP));
    let kinds: Vec<_> = [0, 3, 4]
        .iter()
        .map(|&i| match &out[i].observations[0].kind {
            ObservationKind::Organic(v) => v.appearance,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            AppearanceKind::BlackTar,
            AppearanceKind::TarOil,
            AppearanceKind::GreenOil
        ]
    );

    // The wash is 5 %: the hydrometer reads its gravity, the strength is
    // worked out from the reading, and the calibration finds the column near
    // 3 stages.
    let gravity = reading(&out[7], "wash", organic::HYDROMETER);
    assert!((gravity - 0.99120).abs() < 0.001, "{gravity}");
    let pot = reading(&out[7], "wash", organic::STRENGTH);
    assert!((pot - 0.05).abs() < 0.003, "{pot}");
    let stages = out[10]
        .measurements
        .iter()
        .find(|m| m.instrument == organic::STAGES)
        .unwrap();
    assert_eq!(stages.unit, Unit::TheoreticalStages);
    let truth = StillKind::FractionatingColumn.stages().unwrap();
    assert!(
        (stages.value - truth).abs() <= stages.maximum_error + 0.2,
        "{stages:?}"
    );
    assert!(stages.standard_uncertainty > 0.0);

    // The run: the head thermometer at the first drop and two spirits,
    // the first stronger.
    let first_drop = reading(&out[11], "spirit-1", organic::THERMOMETER);
    assert!((first_drop - 353.0).abs() < 1.5, "{first_drop}");
    assert!(strength(&lab, "spirit-1") > strength(&lab, "spirit-2"));
    assert!(strength(&lab, "spirit-1") > 0.7);
    assert!(!lab.state().organic_lots.contains_key("wash"));

    // The player never sees compositions or backend results.
    for r in &out {
        let seen = serde_json::to_string(&r.player_view()).unwrap();
        for secret in [
            "substance.",
            "species.",
            "C6H6",
            "unidentified",
            "Organic(",
            "atmosphere",
        ] {
            assert!(!seen.contains(secret), "{secret} in {seen}");
        }
    }
    // The backend truth keeps them.
    assert!(matches!(
        evaluation(&out[1]),
        OrganicEvaluation::CoalTar { .. }
    ));
    assert!(matches!(
        evaluation(&out[11]),
        OrganicEvaluation::Spirit { .. }
    ));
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
    let half = Lab::replay_prefix(&back, 6).unwrap();
    assert_eq!(half.record().steps.len(), 6);
    // Same seed and operations, same records.
    let (again, _) = full_run();
    assert_eq!(serde_json::to_string(&again.record()).unwrap(), json);
    // A record saved before ORG1c's ledger pack (another content hash) is
    // read and replayed.
    let old = json.replace(
        "\"content_hash\":\"fnv1a64:",
        "\"content_hash\":\"fnv1a64:0",
    );
    assert_ne!(old, json);
    let old: ExperimentRecord = serde_json::from_str(&old).unwrap();
    assert_eq!(Lab::replay(&old).unwrap().state(), lab.state());
}

#[test]
fn other_benches_keep_their_records_without_organic_lots() {
    let soap = soap::soap_lab(1).unwrap();
    let json = serde_json::to_string(&soap.record()).unwrap();
    assert!(!json.contains("organic_lots"));
    // A bench saved before ORG1c has no organic lots field.
    let bench: Bench =
        serde_json::from_str(&serde_json::to_string(&Bench::default()).unwrap()).unwrap();
    assert!(bench.organic_lots.is_empty());
    // Organic operations are refused elsewhere.
    let mut soap = soap::soap_lab(1).unwrap();
    assert!(
        soap.execute(Operation::ObserveOrganic {
            lot: soap::TALLOW.into()
        })
        .is_err()
    );
}

#[test]
fn a_tar_received_from_another_retort_can_be_distilled() {
    let e = elements();
    let entry = carbonization::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|x| x.sample == "usbm-b510-398")
        .unwrap();
    let coal = Lot::coal(&entry.analysis(), 45.0, &e).unwrap();
    let program = RetortSettings {
        heating_rate_k_per_min: carbonization::rate_for(1173.15, 120.0),
        final_temperature_k: 1173.15,
        hold_minutes: 360.0,
        pressure_pa: ATM,
    };
    let tar_lot = retort::carbonize(&coal, &program, &e).unwrap().tar_and_loss;
    let mut lab = organic::organic_lab(3).unwrap();
    lab.execute(Operation::ReceiveLot {
        to: "my-tar".into(),
        lot: tar_lot.clone(),
    })
    .unwrap();
    let mut op = tar_op(2.0, &["a"], &[230.0], "left");
    if let Operation::DistillCoalTar { source, .. } = &mut op {
        *source = "my-tar".into();
    }
    let r = run(&mut lab, op);
    // One receiver joins the light and middle oils.
    assert!(
        lab.state().organic_lots["a"]
            .material
            .ends_with("distillate_cut")
    );
    assert!(
        lab.state().organic_lots["left"]
            .material
            .ends_with("still_residue")
    );
    assert!(reading(&r, "a", organic::BALANCE) > 0.2);
    let replayed = Lab::replay(&lab.record()).unwrap();
    assert_eq!(replayed.state(), lab.state());
}

#[test]
fn refusals_leave_the_bench_unchanged() {
    let mut lab = organic::organic_lab(11).unwrap();
    lab.execute(pour(organic::ETHANOL, "flask", 0.2)).unwrap();
    lab.execute(pour(organic::WATER, "flask", 0.8)).unwrap();
    lab.execute(tar_op(0.5, &["light"], &[170.0], "rest"))
        .unwrap();
    let before = lab.state().clone();
    let records = lab.record().steps.len();
    let refused = [
        // Not a measured tar boundary, a vessel without coal tar, too much.
        tar_op(0.5, &["x"], &[200.0], "y"),
        tar_op(50.0, &["x"], &[170.0], "y"),
        {
            let mut op = tar_op(0.1, &["x"], &[170.0], "y");
            if let Operation::DistillCoalTar { source, .. } = &mut op {
                *source = "light".into();
            }
            op
        },
        // One receiver for each cut; receivers empty and different.
        tar_op(0.5, &["x"], &[170.0, 230.0], "y"),
        tar_op(0.5, &["light"], &[170.0], "y"),
        tar_op(0.5, &["x"], &[170.0], "x"),
        tar_op(0.5, &["x"], &[170.0], organic::HOLDUP),
        // The still's data are ethanol and water at atmospheric pressure.
        spirit_op("light", StillKind::SimpleRetort, &["x"], &[360.0], "y"),
        spirit_op("flask", StillKind::SimpleRetort, &["x"], &[390.0], "y"),
        spirit_op("flask", StillKind::SimpleRetort, &["light"], &[360.0], "y"),
        spirit_op(
            organic::ETHANOL,
            StillKind::SimpleRetort,
            &["x"],
            &[360.0],
            "y",
        ),
        Operation::MeasureSpiritStrength {
            lot: "light".into(),
        },
        // Only spirits are mixed.
        pour("light", "flask", 0.001),
        pour(organic::WATER, "light", 0.1),
        pour("flask", "flask", 0.1),
        pour("flask", "other", 5.0),
        Operation::SampleAtTotalReflux {
            charge: "flask".into(),
            sample: "light".into(),
            settings: RefluxSettings {
                still: StillKind::SimpleRetort,
                sample_kg: 0.01,
                reflux_s: 1800.0,
                pressure_pa: ATM,
            },
        },
        Operation::CalculateStillStages {
            pot_fraction: 0.3,
            distillate_fraction: 0.2,
        },
        Operation::ObserveOrganic {
            lot: "nothing".into(),
        },
    ];
    for (i, op) in refused.into_iter().enumerate() {
        assert!(lab.execute(op.clone()).is_err(), "{i}: {op:?}");
        assert_eq!(lab.state(), &before, "{i}");
        assert_eq!(lab.record().steps.len(), records, "{i}");
    }
}

#[test]
fn the_still_takes_back_its_own_flask_and_operation_times_follow_the_run() {
    let mut lab = organic::organic_lab(5).unwrap();
    run(&mut lab, pour(organic::ETHANOL, "w", 0.1));
    run(&mut lab, pour(organic::WATER, "w", 0.9));
    // The residue may go back into the charge flask.
    let r = run(
        &mut lab,
        spirit_op("w", StillKind::SimpleRetort, &["d"], &[95.0], "w"),
    );
    assert!(strength(&lab, "w") < 0.1);
    let OrganicEvaluation::Spirit { run: spirit, .. } = evaluation(&r) else {
        panic!()
    };
    let settings = data::settings().unwrap();
    let expected = settings.time.still_setup_s
        + spirit.energy.heat_in_j / settings.time.heater_power_w
        + settings.time.cut_switch_s
        + settings.time.cooling_s;
    assert!((r.time_s - 2.0 * settings.time.prepare_s - expected).abs() < 1e-6);
    // A cut below the boiling point of the wash takes nothing: the receiver
    // stays empty, with no reading.
    let r = run(
        &mut lab,
        spirit_op("w", StillKind::SimpleRetort, &["e"], &[80.0], "w"),
    );
    assert!(!lab.state().organic_lots.contains_key("e"));
    assert!(!r.measurements.iter().any(|m| m.vessel == "e"));
}

#[test]
#[ignore = "report numbers for docs/core/ORG1c.md"]
fn report_numbers() {
    let (lab, out) = full_run();
    for (i, r) in out.iter().enumerate() {
        let readings: Vec<String> = r
            .measurements
            .iter()
            .map(|m| {
                format!(
                    "{} {} {:.5} ±{:.5} {:?}",
                    m.vessel, m.instrument, m.value, m.standard_uncertainty, m.unit
                )
            })
            .collect();
        println!("step {i} t={:.0}s {}", r.time_s, readings.join("; "));
    }
    for id in ["spirit-1", "spirit-2", "spent-wash"] {
        println!("{id} {:.4} kg at {:.4}", mass(&lab, id), strength(&lab, id));
    }
    println!("elapsed {:.0} s", lab.state().elapsed_s);
}
