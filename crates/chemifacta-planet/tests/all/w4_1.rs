//! W4.1: open special orders are capped per city by the slot settings
//! (provisional: region 1 keeps the founding market's 6, the other cities 3).
//! A city's market opens only with a base in its region (the W3 rule).
//! Region 1 gives the same results as under the pre-W4.1 rule (every city
//! capped like the founding market; tests/w4.rs runs the fixture with it).
use crate::support;

use chemifacta_economy::{Economy, OrderState};
use chemifacta_planet::*;
use serde_json::Value;
use support::*;

fn city_cap(world: &World, region: RegionNumber) -> Option<u64> {
    let economy = serde_json::to_value(world.economy()).unwrap();
    let settings = &economy["state"]["cities"][region.to_string()]["settings"];
    assert!(settings.is_object(), "no city market in region {region}");
    settings
        .get("maximum_active_orders")
        .map(|n| n.as_u64().unwrap())
}

fn open_orders(economy: &Economy, region: u32) -> usize {
    economy
        .player_view()
        .orders
        .into_iter()
        .filter(|o| {
            o.region == region && matches!(o.state, OrderState::Offered | OrderState::Accepted)
        })
        .count()
}

fn home_orders(economy: &Economy) -> Vec<chemifacta_economy::OrderView> {
    economy
        .player_view()
        .orders
        .into_iter()
        .filter(|o| o.region == 1)
        .collect()
}

/// Region 2 established, region 3 surveyed but without a base.
fn port_and_surveyed_hills(config: PlanetConfig) -> World {
    let mut world = planet_with_config(config, Economy::new(12).unwrap(), SEED);
    open(&mut world, 2, BaseKind::FactorySite);
    world.send_expedition(3).unwrap();
    advance_until(&mut world, |w| {
        w.knowledge().region(3).unwrap().stage == KnowledgeStage::Surveyed
    });
    world
}

#[test]
fn the_slot_caps_are_six_at_home_and_three_elsewhere() {
    let config = PlanetConfig::bundled().unwrap();
    let caps: Vec<_> = (1..=6)
        .map(|n| {
            config
                .slot(n)
                .unwrap()
                .market
                .as_ref()
                .unwrap()
                .maximum_active_orders
        })
        .collect();
    assert_eq!(caps, [6, 3, 3, 3, 3, 3].map(Some));
    // Slot 1 must equal the founding market's cap; caps stay within 1..=20.
    let text = include_str!("../../../../data/planet/planet.toml");
    for (from, to) in [
        ("maximum_active_orders = 6", "maximum_active_orders = 5"),
        ("maximum_active_orders = 3", "maximum_active_orders = 0"),
        ("maximum_active_orders = 3", "maximum_active_orders = 21"),
    ] {
        let changed = text.replacen(from, to, 1);
        assert_ne!(changed, text);
        assert!(PlanetConfig::from_toml(&changed).is_err(), "{to}");
    }
    // Without the field (slot settings before W4.1) the config still loads.
    let before = text.replace("maximum_active_orders = 6\n", "");
    let before = before.replace("maximum_active_orders = 3\n", "");
    assert!(PlanetConfig::from_toml(&before).is_ok());
}

#[test]
fn city_caps_change_no_result_of_region_one() {
    let mut world = port_and_surveyed_hills(PlanetConfig::bundled().unwrap());
    let mut before = port_and_surveyed_hills(config_before_w4_1());
    // The W3 rule: a market opens with the first base, not with a survey.
    for w in [&world, &before] {
        let economy = w.economy();
        assert!(economy.has_city_market(2));
        assert!((3..=6).all(|n| !economy.has_city_market(n)));
    }
    assert_eq!(city_cap(&world, 2), Some(3));
    assert_eq!(city_cap(&before, 2), None);
    world.establish(3, BaseKind::ResearchStation).unwrap();
    before.establish(3, BaseKind::ResearchStation).unwrap();
    assert_eq!(city_cap(&world, 3), Some(3));
    assert!((4..=6).all(|n| !world.economy().has_city_market(n)));
    for _ in 0..3 {
        world.advance_day().unwrap();
        before.advance_day().unwrap();
    }
    // Every region and region 1's market, merchant, orders and money are
    // those of the pre-W4.1 rule.
    for n in [1, 2, 3] {
        assert_eq!(
            region_bytes(&world, n),
            region_bytes(&before, n),
            "region {n}"
        );
    }
    let (mut a, mut b) = (world.economy().clone(), before.economy().clone());
    assert_eq!(a.funds(), b.funds());
    // The caps bind only after a few order intervals: run the two economies
    // on (no factories; the planet day adds nothing to the orders).
    let mut most = [0; 4];
    for _ in 0..200 {
        a.advance_day(0).unwrap();
        b.advance_day(0).unwrap();
        assert_eq!(home_orders(&a), home_orders(&b));
        assert_eq!(a.market_view(), b.market_view());
        assert_eq!(a.export_view(), b.export_view());
        assert_eq!(a.funds(), b.funds());
        for n in [2, 3] {
            assert!(open_orders(&a, n) <= 3, "region {n}");
            most[n as usize] = most[n as usize].max(open_orders(&a, n));
            assert_eq!(a.market_view_in(n).unwrap(), b.market_view_in(n).unwrap());
        }
    }
    assert_eq!(most[2..], [3, 3]);
    assert!(
        (2..=3).any(|n| open_orders(&b, n) > 3),
        "the old rule allowed six"
    );
}

#[test]
fn saves_before_w4_1_keep_the_founding_cap_and_new_saves_round_trip() {
    let before = port_and_surveyed_hills(config_before_w4_1());
    // A planet saved before W4.1: its embedded slot settings have no cap, so
    // a city opened after loading keeps the founding market's cap.
    let mut loaded = World::load_json(&before.save_json().unwrap()).unwrap();
    loaded.establish(3, BaseKind::ResearchStation).unwrap();
    assert_eq!(city_cap(&loaded, 3), None);
    // The bundled caps are saved with the planet and the city.
    let world = port_and_surveyed_hills(PlanetConfig::bundled().unwrap());
    let bytes = world.save_json().unwrap();
    let save: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        save["config"]["slots"][1]["market"]["maximum_active_orders"],
        3
    );
    let reloaded = World::load_json(&bytes).unwrap();
    assert_eq!(reloaded.save_json().unwrap(), bytes);
    assert_eq!(city_cap(&reloaded, 2), Some(3));
}
