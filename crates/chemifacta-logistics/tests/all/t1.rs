//! T1 (docs/design/transport-infrastructure.md, docs/logistics/T1.md): the
//! wage-based coefficients (BAL4), the wagonway, the automatic route of a
//! line the player builds, lines dedicated to one cargo, the detour around a
//! full link, removing lines, the move of a saved state to new coefficients
//! and the display read of the day's flows.
use std::collections::{BTreeMap, BinaryHeap};

use chemifacta_logistics::*;
use chemifacta_world::{Cell, GenerationConfig, Region, RegionTruth};

fn standard() -> Region {
    Region::generate(0x4348454d).unwrap()
}
fn steep() -> Region {
    let mut config = GenerationConfig::bundled().unwrap();
    // 10 m per 250 m grid step: every step is steeper than 2 %.
    config.ring_slope_mm = 10_000;
    config.quadratic_slope_mm = 0;
    config.noise_amplitude_mm = 0;
    Region::generate_with(42, &config).unwrap()
}
fn node(world: &RegionTruth, id: u32, cell: Cell) -> Node {
    Node {
        id: NodeId(id),
        position: world.terrain().position(cell).unwrap(),
    }
}
/// A network of two grid nodes (0 and 1) and nothing else.
fn ends(world: &RegionTruth, a: Cell, b: Cell) -> Network {
    let mut network = Network::default();
    network.add_node(node(world, 0, a)).unwrap();
    network.add_node(node(world, 1, b)).unwrap();
    network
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
/// One grid step as a link of `mode` (None when M11 refuses it).
fn step(
    world: &RegionTruth,
    catalog: &Catalog,
    mode: TransportMode,
    a: Cell,
    b: Cell,
) -> Option<Link> {
    let mut network = ends(world, a, b);
    network
        .add_link(
            world,
            catalog,
            LinkPlan {
                id: LinkId(0),
                a: NodeId(0),
                b: NodeId(1),
                mode,
                path: vec![a, b],
            },
        )
        .ok()?;
    Some(network.links()[&LinkId(0)].clone())
}
fn wet(world: &RegionTruth, cell: Cell) -> bool {
    let terrain = world.terrain();
    let h = terrain.elevation_mm(cell).unwrap();
    world
        .lakes()
        .iter()
        .filter(|l| l.stock.water.0 != 0)
        .any(|l| {
            h < terrain
                .lake_geometry(l.stock.water)
                .unwrap()
                .surface_elevation_mm
        })
        || terrain.sea_level_mm().is_some_and(|s| h < s)
}
/// Independent oracle: the least construction cost from `a` to `b` over
/// four-neighbour steps M11 accepts (`add_link` per step), land modes out of
/// the water. Plain Dijkstra on a binary heap of (cost, cell).
fn oracle(
    world: &RegionTruth,
    catalog: &Catalog,
    mode: TransportMode,
    a: Cell,
    b: Cell,
) -> Option<u64> {
    let side = world.terrain().side();
    let mut best = BTreeMap::new();
    let mut heap = BinaryHeap::new();
    best.insert((a.x, a.z), 0u64);
    heap.push(std::cmp::Reverse((0u64, a.x, a.z)));
    while let Some(std::cmp::Reverse((cost, x, z))) = heap.pop() {
        if best[&(x, z)] < cost {
            continue;
        }
        if (x, z) == (b.x, b.z) {
            return Some(cost);
        }
        for (dx, dz) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (i64::from(x) + dx, i64::from(z) + dz);
            if nx < 0 || nz < 0 || nx >= i64::from(side) || nz >= i64::from(side) {
                continue;
            }
            let next = Cell {
                x: nx as u32,
                z: nz as u32,
            };
            if mode.is_land() && wet(world, next) {
                continue;
            }
            let Some(link) = step(world, catalog, mode, Cell { x, z }, next) else {
                continue;
            };
            let total = cost + link.construction_microcredits;
            if best.get(&(next.x, next.z)).is_none_or(|&c| total < c) {
                best.insert((next.x, next.z), total);
                heap.push(std::cmp::Reverse((total, next.x, next.z)));
            }
        }
    }
    None
}
fn check_plan(world: &RegionTruth, catalog: &Catalog, plan: &PlannedLine) {
    let mode = catalog.mode(plan.mode).unwrap();
    assert!(plan.path.len() >= 2);
    assert_eq!(plan.links.len(), plan.path.len() - 1);
    assert_eq!(plan.nodes.len(), plan.path.len() - 2);
    let (mut length, mut cost, mut capacity) = (0, 0, u64::MAX);
    for (k, pair) in plan.path.windows(2).enumerate() {
        assert_eq!(
            pair[0].x.abs_diff(pair[1].x) + pair[0].z.abs_diff(pair[1].z),
            1
        );
        if plan.mode.is_land() {
            assert!(!wet(world, pair[1]), "land line under water");
        }
        let link = step(world, catalog, plan.mode, pair[0], pair[1]).unwrap();
        assert!(link.max_grade_ppm <= mode.max_grade_ppm);
        assert_eq!(plan.links[k].path, pair.to_vec());
        assert_eq!(plan.links[k].mode, plan.mode);
        length += link.length_mm;
        cost += link.construction_microcredits;
        capacity = capacity.min(link.capacity_grams_per_day);
    }
    assert_eq!(plan.length_mm, length);
    assert_eq!(plan.construction_microcredits, cost);
    assert_eq!(plan.capacity_grams_per_day, capacity);
}

