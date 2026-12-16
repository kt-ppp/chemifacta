use chemifacta_logistics::*;
use chemifacta_world::{Cell, GenerationConfig, Region};

fn region(slope: u32) -> Region {
    let mut config = GenerationConfig::bundled().unwrap();
    config.ring_slope_mm = slope;
    config.quadratic_slope_mm = 0;
    config.noise_amplitude_mm = 0;
    Region::generate_with(42, &config).unwrap()
}
fn cell(x: u32) -> Cell {
    Cell { x, z: 150 }
}
fn line(catalog: &Catalog, region: &Region, mode: TransportMode) -> Network {
    let mut network = Network::default();
    for (id, x) in [(0, 20), (1, 22), (2, 24)] {
        network
            .add_node(Node {
                id: NodeId(id),
                position: region.truth().terrain().position(cell(x)).unwrap(),
            })
            .unwrap();
    }
    for (id, a, b, start) in [(0, 0, 1, 20), (1, 1, 2, 22)] {
        network
            .add_link(
                region.truth(),
                catalog,
                LinkPlan {
                    id: LinkId(id),
                    a: NodeId(a),
                    b: NodeId(b),
                    mode,
                    path: (start..=start + 2).map(cell).collect(),
                },
            )
            .unwrap();
    }
    network
}
fn request(cargo: &str, grams: u64, to: u32) -> FreightRequest {
    FreightRequest {
        from: NodeId(0),
        to: NodeId(to),
        cargo: cargo.into(),
        amount: Grams(grams),
        metric: RouteMetric::Cost,
    }
}
fn setup() -> (Catalog, Network) {
    let catalog = Catalog::bundled().unwrap();
    let network = line(&catalog, &region(2000), TransportMode::Road);
    (catalog, network)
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

#[test]
fn catalog_has_six_states_and_provenance_and_rejects_bad_data() {
    let catalog = Catalog::bundled().unwrap();
    let states: std::collections::BTreeSet<_> = catalog.cargo.iter().map(|c| c.state).collect();
    assert_eq!(states.len(), 6);
    assert!(catalog.provenance.contains("game_simplification"));
    let source = include_str!("../../../../data/logistics/transport.toml");
    assert!(
        Catalog::from_toml(&source.replace("load_factor_ppm = 1000000", "load_factor_ppm = 0"))
            .is_err()
    );
    assert!(Catalog::from_toml(&source.replace("id = \"water\"", "id = \"brine\"")).is_err());
    assert!(
        Catalog::from_toml(&source.replace("state = \"corrosive_liquid\"", "state = \"unknown\""))
            .is_err()
    );
}

#[test]
fn deterministic_equal_distance_paths_ignore_insertion_order() {
    let world = region(2000);
    let catalog = Catalog::bundled().unwrap();
    let cells = [
        Cell { x: 20, z: 140 },
        Cell { x: 21, z: 140 },
        Cell { x: 20, z: 141 },
        Cell { x: 21, z: 141 },
    ];
    let plans = [(3, 0, 1), (4, 1, 3), (1, 0, 2), (2, 2, 3)];
    let make = |reverse: bool| {
        let mut network = Network::default();
        let order: Vec<usize> = if reverse {
            (0..4).rev().collect()
        } else {
            (0..4).collect()
        };
        for &id in &order {
            network
                .add_node(Node {
                    id: NodeId(id as u32),
                    position: world.truth().terrain().position(cells[id]).unwrap(),
                })
                .unwrap();
        }
        for &i in &order {
            let (id, a, b) = plans[i];
            network
                .add_link(
                    world.truth(),
                    &catalog,
                    LinkPlan {
                        id: LinkId(id),
                        a: NodeId(a as u32),
                        b: NodeId(b as u32),
                        mode: TransportMode::Road,
                        path: vec![cells[a], cells[b]],
                    },
                )
                .unwrap();
        }
        network
    };
    let a = make(false);
    let b = make(true);
    assert_eq!(a, b);
    let mut r = request("limestone", 1000, 3);
    r.metric = RouteMetric::Distance;
    let quote = a.route(&catalog, &r).unwrap();
    assert_eq!(
        quote.legs.iter().map(|l| l.link).collect::<Vec<_>>(),
        vec![LinkId(3), LinkId(4)]
    );
    for _ in 0..20 {
        assert_eq!(quote, b.route(&catalog, &r).unwrap());
    }
}

#[test]
fn twice_the_distance_costs_twice_and_mass_is_linear() {
    let (catalog, network) = setup();
    let short = network
        .route(&catalog, &request("limestone", 1_000_000, 1))
        .unwrap();
    let long = network
        .route(&catalog, &request("limestone", 1_000_000, 2))
        .unwrap();
    assert_eq!(long.length_mm, 2 * short.length_mm);
    assert_eq!(long.cost_microcredits, 2 * short.cost_microcredits);
    assert_eq!(long.energy_joules, 2 * short.energy_joules);
    let double_mass = network
        .route(&catalog, &request("limestone", 2_000_000, 1))
        .unwrap();
    assert!(
        double_mass
            .cost_microcredits
            .abs_diff(2 * short.cost_microcredits)
            <= 1
    );
    assert!(double_mass.energy_joules.abs_diff(2 * short.energy_joules) <= 1);
}

#[test]
fn mountain_road_has_higher_construction_running_cost_energy_and_time() {
    let catalog = Catalog::bundled().unwrap();
    let flat = line(&catalog, &region(2000), TransportMode::Road);
    let mountain = line(&catalog, &region(20000), TransportMode::Road);
    let a = flat
        .route(&catalog, &request("limestone", 100_000, 1))
        .unwrap();
    let b = mountain
        .route(&catalog, &request("limestone", 100_000, 1))
        .unwrap();
    assert!(b.cost_microcredits > a.cost_microcredits);
    assert!(b.energy_joules > a.energy_joules);
    assert!(b.duration_seconds > a.duration_seconds);
    assert!(
        mountain.links()[&LinkId(0)].construction_microcredits
            > flat.links()[&LinkId(0)].construction_microcredits
    );
    assert!(
        mountain.links()[&LinkId(0)].capacity_grams_per_day
            < flat.links()[&LinkId(0)].capacity_grams_per_day
    );
}

#[test]
fn material_state_controls_modes_containers_and_load_factors() {
    let catalog = Catalog::bundled().unwrap();
    let world = region(2000);
    for mode in [
        TransportMode::Road,
        TransportMode::Rail,
        TransportMode::Pipeline,
    ] {
        let network = line(&catalog, &world, mode);
        if mode == TransportMode::Pipeline {
            for cargo in ["limestone", "coal", "sulfur", "salt", "soda_ash"] {
                assert_eq!(
                    network.route(&catalog, &request(cargo, 1000, 1)),
                    Err(LogisticsError::NoRoute)
                );
            }
        }
        for (cargo, container) in [
            (
                "brine",
                if mode == TransportMode::Pipeline {
                    Container::Pipe
                } else {
                    Container::Barrel
                },
            ),
            (
                "sulfuric_acid",
                if mode == TransportMode::Pipeline {
                    Container::LinedPipe
                } else {
                    Container::LinedTank
                },
            ),
            (
                "hydrogen_chloride",
                if mode == TransportMode::Pipeline {
                    Container::LinedPipe
                } else {
                    Container::GasVessel
                },
            ),
            (
                "ammonia_pressure",
                if mode == TransportMode::Pipeline {
                    Container::PressurePipe
                } else {
                    Container::PressureVessel
                },
            ),
        ] {
            let q = network.route(&catalog, &request(cargo, 1000, 1)).unwrap();
            assert_eq!(q.legs[0].container, container);
            assert!(q.legs[0].load_grams >= 1000);
        }
    }
}

#[test]
fn storage_temperature_pressure_and_corrosion_must_be_supported() {
    let (mut catalog, network) = setup();
    catalog
        .cargo
        .iter_mut()
        .find(|c| c.id == "brine")
        .unwrap()
        .temperature_mk = 400_000;
    assert_eq!(
        network.route(&catalog, &request("brine", 1000, 1)),
        Err(LogisticsError::NoRoute)
    );
    catalog
        .cargo
        .iter_mut()
        .find(|c| c.id == "ammonia_pressure")
        .unwrap()
        .pressure_pa = 4_000_000;
    assert_eq!(
        network.route(&catalog, &request("ammonia_pressure", 1000, 1)),
        Err(LogisticsError::NoRoute)
    );
    for rule in &mut catalog.rules {
        rule.corrosion_protected = false;
    }
    assert_eq!(
        network.route(&catalog, &request("hydrogen_chloride", 1000, 1)),
        Err(LogisticsError::NoRoute)
    );
    assert_eq!(
        network.route(&catalog, &request("sulfuric_acid", 1000, 1)),
        Err(LogisticsError::NoRoute)
    );
}

#[test]
fn capacity_is_shared_across_directions_and_dispatch_is_atomic() {
    let (catalog, network) = setup();
    let capacity = network.links()[&LinkId(0)].capacity_grams_per_day;
    assert_eq!(
        network.route(&catalog, &request("limestone", capacity + 1, 1)),
        Err(LogisticsError::NoRoute)
    );
    let mut state = LogisticsState::new(catalog, network).unwrap();
    state
        .deposit(NodeId(0), "limestone", Grams(capacity + 1))
        .unwrap();
    state.deposit(NodeId(1), "limestone", Grams(1)).unwrap();
    state.dispatch(&request("limestone", capacity, 1)).unwrap();
    let before = state.save_json().unwrap();
    let reverse = FreightRequest {
        from: NodeId(1),
        to: NodeId(0),
        ..request("limestone", 1, 1)
    };
    assert_eq!(state.dispatch(&reverse), Err(LogisticsError::Capacity));
    assert_eq!(before, state.save_json().unwrap());
    state.advance_day().unwrap();
    state.dispatch(&reverse).unwrap();
    balanced(&state);
}

#[test]
fn packaging_consumes_capacity() {
    let (catalog, network) = setup();
    let capacity = network.links()[&LinkId(0)].capacity_grams_per_day;
    assert!(
        network
            .route(&catalog, &request("limestone", capacity, 1))
            .is_ok()
    );
    assert_eq!(
        network.route(&catalog, &request("sulfuric_acid", capacity, 1)),
        Err(LogisticsError::NoRoute)
    );
}

#[test]
fn source_transit_destination_conserve_every_gram_until_arrival() {
    let (mut catalog, _) = setup();
    catalog
        .modes
        .iter_mut()
        .find(|m| m.mode == TransportMode::Road)
        .unwrap()
        .speed_m_per_hour = 10;
    let network = line(&catalog, &region(2000), TransportMode::Road);
    let mut state = LogisticsState::new(catalog, network).unwrap();
    for cargo in ["limestone", "brine", "hydrogen_chloride"] {
        state.deposit(NodeId(0), cargo, Grams(1_000_003)).unwrap();
        state.dispatch(&request(cargo, 1_000_000, 2)).unwrap();
    }
    for day in 0..15 {
        balanced(&state);
        for cargo in ["limestone", "brine", "hydrogen_chloride"] {
            let audit = &state.conservation_audit().unwrap()[cargo];
            assert_eq!(audit.at_nodes.0 + audit.in_transit.0, 1_000_003);
            assert_eq!(state.amount(NodeId(0), cargo), Grams(3));
            if day == 0 {
                assert_eq!(audit.in_transit, Grams(1_000_000));
                assert_eq!(state.amount(NodeId(2), cargo), Grams(0));
            }
        }
        state.advance_day().unwrap();
    }
    assert!(state.shipments().is_empty());
    assert_eq!(state.amount(NodeId(2), "brine"), Grams(1_000_000));
}

#[test]
fn pipeline_contents_persist_for_multiple_days() {
    let mut catalog = Catalog::bundled().unwrap();
    catalog
        .modes
        .iter_mut()
        .find(|m| m.mode == TransportMode::Pipeline)
        .unwrap()
        .speed_m_per_hour = 10;
    let network = line(&catalog, &region(2000), TransportMode::Pipeline);
    let mut state = LogisticsState::new(catalog, network).unwrap();
    state.deposit(NodeId(0), "brine", Grams(1000)).unwrap();
    let id = state.dispatch(&request("brine", 1000, 2)).unwrap();
    let arrival = state.shipments()[&id].arrival_day;
    assert!(arrival > 1);
    while state.day() + 1 < arrival {
        state.advance_day().unwrap();
        assert_eq!(
            state.conservation_audit().unwrap()["brine"].in_transit,
            Grams(1000)
        );
    }
    state.advance_day().unwrap();
    assert_eq!(state.amount(NodeId(2), "brine"), Grams(1000));
    balanced(&state);
}

#[test]
fn downstream_capacity_is_reserved_on_future_entry_day() {
    let mut catalog = Catalog::bundled().unwrap();
    catalog
        .modes
        .iter_mut()
        .find(|m| m.mode == TransportMode::Road)
        .unwrap()
        .speed_m_per_hour = 10;
    let network = line(&catalog, &region(2000), TransportMode::Road);
    let cap = network.links()[&LinkId(1)].capacity_grams_per_day;
    let mut state = LogisticsState::new(catalog, network).unwrap();
    state.deposit(NodeId(0), "limestone", Grams(cap)).unwrap();
    state.deposit(NodeId(1), "limestone", Grams(1)).unwrap();
    let id = state.dispatch(&request("limestone", cap, 2)).unwrap();
    let future_day = state.shipments()[&id].leg_entry_days[1];
    assert!(future_day > 0);
    while state.day() < future_day {
        state.advance_day().unwrap();
    }
    let before = state.save_json().unwrap();
    let r = FreightRequest {
        from: NodeId(1),
        ..request("limestone", 1, 2)
    };
    assert_eq!(state.dispatch(&r), Err(LogisticsError::Capacity));
    assert_eq!(before, state.save_json().unwrap());
}

#[test]
fn nonzero_handling_loss_is_retained_as_recoverable_material() {
    let (mut catalog, _) = setup();
    for rule in &mut catalog.rules {
        rule.loss_ppm_per_km = 1000;
    }
    let network = line(&catalog, &region(2000), TransportMode::Road);
    let mut state = LogisticsState::new(catalog, network).unwrap();
    state
        .deposit(NodeId(0), "limestone", Grams(1_000_000))
        .unwrap();
    state.dispatch(&request("limestone", 1_000_000, 2)).unwrap();
    balanced(&state);
    state.advance_day().unwrap();
    let a = &state.conservation_audit().unwrap()["limestone"];
    assert!(a.recovered_residue.0 > 0);
    assert_eq!(a.at_nodes.0 + a.recovered_residue.0, 1_000_000);
    balanced(&state);
}

#[test]
fn save_restore_reproduces_pending_bookings_arrivals_and_bytes() {
    let (catalog, network) = setup();
    let mut a = LogisticsState::new(catalog, network).unwrap();
    a.deposit(NodeId(0), "limestone", Grams(200_003)).unwrap();
    a.dispatch(&request("limestone", 100_001, 2)).unwrap();
    let bytes = a.save_json().unwrap();
    let mut b = LogisticsState::load_json(&bytes).unwrap();
    assert_eq!(bytes, b.save_json().unwrap());
    for _ in 0..10 {
        assert_eq!(a.advance_day().unwrap(), b.advance_day().unwrap());
        assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    }
    a.withdraw(NodeId(2), "limestone", Grams(1)).unwrap();
    b.withdraw(NodeId(2), "limestone", Grams(1)).unwrap();
    assert_eq!(a, b);
    balanced(&a);
}

#[test]
fn saved_summary_gives_the_day_and_lots_on_their_way_of_the_loaded_state() {
    let (catalog, network) = setup();
    let mut state = LogisticsState::new(catalog, network).unwrap();
    let check = |state: &LogisticsState| {
        let bytes = state.save_json().unwrap();
        let loaded = LogisticsState::load_json(&bytes).unwrap();
        assert_eq!(
            LogisticsState::saved_summary(&bytes).unwrap(),
            (loaded.day(), loaded.shipments().len())
        );
    };
    check(&state);
    state
        .deposit(NodeId(0), "limestone", Grams(200_003))
        .unwrap();
    state.dispatch(&request("limestone", 100_001, 2)).unwrap();
    state.dispatch(&request("limestone", 5_000, 2)).unwrap();
    check(&state);
    for _ in 0..4 {
        state.advance_day().unwrap();
        check(&state);
    }
    let bytes = state.save_json().unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["version"] = 99.into();
    assert!(LogisticsState::saved_summary(&serde_json::to_vec(&value).unwrap()).is_err());
}

#[test]
fn invalid_saves_are_rejected() {
    let (catalog, network) = setup();
    let mut state = LogisticsState::new(catalog, network).unwrap();
    state.deposit(NodeId(0), "brine", Grams(1000)).unwrap();
    state.dispatch(&request("brine", 500, 2)).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&state.save_json().unwrap()).unwrap();
    let bad =
        |v: &serde_json::Value| LogisticsState::load_json(&serde_json::to_vec(v).unwrap()).is_err();
    let mut v = value.clone();
    v["version"] = 99.into();
    assert!(bad(&v));
    let mut v = value.clone();
    v["state"]["stock"]["0"]["brine"] = 999.into();
    assert!(bad(&v));
    let mut v = value.clone();
    v["state"]["reservations"] = serde_json::json!({});
    assert!(bad(&v));
    let mut v = value.clone();
    v["state"]["in_flight"]["1"]["arrival_day"] = 99.into();
    assert!(bad(&v));
    let mut v = value.clone();
    v["state"]["network"]["links"]["0"]["length_mm"] = 99.into();
    assert!(bad(&v));
    let mut v = value;
    v["state"]["ledger"]["imported"]["missing"] = 1.into();
    assert!(bad(&v));
    assert!(LogisticsState::load_json(b"not json").is_err());
}

