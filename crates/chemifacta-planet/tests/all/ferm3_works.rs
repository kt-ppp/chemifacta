//! FERM3 planet-layer tests: the glue works (hide pieces and bones) and the
//! preserving works (salted meat, salted and pickled roots), their supplies,
//! the four markets with their shipping inspection, the conservation of every
//! element, and the save (docs/core/FERM3.md).
use crate::elec2d_works::{audits, item_kg, works_of};
use crate::hp1f_coal_ammonia::{Chains, coal_supplies, step, wettest};
use chemifacta_core::{
    fermentation::{
        AceticMethod, AceticStrain, Strain,
        works::{DistillBase, DistillSetting, Saccharify, VinegarSetting},
    },
    provisions::works::{
        GlueRaw, GlueSetting, GlueTarget, PreserveFood, PreserveMethod, PreserveSetting,
    },
};
use chemifacta_economy::{
    CROP_GRAIN, CROP_TUBER, LedgerCategory, SUPPLY_BONE, SUPPLY_HIDE, SUPPLY_MEAT, Ware,
    regional::{
        RegionalError,
        works::{self, FermState, PreMethod, WorksKind, WorksRefusal},
    },
};
use chemifacta_planet::*;

const WARES: [Ware; 4] = [
    Ware::AnimalGlue,
    Ware::EdibleGelatin,
    Ware::Starch,
    Ware::PreservedFood,
];

fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

fn setup() -> (World, Chains) {
    let (mut world, chains) = coal_supplies();
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 800_000_000, "FERM3 test capital")
        .unwrap();
    (world, chains)
}

fn glue(raw: GlueRaw, target: GlueTarget) -> FermState {
    FermState::glue(GlueSetting { raw, target })
}

fn preserving(food: PreserveFood, method: PreserveMethod) -> FermState {
    FermState::preserving(PreserveSetting { food, method })
}

fn build(world: &mut World, kind: WorksKind, grams: u64, state: FermState) -> u64 {
    let site = wettest(world, 3).1;
    world.build_ferm_works(3, kind, site, grams, state).unwrap()
}

/// Where the fertilizer market is open the farmers' bone meal may take every
/// bone of the region, so the bone works' stock is delivered by hand.
fn deliver_bones(world: &mut World, kg: f64) {
    world
        .with_region(3, |_, industry, _| {
            industry.receive_animal(SUPPLY_BONE, (kg * 1e9) as u128)?;
            Ok(())
        })
        .unwrap();
}

/// Both glue stocks, salted meat, salted roots and tuber starch.
fn build_all(world: &mut World) -> Vec<u64> {
    world.set_animal_order(3, SUPPLY_HIDE, 400.0).unwrap();
    world.set_animal_order(3, SUPPLY_BONE, 400.0).unwrap();
    world.set_animal_order(3, SUPPLY_MEAT, 400.0).unwrap();
    world.set_crop_order(3, CROP_TUBER, 2_000.0).unwrap();
    vec![
        build(
            world,
            WorksKind::GlueWorks,
            200_000,
            glue(GlueRaw::Hide, GlueTarget::Gelatin),
        ),
        build(
            world,
            WorksKind::GlueWorks,
            200_000,
            glue(GlueRaw::Bone, GlueTarget::Glue),
        ),
        build(
            world,
            WorksKind::PreservingWorks,
            200_000,
            preserving(PreserveFood::Meat, PreserveMethod::Salt),
        ),
        build(
            world,
            WorksKind::PreservingWorks,
            200_000,
            preserving(PreserveFood::Tuber, PreserveMethod::Salt),
        ),
        build(
            world,
            WorksKind::StarchSugarWorks,
            1_000_000,
            FermState::pre(PreMethod::StarchExtraction),
        ),
    ]
}

