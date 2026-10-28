#[path = "support/bal1.rs"]
mod calculation;

use chemifacta_economy::Economy;
use chemifacta_process::soda::SodaRoute;

#[test]
fn crew_and_geometry_proposal_is_not_misreported_as_meeting_the_full_target() {
    let (region, runtime, map, sites) = calculation::fixture(calculation::SEED).unwrap();
    let (site, node) = &sites[1];
    for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
        for recovery in [0.80, 0.995] {
            let base = calculation::measure(&region, &runtime, &map, site, *node, route, recovery)
                .unwrap();
            let proposed =
                calculation::proposal::measure(&base, &region, &runtime, &map, 2.0).unwrap();
            assert_eq!(proposed.workers, 6);
            assert_eq!(proposed.residence_hours, 2.0);
            assert!(!proposed.thermal_bottleneck.is_empty());
            assert_eq!(proposed.case.expenses.labor, 18);
            assert_eq!(
                proposed.case.net,
                proposed.case.revenue as i64 - proposed.case.expenses.total() as i64
            );
            assert!(proposed.case.quote.product_kg_per_day <= proposed.volume_limit_kg_day);
            assert!(proposed.case.quote.product_kg_per_day <= proposed.heat_limit_kg_day);
            // These two fixes still profit before research and recover too fast.
            assert!(proposed.case.net > 0);
            assert!(proposed.case.payback_years().unwrap() < 1.5);
            if base.method() == "ammonia" && recovery == 0.995 {
                let crowded =
                    calculation::continuous_sales(&proposed.case.product, base.population, 100)
                        .unwrap();
                assert!(crowded < proposed.case.revenue * 100);
                assert!(crowded < proposed.case.expenses.total() * 100);
            }
            for population in [25_000, base.population] {
                let demand = population as f64 * 2.0 / 365.0;
                let full = calculation::proposal::at_output(
                    &base,
                    &region,
                    &runtime,
                    &map,
                    proposed.case.quote.product_kg_per_day,
                    population,
                )
                .unwrap();
                let reduced = calculation::proposal::at_output(
                    &base, &region, &runtime, &map, demand, population,
                )
                .unwrap();
                assert!((full.revenue as f64) < full.quote.product_kg_per_day * 8.0);
                assert!(
                    full.revenue as f64 / full.quote.product_kg_per_day
                        < reduced.revenue as f64 / reduced.quote.product_kg_per_day
                );
                assert!(full.net > 0 && reduced.net > 0);
            }
        }
    }
}

#[test]
fn existing_capacity_and_labor_preclude_the_target_even_with_free_inputs() {
    let (region, runtime, map, sites) = calculation::fixture(calculation::SEED).unwrap();
    let (site, node) = &sites[1];
    let after = calculation::measure(
        &region,
        &runtime,
        &map,
        site,
        *node,
        SodaRoute::Solvay,
        0.995,
    )
    .unwrap();
    assert_eq!(after.quote.product_kg_per_day, 10.0);
    assert_eq!(after.quote.equipment_count, 29);
    assert_eq!(after.quote.construction_silver, 25_088);
    let base = Economy::new(42)
        .unwrap()
        .market_quote("Na2CO3", &after.product)
        .unwrap()
        .base_price_per_kg;
    assert!(after.quote.product_kg_per_day * base < after.expenses.labor as f64);
    assert!(after.net < 0 && after.payback_years().is_none());
    // The physical preset's flow is much larger than the regional economic cap;
    // it is not a rated/validated physical throughput for these vessel sizes.
    assert!(after.model_kg_day > 1000.0 * after.quote.product_kg_per_day);
    let forecast = calculation::forecast(&after).unwrap();
    assert_eq!(forecast.principal, 25_000);
    assert!(forecast.interest > 1700 && forecast.interest < 1900);
    assert_eq!(forecast.order_reward, 14_000);
    assert!(forecast.first_shortfall.is_some());
    assert!(forecast.minimum < 0 && forecast.end < 0);
    let trace = calculation::actual_trace(&after, &region, &runtime).unwrap();
    assert!(
        trace
            .iter()
            .any(|(_, running, net, _)| *running && (-155..=-140).contains(net))
    );
}

#[test]
fn both_routes_and_recovery_states_are_reproducible_at_representative_sites() {
    let (region, runtime, map, sites) = calculation::fixture(calculation::SEED).unwrap();
    for (site, node) in sites {
        for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
            let before =
                calculation::measure(&region, &runtime, &map, &site, node, route, 0.80).unwrap();
            let after =
                calculation::measure(&region, &runtime, &map, &site, node, route, 0.995).unwrap();
            assert_eq!(
                before.quote.construction_silver,
                after.quote.construction_silver
            );
            assert_eq!(
                before.quote.product_kg_per_day,
                after.quote.product_kg_per_day
            );
            assert!(before.net < 0 && after.net < 0);
            if route == SodaRoute::Solvay {
                assert!(before.expenses.ammonia > after.expenses.ammonia);
                assert!(before.net < after.net);
            } else {
                assert_eq!(before.net, after.net);
            }
        }
    }
}
