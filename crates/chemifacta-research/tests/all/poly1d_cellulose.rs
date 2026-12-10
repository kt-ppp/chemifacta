//! POLY1d-1 research notebook integration:
//! cellulose panel work queueing, operation lineage tracking, measurand mapping,
//! independent viscose rayon tensile validation, and KnowledgeStage::Verified.

use std::collections::BTreeMap;

use chemifacta_core::cellulose::SpinningBathSpec;
use chemifacta_lab::{
    ExperimentRecord, Operation, Unit,
    cellulose::{DISSOLVING_PULP, TENSILE_METER, cellulose_lab},
};
use chemifacta_research::{
    verification::{instrument_facts, record_lineage},
    work::{PanelWork, WorkConfig, WorkState, checkpoints},
    *,
};

fn spin_viscose_rayon_record(seed: u64) -> ExperimentRecord {
    let mut lab = cellulose_lab(seed).unwrap();
    let bath = SpinningBathSpec {
        h2so4_wt_pct: 0.09,
        na2so4_wt_pct: 0.16,
        znso4_wt_pct: 0.01,
        glucose_wt_pct: 0.02,
        temperature_k: 318.15,
        bath_kg: 4.0,
    };
    let ops = [
        Operation::SteepAgeCellulose {
            pulp: DISSOLVING_PULP.into(),
            pulp_kg: 0.35,
            naoh_wt_pct: 0.18,
            steep_liquor_kg: 3.5,
            aging_temp_k: 295.15,
            aging_hours: 48.0,
            alkali_to: "alkali".into(),
            press_to: "press-lye".into(),
        },
        Operation::XanthateCellulose {
            alkali: "alkali".into(),
            crumb_kg: 0.9,
            cs2: None,
            cs2_kg: 0.095,
            temperature_k: 298.15,
            xanthate_to: "xanthate".into(),
        },
        Operation::DissolveRipenCellulose {
            xanthate: "xanthate".into(),
            xanthate_kg: 0.85,
            naoh_kg: 0.22,
            water_kg: 3.2,
            ripening_temp_k: 291.15,
            ripening_hours: 40.0,
            viscose_to: "viscose".into(),
        },
        Operation::SpinViscoseRayonCellulose {
            viscose: "viscose".into(),
            viscose_kg: 1.0,
            bath,
            stretch_pct: 55.0,
            desulfur_na2s_kg: 0.02,
            rayon_to: "viscose-rayon".into(),
            offgas_to: "viscose-gas".into(),
            spent_bath_to: "viscose-bath".into(),
        },
        Operation::MeasureCellulose {
            lot: "viscose-rayon".into(),
            wet: false,
        },
    ];
    for op in ops {
        lab.execute(op).unwrap();
    }
    lab.record()
}

fn meta(id: u64, day: u64) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day,
            second_of_day: 0,
        },
        purpose: "viscose rayon yarn".into(),
        method: "steep, xanthate, ripen and spin".into(),
        aliquot: "viscose-rayon".into(),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}

fn tensile_ref(notebook: &Notebook, rec_id: u64) -> EvidenceRef {
    let rec = notebook.record(RecordId(rec_id)).unwrap();
    rec.steps
        .iter()
        .enumerate()
        .find_map(|(step, s)| {
            s.report
                .measurements
                .iter()
                .position(|m| m.instrument == TENSILE_METER && m.unit == Unit::Pascal)
                .map(|i| EvidenceRef {
                    record: RecordId(rec_id),
                    step,
                    datum: DatumRef::Measurement(i),
                })
        })
        .unwrap()
}

#[test]
fn cellulose_panel_and_notebook_lineage_and_tensile_validation_succeed() {
    assert!(instrument_facts(TENSILE_METER).is_some());

    // Queueing work on the "cellulose" panel succeeds without rejecting panel name.
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut ws = WorkState::new(1, WorkConfig::bundled().unwrap()).unwrap();
    let mut l = cellulose_lab(4).unwrap();
    let before = export(&l.record());
    l.execute(Operation::ObserveCellulose {
        lot: DISSOLVING_PULP.into(),
    })
    .unwrap();
    let after = export(&l.record());
    let _job = ws
        .enqueue_panel(
            1,
            PanelWork {
                panel: "cellulose".into(),
                before: before.clone(),
                checkpoints: checkpoints(&before, vec![after]).unwrap(),
                action: "observe".into(),
                analysis: None,
            },
            String::new(),
        )
        .unwrap();

    let r1 = spin_viscose_rayon_record(1);
    let r2 = spin_viscose_rayon_record(2);

    let mut notebook = Notebook::default();
    notebook
        .add_claim_under(
            ClaimId(1),
            "stretched viscose rayon reaches NBS 361 dry tenacity".into(),
            RuleVersion::V2,
        )
        .unwrap();
    notebook
        .insert_record(NotebookRecord::from_lab(&r1, meta(1, 1)).unwrap())
        .unwrap();

    let lin1 = record_lineage(r1.seed, &notebook.record(RecordId(1)).unwrap().steps, 0);
    assert!(lin1.is_ok(), "{lin1:?}");

    let e1 = tensile_ref(&notebook, 1);
    let m1 = notebook.record(RecordId(1)).unwrap().steps[e1.step]
        .report
        .measurements[match e1.datum {
        DatumRef::Measurement(i) => i,
        _ => unreachable!(),
    }]
    .clone();

    notebook
        .link_evidence(
            ClaimId(1),
            Evidence {
                id: EvidenceId(1),
                source: e1,
                stance: Stance::Supports,
                role: EvidenceRole::Observation,
                rationale: "baseline viscose rayon tenacity".into(),
            },
        )
        .unwrap();
    notebook
        .set_hypothesis(
            ClaimId(1),
            Some("40 h ripening at 18 C repeats rayon tensile stress".into()),
        )
        .unwrap();
    notebook
        .register_prediction(
            ClaimId(1),
            Prediction {
                id: PredictionId(1),
                statement: "independent spinning falls within instrument tolerance".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: m1.value,
                    unit: QuantityUnit::Pascal,
                    standard_uncertainty: m1.standard_uncertainty,
                    maximum_error: m1.maximum_error,
                }),
            },
        )
        .unwrap();
    notebook
        .insert_record(NotebookRecord::from_lab(&r2, meta(2, 2)).unwrap())
        .unwrap();
    let e2 = tensile_ref(&notebook, 2);
    notebook
        .link_evidence(
            ClaimId(1),
            Evidence {
                id: EvidenceId(2),
                source: e2,
                stance: Stance::Supports,
                role: EvidenceRole::Validation {
                    prediction: PredictionId(1),
                    baseline: EvidenceId(1),
                    control: None,
                },
                rationale: "independent viscose rayon batch".into(),
            },
        )
        .unwrap();

    let assessment = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
}
