//! HP1e bench: the retort, ammonia oxidation, wash bottles, the soda bottle,
//! titrations and the hydrometer; readings only, RT1 times, replay,
//! determinism and refusal codes.

use chemifacta_core::{
    element::ElementTable,
    nitric::{molar_mass_kg, oxidation::Heating},
};
use chemifacta_lab::{
    ExperimentRecord, Lab, Measurement, ObservationKind, Operation, StepResult, Warning,
    nitric::{
        self, ACID_FRACTION, ALKALI_BURETTE, AMMONIA, DENSITY_FRACTION, DRIED_SODA_NITRE,
        FREE_ACID_FRACTION, GAUZE, NitricEvaluation, NitricObservation, RETORT_POT, SAMPLE,
        SODA_ASH, SULFURIC_ACID, WATER, nitric_lab, operation_seconds, refusal_code,
    },
};

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let expected = operation_seconds(&op).expect("every operation has a duration");
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(op.clone())
        .unwrap_or_else(|e| panic!("{op:?}: {e}"));
    assert!(
        (lab.state().elapsed_s - before - expected).abs() < 1e-6,
        "{op:?}"
    );
    r
}

fn refused(lab: &mut Lab, op: Operation) -> String {
    let before = serde_json::to_string(&lab.record()).unwrap();
    let error = lab.execute(op.clone()).expect_err("refused");
    // A refusal changes nothing.
    assert_eq!(
        before,
        serde_json::to_string(&lab.record()).unwrap(),
        "{op:?}"
    );
    refusal_code(&error).unwrap_or_else(|| panic!("{op:?}: {error}"))
}

fn truth(r: &StepResult) -> &NitricEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Nitric(e) => Some(e.as_ref()),
            _ => None,
        })
        .expect("backend evaluation")
}

fn named<'a>(r: &'a StepResult, instrument: &str) -> &'a Measurement {
    r.measurements
        .iter()
        .find(|m| m.instrument == instrument)
        .unwrap_or_else(|| panic!("no reading {instrument}: {:?}", r.measurements))
}

fn at<'a>(r: &'a StepResult, vessel: &str) -> &'a Measurement {
    r.measurements
        .iter()
        .find(|m| m.vessel == vessel)
        .unwrap_or_else(|| panic!("no reading at {vessel}"))
}

fn seen(r: &StepResult) -> NitricObservation {
    match r.observations[0].kind {
        ObservationKind::Nitric(o) => o,
        ref other => panic!("{other:?}"),
    }
}

fn within(m: &Measurement, value: f64) {
    assert!(
        (m.value - value).abs() <= m.maximum_error + 1e-12,
        "{}: {} (±{}) against {value}",
        m.instrument,
        m.value,
        m.maximum_error
    );
}

fn lot_kg(lab: &Lab, id: &str) -> f64 {
    lab.state().lots[id]
        .mass_kg(&ElementTable::builtin().unwrap())
        .unwrap()
}

/// Dried nitre and 92 % acid at 0.838 mol H2SO4 per mol NaNO3.
fn retort(nitre_kg: f64, pot_k: f64, tag: &str) -> Operation {
    let e = ElementTable::builtin().unwrap();
    let m = |f: &str| molar_mass_kg(f, &e).unwrap();
    let acid_kg = 0.838 * 0.980 * nitre_kg / m("NaNO3") * m("H2SO4") / 0.92;
    Operation::NitricRetort {
        nitre: DRIED_SODA_NITRE.into(),
        nitre_kg,
        acid: SULFURIC_ACID.into(),
        acid_kg,
        pot_temperature_k: pot_k,
        condenser_temperature_k: 288.15,
        distillate_into: format!("acid{tag}"),
        cake_into: format!("cake{tag}"),
        gas_into: format!("fumes{tag}"),
    }
}

fn oxidize(ammonia_mol: f64, fraction: f64, heating: Heating, tag: &str) -> Operation {
    Operation::NitricOxidizeAmmonia {
        ammonia: AMMONIA.into(),
        ammonia_mol,
        air_mol: ammonia_mol * (1.0 - fraction) / fraction,
        heating,
        cooled_temperature_k: 298.15,
        gas_into: format!("gas{tag}"),
        water_into: format!("condensate{tag}"),
    }
}

