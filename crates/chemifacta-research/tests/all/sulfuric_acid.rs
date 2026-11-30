//! CH1c-1: the sulfuric-acid study on the shared notebook.
use std::collections::BTreeMap;

use chemifacta_lab::{
    ExperimentRecord, Lab, Unit, Warning,
    sulfuric_acid::{
        self as acid, BellJarSetup, LeadChamberPilotConditions, NitrousTestConditions,
        SulfuricEvaluation,
    },
};
use chemifacta_research::{
    EvidenceLimitation, GameDateTime, KnowledgeStage, Notebook, RecordId, RecordMetadata,
    sulfuric_acid::{LeadChamberPrediction, LeadChamberQuery, SulfuricStudy},
};

fn metadata(id: u64, day: u64, method: &str) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day,
            second_of_day: 0,
        },
        purpose: "硫酸の製造".into(),
        method: method.into(),
        aliquot: format!("ch1c1-{id}"),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}

fn last(lab: &Lab, unit: Unit, vessel: &str) -> Vec<f64> {
    lab.record()
        .steps
        .iter()
        .flat_map(|s| &s.result.measurements)
        .filter(|m| m.unit == unit && m.vessel == vessel)
        .map(|m| m.value)
        .collect()
}

/// The bench experiment as the player runs it, titrating from readings.
fn bench(seed: u64, setup: &BellJarSetup, titrate: bool) -> ExperimentRecord {
    let mut lab = acid::sulfuric_lab(seed).unwrap();
    acid::burn(&mut lab, setup).unwrap();
    acid::test_precipitate(&mut lab).unwrap();
    if titrate {
        let mut dose: f64 = 0.01;
        let mut ph = 0.0;
        loop {
            acid::titrate(&mut lab, dose * 1e-6).unwrap();
            let next = *last(&lab, Unit::Ph, acid::DISH).last().unwrap();
            if next >= acid::ENDPOINT_PH[0] {
                break;
            }
            let rise = next - ph;
            ph = next;
            if rise > 0.3 {
                dose = (dose / 4.0).max(0.01);
            } else if rise < 0.05 {
                dose = (dose * 2.0).min(5.0);
            }
            if ph > 3.5 && rise > 0.1 {
                dose = dose.min(0.05);
            }
            dose = (dose * 100.0).round() / 100.0;
        }
        let volumes = last(&lab, Unit::CubicMetre, acid::TITRANT);
        let endpoint = volumes[0] - volumes[volumes.len() - 1];
        acid::calculate_fraction(&mut lab, endpoint, setup.sulfur_g.max(0.5)).unwrap();
    }
    lab.record()
}

fn analysis(record: &ExperimentRecord) -> f64 {
    record
        .steps
        .iter()
        .flat_map(|s| &s.result.measurements)
        .find(|m| m.instrument == acid::ANALYSIS)
        .unwrap()
        .value
}

/// A narrow prediction around the recovery a test will read (NOTE2c refuses
/// predictions wider than 10 % of the value and 5 times the meter's error).
fn narrow_recovery(record: &ExperimentRecord) -> (f64, f64) {
    let value = record
        .steps
        .iter()
        .flat_map(|s| &s.result.measurements)
        .find(|m| m.instrument == acid::ABSORBER_RECOVERY)
        .unwrap()
        .value;
    ((value - 0.03).max(0.0), (value + 0.03).min(1.0))
}

fn pilot_truth(record: &ExperimentRecord) -> f64 {
    record
        .steps
        .iter()
        .flat_map(|s| &s.result.warnings)
        .find_map(|w| match w {
            Warning::SulfuricAcid(e) => match &**e {
                SulfuricEvaluation::Pilot {
                    sulfur_to_acid_fraction,
                    ..
                } => Some(*sulfur_to_acid_fraction),
                _ => None,
            },
            _ => None,
        })
        .unwrap()
}

const METHOD: &str = "ガラス鐘の中で燃やす";

