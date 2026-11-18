#[path = "../support/bal1.rs"]
mod calculation;

use chemifacta_economy::{Economy, EconomyConfig, OrderDefinition};
use chemifacta_process::soda::SodaRoute;

#[test]
fn evaluated_capacity_crew_and_two_year_debt_are_used_in_real_operation() {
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
    assert!(after.quote.product_kg_per_day > 0.0);
    assert_eq!(after.quote.equipment_count, 33);
    assert_eq!(after.method(), "ammonia");
    assert_eq!(after.payback_years().is_some(), after.net > 0);
    assert_eq!(
        after.quote.crew_per_shift * after.quote.shifts_per_day,
        after.quote.crew_count
    );
    assert_eq!(after.quote.crew_count, 6);
    assert_eq!(after.expenses.labor, 600);
    assert!(after.model_kg_day > after.quote.product_kg_per_day);
    let forecast = calculation::forecast(&after).unwrap();
    let loan = Economy::new(42)
        .unwrap()
        .loan_quotes()
        .into_iter()
        .find(|q| q.kind == "medium")
        .unwrap();
    assert_eq!(forecast.principal, loan.principal);
    assert_eq!(forecast.borrowed_principal, loan.principal);
    assert_eq!(forecast.remaining_principal, 0);
    assert_eq!(forecast.interest, loan.total_interest);
    assert_eq!(
        forecast.order_reward,
        OrderDefinition::bundled()
            .unwrap()
            .into_iter()
            .find(|o| o.id == "soda_ash")
            .unwrap()
            .reward
    );
    assert_eq!(forecast.checkpoints.last().unwrap(), &(730, forecast.end));
    let trace = calculation::actual_trace(&after, &region, &runtime).unwrap();
    assert_eq!(trace.len(), 30);
    assert!(
        trace
            .iter()
            .any(|(_, running, net, _)| *running && *net < 0)
    );
}

#[test]
fn both_routes_and_recovery_states_use_identical_cost_rules_at_representative_sites() {
    let (region, runtime, map, sites) = calculation::fixture(calculation::SEED).unwrap();
    for (site, node) in sites {
        for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
            let before =
                calculation::measure(&region, &runtime, &map, &site, node, route, 0.80).unwrap();
            let after =
                calculation::measure(&region, &runtime, &map, &site, node, route, 0.995).unwrap();
            // PROC5b.1 A1: the directly fired / live-steam units are sized to
            // their duty, which follows the chemistry; every other part of
            // the construction rule is identical for both recovery states.
            let model = chemifacta_process::ProcessModel::soda().unwrap();
            let direct = |q: &chemifacta_economy::regional::FactoryQuote| {
                q.capacity
                    .direct_heat_equipment
                    .as_ref()
                    .unwrap()
                    .iter()
                    .map(|d| d.installed_cost_silver(&model).unwrap())
                    .sum::<f64>()
            };
            assert!(
                (before.quote.construction_silver as f64
                    - direct(&before.quote)
                    - (after.quote.construction_silver as f64 - direct(&after.quote)))
                .abs()
                    <= 2.0
            );
            assert_eq!(before.expenses.labor, after.expenses.labor);
            for case in [&before, &after] {
                assert_eq!(case.net, case.revenue as i64 - case.expenses.total() as i64);
                assert_eq!(
                    case.expenses.labor,
                    case.quote.crew_count
                        * EconomyConfig::bundled().unwrap().labor_per_equipment_day
                );
                assert!(
                    case.quote.product_kg_per_day <= case.quote.capacity.volume_limit_kg_per_day
                );
                assert!(case.quote.product_kg_per_day <= case.quote.capacity.heat_limit_kg_per_day);
            }
            if route == SodaRoute::Solvay {
                assert!(before.expenses.ammonia > after.expenses.ammonia);
                assert!(before.net < after.net);
            } else {
                assert_eq!(before.net, after.net);
            }
        }
    }
}

#[test]
fn population_and_oversupply_change_real_market_price_without_a_hidden_sales_cap() {
    let (region, runtime, map, sites) = calculation::fixture(calculation::SEED).unwrap();
    let (site, node) = &sites[1];
    let base = calculation::measure(
        &region,
        &runtime,
        &map,
        site,
        *node,
        SodaRoute::Solvay,
        0.995,
    )
    .unwrap();
    for population in [25_000, base.population] {
        let demand = population as f64
            * EconomyConfig::bundled()
                .unwrap()
                .market
                .unwrap()
                .products
                .iter()
                .find(|p| p.component == "Na2CO3")
                .unwrap()
                .kg_per_person_year
            / 365.0;
        let full = calculation::proposal::at_output(
            &base,
            &region,
            &runtime,
            &map,
            base.quote.product_kg_per_day,
            population,
        )
        .unwrap();
        let reduced = calculation::proposal::at_output(
            &base,
            &region,
            &runtime,
            &map,
            demand.min(base.quote.product_kg_per_day),
            population,
        )
        .unwrap();
        assert!(
            full.revenue as f64 / full.quote.product_kg_per_day
                <= reduced.revenue as f64 / reduced.quote.product_kg_per_day
        );
        assert_eq!(full.expenses.labor, reduced.expenses.labor);
        let crowded = calculation::continuous_sales(&base.product, population, 100).unwrap();
        assert!(crowded < full.revenue * 100);
        assert!(crowded < full.expenses.total() * 100);
    }
}

