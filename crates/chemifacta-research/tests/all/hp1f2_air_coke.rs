//! HP1f-2.2: the air separation bench and the coke-oven gas bench in the
//! research notebook. A purity read in the Hempel burette (oxygen of the air
//! plant's oxygen, hydrogen of the cold box's hydrogen) is claimed, predicted
//! and verified on a gas made again; the operations of both benches are
//! research operations, and their records are named for their methods.

use std::collections::BTreeMap;

use chemifacta_core::high_pressure::{
    ATM_PA,
    air_separation::{Columns, Machine},
    purification::DryingAgent,
};
use chemifacta_lab::{
    Lab, Operation,
    air_separation::air_lab,
    coke_oven::{AMMONIA_WATER, COKE_OVEN_GAS, LIQUID_NITROGEN, coke_oven_lab},
    high_pressure::{CAUSTIC_SODA, HYDROGEN_FRACTION, OXYGEN_FRACTION, RESIDUE_FRACTION, WATER},
};
use chemifacta_research::*;

const C: f64 = 273.15;

fn run(lab: &mut Lab, op: Operation) {
    lab.execute(op).unwrap();
}

fn held(lab: &Lab, id: &str) -> f64 {
    lab.state().pressure_gases[id].amounts.total()
}

fn plant_op() -> Operation {
    Operation::AirRunPlant {
        machine: Machine::Linde,
        columns: Columns::Double,
        air_mol: 100.0,
        high_pressure_pa: 80.0 * ATM_PA,
        flow_mol_s: 1.2,
        stages_first: 20,
        stages_second: 30,
        engine_fraction: 0.0,
        engine_inlet_k: 0.0,
        precool: true,
        single_boil_up: 0.0,
        nitrogen_into: "n2".into(),
        oxygen_into: "o2".into(),
        waste_into: "waste".into(),
        carbonate_into: "soda".into(),
    }
}

/// Air separated in a double column and the gas `product` (`o2` or `n2`)
/// read in the Hempel burette, with its blank beside it.
fn air_run(seed: u64, product: &str) -> Lab {
    let mut lab = air_lab(seed).unwrap();
    run(&mut lab, plant_op());
    let analyse = Operation::HpAnalyseGas {
        gas: product.into(),
    };
    run(&mut lab, analyse.clone());
    run(
        &mut lab,
        Operation::Blank {
            of: Box::new(analyse),
        },
    );
    lab
}

/// Coke-oven gas washed, dried, separated cold and its hydrogen read.
fn coke_run(seed: u64) -> Lab {
    let mut lab = coke_oven_lab(seed).unwrap();
    run(
        &mut lab,
        Operation::CokeWaterWash {
            gas: COKE_OVEN_GAS.into(),
            gas_mol: 100.0,
            pressure_pa: 25.0 * ATM_PA,
            water: WATER.into(),
            water_kg: 150.0,
            water_temperature_k: C + 15.0,
            into: "washed".into(),
            water_into: "drain".into(),
        },
    );
    let washed_mol = held(&lab, "washed");
    run(
        &mut lab,
        Operation::CokeAmmoniaWash {
            gas: "washed".into(),
            gas_mol: washed_mol,
            liquor: AMMONIA_WATER.into(),
            liquor_kg: 5.0,
            temperature_k: C + 20.0,
            into: "sweet".into(),
            spent_into: "spent".into(),
        },
    );
    let sweet_mol = held(&lab, "sweet");
    run(
        &mut lab,
        Operation::HpDryGas {
            gas: "sweet".into(),
            gas_mol: sweet_mol,
            agent: DryingAgent::CausticSoda,
            stock: CAUSTIC_SODA.into(),
            agent_kg: 0.2,
            into: "dried".into(),
            spent_into: "dry-spent".into(),
        },
    );
    let dried_mol = held(&lab, "dried");
    run(
        &mut lab,
        Operation::CokeSeparate {
            gas: "dried".into(),
            gas_mol: dried_mol,
            flow_mol_s: 10.0,
            ethylene_k: C - 110.0,
            methane_k: C - 180.0,
            liquid_nitrogen: LIQUID_NITROGEN.into(),
            liquid_nitrogen_mol: 4.0,
            wash_k: C - 205.0,
            wash_stages: 8,
            expand_hydrogen: true,
            precool: false,
            hydrogen_into: "h2".into(),
            ethylene_into: "c2h4".into(),
            methane_into: "ch4".into(),
            tail_into: "tail".into(),
        },
    );
    let analyse = Operation::CoalAnalyseGas { gas: "h2".into() };
    run(&mut lab, analyse.clone());
    run(
        &mut lab,
        Operation::Blank {
            of: Box::new(analyse),
        },
    );
    lab
}

fn metadata(id: u64, day: u64, panel: &str, method: &str) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day,
            second_of_day: 0,
        },
        purpose: panel.into(),
        method: method.into(),
        aliquot: "x".into(),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}

