//! Terrain diagnostics only: floating point is never written to world state.
use chemifacta_world::*;
use std::{collections::BTreeSet, time::Instant};
fn main() -> Result<(), WorldError> {
    let seed = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(8141);
    let start = Instant::now();
    let region = Region::generate(seed)?;
    let elapsed = start.elapsed();
    let t = region.truth().terrain();
    let h = t.elevations_mm();
    let mean = h.iter().map(|&v| f64::from(v) / 1000.).sum::<f64>() / h.len() as f64;
    let sd = (h
        .iter()
        .map(|&v| (f64::from(v) / 1000. - mean).powi(2))
        .sum::<f64>()
        / h.len() as f64)
        .sqrt();
    let lake = t.lake_geometry(region.truth().lakes()[0].stock.water)?;
    let edges: BTreeSet<_> = region
        .truth()
        .rivers()
        .iter()
        .flat_map(|r| r.path.windows(2).map(|p| (p[0], p[1])))
        .collect();
    let length = edges.len() as u64 * u64::from(t.spacing_m());
    let playa = t
        .cells()
        .filter(|&c| {
            t.geology_at(c) == Some(Geology::Evaporite)
                && t.elevation_mm(c).unwrap() >= lake.surface_elevation_mm
        })
        .count() as u64
        * u64::from(t.spacing_m()).pow(2);
    let mut steep = 0;
    let mut max_grade = 0_u32;
    for c in t.cells() {
        if let Some(n) = t.downstream(c) {
            let grade =
                (t.elevation_mm(c).unwrap() - t.elevation_mm(n).unwrap()) * 1000 / t.spacing_m();
            steep += usize::from(grade > 200_000);
            max_grade = max_grade.max(grade);
        }
    }
    println!("slope_over_20_percent_cells={steep} max_downstream_grade_ppm={max_grade}");
    let bytes = region.save_json()?;
    println!(
        "seed={seed} side={} spacing_m={} min_m={:.3} max_m={:.3} mean_m={mean:.3} sd_m={sd:.3} river_unique_km={:.3} river_paths={} lake_km2={:.6} dry_evaporite_km2={:.6} lake_level_m={:.3} generation_ms={:.3} save_bytes={}",
        t.side(),
        t.spacing_m(),
        f64::from(*h.iter().min().unwrap()) / 1000.,
        f64::from(*h.iter().max().unwrap()) / 1000.,
        length as f64 / 1000.,
        region.truth().rivers().len(),
        lake.surface_area_m2 as f64 / 1e6,
        playa as f64 / 1e6,
        f64::from(lake.surface_elevation_mm) / 1000.,
        elapsed.as_secs_f64() * 1000.,
        bytes.len()
    );
    for d in region.truth().deposits() {
        println!(
            "{:?} x_m={} z_m={}",
            d.mineral, d.position.x_m, d.position.z_m
        );
    }
    for c in region.truth().cities() {
        println!("city x_m={} z_m={}", c.position.x_m, c.position.z_m);
    }
    if let Some(path) = std::env::args().nth(2) {
        std::fs::write(path, bytes).unwrap();
    }
    Ok(())
}
