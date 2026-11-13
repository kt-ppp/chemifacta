use chemifacta_lab::{Calibration, Measurement, Unit, ammonia_recovery::*};
use chemifacta_research::*;
use std::collections::BTreeMap;

fn conditions() -> RecoveryConditions {
    RecoveryConditions {
        contactor: Some(ContactorDesign::BubbleCapTray),
        stages: 4,
        temperature_k: 353.15,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 600.0,
        ..Default::default()
    }
}
fn metadata(id: u64) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day: id,
            second_of_day: 0,
        },
        purpose: "test".into(),
        method: "flow-assay".into(),
        aliquot: format!("campaign-{id}"),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}
fn reading(value: f64) -> Measurement {
    Measurement {
        vessel: "factory".into(),
        instrument: FACTORY_RECOVERY.into(),
        time_s: 3600.0,
        value,
        unit: Unit::Fraction,
        resolution: 0.001,
        standard_uncertainty: 0.001 / 12.0_f64.sqrt(),
        maximum_error: 0.0005,
        calibration: Calibration::Calibrated,
    }
}
fn query(c: RecoveryConditions) -> RecoveryPredictionQuery {
    RecoveryPredictionQuery {
        conditions: c,
        scope: RecoveryPredictionScope::Total,
        feed_water_kg: 10.0,
        feed_ammonia_mol_per_kg_water: 0.1,
    }
}
fn insert(n: &mut Notebook, id: u64, c: RecoveryConditions, value: f64) {
    n.insert_recovery_factory(c, 10.0, 0.1, reading(value), metadata(id))
        .unwrap();
}
fn estimate(p: RecoveryPrediction) -> (f64, f64, f64, Vec<RecordId>) {
    let RecoveryPrediction::Estimate {
        fraction,
        standard_uncertainty,
        maximum_error,
        records,
    } = p
    else {
        panic!("{p:?}")
    };
    (fraction, standard_uncertainty, maximum_error, records)
}

#[test]
fn no_record_never_discloses_true_recovery_and_stripping_is_not_total() {
    let mut n = Notebook::default();
    let c = conditions();
    assert_eq!(
        n.predict_recovery(&query(c)),
        RecoveryPrediction::Unmeasured
    );
    assert!(
        n.recovery_prediction_queries(RecoveryPredictionScope::Total)
            .is_empty()
    );
    let mut lab = recovery_lab(1).unwrap();
    run_test_tower(&mut lab, &c).unwrap();
    n.insert_recovery_lab(&lab.record(), metadata(1)).unwrap();
    assert_eq!(
        n.predict_recovery(&query(c)),
        RecoveryPrediction::Unmeasured
    );
    let mut q = query(c);
    q.scope = RecoveryPredictionScope::Stripping;
    q.feed_water_kg = 0.1;
    assert!(matches!(
        n.predict_recovery(&q),
        RecoveryPrediction::Estimate { .. }
    ));
    // No projection consults the legacy pilot's exact model estimate in lieu
    // of a measured total reading.
    let legacy = run_pilot(&RecoveryConditions::default(), 100.0, 2).unwrap();
    n.insert_recovery_pilot(&legacy, metadata(2)).unwrap();
    assert_eq!(
        n.predict_recovery(&query(RecoveryConditions::default())),
        RecoveryPrediction::Unmeasured
    );
}

#[test]
fn interpolation_is_inside_a_measured_segment_and_not_a_bounding_box() {
    let mut n = Notebook::default();
    let a = conditions();
    let mut b = a;
    b.temperature_k += 10.0;
    insert(&mut n, 1, a, 0.70);
    insert(&mut n, 2, b, 0.80);
    let mut middle = a;
    middle.temperature_k += 5.0;
    let (fraction, u, bound, records) = estimate(n.predict_recovery(&query(middle)));
    assert!((fraction - 0.75).abs() < 1e-12);
    assert!(u > 0.0 && bound >= u);
    assert_eq!(records, vec![RecordId(1), RecordId(2)]);
    let mut outside = middle;
    outside.temperature_k = b.temperature_k + 1.0;
    assert_eq!(
        n.predict_recovery(&query(outside)),
        RecoveryPrediction::Unsupported
    );
    let mut changed_stage = middle;
    changed_stage.stages += 1;
    assert_eq!(
        n.predict_recovery(&query(changed_stage)),
        RecoveryPrediction::Unsupported
    );
    let mut changed_format = middle;
    changed_format.contactor = Some(ContactorDesign::SieveTray);
    assert_eq!(
        n.predict_recovery(&query(changed_format)),
        RecoveryPrediction::Unsupported
    );
    let mut changed_feed = query(middle);
    changed_feed.feed_ammonia_mol_per_kg_water = 0.11;
    assert_eq!(
        n.predict_recovery(&changed_feed),
        RecoveryPrediction::Unsupported
    );
    changed_feed = query(middle);
    changed_feed.feed_water_kg = 0.1;
    assert_eq!(
        n.predict_recovery(&changed_feed),
        RecoveryPrediction::Unsupported
    );
    // Two diagonal points must not imply that an off-diagonal corner is known.
    let mut diagonal = Notebook::default();
    b.steam_ratio_kg_per_kg_water = 0.4;
    insert(&mut diagonal, 1, a, 0.70);
    insert(&mut diagonal, 2, b, 0.80);
    let mut corner = a;
    corner.temperature_k = b.temperature_k;
    assert_eq!(
        diagonal.predict_recovery(&query(corner)),
        RecoveryPrediction::Unsupported
    );
}

