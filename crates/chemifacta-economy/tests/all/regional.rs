use chemifacta_economy::{Economy, LedgerCategory, regional::*};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Region, WaterLiters};

fn city_candidate(region: &Region) -> chemifacta_logistics::NodeId {
    let topology = PublicScenario::build(region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id
}

fn surveyed() -> Region {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}
fn setup(route: SodaRoute) -> (Region, RegionalIndustry, Economy, u64) {
    let mut region = surveyed();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(99).unwrap();
    account.borrow("medium").unwrap();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    let node = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    let id = runtime
        .build(
            &mut region,
            node,
            route,
            SodaSettings::default(),
            &mut account,
        )
        .unwrap();
    (region, runtime, account, id)
}

#[test]
fn partial_warehouse_export_travels_to_the_city_and_settles_in_export_ledger() {
    use chemifacta_logistics::{FreightRequest, Grams, LogisticsState, RouteMetric};
    let mut region = surveyed();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let map = PublicScenario::build(&region, region.knowledge()).unwrap();
    let city = city_candidate(&region);
    let shore = map.candidates.iter().copied().find(|n| *n != city).unwrap();
    let mut account = Economy::new(99).unwrap();
    // BAL6 P9: the founding city's own merchant does not buy; this export
    // goes to a port city's merchant (1.2 silver/kg beyond the port).
    let mut port = chemifacta_economy::ExportSettings::bundled().unwrap();
    port.products[0].remote_freight_per_kg = 1.2;
    account.set_export_settings(port).unwrap();
    account.borrow("medium").unwrap();
    let factory = runtime
        .build_scaled(
            &mut region,
            shore,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            0.1,
            &mut account,
        )
        .unwrap();
    for _ in 0..10 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        if runtime.warehouse()[&factory].total().unwrap().0 > 1_000_000_000 {
            break;
        }
    }
    let original = runtime.warehouse()[&factory].total().unwrap().0;
    assert!(original > 1_000_000_000);
    let first = runtime
        .take_warehouse_fraction(factory, "Na2CO3", 0.25)
        .unwrap();
    let after_first = runtime.warehouse()[&factory].total().unwrap().0;
    // Every constituent of a mixed product is quantized independently to ug.
    let bound = runtime.warehouse()[&factory].entries().len() as u128;
    assert!((original - after_first).abs_diff(original / 4) <= bound);
    let lot = runtime
        .take_warehouse_amount(factory, "Na2CO3", 1.0)
        .unwrap();
    let after_second = runtime.warehouse()[&factory].total().unwrap().0;
    assert!((after_first - after_second).abs_diff(1_000_000_000) <= bound);
    assert!(!first.inventory.is_empty());
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
    let request = FreightRequest {
        from: shore,
        to: city,
        cargo: "soda_ash".into(),
        amount: Grams(1000),
        metric: RouteMetric::Cost,
    };
    let route = map.network.route(&map.catalog, &request).unwrap();
    assert!(!route.legs.is_empty());
    let days = route.duration_seconds.div_ceil(86400).max(1);
    let cost = route.cost_microcredits.div_ceil(1_000_000);
    let mut transport = LogisticsState::new(map.catalog.clone(), map.network.clone()).unwrap();
    while transport.day() < runtime.day() {
        transport.advance_day().unwrap();
    }
    transport
        .deposit(shore, "soda_ash", request.amount)
        .unwrap();
    let shipment = transport.dispatch(&request).unwrap();
    if cost > 0 {
        account
            .expense(LedgerCategory::Transport, cost, "輸送")
            .unwrap();
    }
    let funds_at_dispatch = account.funds();
    let sale = account
        .sell_to_export_with_transport_days("Na2CO3", &lot, days)
        .unwrap();
    assert_eq!(sale.credited_funds, 0);
    assert_eq!(account.funds(), funds_at_dispatch);
    // Cold restore physical and monetary transit before continuing the common clock.
    transport = LogisticsState::load_json(&transport.save_json().unwrap()).unwrap();
    account = serde_json::from_slice(&serde_json::to_vec(&account).unwrap()).unwrap();
    runtime = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
    for elapsed in 1..=days {
        runtime
            .advance_day_with_logistics(
                &mut region,
                &mut account,
                0,
                std::slice::from_mut(&mut transport),
            )
            .unwrap();
        let exports: Vec<_> = account
            .player_view()
            .ledger
            .into_iter()
            .filter(|e| e.category == LedgerCategory::Export)
            .collect();
        assert_eq!(exports.len(), usize::from(elapsed == days));
    }
    assert!(!transport.shipments().contains_key(&shipment));
    let exports: Vec<_> = account
        .player_view()
        .ledger
        .into_iter()
        .filter(|e| e.category == LedgerCategory::Export)
        .collect();
    assert_eq!(
        (exports[0].day, exports[0].amount),
        (sale.settlement_day, sale.quote.amount as i64)
    );
    assert!(
        transport
            .conservation_audit()
            .unwrap()
            .values()
            .all(|a| a.is_balanced())
    );
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}
#[test]
fn unknown_resources_never_build_and_do_not_mutate() {
    let mut region = Region::generate(0x4348454d).unwrap();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    assert!(!topology.terminals.iter().any(|t| matches!(
        t.origin,
        chemifacta_industry::Origin::Deposit(_) | chemifacta_industry::Origin::Lake(_)
    )));
    assert!(matches!(
        runtime.quote_build(
            &region,
            topology.candidates[0],
            SodaRoute::Solvay,
            SodaSettings::default()
        ),
        Err(RegionalError::MissingSource(_))
    ));
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}
#[test]
fn single_lake_owner_and_exact_daily_water_balance() {
    let mut region = surveyed();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(99).unwrap();
    assert!(region.water_is_delegated());
    let lake = region.truth().lakes()[0].id;
    assert_eq!(region.truth().lakes()[0].stock.water.0, 0);
    assert!(region.extract_brine(lake, WaterLiters(1)).is_err());
    let node = runtime.environment().lake_node().unwrap();
    let before = runtime.environment().water_nodes()[&node]
        .stock
        .water_mass()
        .0;
    runtime
        .extract_brine(&mut region, lake, WaterLiters(10))
        .unwrap();
    assert_eq!(
        before
            - runtime.environment().water_nodes()[&node]
                .stock
                .water_mass()
                .0,
        10_000_000_000
    );
    let report = runtime.advance_day(&mut region, &mut account).unwrap();
    let lake_day = report
        .environment
        .water
        .iter()
        .find(|w| w.id == node)
        .unwrap();
    assert_eq!(
        lake_day.before_water.0 + lake_day.incoming_water.0 + lake_day.rain_water.0,
        lake_day.after_water.0
            + lake_day.evaporated_water.0
            + lake_day.discharged.water_mass().0
            + lake_day.withdrawn.water_mass().0
    );
    assert_eq!(
        region.lake_water_projection().0 as u128,
        runtime.environment().water_nodes()[&node]
            .stock
            .water_mass()
            .0
            / 1_000_000_000
    );
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}
#[test]
fn freight_delays_production_source_depletion_waste_and_ledger() {
    let (mut region, mut runtime, mut account, id) = setup(SodaRoute::Solvay);
    let initial = region
        .truth()
        .deposits()
        .iter()
        .map(|d| d.remaining().unwrap().0)
        .sum::<u64>();
    let first = runtime.advance_day(&mut region, &mut account).unwrap();
    assert!(first.produced.is_empty());
    for _ in 0..12 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    assert!(runtime.factories()[&id].produced_days > 0);
    assert!(runtime.warehouse()[&id].total().unwrap().0 > 0);
    assert!(
        region
            .truth()
            .deposits()
            .iter()
            .map(|d| d.remaining().unwrap().0)
            .sum::<u64>()
            < initial
    );
    assert!(runtime.environment().ledger().emissions.total().unwrap().0 > 0);
    assert!(
        account
            .player_view()
            .ledger
            .iter()
            .any(|e| e.category == LedgerCategory::Transport)
    );
    assert!(
        account
            .player_view()
            .ledger
            .iter()
            .any(|e| e.category == LedgerCategory::Disposal)
    );
    assert_eq!(
        Economy::new(99).unwrap().player_view().funds as i64
            + account
                .player_view()
                .ledger
                .iter()
                .map(|e| e.amount)
                .sum::<i64>(),
        account.player_view().funds as i64
    );
    let lot = runtime.take_warehouse(id, "Na2CO3").unwrap();
    assert!(!lot.inventory.is_empty());
    assert_eq!(runtime.warehouse()[&id].total().unwrap().0, 0);
    assert!(runtime.take_warehouse(id, "Na2CO3").is_err());
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}
#[test]
fn ledger_content_changes_load_but_future_schemas_do_not() {
    let (region, runtime, _, _) = setup(SodaRoute::Leblanc);
    let bytes = runtime.save_json().unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    json["ledger"]["content_hash"] = "previous-dataset".into();
    let restored =
        RegionalIndustry::load_json(&serde_json::to_vec(&json).unwrap(), &region).unwrap();
    assert_eq!(restored.save_json().unwrap(), bytes);
    json["ledger"]["version"] = "ledger-2".into();
    assert!(RegionalIndustry::load_json(&serde_json::to_vec(&json).unwrap(), &region).is_err());
}

