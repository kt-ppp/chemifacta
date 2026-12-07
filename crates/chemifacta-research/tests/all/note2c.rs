//! NOTE2c: rule version 2 (docs/design/note2-verification.md). The shapes
//! are those of NOTE2a 2 章, on the rubber bench: the combined sulphur of a
//! cure, read by a gravimetric assay, and the stretch of the cured piece.

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_lab::rubber::{ACID, LATEX, SULPHUR, SULPHUR_ASSAY, rubber_lab};
use chemifacta_lab::*;
use chemifacta_research::verification::{instrument_facts, record_lineage};
use chemifacta_research::*;

/// The raw rubber's assay, as the blank of the same run.
const RAW: &str = "raw";
const MIX: &str = "mix-1";

#[derive(Clone, Copy)]
struct Batch {
    seed: u64,
    celsius: f64,
    minutes: f64,
    /// Assay the raw rubber in the same run.
    blank: bool,
    /// Assay the cured piece a second time.
    again: bool,
}

const BASE: Batch = Batch {
    seed: 1,
    celsius: 135.0,
    minutes: 90.0,
    blank: false,
    again: false,
};

fn assay(lot: &str, to: &str) -> Operation {
    Operation::AssayCombinedSulphur {
        lot: lot.into(),
        sample_kg: 0.001,
        extract_to: to.into(),
    }
}

fn bake(batch: Batch) -> ExperimentRecord {
    let mut lab = rubber_lab(batch.seed).unwrap();
    let mut ops = vec![
        Operation::CoagulateLatex {
            latex: LATEX.into(),
            latex_kg: 0.5,
            acid: ACID.into(),
            acid_kg: 0.0025,
            rubber_to: RAW.into(),
            serum_to: "serum".into(),
        },
        Operation::MillSulphur {
            rubber: RAW.into(),
            rubber_kg: 0.05,
            sulphur: SULPHUR.into(),
            sulphur_kg: 0.005,
            to: MIX.into(),
        },
        Operation::CureRubber {
            mix: MIX.into(),
            temperature_k: batch.celsius + 273.15,
            minutes: batch.minutes,
        },
        assay(MIX, "extract-1"),
    ];
    if batch.blank {
        ops.push(assay(RAW, "extract-raw"));
        ops.push(Operation::StretchRubber { lot: RAW.into() });
    }
    if batch.again {
        ops.push(assay(MIX, "extract-2"));
    }
    ops.push(Operation::StretchRubber { lot: MIX.into() });
    for op in ops {
        lab.execute(op).unwrap();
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
        purpose: "加硫".into(),
        method: "加硫と定量".into(),
        aliquot: "rubber".into(),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}

fn insert(notebook: &mut Notebook, id: u64, day: u64, record: &ExperimentRecord) {
    notebook
        .insert_record(NotebookRecord::from_lab(record, metadata(id, day)).unwrap())
        .unwrap();
}

/// The `nth` assay reading of `lot` in the record.
fn assayed(notebook: &Notebook, id: u64, lot: &str, nth: usize) -> EvidenceRef {
    let record = notebook.record(RecordId(id)).unwrap();
    record
        .steps
        .iter()
        .enumerate()
        .filter_map(|(step, s)| {
            s.report
                .measurements
                .iter()
                .position(|m| m.instrument == SULPHUR_ASSAY && m.vessel == lot)
                .map(|i| EvidenceRef {
                    record: RecordId(id),
                    step,
                    datum: DatumRef::Measurement(i),
                })
        })
        .nth(nth)
        .unwrap()
}

/// The stretch of `lot` in the record.
fn stretched(notebook: &Notebook, id: u64, lot: &str) -> EvidenceRef {
    let record = notebook.record(RecordId(id)).unwrap();
    record
        .steps
        .iter()
        .enumerate()
        .find_map(|(step, s)| {
            s.report
                .observations
                .iter()
                .position(|o| o.vessel == lot)
                .map(|i| EvidenceRef {
                    record: RecordId(id),
                    step,
                    datum: DatumRef::Observation(i),
                })
        })
        .unwrap()
}

fn reading(notebook: &Notebook, source: EvidenceRef) -> Measurement {
    let DatumRef::Measurement(i) = source.datum else {
        panic!()
    };
    notebook.record(source.record).unwrap().steps[source.step]
        .report
        .measurements[i]
        .clone()
}

fn seen(notebook: &Notebook, source: EvidenceRef) -> ObservationKind {
    let DatumRef::Observation(i) = source.datum else {
        panic!()
    };
    notebook.record(source.record).unwrap().steps[source.step]
        .report
        .observations[i]
        .kind
        .clone()
}

fn fraction(value: f64, error: f64) -> ExpectedOutcome {
    ExpectedOutcome::Measurement(Quantity {
        value,
        unit: QuantityUnit::Fraction,
        standard_uncertainty: error / 2.0,
        maximum_error: error,
    })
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
                role,
                rationale: "定量の読み".into(),
            },
        )
        .unwrap();
    notebook.assess_claim(ClaimId(1)).unwrap()
}

fn blank_at(source: EvidenceRef, notebook: &Notebook) -> ControlCheck {
    let error = reading(notebook, source).maximum_error;
    ControlCheck {
        source,
        expected: fraction(0.0, error),
        kind: Some(ControlKind::Blank),
    }
}

/// A claim on the first record's assay with its prediction registered:
/// the reading within `width` (absolute).
fn predicted(rules: RuleVersion, width: f64, record: &ExperimentRecord) -> Notebook {
    let mut notebook = Notebook::default();
    notebook
        .add_claim_under(ClaimId(1), "135 ℃・90 分で硫黄が結びつく".into(), rules)
        .unwrap();
    insert(&mut notebook, 1, 1, record);
    let base = assayed(&notebook, 1, MIX, 0);
    link(&mut notebook, 1, base, EvidenceRole::Observation);
    notebook
        .set_hypothesis(ClaimId(1), Some("同じ加硫で同じだけ結びつく".into()))
        .unwrap();
    let value = reading(&notebook, base).value;
    notebook
        .register_prediction(
            ClaimId(1),
            Prediction {
                id: PredictionId(1),
                statement: "次の加硫でも同じ".into(),
                expected: fraction(value, width),
            },
        )
        .unwrap();
    notebook
}

fn validation(control: Option<ControlCheck>) -> EvidenceRole {
    EvidenceRole::Validation {
        prediction: PredictionId(1),
        baseline: EvidenceId(1),
        control,
    }
}

