//! PH1g (docs/design/ph1g-friction.md): the daily orders stop with the last
//! works that takes them, the card traces a stopped works to what it lacks,
//! and the mines of a great work's lots issue them by themselves.
use chemifacta_core::provisions::works::{PreserveFood, PreserveMethod, PreserveSetting};
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::works::{self, FermState, KilnForm, KilnFuel, WorksKind},
};
use chemifacta_planet::*;
use chemifacta_world::{Mineral, Position};

use crate::{
    ph1b_great_work::{data, good},
    support,
};

const WATERWORKS: &str = "p1_waterworks";
const INFIRMARY: &str = "p1_infirmary";

fn rich() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "PH1g test capital")
        .unwrap();
    support::planet_with(economy, support::SEED)
}

fn step_of(world: &World) -> GuidanceStep {
    world
        .great_work_guidance(&support::tried_all())
        .unwrap()
        .unwrap()
        .step
        .unwrap()
}

fn city(world: &World) -> Position {
    world.region(HOME_REGION).unwrap().region().truth().cities()[0].position
}

/// The woodland cell with the most wood.
fn woodland(world: &World) -> Position {
    let region = world.region(HOME_REGION).unwrap().region();
    let terrain = region.truth().terrain();
    let half = terrain.spacing_m() / 2;
    let cell = region
        .forest_cells()
        .unwrap()
        .into_iter()
        .max_by_key(|c| (c.stock_g, c.cell))
        .unwrap();
    let p = terrain.position(cell.cell).unwrap();
    Position {
        x_m: p.x_m + half,
        z_m: p.z_m + half,
    }
}

fn preserving() -> FermState {
    FermState::preserving(PreserveSetting {
        food: PreserveFood::Tuber,
        method: PreserveMethod::Salt,
    })
}

fn preserving_works(world: &mut World) -> u64 {
    let at = city(world);
    world
        .build_ferm_works(
            HOME_REGION,
            WorksKind::PreservingWorks,
            at,
            2_000_000,
            preserving(),
        )
        .unwrap()
}

fn tuber_order(world: &World) -> f64 {
    world
        .crop_supply_view(HOME_REGION)
        .unwrap()
        .unwrap()
        .crops
        .into_iter()
        .find(|c| c.crop == "tuber")
        .unwrap()
        .order_kg_per_day
}

#[test]
fn an_order_stops_with_the_last_works_that_takes_it() {
    let mut world = rich();
    let first = preserving_works(&mut world);
    let second = preserving_works(&mut world);
    world.set_crop_order(HOME_REGION, "tuber", 1000.0).unwrap();
    world.set_crop_order(HOME_REGION, "grain", 500.0).unwrap();
    assert!(world.pause_works(HOME_REGION, first).unwrap().is_empty());
    assert_eq!(tuber_order(&world), 1000.0);
    assert_eq!(world.pause_works(HOME_REGION, second).unwrap(), ["tuber"]);
    assert_eq!(tuber_order(&world), 0.0);
    // Orders no stopped works takes are left alone.
    let grain = world
        .crop_supply_view(HOME_REGION)
        .unwrap()
        .unwrap()
        .crops
        .into_iter()
        .find(|c| c.crop == "grain")
        .unwrap();
    assert_eq!(grain.order_kg_per_day, 500.0);
    // Removing the last one stops it too; running the days does not.
    world.resume_works(HOME_REGION, first).unwrap();
    world.set_crop_order(HOME_REGION, "tuber", 1000.0).unwrap();
    world.advance_day().unwrap();
    assert_eq!(tuber_order(&world), 1000.0);
    assert_eq!(world.remove_works(HOME_REGION, first).unwrap(), ["tuber"]);
}