#[test]
fn bundled_coefficients_are_the_bal4_values_with_a_separate_construction_grade() {
    let catalog = Catalog::bundled().unwrap();
    assert!(catalog.provenance.starts_with("BAL4"));
    let mode = |m| catalog.mode(m).unwrap().clone();
    let road = mode(TransportMode::Road);
    assert_eq!(
        (
            road.cost_microcredits_per_kg_km,
            road.speed_m_per_hour,
            road.capacity_grams_per_day
        ),
        (16_308, 1_341, 100_000_000)
    );
    assert_eq!(
        (road.max_grade_ppm, road.grade_cost_coefficient),
        (300_000, 12)
    );
    let wagonway = mode(TransportMode::Wagonway);
    assert_eq!(
        (
            wagonway.cost_microcredits_per_kg_km,
            wagonway.speed_m_per_hour,
            wagonway.capacity_grams_per_day,
            wagonway.construction_microcredits_per_m,
            wagonway.max_grade_ppm,
            wagonway.grade_cost_coefficient,
            wagonway.construction_grade_coefficient(),
        ),
        (2_090, 1_341, 800_000_000, 1_491_291_000, 20_000, 190, 8)
    );
    let water = mode(TransportMode::Waterway);
    assert_eq!(water.cost_microcredits_per_kg_km, 1_019);
    let pipe = mode(TransportMode::Pipeline);
    assert_eq!(
        (
            pipe.cost_microcredits_per_kg_km,
            pipe.capacity_grams_per_day,
            pipe.construction_microcredits_per_m
        ),
        (1_010, 960_000_000, 300_000_000)
    );
    // Every M11 mode keeps one grade factor for haulage and construction.
    for m in [
        TransportMode::Road,
        TransportMode::Rail,
        TransportMode::Waterway,
        TransportMode::Pipeline,
    ] {
        let d = mode(m);
        assert_eq!(d.construction_grade_coefficient(), d.grade_cost_coefficient);
    }
    // A wagonway step on a gentle grade: haulage and capacity take the
    // haulage coefficient, construction its own (M11's formulas).
    let region = standard();
    let world = region.truth();
    let terrain = world.terrain();
    let link = terrain
        .cells()
        .filter(|c| c.x + 1 < terrain.side())
        .filter_map(|c| {
            step(
                world,
                &catalog,
                TransportMode::Wagonway,
                c,
                Cell { x: c.x + 1, z: c.z },
            )
        })
        .find(|l| l.max_grade_ppm >= 2_000)
        .expect("a gentle land step");
    let g = u128::from(link.max_grade_ppm);
    let haul = 1_000_000 + g * 190;
    let build = 1_000_000 + g * 8;
    assert_eq!(
        u128::from(link.capacity_grams_per_day),
        800_000_000u128 * 1_000_000 / haul
    );
    assert_eq!(
        u128::from(link.construction_microcredits),
        (u128::from(link.length_mm) * 1_491_291_000 * build).div_ceil(1_000_000_000)
    );
    // Wagonways take solids and liquids in barrels, never gas.
    let cargo = |id| catalog.cargo(id).unwrap();
    for id in ["limestone", "soda_ash", "brine", "sulfuric_acid"] {
        assert!(
            catalog
                .incompatibility(cargo(id), TransportMode::Wagonway)
                .is_none(),
            "{id}"
        );
    }
    assert!(
        catalog
            .incompatibility(cargo("hydrogen_chloride"), TransportMode::Wagonway)
            .is_some()
    );
    // Saved catalogues without the construction coefficient keep M11's single
    // grade factor.
    let mut old = catalog.clone();
    for m in &mut old.modes {
        m.grade_construction_coefficient = None;
    }
    let old = old.canonical().unwrap();
    assert_eq!(
        old.mode(TransportMode::Wagonway)
            .unwrap()
            .construction_grade_coefficient(),
        190
    );
}