fn absorb(gas: &str, bottles: u32, water_kg: f64, air_mol: f64, tag: &str) -> Operation {
    Operation::NitricAbsorbGas {
        gas: gas.into(),
        air_mol,
        bottles,
        absorbent: WATER.into(),
        absorbent_kg: water_kg,
        water_temperature_k: 298.15,
        acid_into: format!("weak{tag}"),
        tail_into: format!("tail{tag}"),
    }
}

fn soda(gas: &str, soda_kg: f64, water_kg: f64, tag: &str) -> Operation {
    Operation::NitricSodaBottle {
        gas: gas.into(),
        soda: SODA_ASH.into(),
        soda_kg,
        water: WATER.into(),
        water_kg,
        temperature_k: 298.15,
        liquor_into: format!("liquor{tag}"),
        gas_into: format!("last{tag}"),
    }
}

fn titrate(lot: &str, sample_kg: f64) -> Operation {
    Operation::NitricTitrate {
        lot: lot.into(),
        sample_kg,
    }
}

fn observe(target: &str) -> Operation {
    Operation::NitricObserve {
        target: target.into(),
    }
}

fn electric() -> Heating {
    Heating::Electric { gauze_k: 1073.15 }
}

#[test]
fn nitre_is_distilled_and_the_acid_read_on_the_bench() {
    let mut lab = nitric_lab(7).unwrap();
    let r = run(&mut lab, retort(0.2, 523.15, ""));
    let NitricEvaluation::Retort { result, .. } = truth(&r) else {
        panic!("retort truth");
    };
    let e = ElementTable::builtin().unwrap();
    let strength = result.distillate.mass_fraction(&e).unwrap();
    let free = result.cake.free_acid_fraction(&e).unwrap();
    within(at(&r, RETORT_POT), 523.15);
    within(at(&r, "acid"), lot_kg(&lab, "acid"));
    within(at(&r, "cake"), lot_kg(&lab, "cake"));
    assert!(matches!(
        seen(&run(&mut lab, observe("acid"))),
        NitricObservation::Acid { fumes: true }
    ));
    assert_eq!(
        seen(&run(&mut lab, observe("cake"))),
        NitricObservation::Solid
    );
    assert_eq!(
        seen(&run(&mut lab, observe("fumes"))),
        NitricObservation::Gas { brown: true }
    );
    let held = lot_kg(&lab, "acid");
    let r = run(
        &mut lab,
        Operation::NitricHydrometer {
            lot: "acid".into(),
            temperature_k: 288.15,
        },
    );
    within(named(&r, DENSITY_FRACTION), strength);
    // The hydrometer gives the sample back.
    assert_eq!(lot_kg(&lab, "acid"), held);
    let r = run(&mut lab, titrate("acid", 0.0015));
    within(named(&r, ACID_FRACTION), strength);
    within(at(&r, SAMPLE), 0.0015);
    assert!(at(&r, ALKALI_BURETTE).value > 0.0);
    assert!((held - lot_kg(&lab, "acid") - 0.0015).abs() < 1e-12);
    let r = run(&mut lab, titrate("cake", 0.004));
    within(named(&r, FREE_ACID_FRACTION), free);
    let r = run(&mut lab, titrate(SULFURIC_ACID, 0.0015));
    within(named(&r, FREE_ACID_FRACTION), 0.92);
    // The nitre fumes are left in a jar and can be washed out.
    run(&mut lab, absorb("fumes", 2, 0.005, 0.05, "-fumes"));
    let text = serde_json::to_string(&lab.record()).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(
        serde_json::to_string(replayed.state()).unwrap(),
        serde_json::to_string(lab.state()).unwrap()
    );
    let prefix = Lab::replay_prefix(&back, 2).unwrap();
    assert_eq!(prefix.record().steps.len(), 2);
}

