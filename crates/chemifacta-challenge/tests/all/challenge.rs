use std::collections::BTreeMap;

use chemifacta_challenge::*;
use chemifacta_lab::*;
use chemifacta_research::*;

fn amount(formula: &str, phase: Phase, mol: f64) -> ChemicalAmount {
    ChemicalAmount {
        formula: formula.into(),
        phase,
        mol,
    }
}

fn vessel(inventory: Vec<ChemicalAmount>) -> Vessel {
    let mut vessel = Vessel::empty(VesselSpec::beaker(0.002));
    vessel.inventory = inventory;
    vessel
}

fn pure() -> Vessel {
    vessel(vec![amount("NaCl", Phase::Solid, 0.1)])
}

fn session(seed: u64) -> ChallengeSession {
    ChallengeSession::new(ChallengeDefinition::builtin_salt_lake().unwrap(), seed).unwrap()
}

fn precise_definition() -> ChallengeDefinition {
    let mut d = ChallengeDefinition::builtin_salt_lake().unwrap();
    let model = ErrorModel {
        resolution: 1e-10,
        random_half_width: 0.0,
        systematic_bias: 0.0,
    };
    d.inspection = InspectionSettings {
        component_formula: "NaCl".into(),
        assay: AssayModel::DirectSolid,
        quality: None,
        mass_kg: model,
        nacl_mass_fraction: model,
    };
    d
}

#[test]
fn data_driven_request_has_conditions_and_no_prescribed_procedure() {
    let d = ChallengeDefinition::builtin_salt_lake().unwrap();
    assert_eq!(d.conditions.minimum_nacl_mass_fraction, 0.97);
    assert_eq!(d.conditions.minimum_mass_kg, 0.001);
    assert!(d.request.contains("製法は問わない"));
    assert!(d.provisional_note.contains("暫定"));
    d.validate().unwrap();
    let json = serde_json::to_string(&d).unwrap();
    let restored: ChallengeDefinition = serde_json::from_str(&json).unwrap();
    assert_eq!(d, restored);
    assert_eq!(json, serde_json::to_string(&restored).unwrap());
}

#[test]
fn independent_mass_fraction_oracle_includes_hydrate_water_and_other_salts() {
    // Independently expanded CIAAW abridged elemental weights (g/mol).
    let salt_mass = 0.1 * (22.990 + 35.45) / 1000.0;
    let hydrate_mass = 0.01 * (24.305 + 2.0 * 35.45 + 6.0 * (2.0 * 1.008 + 15.999)) / 1000.0;
    let potassium_mass = 0.02 * (39.098 + 35.45) / 1000.0;
    let mut s = ChallengeSession::new(precise_definition(), 1).unwrap();
    let report = s
        .submit(&vessel(vec![
            amount("ClNa", Phase::Solid, 0.1),
            amount("MgCl2·6H2O", Phase::Solid, 0.01),
            amount("KCl", Phase::Solid, 0.02),
        ]))
        .unwrap();
    let total = salt_mass + hydrate_mass + potassium_mass;
    assert!((report.mass_kg.value - total).abs() <= report.mass_kg.maximum_error + 1e-16);
    assert!(
        (report.nacl_mass_fraction.value - salt_mass / total).abs()
            <= report.nacl_mass_fraction.maximum_error + 1e-15
    );
    assert!(!report.passed);
    assert_eq!(
        report.reasons,
        vec![FailureReason::MeasuredNaclFractionBelowMinimum]
    );
    assert_eq!(report.reward.credited_funds, 0);
}

#[test]
fn water_free_aqueous_residue_counts_as_impurity_without_inferred_nacl() {
    let mut s = ChallengeSession::new(precise_definition(), 1).unwrap();
    let dry = vessel(vec![
        amount("NaCl", Phase::Solid, 0.1),
        amount("Na+", Phase::Aqueous, 0.1),
        amount("Cl-", Phase::Aqueous, 0.1),
    ]);
    let report = s.submit(&dry).unwrap();
    assert!((report.nacl_mass_fraction.value - 0.5).abs() < 1e-10);
    assert!((report.mass_kg.value - 0.011688).abs() < 1e-10);
    assert!(!report.passed);
    let all_residue = vessel(dry.inventory[1..].to_vec());
    let report = s.submit(&all_residue).unwrap();
    assert_eq!(report.nacl_mass_fraction.value, 0.0);
    assert!(!report.passed);
}

#[test]
fn wet_empty_invalid_and_unsupported_submissions_are_atomic() {
    let mut s = session(8);
    let before = serde_json::to_string(&s).unwrap();
    for bad in [
        vessel(vec![]),
        vessel(vec![amount("NaCl", Phase::Solid, 0.0)]),
        vessel(vec![amount("NaCl", Phase::Solid, -1.0)]),
        vessel(vec![amount("NaCl", Phase::Solid, f64::NAN)]),
        vessel(vec![amount("NaCl", Phase::Solid, f64::INFINITY)]),
        vessel(vec![amount("NaCl", Phase::Solid, f64::MAX)]),
        vessel(vec![amount("Xx", Phase::Solid, 1.0)]),
        vessel(vec![amount("Og", Phase::Solid, 1.0)]),
        vessel(vec![amount("Na+", Phase::Solid, 1.0)]),
        vessel(vec![amount("NaCl", Phase::Liquid, 0.1)]),
        vessel(vec![amount("H2O", Phase::Solid, 0.1)]),
        vessel(vec![
            amount("NaCl", Phase::Solid, 0.1),
            amount("H2O", Phase::Liquid, 1e-30),
        ]),
    ] {
        assert!(s.submit(&bad).is_err(), "unexpected acceptance: {bad:?}");
        assert_eq!(before, serde_json::to_string(&s).unwrap());
    }
    assert_eq!(
        s.submit(&pure()).unwrap(),
        session(8).submit(&pure()).unwrap()
    );
}

