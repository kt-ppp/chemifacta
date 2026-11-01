#[path = "../tests/support/bal1.rs"]
mod bal1;
use chemifacta_economy::EconomyConfig;
use chemifacta_process::soda::SodaRoute;

fn main() -> bal1::Result<()> {
    let seed = std::env::args()
        .skip(1)
        .find(|s| !s.starts_with("--"))
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(bal1::SEED);
    if std::env::args().any(|s| s == "--sx1") {
        return sx1(seed);
    }
    let (region, runtime, map, sites) = bal1::fixture(seed)?;
    println!(
        "BAL2: actual capacity/crew, input composition held constant for signed 730-day financing projection; negative funds quantify additional finance, not playable debt"
    );
    println!(
        "site,method,recovery,x,z,kg_day,crew,capital,sales,raw,fuel,ammonia,heat,process_disposal,upstream_disposal,inbound,outbound,labor,net,payback_years,cash365,cash730,first_shortfall"
    );
    for (site, node) in sites {
        for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
            for recovery in [0.80, 0.995] {
                let c = bal1::measure(&region, &runtime, &map, &site, node, route, recovery)?;
                let f = bal1::forecast(&c)?;
                assert!(c.model_kg_day > c.quote.product_kg_per_day);
                let e = &c.expenses;
                println!(
                    "{},{},{},{},{},{:.6},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:?}",
                    c.site,
                    c.method(),
                    c.recovery,
                    c.position.x_m,
                    c.position.z_m,
                    c.quote.product_kg_per_day,
                    c.quote.crew_count,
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
                        .map_or("never".into(), |y| format!("{y:.3}")),
                    f.checkpoints.iter().find(|(d, _)| *d == 365).unwrap().1,
                    f.end,
                    f.first_shortfall
                );
                println!(
                    "  cash={:?}, principal={}, interest={}, order2_day={}, reward={}",
                    f.checkpoints, f.principal, f.interest, f.order_day, f.order_reward
                );
                if site == "shore" && route == SodaRoute::Solvay && recovery == 0.995 {
                    println!(
                        "ACTUAL 30d no-sale trace: {:?}",
                        bal1::actual_trace(&c, &region, &runtime)?
                    );
                    for population in [25_000, c.population] {
                        let demand = population as f64
                            * EconomyConfig::bundled()?
                                .market
                                .unwrap()
                                .products
                                .iter()
                                .find(|p| p.component == "Na2CO3")
                                .unwrap()
                                .kg_per_person_year
                            / 365.0;
                        for (mode, q) in [
                            ("full", c.quote.product_kg_per_day),
                            ("daily-demand", demand.min(c.quote.product_kg_per_day)),
                        ] {
                            let s = bal1::proposal::at_output(
                                &c, &region, &runtime, &map, q, population,
                            )?;
                            println!(
                                "MARKET population={population}, mode={mode}, kg={q:.3}, sales={}, mean_price={:.6}, cost={}, net={}",
                                s.revenue,
                                s.revenue as f64 / q,
                                s.expenses.total(),
                                s.net
                            );
                        }
                        for count in [1, 10, 100] {
                            let sales = bal1::continuous_sales(&c.product, population, count)?;
                            println!(
                                "OVERSUPPLY population={population}, factories={count}, kg={:.3}, sales={sales}, cost={}, net={}",
                                c.quote.product_kg_per_day * count as f64,
                                c.expenses.total() * count,
                                sales as i64 - (c.expenses.total() * count) as i64
                            );
                        }
                    }
                }
            }
        }
    }
    println!(
        "SCALE_HEADER,site,method,recovery,factor,kg_day,capital,sales,cost,net,payback_years,loan,borrowed,cash0,cash30,cash90,cash180,cash365,cash730,principal_paid,interest_paid,remaining_principal,first_shortfall"
    );
    for (site, node) in &bal1::fixture(seed)?.3 {
        for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
            for recovery in [0.80, 0.995] {
                for factor in [0.1, 0.25, 0.5, 1.0] {
                    let c = bal1::measure_scaled(
                        &region, &runtime, &map, site, *node, route, recovery, factor,
                    )?;
                    for loan in ["small", "medium", "large", "long"] {
                        let f = bal1::forecast_with_loan(&c, loan)?;
                        let cash = |day| f.checkpoints.iter().find(|(d, _)| *d == day).unwrap().1;
                        println!(
                            "SCALE,{},{},{},{},{:.6},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:?}",
                            c.site,
                            c.method(),
                            c.recovery,
                            factor,
                            c.quote.product_kg_per_day,
                            c.quote.construction_silver,
                            c.revenue,
                            c.expenses.total(),
                            c.net,
                            c.payback_years()
                                .map_or("never".into(), |y| format!("{y:.3}")),
                            loan,
                            f.borrowed_principal,
                            cash(0),
                            cash(30),
                            cash(90),
                            cash(180),
                            cash(365),
                            cash(730),
                            f.principal,
                            f.interest,
                            f.remaining_principal,
                            f.first_shortfall
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

fn sx1(seed: u64) -> bal1::Result<()> {
    let (region, runtime, map, sites) = bal1::fixture(seed)?;
    println!(
        "site,method,recovery,factor,kg_day,capital,bal2_sales,bal2_cost,bal2_net,bal2_payback_years,regional_kg_day,export_kg_day,regional_sales,export_sales,sales,cost,net,payback_years,loan,borrowed,cash0,cash30,cash90,cash180,cash365,cash730,principal_paid,interest_paid,remaining_principal,first_shortfall"
    );
    for (site, node) in sites {
        for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
            for recovery in [0.80, 0.995] {
                for factor in [0.1, 0.25, 0.5, 1.0] {
                    let case = bal1::measure_scaled(
                        &region, &runtime, &map, &site, node, route, recovery, factor,
                    )?;
                    let sales = bal1::sx1::plan(&case, &region, &map)?;
                    for loan in ["small", "medium", "large", "long"] {
                        let f = bal1::forecast_with_exports(&case, loan, &sales)?;
                        let cash = |day| f.checkpoints.iter().find(|(d, _)| *d == day).unwrap().1;
                        println!(
                            "{},{},{},{},{:.6},{},{},{},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{},{:.6},{},{},{},{},{},{},{},{},{},{},{},{},{:?}",
                            case.site,
                            case.method(),
                            recovery,
                            factor,
                            case.quote.product_kg_per_day,
                            case.quote.construction_silver,
                            case.revenue,
                            case.expenses.total(),
                            case.net,
                            case.payback_years()
                                .map_or("never".into(), |y| format!("{y:.6}")),
                            sales.local_kg,
                            sales.export_kg,
                            sales.regional_revenue,
                            sales.export_revenue,
                            sales.total_revenue(),
                            sales.total_cost(&case),
                            sales.net(&case),
                            sales
                                .payback_years(&case)
                                .map_or("never".into(), |y| format!("{y:.6}")),
                            loan,
                            f.borrowed_principal,
                            cash(0),
                            cash(30),
                            cash(90),
                            cash(180),
                            cash(365),
                            cash(730),
                            f.principal,
                            f.interest,
                            f.remaining_principal,
                            f.first_shortfall
                        );
                    }
                }
            }
        }
    }
    Ok(())
}
