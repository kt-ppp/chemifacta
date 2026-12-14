//! PH3c (docs/design/ph3-routes.md, docs/process/PH3a.md 4): the chosen route
//! of a good is saved, and the guidance card follows its steps: bench, pilot,
//! then the factory. A working factory asks for no experiment.
use chemifacta_core::routes::{RouteBook, StepProgress};
use chemifacta_economy::regional::works::WorksKind;
use chemifacta_planet::*;

use crate::{
    ph1b_great_work::{data, good, home, set_goods, step},
    support,
};

const SALT_STORE: &str = "p1_salt_store";
const BRIDGE: &str = "p2_iron_bridge";

fn progress(experimented: &[&str], piloted: &[&str]) -> StepProgress {
    let keys = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
    StepProgress {
        experimented: keys(experimented),
        piloted: keys(piloted),
    }
}

fn said(world: &World, done: &StepProgress) -> (GuidanceCode, String, Option<&'static str>) {
    let step = world
        .great_work_guidance(done)
        .unwrap()
        .unwrap()
        .step
        .unwrap();
    (step.code, step.item, step.route_step)
}

fn default_route(world: &World, done: &StepProgress) -> Option<&'static str> {
    let card = world.great_work_guidance(done).unwrap().unwrap();
    card.step.unwrap().default_route
}

fn refused(result: Result<()>) -> GreatWorkRefusal {
    match result {
        Err(PlanetError::GreatWork(r)) => r,
        other => panic!("expected a great work refusal, got {other:?}"),
    }
}

#[test]
fn every_facility_of_the_routes_is_one_of_the_world() {
    for step in &RouteBook::bundled().steps {
        for facility in step.supply.iter().chain([&step.facility]) {
            let kind = facility.kind.as_str();
            assert!(
                [
                    "saltworks",
                    "soda_works",
                    "sulfuric_works",
                    "limestone_mine"
                ]
                .contains(&kind)
                    || WorksKind::from_code(kind).is_some(),
                "{}: {kind}",
                step.key
            );
        }
    }
}

#[test]
fn the_card_follows_the_chosen_route_step_by_step() {
    let mut world = support::planet(support::SEED);
    world.select_great_work(SALT_STORE).unwrap();
    let none = progress(&[], &[]);
    // PH3d: a new game: nothing chosen, the first route listed is followed
    // and nothing is saved.
    let before = world.save_json().unwrap();
    assert_eq!(
        said(&world, &none),
        (
            GuidanceCode::Experiment,
            "salt".into(),
            Some("salt_evaporate")
        )
    );
    assert_eq!(default_route(&world, &none), Some("salt_open_pan"));
    assert_eq!(world.save_json().unwrap(), before);
    assert!(world.great_work_route(SALT_STORE, "salt").is_none());
    world
        .select_great_work_route(SALT_STORE, "salt", "salt_open_pan")
        .unwrap();
    assert_eq!(
        said(&world, &none),
        (
            GuidanceCode::Experiment,
            "salt".into(),
            Some("salt_evaporate")
        )
    );
    assert_eq!(default_route(&world, &none), None);
    let tried = progress(&["salt_evaporate"], &[]);
    assert_eq!(
        said(&world, &tried),
        (GuidanceCode::Pilot, "salt".into(), Some("salt_evaporate"))
    );
    let piloted = progress(&["salt_evaporate"], &["salt_evaporate"]);
    assert_eq!(
        said(&world, &piloted),
        (GuidanceCode::Build, "salt".into(), Some("salt_evaporate"))
    );
    // Reading the card changes nothing.
    let saved = world.save_json().unwrap();
    said(&world, &none);
    assert_eq!(world.save_json().unwrap(), saved);
}

#[test]
fn a_working_factory_asks_for_no_experiment() {
    let mut home = home();
    home.world.select_great_work(SALT_STORE).unwrap();
    home.world
        .set_great_work_data(data(|works| {
            set_goods(works, SALT_STORE, vec![good("salt", 12_000, Some(0.90))]);
        }))
        .unwrap();
    home.world.set_great_work_daily(true).unwrap();
    step(&mut home.world, home.mine);
    assert_eq!(
        said(&home.world, &progress(&[], &[])),
        (GuidanceCode::Producing, "salt".into(), None)
    );
    let facility = home
        .world
        .route_step_facility("salt_evaporate", HOME_REGION)
        .unwrap()
        .unwrap();
    assert!(facility.working);
    assert_eq!(facility.id, home.saltworks);
    // No works stands for the glass yet.
    assert!(
        home.world
            .route_step_facility("glass_melt", HOME_REGION)
            .unwrap()
            .is_none()
    );
}

#[test]
fn the_chosen_route_is_saved_and_refusals_change_nothing() {
    let mut world = support::planet(support::SEED);
    world.select_great_work(SALT_STORE).unwrap();
    let before = world.save_json().unwrap();
    // No choice, nothing written (the saves of before have no such field).
    assert!(!String::from_utf8_lossy(&before).contains("\"routes\":{\"p1_"));
    for (work, item, route, why) in [
        (
            "nothing",
            "salt",
            "salt_open_pan",
            GreatWorkRefusal::UnknownWork,
        ),
        (BRIDGE, "pig_iron", "iron_coke", GreatWorkRefusal::Locked),
        (
            SALT_STORE,
            "salt",
            "iron_coke",
            GreatWorkRefusal::UnknownGood,
        ),
        (
            SALT_STORE,
            "glass",
            "glass_pot",
            GreatWorkRefusal::UnknownGood,
        ),
    ] {
        assert_eq!(
            refused(world.select_great_work_route(work, item, route)),
            why
        );
    }
    assert_eq!(world.save_json().unwrap(), before);
    world
        .select_great_work_route(SALT_STORE, "salt", "salt_solar_pond")
        .unwrap();
    let saved = world.save_json().unwrap();
    assert_ne!(saved, before);
    let loaded = World::load_json(&saved).unwrap();
    assert_eq!(loaded.save_json().unwrap(), saved);
    assert_eq!(
        loaded
            .great_work_route(SALT_STORE, "salt")
            .map(|r| r.key.as_str()),
        Some("salt_solar_pond")
    );
    // A good with one route has it without a note.
    let mut other = support::planet(support::SEED);
    let untouched = other.save_json().unwrap();
    other
        .select_great_work_route("p1_waterworks", "quicklime", "lime_kiln")
        .unwrap();
    assert_eq!(other.save_json().unwrap(), untouched);
    assert_eq!(
        other
            .great_work_route("p1_waterworks", "quicklime")
            .map(|r| r.key.as_str()),
        Some("lime_kiln")
    );
}
