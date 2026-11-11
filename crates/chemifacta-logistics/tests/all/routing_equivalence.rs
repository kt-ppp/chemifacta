use std::collections::BTreeMap;

use chemifacta_logistics::*;
use serde::Deserialize;

#[path = "../support/legacy.rs"]
mod legacy;

#[derive(Deserialize)]
struct Case {
    request: FreightRequest,
    usage: BTreeMap<LinkId, Grams>,
    result: Result<RouteQuote, String>,
}
#[derive(Deserialize)]
struct Baseline {
    catalog: Catalog,
    network: Network,
    cases: Vec<Case>,
    flows: Vec<DailyFlow>,
    sites: Vec<serde_json::Value>,
}
fn baseline() -> Baseline {
    serde_json::from_str(include_str!("../fixtures/m11_baseline.json")).unwrap()
}
fn site_bytes(e: SiteEvaluation) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "site": e.site, "cost": e.cost_microcredits_per_day,
        "energy":e.energy_joules_per_day, "sources":e.energy_by_source_joules_per_day,
        "routes":e.routes, "loads":e.link_load_grams_per_day,
    }))
    .unwrap()
}
fn assert_route(
    actual: Result<RouteQuote, LogisticsError>,
    expected: Result<RouteQuote, LogisticsError>,
) {
    // Byte equality covers every leg, direction, container, rounding, residue,
    // source breakdown, total, and request, not just the shortest-path weight.
    assert_eq!(actual, expected);
    assert_eq!(
        serde_json::to_vec(&actual.map_err(|e| format!("{e:?}"))).unwrap(),
        serde_json::to_vec(&expected.map_err(|e| format!("{e:?}"))).unwrap(),
    );
}

#[test]
fn saved_pre_optimization_quotes_and_site_outputs_are_byte_identical() {
    let b = baseline();
    // Validate the frozen network and catalog through the production loader path.
    let state = LogisticsState::new(b.catalog.clone(), b.network).unwrap();
    for case in b.cases {
        let actual = state
            .network()
            .route_with_usage(state.catalog(), &case.request, &case.usage)
            .map_err(|e| format!("{e:?}"));
        assert_eq!(
            serde_json::to_vec(&actual).unwrap(),
            serde_json::to_vec(&case.result).unwrap()
        );
    }
    for expected in b.sites {
        let site: NodeId = serde_json::from_value(expected["site"].clone()).unwrap();
        let actual = state
            .network()
            .evaluate_site(state.catalog(), site, &b.flows)
            .unwrap();
        assert_eq!(site_bytes(actual), serde_json::to_vec(&expected).unwrap());
    }
}

#[test]
fn legacy_oracle_matches_mutated_catalogs_capacities_and_cache_eviction() {
    let b = baseline();
    let oracle = legacy::LegacyNetwork::new(&b.network);
    let mut catalogs = vec![b.catalog.clone(); 7];
    for mode in &mut catalogs[1].modes {
        mode.cost_microcredits_per_kg_km = 0; // zero-weight cycles and ties
        mode.energy_joules_per_kg_km = 0;
    }
    catalogs[2].rules.reverse();
    for rule in &mut catalogs[3].rules {
        rule.loss_ppm_per_km = 1_000_000;
    }
    catalogs[4].modes.retain(|m| m.mode != TransportMode::Rail);
    for rule in &mut catalogs[5].rules {
        rule.load_factor_ppm = 0;
    }
    for mode in &mut catalogs[6].modes {
        mode.cost_microcredits_per_kg_km = u64::MAX;
    }
    for catalog in catalogs.iter().chain(catalogs.iter().rev()) {
        for case in &b.cases {
            assert_route(
                b.network
                    .route_with_usage(catalog, &case.request, &case.usage),
                oracle.route_with_usage(catalog, &case.request, &case.usage),
            );
        }
    }
    let mut r = b.cases[0].request.clone();
    for amount in [0, 1, 1_000_000_000_000_001, u64::MAX] {
        r.amount = Grams(amount);
        assert_route(
            b.network.route(&b.catalog, &r),
            oracle.route(&b.catalog, &r),
        );
    }
    r.amount = Grams(1);
    r.to = r.from;
    assert_route(
        b.network.route(&b.catalog, &r),
        oracle.route(&b.catalog, &r),
    );
    r.cargo = "missing".into();
    assert_route(
        b.network.route(&b.catalog, &r),
        oracle.route(&b.catalog, &r),
    );
    r.from = NodeId(12345);
    assert_route(
        b.network.route(&b.catalog, &r),
        oracle.route(&b.catalog, &r),
    );
}

#[test]
fn warmed_topology_is_invalidated_on_edits_and_excluded_from_state_bytes() {
    let mut b = baseline();
    let cold = b.network.clone();
    let before = serde_json::to_vec(&b.network).unwrap();
    b.network.route(&b.catalog, &b.cases[0].request).unwrap();
    assert_eq!(cold, b.network);
    assert_eq!(before, serde_json::to_vec(&b.network).unwrap());
    b.network
        .add_node(Node {
            id: NodeId(0),
            position: Position { x_m: 0, z_m: 0 },
        })
        .unwrap();
    let r = FreightRequest {
        to: NodeId(0),
        ..b.cases[0].request.clone()
    };
    assert_route(
        b.network.route(&b.catalog, &r),
        legacy::LegacyNetwork::new(&b.network).route(&b.catalog, &r),
    );
    let state = LogisticsState::new(b.catalog, b.network).unwrap();
    let bytes = state.save_json().unwrap();
    let restored = LogisticsState::load_json(&bytes).unwrap();
    assert_eq!(bytes, restored.save_json().unwrap());
}