#[test]
fn invalid_operations_and_overflow_leave_state_unchanged() {
    let (catalog, network) = setup();
    let mut state = LogisticsState::new(catalog, network).unwrap();
    state.deposit(NodeId(0), "brine", Grams(u64::MAX)).unwrap();
    let before = state.save_json().unwrap();
    assert_eq!(
        state.deposit(NodeId(0), "brine", Grams(1)),
        Err(LogisticsError::Overflow)
    );
    assert!(state.withdraw(NodeId(1), "brine", Grams(1)).is_err());
    assert!(state.deposit(NodeId(99), "brine", Grams(1)).is_err());
    assert!(state.dispatch(&request("brine", 0, 1)).is_err());
    assert!(
        state
            .network()
            .route(state.catalog(), &request("missing", 1, 1))
            .is_err()
    );
    assert_eq!(before, state.save_json().unwrap());
    balanced(&state);
}

#[test]
fn site_evaluation_uses_actual_flows_and_shared_capacity_in_stable_order() {
    let (catalog, network) = setup();
    let flows = vec![
        DailyFlow {
            id: "raw".into(),
            counterparty: NodeId(0),
            direction: FlowDirection::Procurement,
            cargo: "limestone".into(),
            grams_per_day: Grams(1000),
        },
        DailyFlow {
            id: "product".into(),
            counterparty: NodeId(2),
            direction: FlowDirection::Shipment,
            cargo: "soda_ash".into(),
            grams_per_day: Grams(500),
        },
    ];
    let a = network.evaluate_site(&catalog, NodeId(1), &flows).unwrap();
    let mut reversed = flows.clone();
    reversed.reverse();
    assert_eq!(
        a,
        network
            .evaluate_site(&catalog, NodeId(1), &reversed)
            .unwrap()
    );
    assert_eq!(
        a.cost_microcredits_per_day,
        a.routes.values().map(|r| r.cost_microcredits).sum::<u64>()
    );
    assert_eq!(
        a.energy_joules_per_day,
        a.routes.values().map(|r| r.energy_joules).sum::<u64>()
    );
    let mut less = flows.clone();
    less[0].grams_per_day = Grams(100);
    assert!(
        network
            .evaluate_site(&catalog, NodeId(1), &less)
            .unwrap()
            .cost_microcredits_per_day
            < a.cost_microcredits_per_day
    );
    let cap = network.links()[&LinkId(0)].capacity_grams_per_day;
    let crowded = vec![
        DailyFlow {
            id: "a".into(),
            counterparty: NodeId(0),
            direction: FlowDirection::Procurement,
            cargo: "limestone".into(),
            grams_per_day: Grams(cap),
        },
        DailyFlow {
            id: "b".into(),
            counterparty: NodeId(0),
            direction: FlowDirection::Shipment,
            cargo: "limestone".into(),
            grams_per_day: Grams(1),
        },
    ];
    assert_eq!(
        network.evaluate_site(&catalog, NodeId(1), &crowded),
        Err(LogisticsError::NoRoute)
    );
}

