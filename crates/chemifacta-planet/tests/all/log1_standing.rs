//! LOG1 (docs/design/log1-standing-shipments.md): standing shipments between
//! regions. The two rules, their days and freight, the material and silver
//! records, stopping and removing, a day without money or a road, saving and
//! determinism, and the great work card's step. Real salt of region 1.
use chemifacta_economy::{LedgerCategory, LedgerRegion, regional::ShipmentSource};
use chemifacta_planet::*;

use crate::{
    ph1b_great_work::{Home, data, good, home, step},
    support,
};

const KG: u128 = 1_000_000_000;

/// Region 1 with salt in its saltworks' warehouse, and region 2 open.
fn two_regions() -> (Home, ShipmentSource) {
    let mut home = home();
    support::open(&mut home.world, 2, BaseKind::ResearchStation);
    let source = ShipmentSource::Warehouse {
        factory: home.saltworks,
    };
    (home, source)
}

fn salt_ug(world: &World, region: RegionNumber) -> u128 {
    world
        .standing_sources(region, "salt", None)
        .unwrap()
        .iter()
        .map(|(_, ug)| ug)
        .sum()
}

fn on_the_way_ug(world: &World) -> u128 {
    world
        .network()
        .shipments()
        .values()
        .map(|s| s.micrograms().unwrap())
        .sum()
}

fn transport_silver(world: &World) -> u64 {
    world
        .economy()
        .player_view()
        .ledger
        .iter()
        .filter(|e| {
            e.category == LedgerCategory::Transport && e.region == LedgerRegion::route(1, 2)
        })
        .map(|e| e.amount.unsigned_abs())
        .sum()
}

#[test]
fn a_daily_shipment_leaves_each_day_and_keeps_the_balances() {
    let (mut home, source) = two_regions();
    let mine = home.mine;
    let world = &mut home.world;
    // Without one the save says nothing of them.
    let before = String::from_utf8(world.save_json().unwrap()).unwrap();
    assert!(!before.contains("\"standing\""));
    let id = world
        .add_standing_shipment(
            HOME_REGION,
            2,
            RouteKind::Road,
            &source,
            StandingRule::Daily { grams: 100_000 },
        )
        .unwrap();
    assert_eq!(world.standing_shipments()[&id].cargo, "salt");
    let paid = transport_silver(world);
    let quote = world
        .quote_shipment(HOME_REGION, 2, RouteKind::Road, &source, 100.0)
        .unwrap();
    for _ in 0..3 {
        step(world, mine);
        assert!(world.conservation_audit().unwrap().balanced);
    }
    // 100 kg set out on each of the three days, at the freight of a shipment
    // by hand.
    // (A lot is split among its constituents to the microgram.)
    let moved = on_the_way_ug(world) + salt_ug(world, 2);
    assert!(moved.abs_diff(300 * KG) < 100, "three lots: {moved}");
    assert_eq!(transport_silver(world) - paid, 3 * quote.cost_silver);
    assert_eq!(world.standing_shipments()[&id].blocked, None);

    world.set_standing_paused(id, true).unwrap();
    let paid = transport_silver(world);
    for _ in 0..quote.days + 1 {
        step(world, mine);
    }
    assert_eq!(salt_ug(world, 2), moved);
    assert!(world.network().shipments().is_empty());
    assert_eq!(transport_silver(world), paid);
    world.set_standing_paused(id, false).unwrap();
    step(world, mine);
    assert!(on_the_way_ug(world).abs_diff(100 * KG) < 100);

    world.remove_standing_shipment(id).unwrap();
    assert!(world.standing_shipments().is_empty());
    assert!(world.remove_standing_shipment(id).is_err());
    let after = String::from_utf8(world.save_json().unwrap()).unwrap();
    assert!(!after.contains("\"standing\""));
}

#[test]
fn what_is_over_the_amount_kept_goes() {
    let (mut home, source) = two_regions();
    let mine = home.mine;
    let world = &mut home.world;
    world
        .add_standing_shipment(
            HOME_REGION,
            2,
            RouteKind::Road,
            &source,
            StandingRule::Above { grams: 300_000 },
        )
        .unwrap();
    let held = salt_ug(world, HOME_REGION);
    step(world, mine);
    assert!(salt_ug(world, HOME_REGION).abs_diff(300 * KG) < 100);
    // All but the 300 kg, the day's salt with it.
    assert!(on_the_way_ug(world) > held - 300 * KG);
    step(world, mine);
    assert!(salt_ug(world, HOME_REGION).abs_diff(300 * KG) < 100);
    assert!(world.conservation_audit().unwrap().balanced);
}