#[test]
fn knowledge_stages_follow_the_r1_rules_up_to_industrial() {
    let nitre = BellJarSetup {
        nitre_g: 0.2,
        ..BellJarSetup::default()
    };
    let mut note = Notebook::default();
    let mut study = SulfuricStudy::default();
    // Baseline: burnt with nitre, titrated, calculated.
    let a = bench(1, &nitre, true);
    study
        .record_lab(&mut note, &a, metadata(1, 1, METHOD), false)
        .unwrap();
    study
        .add_claim(&mut note, "硝石を加えて燃やすと、硫黄は硫酸になる".into())
        .unwrap();
    assert_eq!(
        study.assessment(&note).unwrap().stage,
        KnowledgeStage::Candidate
    );
    let value = analysis(&a);
    study
        .predict(&mut note, value - 0.03, (value + 0.03).min(1.0))
        .unwrap();
    // Control after the prediction: sulfur alone, the precipitate dissolves.
    let control = bench(2, &BellJarSetup::default(), false);
    study
        .record_lab(&mut note, &control, metadata(2, 2, METHOD), true)
        .unwrap();
    // Independent validation (another day).
    let b = bench(3, &nitre, true);
    study
        .record_lab(&mut note, &b, metadata(3, 2, METHOD), false)
        .unwrap();
    study.validate(&mut note, RecordId(3)).unwrap();
    assert_eq!(
        study.assessment(&note).unwrap().stage,
        KnowledgeStage::Verified
    );
    // Reproduction of the validation (same procedure, another aliquot).
    let c = bench(4, &nitre, true);
    study
        .record_lab(&mut note, &c, metadata(4, 3, METHOD), false)
        .unwrap();
    study.reproduce(&mut note, RecordId(4)).unwrap();
    assert_eq!(
        study.assessment(&note).unwrap().stage,
        KnowledgeStage::Reproducible
    );
    // Pilot: prospective prediction first, then the run and its record.
    study.predict(&mut note, 0.9, 1.0).unwrap();
    let pilot = acid::run_pilot(&LeadChamberPilotConditions::default(), 5).unwrap();
    study
        .record_pilot(&mut note, &pilot, metadata(5, 4, "鉛室法"))
        .unwrap();
    let assessment = study.assessment(&note).unwrap();
    assert_eq!(
        assessment.stage,
        KnowledgeStage::IndustrialEstablished,
        "{assessment:?}"
    );
    // Save and restore: identical bytes and stage; the sidecar is validated.
    let json = serde_json::to_string(&note).unwrap();
    let back: Notebook = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), json);
    let saved_study = serde_json::to_string(&study).unwrap();
    let study_back: SulfuricStudy = serde_json::from_str(&saved_study).unwrap();
    study_back.validate_state(&back).unwrap();
    assert_eq!(
        study_back.assessment(&back).unwrap().stage,
        KnowledgeStage::IndustrialEstablished
    );
    // A forged sidecar is refused.
    let forged = json.replace(
        "\"nitre_per_100_sulfur\":8.0",
        "\"nitre_per_100_sulfur\":9.0",
    );
    assert_ne!(forged, json);
    assert!(serde_json::from_str::<Notebook>(&forged).is_err());
}

#[test]
fn validation_needs_a_prior_prediction_and_the_pilot_a_prior_pilot_prediction() {
    let nitre = BellJarSetup {
        nitre_g: 0.2,
        ..BellJarSetup::default()
    };
    let mut note = Notebook::default();
    let mut study = SulfuricStudy::default();
    let a = bench(1, &nitre, true);
    study
        .record_lab(&mut note, &a, metadata(1, 1, METHOD), false)
        .unwrap();
    study.add_claim(&mut note, "claim".into()).unwrap();
    // Record B before the prediction: not a prospective validation.
    let b = bench(2, &nitre, true);
    study
        .record_lab(&mut note, &b, metadata(2, 2, METHOD), false)
        .unwrap();
    let value = analysis(&a);
    study
        .predict(&mut note, value - 0.03, value + 0.03)
        .unwrap();
    study.validate(&mut note, RecordId(2)).unwrap();
    let assessment = study.assessment(&note).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Candidate);
    assert!(
        assessment
            .explanations
            .iter()
            .flat_map(|e| &e.limitations)
            .any(|l| *l == EvidenceLimitation::PredictionNotPrior)
    );
    // Without a blank of its own, a chemical analysis cannot validate (NOTE2c,
    // version 2; version 1 refused it as the same method without a control).
    let c = bench(3, &nitre, true);
    study
        .record_lab(&mut note, &c, metadata(3, 3, METHOD), false)
        .unwrap();
    study.validate(&mut note, RecordId(3)).unwrap();
    let assessment = study.assessment(&note).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Candidate);
    assert!(
        assessment
            .explanations
            .iter()
            .flat_map(|e| &e.limitations)
            .any(|l| *l == EvidenceLimitation::MissingBlank)
    );
}

