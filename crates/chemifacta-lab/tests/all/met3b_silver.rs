//! MET3b-1: the silver bench (cupel a bullion, reduce litharge, treat a
//! Pattinson pot).

use chemifacta_core::metallurgy::silver::{CupelSettings, PattinsonSettings, ReduceSettings};
use chemifacta_lab::{
    Lab, Operation, Warning,
    metallurgy::MetallurgyEvaluation,
    silver::{self, operation_seconds},
};

fn sample(lab: &mut Lab, from: &str, to: &str, kg: f64) {
    lab.execute(Operation::SampleLot {
        from: from.into(),
        to: to.into(),
        mass_kg: kg,
    })
    .unwrap();
}

fn cupel_op() -> Operation {
    Operation::Cupel {
        charge: silver::CUPEL_CHARGE.into(),
        dore: silver::DORE.into(),
        litharge: silver::LITHARGE.into(),
        hearth: silver::HEARTH_LEAD.into(),
        settings: CupelSettings {
            hearth_k: 1223.15,
            oxygen_ratio: 1.5,
        },
    }
}

fn evaluation(r: &chemifacta_lab::StepResult) -> &MetallurgyEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Metallurgy(e) => Some(e.as_ref()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_fire_assay_cupels_a_sample_and_the_bead_is_the_silver() {
    let mut lab = silver::silver_lab(5).unwrap();
    sample(&mut lab, silver::BULLION_RICH, silver::CUPEL_CHARGE, 0.1);
    let before = lab.state().elapsed_s;
    let op = cupel_op();
    let expected = operation_seconds(&op).unwrap();
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    // The lab checks the elements against the exchange; the products exist
    // and the charge is gone.
    assert!(lab.state().lots.contains_key(silver::DORE));
    assert!(lab.state().lots.contains_key(silver::LITHARGE));
    assert!(lab.state().lots.contains_key(silver::HEARTH_LEAD));
    assert!(!lab.state().lots.contains_key(silver::CUPEL_CHARGE));
    assert!(matches!(
        evaluation(&r),
        MetallurgyEvaluation::Cupellation { .. }
    ));
    // The player sees no composition.
    let seen = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!seen.contains("fineness") && !seen.contains("Cupellation"));
    // The bead weighed on the balance: 1.5 % of 0.1 kg is silver, less the
    // drops the litharge carried (0.1 %); the balance's error is 0.1 mg.
    let r = lab
        .execute(Operation::WeighLot {
            lot: silver::DORE.into(),
            instrument: silver::BALANCE.into(),
        })
        .unwrap();
    let kg = r.measurements.last().unwrap().value;
    let expected = 0.1 * silver::RICH_SILVER_FRACTION * (1.0 - 0.001);
    assert!((kg - expected).abs() < 5e-7, "{kg} {expected}");
}

#[test]
fn litharge_from_the_hearth_is_reduced_to_lead_with_charcoal() {
    let mut lab = silver::silver_lab(6).unwrap();
    sample(&mut lab, silver::BULLION_RICH, silver::CUPEL_CHARGE, 1.0);
    lab.execute(cupel_op()).unwrap();
    sample(&mut lab, silver::CHARCOAL, silver::FURNACE_FUEL, 0.3);
    let op = Operation::ReduceLitharge {
        litharge: silver::LITHARGE.into(),
        fuel: silver::FURNACE_FUEL.into(),
        lead: silver::REDUCED_LEAD.into(),
        residue: silver::REDUCTION_RESIDUE.into(),
        settings: ReduceSettings { furnace_k: 950.0 },
    };
    let expected = operation_seconds(&op).unwrap();
    let before = lab.state().elapsed_s;
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    assert!(lab.state().lots.contains_key(silver::REDUCED_LEAD));
    assert!(!lab.state().lots.contains_key(silver::LITHARGE));
    let MetallurgyEvaluation::LithargeReduction { result, .. } = evaluation(&r) else {
        panic!("{:?}", evaluation(&r));
    };
    assert!(result.lead_recovery > 0.95 && result.heat_j > 0.0);
}

