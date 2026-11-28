//! Fictional dry, fault-bounded inland basin. Integer geomorphic approximation,
//! not a tectonic reconstruction or a time-calibrated landscape evolution model.
use super::generation::mix;
use crate::{Cell, GenerationConfig, Geology, Terrain};
use std::{cmp::Reverse, collections::BinaryHeap};

pub(crate) fn neighbours(index: usize, side: usize) -> impl Iterator<Item = usize> {
    let (x, z) = (index % side, index / side);
    [
        x.checked_sub(1).map(|v| z * side + v),
        z.checked_sub(1).map(|v| v * side + x),
        (x + 1 < side).then_some(index + 1),
        (z + 1 < side).then_some(index + side),
    ]
    .into_iter()
    .flatten()
}
fn noise(seed: u64, x: u32, z: u32, scale: u32, amplitude: u32) -> u32 {
    let sample = |gx: u32, gz: u32| {
        mix(seed ^ (u64::from(gx) << 32) ^ u64::from(gz)) % (u64::from(amplitude) + 1)
    };
    let blend = |q: u32| {
        let v = u64::from(q) * 1024 / u64::from(scale);
        v * v * (3072 - 2 * v) / 1048576
    };
    let (rx, rz) = (blend(x % scale), blend(z % scale));
    let (gx, gz) = (x / scale, z / scale);
    ((sample(gx, gz) * (1024 - rx) * (1024 - rz)
        + sample(gx + 1, gz) * rx * (1024 - rz)
        + sample(gx, gz + 1) * (1024 - rx) * rz
        + sample(gx + 1, gz + 1) * rx * rz)
        / 1048576) as u32
}
fn ridge(distance: i64, inner: i64, outer: i64, height: i64) -> i64 {
    let width = if distance < 0 { inner } else { outer };
    height * (width - distance.abs()).max(0) / width
}

// Truncated depositional cone opening into the basin from a mountain mouth.
fn fan_lobe(inward: i64, across: i64) -> i64 {
    if !(0..48).contains(&inward) {
        return 0;
    }
    let width = 7 + inward / 2;
    if across.abs() >= width {
        return 0;
    }
    (48 - inward) * 1500 * (width * width - across * across) / (width * width)
}