fn limits_of(assessment: &ClaimAssessment, id: u64) -> Vec<EvidenceLimitation> {
    assessment
        .explanations
        .iter()
        .find(|e| e.evidence == EvidenceId(id))
        .unwrap()
        .limitations
        .clone()
}

/// A width within 決定 6 for the 2 % reading (5 x 0.055 % = 0.275 %).
const NARROW: f64 = 0.002_5;

/// NOTE2a 2 章 #1 and #4: measuring the same cured piece again is not a
/// validation, even with an agreeing "control" of the same piece. Version 1
/// let the first shape through; version 2 keeps it as repeatability.
#[test]
fn measuring_the_same_sample_again_verifies_nothing() {
    let first = bake(BASE);
    let mut same_work = bake(Batch {
        again: true,
        ..BASE
    });
    same_work.manifest = first.manifest.clone();
    for rules in [RuleVersion::V1, RuleVersion::V2] {
        let mut notebook = predicted(rules, NARROW, &first);
        insert(&mut notebook, 2, 2, &same_work);
        // The re-assay, in a later work with its own method name.
        notebook = {
            let mut json = serde_json::to_value(&notebook).unwrap();
            json["records"]["2"]["record"]["metadata"]["method"] = "結合硫黄の定量".into();
            serde_json::from_value(json).unwrap()
        };
        let again = assayed(&notebook, 2, MIX, 1);
        let assessment = link(&mut notebook, 2, again, validation(None));
        if rules == RuleVersion::V1 {
            assert_eq!(assessment.stage, KnowledgeStage::Verified);
            continue;
        }
        assert_eq!(assessment.stage, KnowledgeStage::Candidate);
        assert_eq!(
            limits_of(&assessment, 2),
            [
                EvidenceLimitation::SameSample,
                EvidenceLimitation::MissingBlank
            ]
        );
        assert!(
            assessment.explanations[1]
                .contributions
                .contains(&Contribution::RepeatedSameSample),
            "{assessment:?}"
        );
        // A control that is the same piece measured once more counts for
        // nothing.
        let other = assayed(&notebook, 2, MIX, 0);
        let value = reading(&notebook, other).value;
        let assessment = link(
            &mut notebook,
            3,
            again,
            validation(Some(ControlCheck {
                source: other,
                expected: fraction(value, NARROW),
                kind: Some(ControlKind::Positive),
            })),
        );
        assert_eq!(assessment.stage, KnowledgeStage::Candidate);
        assert!(limits_of(&assessment, 3).contains(&EvidenceLimitation::InvalidControl));
    }
}

/// An independent remake with a blank of the same run verifies; the same
/// recipe made once more on another day, read the same way and agreeing,
/// reaches 再現性確認済み.
#[test]
fn a_remake_with_a_blank_verifies_and_another_day_reproduces() {
    let first = bake(BASE);
    let second = bake(Batch {
        seed: 2,
        blank: true,
        ..BASE
    });
    let third = bake(Batch { seed: 3, ..BASE });
    let mut notebook = predicted(RuleVersion::V2, NARROW, &first);
    insert(&mut notebook, 2, 2, &second);
    let read = assayed(&notebook, 2, MIX, 0);
    let raw = assayed(&notebook, 2, RAW, 0);
    // Without the blank: not verified.
    let mut bare = notebook.clone();
    let assessment = link(&mut bare, 2, read, validation(None));
    assert_eq!(assessment.stage, KnowledgeStage::Candidate);
    assert_eq!(
        limits_of(&assessment, 2),
        [EvidenceLimitation::MissingBlank]
    );
    // An observation is no blank, and neither is a record of its own.
    let mut elsewhere = notebook.clone();
    insert(&mut elsewhere, 4, 2, &second);
    let far = assayed(&elsewhere, 4, RAW, 0);
    let control = blank_at(far, &elsewhere);
    let assessment = link(&mut elsewhere, 2, read, validation(Some(control)));
    assert!(limits_of(&assessment, 2).contains(&EvidenceLimitation::InvalidControl));
    // The central notebook's picked control is that blank.
    let control = notebook
        .picked_control(ClaimId(1), PredictionId(1), raw)
        .unwrap();
    assert_eq!(control.kind, Some(ControlKind::Blank));
    assert!(matches!(
        &control.expected,
        ExpectedOutcome::Measurement(q) if q.value == 0.0
    ));
    let assessment = link(&mut notebook, 2, read, validation(Some(control)));
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
    assert_eq!(limits_of(&assessment, 2), []);

    let reproduce = |notebook: &Notebook, day: u64, record: &ExperimentRecord, nth: usize| {
        let mut notebook = notebook.clone();
        insert(&mut notebook, 3, day, record);
        let source = assayed(&notebook, 3, MIX, nth);
        let assessment = link(
            &mut notebook,
            3,
            source,
            EvidenceRole::Reproduction {
                baseline: EvidenceId(2),
            },
        );
        (notebook, assessment)
    };
    let (done, assessment) = reproduce(&notebook, 3, &third, 0);
    assert_eq!(
        assessment.stage,
        KnowledgeStage::Reproducible,
        "{assessment:?}"
    );
    // The same day does not count.
    let (_, assessment) = reproduce(&notebook, 2, &third, 0);
    assert_eq!(assessment.stage, KnowledgeStage::Verified);
    assert_eq!(limits_of(&assessment, 3), [EvidenceLimitation::SameDay]);
    // Another cure is another condition.
    let hotter = bake(Batch {
        seed: 3,
        celsius: 140.0,
        minutes: 120.0,
        ..BASE
    });
    let (_, assessment) = reproduce(&notebook, 3, &hotter, 0);
    assert_eq!(assessment.stage, KnowledgeStage::Verified);
    assert!(limits_of(&assessment, 3).contains(&EvidenceLimitation::ConditionsDiffer));
    // The validation's piece measured again is not another sample.
    let (_, assessment) = reproduce(
        &notebook,
        3,
        &bake(Batch {
            seed: 2,
            blank: true,
            again: true,
            ..BASE
        }),
        1,
    );
    assert_eq!(assessment.stage, KnowledgeStage::Verified);
    assert!(limits_of(&assessment, 3).contains(&EvidenceLimitation::SameSample));
    // Nor is the baseline's.
    let (_, assessment) = reproduce(&notebook, 3, &first, 0);
    assert!(limits_of(&assessment, 3).contains(&EvidenceLimitation::SameSample));
    // The assessment survives a save unchanged.
    let bytes = serde_json::to_vec(&done).unwrap();
    let back: Notebook = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_vec(&back).unwrap(), bytes);
    assert_eq!(back.assess_claim(ClaimId(1)), done.assess_claim(ClaimId(1)));
}