#[test]
fn the_works_make_their_goods_sell_them_and_conserve() {
    let (mut world, chains) = setup();
    for ware in WARES {
        assert!(!world.economy().ware_market_started(ware), "{ware:?}");
    }
    let ids = build_all(&mut world);
    for ware in WARES {
        assert!(world.economy().ware_market_started(ware), "{ware:?}");
    }
    for _ in 0..30 {
        deliver_bones(&mut world, 200.0);
        step(&mut world, &chains);
        audits(&world);
    }
    for id in &ids {
        let w = works_of(&world, 3, *id);
        assert!(w.reason.is_none(), "{:?}: {:?}", w.kind, w.reason);
    }
    for item in [
        works::ANIMAL_GLUE,
        works::EDIBLE_GELATIN,
        works::DRIED_STARCH,
        works::PRESERVED_FOOD,
    ] {
        assert!(item_kg(&world, 3, item) > 0.0, "{item}");
    }
    for ware in WARES {
        assert!(world.quote_ware(3, ware).unwrap().amount > 0, "{ware:?}");
        world.sell_ware(3, ware).unwrap();
    }
    audits(&world);
    for (ware, why) in [
        (Ware::AnimalGlue, WorksRefusal::NoAnimalGlue),
        (Ware::EdibleGelatin, WorksRefusal::NoEdibleGelatin),
        (Ware::Starch, WorksRefusal::NoStarchStock),
        (Ware::PreservedFood, WorksRefusal::NoPreservedFood),
    ] {
        let e = world.quote_ware(3, ware).unwrap_err();
        assert!(refused(&e, why), "{ware:?}: {e:?}");
    }
}

#[test]
fn roots_are_pickled_in_the_vinegar_works_acid() {
    let (mut world, chains) = setup();
    world.set_crop_order(3, CROP_GRAIN, 4_000.0).unwrap();
    world.set_crop_order(3, CROP_TUBER, 400.0).unwrap();
    build(
        &mut world,
        WorksKind::AlcoholDistillery,
        2_000_000,
        FermState::distillery(DistillSetting {
            base: DistillBase::Grain,
            saccharify: Saccharify::Acid,
            strain: Strain::Brewing1,
        }),
    );
    build(
        &mut world,
        WorksKind::VinegarWorks,
        400_000,
        FermState::vinegar(VinegarSetting {
            strain: AceticStrain::FastTower,
            method: AceticMethod::Tower,
        }),
    );
    let id = build(
        &mut world,
        WorksKind::PreservingWorks,
        100_000,
        preserving(PreserveFood::Tuber, PreserveMethod::Vinegar),
    );
    for _ in 0..30 {
        step(&mut world, &chains);
        audits(&world);
    }
    assert!(works_of(&world, 3, id).reason.is_none());
    assert!(item_kg(&world, 3, works::PRESERVED_FOOD) > 0.0);
    world.sell_ware(3, Ware::PreservedFood).unwrap();
    audits(&world);
}

#[test]
fn settings_that_do_not_suit_the_works_are_refused() {
    let (mut world, _) = setup();
    let site = wettest(&world, 3).1;
    for (kind, state) in [
        (
            WorksKind::PreservingWorks,
            preserving(PreserveFood::Meat, PreserveMethod::Vinegar),
        ),
        (
            WorksKind::GlueWorks,
            preserving(PreserveFood::Meat, PreserveMethod::Salt),
        ),
        (
            WorksKind::SugarRefinery,
            glue(GlueRaw::Hide, GlueTarget::Glue),
        ),
        (WorksKind::GlueWorks, FermState::refinery()),
    ] {
        let e = world
            .build_ferm_works(3, kind, site, 1_000_000, state)
            .unwrap_err();
        assert!(refused(&e, WorksRefusal::InvalidFermWorks), "{e:?}");
    }
    assert!(world.set_animal_order(3, "feathers", 1.0).is_err());
}

#[test]
fn ferm3_works_save_load_and_replay_identically() {
    let (mut world, chains) = setup();
    build_all(&mut world);
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let save = world.save_json().unwrap();
    let mut loaded = World::load_json(&save).unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
        step(&mut loaded, &chains);
    }
    assert_eq!(world.save_json().unwrap(), loaded.save_json().unwrap());
}
