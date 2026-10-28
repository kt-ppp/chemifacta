//! Nonasserting reproducible benchmark; run with --release.
use std::{hint::black_box, time::Instant};

use chemifacta_logistics::*;
use chemifacta_world::Region;

fn main() -> Result<(), LogisticsError> {
    const COUNT: usize = 100;
    let region = Region::generate(0x4348_454d)?;
    let catalog = Catalog::bundled()?;
    let start = Instant::now();
    let network = Network::regional_roads(region.truth(), &catalog)?;
    let build = start.elapsed();
    let nodes: Vec<_> = network.nodes().keys().copied().collect();
    let pairs: Vec<_> = (0..COUNT)
        .map(|i| FreightRequest {
            from: nodes[i * nodes.len() / COUNT],
            to: nodes[(i * 173 + nodes.len() / 2) % nodes.len()],
            cargo: "limestone".into(),
            amount: Grams(100_000),
            metric: RouteMetric::Cost,
        })
        .collect();
    black_box(network.route(&catalog, &pairs[0])?);
    let start = Instant::now();
    let mut checksum = 0_u64;
    for r in &pairs {
        checksum = checksum.wrapping_add(black_box(network.route(&catalog, r)?).cost_microcredits);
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
            black_box(network.evaluate_site(&catalog, site, &flows)?).cost_microcredits_per_day,
        );
    }
    let sites = start.elapsed();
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
        "extent_m={} nodes={} links={} build_ms={:.3} pairs={} routes_total_ms={:.3} route_mean_us={:.3} sites={} flows_per_site=2 sites_total_ms={:.3} site_mean_us={:.3} save_bytes={} checksum={}",
        region.truth().terrain().extent_m(),
        state.network().nodes().len(),
        state.network().links().len(),
        build.as_secs_f64() * 1000.0,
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