#[test]
fn deterministic_full_save_restore_and_reject_corruption() {
    let (mut region, mut runtime, mut account, _) = setup(SodaRoute::Leblanc);
    for _ in 0..3 {
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    let bytes = runtime.save_json().unwrap();
    let world = region.save_json().unwrap();
    let mut restored_world = Region::load_json(&world).unwrap();
    let mut restored = RegionalIndustry::load_json(&bytes, &restored_world).unwrap();
    let mut other_account = account.clone();
    for _ in 0..5 {
        runtime.advance_day(&mut region, &mut account).unwrap();
        restored
            .advance_day(&mut restored_world, &mut other_account)
            .unwrap();
    }
    assert_eq!(runtime, restored);
    assert_eq!(region, restored_world);
    assert_eq!(account, other_account);
    let mut corrupt: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    corrupt["runtime"]["day"] = 999.into();
    assert!(
        RegionalIndustry::load_json(&serde_json::to_vec(&corrupt).unwrap(), &restored_world)
            .is_err()
    );
    assert!(RegionalIndustry::load_json(&world, &region).is_err());
}

#[test]
fn builds_after_new_surveys_preserve_live_freight_and_samples() {
    let mut region = Region::generate(0x4348454d).unwrap();
    let reports = fully_surveyed_knowledge(&region)
        .unwrap()
        .reports()
        .to_vec();
    let sulfur_id = region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == chemifacta_world::Mineral::NativeSulfur)
        .unwrap()
        .id;
    let late = reports
        .iter()
        .find(|r| r.target == chemifacta_world::SurveyTarget::Deposit(sulfur_id))
        .unwrap()
        .clone();
    for r in reports {
        if r.id != late.id {
            region.apply_survey(r).unwrap();
        }
    }
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(45).unwrap();
    account.borrow("medium").unwrap();
    account.borrow("large").unwrap();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    let node = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    let first = runtime
        .build(
            &mut region,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            &mut account,
        )
        .unwrap();
    runtime.advance_day(&mut region, &mut account).unwrap();
    region.apply_survey(late).unwrap();
    let ore = region
        .extract_ore(sulfur_id, chemifacta_world::Grams(100))
        .unwrap();
    runtime.record_ore_survey(&ore).unwrap();
    let second = runtime
        .build(
            &mut region,
            node,
            SodaRoute::Leblanc,
            SodaSettings::default(),
            &mut account,
        )
        .unwrap();
    assert_ne!(first, second);
    let bytes = runtime.save_json().unwrap();
    runtime = RegionalIndustry::load_json(&bytes, &region).unwrap();
    for _ in 0..4 {
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}
#[test]
fn insufficient_money_pauses_without_free_production() {
    let (mut region, mut runtime, mut account, id) = setup(SodaRoute::Solvay);
    runtime.advance_day(&mut region, &mut account).unwrap();
    runtime.advance_day(&mut region, &mut account).unwrap();
    let balance = account.player_view().funds;
    account
        .expense(LedgerCategory::Survey, balance - 1, "調査")
        .unwrap();
    let before = runtime.warehouse()[&id].clone();
    for _ in 0..3 {
        assert!(
            runtime
                .advance_day(&mut region, &mut account)
                .unwrap()
                .produced
                .is_empty()
        );
    }
    assert_eq!(before, runtime.warehouse()[&id]);
    assert_eq!(account.player_view().funds, 1);
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}
#[test]
fn factory_can_fulfill_the_200kg_soda_order() {
    let (mut region, mut runtime, mut account, id) = setup(SodaRoute::Solvay);
    account.accept_order("soda_ash").unwrap();
    for _ in 0..90 {
        let product = runtime.warehouse_vessel(id).unwrap();
        let model = chemifacta_process::ProcessModel::soda().unwrap();
        let kg = product
            .inventory
            .iter()
            .filter(|a| a.formula == "CNa2O3")
            .map(|a| a.mol * model.molar_mass("Na2CO3").unwrap())
            .sum::<f64>();
        if kg > 205.0 {
            break;
        }
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    let lot = runtime.warehouse_vessel(id).unwrap();
    let expected_reward = account
        .player_view()
        .orders
        .iter()
        .find(|order| order.id == "soda_ash")
        .unwrap()
        .reward;
    let report = account.submit_order("soda_ash", &lot).unwrap();
    assert!(report.consume_submission, "{:?}", report.inspection);
    assert_eq!(report.credited_funds, expected_reward);
    runtime.consume_warehouse(id).unwrap();
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}
#[test]
fn exhausted_surveyed_sources_pause_and_keep_every_gram() {
    let (mut region, mut runtime, mut account, id) = setup(SodaRoute::Solvay);
    let coal = region
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == chemifacta_world::Mineral::Coal)
        .unwrap();
    let coal_id = coal.id;
    let remaining = coal.remaining().unwrap();
    let ore = region.extract_ore(coal_id, remaining).unwrap();
    runtime.record_ore_survey(&ore).unwrap();
    let report = runtime.advance_day(&mut region, &mut account).unwrap();
    assert!(report.produced.is_empty());
    assert_eq!(runtime.factories()[&id].status, FactoryStatus::Waiting);
    assert_eq!(
        region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.id == coal_id)
            .unwrap()
            .remaining()
            .unwrap()
            .0,
        0
    );
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}
#[test]
fn external_freight_shares_the_day_stage_and_failure_is_atomic() {
    let mut region = Region::generate(0x4348454d).unwrap();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(8).unwrap();
    let freight = chemifacta_logistics::LogisticsState::new(
        runtime.logistics().catalog().clone(),
        runtime.logistics().network().clone(),
    )
    .unwrap();
    let mut external = vec![freight.clone()];
    let report = runtime
        .advance_day_with_logistics(&mut region, &mut account, 0, &mut external)
        .unwrap();
    assert_eq!(external[0].day(), report.environment.day);
    assert_eq!(account.player_view().day, external[0].day() + 1);
    let before = (runtime.clone(), region.clone(), account.clone());
    let mut invalid = vec![freight];
    assert!(
        runtime
            .advance_day_with_logistics(&mut region, &mut account, 0, &mut invalid)
            .is_err()
    );
    assert_eq!(before, (runtime, region, account));
    assert_eq!(invalid[0].day(), 0);
}

