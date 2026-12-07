//! ADV1f-4 cuprous oxide bench: the dry and the wet way, the tests that tell what was made,
//! element balance with the room and the hydrogen stream, RT1 times, replay and refusals.

use std::collections::BTreeMap;

use chemifacta_core::{
    cuprous::{
        Amounts, Cs, TestSign,
        view::{CuprousLook, LiquidColour, SolidColour},
    },
    element::ElementTable,
};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Warning,
    cuprous::{
        self, AMMONIA_STOCK, HYDROCHLORIC_STOCK, LYE_STOCK, PLATE_STOCK, ROCHELLE_STOCK,
        SUGAR_STOCK, SULFURIC_STOCK, VITRIOL_STOCK, WATER_STOCK, cuprous_lab,
    },
    electro::ElectroObservation,
};

fn bench_elements(lab: &Lab) -> BTreeMap<String, f64> {
    let e = ElementTable::builtin().unwrap();
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for lot in lab.state().lots.values() {
        for (k, v) in lot.element_mol(&e).unwrap() {
            *out.entry(k).or_default() += v;
        }
    }
    out
}

/// Runs operations and keeps the sum of what left or entered the bench.
struct Run {
    lab: Lab,
    start: BTreeMap<String, f64>,
    exchange: BTreeMap<String, f64>,
}

impl Run {
    fn new(seed: u64) -> Self {
        let lab = cuprous_lab(seed).unwrap();
        Self {
            start: bench_elements(&lab),
            lab,
            exchange: BTreeMap::new(),
        }
    }

    fn op(&mut self, op: Operation) -> StepResult {
        let expected = cuprous::operation_seconds(&op);
        let before = self.lab.state().elapsed_s;
        let r = self
            .lab
            .execute(op.clone())
            .unwrap_or_else(|e| panic!("{op:?}: {e}"));
        if let Some(expected) = expected {
            assert!(
                (self.lab.state().elapsed_s - before - expected).abs() < 1e-6,
                "{op:?}"
            );
        }
        for w in &r.warnings {
            if let Warning::Electro(e) = w {
                for (k, v) in e.atmosphere_exchange() {
                    *self.exchange.entry(k).or_default() += v;
                }
            }
        }
        r
    }

