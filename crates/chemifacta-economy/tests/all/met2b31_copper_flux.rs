//! MET2b-3.1: the dry copper smelter's iron flux and roast air ratio. The
//! pyrites cinder of the player's own lead chamber can be the iron flux (as
//! for the lead blast furnace, MET3a-2.1); the roast's air ratio is the
//! works' setting; the slag calculation counts the iron the ore's pyrite
//! leaves in the calcine. The numbers recorded in docs/process/MET2b-3.md
//! section 11 come from `the_plateau_ore_with_the_cinder_and_with_the_ironstone`
//! and `a_stronger_roast_needs_less_iron_flux`.
use super::met2b3_copper_smelter::{Run, Supply, audits, full, prices, start, start_in, supply};
use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        copper_sulfide as cu,
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
    },
};
use chemifacta_economy::{
    LedgerRegion,
    regional::{
        FactoryDesign, FactorySize, LeadChamberPilotConditions,
        works::{IronFlux, RoastAir, WorksReason, WorksSettings, copper_reference},
    },
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_lab::sulfuric_acid::SulfurSource;

/// A cinder lot as the lead chamber keeps it: hematite with a share of unburnt pyrite.
fn cinder(kg: f64, pyrite_share: f64, e: &ElementTable) -> Lot {
    let mm = |f: &str| species_molar_mass_formula(f, e).unwrap();
    Lot::new(
        "material.pyrite_cinder",
        "test-cinder",
        vec![
            Component::Phase {
                species: Species::Hematite,
                mol: kg * (1.0 - pyrite_share) / mm("Fe2O3"),
            },
            Component::Chemical {
                record: "species.legacy_071".into(),
                formula: "FeS2".into(),
                phase: "s".into(),
                mol: kg * pyrite_share / mm("FeS2"),
            },
        ],
    )
}

/// The reference day at one fixed roast air ratio: the iron flux per kg of ore, or why not.
fn at_air(ore: &str, iron: &Lot, air: f64, e: &ElementTable) -> Result<f64, WorksReason> {
    let mut s = WorksSettings::bundled().unwrap().clone();
    s.copper_smelter.roast_air_ratios = vec![air];
    copper_reference(
        &cu::ore_lot(ore, 1.0, e).unwrap(),
        iron,
        &cu::silica_flux_lot(1.0, e).unwrap(),
        &cu::limestone_lot(1.0, e).unwrap(),
        &s,
    )
    .unwrap()
    .map(|r| r.iron_flux_kg)
}

/// The plateau's ore (chalcopyrite 20 %, pyrite 18 %, quartz gangue; the core's
/// `deposit` sample) with the region's ironstone of 60 % Fe2O3 (the model's
/// best case; the region's own is 35 %) cannot reach the printed slag at the
/// richest roasts; the cinder can (MET2b-3 section 10.4 item 5).
#[test]
fn the_plateau_ore_with_the_cinder_and_with_the_ironstone() {
    let e = ElementTable::builtin().unwrap();
    let ironstone = cu::iron_flux_lot(1.0, &e).unwrap();
    let ash = cinder(1.0, 0.03, &e);
    for air in [0.5, 0.4] {
        assert_eq!(
            at_air("deposit", &ironstone, air, &e),
            Err(WorksReason::FluxOutOfReach),
            "ironstone at {air}"
        );
    }
    let a = at_air("deposit", &ash, 0.5, &e).unwrap();
    let b = at_air("deposit", &ash, 0.6, &e).unwrap();
    assert!(a > 0.4 && b > 0.3 && b < a, "{a} {b}");
    // Past 0.6 the slag leaves the printed ranges again, and past 0.8 the matte
    // leaves its validity range.
    assert_eq!(
        at_air("deposit", &ash, 0.7, &e),
        Err(WorksReason::FluxOutOfReach)
    );
    assert_eq!(
        at_air("deposit", &ash, 0.9, &e),
        Err(WorksReason::FurnaceOutOfRange)
    );
}

/// The iron of the ore's pyrite is in the calcine the plan reads: the stronger
/// the roast, the less iron flux the slag needs (the pyritic sample, with the
/// cinder: 0.65 kg per kg of ore at 0.5, 0.14 at 0.8), but never none (the matte
/// would leave its range above 0.8).
#[test]
fn a_stronger_roast_needs_less_iron_flux() {
    let e = ElementTable::builtin().unwrap();
    let ash = cinder(1.0, 0.03, &e);
    let mut last = f64::INFINITY;
    for air in [0.5, 0.6, 0.7, 0.8] {
        let iron = at_air("pyritic", &ash, air, &e).unwrap();
        assert!(iron < last, "air {air}: {iron} not under {last}");
        last = iron;
    }
    assert!(last > 0.0 && last < 0.25, "{last}");
}

/// A smelter and a pyrite-fired lead chamber that keeps its cinder (the chamber's
/// pyrite from the merchants), run until the depot holds `grams` of cinder.
fn with_cinder(grams: u64) -> Run {
    // A coal and iron hills region (the only kind with pyrite).
    let mut config = chemifacta_world::GenerationConfig::bundled().unwrap();
    config.kind = chemifacta_world::RegionKind::CoalIronHills;
    let mut region = chemifacta_world::Region::generate_with(0x4348454d, &config).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    let mut run = start_in(region, 10.0, &full());
    let topology = PublicScenario::build(&run.region, run.region.knowledge()).unwrap();
    let city = run.region.truth().cities()[0].position;
    let candidate = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    let chamber = run
        .runtime
        .build_design_in(
            &mut run.region,
            candidate,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                source: SulfurSource::Pyrite,
                ..LeadChamberPilotConditions::default()
            }),
            FactorySize::Pilot,
            0.1,
            None,
            Some(prices()),
            &mut run.economy,
            LedgerRegion::HOME,
        )
        .unwrap();
    run.runtime.set_keep_cinder(chamber, true).unwrap();
    for _ in 0..40 {
        run.runtime
            .advance_day(&mut run.region, &mut run.economy)
            .unwrap();
        if run.runtime.cinder_grams().unwrap() >= grams {
            return run;
        }
    }
    panic!("the chamber kept too little cinder");
}