pub(crate) fn sculpt(terrain: &mut Terrain, center: Cell, seed: u64, c: &GenerationConfig) {
    let side = terrain.side as usize;
    let cells: Vec<_> = terrain.cells().collect();
    // Preserve the explicit zero-noise, zero-curvature planar configuration.
    // It remains useful for measuring distance/grade effects independently of
    // geomorphology. Normal scenarios use the fault/erosion model below.
    if c.noise_amplitude_mm == 0 && c.quadratic_slope_mm == 0 {
        let elev = std::sync::Arc::make_mut(&mut terrain.elevations_mm);
        for cell in cells {
            let dx = cell.x.abs_diff(center.x);
            let dz = cell.z.abs_diff(center.z);
            elev.push(
                c.floor_elevation_mm
                    + (dx + dz) * c.ring_slope_mm
                    + cell.x.saturating_sub(center.x + 12) * 2000
                    + center.z.saturating_sub(cell.z + 25) * 9000,
            );
        }
        condition(terrain, center.z as usize * side + center.x as usize);
        return;
    }
    // Coordinates normalized to 125 m in the 40 km reference region. Changing
    // sampling resolution preserves the large-scale geography, including hosts.
    let elev = std::sync::Arc::make_mut(&mut terrain.elevations_mm);
    for cell in cells {
        let x = cell.x * 320 / (c.side - 1);
        let z = cell.z * 320 / (c.side - 1);
        let dx = i64::from(x) - i64::from(center.x * 320 / (c.side - 1));
        let dz = i64::from(z) - i64::from(center.z * 320 / (c.side - 1));
        let r = ((dx * dx + dz * dz * 4 / 5) as u64).isqrt() as i64;
        let bend = i64::from(noise(seed ^ 11, 160, z, 60, 42)) - 21;
        let west = ridge(-dx - 109 - bend, 20, 46, 1_400_000) * (150 - dz.abs()).clamp(0, 38) / 38;
        let east =
            ridge(dx - 115 + bend, 22, 40, 1_350_000) * (154 - (dz + 12).abs()).clamp(0, 45) / 45;
        let north = ridge(-dz - 127 + dx / 10, 24, 40, 1_520_000)
            * (155 - (dx - 22).abs()).clamp(0, 50)
            / 50;
        let south =
            ridge(dz - 140 - dx / 15, 26, 38, 850_000) * (148 - (dx + 10).abs()).clamp(0, 60) / 60;
        let range = west.max(east).max(north).max(south);
        let rough = i64::from(noise(seed ^ 23, x, z, 24, 210_000))
            + i64::from(noise(seed ^ 31, x, z, 8, 100_000))
            + i64::from(noise(seed ^ 41, x, z, 3, 32_000));
        let segmentation = (i64::from(noise(seed ^ 79, x, z, 42, 1_600_000)) - 300_000).max(0);
        let relief = range * segmentation * (750_000 + rough) / 1_000_000 / 1_000_000;
        // Low-gradient former lake bed, branching fans at range fronts and two
        // raised shore terraces. Small warped shore lobes come from value noise.
        let shore_warp = i64::from(noise(seed ^ 53, x, z, 20, 18)) - 9;
        let shore = (dx * dx + dz * dz) / 32 + (r + shore_warp).max(0) * 180;
        let terrace = if r + shore_warp > 38 { 12_000 } else { 0 }
            + if r + shore_warp > 60 { 24_000 } else { 0 };
        let piedmont = (r - 42).max(0).pow(2) * i64::from(c.quadratic_slope_mm) / 4;
        let fan = i64::from(noise(seed ^ 67, x, z, 30, 46_000)) * (r - 24).clamp(0, 40) / 40;
        let outer_rim = (r - 160).max(0).pow(2) * 18;
        let fans =
            fan_lobe(dx + 78, dz + 62) + fan_lobe(85 - dx, dz - 45) + fan_lobe(dx + 92, dz - 83);
        let base = shore + terrace + piedmont + fan + fans + outer_rim;
        let parameter_scale = i64::from(c.ring_slope_mm) * 1000 / 4000;
        let h = i64::from(c.floor_elevation_mm)
            + (base + relief) * parameter_scale / 1000
            + i64::from(noise(seed, x, z, 8, c.noise_amplitude_mm));
        elev.push(h as u32);
    }
    let floor_index = center.z as usize * side + center.x as usize;
    elev[floor_index] = c.floor_elevation_mm;
    // Fixed iteration counts, stable heap keys and stable row order. Conditioning
    // connects minor closed hollows to the terminal lake without routing uphill.
    condition(terrain, floor_index);
    for _ in 0..12 {
        erode(terrain, floor_index);
        condition(terrain, floor_index);
    }
}