#[test]
fn pilot_quote_uses_actual_flowsheet_dimensions_and_requires_financing() {
    let mut region = surveyed();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    let candidate = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    let quote = runtime
        .quote_build(
            &region,
            candidate,
            SodaRoute::Solvay,
            SodaSettings::default(),
        )
        .unwrap();
    // Thirty-one standard 1 m cylinders plus the two flow-sized purification
    // cylinders. PROC5b.1 A1: the engine house and lime kiln of those 31 are
    // duty-sized instead. This still guards the former LAB replacement.
    assert_eq!(quote.equipment_count, 33);
    let model = chemifacta_process::ProcessModel::soda().unwrap();
    let equipment = quote.capacity.purification_equipment.as_ref().unwrap();
    let direct = quote.capacity.direct_heat_equipment.as_ref().unwrap();
    let mut units: Vec<_> = direct.iter().map(|d| d.unit.as_str()).collect();
    units.sort_unstable();
    assert_eq!(units, ["ammonia-stripper", "lime-kiln"]);
    let raw_m7 = (31 - direct.len()) as f64 * (std::f64::consts::PI / 4.0).powf(0.6) * 1000.0
        + equipment.raw_m7_cost(&model).unwrap()
        + direct
            .iter()
            .map(|d| d.raw_m7_cost(&model).unwrap())
            .sum::<f64>();
    let calibrated = chemifacta_industry::capital::CapitalSettings::bundled()
        .unwrap()
        .cost(raw_m7)
        .unwrap()
        .ceil() as u64;
    assert_eq!(quote.construction_silver, calibrated);
    assert_eq!(quote.crew_per_shift, 2);
    assert_eq!(quote.shifts_per_day, 3);
    assert_eq!(quote.crew_count, 6);
    assert!(quote.construction_silver > Economy::new(1).unwrap().player_view().funds);
}

