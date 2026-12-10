//! MET5: the tin bench (calcine, smelt, refine, bronze, tinplate, assay) and the mercury
//! bench (roast, lime assay, vermilion), with their hazards and their replay.

use chemifacta_core::metallurgy::{
    mercury::{MercuryRoastSettings, SublimeSettings},
    tin::{
        BronzeSettings, TinCalcineSettings, TinRefineSettings, TinSmeltSettings, TinplateSettings,
    },
};
use chemifacta_lab::{
    Lab, Operation, PlayerNotice, StepResult, Warning, mercury, metallurgy::MetallurgyEvaluation,
    tin,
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
    let expected = tin::operation_seconds(&op)
        .or_else(|| mercury::operation_seconds(&op))
        .unwrap();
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

fn warned(r: &StepResult, notice: PlayerNotice) -> bool {
    r.player_view().notices.contains(&notice)
}

fn smelt_settings() -> TinSmeltSettings {
    TinSmeltSettings {
        furnace_k: 1473.15,
        hold_s: 6.0 * 3600.0,
    }
}

#[test]
fn lode_tin_is_calcined_smelted_refined_and_made_into_bronze_and_tinplate() {
    let mut lab = tin::tin_lab(21).unwrap();
    sample(&mut lab, tin::LODE, "charge", 1.0);
    let r = run(
        &mut lab,
        Operation::CalcineTinOre {
            charge: "charge".into(),
            product: tin::ROASTED.into(),
            settings: TinCalcineSettings {
                furnace_k: 973.15,
                air_ratio: 1.3,
                hold_s: 4.0 * 3600.0,
            },
        },
    );
    assert!(warned(&r, PlayerNotice::ArsenicFumeHazard));
    assert!(warned(&r, PlayerNotice::SulfurDioxideHazard));
    sample(&mut lab, tin::CHARCOAL, "fuel", 0.16);
    let r = run(
        &mut lab,
        Operation::SmeltTin {
            charge: tin::ROASTED.into(),
            fuel: "fuel".into(),
            metal: tin::CRUDE.into(),
            slag: tin::SLAG.into(),
            settings: smelt_settings(),
        },
    );
    assert!(warned(&r, PlayerNotice::CarbonMonoxideHazard));
    // The player sees no composition.
    let seen = serde_json::to_string(&r.player_view()).unwrap();
    assert!(!seen.contains("recovery") && !seen.contains("TinSmelt"));
    sample(&mut lab, tin::SCRAP, "scrap", 0.03);
    sample(&mut lab, tin::LIME, "lime", 0.02);
    sample(&mut lab, tin::CHARCOAL, "fuel2", 0.03);
    run(
        &mut lab,
        Operation::SmeltTinSlag {
            slag: tin::SLAG.into(),
            scrap: "scrap".into(),
            lime: Some("lime".into()),
            fuel: "fuel2".into(),
            metal: tin::ROUGH.into(),
            residue: tin::WASTE_SLAG.into(),
            settings: smelt_settings(),
        },
    );
    run(
        &mut lab,
        Operation::RefineTin {
            crude: tin::CRUDE.into(),
            refined: tin::REFINED.into(),
            dross: tin::DROSS.into(),
            settings: TinRefineSettings {
                bath_k: 540.0,
                hold_s: 3600.0,
            },
        },
    );
    sample(&mut lab, tin::REFINED, "assay", 0.002);
    let r = run(
        &mut lab,
        Operation::AssayTin {
            sample: "assay".into(),
            instrument: tin::BALANCE.into(),
        },
    );
    let sno2 = r.measurements.last().unwrap().value;
    let r = lab
        .execute(Operation::CalculateTinFraction {
            balance: tin::BALANCE.into(),
            sno2_kg: sno2,
            sample_kg: 0.002,
        })
        .unwrap();
    let fraction = r.measurements.last().unwrap().value;
    assert!((0.99..1.0).contains(&fraction), "{fraction}");
    sample(&mut lab, tin::COPPER, "copper", 0.9);
    sample(&mut lab, tin::REFINED, "tin", 0.1);
    let r = run(
        &mut lab,
        Operation::CastBronze {
            copper: "copper".into(),
            tin: "tin".into(),
            bronze: tin::BRONZE.into(),
            skimmings: tin::SKIMMINGS.into(),
            settings: BronzeSettings {
                melt_k: 1423.15,
                hold_s: 1800.0,
            },
        },
    );
    let MetallurgyEvaluation::BronzeCast { result, .. } = evaluation(&r) else {
        panic!("{:?}", evaluation(&r));
    };
    assert_eq!(result.class.key(), "bronze.gunmetal");
    let tinning = Operation::DipTinplate {
        plate: tin::BLACK_PLATE.into(),
        pickle: tin::PICKLE.into(),
        tin: tin::REFINED.into(),
        tinplate: tin::TINPLATE.into(),
        liquor: tin::LIQUOR.into(),
        settings: TinplateSettings {
            bath_k: 560.0,
            hold_s: 1800.0,
        },
    };
    run(&mut lab, tinning);
    // The tin left in the pot stays where it was.
    for id in [tin::TINPLATE, tin::REFINED, tin::LIQUOR] {
        assert!(lab.state().lots.contains_key(id), "{id}");
    }
    let again = Lab::replay(&lab.record()).unwrap();
    assert_eq!(again.state(), lab.state());
}

#[test]
fn a_cold_tin_furnace_changes_nothing() {
    let mut lab = tin::tin_lab(22).unwrap();
    sample(&mut lab, tin::STREAM_TIN, "charge", 0.5);
    sample(&mut lab, tin::CHARCOAL, "fuel", 0.1);
    let before = lab.state().clone();
    assert!(
        lab.execute(Operation::SmeltTin {
            charge: "charge".into(),
            fuel: "fuel".into(),
            metal: tin::CRUDE.into(),
            slag: tin::SLAG.into(),
            settings: TinSmeltSettings {
                furnace_k: 1200.0,
                hold_s: 0.0,
            },
        })
        .is_err()
    );
    assert_eq!(&before, lab.state());
}

#[test]
fn cinnabar_is_roasted_assayed_and_turned_into_vermilion() {
    let mut lab = mercury::mercury_lab(23).unwrap();
    sample(&mut lab, mercury::RICH_ORE, "assay", 0.01);
    let r = run(
        &mut lab,
        Operation::AssayMercury {
            sample: "assay".into(),
            instrument: mercury::BALANCE.into(),
        },
    );
    assert!(warned(&r, PlayerNotice::MercuryVapourHazard));
    let hg = r.measurements.last().unwrap().value;
    let r = lab
        .execute(Operation::CalculateMercuryFraction {
            balance: mercury::BALANCE.into(),
            hg_kg: hg,
            sample_kg: 0.01,
        })
        .unwrap();
    let fraction = r.measurements.last().unwrap().value;
    assert!((fraction - 0.103).abs() < 0.002, "{fraction}");
    sample(&mut lab, mercury::RICH_ORE, "charge", 1.0);
    let r = run(
        &mut lab,
        Operation::RoastCinnabar {
            charge: "charge".into(),
            quicksilver: mercury::QUICKSILVER.into(),
            soot: mercury::SOOT.into(),
            residue: mercury::RESIDUE.into(),
            settings: MercuryRoastSettings {
                furnace_k: 973.15,
                condenser_k: 313.15,
                air_ratio: 1.3,
                hold_s: 3600.0,
            },
        },
    );
    assert!(warned(&r, PlayerNotice::MercuryVapourHazard));
    assert!(warned(&r, PlayerNotice::SulfurDioxideHazard));
    run(
        &mut lab,
        Operation::GrindEthiops {
            mercury: mercury::QUICKSILVER_STOCK.into(),
            sulfur: mercury::SULFUR.into(),
            ethiops: mercury::ETHIOPS.into(),
        },
    );
    run(
        &mut lab,
        Operation::SublimeVermilion {
            ethiops: mercury::ETHIOPS.into(),
            vermilion: mercury::VERMILION.into(),
            quicksilver: mercury::DISTILLED.into(),
            residue: mercury::RETORT_RESIDUE.into(),
            settings: SublimeSettings {
                retort_k: 873.15,
                hold_s: 4.0 * 3600.0,
            },
        },
    );
    assert!(lab.state().lots.contains_key(mercury::VERMILION));
    // Sulfur was in excess: no mercury distils over alone.
    assert!(!lab.state().lots.contains_key(mercury::DISTILLED));
    let again = Lab::replay(&lab.record()).unwrap();
    assert_eq!(again.state(), lab.state());
}