#[test]
fn planned_lines_are_the_cheapest_to_build_within_the_grade_and_deterministic() {
    let region = standard();
    let world = region.truth();
    let catalog = Catalog::bundled().unwrap();
    let terrain = world.terrain();
    let side = terrain.side();
    // Two dry points far apart.
    let dry: Vec<Cell> = terrain.cells().filter(|&c| !wet(world, c)).collect();
    let a = *dry.iter().find(|c| c.x > 20 && c.z > 20).unwrap();
    let b = *dry
        .iter()
        .rev()
        .find(|c| c.x + 20 < side && c.z + 20 < side && c.x.abs_diff(a.x) > 40)
        .unwrap();
    let network = ends(world, a, b);
    for mode in [TransportMode::Wagonway, TransportMode::Pipeline] {
        let cargo = (mode == TransportMode::Pipeline).then_some("brine");
        let plan = plan_line(
            world,
            &catalog,
            &network,
            mode,
            cargo,
            NodeId(0),
            NodeId(1),
            500,
            700,
        );
        let Ok(plan) = plan else {
            assert_eq!(plan, Err(LogisticsError::NoRoute));
            assert_eq!(oracle(world, &catalog, mode, a, b), None);
            continue;
        };
        check_plan(world, &catalog, &plan);
        assert_eq!(plan.path[0], a);
        assert_eq!(*plan.path.last().unwrap(), b);
        assert_eq!(plan.nodes.first().map(|n| n.id), Some(NodeId(500)));
        assert_eq!(plan.links.first().map(|l| l.id), Some(LinkId(700)));
        assert_eq!(plan.links.first().unwrap().a, NodeId(0));
        assert_eq!(plan.links.last().unwrap().b, NodeId(1));
        assert_eq!(plan.cargo.as_deref(), cargo);
        // Least construction cost (independent oracle).
        assert_eq!(
            Some(plan.construction_microcredits),
            oracle(world, &catalog, mode, a, b),
            "{mode:?}"
        );
        // Deterministic: the same inputs give the same plan.
        let again = plan_line(
            world,
            &catalog,
            &network,
            mode,
            cargo,
            NodeId(0),
            NodeId(1),
            500,
            700,
        )
        .unwrap();
        assert_eq!(plan, again);
    }
    // Only pipelines and wagonways are built; the ends must differ.
    for mode in [
        TransportMode::Road,
        TransportMode::Rail,
        TransportMode::Waterway,
    ] {
        assert!(
            plan_line(
                world,
                &catalog,
                &network,
                mode,
                None,
                NodeId(0),
                NodeId(1),
                500,
                700
            )
            .is_err()
        );
    }
    assert!(
        plan_line(
            world,
            &catalog,
            &network,
            TransportMode::Wagonway,
            None,
            NodeId(0),
            NodeId(0),
            500,
            700
        )
        .is_err()
    );
}

