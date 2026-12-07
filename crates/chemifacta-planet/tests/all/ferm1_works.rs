//! FERM1-2 planet-layer tests: the three fermentation works run from the
//! region's crop supply, with the conservation of every element, the markets
//! (ethanol, pressed yeast, the acetic acid of the wood distillery and the
//! vinegar works), the shipping inspection, the two location comparisons and
//! the save (docs/process/FERM1.md).
use crate::cpu_time::CpuTimer;
use crate::elec2d_works::{audits, item_kg, works_of};
use crate::hp1f_coal_ammonia::{Chains, coal_supplies, step, wettest};
use chemifacta_core::fermentation::{
    AceticMethod, AceticStrain, Strain,
    works::{DistillBase, DistillSetting, Saccharify, VinegarSetting},
};
use chemifacta_economy::{
    CROP_GRAIN, LedgerCategory, Ware,
    regional::{
        RegionalError,
        works::{self, FermState, FermWorksSettings, PreMethod, WorksKind, WorksRefusal},
    },
};
use chemifacta_planet::*;
use chemifacta_planet::{ResinComparison, ResinEstimate, ResinUnestimated};

fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

fn setup() -> (World, Chains) {
    let (mut world, chains) = coal_supplies();
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 800_000_000, "FERM1-2 test capital")
        .unwrap();
    (world, chains)
}

fn acid_mash() -> DistillSetting {
    DistillSetting {
        base: DistillBase::Grain,
        saccharify: Saccharify::Acid,
        strain: Strain::Brewing1,
    }
}

fn malt_mash() -> DistillSetting {
    DistillSetting {
        saccharify: Saccharify::Malt,
        ..acid_mash()
    }
}

fn tower() -> VinegarSetting {
    VinegarSetting {
        strain: AceticStrain::FastTower,
        method: AceticMethod::Tower,
    }
}

fn record_of(world: &World, id: u64) -> works::FermRecord {
    let w = works_of(world, 3, id);
    assert_eq!(w.reason, None, "{:?} {:?}", w.kind, w.reason);
    w.last.unwrap().ferm.unwrap()
}

fn best(study: &ResinComparison) -> ResinEstimate {
    study.sites[0].estimate.clone().expect("an estimate")
}

/// Grain bought in region 3 becomes spirit and pressed yeast in a distillery
/// (the works' acid), the spirit becomes vinegar, and all of it sells; every
/// day conserves, the acetic acid joins the wood distillery's market.
#[test]
fn grain_becomes_spirit_yeast_and_vinegar() {
    let (mut world, chains) = setup();
    let settings = FermWorksSettings::bundled().unwrap();
    let site = wettest(&world, 3).1;
    assert!(!world.economy().ware_market_started(Ware::Ethanol));
    world.set_crop_order(3, CROP_GRAIN, 4_000.0).unwrap();
    assert!(world.set_crop_order(3, CROP_GRAIN, -1.0).is_err());
    let still = world
        .build_ferm_works(
            3,
            WorksKind::AlcoholDistillery,
            site,
            2_000_000,
            FermState::distillery(acid_mash()),
        )
        .unwrap();
    let vinegar = world
        .build_ferm_works(
            3,
            WorksKind::VinegarWorks,
            site,
            settings.vinegar_works.size.min_grams_per_day,
            FermState::vinegar(tower()),
        )
        .unwrap();
    for ware in [Ware::Ethanol, Ware::PressedYeast, Ware::AceticAcid] {
        assert!(world.economy().ware_market_started(ware), "{ware:?}");
    }
    for _ in 0..12 {
        step(&mut world, &chains);
    }
    let r = record_of(&world, still);
    println!("distillery: {r:?}");
    assert!(r.feed_kg > 0.0 && r.strength > 0.15 && r.beer_ethanol_fraction > 0.0);
    assert!(item_kg(&world, 3, works::ETHANOL) > 0.0);
    assert!(item_kg(&world, 3, works::PRESSED_YEAST) > 0.0);
    let v = record_of(&world, vinegar);
    println!("vinegar: {v:?}");
    assert!(item_kg(&world, 3, works::ACETIC_ACID) > 0.0);
    audits(&world);
    for ware in [Ware::Ethanol, Ware::PressedYeast, Ware::AceticAcid] {
        world.quote_ware(3, ware).unwrap();
        world.sell_ware(3, ware).unwrap();
    }
    assert_eq!(item_kg(&world, 3, works::PRESSED_YEAST), 0.0);
    let e = world.quote_ware(3, Ware::PressedYeast).unwrap_err();
    assert!(refused(&e, WorksRefusal::NoPressedYeast), "{e:?}");
    audits(&world);
}

/// The pre-treatment works: malt for the malt method, dried starch, syrup.
#[test]
fn the_pre_treatment_works_make_malt_starch_and_syrup() {
    let (mut world, chains) = setup();
    let site = wettest(&world, 3).1;
    for crop in [
        chemifacta_economy::CROP_GRAIN,
        chemifacta_economy::CROP_ROOT,
        chemifacta_economy::CROP_TUBER,
    ] {
        world.set_crop_order(3, crop, 3_000.0).unwrap();
    }
    let kinds = [
        (PreMethod::Malting, works::MALT),
        (PreMethod::SugarPress, works::SUGAR_SYRUP),
        (PreMethod::StarchExtraction, works::DRIED_STARCH),
    ];
    let mut ids = Vec::new();
    for (method, _) in kinds {
        ids.push(
            world
                .build_ferm_works(
                    3,
                    WorksKind::StarchSugarWorks,
                    site,
                    1_000_000,
                    FermState::pre(method),
                )
                .unwrap(),
        );
    }
    for _ in 0..12 {
        step(&mut world, &chains);
    }
    for ((method, item), id) in kinds.iter().zip(&ids) {
        let r = record_of(&world, *id);
        println!("{method:?}: {r:?}");
        let kg = item_kg(&world, 3, item);
        assert!(kg > 0.0, "{method:?} made no {item}");
        println!("{method:?}: {kg:.1} kg of {item}");
    }
    audits(&world);
    // The malt method of the distillery takes the malt.
    let still = world
        .build_ferm_works(
            3,
            WorksKind::AlcoholDistillery,
            site,
            1_000_000,
            FermState::distillery(malt_mash()),
        )
        .unwrap();
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    let r = record_of(&world, still);
    assert!(r.used_kg.contains_key(works::MALT), "{r:?}");
    assert!(item_kg(&world, 3, works::ETHANOL) > 0.0);
    audits(&world);
}

