//! PET1c: the petroleum bench (crude and retort oil, rock, treatments), its
//! clock, conservation (checked by the bench on every step), the player's
//! view, replay and refusals.

use std::collections::BTreeMap;

use chemifacta_core::{
    ammonia_recovery::ContactorDesign,
    petroleum_refining::{Cut, OilOrigin, PetroleumSample, data, treat},
    sulfuric_acid::SulfurSource,
};
use chemifacta_lab::{
    Bench, ExperimentRecord, Lab, ObservationKind, Operation, StepResult, Unit, Warning, organic,
    petroleum::{
        self, ACID, CRUDE_NAPHTHENIC, CRUDE_PARAFFINIC, CRUDE_SOUR, PetroleumEvaluation,
        ROCK_CANNEL, ROCK_SHALE, SODA, WATER, operation_seconds, refusal_code,
    },
    sulfuric_acid::{AbsorberDesign, LeadChamberPilotConditions},
};
use chemifacta_process::ProcessModel;

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(lab.state(), &op).expect("a petroleum operation");
    let r = lab.execute(op).unwrap();
    assert!(
        (lab.state().elapsed_s - before - expected).abs() < 1e-6,
        "{expected}"
    );
    r
}

fn evaluation(r: &StepResult) -> &PetroleumEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Petroleum(e) => Some(&**e),
            _ => None,
        })
        .unwrap()
}

fn reading(r: &StepResult, vessel: &str, unit: Unit) -> f64 {
    r.measurements
        .iter()
        .find(|m| m.vessel == vessel && m.unit == unit)
        .unwrap_or_else(|| panic!("no {unit:?} reading of {vessel}"))
        .value
}

fn seen(r: &StepResult) -> Vec<String> {
    r.observations
        .iter()
        .find_map(|o| match &o.kind {
            ObservationKind::Petroleum(x) => Some(x.codes.clone()),
            _ => None,
        })
        .unwrap()
}

fn distil(source: &str, kg: f64, cuts: &[Cut], receivers: &[&str], residue: &str) -> Operation {
    Operation::DistillPetroleum {
        source: source.into(),
        charge_kg: kg,
        cuts: cuts.to_vec(),
        receivers: receivers.iter().map(|s| (*s).to_owned()).collect(),
        residue: residue.into(),
        slow: false,
    }
}

/// PET1e: a slow distillation into the record's three rows and the coke.
fn distil_slowly(source: &str, kg: f64, receivers: &[&str], coke: &str) -> Operation {
    Operation::DistillPetroleum {
        source: source.into(),
        charge_kg: kg,
        cuts: chemifacta_core::petroleum_refining::distill::SLOW_CUTS.to_vec(),
        receivers: receivers.iter().map(|s| (*s).to_owned()).collect(),
        residue: coke.into(),
        slow: true,
    }
}

fn observe(lot: &str) -> Operation {
    Operation::ObservePetroleum { lot: lot.into() }
}

fn weigh(lot: &str) -> Operation {
    Operation::WeighPetroleum { lot: lot.into() }
}

fn gravity(lot: &str) -> Operation {
    Operation::MeasureOilGravity { lot: lot.into() }
}

fn fire(oil: &str) -> Operation {
    Operation::FireTestOil { oil: oil.into() }
}

fn pour(from: &str, to: &str, mass_kg: f64) -> Operation {
    Operation::PourPetroleum {
        from: from.into(),
        to: to.into(),
        mass_kg,
    }
}

/// The reagent mass for the middle of a dose range, worked out as the player
/// would: from a balance reading and a gravity reading.
fn dose(lab: &mut Lab, oil: &str, range: [f64; 2], strength: f64) -> f64 {
    let kg = reading(&run(lab, weigh(oil)), oil, Unit::Kilogram);
    let sg = reading(&run(lab, gravity(oil)), oil, Unit::SpecificGravity);
    (range[0] + range[1]) / 2.0 * (kg / sg) / strength
}

