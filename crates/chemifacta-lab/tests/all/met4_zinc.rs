//! MET4: the zinc bench (roast, distil, assay) and the Parkes pots, with their hazards.

use chemifacta_core::metallurgy::{
    silver::CupelSettings,
    zinc::{ZincRetortSettings, ZincRoastSettings},
};
use chemifacta_lab::{
    Lab, Operation, PlayerNotice, StepResult, Warning,
    metallurgy::MetallurgyEvaluation,
    zinc::{self, operation_seconds},
};

fn sample(lab: &mut Lab, from: &str, to: &str, kg: f64) {
    lab.execute(Operation::SampleLot {
        from: from.into(),
        to: to.into(),
        mass_kg: kg,
    })
    .unwrap();
}

fn run(lab: &mut Lab, op: Operation) -> StepResult {
    let before = lab.state().elapsed_s;
    let expected = operation_seconds(&op).unwrap();
    let r = lab.execute(op).unwrap();
    assert!((lab.state().elapsed_s - before - expected).abs() < 1e-6);
    r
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

fn roast(charge: &str, furnace_k: f64) -> Operation {
    Operation::RoastZincOre {
        charge: charge.into(),
        product: zinc::ROASTED.into(),
        settings: ZincRoastSettings {
            furnace_k,
            air_ratio: 1.3,
            hold_s: 4.0 * 3600.0,
        },
    }
}

fn distil(charge: &str, fuel: &str, charge_k: f64) -> Operation {
    Operation::DistilZinc {
        charge: charge.into(),
        fuel: fuel.into(),
        spelter: zinc::SPELTER.into(),
        blue_powder: zinc::BLUE_POWDER.into(),
        residue: zinc::RETORT_RESIDUE.into(),
        settings: ZincRetortSettings {
            charge_k,
            condenser_k: 773.15,
            hold_s: 6.0 * 3600.0,
        },
    }
}

#[test]
fn blende_is_roasted_distilled_and_assayed() {
    let mut lab = zinc::zinc_lab(11).unwrap();
    sample(&mut lab, zinc::BLENDE, "charge", 0.5);
    let r = run(&mut lab, roast("charge", 1173.15));
    assert!(
        r.player_view()
            .notices
            .contains(&PlayerNotice::SulfurDioxideHazard)
    );
    sample(&mut lab, zinc::CHARCOAL, "fuel", 0.15);
    let r = run(&mut lab, distil(zinc::ROASTED, "fuel", 1373.15));
    let notices = r.player_view().notices;
    assert!(notices.contains(&PlayerNotice::CarbonMonoxideHazard));
    assert!(notices.contains(&PlayerNotice::ZincVapourHazard));
    for id in [zinc::SPELTER, zinc::BLUE_POWDER, zinc::RETORT_RESIDUE] {
        assert!(lab.state().lots.contains_key(id), "{id}");
    }
    let MetallurgyEvaluation::ZincRetort { result, .. } = evaluation(&r) else {
        panic!("{:?}", evaluation(&r));
    };
    assert!(result.distils && result.recovery > 0.6);
    // The player sees no composition.
    let seen = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!seen.contains("recovery") && !seen.contains("ZincRetort"));
    // The spelter assays as zinc.
    sample(&mut lab, zinc::SPELTER, "assay", 0.002);
    let r = run(
        &mut lab,
        Operation::AssayZinc {
            sample: "assay".into(),
            instrument: zinc::BALANCE.into(),
        },
    );
    let zno = r.measurements.last().unwrap().value;
    let r = lab
        .execute(Operation::CalculateZincFraction {
            balance: zinc::BALANCE.into(),
            zno_kg: zno,
            sample_kg: 0.002,
        })
        .unwrap();
    let fraction = r.measurements.last().unwrap().value;
    assert!((fraction - 1.0).abs() < 2e-3, "{fraction}");
    let again = Lab::replay(&lab.record()).unwrap();
    assert_eq!(again.state(), lab.state());
}

