//! MET1d-3: hauling inside a region (the warehouse's items lie where they
//! were made or dug, the works pay the cart-road freight from there),
//! ore, limestone, fuel and pig iron between regions, and the location
//! comparison of ironmaking (cold and hot blast, charcoal and coke).
use crate::cpu_time::CpuTimer;
use std::collections::BTreeSet;

use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        ShipmentSource,
        mine::MineOutput,
        works::{self, FurnaceFuel, FurnaceInput, LotKey, WorksKind},
    },
};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{DepositId, Mineral, Position};

fn surveyed(world: &mut World, n: RegionNumber) {
    world.send_expedition(n).unwrap();
    while world.knowledge().region(n).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(n, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), n).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(n, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
}

fn planet(regions: &[RegionNumber]) -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "MET1d-3 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    for &n in regions {
        surveyed(&mut world, n);
    }
    world
}

fn deposit(world: &World, n: RegionNumber, mineral: Mineral) -> DepositId {
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}

fn city(world: &World, n: RegionNumber) -> Position {
    world.region(n).unwrap().region().truth().cities()[0].position
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for s in world.regions().values() {
        let audit = s.industry().works_audit().unwrap();
        assert!(audit.balanced, "works account {}", audit.max_relative_error);
    }
}

/// Lots-only mines of ore, limestone and coal in region 3.
fn mines(world: &mut World) -> Vec<u64> {
    let ore = world
        .build_mine(3, deposit(world, 3, Mineral::Hematite), 12_000_000)
        .unwrap();
    let lime = world
        .build_mine(3, deposit(world, 3, Mineral::Limestone), 12_000_000)
        .unwrap();
    let coal = world
        .build_mine(3, deposit(world, 3, Mineral::Coal), 12_000_000)
        .unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(lime, MineOutput::Lots)?;
            industry.set_mine_output(coal, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    vec![ore, lime, coal]
}

fn move_yards(world: &mut World, mines: &[u64]) {
    world
        .with_region(3, |_, industry, _| {
            for id in mines {
                if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                    industry.move_mine_yard_to_depot(*id)?;
                }
            }
            Ok(())
        })
        .unwrap();
}

fn transport_spent(world: &World) -> u64 {
    world
        .economy()
        .player_view()
        .ledger
        .iter()
        .filter(|e| e.category == LedgerCategory::Transport)
        .map(|e| e.amount.unsigned_abs())
        .sum()
}

/// Coke ovens at `at` fed by region 3's coal for `days` days: the ovens'
/// freight on their last day.
fn ovens_at(at: Position, days: u32) -> (World, u64, u64) {
    let mut world = planet(&[3]);
    let ids = mines(&mut world);
    for _ in 0..2 {
        world.advance_day().unwrap();
    }
    move_yards(&mut world, &ids);
    let ovens = world
        .build_works(3, WorksKind::CokeOvens, at, 3_000_000, None, None)
        .unwrap();
    for _ in 0..days {
        world.advance_day().unwrap();
        audits(&world);
    }
    let last = world.region(3).unwrap().industry().works()[&ovens]
        .last
        .clone()
        .expect("the ovens worked");
    (world, ovens, last.haul_silver)
}

#[test]
fn works_pay_the_haul_from_where_their_materials_lie() {
    let probe = planet(&[3]);
    let coal_at = probe
        .region(3)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Coal)
        .unwrap()
        .position;
    let (world, ovens, at_city) = ovens_at(city(&probe, 3), 2);
    let (near, near_ovens, at_coal) = ovens_at(coal_at, 2);
    // The coal lies at the mine: ovens at the coal field haul less.
    assert!(at_city > 0, "coal hauled from the mine to the city");
    assert!(at_coal < at_city, "near the coal: {at_coal} < {at_city}");
    // The day's freight is booked as transport and paid.
    assert!(transport_spent(&world) > 0);
    // The coke lies at the ovens (places, summing to the item).
    for (w, id) in [(&world, ovens), (&near, near_ovens)] {
        let industry = w.region(3).unwrap().industry();
        let places = industry.item_places(works::COKE).unwrap();
        let held = industry.works_item_kg(works::COKE).unwrap();
        let sum: f64 = places.iter().map(|p| p.kg).sum();
        assert!((sum - held).abs() <= 1e-9 * held);
        let at = industry.works()[&id].position;
        assert!(
            places
                .iter()
                .all(|p| p.position == Some(at) || p.position.is_none())
        );
    }
    // Save, load, the same next day.
    let mut world = world;
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    world.advance_day().unwrap();
    loaded.advance_day().unwrap();
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    audits(&world);
}