#[test]
fn minimum_mass_and_both_reasons_are_measured_conditions() {
    let mut s = session(123);
    let small = vessel(vec![amount("NaCl", Phase::Solid, 0.001)]);
    let r = s.submit(&small).unwrap();
    assert!(!r.passed);
    assert_eq!(r.reasons, vec![FailureReason::MeasuredMassBelowMinimum]);
    let r = s
        .submit(&vessel(vec![amount("KCl", Phase::Solid, 0.001)]))
        .unwrap();
    assert_eq!(
        r.reasons,
        vec![
            FailureReason::MeasuredMassBelowMinimum,
            FailureReason::MeasuredNaclFractionBelowMinimum
        ]
    );
}

#[test]
fn measured_threshold_controls_pass_even_when_truth_is_on_other_side() {
    let mut d = precise_definition();
    d.conditions.minimum_nacl_mass_fraction = 0.99;
    d.inspection.nacl_mass_fraction.systematic_bias = -0.02;
    let mut s = ChallengeSession::new(d.clone(), 3).unwrap();
    assert!(!s.submit(&pure()).unwrap().passed);
    // No hidden truth veto: a positive client offset can accept an impure batch.
    d.inspection.nacl_mass_fraction.systematic_bias = 0.02;
    let nacl_kg = 0.1 * 0.05844;
    let impurity_mol = (nacl_kg / 0.98 - nacl_kg) / 0.074548;
    let mut s = ChallengeSession::new(d, 3).unwrap();
    assert!(
        s.submit(&vessel(vec![
            amount("NaCl", Phase::Solid, 0.1),
            amount("KCl", Phase::Solid, impurity_mol)
        ]))
        .unwrap()
        .passed
    );
}

#[test]
fn seeded_inspection_errors_are_bounded_and_seed_sensitive() {
    let d = ChallengeDefinition::builtin_salt_lake().unwrap();
    let mut first = None;
    let mut changed = false;
    for seed in 0..48 {
        let mut a = ChallengeSession::new(d.clone(), seed).unwrap();
        let mut b = ChallengeSession::new(d.clone(), seed).unwrap();
        let r = a.submit(&pure()).unwrap();
        assert_eq!(r, b.submit(&pure()).unwrap());
        for (m, truth) in [(r.mass_kg, 0.005844), (r.nacl_mass_fraction, 1.0)] {
            assert!((m.value - truth).abs() <= m.maximum_error + 1e-15);
            assert!(m.standard_uncertainty <= m.maximum_error);
        }
        let bits = (
            r.mass_kg.value.to_bits(),
            r.nacl_mass_fraction.value.to_bits(),
        );
        if let Some(previous) = first {
            changed |= bits != previous;
        } else {
            first = Some(bits);
        }
    }
    assert!(changed);
}

#[test]
fn public_projection_never_copies_submitted_inventory_or_seed() {
    let mut s = session(87654321);
    let r = s
        .submit(&vessel(vec![
            amount("NaCl", Phase::Solid, 0.1),
            amount("CaSO4·2H2O", Phase::Solid, 0.01),
        ]))
        .unwrap();
    let visible = serde_json::to_string(&(s.player_view(), r)).unwrap();
    for hidden in [
        "inventory",
        "formula",
        "CaSO4",
        "rng_state",
        "87654321",
        "true_mass",
        "seed",
        "systematic_bias",
        "components",
        "analyte",
        "calcium",
        "magnesium",
        "potassium",
        "sulfate",
        "Ca/Mg",
    ] {
        assert!(!visible.contains(hidden), "leaked {hidden}");
    }
    let backend = serde_json::to_string(&s).unwrap();
    assert!(backend.contains("CaSO4"));
    assert!(backend.contains("inventory"));
}

#[test]
fn serde_save_resume_preserves_bits_future_measurements_and_reward_state() {
    let mut s = session(56);
    s.submit(&pure()).unwrap();
    s.submit(&vessel(vec![amount("KCl", Phase::Solid, 0.1)]))
        .unwrap();
    let json = serde_json::to_string(&s).unwrap();
    let mut restored: ChallengeSession = serde_json::from_str(&json).unwrap();
    assert_eq!(json, serde_json::to_string(&restored).unwrap());
    assert_eq!(
        s.submit(&pure()).unwrap(),
        restored.submit(&pure()).unwrap()
    );
    assert_eq!(
        serde_json::to_string(&s).unwrap(),
        serde_json::to_string(&restored).unwrap()
    );
    assert_eq!(restored.player_view().total_funds, 100);
    restored.validate().unwrap();
}