#[test]
fn refusals() {
    let (mut home, source) = two_regions();
    let world = &mut home.world;
    let daily = StandingRule::Daily { grams: 1000 };
    let road = RouteKind::Road;
    assert!(
        world
            .add_standing_shipment(HOME_REGION, HOME_REGION, road, &source, daily)
            .is_err()
    );
    assert!(
        world
            .add_standing_shipment(HOME_REGION, 3, road, &source, daily)
            .is_err()
    );
    assert!(
        world
            .add_standing_shipment(
                HOME_REGION,
                2,
                road,
                &source,
                StandingRule::Daily { grams: 0 }
            )
            .is_err()
    );
    assert!(world.standing_shipments().is_empty());
}

#[test]
fn a_day_without_money_sends_nothing_and_says_so() {
    let (mut home, source) = two_regions();
    let world = &mut home.world;
    world
        .add_standing_shipment(
            HOME_REGION,
            2,
            RouteKind::Road,
            &source,
            StandingRule::Daily { grams: 100_000 },
        )
        .unwrap();
    let funds = world.economy().funds();
    world
        .economy_mut()
        .expense(LedgerCategory::Transport, funds, "drain")
        .unwrap();
    let report = world.advance_day().unwrap();
    assert!(report.standing.sent.is_empty());
    assert_eq!(report.standing.unpaid.len(), 1);
    assert_eq!(report.standing.unpaid[0].cargo, "salt");
    assert!(world.network().shipments().is_empty());
    assert!(world.conservation_audit().unwrap().balanced);
}

#[test]
fn a_day_without_a_route_says_why_in_the_list() {
    let (mut home, source) = two_regions();
    let world = &mut home.world;
    let id = world
        .add_standing_shipment(
            HOME_REGION,
            2,
            RouteKind::Road,
            &source,
            StandingRule::Daily { grams: 100_000 },
        )
        .unwrap();
    let mut saved: serde_json::Value = serde_json::from_slice(&world.save_json().unwrap()).unwrap();
    saved["config"]["routes"]
        .as_array_mut()
        .unwrap()
        .retain(|r| !(r["a"] == 1 && r["b"] == 2 || r["a"] == 2 && r["b"] == 1));
    let mut cut = World::load_json(&serde_json::to_vec(&saved).unwrap()).unwrap();
    let report = cut.advance_day().unwrap();
    assert!(report.standing.sent.is_empty());
    assert_eq!(
        cut.standing_shipments()[&id].blocked,
        Some(StandingBlock::NoRoad)
    );
    // Stopping and resuming forgets the reason until the next day.
    cut.set_standing_paused(id, false).unwrap();
    assert_eq!(cut.standing_shipments()[&id].blocked, None);
}

#[test]
fn standing_shipments_save_load_and_replay_the_same() {
    let run = || {
        let (mut home, source) = two_regions();
        home.world
            .add_standing_shipment(
                HOME_REGION,
                2,
                RouteKind::Road,
                &source,
                StandingRule::Daily { grams: 100_000 },
            )
            .unwrap();
        for _ in 0..3 {
            step(&mut home.world, home.mine);
        }
        home
    };
    let mut first = run();
    let saved = first.world.save_json().unwrap();
    assert_eq!(run().world.save_json().unwrap(), saved);
    let mut loaded = World::load_json(&saved).unwrap();
    assert_eq!(loaded.save_json().unwrap(), saved);
    for _ in 0..3 {
        first.world.advance_day().unwrap();
        loaded.advance_day().unwrap();
    }
    assert_eq!(
        first.world.save_json().unwrap(),
        loaded.save_json().unwrap()
    );
}

#[test]
fn the_card_asks_for_a_standing_shipment_until_one_runs() {
    let (mut home, source) = two_regions();
    let world = &mut home.world;
    world
        .set_great_work_data(data(|works| {
            let store = works.iter_mut().find(|w| w.key == "p1_salt_store").unwrap();
            store.region = 2;
            store.goods = vec![good("salt", 5_000, Some(0.90))];
        }))
        .unwrap();
    world.select_great_work("p1_salt_store").unwrap();
    // The salt of the fixture is less than the card's 1 t: make it 1 t.
    while salt_ug(world, HOME_REGION) < 1000 * KG {
        step(world, home.mine);
    }
    let shown = world.great_work_guidance().unwrap().unwrap().step.unwrap();
    assert_eq!(
        (shown.code, shown.item.as_str(), shown.region, shown.to),
        (GuidanceCode::ShipStanding, "salt", HOME_REGION, Some(2))
    );
    let id = world
        .add_standing_shipment(
            HOME_REGION,
            2,
            RouteKind::Road,
            &source,
            StandingRule::Above { grams: 0 },
        )
        .unwrap();
    let shown = world.great_work_guidance().unwrap().unwrap().step.unwrap();
    assert_ne!(shown.code, GuidanceCode::ShipStanding);
    world.set_standing_paused(id, true).unwrap();
    let shown = world.great_work_guidance().unwrap().unwrap().step.unwrap();
    assert_eq!(shown.code, GuidanceCode::ShipStanding);
}