    fn assert_balanced(&self) {
        let after = bench_elements(&self.lab);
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

    fn look(&mut self, target: &str) -> CuprousLook {
        let r = self.op(Operation::ObserveElectro {
            target: target.into(),
        });
        r.observations
            .iter()
            .find_map(|o| match &o.kind {
                ObservationKind::Electro(ElectroObservation::CuprousLot(l)) => Some(*l),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no look at {target}: {:?}", r.observations))
    }

    fn weigh(&mut self, lot: &str) -> f64 {
        self.op(Operation::WeighCopperSample { lot: lot.into() })
            .measurements[0]
            .value
    }

    fn oxidize(&mut self, temperature_k: f64, duration_s: f64, water_quench: bool) {
        self.op(Operation::OxidizeCopperPlate {
            plate: PLATE_STOCK.into(),
            temperature_k,
            duration_s,
            water_quench,
        });
    }

    fn polish(&mut self, into: &str) {
        self.op(Operation::PolishCopperPlate {
            plate: PLATE_STOCK.into(),
            into: into.into(),
        });
    }

    fn reduce(&mut self, rochelle_kg: f64, temperature_k: f64, duration_s: f64, into: &str) {
        self.op(reduction(
            rochelle_kg,
            0.01,
            temperature_k,
            duration_s,
            into,
        ));
    }

    fn filter(&mut self, slurry: &str) {
        self.op(Operation::FilterCopperPrecipitate {
            slurry: slurry.into(),
            water: WATER_STOCK.into(),
            water_kg: 0.2,
            into: slurry.into(),
        });
    }

    fn test(&mut self, sample: &str, reagent: &str, water_kg: f64, into: &str) -> Vec<TestSign> {
        let r = self.op(Operation::TestCopperPowder {
            sample: sample.into(),
            sample_kg: 2.0e-4,
            reagent: reagent.into(),
            reagent_kg: 0.02,
            water: WATER_STOCK.into(),
            water_kg,
            into: into.into(),
        });
        r.observations
            .iter()
            .find_map(|o| match &o.kind {
                ObservationKind::Electro(ElectroObservation::CopperTest(t)) => {
                    Some(t.signs.clone())
                }
                _ => None,
            })
            .expect("signs")
    }

    /// Loss of weight in hydrogen, as a share of the sample.
    fn loss(&mut self, sample: &str, kg: f64, into: &str) -> f64 {
        let r = self.op(Operation::ReduceCopperInHydrogen {
            sample: sample.into(),
            sample_kg: kg,
            temperature_k: 723.15,
            into: into.into(),
        });
        let before = r.measurements[0].value;
        let after = r.measurements[1].value;
        (before - after) / before
    }

    fn amounts(&self, id: &str) -> Amounts {
        Amounts::from_lot(&self.lab.state().lots[id]).unwrap()
    }
}

fn reduction(
    rochelle_kg: f64,
    sugar_kg: f64,
    temperature_k: f64,
    duration_s: f64,
    into: &str,
) -> Operation {
    Operation::ReduceCopperSolution {
        vitriol: VITRIOL_STOCK.into(),
        vitriol_kg: 0.05,
        rochelle: ROCHELLE_STOCK.into(),
        rochelle_kg,
        lye: LYE_STOCK.into(),
        lye_kg: 0.05,
        sugar: SUGAR_STOCK.into(),
        sugar_kg,
        temperature_k,
        duration_s,
        into: into.into(),
    }
}

#[test]
fn a_plate_goes_black_outside_and_red_under_the_black() {
    let mut run = Run::new(1);
    assert_eq!(run.look(PLATE_STOCK).solid, Some(SolidColour::Copper));
    let before = run.weigh(PLATE_STOCK);
    run.oxidize(1273.15, 600.0, true);
    assert_eq!(run.look(PLATE_STOCK).solid, Some(SolidColour::Black));
    let after = run.weigh(PLATE_STOCK);
    assert!(after > before + 5e-4, "{before} {after}");
    // The first polishing takes the black with some red, the second only red.
    run.polish("skin");
    assert_eq!(run.look(PLATE_STOCK).solid, Some(SolidColour::DarkRed));
    run.polish("scale");
    assert!(run.amounts("skin").get(Cs::CupricOxide) > 0.0);
    assert_eq!(run.amounts("scale").get(Cs::CupricOxide), 0.0);
    assert_eq!(run.look("scale").solid, Some(SolidColour::Red));
    run.assert_balanced();
}

#[test]
fn air_cooling_leaves_more_black_than_quenching() {
    let black = |quench| {
        let mut run = Run::new(1);
        run.oxidize(1273.15, 600.0, quench);
        run.amounts(PLATE_STOCK).get(Cs::CupricOxide)
    };
    assert!(black(false) > black(true));
}

#[test]
fn the_fehling_precipitate_is_yellow_red_cold_and_red_hot() {
    let mut run = Run::new(2);
    run.reduce(0.05, 298.15, 7200.0, "cold");
    run.reduce(0.05, 363.15, 900.0, "hot");
    let cold = run.look("cold");
    assert_eq!(cold.solid, Some(SolidColour::YellowRed));
    assert_eq!(cold.liquid, Some(LiquidColour::DeepBlue));
    assert_eq!(run.look("hot").solid, Some(SolidColour::Red));
    run.filter("hot");
    assert_eq!(run.look("hot-solid").solid, Some(SolidColour::Red));
    // 5 mol of copper to a mole of sugar (Britannica: 10 cm3 of Fehling to 0.05 g).
    let e = ElementTable::builtin().unwrap();
    let sugar = Cs::Sugar.kg_per_mol(&e).unwrap();
    let solid = run.amounts("hot-solid");
    let used = 0.01 * 0.5 / (1.0 + 0.5 * sugar);
    assert!(solid.copper() <= 5.0 * used * (1.0 + 1e-9));
    run.assert_balanced();
}

#[test]
fn without_rochelle_salt_the_unreduced_copper_blackens() {
    let mut run = Run::new(2);
    run.op(reduction(0.0, 0.002, 363.15, 900.0, "bare"));
    assert!(matches!(
        run.look("bare").solid,
        Some(SolidColour::Black | SolidColour::Brown)
    ));
    run.assert_balanced();
}

#[test]
fn the_tubes_and_the_hydrogen_tell_the_oxides_apart() {
    let mut run = Run::new(3);
    run.reduce(0.05, 363.15, 1800.0, "red");
    run.filter("red");
    use TestSign::*;
    let acid = run.test("red-solid", SULFURIC_STOCK, 0.0, "t1");
    assert!(
        acid.contains(&BlueSolution) && acid.contains(&RedMetalLeft),
        "{acid:?}"
    );
    let salt = run.test("red-solid", HYDROCHLORIC_STOCK, 0.1, "t2");
    assert!(
        salt.contains(&ColourlessSolution) && salt.contains(&WhiteOnDilution),
        "{salt:?}"
    );
    let ammonia = run.test("red-solid", AMMONIA_STOCK, 0.0, "t3");
    assert!(
        ammonia.contains(&ColourlessSolution) && ammonia.contains(&BlueInAir),
        "{ammonia:?}"
    );
    let loss = run.loss("red-solid", 3.0e-4, "boat");
    assert!((loss - 0.112).abs() < 0.006, "{loss}");
    assert_eq!(run.look("boat").solid, Some(SolidColour::Copper));
    let acid = run.test("boat", SULFURIC_STOCK, 0.0, "t4");
    assert!(
        acid.contains(&NothingDissolves) && acid.contains(&RedMetalLeft),
        "{acid:?}"
    );
    run.assert_balanced();
}

#[test]
fn the_black_hydroxide_residue_behaves_as_cupric_oxide() {
    let mut run = Run::new(4);
    // No sugar: the hydroxide of a hot alkaline solution without tartrate is black oxide.
    run.op(reduction(0.0, 0.0, 373.15, 3600.0, "black"));
    run.filter("black");
    assert_eq!(run.look("black-solid").solid, Some(SolidColour::Black));
    let acid = run.test("black-solid", SULFURIC_STOCK, 0.0, "t1");
    assert!(
        acid.contains(&TestSign::BlueSolution) && !acid.contains(&TestSign::RedMetalLeft),
        "{acid:?}"
    );
    let loss = run.loss("black-solid", 5.0e-4, "boat");
    assert!((loss - 0.201).abs() < 0.006, "{loss}");
    run.assert_balanced();
}

#[test]
fn outside_the_model_is_refused_and_nothing_moves() {
    let mut run = Run::new(5);
    run.oxidize(1273.15, 600.0, true);
    run.polish("skin");
    let state = run.lab.state().clone();
    let furnace = |temperature_k, duration_s| Operation::OxidizeCopperPlate {
        plate: PLATE_STOCK.into(),
        temperature_k,
        duration_s,
        water_quench: true,
    };
    let hydrogen = |sample: &str, sample_kg, temperature_k| Operation::ReduceCopperInHydrogen {
        sample: sample.into(),
        sample_kg,
        temperature_k,
        into: "boat".into(),
    };
    let tube = |sample_kg, reagent: &str| Operation::TestCopperPowder {
        sample: "skin".into(),
        sample_kg,
        reagent: reagent.into(),
        reagent_kg: 0.02,
        water: WATER_STOCK.into(),
        water_kg: 0.0,
        into: "tube".into(),
    };
    for op in [
        furnace(700.0, 600.0),
        furnace(1400.0, 600.0),
        furnace(f64::NAN, 600.0),
        furnace(1273.15, 20000.0),
        reduction(0.05, 0.01, 400.0, 60.0, "x"),
        reduction(0.05, 0.01, 298.15, -1.0, "x"),
        reduction(-0.05, 0.01, 298.15, 60.0, "x"),
        reduction(5.0, 0.01, 298.15, 60.0, "x"),
        hydrogen("skin", 1.0e-4, 300.0),
        hydrogen("skin", 1.0, 723.15),
        hydrogen(PLATE_STOCK, 1.0e-3, 723.15),
        tube(0.5, SULFURIC_STOCK),
        tube(1.0e-4, LYE_STOCK),
        Operation::PolishCopperPlate {
            plate: VITRIOL_STOCK.into(),
            into: "x".into(),
        },
        Operation::FilterCopperPrecipitate {
            slurry: VITRIOL_STOCK.into(),
            water: WATER_STOCK.into(),
            water_kg: 0.1,
            into: "x".into(),
        },
    ] {
        assert!(run.lab.execute(op.clone()).is_err(), "{op:?}");
        assert_eq!(run.lab.state(), &state, "{op:?}");
    }
}

#[test]
fn the_same_work_gives_the_same_record_and_replays() {
    let work = || {
        let mut run = Run::new(7);
        run.oxidize(1273.15, 600.0, false);
        run.polish("skin");
        run.reduce(0.05, 353.15, 600.0, "red");
        run.filter("red");
        run.test("red-solid", HYDROCHLORIC_STOCK, 0.1, "t");
        run.loss("skin", 1.0e-4, "boat");
        run.lab.record()
    };
    let first = work();
    assert_eq!(first, work());
    let text = serde_json::to_string(&first).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.record(), first);
    // Only the cuprous oxide bench takes these operations.
    let mut other = chemifacta_lab::photo::photo_lab(1).unwrap();
    assert!(
        other
            .execute(Operation::WeighCopperSample {
                lot: "ph-iron".into()
            })
            .is_err()
    );
}
