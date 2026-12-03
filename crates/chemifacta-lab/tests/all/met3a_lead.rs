//! MET3a-1: the lead bench (roast and react in a test furnace, weigh the
//! PbSO4 of an assay).

use chemifacta_core::metallurgy::lead::{ReverbSettings, lead_fraction};
use chemifacta_lab::{
    Lab, Operation, Warning,
    lead::{self, operation_seconds},
    metallurgy::MetallurgyEvaluation,
};

fn settings() -> ReverbSettings {
    ReverbSettings {
        roast_k: 850.0,
        air_ratio: 0.45,
        roast_hold_s: 3600.0,
        react_k: 940.0,
        so2_bar: 0.05,
        react_hold_s: 3600.0,
    }
}

fn fire(lab: &mut Lab, ore: &str, kg: f64, settings: ReverbSettings) -> chemifacta_lab::StepResult {
    lab.execute(Operation::SampleLot {
        from: ore.into(),
        to: lead::CHARGE.into(),
        mass_kg: kg,
    })
    .unwrap();
    let op = Operation::FireLeadFurnace {
        charge: lead::CHARGE.into(),
        bullion: lead::BULLION.into(),
        residue: lead::RESIDUE.into(),
        dust: lead::DUST.into(),
        settings,
    };
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(&op).unwrap();
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    r
}

#[test]
fn the_furnace_makes_bullion_and_closes_the_balances() {
    let mut lab = lead::lead_lab(7).unwrap();
    let r = fire(&mut lab, lead::ORE_CONCENTRATE, 0.5, settings());
    // The lab itself checks element conservation against the exchange.
    assert!(lab.state().lots.contains_key(lead::BULLION));
    assert!(lab.state().lots.contains_key(lead::RESIDUE));
    assert!(!lab.state().lots.contains_key(lead::CHARGE));
    let evaluation = r
        .warnings
        .iter()
        .find_map(|w| match w {
            Warning::Metallurgy(e) => Some(e.as_ref()),
            _ => None,
        })
        .unwrap();
    let MetallurgyEvaluation::LeadFurnace { result, .. } = evaluation else {
        panic!("{evaluation:?}");
    };
    assert!(result.lead_recovery > 0.3);
    // The player sees no composition.
    let seen = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!seen.contains("lead_recovery") && !seen.contains("LeadFurnace"));
}

#[test]
fn a_refused_setting_leaves_the_bench_unchanged() {
    let mut lab = lead::lead_lab(7).unwrap();
    lab.execute(Operation::SampleLot {
        from: lead::ORE_ORDINARY.into(),
        to: lead::CHARGE.into(),
        mass_kg: 0.2,
    })
    .unwrap();
    let mut s = settings();
    s.roast_k = 1000.0;
    let before = lab.state().clone();
    let err = lab
        .execute(Operation::FireLeadFurnace {
            charge: lead::CHARGE.into(),
            bullion: lead::BULLION.into(),
            residue: lead::RESIDUE.into(),
            dust: lead::DUST.into(),
            settings: s,
        })
        .unwrap_err();
    assert!(err.to_string().contains("900"), "{err}");
    assert_eq!(&before, lab.state());
}

#[test]
fn the_gravimetric_assay_reads_the_lead_and_uses_the_sample_up() {
    let mut lab = lead::lead_lab(11).unwrap();
    lab.execute(Operation::SampleLot {
        from: lead::ORE_ORDINARY.into(),
        to: lead::ASSAY_SAMPLE.into(),
        mass_kg: 0.002,
    })
    .unwrap();
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(Operation::AssayLead {
            sample: lead::ASSAY_SAMPLE.into(),
            instrument: lead::BALANCE.into(),
        })
        .unwrap();
    assert!((lab.state().elapsed_s - before - lead::ASSAY_S).abs() < 1e-6);
    assert!(!lab.state().lots.contains_key(lead::ASSAY_SAMPLE));
    let m = r.measurements.last().unwrap();
    let elements = chemifacta_core::element::ElementTable::builtin().unwrap();
    let fraction = lead_fraction(m.value, 0.002, &elements).unwrap();
    // 80 % PbS is 69.3 % lead; the reading is within the balance's error.
    assert!(
        (fraction - 0.80 * 207.2 / 239.266).abs() < 2e-3,
        "{fraction}"
    );
}

#[test]
fn the_record_replays_exactly() {
    let mut lab = lead::lead_lab(3).unwrap();
    fire(&mut lab, lead::ORE_CONCENTRATE, 0.3, settings());
    lab.execute(Operation::WeighLot {
        lot: lead::BULLION.into(),
        instrument: lead::BALANCE.into(),
    })
    .unwrap();
    let record = lab.record();
    let again = Lab::replay(&record).unwrap();
    assert_eq!(again.state(), lab.state());
}