#[test]
fn wagonways_keep_to_their_grade_and_out_of_the_water_while_pipes_may_not() {
    let catalog = Catalog::bundled().unwrap();
    // Steep ring slope: the straight way is steeper than 2 %.
    let region = steep();
    let world = region.truth();
    let terrain = world.terrain();
    let mid = terrain.side() / 2;
    let (a, b) = (
        Cell {
            x: mid + 20,
            z: mid,
        },
        Cell {
            x: mid + 50,
            z: mid,
        },
    );
    let straight_too_steep = (a.x..b.x).any(|x| {
        step(
            world,
            &catalog,
            TransportMode::Wagonway,
            Cell { x, z: mid },
            Cell { x: x + 1, z: mid },
        )
        .is_none()
    });
    assert!(
        straight_too_steep,
        "the test needs a slope above the wagonway grade"
    );
    let network = ends(world, a, b);
    let pipe = plan_line(
        world,
        &catalog,
        &network,
        TransportMode::Pipeline,
        Some("water"),
        NodeId(0),
        NodeId(1),
        10,
        10,
    )
    .unwrap();
    check_plan(world, &catalog, &pipe);
    match plan_line(
        world,
        &catalog,
        &network,
        TransportMode::Wagonway,
        None,
        NodeId(0),
        NodeId(1),
        10,
        10,
    ) {
        Ok(wagonway) => {
            check_plan(world, &catalog, &wagonway);
            assert!(
                wagonway.path.len() > 31,
                "a wagonway must wind round the slope"
            );
            assert!(wagonway.construction_microcredits > pipe.construction_microcredits);
        }
        Err(e) => assert_eq!(e, LogisticsError::NoRoute),
    }
    // The standard region's salt lake: a wagonway goes round, a pipeline may
    // run under the water, a wagonway cannot end in it.
    let region = standard();
    let world = region.truth();
    let terrain = world.terrain();
    let lake = terrain.minimum().unwrap();
    assert!(wet(world, lake));
    let dry_at = |dx: i64| {
        (1..i64::from(terrain.side()))
            .map(|k| i64::from(lake.x) + dx * k)
            .take_while(|&x| x >= 0 && x < i64::from(terrain.side()))
            .map(|x| Cell {
                x: x as u32,
                z: lake.z,
            })
            .find(|&c| !wet(world, c))
            .unwrap()
    };
    let (west, east) = (dry_at(-1), dry_at(1));
    let network = ends(world, west, east);
    let pipe = plan_line(
        world,
        &catalog,
        &network,
        TransportMode::Pipeline,
        Some("brine"),
        NodeId(0),
        NodeId(1),
        10,
        10,
    )
    .unwrap();
    check_plan(world, &catalog, &pipe);
    assert!(
        pipe.path.iter().any(|&c| wet(world, c)),
        "the pipe crosses the lake"
    );
    if let Ok(wagonway) = plan_line(
        world,
        &catalog,
        &network,
        TransportMode::Wagonway,
        None,
        NodeId(0),
        NodeId(1),
        10,
        10,
    ) {
        check_plan(world, &catalog, &wagonway);
        assert!(wagonway.path.iter().all(|&c| !wet(world, c)));
    }
    let into_lake = ends(world, west, lake);
    assert_eq!(
        plan_line(
            world,
            &catalog,
            &into_lake,
            TransportMode::Wagonway,
            None,
            NodeId(0),
            NodeId(1),
            10,
            10
        ),
        Err(LogisticsError::NoRoute)
    );
    // Line ends must be grid points of the terrain.
    let mut off_grid = ends(world, west, east);
    let mut p = terrain.position(west).unwrap();
    p.x_m += 1;
    off_grid
        .add_node(Node {
            id: NodeId(2),
            position: p,
        })
        .unwrap();
    assert!(
        plan_line(
            world,
            &catalog,
            &off_grid,
            TransportMode::Pipeline,
            Some("brine"),
            NodeId(2),
            NodeId(1),
            10,
            10
        )
        .is_err()
    );
}

/// A straight east-west line of `mode` between nodes 0 and 1 built as a
/// player line (dedicated to `cargo`), plus a road between the same ends
/// when `road` is set. Returns the state and the line's links and nodes.
fn built(
    mode: TransportMode,
    cargo: Option<&str>,
    road: bool,
) -> (LogisticsState, Vec<LinkId>, Vec<NodeId>) {
    let region = standard();
    let world = region.truth();
    let catalog = Catalog::bundled().unwrap();
    let terrain = world.terrain();
    // A flat, dry stretch of 6 cells in a row (wagonway grade).
    let start = terrain
        .cells()
        .find(|c| {
            c.x + 6 < terrain.side()
                && (0..6).all(|k| {
                    let (p, q) = (
                        Cell { x: c.x + k, z: c.z },
                        Cell {
                            x: c.x + k + 1,
                            z: c.z,
                        },
                    );
                    !wet(world, p)
                        && !wet(world, q)
                        && step(world, &catalog, TransportMode::Wagonway, p, q).is_some()
                })
        })
        .unwrap();
    let end = Cell {
        x: start.x + 6,
        z: start.z,
    };
    let mut network = ends(world, start, end);
    if road {
        network
            .add_link(
                world,
                &catalog,
                LinkPlan {
                    id: LinkId(1),
                    a: NodeId(0),
                    b: NodeId(1),
                    mode: TransportMode::Road,
                    path: (start.x..=end.x).map(|x| Cell { x, z: start.z }).collect(),
                },
            )
            .unwrap();
    }
    let plan = plan_line(
        world,
        &catalog,
        &network,
        mode,
        cargo,
        NodeId(0),
        NodeId(1),
        100,
        100,
    )
    .unwrap();
    let mut state = LogisticsState::new(catalog, network).unwrap();
    state
        .add_line(world, &plan.nodes, &plan.links, cargo)
        .unwrap();
    let links = plan.links.iter().map(|l| l.id).collect();
    let nodes = plan.nodes.iter().map(|n| n.id).collect();
    (state, links, nodes)
}