/// 決定 6: a prediction wider than 5 times the instrument's error and 10 %
/// of the predicted value.
#[test]
fn a_prediction_too_wide_does_not_verify() {
    let second = bake(Batch {
        seed: 2,
        blank: true,
        ..BASE
    });
    for (width, wide) in [(0.002_7, false), (0.003, true), (0.01, true)] {
        let mut notebook = predicted(RuleVersion::V2, width, &bake(BASE));
        insert(&mut notebook, 2, 2, &second);
        let read = assayed(&notebook, 2, MIX, 0);
        let raw = assayed(&notebook, 2, RAW, 0);
        let m = reading(&notebook, read);
        let value = 0.1 * 0.021;
        assert!(
            value < 5.0 * m.maximum_error,
            "the meter bounds this reading"
        );
        let control = blank_at(raw, &notebook);
        let assessment = link(&mut notebook, 2, read, validation(Some(control)));
        assert_eq!(
            limits_of(&assessment, 2).contains(&EvidenceLimitation::PredictionTooWide),
            wide,
            "{width} {assessment:?}"
        );
    }
}

/// A qualitative observation needs a negative or positive control, and does
/// not count as a reproduction.
#[test]
fn an_observation_needs_a_control() {
    let first = bake(BASE);
    let second = bake(Batch {
        seed: 2,
        blank: true,
        ..BASE
    });
    let mut notebook = Notebook::default();
    notebook
        .add_claim(ClaimId(1), "加硫すると伸ばしても戻る".into())
        .unwrap();
    insert(&mut notebook, 1, 1, &first);
    let base = stretched(&notebook, 1, MIX);
    link(&mut notebook, 1, base, EvidenceRole::Observation);
    notebook
        .set_hypothesis(ClaimId(1), Some("加硫ゴムは戻る".into()))
        .unwrap();
    let cured = seen(&notebook, base);
    notebook
        .register_prediction(
            ClaimId(1),
            Prediction {
                id: PredictionId(1),
                statement: "次も同じ".into(),
                expected: ExpectedOutcome::Observation(cured.clone()),
            },
        )
        .unwrap();
    insert(&mut notebook, 2, 2, &second);
    let read = stretched(&notebook, 2, MIX);
    let raw = stretched(&notebook, 2, RAW);
    assert_ne!(seen(&notebook, raw), cured);
    let mut bare = notebook.clone();
    let assessment = link(&mut bare, 2, read, validation(None));
    assert_eq!(
        limits_of(&assessment, 2),
        [EvidenceLimitation::MissingControl]
    );
    let control = |kind| {
        Some(ControlCheck {
            source: raw,
            expected: ExpectedOutcome::Observation(seen(&notebook, raw)),
            kind: Some(kind),
        })
    };
    // The raw piece does not show it: a negative control, not a positive one.
    let mut wrong = notebook.clone();
    let positive = control(ControlKind::Positive);
    let assessment = link(&mut wrong, 2, read, validation(positive));
    assert_eq!(
        limits_of(&assessment, 2),
        [
            EvidenceLimitation::InvalidControl,
            EvidenceLimitation::MissingControl
        ]
    );
    let negative = control(ControlKind::Negative);
    let picked = notebook.picked_control(ClaimId(1), PredictionId(1), raw);
    assert_eq!(Some(picked.unwrap()), negative);
    let again = notebook.picked_control(ClaimId(1), PredictionId(1), read);
    assert_eq!(again.unwrap().kind, Some(ControlKind::Positive));
    let assessment = link(&mut notebook, 2, read, validation(negative));
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
    insert(&mut notebook, 3, 3, &bake(Batch { seed: 3, ..BASE }));
    let source = stretched(&notebook, 3, MIX);
    let assessment = link(
        &mut notebook,
        3,
        source,
        EvidenceRole::Reproduction {
            baseline: EvidenceId(2),
        },
    );
    assert_eq!(assessment.stage, KnowledgeStage::Verified);
    assert!(
        limits_of(&assessment, 3).contains(&EvidenceLimitation::QuantitativeComparisonRequired)
    );
}

/// A record without lineage (made before NOTE2c) says nothing about which
/// sample it read; saves keep their bytes and their version 1 stages.
#[test]
fn old_records_and_claims_keep_their_bytes() {
    let mut notebook = predicted(RuleVersion::V1, NARROW, &bake(BASE));
    let mut bare =
        NotebookRecord::from_lab(&bake(Batch { seed: 2, ..BASE }), metadata(2, 2)).unwrap();
    bare.lineage = None;
    bare.metadata.method = "結合硫黄の定量".into();
    notebook.insert_record(bare).unwrap();
    let read = assayed(&notebook, 2, MIX, 0);
    link(&mut notebook, 2, read, validation(None));
    let text = serde_json::to_string(&notebook).unwrap();
    assert!(!text.contains("\"rules\""), "version 1 writes no field");
    let back: Notebook = serde_json::from_str(&text).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), text);
    assert_eq!(back.claim(ClaimId(1)).unwrap().rules, RuleVersion::V1);
    // A version 1 claim's picked control still expects the prediction.
    let picked = back
        .picked_control(ClaimId(1), PredictionId(1), read)
        .unwrap();
    assert_eq!(picked.kind, None);
    assert_eq!(
        Some(&picked.expected),
        back.claim(ClaimId(1))
            .unwrap()
            .predictions()
            .next()
            .map(|p| &p.expected)
    );
    assert_eq!(
        back.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Verified
    );
    // The same records judged by version 2 say they cannot tell the samples.
    let json = {
        let mut json: serde_json::Value = serde_json::from_str(&text).unwrap();
        json["claims"]["1"]["rules"] = "V2".into();
        json
    };
    let upgraded: Notebook = serde_json::from_value(json).unwrap();
    let assessment = upgraded.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Candidate);
    assert!(limits_of(&assessment, 2).contains(&EvidenceLimitation::LineageUnknown));
    // A new claim is version 2.
    let mut fresh = Notebook::default();
    fresh.add_claim(ClaimId(1), "x".into()).unwrap();
    assert_eq!(fresh.claim(ClaimId(1)).unwrap().rules, RuleVersion::V2);
    assert!(serde_json::to_string(&fresh).unwrap().contains("\"V2\""));
}