#[test]
fn a_cold_retort_and_a_cold_roast_are_seen() {
    let mut lab = zinc::zinc_lab(12).unwrap();
    sample(&mut lab, zinc::BLENDE, "charge", 0.5);
    let before = lab.state().clone();
    assert!(lab.execute(roast("charge", 900.0)).is_err());
    assert_eq!(&before, lab.state());
    run(&mut lab, roast("charge", 1173.15));
    sample(&mut lab, zinc::CHARCOAL, "fuel", 0.15);
    let r = run(&mut lab, distil(zinc::ROASTED, "fuel", 1100.0));
    // No zinc comes over: nothing is in the condenser and no zinc escapes.
    assert!(!lab.state().lots.contains_key(zinc::SPELTER));
    assert!(lab.state().lots.contains_key(zinc::RETORT_RESIDUE));
    assert!(
        !r.player_view()
            .notices
            .contains(&PlayerNotice::ZincVapourHazard)
    );
}

#[test]
fn calamine_is_calcined_without_sulfur() {
    let mut lab = zinc::zinc_lab(13).unwrap();
    sample(&mut lab, zinc::CALAMINE, "charge", 0.5);
    let r = run(&mut lab, roast("charge", 1150.0));
    assert!(
        !r.player_view()
            .notices
            .contains(&PlayerNotice::SulfurDioxideHazard)
    );
    assert!(lab.state().lots.contains_key(zinc::ROASTED));
}

#[test]
fn the_parkes_pots_take_the_silver_with_zinc_and_give_the_zinc_back() {
    let mut lab = zinc::zinc_lab(14).unwrap();
    sample(&mut lab, zinc::PARKES_BULLION, "bullion", 1.0);
    sample(&mut lab, zinc::SPELTER_STOCK, zinc::ZINC_CHARGE, 0.018);
    let r = run(
        &mut lab,
        Operation::ParkesDesilver {
            bullion: "bullion".into(),
            zinc: zinc::ZINC_CHARGE.into(),
            crust: zinc::CRUST.into(),
            lead: zinc::DESILVERED.into(),
        },
    );
    assert!(
        r.player_view()
            .notices
            .contains(&PlayerNotice::LeadFumeHazard)
    );
    let r = run(
        &mut lab,
        Operation::DistilZincCrust {
            crust: zinc::CRUST.into(),
            zinc: zinc::RECOVERED.into(),
            blue_powder: zinc::RECOVERED_POWDER.into(),
            bullion: zinc::RETORT_BULLION.into(),
            dross: zinc::DROSS.into(),
        },
    );
    assert!(
        r.player_view()
            .notices
            .contains(&PlayerNotice::ZincVapourHazard)
    );
    let r = lab
        .execute(Operation::Cupel {
            charge: zinc::RETORT_BULLION.into(),
            dore: "dore".into(),
            litharge: "litharge".into(),
            hearth: "hearth".into(),
            settings: CupelSettings {
                hearth_k: 1223.15,
                oxygen_ratio: 1.2,
            },
        })
        .unwrap();
    let MetallurgyEvaluation::Cupellation { result, .. } = evaluation(&r) else {
        panic!("{:?}", evaluation(&r));
    };
    assert!(result.fineness > 0.999);
    let bead = lab
        .execute(Operation::WeighLot {
            lot: "dore".into(),
            instrument: zinc::BALANCE.into(),
        })
        .unwrap();
    // Most of the 3 g of silver in 1 kg of bullion.
    let kg = bead.measurements.last().unwrap().value;
    assert!((0.0029..0.003).contains(&kg), "{kg}");
    run(
        &mut lab,
        Operation::DezincLead {
            lead: zinc::DESILVERED.into(),
            refined: zinc::REFINED_LEAD.into(),
            skimmings: zinc::SKIMMINGS.into(),
        },
    );
    assert!(lab.state().lots.contains_key(zinc::REFINED_LEAD));
    let again = Lab::replay(&lab.record()).unwrap();
    assert_eq!(again.state(), lab.state());
}
