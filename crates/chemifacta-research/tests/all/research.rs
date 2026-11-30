//! The M4 rules, held on claims of rule version 1: what claims saved before
//! NOTE2c are still judged by (their stages never change). Version 2 is in
//! `note2c.rs`.

use std::collections::BTreeMap;

use chemifacta_lab::*;
use chemifacta_research::*;

fn metadata(id: u64, day: u64, aliquot: &str, method: &str) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day,
            second_of_day: 100,
        },
        purpose: "試料 A の分析".into(),
        method: method.into(),
        aliquot: aliquot.into(),
        conditions: BTreeMap::new(),
        notes: "プレイヤーが記入した実験記録".into(),
    }
}

fn quantity(value: f64, unit: QuantityUnit, error: f64) -> Quantity {
    Quantity {
        value,
        unit,
        standard_uncertainty: error / 2.0,
        maximum_error: error,
    }
}

fn observed_record(id: u64, day: u64, aliquot: &str, white: bool, mass: f64) -> NotebookRecord {
    let observation = if white {
        ObservationKind::PrecipitateAppeared {
            color: Color::White,
        }
    } else {
        ObservationKind::NoVisibleChange
    };
    NotebookRecord::from_player_steps(
        metadata(id, day, aliquot, "沈殿・ろ過・秤量"),
        vec![NotebookStep {
            operation: PlayerOperation::Measure {
                vessel: "paper-a".into(),
                instrument: "balance".into(),
                tare_kg: 0.05,
            },
            report: PlayerReport {
                time_s: 0.0,
                measurements: vec![Measurement {
                    vessel: "paper-a".into(),
                    instrument: "balance".into(),
                    time_s: 0.0,
                    value: mass,
                    unit: Unit::Kilogram,
                    resolution: 1e-6,
                    standard_uncertainty: 1e-6,
                    maximum_error: 2e-6,
                    calibration: Calibration::Calibrated,
                }],
                observations: vec![Observation {
                    vessel: "unknown-a".into(),
                    kind: observation,
                }],
                indicator: None,
                notices: Vec::new(),
            },
        }],
    )
    .unwrap()
}

fn reference(id: u64, datum: DatumRef) -> EvidenceRef {
    EvidenceRef {
        record: RecordId(id),
        step: 0,
        datum,
    }
}

fn evidence(id: u64, record: u64, datum: DatumRef, stance: Stance, role: EvidenceRole) -> Evidence {
    Evidence {
        id: EvidenceId(id),
        source: reference(record, datum),
        stance,
        role,
        rationale: "観察と測定に基づくプレイヤーの解釈".into(),
    }
}

fn white_prediction(id: u64) -> Prediction {
    Prediction {
        id: PredictionId(id),
        statement: "別の分取に同じ操作を行うと白沈殿が出る".into(),
        expected: ExpectedOutcome::Observation(ObservationKind::PrecipitateAppeared {
            color: Color::White,
        }),
    }
}

fn candidate() -> Notebook {
    let mut notebook = Notebook::default();
    notebook
        .add_claim_under(
            ClaimId(1),
            "試料 A は塩化物イオンを含む".into(),
            chemifacta_research::RuleVersion::V1,
        )
        .unwrap();
    notebook
        .insert_record(observed_record(1, 1, "a-1", true, 0.001))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                1,
                1,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Observation,
            ),
        )
        .unwrap();
    notebook
        .set_hypothesis(ClaimId(1), Some("銀塩の白沈殿が塩化物を示す可能性".into()))
        .unwrap();
    notebook
}

fn verified() -> Notebook {
    let mut notebook = candidate();
    notebook
        .register_prediction(ClaimId(1), white_prediction(1))
        .unwrap();
    notebook
        .insert_record(observed_record(2, 1, "blank-1", false, 0.0))
        .unwrap();
    notebook
        .insert_record(observed_record(3, 1, "a-2", true, 0.001))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                2,
                3,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: Some(ControlCheck {
                        source: reference(2, DatumRef::Observation(0)),
                        expected: ExpectedOutcome::Observation(ObservationKind::NoVisibleChange),
                        kind: None,
                    }),
                },
            ),
        )
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                3,
                3,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Observation,
            ),
        )
        .unwrap();
    notebook
}

fn reproducible() -> Notebook {
    let mut notebook = verified();
    notebook
        .insert_record(observed_record(4, 2, "a-3", true, 0.001001))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                4,
                4,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Reproduction {
                    baseline: EvidenceId(3),
                },
            ),
        )
        .unwrap();
    notebook
}