#[test]
fn an_old_save_keeps_its_items_at_the_city() {
    let (world, _, _) = ovens_at(city(&planet(&[3]), 3), 1);
    let industry = world.region(3).unwrap().industry();
    let coke = industry.works_item_kg(works::COKE).unwrap();
    assert!(coke > 0.0);
    // A save from before MET1d-3 has no places: strip them.
    let mut value: serde_json::Value = serde_json::from_slice(&world.save_json().unwrap()).unwrap();
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(map) => {
                map.remove("works_places");
                map.remove("place");
                map.remove("carbonized");
                for (_, x) in map.iter_mut() {
                    strip(x);
                }
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut value);
    let old = World::load_json(&serde_json::to_vec(&value).unwrap()).unwrap();
    let industry = old.region(3).unwrap().industry();
    let places = industry.item_places(works::COKE).unwrap();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].position, None, "at the city");
    assert!((places[0].kg - coke).abs() <= 1e-9 * coke);
    assert!(
        industry
            .warehouse_lots()
            .iter()
            .all(|(_, y)| y.place.is_none())
    );
    audits(&old);
}

#[test]
fn ore_coke_and_pig_iron_travel_between_regions() {
    let mut world = planet(&[2, 3]);
    let ids = mines(&mut world);
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    move_yards(&mut world, &ids);
    world
        .build_works(
            3,
            WorksKind::CokeOvens,
            city(&world, 3),
            6_000_000,
            None,
            None,
        )
        .unwrap();
    world.advance_day().unwrap();
    audits(&world);
    let industry = world.region(3).unwrap().industry();
    let ore_key = industry
        .warehouse_lots()
        .iter()
        .find(|(_, y)| y.lot.material == works::ORE_MATERIAL)
        .map(|(k, _)| k.code())
        .expect("an ore lot");
    let lime_key = industry
        .warehouse_lots()
        .iter()
        .find(|(_, y)| y.lot.material == works::LIMESTONE_MATERIAL)
        .map(|(k, _)| k.code())
        .expect("a limestone lot");
    // The quote counts the haul from the mine to the city.
    let ore = ShipmentSource::DepotLot {
        key: ore_key.clone(),
    };
    let quote = world
        .quote_shipment(3, 2, RouteKind::Road, &ore, 5_000.0)
        .unwrap();
    assert!(quote.haul_silver > 0 && quote.cost_silver > quote.haul_silver);
    let funds = world.economy().funds();
    world
        .send(3, 2, RouteKind::Road, ore.clone(), 5_000.0)
        .unwrap();
    assert_eq!(world.economy().funds(), funds - quote.cost_silver);
    world
        .send(
            3,
            2,
            RouteKind::Road,
            ShipmentSource::DepotLot { key: lime_key },
            5_000.0,
        )
        .unwrap();
    let coke = ShipmentSource::WorksItem {
        item: works::COKE.into(),
    };
    let coke_kg = world
        .region(3)
        .unwrap()
        .industry()
        .works_item_kg(works::COKE)
        .unwrap();
    world
        .send(3, 2, RouteKind::Road, coke, coke_kg / 2.0)
        .unwrap();
    audits(&world);
    // On the way: saved and loaded, the same days.
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    let mut days = 0;
    while !world.network().shipments().is_empty() && days < 90 {
        world.advance_day().unwrap();
        loaded.advance_day().unwrap();
        days += 1;
    }
    audits(&world);
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    assert!(world.network().shipments().is_empty(), "all arrived");
    let two = world.region(2).unwrap().industry();
    let received: Vec<_> = two
        .warehouse_lots()
        .into_iter()
        .filter(|(k, _)| matches!(k, LotKey::Received(_)))
        .collect();
    assert_eq!(received.len(), 2);
    assert!(received.iter().all(|(_, y)| y.place.is_none()));
    let arrived = two.works_item_kg(works::COKE).unwrap();
    assert!((arrived - coke_kg / 2.0).abs() <= 1e-6 * coke_kg);
    assert_eq!(two.item_places(works::COKE).unwrap()[0].position, None);
    // A furnace in region 2 smelts the received ore with the received coke.
    let furnace = world
        .build_works(
            2,
            WorksKind::BlastFurnace,
            city(&world, 2),
            1_000_000,
            None,
            Some(FurnaceInput {
                fuel: FurnaceFuel::Coke,
                limestone_kg_per_t: 1000,
                stove: false,
                blast_c: None,
            }),
        )
        .unwrap();
    world.advance_day().unwrap();
    audits(&world);
    let two = world.region(2).unwrap().industry();
    assert!(
        two.works()[&furnace].reason.is_none(),
        "{:?}",
        two.works()[&furnace].reason
    );
    let pig = two.works_item_kg(works::PIG_IRON).unwrap();
    assert!(pig > 0.0);
    // Pig iron goes back to region 3.
    world
        .send(
            2,
            3,
            RouteKind::Road,
            ShipmentSource::WorksItem {
                item: works::PIG_IRON.into(),
            },
            pig,
        )
        .unwrap();
    let mut days = 0;
    while !world.network().shipments().is_empty() && days < 90 {
        world.advance_day().unwrap();
        days += 1;
    }
    audits(&world);
    let three = world.region(3).unwrap().industry();
    assert!((three.works_item_kg(works::PIG_IRON).unwrap() - pig).abs() <= 1e-6 * pig);
}