/// Nothing to ship: the quotes of the three wares are refused with their own
/// reasons (the shipping inspection of wood spirit is tested at the regional
/// layer, where the lot can be put in the warehouse from outside).
#[test]
fn an_empty_warehouse_has_nothing_to_ship() {
    let (mut world, _) = setup();
    let site = wettest(&world, 3).1;
    world
        .build_ferm_works(
            3,
            WorksKind::AlcoholDistillery,
            site,
            2_000_000,
            FermState::distillery(acid_mash()),
        )
        .unwrap();
    for (ware, why) in [
        (Ware::Ethanol, WorksRefusal::NoEthanol),
        (Ware::AceticAcid, WorksRefusal::NoAceticAcid),
        (Ware::PressedYeast, WorksRefusal::NoPressedYeast),
    ] {
        let e = world.quote_ware(3, ware).unwrap_err();
        assert!(refused(&e, why), "{ware:?} {e:?}");
    }
}

/// The two comparisons: the distillery follows the grain of the city and its
/// coal; the vinegar works needs a distillery's spirit.
#[test]
fn the_ferm_comparisons_read_the_crop_and_the_spirit() {
    let (mut world, chains) = setup();
    let site = wettest(&world, 3).1;
    let study = world.compare_vinegar_sites(3).unwrap();
    assert_eq!(study.unestimated, Some(ResinUnestimated::NoSpiritSource));
    let study = world.compare_ethanol_sites(3).unwrap();
    println!("ethanol unestimated: {:?}", study.unestimated);
    for n in [2, 3] {
        let s = world.compare_ethanol_sites(n).unwrap();
        match s.sites.first().and_then(|x| x.estimate.clone()) {
            Some(e) => println!(
                "ethanol per t, region {n}: {:.0} ({:.0} kg/day) {:?}",
                e.total_cost_per_t, e.product_kg_per_day, e.costs
            ),
            None => println!("region {n}: {:?}", s.unestimated),
        }
    }
    let here = world.compare_ethanol_sites(3).unwrap();
    if here.unestimated.is_none() {
        let e = best(&here);
        for key in [
            "raw:grain",
            "wages",
            "upkeep",
            "capital",
            "transport:ethanol",
        ] {
            assert!(e.costs.contains_key(key), "{key} {:?}", e.costs);
        }
        assert!(e.total_cost_per_t.is_finite() && e.total_cost_per_t > 0.0);
    }
    world
        .build_ferm_works(
            3,
            WorksKind::AlcoholDistillery,
            site,
            2_000_000,
            FermState::distillery(acid_mash()),
        )
        .unwrap();
    step(&mut world, &chains);
    let v = world.compare_vinegar_sites(3).unwrap();
    if v.unestimated.is_none() {
        let e = best(&v);
        println!("acetic acid per t: {:.0} {:?}", e.total_cost_per_t, e.costs);
        assert!(
            e.costs.contains_key("raw:ethanol") && e.costs.contains_key("transport:acetic_acid")
        );
    } else {
        println!("vinegar unestimated: {:?}", v.unestimated);
    }
}

/// Saves load and replay identically (determinism, the round trip, the crop
/// order and the settings kept), and a day with the works running stays quick.
#[test]
fn ferm_works_save_load_and_replay_identically_and_stay_quick() {
    let (mut world, chains) = setup();
    let site = wettest(&world, 3).1;
    world.set_crop_order(3, CROP_GRAIN, 4_000.0).unwrap();
    for (kind, grams, state) in [
        (
            WorksKind::StarchSugarWorks,
            1_000_000,
            FermState::pre(PreMethod::Malting),
        ),
        (
            WorksKind::AlcoholDistillery,
            2_000_000,
            FermState::distillery(acid_mash()),
        ),
        (
            WorksKind::VinegarWorks,
            200_000,
            FermState::vinegar(tower()),
        ),
    ] {
        world.build_ferm_works(3, kind, site, grams, state).unwrap();
    }
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    let saved = world.save_json().unwrap();
    let mut copy = World::load_json(&saved).unwrap();
    assert!(copy.save_json().unwrap() == saved, "the round trip differs");
    let started = CpuTimer::start();
    for _ in 0..6 {
        step(&mut world, &chains);
        step(&mut copy, &chains);
    }
    let per_day = started.elapsed().as_secs_f64() / 12.0;
    println!("a day with the three fermentation works: {per_day:.3} s (debug build, two worlds)");
    assert!(world.save_json().unwrap() == copy.save_json().unwrap());
    assert!(
        copy.region(3)
            .unwrap()
            .industry()
            .works()
            .values()
            .filter(|w| w.kind.is_ferm())
            .count()
            == 3
    );
    audits(&copy);
    assert!(per_day < 5.0, "{per_day}");
}