#[test]
fn chloride_claim_progresses_and_contradiction_downgrades_with_explanation() {
    let mut notebook = Notebook::default();
    notebook
        .add_claim_under(
            ClaimId(1),
            "試料 A は塩化物イオンを含む".into(),
            chemifacta_research::RuleVersion::V1,
        )
        .unwrap();
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Unobserved
    );
    notebook
        .insert_record(observed_record(1, 1, "a-1", true, 0.001))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                1,
                1,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Observation,
            ),
        )
        .unwrap();
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Observed
    );
    notebook
        .set_hypothesis(ClaimId(1), Some("塩化物の候補".into()))
        .unwrap();
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Candidate
    );
    let verified = verified();
    let assessment = verified.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Verified);
    assert!(
        assessment.explanations[1]
            .contributions
            .contains(&Contribution::IndependentPredictedValidation)
    );
    let mut notebook = reproducible();
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Reproducible
    );
    notebook
        .insert_record(observed_record(5, 3, "a-4", false, 0.0))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                5,
                5,
                DatumRef::Observation(0),
                Stance::Contradicts,
                EvidenceRole::Observation,
            ),
        )
        .unwrap();
    let assessment = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Observed);
    assert_eq!(assessment.contradictions, vec![EvidenceId(5)]);
    assert!(
        assessment.explanations[4]
            .contributions
            .contains(&Contribution::ContradictsClaim)
    );
    notebook.unlink_evidence(ClaimId(1), EvidenceId(5)).unwrap();
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Reproducible
    );
}

fn amount(formula: &str, phase: Phase, mol: f64) -> ChemicalAmount {
    ChemicalAmount {
        formula: formula.into(),
        phase,
        mol,
    }
}

fn solution(litres: f64, solutes: &[(&str, f64)]) -> Vessel {
    let mut vessel = Vessel::empty(VesselSpec::beaker(0.002));
    vessel
        .inventory
        .push(amount("H2O", Phase::Liquid, litres / 0.018015));
    for (formula, mol) in solutes {
        vessel.inventory.push(amount(formula, Phase::Aqueous, *mol));
    }
    vessel
}

fn titration(seed: u64, added_volume_m3: f64) -> ExperimentRecord {
    let mut bench = Bench::default();
    bench.vessels.insert(
        "unknown-a".into(),
        solution(0.050, &[("H+", 0.0005), ("Cl-", 0.0005)]),
    );
    bench.vessels.insert(
        "reagent-b".into(),
        solution(0.050, &[("Na+", 0.005), ("OH-", 0.005)]),
    );
    bench.instruments.insert(
        "ph".into(),
        Instrument {
            kind: InstrumentKind::PhMeter,
            resolution: 0.001,
            random_half_width: 0.002,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.3,
        },
    );
    let mut lab = Lab::new(bench, seed).unwrap();
    lab.execute(Operation::SetBath {
        vessel: "unknown-a".into(),
        temperature_k: Some(298.15),
    })
    .unwrap();
    lab.execute(Operation::SetBath {
        vessel: "reagent-b".into(),
        temperature_k: Some(298.15),
    })
    .unwrap();
    lab.execute(Operation::Transfer {
        from: "reagent-b".into(),
        to: "unknown-a".into(),
        fraction: added_volume_m3 / 0.000050,
        selection: Selection::Liquid,
    })
    .unwrap();
    lab.execute(Operation::Measure {
        vessel: "unknown-a".into(),
        instrument: "ph".into(),
        tare_kg: 0.0,
    })
    .unwrap();
    lab.record()
}

fn titration_notebook() -> Notebook {
    let mut notebook = Notebook::default();
    for (id, volume) in [(1, 4e-6), (2, 5e-6), (3, 6e-6)] {
        let mut meta = metadata(id, id, "a", "滴定");
        meta.conditions.insert(
            "added-volume".into(),
            quantity(volume, QuantityUnit::CubicMetre, 1e-8),
        );
        notebook
            .insert_record(NotebookRecord::from_lab(&titration(7, volume), meta).unwrap())
            .unwrap();
    }
    notebook
}

fn ph_query() -> GraphQuery {
    GraphQuery {
        condition: "added-volume".into(),
        measurement: MeasurementSelector {
            vessel: Some("unknown-a".into()),
            instrument: Some("ph".into()),
        },
    }
}

#[test]
fn extracts_real_lab_titration_ph_volume_series_with_uncertainties() {
    let notebook = titration_notebook();
    let ids = [RecordId(1), RecordId(2), RecordId(3)];
    let series = notebook.graph_series(&ids, &ph_query()).unwrap();
    assert_eq!(series.x_unit, QuantityUnit::CubicMetre);
    assert_eq!(series.y_unit, QuantityUnit::Ph);
    assert_eq!(series.points.len(), 3);
    assert_eq!(series.points[1].record, RecordId(2));
    assert_eq!(series.points[1].step, 3);
    assert!((series.points[1].y.value - 7.0).abs() < 0.03);
    assert!(series.points[0].y.value < 3.0);
    assert!(series.points[2].y.value > 10.0);
    for p in &series.points {
        assert_eq!(p.x.maximum_error, 1e-8);
        assert!(p.y.standard_uncertainty > 0.0);
        assert!(p.y.maximum_error >= p.y.standard_uncertainty);
    }
    assert_eq!(series, notebook.graph_series(&ids, &ph_query()).unwrap());
}