#[test]
fn only_independent_campaigns_reduce_standard_uncertainty_and_replay_is_deterministic() {
    let mut n = Notebook::default();
    let c = conditions();
    insert(&mut n, 1, c, 0.75);
    let first = estimate(n.predict_recovery(&query(c)));
    let mut duplicate = metadata(1);
    duplicate.id = RecordId(2);
    n.insert_recovery_factory(c, 10.0, 0.1, reading(0.75), duplicate)
        .unwrap();
    let duplicate = estimate(n.predict_recovery(&query(c)));
    assert_eq!(first, duplicate);
    insert(&mut n, 3, c, 0.75);
    let independent = estimate(n.predict_recovery(&query(c)));
    assert!(independent.1 < first.1);
    assert_eq!(independent.2, first.2);
    assert_eq!(independent.3, vec![RecordId(1), RecordId(3)]);
    let bytes = serde_json::to_vec(&n).unwrap();
    let restored: Notebook = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(bytes, serde_json::to_vec(&restored).unwrap());
    assert_eq!(
        restored.predict_recovery(&query(c)),
        n.predict_recovery(&query(c))
    );
    let before = n.clone();
    let mut bad = reading(0.75);
    bad.unit = Unit::MolPerKilogramWater;
    assert!(
        n.insert_recovery_factory(c, 10.0, 0.1, bad, metadata(4))
            .is_err()
    );
    assert_eq!(n, before);
    let mut corrupt = serde_json::to_value(&n).unwrap();
    corrupt["recovery_runs"]["1"]["conditions"]["temperature_k"] = serde_json::json!(370.0);
    assert!(serde_json::from_value::<Notebook>(corrupt).is_err());
}

#[test]
fn packing_height_and_absorber_configuration_cannot_be_silently_interpolated() {
    let mut n = Notebook::default();
    let mut c = conditions();
    c.contactor = Some(ContactorDesign::Packed { height_m: 2.0 });
    insert(&mut n, 1, c, 0.75);
    let mut q = query(c);
    assert!(matches!(
        n.predict_recovery(&q),
        RecoveryPrediction::Estimate { .. }
    ));
    q.conditions.contactor = Some(ContactorDesign::Packed { height_m: 2.1 });
    assert_eq!(n.predict_recovery(&q), RecoveryPrediction::Unsupported);
    q = query(c);
    q.conditions.absorber.stages += 1;
    assert_eq!(n.predict_recovery(&q), RecoveryPrediction::Unsupported);
    q = query(c);
    q.conditions.absorber.contactor = Some(ContactorDesign::SieveTray);
    assert_eq!(n.predict_recovery(&q), RecoveryPrediction::Unsupported);
}

#[test]
fn lime_conditions_require_matching_hardware_and_observed_operating_ranges() {
    use chemifacta_core::ammonia_recovery::{LimeFlow, LimeParticleBin, LimeParticleDistribution};
    let a = conditions();
    let mut n = Notebook::default();
    insert(&mut n, 1, a, 0.70);
    for axis in 0..5 {
        let mut b = a;
        match axis {
            0 => b.lime_stage.tanks += 1,
            1 => b.lime_stage.flow = LimeFlow::Batch,
            2 => {
                b.lime_stage.particles = LimeParticleDistribution::new(&[LimeParticleBin {
                    diameter_m: 5e-6,
                    mass_fraction: 1.0,
                }])
                .unwrap()
            }
            3 => b.lime_stage.residence_time_s *= 2.0,
            _ => b.lime_stage.solids_mass_fraction = 0.3,
        }
        assert_eq!(
            n.predict_recovery(&query(b)),
            RecoveryPrediction::Unsupported
        );
    }
    // W and physical residence can be interpolated only along a measured
    // segment; no hidden rate coefficient supplies a missing observation.
    let mut b = a;
    b.lime_stage.residence_time_s = 3600.0;
    insert(&mut n, 2, b, 0.80);
    let mut middle = a;
    middle.lime_stage.residence_time_s = 2700.0;
    assert!((estimate(n.predict_recovery(&query(middle))).0 - 0.75).abs() < 1e-12);
    middle.lime_stage.solids_mass_fraction = 0.3;
    assert_eq!(
        n.predict_recovery(&query(middle)),
        RecoveryPrediction::Unsupported
    );
}

#[test]
fn repeated_seed_distinct_pilot_assays_share_the_nominal_feed_envelope() {
    let mut n = Notebook::default();
    let c = conditions();
    let q = query(c);
    let first = run_pilot(&c, 100.0, 71).unwrap();
    n.insert_recovery_pilot(&first, metadata(1)).unwrap();
    let initial = estimate(n.predict_recovery(&q));
    for (id, seed) in [(2, 72), (3, 73), (4, 74)] {
        n.insert_recovery_pilot(&run_pilot(&c, 100.0, seed).unwrap(), metadata(id))
            .unwrap();
    }
    let repeated = estimate(n.predict_recovery(&q));
    assert_eq!(repeated.3.len(), 4);
    assert!(repeated.1 < initial.1, "{repeated:?} vs {initial:?}");
    assert!(repeated.2 >= repeated.1);
}
