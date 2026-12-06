//! ADV1c photographic bench: silver, coated sheets, wedge exposure, development, fixing, the
//! silver mirror, silver recovery; readings only, element balance across the hood, RT1 times,
//! replay and refusals.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    photo::{LightSource, Reducer, Substrate},
};
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Unit, Warning,
    electro::{ElectroEvaluation, ElectroObservation},
    photo::{
        self, AMMONIA, COPPERAS, DENSITOMETER, FORMALDEHYDE, IRON, LYE, NITRIC_ACID,
        PhotoEvaluation, PhotoEvent, REFLECTOMETER, SALT, SILVER, SUGAR, THIOSULFATE, WATER,
        operation_seconds, photo_lab,
    },
};

const T: f64 = 298.15;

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

fn truth(r: &StepResult) -> &PhotoEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Electro(e) => match e.as_ref() {
                ElectroEvaluation::Photo(c) => Some(c.as_ref()),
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

/// Elements in every lot and cell of the bench.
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

fn mass(lab: &Lab, id: &str) -> f64 {
    let e = ElementTable::builtin().unwrap();
    lab.state().lots[id].mass_kg(&e).unwrap()
}

fn mix(lab: &mut Lab, parts: &[(&str, f64)], into: &str) -> StepResult {
    run(
        lab,
        Operation::MixPhotoSolutions {
            parts: parts.iter().map(|(a, b)| ((*a).into(), *b)).collect(),
            into: into.into(),
        },
    )
}

fn silver_nitrate(lab: &mut Lab) -> StepResult {
    let r = run(
        lab,
        Operation::DissolveSilverInAcid {
            silver: SILVER.into(),
            silver_kg: 0.08,
            acid: NITRIC_ACID.into(),
            acid_kg: 0.25,
            into: "agno3-strong".into(),
        },
    );
    let m = mass(lab, "agno3-strong");
    mix(lab, &[("agno3-strong", m), (WATER, m)], "agno3");
    r
}

#[test]
fn silver_nitrate_goes_to_the_hood_and_the_bench_stays_balanced() {
    let mut lab = photo_lab(1).unwrap();
    let before = bench_elements(&lab);
    let r = silver_nitrate(&mut lab);
    let PhotoEvaluation::Dissolve {
        gas_mol, report, ..
    } = truth(&r)
    else {
        panic!("dissolve truth");
    };
    assert!(gas_mol.contains_key("NO") || gas_mol.contains_key("NO2"));
    assert!(report.dissolved_mol > 0.7);
    let exchange = truth(&r).atmosphere_exchange();
    let after = bench_elements(&lab);
    assert_balanced(&before, &after, &exchange);
}

#[test]
fn print_develop_fix_with_readings_and_replay() {
    let mut lab = photo_lab(5).unwrap();
    let start = bench_elements(&lab);
    let mut exchange: BTreeMap<String, f64> = BTreeMap::new();
    let mut add = |r: &StepResult| {
        for (k, v) in truth(r).atmosphere_exchange() {
            *exchange.entry(k).or_default() += v;
        }
    };
    add(&silver_nitrate(&mut lab));
    run(
        &mut lab,
        Operation::MixPhotoSolutions {
            parts: vec![(SALT.into(), 0.002)],
            into: "salt".into(),
        },
    );
    let m = mass(&lab, "agno3");
    assert!(m > 0.05);
    add(&run(
        &mut lab,
        Operation::CoatPhotoSheet {
            sheet: "sheet".into(),
            substrate: Substrate::Paper,
            salt: "salt".into(),
            salt_kg: 0.0005,
            silver: "agno3".into(),
            silver_kg: 0.002,
        },
    ));
    add(&run(
        &mut lab,
        Operation::ExposePhotoSheet {
            sheet: "sheet".into(),
            light: LightSource::Shade,
            duration_s: 2.0,
            wedge: true,
        },
    ));
    // Nothing is yet seen on the paper.
    let seen = run(
        &mut lab,
        Operation::ObserveElectro {
            target: "sheet".into(),
        },
    );
    assert!(seen.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::PhotoSheet(v)) if v.zones.iter().all(|z| matches!(z, chemifacta_core::photo::view::Tone::Blank))
    )));
    mix(&mut lab, &[(COPPERAS, 0.2), (WATER, 0.2)], "developer");
    add(&run(
        &mut lab,
        Operation::ImmersePhotoSheet {
            sheet: "sheet".into(),
            bath: "developer".into(),
            duration_s: 300.0,
            temperature_k: T,
        },
    ));
    let d_first = run(
        &mut lab,
        Operation::ReadPhotoDensity {
            sheet: "sheet".into(),
            zone: 0,
        },
    );
    let d_last = run(
        &mut lab,
        Operation::ReadPhotoDensity {
            sheet: "sheet".into(),
            zone: 9,
        },
    );
    let (a, b) = (
        reading(&d_first, DENSITOMETER),
        reading(&d_last, DENSITOMETER),
    );
    assert_eq!(a.unit, Unit::OpticalDensity);
    assert!(a.value > b.value + 0.3, "{} {}", a.value, b.value);
    mix(&mut lab, &[(THIOSULFATE, 0.1), (WATER, 0.3)], "fixer");
    add(&run(
        &mut lab,
        Operation::ImmersePhotoSheet {
            sheet: "sheet".into(),
            bath: "fixer".into(),
            duration_s: 900.0,
            temperature_k: T,
        },
    ));
    let w = run(
        &mut lab,
        Operation::WeighPhotoSheet {
            sheet: "sheet".into(),
        },
    );
    assert!(reading(&w, "elec-balance").value > 0.0);
    // The player sees no truth.
    assert!(
        w.player_view()
            .measurements
            .iter()
            .all(|m| m.instrument != "truth")
    );
    assert_balanced(&start, &bench_elements(&lab), &exchange);

    let record = lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    assert_eq!(replayed.record(), record);
}