fn conditions(fuel: FurnaceFuel) -> IronConditions {
    IronConditions {
        fuel,
        limestone_kg_per_t: 1000,
        hot_blast_c: 400,
    }
}

#[test]
fn the_iron_comparison_needs_analysed_ore_and_fuel_and_hot_blast_saves_fuel() {
    let mut world = planet(&[3]);
    let none = BTreeSet::new();
    // Nothing carbonized yet: not estimated.
    let c = world
        .compare_iron_sites(3, conditions(FurnaceFuel::Coke), &none)
        .unwrap();
    assert!(c.unestimated);
    assert!(!c.before.sites.is_empty());
    assert!(c.before.sites.iter().all(|s| s.estimate.is_none()));
    // The ovens carbonize the main seam: the coke is known.
    let ids = mines(&mut world);
    for _ in 0..2 {
        world.advance_day().unwrap();
    }
    move_yards(&mut world, &ids);
    world
        .build_works(
            3,
            WorksKind::CokeOvens,
            city(&world, 3),
            1_000_000,
            None,
            None,
        )
        .unwrap();
    world.advance_day().unwrap();
    let started = CpuTimer::start();
    let c = world
        .compare_iron_sites(3, conditions(FurnaceFuel::Coke), &none)
        .unwrap();
    eprintln!("coke comparison: {:?}", started.elapsed());
    assert!(!c.unestimated);
    let best = |s: &IronStage| s.sites[0].estimate.clone().expect("estimated");
    let (cold, hot) = (best(&c.before), best(&c.after));
    for e in [&cold, &hot] {
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() <= 1e-9 * sum);
        assert!(e.fuel_t_per_t > 0.0 && e.slag_t_per_t > 0.0 && e.ore_t_per_t > 1.0);
        assert!(e.costs["transport:ore"] >= 0.0);
    }
    assert!(hot.fuel_t_per_t < cold.fuel_t_per_t, "hot blast saves fuel");
    // The same inputs give the same comparison (determinism).
    assert_eq!(
        world
            .compare_iron_sites(3, conditions(FurnaceFuel::Coke), &none)
            .unwrap(),
        c
    );
    // Charcoal: not estimated until a wood is carbonized; the laboratory's
    // record counts.
    let wood = world
        .region(3)
        .unwrap()
        .region()
        .forest_wood_sample()
        .unwrap();
    let c = world
        .compare_iron_sites(3, conditions(FurnaceFuel::Charcoal), &none)
        .unwrap();
    assert!(c.unestimated);
    let lab = BTreeSet::from([format!("wood:{wood}")]);
    let c = world
        .compare_iron_sites(3, conditions(FurnaceFuel::Charcoal), &lab)
        .unwrap();
    assert!(!c.unestimated);
    let (cold, hot) = (best(&c.before), best(&c.after));
    assert!(hot.fuel_t_per_t < cold.fuel_t_per_t);
    assert!(cold.legs.iter().any(|l| l.material == "charcoal"));
}