#[test]
fn notebook_projection_is_invariant_to_hidden_truth_and_archive_is_separate() {
    let source = titration(7, 5e-6);
    let metadata = metadata(1, 1, "a-1", "滴定");
    let visible = NotebookRecord::from_lab(&source, metadata.clone()).unwrap();
    // NOTE2c: the lineage's execution IDs number each experiment, so they
    // are hashed from its seed (which numbers only the measurement noise,
    // never a composition) and the player's history. Everything else stays
    // the same with another seed.
    let mut renumbered = source.clone();
    renumbered.seed = 9999;
    let other = NotebookRecord::from_lab(&renumbered, metadata.clone()).unwrap();
    assert_ne!(other.lineage, visible.lineage);
    assert_eq!(
        NotebookRecord {
            lineage: None,
            ..other
        },
        NotebookRecord {
            lineage: None,
            ..visible.clone()
        }
    );
    let mut hidden_changed = source.clone();
    hidden_changed.initial.vessels.clear();
    hidden_changed.final_state.vessels.clear();
    hidden_changed.manifest.model_version = "secret-version".into();
    for step in &mut hidden_changed.steps {
        step.result
            .before
            .elements_mol
            .insert("secret-element".into(), 123.0);
        step.result.after.charge_c = 123456.0;
        step.result.heat.reaction_release_j = 987654.0;
    }
    let projected = NotebookRecord::from_lab(&hidden_changed, metadata).unwrap();
    assert_eq!(visible, projected);
    let mut notebook = Notebook::default();
    notebook.insert_record(visible).unwrap();
    notebook
        .set_sample(UnknownSample {
            id: SampleId(1),
            label: "試料 A".into(),
            identification_candidates: vec!["塩化物？".into()],
        })
        .unwrap();
    let json = serde_json::to_string(&notebook).unwrap();
    for internal in [
        "H2O",
        "Cl-",
        "Na+",
        "equilibrium_ph",
        "inventory",
        "seed",
        "manifest",
        "final_state",
        "secret-element",
        "987654",
    ] {
        assert!(!json.contains(internal), "leaked {internal}");
    }
    let mut archive = ReplayArchive::default();
    archive.insert(RecordId(1), source.clone()).unwrap();
    assert_eq!(archive.replay(RecordId(1)).unwrap().record(), source);
    let decoded: ReplayArchive =
        serde_json::from_slice(&serde_json::to_vec(&archive).unwrap()).unwrap();
    assert_eq!(decoded, archive);
    assert!(archive.insert(RecordId(1), source).is_err());
    assert!(archive.replay(RecordId(100)).is_err());
}

#[test]
fn derives_exactly_one_bound_operation_condition_and_retains_ancestry() {
    let mut notebook = titration_notebook();
    notebook
        .save_template(TemplateId(1), RecordId(1), "基準手順".into())
        .unwrap();
    let original = notebook.template(TemplateId(1)).unwrap().clone();
    notebook
        .derive_template(
            TemplateId(2),
            TemplateId(1),
            "滴下割合を変更".into(),
            "step.2.fraction",
            Quantity::exact(0.1, QuantityUnit::Fraction),
        )
        .unwrap();
    let derived = notebook.template(TemplateId(2)).unwrap();
    let difference = derived.derivation.as_ref().unwrap().clone();
    assert_eq!(difference.parent, TemplateId(1));
    assert_eq!(difference.change.name, "step.2.fraction");
    assert_eq!(difference.change.before.value, 4e-6 / 0.000050);
    assert_eq!(difference.change.after.value, 0.1);
    let changed: Vec<_> = original
        .procedure
        .operations()
        .iter()
        .zip(derived.procedure.operations())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(changed, vec![2]);
    assert_eq!(notebook.template(TemplateId(1)).unwrap(), &original);
    notebook.validate().unwrap();
    let before = notebook.clone();
    assert!(
        notebook
            .derive_template(
                TemplateId(3),
                TemplateId(1),
                "無効".into(),
                "step.2.fraction",
                Quantity::exact(1.1, QuantityUnit::Fraction)
            )
            .is_err()
    );
    assert!(
        notebook
            .derive_template(
                TemplateId(3),
                TemplateId(1),
                "単位違い".into(),
                "step.2.fraction",
                Quantity::exact(0.1, QuantityUnit::CubicMetre)
            )
            .is_err()
    );
    assert!(
        notebook
            .derive_template(
                TemplateId(3),
                TemplateId(1),
                "変更なし".into(),
                "step.2.fraction",
                difference.change.before
            )
            .is_err()
    );
    assert_eq!(notebook, before);
}

