//! Regenerate the frozen pre-M11.1 oracle fixture, never using the optimized router.
use chemifacta_logistics::*;
use chemifacta_world::{Cell, GenerationConfig, Region};
use std::collections::BTreeMap;
#[path = "../tests/support/legacy.rs"]
mod legacy;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = GenerationConfig::bundled()?;
    config.ring_slope_mm = 2000;
    config.quadratic_slope_mm = 0;
    config.noise_amplitude_mm = 0;
    let world = Region::generate_with(42, &config)?;
    let mut catalog = Catalog::bundled()?;
    // Exercise residues, alternate matching containers, and tie breaking.
    for rule in &mut catalog.rules {
        rule.loss_ppm_per_km = 101;
    }
    let mut alternate = catalog
        .rules
        .iter()
        .find(|r| r.container == Container::Bulk)
        .unwrap()
        .clone();
    alternate.container = Container::Sack;
    alternate.load_factor_ppm = 800_000;
    catalog.rules.insert(0, alternate);
    let mut network = Network::default();
    let cells: Vec<_> = (0..9)
        .map(|i| Cell {
            x: 20 + i % 3,
            z: 140 + i / 3,
        })
        .collect();
    let ids: Vec<_> = (0..9)
        .map(|i| NodeId(if i == 8 { u32::MAX } else { i * 1009 + 7 }))
        .collect();
    for i in (0..9).rev() {
        network.add_node(Node {
            id: ids[i],
            position: world.truth().terrain().position(cells[i]).unwrap(),
        })?;
    }
    let mut link_id = 1000;
    for i in 0..9 {
        for j in i + 1..9 {
            if cells[i].x.abs_diff(cells[j].x) + cells[i].z.abs_diff(cells[j].z) != 1 {
                continue;
            }
            for mode in [
                TransportMode::Road,
                TransportMode::Rail,
                TransportMode::Pipeline,
            ] {
                link_id -= 7;
                network.add_link(
                    world.truth(),
                    &catalog,
                    LinkPlan {
                        id: LinkId(link_id),
                        a: ids[i],
                        b: ids[j],
                        mode,
                        path: vec![cells[i], cells[j]],
                    },
                )?;
            }
        }
    }
    let legacy = legacy::LegacyNetwork::new(&network);
    let mut cases = Vec::new();
    for (i, cargo) in catalog.cargo.iter().enumerate() {
        for (m, metric) in [
            RouteMetric::Distance,
            RouteMetric::Cost,
            RouteMetric::Time,
            RouteMetric::Energy,
        ]
        .into_iter()
        .enumerate()
        {
            for variant in 0..3 {
                let request = FreightRequest {
                    from: ids[(i + m) % 9],
                    to: ids[(i * 3 + m + 4) % 9],
                    cargo: cargo.id.clone(),
                    amount: Grams([100_003, 20_000_000, 1_000_000_000_000_000][variant]),
                    metric,
                };
                let usage: BTreeMap<_, _> = network
                    .links()
                    .iter()
                    .filter(|(id, _)| variant == 1 && id.0 % 3 == 0)
                    .map(|(&id, l)| (id, Grams(l.capacity_grams_per_day)))
                    .collect();
                let result = legacy
                    .route_with_usage(&catalog, &request, &usage)
                    .map_err(|e| format!("{e:?}"));
                cases.push(
                    serde_json::json!({ "request": request, "usage": usage, "result": result }),
                );
            }
        }
    }
    let _ = legacy.route(
        &catalog,
        &FreightRequest {
            from: ids[0],
            to: ids[8],
            cargo: "limestone".into(),
            amount: Grams(1),
            metric: RouteMetric::Cost,
        },
    )?;
    let flows = vec![
        DailyFlow {
            id: "raw".into(),
            counterparty: ids[0],
            direction: FlowDirection::Procurement,
            cargo: "limestone".into(),
            grams_per_day: Grams(100_003),
        },
        DailyFlow {
            id: "product".into(),
            counterparty: ids[8],
            direction: FlowDirection::Shipment,
            cargo: "soda_ash".into(),
            grams_per_day: Grams(50_003),
        },
    ];
    let sites: Vec<_> = ids.iter().map(|&site| {
        let e = legacy.evaluate_site(&catalog, site, &flows).unwrap();
        serde_json::json!({ "site":site, "cost":e.cost_microcredits_per_day, "energy":e.energy_joules_per_day, "sources":e.energy_by_source_joules_per_day, "routes":e.routes, "loads":e.link_load_grams_per_day })
    }).collect();
    let snapshot = serde_json::json!({ "catalog": catalog, "network": network, "cases":cases, "flows":flows, "sites":sites });
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m11_baseline.json");
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(path, serde_json::to_vec(&snapshot)?)?;
    Ok(())
}