#[test]
fn the_smelter_charges_the_kept_cinder_as_its_iron_flux_and_balances() {
    let mut run = with_cinder(60_000);
    // A fresh day's supply of everything but the iron ore.
    supply(
        &mut run.runtime,
        "cinder-day",
        200.0,
        &Supply {
            ore: 1.0,
            sand: true,
            coal: true,
        },
    );
    run.runtime
        .set_copper_smelter_flux(run.id, IronFlux::Cinder, RoastAir::Richest)
        .unwrap();
    let held = run.runtime.cinder_micrograms().unwrap();
    run.runtime
        .advance_day(&mut run.region, &mut run.economy)
        .unwrap();
    audits(&run.runtime, &run.region, "cinder day");
    let w = &run.runtime.works()[&run.id];
    assert!(w.reason.is_none(), "{:?}", w.reason);
    let rec = w.last.as_ref().unwrap().copper_smelter.clone().unwrap();
    assert_eq!(rec.iron_flux_kind, IronFlux::Cinder);
    assert!(rec.iron_flux_kg > 0.0 && rec.blister_kg > 0.0, "{rec:?}");
    assert!(rec.slag_checks.iter().all(|c| c.within), "{rec:?}");
    // The works took what it charged from the kept cinder (the chamber went
    // on adding its own that day).
    let charged = (rec.iron_flux_kg * 1e9) as u128;
    assert!(held >= charged, "held {held}, charged {charged}");
}

#[test]
fn the_roast_air_ratio_is_the_works_setting() {
    let mut run = start(10.0, &full());
    // Richest: the first of the list the slag allows.
    run.runtime
        .advance_day(&mut run.region, &mut run.economy)
        .unwrap();
    let rich = run.runtime.works()[&run.id]
        .last
        .as_ref()
        .unwrap()
        .copper_smelter
        .clone()
        .unwrap();
    // A fixed ratio is the ratio the day roasts at (or the day does not smelt).
    run.runtime
        .set_copper_smelter_flux(run.id, IronFlux::IronOre, RoastAir::Fixed(0.3))
        .unwrap();
    supply(&mut run.runtime, "fixed", 200.0, &full());
    run.runtime
        .advance_day(&mut run.region, &mut run.economy)
        .unwrap();
    let w = &run.runtime.works()[&run.id];
    match w.reason {
        None => {
            let rec = w.last.as_ref().unwrap().copper_smelter.clone().unwrap();
            assert_eq!(rec.roast_air_ratio, 0.3);
            assert!(rec.slag_checks.iter().all(|c| c.within));
        }
        Some(r) => assert!(
            matches!(
                r,
                WorksReason::FluxOutOfReach | WorksReason::FurnaceOutOfRange
            ),
            "{r:?}"
        ),
    }
    assert!(rich.roast_air_ratio > 0.0);
    // The default flux writes nothing into a day's record (old saves stay byte-equal).
    assert!(
        !serde_json::to_string(&rich)
            .unwrap()
            .contains("iron_flux_kind")
    );
    audits(&run.runtime, &run.region, "fixed air");
    // Out of the roast's validity range, or not a number: refused; so is a
    // works that is not a copper smelter.
    for bad in [-0.1, 1.6, f64::NAN, f64::INFINITY] {
        assert!(
            run.runtime
                .set_copper_smelter_flux(run.id, IronFlux::IronOre, RoastAir::Fixed(bad))
                .is_err(),
            "{bad}"
        );
    }
    assert!(
        run.runtime
            .set_copper_smelter_flux(9999, IronFlux::IronOre, RoastAir::Richest)
            .is_err()
    );
}

#[test]
fn the_flux_settings_survive_a_save_and_old_states_stay_as_they_were() {
    let mut run = start(10.0, &full());
    let before = serde_json::to_string(run.runtime.works().get(&run.id).unwrap()).unwrap();
    // The defaults write nothing new.
    assert!(
        !before.contains("iron_flux") && !before.contains("roast_air"),
        "{before}"
    );
    run.runtime
        .set_copper_smelter_flux(run.id, IronFlux::Cinder, RoastAir::Fixed(0.4))
        .unwrap();
    let after = serde_json::to_string(run.runtime.works().get(&run.id).unwrap()).unwrap();
    assert!(
        after.contains("cinder") && after.contains("fixed"),
        "{after}"
    );
    run.runtime
        .set_copper_smelter_flux(run.id, IronFlux::IronOre, RoastAir::Richest)
        .unwrap();
    assert_eq!(
        serde_json::to_string(run.runtime.works().get(&run.id).unwrap()).unwrap(),
        before
    );
}

#[test]
fn the_cinder_smelter_days_repeat_exactly() {
    let run = || {
        let mut run = with_cinder(60_000);
        run.runtime
            .set_copper_smelter_flux(run.id, IronFlux::Cinder, RoastAir::Richest)
            .unwrap();
        for tag in ["a", "b"] {
            supply(&mut run.runtime, tag, 200.0, &full());
            run.runtime
                .advance_day(&mut run.region, &mut run.economy)
                .unwrap();
        }
        audits(&run.runtime, &run.region, "cinder days");
        format!("{:?}", run.runtime.works()[&run.id].last)
    };
    assert_eq!(run(), run());
}