/// 決定 2・3: the lineage is the same every time, differs between runs of the
/// same recipe, and the conditions do not depend on container names.
#[test]
fn lineage_is_deterministic_and_renumbers_containers() {
    let history = |record: &ExperimentRecord| {
        NotebookRecord::from_lab(record, metadata(1, 1))
            .unwrap()
            .steps
    };
    let one = bake(BASE);
    let a = record_lineage(one.seed, &history(&one), 0).unwrap();
    let b = record_lineage(one.seed, &history(&bake(BASE)), 0).unwrap();
    assert_eq!(a, b);
    let two = bake(Batch { seed: 2, ..BASE });
    let c = record_lineage(two.seed, &history(&two), 0).unwrap();
    let (x, y) = (&a.steps[&3], &c.steps[&3]);
    assert_eq!(x.conditions, y.conditions);
    assert!(x.preparations.is_disjoint(&y.preparations));
    assert!(x.independent(y) && y.independent(x));
    assert!(x.same_sample(&b.steps[&3]) && !x.independent(&b.steps[&3]));
    // Steps from the middle of an experiment keep their sample.
    let later = record_lineage(one.seed, &history(&one), 3).unwrap();
    assert_eq!(later.steps[&0], a.steps[&3]);
    // The same recipe into other containers is the same condition.
    let mut renamed = rubber_lab(2).unwrap();
    for op in [
        Operation::CoagulateLatex {
            latex: LATEX.into(),
            latex_kg: 0.5,
            acid: ACID.into(),
            acid_kg: 0.0025,
            rubber_to: "crepe".into(),
            serum_to: "whey".into(),
        },
        Operation::MillSulphur {
            rubber: "crepe".into(),
            rubber_kg: 0.05,
            sulphur: SULPHUR.into(),
            sulphur_kg: 0.005,
            to: "sheet-7".into(),
        },
        Operation::CureRubber {
            mix: "sheet-7".into(),
            temperature_k: 408.15,
            minutes: 90.0,
        },
        assay("sheet-7", "flask"),
    ] {
        renamed.execute(op).unwrap();
    }
    let record = renamed.record();
    let d = record_lineage(record.seed, &history(&record), 0).unwrap();
    assert_eq!(d.steps[&3].conditions, x.conditions);
    // Without any making, only separate aliquots from stock are independent.
    let mut stock = rubber_lab(5).unwrap();
    for to in ["cup-1", "cup-2"] {
        stock
            .execute(Operation::PourRubber {
                from: LATEX.into(),
                to: to.into(),
                mass_kg: 0.01,
            })
            .unwrap();
    }
    for lot in ["cup-1", "cup-2", "cup-1"] {
        stock
            .execute(Operation::ObserveRubber { lot: lot.into() })
            .unwrap();
    }
    let record = stock.record();
    let e = record_lineage(record.seed, &history(&record), 0).unwrap();
    // Steps 0 and 1 weigh the pours; 2 to 4 look at cup-1, cup-2, cup-1.
    let [first, second, again] = [2, 3, 4].map(|i| &e.steps[&i]);
    assert!(first.preparations.is_empty());
    assert!(first.independent(second));
    assert!(!first.independent(again) && first.same_sample(again));
}

/// Every instrument of every bench and every reading the lab works out has
/// an entry in the table (an unknown one counts for nothing).
#[test]
fn every_instrument_is_in_the_table() {
    use chemifacta_lab::{
        aluminium, ammonia_recovery as ammonia, bayer, chlor_alkali, coal_gas, copper_fire,
        copper_refining, copper_wet, dyeing, electro, fertilizer, glass, high_pressure, lead_acid,
        leclanche, lime, metallurgy, nickel, nitric, organic, petroleum, photo, preheater, resin,
        rubber, salt_lake, soap, sulfuric_acid as acid,
    };
    let labs = [
        acid::sulfuric_lab(1).unwrap().record(),
        acid::sulfuric_plant_lab(1).unwrap().record(),
        ammonia::recovery_lab(1).unwrap().record(),
        ammonia::recovery_lab_blank(1).unwrap().record(),
        preheater::mother_liquor_lab(1).unwrap().record(),
        preheater::standard_sample_lab(1).unwrap().record(),
        chlor_alkali::chlor_alkali_lab(1).unwrap().record(),
        coal_gas::coal_gas_lab(1).unwrap().record(),
        copper_refining::copper_refining_lab(1).unwrap().record(),
        copper_wet::copper_wet_lab(1).unwrap().record(),
        copper_fire::copper_fire_lab(1).unwrap().record(),
        dyeing::dyeing_lab(1).unwrap().record(),
        lead_acid::lead_acid_lab(1).unwrap().record(),
        leclanche::leclanche_lab(1).unwrap().record(),
        nickel::nickel_lab(1).unwrap().record(),
        aluminium::aluminium_lab(1).unwrap().record(),
        bayer::bayer_lab(1).unwrap().record(),
        photo::photo_lab(1).unwrap().record(),
        electro::electro_lab(1).unwrap().record(),
        electro::panel_lab(1).unwrap().record(),
        fertilizer::fertilizer_lab(1).unwrap().record(),
        glass::glass_lab(1).unwrap().record(),
        high_pressure::high_pressure_lab(1).unwrap().record(),
        lime::lime_lab(1).unwrap().record(),
        metallurgy::metallurgy_lab(1).unwrap().record(),
        metallurgy::metallurgy_panel_lab(1).unwrap().record(),
        nitric::nitric_lab(1).unwrap().record(),
        organic::organic_lab(1).unwrap().record(),
        petroleum::petroleum_lab(1).unwrap().record(),
        rubber::rubber_lab(1).unwrap().record(),
        resin::resin_lab(1).unwrap().record(),
        cellulose::cellulose_lab(1).unwrap().record(),
        salt_lake::laboratory(1).unwrap().record(),
        soap::soap_lab(1).unwrap().record(),
    ];
    let mut ids: BTreeSet<String> = labs
        .iter()
        .flat_map(|r| r.initial.instruments.keys().cloned())
        .collect();
    let derived = derived_readings();
    assert!(derived.len() > 25, "{derived:?}");
    ids.extend(derived);
    // The scan does not see names taken from an array.
    ids.insert(coal_gas::CARBON_MONOXIDE_FRACTION.to_owned());
    // The central bench's own instruments.
    ids.extend(["balance", "thermometer", "ph-meter", "volume-meter"].map(str::to_owned));
    // The scan also picks up the bottles those readings name.
    use chlor_alkali as salt;
    use high_pressure as hp;
    let bottles = [
        salt::ALKALI_TITRATION,
        salt::CHLORIDE_TITRATION,
        salt::GAS_AFTER_CARBON_DIOXIDE,
        salt::GAS_AFTER_CHLORINE,
        salt::GAS_AFTER_OXYGEN,
        salt::GAS_HOLDER,
        salt::GAS_SAMPLE,
        hp::HEMPEL_AFTER_ALKALI,
        hp::HEMPEL_AFTER_COMBUSTION,
        hp::HEMPEL_AFTER_PYROGALLOL,
        hp::HEMPEL_SAMPLE,
        coal_gas::HEMPEL_AFTER_CUPROUS,
    ];
    let unknown: Vec<&String> = ids
        .iter()
        .filter(|id| !bottles.contains(&id.as_str()))
        .filter(|id| instrument_facts(id).is_none())
        .collect();
    assert!(unknown.is_empty(), "not in the table: {unknown:?}");
}