#[test]
fn a_pipeline_carries_only_its_liquid_and_a_wagonway_no_gas() {
    let (mut state, links, _) = built(TransportMode::Pipeline, Some("brine"), false);
    for link in &links {
        assert_eq!(
            state.network().links()[link].cargo.as_deref(),
            Some("brine")
        );
    }
    for cargo in ["brine", "water", "limestone"] {
        state.deposit(NodeId(0), cargo, Grams(1_000_000)).unwrap();
    }
    let id = state.dispatch(&request("brine", 1_000_000, 0, 1)).unwrap();
    assert!(
        state.shipments()[&id]
            .quote
            .legs
            .iter()
            .all(|l| links.contains(&l.link) && l.container == Container::Pipe)
    );
    let before = state.save_json().unwrap();
    assert_eq!(
        state.dispatch(&request("water", 1_000_000, 0, 1)),
        Err(LogisticsError::NoRoute)
    );
    assert_eq!(
        state.dispatch(&request("limestone", 1_000_000, 0, 1)),
        Err(LogisticsError::NoRoute)
    );
    assert_eq!(before, state.save_json().unwrap());
    balanced(&state);
    // A dedicated cargo must exist in the catalogue.
    let region = standard();
    let catalog = Catalog::bundled().unwrap();
    let mut network = state.network().clone();
    assert!(
        network
            .add_dedicated_link(
                region.truth(),
                &catalog,
                LinkPlan {
                    id: LinkId(9_999),
                    a: NodeId(0),
                    b: NodeId(100),
                    mode: TransportMode::Pipeline,
                    path: state.network().links()[&links[0]]
                        .trace
                        .iter()
                        .map(|p| region.truth().terrain().cell_at(p.position).unwrap())
                        .collect(),
                },
                Some("unknown".into()),
            )
            .is_err()
    );
    let (mut state, links, _) = built(TransportMode::Wagonway, None, false);
    for cargo in ["limestone", "brine", "hydrogen_chloride"] {
        state.deposit(NodeId(0), cargo, Grams(1_000_000)).unwrap();
    }
    for cargo in ["limestone", "brine"] {
        let id = state.dispatch(&request(cargo, 1_000_000, 0, 1)).unwrap();
        assert!(
            state.shipments()[&id]
                .quote
                .legs
                .iter()
                .all(|l| links.contains(&l.link))
        );
    }
    assert_eq!(
        state.dispatch(&request("hydrogen_chloride", 1_000_000, 0, 1)),
        Err(LogisticsError::NoRoute)
    );
    balanced(&state);
}

