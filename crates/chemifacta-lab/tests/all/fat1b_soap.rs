//! FAT1b: the soap bench (weigh, causticize, saponify, salt out, take out,
//! the soap test, titrations, observe), its clock, conservation (checked by
//! the bench on every step), the player's view, and replay.

use chemifacta_core::{
    element::ElementTable,
    soap::{
        Amounts, Ion, Level,
        analysis::{self, Method},
        causticize::CausticizeSettings,
        hardness::Lather,
        kettle::{SaltSettings, SaponifySettings},
    },
};
use chemifacta_lab::{
    ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning,
    soap::{self, SoapEvaluation, SoapObservation, operation_seconds},
};

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(&op).expect("a soap operation");
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    r
}

fn weigh(lab: &mut Lab, from: &str, to: &str, grams: f64) -> StepResult {
    run(
        lab,
        Operation::AddToSoapPot {
            from: from.into(),
            pot: to.into(),
            mass_kg: grams * 1e-3,
        },
    )
}

/// Weigh a whole lot into a pot.
fn weigh_all(lab: &mut Lab, from: &str, to: &str) -> StepResult {
    let kg = mass(lab, from);
    run(
        lab,
        Operation::AddToSoapPot {
            from: from.into(),
            pot: to.into(),
            mass_kg: kg,
        },
    )
}

fn evaluation(r: &StepResult) -> &SoapEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Soap(e) => Some(&**e),
            _ => None,
        })
        .unwrap()
}

fn seen(r: &StepResult) -> SoapObservation {
    match &r.observations[..] {
        [o] => match &o.kind {
            ObservationKind::Soap(a) => a.clone(),
            other => panic!("{other:?}"),
        },
        _ => panic!("one observation"),
    }
}

fn mass(lab: &Lab, id: &str) -> f64 {
    lab.state().lots[id].mass_kg(&elements()).unwrap()
}

/// Soda ash and slaked lime causticized, a tallow boiled with the lye,
/// salted out and taken out.
fn soap_round(lab: &mut Lab) {
    weigh(lab, soap::SODA_ASH, soap::POT, 40.0);
    weigh(lab, soap::SLAKED_LIME, soap::POT, 32.0);
    weigh(lab, soap::WATER, soap::POT, 400.0);
    let r = run(
        lab,
        Operation::CausticizeLye {
            pot: soap::POT.into(),
            lye: soap::LYE.into(),
            mud: soap::MUD.into(),
            settings: CausticizeSettings {
                temperature_k: 298.15,
                stir_s: 3600.0,
            },
        },
    );
    let SoapEvaluation::Causticize { result, .. } = evaluation(&r) else {
        panic!()
    };
    assert!(result.calcite_formed_mol / result.carbonate_mol > 0.97);
    assert!(lab.state().lots.contains_key(soap::MUD) && !lab.state().lots.contains_key(soap::POT));
    weigh(lab, soap::TALLOW, soap::KETTLE, 90.0);
    weigh_all(lab, soap::LYE, soap::KETTLE);
    assert!(!lab.state().lots.contains_key(soap::LYE));
    let r = run(
        lab,
        Operation::SaponifyKettle {
            kettle: soap::KETTLE.into(),
            settings: SaponifySettings {
                temperature_k: 373.15,
                hold_s: 2.0 * 3600.0,
            },
        },
    );
    let SoapEvaluation::Saponify { result, .. } = evaluation(&r) else {
        panic!()
    };
    assert!(result.reaction.saponified_mol > 0.25 && !result.kinetics_evaluated);
    match seen(&run(
        lab,
        Operation::ObserveSoap {
            lot: soap::KETTLE.into(),
        },
    )) {
        SoapObservation::Lot(v) => assert!(v.soap && !v.two_layers),
        other => panic!("{other:?}"),
    }
    let r = run(
        lab,
        Operation::SaltOutSoap {
            kettle: soap::KETTLE.into(),
            salt: soap::SALT.into(),
            salt_kg: 0.03,
            settings: SaltSettings {
                rest_s: 12.0 * 3600.0,
            },
        },
    );
    assert_eq!(r.measurements[0].unit, Unit::Kilogram);
    match seen(&run(
        lab,
        Operation::ObserveSoap {
            lot: soap::KETTLE.into(),
        },
    )) {
        SoapObservation::Lot(v) => assert!(v.two_layers),
        other => panic!("{other:?}"),
    }
    run(
        lab,
        Operation::TakeOutSoap {
            kettle: soap::KETTLE.into(),
            soap: soap::SOAP.into(),
            spent_lye: soap::SPENT_LYE.into(),
        },
    );
}