/// The IDs the lab's sources give readings they work out or take under a
/// name of their own: `instrument: X.into()`, the instrument argument of
/// `derived`, and the tables `derived` is called with.
fn derived_readings() -> BTreeSet<String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../chemifacta-lab/src");
    let sources: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    let constants = |text: &str| -> BTreeMap<String, String> {
        text.lines()
            .filter_map(|line| {
                let rest = line.trim().split_once("const ")?.1;
                let (name, value) = rest.split_once(": &str = \"")?;
                Some((name.to_owned(), value.split_once('"')?.0.to_owned()))
            })
            .collect()
    };
    let everywhere: BTreeMap<String, String> = sources.iter().flat_map(|s| constants(s)).collect();
    let is_constant = |word: &str| {
        word.len() > 2
            && word
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    };
    let mut out = BTreeSet::new();
    for source in &sources {
        let own = constants(source);
        let mut add = |name: &str| {
            if let Some(value) = own.get(name).or_else(|| everywhere.get(name)) {
                out.insert(value.clone());
            }
        };
        for piece in source.split("instrument: ").skip(1) {
            let word: String = piece
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if is_constant(&word) && piece[word.len()..].starts_with(".into()") {
                add(&word);
            }
        }
        let lines: Vec<&str> = source.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            if !line.contains("derived(") || line.contains("fn derived(") {
                continue;
            }
            // The call's own lines, and the table before it.
            let call: String = lines[at..(at + 6).min(lines.len())]
                .iter()
                .map(|l| l.trim())
                .collect::<Vec<_>>()
                .join(" ");
            let third = call
                .split_once("derived(")
                .and_then(|(_, a)| a.split(',').nth(2))
                .unwrap_or_default()
                .trim();
            if is_constant(third) {
                add(third);
                continue;
            }
            for (i, row) in lines[at.saturating_sub(80)..at].iter().enumerate() {
                let row = row.trim().trim_start_matches('(').trim_end_matches(',');
                let next = lines[at.saturating_sub(80) + i].trim();
                if is_constant(row) && (next.ends_with(',') || next.starts_with('(')) {
                    add(row);
                }
            }
        }
        // `derived_measurement`'s second argument (which may choose between
        // two names).
        for (at, line) in lines.iter().enumerate() {
            if !line.contains("derived_measurement(") || line.contains("fn derived_measurement(") {
                continue;
            }
            let call: String = lines[at..(at + 4).min(lines.len())]
                .iter()
                .map(|l| l.trim())
                .collect::<Vec<_>>()
                .join(" ");
            let second = call
                .split_once("derived_measurement(")
                .and_then(|(_, a)| a.split(',').nth(1))
                .unwrap_or_default();
            for word in second.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                if is_constant(word) {
                    add(word);
                }
            }
        }
    }
    out
}

/// NOTE2d: the blank test run in the same work is the blank the rules take.
#[test]
fn a_blank_test_of_the_same_run_verifies() {
    let first = bake(BASE);
    let mut second = rubber_lab(2).unwrap();
    for step in &bake(Batch { seed: 2, ..BASE }).steps {
        second.execute(step.operation.clone()).unwrap();
    }
    second
        .execute(Operation::Blank {
            of: Box::new(assay(MIX, "unused")),
        })
        .unwrap();
    let mut notebook = predicted(RuleVersion::V2, NARROW, &first);
    insert(&mut notebook, 2, 2, &second.record());
    let read = assayed(&notebook, 2, MIX, 0);
    let candidates = notebook
        .control_candidates(ClaimId(1), PredictionId(1), read)
        .unwrap();
    let [blank] = &candidates[..] else {
        panic!("{candidates:?}")
    };
    assert_eq!(blank.kind, Some(ControlKind::Blank));
    assert_eq!(blank.source.record, RecordId(2));
    // The blank's own lineage: no sample.
    let record = notebook.record(RecordId(2)).unwrap();
    let sample = &record.lineage.as_ref().unwrap().steps[&blank.source.step];
    assert!(sample.preparations.is_empty() && sample.draws.is_empty());
    assert!(matches!(
        record.steps[blank.source.step].operation,
        PlayerOperation::Blank { .. }
    ));
    let mut bare = notebook.clone();
    let assessment = link(&mut bare, 2, read, validation(None));
    assert_eq!(
        limits_of(&assessment, 2),
        [EvidenceLimitation::MissingBlank]
    );
    let assessment = link(&mut notebook, 2, read, validation(Some(blank.clone())));
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
    // A blank is not another sample to validate or reproduce with.
    let assessment = link(&mut notebook, 3, blank.source, validation(None));
    assert!(limits_of(&assessment, 3).contains(&EvidenceLimitation::SameSample));
}

