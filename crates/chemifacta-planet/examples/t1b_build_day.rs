//! T1b / BAL4 4.3: the same city plant of region 1 (standard seed 8141,
//! every source surveyed, ammonia process, PILOT, design factor 1, recovery
//! 0.995) built on day 1 and on day 33 — after the salt lake has risen over
//! the first road from its shore — and the region's freight and the
//! materials and disposal booked over the same days (docs/logistics/T1b.md).
//!
//! `cargo run -p chemifacta-planet --release --example t1b_build_day`
//!
//! Comparison capital (not a playable balance). Nothing is tuned.
use chemifacta_economy::{Economy, LedgerCategory, regional::FactorySize};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_logistics::NodeId;
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
fn world() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(
            LedgerCategory::Sale,
            100_000_000,
            "T1b build-day comparison capital",
        )
        .unwrap();
    let mut w = World::new(PlanetConfig::bundled().unwrap(), 8141, economy).unwrap();
    let fresh = w.config().generate_region(w.seed(), 1).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    w.with_region(1, |r, industry, _| {
        for report in knowledge.reports() {
            industry.apply_survey(r, report.clone())?;
        }
        Ok(())
    })
    .unwrap();
    w
}
fn build(w: &mut World) {
    w.build_factory(
        1,
        NodeId(19400),
        SodaRoute::Solvay,
        SodaSettings {
            ammonia_recovery: 0.995,
            ..SodaSettings::default()
        },
        FactorySize::Pilot,
        1.0,
    )
    .unwrap();
}
fn costs(w: &World, from: u64, to: u64) -> (u64, u64) {
    let (mut freight, mut other) = (0, 0);
    for e in w.economy().player_view().ledger {
        if e.day < from || e.day > to || e.region.region != 1 {
            continue;
        }
        match e.category {
            LedgerCategory::Transport => freight += e.amount.unsigned_abs(),
            LedgerCategory::FuelAndRawMaterial | LedgerCategory::Disposal => {
                other += e.amount.unsigned_abs()
            }
            _ => {}
        }
    }
    (freight, other)
}
fn main() {
    let (mut early, mut late) = (world(), world());
    build(&mut early);
    while late.today() < 33 {
        early.advance_day().unwrap();
        late.advance_day().unwrap();
    }
    build(&mut late);
    while late.today() < 100 {
        early.advance_day().unwrap();
        late.advance_day().unwrap();
    }
    for (from, to) in [(2u64, 20u64), (41, 100)] {
        let (fe, oe) = costs(&early, from, to);
        let (fl, ol) = costs(&late, from, to);
        let n = (to - from + 1) as f64;
        println!(
            "days {from}-{to}: early freight {:.1}/day other {:.1}/day; late freight {:.1}/day other {:.1}/day",
            fe as f64 / n,
            oe as f64 / n,
            fl as f64 / n,
            ol as f64 / n
        );
    }
}
