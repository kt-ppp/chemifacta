//! MET6: the patio bench (a heap of silver ore with salt, blue vitriol and quicksilver, the
//! washing, the retort), with its stocks, its hazard and its replay.

use chemifacta_core::metallurgy::amalgam::{BenchHeapSettings, DistilSettings};
use chemifacta_lab::{
    Lab, Operation, PlayerNotice, StepResult, Warning, metallurgy::MetallurgyEvaluation, patio,
};

fn heap_settings(days: f64, vitriol: f64) -> BenchHeapSettings {
    BenchHeapSettings {
        days,
        temperature_k: 293.15,
        salt_share: 0.04,
        vitriol_share: vitriol,
        mercury_per_silver: 12.0,
    }
}

fn heap(ore: &str, settings: BenchHeapSettings) -> Operation {
    Operation::PatioHeap {
        ore: ore.into(),
        salt: patio::SALT.into(),
        vitriol: patio::VITRIOL.into(),
        mercury: patio::QUICKSILVER_STOCK.into(),
        amalgam: patio::AMALGAM.into(),
        quicksilver: patio::QUICKSILVER.into(),
        tailings: patio::TAILINGS.into(),
        settings,
    }
}

fn sample(lab: &mut Lab, from: &str, to: &str, kg: f64) {
    lab.execute(Operation::SampleLot {
        from: from.into(),
        to: to.into(),
        mass_kg: kg,
    })
    .unwrap();
}

fn evaluation(r: &StepResult) -> &MetallurgyEvaluation {
    r.warnings
        .iter()
        .find_map(|w| match w {
            Warning::Metallurgy(e) => Some(e.as_ref()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_heap_is_worked_and_washed_and_the_amalgam_distilled() {
    let mut lab = patio::patio_lab(31).unwrap();
    sample(&mut lab, patio::MIXED_ORE, "charge", 1.0);
    let before = lab.state().elapsed_s;
    let r = lab
        .execute(heap("charge", heap_settings(33.0, 0.0025)))
        .unwrap();
    assert!((lab.state().elapsed_s - before - 33.0 * 86_400.0).abs() < 1e-6);
    // The player sees no recovery or mercury loss.
    let seen = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!seen.contains("recovery") && !seen.contains("PatioHeap"));
    let MetallurgyEvaluation::PatioHeap { result, .. } = evaluation(&r) else {
        panic!("a heap")
    };
    assert!(result.recovery > 0.5, "{}", result.recovery);
    for id in [patio::AMALGAM, patio::TAILINGS, patio::QUICKSILVER] {
        assert!(lab.state().lots.contains_key(id), "{id}");
    }
    // The ore sample is used up, the stocks are drawn on and stay.
    assert!(!lab.state().lots.contains_key("charge"));
    for id in [patio::SALT, patio::VITRIOL, patio::QUICKSILVER_STOCK] {
        assert!(lab.state().lots.contains_key(id), "{id}");
    }
    let r = lab
        .execute(Operation::DistilAmalgam {
            amalgam: patio::AMALGAM.into(),
            quicksilver: patio::DISTILLED.into(),
            silver: patio::SILVER.into(),
            settings: DistilSettings { retort_k: 873.15 },
        })
        .unwrap();
    assert!(
        r.player_view()
            .notices
            .contains(&PlayerNotice::MercuryVapourHazard)
    );
    assert!(lab.state().lots.contains_key(patio::SILVER));
    assert!(lab.state().lots.contains_key(patio::DISTILLED));
    let again = Lab::replay(&lab.record()).unwrap();
    assert_eq!(again.state(), lab.state());
}

#[test]
fn a_refused_heap_changes_nothing() {
    let mut lab = patio::patio_lab(32).unwrap();
    sample(&mut lab, patio::SULFIDE_ORE, "charge", 1.0);
    let before = lab.state().clone();
    // Too much salt, too many days and more vitriol than the stock holds.
    let mut salty = heap_settings(30.0, 0.0025);
    salty.salt_share = 0.5;
    assert!(lab.execute(heap("charge", salty)).is_err());
    assert!(
        lab.execute(heap("charge", heap_settings(400.0, 0.0025)))
            .is_err()
    );
    assert!(
        lab.execute(heap("charge", heap_settings(30.0, 0.9)))
            .is_err()
    );
    assert_eq!(lab.state().lots, before.lots);
}

#[test]
fn the_stocks_serve_several_heaps_and_blue_vitriol_decides_the_silver() {
    let mut lab = patio::patio_lab(33).unwrap();
    let mut recovery = Vec::new();
    for (i, vitriol) in [0.0, 0.0025].into_iter().enumerate() {
        let (charge, a, q, t) = (
            format!("charge{i}"),
            format!("amalgam{i}"),
            format!("quick{i}"),
            format!("tails{i}"),
        );
        sample(&mut lab, patio::SULFIDE_ORE, &charge, 0.9);
        let r = lab
            .execute(Operation::PatioHeap {
                ore: charge,
                salt: patio::SALT.into(),
                vitriol: patio::VITRIOL.into(),
                mercury: patio::QUICKSILVER_STOCK.into(),
                amalgam: a,
                quicksilver: q,
                tailings: t,
                settings: heap_settings(40.0, vitriol),
            })
            .unwrap();
        let MetallurgyEvaluation::PatioHeap { result, .. } = evaluation(&r) else {
            panic!("a heap")
        };
        recovery.push(result.recovery);
    }
    assert!(recovery[1] > recovery[0] * 2.0, "{recovery:?}");
}