#[test]
fn the_standard_soap_bench_from_soda_ash_to_soap() {
    let e = elements();
    let mut lab = soap::soap_lab(11).unwrap();
    soap_round(&mut lab);
    let soap_lot = Amounts::of(&lab.state().lots[soap::SOAP], &e).unwrap();
    let spent = Amounts::of(&lab.state().lots[soap::SPENT_LYE], &e).unwrap();
    assert!(soap_lot.soap_kg(&e).unwrap() > 0.05);
    assert!(spent.glycerol > soap_lot.glycerol && spent.ion(Ion::Chloride) > 0.0);
    // Titrate the soap: the readings give the values; the player sees
    // readings only.
    let r = run(
        &mut lab,
        Operation::TitrateLot {
            lot: soap::SOAP.into(),
            sample_kg: 0.002,
            method: Method::Saponification,
        },
    );
    let readings: Vec<_> = r
        .measurements
        .iter()
        .filter(|m| m.unit == Unit::CubicMetre)
        .map(|m| m.value)
        .collect();
    assert_eq!(readings.len(), 2);
    let SoapEvaluation::Titrate { result, .. } = evaluation(&r) else {
        panic!()
    };
    let from =
        analysis::saponification_value_from_readings(readings[1], readings[0], 0.002, &e).unwrap();
    // The burette's reading error (division 0.05 mL, +-0.02 mL) on the
    // difference.
    assert!((from - result.value_mg_koh_per_g).abs() < 3.0, "{from}");
    let text = serde_json::to_string(&r.player_view()).unwrap();
    for secret in ["C18H", "Na+", "OH-", "glycerol", "value_mg_koh", "mol"] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    run(
        &mut lab,
        Operation::TitrateLot {
            lot: soap::SOAP.into(),
            sample_kg: 0.002,
            method: Method::FreeAlkali,
        },
    );
    // Clark's test of the standard hard water with the soap test.
    weigh(&mut lab, soap::HARD_WATER, soap::BOTTLE, 100.0);
    let mut used: f64 = 0.0;
    let mut curd = false;
    loop {
        let r = run(
            &mut lab,
            Operation::DoseSoapSolution {
                bottle: soap::BOTTLE.into(),
                solution: soap::SOAP_TEST.into(),
                mass_kg: 0.0005,
            },
        );
        used += 0.5;
        assert_eq!(r.measurements[0].unit, Unit::CubicMetre);
        let SoapObservation::Lather { lather, curd: c } = seen(&r) else {
            panic!()
        };
        curd |= c;
        if lather == Lather::Persists {
            break;
        }
        assert!(used < 40.0);
    }
    // The 16-degree standard: Clark's 32 measures per 100 of water.
    assert!(curd && (used - 32.0).abs() < 0.6, "{used}");
    // The soap made on the bench, dissolved, also curdles in hard water.
    weigh(&mut lab, soap::SOAP, soap::SOLUTION, 2.0);
    weigh(&mut lab, soap::WATER, soap::SOLUTION, 200.0);
    weigh(&mut lab, soap::MAGNESIA_WATER, "soap-bottle-2", 100.0);
    let r = run(
        &mut lab,
        Operation::DoseSoapSolution {
            bottle: "soap-bottle-2".into(),
            solution: soap::SOLUTION.into(),
            mass_kg: 0.005,
        },
    );
    assert!(matches!(
        seen(&r),
        SoapObservation::Lather { curd: true, .. }
    ));
    match seen(&run(
        &mut lab,
        Operation::ObserveSoap {
            lot: soap::MUD.into(),
        },
    )) {
        SoapObservation::Lot(v) => assert!(v.sediment && v.oil == Level::None),
        other => panic!("{other:?}"),
    }
    // The record round-trips and replays step by step, also in part.
    let record = lab.record();
    let json = serde_json::to_string(&record).unwrap();
    let back: ExperimentRecord = serde_json::from_str(&json).unwrap();
    assert_eq!(back, record);
    let replayed = Lab::replay(&back).unwrap();
    assert_eq!(replayed.state(), lab.state());
    let prefix = Lab::replay_prefix(&back, 6).unwrap();
    assert_eq!(prefix.record().steps.len(), 6);
    // Deterministic: the same seed and operations give the same bench.
    let mut again = soap::soap_lab(11).unwrap();
    soap_round(&mut again);
    let mut first = soap::soap_lab(11).unwrap();
    soap_round(&mut first);
    assert_eq!(again.state(), first.state());
}

