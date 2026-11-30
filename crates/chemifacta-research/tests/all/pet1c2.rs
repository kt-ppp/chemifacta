//! PET1c-2 (docs/process/PET1c-2.md): the petroleum bench in the research
//! notebook — a burning point verified by a lamp oil made again, a second
//! trial of one oil counting as the same sample, and the temperature
//! tolerance bounded by 10 % of the value in Celsius.

use std::collections::BTreeMap;

use chemifacta_core::petroleum_refining::Cut;
use chemifacta_lab::petroleum::{self, FIRE_TESTER};
use chemifacta_lab::*;
use chemifacta_research::*;

/// Distil crude into naphtha, kerosene and heavy oil, wash the kerosene and
/// try it (`tries` times).
fn lamp_oil(seed: u64, tries: usize) -> ExperimentRecord {
    let mut lab = petroleum::petroleum_lab(seed).unwrap();
    let mut run = |op: Operation| {
        lab.execute(op).unwrap();
    };
    run(Operation::DistillPetroleum {
        source: petroleum::CRUDE_PARAFFINIC.into(),
        charge_kg: 1.5,
        cuts: vec![Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
        receivers: vec![
            "petroleum-cut-1-1".into(),
            "petroleum-cut-1-2".into(),
            "petroleum-cut-1-3".into(),
        ],
        residue: "petroleum-residue-1-1".into(),
        slow: false,
    });
    run(Operation::WashOilAcid {
        oil: "petroleum-cut-1-2".into(),
        acid: petroleum::ACID.into(),
        acid_kg: 0.05,
        sludge_to: "petroleum-sludge-2-1".into(),
    });
    run(Operation::WashOilSoda {
        oil: "petroleum-cut-1-2".into(),
        soda: petroleum::SODA.into(),
        soda_kg: 0.02,
        spent_to: "petroleum-spent-3-1".into(),
    });
    for _ in 0..tries {
        run(Operation::FireTestOil {
            oil: "petroleum-cut-1-2".into(),
        });
    }
    lab.record()
}

fn metadata(id: u64, day: u64) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day,
            second_of_day: 0,
        },
        purpose: "灯油".into(),
        method: "燃焼点の試験".into(),
        aliquot: "petroleum".into(),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}

/// The `nth` fire test reading of the record.
fn tried(notebook: &Notebook, id: u64, nth: usize) -> EvidenceRef {
    let record = notebook.record(RecordId(id)).unwrap();
    record
        .steps
        .iter()
        .enumerate()
        .filter_map(|(step, s)| {
            s.report
                .measurements
                .iter()
                .position(|m| m.instrument == FIRE_TESTER)
                .map(|i| EvidenceRef {
                    record: RecordId(id),
                    step,
                    datum: DatumRef::Measurement(i),
                })
        })
        .nth(nth)
        .unwrap()
}

fn value(notebook: &Notebook, source: EvidenceRef) -> f64 {
    let record = notebook.record(source.record).unwrap();
    let DatumRef::Measurement(i) = source.datum else {
        panic!("{source:?}");
    };
    record.steps[source.step].report.measurements[i].value
}

fn link(
    notebook: &mut Notebook,
    id: u64,
    source: EvidenceRef,
    role: EvidenceRole,
) -> ClaimAssessment {
    notebook
        .link_evidence(
            ClaimId(1),
            Evidence {
                id: EvidenceId(id),
                source,
                stance: Stance::Supports,
                rationale: "燃焼点の試験".into(),
                role,
            },
        )
        .unwrap();
    notebook.assess_claim(ClaimId(1)).unwrap()
}

#[test]
fn a_burning_point_is_verified_on_a_lamp_oil_made_again() {
    let mut notebook = Notebook::default();
    notebook
        .add_claim(ClaimId(1), "この灯油の燃焼点".into())
        .unwrap();
    notebook
        .insert_record(NotebookRecord::from_lab(&lamp_oil(5, 1), metadata(1, 1)).unwrap())
        .unwrap();
    let base = tried(&notebook, 1, 0);
    link(&mut notebook, 1, base, EvidenceRole::Observation);
    notebook
        .set_hypothesis(ClaimId(1), Some("同じ作り方なら同じ燃焼点".into()))
        .unwrap();
    let kelvin = value(&notebook, base);
    // 10 % of the value in Celsius (not of the kelvin), or 5 times the
    // fire tester's error.
    let width = notebook
        .widest_prediction(kelvin, Some(QuantityUnit::Kelvin), Some(base))
        .unwrap();
    let error = notebook.record(RecordId(1)).unwrap().steps[base.step]
        .report
        .measurements[0]
        .maximum_error;
    assert!(
        (width - (0.1 * (kelvin - 273.15)).max(5.0 * error)).abs() < 1e-12,
        "{width}"
    );
    assert!(width < 0.1 * kelvin);
    let predict = |notebook: &mut Notebook, bound: f64| {
        notebook
            .register_prediction(
                ClaimId(1),
                Prediction {
                    id: PredictionId(1),
                    statement: "次の灯油も同じ".into(),
                    expected: ExpectedOutcome::Measurement(Quantity {
                        value: kelvin,
                        unit: QuantityUnit::Kelvin,
                        standard_uncertainty: bound / 2.0,
                        maximum_error: bound,
                    }),
                },
            )
            .unwrap();
    };
    let mut wide = notebook.clone();
    predict(&mut wide, width * 1.5);
    predict(&mut notebook, 2.0);
    let validation = EvidenceRole::Validation {
        prediction: PredictionId(1),
        baseline: EvidenceId(1),
        control: None,
    };
    // A second trial of the same oil, later in the same experiment, is the
    // same sample.
    let mut again = notebook.clone();
    again
        .insert_record(NotebookRecord::from_lab(&lamp_oil(5, 2), metadata(3, 2)).unwrap())
        .unwrap();
    let source = tried(&again, 3, 1);
    let assessment = link(&mut again, 2, source, validation.clone());
    assert!(
        assessment.explanations[1]
            .limitations
            .contains(&EvidenceLimitation::SameSample),
        "{assessment:?}"
    );
    // A lamp oil made again verifies; a fire tester needs no blank.
    for n in [&mut notebook, &mut wide] {
        n.insert_record(NotebookRecord::from_lab(&lamp_oil(6, 1), metadata(2, 2)).unwrap())
            .unwrap();
    }
    let fresh = tried(&notebook, 2, 0);
    let assessment = link(&mut notebook, 2, fresh, validation.clone());
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
    let assessment = link(&mut wide, 2, fresh, validation);
    assert_eq!(
        assessment.explanations[1].limitations,
        [EvidenceLimitation::PredictionTooWide],
        "{assessment:?}"
    );
}