#[test]
fn invalid_definitions_and_tampered_saves_are_rejected_on_deserialization() {
    let d = serde_json::to_value(ChallengeDefinition::builtin_salt_lake().unwrap()).unwrap();
    for (path, value) in [
        (vec!["schema_version"], serde_json::json!(2)),
        (vec!["request"], serde_json::json!(" ")),
        (
            vec!["conditions", "minimum_nacl_mass_fraction"],
            serde_json::json!(1.1),
        ),
        (
            vec!["conditions", "minimum_mass_kg"],
            serde_json::json!(-1.0),
        ),
        (
            vec!["inspection", "mass_kg", "resolution"],
            serde_json::json!(0.0),
        ),
        (
            vec!["inspection", "mass_kg", "random_half_width"],
            serde_json::json!(-0.1),
        ),
        (vec!["rewards", "candidate"], serde_json::json!(0)),
    ] {
        let mut bad = d.clone();
        let mut field = &mut bad;
        for key in path {
            field = &mut field[key];
        }
        *field = value;
        assert!(serde_json::from_value::<ChallengeDefinition>(bad).is_err());
    }
    let toml = include_str!("../../../../data/challenges/salt_lake.toml");
    assert!(ChallengeDefinition::from_toml(&toml.replace("0.97", "nan")).is_err());
    assert!(ChallengeDefinition::from_toml(&toml.replace("0.97", "inf")).is_err());
    assert!(ChallengeDefinition::from_toml(&format!("unexpected = 1\n{toml}")).is_err());
    let mut s = session(77);
    s.submit(&pure()).unwrap();
    let good = serde_json::to_value(s).unwrap();
    for mutation in 0..7 {
        let mut bad = good.clone();
        match mutation {
            0 => bad["schema_version"] = serde_json::json!(3),
            1 => bad["rng_state"] = serde_json::json!(0),
            2 => bad["total_funds"] = serde_json::json!(999),
            3 => bad["submissions"][0]["report"]["passed"] = serde_json::json!(false),
            4 => bad["submissions"][0]["report"]["mass_kg"]["value"] = serde_json::json!(0.5),
            5 => bad["submissions"][0]["inventory"][0]["mol"] = serde_json::json!(-1.0),
            _ => {
                bad["submissions"][0]["report"]["reasons"] =
                    serde_json::json!(["MeasuredMassBelowMinimum"])
            }
        }
        assert!(serde_json::from_value::<ChallengeSession>(bad).is_err());
    }
}

/// A weighing of a crystal batch of its own (NOTE2c: version 2 needs to know
/// which sample was read, and counts a version 2 「検証済み」 the same here).
fn record(id: u64, method: &str, day: u64) -> NotebookRecord {
    let mut record = NotebookRecord::from_player_steps(
        RecordMetadata {
            id: RecordId(id),
            date: GameDateTime {
                day,
                second_of_day: 0,
            },
            purpose: "提出物の工程比較".into(),
            method: method.into(),
            aliquot: format!("aliquot-{id}"),
            conditions: BTreeMap::new(),
            notes: String::new(),
        },
        vec![NotebookStep {
            operation: PlayerOperation::Measure {
                vessel: "paper".into(),
                instrument: "balance".into(),
                tare_kg: 0.05,
            },
            report: PlayerReport {
                time_s: 0.0,
                measurements: vec![Measurement {
                    vessel: "paper".into(),
                    instrument: "balance".into(),
                    time_s: 0.0,
                    value: 0.005,
                    unit: Unit::Kilogram,
                    resolution: 0.00001,
                    standard_uncertainty: 0.00001,
                    maximum_error: 0.00002,
                    calibration: Calibration::Calibrated,
                }],
                indicator: None,
                observations: vec![],
                notices: vec![],
            },
        }],
    )
    .unwrap();
    let batch = format!("batch-{id}");
    record.lineage = Some(verification::RecordLineage {
        steps: [(
            0,
            verification::SampleLineage {
                preparations: [batch.clone()].into(),
                latest_preparation: Some(batch),
                conditions: "recrystallised".into(),
                ..Default::default()
            },
        )]
        .into(),
    });
    record
}

fn evidence(id: u64, record: u64, role: EvidenceRole) -> Evidence {
    Evidence {
        id: EvidenceId(id),
        source: EvidenceRef {
            record: RecordId(record),
            step: 0,
            datum: DatumRef::Measurement(0),
        },
        stance: Stance::Supports,
        rationale: "公開された測定値を比較した".into(),
        role,
    }
}

fn candidate() -> Notebook {
    let mut n = Notebook::default();
    n.add_claim(ClaimId(1), "回収した結晶の質量は安定する".into())
        .unwrap();
    n.set_hypothesis(ClaimId(1), Some("同じ条件なら同程度の量を回収する".into()))
        .unwrap();
    n.insert_record(record(1, "方法A", 1)).unwrap();
    n.link_evidence(ClaimId(1), evidence(1, 1, EvidenceRole::Observation))
        .unwrap();
    n
}

