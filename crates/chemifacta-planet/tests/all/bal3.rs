//! BAL3: factories no longer stop in long runs. Before BAL3 a river reach
//! discharged its whole arriving volume, so the factories' daily intake
//! lowered the intake reach's holdup (one day of the river's flow) for good;
//! the three pilot trains of the home region took 202 L a day from a river
//! carrying about 13,800 L a day and were refused on day 66 to 68, and never
//! produced again (docs/economy/BAL3.md).
use crate::support;

use chemifacta_economy::regional::{IdleReason, Replenishment};
use chemifacta_industry::{Material, Origin};
use chemifacta_planet::*;
use support::*;

/// The river-intake node of every factory water feed of a region and the
/// daily water of all those lots (µg).
fn intake(world: &World, region: RegionNumber) -> (u32, u128) {
    let industry = world.region(region).unwrap().industry();
    let mut nodes = Vec::new();
    let mut daily = 0;
    for factory in industry.factories().values() {
        for feed in &factory.feeds {
            if feed.material == Material::Water && feed.source.origin == Origin::Public {
                let position = industry.logistics().network().nodes()[&feed.source.node].position;
                nodes.push(
                    industry
                        .environment()
                        .world_grid()
                        .and_then(|g| g.water_node_at(position))
                        .unwrap(),
                );
                daily += feed.daily_stock.water_mass().0;
            }
        }
    }
    nodes.dedup();
    assert_eq!(nodes.len(), 1, "one intake");
    (nodes[0], daily)
}

#[test]
fn home_factories_produce_every_day_for_a_year() {
    let mut world = planet(SEED);
    survey(&mut world, HOME_REGION);
    let ids = build_three(&mut world, HOME_REGION);
    let (node, daily) = intake(&world, HOME_REGION);
    let holdup = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .environment()
        .reach_holdup(node)
        .unwrap()
        .0;
    // The year's intake is several times the holdup: before BAL3 the intake
    // ran dry once the withdrawals summed to it.
    assert!(daily * 365 > 5 * holdup, "{daily} {holdup}");
    for day in 1..=365 {
        let report = world.advance_day().unwrap();
        let home = &report.regions[&HOME_REGION];
        assert_eq!(home.factories.len(), ids.len());
        for id in &ids {
            let f = &home.factories[id];
            for feed in &f.feeds {
                assert!(
                    !matches!(feed.replenishment, Replenishment::Refused { .. }),
                    "day {day} factory {id}: {feed:?}"
                );
            }
            if day == 1 {
                // The first lots were bought today; same-node ones arrive
                // after production.
                assert_eq!(f.idle, Some(IdleReason::Feeds));
            } else if day >= 8 {
                assert_eq!(f.idle, None, "day {day} factory {id}: {f:?}");
            }
        }
        if day == 1 {
            assert!(home.produced.is_empty());
        } else if day >= 8 {
            assert_eq!(home.produced.len(), ids.len());
        }
    }
    // Every day's withdrawal was restored from the river's flow.
    let env = world.region(HOME_REGION).unwrap().industry().environment();
    assert_eq!(env.water_nodes()[&node].stock.water_mass().0, holdup);
    let restored = World::load_json(&world.save_json().unwrap()).unwrap();
    assert_eq!(restored.save_json().unwrap(), world.save_json().unwrap());
}

#[test]
fn a_drained_intake_from_an_earlier_save_refills_and_the_factories_resume() {
    let mut world = planet(SEED);
    survey(&mut world, HOME_REGION);
    let ids = build_three(&mut world, HOME_REGION);
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    let (node, _) = intake(&world, HOME_REGION);
    // A pre-BAL3 save after day 68 holds an intake reach drained below one
    // lot. Drain it the same way (river samples are also withdrawals).
    let position = {
        let env = world.region(HOME_REGION).unwrap().industry().environment();
        let p = env.water_nodes()[&node].position;
        chemifacta_world::Position {
            x_m: u32::try_from(p.x_m).unwrap(),
            z_m: u32::try_from(p.z_m).unwrap(),
        }
    };
    let water = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .environment()
        .water_nodes()[&node]
        .stock
        .water_mass()
        .0;
    let liters = u64::try_from(water / 1_000_000_000).unwrap();
    world
        .with_region(HOME_REGION, |region, industry, _| {
            Ok(industry.extract_surface_water(
                region,
                position,
                chemifacta_world::WaterLiters(liters),
            )?)
        })
        .unwrap();
    let saved = World::load_json(&world.save_json().unwrap()).unwrap();
    assert_eq!(saved, world);
    world = saved;
    // Today the intake is short (the lots of today are refused) and the
    // river refills the reach; tomorrow's lots are bought and from then on
    // every factory produces.
    let report = world.advance_day().unwrap();
    let refused = report.regions[&HOME_REGION]
        .factories
        .values()
        .flat_map(|f| &f.feeds)
        .any(|f| matches!(f.replenishment, Replenishment::Refused { .. }));
    assert!(refused);
    let holdup = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .environment()
        .reach_holdup(node)
        .unwrap()
        .0;
    assert_eq!(
        world
            .region(HOME_REGION)
            .unwrap()
            .industry()
            .environment()
            .water_nodes()[&node]
            .stock
            .water_mass()
            .0,
        holdup
    );
    let mut running = 0;
    for _ in 0..5 {
        let report = world.advance_day().unwrap();
        running = report.regions[&HOME_REGION].produced.len();
    }
    assert_eq!(running, ids.len());
}
