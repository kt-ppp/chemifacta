#[path = "../support/pilot.rs"]
mod pilot;

#[test]
fn legacy_salt_layout_reports_bal2_cost_limit_without_fitting_prices() {
    let standard = pilot::measure(false).unwrap();
    let improved = pilot::measure(true).unwrap();
    assert!(standard.net < 0 && standard.payback_years.is_none());
    // BAL2 historical prices expose the old salt train's labor/scale limit.
    assert!(improved.net < 0 && improved.payback_years.is_none());
    assert_eq!(standard.construction, improved.construction);
    assert!(improved.purity >= 0.97 && standard.purity < 0.97);
    assert!(improved.product_kg_day > standard.product_kg_day);
    assert!(
        improved.fuel_kg_day / improved.product_kg_day
            < standard.fuel_kg_day / standard.product_kg_day
    );
    assert!(improved.brine_kg_day > standard.brine_kg_day);
    for c in [standard, improved] {
        println!(
            "sales={} fuel={} raw={} labor={} net={} construction={} years={:?}",
            c.revenue,
            c.fuel_cost,
            c.raw_cost,
            c.labor_cost,
            c.net,
            c.construction,
            c.payback_years
        );
        assert_eq!(
            c.net,
            c.revenue as i64 - c.fuel_cost as i64 - c.raw_cost as i64 - c.labor_cost as i64
        );
    }
}