#[test]
fn the_card_asks_for_the_order_a_works_waits_for() {
    let mut world = rich();
    world.select_great_work(INFIRMARY).unwrap();
    world
        .set_great_work_data(data(|works| {
            set_goods(works, INFIRMARY, "preserved_food");
        }))
        .unwrap();
    preserving_works(&mut world);
    for _ in 0..30 {
        world.advance_day().unwrap();
    }
    let step = step_of(&world);
    assert_eq!(
        (step.code, step.need, step.facility),
        (GuidanceCode::Order, Some("tuber"), Some("preserving_works"))
    );
    // Less than the works take: the card asks for more.
    world.set_crop_order(HOME_REGION, "tuber", 500.0).unwrap();
    assert_eq!(step_of(&world).code, GuidanceCode::Order);
    world.set_crop_order(HOME_REGION, "tuber", 2000.0).unwrap();
    assert_eq!(step_of(&world).code, GuidanceCode::Producing);
}

fn set_goods(works: &mut [GreatWorkDefinition], key: &str, item: &str) {
    let work = works.iter_mut().find(|w| w.key == key).unwrap();
    work.goods = vec![good(item, 100_000, None)];
}

fn lime_chain(world: &mut World, fuel: KilnFuel) -> (u64, u64) {
    support::survey(world, HOME_REGION);
    let deposit = world
        .region(HOME_REGION)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Limestone)
        .unwrap()
        .id;
    let mine = world.build_mine(HOME_REGION, deposit, 4_000_000).unwrap();
    let at = city(world);
    let kiln = world
        .build_kiln_works(
            HOME_REGION,
            WorksKind::LimeKiln,
            at,
            4_000_000,
            None,
            None,
            Some(KilnForm::Lime(fuel)),
        )
        .unwrap();
    (mine, kiln)
}

#[test]
fn the_mine_of_a_great_work_issues_its_lots_and_the_card_asks_for_coal() {
    let mut world = rich();
    world.select_great_work(WATERWORKS).unwrap();
    let (mine, _) = lime_chain(&mut world, KilnFuel::Coal);
    let found = &world.region(HOME_REGION).unwrap().industry().mines()[&mine];
    assert!(found.auto_issue);
    for _ in 0..40 {
        world.advance_day().unwrap();
    }
    let industry = world.region(HOME_REGION).unwrap().industry();
    assert!(industry.mine_yard(mine).is_none());
    assert!(
        industry
            .warehouse_lots()
            .iter()
            .any(|(_, y)| y.lot.material == "material.limestone_ore")
    );
    let step = step_of(&world);
    assert_eq!(
        (step.code, step.facility),
        (GuidanceCode::Coal, Some("lime_kiln")),
        "{step:?}"
    );
}

#[test]
fn without_a_great_work_a_mine_keeps_its_output() {
    let mut world = rich();
    let (mine, _) = lime_chain(&mut world, KilnFuel::Coal);
    let found = &world.region(HOME_REGION).unwrap().industry().mines()[&mine];
    assert!(!found.auto_issue && found.output.is_separated());
}

#[test]
fn a_kiln_out_of_wood_asks_for_another_logging_camp() {
    let mut world = rich();
    world.select_great_work(WATERWORKS).unwrap();
    world
        .set_great_work_data(data(|works| {
            set_goods(works, WATERWORKS, "quicklime");
        }))
        .unwrap();
    let at = woodland(&world);
    world
        .build_works(HOME_REGION, WorksKind::LoggingCamp, at, 200_000, None, None)
        .unwrap();
    let city = city(&world);
    world
        .build_works(
            HOME_REGION,
            WorksKind::CharcoalKiln,
            city,
            1_000_000,
            Some(
                works::kiln_temperatures(
                    &world
                        .region(HOME_REGION)
                        .unwrap()
                        .region()
                        .forest_wood_sample()
                        .unwrap(),
                )
                .unwrap()[0],
            ),
            None,
        )
        .unwrap();
    lime_chain(&mut world, KilnFuel::Wood);
    for _ in 0..40 {
        world.advance_day().unwrap();
    }
    let step = step_of(&world);
    assert_eq!(
        (step.code, step.facility, step.need, step.supplier),
        (
            GuidanceCode::Short,
            Some("lime_kiln"),
            Some("wood"),
            Some(("logging_camp", false))
        ),
        "{step:?}"
    );
}