#[test]
fn loan_service_is_reserved_without_stopping_the_world_on_arrears() {
    let (mut region, mut runtime, mut account, _) = setup(SodaRoute::Solvay);
    let due = account.next_repayment_due();
    assert!(due > 0);
    let available = account.player_view().funds;
    account
        .expense(LedgerCategory::Reagent, available - due, "試薬")
        .unwrap();
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(region.truth().day(), 1);
    assert_eq!(account.player_view().day, 2);
    assert_eq!(account.player_view().funds, 0);
    assert_eq!(account.arrears_total(), 0);
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(region.truth().day(), 2);
    assert_eq!(account.player_view().day, 3);
    assert!(account.arrears_total() > 0);
    assert!(account.borrow("small").is_err());
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}

#[test]
fn sized_quotes_use_evaluated_capacity_for_every_chemical_and_crew() {
    let mut region = surveyed();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let candidate = city_candidate(&region);
    let model = chemifacta_process::ProcessModel::soda().unwrap();
    for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
        let settings = SodaSettings {
            ammonia_recovery: 0.995,
            ..Default::default()
        };
        for size in [FactorySize::Pilot, FactorySize::Industry] {
            let result =
                runtime.quote_build_sized(&region, candidate, route, settings.clone(), size);
            if size == FactorySize::Industry {
                // The current standard road network is smaller than an
                // INDUSTRY train. Capacity must not bypass actual freight.
                // SALT1b-2: a sulfate train at the city buys its salt from
                // the city merchant there (no salt on the roads); its water
                // is what no intake near the city gives.
                let err = result.unwrap_err();
                assert!(
                    err.to_string()
                        .contains("no compatible surveyed transport route")
                        || (route == SodaRoute::Leblanc
                            && matches!(err, RegionalError::NoWaterIntake)),
                    "{err}"
                );
                continue;
            }
            let quote = result.unwrap();
            let (_, _, metrics) = quote.settings.solve(&model, route).unwrap();
            assert_eq!(quote.product_kg_per_day, quote.capacity.product_kg_per_day);
            assert_eq!(
                quote.crew_count,
                quote.crew_per_shift * quote.shifts_per_day
            );
            let crew = CapacitySettings::bundled()
                .unwrap()
                .crew_scaled(&model, route, &quote.settings, size, 1.0, &quote.capacity)
                .unwrap();
            assert_eq!(quote.crew_count, crew.crew_count().unwrap());
            if size == FactorySize::Pilot {
                assert_eq!(quote.crew_count, 6);
            }
            for load in &metrics.location_loads {
                if load.incoming && !load.transport_required {
                    continue;
                }
                if load
                    .species_kg_per_t_product
                    .values()
                    .all(|kg| (kg * quote.product_kg_per_day / 1000.0 * 1e9).round() == 0.0)
                {
                    continue;
                }
                let stock = if load.incoming {
                    &quote
                        .feeds
                        .iter()
                        .find(|f| f.port == load.port)
                        .unwrap()
                        .daily_stock
                } else {
                    // Zero boundary lots are deliberately omitted.
                    if !quote.outputs.contains_key(&load.port) {
                        assert!(load.species_kg_per_t_product.values().all(|kg| {
                            (kg * quote.product_kg_per_day / 1000.0 * 1e9).round() == 0.0
                        }));
                        continue;
                    }
                    &quote.outputs[&load.port]
                };
                if load.port == "raw-brine-intake:feed" {
                    // Raw salts are stored as constituent ions, with exact
                    // total ownership and <= one ug per constituent rounding.
                    let expected =
                        load.mass_kg_per_t_product * quote.product_kg_per_day / 1000.0 * 1e9;
                    assert!(
                        (stock.total().unwrap().0 as f64 - expected).abs()
                            <= load.species_kg_per_t_product.len() as f64
                    );
                    continue;
                }
                for (species, kg_per_t) in &load.species_kg_per_t_product {
                    let chemical = chemifacta_environment::Chemical::from_species(species).unwrap();
                    assert_eq!(
                        stock.mass(&chemical).0,
                        (kg_per_t * quote.product_kg_per_day / 1000.0 * 1e9).round() as u128
                    );
                }
            }
        }
    }
}

