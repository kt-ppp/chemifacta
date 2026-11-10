//! T1b (docs/logistics/T1b.md): land links under the water of the day are
//! closed to new freight (pipelines run under water), the day's routes
//! avoid them, a lot waits when no open route is left, the saved network
//! follows a fresh public map without touching what lots on their way use,
//! and a line is planned against the water the caller gives.
use std::collections::BTreeSet;

use chemifacta_logistics::*;
use chemifacta_world::{Cell, Region, RegionTruth};

fn standard() -> Region {
    Region::generate(0x4348454d).unwrap()
}
fn node(world: &RegionTruth, id: u32, cell: Cell) -> Node {
    Node {
        id: NodeId(id),
        position: world.terrain().position(cell).unwrap(),
    }
}
fn request(cargo: &str, grams: u64, from: u32, to: u32) -> FreightRequest {
    FreightRequest {
        from: NodeId(from),
        to: NodeId(to),
        cargo: cargo.into(),
        amount: Grams(grams),
        metric: RouteMetric::Cost,
    }
}
fn balanced(state: &LogisticsState) {
    assert!(
        state
            .conservation_audit()
            .unwrap()
            .values()
            .all(CargoBalance::is_balanced)
    );
}
/// A dry, flat row of 7 cells (wagonway grade) of the standard region.
fn dry_row(world: &RegionTruth, catalog: &Catalog) -> Vec<Cell> {
    let terrain = world.terrain();
    let water = WaterSurface::of(world).unwrap();
    let start = terrain
        .cells()
        .find(|c| {
            c.x + 6 < terrain.side()
                && c.z + 1 < terrain.side()
                && (0..=6).all(|k| {
                    let p = Cell { x: c.x + k, z: c.z };
                    !water.wet(terrain.elevation_mm(p).unwrap())
                        && (k == 6 || {
                            let q = Cell {
                                x: c.x + k + 1,
                                z: c.z,
                            };
                            let mut n = Network::default();
                            n.add_node(node(world, 0, p)).unwrap();
                            n.add_node(node(world, 1, q)).unwrap();
                            n.add_link(
                                world,
                                catalog,
                                LinkPlan {
                                    id: LinkId(0),
                                    a: NodeId(0),
                                    b: NodeId(1),
                                    mode: TransportMode::Wagonway,
                                    path: vec![p, q],
                                },
                            )
                            .is_ok()
                        })
                })
        })
        .unwrap();
    (0..=6)
        .map(|k| Cell {
            x: start.x + k,
            z: start.z,
        })
        .collect()
}
/// Nodes 0 and 1 at the ends of the row joined by a road (link 1), a
/// wagonway (line links from 100) and a brine pipeline (from 200).
fn three_ways() -> (Region, LogisticsState, Vec<LinkId>, Vec<LinkId>) {
    let region = standard();
    let world = region.truth();
    let catalog = Catalog::bundled().unwrap();
    let row = dry_row(world, &catalog);
    let mut network = Network::default();
    network.add_node(node(world, 0, row[0])).unwrap();
    network.add_node(node(world, 1, row[6])).unwrap();
    network
        .add_link(
            world,
            &catalog,
            LinkPlan {
                id: LinkId(1),
                a: NodeId(0),
                b: NodeId(1),
                mode: TransportMode::Road,
                path: row.clone(),
            },
        )
        .unwrap();
    let mut state = LogisticsState::new(catalog.clone(), network).unwrap();
    let mut lines = Vec::new();
    for (mode, cargo, first) in [
        (TransportMode::Wagonway, None, 100),
        (TransportMode::Pipeline, Some("brine"), 200),
    ] {
        let plan = plan_line(
            world,
            &catalog,
            state.network(),
            mode,
            cargo,
            NodeId(0),
            NodeId(1),
            first,
            first,
        )
        .unwrap();
        state
            .add_line(world, &plan.nodes, &plan.links, cargo)
            .unwrap();
        lines.push(plan.links.iter().map(|l| l.id).collect::<Vec<_>>());
    }
    let pipe = lines.pop().unwrap();
    let wagonway = lines.pop().unwrap();
    (region, state, wagonway, pipe)
}
/// The highest trace point of the row: water just above it covers it.
fn top_of(state: &LogisticsState) -> u32 {
    state
        .network()
        .links()
        .values()
        .flat_map(|l| l.trace.iter().map(|p| p.elevation_mm))
        .max()
        .unwrap()
}

