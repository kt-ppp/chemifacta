//! ACID2e planet-layer tests: refinery safeguards, powder magazine inter-region
//! shipping, mine blasting productivity, and planet conservation audit.

use crate::elec2d_works::{audits, step, wet_site, works_of};
use crate::hp1f_coal_ammonia::{coal_supplies, step as coal_step};
use crate::pet1d_refinery::{refinery_input, refinery_world};
use chemifacta_economy::regional::{
    ShipmentSource,
    works::{
        self, CrudeSource, ExplosiveChoice, ExplosiveKind, ExplosivesSettings, MagazineInput,
        MagazineSize,
    },
};
use chemifacta_planet::*;
use chemifacta_world::Position;

fn far_road_land(world: &World, n: RegionNumber) -> Position {
    let state = world.region(n).unwrap();
    let region = state.region();
    let city = region.truth().cities()[0].position;
    let grid = state.industry().environment().world_grid().unwrap();
    let mut haul = state.industry().haul(region).unwrap();
    for dz in (-40_i32..=40).step_by(2) {
        for dx in (-40_i32..=40).step_by(2) {
            let p = Position {
                x_m: (city.x_m as i64 + dx as i64 * 250).max(0) as u32,
                z_m: (city.z_m as i64 + dz as i64 * 250).max(0) as u32,
            };
            let dx_m = i64::from(p.x_m) - i64::from(city.x_m);
            let dz_m = i64::from(p.z_m) - i64::from(city.z_m);
            if dx_m * dx_m + dz_m * dz_m >= 1600_i64.pow(2)
                && grid.land_cell_at(p).is_some()
                && haul.per_kg(region, p, city).ok().flatten().is_some()
            {
                return p;
            }
        }
    }
    // Fallback: any land >= 1,600 m from city.
    for dz in (-40_i32..=40).step_by(2) {
        for dx in (-40_i32..=40).step_by(2) {
            let p = Position {
                x_m: (city.x_m as i64 + dx as i64 * 250).max(0) as u32,
                z_m: (city.z_m as i64 + dz as i64 * 250).max(0) as u32,
            };
            let dx_m = i64::from(p.x_m) - i64::from(city.x_m);
            let dz_m = i64::from(p.z_m) - i64::from(city.z_m);
            if dx_m * dx_m + dz_m * dz_m >= 1600_i64.pow(2) && grid.land_cell_at(p).is_some() {
                return p;
            }
        }
    }
    panic!("no far land cell found in region {n}");
}

#[test]
fn planet_powder_magazine_refinery_safeguards_and_audit() {
    let (mut world, chains, well_id) = refinery_world();
    let s = ExplosivesSettings::bundled().unwrap();
    // 1. Build powder magazine in HOME_REGION & region 2, buy black powder, ship between regions.
    let pos1 = far_road_land(&world, HOME_REGION);
    let mag1 = world
        .build_magazine(
            HOME_REGION,
            pos1,
            MagazineInput {
                size: MagazineSize::Standard,
                masonry: true,
                lightning_conductor: false,
                earth_mound: false,
                separate_storage: false,
            },
        )
        .unwrap();
    world
        .set_explosive_order(HOME_REGION, ExplosiveKind::BlackPowder, 100.0)
        .unwrap();
    let l_cost = world.add_magazine_lightning(HOME_REGION, mag1).unwrap();
    assert_eq!(l_cost, s.magazine.lightning_conductor_silver);
    let m_cost = world.add_magazine_mound(HOME_REGION, mag1).unwrap();
    assert_eq!(m_cost, s.magazine.earth_mound_silver);

    // 2. Build refinery in region 2 and fit bund + lightning conductor.
    let site2 = wet_site(&world, 2);
    let ref_id = world
        .build_refinery(
            2,
            site2,
            2_000_000,
            &refinery_input(CrudeSource::Tank(well_id)),
        )
        .unwrap();
    let bund_cost = world.add_refinery_bund(2, ref_id).unwrap();
    assert_eq!(bund_cost, s.refinery_safeguards.bund_silver);
    let ref_l_cost = world.add_refinery_lightning(2, ref_id).unwrap();
    assert_eq!(ref_l_cost, s.refinery_safeguards.lightning_conductor_silver);

    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let held_bp = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .works_item_kg(works::BLACK_POWDER)
        .unwrap();
    assert!((held_bp - 300.0).abs() < 1e-6);
    assert!(
        works_of(&world, HOME_REGION, mag1)
            .magazine
            .as_ref()
            .unwrap()
            .input
            .earth_mound
    );
    let r_state = works_of(&world, 2, ref_id).refinery.unwrap();
    assert!(r_state.bund);
    assert!(r_state.lightning_conductor);

    // Inter-region shipment of black powder if road reaches city from mag1.
    let source = ShipmentSource::WorksItem {
        item: works::BLACK_POWDER.into(),
    };
    if world
        .quote_shipment(HOME_REGION, 2, RouteKind::Road, &source, 50.0)
        .is_ok()
    {
        let q = world
            .quote_shipment(HOME_REGION, 2, RouteKind::Road, &source, 50.0)
            .unwrap();
        let arr = q.days;
        world
            .send(HOME_REGION, 2, RouteKind::Road, source, 50.0)
            .unwrap();
        for _ in 0..arr {
            step(&mut world, &chains);
        }
        assert!(
            world
                .region(2)
                .unwrap()
                .industry()
                .works_item_kg(works::BLACK_POWDER)
                .unwrap()
                >= 49.0
        );
    }
    audits(&world);
}