#[test]
fn derives_player_declared_condition_without_changing_operations() {
    let mut notebook = titration_notebook();
    notebook
        .save_template(TemplateId(1), RecordId(1), "基準".into())
        .unwrap();
    notebook
        .derive_template(
            TemplateId(2),
            TemplateId(1),
            "注記条件の変更".into(),
            "added-volume",
            Quantity::exact(5e-6, QuantityUnit::CubicMetre),
        )
        .unwrap();
    let original = notebook.template(TemplateId(1)).unwrap();
    let derived = notebook.template(TemplateId(2)).unwrap();
    assert_eq!(
        original.procedure.operations(),
        derived.procedure.operations()
    );
    assert_eq!(
        derived.procedure.conditions()["added-volume"]
            .quantity
            .value,
        5e-6
    );
}

#[test]
fn graph_rejects_mixed_units_on_both_axes() {
    let mut notebook = titration_notebook();
    let mut wrong_x = notebook.record(RecordId(2)).unwrap().clone();
    wrong_x.metadata.id = RecordId(4);
    wrong_x
        .metadata
        .conditions
        .get_mut("added-volume")
        .unwrap()
        .unit = QuantityUnit::Kilogram;
    let wrong_x = NotebookRecord::from_player_steps(wrong_x.metadata, wrong_x.steps).unwrap();
    notebook.insert_record(wrong_x).unwrap();
    assert_eq!(
        notebook
            .graph_series(&[RecordId(1), RecordId(4)], &ph_query())
            .unwrap_err(),
        ResearchError::MixedUnits("condition")
    );
    let mut wrong_y = notebook.record(RecordId(2)).unwrap().clone();
    wrong_y.metadata.id = RecordId(5);
    wrong_y.steps[3].report.measurements[0].unit = Unit::Kelvin;
    notebook.insert_record(wrong_y).unwrap();
    assert_eq!(
        notebook
            .graph_series(&[RecordId(1), RecordId(5)], &ph_query())
            .unwrap_err(),
        ResearchError::MixedUnits("measurement")
    );
}

#[test]
fn graph_reports_missing_records_conditions_readings_and_duplicate_selection() {
    let notebook = titration_notebook();
    assert!(matches!(
        notebook.graph_series(&[RecordId(9)], &ph_query()),
        Err(ResearchError::Missing(_))
    ));
    let mut query = ph_query();
    query.condition = "unknown".into();
    assert!(matches!(
        notebook.graph_series(&[RecordId(1)], &query),
        Err(ResearchError::Missing(_))
    ));
    assert_eq!(
        notebook.graph_series(&[], &ph_query()),
        Err(ResearchError::NoMeasurements)
    );
    query = ph_query();
    query.measurement.instrument = Some("none".into());
    assert_eq!(
        notebook.graph_series(&[RecordId(1)], &query),
        Err(ResearchError::NoMeasurements)
    );
    assert!(
        notebook
            .graph_series(&[RecordId(1), RecordId(1)], &ph_query())
            .is_err()
    );
}

#[test]
fn repeated_support_without_independent_validation_never_exceeds_candidate() {
    let mut notebook = candidate();
    for id in 2..10 {
        notebook
            .insert_record(observed_record(id, id, "a", true, 0.001))
            .unwrap();
        notebook
            .link_evidence(
                ClaimId(1),
                evidence(
                    id,
                    id,
                    DatumRef::Observation(0),
                    Stance::Supports,
                    EvidenceRole::Observation,
                ),
            )
            .unwrap();
    }
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Candidate
    );
}

#[test]
fn posterior_prediction_is_explained_and_cannot_verify() {
    let mut notebook = candidate();
    let mut record = observed_record(2, 2, "a-2", true, 0.001);
    record.metadata.method = "別の方法".into();
    notebook.insert_record(record).unwrap();
    notebook
        .register_prediction(ClaimId(1), white_prediction(1))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                2,
                2,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
            ),
        )
        .unwrap();
    let assessment = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Candidate);
    assert!(
        assessment.explanations[1]
            .limitations
            .contains(&EvidenceLimitation::PredictionNotPrior)
    );
}

#[test]
fn different_method_can_validate_without_a_control() {
    let mut notebook = candidate();
    notebook
        .register_prediction(ClaimId(1), white_prediction(1))
        .unwrap();
    let mut record = observed_record(2, 2, "a-2", true, 0.001);
    record.metadata.method = "別の識別方法".into();
    notebook.insert_record(record).unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                2,
                2,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
            ),
        )
        .unwrap();
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Verified
    );
}

