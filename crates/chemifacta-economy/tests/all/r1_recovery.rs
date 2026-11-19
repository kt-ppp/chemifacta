use chemifacta_core::ammonia_recovery::RecoveryConditions;
use chemifacta_economy::{
    Economy,
    regional::{FactorySize, RegionalIndustry},
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;

fn fixture() -> (Region, RegionalIndustry, chemifacta_logistics::NodeId) {
    let mut region = Region::generate(8141).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let map = PublicScenario::build(&region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    let node = map
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    (region, runtime, node)
}

#[test]
fn missing_lime_fields_rebuild_future_factory_templates_without_changing_physical_history() {
    let (mut region, mut runtime, node) = fixture();
    let mut economy = Economy::new(8141).unwrap();
    economy.borrow("large").unwrap();
    // A valid saved apparatus with different derived recipes. Removing the
    // new fields emulates an archive whose old physical model produced those
    // templates; loading must use new defaults, not trust the old templates.
    let mut c = RecoveryConditions::improved();
    c.lime_stage.solids_mass_fraction = 0.3;
    c.lime_stage.residence_time_s = 900.0;
    let id = runtime
        .build_scaled(
            &mut region,
            node,
            SodaRoute::Solvay,
            SodaSettings {
                ammonia_recovery_conditions: Some(c),
                ..Default::default()
            },
            FactorySize::Pilot,
            0.25,
            &mut economy,
        )
        .unwrap();
    for _ in 0..4 {
        runtime.advance_day(&mut region, &mut economy).unwrap();
    }
    let before = runtime.conservation_audit(&region).unwrap();
    let original = runtime.save_json().unwrap();
    let mut old: serde_json::Value = serde_json::from_slice(&original).unwrap();
    let f = &mut old["runtime"]["factories"][id.to_string()];
    f["ammonia_recovery_conditions"]
        .as_object_mut()
        .unwrap()
        .remove("lime_stage");
    for feed in f["feeds"].as_array_mut().unwrap() {
        if feed["port"] == "slaking-water-intake:feed" {
            feed["port"] = "slaking-water:feed".into();
        }
    }
    for t in old["runtime"]["transit"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        if t["factory"] == id && t["port"] == "slaking-water-intake:feed" {
            t["port"] = "slaking-water:feed".into();
        }
    }
    let old_bytes = serde_json::to_vec(&old).unwrap();
    let mut a = RegionalIndustry::load_json(&old_bytes, &region).unwrap();
    let mut b = RegionalIndustry::load_json(&old_bytes, &region).unwrap();
    assert_eq!(
        a.factories()[&id]
            .ammonia_recovery_conditions
            .unwrap()
            .lime_stage,
        Default::default()
    );
    assert_eq!(before, a.conservation_audit(&region).unwrap());
    assert_eq!(runtime.warehouse(), a.warehouse());
    let current: serde_json::Value = serde_json::from_slice(&a.save_json().unwrap()).unwrap();
    // In-flight quantities, booked costs and arrival dates are unchanged.
    assert_eq!(old["runtime"]["logistics"], current["runtime"]["logistics"]);
    for field in [
        "external_inputs",
        "process_rounding_ug",
        "product_exports",
        "internal_water",
    ] {
        assert_eq!(old["runtime"][field], current["runtime"][field]);
    }
    let mut cold_region = Region::load_json(&region.save_json().unwrap()).unwrap();
    let mut cold_economy = economy.clone();
    for _ in 0..8 {
        a.advance_day(&mut region, &mut economy).unwrap();
        b.advance_day(&mut cold_region, &mut cold_economy).unwrap();
        assert!(a.conservation_audit(&region).unwrap().balanced);
        assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
        assert_eq!(economy, cold_economy);
    }
    let saved = a.save_json().unwrap();
    assert_eq!(
        saved,
        RegionalIndustry::load_json(&saved, &region)
            .unwrap()
            .save_json()
            .unwrap()
    );
}

#[test]
fn r2_designs_are_priced_built_run_and_restored_with_conservation() {
    use chemifacta_core::ammonia_recovery::ContactorDesign::*;
    for design in [SieveTray, BubbleCapTray, Packed { height_m: 4.0 }] {
        let (mut region, mut runtime, node) = fixture();
        let mut economy = Economy::new(8141).unwrap();
        economy.borrow("large").unwrap();
        let mut c = RecoveryConditions::improved();
        c.contactor = Some(design);
        c.absorber.contactor = Some(design);
        let settings = SodaSettings {
            ammonia_recovery_conditions: Some(c),
            ..Default::default()
        };
        let quote = runtime
            .quote_build_scaled(
                &region,
                node,
                SodaRoute::Solvay,
                settings.clone(),
                FactorySize::Pilot,
                0.25,
            )
            .unwrap();
        let id = runtime
            .build_scaled(
                &mut region,
                node,
                SodaRoute::Solvay,
                settings.clone(),
                FactorySize::Pilot,
                0.25,
                &mut economy,
            )
            .unwrap();
        let mut expected = settings.clone();
        expected.brine_purification = runtime.factories()[&id].brine_purification.clone();
        assert_eq!(runtime.factories()[&id].soda_settings(), expected);
        assert!(quote.equipment_count < 40);
        for _ in 0..5 {
            runtime.advance_day(&mut region, &mut economy).unwrap();
            assert!(runtime.conservation_audit(&region).unwrap().balanced);
        }
        assert!(runtime.factories()[&id].produced_days > 0);
        let saved = runtime.save_json().unwrap();
        let mut restored = RegionalIndustry::load_json(&saved, &region).unwrap();
        assert_eq!(saved, restored.save_json().unwrap());
        let mut cold_region = Region::load_json(&region.save_json().unwrap()).unwrap();
        let mut cold_economy = economy.clone();
        runtime.advance_day(&mut region, &mut economy).unwrap();
        restored
            .advance_day(&mut cold_region, &mut cold_economy)
            .unwrap();
        assert_eq!(runtime.save_json().unwrap(), restored.save_json().unwrap());
        assert_eq!(
            region.save_json().unwrap(),
            cold_region.save_json().unwrap()
        );
        assert_eq!(economy, cold_economy);
    }
}

#[test]
fn new_factory_conditions_survive_cold_restore_and_daily_conservation() {
    let (mut region, mut runtime, node) = fixture();
    let mut economy = Economy::new(8141).unwrap();
    economy.borrow("large").unwrap();
    let conditions = RecoveryConditions::improved();
    let settings = SodaSettings {
        ammonia_recovery_conditions: Some(conditions),
        ..Default::default()
    };
    let id = runtime
        .build_scaled(
            &mut region,
            node,
            SodaRoute::Solvay,
            settings.clone(),
            FactorySize::Pilot,
            0.25,
            &mut economy,
        )
        .unwrap();
    let mut expected = settings.clone();
    expected.brine_purification = runtime.factories()[&id].brine_purification.clone();
    assert_eq!(runtime.factories()[&id].soda_settings(), expected);
    for _ in 0..5 {
        runtime.advance_day(&mut region, &mut economy).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    assert!(runtime.factories()[&id].produced_days > 0);
    let saved = runtime.save_json().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(
        json["runtime"]["factories"][id.to_string()]["ammonia_recovery_conditions"],
        serde_json::to_value(conditions).unwrap()
    );
    let mut cold_region = Region::load_json(&region.save_json().unwrap()).unwrap();
    let mut cold_runtime = RegionalIndustry::load_json(&saved, &cold_region).unwrap();
    let mut cold_economy: Economy =
        serde_json::from_slice(&serde_json::to_vec(&economy).unwrap()).unwrap();
    assert_eq!(cold_runtime.save_json().unwrap(), saved);
    for _ in 0..3 {
        runtime.advance_day(&mut region, &mut economy).unwrap();
        cold_runtime
            .advance_day(&mut cold_region, &mut cold_economy)
            .unwrap();
        assert_eq!(
            runtime.save_json().unwrap(),
            cold_runtime.save_json().unwrap()
        );
        assert_eq!(
            region.save_json().unwrap(),
            cold_region.save_json().unwrap()
        );
        assert_eq!(economy, cold_economy);
    }
    let current = runtime.save_json().unwrap();
    assert!(RegionalIndustry::load_json(&current, &region).is_ok());
    let mut corrupt: serde_json::Value = serde_json::from_slice(&current).unwrap();
    corrupt["runtime"]["factories"][id.to_string()]["ammonia_recovery_conditions"]["temperature_k"] =
        serde_json::json!(500.0);
    assert!(RegionalIndustry::load_json(&serde_json::to_vec(&corrupt).unwrap(), &region).is_err());
}

#[test]
fn condition_cost_and_heat_capacity_are_shared_with_the_quote_at_every_size() {
    let (region, runtime, node) = fixture();
    let default = SodaSettings {
        ammonia_recovery_conditions: Some(RecoveryConditions::default()),
        ..Default::default()
    };
    let improved = SodaSettings {
        ammonia_recovery_conditions: Some(RecoveryConditions::improved()),
        ..Default::default()
    };
    let mut unsupported = improved.clone();
    unsupported
        .ammonia_recovery_conditions
        .as_mut()
        .unwrap()
        .absorber
        .water_ratio_kg_per_kg_feed_water = 2.0;
    assert!(matches!(
        runtime.quote_build_scaled(
            &region,
            node,
            SodaRoute::Solvay,
            unsupported,
            FactorySize::Pilot,
            0.25
        ),
        Err(chemifacta_economy::regional::RegionalError::UnsupportedAbsorberWater)
    ));
    let quote = |settings: SodaSettings, factor| {
        runtime
            .quote_build_scaled(
                &region,
                node,
                SodaRoute::Solvay,
                settings,
                FactorySize::Pilot,
                factor,
            )
            .unwrap()
    };
    let base = quote(default, 0.25);
    let good = quote(improved.clone(), 0.25);
    assert!(good.construction_silver > base.construction_silver);
    assert!(good.equipment_count > base.equipment_count);
    let mut old_scalar_changed = improved.clone();
    old_scalar_changed.ammonia_recovery = 0.0;
    let same = quote(old_scalar_changed, 0.25);
    assert_eq!(good.feeds, same.feeds);
    assert_eq!(good.outputs, same.outputs);
    assert_eq!(good.capacity, same.capacity);
    assert_eq!(good.construction_silver, same.construction_silver);
    assert_eq!(good.operating_silver_per_day, same.operating_silver_per_day);
    for factor in [0.1, 0.25, 0.5, 1.0] {
        let q = quote(improved.clone(), factor);
        // BAL6 P6: the crew follows the rating (one a shift below factor 1).
        assert_eq!(q.crew_count, if factor == 1.0 { 6 } else { 3 });
        assert!(q.product_kg_per_day <= q.capacity.heat_limit_kg_per_day);
        assert!(q.product_kg_per_day <= q.capacity.volume_limit_kg_per_day);
        assert!(q.product_kg_per_day <= q.capacity.recovery_volume_limit_kg_per_day.unwrap());
        // PROC5b.1 A1: the live-steam engine house is sized to its duty at
        // the design flow and is no longer one of the rated heat units.
        assert!(
            q.capacity
                .direct_heat_equipment
                .as_ref()
                .unwrap()
                .iter()
                .any(|u| u.unit == "ammonia-stripper" && u.duty_watts > 0.0)
        );
        assert!(
            q.capacity
                .unit_heat_limits
                .iter()
                .all(|u| u.unit != "ammonia-stripper")
        );
        for limit in &q.capacity.unit_heat_limits {
            assert!(q.product_kg_per_day <= limit.product_kg_per_day);
        }
    }
    // At very long contact times the physical hold-up, not a chemistry flag,
    // constrains throughput. Each extra stage paid above is its own cylinder.
    let mut long_contact = improved;
    long_contact
        .ammonia_recovery_conditions
        .as_mut()
        .unwrap()
        .contact_time_s = 1e8;
    let slow = quote(long_contact, 0.25);
    assert!(slow.product_kg_per_day < good.product_kg_per_day);
    assert_eq!(slow.capacity.wet_bottleneck, "ammonia-stripper");
    let mut invented_hardware = RecoveryConditions::improved();
    invented_hardware.stage_efficiency = 0.99;
    assert!(
        runtime
            .quote_build_scaled(
                &region,
                node,
                SodaRoute::Solvay,
                SodaSettings {
                    ammonia_recovery_conditions: Some(invented_hardware),
                    ..Default::default()
                },
                FactorySize::Pilot,
                0.25
            )
            .is_err()
    );
}

/// R3a: a still with a pre-heater is priced (more trays), built, run with
/// conservation and restored; older saves (no field) read as no pre-heater.
#[test]
fn r3a_preheater_factory_is_priced_built_run_and_restored() {
    use chemifacta_core::ammonia_recovery::ContactorDesign::Packed;
    let (mut region, mut runtime, node) = fixture();
    let mut economy = Economy::new(8141).unwrap();
    economy.borrow("large").unwrap();
    let mut base = RecoveryConditions::improved();
    base.contactor = Some(Packed { height_m: 4.0 });
    base.absorber.contactor = Some(Packed { height_m: 4.0 });
    let with = RecoveryConditions {
        preheater_stages: 4,
        ..base
    };
    let settings = |c| SodaSettings {
        ammonia_recovery_conditions: Some(c),
        ..Default::default()
    };
    let quote = |c| {
        runtime
            .quote_build_scaled(
                &region,
                node,
                SodaRoute::Solvay,
                settings(c),
                FactorySize::Pilot,
                0.25,
            )
            .unwrap()
    };
    let (plain, preheated) = (quote(base), quote(with));
    assert!(preheated.construction_silver > plain.construction_silver);
    let id = runtime
        .build_scaled(
            &mut region,
            node,
            SodaRoute::Solvay,
            settings(with),
            FactorySize::Pilot,
            0.25,
            &mut economy,
        )
        .unwrap();
    for _ in 0..5 {
        runtime.advance_day(&mut region, &mut economy).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    assert!(runtime.factories()[&id].produced_days > 0);
    let saved = runtime.save_json().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    let stored = &json["runtime"]["factories"][id.to_string()]["ammonia_recovery_conditions"];
    assert_eq!(stored["preheater_stages"], 4);
    let restored = RegionalIndustry::load_json(&saved, &region).unwrap();
    assert_eq!(saved, restored.save_json().unwrap());
    // An older save: the same conditions without the field read as 0.
    let mut old = serde_json::to_value(base).unwrap();
    assert!(old.get("preheater_stages").is_none());
    old.as_object_mut().unwrap().remove("preheater_stages");
    let back: RecoveryConditions = serde_json::from_value(old).unwrap();
    assert_eq!(back, base);
}

#[test]
fn r3d_c2_migration_rebuilds_solvay_templates_and_keeps_tamper_checks() {
    let (mut region, mut runtime, node) = fixture();
    let mut economy = Economy::new(8141).unwrap();
    economy.borrow("large").unwrap();
    let mut c = RecoveryConditions::improved();
    c.preheater_stages = 4;
    let id = runtime
        .build_scaled(
            &mut region,
            node,
            SodaRoute::Solvay,
            SodaSettings {
                ammonia_recovery_conditions: Some(c),
                ..Default::default()
            },
            FactorySize::Pilot,
            0.25,
            &mut economy,
        )
        .unwrap();
    for _ in 0..4 {
        runtime.advance_day(&mut region, &mut economy).unwrap();
    }
    let before_audit = runtime.conservation_audit(&region).unwrap();
    let original = runtime.save_json().unwrap();
    let orig_json: serde_json::Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(orig_json["version"], 3);

    // Emulate a pre-R3d version-3 Solvay save whose stored hardware/settings
    // match, while derived still capacity/daily rate/operating cost came from
    // the older model.
    let mut legacy = orig_json.clone();
    let f = &mut legacy["runtime"]["factories"][id.to_string()];
    f["product_kg_per_day"] = serde_json::json!(f["product_kg_per_day"].as_f64().unwrap() * 0.92);
    f["operating_silver_per_day"] = serde_json::json!(123);
    if let Some(lim) = f["capacity"]["recovery_volume_limit_kg_per_day"].as_f64() {
        f["capacity"]["recovery_volume_limit_kg_per_day"] = serde_json::json!(lim * 0.92);
    }
    let legacy_bytes = serde_json::to_vec(&legacy).unwrap();
    let mut restored = RegionalIndustry::load_json(&legacy_bytes, &region).unwrap();
    assert_eq!(before_audit, restored.conservation_audit(&region).unwrap());
    assert_eq!(runtime.warehouse(), restored.warehouse());
    let rebuilt_json: serde_json::Value =
        serde_json::from_slice(&restored.save_json().unwrap()).unwrap();
    assert_eq!(orig_json["runtime"], rebuilt_json["runtime"]);

    let mut reg_a = region.clone();
    let mut reg_b = Region::load_json(&region.save_json().unwrap()).unwrap();
    let mut econ_a = economy.clone();
    let mut econ_b = economy.clone();
    runtime.advance_day(&mut reg_a, &mut econ_a).unwrap();
    restored.advance_day(&mut reg_b, &mut econ_b).unwrap();
    assert_eq!(runtime.save_json().unwrap(), restored.save_json().unwrap());
    assert_eq!(econ_a, econ_b);

    // Tampered stored conditions must still be rejected.
    let mut bad_eff = orig_json.clone();
    bad_eff["runtime"]["factories"][id.to_string()]["ammonia_recovery_conditions"]["stage_efficiency"] =
        serde_json::json!(0.99);
    assert!(RegionalIndustry::load_json(&serde_json::to_vec(&bad_eff).unwrap(), &region).is_err());
    let mut bad_settings = orig_json.clone();
    bad_settings["runtime"]["factories"][id.to_string()]["settings"][0] = serde_json::json!(999.0);
    assert!(
        RegionalIndustry::load_json(&serde_json::to_vec(&bad_settings).unwrap(), &region).is_err()
    );
    let mut bad_equip = orig_json;
    bad_equip["runtime"]["factories"][id.to_string()]["equipment_count"] = serde_json::json!(1);
    assert!(
        RegionalIndustry::load_json(&serde_json::to_vec(&bad_equip).unwrap(), &region).is_err()
    );
}