fn verified(mut n: Notebook) -> Notebook {
    n.register_prediction(
        ClaimId(1),
        Prediction {
            id: PredictionId(1),
            statement: "別手法の測定も同程度になる".into(),
            expected: ExpectedOutcome::Measurement(Quantity {
                value: 0.005,
                unit: QuantityUnit::Kilogram,
                standard_uncertainty: 0.00001,
                maximum_error: 0.00002,
            }),
        },
    )
    .unwrap();
    n.insert_record(record(2, "方法B", 2)).unwrap();
    n.link_evidence(
        ClaimId(1),
        evidence(
            2,
            2,
            EvidenceRole::Validation {
                prediction: PredictionId(1),
                baseline: EvidenceId(1),
                control: None,
            },
        ),
    )
    .unwrap();
    n
}

#[test]
fn notebook_public_reports_assessment_and_staged_rewards_never_need_hidden_inventory() {
    let mut s = session(123);
    assert_eq!(s.submit(&pure()).unwrap().reward.credited_funds, 100);
    let n = candidate();
    assert_eq!(
        assess_notebook(&n, ClaimId(1)).unwrap().assessment.stage,
        KnowledgeStage::Candidate
    );
    assert_eq!(
        notebook_evidence(n.record(RecordId(1)).unwrap())
            .unwrap()
            .reports[0],
        n.record(RecordId(1)).unwrap().steps[0].report
    );
    let r = s.submit_with_notebook(&pure(), &n, ClaimId(1)).unwrap();
    assert_eq!(r.reward.credited_funds, 50);
    assert_eq!(
        s.submit_with_notebook(&pure(), &n, ClaimId(1))
            .unwrap()
            .reward
            .credited_funds,
        0
    );
    let mut n = verified(n);
    assert_eq!(
        assess_notebook(&n, ClaimId(1)).unwrap().assessment.stage,
        KnowledgeStage::Verified
    );
    assert_eq!(
        s.submit_with_notebook(&pure(), &n, ClaimId(1))
            .unwrap()
            .reward
            .credited_funds,
        100
    );
    n.insert_record(record(3, "方法B", 3)).unwrap();
    n.link_evidence(
        ClaimId(1),
        evidence(
            3,
            3,
            EvidenceRole::Reproduction {
                baseline: EvidenceId(2),
            },
        ),
    )
    .unwrap();
    assert_eq!(
        assess_notebook(&n, ClaimId(1)).unwrap().assessment.stage,
        KnowledgeStage::Reproducible
    );
    let r = s.submit_with_notebook(&pure(), &n, ClaimId(1)).unwrap();
    assert_eq!(r.reward.credited_funds, 150);
    assert_eq!(r.reward.total_funds, 400);
    let visible = serde_json::to_string(&assess_notebook(&n, ClaimId(1)).unwrap()).unwrap();
    for secret in ["inventory", "formula", "final_state", "seed"] {
        assert!(!visible.contains(secret));
    }
    let bytes = serde_json::to_string(&s).unwrap();
    let restored: ChallengeSession = serde_json::from_str(&bytes).unwrap();
    assert_eq!(bytes, serde_json::to_string(&restored).unwrap());
}

#[test]
fn invalid_notebook_input_and_missing_claim_leave_session_unchanged() {
    let mut s = session(9);
    let before = serde_json::to_string(&s).unwrap();
    assert!(
        s.submit_with_notebook(&pure(), &candidate(), ClaimId(999))
            .is_err()
    );
    assert_eq!(before, serde_json::to_string(&s).unwrap());
    let mut r = record(1, "方法", 1);
    r.steps[0].report.measurements[0].value = f64::NAN;
    assert!(notebook_evidence(&r).is_err());
}

#[test]
fn inventory_permutation_preserves_report_and_extreme_error_overflow_is_atomic() {
    let mut a = session(1);
    let mut b = session(1);
    let mut v = vessel(vec![
        amount("NaCl", Phase::Solid, 0.1),
        amount("KCl", Phase::Solid, 0.02),
        amount("MgCl2", Phase::Solid, 0.001),
    ]);
    let r = a.submit(&v).unwrap();
    v.inventory.reverse();
    assert_eq!(r, b.submit(&v).unwrap());
    let mut d = precise_definition();
    d.inspection.mass_kg.resolution = f64::MIN_POSITIVE;
    let mut s = ChallengeSession::new(d, 1).unwrap();
    let before = serde_json::to_string(&s).unwrap();
    // Finite mass whose mass/resolution overflows, rejected before committing RNG.
    assert!(
        s.submit(&vessel(vec![amount("NaCl", Phase::Solid, 1e100)]))
            .is_err()
    );
    assert_eq!(before, serde_json::to_string(&s).unwrap());
}