#[test]
fn lead_chamber_predictions_come_from_records_only() {
    let mut note = Notebook::default();
    let base = LeadChamberPilotConditions::default();
    let query = LeadChamberQuery::pilot(&base);
    assert_eq!(
        note.predict_lead_chamber(&query),
        LeadChamberPrediction::Unmeasured
    );
    let mut study = SulfuricStudy::default();
    let first = acid::run_pilot(&base, 11).unwrap();
    study
        .record_pilot_run(&mut note, &first, metadata(1, 1, "鉛室法"))
        .unwrap();
    let measured = first.steps[0]
        .result
        .measurements
        .iter()
        .find(|m| m.instrument == acid::PILOT_CONVERSION)
        .unwrap()
        .clone();
    let truth = pilot_truth(&first);
    let LeadChamberPrediction::Estimate {
        conversion,
        conversion_standard_uncertainty,
        nitre_per_100_sulfur,
        records,
        ..
    } = note.predict_lead_chamber(&query)
    else {
        panic!("exact point")
    };
    // The estimate is the player's reading (with its noise), not the truth.
    assert_eq!(conversion, measured.value.clamp(0.0, 1.0));
    assert_eq!(
        conversion_standard_uncertainty,
        measured.standard_uncertainty
    );
    assert_ne!(conversion, truth);
    assert!((nitre_per_100_sulfur - 8.0).abs() < 1e-9);
    assert_eq!(records, vec![RecordId(1)]);
    // A plant with the same conditions per kg of sulfur is the same point.
    let plant = LeadChamberQuery::plant(
        &LeadChamberPilotConditions {
            chamber_volume_m3: 1200.0,
            ..base
        },
        1000.0,
    );
    assert!(matches!(
        note.predict_lead_chamber(&plant),
        LeadChamberPrediction::Estimate { .. }
    ));
    // Another point without a bracket: no estimate (no model fill-in).
    let other = LeadChamberQuery::pilot(&LeadChamberPilotConditions {
        nitre_per_100_sulfur: 6.0,
        ..base
    });
    assert_eq!(
        note.predict_lead_chamber(&other),
        LeadChamberPrediction::Unsupported
    );
    // Towers are hardware: never filled from the no-tower record.
    let towers = LeadChamberQuery::pilot(&LeadChamberPilotConditions {
        glover: true,
        ..base
    });
    assert_eq!(
        note.predict_lead_chamber(&towers),
        LeadChamberPrediction::Unsupported
    );
    // A second point on the nitre axis brackets 6: interpolation.
    let second = acid::run_pilot(
        &LeadChamberPilotConditions {
            nitre_per_100_sulfur: 4.0,
            ..base
        },
        12,
    )
    .unwrap();
    study
        .record_pilot_run(&mut note, &second, metadata(2, 2, "鉛室法"))
        .unwrap();
    let LeadChamberPrediction::Estimate {
        conversion,
        conversion_maximum_error,
        nitre_per_100_sulfur,
        records,
        ..
    } = note.predict_lead_chamber(&other)
    else {
        panic!("interpolated")
    };
    assert_eq!(records, vec![RecordId(1), RecordId(2)]);
    assert!((nitre_per_100_sulfur - 6.0).abs() < 1e-9);
    assert!(conversion > 0.0 && conversion <= 1.0 && conversion_maximum_error > 0.0);
    // Deterministic.
    assert_eq!(
        note.predict_lead_chamber(&other),
        note.predict_lead_chamber(&other)
    );
}

#[test]
fn absorber_tests_and_old_notebooks() {
    // An old notebook serializes without the new sidecar field.
    let empty = serde_json::to_string(&Notebook::default()).unwrap();
    assert!(!empty.contains("sulfuric_runs"));
    let mut note = Notebook::default();
    let mut study = SulfuricStudy::default();
    let test = acid::run_absorber_test(&NitrousTestConditions::default(), 1).unwrap();
    study
        .record_absorber_test(&mut note, &test, metadata(1, 1, "回収塔の試験"))
        .unwrap();
    study
        .add_claim(&mut note, "回収塔は窒素酸化物を回収する".into())
        .unwrap();
    let blank = acid::run_absorber_test(
        &NitrousTestConditions {
            blank: true,
            ..NitrousTestConditions::default()
        },
        2,
    )
    .unwrap();
    let again = acid::run_absorber_test(&NitrousTestConditions::default(), 3).unwrap();
    let (low, high) = narrow_recovery(&again);
    study.predict(&mut note, low, high).unwrap();
    study
        .record_absorber_test(&mut note, &blank, metadata(2, 2, "回収塔の試験"))
        .unwrap();
    study
        .record_absorber_test(&mut note, &again, metadata(3, 2, "回収塔の試験"))
        .unwrap();
    study.validate(&mut note, RecordId(3)).unwrap();
    assert_eq!(
        study.assessment(&note).unwrap().stage,
        KnowledgeStage::Verified
    );
    // A record that is not a sulfuric run is refused as a pilot.
    let bench_record = bench(9, &BellJarSetup::default(), false);
    assert!(
        note.insert_sulfuric_pilot(&bench_record, metadata(9, 9, "鉛室法"))
            .is_err()
    );
}

