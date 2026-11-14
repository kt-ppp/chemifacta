//! Authentic pre-PROC5 version-3 fixture, not a new save with fields removed.
use chemifacta_economy::{Economy, regional::RegionalIndustry};
use chemifacta_world::Region;
#[test]
fn version3_migration_preserves_every_owned_ug_booked_shipment_and_ledger_then_replays() {
    migration_case(1);
    migration_case(10);
}
fn migration_case(count: usize) {
    let world = super::perf1::fixture("world", count);
    let old = super::perf1::fixture("runtime", count);
    let cash = super::perf1::fixture("economy", count);
    let mut r = Region::load_json(&world).unwrap();
    let mut e: Economy = serde_json::from_slice(&cash).unwrap();
    let ledger = serde_json::to_vec(&e).unwrap();
    let old_value: serde_json::Value = serde_json::from_slice(&old).unwrap();
    assert_eq!(old_value["version"], 3);
    let mut a = RegionalIndustry::load_json(&old, &r).unwrap();
    assert!(a.conservation_audit(&r).unwrap().balanced);
    assert_eq!(ledger, serde_json::to_vec(&e).unwrap());
    let new_value: serde_json::Value = serde_json::from_slice(&a.save_json().unwrap()).unwrap();
    for field in [
        "logistics",
        "transit",
        "external_inputs",
        "internal_water",
        "process_rounding_ug",
        "product_exports",
        "warehouse",
        "industrial_ore",
    ] {
        assert_eq!(
            old_value["runtime"][field], new_value["runtime"][field],
            "{field}"
        );
    }
    for (id, f) in old_value["runtime"]["factories"].as_object().unwrap() {
        let migrated = &new_value["runtime"]["factories"][id];
        assert!(migrated["brine_purification"].is_object());
        assert_eq!(f["produced_days"], migrated["produced_days"]);
        assert_eq!(f["crew_count"], migrated["crew_count"]);
        assert!(
            migrated["feeds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x["port"] == "raw-brine-intake:feed")
        );
        for p in f["feeds"].as_array().unwrap() {
            let port = &p["port"];
            let now = migrated["feeds"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["port"] == *port)
                .unwrap();
            assert_eq!(p["stock"], now["stock"], "{port}");
        }
    }
    let mut r2 = Region::load_json(&r.save_json().unwrap()).unwrap();
    let mut b = RegionalIndustry::load_json(&a.save_json().unwrap(), &r2).unwrap();
    let mut e2 = e.clone();
    for _ in 0..16 {
        a.advance_day(&mut r, &mut e).unwrap();
        b.advance_day(&mut r2, &mut e2).unwrap();
        assert!(a.conservation_audit(&r).unwrap().balanced);
        assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
        assert_eq!(r.save_json().unwrap(), r2.save_json().unwrap());
        assert_eq!(e, e2);
    }
}
#[test]
fn operating_reserve_covers_composition_drift_without_free_material() {
    use chemifacta_economy::{LedgerCategory, regional::FactorySize};
    use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
    use chemifacta_process::soda::{SodaRoute, SodaSettings};
    let mut r = Region::generate(8141).unwrap();
    for report in fully_surveyed_knowledge(&r).unwrap().reports() {
        r.apply_survey(report.clone()).unwrap();
    }
    let mut runtime = RegionalIndustry::new(&mut r).unwrap();
    let map = PublicScenario::build(&r, r.knowledge()).unwrap();
    let city = r.truth().cities()[0].position;
    let node = map
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    let mut e = Economy::new(8141).unwrap();
    e.credit(
        LedgerCategory::Sale,
        100_000_000,
        "PROC5 operating-reserve test capital",
    )
    .unwrap();
    let id = runtime
        .build_scaled(
            &mut r,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.25,
            &mut e,
        )
        .unwrap();
    for day in 0..30 {
        let report = runtime.advance_day(&mut r, &mut e).unwrap();
        assert!(runtime.conservation_audit(&r).unwrap().balanced);
        if day >= 8 {
            assert!(
                report.produced.contains(&id),
                "day {}: {:?}",
                day + 1,
                report.factories[&id]
            );
        }
    }
    assert!(
        e.player_view()
            .ledger
            .iter()
            .any(|x| x.category == LedgerCategory::FuelAndRawMaterial && x.amount < 0)
    );
}