/// NOTE2d: a direct titration's burette is the analysis' titre: it needs a
/// blank titration of the same run, and the same burette is its blank.
#[test]
fn a_titre_needs_a_blank_titration() {
    use chemifacta_lab::fertilizer::{self, BURETTE, CHAMBER_ACID, fertilizer_lab};
    let titrate = Operation::TitrateFertilizerAcid {
        lot: CHAMBER_ACID.into(),
        sample_kg: 0.002,
    };
    let run = |seed: u64, blank: bool| {
        let mut lab = fertilizer_lab(seed).unwrap();
        lab.execute(titrate.clone()).unwrap();
        if blank {
            lab.execute(Operation::Blank {
                of: Box::new(titrate.clone()),
            })
            .unwrap();
        }
        lab.record()
    };
    let titre = |notebook: &Notebook, id: u64, step: usize| {
        let record = notebook.record(RecordId(id)).unwrap();
        let index = record.steps[step]
            .report
            .measurements
            .iter()
            .position(|m| m.instrument == BURETTE)
            .unwrap();
        EvidenceRef {
            record: RecordId(id),
            step,
            datum: DatumRef::Measurement(index),
        }
    };
    let mut notebook = Notebook::default();
    notebook
        .add_claim(ClaimId(1), "室の酸の滴定値".into())
        .unwrap();
    insert(&mut notebook, 1, 1, &run(11, false));
    let base = titre(&notebook, 1, 0);
    link(&mut notebook, 1, base, EvidenceRole::Observation);
    notebook
        .set_hypothesis(ClaimId(1), Some("同じ量なら同じ滴定値".into()))
        .unwrap();
    let value = reading(&notebook, base).value;
    let width = notebook.widest_prediction(value, None, Some(base)).unwrap();
    let error = reading(&notebook, base).maximum_error;
    assert!((width - (0.1 * value).max(5.0 * error)).abs() < 1e-15);
    let predict = |notebook: &mut Notebook, bound: f64| {
        notebook
            .register_prediction(
                ClaimId(1),
                Prediction {
                    id: PredictionId(1),
                    statement: "次の滴定も同じ".into(),
                    expected: ExpectedOutcome::Measurement(Quantity {
                        value,
                        unit: QuantityUnit::CubicMetre,
                        standard_uncertainty: bound / 2.0,
                        maximum_error: bound,
                    }),
                },
            )
            .unwrap();
    };
    let mut wide = notebook.clone();
    predict(&mut wide, width * 1.5);
    predict(&mut notebook, width);
    insert(&mut notebook, 2, 2, &run(12, true));
    insert(&mut wide, 2, 2, &run(12, true));
    let read = titre(&notebook, 2, 0);
    let (_, technique) = chemifacta_research::verification::measurand(
        notebook.record(RecordId(2)).unwrap(),
        0,
        read.datum,
    )
    .unwrap();
    assert_eq!(
        technique,
        chemifacta_research::verification::Technique::Titrimetry
    );
    let blank = notebook
        .control_candidates(ClaimId(1), PredictionId(1), read)
        .unwrap();
    assert_eq!(blank.len(), 1, "{blank:?}");
    assert_eq!(blank[0].source, titre(&notebook, 2, 1));
    let assessment = link(&mut notebook, 2, read, validation(Some(blank[0].clone())));
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
    let assessment = link(&mut wide, 2, read, validation(Some(blank[0].clone())));
    assert_eq!(
        limits_of(&assessment, 2),
        [EvidenceLimitation::PredictionTooWide]
    );
    // The refusal names the limit the validation's reading gave.
    let limit = assessment.explanations[1].widest.unwrap();
    assert!((limit - (0.1 * value).max(5.0 * reading(&wide, read).maximum_error)).abs() < 1e-15);
    insert(&mut notebook, 3, 3, &run(13, false));
    let again = titre(&notebook, 3, 0);
    let assessment = link(
        &mut notebook,
        3,
        again,
        EvidenceRole::Reproduction {
            baseline: EvidenceId(2),
        },
    );
    assert_eq!(
        assessment.stage,
        KnowledgeStage::Reproducible,
        "{assessment:?}"
    );
    // The blank takes the analysis' treatment (an extraction's solvent).
    let mut lab = fertilizer_lab(14).unwrap();
    for op in [
        Operation::MixSuperphosphate {
            phosphate: fertilizer::FL_PHOSPHATE_ROCK.into(),
            phosphate_kg: 0.250,
            acid: CHAMBER_ACID.into(),
            acid_kg: 0.250,
            product: "super".into(),
        },
        Operation::ExtractPhosphorus {
            sample: "super".into(),
            sample_kg: 0.010,
            extract: "extract".into(),
            mode: chemifacta_core::fertilizer::analysis::ExtractionMode::Water,
        },
        Operation::PrecipitatePhosphorus {
            extract: "extract".into(),
            precipitate: "ppt".into(),
            magnesia_mg_mol: 0.05,
            ammonia_nh3_mol: 0.10,
        },
        Operation::IgnitePyrophosphate {
            precipitate: "ppt".into(),
            ignited: "ign".into(),
            temperature_k: 973.15,
        },
    ] {
        lab.execute(op).unwrap();
    }
    let calculate = Operation::CalculatePhosphorusFraction {
        pyrophosphate_kg: 0.0001,
        sample_kg: 0.002,
        as_p2o5: true,
    };
    lab.execute(calculate.clone()).unwrap();
    lab.execute(Operation::Blank {
        of: Box::new(calculate),
    })
    .unwrap();
    let record = NotebookRecord::from_lab(&lab.record(), metadata(1, 1)).unwrap();
    let lineage = record.lineage.as_ref().unwrap();
    // The mix reads its product; the calculation reads the ignited weighing.
    let calculated = record
        .steps
        .iter()
        .position(|s| {
            matches!(
                s.operation,
                PlayerOperation::CalculatePhosphorusFraction { .. }
            )
        })
        .unwrap();
    let (sample, blank) = (
        &lineage.steps[&calculated],
        &lineage.steps[&(calculated + 1)],
    );
    assert_eq!(sample.treatments, blank.treatments);
    assert!(sample.treatments.contains("extraction:water"), "{sample:?}");
    assert!(!sample.same_sample(blank));
}

