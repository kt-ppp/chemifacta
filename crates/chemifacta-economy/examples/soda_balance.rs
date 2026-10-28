//! Reproduce BAL1: cargo run -p chemifacta-economy --release --example soda_balance
#[path = "../tests/support/bal1.rs"]
mod bal1;

use chemifacta_process::soda::SodaRoute;

fn main() -> bal1::Result<()> {
    let seed = std::env::args()
        .nth(1)
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(bal1::SEED);
    let (region, runtime, map, sites) = bal1::fixture(seed)?;
    println!(
        "TEST fixture seed={seed}, city population={}; all sources explicitly surveyed",
        region.truth().cities()[0].population
    );
    println!(
        "Daily full-utilization cost and continuous-sale revenue (whole silver); quote + actual first-day upstream disposal"
    );
    println!(
        "site,method,recovery,x,z,kg/day,model_kg/day,capex,sales,raw,fuel,NH3,heat,process_disposal,upstream_disposal,inbound,outbound,labor,net,payback_years"
    );
    let mut cases = Vec::new();
    for (site, candidate) in sites {
        for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
            for recovery in [0.80, 0.995] {
                let c = bal1::measure(&region, &runtime, &map, &site, candidate, route, recovery)?;
                let e = &c.expenses;
                println!(
                    "{},{},{},{},{},{},{:.3},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    c.site,
                    c.method(),
                    c.recovery,
                    c.position.x_m,
                    c.position.z_m,
                    c.quote.product_kg_per_day,
                    c.model_kg_day,
                    c.quote.construction_silver,
                    c.revenue,
                    e.raw,
                    e.fuel,
                    e.ammonia,
                    e.heat,
                    e.process_disposal,
                    e.upstream_disposal,
                    e.inbound_transport,
                    e.outbound_transport,
                    e.labor,
                    c.net,
                    c.payback_years()
                        .map_or("never".into(), |v| format!("{v:.3}"))
                );
                let f = bal1::forecast(&c)?;
                println!(
                    "  cash={:?}; first_shortfall={:?}; min={}; end={}; loan_principal={}; interest={}; order2_day={}; reward={}",
                    f.checkpoints,
                    f.first_shortfall,
                    f.minimum,
                    f.end,
                    f.principal,
                    f.interest,
                    f.order_day,
                    f.order_reward
                );
                cases.push(c);
            }
        }
    }
    if let Some(shore) = cases
        .iter()
        .find(|c| c.site == "shore" && c.method() == "ammonia" && c.recovery == 0.995)
    {
        println!(
            "ACTUAL 30d no-sale trace: {:?}",
            bal1::actual_trace(shore, &region, &runtime)?
        );
    }
    println!(
        "PROPOSAL ONLY: two operators/shift, three shifts, 2h wet residence, existing U=250, bottom area, deltaT=200K"
    );
    println!(
        "site,method,recovery,volume_limit_kg_day,heat_limit_kg_day,bottleneck,capacity_kg_day,workers,sales,cost,net,net_after_mean_debt,payback_years,cash365,cash730,first_shortfall"
    );
    for base in &cases {
        let p = bal1::proposal::measure(base, &region, &runtime, &map, 2.0)?;
        let c = &p.case;
        let f = bal1::forecast(c)?;
        println!(
            "{},{},{},{:.3},{:.3},{},{:.3},{},{},{},{},{:.3},{},{},{},{:?}",
            c.site,
            c.method(),
            c.recovery,
            p.volume_limit_kg_day,
            p.heat_limit_kg_day,
            p.thermal_bottleneck,
            c.quote.product_kg_per_day,
            p.workers,
            c.revenue,
            c.expenses.total(),
            c.net,
            c.net as f64 - (f.principal + f.interest) as f64 / 730.0,
            c.payback_years()
                .map_or("never".into(), |v| format!("{v:.3}")),
            f.checkpoints.iter().find(|(day, _)| *day == 365).unwrap().1,
            f.end,
            f.first_shortfall
        );
        if c.site == "shore" && c.method() == "ammonia" && c.recovery == 0.995 {
            for factories in [1, 10, 100] {
                let sales = bal1::continuous_sales(&c.product, c.population, factories)?;
                println!(
                    "  demand_sensitivity=factories:{factories}, kg:{:.3}, sales:{sales}, net:{}",
                    c.quote.product_kg_per_day * factories as f64,
                    sales as i64 - (c.expenses.total() * factories) as i64
                );
            }
            for hours in [24.0, 72.0] {
                let sensitivity = bal1::proposal::measure(base, &region, &runtime, &map, hours)?;
                let s = &sensitivity.case;
                println!(
                    "  residence_sensitivity={}h: capacity={:.3}, sales={}, cost={}, net={}, payback={:?}",
                    sensitivity.residence_hours,
                    s.quote.product_kg_per_day,
                    s.revenue,
                    s.expenses.total(),
                    s.net,
                    s.payback_years()
                );
            }
        }
    }
    println!(
        "MARKET SENSITIVITY: S2.1 soft demand, all submitted kg are accepted at falling prices; no hard quantity cap"
    );
    println!(
        "population,method,recovery,mode,kg_sold_day,sales,mean_price,cost,net_without_orders,payback_years,target_capex_1.5y,target_capex_3y"
    );
    for base in cases.iter().filter(|c| c.site == "shore") {
        let capacity = bal1::proposal::measure(base, &region, &runtime, &map, 2.0)?;
        for population in [25_000, base.population] {
            for (mode, q) in [
                ("full", capacity.case.quote.product_kg_per_day),
                ("daily-demand", population as f64 * 2.0 / 365.0),
            ] {
                let c = bal1::proposal::at_output(base, &region, &runtime, &map, q, population)?;
                assert!(q <= capacity.case.quote.product_kg_per_day);
                println!(
                    "{},{},{},{},{:.3},{},{:.4},{},{},{},{:.0},{:.0}",
                    population,
                    c.method(),
                    c.recovery,
                    mode,
                    q,
                    c.revenue,
                    c.revenue as f64 / q,
                    c.expenses.total(),
                    c.net,
                    c.payback_years()
                        .map_or("never".into(), |v| format!("{v:.3}")),
                    1.5 * 365.0 * c.net as f64,
                    3.0 * 365.0 * c.net as f64
                );
            }
        }
    }
    Ok(())
}
