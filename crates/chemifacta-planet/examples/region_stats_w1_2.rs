//! W1.2 diagnostics: geology shares, lake, outlet, deposits and springs of the
//! generated regions 4..=6 for a few planet seeds. Floating point is used for
//! printing only; no state is written.
//! `cargo run -p chemifacta-planet --release --example region_stats_w1_2`
use chemifacta_planet::PlanetConfig;
use std::collections::BTreeMap;

fn main() {
    let config = PlanetConfig::bundled().expect("planet config");
    for number in 4..=6 {
        for seed in [1_u64, 2, 0x4348_454d, 99, 12345] {
            let region = match config.generate_region(seed, number) {
                Ok(r) => r,
                Err(e) => {
                    println!("slot {number} seed {seed}: ERROR {e}");
                    continue;
                }
            };
            let t = region.truth();
            let terrain = t.terrain();
            let lake = &t.lakes()[0];
            let g = terrain.lake_geometry(lake.stock.water).unwrap();
            let mut counts: BTreeMap<String, f64> = BTreeMap::new();
            let mut land = 0.0;
            for cell in terrain.cells() {
                if terrain.elevation_mm(cell).unwrap() >= g.surface_elevation_mm {
                    land += 1.0;
                    *counts
                        .entry(format!("{:?}", terrain.geology_at(cell).unwrap()))
                        .or_default() += 1.0;
                }
            }
            let shares: Vec<String> = counts
                .iter()
                .map(|(k, v)| format!("{k} {:.1}", v * 100.0 / land))
                .collect();
            let salts = lake.stock.salts.total().unwrap().0 as f64;
            let rim = (0..terrain.side())
                .flat_map(|i| {
                    let l = terrain.side() - 1;
                    [
                        chemifacta_world::Cell { x: i, z: 0 },
                        chemifacta_world::Cell { x: i, z: l },
                        chemifacta_world::Cell { x: 0, z: i },
                        chemifacta_world::Cell { x: l, z: i },
                    ]
                })
                .min_by_key(|c| (terrain.elevation_mm(*c), *c))
                .unwrap();
            println!(
                "slot {number} seed {seed}: [{}] lake {:.2} km2 level {:.1} m floor {:.1} m spill {:.1} m outlet ({}, {}) salinity {:.2} g/L rivers {} city ({},{}) pop {}",
                shares.join(", "),
                g.surface_area_m2 as f64 / 1e6,
                f64::from(g.surface_elevation_mm) / 1000.0,
                f64::from(terrain.elevation_mm(lake.minimum).unwrap()) / 1000.0,
                f64::from(g.spill_elevation_mm) / 1000.0,
                rim.x,
                rim.z,
                salts / lake.stock.water.0 as f64,
                t.rivers().len(),
                t.cities()[0].position.x_m,
                t.cities()[0].position.z_m,
                t.cities()[0].population,
            );
            if number == 5 {
                let mut next = region.clone();
                let day = next.advance_day().unwrap();
                let l = &day.lakes[0];
                println!(
                    "    day 1: runoff {:.3e} L, rain {:.3e} L, evaporation {:.3e} L, outflow {:.3e} L ({:.1} m3/s), lake {:.3e} L, residence {:.1} days",
                    l.runoff.water.0 as f64,
                    l.precipitation.0 as f64,
                    l.evaporation.0 as f64,
                    l.spill.water.0 as f64,
                    l.spill.water.0 as f64 / 86_400_000.0,
                    l.after.water.0 as f64,
                    l.after.water.0 as f64 / l.spill.water.0 as f64
                );
            }
            for d in t.deposits() {
                println!(
                    "    {:?} at ({}, {}) {:.0} t grade {:.1}%",
                    d.mineral,
                    d.position.x_m,
                    d.position.z_m,
                    d.remaining().unwrap().0 as f64 / 1e6,
                    f64::from(d.grade_ppm().unwrap()) / 1e4
                );
            }
            for s in t.springs() {
                let brook = t.rivers().iter().find(|r| r.id == s.river).unwrap();
                println!(
                    "    spring at ({}, {}) brook {} cells",
                    s.position.x_m,
                    s.position.z_m,
                    brook.path.len()
                );
            }
        }
    }
}