#[test]
fn ammonia_is_burnt_to_acid_and_the_rest_taken_by_soda() {
    let mut lab = nitric_lab(3).unwrap();
    let r = run(&mut lab, oxidize(0.11, 0.11, Heating::Unheated, ""));
    let NitricEvaluation::Oxidize {
        result, drawn_mol, ..
    } = truth(&r)
    else {
        panic!("oxidation truth");
    };
    assert!(drawn_mol["N"] > 0.0 && drawn_mol["O"] > 0.0);
    within(at(&r, GAUZE), result.gauze_k);
    assert!((lab.state().nitric_gases[AMMONIA].amounts.ammonia - 4.89).abs() < 1e-9);
    assert_eq!(
        seen(&run(&mut lab, observe("gas"))),
        NitricObservation::Gas { brown: true }
    );
    assert_eq!(
        seen(&run(&mut lab, observe("condensate"))),
        NitricObservation::Liquid
    );
    let r = run(&mut lab, absorb("gas", 3, 0.010, 0.2, ""));
    let NitricEvaluation::Absorb { result: towers, .. } = truth(&r) else {
        panic!("tower truth");
    };
    assert!((towers.efficiency - 0.875).abs() < 1e-12);
    let strength = towers.acid_mass_fraction;
    within(at(&r, "weak"), lot_kg(&lab, "weak"));
    assert!(matches!(
        seen(&run(&mut lab, observe("weak"))),
        NitricObservation::Acid { fumes: false }
    ));
    let r = run(&mut lab, titrate("weak", 0.0015));
    within(named(&r, ACID_FRACTION), strength);
    // Too little of it to float the hydrometer.
    assert_eq!(
        refused(
            &mut lab,
            Operation::NitricHydrometer {
                lot: "weak".into(),
                temperature_k: 293.15,
            }
        ),
        "sample_too_small"
    );
    let r = run(&mut lab, soda("tail", 0.005, 0.030, ""));
    let NitricEvaluation::SodaBottle { result: bottle, .. } = truth(&r) else {
        panic!("soda truth");
    };
    assert!(bottle.liquor.sodium_nitrite > 0.0 && bottle.liquor.sodium_nitrate > 0.0);
    assert_eq!(
        seen(&run(&mut lab, observe("last"))),
        NitricObservation::Gas { brown: false }
    );
    run(&mut lab, Operation::NitricVentGas { gas: "last".into() });
    assert!(!lab.state().nitric_gases.contains_key("last"));
    // Weak acid can go back into the bottles to be made stronger.
    run(&mut lab, oxidize(0.1, 0.10, electric(), "2"));
    let before = strength;
    let kg = lot_kg(&lab, "weak");
    let r = run(
        &mut lab,
        Operation::NitricAbsorbGas {
            gas: "gas2".into(),
            air_mol: 0.2,
            bottles: 1,
            absorbent: "weak".into(),
            absorbent_kg: kg,
            water_temperature_k: 283.15,
            acid_into: "stronger".into(),
            tail_into: "tail2".into(),
        },
    );
    let NitricEvaluation::Absorb { result: again, .. } = truth(&r) else {
        panic!("tower truth");
    };
    assert!(again.acid_mass_fraction > before && again.acid_mass_fraction <= 0.65);
}

#[test]
fn the_screen_gets_no_true_compositions() {
    let mut lab = nitric_lab(2).unwrap();
    let steps = [
        retort(0.2, 473.15, ""),
        oxidize(0.1, 0.10, electric(), ""),
        absorb("gas", 3, 0.012, 0.2, ""),
        soda("tail", 0.005, 0.030, ""),
        titrate("acid", 0.001),
    ];
    for op in steps {
        let view = serde_json::to_string(&run(&mut lab, op).player_view()).unwrap();
        for hidden in [
            "yield_to_nitric_oxide",
            "second_stage",
            "nitric_oxide",
            "mass_fraction",
            "sodium_nitrite",
            "drawn_mol",
            "drained_mol",
        ] {
            assert!(!view.contains(hidden), "{hidden}: {view}");
        }
    }
}

#[test]
fn the_same_seed_and_steps_give_the_same_record() {
    let make = || {
        let mut lab = nitric_lab(11).unwrap();
        run(&mut lab, retort(0.3, 493.15, ""));
        run(
            &mut lab,
            oxidize(0.2, 0.09, Heating::Preheated { feed_k: 473.15 }, ""),
        );
        run(&mut lab, absorb("gas", 4, 0.025, 0.4, ""));
        run(&mut lab, soda("tail", 0.01, 0.06, ""));
        run(&mut lab, titrate("cake", 0.003));
        serde_json::to_string(&lab.record()).unwrap()
    };
    let text = make();
    assert_eq!(text, make());
    let back: ExperimentRecord = serde_json::from_str(&text).unwrap();
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(serde_json::to_string(&replayed.record()).unwrap(), text);
}