/// CH1c-2 (CH1c1.md 10 章): the absorber claim reaches 工業的に確立済み
/// at the pilot, by the recovery the pilot derives from its absorber's inlet
/// and exit readings; a pilot without the test tower's internals, or one
/// recorded without the inlet meter, does not.
#[test]
fn the_absorber_claim_is_established_by_the_pilot_recovery() {
    use acid::{AbsorberDesign, ContactorDesign};
    let tower = NitrousTestConditions::default();
    let mut note = Notebook::default();
    let mut study = SulfuricStudy::default();
    let method = "回収塔の試験";
    let first = acid::run_absorber_test(&tower, 1).unwrap();
    study
        .record_absorber_test(&mut note, &first, metadata(1, 1, method))
        .unwrap();
    study
        .add_claim(&mut note, "回収塔は窒素酸化物を回収する".into())
        .unwrap();
    let second = acid::run_absorber_test(&tower, 3).unwrap();
    let (low, high) = narrow_recovery(&second);
    study.predict(&mut note, low, high).unwrap();
    let blank = acid::run_absorber_test(
        &NitrousTestConditions {
            blank: true,
            ..tower
        },
        2,
    )
    .unwrap();
    study
        .record_absorber_test(&mut note, &blank, metadata(2, 2, method))
        .unwrap();
    study
        .record_absorber_test(&mut note, &second, metadata(3, 2, method))
        .unwrap();
    study.validate(&mut note, RecordId(3)).unwrap();
    let third = acid::run_absorber_test(&tower, 4).unwrap();
    study
        .record_absorber_test(&mut note, &third, metadata(4, 3, method))
        .unwrap();
    study.reproduce(&mut note, RecordId(4)).unwrap();
    assert_eq!(
        study.assessment(&note).unwrap().stage,
        KnowledgeStage::Reproducible
    );
    let with = |contactor| LeadChamberPilotConditions {
        nitre_per_100_sulfur: 4.0,
        glover: true,
        absorber: Some(AbsorberDesign {
            contactor,
            stages: 0,
        }),
        ..LeadChamberPilotConditions::default()
    };
    let same = with(tower.contactor);
    let pilot_recovery = |record: &ExperimentRecord| {
        record.steps[0]
            .result
            .measurements
            .iter()
            .find(|m| m.instrument == acid::PILOT_NOX_RECOVERY)
            .map(|m| m.value)
    };
    // Other internals: the pilot is recorded but is not this claim's pilot.
    study.predict(&mut note, 0.0, 1.0).unwrap();
    let other = acid::run_pilot(&with(ContactorDesign::Packed { height_m: 10.0 }), 5).unwrap();
    study
        .record_pilot(&mut note, &other, metadata(5, 4, "鉛室法"))
        .unwrap();
    let assessment = study.assessment(&note).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Reproducible);
    assert!(
        assessment.explanations.iter().any(|e| e
            .limitations
            .contains(&EvidenceLimitation::ConditionsDiffer)),
        "{assessment:?}"
    );
    // The same internals, predicted before the run: established.
    let run = acid::run_pilot(&same, 6).unwrap();
    let value = pilot_recovery(&run).unwrap();
    study
        .predict(&mut note, (value - 0.05).max(0.0), (value + 0.05).min(1.0))
        .unwrap();
    study
        .record_pilot(&mut note, &run, metadata(6, 5, "鉛室法"))
        .unwrap();
    let assessment = study.assessment(&note).unwrap();
    assert_eq!(
        assessment.stage,
        KnowledgeStage::IndustrialEstablished,
        "{assessment:?}"
    );
    // A pilot without an absorber has no recovery reading to link.
    let mut plain = study.clone();
    let mut plain_note = note.clone();
    plain.predict(&mut plain_note, 0.0, 1.0).unwrap();
    let no_absorber = acid::run_pilot(&LeadChamberPilotConditions::default(), 7).unwrap();
    assert!(pilot_recovery(&no_absorber).is_none());
    assert!(
        plain
            .record_pilot(&mut plain_note, &no_absorber, metadata(7, 6, "鉛室法"))
            .is_err()
    );
    // Save and restore.
    let json = serde_json::to_string(&note).unwrap();
    let back: Notebook = serde_json::from_str(&json).unwrap();
    let saved = serde_json::to_string(&study).unwrap();
    let study_back: SulfuricStudy = serde_json::from_str(&saved).unwrap();
    study_back.validate_state(&back).unwrap();
    assert_eq!(
        study_back.assessment(&back).unwrap().stage,
        KnowledgeStage::IndustrialEstablished
    );
}