#[test]
fn selectable_scale_changes_real_construction_and_long_credit_keeps_its_liability() {
    let (region, runtime, map, sites) = calculation::fixture(calculation::SEED).unwrap();
    let (site, node) = &sites[1];
    let base = calculation::measure(
        &region,
        &runtime,
        &map,
        site,
        *node,
        SodaRoute::Solvay,
        0.995,
    )
    .unwrap();
    for factor in [0.1, 0.25, 0.5, 1.0] {
        let c = calculation::measure_scaled(
            &region,
            &runtime,
            &map,
            site,
            *node,
            SodaRoute::Solvay,
            0.995,
            factor,
        )
        .unwrap();
        assert!((c.quote.product_kg_per_day - base.quote.product_kg_per_day * factor).abs() < 1e-7);
        assert!(
            (c.quote.construction_silver as f64
                - base.quote.construction_silver as f64 * factor.powf(0.6))
            .abs()
                < 2.0
        );
        // BAL6 P6: the crew follows the rating (one a shift below factor 1).
        let crew = if factor == 1.0 { 6 } else { 3 };
        assert_eq!(c.quote.crew_count, crew);
        assert_eq!(base.quote.crew_count, 6);
        assert_eq!(c.expenses.labor * 6, base.expenses.labor * crew);
        if factor == 0.5 {
            let short = calculation::forecast_with_loan(&c, "medium").unwrap();
            let long = calculation::forecast_with_loan(&c, "long").unwrap();
            assert_eq!(short.borrowed_principal, long.borrowed_principal);
            assert_eq!(short.remaining_principal, 0);
            assert!(long.remaining_principal > 0);
            assert!(long.principal + long.interest < short.principal + short.interest);
            assert!(long.end > short.end);
        }
    }
}

#[test]
fn exports_use_the_same_physical_case_and_keep_finance_separate_from_payback() {
    let (region, runtime, map, sites) = calculation::fixture(calculation::SEED).unwrap();
    let (site, node) = &sites[1];
    let mut case = calculation::measure(
        &region,
        &runtime,
        &map,
        site,
        *node,
        SodaRoute::Solvay,
        0.995,
    )
    .unwrap();
    // BAL6 P9: a merchant whose out-freight eats the remote price does not buy;
    // the whole day goes to the regional market.
    let mut far_merchant = chemifacta_economy::ExportSettings::bundled().unwrap();
    far_merchant.products[0].remote_freight_per_kg = 75.0;
    let no_buy = calculation::sx1::plan_with(&case, &region, &map, Some(far_merchant)).unwrap();
    assert_eq!(no_buy.local_kg, case.quote.product_kg_per_day);
    assert_eq!((no_buy.export_kg, no_buy.export_revenue), (0.0, 0.0));
    assert!(no_buy.export.is_none() && no_buy.regional_revenue > 0.0);
    // BAL7b: with remote price 70.74, even the inland city's merchant buys
    // (59.714 silver/kg), and a port city's merchant (1.2 freight) pays more.
    let home = calculation::sx1::plan(&case, &region, &map).unwrap();
    assert!((home.local_kg + home.export_kg - case.quote.product_kg_per_day).abs() < 1e-9);
    assert!(home.export.is_some() && home.export_kg > 0.0 && home.export_revenue > 0.0);
    let mut port = chemifacta_economy::ExportSettings::bundled().unwrap();
    port.products[0].remote_freight_per_kg = 1.2;
    case.population = 10_000; // Explicit small-market export fixture (BAL7b: 11.2 kg/day demand).
    let sales = calculation::sx1::plan_with(&case, &region, &map, Some(port)).unwrap();
    assert!((sales.local_kg + sales.export_kg - case.quote.product_kg_per_day).abs() < 1e-9);
    assert!(sales.export_kg > 0.0);
    assert!(sales.regional_revenue > 0.0 && sales.export_revenue > 0.0);
    assert_eq!(
        sales.total_cost(&case),
        case.expenses.total() - case.expenses.outbound_transport + sales.outbound_cost
    );
    assert_eq!(
        sales.net(&case),
        sales.total_revenue() - sales.total_cost(&case) as f64
    );
    assert_eq!(
        sales.payback_years(&case),
        (sales.net(&case) > 0.0)
            .then(|| case.quote.construction_silver as f64 / (sales.net(&case) * 365.0))
    );
    let forecast = calculation::forecast_with_exports(&case, "long", &sales).unwrap();
    assert!(forecast.remaining_principal > 0);
    assert_eq!(
        forecast.borrowed_principal,
        forecast.principal + forecast.remaining_principal
    );
}
