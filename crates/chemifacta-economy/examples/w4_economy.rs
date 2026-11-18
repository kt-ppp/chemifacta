//! W4 economy benchmark: the ledger of the 6-region, 9-factory measurement
//! (211 entries a day: labor in the day update, then each factory's feed,
//! freight and disposal charges of regions 1-3, as `measure_w1 1 6` books
//! them), economy only. Saves after 30 and 365 days, the cost of
//! `Economy::clone` and of one day update, and of the snapshot day.
//! Run: cargo run -p chemifacta-economy --release --example w4_economy [steady|varying]
//! `varying` changes the amounts every day (no day pattern repeats within 89 days).
//! `W4_ECONOMY_SAVES=<dir>` writes the saves after 30 and 365 days.
use std::time::Instant;

use chemifacta_economy::{
    CityMarketSettings, DemandMultiplier, Economy, ExportSettings, LedgerCategory, LedgerRegion,
};

const FUEL: LedgerCategory = LedgerCategory::FuelAndRawMaterial;
const TRANSPORT: LedgerCategory = LedgerCategory::Transport;
const DISPOSAL: LedgerCategory = LedgerCategory::Disposal;

/// One factory's daily charges (category, description, silver).
fn factory(
    ammonia: bool,
    waste: u64,
    water_freight: bool,
) -> Vec<(LedgerCategory, &'static str, u64)> {
    let (method, feed, feed_cost, second, second_cost) = if ammonia {
        ("アンモニア法", "鹹水", 111, "アンモニア", 34)
    } else {
        ("硫酸塩法", "食塩", 40, "硫酸", 239)
    };
    let mut rows = vec![
        (DISPOSAL, method, 2),
        (FUEL, method, 1),
        (FUEL, feed, feed_cost),
        (TRANSPORT, "輸送", 1),
        (DISPOSAL, "処分", waste),
    ];
    if ammonia {
        rows.extend([
            (FUEL, "鹹水", 1),
            (TRANSPORT, "輸送", 2),
            (DISPOSAL, "処分", 1),
            (FUEL, second, second_cost),
        ]);
    } else {
        rows.push((FUEL, second, second_cost));
    }
    for (material, cost) in [("炭", 2), ("石灰石", 26), ("炭", 4)] {
        rows.extend([
            (FUEL, material, cost),
            (TRANSPORT, "輸送", 1),
            (DISPOSAL, "処分", 1),
        ]);
    }
    if !ammonia {
        rows.extend([
            (FUEL, "炭", 3),
            (TRANSPORT, "輸送", 1),
            (DISPOSAL, "処分", 1),
        ]);
    }
    rows.push((FUEL, "水", 1));
    if water_freight {
        rows.push((TRANSPORT, "輸送", 1));
    }
    rows.extend([(DISPOSAL, "処分", 1), (FUEL, "炭", 1)]);
    rows.extend([(TRANSPORT, "輸送", 1), (DISPOSAL, "処分", 1)]);
    rows
}

fn day_plan() -> Vec<(LedgerRegion, LedgerCategory, &'static str, u64)> {
    let mut plan = Vec::new();
    for (region, ammonia_waste, sulfate_waste) in [(1, 6, 2), (2, 12, 5), (3, 44, 16)] {
        for ammonia in [true, false, true] {
            let waste = if ammonia {
                ammonia_waste
            } else {
                sulfate_waste
            };
            for (category, text, amount) in factory(ammonia, waste, region == 2) {
                plan.push((LedgerRegion::region(region), category, text, amount));
            }
        }
    }
    plan
}

fn city() -> CityMarketSettings {
    CityMarketSettings {
        population: 30_000,
        demand_multipliers: vec![
            DemandMultiplier {
                component: "NaCl".into(),
                multiplier: 1.0,
            },
            DemandMultiplier {
                component: "Na2CO3".into(),
                multiplier: 1.0,
            },
        ],
        exports: ExportSettings::bundled().unwrap(),
        maximum_active_orders: None,
        salt_price_per_kg: None,
        sulfuric_acid_price_per_kg: None,
    }
}

fn setup(legacy: bool) -> Economy {
    let mut e = if legacy {
        Economy::new_legacy_archive(12).unwrap()
    } else {
        Economy::new(12).unwrap()
    };
    e.credit(LedgerCategory::Sale, 100_000_000, "W4 benchmark capital")
        .unwrap();
    for region in 2..=6 {
        e.open_city_market(region, city()).unwrap();
    }
    e
}

