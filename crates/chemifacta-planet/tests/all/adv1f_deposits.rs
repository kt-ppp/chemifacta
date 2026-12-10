//! ADV1f-1: the manganese ore of the coal-and-iron hills and the nickel sulfide ore of the arid
//! plateau: appended after the older deposits (which keep their numbers; the ELEC4d bauxite
//! follows the manganese ore in region 3), on their host rock, as whole-ore lots that conserve
//! mass, and the mined manganese ore packs a dry cell. A planet saved before them still loads.
//! The mined ore and a field sample of either deposit go onto the bench and are used there
//! (ADV1f-2).

use chemifacta_core::{
    electro::leclanche::{DryCell, lots},
    element::ElementTable,
};
use chemifacta_economy::regional::mine::{lot_supported, lots_only, mining_method, ore_lot};
use chemifacta_lab::{Operation, leclanche, nickel};
use chemifacta_planet::*;
use chemifacta_world::{Grams, Mineral, SurveyTarget, WaterLiters};

#[test]
fn the_two_new_deposits_keep_their_numbers_and_make_whole_ore_lots() {
    let config = PlanetConfig::bundled().unwrap();
    let e = ElementTable::builtin().unwrap();
    for seed in [1, 12, 0x4348_454d, u64::MAX] {
        for (number, mineral, nth, count, grade) in [
            (3, Mineral::Pyrolusite, 7, 9, 600_000..=800_000),
            (6, Mineral::Millerite, 5, 5, 30_000..=80_000),
        ] {
            let mut region = config.generate_region(seed, number).unwrap();
            assert_eq!(region, config.generate_region(seed, number).unwrap());
            let deposits = region.truth().deposits();
            assert_eq!(deposits.len(), count);
            let d = &deposits[nth - 1];
            assert_eq!((d.id.0, d.mineral), (nth as u64, mineral));
            assert!(deposits[..nth - 1].iter().all(|d| d.mineral != mineral));
            let ppm = u64::from(d.grade_ppm().unwrap());
            assert!(grade.contains(&ppm), "{ppm}");
            let id = d.id;
            assert!(lot_supported(mineral) && lots_only(mineral));
            assert!(mining_method(mineral).is_some());
            let ore = region.extract_ore(id, Grams(1_000_000)).unwrap();
            let lot = ore_lot(&region, id, mineral, &ore).unwrap();
            lot.validate(&e).unwrap();
            assert!((lot.mass_kg(&e).unwrap() - 1000.0).abs() < 0.5);
            assert!(region.conservation_audit().unwrap().is_balanced());
        }
    }
}

#[test]
fn a_mined_manganese_ore_packs_a_dry_cell() {
    let config = PlanetConfig::bundled().unwrap();
    let e = ElementTable::builtin().unwrap();
    let mut region = config.generate_region(12, 3).unwrap();
    let id = region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Pyrolusite)
        .unwrap()
        .id;
    let ore = region.extract_ore(id, Grams(400)).unwrap();
    let ore = ore_lot(&region, id, Mineral::Pyrolusite, &ore).unwrap();
    let liquid = lots::prepare_liquor(
        &[
            lots::water(0.2, &e).unwrap(),
            lots::sal_ammoniac(0.05, &e).unwrap(),
        ],
        &e,
    )
    .unwrap();
    let cell = DryCell::new(
        &lots::zinc_can(0.2, &e).unwrap(),
        &ore,
        &lots::carbon(0.08, &e).unwrap(),
        &liquid,
        293.15,
        &e,
    )
    .unwrap();
    let v = cell.voltage(None, 293.15, &e).unwrap();
    assert!(v.terminal_v > 1.4);
    assert!(cell.iron_share > 0.0);
}

#[test]
fn a_planet_whose_slots_predate_the_new_ores_still_validates() {
    let mut config = PlanetConfig::bundled().unwrap();
    let has = |c: &PlanetConfig, r: ResourceKind| c.slots.iter().any(|s| s.resources.contains(&r));
    assert!(has(&config, ResourceKind::ManganeseOre) && has(&config, ResourceKind::NickelOre));
    // A save of the release before the feldspar ore (GEO1d-4).
    for slot in &mut config.slots {
        slot.resources.retain(|r| *r != ResourceKind::FeldsparOre);
    }
    config.validate().unwrap();
    // A save of the release before the silver ore (MET6).
    for slot in &mut config.slots {
        slot.resources.retain(|r| *r != ResourceKind::SilverOre);
    }
    config.validate().unwrap();
    // A save of the release before the tin ore and cinnabar (MET5).
    for slot in &mut config.slots {
        slot.resources
            .retain(|r| !matches!(r, ResourceKind::TinOre | ResourceKind::MercuryOre));
    }
    config.validate().unwrap();
    // A save of the release before the zinc blende (MET4).
    for slot in &mut config.slots {
        slot.resources.retain(|r| *r != ResourceKind::ZincOre);
    }
    config.validate().unwrap();
    // A save of the release with these two ores but before the bauxite (ELEC4d).
    for slot in &mut config.slots {
        slot.resources.retain(|r| *r != ResourceKind::AluminiumOre);
    }
    config.validate().unwrap();
    // A save from before these two ores as well.
    for slot in &mut config.slots {
        slot.resources
            .retain(|r| !matches!(r, ResourceKind::ManganeseOre | ResourceKind::NickelOre));
    }
    config.validate().unwrap();
}

