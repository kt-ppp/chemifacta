//! MET3b-2: the planet-wide test. The pyrites cinder of the pyrite lead chamber of region 3
//! travels to the arid plateau (region 6), where the dry copper smelter charges it as its iron
//! flux (the plateau's own ironstone cannot bring the chalcopyrite slag into the printed
//! ranges). Mass moves across the boundary only: every audit balances, the same days repeat
//! exactly, and the blister the smelter makes carries the ore's silver into the warehouse.
use super::met2b31_cinder_flux::{ARID, HILLS, keep_cinder, planet};
use chemifacta_economy::regional::{
    CINDER_CARGO, ShipmentSource,
    mine::MineOutput,
    works::{BLISTER_COPPER, IronFlux, LotKey, RoastAir, WorksKind},
};
use chemifacta_planet::*;
use chemifacta_world::Mineral;

/// The region the plateau's river sand passes through (region 5's only road is to it).
const RELAY: u32 = 2;

fn deposit_of(world: &World, n: u32, mineral: Mineral) -> chemifacta_world::DepositId {
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .map(|d| d.id)
        .unwrap_or_else(|| panic!("region {n} has no {mineral:?}"))
}

/// The warehouse's lots of region `n` (`only_received`: only the lots received from other
/// regions) with their mass in kg.
fn lots_of(world: &World, n: u32, only_received: bool) -> Vec<(String, f64)> {
    world
        .region(n)
        .unwrap()
        .industry()
        .warehouse_lots()
        .into_iter()
        .filter(|(k, _)| matches!(k, LotKey::Received(_)) == only_received)
        .map(|(k, y)| {
            (
                k.code(),
                y.stock.entries().values().map(|m| m.0).sum::<u128>() as f64 / 1e9,
            )
        })
        .collect()
}

fn send_lot(world: &mut World, from: u32, to: u32, key: String, kg: f64) {
    let source = ShipmentSource::DepotLot { key };
    if world
        .send(from, to, RouteKind::Road, source.clone(), kg)
        .is_err()
    {
        world
            .send(from, to, RouteKind::Sea, source, kg)
            .expect("a road or a sea route");
    }
}

/// Mines of `minerals` in region `n` digging whole lots for four days, their yards moved to the
/// warehouse; then up to `kg` of each lot (half of what it holds at most) is carried along
/// `path` (the regions after `n`, the plateau last), lots received on the way forwarded whole.
fn mine_and_ship(world: &mut World, n: u32, minerals: &[Mineral], kg: f64, path: &[u32]) {
    let mut ids = Vec::new();
    for &mineral in minerals {
        let d = deposit_of(world, n, mineral);
        ids.push(world.build_mine(n, d, 3_000_000).unwrap());
    }
    world
        .with_region(n, |_, industry, _| {
            for id in &ids {
                let _ = industry.set_mine_output(*id, MineOutput::Lots);
            }
            Ok(())
        })
        .unwrap();
    for _ in 0..4 {
        world.advance_day().unwrap();
    }
    world
        .with_region(n, |_, industry, _| {
            for id in &ids {
                if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                    industry.move_mine_yard_to_depot(*id)?;
                }
            }
            Ok(())
        })
        .unwrap();
    let mut here = n;
    for (i, &next) in path.iter().enumerate() {
        for (key, have_kg) in lots_of(world, here, i > 0) {
            let amount = if i == 0 {
                kg.min(have_kg * 0.5)
            } else {
                have_kg
            };
            send_lot(world, here, next, key, amount.max(0.001));
        }
        arrive(world);
        here = next;
    }
}

fn arrive(world: &mut World) {
    for _ in 0..120 {
        if world.network().shipments().is_empty() {
            return;
        }
        world.advance_day().unwrap();
    }
    panic!("the shipments did not arrive");
}