fn wash(lab: &mut Lab, oil: &str, tag: &str) -> [StepResult; 2] {
    let acid_kg = dose(lab, oil, treat::acid_dose_range().unwrap(), 0.777);
    let acid = run(
        lab,
        Operation::WashOilAcid {
            oil: oil.into(),
            acid: ACID.into(),
            acid_kg,
            sludge_to: format!("sludge-{tag}"),
        },
    );
    let soda_kg = dose(lab, oil, treat::soda_dose_range().unwrap(), 0.08);
    let soda = run(
        lab,
        Operation::WashOilSoda {
            oil: oil.into(),
            soda: SODA.into(),
            soda_kg,
            spent_to: format!("spent-{tag}"),
        },
    );
    [acid, soda]
}

/// A day and a week at the bench: paraffinic crude to lamp oil and paraffin,
/// oil shale to retort oil.
fn full_run() -> (Lab, Vec<StepResult>) {
    let mut lab = petroleum::petroleum_lab(29).unwrap();
    let mut out = vec![run(&mut lab, observe(CRUDE_PARAFFINIC))];
    out.push(run(&mut lab, gravity(CRUDE_PARAFFINIC)));
    out.push(run(
        &mut lab,
        distil(
            CRUDE_PARAFFINIC,
            2.0,
            &[Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
            &["naphtha", "kerosene", "heavy"],
            "coke",
        ),
    ));
    out.push(run(&mut lab, observe("kerosene")));
    out.push(run(&mut lab, observe("coke")));
    out.extend(wash(&mut lab, "kerosene", "kerosene"));
    out.push(run(&mut lab, observe("kerosene")));
    out.push(run(&mut lab, fire("kerosene")));
    out.extend(wash(&mut lab, "naphtha", "naphtha"));
    // 3 % of naphtha by volume (about 2.6 % of the kerosene's mass).
    out.push(run(&mut lab, pour("kerosene", "lamp", 0.9)));
    out.push(run(
        &mut lab,
        pour("naphtha", "lamp", 0.9 * 0.03 * 0.702 / 0.8),
    ));
    out.push(run(&mut lab, fire("lamp")));
    out.push(run(
        &mut lab,
        Operation::PressParaffin {
            oil: "heavy".into(),
            temperature_k: 269.8,
            wax_to: "scale".into(),
            oil_to: "heavy".into(),
        },
    ));
    out.push(run(&mut lab, observe("scale")));
    out.push(run(&mut lab, weigh("scale")));
    out.push(run(
        &mut lab,
        Operation::RetortShale {
            rock: ROCK_SHALE.into(),
            charge_kg: 2.0,
            water: WATER.into(),
            oil_to: "shale-oil".into(),
            liquor_to: "liquor".into(),
            spent_to: "spent-shale".into(),
        },
    ));
    out.push(run(&mut lab, observe("shale-oil")));
    out.push(run(&mut lab, observe("liquor")));
    out.push(run(&mut lab, observe("spent-shale")));
    out.push(run(&mut lab, observe(ROCK_SHALE)));
    out.push(run(&mut lab, weigh("spent-shale")));
    out.push(run(
        &mut lab,
        distil(
            "shale-oil",
            0.19,
            &[Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
            &["shale-naphtha", "shale-kerosene", "shale-heavy"],
            "shale-coke",
        ),
    ));
    out.push(run(
        &mut lab,
        Operation::ReceivePetroleum {
            to: "field-crude".into(),
            sample: Box::new(PetroleumSample::Crude {
                origin: OilOrigin::Naphthenic,
                mass_kg: 1.5,
                fractions: [
                    ("C", 0.869),
                    ("H", 0.128),
                    ("S", 0.001),
                    ("N", 0.001),
                    ("O", 0.001),
                ]
                .into_iter()
                .map(|(e, x)| (e.to_owned(), x))
                .collect(),
            }),
        },
    ));
    out.push(run(
        &mut lab,
        Operation::ReceivePetroleum {
            to: "field-cannel".into(),
            sample: Box::new(PetroleumSample::Rock(Box::new(
                petroleum::bench_rock(OilOrigin::Cannel, 0.5).unwrap(),
            ))),
        },
    ));
    (lab, out)
}

#[test]
fn the_standard_bench_holds_its_stocks() {
    let bench = petroleum::standard_bench().unwrap();
    for id in [
        CRUDE_PARAFFINIC,
        CRUDE_NAPHTHENIC,
        CRUDE_SOUR,
        ACID,
        SODA,
        WATER,
    ] {
        assert!(bench.petroleum_lots[id].mass_kg() > 0.0, "{id}");
    }
    assert!(bench.petroleum_rocks.contains_key(ROCK_SHALE));
    assert!(bench.petroleum_rocks.contains_key(ROCK_CANNEL));
    assert_eq!(bench.instruments.len(), 4);
}

#[test]
fn a_day_at_the_bench() {
    let (lab, out) = full_run();
    assert_eq!(seen(&out[0]), ["crude_dark", "wax_on_cooling"]);
    // 45 B crude.
    assert!((reading(&out[1], CRUDE_PARAFFINIC, Unit::SpecificGravity) - 0.80).abs() < 0.003);
    let distilled = &out[2];
    let kerosene = reading(distilled, "kerosene", Unit::Kilogram);
    assert!((kerosene - 2.0 * 0.5723).abs() < 1e-3, "{kerosene}");
    assert!(matches!(
        evaluation(distilled),
        PetroleumEvaluation::Distill { .. }
    ));
    assert_eq!(seen(&out[3]), ["burning_oil_discoloured"]);
    assert_eq!(seen(&out[4]), ["still_coke"]);

    let observed: Vec<Vec<String>> = out
        .iter()
        .filter(|r| !r.observations.is_empty())
        .map(seen)
        .collect();
    assert!(observed.contains(&vec!["burning_oil_clear_pale".to_owned()]));
    assert!(observed.contains(&vec!["wax_scale".to_owned()]));
    assert!(observed.contains(&vec![
        "retort_oil_green".to_owned(),
        "wax_on_cooling".to_owned()
    ]));
    assert!(observed.contains(&vec!["ammonia_liquor".to_owned()]));
    assert!(observed.contains(&vec!["spent_shale".to_owned()]));
    assert!(observed.contains(&vec!["oil_shale".to_owned()]));

    // The fire tester reads the burning point to a few degrees F, and the
    // naphtha lowers it.
    let burning: Vec<f64> = out
        .iter()
        .flat_map(|r| &r.measurements)
        .filter(|m| m.instrument == petroleum::FIRE_TESTER)
        .map(|m| (m.value - 273.15) * 9.0 / 5.0 + 32.0)
        .collect();
    assert_eq!(burning.len(), 2);
    assert!((burning[0] - 125.0).abs() <= 3.0, "{burning:?}");
    assert!((burning[1] - 113.0).abs() <= 3.5, "{burning:?}");

    // Everything has a home.
    let state = lab.state();
    assert!(state.lots.contains_key("spent-shale"));
    assert!(state.petroleum_rocks.contains_key("field-cannel"));
    assert!(state.petroleum_lots.contains_key("field-crude"));
    assert!(!state.petroleum_lots.contains_key(CRUDE_PARAFFINIC));
    assert!(state.petroleum_rocks.contains_key(ROCK_SHALE));
    assert!(state.petroleum_lots["sludge-kerosene"].chemical_kg("H2SO4") > 0.0);
    assert!(state.petroleum_lots["spent-kerosene"].chemical_kg("Na2SO4") > 0.0);
}

#[test]
fn the_player_sees_no_composition() {
    let (_, out) = full_run();
    for r in &out {
        let seen = serde_json::to_string(&r.player_view()).unwrap();
        for secret in [
            "elements_kg",
            "chemicals_kg",
            "\"origin\"",
            "H2SO4",
            "atmosphere",
            "oil_l_per_t",
            "Petroleum(",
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
    let half = Lab::replay_prefix(&back, 9).unwrap();
    assert_eq!(half.record().steps.len(), 9);
    // Same seed and operations, same records.
    let (again, _) = full_run();
    assert_eq!(serde_json::to_string(&again.record()).unwrap(), json);
    // The record is tied to the PET1c data: a ledger pack leaves it alone,
    // a change of the yield tables or settings does not pass silently.
    assert!(
        back.manifest
            .models
            .iter()
            .any(|m| m.starts_with("PET1c-data-fnv1a64:"))
    );
    assert!(!json.contains("content_hash"));
    let mut changed = back.clone();
    let tag = changed.manifest.models.last_mut().unwrap();
    tag.push('0');
    assert!(Lab::replay(&changed).is_err());
}

#[test]
fn a_refused_operation_leaves_the_bench_as_it_was() {
    let mut lab = petroleum::petroleum_lab(7).unwrap();
    run(
        &mut lab,
        distil(
            CRUDE_PARAFFINIC,
            1.0,
            &[Cut::Naphtha, Cut::Kerosene],
            &["naphtha", "kerosene"],
            "rest",
        ),
    );
    let retort = |charge_kg, water: &str, oil_to: &str| Operation::RetortShale {
        rock: ROCK_SHALE.into(),
        charge_kg,
        water: water.into(),
        oil_to: oil_to.into(),
        liquor_to: "liquor".into(),
        spent_to: "spent".into(),
    };
    let acid = |oil: &str, acid_kg| Operation::WashOilAcid {
        oil: oil.into(),
        acid: ACID.into(),
        acid_kg,
        sludge_to: "sludge".into(),
    };
    let before = lab.state().clone();
    let steps = lab.record().steps.len();
    let refusals: Vec<(Operation, &str)> = vec![
        (
            distil(CRUDE_SOUR, 1.0, &[Cut::Naphtha], &["a"], "b"),
            "cut_absent",
        ),
        (
            distil(CRUDE_SOUR, 1.0, &[Cut::Kerosene], &["a", "c"], "b"),
            "receivers",
        ),
        (
            distil(CRUDE_SOUR, 1.0, &[Cut::Kerosene], &["kerosene"], "b"),
            "container_busy",
        ),
        (
            distil(CRUDE_SOUR, 1.0, &[Cut::Kerosene], &["a"], "a"),
            "same_container",
        ),
        (
            // The crude left in the can: its residue cannot go back into it.
            distil(CRUDE_SOUR, 1.0, &[Cut::Kerosene], &["a"], CRUDE_SOUR),
            "container_busy",
        ),
        (
            distil(CRUDE_SOUR, 3.0, &[Cut::Kerosene], &["a"], "b"),
            "short",
        ),
        (retort(6.0, WATER, "o"), "short"),
        (retort(2.0, ACID, "o"), "not_water"),
        (retort(2.0, WATER, "kerosene"), "container_busy"),
        (acid(CRUDE_SOUR, 0.05), "not_distillate"),
        (acid("kerosene", 0.4), "acid_dose"),
        (acid(ACID, 0.01), "same_container"),
        (
            Operation::WashOilSoda {
                oil: "kerosene".into(),
                soda: SODA.into(),
                soda_kg: 0.02,
                spent_to: "spent-soda".into(),
            },
            "acid_first",
        ),
        (
            Operation::PressParaffin {
                oil: "kerosene".into(),
                temperature_k: 269.8,
                wax_to: "w".into(),
                oil_to: "p".into(),
            },
            "not_wax_stock",
        ),
        (fire(CRUDE_PARAFFINIC), "not_lamp_oil"),
        (gravity(WATER), "not_oil"),
        (pour(ACID, SODA, 0.1), "mix_chemicals"),
        (pour(ACID, "kerosene", 0.1), "mix_chemicals"),
        (pour("kerosene", CRUDE_PARAFFINIC, 0.1), "mix_unrefined"),
        (pour(CRUDE_NAPHTHENIC, "rest", 0.1), "mix_unrefined"),
        (pour(ACID, ROCK_SHALE, 0.1), "container_busy"),
        (pour(ACID, ACID, 0.1), "same_container"),
        (
            Operation::ReceivePetroleum {
                to: "kerosene".into(),
                sample: Box::new(PetroleumSample::Rock(Box::new(
                    petroleum::bench_rock(OilOrigin::Cannel, 0.5).unwrap(),
                ))),
            },
            "container_busy",
        ),
        (
            Operation::ReceivePetroleum {
                to: "new".into(),
                sample: Box::new(PetroleumSample::Crude {
                    origin: OilOrigin::Shale,
                    mass_kg: 1.0,
                    fractions: BTreeMap::new(),
                }),
            },
            "composition",
        ),
    ];
    for (op, expected) in refusals {
        assert_eq!(operation_seconds(lab.state(), &op), None, "{expected}");
        let error = lab.execute(op).unwrap_err();
        assert_eq!(refusal_code(&error), Some(expected), "{error}");
        assert_eq!(lab.state(), &before, "{expected}");
        assert_eq!(lab.record().steps.len(), steps, "{expected}");
    }
    // The random stream is untouched too: the next reading is the same as
    // on a bench that met no refusal.
    let mut clean = petroleum::petroleum_lab(7).unwrap();
    run(
        &mut clean,
        distil(
            CRUDE_PARAFFINIC,
            1.0,
            &[Cut::Naphtha, Cut::Kerosene],
            &["naphtha", "kerosene"],
            "rest",
        ),
    );
    assert_eq!(
        run(&mut lab, fire("kerosene")),
        run(&mut clean, fire("kerosene"))
    );
}

#[test]
fn other_benches_keep_their_records_without_petroleum() {
    let organic = organic::organic_lab(1).unwrap();
    let json = serde_json::to_string(&organic.record()).unwrap();
    assert!(!json.contains("petroleum"));
    let bench: Bench =
        serde_json::from_str(&serde_json::to_string(&Bench::default()).unwrap()).unwrap();
    assert!(bench.petroleum_lots.is_empty() && bench.petroleum_rocks.is_empty());
    // Petroleum operations are refused elsewhere.
    let mut organic = organic::organic_lab(1).unwrap();
    assert!(organic.execute(observe("organic-ethanol")).is_err());
    assert!(organic.record().steps.is_empty());
}

#[test]
fn the_refiners_own_acid_washes_if_it_is_strong_enough() {
    let mut lab = petroleum::petroleum_lab(11).unwrap();
    run(
        &mut lab,
        distil(
            CRUDE_PARAFFINIC,
            2.0,
            &[Cut::Naphtha, Cut::Kerosene],
            &["naphtha", "kerosene"],
            "rest",
        ),
    );
    let receive = |lab: &mut Lab, to: &str, strength: f64| {
        run(
            lab,
            Operation::ReceivePetroleum {
                to: to.into(),
                sample: Box::new(PetroleumSample::Acid {
                    h2so4_kg: 0.5 * strength,
                    water_kg: 0.5 * (1.0 - strength),
                }),
            },
        )
    };
    // Room acid without a denitrating tower, and the weakest tower acid.
    let weighed = receive(&mut lab, "room-acid", 0.645);
    assert!((reading(&weighed, "room-acid", Unit::Kilogram) - 0.5).abs() < 1e-4);
    receive(&mut lab, "tower-acid", 0.753);
    let wash = |acid: &str| Operation::WashOilAcid {
        oil: "kerosene".into(),
        acid: acid.into(),
        acid_kg: 0.07,
        sludge_to: "sludge".into(),
    };
    let error = lab.execute(wash("room-acid")).unwrap_err();
    assert_eq!(refusal_code(&error), Some("acid_weak"));
    run(&mut lab, wash("tower-acid"));
    assert!((lab.state().petroleum_lots["tower-acid"].mass_kg() - 0.43).abs() < 1e-9);
    let replayed = Lab::replay(&lab.record()).unwrap();
    assert_eq!(replayed.state(), lab.state());
    for (h2so4_kg, water_kg) in [(0.0, 1.0), (-1.0, 2.0), (1.0, f64::NAN)] {
        let error = lab
            .execute(Operation::ReceivePetroleum {
                to: "nothing".into(),
                sample: Box::new(PetroleumSample::Acid { h2so4_kg, water_kg }),
            })
            .unwrap_err();
        assert_eq!(refusal_code(&error), Some("composition"));
    }
}

/// The lead-chamber works as the game builds them from the pilot's
/// conditions (the defaults): with a denitrating tower their acid can wash,
/// without one it cannot.
#[test]
fn the_acid_of_a_works_with_a_denitrating_tower_can_wash() {
    let model = ProcessModel::lead_chamber().unwrap();
    let least = data::settings()
        .unwrap()
        .treatment
        .minimum_acid_mass_fraction;
    let absorber = AbsorberDesign {
        contactor: ContactorDesign::Packed { height_m: 2.0 },
        stages: 0,
    };
    for source in [SulfurSource::Sulfur, SulfurSource::Pyrite] {
        for glover in [false, true] {
            for absorber in [None, Some(absorber)] {
                let conditions = LeadChamberPilotConditions {
                    source,
                    glover,
                    absorber,
                    ..LeadChamberPilotConditions::default()
                };
                let settings = conditions.settings(&model).unwrap();
                let strength = settings.solve(&model).unwrap().2.product_acid_mass_fraction;
                assert_eq!(
                    strength >= least,
                    glover,
                    "{source:?} {glover} {absorber:?}: {strength}"
                );
            }
        }
    }
}

#[test]
fn slow_distillation_cracks_the_whole_paraffinic_crude_only() {
    let mut lab = petroleum::petroleum_lab(31).unwrap();
    let r = run(
        &mut lab,
        distil_slowly(
            CRUDE_PARAFFINIC,
            2.0,
            &["naphtha", "kerosene", "heavy"],
            "coke",
        ),
    );
    assert!(matches!(
        evaluation(&r),
        PetroleumEvaluation::Distill { settings, run, .. }
            if settings.slow && run.vent.as_ref().is_some_and(|v| v.mass_kg() > 0.04)
    ));
    // About three quarters of the crude comes over as burning oil (before the
    // wash takes its share).
    let kg = reading(
        &run(&mut lab, weigh("kerosene")),
        "kerosene",
        Unit::Kilogram,
    );
    assert!((1.50..1.56).contains(&kg), "{kg}");
    // Washed, it burns at the standard, 110 F.
    wash(&mut lab, "kerosene", "slow");
    let point = reading(&run(&mut lab, fire("kerosene")), "kerosene", Unit::Kelvin);
    assert!((point - 316.48).abs() < 1.2, "{point}");
    // Its heavy oil gives no paraffin.
    let cold = Operation::PressParaffin {
        oil: "heavy".into(),
        temperature_k: treat::chill_temperature_k().unwrap(),
        wax_to: "wax".into(),
        oil_to: "pressed".into(),
    };
    assert_eq!(
        refusal_code(&lab.execute(cold).unwrap_err()),
        Some("cracked_wax")
    );
    // Only the whole paraffinic crude has the record.
    for source in [CRUDE_NAPHTHENIC, CRUDE_SOUR, "naphtha"] {
        let e = lab
            .execute(distil_slowly(source, 0.2, &["a", "b", "c"], "d"))
            .unwrap_err();
        assert_eq!(refusal_code(&e), Some("no_cracking_record"), "{source}");
    }
}

#[test]
fn records_of_earlier_petroleum_data_replay_and_keep_their_manifest() {
    let (lab, _) = full_run();
    let mut record = lab.record();
    let at = record
        .manifest
        .models
        .iter()
        .position(|m| m.starts_with("PET1c-data-"))
        .unwrap();
    // PET1c.1's data: replayed step by step, keeping its own version.
    record.manifest.models[at] = "PET1c-data-fnv1a64:9614db8cce90d198".into();
    let replayed = Lab::replay(&record).unwrap();
    assert_eq!(replayed.record(), record);
    assert_eq!(
        Lab::replay_prefix(&record, 3).unwrap().record().manifest,
        record.manifest
    );
    // An unknown version is refused.
    record.manifest.models[at] = "PET1c-data-fnv1a64:0000000000000000".into();
    assert!(Lab::replay(&record).is_err());
}