#[test]
fn same_method_needs_a_control_with_a_matching_observable() {
    let mut notebook = candidate();
    notebook
        .register_prediction(ClaimId(1), white_prediction(1))
        .unwrap();
    notebook
        .insert_record(observed_record(2, 2, "a-2", true, 0.001))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                2,
                2,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
            ),
        )
        .unwrap();
    let assessment = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Candidate);
    assert!(
        assessment.explanations[1]
            .limitations
            .contains(&EvidenceLimitation::SameMethodWithoutValidControl)
    );
    notebook
        .insert_record(observed_record(3, 2, "blank", true, 0.001))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                3,
                2,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: Some(ControlCheck {
                        source: reference(3, DatumRef::Observation(0)),
                        expected: ExpectedOutcome::Observation(ObservationKind::NoVisibleChange),
                        kind: None,
                    }),
                },
            ),
        )
        .unwrap();
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Candidate
    );
}

#[test]
fn independence_requires_a_distinct_day_or_aliquot_as_well_as_id() {
    let mut notebook = candidate();
    notebook
        .register_prediction(ClaimId(1), white_prediction(1))
        .unwrap();
    let mut record = observed_record(2, 1, "a-1", true, 0.001);
    record.metadata.method = "別の方法".into();
    notebook.insert_record(record).unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                2,
                2,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
            ),
        )
        .unwrap();
    let assessment = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Candidate);
    assert!(
        assessment.explanations[1]
            .limitations
            .contains(&EvidenceLimitation::NotIndependent)
    );
}

#[test]
fn reproduction_requires_matching_conditions_and_measurement_uncertainty() {
    let mut notebook = verified();
    let outside = observed_record(4, 2, "a-3", true, 0.00101);
    notebook.insert_record(outside).unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                4,
                4,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Reproduction {
                    baseline: EvidenceId(3),
                },
            ),
        )
        .unwrap();
    let assessment = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Verified);
    assert!(
        assessment.explanations[3]
            .limitations
            .contains(&EvidenceLimitation::OutsideUncertainty)
    );
    let mut changed = observed_record(5, 3, "a-4", true, 0.001);
    changed.metadata.conditions.insert(
        "temperature".into(),
        Quantity::exact(300.0, QuantityUnit::Kelvin),
    );
    let changed = NotebookRecord::from_player_steps(changed.metadata, changed.steps).unwrap();
    notebook.insert_record(changed).unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                5,
                5,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Reproduction {
                    baseline: EvidenceId(3),
                },
            ),
        )
        .unwrap();
    assert!(
        notebook.assess_claim(ClaimId(1)).unwrap().explanations[4]
            .limitations
            .contains(&EvidenceLimitation::ConditionsDiffer)
    );
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Verified
    );
}

#[test]
fn qualitative_repeats_and_uncalibrated_measurements_do_not_establish_reproducibility() {
    let mut notebook = verified();
    let mut record = observed_record(4, 2, "a-3", true, 0.001);
    record.steps[0].report.measurements[0].calibration = Calibration::Uncalibrated;
    notebook.insert_record(record).unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                4,
                4,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Reproduction {
                    baseline: EvidenceId(3),
                },
            ),
        )
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                5,
                4,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Reproduction {
                    baseline: EvidenceId(2),
                },
            ),
        )
        .unwrap();
    let a = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(a.stage, KnowledgeStage::Verified);
    assert!(
        a.explanations[3]
            .limitations
            .contains(&EvidenceLimitation::UncalibratedMeasurement)
    );
    assert!(
        a.explanations[4]
            .limitations
            .contains(&EvidenceLimitation::QuantitativeComparisonRequired)
    );
}

#[test]
fn industrial_stage_is_reserved_until_phase_one_adapter_exists() {
    let mut notebook = reproducible();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                10,
                4,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Industrial {
                    kind: IndustrialRunKind::Pilot,
                },
            ),
        )
        .unwrap();
    let assessment = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Reproducible);
    assert!(
        assessment.explanations[4]
            .limitations
            .contains(&EvidenceLimitation::IndustrialAdapterRequired)
    );
}

#[test]
fn serde_roundtrip_preserves_all_float_bits_order_and_assessment() {
    let mut notebook = reproducible();
    notebook
        .set_sample(UnknownSample {
            id: SampleId(1),
            label: "試料 A".into(),
            identification_candidates: vec!["塩化物".into(), "未同定".into()],
        })
        .unwrap();
    notebook
        .save_template(TemplateId(1), RecordId(3), "基準".into())
        .unwrap();
    notebook
        .derive_template(
            TemplateId(2),
            TemplateId(1),
            "風袋変更".into(),
            "step.0.tare_kg",
            Quantity::exact(0.04999999999999, QuantityUnit::Kilogram),
        )
        .unwrap();
    let bytes = serde_json::to_vec(&notebook).unwrap();
    let restored: Notebook = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(notebook, restored);
    assert_eq!(bytes, serde_json::to_vec(&restored).unwrap());
    for (a, b) in notebook.records().zip(restored.records()) {
        for (a, b) in a.steps.iter().zip(&b.steps) {
            for (a, b) in a.report.measurements.iter().zip(&b.report.measurements) {
                assert_eq!(a.value.to_bits(), b.value.to_bits());
                assert_eq!(
                    a.standard_uncertainty.to_bits(),
                    b.standard_uncertainty.to_bits()
                );
                assert_eq!(a.maximum_error.to_bits(), b.maximum_error.to_bits());
            }
        }
    }
    assert_eq!(
        notebook.assess_claim(ClaimId(1)),
        restored.assess_claim(ClaimId(1))
    );
    assert_eq!(
        serde_json::to_vec(&reproducible()).unwrap(),
        serde_json::to_vec(&reproducible()).unwrap()
    );
}