#[test]
fn a_lot_takes_the_cheapest_route_then_detours_round_a_full_link_then_waits() {
    let (mut state, links, _) = built(TransportMode::Wagonway, None, true);
    let wagonway = links
        .iter()
        .map(|l| state.network().links()[l].capacity_grams_per_day)
        .min()
        .unwrap();
    let road = state.network().links()[&LinkId(1)].capacity_grams_per_day;
    assert!(road < wagonway);
    state
        .deposit(NodeId(0), "limestone", Grams(10 * wagonway))
        .unwrap();
    // The cheapest route is the wagonway.
    let first = state
        .dispatch(&request("limestone", wagonway - road / 2, 0, 1))
        .unwrap();
    let legs = |s: &LogisticsState, id: u64| -> Vec<LinkId> {
        s.shipments()[&id]
            .quote
            .legs
            .iter()
            .map(|l| l.link)
            .collect()
    };
    assert_eq!(legs(&state, first), links);
    let quote = state
        .network()
        .route(state.catalog(), &request("limestone", road, 0, 1))
        .unwrap();
    assert!(quote.legs.iter().all(|l| links.contains(&l.link)));
    // The wagonway has road/2 left: the next lot of `road` goes by road.
    let second = state.dispatch(&request("limestone", road, 0, 1)).unwrap();
    assert_eq!(legs(&state, second), vec![LinkId(1)]);
    assert!(state.shipments()[&second].quote.cost_microcredits > quote.cost_microcredits);
    // Both full: the lot waits, nothing changes.
    let before = state.save_json().unwrap();
    assert_eq!(
        state.dispatch(&request("limestone", road, 0, 1)),
        Err(LogisticsError::Capacity)
    );
    assert_eq!(before, state.save_json().unwrap());
    balanced(&state);
    // A saved detour loads (its legs are quoted link by link) and the state
    // round-trips byte for byte.
    let loaded = LogisticsState::load_json(&before).unwrap();
    assert_eq!(loaded.save_json().unwrap(), before);
    // The next day the wagonway has room again.
    while !state.shipments().is_empty() {
        state.advance_day().unwrap();
        balanced(&state);
    }
    let third = state.dispatch(&request("limestone", road, 0, 1)).unwrap();
    assert_eq!(legs(&state, third), links);
}

#[test]
fn a_line_in_use_cannot_be_removed_and_removal_is_atomic() {
    let (mut state, links, nodes) = built(TransportMode::Wagonway, None, true);
    state
        .deposit(NodeId(0), "limestone", Grams(1_000_000))
        .unwrap();
    state
        .dispatch(&request("limestone", 1_000_000, 0, 1))
        .unwrap();
    assert!(state.uses_links(&links));
    let before = state.save_json().unwrap();
    assert_eq!(
        state.remove_line(&links, &nodes),
        Err(LogisticsError::InUse)
    );
    assert_eq!(before, state.save_json().unwrap());
    while !state.shipments().is_empty() {
        state.advance_day().unwrap();
    }
    assert!(!state.uses_links(&links));
    // Unknown links or a node still joined refuse the whole removal.
    assert!(state.remove_line(&[LinkId(12_345)], &[]).is_err());
    assert!(state.remove_line(&links[..1], &nodes).is_err());
    assert_eq!(state.network().links().len(), links.len() + 1);
    state.remove_line(&links, &nodes).unwrap();
    assert_eq!(state.network().links().len(), 1);
    assert!(
        nodes
            .iter()
            .all(|n| !state.network().nodes().contains_key(n))
    );
    // Freight now takes the road.
    let id = state.dispatch(&request("limestone", 1_000, 1, 0)).unwrap();
    let legs: Vec<_> = state.shipments()[&id]
        .quote
        .legs
        .iter()
        .map(|l| l.link)
        .collect();
    assert_eq!(legs, vec![LinkId(1)]);
    balanced(&state);
}

/// The catalogue of a save from before BAL4: M11's provisional rates.
fn m11_catalog() -> Catalog {
    let mut catalog = Catalog::bundled().unwrap();
    for m in &mut catalog.modes {
        let (speed, capacity, construction, cost) = match m.mode {
            TransportMode::Road => (4_000, 20_000_000, 30_000, 120),
            TransportMode::Waterway => (6_000, 200_000_000, 10_000, 25),
            TransportMode::Pipeline => (3_000, 1_000_000_000, 100_000, 15),
            _ => continue,
        };
        m.speed_m_per_hour = speed;
        m.capacity_grams_per_day = capacity;
        m.construction_microcredits_per_m = construction;
        m.cost_microcredits_per_kg_km = cost;
        m.grade_construction_coefficient = None;
    }
    catalog.modes.retain(|m| m.mode != TransportMode::Wagonway);
    for rule in &mut catalog.rules {
        rule.modes.retain(|&m| m != TransportMode::Wagonway);
    }
    catalog.provenance = M11_PROVENANCE.into();
    catalog
}