#[test]
fn actual_brine_backend_bulk_drying_fails_and_fractionated_crystals_pass() {
    fn setup() -> Lab {
        let mut sample = samples::standard_seawater_unknown(VesselSpec::beaker(0.005), 1.0)
            .unwrap()
            .into_vessel();
        sample.bath_k = Some(298.15);
        let mut bench = Bench::default();
        bench.vessels.insert("sample".into(), sample);
        for name in ["filtrate", "gypsum", "product"] {
            let mut container = vessel(vec![]);
            if name != "filtrate" {
                container.spec.kind = VesselKind::FilterPaper;
            }
            bench.vessels.insert(name.into(), container);
        }
        Lab::new_brine(bench, 777).unwrap()
    }
    fn evaporate_to(lab: &mut Lab, name: &str, remaining_kg: f64) {
        let elements = chemifacta_core::element::ElementTable::builtin().unwrap();
        let water_mass = chemifacta_core::formula::Formula::parse("H2O", &elements)
            .unwrap()
            .molar_mass(&elements)
            .unwrap()
            .0;
        let current: f64 = lab.state().vessels[name]
            .inventory
            .iter()
            .filter(|a| a.formula == "H2O" && a.phase == Phase::Liquid)
            .map(|a| a.mol * water_mass)
            .sum();
        lab.execute(Operation::Evaporate {
            vessel: name.into(),
            water_kg: current - remaining_kg,
        })
        .unwrap();
    }
    let mut bulk = setup();
    bulk.execute(Operation::Mix {
        vessel: "sample".into(),
    })
    .unwrap();
    bulk.execute(Operation::Dry {
        vessel: "sample".into(),
    })
    .unwrap();
    assert!(
        bulk.state().vessels["sample"]
            .inventory
            .iter()
            .any(|a| a.phase == Phase::Aqueous && a.mol > 0.0)
    );
    let mut challenge = session(2);
    let failed = challenge.submit(&bulk.state().vessels["sample"]).unwrap();
    assert!(!failed.passed);
    assert!(
        failed
            .reasons
            .contains(&FailureReason::MeasuredNaclFractionBelowMinimum)
    );

    let mut fractionated = setup();
    fractionated
        .execute(Operation::Mix {
            vessel: "sample".into(),
        })
        .unwrap();
    evaporate_to(&mut fractionated, "sample", 0.095);
    fractionated
        .execute(Operation::Filter {
            from: "sample".into(),
            filtrate: "filtrate".into(),
            paper: "gypsum".into(),
        })
        .unwrap();
    evaporate_to(&mut fractionated, "filtrate", 0.075);
    fractionated
        .execute(Operation::Filter {
            from: "filtrate".into(),
            filtrate: "sample".into(),
            paper: "product".into(),
        })
        .unwrap();
    fractionated
        .execute(Operation::Dry {
            vessel: "product".into(),
        })
        .unwrap();
    let passed = challenge
        .submit(&fractionated.state().vessels["product"])
        .unwrap();
    assert!(passed.passed, "{passed:?}");
    assert!(passed.mass_kg.value >= 0.001);
    assert!(passed.nacl_mass_fraction.value >= 0.97);
    assert_eq!(passed.reward.credited_funds, 100);
}

#[test]
fn client_inspection_registers_as_public_notebook_record_and_numeric_reasons() {
    let mut s = session(10);
    let report = s
        .submit(&vessel(vec![amount("KCl", Phase::Solid, 0.001)]))
        .unwrap();
    let conditions = s.player_view().conditions;
    // Reasons are codes; the game words them from the reported values.
    assert_eq!(
        report.reasons,
        [
            FailureReason::MeasuredMassBelowMinimum,
            FailureReason::MeasuredNaclFractionBelowMinimum
        ]
    );
    assert!(report.mass_kg.value < conditions.minimum_mass_kg);
    assert!(report.nacl_mass_fraction.value < conditions.minimum_nacl_mass_fraction);
    let metadata = record(99, "依頼主検査", 4).metadata;
    let exported = report.to_notebook_record(metadata.clone()).unwrap();
    // Save compatibility: the stored notes line is byte-identical to the
    // original written before the wording moved to the catalog (T3).
    let (m, f) = (&report.mass_kg, &report.nacl_mass_fraction);
    let reasons = format!("提出量不足、{}純度不足", report.component);
    let original = format!(
        "依頼主検査 #{}: 提出質量 {} kg（分解能 {} kg、標準不確かさ {} kg、最大誤差 ±{} kg）。{}測定質量分率 {}（乾燥物基準）（分解能 {}、標準不確かさ {}、最大誤差 ±{}）。判定: {}。不合格理由: {}。",
        report.attempt,
        m.value,
        m.resolution,
        m.standard_uncertainty,
        m.maximum_error,
        report.component,
        f.value,
        f.resolution,
        f.standard_uncertainty,
        f.maximum_error,
        "不合格",
        reasons,
    );
    assert_eq!(
        exported.metadata.notes.lines().last(),
        Some(original.as_str())
    );
    assert_eq!(exported.steps[0].report.measurements.len(), 1);
    assert_eq!(
        exported.steps[0].report.measurements[0].unit,
        Unit::Kilogram
    );
    assert_eq!(
        exported.steps[0].report.measurements[0].value,
        report.mass_kg.value
    );
    assert!(exported.metadata.notes.contains("NaCl測定質量分率"));
    assert!(
        exported
            .metadata
            .notes
            .contains(&report.nacl_mass_fraction.value.to_string())
    );
    assert!(exported.metadata.notes.contains("不合格"));
    let mut notebook = Notebook::default();
    notebook.insert_record(exported).unwrap();
    let bytes = serde_json::to_string(&notebook).unwrap();
    for hidden in ["inventory", "formula", "KCl", "rng_state", "seed"] {
        assert!(!bytes.contains(hidden));
    }
    let restored: Notebook = serde_json::from_str(&bytes).unwrap();
    assert_eq!(notebook, restored);
    let mut invalid = report.clone();
    invalid.mass_kg.value = f64::NAN;
    assert!(invalid.to_notebook_record(metadata.clone()).is_err());
    let mut invalid = report;
    invalid.passed = true;
    assert!(invalid.to_notebook_record(metadata).is_err());
}