#[test]
fn refusals_leave_the_bench_unchanged() {
    let mut lab = soap::soap_lab(3).unwrap();
    weigh(&mut lab, soap::SODA_ASH, soap::POT, 40.0);
    weigh(&mut lab, soap::SLAKED_LIME, soap::POT, 32.0);
    weigh(&mut lab, soap::WATER, soap::POT, 400.0);
    weigh(&mut lab, soap::TALLOW, soap::KETTLE, 50.0);
    for op in [
        // Above boiling: outside the constants' range (FAT1b.1: to 100 C).
        Operation::CausticizeLye {
            pot: soap::POT.into(),
            lye: soap::LYE.into(),
            mud: soap::MUD.into(),
            settings: CausticizeSettings {
                temperature_k: 383.15,
                stir_s: 3600.0,
            },
        },
        // Lye and mud into the same container.
        Operation::CausticizeLye {
            pot: soap::POT.into(),
            lye: soap::LYE.into(),
            mud: soap::LYE.into(),
            settings: CausticizeSettings {
                temperature_k: 298.15,
                stir_s: 3600.0,
            },
        },
        Operation::TakeOutSoap {
            kettle: soap::KETTLE.into(),
            soap: soap::SOAP.into(),
            spent_lye: soap::SPENT_LYE.into(),
        },
        Operation::TitrateLot {
            lot: soap::TALLOW.into(),
            sample_kg: 0.02,
            method: Method::Acid,
        },
        // The kettle holds no water to test.
        Operation::DoseSoapSolution {
            bottle: soap::KETTLE.into(),
            solution: soap::SOAP_TEST.into(),
            mass_kg: 0.001,
        },
        Operation::AddToSoapPot {
            from: soap::TALLOW.into(),
            pot: soap::KETTLE.into(),
            mass_kg: 10.0,
        },
        // Salting out with water.
        Operation::SaltOutSoap {
            kettle: soap::KETTLE.into(),
            salt: soap::WATER.into(),
            salt_kg: 0.01,
            settings: SaltSettings { rest_s: 0.0 },
        },
    ] {
        let before = lab.state().clone();
        assert!(lab.execute(op.clone()).is_err(), "{op:?}");
        assert_eq!(lab.state(), &before);
    }
    // Soap operations on another bench are refused.
    let mut lime = chemifacta_lab::lime::lime_lab(1).unwrap();
    assert!(
        lime.execute(Operation::ObserveSoap {
            lot: chemifacta_lab::lime::LIMESTONE.into()
        })
        .is_err()
    );
    // A lime bench's record does not carry the soap bench's tag.
    assert!(!lime.manifest().models.iter().any(|m| m == soap::MODEL_TAG));
}

