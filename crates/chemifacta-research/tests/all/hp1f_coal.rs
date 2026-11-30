//! HP1f-1.2: the coal gas bench in the research notebook. A little carbon
//! monoxide left by the copper liquor, measured over iodine pentoxide, is
//! verified on a gas made again with its blank run beside it; without the
//! blank, or on the same gas again, it is not. A Hempel baseline measures
//! the same quantity by another technique.

use std::collections::BTreeMap;

use chemifacta_core::high_pressure::{ATM_PA, coal_gas::Generator, compression::Drive};
use chemifacta_lab::{
    Lab, Operation,
    coal_gas::{
        CARBON_MONOXIDE_FRACTION, COKE, COPPER_LIQUOR, TRACE_CARBON_MONOXIDE_FRACTION, coal_gas_lab,
    },
    high_pressure::WATER,
};
use chemifacta_research::*;

fn run(lab: &mut Lab, op: Operation) {
    lab.execute(op).unwrap();
}

fn held(lab: &Lab, id: &str) -> f64 {
    lab.state().pressure_gases[id].amounts.total()
}

/// Water gas and producer gas, mixed, shifted, washed, pressed and washed
/// with copper liquor into `coppered`.
fn make_coppered(lab: &mut Lab) {
    for (generator, kg, into) in [
        (Generator::WaterGas, 0.5, "water-gas"),
        (Generator::ProducerGas, 0.3, "producer"),
    ] {
        run(
            lab,
            Operation::CoalRunGenerator {
                generator,
                coke: COKE.into(),
                coke_kg: kg,
                water: WATER.into(),
                into: into.into(),
                water_into: format!("{into}-drain"),
                ash_into: format!("{into}-ash"),
            },
        );
    }
    let dry = |lab: &Lab, id: &str| {
        let g = lab.state().pressure_gases[id].amounts;
        g.total() - g.water
    };
    let share = (dry(lab, "water-gas") / 1.8 / dry(lab, "producer")).min(1.0);
    run(
        lab,
        Operation::HpMixGases {
            first: "water-gas".into(),
            first_mol: held(lab, "water-gas"),
            second: "producer".into(),
            second_mol: held(lab, "producer") * share,
            into: "mixed".into(),
        },
    );
    run(
        lab,
        Operation::CoalShiftGas {
            gas: "mixed".into(),
            gas_mol: held(lab, "mixed"),
            water: WATER.into(),
            steam_per_dry_gas: 3.0,
            inlet_temperature_k: 723.15,
            into: "shifted".into(),
            water_into: "shift-drain".into(),
        },
    );
    let water_kg = 76.0 * dry(lab, "shifted") * 0.018_015;
    run(
        lab,
        Operation::CoalScrubGas {
            gas: "shifted".into(),
            gas_mol: held(lab, "shifted"),
            pressure_pa: 25.0 * ATM_PA,
            water: WATER.into(),
            water_kg,
            water_temperature_k: 288.15,
            into: "washed".into(),
            water_into: "scrub-drain".into(),
        },
    );
    run(
        lab,
        Operation::HpCompressGas {
            gas: "washed".into(),
            gas_mol: held(lab, "washed"),
            outlet_pressure_pa: 150.0 * ATM_PA,
            stages: 3,
            cooling_temperature_k: 288.15,
            drive: Drive::Electric,
            into: "pressed".into(),
            water_into: "press-drain".into(),
        },
    );
    run(
        lab,
        Operation::CoalCopperWash {
            gas: "pressed".into(),
            gas_mol: held(lab, "pressed"),
            liquor: COPPER_LIQUOR.into(),
            liquor_l: 3.5,
            temperature_k: 283.15,
            into: "coppered".into(),
            spent_into: "spent".into(),
        },
    );
}

fn trace() -> Operation {
    Operation::CoalMeasureCarbonMonoxide {
        gas: "coppered".into(),
        sample_m3: 1.0e-3,
    }
}

/// A gas made and its CO measured, with the blank after it when asked.
fn made_and_measured(seed: u64, blank: bool) -> Lab {
    let mut lab = coal_gas_lab(seed).unwrap();
    make_coppered(&mut lab);
    run(&mut lab, trace());
    if blank {
        run(
            &mut lab,
            Operation::Blank {
                of: Box::new(trace()),
            },
        );
    }
    lab
}

fn metadata(id: u64, day: u64) -> RecordMetadata {
    RecordMetadata {
        id: RecordId(id),
        date: GameDateTime {
            day,
            second_of_day: 0,
        },
        purpose: "合成ガス".into(),
        method: "微量の CO の分析".into(),
        aliquot: "coal".into(),
        conditions: BTreeMap::new(),
        notes: String::new(),
    }
}

fn insert(notebook: &mut Notebook, id: u64, day: u64, lab: &Lab) {
    notebook
        .insert_record(NotebookRecord::from_lab(&lab.record(), metadata(id, day)).unwrap())
        .unwrap();
}

