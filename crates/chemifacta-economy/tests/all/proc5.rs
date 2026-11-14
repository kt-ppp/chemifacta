//! Authentic pre-PROC5 version-3 fixture, not a new save with fields removed.
use chemifacta_economy::{Economy, regional::RegionalIndustry};
use chemifacta_world::Region;
#[test]
fn version3_migration_preserves_every_owned_ug_booked_shipment_and_ledger_then_replays() {
    for source in [Source::Version3, Source::FixedVessel, Source::Proc5b1] {
        migration_case(1, source);
        migration_case(10, source);
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Source {
    /// Pure-salt version 3 (perf1).
    Version3,
    /// PROC5b first version, fixed 6-hour vessel (`839765b`).
    FixedVessel,
    /// PROC5b.1 flow-sized purification before the A1 heat rule (`8061b5f`).
    Proc5b1,
}
fn migration_case(count: usize, source: Source) {
    let fixture = match source {
        Source::Version3 => super::perf1::fixture,
        Source::FixedVessel => super::perf1::fixed_vessel_fixture,
        Source::Proc5b1 => super::perf1::proc5b1_fixture,
    };
    let fixed_vessel = source != Source::Version3;
    let world = fixture("world", count);
    let old = fixture("runtime", count);
    let cash = fixture("economy", count);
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
        assert!(migrated["capacity"]["purification_equipment"].is_object());
        assert!(migrated["purification_installation"]["equipment"].is_object());
        assert!(
            migrated["purification_installation"]["construction_silver"]
                .as_u64()
                .unwrap()
                > 0
        );
        // Both earlier ammonia trains were capped by a fixed vessel or by
        // the engine house's heating surface; the current design is larger.
        if fixed_vessel {
            assert!(
                migrated["product_kg_per_day"].as_f64().unwrap()
                    > f["product_kg_per_day"].as_f64().unwrap()
            );
        }
        // PROC5b.1 A1: every train moves to duty-sized direct-heat units,
        // recorded in the capacity and in the installation's upkeep basis.
        for record in [
            &migrated["capacity"]["direct_heat_equipment"],
            &migrated["purification_installation"]["direct_heat_equipment"],
        ] {
            let units: Vec<_> = record
                .as_array()
                .unwrap()
                .iter()
                .map(|u| u["unit"].as_str().unwrap())
                .collect();
            assert!(units.contains(&"ammonia-stripper") && units.contains(&"lime-kiln"));
        }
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
    let installation = runtime.factories()[&id].purification_installation.clone();
    let construction = runtime.factories()[&id].construction_silver().unwrap();
    for day in 0..30 {
        let report = runtime.advance_day(&mut r, &mut e).unwrap();
        assert!(runtime.conservation_audit(&r).unwrap().balanced);
        // Feed composition and required geometry may change; the original
        // installation and upkeep basis must not be silently re-priced.
        assert_eq!(
            runtime.factories()[&id].purification_installation,
            installation
        );
        assert_eq!(
            runtime.factories()[&id].construction_silver().unwrap(),
            construction
        );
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

#[test]
fn purification_scales_to_the_actual_design_and_changes_cost_not_chemistry_or_capacity() {
    use chemifacta_core::brine_purification::PurificationSettings;
    use chemifacta_economy::regional::{CapacitySettings, FactorySize};
    use chemifacta_process::{
        ProcessModel,
        brine_purification::BrinePurificationDesign,
        soda::{SodaRoute, SodaSettings},
    };
    let model = ProcessModel::soda().unwrap();
    let ratings = CapacitySettings::bundled().unwrap();
    let mut settings = SodaSettings {
        brine_purification: Some(BrinePurificationDesign {
            impurities_kg_per_kg_nacl: [
                ("MgCl2".into(), 0.339),
                ("CaCl2".into(), 0.186),
                ("Na2SO4".into(), 0.288),
            ]
            .into(),
            extra_components_kg_per_kg_nacl: Default::default(),
            charge_uncertainty_c_per_mol_nacl: 0.0,
            conditions: PurificationSettings::bundled().unwrap(),
        }),
        ..Default::default()
    };
    let metrics = settings.solve(&model, SodaRoute::Solvay).unwrap().2;
    let rated = ratings
        .evaluate(&model, SodaRoute::Solvay, &settings, FactorySize::Pilot)
        .unwrap();
    assert_ne!(rated.wet_bottleneck, "purified-brine");
    assert!(rated.product_kg_per_day > 200.0);
    let e = rated.purification_equipment.unwrap();
    let c = e.installed_cost_silver(&model).unwrap();
    settings
        .brine_purification
        .as_mut()
        .unwrap()
        .conditions
        .settling_time_s *= 2.0;
    let slower = ratings
        .evaluate(&model, SodaRoute::Solvay, &settings, FactorySize::Pilot)
        .unwrap();
    // Capture can change purity, so normalize physical wet/heat constraints
    // by the newly computed true net yield, rather than demanding a fixed cap.
    assert_ne!(slower.wet_bottleneck, "purified-brine");
    assert!(
        slower
            .purification_equipment
            .unwrap()
            .installed_cost_silver(&model)
            .unwrap()
            > c
    );
    let original = settings.brine_purification.as_mut().unwrap();
    original.conditions.settling_time_s /= 2.0;
    assert_eq!(
        metrics,
        settings.solve(&model, SodaRoute::Solvay).unwrap().2
    );
    for factor in [0.1, 0.25, 0.5, 1.0] {
        let scaled = ratings
            .evaluate_scaled(
                &model,
                SodaRoute::Solvay,
                &settings,
                FactorySize::Pilot,
                factor,
            )
            .unwrap();
        let g = scaled.purification_equipment.as_ref().unwrap();
        assert!(
            (g.design_flow_m3_s / e.design_flow_m3_s
                - scaled.product_kg_per_day / rated.product_kg_per_day)
                .abs()
                < 1e-12
        );
        assert!((g.working_volume_each_m3 / g.design_flow_m3_s - 21600.0).abs() < 1e-7);
    }
}