#[test]
fn water_closes_land_links_and_not_pipes() {
    let (region, state, wagonway, pipe) = three_ways();
    // M11's surface from the world's own lakes and sea.
    let water = WaterSurface::of(region.truth()).unwrap();
    assert!(!water.levels_mm().is_empty());
    let terrain = region.truth().terrain();
    let lake = &region.truth().lakes()[0];
    let level = terrain
        .lake_geometry(lake.stock.water)
        .unwrap()
        .surface_elevation_mm;
    assert!(water.wet(level - 1) && !water.wet(level));
    assert!(state.network().submerged_links(&water).is_empty());
    // Water just over the row: the road and the wagonway are under it, the
    // pipeline is not closed (M11: pipes run under water).
    let flood = WaterSurface::new([top_of(&state) + 1]);
    let closed = state.network().submerged_links(&flood);
    let mut land = wagonway.clone();
    land.push(LinkId(1));
    assert_eq!(closed, land.iter().copied().collect::<BTreeSet<_>>());
    assert!(pipe.iter().all(|l| !closed.contains(l)));
    // Water just at the lowest point closes the links through it only.
    let low = state
        .network()
        .links()
        .values()
        .flat_map(|l| l.trace.iter().map(|p| p.elevation_mm))
        .min()
        .unwrap();
    let partial = state
        .network()
        .submerged_links(&WaterSurface::new([low + 1]));
    assert!(partial.contains(&LinkId(1)) && !partial.is_empty());
    assert!(
        state
            .network()
            .submerged_links(&WaterSurface::new([low]))
            .is_empty()
    );
}

#[test]
fn routes_avoid_closed_links_and_a_lot_waits_when_none_is_open() {
    let (_, mut state, wagonway, _) = three_ways();
    state
        .deposit(NodeId(0), "limestone", Grams(5_000_000))
        .unwrap();
    let lot = request("limestone", 1_000_000, 0, 1);
    let legs = |q: &RouteQuote| q.legs.iter().map(|l| l.link).collect::<Vec<_>>();
    // Nothing closed: the same route as `route`, the wagonway.
    let open = state
        .network()
        .route_avoiding(state.catalog(), &lot, &Default::default(), &BTreeSet::new())
        .unwrap();
    assert_eq!(open, state.network().route(state.catalog(), &lot).unwrap());
    assert_eq!(legs(&open), wagonway);
    // The wagonway closed: the road, dearer.
    let closed: BTreeSet<_> = wagonway.iter().copied().collect();
    let id = state.dispatch_avoiding(&lot, &closed).unwrap();
    let shipment = &state.shipments()[&id];
    assert_eq!(legs(&shipment.quote), vec![LinkId(1)]);
    assert!(shipment.quote.cost_microcredits > open.cost_microcredits);
    // Both closed: no route; the state is unchanged (the lot waits).
    let mut all = closed.clone();
    all.insert(LinkId(1));
    let before = state.save_json().unwrap();
    assert_eq!(
        state.dispatch_avoiding(&lot, &all),
        Err(LogisticsError::NoRoute)
    );
    assert_eq!(state.save_json().unwrap(), before);
    // The detour around a full link keeps out of closed links too: with the
    // wagonway closed, lots fill the road for the day, then wait.
    let road = state.network().links()[&LinkId(1)].capacity_grams_per_day;
    state
        .deposit(NodeId(0), "limestone", Grams(2 * road))
        .unwrap();
    let mut sent = 1;
    let refusal = loop {
        match state.dispatch_avoiding(&lot, &closed) {
            Ok(id) => {
                assert_eq!(legs(&state.shipments()[&id].quote), vec![LinkId(1)]);
                sent += 1;
            }
            Err(e) => break e,
        }
    };
    assert_eq!(refusal, LogisticsError::Capacity);
    assert!(sent * state.shipments()[&id].quote.legs[0].load_grams <= road);
    let before = state.save_json().unwrap();
    assert_eq!(
        state.dispatch_avoiding(&lot, &closed),
        Err(LogisticsError::Capacity)
    );
    assert_eq!(state.save_json().unwrap(), before);
    // Open again: the wagonway.
    let reopened = state.dispatch_avoiding(&lot, &BTreeSet::new()).unwrap();
    assert_eq!(legs(&state.shipments()[&reopened].quote), wagonway);
    balanced(&state);
    // Saved lots on a closed link load (their legs are quoted link by link).
    assert_eq!(
        LogisticsState::load_json(&state.save_json().unwrap())
            .unwrap()
            .save_json()
            .unwrap(),
        state.save_json().unwrap()
    );
}

