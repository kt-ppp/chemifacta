//! FOR1 (docs/design/for1-logging-moves.md, docs/process/FOR1.md): a logging
//! camp whose cell is cut out moves on within reach of where it was built,
//! keeps the forest and material accounts, stops with a reason when no forest
//! is left, and camps saved before FOR1 stay as they were.
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::works::{WorksKind, WorksReason, WorksSettings, WorksStatus},
};
use chemifacta_planet::*;
use chemifacta_world::{ForestCell, Position};

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 200_000_000, "FOR1 test capital")
        .unwrap();
    World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap()
}

fn reach() -> u32 {
    WorksSettings::bundled().unwrap().camp_move.radius_m
}

/// The founding region's woodland with the most forest cells within reach,
/// as a camp's home.
fn home(world: &World) -> (Position, Vec<(ForestCell, Position)>) {
    let region = world.region(HOME_REGION).unwrap().region();
    let terrain = region.truth().terrain();
    let half = terrain.spacing_m() / 2;
    region
        .forest_cells()
        .unwrap()
        .into_iter()
        .filter(|c| c.stock_g > 0)
        .map(|c| {
            let corner = terrain.position(c.cell).unwrap();
            let at = Position {
                x_m: corner.x_m + half,
                z_m: corner.z_m + half,
            };
            let mut near = region.forest_cells_within(at, reach()).unwrap();
            near.retain(|(c, _)| c.stock_g > 0);
            (at, near)
        })
        .max_by_key(|(at, near)| (near.len(), at.x_m, at.z_m))
        .unwrap()
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    let state = world.region(HOME_REGION).unwrap();
    assert!(state.industry().works_audit().unwrap().balanced);
    assert!(state.region().forest_audit().unwrap().balanced);
}

fn camp(world: &World, id: u64) -> chemifacta_economy::regional::works::Works {
    world.region(HOME_REGION).unwrap().industry().works()[&id].clone()
}

#[test]
fn a_cut_out_camp_moves_to_the_richest_cell_within_reach_and_cuts_again() {
    let settings = WorksSettings::bundled().unwrap();
    let mut world = planet();
    let (at, near) = home(&world);
    assert!(near.len() > 2, "cells within reach: {}", near.len());
    // A day's cut of a fifth of the home cell: five days, then move.
    let here = world.region(HOME_REGION).unwrap().region();
    let first = here
        .forest_cell(here.truth().terrain().cell_at(at).unwrap())
        .unwrap();
    let grams = first.stock_g / 5;
    let id = world
        .build_works(HOME_REGION, WorksKind::LoggingCamp, at, grams, None, None)
        .unwrap();
    let built = camp(&world, id);
    assert!(built.camp.unwrap().auto_move);
    assert_eq!(built.camp.unwrap().home, at);
    for _ in 0..5 {
        let report = world.advance_day().unwrap();
        assert!(report.regions[&HOME_REGION].camp_moves.is_empty());
    }
    let funds = world.economy().funds();
    let report = world.advance_day().unwrap();
    let moves = &report.regions[&HOME_REGION].camp_moves;
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].ready_day - moves[0].day, settings.camp_move.days);
    let moved = camp(&world, id);
    assert_ne!(moved.cell, built.cell);
    assert_eq!(moved.status(report.day + 1), WorksStatus::Reassembling);
    // The richest of the cells that were left within reach.
    let best = near
        .iter()
        .filter(|(c, _)| Some(c.cell) != built.cell)
        .map(|(c, _)| c.stock_g)
        .max()
        .unwrap();
    let region = world.region(HOME_REGION).unwrap().region();
    // Not cut yet: the camp is still moving.
    assert_eq!(
        region.forest_cell(moved.cell.unwrap()).unwrap().stock_g,
        best
    );
    // The move was paid with the day.
    let cost = settings.camp_move_cost(moved.construction_silver).unwrap();
    assert!(funds - world.economy().funds() >= cost && cost > 0);
    audits(&world);
    // Nothing is cut while moving; then the new cell is cut.
    let wood = |w: &World| {
        w.region(HOME_REGION)
            .unwrap()
            .industry()
            .works_account()
            .wood_cut_g
    };
    let before = wood(&world);
    for _ in 1..settings.camp_move.days {
        world.advance_day().unwrap();
        assert_eq!(wood(&world), before);
    }
    world.advance_day().unwrap();
    assert_eq!(wood(&world), before + grams);
    assert_eq!(camp(&world, id).reason, None);
    audits(&world);
    // Saved and loaded in the middle of the run, the days are the same.
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    for _ in 0..30 {
        world.advance_day().unwrap();
        loaded.advance_day().unwrap();
    }
    assert_eq!(world.save_json().unwrap(), loaded.save_json().unwrap());
    audits(&world);
}