#[test]
fn configured_component_selects_kcl_and_rejects_invalid_formula_data() {
    let mut d = precise_definition();
    d.inspection.component_formula = "KCl".into();
    let mut s = ChallengeSession::new(d.clone(), 1).unwrap();
    assert_eq!(s.player_view().component, "KCl");
    let passed = s
        .submit(&vessel(vec![amount("ClK", Phase::Solid, 0.1)]))
        .unwrap();
    assert!(passed.passed);
    assert_eq!(passed.component, "KCl");
    assert!((passed.nacl_mass_fraction.value - 1.0).abs() < 1e-10);
    let failed = s.submit(&pure()).unwrap();
    assert!(!failed.passed);
    assert_eq!(failed.nacl_mass_fraction.value, 0.0);
    assert_eq!(
        failed.reasons,
        [FailureReason::MeasuredNaclFractionBelowMinimum]
    );
    let exported = failed
        .to_notebook_record(record(100, "依頼主検査", 1).metadata)
        .unwrap();
    assert!(exported.metadata.notes.contains("KCl測定質量分率"));
    assert!(!exported.metadata.notes.contains("NaCl"));
    let bytes = serde_json::to_vec(&s).unwrap();
    let restored: ChallengeSession = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(bytes, serde_json::to_vec(&restored).unwrap());
    for formula in ["", "Na+", "NotAnElement", "Og"] {
        d.inspection.component_formula = formula.into();
        assert!(d.validate().is_err());
        assert!(
            serde_json::from_value::<ChallengeDefinition>(serde_json::to_value(&d).unwrap())
                .is_err()
        );
    }
}

fn precise_salt_definition() -> ChallengeDefinition {
    let mut d = ChallengeDefinition::builtin_salt_lake().unwrap();
    let model = ErrorModel {
        resolution: 1e-10,
        random_half_width: 0.0,
        systematic_bias: 0.0,
    };
    d.inspection.mass_kg = model;
    d.inspection.nacl_mass_fraction = model;
    if let AssayModel::SaltConvention(settings) = &mut d.inspection.assay {
        settings.errors = ComponentErrors {
            calcium: model,
            magnesium: model,
            potassium: model,
            sulfate: model,
            insoluble_and_other: model,
        };
    } else {
        panic!("M6 must use the client salt convention");
    }
    d
}

#[test]
fn salt_assay_recognizes_pure_nacl_dry_ions_without_changing_their_phases() {
    let dry = vessel(vec![
        amount("Na+", Phase::Aqueous, 0.1),
        amount("Cl-", Phase::Aqueous, 0.1),
    ]);
    let before = dry.clone();
    let mut client = ChallengeSession::new(precise_salt_definition(), 3).unwrap();
    let r = client.submit(&dry).unwrap();
    assert!(r.passed);
    assert!((r.nacl_mass_fraction.value - 1.0).abs() <= r.nacl_mass_fraction.maximum_error);
    let components = backend_components(&client);
    assert_eq!(components.len(), 5);
    for c in &components {
        assert_eq!(c.mass_fraction.value, 0.0);
    }
    assert_eq!(dry, before);
    let mut solid_client = ChallengeSession::new(precise_salt_definition(), 3).unwrap();
    assert_eq!(r, solid_client.submit(&pure()).unwrap());
}