/// W1 coastal port: land slopes gently south to a sea that occupies the
/// southern third, embayed near the centre; sea floor deepens to the shelf
/// depth at the open southern edge, where `root` (the deepest cell) lies.
/// Fictional geography, same fixed conditioning/erosion as the basin.
pub(crate) fn sculpt_coast(terrain: &mut Terrain, root: Cell, seed: u64, c: &GenerationConfig) {
    let side = terrain.side as usize;
    let sea = i64::from(c.sea_level_mm.unwrap_or(0));
    let shelf = i64::from(c.shelf_depth_mm.unwrap_or(0));
    let cells: Vec<_> = terrain.cells().collect();
    let elev = std::sync::Arc::make_mut(&mut terrain.elevations_mm);
    for cell in cells {
        let x = i64::from(cell.x * 320 / (c.side - 1));
        let z = i64::from(cell.z * 320 / (c.side - 1));
        // Shoreline (reference units from the north edge): a bay around x=175,
        // an eastern headland and small value-noise irregularities.
        let bay = 35 * (2500 - (x - 175).pow(2)).max(0) / 2500;
        let headland = 18 * (x - 215).clamp(0, 30) / 30;
        let wiggle = i64::from(noise(seed ^ 91, x as u32, 0, 18, 12)) - 6;
        let shore = 205 - bay + headland + wiggle;
        let d = shore - z;
        let h = if d >= 0 {
            let plain = 1_500 + d * 280 + if d > 40 { 10_000 } else { 0 };
            let ridge_height = ridge(55 - z, 30, 50, 650_000);
            let segmentation =
                (i64::from(noise(seed ^ 79, x as u32, z as u32, 42, 1_600_000)) - 300_000).max(0);
            let rough = i64::from(noise(seed ^ 23, x as u32, z as u32, 24, 150_000))
                + i64::from(noise(seed ^ 31, x as u32, z as u32, 8, 60_000))
                + i64::from(noise(seed ^ 41, x as u32, z as u32, 3, 20_000));
            let upland = (ridge_height * segmentation / 1_000_000 + rough) * d.clamp(0, 60) / 60;
            // Limestone sea cliffs and plateau east of the headland.
            let cliff = if x > 220 {
                30_000 * d.clamp(0, 4) / 4
            } else {
                0
            };
            sea + plain + upland + cliff
        } else {
            let open = (320 - shore).max(1);
            sea - 1_000 - (shelf - 1_000) * (-d).min(open) / open
                + i64::from(noise(seed ^ 97, x as u32, z as u32, 16, 800))
        };
        elev.push(
            (h + i64::from(noise(seed, x as u32, z as u32, 8, c.noise_amplitude_mm / 4))) as u32,
        );
    }
    let root_index = root.z as usize * side + root.x as usize;
    let deepest = (sea - shelf - 1_000).max(0) as u32;
    elev[root_index] = deepest;
    condition(terrain, root_index);
    for _ in 0..12 {
        erode(terrain, root_index);
        condition(terrain, root_index);
    }
}

// W1.2 alluvial plain, in 125 m reference units (0..=320 across the region).
// The trunk river valley runs north to south along a meandering axis; the
// floodplain rises 190 mm per unit upstream (0.15%) and gently sideways; the
// valley sides rise to western sandstone and eastern limestone uplands.
const PLAIN_GRADE_MM: i64 = 190;
const PLAIN_SIDE_GRADE_MM: i64 = 30;
const PLAIN_UPLAND_GRADE_MM: i64 = 700;
const PLAIN_ROOT_FROM_EDGE: u32 = 12;
const PLAIN_BOWL_RADIUS: i64 = 10;

fn plain_axis(seed: u64, z: u32) -> i64 {
    160 + i64::from(noise(seed ^ 101, 7, z, 64, 60)) - 30
}
fn plain_half_width(seed: u64, x: u32, z: u32) -> i64 {
    108 + i64::from(noise(seed ^ 103, x, z, 48, 30)) - 15
}
fn plain_base(c: &GenerationConfig, z: u32) -> i64 {
    i64::from(c.floor_elevation_mm) + (320 - i64::from(z)) * PLAIN_GRADE_MM
}
/// Grid column of the valley axis at grid row `z_cell`.
pub(crate) fn plain_axis_cell(seed: u64, c: &GenerationConfig, z_cell: u32) -> u32 {
    let z = z_cell * 320 / (c.side - 1);
    (plain_axis(seed, z).clamp(0, 320) as u32) * (c.side - 1) / 320
}
/// Terminal floodplain lake cell, on the axis just inside the southern edge.
pub(crate) fn plain_root(seed: u64, c: &GenerationConfig) -> Cell {
    let z = (c.side - 1) - PLAIN_ROOT_FROM_EDGE * (c.side - 1) / 320;
    Cell {
        x: plain_axis_cell(seed, c, z),
        z,
    }
}
/// Height of the floodplain surface below `x, z` (axis grade + side grade).
fn plain_floodplain(seed: u64, c: &GenerationConfig, x: u32, z: u32) -> i64 {
    let d = (i64::from(x) - plain_axis(seed, z)).abs();
    plain_base(c, z) + d.min(plain_half_width(seed, x, z)) * PLAIN_SIDE_GRADE_MM
}