/// NOTE2d: a negative or positive control kept on its own serves the
/// validations it fits.
#[test]
fn a_control_linked_on_its_own_serves_a_validation() {
    let first = bake(BASE);
    let second = bake(Batch {
        seed: 2,
        blank: true,
        ..BASE
    });
    let mut notebook = Notebook::default();
    notebook
        .add_claim(ClaimId(1), "加硫すると伸ばしても戻る".into())
        .unwrap();
    insert(&mut notebook, 1, 1, &first);
    let base = stretched(&notebook, 1, MIX);
    link(&mut notebook, 1, base, EvidenceRole::Observation);
    notebook
        .set_hypothesis(ClaimId(1), Some("加硫ゴムは戻る".into()))
        .unwrap();
    let cured = seen(&notebook, base);
    notebook
        .register_prediction(
            ClaimId(1),
            Prediction {
                id: PredictionId(1),
                statement: "次も同じ".into(),
                expected: ExpectedOutcome::Observation(cured),
            },
        )
        .unwrap();
    insert(&mut notebook, 2, 2, &second);
    let read = stretched(&notebook, 2, MIX);
    let raw = stretched(&notebook, 2, RAW);
    let candidates = notebook
        .control_candidates(ClaimId(1), PredictionId(1), read)
        .unwrap();
    assert!(
        candidates
            .iter()
            .any(|c| c.source == raw && c.kind == Some(ControlKind::Negative)),
        "{candidates:?}"
    );
    let link_control = |notebook: &mut Notebook, id: u64, kind: ControlKind| {
        notebook
            .link_evidence(
                ClaimId(1),
                Evidence {
                    id: EvidenceId(id),
                    source: raw,
                    stance: Stance::Related,
                    role: EvidenceRole::Control { kind },
                    rationale: "生ゴムは戻らない".into(),
                },
            )
            .unwrap();
        notebook.assess_claim(ClaimId(1)).unwrap()
    };
    // Before the validation it only waits for one.
    let mut early = notebook.clone();
    let assessment = link_control(&mut early, 2, ControlKind::Negative);
    assert_eq!(limits_of(&assessment, 2), []);
    assert_eq!(assessment.stage, KnowledgeStage::Candidate);
    let assessment = link(&mut early, 3, read, validation(None));
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
    assert_eq!(limits_of(&assessment, 2), []);
    // The wrong kind is refused where it stands, and the validation waits.
    let mut wrong = notebook.clone();
    link(&mut wrong, 2, read, validation(None));
    let assessment = link_control(&mut wrong, 3, ControlKind::Positive);
    assert_eq!(assessment.stage, KnowledgeStage::Candidate);
    assert_eq!(
        limits_of(&assessment, 3),
        [EvidenceLimitation::InvalidControl]
    );
    assert_eq!(
        limits_of(&assessment, 2),
        [EvidenceLimitation::MissingControl]
    );
    let assessment = link_control(&mut wrong, 4, ControlKind::Negative);
    assert_eq!(assessment.stage, KnowledgeStage::Verified);
    // Version 1 ignores it, and it survives a save.
    let mut old = notebook.clone();
    let text = serde_json::to_string(&old).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&text).unwrap();
    json["claims"]["1"].as_object_mut().unwrap().remove("rules");
    old = serde_json::from_value(json).unwrap();
    let before = old.assess_claim(ClaimId(1)).unwrap().stage;
    link_control(&mut old, 2, ControlKind::Negative);
    assert_eq!(old.assess_claim(ClaimId(1)).unwrap().stage, before);
    let saved = serde_json::to_vec(&early).unwrap();
    let back: Notebook = serde_json::from_slice(&saved).unwrap();
    assert_eq!(serde_json::to_vec(&back).unwrap(), saved);
}

/// NOTE2d: a worked result belongs to the sample whose weighing it uses, not
/// to the glassware its reading names (the iron result names the first set
/// whichever set held the residue).
#[test]
fn a_second_assay_is_another_sample() {
    use chemifacta_lab::metallurgy::{self, ACID, AMMONIA, BALANCE};
    let mut lab = metallurgy::metallurgy_panel_lab(3).unwrap();
    let mut calculated = Vec::new();
    for set in [1, 2] {
        let glass = metallurgy::assay_set(set);
        let steps = vec![
            Operation::SampleLot {
                from: metallurgy::ORE.into(),
                to: format!("sample-{set}"),
                mass_kg: 0.0005,
            },
            Operation::DigestInAcid {
                sample: format!("sample-{set}"),
                acid: ACID.into(),
                beaker: glass.beaker.clone(),
                acid_m3: 20e-6,
                seconds: 3600.0,
            },
            Operation::Filter {
                from: glass.beaker.clone(),
                filtrate: glass.filtrate.clone(),
                paper: glass.residue_paper.clone(),
            },
            Operation::Transfer {
                from: AMMONIA.into(),
                to: glass.filtrate.clone(),
                fraction: 0.1,
                selection: Selection::Liquid,
            },
            Operation::Filter {
                from: glass.filtrate.clone(),
                filtrate: glass.waste.clone(),
                paper: glass.precipitate_paper.clone(),
            },
            Operation::IgnitePrecipitate {
                paper: glass.precipitate_paper.clone(),
                crucible: glass.crucible.clone(),
                temperature_k: 1173.15,
                seconds: 1800.0,
            },
        ];
        for op in steps {
            lab.execute(op).unwrap();
        }
        let weighed = lab
            .execute(Operation::Measure {
                vessel: glass.crucible.clone(),
                instrument: BALANCE.into(),
                tare_kg: VesselSpec::beaker(3e-5).tare_kg,
            })
            .unwrap();
        lab.execute(Operation::CalculateIronFraction {
            balance: BALANCE.into(),
            residue_kg: weighed.measurements[0].value,
            sample_kg: 0.0005,
        })
        .unwrap();
        calculated.push(lab.record().steps.len() - 1);
    }
    let record = NotebookRecord::from_lab(&lab.record(), metadata(1, 1)).unwrap();
    let lineage = record.lineage.as_ref().unwrap();
    let [first, second] = [calculated[0], calculated[1]].map(|i| &lineage.steps[&i]);
    assert!(
        first.independent(second) && !first.same_sample(second),
        "{first:?} {second:?}"
    );
}