/// One planet day of the economy: the day update (labor), then the charges.
fn day(e: &mut Economy, plan: &[(LedgerRegion, LedgerCategory, &'static str, u64)], varying: bool) {
    e.advance_day(54).unwrap();
    let today = e.day();
    for (i, (region, category, text, amount)) in plan.iter().enumerate() {
        let amount = if varying {
            // Distinct on every day of the 90-day window.
            amount + (today * 31 + i as u64 * 17) % 89
        } else {
            *amount
        };
        e.expense_in(*category, amount, text, *region).unwrap();
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn time<T>(n: usize, mut f: impl FnMut() -> T) -> f64 {
    median(
        (0..n)
            .map(|_| {
                let t = Instant::now();
                std::hint::black_box(f());
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect(),
    )
}

fn report(e: &Economy, plan: &[(LedgerRegion, LedgerCategory, &'static str, u64)], varying: bool) {
    let bytes = serde_json::to_vec(e).unwrap();
    let clone = time(201, || e.clone());
    let update = time(21, || {
        let mut next = e.clone();
        next.advance_day(54).unwrap();
        next
    });
    let whole_day = time(21, || {
        let mut next = e.clone();
        day(&mut next, plan, varying);
        next
    });
    let save = time(11, || serde_json::to_vec(e).unwrap());
    let load = time(5, || serde_json::from_slice::<Economy>(&bytes).unwrap());
    println!(
        "  day {:>3}: save {:>9} bytes, {:>6} ledger rows; clone {:.4} ms, advance_day {:.3} ms, day with 210 posts {:.3} ms, save {:.2} ms, load+validate {:.1} ms",
        e.day(),
        bytes.len(),
        e.player_view().ledger.len(),
        clone,
        update,
        whole_day,
        save,
        load
    );
}

fn main() {
    let varying = std::env::args().nth(1).as_deref() == Some("varying");
    let plan = day_plan();
    println!(
        "W4 economy benchmark ({}), {} entries a day",
        if varying {
            "varying amounts"
        } else {
            "steady amounts"
        },
        plan.len() + 1
    );
    let mut e = setup(false);
    let mut legacy = setup(true);
    let mut sizes = Vec::new();
    let mut at_30 = 0;
    let mut at_365 = 0;
    for n in 1..=730 {
        day(&mut e, &plan, varying);
        if n <= 365 {
            day(&mut legacy, &plan, varying);
        }
        let size = serde_json::to_vec(&e).unwrap().len();
        sizes.push(size);
        if n == 730 {
            report(&e, &plan, varying);
        }
        if n == 30 || n == 365 {
            report(&e, &plan, varying);
            if let Ok(dir) = std::env::var("W4_ECONOMY_SAVES") {
                std::fs::write(
                    format!("{dir}/economy-{n}.json"),
                    serde_json::to_vec(&e).unwrap(),
                )
                .unwrap();
            }
            let old = serde_json::to_vec(&legacy).unwrap().len();
            println!(
                "           schema 2 (pre-W4 meaning) archive of the same history: {old} bytes"
            );
            if n == 30 {
                at_30 = size;
            } else {
                at_365 = size;
            }
        }
        if e.day() == 359 || e.day() == 360 {
            // The update reaching day 361 takes and verifies a snapshot.
            let update = time(21, || {
                let mut next = e.clone();
                next.advance_day(54).unwrap();
                next
            });
            println!(
                "  advance_day to day {}: {update:.3} ms{}",
                e.day() + 1,
                if e.day() == 360 {
                    " (snapshot: replays and verifies the 30-day log)"
                } else {
                    ""
                }
            );
        }
    }
    let worst = sizes[360..390].iter().max().unwrap();
    println!(
        "after 30 days {at_30} bytes, after 365 days {at_365} bytes: ratio {:.2} (worst day of the cycle 361-390: {worst} bytes, ratio {:.2}); after 730 days {} bytes (ratio to 365 days {:.2})",
        at_365 as f64 / at_30 as f64,
        *worst as f64 / at_30 as f64,
        sizes[729],
        sizes[729] as f64 / at_365 as f64
    );
}