/// A mine's blasting leaves its releases under the mine's own number, below the
/// works' numbers: such a world must still load (it did not before ECON4).
#[test]
fn a_world_whose_mine_has_blasted_loads_again() {
    let (mut world, chains) = coal_supplies();
    let region = 3;
    let magazine = far_road_land(&world, region);
    world
        .build_magazine(
            region,
            magazine,
            MagazineInput {
                size: MagazineSize::Standard,
                masonry: true,
                lightning_conductor: true,
                earth_mound: true,
                separate_storage: false,
            },
        )
        .unwrap();
    let mine = *world
        .region(region)
        .unwrap()
        .industry()
        .mines()
        .keys()
        .next()
        .unwrap();
    world
        .set_mine_explosive(region, mine, ExplosiveChoice::BlackPowder)
        .unwrap();
    world
        .set_explosive_order(region, ExplosiveKind::BlackPowder, 20.0)
        .unwrap();
    for _ in 0..5 {
        coal_step(&mut world, &chains);
    }
    assert!(
        world
            .region(region)
            .unwrap()
            .industry()
            .works_released()
            .keys()
            .any(|k| k.ends_with(":mine-blasting")),
        "the mine blasted"
    );
    let save = world.save_json().unwrap();
    let mut loaded = World::load_json(&save).unwrap();
    coal_step(&mut world, &chains);
    coal_step(&mut loaded, &chains);
    assert_eq!(world.save_json().unwrap(), loaded.save_json().unwrap());
}

/// FIX15: black powder and dynamite are two materials and share the mine's
/// blasting record's port: a mine that changes its explosive keeps running.
#[test]
fn a_mine_that_changes_its_explosive_keeps_running() {
    let (mut world, chains) = coal_supplies();
    let region = 3;
    let magazine = far_road_land(&world, region);
    world
        .build_magazine(
            region,
            magazine,
            MagazineInput {
                size: MagazineSize::Standard,
                masonry: true,
                lightning_conductor: true,
                earth_mound: true,
                separate_storage: false,
            },
        )
        .unwrap();
    let mine = *world
        .region(region)
        .unwrap()
        .industry()
        .mines()
        .keys()
        .next()
        .unwrap();
    for (choice, kind) in [
        (ExplosiveChoice::BlackPowder, ExplosiveKind::BlackPowder),
        (ExplosiveChoice::Dynamite, ExplosiveKind::Dynamite),
    ] {
        world.set_mine_explosive(region, mine, choice).unwrap();
        world.set_explosive_order(region, kind, 20.0).unwrap();
        for _ in 0..5 {
            coal_step(&mut world, &chains);
        }
    }
    let records: Vec<String> = world
        .region(region)
        .unwrap()
        .industry()
        .works_released()
        .keys()
        .filter(|k| k.contains(":mine-blasting"))
        .cloned()
        .collect();
    assert_eq!(records.len(), 2, "{records:?}");
    audits(&world);
    let loaded = World::load_json(&world.save_json().unwrap()).unwrap();
    audits(&loaded);
}
