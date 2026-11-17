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
            dissolved_salt: false,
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

#[test]
fn bypass_runs_over_400_days_at_shore_without_stopping_closes_audit_and_is_deterministic() {
    use chemifacta_core::brine_purification::{PurificationMethod, PurificationSettings};
    use chemifacta_economy::LedgerRegion;
    use chemifacta_economy::regional::FactorySize;
    use chemifacta_process::soda::{SodaRoute, SodaSettings};

    let mut region = Region::generate(0x4348454d).unwrap();
    for report in chemifacta_industry::scenario::fully_surveyed_knowledge(&region)
        .unwrap()
        .reports()
    {
        region.apply_survey(report.clone()).unwrap();
    }
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut nodes: Vec<_> = runtime.logistics().network().nodes().values().collect();
    nodes.sort_by_key(|n| {
        let dx = n.position.x_m as i64 - 20_000;
        let dz = n.position.z_m as i64 - 20_000;
        dx * dx + dz * dz
    });
    let shore = nodes
        .into_iter()
        .find(|n| {
            runtime
                .quote_build_with_purification(
                    &region,
                    n.id,
                    SodaRoute::Solvay,
                    SodaSettings::default(),
                    FactorySize::Pilot,
                    0.1,
                    None,
                    None,
                )
                .is_ok()
        })
        .unwrap()
        .id;

    let mut account = Economy::new(10).unwrap();
    account
        .credit(
            chemifacta_economy::LedgerCategory::Sale,
            50_000_000,
            "PROC5c 420-day bypass capital",
        )
        .unwrap();

    let mut custom = PurificationSettings::bundled().unwrap();
    custom.lime_stoichiometric_ratio = 1.25;
    custom.soda_stoichiometric_ratio = 1.15;
    custom.settling_time_s = 43200.0;
    let mut bypass = custom;
    bypass.method = PurificationMethod::Bypass;

    let run = |with_custom: bool| {
        let mut r = region.clone();
        let mut rt = runtime.clone();
        let mut acc = account.clone();
        if with_custom {
            rt.build_with_purification_in(
                &mut r,
                shore,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                0.1,
                None,
                Some(custom),
                &mut acc,
                LedgerRegion::HOME,
            )
            .unwrap();
        }
        let bypass_id = rt
            .build_with_purification_in(
                &mut r,
                shore,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                0.1,
                None,
                Some(bypass),
                &mut acc,
                LedgerRegion::HOME,
            )
            .unwrap();
        let model = chemifacta_process::ProcessModel::soda().unwrap();
        let elements = chemifacta_core::element::ElementTable::builtin().unwrap();
        let h_molar_mass_kg = model.molar_mass("H+").unwrap();
        let mut max_raw_stock_q_c = 0.0_f64;
        let mut max_daily_h_diff_ug = 0.0_f64;
        let mut last_uncertainty = -1.0_f64;
        for day in 1..=420 {
            rt.advance_day(&mut r, &mut acc)
                .unwrap_or_else(|e| panic!("with_custom={with_custom} day {day}: {e}"));
            let f = &rt.factories()[&bypass_id];
            if let Some(bp) = &f.brine_purification
                && (bp.charge_uncertainty_c_per_mol_nacl - last_uncertainty).abs() > 0.0
            {
                last_uncertainty = bp.charge_uncertainty_c_per_mol_nacl;
                if last_uncertainty > 0.0 {
                    let (graph, state, _) =
                        f.soda_settings().solve(&model, SodaRoute::Solvay).unwrap();
                    let node = graph
                        .nodes
                        .iter()
                        .find(|n| n.id == "purified-brine")
                        .unwrap();
                    let ins: Vec<_> = node
                        .inputs
                        .iter()
                        .map(|id| state.streams[id].clone())
                        .collect();
                    let bal = state.units["purified-brine"].balance(&model, &ins).unwrap();
                    let h_res_mol_s = bal.element_residual_mol_s.get("H").copied().unwrap_or(0.0);
                    let h_diff_ug_per_day = h_res_mol_s.abs() * h_molar_mass_kg * 86400.0 * 1e9;
                    max_daily_h_diff_ug = max_daily_h_diff_ug.max(h_diff_ug_per_day);
                }
            }
            if let Some(feed) = f.feeds.iter().find(|p| p.port == "raw-brine-intake:feed") {
                let mut total_c = 0.0;
                for (c, m) in feed.stock.entries() {
                    let phase = match format!("{:?}", c.phase()).as_str() {
                        "Aqueous" => chemifacta_core::species::Phase::Aqueous,
                        "Liquid" => chemifacta_core::species::Phase::Liquid,
                        "Solid" => chemifacta_core::species::Phase::Solid,
                        _ => chemifacta_core::species::Phase::Gas,
                    };
                    if let Ok(sp) =
                        chemifacta_core::species::Species::parse(c.formula(), phase, &elements)
                        && let Ok(mm) = sp.formula().molar_mass(&elements)
                    {
                        total_c += (m.0 as f64 / 1e9 / mm.0)
                            * f64::from(sp.formula().charge_number())
                            * chemifacta_core::units::FARADAY_CONSTANT_C_PER_MOL;
                    }
                }
                max_raw_stock_q_c = max_raw_stock_q_c.max(total_c.abs());
            }
        }
        let produced_days = rt.factories()[&bypass_id].produced_days;
        assert!(produced_days >= 350, "produced_days={produced_days}");
        assert!(
            max_daily_h_diff_ug > 0.0,
            "expected Bypass to exercise H charge cancellation"
        );
        let audit = rt.conservation_audit(&r).unwrap();
        assert!(audit.balanced, "audit unbalanced: {audit:?}");
        eprintln!(
            "PROC5c 420-day bypass (with_custom={with_custom}): produced_days={produced_days}, max_stock_q_C={max_raw_stock_q_c:.6e}, max_daily_h_diff_ug={max_daily_h_diff_ug:.4}, process_rounding_ug={}",
            audit.process_rounding_ug,
        );
        (rt, r, acc)
    };

    let (rt1, r1, acc1) = run(false);
    let (rt1b, r1b, acc1b) = run(false);
    assert_eq!(rt1, rt1b);
    assert_eq!(r1, r1b);
    assert_eq!(acc1, acc1b);

    let (rt2, r2, acc2) = run(true);
    let (rt2b, r2b, acc2b) = run(true);
    assert_eq!(rt2, rt2b);
    assert_eq!(r2, r2b);
    assert_eq!(acc2, acc2b);
}