#[test]
fn restore_rejects_bad_schema_dangling_references_and_forged_differences() {
    let mut notebook = reproducible();
    notebook
        .save_template(TemplateId(1), RecordId(3), "基準".into())
        .unwrap();
    notebook
        .derive_template(
            TemplateId(2),
            TemplateId(1),
            "風袋変更".into(),
            "step.0.tare_kg",
            Quantity::exact(0.04, QuantityUnit::Kilogram),
        )
        .unwrap();
    let json = serde_json::to_value(&notebook).unwrap();
    let mut altered = json.clone();
    altered["schema_version"] = 2.into();
    assert!(serde_json::from_value::<Notebook>(altered).is_err());
    let mut altered = json.clone();
    altered["claims"]["1"]["evidence"]["1"]["source"]["record"] = 999.into();
    assert!(serde_json::from_value::<Notebook>(altered).is_err());
    let mut altered = json.clone();
    altered["templates"]["2"]["derivation"]["change"]["before"]["value"] = 100.0.into();
    assert!(serde_json::from_value::<Notebook>(altered).is_err());
    let mut altered = json;
    altered["records"]["1"]["event"] = 999.into();
    assert!(serde_json::from_value::<Notebook>(altered).is_err());
}

#[test]
fn invalid_input_fails_atomically_without_panics() {
    let mut notebook = candidate();
    let before = notebook.clone();
    assert!(
        notebook
            .insert_record(observed_record(1, 1, "a", true, 0.0))
            .is_err()
    );
    assert!(
        notebook
            .link_evidence(
                ClaimId(1),
                evidence(
                    2,
                    10,
                    DatumRef::Observation(0),
                    Stance::Supports,
                    EvidenceRole::Observation
                )
            )
            .is_err()
    );
    assert!(
        notebook
            .link_evidence(
                ClaimId(1),
                evidence(
                    2,
                    1,
                    DatumRef::Observation(999),
                    Stance::Supports,
                    EvidenceRole::Observation
                )
            )
            .is_err()
    );
    assert!(
        notebook
            .link_evidence(
                ClaimId(1),
                evidence(
                    2,
                    1,
                    DatumRef::Measurement(999),
                    Stance::Supports,
                    EvidenceRole::Observation
                )
            )
            .is_err()
    );
    assert!(notebook.assess_claim(ClaimId(99)).is_err());
    assert!(
        notebook
            .set_hypothesis(ClaimId(1), Some(" ".into()))
            .is_err()
    );
    assert!(
        notebook
            .register_prediction(
                ClaimId(1),
                Prediction {
                    id: PredictionId(1),
                    statement: "invalid".into(),
                    expected: ExpectedOutcome::Measurement(Quantity::exact(
                        f64::NAN,
                        QuantityUnit::Ph
                    )),
                }
            )
            .is_err()
    );
    assert_eq!(notebook, before);
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut record = observed_record(2, 1, "a", true, 0.001);
        record.steps[0].report.measurements[0].value = invalid;
        assert!(notebook.insert_record(record).is_err());
    }
    assert_eq!(notebook, before);
}

#[test]
fn unsupported_reproduction_baseline_is_explained_not_promoted() {
    let mut notebook = candidate();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                2,
                1,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Observation,
            ),
        )
        .unwrap();
    notebook
        .insert_record(observed_record(2, 2, "a-2", true, 0.001))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                3,
                2,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Reproduction {
                    baseline: EvidenceId(2),
                },
            ),
        )
        .unwrap();
    let a = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(a.stage, KnowledgeStage::Candidate);
    assert!(
        a.explanations[2]
            .limitations
            .contains(&EvidenceLimitation::BaselineNotValidated)
    );
}

#[test]
fn referenced_evidence_cannot_be_deleted_and_missing_baselines_cannot_be_linked() {
    let mut notebook = verified();
    let before = notebook.clone();
    assert!(notebook.unlink_evidence(ClaimId(1), EvidenceId(1)).is_err());
    assert!(
        notebook
            .link_evidence(
                ClaimId(1),
                evidence(
                    10,
                    3,
                    DatumRef::Measurement(0),
                    Stance::Supports,
                    EvidenceRole::Reproduction {
                        baseline: EvidenceId(100)
                    }
                )
            )
            .is_err()
    );
    assert_eq!(notebook, before);
}