#[test]
fn sized_runtime_pays_crew_keeps_lab_charge_and_roundtrips_all_mass() {
    for (size, factor) in [
        (FactorySize::Pilot, 0.1),
        (FactorySize::Pilot, 0.25),
        (FactorySize::Pilot, 0.5),
        (FactorySize::Pilot, 1.0),
        (FactorySize::Industry, 1.0),
    ] {
        let mut region = surveyed();
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let candidate = city_candidate(&region);
        let mut account = Economy::new(17).unwrap();
        // Explicit test capital, not evidence of ordinary player financing.
        account
            .credit(LedgerCategory::Sale, 1_000_000_000, "capacity test capital")
            .unwrap();
        let settings = SodaSettings {
            ammonia_recovery: 0.995,
            carbonation_temperature_k: 303.15,
            ..Default::default()
        };
        let before = (region.clone(), runtime.clone(), account.clone());
        let built = runtime.build_scaled(
            &mut region,
            candidate,
            SodaRoute::Solvay,
            settings,
            size,
            factor,
            &mut account,
        );
        if size == FactorySize::Industry {
            assert!(
                built
                    .unwrap_err()
                    .to_string()
                    .contains("no compatible surveyed transport route")
            );
            assert_eq!(before, (region, runtime, account));
            continue;
        }
        let id = built.unwrap();
        assert_eq!(runtime.factories()[&id].capacity_factor, factor);
        let mut active_days = 0;
        for _ in 0..12 {
            let before = runtime.warehouse()[&id].total().unwrap().0;
            let report = runtime
                .advance_day_with_equipment(&mut region, &mut account, 11)
                .unwrap();
            let running = report.produced.contains(&id);
            if running {
                active_days += 1;
                let product = runtime.factories()[&id].outputs["product"]
                    .total()
                    .unwrap()
                    .0;
                assert_eq!(
                    runtime.warehouse()[&id].total().unwrap().0 - before,
                    product
                );
            }
            // OPS1: the crew draws wages while it runs and while it waits for
            // feeds (capital covers both here), not only on production days.
            let day = &report.factories[&id];
            assert!(day.wages_paid);
            assert_eq!(running, day.idle.is_none());
            let crew = runtime.factories()[&id].crew_count;
            assert_eq!(
                report.economy.labor_cost,
                account.labor_quote(11 + crew).unwrap()
            );
            let (_, _, metrics) = runtime.factories()[&id]
                .soda_settings()
                .solve(
                    &chemifacta_process::ProcessModel::soda().unwrap(),
                    SodaRoute::Solvay,
                )
                .unwrap();
            let expected_heat = if running {
                (metrics.external_heating_gj_per_t * runtime.factories()[&id].product_kg_per_day
                    / 1000.0
                    * chemifacta_industry::Costs::bundled()
                        .unwrap()
                        .external_heat_per_gj)
                    .ceil() as i64
            } else {
                0
            };
            let billed_heat = account
                .player_view()
                .ledger
                .iter()
                .filter(|e| {
                    e.day == report.day
                        && e.category == LedgerCategory::FuelAndRawMaterial
                        && e.description
                            == chemifacta_economy::saved::method(FactoryMethod::Ammonia)
                })
                .map(|e| -e.amount)
                .sum::<i64>();
            assert_eq!(billed_heat, expected_heat);
            assert!(runtime.conservation_audit(&region).unwrap().balanced);
        }
        assert!(active_days > 0, "{size:?} did not run");
        let bytes = runtime.save_json().unwrap();
        let mut restored = RegionalIndustry::load_json(&bytes, &region).unwrap();
        assert_eq!(restored, runtime);
        let mut other_world = region.clone();
        let mut other_account = account.clone();
        runtime
            .advance_day_with_equipment(&mut region, &mut account, 11)
            .unwrap();
        restored
            .advance_day_with_equipment(&mut other_world, &mut other_account, 11)
            .unwrap();
        assert_eq!(runtime, restored);
        assert_eq!(region, other_world);
        assert_eq!(account, other_account);
    }
}

