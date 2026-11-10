//! T1 / BAL4 check of the play path (docs/economy/BAL4.md 「遊びの筋道」):
//! a new game (starting funds, the salt and soda-ash order rewards, a loan)
//! builds one ammonia-process PILOT plant (recovery 0.995, design factor 1 by
//! default) at the lake shore of the BAL1 region and runs it for two years,
//! selling rule B (the city's daily demand at the market, the rest to the
//! merchant, SX1). The cash includes the loan's interest and principal, the
//! crew's wages, every input, freight on the current (BAL4) rates, and the
//! OPS1 upkeep (2 % of construction a year). Nothing is tuned to a target.
//!
//! `cargo run -p chemifacta-economy --release --example t1_play [factor] [site]`
#[path = "../tests/support/bal1.rs"]
#[allow(dead_code)] // Shared support; this example uses part of it.
mod bal1;
use chemifacta_economy::regional::OperationSettings;
use chemifacta_process::soda::SodaRoute;

fn main() -> bal1::Result<()> {
    let factor: f64 = std::env::args()
        .nth(1)
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(1.0);
    let wanted = std::env::args().nth(2).unwrap_or_else(|| "shore".into());
    let (region, runtime, map, sites) = bal1::fixture(bal1::SEED)?;
    let (site, node) = sites
        .into_iter()
        .find(|(s, _)| *s == wanted)
        .ok_or("site: city, shore or coal-side")?;
    let case = bal1::measure_scaled(
        &region,
        &runtime,
        &map,
        &site,
        node,
        SodaRoute::Solvay,
        0.995,
        factor,
    )?;
    let sales = bal1::sx1::plan(&case, &region, &map)?;
    let upkeep = OperationSettings::bundled()?.upkeep_per_day(case.quote.construction_silver);
    let e = &case.expenses;
    println!(
        "site {site}, factor {factor}: {:.1} kg/day, construction {} silver, upkeep {upkeep}/day",
        case.quote.product_kg_per_day, case.quote.construction_silver
    );
    println!(
        "per day: raw {} fuel {} ammonia {} heat {} disposal {}+{} inbound freight {} outbound {} labor {} | sales B {:.1} (market {:.1} kg, merchant {:.1} kg), product freight {}",
        e.raw,
        e.fuel,
        e.ammonia,
        e.heat,
        e.process_disposal,
        e.upstream_disposal,
        e.inbound_transport,
        e.outbound_transport,
        e.labor,
        sales.total_revenue(),
        sales.local_kg,
        sales.export_kg,
        sales.outbound_cost
    );
    println!(
        "operating net B {:.1} silver/day before upkeep, {:.1} after",
        sales.net(&case),
        sales.net(&case) - upkeep as f64
    );
    println!(
        "loan,borrowed,cash0,cash30,cash90,cash180,cash365,cash730,minimum,first_shortfall,principal_paid,interest_paid,order_day,order_reward"
    );
    for loan in ["medium", "large", "long"] {
        let f = bal1::forecast_with_exports_and_upkeep(&case, loan, &sales, upkeep)?;
        let cash = |day| f.checkpoints.iter().find(|(d, _)| *d == day).unwrap().1;
        println!(
            "{loan},{},{},{},{},{},{},{},{},{:?},{},{},{},{}",
            f.borrowed_principal,
            cash(0),
            cash(30),
            cash(90),
            cash(180),
            cash(365),
            cash(730),
            f.minimum,
            f.first_shortfall,
            f.principal,
            f.interest,
            f.order_day,
            f.order_reward
        );
    }
    Ok(())
}