/// The `nth` reading of `instrument` in record `id` and its value.
fn reading(notebook: &Notebook, id: u64, instrument: &str, nth: usize) -> (EvidenceRef, f64) {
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
        .nth(nth)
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
                rationale: "微量の CO の分析".into(),
                role,
            },
        )
        .unwrap();
    notebook.assess_claim(ClaimId(1)).unwrap()
}

fn validation(control: Option<ControlCheck>) -> EvidenceRole {
    EvidenceRole::Validation {
        prediction: PredictionId(1),
        baseline: EvidenceId(1),
        control,
    }
}

/// A claim whose baseline is record 1's reading of `instrument`, and the
/// prediction of the next within `bound`.
fn claim(notebook: &mut Notebook, instrument: &str, expected: f64, bound: f64) {
    notebook
        .add_claim(ClaimId(1), "銅の液の後の CO".into())
        .unwrap();
    let (base, _) = reading(notebook, 1, instrument, 0);
    link(notebook, 1, base, EvidenceRole::Observation);
    notebook
        .set_hypothesis(ClaimId(1), Some("同じ作り方なら同じ CO".into()))
        .unwrap();
    notebook
        .register_prediction(
            ClaimId(1),
            Prediction {
                id: PredictionId(1),
                statement: "予測する CO".into(),
                expected: ExpectedOutcome::Measurement(Quantity {
                    value: expected,
                    unit: QuantityUnit::Fraction,
                    standard_uncertainty: bound / 2.0,
                    maximum_error: bound,
                }),
            },
        )
        .unwrap();
}

#[test]
fn a_little_carbon_monoxide_is_verified_with_its_blank() {
    let mut notebook = Notebook::default();
    insert(&mut notebook, 1, 1, &made_and_measured(5, true));
    let (_, value) = reading(&notebook, 1, TRACE_CARBON_MONOXIDE_FRACTION, 0);
    assert!(value < 3.0e-4, "{value}");
    let (base, _) = reading(&notebook, 1, TRACE_CARBON_MONOXIDE_FRACTION, 0);
    // Five times the method's error, since 10 % of so little is narrower.
    let bound = notebook
        .widest_prediction(value, Some(QuantityUnit::Fraction), Some(base))
        .unwrap();
    assert!((5.0e-4..8.0e-4).contains(&bound), "{bound}");
    claim(&mut notebook, TRACE_CARBON_MONOXIDE_FRACTION, value, bound);
    // The gas made again, its blank beside it.
    insert(&mut notebook, 2, 2, &made_and_measured(6, true));
    let (read, _) = reading(&notebook, 2, TRACE_CARBON_MONOXIDE_FRACTION, 0);
    let (_, technique) = chemifacta_research::verification::measurand(
        notebook.record(RecordId(2)).unwrap(),
        read.step,
        read.datum,
    )
    .unwrap();
    assert_eq!(
        technique,
        chemifacta_research::verification::Technique::Titrimetry
    );
    // Without the blank it waits for one.
    let mut unblanked = notebook.clone();
    let assessment = link(&mut unblanked, 2, read, validation(None));
    assert_eq!(
        assessment.explanations[1].limitations,
        [EvidenceLimitation::MissingBlank],
        "{assessment:?}"
    );
    let blanks = notebook
        .control_candidates(ClaimId(1), PredictionId(1), read)
        .unwrap();
    assert!(
        blanks.iter().any(|c| c.kind == Some(ControlKind::Blank)),
        "{blanks:?}"
    );
    let assessment = link(&mut notebook, 2, read, validation(Some(blanks[0].clone())));
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
}

#[test]
fn hempel_cannot_say_so_little_and_another_technique_needs_no_blank() {
    let mut notebook = Notebook::default();
    let mut first = made_and_measured(7, false);
    run(
        &mut first,
        Operation::CoalAnalyseGas {
            gas: "coppered".into(),
        },
    );
    insert(&mut notebook, 1, 1, &first);
    let (hempel_ref, hempel) = reading(&notebook, 1, CARBON_MONOXIDE_FRACTION, 0);
    let record = notebook.record(RecordId(1)).unwrap();
    let DatumRef::Measurement(i) = hempel_ref.datum else {
        panic!()
    };
    // About 0.25 % of uncertainty beside a reading near nothing.
    assert!(record.steps[hempel_ref.step].report.measurements[i].maximum_error > 2.5e-3);
    let (_, trace_value) = reading(&notebook, 1, TRACE_CARBON_MONOXIDE_FRACTION, 0);
    assert!((hempel - trace_value).abs() < 4.0e-3);
    // A Hempel baseline, the next gas measured by iodine pentoxide: the
    // same quantity by another technique checks it.
    claim(&mut notebook, CARBON_MONOXIDE_FRACTION, trace_value, 5.0e-4);
    insert(&mut notebook, 2, 2, &made_and_measured(8, false));
    let (read, value) = reading(&notebook, 2, TRACE_CARBON_MONOXIDE_FRACTION, 0);
    assert!((value - trace_value).abs() < 5.0e-4);
    let assessment = link(&mut notebook, 2, read, validation(None));
    assert_eq!(assessment.stage, KnowledgeStage::Verified, "{assessment:?}");
}