#[test]
fn silver_mirror_standing_warning_and_recovery() {
    let mut lab = photo_lab(11).unwrap();
    let start = bench_elements(&lab);
    let dissolved = silver_nitrate(&mut lab);
    let exchange = truth(&dissolved).atmosphere_exchange();
    mix(
        &mut lab,
        &[("agno3", 0.04), (AMMONIA, 0.02), (WATER, 0.1)],
        "tollens",
    );
    mix(&mut lab, &[(FORMALDEHYDE, 0.01), (WATER, 0.04)], "reducer");
    // Fresh: no warning.
    mix(
        &mut lab,
        &[("tollens", 0.1), ("reducer", 0.03)],
        "mirror-liquid",
    );
    let r = run(
        &mut lab,
        Operation::MakeSilverMirror {
            plate: "plate".into(),
            liquid: "mirror-liquid".into(),
            reducer: Reducer::Formaldehyde,
            duration_s: 900.0,
            temperature_k: T,
        },
    );
    let PhotoEvaluation::Mirror { report, .. } = truth(&r) else {
        panic!("mirror truth");
    };
    assert!(report.on_glass_mol > 0.0);
    assert!(!r.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::PhotoEvent(
            PhotoEvent::AmmoniacalSilverStoodLong
        ))
    )));
    let rm = run(
        &mut lab,
        Operation::ReadMirror {
            plate: "plate".into(),
        },
    );
    let reflected = rm
        .measurements
        .iter()
        .filter(|m| m.instrument == REFLECTOMETER)
        .count();
    assert_eq!(reflected, 2);
    // Silver in the sludge: take it from the used liquid with iron.
    let sludge = lab.state().lots["mirror-liquid"].clone();
    assert!(sludge.components.iter().any(|c| matches!(
        c,
        chemifacta_core::metallurgy::lot::Component::Chemical { formula, phase, .. }
            if formula == "Ag" && phase == "s"
    )));
    // An ammoniacal solution left standing for a working day warns.
    mix(&mut lab, &[("tollens", 0.05), ("reducer", 0.02)], "stood");
    run(
        &mut lab,
        Operation::Advance {
            seconds: 5.0 * 3600.0,
        },
    );
    let r = run(
        &mut lab,
        Operation::MakeSilverMirror {
            plate: "plate2".into(),
            liquid: "stood".into(),
            reducer: Reducer::Formaldehyde,
            duration_s: 300.0,
            temperature_k: T,
        },
    );
    assert!(r.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::PhotoEvent(
            PhotoEvent::AmmoniacalSilverStoodLong
        ))
    )));
    let rec = run(
        &mut lab,
        Operation::RecoverSilverWithIron {
            bath: "mirror-liquid".into(),
            iron: IRON.into(),
            iron_kg: 0.01,
            duration_s: 3600.0,
            temperature_k: T,
        },
    );
    assert!(matches!(truth(&rec), PhotoEvaluation::Recover { .. }));
    // Everything that left the bench is the oxides of nitrogen of the first step.
    assert_balanced(&start, &bench_elements(&lab), &exchange);
}

