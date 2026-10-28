use chemifacta_economy::{Economy, LedgerCategory, regional::*};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Region, WaterLiters};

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
        8000i64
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
    let report = account.submit_order("soda_ash", &lot).unwrap();
    assert!(report.consume_submission, "{:?}", report.inspection);
    assert_eq!(report.credited_funds, 14000);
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
    // Twenty-nine standard 1 m cylinders: 1000*(pi/4)^0.6 silver each.
    // This guards the former accidental 0.1 m LAB replacement (398 silver).
    assert_eq!(quote.equipment_count, 29);
    assert_eq!(quote.construction_silver, 25_088);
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