#[test]
fn local_and_zero_flows_are_free_but_invalid_flow_ids_fail() {
    let (catalog, network) = setup();
    let local = DailyFlow {
        id: "local".into(),
        counterparty: NodeId(1),
        direction: FlowDirection::Procurement,
        cargo: "limestone".into(),
        grams_per_day: Grams(1000),
    };
    let e = network
        .evaluate_site(&catalog, NodeId(1), std::slice::from_ref(&local))
        .unwrap();
    assert_eq!(e.cost_microcredits_per_day, 0);
    assert!(e.routes["local"].legs.is_empty());
    let mut zero = local.clone();
    zero.grams_per_day = Grams(0);
    assert_eq!(
        network
            .evaluate_site(&catalog, NodeId(1), &[zero])
            .unwrap()
            .cost_microcredits_per_day,
        0
    );
    assert!(
        network
            .evaluate_site(&catalog, NodeId(1), &[local.clone(), local])
            .is_err()
    );
}

#[test]
fn waterway_follows_lake_and_river_and_rejects_land() {
    let world = region(2000);
    let catalog = Catalog::bundled().unwrap();
    let terrain = world.truth().terrain();
    let min = terrain.minimum().unwrap();
    let pair = [
        min,
        Cell {
            x: min.x + 1,
            z: min.z,
        },
    ];
    let mut network = Network::default();
    for (i, &c) in pair.iter().enumerate() {
        network
            .add_node(Node {
                id: NodeId(i as u32),
                position: terrain.position(c).unwrap(),
            })
            .unwrap();
    }
    network
        .add_link(
            world.truth(),
            &catalog,
            LinkPlan {
                id: LinkId(0),
                a: NodeId(0),
                b: NodeId(1),
                mode: TransportMode::Waterway,
                path: pair.to_vec(),
            },
        )
        .unwrap();
    assert_eq!(network.links()[&LinkId(0)].max_grade_ppm, 0);
    assert!(
        network
            .route(&catalog, &request("limestone", 1000, 1))
            .is_ok()
    );
    assert!(
        network
            .add_link(
                world.truth(),
                &catalog,
                LinkPlan {
                    id: LinkId(1),
                    a: NodeId(0),
                    b: NodeId(1),
                    mode: TransportMode::Road,
                    path: pair.to_vec()
                }
            )
            .is_err()
    );
    let mut land = line(&catalog, &world, TransportMode::Road);
    assert!(
        land.add_link(
            world.truth(),
            &catalog,
            LinkPlan {
                id: LinkId(99),
                a: NodeId(0),
                b: NodeId(1),
                mode: TransportMode::Waterway,
                path: (20..=22).map(cell).collect()
            }
        )
        .is_err()
    );
    let river = &world.truth().rivers()[0];
    let pair = river
        .path
        .windows(2)
        .find(|p| {
            terrain
                .elevation_mm(p[0])
                .unwrap()
                .abs_diff(terrain.elevation_mm(p[1]).unwrap())
                < 12_000
        })
        .unwrap();
    let mut river_net = Network::default();
    for (i, &c) in pair.iter().enumerate() {
        river_net
            .add_node(Node {
                id: NodeId(i as u32),
                position: terrain.position(c).unwrap(),
            })
            .unwrap();
    }
    river_net
        .add_link(
            world.truth(),
            &catalog,
            LinkPlan {
                id: LinkId(0),
                a: NodeId(0),
                b: NodeId(1),
                mode: TransportMode::Waterway,
                path: pair.to_vec(),
            },
        )
        .unwrap();
    assert!(
        river_net
            .route(&catalog, &request("brine", 1000, 1))
            .is_ok()
    );
}