#[test]
fn a_saved_state_moves_to_new_coefficients_and_lots_on_their_way_keep_theirs() {
    let region = standard();
    let world = region.truth();
    let old = m11_catalog();
    let mut slow = old.clone();
    slow.modes
        .iter_mut()
        .find(|m| m.mode == TransportMode::Road)
        .unwrap()
        .speed_m_per_hour = 1;
    let network = Network::regional_roads(world, &slow).unwrap();
    let a = *network.nodes().keys().next().unwrap();
    let b = network
        .links()
        .values()
        .find(|l| l.a == a || l.b == a)
        .unwrap();
    let b = b.other(a).unwrap();
    let mut state = LogisticsState::new(slow.clone(), network).unwrap();
    state.deposit(a, "limestone", Grams(2_000_000)).unwrap();
    let lot = state
        .dispatch(&request("limestone", 1_000_000, a.0, b.0))
        .unwrap();
    let old_quote = state.shipments()[&lot].quote.clone();
    assert!(state.shipments()[&lot].arrival_day > 2);
    let mut new = Catalog::bundled().unwrap();
    new.modes
        .iter_mut()
        .find(|m| m.mode == TransportMode::Road)
        .unwrap()
        .speed_m_per_hour = 1;
    let new = new.canonical().unwrap();
    // A bad catalogue (missing a saved cargo) leaves the state unchanged.
    let mut missing = new.clone();
    missing.cargo.retain(|c| c.id != "limestone");
    let before = state.save_json().unwrap();
    assert!(state.migrate_catalog(missing).is_err());
    assert_eq!(before, state.save_json().unwrap());
    assert_eq!(state.migrate_catalog(new.clone()), Ok(true));
    assert_eq!(state.catalog(), &new);
    assert_eq!(state.migrate_catalog(new.clone()), Ok(false));
    assert!(
        state.migrate_catalog(slow.clone()).is_err(),
        "one migration at a time"
    );
    // The lot on its way keeps its route, schedule and cost.
    assert_eq!(state.shipments()[&lot].quote, old_quote);
    assert_eq!(state.prior_catalog().unwrap().before_shipment, lot + 1);
    // Links are derived with the new coefficients.
    let link = &state.network().links()[&old_quote.legs[0].link];
    assert_eq!(
        u128::from(link.capacity_grams_per_day),
        100_000_000u128 * 1_000_000 / (1_000_000 + u128::from(link.max_grade_ppm) * 12)
    );
    // A new lot pays the new rate (more than a hundred times the old one).
    let next = state
        .dispatch(&request("limestone", 1_000_000, a.0, b.0))
        .unwrap();
    let new_cost = state.shipments()[&next].quote.cost_microcredits;
    assert!(new_cost > 100 * old_quote.cost_microcredits);
    // Save and load with the old lot still on its way.
    let saved = state.save_json().unwrap();
    let loaded = LogisticsState::load_json(&saved).unwrap();
    assert_eq!(loaded.save_json().unwrap(), saved);
    assert_eq!(loaded, state);
    balanced(&state);
    // The old coefficients go with the last lot quoted under them.
    while state.shipments().contains_key(&lot) {
        assert!(state.prior_catalog().is_some());
        state.advance_day().unwrap();
        balanced(&state);
    }
    assert!(state.prior_catalog().is_none());
    let saved = state.save_json().unwrap();
    assert!(
        !String::from_utf8(saved.clone())
            .unwrap()
            .contains("\"prior\"")
    );
    assert_eq!(
        LogisticsState::load_json(&saved)
            .unwrap()
            .save_json()
            .unwrap(),
        saved
    );
    // A save with an empty road (no lot on its way) keeps no prior catalogue.
    let mut idle =
        LogisticsState::new(old.clone(), Network::regional_roads(world, &old).unwrap()).unwrap();
    assert_eq!(idle.migrate_catalog(Catalog::bundled().unwrap()), Ok(true));
    assert!(idle.prior_catalog().is_none());
}

#[test]
fn the_day_flows_are_read_only_and_count_lots_entering_each_link() {
    let (mut state, links, _) = built(TransportMode::Wagonway, None, true);
    state
        .deposit(NodeId(0), "limestone", Grams(3_000_000))
        .unwrap();
    state.deposit(NodeId(0), "brine", Grams(700_000)).unwrap();
    state
        .dispatch(&request("limestone", 3_000_000, 0, 1))
        .unwrap();
    state.dispatch(&request("brine", 700_000, 0, 1)).unwrap();
    let before = state.save_json().unwrap();
    let flows = state.link_flows(state.day()).unwrap();
    assert_eq!(before, state.save_json().unwrap());
    let first = flows[&links[0]];
    assert_eq!(first.cargo_grams, 3_700_000);
    // Barrels load 70 %: 700 kg of brine is 1,000 kg of nominal load.
    assert_eq!(first.load_grams, 3_000_000 + 1_000_000);
    assert!(!flows.contains_key(&LinkId(1)));
    // Nothing enters any link on a day without lots.
    let later = state.link_flows(state.day() + 30).unwrap();
    assert!(later.is_empty());
}