#[test]
fn a_camp_with_no_forest_left_within_reach_stops_with_its_reason() {
    let mut world = planet();
    let (at, near) = home(&world);
    // More than any cell within reach holds for the days of a move.
    let most = near.iter().map(|(c, _)| c.stock_g).max().unwrap();
    let grams = most / 2;
    let id = world
        .build_works(HOME_REGION, WorksKind::LoggingCamp, at, grams, None, None)
        .unwrap();
    // The home cell may give two days; no other holds 3 days of this cut.
    for _ in 0..4 {
        world.advance_day().unwrap();
    }
    let stopped = camp(&world, id);
    assert_eq!(stopped.reason, Some(WorksReason::NoForestNearby));
    assert_eq!(stopped.position, at);
    audits(&world);
    // Turned off, it is a camp on a cut-out cell again.
    world.set_camp_auto_move(HOME_REGION, id, false).unwrap();
    assert_eq!(camp(&world, id).reason, Some(WorksReason::Exhausted));
    world.advance_day().unwrap();
    assert_eq!(camp(&world, id).reason, Some(WorksReason::Exhausted));
}

#[test]
fn a_camp_saved_before_the_setting_stays_until_it_is_turned_on() {
    let mut world = planet();
    let (at, _) = home(&world);
    let region = world.region(HOME_REGION).unwrap().region();
    let first = region
        .forest_cell(region.truth().terrain().cell_at(at).unwrap())
        .unwrap();
    let grams = first.stock_g / 5;
    let id = world
        .build_works(HOME_REGION, WorksKind::LoggingCamp, at, grams, None, None)
        .unwrap();
    // As a save from before FOR1: the camp has no moving setting.
    let mut save: serde_json::Value = serde_json::from_slice(&world.save_json().unwrap()).unwrap();
    assert_eq!(remove_camp_settings(&mut save), 1);
    let mut old = World::load_json(save.to_string().as_bytes()).unwrap();
    assert!(camp(&old, id).camp.is_none());
    for _ in 0..7 {
        old.advance_day().unwrap();
    }
    let stays = camp(&old, id);
    assert_eq!(stays.reason, Some(WorksReason::Exhausted));
    assert_eq!(stays.position, at);
    let saved = String::from_utf8(old.save_json().unwrap()).unwrap();
    assert!(!saved.contains("\"auto_move\""));
    old.set_camp_auto_move(HOME_REGION, id, true).unwrap();
    assert_eq!(camp(&old, id).camp.unwrap().home, at);
    old.advance_day().unwrap();
    assert_ne!(camp(&old, id).position, at);
    audits(&old);
}

/// Take `camp` out of every works of a saved world; returns how many.
fn remove_camp_settings(value: &mut serde_json::Value) -> usize {
    match value {
        serde_json::Value::Object(map) => {
            let own = usize::from(
                map.get("camp")
                    .is_some_and(|c| c.get("auto_move").is_some())
                    && map.remove("camp").is_some(),
            );
            own + map.values_mut().map(remove_camp_settings).sum::<usize>()
        }
        serde_json::Value::Array(list) => list.iter_mut().map(remove_camp_settings).sum(),
        _ => 0,
    }
}