fn insert(notebook: &mut Notebook, id: u64, day: u64, lab: &Lab) {
    notebook
        .insert_record(
            NotebookRecord::from_lab(&lab.record(), metadata(id, day, "気体", "ガスの分析"))
                .unwrap(),
        )
        .unwrap();
}

fn reading(notebook: &Notebook, id: u64, instrument: &str) -> (EvidenceRef, f64) {
    notebook
        .record(RecordId(id))
        .unwrap()
        .steps
        .iter()
        .enumerate()
        .filter_map(|(step, s)| {
            s.report
                .measurements
                .iter()
                .position(|m| m.instrument == instrument)
                .map(|i| {
                    (
                        EvidenceRef {
                            record: RecordId(id),
                            step,
                            datum: DatumRef::Measurement(i),
                        },
                        s.report.measurements[i].value,
                    )
                })
        })
        .next()
        .unwrap_or_else(|| panic!("no reading {instrument} in record {id}"))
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
                rationale: "ガスの分析".into(),
                role,
            },
        )
        .unwrap();
    notebook.assess_claim(ClaimId(1)).unwrap()
}

/// A claim whose baseline is record 1's reading of `instrument` and whose
/// prediction is its value, within `bound`; record 2 (the same run made
/// again) is then linked as the validation.
fn verified_again(first: &Lab, again: &Lab, instrument: &str) -> KnowledgeStage {
    let mut notebook = Notebook::default();
    insert(&mut notebook, 1, 1, first);
    notebook.add_claim(ClaimId(1), "純度の主張".into()).unwrap();
    let (base, value) = reading(&notebook, 1, instrument);
    // The widest prediction the reading allows (as the screen's column shows).
    let bound = notebook
        .widest_prediction(value, Some(QuantityUnit::Fraction), Some(base))
        .unwrap();
    link(&mut notebook, 1, base, EvidenceRole::Observation);
    notebook
        .set_hypothesis(ClaimId(1), Some("同じ作り方なら同じ純度".into()))
        .unwrap();
    notebook
        .register_prediction(
            ClaimId(1),
            Prediction {
                id: PredictionId(1),
                statement: "予測する純度".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value,
                    unit: QuantityUnit::Fraction,
                    standard_uncertainty: bound / 2.0,
                    maximum_error: bound,
                }),
            },
        )
        .unwrap();
    insert(&mut notebook, 2, 2, again);
    let (read, _) = reading(&notebook, 2, instrument);
    // Without the blank it waits for one; with the run's own blank it is
    // verified.
    let mut unblanked = notebook.clone();
    let assessment = link(
        &mut unblanked,
        2,
        read,
        EvidenceRole::Validation {
            prediction: PredictionId(1),
            baseline: EvidenceId(1),
            control: None,
        },
    );
    assert_eq!(
        assessment.explanations[1].limitations,
        [EvidenceLimitation::MissingBlank]
    );
    let blanks = notebook
        .control_candidates(ClaimId(1), PredictionId(1), read)
        .unwrap();
    assert!(blanks.iter().any(|c| c.kind == Some(ControlKind::Blank)));
    link(
        &mut notebook,
        2,
        read,
        EvidenceRole::Validation {
            prediction: PredictionId(1),
            baseline: EvidenceId(1),
            control: Some(blanks[0].clone()),
        },
    )
    .stage
}

#[test]
fn oxygen_and_nitrogen_purity_of_the_air_plant_are_verified_on_a_run_made_again() {
    assert_eq!(
        verified_again(&air_run(21, "o2"), &air_run(22, "o2"), OXYGEN_FRACTION),
        KnowledgeStage::Verified
    );
    // The nitrogen is the rest of the Hempel reading (the argon with it).
    assert_eq!(
        verified_again(&air_run(21, "n2"), &air_run(22, "n2"), RESIDUE_FRACTION),
        KnowledgeStage::Verified
    );
}

#[test]
fn hydrogen_purity_of_the_cold_box_is_verified_on_a_run_made_again() {
    let (a, b) = (coke_run(31), coke_run(32));
    assert_eq!(
        verified_again(&a, &b, HYDROGEN_FRACTION),
        KnowledgeStage::Verified
    );
}

#[test]
fn the_benches_operations_are_research_operations_and_their_records_hold_the_lab_record() {
    for lab in [air_run(23, "o2"), coke_run(33)] {
        for step in &lab.record().steps {
            let player = PlayerOperation::from(&step.operation);
            // The research operation is the laboratory's, both ways.
            assert_eq!(
                serde_json::to_value(player.to_lab().unwrap()).unwrap(),
                serde_json::to_value(&step.operation).unwrap()
            );
        }
        let mut notebook = Notebook::default();
        insert(&mut notebook, 1, 1, &lab);
        assert!(notebook.record(RecordId(1)).is_some());
    }
}