/// N2d.1: a stage count belongs to the pot and head samples whose strength
/// readings it uses, even when another sample was handled in between.
#[test]
fn a_stage_count_follows_its_strength_readings() {
    use chemifacta_core::organic_still::binary::{RefluxSettings, StillKind};
    use chemifacta_lab::organic;
    let mut lab = organic::organic_lab(7).unwrap();
    let strength = |lab: &mut Lab, lot: &str| {
        lab.execute(Operation::MeasureSpiritStrength { lot: lot.into() })
            .unwrap()
            .measurements
            .iter()
            .find(|m| m.instrument == organic::STRENGTH)
            .unwrap()
            .value
    };
    let (mut heads, mut counts) = (Vec::new(), Vec::new());
    for flask in ["wash-1", "wash-2"] {
        for (from, mass_kg) in [(organic::ETHANOL, 0.05), (organic::WATER, 0.95)] {
            lab.execute(Operation::PourOrganic {
                from: from.into(),
                to: flask.into(),
                mass_kg,
            })
            .unwrap();
        }
        let pot = strength(&mut lab, flask);
        let sample = format!("{flask}-head");
        lab.execute(Operation::SampleAtTotalReflux {
            charge: flask.into(),
            sample: sample.clone(),
            settings: RefluxSettings {
                still: StillKind::FractionatingColumn,
                sample_kg: 0.01,
                reflux_s: 1800.0,
                pressure_pa: 101_325.0,
            },
        })
        .unwrap();
        let head = strength(&mut lab, &sample);
        heads.push(lab.record().steps.len() - 1);
        // Something else is handled before the stages are worked out.
        lab.execute(Operation::ObserveOrganic {
            lot: organic::TAR.into(),
        })
        .unwrap();
        lab.execute(Operation::CalculateStillStages {
            pot_fraction: pot,
            distillate_fraction: head,
        })
        .unwrap();
        counts.push(lab.record().steps.len() - 1);
    }
    let record = NotebookRecord::from_lab(&lab.record(), metadata(1, 1)).unwrap();
    let lineage = record.lineage.as_ref().unwrap();
    for (head, count) in heads.iter().zip(&counts) {
        let (head, count) = (&lineage.steps[head], &lineage.steps[count]);
        assert!(
            count.same_sample(head) && !count.stocks.contains(organic::TAR),
            "{head:?} {count:?}"
        );
    }
    let [first, second] = [counts[0], counts[1]].map(|i| &lineage.steps[&i]);
    assert!(
        first.independent(second) && !first.same_sample(second),
        "{first:?} {second:?}"
    );
}

/// HP1e-3: the nitric bench's titration is a direct one: its burette titre
/// and the acid fraction worked from it need a blank of the same run; two
/// retort runs are independent samples, and poured acid keeps both its
/// makings.
#[test]
fn a_nitric_titration_needs_the_same_runs_blank() {
    use chemifacta_lab::nitric::{
        ACID_FRACTION, BURETTE, DRIED_SODA_NITRE, SULFURIC_ACID, nitric_lab,
    };
    let retort = |kg: f64, tag: &str| Operation::NitricRetort {
        nitre: DRIED_SODA_NITRE.into(),
        nitre_kg: kg,
        acid: SULFURIC_ACID.into(),
        acid_kg: kg * 1.03,
        pot_temperature_k: 523.15,
        condenser_temperature_k: 288.15,
        distillate_into: format!("acid{tag}"),
        cake_into: format!("cake{tag}"),
        gas_into: format!("fumes{tag}"),
    };
    let titrate = Operation::NitricTitrate {
        lot: "acid1".into(),
        sample_kg: 0.001,
    };
    let run = |seed: u64, blank: bool| {
        let mut lab = nitric_lab(seed).unwrap();
        lab.execute(retort(0.2, "1")).unwrap();
        lab.execute(titrate.clone()).unwrap();
        if blank {
            lab.execute(Operation::Blank {
                of: Box::new(titrate.clone()),
            })
            .unwrap();
        }
        lab.record()
    };
    let datum = |notebook: &Notebook, id: u64, step: usize, instrument: &str| {
        let record = notebook.record(RecordId(id)).unwrap();
        let index = record.steps[step]
            .report
            .measurements
            .iter()
            .position(|m| m.instrument == instrument)
            .unwrap();
        EvidenceRef {
            record: RecordId(id),
            step,
            datum: DatumRef::Measurement(index),
        }
    };
    let measurand = |notebook: &Notebook, source: EvidenceRef| {
        chemifacta_research::verification::measurand(
            notebook.record(source.record).unwrap(),
            source.step,
            source.datum,
        )
        .unwrap()
    };
    for instrument in [ACID_FRACTION, BURETTE] {
        let mut notebook = Notebook::default();
        notebook
            .add_claim(ClaimId(1), "レトルトの酸の濃さ".into())
            .unwrap();
        insert(&mut notebook, 1, 1, &run(21, false));
        let base = datum(&notebook, 1, 1, instrument);
        assert_eq!(
            measurand(&notebook, base).1,
            chemifacta_research::verification::Technique::Titrimetry
        );
        assert!(matches!(
            notebook.record(RecordId(1)).unwrap().steps[0].operation,
            PlayerOperation::NitricRetort { .. }
        ));
        link(&mut notebook, 1, base, EvidenceRole::Observation);
        notebook
            .set_hypothesis(ClaimId(1), Some("同じ蒸留なら同じ濃さ".into()))
            .unwrap();
        let first = reading(&notebook, base);
        let width = notebook
            .widest_prediction(first.value, None, Some(base))
            .unwrap();
        notebook
            .register_prediction(
                ClaimId(1),
                Prediction {
                    id: PredictionId(1),
                    statement: "次の蒸留も同じ".into(),
                    expected: ExpectedOutcome::Measurement(Quantity {
                        value: first.value,
                        unit: if instrument == BURETTE {
                            QuantityUnit::CubicMetre
                        } else {
                            QuantityUnit::Fraction
                        },
                        standard_uncertainty: width / 2.0,
                        maximum_error: width,
                    }),
                },
            )
            .unwrap();
        insert(&mut notebook, 2, 2, &run(22, true));
        let read = datum(&notebook, 2, 1, instrument);
        let candidates = notebook
            .control_candidates(ClaimId(1), PredictionId(1), read)
            .unwrap();
        let [blank] = &candidates[..] else {
            panic!("{instrument}: {candidates:?}")
        };
        assert_eq!(blank.source, datum(&notebook, 2, 2, instrument));
        let mut bare = notebook.clone();
        let assessment = link(&mut bare, 2, read, validation(None));
        assert_eq!(
            limits_of(&assessment, 2),
            [EvidenceLimitation::MissingBlank],
            "{instrument}"
        );
        let assessment = link(&mut notebook, 2, read, validation(Some(blank.clone())));
        assert_eq!(
            assessment.stage,
            KnowledgeStage::Verified,
            "{instrument}: {assessment:?}"
        );
    }
    // Poured acid has both retorts in its history.
    let mut lab = nitric_lab(23).unwrap();
    for op in [
        retort(0.2, "1"),
        retort(0.2, "2"),
        Operation::NitricPour {
            from: "acid2".into(),
            into: "acid1".into(),
        },
        titrate.clone(),
    ] {
        lab.execute(op).unwrap();
    }
    let record = NotebookRecord::from_lab(&lab.record(), metadata(1, 1)).unwrap();
    let steps = &record.lineage.as_ref().unwrap().steps;
    assert_eq!(steps[&3].preparations.len(), 2, "{:?}", steps[&3]);
    assert!(steps[&0].preparations.len() == 1 && steps[&1].preparations.len() == 1);
}
