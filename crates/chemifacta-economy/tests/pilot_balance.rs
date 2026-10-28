#[path = "support/pilot.rs"]
mod pilot;

#[test]
fn pilot_can_repay_construction_in_one_to_two_years_by_operating_changes() {
    let standard = pilot::measure(false).unwrap();
    let improved = pilot::measure(true).unwrap();
    assert!(standard.net < 0 && standard.payback_years.is_none());
    assert!(improved.net > 0);
    assert!((1.0..=2.0).contains(&improved.payback_years.unwrap()));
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