/// The cinder travels from region 3 to region 6, a smelter in region 6 runs `days` days on it.
fn run(days: u32) -> (World, u64) {
    let mut world = planet();
    world.send_expedition(RELAY).unwrap();
    while world.knowledge().region(RELAY).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(RELAY, BaseKind::FactorySite).unwrap();
    keep_cinder(&mut world);
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    let kept = world
        .region(HILLS)
        .unwrap()
        .industry()
        .cinder_grams()
        .unwrap();
    let kg = kept as f64 / 1000.0 / 2.0;
    world
        .send(
            HILLS,
            ARID,
            RouteKind::Road,
            ShipmentSource::Depot {
                cargo: CINDER_CARGO.into(),
            },
            kg,
        )
        .unwrap();
    for _ in 0..60 {
        let report = world.advance_day().unwrap();
        if report.arrivals.iter().any(|a| a.cargo == CINDER_CARGO) {
            break;
        }
    }
    let arrived = world
        .region(ARID)
        .unwrap()
        .industry()
        .cinder_micrograms()
        .unwrap();
    assert!(arrived > 0, "the cinder reached the plateau");
    // The plateau's own ore, the river sand of region 5, the limestone and coal of the home
    // region, all dug by mines and carried by road.
    mine_and_ship(&mut world, ARID, &[Mineral::Chalcopyrite], 0.0, &[]);
    mine_and_ship(
        &mut world,
        5,
        &[Mineral::RiverSand],
        1500.0,
        &[RELAY, HILLS, ARID],
    );
    mine_and_ship(
        &mut world,
        HILLS,
        &[Mineral::Limestone, Mineral::Coal],
        800.0,
        &[ARID],
    );
    let position = world.region(ARID).unwrap().region().truth().cities()[0].position;
    let id = world
        .build_works(
            ARID,
            WorksKind::CopperSmelterWorks,
            position,
            10_000,
            None,
            None,
        )
        .unwrap();
    world
        .set_copper_smelter_flux(ARID, id, IronFlux::Cinder, RoastAir::Richest)
        .unwrap();
    for d in 0..days {
        world.advance_day().unwrap();
        assert!(
            world.conservation_audit().unwrap().balanced,
            "planet audit, day {d}"
        );
        let industry = world.region(ARID).unwrap().industry();
        assert!(
            industry.works_audit().unwrap().balanced,
            "works audit, day {d}"
        );
    }
    (world, id)
}

#[test]
fn the_plateau_smelter_runs_on_the_cinder_carried_from_region_3_and_balances() {
    let (world, id) = run(5);
    let w = &world.region(ARID).unwrap().industry().works()[&id];
    assert!(w.reason.is_none(), "{:?}", w.reason);
    let rec = w.last.as_ref().unwrap().copper_smelter.clone().unwrap();
    assert_eq!(rec.iron_flux_kind, IronFlux::Cinder);
    assert!(rec.iron_flux_kg > 0.0 && rec.blister_kg > 0.0, "{rec:?}");
    assert!(rec.slag_checks.iter().all(|c| c.within), "{rec:?}");
    assert!(
        world
            .region(ARID)
            .unwrap()
            .industry()
            .works_item_kg(BLISTER_COPPER)
            .unwrap()
            > 0.0
    );
}

#[test]
fn thirty_days_on_the_cinder_balance_and_repeat_exactly() {
    let (a, _) = run(30);
    let (b, _) = run(30);
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    assert!(a.conservation_audit().unwrap().balanced);
}

#[test]
fn the_silver_comparison_credits_silver_only_for_an_assayed_lead() {
    let mut world = planet();
    // The home region's coal is surveyed and analysed by `planet()`.
    let unassayed = world.compare_silver_sites(HOME_REGION, None).unwrap();
    let assayed = world
        .compare_silver_sites(HOME_REGION, Some(300.0))
        .unwrap();
    let _ = &mut world;
    assert!(!unassayed.assayed && assayed.assayed);
    if unassayed.unestimated {
        // No carbonized coal at hand: the comparison says so and gives no estimate.
        assert!(assayed.sites.iter().all(|s| s.estimate.is_none()));
        return;
    }
    let u = unassayed
        .sites
        .iter()
        .find_map(|s| s.estimate.as_ref())
        .expect("an estimate");
    let a = assayed
        .sites
        .iter()
        .find_map(|s| s.estimate.as_ref())
        .expect("an estimate");
    assert!(!u.costs.contains_key("credit:silver"));
    assert!(a.costs["credit:silver"] < 0.0);
    // The silver's credit lowers the cost; the break-even content is read without an assay.
    assert!(a.total_cost_per_t < u.total_cost_per_t);
    let be = u.break_even_g_per_t.expect("a break-even content");
    assert!(be > 0.0 && be < 20_000.0, "{be}");
    // At the break-even content the silver covers the rest.
    let at = world
        .compare_silver_sites(HOME_REGION, Some(be))
        .unwrap()
        .sites
        .iter()
        .find(|s| s.site == unassayed.sites[0].site)
        .and_then(|s| s.estimate.clone());
    if let Some(at) = at {
        assert!(
            at.total_cost_per_t.abs() < 0.02 * at.costs["raw:lead_bullion"],
            "{at:?}"
        );
    }
    let sum: f64 = a.costs.values().sum();
    assert!((sum - a.total_cost_per_t).abs() < 1e-6 * sum.abs().max(1.0));
}