#[test]
fn salt_assay_independent_stoichiometric_oracle_includes_sulfates_hydrates_and_insolubles() {
    // Independently expand atomic weights, then apply the client's declared
    // sulfate-priority convention rather than treating it as true speciation.
    let salt = 0.1 * (22.990 + 35.45) / 1000.0;
    let gypsum = 0.001 * (40.078 + 32.06 + 4.0 * 15.999 + 2.0 * (2.0 * 1.008 + 15.999)) / 1000.0;
    let mg_sulfate = 0.002 * (24.305 + 32.06 + 4.0 * 15.999) / 1000.0;
    let mg_chloride = 0.003 * (24.305 + 2.0 * 35.45) / 1000.0;
    let potassium = 0.002 * (39.098 + 35.45) / 1000.0;
    let sodium_sulfate = 0.004 * (2.0 * 22.990 + 32.06 + 4.0 * 15.999) / 1000.0;
    let silica = 0.001 * (28.085 + 2.0 * 15.999) / 1000.0;
    let total = salt + gypsum + mg_sulfate + mg_chloride + potassium + sodium_sulfate + silica;
    let material = vessel(vec![
        amount("NaCl", Phase::Solid, 0.1),
        amount("CaSO4·2H2O", Phase::Solid, 0.001),
        amount("MgSO4", Phase::Solid, 0.002),
        amount("MgCl2", Phase::Solid, 0.003),
        amount("KCl", Phase::Solid, 0.002),
        amount("Na2SO4", Phase::Solid, 0.004),
        amount("SiO2", Phase::Solid, 0.001),
    ]);
    let mut s = ChallengeSession::new(precise_salt_definition(), 8).unwrap();
    let report = s.submit(&material).unwrap();
    // SO4-first convention reallocates some MgCl2 to MgSO4 when additional
    // Na2SO4 exists; compare the convention rather than claiming exact speciation.
    let extra_pairing = 0.003; // remaining Mg paired with excess sulfate
    let convention_impurity = gypsum
        + mg_sulfate
        + mg_chloride
        + potassium
        + sodium_sulfate
        + silica
        + extra_pairing
            * ((24.305 + 32.06 + 4.0 * 15.999)
                - (24.305 + 2.0 * 35.45)
                - (2.0 * 22.990 + 32.06 + 4.0 * 15.999))
            / 1000.0;
    let expected = 1.0 - convention_impurity / total;
    assert!((report.mass_kg.value - total).abs() < 1e-10);
    assert!(
        (report.nacl_mass_fraction.value - expected).abs()
            <= report.nacl_mass_fraction.maximum_error + 1e-12,
        "measured={}, expected={expected}, bound={}",
        report.nacl_mass_fraction.value,
        report.nacl_mass_fraction.maximum_error
    );
    let expected_ca = 0.001 * 40.078 / 1000.0 / total;
    assert!((backend_components(&s)[0].mass_fraction.value - expected_ca).abs() < 1e-10);
    let expected_other = (silica + 0.001 * 2.0 * (2.0 * 1.008 + 15.999) / 1000.0) / total;
    assert!((backend_components(&s)[4].mass_fraction.value - expected_other).abs() < 1e-10);
    assert!(!report.passed);
}

#[test]
fn salt_assay_errors_propagate_and_remain_seeded_bounded_and_public() {
    let material = vessel(vec![
        amount("Na+", Phase::Aqueous, 0.1),
        amount("Cl-", Phase::Aqueous, 0.12),
        amount("Mg^2+", Phase::Aqueous, 0.01),
    ]);
    let nacl_mass = 0.1 * 0.05844;
    let mgcl2_mass = 0.01 * 0.095205;
    let total = nacl_mass + mgcl2_mass;
    let expected = nacl_mass / total;
    let mut varied = false;
    let mut previous = None;
    for seed in 0..24 {
        let mut s = session(seed);
        let r = s.submit(&material).unwrap();
        assert!(
            (r.nacl_mass_fraction.value - expected).abs()
                <= r.nacl_mass_fraction.maximum_error + 1e-12
        );
        let measured_mg = backend_components(&s)[1].mass_fraction;
        assert!(
            (measured_mg.value - 0.01 * 0.024305 / total).abs()
                <= measured_mg.maximum_error + 1e-12
        );
        if let Some(p) = previous {
            varied |= p != measured_mg.value.to_bits();
        }
        previous = Some(measured_mg.value.to_bits());
        assert_eq!(r, session(seed).submit(&material).unwrap());
        let bytes = serde_json::to_vec(&s).unwrap();
        let restored: ChallengeSession = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(bytes, serde_json::to_vec(&restored).unwrap());
    }
    assert!(varied);
}

#[test]
fn invalid_salt_registry_conventions_and_component_models_are_rejected() {
    let original = ChallengeDefinition::builtin_salt_lake().unwrap();
    for mutation in 0..6 {
        let mut d = original.clone();
        let AssayModel::SaltConvention(settings) = &mut d.inspection.assay else {
            panic!()
        };
        match mutation {
            0 => settings
                .soluble_components
                .push(settings.soluble_components[0].clone()),
            1 => settings.soluble_components[0].sulfate_groups = u32::MAX,
            2 => settings.conversions.magnesium_sulfate = "MgCl2".into(),
            3 => settings.errors.calcium.random_half_width = -1.0,
            4 => settings.convention_note.clear(),
            _ => settings.conversions.magnesium_sulfate = "MgS4294967295O".into(),
        }
        assert!(d.validate().is_err());
        assert!(
            serde_json::from_value::<ChallengeDefinition>(serde_json::to_value(d).unwrap())
                .is_err()
        );
    }
}

// Backend archive inspection is confined to tests; no production API exposes
// per-component readings to Godot or the public notebook.
fn backend_components(session: &ChallengeSession) -> Vec<ClientComponentReading> {
    let backend = serde_json::to_value(session).unwrap();
    serde_json::from_value(
        backend["submissions"].as_array().unwrap().last().unwrap()["components"].clone(),
    )
    .unwrap()
}

