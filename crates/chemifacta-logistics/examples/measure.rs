//! Nonasserting reproducible benchmark; run with --release.
use std::{hint::black_box, time::Instant};

use chemifacta_logistics::*;
use chemifacta_world::Region;
#[path = "../tests/support/legacy.rs"]
mod legacy;

fn connected_nodes(network: &Network) -> Vec<NodeId> {
    let mut adjacent = std::collections::BTreeMap::<NodeId, Vec<NodeId>>::new();
    for link in network.links().values() {
        adjacent.entry(link.a).or_default().push(link.b);
        adjacent.entry(link.b).or_default().push(link.a);
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut largest = Vec::new();
    for &node in network.nodes().keys() {
        if !seen.insert(node) {
            continue;
        }
        let mut component = vec![node];
        let mut i = 0;
        while i < component.len() {
            for &other in adjacent.get(&component[i]).into_iter().flatten() {
                if seen.insert(other) {
                    component.push(other);
                }
            }
            i += 1;
        }
        if component.len() > largest.len() {
            largest = component;
        }
    }
    largest.sort_unstable();
    largest
}

fn main() -> Result<(), LogisticsError> {
    const COUNT: usize = 100;
    let region = Region::generate(0x4348_454d)?;
    let catalog = Catalog::bundled()?;
    let start = Instant::now();
    let network = Network::regional_roads(region.truth(), &catalog)?;
    let build = start.elapsed();
    let nodes = connected_nodes(&network);
    let legacy = legacy::LegacyNetwork::new(&network);
    let use_legacy = std::env::args().any(|a| a == "--legacy");
    let route = |r: &FreightRequest| {
        if use_legacy {
            legacy.route(&catalog, r)
        } else {
            network.route(&catalog, r)
        }
    };
    let pairs: Vec<_> = (0..COUNT)
        .map(|i| FreightRequest {
            from: nodes[i * nodes.len() / COUNT],
            to: nodes[(i * 173 + nodes.len() / 2) % nodes.len()],
            cargo: "limestone".into(),
            amount: Grams(100_000),
            metric: RouteMetric::Cost,
        })
        .collect();
    let start = Instant::now();
    black_box(route(&pairs[0])?);
    let cold_route = start.elapsed();
    let start = Instant::now();
    let mut checksum = 0_u64;
    for r in &pairs {
        checksum = checksum.wrapping_add(black_box(route(r)?).cost_microcredits);
    }
    let routes = start.elapsed();
    let flows = [
        DailyFlow {
            id: "raw".into(),
            counterparty: nodes[0],
            direction: FlowDirection::Procurement,
            cargo: "limestone".into(),
            grams_per_day: Grams(100_000),
        },
        DailyFlow {
            id: "product".into(),
            counterparty: *nodes
                .last()
                .ok_or(LogisticsError::Missing("benchmark nodes"))?,
            direction: FlowDirection::Shipment,
            cargo: "soda_ash".into(),
            grams_per_day: Grams(50_000),
        },
    ];
    let start = Instant::now();
    for i in 0..COUNT {
        let site = nodes[i * nodes.len() / COUNT];
        checksum = checksum.wrapping_add(
            black_box(if use_legacy {
                legacy.evaluate_site(&catalog, site, &flows)
            } else {
                network.evaluate_site(&catalog, site, &flows)
            }?)
            .cost_microcredits_per_day,
        );
    }
    let sites = start.elapsed();
    let verify = std::env::args().any(|a| a == "--verify");
    if verify {
        for r in &pairs {
            let actual = network.route(&catalog, r)?;
            let expected = legacy.route(&catalog, r)?;
            assert_eq!(actual, expected);
            assert_eq!(
                serde_json::to_vec(&actual).unwrap(),
                serde_json::to_vec(&expected).unwrap()
            );
        }
        for i in 0..COUNT {
            let site = nodes[i * nodes.len() / COUNT];
            let actual = network.evaluate_site(&catalog, site, &flows)?;
            let expected = legacy.evaluate_site(&catalog, site, &flows)?;
            assert_eq!(actual, expected);
            assert_eq!(
                serde_json::to_vec(&actual.routes).unwrap(),
                serde_json::to_vec(&expected.routes).unwrap()
            );
        }
    }
    drop(legacy);
    let mut state = LogisticsState::new(catalog, network)?;
    state.deposit(pairs[0].from, "limestone", Grams(100_000))?;
    state.dispatch(&pairs[0])?;
    let bytes = state.save_json()?;
    let restored = LogisticsState::load_json(&bytes)?;
    if bytes != restored.save_json()?
        || !restored
            .conservation_audit()?
            .values()
            .all(CargoBalance::is_balanced)
    {
        return Err(LogisticsError::Invalid(
            "benchmark save/conservation".into(),
        ));
    }
    println!(
        "legacy={} component_nodes={} extent_m={} nodes={} links={} build_ms={:.3} cold_route_ms={:.3} verified={} pairs={} routes_total_ms={:.3} route_mean_us={:.3} sites={} flows_per_site=2 sites_total_ms={:.3} site_mean_us={:.3} save_bytes={} checksum={}",
        use_legacy,
        nodes.len(),
        region.truth().terrain().extent_m(),
        state.network().nodes().len(),
        state.network().links().len(),
        build.as_secs_f64() * 1000.0,
        cold_route.as_secs_f64() * 1000.0,
        verify,
        COUNT,
        routes.as_secs_f64() * 1000.0,
        routes.as_secs_f64() * 1_000_000.0 / COUNT as f64,
        COUNT,
        sites.as_secs_f64() * 1000.0,
        sites.as_secs_f64() * 1_000_000.0 / COUNT as f64,
        bytes.len(),
        checksum
    );
    Ok(())
}