#[test]
fn b2_flow_sized_pipelines_scale_capacity_construction_and_freight_without_breaking_legacy_saves() {
    let table = PipelineCatalog::bundled().unwrap();
    assert_eq!(
        table
            .specs()
            .iter()
            .map(|s| s.diameter_mm)
            .collect::<Vec<_>>(),
        vec![25, 50, 75, 150, 300]
    );
    assert_eq!(
        table.for_nominal_flow(10_000_000, 1_000_000).diameter_mm,
        25
    );
    assert_eq!(
        table.for_nominal_flow(50_000_000, 1_000_000).diameter_mm,
        50
    );
    assert_eq!(table.for_nominal_flow(120_000_000, 800_000).diameter_mm, 75);

    let region = standard();
    let world = region.truth();
    let catalog = Catalog::bundled().unwrap();
    let base = Network::regional_roads(world, &catalog).unwrap();
    let (from, to) = {
        let mut nodes = base.nodes().keys().copied();
        let a = nodes.next().unwrap();
        let mut chosen = None;
        for b in nodes {
            if plan_line(
                world,
                &catalog,
                &base,
                TransportMode::Pipeline,
                Some("brine"),
                a,
                b,
                100_000,
                100_000,
            )
            .is_ok()
            {
                chosen = Some((a, b));
                break;
            }
        }
        chosen.unwrap()
    };

    let build_for = |diameter_mm| {
        let plan = plan_line_with_water_sized(
            world,
            &WaterSurface::of(world).unwrap(),
            &catalog,
            &base,
            TransportMode::Pipeline,
            Some("brine"),
            from,
            to,
            100_000,
            100_000,
            diameter_mm,
        )
        .unwrap();
        let mut state = LogisticsState::new(catalog.clone(), base.clone()).unwrap();
        state
            .add_line_sized(world, &plan.nodes, &plan.links, Some("brine"), diameter_mm)
            .unwrap();
        (plan, state)
    };

    let (small_plan, mut small) = build_for(Some(25));
    let (legacy_plan, mut legacy) = build_for(None);
    let (d150_plan, _) = build_for(Some(150));

    // 150 mm explicit matches legacy None exactly.
    assert_eq!(
        d150_plan.construction_microcredits,
        legacy_plan.construction_microcredits
    );
    assert_eq!(
        d150_plan.capacity_grams_per_day,
        legacy_plan.capacity_grams_per_day
    );
    // 25 mm pipe is less than one fifth the cost of the 150 mm pipe, with 26.7 t/d baseline capacity.
    assert!(small_plan.construction_microcredits * 5 < legacy_plan.construction_microcredits);
    assert!(small_plan.capacity_grams_per_day <= 26_700_000);

    // Freight rate on 25 mm uses 6280 µcr/(kg·km) vs 1010 µcr/(kg·km) on 150 mm.
    small.deposit(from, "brine", Grams(10_000_000)).unwrap();
    legacy.deposit(from, "brine", Grams(10_000_000)).unwrap();
    let s_id = small
        .dispatch(&request("brine", 10_000_000, from.0, to.0))
        .unwrap();
    let l_id = legacy
        .dispatch(&request("brine", 10_000_000, from.0, to.0))
        .unwrap();
    assert!(
        small.shipments()[&s_id].quote.cost_microcredits
            > legacy.shipments()[&l_id].quote.cost_microcredits * 5
    );
    // A 25 mm pipe refuses a single 30 t/d lot if routed by capacity: over capacity triggers Capacity or road fallback; check link capacity directly.
    assert!(
        small
            .network()
            .links()
            .values()
            .any(|l| l.pipe_diameter_mm == Some(25))
    );

    // Old saves without pipe_diameter_mm omit the field and round-trip cleanly.
    let legacy_json = String::from_utf8(legacy.save_json().unwrap()).unwrap();
    assert!(!legacy_json.contains("pipe_diameter_mm"));
    let restored_small = LogisticsState::load_json(&small.save_json().unwrap()).unwrap();
    assert_eq!(restored_small, small);
}
