//! Reproducible, nonasserting microbenchmark; run with --release.
use std::{hint::black_box, time::Instant};

use chemifacta_world::{Region, WorldError};

fn main() -> Result<(), WorldError> {
    const GENERATIONS: u32 = 100;
    const DAYS: u32 = 10_000;
    let warm = Region::generate(0)?;
    black_box(warm);
    let start = Instant::now();
    for seed in 0..GENERATIONS {
        black_box(Region::generate(u64::from(seed))?);
    }
    let generation = start.elapsed();
    let mut region = Region::generate(0x4348_454d)?;
    let initial_hash = fingerprint(&region.save_json()?);
    let start = Instant::now();
    for _ in 0..DAYS {
        black_box(region.advance_day()?);
    }
    let daily = start.elapsed();
    let audit = region.conservation_audit()?;
    if !audit.is_balanced() {
        return Err(WorldError::Invalid("benchmark conservation".into()));
    }
    let bytes = region.save_json()?;
    println!(
        "extent_m={} side={} generations={} generation_mean_us={:.3} days={} day_mean_us={:.3} save_bytes={} initial_fnv64={:016x} final_fnv64={:016x} balanced={}",
        region.truth().terrain().extent_m(),
        region.truth().terrain().side(),
        GENERATIONS,
        generation.as_secs_f64() * 1_000_000.0 / f64::from(GENERATIONS),
        DAYS,
        daily.as_secs_f64() * 1_000_000.0 / f64::from(DAYS),
        bytes.len(),
        initial_hash,
        fingerprint(&bytes),
        audit.is_balanced()
    );
    Ok(())
}

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
    })
}