#[test]
fn mined_ore_and_field_samples_are_used_on_the_benches() {
    let config = PlanetConfig::bundled().unwrap();
    let e = ElementTable::builtin().unwrap();
    for (number, mineral, material) in [
        (3, Mineral::Pyrolusite, "material.manganese_ore"),
        (6, Mineral::Millerite, "material.nickel_sulfide_ore"),
    ] {
        let mut region = config.generate_region(12, number).unwrap();
        let deposit = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.mineral == mineral)
            .unwrap()
            .clone();
        assert_eq!(
            region.surface_target(deposit.position).unwrap(),
            SurveyTarget::Deposit(deposit.id)
        );
        let sample = region
            .sample_surface(deposit.position, Grams(1000), WaterLiters(1))
            .unwrap()
            .lot(&region)
            .unwrap();
        let mined = region.extract_ore(deposit.id, Grams(1000)).unwrap();
        let mined = ore_lot(&region, deposit.id, mineral, &mined).unwrap();
        for ore in [sample, mined] {
            assert_eq!(ore.material, material);
            ore.validate(&e).unwrap();
            assert!((ore.mass_kg(&e).unwrap() - 1.0).abs() < 0.01);
            let mass_kg = 0.5 * ore.mass_kg(&e).unwrap();
            if mineral == Mineral::Pyrolusite {
                let mut lab = leclanche::leclanche_lab(1).unwrap();
                lab.execute(Operation::ReceiveLot {
                    to: "mine".into(),
                    lot: ore,
                })
                .unwrap();
                lab.execute(Operation::AssayManganeseOre {
                    lot: "mine".into(),
                    sample_kg: 0.01,
                })
                .unwrap();
                lab.execute(Operation::PrepareDryCellElectrolyte {
                    parts: vec![
                        (leclanche::WATER.into(), 0.2),
                        (leclanche::SAL_AMMONIAC_STOCK.into(), 0.05),
                    ],
                    into: "liquid".into(),
                })
                .unwrap();
                lab.execute(Operation::AssembleDryCell {
                    id: "cell".into(),
                    zinc: (leclanche::ZINC_STOCK.into(), 0.2),
                    ore: ("mine".into(), 0.4),
                    carbon: (leclanche::CARBON_STOCK.into(), 0.08),
                    electrolyte: ("liquid".into(), 0.25),
                })
                .unwrap();
            } else {
                let mut lab = nickel::nickel_lab(1).unwrap();
                lab.execute(Operation::ReceiveLot {
                    to: "mine".into(),
                    lot: ore,
                })
                .unwrap();
                lab.execute(Operation::AssayNickelSample {
                    lot: "mine".into(),
                    sample_kg: 0.01,
                })
                .unwrap();
                lab.execute(Operation::RoastNickelOre {
                    lot: "mine".into(),
                    mass_kg: 0.9 * mass_kg,
                    temperature_k: 900.0,
                    air_ratio: 0.7,
                    hold_s: 3600.0,
                    into: "calcine".into(),
                })
                .unwrap();
            }
        }
        assert!(region.conservation_audit().unwrap().is_balanced());
    }
}

/// FIX9: the mined manganese and nickel ores can be freighted to the central laboratory's
/// warehouse (region 1), where the dry-cell and nickel benches take ore from; before FIX9 they
/// had no cargo, so the ore of regions 3 and 6 never left its region.
#[test]
fn the_two_ores_are_cargo_that_the_laboratory_receives() {
    use chemifacta_economy::regional::lot_cargo;
    for (material, cargo) in [
        ("material.manganese_ore", "manganese_ore"),
        ("material.nickel_sulfide_ore", "nickel_sulfide_ore"),
    ] {
        assert_eq!(lot_cargo(material), Some(cargo));
        // Carried as the other bulk ores (the coal's rules), a cargo the route catalogue knows.
        assert_eq!(physical_cargo(cargo), "coal");
    }
}
