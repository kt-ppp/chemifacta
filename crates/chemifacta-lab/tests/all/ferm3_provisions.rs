//! FERM3 provisions bench: gelatin to a dry plate, bones, starch and curing; element balance
//! with the room, RT1 times, replay and refusals.

use std::collections::BTreeMap;

use chemifacta_core::{element::ElementTable, provisions::view::Test};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Warning,
    dry_plate::{BITTERN_STOCK, CHLORINE_STOCK, GELATIN_STOCK, POTASH_STOCK},
    electro::{ElectroEvaluation, ElectroObservation},
    photo::{IRON, NITRIC_ACID, SILVER, WATER},
    provisions::{
        self, ACID_STOCK, BONE_STOCK, COMMON_SALT_STOCK, HIDE_STOCK, LIME_STOCK, MEAT_STOCK,
        PURE_SALT_STOCK, ProvisionEvaluation, ProvisionStep, TUBER_STOCK, VINEGAR_STOCK,
        WATER_STOCK, provisions_lab,
    },
};

fn totals(lab: &Lab) -> BTreeMap<String, f64> {
    let e = ElementTable::builtin().unwrap();
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for lot in lab.state().lots.values() {
        for (k, v) in lot.element_mol(&e).unwrap() {
            *out.entry(k).or_default() += v;
        }
        for (k, v) in lot.unresolved_kg() {
            *out.entry(format!("unresolved:{k}")).or_default() += v;
        }
    }
    out
}

struct Run {
    lab: Lab,
    start: BTreeMap<String, f64>,
    exchange: BTreeMap<String, f64>,
}

impl Run {
    fn new(seed: u64) -> Self {
        let lab = provisions_lab(seed).unwrap();
        Self {
            start: totals(&lab),
            lab,
            exchange: BTreeMap::new(),
        }
    }

    fn step(&mut self, step: ProvisionStep) -> (StepResult, ProvisionEvaluation) {
        let op = Operation::Provision(step);
        let expected = provisions::operation_seconds(&op).unwrap();
        let before = self.lab.state().elapsed_s;
        let r = self
            .lab
            .execute(op.clone())
            .unwrap_or_else(|e| panic!("{op:?}: {e}"));
        assert!((self.lab.state().elapsed_s - before - expected).abs() < 1e-6);
        let mut eval = None;
        for w in &r.warnings {
            if let Warning::Electro(e) = w {
                for (k, v) in e.atmosphere_exchange() {
                    *self.exchange.entry(k).or_default() += v;
                }
                if let ElectroEvaluation::Provision(p) = e.as_ref() {
                    eval = Some((**p).clone());
                }
            }
        }
        (r, eval.unwrap())
    }

    fn assert_balanced(&self) {
        let after = totals(&self.lab);
        for k in self.start.keys().chain(after.keys()) {
            let b = self.start.get(k).copied().unwrap_or(0.0);
            let a =
                after.get(k).copied().unwrap_or(0.0) - self.exchange.get(k).copied().unwrap_or(0.0);
            assert!(
                (a - b).abs() <= 1e-9 * b.abs().max(a.abs()) + 1e-12,
                "{k}: {b} vs {a}"
            );
        }
    }

    fn kg(&self, id: &str) -> f64 {
        let e = ElementTable::builtin().unwrap();
        self.lab.state().lots[id].mass_kg(&e).unwrap()
    }

    fn reading(&mut self, lot: &str, test: Test) -> f64 {
        let (r, _) = self.step(ProvisionStep::Examine {
            lot: lot.into(),
            test,
        });
        r.measurements[0].value
    }

    fn look(&mut self, id: &str) -> String {
        let r = self
            .lab
            .execute(Operation::ObserveElectro { target: id.into() })
            .unwrap();
        match &r.observations[0].kind {
            ObservationKind::Electro(ElectroObservation::ProvisionLot(l)) => l.look.clone(),
            other => panic!("{other:?}"),
        }
    }
}

fn water(kg: f64) -> (String, f64) {
    (WATER_STOCK.into(), kg)
}

