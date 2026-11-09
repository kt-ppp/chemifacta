//! W4 profiling: load a planet save and time the parts of one planet day.
//! Run: cargo run -p chemifacta-planet --release --example profile_w4 <save.json> [days]
//! (write the save with `MEASURE_W1_SAVE=<path>` and the `measure_w1` example).
use std::time::Instant;

use chemifacta_planet::*;

fn ms(t: Instant, n: u32) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0 / f64::from(n)
}

fn main() {
    let path = std::env::args().nth(1).expect("planet save path");
    let bytes = std::fs::read(path).unwrap();
    let t = Instant::now();
    let world = World::load_json(&bytes).unwrap();
    println!("load_json: {:.1} ms", ms(t, 1));
    let t = Instant::now();
    let saved = world.save_json().unwrap();
    println!("save_json: {:.1} ms ({} bytes)", ms(t, 1), saved.len());
    let legacy = world.save_json_legacy().unwrap();
    println!(
        "legacy save identical to the loaded bytes: {}; new -> load -> legacy identical: {}",
        legacy == bytes,
        World::load_json(&saved)
            .unwrap()
            .save_json_legacy()
            .unwrap()
            == bytes
    );
    for (n, s) in world.regions() {
        println!(
            "  region {n}: world {} (legacy {}), runtime {} (legacy {}), environment {}",
            s.region().save_json().unwrap().len(),
            s.region().save_json_legacy().unwrap().len(),
            s.industry().save_json().unwrap().len(),
            s.industry().save_json_legacy().unwrap().len(),
            s.industry().environment().save_json().unwrap().len()
        );
    }
    let n = 5;
    let days: u32 = std::env::args()
        .nth(2)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0);
    let mut world = world;
    world.set_parallel(std::env::var("PAR").is_ok());
    for d in 0..days.max(1) {
        let t = Instant::now();
        let r = world.advance_day().unwrap();
        let day = ms(t, 1);
        let t = Instant::now();
        drop(r);
        println!(
            "planet day {d}: {day:.2} ms (report drop {:.2} ms)",
            ms(t, 1)
        );
    }
    let t = Instant::now();
    for _ in 0..n {
        std::hint::black_box(world.economy().clone());
    }
    println!("economy clone: {:.2} ms", ms(t, n));
    let t = Instant::now();
    for _ in 0..n {
        std::hint::black_box(world.config().clone());
    }
    println!("config clone: {:.2} ms", ms(t, n));
    let t = Instant::now();
    for _ in 0..n {
        std::hint::black_box(world.regions().clone());
    }
    println!("regions clone: {:.2} ms", ms(t, n));
    let t = Instant::now();
    for _ in 0..n {
        std::hint::black_box(world.knowledge().clone());
        std::hint::black_box(world.network().clone());
    }
    println!("knowledge+network clone: {:.2} ms", ms(t, n));
    let t = Instant::now();
    for _ in 0..n {
        assert!(world.conservation_audit().unwrap().balanced);
    }
    println!("planet audit: {:.2} ms", ms(t, n));
    for (number, s) in world.regions() {
        let env = s.industry().environment();
        let t = Instant::now();
        for _ in 0..n {
            std::hint::black_box(env.conservation_audit().unwrap());
        }
        let env_audit = ms(t, n);
        let t = Instant::now();
        for _ in 0..n {
            std::hint::black_box(s.region().conservation_audit().unwrap());
        }
        let world_audit = ms(t, n);
        let t = Instant::now();
        for _ in 0..n {
            std::hint::black_box(s.industry().logistics().conservation_audit().unwrap());
        }
        let logistics_audit = ms(t, n);
        let t = Instant::now();
        for _ in 0..n {
            std::hint::black_box(s.industry().conservation_audit(s.region()).unwrap());
        }
        let region_audit = ms(t, n);
        let t = Instant::now();
        for _ in 0..n {
            std::hint::black_box(env.unsupported_processes());
        }
        let unsupported = ms(t, n);
        let t = Instant::now();
        for _ in 0..n {
            std::hint::black_box(env.city_indicators().unwrap());
        }
        let indicators = ms(t, n);
        let t = Instant::now();
        for _ in 0..n {
            let mut e = env.clone();
            e.advance_day(chemifacta_environment::DayForcing {
                day: env.day() + 1,
                emissions: vec![],
                rain_mm_day: 1.0,
                withdrawals_liters: Default::default(),
            })
            .unwrap();
        }
        let env_day = ms(t, n);
        let t = Instant::now();
        for _ in 0..n {
            std::hint::black_box(s.region().clone());
        }
        let region_clone = ms(t, n);
        let t = Instant::now();
        for _ in 0..n {
            std::hint::black_box(s.industry().clone());
        }
        let industry_clone = ms(t, n);
        println!(
            "region {number}: env day {env_day:.2}, env audit {env_audit:.2}, world audit {world_audit:.2}, logistics audit {logistics_audit:.2}, region audit {region_audit:.2}, unsupported {unsupported:.2}, indicators {indicators:.2}, region clone {region_clone:.3}, industry clone {industry_clone:.3} ms; nodes {}, land {}, nonempty land {}",
            env.water_nodes().len(),
            env.land_cells().len(),
            env.land_cells()
                .values()
                .filter(|c| c.stock.total().unwrap().0 > 0)
                .count(),
        );
    }
}