#[test]
fn merchant_findings_follow_salt_categories_without_identifying_the_cause() {
    for (formula, expected) in [
        ("NaCl", vec![]),
        ("KCl", vec![]),
        (
            "MgCl2",
            vec![QualityFinding::Bitter, QualityFinding::Hygroscopic],
        ),
        ("MgSO4", vec![QualityFinding::Bitter]),
        ("MgSO4·7H2O", vec![QualityFinding::Bitter]),
        (
            "MgCl2·6H2O",
            vec![QualityFinding::Bitter, QualityFinding::Hygroscopic],
        ),
        ("CaCl2", vec![QualityFinding::Hygroscopic]),
        ("CaSO4·2H2O", vec![QualityFinding::CloudyWhenDissolved]),
        ("CaCO3", vec![QualityFinding::CloudyWhenDissolved]),
        // Unclassified substances are not automatically called insoluble.
        ("CuSO4", vec![]),
    ] {
        let report = session(1)
            .submit(&vessel(vec![amount(formula, Phase::Solid, 0.1)]))
            .unwrap();
        assert_eq!(report.quality_findings, expected, "{formula}");
        let record = report
            .to_notebook_record(record(101, "依頼主検査", 1).metadata)
            .unwrap();
        let visible = serde_json::to_string(&(report, record)).unwrap();
        for hidden in [
            "components",
            "analyte",
            "calcium",
            "magnesium",
            "potassium",
            "sulfate",
            "依頼主成分分析",
            "MgCl2",
            "MgSO4",
            "CaCl2",
            "CaSO4",
            "CaCO3",
        ] {
            assert!(!visible.contains(hidden), "leaked {hidden} for {formula}");
        }
    }
}

#[test]
fn merchant_thresholds_are_configurable_strict_dry_mass_fractions() {
    let material = vessel(vec![
        amount("NaCl", Phase::Solid, 0.1),
        amount("MgCl2", Phase::Solid, 0.001),
    ]);
    let fraction = 0.001 * 0.095205 / (0.1 * 0.05844 + 0.001 * 0.095205);
    for (threshold, expected) in [(fraction - 1e-8, true), (fraction + 1e-8, false)] {
        let mut d = ChallengeDefinition::builtin_salt_lake().unwrap();
        for rule in &mut d.inspection.quality.as_mut().unwrap().rules {
            rule.mass_fraction_threshold = threshold;
        }
        let report = ChallengeSession::new(d, 1)
            .unwrap()
            .submit(&material)
            .unwrap();
        assert_eq!(
            report.quality_findings.contains(&QualityFinding::Bitter),
            expected
        );
        assert_eq!(
            report
                .quality_findings
                .contains(&QualityFinding::Hygroscopic),
            expected
        );
        assert!(
            !report
                .quality_findings
                .contains(&QualityFinding::CloudyWhenDissolved)
        );
    }
    let mut d = ChallengeDefinition::builtin_salt_lake().unwrap();
    for rule in &mut d.inspection.quality.as_mut().unwrap().rules {
        rule.mass_fraction_threshold = 1.0;
    }
    assert!(
        ChallengeSession::new(d, 1)
            .unwrap()
            .submit(&vessel(vec![amount("MgCl2", Phase::Solid, 0.1)]))
            .unwrap()
            .quality_findings
            .is_empty()
    );
}

#[test]
fn merchant_findings_cover_dry_ions_and_replay_without_rng_or_inventory_changes() {
    let material = vessel(vec![
        amount("Na+", Phase::Aqueous, 0.1),
        amount("Cl-", Phase::Aqueous, 0.12),
        amount("Mg^2+", Phase::Aqueous, 0.01),
    ]);
    let before = material.clone();
    let mut s = session(123);
    let report = s.submit(&material).unwrap();
    assert_eq!(
        report.quality_findings,
        vec![QualityFinding::Bitter, QualityFinding::Hygroscopic]
    );
    assert_eq!(material, before);
    let mut d = ChallengeDefinition::builtin_salt_lake().unwrap();
    d.inspection.quality = None;
    let plain = ChallengeSession::new(d, 123)
        .unwrap()
        .submit(&material)
        .unwrap();
    assert_eq!(plain.mass_kg, report.mass_kg);
    assert_eq!(plain.nacl_mass_fraction, report.nacl_mass_fraction);
    let saved = serde_json::to_string(&s).unwrap();
    let restored: ChallengeSession = serde_json::from_str(&saved).unwrap();
    assert_eq!(s.player_view(), restored.player_view());
    let mut broken: serde_json::Value = serde_json::from_str(&saved).unwrap();
    broken["submissions"][0]["components"][0]["mass_fraction"]["value"] = serde_json::json!(0.9);
    assert!(serde_json::from_value::<ChallengeSession>(broken).is_err());
}

#[test]
fn malformed_quality_data_is_rejected() {
    for mutation in 0..7 {
        let mut d = ChallengeDefinition::builtin_salt_lake().unwrap();
        let settings = d.inspection.quality.as_mut().unwrap();
        match mutation {
            0 => settings.note.clear(),
            1 => settings.rules[0].mass_fraction_threshold = -0.1,
            2 => settings.rules[0].mass_fraction_threshold = 1.1,
            3 => settings.rules[0].formulas.push("Na+".into()),
            4 => settings.rules[0].formulas.push("NotAFormula".into()),
            5 => settings.rules.push(settings.rules[0].clone()),
            _ => settings.rules[0].formulas.push("MgCl2".into()),
        }
        assert!(d.validate().is_err());
        assert!(
            serde_json::from_value::<ChallengeDefinition>(serde_json::to_value(d).unwrap())
                .is_err()
        );
    }
}