/// Salted hide to dried sheets of a first run.
fn make_gelatin(run: &mut Run, charge: &str) -> ProvisionEvaluation {
    // The charge is the whole stock jar; wash out the salt.
    let (w, kg) = water(200.0);
    run.step(ProvisionStep::Wash {
        stock: charge.into(),
        water: w.clone(),
        water_kg: kg,
        into: "wash-1".into(),
    });
    run.step(ProvisionStep::Lime {
        stock: charge.into(),
        lime: LIME_STOCK.into(),
        lime_kg: 2.0,
        water: w.clone(),
        water_kg: 60.0,
        temperature_k: 283.15,
        days: 60.0,
        into: "lime-liquor".into(),
    });
    run.step(ProvisionStep::Delime {
        stock: charge.into(),
        acid: ACID_STOCK.into(),
        acid_kg: 4.0,
        water: w.clone(),
        water_kg: 400.0,
        into: "wash-2".into(),
    });
    run.step(ProvisionStep::Wash {
        stock: charge.into(),
        water: w.clone(),
        water_kg: 400.0,
        into: "wash-3".into(),
    });
    run.step(ProvisionStep::Boil {
        stock: charge.into(),
        water: w,
        water_kg: 50.0,
        temperature_k: 333.15,
        hours: 6.0,
        into: "liquor".into(),
    });
    for into in ["cake-1", "cake-2"] {
        run.step(ProvisionStep::Clarify {
            liquor: "liquor".into(),
            acid: String::new(),
            acid_kg: 0.0,
            into: into.into(),
        });
    }
    run.step(ProvisionStep::Evaporate {
        liquor: "liquor".into(),
        solids_fraction: 0.30,
        temperature_k: 328.15,
    });
    run.step(ProvisionStep::DryGelatin {
        jelly: "liquor".into(),
        air_k: 291.15,
    })
    .1
}

#[test]
fn home_made_gelatin_goes_into_an_emulsion() {
    let mut run = Run::new(3);
    assert_eq!(run.look(HIDE_STOCK), "salted_hide");
    let eval = make_gelatin(&mut run, HIDE_STOCK);
    assert_eq!(
        eval.grade,
        Some(chemifacta_core::provisions::gelatin::Grade::Photographic)
    );
    assert_eq!(run.look("liquor"), "pale_sheets");
    let jelly_kg = run.reading("liquor", Test::Jelly);
    assert!(jelly_kg > 5.5, "{jelly_kg}");
    assert!(run.reading("liquor", Test::Ash) < 0.011);
    assert!(run.reading("liquor", Test::Moisture) < 0.17);
    let made = run.kg("liquor");
    run.step(ProvisionStep::PackPhotographic {
        sheets: "liquor".into(),
        into: "own-gelatin".into(),
    });
    assert!((run.kg("own-gelatin") - made).abs() < 1e-12);
    run.assert_balanced();
    // The plate bench takes it as it takes the merchant's.
    assert!(run.lab.state().lots.contains_key(GELATIN_STOCK));
    for op in [
        Operation::StripBromine {
            bittern: BITTERN_STOCK.into(),
            bittern_kg: 10.0,
            chlorine: CHLORINE_STOCK.into(),
            chlorine_kg: 0.002,
            water: WATER.into(),
            steam_kg: 2.0,
            iron: IRON.into(),
            iron_kg: 0.006,
            into: "tower".into(),
        },
        Operation::MakePotassiumBromide {
            liquor: "tower-liquor".into(),
            potash: POTASH_STOCK.into(),
            into: "kbr".into(),
        },
        Operation::DissolveSilverInAcid {
            silver: SILVER.into(),
            silver_kg: 0.02,
            acid: NITRIC_ACID.into(),
            acid_kg: 0.065,
            into: "agno3".into(),
        },
        Operation::MakeEmulsion {
            gelatin: "own-gelatin".into(),
            gelatin_kg: 0.003,
            bromide: "kbr-salt".into(),
            bromide_kg: 0.004,
            silver: "agno3".into(),
            silver_kg: 0.01,
            water: WATER.into(),
            water_kg: 0.07,
            temperature_k: 318.15,
            into: "emulsion".into(),
        },
    ] {
        run.lab
            .execute(op.clone())
            .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    }
    assert!(run.lab.state().electro_cells.contains_key("emulsion"));
    assert!((run.kg("own-gelatin") - (made - 0.003)).abs() < 1e-9);
}

#[test]
fn bones_leach_to_ossein_and_a_precipitate() {
    let mut run = Run::new(1);
    let (w, _) = water(0.0);
    run.step(ProvisionStep::Demineralise {
        bone: BONE_STOCK.into(),
        acid: ACID_STOCK.into(),
        acid_kg: 21.0,
        water: w,
        water_kg: 130.0,
        temperature_k: 288.15,
        days: 21.0,
        into: "leach".into(),
    });
    assert_eq!(run.look(BONE_STOCK), "soft_ossein");
    let (_, eval) = run.step(ProvisionStep::PrecipitatePhosphate {
        leach: "leach".into(),
        lime: LIME_STOCK.into(),
        lime_kg: 3.0,
        into: "manure".into(),
    });
    assert!(eval.exchange.is_empty());
    assert_eq!(run.look("manure"), "white_precipitate");
    run.assert_balanced();
}