#[test]
fn refusals_have_codes_and_change_nothing() {
    let mut lab = nitric_lab(4).unwrap();
    assert_eq!(
        refused(&mut lab, retort(0.6, 473.15, "")),
        "charge_too_large"
    );
    assert_eq!(
        refused(&mut lab, retort(0.2, 573.15, "")),
        "temperature_range"
    );
    let mut swapped = retort(0.2, 473.15, "");
    if let Operation::NitricRetort { nitre, acid, .. } = &mut swapped {
        std::mem::swap(nitre, acid);
    }
    assert_eq!(refused(&mut lab, swapped), "wrong_stock");
    let mut same = retort(0.2, 473.15, "");
    if let Operation::NitricRetort { cake_into, .. } = &mut same {
        *cake_into = WATER.into();
    }
    assert_eq!(refused(&mut lab, same), "occupied");
    assert_eq!(
        refused(&mut lab, oxidize(0.1, 0.13, electric(), "")),
        "explosive_mixture"
    );
    assert_eq!(
        refused(&mut lab, oxidize(0.1, 0.07, electric(), "")),
        "composition_range"
    );
    assert_eq!(
        refused(&mut lab, oxidize(0.1, 0.09, Heating::Unheated, "")),
        "temperature_range"
    );
    assert_eq!(
        refused(&mut lab, oxidize(1.5, 0.10, electric(), "")),
        "charge_too_large"
    );
    run(&mut lab, retort(0.2, 523.15, ""));
    run(&mut lab, oxidize(0.1, 0.10, electric(), ""));
    assert_eq!(
        refused(&mut lab, absorb("gas", 8, 0.02, 0.0, "")),
        "oxygen_short"
    );
    assert_eq!(
        refused(&mut lab, absorb("gas", 9, 0.02, 0.2, "")),
        "towers_range"
    );
    assert_eq!(
        refused(&mut lab, absorb("gas", 6, 0.004, 0.2, "")),
        "acid_too_strong"
    );
    assert_eq!(
        refused(&mut lab, soda("gas", 0.0001, 0.03, "")),
        "soda_short"
    );
    assert_eq!(
        refused(&mut lab, soda("gas", 0.01, 0.01, "")),
        "composition_range"
    );
    assert_eq!(refused(&mut lab, titrate(WATER, 0.001)), "not_titratable");
    assert_eq!(refused(&mut lab, titrate("acid", 0.01)), "sample_measure");
    assert_eq!(refused(&mut lab, titrate("cake", 0.0)), "sample_measure");
    let float = |lot: &str, temperature_k: f64| Operation::NitricHydrometer {
        lot: lot.into(),
        temperature_k,
    };
    assert_eq!(
        refused(&mut lab, float(SULFURIC_ACID, 293.15)),
        "not_nitric_acid"
    );
    assert_eq!(
        refused(&mut lab, float("acid", 308.15)),
        "temperature_range"
    );
    // A jar without nitrogen oxides.
    run(&mut lab, absorb("gas", 8, 0.02, 0.2, "-all"));
    run(&mut lab, soda("tail-all", 0.005, 0.03, ""));
    assert_eq!(
        refused(&mut lab, soda("last", 0.005, 0.03, "-again")),
        "no_nitrogen_oxides"
    );
    // More water than there is.
    run(&mut lab, oxidize(0.1, 0.10, electric(), "3"));
    assert_eq!(
        refused(&mut lab, absorb("gas3", 3, 100.0, 0.2, "3")),
        "short"
    );
    // The nitric operations belong to the nitric bench.
    let mut other = chemifacta_lab::high_pressure::high_pressure_lab(1).unwrap();
    assert!(other.execute(observe("x")).is_err());
}

#[test]
fn other_benches_do_not_carry_gas_jars() {
    let lab = chemifacta_lab::high_pressure::high_pressure_lab(1).unwrap();
    let text = serde_json::to_string(&lab.record()).unwrap();
    assert!(!text.contains("nitric_gases"));
    let bench = nitric::standard_bench().unwrap();
    assert_eq!(bench.nitric_gases.len(), 1);
    assert_eq!(bench.lots.len(), 4);
}

#[test]
fn times_follow_the_apparatus() {
    let one = operation_seconds(&absorb("g", 1, 0.01, 0.0, "")).unwrap();
    let eight = operation_seconds(&absorb("g", 8, 0.01, 0.0, "")).unwrap();
    assert!((eight - one - 7.0 * 900.0).abs() < 1e-9);
    let small = operation_seconds(&oxidize(0.1, 0.1, electric(), "")).unwrap();
    let large = operation_seconds(&oxidize(1.0, 0.1, electric(), "")).unwrap();
    assert!(large > small);
    assert_eq!(
        operation_seconds(&Operation::HpAnalyseGas { gas: "g".into() }),
        None
    );
}