#[test]
fn invalid_profiles_duplicate_ids_and_unsupported_grades_fail_atomically() {
    let world = region(2000);
    let (catalog, mut network) = setup();
    let before = network.clone();
    let plan = LinkPlan {
        id: LinkId(9),
        a: NodeId(0),
        b: NodeId(1),
        mode: TransportMode::Road,
        path: vec![cell(20), cell(22)],
    };
    assert!(network.add_link(world.truth(), &catalog, plan).is_err());
    assert_eq!(network, before);
    assert!(
        network
            .add_node(network.nodes()[&NodeId(0)].clone())
            .is_err()
    );
    let mut strict = catalog.clone();
    strict
        .modes
        .iter_mut()
        .find(|m| m.mode == TransportMode::Road)
        .unwrap()
        .max_grade_ppm = 1;
    let plan = LinkPlan {
        id: LinkId(9),
        a: NodeId(0),
        b: NodeId(1),
        mode: TransportMode::Road,
        path: (20..=22).map(cell).collect(),
    };
    assert!(network.add_link(world.truth(), &strict, plan).is_err());
    assert_eq!(network, before);
}

#[test]
fn whole_region_network_covers_land_and_is_deterministic() {
    let world = Region::generate(42).unwrap();
    let catalog = Catalog::bundled().unwrap();
    let a = Network::regional_roads(world.truth(), &catalog).unwrap();
    let b = Network::regional_roads(world.truth(), &catalog).unwrap();
    assert_eq!(a, b);
    assert!(a.nodes().len() > 20_000);
    assert!(a.links().len() > 40_000);
    let start = *a.nodes().keys().next().unwrap();
    let end = *a.nodes().keys().next_back().unwrap();
    let r = FreightRequest {
        from: start,
        to: end,
        ..request("limestone", 1000, 1)
    };
    assert!(a.route(&catalog, &r).unwrap().length_mm > 40_000_000);
}