/// W1.2 alluvial plain: fictional depositional valley draining out of the
/// region through its southern edge. Same conditioning as the basins and a
/// few erosion passes; the root is a shallow floodplain lake whose sill is
/// the lowest rim cell (the outlet).
pub(crate) fn sculpt_plain(terrain: &mut Terrain, root: Cell, seed: u64, c: &GenerationConfig) {
    let side = terrain.side as usize;
    let rx = i64::from(root.x * 320 / (c.side - 1));
    let rz = i64::from(root.z * 320 / (c.side - 1));
    let depth = i64::from(c.initial_lake_depth_mm);
    let cells: Vec<_> = terrain.cells().collect();
    let elev = std::sync::Arc::make_mut(&mut terrain.elevations_mm);
    for cell in cells {
        let x = cell.x * 320 / (c.side - 1);
        let z = cell.z * 320 / (c.side - 1);
        let d = (i64::from(x) - plain_axis(seed, z)).abs();
        let w = plain_half_width(seed, x, z);
        let mut h = plain_floodplain(seed, c, x, z);
        if d > w {
            let up = d - w;
            let segmentation = (i64::from(noise(seed ^ 79, x, z, 42, 1_600_000)) - 300_000).max(0);
            let hills = i64::from(noise(seed ^ 23, x, z, 24, 40_000)) * segmentation / 1_300_000
                * up.min(30)
                / 30;
            h += up * PLAIN_UPLAND_GRADE_MM + hills;
        }
        let r2 = (i64::from(x) - rx).pow(2) + (i64::from(z) - rz).pow(2);
        if r2 < PLAIN_BOWL_RADIUS.pow(2) {
            h -= depth * (PLAIN_BOWL_RADIUS.pow(2) - r2) / PLAIN_BOWL_RADIUS.pow(2);
        }
        h += i64::from(noise(seed, x, z, 8, c.noise_amplitude_mm / 4));
        elev.push(h.max(0) as u32);
    }
    let root_index = root.z as usize * side + root.x as usize;
    let lowest = *elev.iter().min().unwrap_or(&0);
    elev[root_index] = lowest.min(elev[root_index]);
    condition(terrain, root_index);
    for _ in 0..4 {
        erode(terrain, root_index);
        condition(terrain, root_index);
    }
}

/// W1.2 plain lithology: floodplain alluvium (incl. low terraces up to 7 m
/// above the floodplain surface), eastern limestone uplands in the south,
/// sandstone uplands elsewhere. Fictional geology.
pub(crate) fn plain_geology(cell: Cell, height: u32, seed: u64, c: &GenerationConfig) -> Geology {
    let x = cell.x * 320 / (c.side - 1);
    let z = cell.z * 320 / (c.side - 1);
    if i64::from(height) < plain_floodplain(seed, c, x, z) + 7_000 {
        Geology::Alluvium
    } else if i64::from(x) > plain_axis(seed, z) && z > 100 {
        Geology::CarbonateHills
    } else {
        Geology::Sandstone
    }
}

/// Priority flood from the terminal lake. 1 mm fall resolves flat ties. Raised
/// hollows represent unresolved alluvial infill; this is generation only.
pub(crate) fn condition(t: &mut Terrain, root: usize) {
    let side = t.side as usize;
    let elev = std::sync::Arc::make_mut(&mut t.elevations_mm);
    let mut seen = vec![false; elev.len()];
    let mut down = vec![None; elev.len()];
    let mut queue = BinaryHeap::from([Reverse((elev[root], root))]);
    seen[root] = true;
    while let Some(Reverse((height, index))) = queue.pop() {
        for next in neighbours(index, side) {
            if seen[next] {
                continue;
            }
            seen[next] = true;
            elev[next] = elev[next].max(height + 1);
            down[next] = Some(Cell {
                x: (index % side) as u32,
                z: (index / side) as u32,
            });
            queue.push(Reverse((elev[next], next)));
        }
    }
    // Re-evaluate steepest descent after infilling, rather than retaining a
    // discovery-order spanning tree through slopes.
    for i in 0..elev.len() {
        down[i] = neighbours(i, side)
            .filter(|&n| elev[n] < elev[i])
            .min_by_key(|&n| (elev[n], n))
            .map(|n| Cell {
                x: (n % side) as u32,
                z: (n / side) as u32,
            });
    }
    t.downstream = std::sync::Arc::new(down);
}