#[test]
fn starch_is_washed_out_and_dried() {
    let mut run = Run::new(2);
    run.step(ProvisionStep::Rasp {
        tuber: TUBER_STOCK.into(),
        tuber_kg: 20.0,
        water: WATER_STOCK.into(),
        water_kg: 40.0,
        fineness: 0.7,
        into: "rasped".into(),
    });
    run.step(ProvisionStep::Settle {
        milk: "rasped-milk".into(),
        water: WATER_STOCK.into(),
        water_kg: 60.0,
        hours: 4.0,
        washings: 2,
        into: "starch-water".into(),
    });
    run.step(ProvisionStep::DryStarch {
        cake: "rasped-milk".into(),
        air_k: 313.15,
    });
    assert_eq!(run.look("rasped-milk"), "white_starch");
    let (r, _) = run.step(ProvisionStep::Examine {
        lot: "rasped-milk".into(),
        test: Test::Iodine,
    });
    assert!(r.observations.iter().any(|o| matches!(
        &o.kind,
        ObservationKind::Electro(ElectroObservation::ProvisionSign(s)) if s.verdict == "iodine_blue"
    )));
    assert!(run.reading("rasped-milk", Test::Ash) < 0.005);
    run.assert_balanced();
}

fn cure(
    food: &str,
    salt: &str,
    salt_kg: f64,
    liquid: &str,
    liquid_kg: f64,
    into: &str,
) -> ProvisionStep {
    ProvisionStep::Cure {
        food: food.into(),
        food_kg: 5.0,
        salt: salt.into(),
        salt_kg,
        liquid: liquid.into(),
        liquid_kg,
        thickness_m: 0.05,
        temperature_k: 299.8,
        days: 20.0,
        into: into.into(),
    }
}

#[test]
fn curing_keeps_or_spoils_and_the_tests_tell() {
    let mut run = Run::new(4);
    let (_, dry) = run.step(cure(MEAT_STOCK, COMMON_SALT_STOCK, 2.5, "", 0.0, "dry"));
    let (_, brine) = run.step(cure(
        MEAT_STOCK,
        COMMON_SALT_STOCK,
        2.5,
        WATER_STOCK,
        4.0,
        "brine",
    ));
    use chemifacta_core::provisions::preserve::Outcome;
    assert_eq!(dry.outcome, Some(Outcome::KeepsLong));
    assert_eq!(brine.outcome, Some(Outcome::Spoiled));
    assert_eq!(run.look("brine"), "spoiled_food");
    assert_eq!(run.look("dry"), "salted_meat");
    assert!(run.reading("dry", Test::Salt) > 0.15);
    assert!(run.reading("dry", Test::WaterActivity) < 0.9);
    run.step(cure(TUBER_STOCK, "", 0.0, VINEGAR_STOCK, 12.0, "pickle"));
    assert!(run.reading("pickle", Test::Acidity) > 0.025);
    run.step(cure(
        TUBER_STOCK,
        PURE_SALT_STOCK,
        2.0,
        WATER_STOCK,
        5.0,
        "salted-roots",
    ));
    run.assert_balanced();
}

#[test]
fn the_same_work_gives_the_same_record_and_replays() {
    let work = || {
        let mut run = Run::new(9);
        make_gelatin(&mut run, HIDE_STOCK);
        run.step(cure(MEAT_STOCK, PURE_SALT_STOCK, 2.0, "", 0.0, "salted"));
        run.reading("salted", Test::Salt);
        run.lab.record()
    };
    let first = work();
    assert_eq!(first, work());
    assert!(
        first
            .manifest
            .models
            .iter()
            .any(|m| m == provisions::MODEL_TAG)
    );
    let json = serde_json::to_string(&first).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&json).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.record(), first);
}

#[test]
fn refusals_leave_the_bench_as_it_was() {
    let mut run = Run::new(5);
    let before = run.lab.state().clone();
    for (step, code) in [
        (
            ProvisionStep::Boil {
                stock: HIDE_STOCK.into(),
                water: WATER_STOCK.into(),
                water_kg: 10.0,
                temperature_k: 500.0,
                hours: 1.0,
                into: "x".into(),
            },
            "provisions:temperature_out_of_range",
        ),
        (
            ProvisionStep::PackPhotographic {
                sheets: HIDE_STOCK.into(),
                into: "x".into(),
            },
            "provisions:wrong_material",
        ),
        (
            cure(MEAT_STOCK, "", 0.0, "", 0.0, "x"),
            "provisions:no_preservative",
        ),
        (
            ProvisionStep::Blend {
                first: "a".into(),
                second: "a".into(),
            },
            "provisions:same_lot",
        ),
    ] {
        let e = run.lab.execute(Operation::Provision(step)).unwrap_err();
        assert!(e.to_string().contains(code), "{e} / {code}");
        assert_eq!(run.lab.state(), &before);
    }
    // The other benches do not take these steps.
    let mut other = chemifacta_lab::dry_plate::dry_plate_lab(1).unwrap();
    assert!(
        other
            .execute(Operation::Provision(ProvisionStep::Examine {
                lot: GELATIN_STOCK.into(),
                test: Test::Look,
            }))
            .is_err()
    );
}
