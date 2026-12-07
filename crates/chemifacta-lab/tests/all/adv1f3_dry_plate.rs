//! ADV1f-3 dry-plate bench: bittern to bromide, emulsion to plate, developed, fixed and read;
//! element balance with the bromide entered from outside, RT1 times, replay and refusals.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    photo::{LightSource, characteristic_curve},
};
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Warning,
    dry_plate::{
        self, BITTERN_STOCK, BROMINE_ASSAY, CHLORINE_ASSAY, CHLORINE_STOCK, GELATIN_STOCK,
        OXALATE_STOCK, POTASH_STOCK, dry_plate_lab,
    },
    electro::{ElectroEvaluation, ElectroObservation},
    photo::{
        self, COPPERAS, DENSITOMETER, IRON, NITRIC_ACID, PhotoEvaluation, SALT, SILVER,
        THIOSULFATE, WATER, photo_lab,
    },
};

const COLD: f64 = 291.15;

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected = dry_plate::operation_seconds(&op).or_else(|| photo::operation_seconds(&op));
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

fn truth(r: &StepResult) -> Option<&PhotoEvaluation> {
    r.warnings.iter().find_map(|w| match w {
        Warning::Electro(e) => match e.as_ref() {
            ElectroEvaluation::Photo(c) => Some(c.as_ref()),
            _ => None,
        },
        _ => None,
    })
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
        // The gelatin, by mass.
        for (record, kg) in lot.unresolved_kg() {
            *out.entry(format!("unresolved:{record}")).or_default() += kg;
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
            // Bromine starts at nothing on the bench: the floor is rounding of its input.
            (a - b).abs() <= 1e-9 * b.abs().max(a.abs()) + 1e-12,
            "{k}: {b} vs {a}"
        );
    }
}

/// Runs operations and keeps the sum of what left or entered the bench.
struct Run {
    lab: Lab,
    exchange: BTreeMap<String, f64>,
}

impl Run {
    fn new(seed: u64) -> Self {
        Self {
            lab: dry_plate_lab(seed).unwrap(),
            exchange: BTreeMap::new(),
        }
    }

    fn op(&mut self, op: Operation) -> StepResult {
        let r = run(&mut self.lab, op);
        if let Some(t) = truth(&r) {
            for (k, v) in t.atmosphere_exchange() {
                *self.exchange.entry(k).or_default() += v;
            }
        }
        r
    }

    fn mix(&mut self, parts: &[(&str, f64)], into: &str) -> StepResult {
        self.op(Operation::MixPhotoSolutions {
            parts: parts.iter().map(|(a, b)| ((*a).into(), *b)).collect(),
            into: into.into(),
        })
    }

    fn bromide(&mut self, chlorine_kg: f64) -> StepResult {
        self.op(Operation::StripBromine {
            bittern: BITTERN_STOCK.into(),
            bittern_kg: 10.0,
            chlorine: CHLORINE_STOCK.into(),
            chlorine_kg,
            water: WATER.into(),
            steam_kg: 2.0,
            iron: IRON.into(),
            iron_kg: 0.006,
            into: "tower".into(),
        });
        self.op(Operation::MakePotassiumBromide {
            liquor: "tower-liquor".into(),
            potash: POTASH_STOCK.into(),
            into: "kbr".into(),
        })
    }

    fn silver_nitrate(&mut self) {
        self.op(Operation::DissolveSilverInAcid {
            silver: SILVER.into(),
            silver_kg: 0.02,
            acid: NITRIC_ACID.into(),
            acid_kg: 0.065,
            into: "agno3".into(),
        });
    }

    fn emulsion(&mut self, bromide_kg: f64) -> Operation {
        Operation::MakeEmulsion {
            gelatin: GELATIN_STOCK.into(),
            gelatin_kg: 0.003,
            bromide: "kbr-salt".into(),
            bromide_kg,
            silver: "agno3".into(),
            silver_kg: 0.01,
            water: WATER.into(),
            water_kg: 0.07,
            temperature_k: 318.15,
            into: "emulsion".into(),
        }
    }
}