#[test]
fn shared_capacity_site_allocation_matches_legacy_after_every_flow() {
    let b = baseline();
    let oracle = legacy::LegacyNetwork::new(&b.network);
    for mass in [1, 100_003, 2_000_000, 20_000_000, 500_000_000] {
        let mut flows = b.flows.clone();
        for flow in &mut flows {
            flow.grams_per_day = Grams(mass);
        }
        for &site in b.network.nodes().keys() {
            let actual = b.network.evaluate_site(&b.catalog, site, &flows);
            let expected = oracle.evaluate_site(&b.catalog, site, &flows);
            assert_eq!(actual, expected);
            if let (Ok(actual), Ok(expected)) = (actual, expected) {
                assert_eq!(site_bytes(actual), site_bytes(expected));
            }
        }
    }
}

#[test]
fn maximum_u64_weight_remains_reachable() {
    let b = baseline();
    let link = b
        .network
        .links()
        .values()
        .find(|l| l.mode == TransportMode::Road)
        .unwrap();
    let mut json = serde_json::to_value(&b.network).unwrap();
    json["links"]
        .as_object_mut()
        .unwrap()
        .retain(|id, _| *id == link.id.0.to_string());
    // Flatten this saved profile consistently, then validate its derived values.
    let mode = b.catalog.mode(TransportMode::Road).unwrap();
    let saved = &mut json["links"][link.id.0.to_string()];
    for point in saved["trace"].as_array_mut().unwrap() {
        point["elevation_mm"] = 0.into();
    }
    saved["length_mm"] = 250_000.into();
    saved["max_grade_ppm"] = 0.into();
    saved["capacity_grams_per_day"] = mode.capacity_grams_per_day.into();
    saved["construction_microcredits"] = (250 * mode.construction_microcredits_per_m).into();
    let network: Network = serde_json::from_value(json).unwrap();
    let state = LogisticsState::new(b.catalog.clone(), network).unwrap();
    let network = state.network();
    let mut catalog = b.catalog;
    catalog
        .rules
        .retain(|r| r.state != CargoState::BulkSolid || r.container == Container::Bulk);
    catalog
        .modes
        .iter_mut()
        .find(|m| m.mode == TransportMode::Road)
        .unwrap()
        .cost_microcredits_per_kg_km = u64::MAX;
    let request = FreightRequest {
        from: link.a,
        to: link.b,
        cargo: "limestone".into(),
        amount: Grams(4000),
        metric: RouteMetric::Cost,
    };
    let actual = network.route(&catalog, &request);
    assert_eq!(actual.as_ref().unwrap().cost_microcredits, u64::MAX);
    assert_route(
        actual,
        legacy::LegacyNetwork::new(network).route(&catalog, &request),
    );
}

#[test]
fn adding_lower_id_link_invalidates_warmed_topology_and_edge_costs() {
    use chemifacta_world::{Cell, GenerationConfig, Region};
    let mut b = baseline();
    let mut config = GenerationConfig::bundled().unwrap();
    config.ring_slope_mm = 2000;
    config.quadratic_slope_mm = 0;
    config.noise_amplitude_mm = 0;
    let world = Region::generate_with(42, &config).unwrap();
    let link = b
        .network
        .links()
        .values()
        .find(|l| l.mode == TransportMode::Road)
        .unwrap()
        .clone();
    let request = FreightRequest {
        from: link.a,
        to: link.b,
        cargo: "limestone".into(),
        amount: Grams(1),
        metric: RouteMetric::Distance,
    };
    b.network.route(&b.catalog, &request).unwrap();
    let path = link
        .trace
        .iter()
        .map(|p| Cell {
            x: p.position.x_m / config.spacing_m,
            z: p.position.z_m / config.spacing_m,
        })
        .collect();
    b.network
        .add_link(
            world.truth(),
            &b.catalog,
            LinkPlan {
                id: LinkId(0),
                a: link.a,
                b: link.b,
                mode: TransportMode::Road,
                path,
            },
        )
        .unwrap();
    let actual = b.network.route(&b.catalog, &request);
    assert_eq!(actual.as_ref().unwrap().legs[0].link, LinkId(0));
    assert_route(
        actual,
        legacy::LegacyNetwork::new(&b.network).route(&b.catalog, &request),
    );
    let used = b
        .network
        .links()
        .keys()
        .map(|&id| (id, Grams(u64::MAX)))
        .collect();
    assert_route(
        b.network.route_with_usage(&b.catalog, &request, &used),
        legacy::LegacyNetwork::new(&b.network).route_with_usage(&b.catalog, &request, &used),
    );
}