#[test]
fn acid_is_poured_together_until_the_hydrometer_floats() {
    let mut lab = nitric_lab(11).unwrap();
    run(&mut lab, retort(0.12, 523.15, "1"));
    run(&mut lab, retort(0.12, 523.15, "2"));
    let float = Operation::NitricHydrometer {
        lot: "acid1".into(),
        temperature_k: 288.15,
    };
    assert_eq!(refused(&mut lab, float.clone()), "sample_too_small");
    let pour = |from: &str, into: &str| Operation::NitricPour {
        from: from.into(),
        into: into.into(),
    };
    assert_eq!(refused(&mut lab, pour("acid1", "acid1")), "occupied");
    assert_eq!(refused(&mut lab, pour(WATER, "acid1")), "not_nitric_acid");
    assert_eq!(refused(&mut lab, pour("acid1", WATER)), "not_nitric_acid");
    let e = ElementTable::builtin().unwrap();
    let held = |lab: &Lab| {
        ["acid1", "acid2"]
            .iter()
            .filter_map(|id| lab.state().lots.get(*id))
            .map(|lot| lot.element_mol(&e).unwrap())
            .fold(
                std::collections::BTreeMap::<String, f64>::new(),
                |mut sum, part| {
                    for (k, v) in part {
                        *sum.entry(k).or_default() += v;
                    }
                    sum
                },
            )
    };
    let before = held(&lab);
    let mass = lot_kg(&lab, "acid1") + lot_kg(&lab, "acid2");
    run(&mut lab, pour("acid2", "acid1"));
    assert!(!lab.state().lots.contains_key("acid2"));
    assert!((lot_kg(&lab, "acid1") - mass).abs() < 1e-12);
    for (element, mol) in held(&lab) {
        assert!((mol - before[&element]).abs() < 1e-12, "{element}");
    }
    let r = run(&mut lab, float);
    assert!(
        r.measurements
            .iter()
            .any(|m| m.instrument == DENSITY_FRACTION)
    );
    let back: ExperimentRecord =
        serde_json::from_str(&serde_json::to_string(&lab.record()).unwrap()).unwrap();
    assert_eq!(
        serde_json::to_string(Lab::replay(&back).unwrap().state()).unwrap(),
        serde_json::to_string(lab.state()).unwrap()
    );
}

#[test]
fn a_titration_has_its_blank_even_when_it_used_the_sample_up() {
    let mut lab = nitric_lab(12).unwrap();
    run(&mut lab, oxidize(0.01, 0.10, electric(), ""));
    run(&mut lab, absorb("gas", 6, 0.0012, 0.05, "-small"));
    let kg = lot_kg(&lab, "weak-small");
    assert!(kg < 0.002, "{kg}");
    let whole = titrate("weak-small", kg);
    let r = run(&mut lab, whole.clone());
    assert!(!lab.state().lots.contains_key("weak-small"));
    let sample = named(&r, ACID_FRACTION).value;
    assert!(sample > 0.1, "{sample}");
    let blank = Operation::Blank {
        of: Box::new(whole),
    };
    let held = serde_json::to_string(&lab.state().lots).unwrap();
    let before = lab.state().elapsed_s;
    let r = lab.execute(blank).unwrap();
    // Nothing is used up; the blank takes the titration's time.
    assert_eq!(held, serde_json::to_string(&lab.state().lots).unwrap());
    assert!(
        (lab.state().elapsed_s - before - operation_seconds(&titrate("x", kg)).unwrap()).abs()
            < 1e-6
    );
    let instruments: Vec<&str> = r
        .measurements
        .iter()
        .map(|m| m.instrument.as_str())
        .collect();
    assert_eq!(instruments, [nitric::BURETTE, ACID_FRACTION]);
    for m in &r.measurements {
        within(m, 0.0);
    }
    // A blank of a titration not run takes its kind from the sample.
    run(&mut lab, retort(0.2, 523.15, ""));
    let r = lab
        .execute(Operation::Blank {
            of: Box::new(titrate("cake", 0.004)),
        })
        .unwrap();
    assert!(
        r.measurements
            .iter()
            .any(|m| m.instrument == FREE_ACID_FRACTION)
    );
    let back: ExperimentRecord =
        serde_json::from_str(&serde_json::to_string(&lab.record()).unwrap()).unwrap();
    assert_eq!(
        serde_json::to_string(Lab::replay(&back).unwrap().state()).unwrap(),
        serde_json::to_string(lab.state()).unwrap()
    );
}