#[test]
fn bittern_to_a_developed_dry_plate() {
    let mut x = Run::new(7);
    let start = bench_elements(&x.lab);
    let salt = x.bromide(0.0025);
    assert!(reading(&salt, "elec-balance").value > 0.004);
    // The spent liquor still shows the bromine the steam left.
    let seen = x.op(Operation::ObserveElectro {
        target: "tower-spent".into(),
    });
    assert!(seen.observations.iter().any(|o| matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::DryPlateLot(
            chemifacta_core::photo::view::DryPlateLook::OrangeLiquor
        ))
    )));
    // More chlorine than the bromide takes: chloride shows in the salt.
    let assay = x.op(Operation::AssayBromideSalt {
        lot: "kbr-salt".into(),
        sample_kg: 0.0005,
    });
    let br = reading(&assay, BROMINE_ASSAY).value;
    let cl = reading(&assay, CHLORINE_ASSAY).value;
    assert!(br > 0.55 && br < 0.68, "{br}");
    assert!(cl > 0.01, "{cl}");
    x.silver_nitrate();
    let op = x.emulsion(0.003);
    x.op(op);
    x.op(Operation::RipenEmulsion {
        emulsion: "emulsion".into(),
        temperature_k: 373.15,
        duration_s: 2700.0,
    });
    let seen = x.op(Operation::ObserveElectro {
        target: "emulsion".into(),
    });
    assert!(seen.observations.iter().any(|o| matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::Emulsion(_))
    )));
    x.op(Operation::WashEmulsion {
        emulsion: "emulsion".into(),
        water: WATER.into(),
        water_kg: 1.0,
        duration_s: 10800.0,
        into: "washings".into(),
    });
    let coat = x.op(Operation::CoatDryPlate {
        plate: "plate".into(),
        emulsion: "emulsion".into(),
        emulsion_kg: 0.002,
    });
    assert!(!coat.observations.iter().any(|o| matches!(
        o.kind,
        ObservationKind::Electro(ElectroObservation::PhotoEvent(_))
    )));
    x.op(Operation::ExposePhotoSheet {
        sheet: "plate".into(),
        light: LightSource::Candle { distance_m: 1.0 },
        duration_s: 100.0,
        wedge: true,
    });
    x.mix(&[(OXALATE_STOCK, 0.15), (COPPERAS, 0.05)], "developer");
    x.op(Operation::ImmersePhotoSheet {
        sheet: "plate".into(),
        bath: "developer".into(),
        duration_s: 300.0,
        temperature_k: COLD,
    });
    x.mix(&[(THIOSULFATE, 0.1), (WATER, 0.2)], "fixer");
    x.op(Operation::ImmersePhotoSheet {
        sheet: "plate".into(),
        bath: "fixer".into(),
        duration_s: 900.0,
        temperature_k: COLD,
    });
    let points: Vec<(f64, f64)> = (0..10)
        .rev()
        .map(|zone| {
            let r = x.op(Operation::ReadPhotoDensity {
                sheet: "plate".into(),
                zone,
            });
            let d = reading(&r, DENSITOMETER).value;
            (2.0 - 0.3 * zone as f64, d)
        })
        .collect();
    let curve = characteristic_curve(&points).unwrap();
    println!("{points:?}\n{curve:?}");
    assert!(curve.d_max > 1.0 && curve.fog < 0.3, "{curve:?}");
    assert!(curve.speed_log_e.unwrap() < 0.7, "{curve:?}");
    x.op(Operation::WeighPhotoSheet {
        sheet: "plate".into(),
    });
    assert_balanced(&start, &bench_elements(&x.lab), &x.exchange);
    assert!(x.exchange["Br"] > 0.0, "entered from outside");

    let record = x.lab.record();
    let text = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), x.lab.state());
    assert_eq!(replayed.record(), record);
}

#[test]
fn refusals_leave_the_bench_as_it_was() {
    let mut x = Run::new(3);
    x.bromide(0.002);
    x.silver_nitrate();
    let before = x.lab.state().clone();
    let strip = |bittern: &str, iron_kg: f64| Operation::StripBromine {
        bittern: bittern.into(),
        bittern_kg: 5.0,
        chlorine: CHLORINE_STOCK.into(),
        chlorine_kg: 0.001,
        water: WATER.into(),
        steam_kg: 0.5,
        iron: IRON.into(),
        iron_kg,
        into: "again".into(),
    };
    // A bittern once worked is not given its bromide twice; no iron, no run.
    let mut refused = vec![strip("tower-spent", 0.006), strip(BITTERN_STOCK, 1e-6)];
    // Silver in excess of the bromide.
    refused.push(x.emulsion(0.0006));
    refused.push(Operation::AssayBromideSalt {
        lot: "tower-spent".into(),
        sample_kg: 0.001,
    });
    refused.push(Operation::MixPhotoSolutions {
        parts: vec![("tower-spent".into(), 0.1)],
        into: "mixed".into(),
    });
    refused.push(Operation::RipenEmulsion {
        emulsion: "agno3".into(),
        temperature_k: 330.0,
        duration_s: 60.0,
    });
    for op in refused {
        assert!(x.lab.execute(op.clone()).is_err(), "{op:?}");
        assert_eq!(x.lab.state(), &before, "{op:?}");
    }
    // The ADV1c bench has none of this.
    let mut old = photo_lab(1).unwrap();
    assert!(
        old.execute(Operation::CoatDryPlate {
            plate: "p".into(),
            emulsion: "e".into(),
            emulsion_kg: 0.002,
        })
        .is_err()
    );
    assert!(
        old.execute(Operation::MixPhotoSolutions {
            parts: vec![(SALT.into(), 0.001)],
            into: "salt".into(),
        })
        .is_ok()
    );
}

#[test]
fn an_unwashed_emulsion_leaves_crystals_and_is_slower() {
    let plate = |wash: bool| {
        let mut x = Run::new(9);
        x.bromide(0.002);
        x.silver_nitrate();
        let op = x.emulsion(0.004);
        x.op(op);
        if wash {
            x.op(Operation::WashEmulsion {
                emulsion: "emulsion".into(),
                water: WATER.into(),
                water_kg: 1.0,
                duration_s: 10800.0,
                into: "washings".into(),
            });
        }
        let r = x.op(Operation::CoatDryPlate {
            plate: "plate".into(),
            emulsion: "emulsion".into(),
            emulsion_kg: 0.002,
        });
        let Some(PhotoEvaluation::CoatPlate { report, .. }) = truth(&r) else {
            panic!("coat truth");
        };
        (r.observations.len(), report.speed_factor)
    };
    let (washed, unwashed) = (plate(true), plate(false));
    assert!(unwashed.0 > washed.0, "crystals seen");
    assert!(unwashed.1 < washed.1, "{unwashed:?} {washed:?}");
}
