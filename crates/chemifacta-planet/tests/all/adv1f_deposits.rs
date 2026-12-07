//! ADV1f-1: the manganese ore of the coal-and-iron hills and the nickel sulfide ore of the arid
//! plateau: appended after the older deposits (which keep their numbers; the ELEC4d bauxite
//! follows the manganese ore in region 3), on their host rock, as whole-ore lots that conserve
//! mass, and the mined manganese ore packs a dry cell. A planet saved before them still loads.

use chemifacta_core::{
    electro::leclanche::{DryCell, lots},
    element::ElementTable,
};
use chemifacta_economy::regional::mine::{lot_supported, lots_only, mining_method, ore_lot};
use chemifacta_planet::*;
use chemifacta_world::{Grams, Mineral};

#[test]
fn the_two_new_deposits_keep_their_numbers_and_make_whole_ore_lots() {
    let config = PlanetConfig::bundled().unwrap();
    let e = ElementTable::builtin().unwrap();
    for seed in [1, 12, 0x4348_454d, u64::MAX] {
        for (number, mineral, nth, count, grade) in [
            (3, Mineral::Pyrolusite, 7, 8, 600_000..=800_000),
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