/// CH1b: a works day's calibrated reading (as the host's instrument gives it).
fn works_reading(instrument: &str, value: f64) -> chemifacta_lab::Measurement {
    chemifacta_lab::Measurement {
        vessel: "factory-1-day-5".into(),
        instrument: instrument.into(),
        time_s: 86_400.0,
        value,
        unit: Unit::Fraction,
        resolution: 0.001,
        standard_uncertainty: 0.001 / 12.0_f64.sqrt(),
        maximum_error: 0.0005,
        calibration: chemifacta_lab::Calibration::Calibrated,
    }
}

#[test]
fn works_days_are_prediction_bases_like_pilot_records() {
    use chemifacta_research::sulfuric_acid::{FACTORY_CONVERSION, FACTORY_NITRE};
    let conditions = LeadChamberPilotConditions::default();
    let mut notebook = Notebook::default();
    let query = LeadChamberQuery::plant(
        &LeadChamberPilotConditions {
            chamber_volume_m3: 1200.0,
            ..conditions
        },
        1000.0,
    );
    assert_eq!(
        notebook.predict_lead_chamber(&query),
        LeadChamberPrediction::Unmeasured
    );
    // A works reading on another instrument is refused.
    assert!(
        notebook
            .clone()
            .insert_lead_chamber_factory(
                conditions,
                1000.0,
                works_reading(acid::PILOT_CONVERSION, 0.999),
                works_reading(FACTORY_NITRE, 0.08),
                metadata(1, 5, "鉛室法"),
            )
            .is_err()
    );
    let id = notebook
        .insert_lead_chamber_factory(
            conditions,
            1000.0,
            works_reading(FACTORY_CONVERSION, 0.999),
            works_reading(FACTORY_NITRE, 0.08),
            metadata(1, 5, "鉛室法"),
        )
        .unwrap();
    assert_eq!(
        notebook.lead_chamber_factory(id),
        Some((&conditions, 1000.0))
    );
    // Not a pilot record: it cannot be a claim's pilot evidence.
    assert!(notebook.sulfuric_pilot_conditions(id).is_none());
    // The same scale-free point at the works' or another size: the reading.
    for (volume, sulfur) in [(1200.0, 1000.0), (120.0, 100.0)] {
        let plant = LeadChamberQuery::plant(
            &LeadChamberPilotConditions {
                chamber_volume_m3: volume,
                ..conditions
            },
            sulfur,
        );
        match notebook.predict_lead_chamber(&plant) {
            LeadChamberPrediction::Estimate {
                conversion,
                nitre_per_100_sulfur,
                records,
                ..
            } => {
                assert_eq!(conversion, 0.999);
                assert!((nitre_per_100_sulfur - 8.0).abs() < 1e-9);
                assert_eq!(records, vec![id]);
            }
            other => panic!("{other:?}"),
        }
    }
    // Other towers: no basis.
    let towers = LeadChamberQuery::plant(
        &LeadChamberPilotConditions {
            glover: true,
            chamber_volume_m3: 1200.0,
            ..conditions
        },
        1000.0,
    );
    assert_eq!(
        notebook.predict_lead_chamber(&towers),
        LeadChamberPrediction::Unsupported
    );
    // The notebook keeps the works day through a save.
    let bytes = serde_json::to_vec(&notebook).unwrap();
    let loaded: Notebook = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(loaded, notebook);
    assert_eq!(
        loaded.predict_lead_chamber(&query),
        notebook.predict_lead_chamber(&query)
    );
}