#[test]
fn route_metric_and_residual_capacity_select_other_transport() {
    let world = region(2000);
    let (catalog, mut network) = setup();
    network
        .add_link(
            world.truth(),
            &catalog,
            LinkPlan {
                id: LinkId(2),
                a: NodeId(0),
                b: NodeId(1),
                mode: TransportMode::Rail,
                path: (20..=22).map(cell).collect(),
            },
        )
        .unwrap();
    let mut r = request("limestone", 1000, 1);
    r.metric = RouteMetric::Distance;
    assert_eq!(network.route(&catalog, &r).unwrap().legs[0].link, LinkId(0));
    for metric in [RouteMetric::Time, RouteMetric::Energy, RouteMetric::Cost] {
        r.metric = metric;
        assert_eq!(network.route(&catalog, &r).unwrap().legs[0].link, LinkId(2));
    }
    let used = std::collections::BTreeMap::from([(
        LinkId(2),
        Grams(network.links()[&LinkId(2)].capacity_grams_per_day),
    )]);
    assert_eq!(
        network.route_with_usage(&catalog, &r, &used).unwrap().legs[0].link,
        LinkId(0)
    );
}

#[test]
fn restore_mid_journey_keeps_future_reservations_and_loss_ledger() {
    let mut catalog = Catalog::bundled().unwrap();
    catalog
        .modes
        .iter_mut()
        .find(|m| m.mode == TransportMode::Pipeline)
        .unwrap()
        .speed_m_per_hour = 10;
    for rule in &mut catalog.rules {
        rule.loss_ppm_per_km = 100;
    }
    let network = line(&catalog, &region(2000), TransportMode::Pipeline);
    let mut a = LogisticsState::new(catalog, network).unwrap();
    a.deposit(NodeId(0), "brine", Grams(100_000)).unwrap();
    a.dispatch(&request("brine", 100_000, 2)).unwrap();
    a.advance_day().unwrap();
    let mut b = LogisticsState::load_json(&a.save_json().unwrap()).unwrap();
    assert!(!b.shipments().is_empty());
    assert!(b.reservations().keys().any(|&d| d > b.day()));
    for _ in 0..12 {
        assert_eq!(a.advance_day().unwrap(), b.advance_day().unwrap());
        assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
        balanced(&a);
    }
    assert!(b.conservation_audit().unwrap()["brine"].recovered_residue.0 > 0);
}

#[test]
fn oversized_valid_parameters_return_overflow_instead_of_panicking() {
    let world = region(2000);
    let mut catalog = Catalog::bundled().unwrap();
    let road = catalog
        .modes
        .iter_mut()
        .find(|m| m.mode == TransportMode::Road)
        .unwrap();
    road.cost_microcredits_per_kg_km = 1_000_000_000;
    road.energy_joules_per_kg_km = 1_000_000_000;
    road.capacity_grams_per_day = 1_000_000_000_000_000;
    let mut network = line(&catalog, &world, TransportMode::Road);
    network
        .add_link(
            world.truth(),
            &catalog,
            LinkPlan {
                id: LinkId(3),
                a: NodeId(0),
                b: NodeId(2),
                mode: TransportMode::Road,
                path: (20..=24).map(cell).collect(),
            },
        )
        .unwrap();
    let result = network.route(&catalog, &request("limestone", 900_000_000_000_000, 2));
    assert_eq!(result, Err(LogisticsError::Overflow));
}