#[test]
fn photo_refusals_and_other_benches() {
    let mut lab = photo_lab(3).unwrap();
    silver_nitrate(&mut lab);
    mix(&mut lab, &[(SALT, 0.002)], "salt");
    for (light, secs) in [
        (LightSource::Sun, -1.0),
        (LightSource::Sun, 0.0),
        (LightSource::Candle { distance_m: 0.0 }, 10.0),
        (LightSource::Sun, 1e9),
    ] {
        // No sheet yet.
        assert!(
            lab.execute(Operation::ExposePhotoSheet {
                sheet: "sheet".into(),
                light,
                duration_s: secs,
                wedge: true,
            })
            .is_err()
        );
    }
    run(
        &mut lab,
        Operation::CoatPhotoSheet {
            sheet: "sheet".into(),
            substrate: Substrate::Paper,
            salt: "salt".into(),
            salt_kg: 0.0005,
            silver: "agno3".into(),
            silver_kg: 0.002,
        },
    );
    for (light, secs) in [
        (LightSource::Sun, -1.0),
        (LightSource::Candle { distance_m: 0.0 }, 10.0),
        (LightSource::Sun, 1e9),
    ] {
        assert!(
            lab.execute(Operation::ExposePhotoSheet {
                sheet: "sheet".into(),
                light,
                duration_s: secs,
                wedge: true,
            })
            .is_err()
        );
    }
    mix(&mut lab, &[(COPPERAS, 0.2), (WATER, 0.2)], "developer");
    for (secs, temp) in [(0.0, T), (-5.0, T), (60.0, 500.0), (60.0, 100.0), (1e9, T)] {
        assert!(
            lab.execute(Operation::ImmersePhotoSheet {
                sheet: "sheet".into(),
                bath: "developer".into(),
                duration_s: secs,
                temperature_k: temp,
            })
            .is_err(),
            "{secs} {temp}"
        );
    }
    // A bath that is not a photographic one; a zone that is not there; an iron that is silver.
    assert!(
        lab.execute(Operation::ImmersePhotoSheet {
            sheet: "sheet".into(),
            bath: "salt-not-here".into(),
            duration_s: 10.0,
            temperature_k: T,
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::ReadPhotoDensity {
            sheet: "sheet".into(),
            zone: 10
        })
        .is_err()
    );
    assert!(
        lab.execute(Operation::RecoverSilverWithIron {
            bath: "developer".into(),
            iron: SILVER.into(),
            iron_kg: 0.01,
            duration_s: 60.0,
            temperature_k: T,
        })
        .is_err()
    );
    // Silver in sugar-and-ammonia needs ammoniacal silver, not a salt bath.
    assert!(
        lab.execute(Operation::MakeSilverMirror {
            plate: "p".into(),
            liquid: "developer".into(),
            reducer: Reducer::InvertSugar,
            duration_s: 60.0,
            temperature_k: T,
        })
        .is_err()
    );
    // The mixing stock does not take the lye and sugar without the bench; sugar and lye exist.
    let _ = (SUGAR, LYE);
    // The bench is the photographic one only.
    let mut other = chemifacta_lab::electro::electro_lab(1).unwrap();
    assert!(
        other
            .execute(Operation::MixPhotoSolutions {
                parts: vec![("x".into(), 1.0)],
                into: "a".into(),
            })
            .is_err()
    );
    let _ = photo::MATERIALS;
}
