//! PH1d (docs/design/ph1d-screens.md 3): the guidance card's next thing to do
//! in each state of the world, what is made a day, and that reading it
//! changes nothing.
use chemifacta_planet::*;

use crate::{
    ph1b_great_work::{data, good, home, set_goods, step},
    support,
};

const SALT_STORE: &str = "p1_salt_store";
const WATERWORKS: &str = "p1_waterworks";
const INFIRMARY: &str = "p1_infirmary";
const BRIDGE: &str = "p2_iron_bridge";

fn guidance(world: &World) -> GreatWorkGuidance {
    world
        .great_work_guidance(&support::tried_all())
        .unwrap()
        .unwrap()
}

fn step_of(world: &World) -> GuidanceStep {
    guidance(world).step.unwrap()
}

fn said(world: &World) -> (GuidanceCode, String, Option<&'static str>) {
    let step = step_of(world);
    (step.code, step.item, step.facility)
}

#[test]
fn without_a_choice_there_is_no_card() {
    let world = support::planet(support::SEED);
    assert!(
        world
            .great_work_guidance(&support::tried_all())
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_new_game_builds_the_first_facility_or_asks_for_money() {
    let mut world = support::planet(support::SEED);
    world.select_great_work(SALT_STORE).unwrap();
    let card = guidance(&world);
    assert_eq!(
        card.goods
            .iter()
            .map(|g| (g.item.as_str(), g.kg_per_day, g.days_left))
            .collect::<Vec<_>>(),
        [("salt", 0.0, None), ("preserved_food", 0.0, None)]
    );
    // PH3d: salt has several routes: the first is followed until one is chosen.
    assert_eq!(
        said(&world),
        (GuidanceCode::Build, "salt".into(), Some("saltworks"))
    );
    support::choose_first_routes(&mut world, SALT_STORE);
    assert_eq!(
        said(&world),
        (GuidanceCode::Build, "salt".into(), Some("saltworks"))
    );
    // The site of a saltworks is chosen in the location comparison.
    assert_eq!(step_of(&world).position, None);
    // The preserving works stands in the city.
    let city = world.region(1).unwrap().region().truth().cities()[0].position;
    world
        .set_great_work_data(data(|works| {
            set_goods(works, SALT_STORE, vec![good("preserved_food", 100, None)]);
        }))
        .unwrap();
    support::choose_first_routes(&mut world, SALT_STORE);
    let step = step_of(&world);
    assert_eq!(
        (step.code, step.facility, step.region, step.position),
        (GuidanceCode::Build, Some("preserving_works"), 1, Some(city))
    );
    let mut costly = (*GreatWorkData::bundled().unwrap()).clone();
    costly
        .construction_silver
        .insert("saltworks".into(), 1_000_000_000);
    world.set_great_work_data(costly).unwrap();
    assert_eq!(
        said(&world),
        (GuidanceCode::Funds, "salt".into(), Some("saltworks"))
    );
}

#[test]
fn limestone_is_looked_for_before_the_mine_and_the_wood_chain_points_at_woodland() {
    let mut world = support::planet(support::SEED);
    world.select_great_work(WATERWORKS).unwrap();
    let step = step_of(&world);
    assert_eq!(
        (step.code, step.item.as_str(), step.resource, step.position),
        (
            GuidanceCode::FindResource,
            "quicklime",
            Some("limestone"),
            None
        )
    );
    support::survey(&mut world, 1);
    let step = step_of(&world);
    assert_eq!(
        (step.code, step.facility, step.resource),
        (GuidanceCode::Build, Some("limestone_mine"), None)
    );
    let at = step.position.unwrap();
    assert!(
        world
            .region(1)
            .unwrap()
            .region()
            .truth()
            .deposits()
            .iter()
            .any(|d| d.position == at)
    );
    // Charcoal: the woodland nearest the city.
    world
        .set_great_work_data(data(|works| {
            set_goods(works, WATERWORKS, vec![good("charcoal", 100, None)]);
        }))
        .unwrap();
    assert_eq!(
        said(&world),
        (GuidanceCode::Build, "charcoal".into(), Some("logging_camp"))
    );
    support::choose_first_routes(&mut world, WATERWORKS);
    let step = step_of(&world);
    assert_eq!(
        (step.code, step.facility),
        (GuidanceCode::Build, Some("logging_camp"))
    );
    let at = step.position.unwrap();
    let region = world.region(1).unwrap().region();
    let cell = region.truth().terrain().cell_at(at).unwrap();
    assert!(region.forest_cell(cell).unwrap().woodland_m2 > 0);
}

#[test]
fn what_lies_in_the_warehouse_is_delivered_else_the_works_are_watched() {
    let mut home = home();
    home.world.select_great_work(SALT_STORE).unwrap();
    assert_eq!(
        said(&home.world),
        (GuidanceCode::Deliver, "salt".into(), None)
    );
    support::choose_first_routes(&mut home.world, SALT_STORE);
    let card = guidance(&home.world);
    let salt = &card.goods[0];
    assert!(salt.kg_per_day > 100.0, "{}", salt.kg_per_day);
    assert!(salt.days_left.is_some());
    // Reading changes nothing.
    let saved = home.world.save_json().unwrap();
    guidance(&home.world);
    assert_eq!(home.world.save_json().unwrap(), saved);
    // With the daily sending on the salt goes by itself: the next good's
    // facility is what is left to do.
    home.world.set_great_work_daily(true).unwrap();
    assert_eq!(
        said(&home.world),
        (
            GuidanceCode::Build,
            "preserved_food".into(),
            Some("preserving_works")
        )
    );
    // Only goods that are made: watch the facility.
    home.world
        .set_great_work_data(data(|works| {
            set_goods(
                works,
                SALT_STORE,
                vec![
                    good("salt", 12_000, Some(0.90)),
                    good("charcoal", 900, None),
                ],
            );
        }))
        .unwrap();
    step(&mut home.world, home.mine);
    assert_eq!(
        said(&home.world),
        (GuidanceCode::Producing, "salt".into(), Some("saltworks"))
    );
    assert!(step_of(&home.world).position.is_some());
    let card = guidance(&home.world);
    assert!(card.goods[1].kg_per_day > 100.0, "{card:?}");
    // A stopped facility comes before the ones that only work.
    home.world.pause_factory(1, home.saltworks).unwrap();
    assert_eq!(
        said(&home.world),
        (GuidanceCode::Stopped, "salt".into(), Some("saltworks"))
    );
    assert_eq!(guidance(&home.world).goods[0].kg_per_day, 0.0);
}

#[test]
fn lime_is_made_from_the_mine_and_the_kiln() {
    let mut home = home();
    home.world.select_great_work(WATERWORKS).unwrap();
    home.world.set_great_work_daily(true).unwrap();
    step(&mut home.world, home.mine);
    assert_eq!(
        said(&home.world),
        (
            GuidanceCode::Producing,
            "quicklime".into(),
            Some("lime_kiln")
        )
    );
    assert!(guidance(&home.world).goods[0].kg_per_day > 100.0);
    home.world.pause_mine(1, home.mine).unwrap();
    assert_eq!(
        said(&home.world),
        (
            GuidanceCode::Stopped,
            "quicklime".into(),
            Some("limestone_mine")
        )
    );
}

#[test]
fn later_phases_ask_for_a_route_and_arrivals_end_the_card() {
    let mut world = support::planet(support::SEED);
    // The bridge is chosen as if it were of phase 1, then read as bundled.
    let mut early = (*GreatWorkData::bundled().unwrap()).clone();
    early
        .works
        .iter_mut()
        .find(|w| w.key == BRIDGE)
        .unwrap()
        .phase = 1;
    world.set_great_work_data(early).unwrap();
    world.select_great_work(BRIDGE).unwrap();
    world
        .set_great_work_data((*GreatWorkData::bundled().unwrap()).clone())
        .unwrap();
    let first = step_of(&world);
    assert_eq!(first.item, "pig_iron");
    assert!(first.default_route.is_some());
    // Another choice, completed: no card until the next choice.
    let mut home = home();
    home.world.select_great_work(INFIRMARY).unwrap();
    home.world
        .set_great_work_data(data(|works| {
            set_goods(works, INFIRMARY, vec![good("salt", 100, None)]);
        }))
        .unwrap();
    home.world
        .deliver_great_work(INFIRMARY, "salt", 1_000.0)
        .unwrap();
    // Everything is on the way: nothing to do.
    assert!(guidance(&home.world).step.is_none());
    step(&mut home.world, home.mine);
    assert!(
        home.world
            .great_works()
            .unwrap()
            .completed_day(INFIRMARY)
            .is_some()
    );
    assert!(
        home.world
            .great_work_guidance(&support::tried_all())
            .unwrap()
            .is_none()
    );
}

#[test]
fn the_daily_sending_reports_what_is_below_the_grade() {
    let mut home = home();
    home.world.select_great_work(SALT_STORE).unwrap();
    home.world
        .set_great_work_data(data(|works| {
            set_goods(works, SALT_STORE, vec![good("salt", 200, Some(0.999))]);
        }))
        .unwrap();
    home.world.set_great_work_daily(true).unwrap();
    let report = home.world.advance_day().unwrap();
    assert!(report.great_works.sent.is_empty());
    assert_eq!(
        report.great_works.rejected,
        [(SALT_STORE.to_owned(), "salt".to_owned(), 0.999)]
    );
}