#[test]
fn design_factor_quotes_apply_the_same_dimensional_construction_law() {
    let mut region = surveyed();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let candidate = city_candidate(&region);
    let mut account = Economy::new(17).unwrap();
    for route in [SodaRoute::Solvay, SodaRoute::Leblanc] {
        let settings = SodaSettings::default();
        let base = runtime
            .quote_build(&region, candidate, route, settings.clone())
            .unwrap();
        for factor in capacity::CAPACITY_FACTORS {
            let quote = runtime
                .quote_build_scaled(
                    &region,
                    candidate,
                    route,
                    settings.clone(),
                    FactorySize::Pilot,
                    factor,
                )
                .unwrap();
            assert_eq!(quote.capacity_factor, factor);
            assert!((quote.product_kg_per_day / base.product_kg_per_day - factor).abs() < 1e-12);
            // Both quotes independently ceil the same calibrated M7 law.
            assert!(
                (quote.construction_silver as f64
                    - base.construction_silver as f64 * factor.powf(0.6))
                .abs()
                    < 2.0
            );
            // BAL6 P6: the crew follows the rating (one a shift below 1).
            assert_eq!(base.crew_count, 6);
            assert_eq!(quote.crew_count, if factor == 1.0 { 6 } else { 3 });
            let incoming = quote
                .feeds
                .iter()
                .map(|f| f.daily_stock.total().unwrap().0)
                .sum::<u128>();
            let base_incoming = base
                .feeds
                .iter()
                .map(|f| f.daily_stock.total().unwrap().0)
                .sum::<u128>();
            assert!((incoming as f64 / base_incoming as f64 - factor).abs() < 1e-9);
        }
        for factor in [0.0, -0.1, 0.2, 1.1, f64::NAN] {
            let before = (region.clone(), runtime.clone(), account.clone());
            assert!(
                runtime
                    .build_scaled(
                        &mut region,
                        candidate,
                        route,
                        settings.clone(),
                        FactorySize::Pilot,
                        factor,
                        &mut account
                    )
                    .is_err()
            );
            assert_eq!(before, (region.clone(), runtime.clone(), account.clone()));
        }
    }
}