/// Transfer equal cell volumes downslope (uniform-area interior approximation).
/// Stream-power incision and talus relaxation; no calibrated years implied.
fn erode(t: &mut Terrain, root: usize) {
    let side = t.side as usize;
    let elev = std::sync::Arc::make_mut(&mut t.elevations_mm);
    let down = &t.downstream;
    let mut order: Vec<_> = (0..elev.len()).collect();
    order.sort_unstable_by_key(|&i| Reverse((elev[i], i)));
    let mut flow = vec![1_u64; order.len()];
    let mut delta = vec![0_i64; order.len()];
    let mut sediment = vec![0_u64; order.len()];
    for &i in &order {
        if let Some(n) = down[i] {
            let j = n.z as usize * side + n.x as usize;
            flow[j] += flow[i];
            let drop = elev[i] - elev[j];
            let capacity = (flow[i].isqrt() * u64::from(drop) / 800).min(6000);
            if sediment[i] < capacity {
                let incision = (capacity - sediment[i]).min(u64::from(drop) / 4);
                delta[i] -= incision as i64;
                sediment[i] += incision;
            } else {
                let deposition = sediment[i] - capacity;
                delta[i] += deposition as i64;
                sediment[i] -= deposition;
            }
            sediment[j] += sediment[i];
        } else {
            delta[i] += sediment[i] as i64;
        }
        // Fixed talus threshold 0.55 m/m; transfer to one steepest neighbour.
        if let Some(j) = neighbours(i, side).min_by_key(|&j| (elev[j], j)) {
            let excess = elev[i].saturating_sub(elev[j] + t.spacing_m * 550);
            let talus = (excess / 8).min(4000);
            delta[i] -= i64::from(talus);
            delta[j] += i64::from(talus);
        }
    }
    // The terminal cell is the sediment sink too; preserve it as the unique
    // minimum by applying infill conditioning after conservative redistribution.
    for (i, d) in delta.into_iter().enumerate() {
        elev[i] = (i64::from(elev[i]) + d) as u32;
    }
    debug_assert!(elev[root] > 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn erosion_moves_sediment_without_creating_cell_volume() {
        let mut t = Terrain {
            side: 9,
            spacing_m: 125,
            elevations_mm: std::sync::Arc::new(
                (0..81)
                    .map(|i| {
                        let x = (i % 9_i32 - 4).unsigned_abs();
                        let z = (i / 9_i32 - 4).unsigned_abs();
                        280_000 + (x + z) * 80_000 + (x * x + z * z) * 6_000
                    })
                    .collect(),
            ),
            downstream: std::sync::Arc::new(vec![]),
            geology: std::sync::Arc::new(vec![]),
            sea_level_mm: None,
            sorted_bed_mm: std::sync::Arc::new(vec![]),
            sorted_bed_q: std::sync::Arc::new(vec![]),
        };
        condition(&mut t, 40);
        let initial = t.elevations_mm.clone();
        let volume = initial.iter().map(|&h| u64::from(h)).sum::<u64>();
        erode(&mut t, 40);
        assert_ne!(t.elevations_mm, initial);
        assert_eq!(
            volume,
            t.elevations_mm.iter().map(|&h| u64::from(h)).sum::<u64>()
        );
        condition(&mut t, 40);
        for i in 0..81 {
            if i == 40 {
                assert_eq!(t.downstream[i], None);
                continue;
            }
            let next = t.downstream[i].unwrap();
            assert!(t.elevations_mm[next.z as usize * 9 + next.x as usize] < t.elevations_mm[i]);
        }
    }
}