#[test]
fn a_pattinson_pot_ladles_out_crystals_poorer_than_the_melt() {
    let mut lab = silver::silver_lab(7).unwrap();
    sample(&mut lab, silver::BULLION_POOR, silver::POT_MELT, 1.5);
    let op = Operation::PattinsonStep {
        melt: silver::POT_MELT.into(),
        crystals: silver::POT_CRYSTALS.into(),
        enriched: silver::POT_ENRICHED.into(),
        skimmings: silver::POT_SKIMMINGS.into(),
        settings: PattinsonSettings {
            start_k: 700.0,
            pot_k: 590.0,
        },
    };
    let expected = operation_seconds(&op).unwrap();
    let before = lab.state().elapsed_s;
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    let MetallurgyEvaluation::Pattinson { result, .. } = evaluation(&r) else {
        panic!("{:?}", evaluation(&r));
    };
    assert!(result.crystallised_mol > 0.0);
    for id in [
        silver::POT_CRYSTALS,
        silver::POT_ENRICHED,
        silver::POT_SKIMMINGS,
    ] {
        assert!(lab.state().lots.contains_key(id), "{id}");
    }
    assert!(!lab.state().lots.contains_key(silver::POT_MELT));
}

#[test]
fn a_pot_colder_than_the_limit_is_refused_and_the_bench_is_unchanged() {
    let mut lab = silver::silver_lab(8).unwrap();
    sample(&mut lab, silver::BULLION_POOR, silver::POT_MELT, 1.0);
    let before = lab.state().clone();
    let err = lab
        .execute(Operation::PattinsonStep {
            melt: silver::POT_MELT.into(),
            crystals: silver::POT_CRYSTALS.into(),
            enriched: silver::POT_ENRICHED.into(),
            skimmings: silver::POT_SKIMMINGS.into(),
            settings: PattinsonSettings {
                start_k: 700.0,
                pot_k: 560.0,
            },
        })
        .unwrap_err();
    assert!(err.to_string().contains("2.25"), "{err}");
    assert_eq!(&before, lab.state());
    // A melt above the limit is refused too.
    let mut lab = silver::silver_lab(8).unwrap();
    lab.execute(Operation::ReceiveLot {
        to: silver::POT_MELT.into(),
        lot: chemifacta_core::metallurgy::lead::Amounts {
            pb: 1.0,
            ag: 0.1,
            ..Default::default()
        }
        .lot("material.lead_bullion", "test"),
    })
    .unwrap();
    let err = lab
        .execute(Operation::PattinsonStep {
            melt: silver::POT_MELT.into(),
            crystals: silver::POT_CRYSTALS.into(),
            enriched: silver::POT_ENRICHED.into(),
            skimmings: silver::POT_SKIMMINGS.into(),
            settings: PattinsonSettings {
                start_k: 700.0,
                pot_k: 590.0,
            },
        })
        .unwrap_err();
    assert!(err.to_string().contains("2.25"), "{err}");
}

#[test]
fn a_hearth_outside_the_range_is_refused_and_the_record_replays_exactly() {
    let mut lab = silver::silver_lab(9).unwrap();
    sample(&mut lab, silver::BULLION_RICH, silver::CUPEL_CHARGE, 0.5);
    let before = lab.state().clone();
    let mut bad = cupel_op();
    if let Operation::Cupel { settings, .. } = &mut bad {
        settings.hearth_k = 1500.0;
    }
    assert!(lab.execute(bad).is_err());
    assert_eq!(&before, lab.state());
    lab.execute(cupel_op()).unwrap();
    lab.execute(Operation::WeighLot {
        lot: silver::DORE.into(),
        instrument: silver::BALANCE.into(),
    })
    .unwrap();
    let again = Lab::replay(&lab.record()).unwrap();
    assert_eq!(again.state(), lab.state());
}
