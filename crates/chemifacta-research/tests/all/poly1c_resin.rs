//! POLY1c-1 research notebook integration:
//! resin panel work queueing, operation lineage tracking, measurand mapping,
//! independent phenolic tensile validation, and KnowledgeStage::Verified.

use std::collections::BTreeMap;

use chemifacta_core::resin::PfCatalyst;
use chemifacta_lab::{
    ExperimentRecord, Operation, Unit,
    resin::{FORMALIN, PHENOL, TENSILE_METER, WOOD_FLOUR, resin_lab},
};
use chemifacta_research::{
    verification::{instrument_facts, record_lineage},
    work::{PanelWork, WorkConfig, WorkState, checkpoints},
    *,
};

fn bake_filled_phenolic(seed: u64) -> ExperimentRecord {
    let mut lab = resin_lab(seed).unwrap();
    let ops = [
        Operation::CondensePhenolicResin {
            phenol: PHENOL.into(),
            phenol_kg: 0.5,
            formalin: FORMALIN.into(),
            formalin_kg: 0.52,
            catalyst: PfCatalyst::Base,
            temperature_k: 363.15,
            resin_to: "resol-a".into(),
            liquor_to: "resol-liq".into(),
        },
        Operation::CompoundPhenolicResin {
            resin: "resol-a".into(),
            resin_kg: 0.25,
            filler: Some(WOOD_FLOUR.into()),
            filler_kg: 0.25,
            hexa: None,
            hexa_kg: 0.0,
            to: "mix-filled".into(),
        },
        Operation::CurePhenolicResin {
            mix: "mix-filled".into(),
            temperature_k: 403.15,
            pressure_pa: 700_000.0,
            minutes: 60.0,
            offgas_to: "cure-cond".into(),
        },
        Operation::MeasureResinPiece {
            lot: "mix-filled".into(),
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
        purpose: "phenolic resin".into(),
        method: "condense and cure".into(),
        aliquot: "mix-filled".into(),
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
fn resin_panel_and_notebook_lineage_and_tensile_validation_succeed() {
    assert!(instrument_facts(TENSILE_METER).is_some());

    // Queueing work on the "resin" panel succeeds without rejecting panel name.
    let export =
        |l: &ExperimentRecord| serde_json::json!({"serial": 1, "experiment": l}).to_string();
    let mut ws = WorkState::new(1, WorkConfig::bundled().unwrap()).unwrap();
    let mut l = resin_lab(4).unwrap();
    let before = export(&l.record());
    l.execute(Operation::ObserveResin {
        lot: chemifacta_lab::resin::BROADLEAF_WOOD.into(),
    })
    .unwrap();
    let after = export(&l.record());
    let _job = ws
        .enqueue_panel(
            1,
            PanelWork {
                panel: "resin".into(),
                before: before.clone(),
                checkpoints: checkpoints(&before, vec![after]).unwrap(),
                action: "observe".into(),
                analysis: None,
            },
            String::new(),
        )
        .unwrap();

    let r1 = bake_filled_phenolic(1);
    let r2 = bake_filled_phenolic(2);

    let mut notebook = Notebook::default();
    notebook
        .add_claim_under(
            ClaimId(1),
            "filled Bakelite C reaches NBS 216 tensile strength".into(),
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
                rationale: "baseline molded phenolic tensile".into(),
            },
        )
        .unwrap();
    notebook
        .set_hypothesis(
            ClaimId(1),
            Some("pressurized cure at 130 C repeats strength".into()),
        )
        .unwrap();
    notebook
        .register_prediction(
            ClaimId(1),
            Prediction {
                id: PredictionId(1),
                statement: "independent cure falls within instrument tolerance".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: m1.value,
                    unit: QuantityUnit::Pascal,
                    standard_uncertainty: 2.0e6,
                    maximum_error: 3.0e6,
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
                rationale: "independent molded phenolic batch".into(),
            },
        )
        .unwrap();

    let assessment = notebook.assess_claim(ClaimId(1)).unwrap();
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
}
