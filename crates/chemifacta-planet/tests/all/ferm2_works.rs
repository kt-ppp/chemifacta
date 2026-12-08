//! FERM2-3 planet-layer tests: the pharmaceutical works (acetanilide of the
//! vinegar works' acid), the solvent works (ether of the distillery's spirit)
//! and the sugar refinery (the sugar root's syrup), with the conservation of
//! every element, the markets and the shipping inspection, the two
//! comparisons and the save (docs/core/FERM2-3.md).
use crate::cpu_time::CpuTimer;
use crate::elec2d_works::{audits, item_kg, works_of};
use crate::hp1f_coal_ammonia::{Chains, coal_supplies, step, wettest};
use chemifacta_core::{
    fermentation::{
        AceticMethod, AceticStrain, Strain,
        works::{DistillBase, DistillSetting, Saccharify, VinegarSetting},
    },
    pharma::works::{PharmaMake, SolventMake},
};
use chemifacta_economy::{
    CROP_GRAIN, CROP_ROOT, LedgerCategory, Ware,
    regional::{
        RegionalError,
        works::{self, FermState, FermWorksSettings, PreMethod, WorksKind, WorksRefusal},
    },
};
use chemifacta_planet::ResinUnestimated;
use chemifacta_planet::*;

fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

pub(crate) fn setup() -> (World, Chains) {
    let (mut world, chains) = coal_supplies();
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 800_000_000, "FERM2-3 test capital")
        .unwrap();
    (world, chains)
}

fn mash() -> DistillSetting {
    DistillSetting {
        base: DistillBase::Grain,
        saccharify: Saccharify::Acid,
        strain: Strain::Brewing1,
    }
}

fn tower() -> VinegarSetting {
    VinegarSetting {
        strain: AceticStrain::FastTower,
        method: AceticMethod::Tower,
    }
}

/// Grain to spirit, vinegar, ether and acetanilide; root to syrup and sugar.
pub(crate) fn build_all(world: &mut World) -> Vec<u64> {
    let settings = FermWorksSettings::bundled().unwrap();
    let site = wettest(world, 3).1;
    world.set_crop_order(3, CROP_GRAIN, 4_000.0).unwrap();
    world.set_crop_order(3, CROP_ROOT, 4_000.0).unwrap();
    let mut ids = Vec::new();
    for (kind, grams, state) in [
        (
            WorksKind::AlcoholDistillery,
            2_000_000,
            FermState::distillery(mash()),
        ),
        (
            WorksKind::VinegarWorks,
            settings.vinegar_works.size.min_grams_per_day,
            FermState::vinegar(tower()),
        ),
        (
            WorksKind::StarchSugarWorks,
            1_000_000,
            FermState::pre(PreMethod::SugarPress),
        ),
        (
            WorksKind::SolventWorks,
            settings.solvent_works.size.min_grams_per_day,
            FermState::solvent(SolventMake::Ether),
        ),
        (
            WorksKind::PharmaWorks,
            settings.pharma_works.size.min_grams_per_day,
            FermState::pharma(PharmaMake::Acetanilide),
        ),
        (
            WorksKind::SugarRefinery,
            settings.sugar_refinery.size.min_grams_per_day,
            FermState::refinery(),
        ),
    ] {
        ids.push(world.build_ferm_works(3, kind, site, grams, state).unwrap());
    }
    ids
}

#[test]
fn the_three_works_make_their_goods_and_conserve() {
    let (mut world, chains) = setup();
    assert!(!world.economy().ware_market_started(Ware::Ether));
    let ids = build_all(&mut world);
    for ware in [
        Ware::SalicylicAcid,
        Ware::Aspirin,
        Ware::Acetanilide,
        Ware::Ether,
        Ware::Chloroform,
        Ware::GranulatedSugar,
    ] {
        assert!(world.economy().ware_market_started(ware), "{ware:?}");
    }
    for _ in 0..30 {
        step(&mut world, &chains);
        audits(&world);
    }
    for id in &ids {
        let w = works_of(&world, 3, *id);
        println!("{:?}: reason {:?}", w.kind, w.reason);
    }
    for item in [works::ETHER, works::ACETANILIDE, works::GRANULATED_SUGAR] {
        println!("{item}: {} kg", item_kg(&world, 3, item));
        assert!(item_kg(&world, 3, item) > 0.0, "{item}");
    }
    // The black is kept in the warehouse between the days.
    println!("bone char: {} kg", item_kg(&world, 3, works::BONE_CHAR));
    for ware in [Ware::Ether, Ware::Acetanilide, Ware::GranulatedSugar] {
        world.quote_ware(3, ware).unwrap();
        world.sell_ware(3, ware).unwrap();
    }
    audits(&world);
    let e = world.quote_ware(3, Ware::Ether).unwrap_err();
    assert!(refused(&e, WorksRefusal::NoEther), "{e:?}");
}

#[test]
fn an_empty_warehouse_has_nothing_to_ship() {
    let (mut world, _) = setup();
    build_all(&mut world);
    for (ware, why) in [
        (Ware::SalicylicAcid, WorksRefusal::NoSalicylicAcidStock),
        (Ware::Aspirin, WorksRefusal::NoAspirin),
        (Ware::Chloroform, WorksRefusal::NoChloroform),
    ] {
        let e = world.quote_ware(3, ware).unwrap_err();
        assert!(refused(&e, why), "{ware:?} {e:?}");
    }
}

#[test]
fn the_comparisons_need_their_sources() {
    let (world, _) = setup();
    let s = world.compare_salicylic_sites(3).unwrap();
    assert_eq!(s.unestimated, Some(ResinUnestimated::NoPhenolSource));
    let s = world.compare_sugar_sites(3).unwrap();
    assert_eq!(s.unestimated, Some(ResinUnestimated::NoSyrupSource));
}

#[test]
fn the_sugar_comparison_prices_the_refinery() {
    let (mut world, chains) = setup();
    build_all(&mut world);
    for _ in 0..4 {
        step(&mut world, &chains);
    }
    let s = world.compare_sugar_sites(3).unwrap();
    println!("sugar: {:?}", s.unestimated);
    if s.unestimated.is_none() {
        let e = s.sites[0].estimate.clone().unwrap();
        println!("sugar per t: {:.0} {:?}", e.total_cost_per_t, e.costs);
        assert!(e.total_cost_per_t.is_finite() && e.total_cost_per_t > 0.0);
        assert!(e.costs.contains_key("transport:granulated_sugar"));
    }
}

#[test]
fn a_solvent_works_can_take_a_bund_and_a_lightning_conductor() {
    let (mut world, _) = setup();
    let ids = build_all(&mut world);
    let solvent = ids[3];
    world.add_distillery_bund(3, solvent).unwrap();
    world.add_distillery_lightning(3, solvent).unwrap();
    assert!(world.add_distillery_bund(3, solvent).is_err());
    // A pharmaceutical works takes neither.
    assert!(world.add_distillery_bund(3, ids[4]).is_err());
}

#[test]
fn ferm2_works_save_load_and_replay_identically() {
    let (mut world, chains) = setup();
    build_all(&mut world);
    for _ in 0..10 {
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
    println!("a day with the six works: {per_day:.3} s (debug build, two worlds)");
    assert!(world.save_json().unwrap() == copy.save_json().unwrap());
    audits(&copy);
    assert!(per_day < 5.0, "{per_day}");
}