#[test]
fn acid_value_and_the_soap_kept_whole() {
    let e = elements();
    let mut lab = soap::soap_lab(5).unwrap();
    // The tallow's free acid (1 % of its chains, provisional): about 2 mg
    // KOH/g from the reading.
    let r = run(
        &mut lab,
        Operation::TitrateLot {
            lot: soap::TALLOW.into(),
            sample_kg: 0.005,
            method: Method::Acid,
        },
    );
    let v = r
        .measurements
        .iter()
        .find(|m| m.unit == Unit::CubicMetre)
        .unwrap()
        .value;
    let av = analysis::acid_value_from_reading(v, 0.005, &e).unwrap();
    assert!((1.5..2.5).contains(&av), "{av}");
    // A cold soap: boiled, not salted, taken out whole with its glycerol.
    weigh(&mut lab, soap::COCONUT_OIL, soap::KETTLE, 50.0);
    weigh(&mut lab, soap::SODA_ASH, soap::POT, 20.0);
    weigh(&mut lab, soap::SLAKED_LIME, soap::POT, 16.0);
    weigh(&mut lab, soap::WATER, soap::POT, 300.0);
    run(
        &mut lab,
        Operation::CausticizeLye {
            pot: soap::POT.into(),
            lye: soap::LYE.into(),
            mud: soap::MUD.into(),
            // FAT1b.1: the historical boiling causticizing.
            settings: CausticizeSettings {
                temperature_k: 373.15,
                stir_s: 1800.0,
            },
        },
    );
    weigh_all(&mut lab, soap::LYE, soap::KETTLE);
    run(
        &mut lab,
        Operation::SaponifyKettle {
            kettle: soap::KETTLE.into(),
            settings: SaponifySettings {
                temperature_k: 353.15,
                hold_s: 3600.0,
            },
        },
    );
    let glycerol = Amounts::of(&lab.state().lots[soap::KETTLE], &e)
        .unwrap()
        .glycerol;
    let r = run(
        &mut lab,
        Operation::TakeOutSoap {
            kettle: soap::KETTLE.into(),
            soap: soap::SOAP.into(),
            spent_lye: soap::SPENT_LYE.into(),
        },
    );
    let SoapEvaluation::TakeOut { result, .. } = evaluation(&r) else {
        panic!()
    };
    assert!(result.spent_lye.is_none() && !lab.state().lots.contains_key(soap::SPENT_LYE));
    let kept = Amounts::of(&lab.state().lots[soap::SOAP], &e).unwrap();
    assert!((kept.glycerol - glycerol).abs() < 1e-15 && glycerol > 0.0);
    // Its free alkali, if any, reads from the burette and as Fraction.
    let r = run(
        &mut lab,
        Operation::TitrateLot {
            lot: soap::SOAP.into(),
            sample_kg: 0.002,
            method: Method::FreeAlkali,
        },
    );
    assert!(r.measurements.iter().any(|m| m.unit == Unit::CubicMetre));
    let fa = r
        .measurements
        .iter()
        .find(|m| m.instrument == soap::FREE_ALKALI)
        .unwrap();
    assert_eq!(fa.unit, Unit::Fraction);
    assert_eq!(fa.calibration, chemifacta_lab::Calibration::Calibrated);
    assert!(fa.value > 0.0 && fa.maximum_error >= fa.standard_uncertainty);
    // FAT1c analytical measurements: SV on tallow and AV on tallow match readings,
    // while Acid on alkaline lye ends at once with no analytical reading.
    let sv_step = run(
        &mut lab,
        Operation::TitrateLot {
            lot: soap::TALLOW.into(),
            sample_kg: 0.002,
            method: Method::Saponification,
        },
    );
    let sv = sv_step
        .measurements
        .iter()
        .find(|m| m.instrument == soap::SAPONIFICATION_VALUE)
        .unwrap();
    assert_eq!(sv.unit, Unit::MilligramKohPerGram);
    assert_eq!(sv.calibration, chemifacta_lab::Calibration::Calibrated);
    assert!((sv.value - 195.0).abs() < 15.0, "{}", sv.value);
    let av_step = run(
        &mut lab,
        Operation::TitrateLot {
            lot: soap::TALLOW.into(),
            sample_kg: 0.005,
            method: Method::Acid,
        },
    );
    let av = av_step
        .measurements
        .iter()
        .find(|m| m.instrument == soap::ACID_VALUE)
        .unwrap();
    assert_eq!(av.unit, Unit::MilligramKohPerGram);
    assert!((av.value - 2.0).abs() < 1.0, "{}", av.value);
    let at_once = run(
        &mut lab,
        Operation::TitrateLot {
            lot: soap::SOAP.into(),
            sample_kg: 0.002,
            method: Method::Acid,
        },
    );
    assert!(
        !at_once
            .measurements
            .iter()
            .any(|m| m.instrument == soap::ACID_VALUE)
    );
}
