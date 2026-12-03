//! BUG1 (docs/design/hp1e-nitric.md 「HP1e-2.1 と BUG1」): the power
//! houses' boiler water is part of a load's river check. At a site whose
//! river holds the cells' own water but not the boiler's, the region's day
//! still advances: the works makes less or stops for want of water.
use crate::elec2d_works::{Chains, audits, step, supplies, works_of};
use chemifacta_core::power::Engine;
use chemifacta_economy::regional::works::{
    AmmoniaLimit, AmmoniaWorksInput, CausticFinish, CellLimit, ChlorAlkaliInput, CompressorDrive,
    KilnFuel, PowerHouseInput, WorksReason,
};
use chemifacta_planet::*;
use chemifacta_world::{Cell, Position};

/// The land point of region `n` whose river holds the least water above
/// `at_least_kg`, and that water, kg.
fn driest_site(world: &World, n: RegionNumber, at_least_kg: f64) -> (Position, f64) {
    let s = world.region(n).unwrap();
    let terrain = s.region().truth().terrain();
    let env = s.industry().environment();
    let grid = env.world_grid().unwrap();
    let mut best: Option<(f64, Position)> = None;
    for z in 0..terrain.side() {
        for x in 0..terrain.side() {
            let p = terrain.position(Cell { x, z }).unwrap();
            if grid.land_cell_at(p).is_none() {
                continue;
            }
            let node = grid.water_node_at(p).unwrap();
            let kg = env
                .water_node_stock(node)
                .map_or(0.0, |s| s.water_mass().0 as f64 / 1e9);
            if kg >= at_least_kg && best.is_none_or(|b| kg < b.0) {
                best = Some((kg, p));
            }
        }
    }
    let (kg, p) = best.unwrap();
    (p, kg)
}

/// A single-exhaust engine (no condenser: it needs boiler water only), 27
/// cells with their chamber, and an ammonia works on their hydrogen.
fn chain(world: &mut World, site: Position) -> (u64, u64) {
    world
        .build_power_house(
            2,
            site,
            PowerHouseInput {
                engine: Engine::SingleExhaust,
                rated_kw: 40,
                fuel: KilnFuel::Coal,
            },
        )
        .unwrap();
    let cells = world
        .build_chlor_alkali_works(
            2,
            site,
            ChlorAlkaliInput {
                cells: 27,
                anode: chemifacta_core::electro::chlor_alkali::AnodeMaterial::Magnetite,
                draw_centimol_per_l: 100,
                finish: CausticFinish::Liquor,
            },
        )
        .unwrap();
    world.add_bleach_chamber(2, cells, 40).unwrap();
    let ammonia = world
        .build_ammonia_works(
            2,
            site,
            20_000,
            AmmoniaWorksInput {
                pressure_atm: 200,
                bed_c: 500,
                drive: CompressorDrive::Electric,
                source: Default::default(),
                nitrogen_source: Default::default(),
            },
        )
        .unwrap();
    (cells, ammonia)
}

fn run(world: &mut World, chains: &Chains, days: u32) {
    for _ in 0..days {
        step(world, chains);
    }
}

#[test]
fn a_dry_site_stops_or_shrinks_the_works_instead_of_the_day() {
    let (mut world, chains) = supplies();
    // The cells' own water of a day (some 2.5 t) fits; the engine's boiler
    // water (some 15 t) does not.
    let (site, held) = driest_site(&world, 2, 4_000.0);
    assert!(held < 10_000.0, "a dry site: {held}");
    let (cells, ammonia) = chain(&mut world, site);
    let before = world.day();
    run(&mut world, &chains, 5);
    assert_eq!(world.day(), before + 5);
    let w = works_of(&world, 2, cells);
    let record = w.last.as_ref().and_then(|r| r.chlor_alkali.as_ref());
    match w.reason {
        Some(reason) => assert_eq!(reason, WorksReason::NoWater, "{w:?}"),
        None => {
            let r = record.unwrap();
            assert_eq!(r.limit, Some(CellLimit::Water), "{r:?}");
            assert!(r.hours > 0.0 && r.hours < 24.0, "{r:?}");
        }
    }
    println!(
        "BUG1 {held:.0} kg river: cells {:?} {:?}, ammonia {:?}",
        w.reason,
        record.map(|r| (r.hours, r.limit)),
        works_of(&world, 2, ammonia).reason
    );
    let a = works_of(&world, 2, ammonia);
    assert!(
        a.reason.is_some() || a.last.unwrap().ammonia.unwrap().limit == Some(AmmoniaLimit::Water),
    );
    audits(&world);

    // The river's water is what the day left: save, reload and go on alike.
    let saved = world.save_json().unwrap();
    let mut twin = World::load_json(&saved).unwrap();
    run(&mut world, &chains, 3);
    run(&mut twin, &chains, 3);
    assert_eq!(world.save_json().unwrap(), twin.save_json().unwrap());
}