#[test]
fn the_saved_network_follows_the_map_but_keeps_what_lots_use() {
    let region = standard();
    let world = region.truth();
    let catalog = Catalog::bundled().unwrap();
    let row = dry_row(world, &catalog);
    let road = |id: u32, a: u32, b: u32, path: Vec<Cell>| LinkPlan {
        id: LinkId(id),
        a: NodeId(a),
        b: NodeId(b),
        mode: TransportMode::Road,
        path,
    };
    // Saved: nodes 0..=3 on the row; roads 1 (0-1), 2 (1-2), 3 (2-3), a
    // public pipe 4 (0-3) and a player's line link 500 (0-1).
    let mut saved = Network::default();
    for (id, k) in [(0, 0), (1, 2), (2, 4), (3, 6)] {
        saved.add_node(node(world, id, row[k])).unwrap();
    }
    saved
        .add_link(world, &catalog, road(1, 0, 1, row[0..=2].to_vec()))
        .unwrap();
    saved
        .add_link(world, &catalog, road(2, 1, 2, row[2..=4].to_vec()))
        .unwrap();
    saved
        .add_link(world, &catalog, road(3, 2, 3, row[4..=6].to_vec()))
        .unwrap();
    saved
        .add_dedicated_link(
            world,
            &catalog,
            LinkPlan {
                id: LinkId(4),
                a: NodeId(0),
                b: NodeId(3),
                mode: TransportMode::Pipeline,
                path: row.clone(),
            },
            Some("brine".into()),
        )
        .unwrap();
    saved
        .add_link(world, &catalog, road(500, 0, 1, row[0..=2].to_vec()))
        .unwrap();
    let public = |id: LinkId| id.0 < 500;
    let mut state = LogisticsState::new(catalog.clone(), saved.clone()).unwrap();
    // A lot on its way over road 2.
    state.deposit(NodeId(1), "salt", Grams(1_000)).unwrap();
    let lot = state.dispatch(&request("salt", 1_000, 1, 2)).unwrap();
    assert_eq!(state.shipments()[&lot].quote.legs[0].link, LinkId(2));
    // Today's map: road 1 goes another way (a detour through the next row),
    // road 2 likewise (but in use), road 3 and the pipe are gone, road 5
    // (0-3) and node 4 are new.
    let detour = |a: usize, b: usize| -> Vec<Cell> {
        let up = |c: Cell| Cell { x: c.x, z: c.z + 1 };
        let mut path = vec![row[a]];
        path.extend((a..=b).map(|k| up(row[k])));
        path.push(row[b]);
        path
    };
    let mut map = Network::default();
    for (id, k) in [(0, 0), (1, 2), (2, 4), (3, 6)] {
        map.add_node(node(world, id, row[k])).unwrap();
    }
    map.add_node(node(
        world,
        4,
        Cell {
            x: row[3].x,
            z: row[3].z + 1,
        },
    ))
    .unwrap();
    let mut current = map.clone();
    let mut accepted = Vec::new();
    for plan in [
        road(1, 0, 1, detour(0, 2)),
        road(2, 1, 2, detour(2, 4)),
        road(5, 0, 3, row.clone()),
    ] {
        let id = plan.id;
        if current.add_link(world, &catalog, plan).is_ok() {
            accepted.push(id);
        }
    }
    assert_eq!(accepted, vec![LinkId(1), LinkId(2), LinkId(5)]);
    let before = state.clone();
    let kept = state.refresh_links(&current, public).unwrap();
    let links = state.network().links();
    // Added and replaced as today's map has them.
    assert!(links.contains_key(&LinkId(5)) && state.network().nodes().contains_key(&NodeId(4)));
    assert_ne!(links[&LinkId(1)], saved.links()[&LinkId(1)]);
    assert_eq!(links[&LinkId(1)], current.links()[&LinkId(1)]);
    // In use: kept in its saved form and returned (closed to new freight).
    assert_eq!(links[&LinkId(2)], saved.links()[&LinkId(2)]);
    assert!(kept.contains(&LinkId(2)));
    // A vanished road is removed; a vanished public pipe stays (open).
    assert!(!links.contains_key(&LinkId(3)) && !kept.contains(&LinkId(3)));
    assert!(links.contains_key(&LinkId(4)) && !kept.contains(&LinkId(4)));
    // The player's line is not touched; no node is removed.
    assert_eq!(links[&LinkId(500)], saved.links()[&LinkId(500)]);
    assert!(
        saved
            .nodes()
            .keys()
            .all(|n| state.network().nodes().contains_key(n))
    );
    // The lot is unchanged and the state round-trips.
    assert_eq!(state.shipments(), before.shipments());
    assert_eq!(state.reservations(), before.reservations());
    balanced(&state);
    let bytes = state.save_json().unwrap();
    assert_eq!(
        LogisticsState::load_json(&bytes)
            .unwrap()
            .save_json()
            .unwrap(),
        bytes
    );
    // Refreshing again is idempotent while the lot is on its way.
    let mut again = state.clone();
    assert_eq!(again.refresh_links(&current, public).unwrap(), kept);
    assert_eq!(again, state);
    // When the lot has arrived, road 2 takes today's form.
    while !state.shipments().is_empty() {
        state.advance_day().unwrap();
    }
    let kept = state.refresh_links(&current, public).unwrap();
    assert!(kept.is_empty());
    assert_eq!(
        state.network().links()[&LinkId(2)],
        current.links()[&LinkId(2)]
    );
    // A map that moves a node, or holds a line's link, is refused: nothing
    // changes.
    let before = state.clone();
    let mut moved = Network::default();
    moved.add_node(node(world, 0, row[1])).unwrap();
    assert!(state.refresh_links(&moved, public).is_err());
    assert_eq!(state, before);
    let mut with_line = current.clone();
    with_line
        .add_link(world, &catalog, road(600, 0, 1, row[0..=2].to_vec()))
        .unwrap();
    assert!(state.refresh_links(&with_line, public).is_err());
    assert_eq!(state, before);
}