#[test]
fn load_rejects_old_capacity_staffing_and_changed_boundary_templates() {
    let (region, runtime, _, id) = setup(SodaRoute::Solvay);
    let source: serde_json::Value = serde_json::from_slice(&runtime.save_json().unwrap()).unwrap();
    for version in [1, 2] {
        let mut old = source.clone();
        old["version"] = version.into();
        let error =
            RegionalIndustry::load_json(&serde_json::to_vec(&old).unwrap(), &region).unwrap_err();
        assert!(error.to_string().contains("pre-BAL2"));
    }
    for key in [
        "product_kg_per_day",
        "crew_count",
        "crew_per_shift",
        "shifts_per_day",
    ] {
        let mut corrupt = source.clone();
        corrupt["runtime"]["factories"][id.to_string()][key] = 1.into();
        assert!(
            RegionalIndustry::load_json(&serde_json::to_vec(&corrupt).unwrap(), &region).is_err()
        );
    }
    let mut resized = source.clone();
    resized["runtime"]["factories"][id.to_string()]["size"] = "Industry".into();
    assert!(RegionalIndustry::load_json(&serde_json::to_vec(&resized).unwrap(), &region).is_err());
    for factor in [0.1, 0.2] {
        let mut rerated = source.clone();
        rerated["runtime"]["factories"][id.to_string()]["capacity_factor"] = factor.into();
        assert!(
            RegionalIndustry::load_json(&serde_json::to_vec(&rerated).unwrap(), &region).is_err()
        );
    }
    let mut capacity = source;
    capacity["runtime"]["factories"][id.to_string()]["capacity"]["volume_limit_kg_per_day"] =
        10.0.into();
    assert!(RegionalIndustry::load_json(&serde_json::to_vec(&capacity).unwrap(), &region).is_err());
}