#[test]
fn signed_zero_and_subnormal_conditions_roundtrip_by_bits() {
    let mut record = observed_record(1, 1, "a", true, 0.001);
    record
        .metadata
        .conditions
        .insert("zero".into(), Quantity::exact(-0.0, QuantityUnit::Fraction));
    record.metadata.conditions.insert(
        "tiny".into(),
        Quantity::exact(f64::from_bits(1), QuantityUnit::Fraction),
    );
    let record = NotebookRecord::from_player_steps(record.metadata, record.steps).unwrap();
    let mut notebook = Notebook::default();
    notebook.insert_record(record).unwrap();
    let bytes = serde_json::to_vec(&notebook).unwrap();
    let decoded: Notebook = serde_json::from_slice(&bytes).unwrap();
    let c = decoded.record(RecordId(1)).unwrap().procedure.conditions();
    assert_eq!(c["zero"].quantity.value.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(c["tiny"].quantity.value.to_bits(), 1);
    assert_eq!(bytes, serde_json::to_vec(&decoded).unwrap());
}

#[test]
fn backend_model_configuration_is_redacted_but_public_procedures_can_be_reused() {
    let mut source = titration(7, 5e-6);
    let visible = NotebookRecord::from_lab(&source, metadata(1, 1, "a", "滴定")).unwrap();
    assert_eq!(
        visible.procedure.lab_operations().unwrap(),
        source
            .steps
            .iter()
            .map(|s| s.operation.clone())
            .collect::<Vec<_>>()
    );
    source.steps[0].operation = Operation::ConfigureEquilibrium {
        vessel: "unknown-a".into(),
        settings: EquilibriumSettings::default(),
    };
    let redacted = NotebookRecord::from_lab(&source, metadata(1, 1, "a", "滴定")).unwrap();
    assert_eq!(
        redacted.steps[0].operation,
        PlayerOperation::ModelConfiguration
    );
    assert!(redacted.procedure.lab_operations().is_err());
    let json = serde_json::to_string(&redacted).unwrap();
    for hidden in [
        "enabled_solids",
        "halite",
        "sylvite",
        "gypsum",
        "activity_model",
    ] {
        assert!(!json.contains(hidden), "leaked {hidden}");
    }
}

#[test]
fn reproduction_cannot_compare_a_different_reading_in_the_same_procedure() {
    let mut notebook = verified();
    // Two balances/objects can have identical units and readings; they must not
    // be treated as a repeated measurement of the same observable.
    let mut baseline = observed_record(6, 3, "a-6", true, 0.001);
    let mut second = baseline.steps[0].report.measurements[0].clone();
    second.vessel = "other-object".into();
    baseline.steps[0].report.measurements.push(second);
    let mut repeated = baseline.clone();
    repeated.metadata.id = RecordId(7);
    repeated.metadata.date.day = 4;
    notebook
        .register_prediction(ClaimId(1), white_prediction(2))
        .unwrap();
    let mut control = observed_record(8, 3, "blank-8", false, 0.0);
    control.metadata.method = baseline.metadata.method.clone();
    notebook.insert_record(control).unwrap();
    notebook.insert_record(baseline).unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                6,
                6,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::Validation {
                    prediction: PredictionId(2),
                    baseline: EvidenceId(1),
                    control: Some(ControlCheck {
                        source: reference(8, DatumRef::Observation(0)),
                        expected: ExpectedOutcome::Observation(ObservationKind::NoVisibleChange),
                        kind: None,
                    }),
                },
            ),
        )
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                7,
                6,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Observation,
            ),
        )
        .unwrap();
    notebook.insert_record(repeated).unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                8,
                7,
                DatumRef::Measurement(1),
                Stance::Supports,
                EvidenceRole::Reproduction {
                    baseline: EvidenceId(7),
                },
            ),
        )
        .unwrap();
    let assessment = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Verified);
    assert!(
        assessment
            .explanations
            .last()
            .unwrap()
            .limitations
            .contains(&EvidenceLimitation::ObservableMismatch)
    );
}

/// NOTE2b: the limitations no test named, each on its own. `last` is the
/// explanation of the evidence just linked.
fn last_limits(notebook: &Notebook) -> Vec<EvidenceLimitation> {
    notebook
        .assess_claim(ClaimId(1))
        .unwrap()
        .explanations
        .last()
        .unwrap()
        .limitations
        .clone()
}

/// A candidate claim with a prior prediction and one more record of another
/// method, ready to be linked as a validation.
fn to_validate(white: bool) -> Notebook {
    let mut notebook = candidate();
    notebook
        .register_prediction(ClaimId(1), white_prediction(1))
        .unwrap();
    let mut record = observed_record(2, 2, "a-2", white, 0.001);
    record.metadata.method = "別の識別方法".into();
    notebook.insert_record(record).unwrap();
    notebook
}