#[test]
fn a_line_is_planned_against_the_water_the_caller_gives() {
    // A regional runtime keeps its lake water in the environment, so its
    // world's lakes hold none: the caller gives the day's surface.
    let mut region = standard();
    let terrain = region.truth().terrain().clone();
    let level = terrain
        .lake_geometry(region.truth().lakes()[0].stock.water)
        .unwrap()
        .surface_elevation_mm;
    region.delegate_water().unwrap();
    let world = region.truth();
    assert!(terrain.sea_level_mm().is_none());
    assert!(WaterSurface::of(world).unwrap().levels_mm().is_empty());
    let catalog = Catalog::bundled().unwrap();
    // Two neighbouring cells under the lake, within the wagonway's grade.
    let (a, b) = terrain
        .cells()
        .filter(|c| c.x + 1 < terrain.side())
        .map(|c| (c, Cell { x: c.x + 1, z: c.z }))
        .find(|&(p, q)| {
            let (hp, hq) = (
                terrain.elevation_mm(p).unwrap(),
                terrain.elevation_mm(q).unwrap(),
            );
            hp < level && hq < level && hp.abs_diff(hq) * 1000 / 250_000 < 20
        })
        .unwrap();
    let mut network = Network::default();
    network.add_node(node(world, 0, a)).unwrap();
    network.add_node(node(world, 1, b)).unwrap();
    let plan = |water: &WaterSurface| {
        plan_line_with_water(
            world,
            water,
            &catalog,
            &network,
            TransportMode::Wagonway,
            None,
            NodeId(0),
            NodeId(1),
            10,
            10,
        )
    };
    // Without water the delegated world would let a wagonway into the lake.
    assert!(
        plan_line(
            world,
            &catalog,
            &network,
            TransportMode::Wagonway,
            None,
            NodeId(0),
            NodeId(1),
            10,
            10
        )
        .is_ok()
    );
    let water = WaterSurface::new([level]);
    assert_eq!(plan(&water), Err(LogisticsError::NoRoute));
    // A pipeline may be planned there.
    assert!(
        plan_line_with_water(
            world,
            &water,
            &catalog,
            &network,
            TransportMode::Pipeline,
            Some("brine"),
            NodeId(0),
            NodeId(1),
            10,
            10
        )
        .is_ok()
    );
}