fn validation(id: u64, baseline: u64, stance: Stance, control: Option<ControlCheck>) -> Evidence {
    evidence(
        id,
        2,
        DatumRef::Observation(0),
        stance,
        EvidenceRole::Validation {
            prediction: PredictionId(1),
            baseline: EvidenceId(baseline),
            control,
        },
    )
}

#[test]
fn evidence_and_baseline_that_do_not_support_are_named() {
    let mut notebook = to_validate(true);
    notebook
        .link_evidence(ClaimId(1), validation(2, 1, Stance::Related, None))
        .unwrap();
    assert_eq!(last_limits(&notebook), [EvidenceLimitation::NotSupporting]);
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Candidate
    );
    let mut notebook = to_validate(true);
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                2,
                1,
                DatumRef::Measurement(0),
                Stance::Related,
                EvidenceRole::Observation,
            ),
        )
        .unwrap();
    notebook
        .link_evidence(ClaimId(1), validation(3, 2, Stance::Supports, None))
        .unwrap();
    assert_eq!(
        last_limits(&notebook),
        [EvidenceLimitation::BaselineNotSupporting]
    );
}

#[test]
fn a_result_unlike_the_prediction_is_a_mismatch() {
    let mut notebook = to_validate(false);
    notebook
        .link_evidence(ClaimId(1), validation(2, 1, Stance::Supports, None))
        .unwrap();
    assert_eq!(
        last_limits(&notebook),
        [EvidenceLimitation::PredictionMismatch]
    );
}

#[test]
fn a_control_that_does_not_fit_is_named() {
    let mut notebook = candidate();
    notebook
        .register_prediction(ClaimId(1), white_prediction(1))
        .unwrap();
    notebook
        .insert_record(observed_record(2, 2, "a-2", true, 0.001))
        .unwrap();
    notebook
        .insert_record(observed_record(3, 2, "blank", true, 0.001))
        .unwrap();
    // The blank was meant to show nothing but shows the precipitate.
    let control = ControlCheck {
        source: reference(3, DatumRef::Observation(0)),
        expected: ExpectedOutcome::Observation(ObservationKind::NoVisibleChange),
        kind: None,
    };
    notebook
        .link_evidence(
            ClaimId(1),
            validation(2, 1, Stance::Supports, Some(control)),
        )
        .unwrap();
    assert_eq!(
        last_limits(&notebook),
        [
            EvidenceLimitation::InvalidControl,
            EvidenceLimitation::SameMethodWithoutValidControl
        ]
    );
}

#[test]
fn a_claim_without_a_hypothesis_says_so_and_stays_observed() {
    let mut notebook = to_validate(true);
    notebook
        .link_evidence(ClaimId(1), validation(2, 1, Stance::Supports, None))
        .unwrap();
    notebook.set_hypothesis(ClaimId(1), None).unwrap();
    assert_eq!(last_limits(&notebook), [EvidenceLimitation::NoHypothesis]);
    assert_eq!(
        notebook.assess_claim(ClaimId(1)).unwrap().stage,
        KnowledgeStage::Observed
    );
}

#[test]
fn a_repeat_in_another_unit_is_a_unit_mismatch() {
    let mut notebook = verified();
    let mut record = observed_record(4, 2, "a-3", true, 0.001);
    record.steps[0].report.measurements[0].unit = Unit::CubicMetre;
    notebook.insert_record(record).unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                4,
                4,
                DatumRef::Measurement(0),
                Stance::Supports,
                EvidenceRole::Reproduction {
                    baseline: EvidenceId(3),
                },
            ),
        )
        .unwrap();
    assert_eq!(last_limits(&notebook), [EvidenceLimitation::UnitMismatch]);
}

#[test]
fn a_pilot_needs_a_pilot_record_after_reproduced_laboratory_work() {
    let mut notebook = verified();
    notebook
        .register_prediction(ClaimId(1), white_prediction(2))
        .unwrap();
    notebook
        .insert_record(observed_record(4, 3, "pilot", true, 0.001))
        .unwrap();
    notebook
        .link_evidence(
            ClaimId(1),
            evidence(
                4,
                4,
                DatumRef::Observation(0),
                Stance::Supports,
                EvidenceRole::RecoveryPilot {
                    prediction: PredictionId(2),
                    baseline: EvidenceId(2),
                },
            ),
        )
        .unwrap();
    let limits = last_limits(&notebook);
    for wanted in [
        EvidenceLimitation::ReproducibilityRequired,
        EvidenceLimitation::PilotRecordRequired,
    ] {
        assert!(limits.contains(&wanted), "{wanted:?} in {limits:?}");
    }
}
