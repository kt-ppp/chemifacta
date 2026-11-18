//! OPS1 (docs/design/factory-operation.md): upkeep, crews of waiting, paused
//! and resumed factories, stops for lack of silver, water intakes and the
//! codes of why a factory did not produce.
use chemifacta_economy::{Economy, LedgerCategory, regional::*};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::NodeId;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;

fn surveyed() -> Region {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}
fn city_candidate(region: &Region) -> NodeId {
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
/// Region 1 with one PILOT plant at the city (benchmark capital: the silver
/// never limits the plant unless a test takes it away).
fn game(
    route: SodaRoute,
    factor: f64,
    intake: Option<NodeId>,
) -> (Region, RegionalIndustry, Economy, u64) {
    let mut region = surveyed();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(99).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "OPS1 test capital")
        .unwrap();
    let candidate = city_candidate(&region);
    let id = runtime
        .build_intake_in(
            &mut region,
            candidate,
            route,
            SodaSettings::default(),
            FactorySize::Pilot,
            factor,
            intake,
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    (region, runtime, account, id)
}
/// Ledger lines of `category` booked for a day. A day's charges are booked
/// in the economy day that follows it (the account's day after advancing).
fn entries(account: &Economy, day: u64, category: LedgerCategory) -> Vec<i64> {
    account
        .player_view()
        .ledger
        .iter()
        .filter(|e| e.day == day && e.category == category)
        .map(|e| e.amount)
        .collect()
}

#[test]
fn upkeep_is_the_methods_yearly_rate_of_construction_in_every_state() {
    let (mut region, mut runtime, mut account, id) = game(SodaRoute::Solvay, 1.0, None);
    let construction = -account
        .player_view()
        .ledger
        .iter()
        .find(|e| e.category == LedgerCategory::Construction)
        .unwrap()
        .amount;
    let factory = &runtime.factories()[&id];
    // The fixed installation cost is the booked one.
    assert_eq!(factory.construction_silver().unwrap(), construction as u64);
    // BAL6 P5: the ammonia method's 8.2 % (Solvay 1874), on the actual
    // installation cost including its flow-sized purification equipment.
    let upkeep = construction as u64 * 82 / 365_000;
    assert_eq!(factory.upkeep_silver_per_day().unwrap(), upkeep);
    assert_eq!(
        factory
            .purification_installation
            .as_ref()
            .unwrap()
            .construction_silver,
        construction as u64
    );
    assert!(construction > 1_476_363); // The two flow-sized modules cost more.
    let settings = OperationSettings::bundled().unwrap();
    assert_eq!(
        settings.factory_upkeep_per_day(SodaRoute::Solvay.into(), 365_000 / 82 + 1),
        1
    );
    assert_eq!(
        settings.factory_upkeep_per_day(SodaRoute::Solvay.into(), 4_451),
        0
    );
    // The sulfate method's 14.3 % (the alkali trade of 1862).
    assert_eq!(
        settings.factory_upkeep_per_day(SodaRoute::Leblanc.into(), 365_000),
        143
    );
    // Built lines keep 2 % a year (T1, OPS1).
    assert_eq!(settings.upkeep_per_day(36_499), 1);
    assert_eq!(settings.upkeep_per_day(18_249), 0);
    // Running, waiting, paused and reassembling: one upkeep line a day.
    for step in 0..12 {
        if step == 4 {
            runtime.pause(id).unwrap();
        }
        if step == 7 {
            runtime.resume(id).unwrap();
        }
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        let day = account.day();
        assert_eq!(report.day, day);
        assert_eq!(
            entries(&account, day, LedgerCategory::Upkeep),
            vec![-(upkeep as i64)]
        );
        let line = account
            .player_view()
            .ledger
            .iter()
            .find(|e| e.day == day && e.category == LedgerCategory::Upkeep)
            .unwrap()
            .clone();
        assert_eq!(line.description, chemifacta_economy::saved::LEDGER_UPKEEP);
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
}

#[test]
fn waiting_paused_and_reassembling_crews_and_the_three_day_restart() {
    let (mut region, mut runtime, mut account, id) = game(SodaRoute::Solvay, 1.0, None);
    let crew = runtime.factories()[&id].crew_count;
    let wage = account.labor_quote(crew).unwrap() as i64;
    // Day 1: every port is empty; the crew waits for feeds and is paid.
    let report = runtime.advance_day(&mut region, &mut account).unwrap();
    let first = &report.factories[&id];
    assert_eq!(first.idle, Some(IdleReason::Feeds));
    assert!(first.wages_paid && report.economy.labor_paid);
    assert_eq!(entries(&account, 2, LedgerCategory::Labor), vec![-wage]);
    // True brine changes its planned doses. Fill the additional day of
    // operating inventory before asserting continuous operation.
    for _ in 0..2 {
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    // Running days pay the crew as before.
    for _ in 0..2 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(report.produced.contains(&id));
        assert!(report.factories[&id].wages_paid);
    }
    // 「休止」: no wages, no purchases, no production; upkeep goes on.
    runtime.pause(id).unwrap();
    assert!(runtime.factories()[&id].paused());
    let stock: Vec<_> = runtime.factories()[&id]
        .feeds
        .iter()
        .map(|f| f.stock.clone())
        .collect();
    for _ in 0..3 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        let day = &report.factories[&id];
        assert_eq!(day.idle, Some(IdleReason::Disabled));
        assert!(!day.wages_paid && day.feeds.is_empty() && day.reasons().is_empty());
        assert_eq!(report.economy.labor_cost, 0);
        assert!(entries(&account, account.day(), LedgerCategory::Labor).is_empty());
    }
    let paused_stock: Vec<_> = runtime.factories()[&id]
        .feeds
        .iter()
        .map(|f| f.stock.clone())
        .collect();
    assert_eq!(stock, paused_stock);
    // 「再開」 on day d: days d, d+1, d+2 reassemble the crew (wages, no
    // production); the factory runs again on day d+3.
    let today = account.day();
    assert_eq!(runtime.resume(id).unwrap(), today + 3);
    assert_eq!(runtime.factories()[&id].reassembly_until(), Some(today + 3));
    // Resuming again changes nothing.
    assert_eq!(runtime.resume(id).unwrap(), today + 3);
    for offset in 0..3 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        let day = &report.factories[&id];
        assert_eq!(day.idle, Some(IdleReason::Reassembling), "day {offset}");
        assert!(day.wages_paid && day.reasons().is_empty());
        assert!(report.produced.is_empty());
        assert_eq!(
            entries(&account, today + offset + 1, LedgerCategory::Labor),
            vec![-wage]
        );
    }
    let report = runtime.advance_day(&mut region, &mut account).unwrap();
    assert!(report.produced.contains(&id));
    assert_eq!(runtime.factories()[&id].crew_ready_day, None);
    // The reassembly day survives a save.
    runtime.pause(id).unwrap();
    runtime.resume(id).unwrap();
    let restored = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
    assert_eq!(restored, runtime);
    assert_eq!(
        restored.factories()[&id].reassembly_until(),
        Some(account.day() + 3)
    );
}

#[test]
fn unpaid_crews_stop_for_silver_and_resume_when_it_returns() {
    let (mut region, mut runtime, mut account, id) = game(SodaRoute::Solvay, 1.0, None);
    for _ in 0..3 {
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    let crew = runtime.factories()[&id].crew_count;
    let wage = account.labor_quote(crew).unwrap();
    let upkeep = runtime.factories()[&id].upkeep_silver_per_day().unwrap();
    // Leave the upkeep and less than one day's wages.
    let budget = RegionalIndustry::day_budget(&account, 0).unwrap();
    account
        .expense(
            LedgerCategory::Survey,
            budget - upkeep - wage / 2,
            "OPS1 test",
        )
        .unwrap();
    let before = runtime.warehouse()[&id].clone();
    let report = runtime.advance_day(&mut region, &mut account).unwrap();
    let day = &report.factories[&id];
    assert_eq!(day.idle, Some(IdleReason::Funds));
    assert_eq!(day.status, FactoryStatus::Stopped);
    assert!(!day.wages_paid);
    assert_eq!(day.reasons().first(), Some(&FactoryReason::OperatingFunds));
    assert_eq!(report.economy.labor_cost, 0);
    assert_eq!(
        entries(&account, account.day(), LedgerCategory::Upkeep),
        vec![-(upkeep as i64)]
    );
    assert_eq!(before, runtime.warehouse()[&id]);
    // Silver returns: the factory runs again by itself.
    account
        .credit(LedgerCategory::Sale, 1_000_000, "OPS1 test capital")
        .unwrap();
    let mut resumed = false;
    for _ in 0..3 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(report.factories[&id].wages_paid);
        if report.produced.contains(&id) {
            resumed = true;
            break;
        }
    }
    assert!(resumed);
    // Without silver for the upkeep, only what is left is paid.
    let budget = RegionalIndustry::day_budget(&account, 0).unwrap();
    account
        .expense(LedgerCategory::Survey, budget - 7, "OPS1 test")
        .unwrap();
    runtime.advance_day(&mut region, &mut account).unwrap();
    assert_eq!(
        entries(&account, account.day(), LedgerCategory::Upkeep),
        vec![-7]
    );
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
}

#[test]
fn intake_choices_are_the_nearest_sources_that_cover_the_withdrawal() {
    let mut region = surveyed();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let candidate = city_candidate(&region);
    let ratio = OperationSettings::bundled()
        .unwrap()
        .intake_default_flow_ratio;
    for (route, factor) in [
        (SodaRoute::Solvay, 0.1),
        (SodaRoute::Solvay, 1.0),
        (SodaRoute::Leblanc, 1.0),
    ] {
        let quote = runtime
            .quote_build_scaled(
                &region,
                candidate,
                route,
                SodaSettings::default(),
                FactorySize::Pilot,
                factor,
            )
            .unwrap();
        let withdrawal = quote.water_liters_per_day;
        let water: u64 = quote
            .feeds
            .iter()
            .filter(|f| f.material == Material::Water)
            .map(|f| f.daily_stock.water_mass().0.div_ceil(1_000_000_000) as u64)
            .sum();
        assert_eq!(withdrawal, water);
        let options = &quote.intakes;
        assert!(!options.is_empty() && options.len() <= 5);
        // Nearest first; every source covers the day's water.
        for pair in options.windows(2) {
            assert!(pair[0].distance_km <= pair[1].distance_km);
        }
        for o in options {
            assert!(o.flow_liters_per_day >= withdrawal);
        }
        // Default: the nearest with ten times the withdrawal, else the
        // largest flow.
        let expected = options
            .iter()
            .position(|o| o.flow_liters_per_day >= withdrawal * ratio)
            .unwrap_or_else(|| {
                (0..options.len())
                    .max_by_key(|&i| (options[i].flow_liters_per_day, std::cmp::Reverse(i)))
                    .unwrap()
            });
        assert_eq!(quote.intake, Some(expected));
        // The chosen intake is the source of every water port.
        let chosen = &options[expected];
        for feed in quote.feeds.iter().filter(|f| f.material == Material::Water) {
            assert_eq!(feed.source.node, chosen.node);
            assert_eq!(feed.route.request.from, chosen.node);
        }
        // Every choice can be quoted; an unknown node is refused.
        for o in options {
            let q = runtime
                .quote_build_intake(
                    &region,
                    candidate,
                    route,
                    SodaSettings::default(),
                    FactorySize::Pilot,
                    factor,
                    Some(o.node),
                )
                .unwrap();
            assert_eq!(q.intakes[q.intake.unwrap()].node, o.node);
            assert_eq!(q.construction_silver, quote.construction_silver);
        }
        assert!(
            runtime
                .quote_build_intake(
                    &region,
                    candidate,
                    route,
                    SodaSettings::default(),
                    FactorySize::Pilot,
                    factor,
                    Some(NodeId(1)),
                )
                .is_err()
        );
    }
    // Region 1: the city stands on its small river (13,808 L/day). Only fresh
    // water is a choice: the salt lake is not one.
    let quote = runtime
        .quote_build_scaled(
            &region,
            candidate,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    assert_eq!(quote.intakes[0].distance_km, 0.0);
    assert_eq!(quote.intakes[0].flow_liters_per_day, 13_808);
    let fresh = OperationSettings::bundled()
        .unwrap()
        .fresh_water_max_dissolved_mg_per_kg;
    assert_eq!(fresh, 1000);
    assert!(
        quote
            .intakes
            .iter()
            .all(|o| o.kind == WaterSourceKind::River)
    );
    assert!(quote.intakes.iter().all(|o| o.dissolved_mg_per_kg <= fresh));
}

#[test]
fn the_default_rule_on_made_up_choices() {
    let option = |flow: u64| IntakeOption {
        node: NodeId(0),
        position: chemifacta_world::Position { x_m: 0, z_m: 0 },
        kind: WaterSourceKind::River,
        water_node: 0,
        flow_liters_per_day: flow,
        dissolved_mg_per_kg: 0,
        distance_km: 0.0,
        transport_silver_per_day: 0,
        transport_days: 1,
    };
    let list = |flows: &[u64]| flows.iter().map(|&f| option(f)).collect::<Vec<_>>();
    assert_eq!(default_intake(&[], 10, 10), None);
    // The nearest with ten times the withdrawal.
    assert_eq!(default_intake(&list(&[50, 100, 200]), 10, 10), Some(1));
    // None has ten times: the largest flow.
    assert_eq!(default_intake(&list(&[99, 30]), 10, 10), Some(0));
    // Equal largest flows: the nearest of them.
    assert_eq!(default_intake(&list(&[20, 30, 30]), 10, 10), Some(1));
    assert_eq!(default_intake(&list(&[20, 40]), 10, 10), Some(1));
}

/// The M13 node of every choice loses exactly the day's water withdrawal
/// when the factory buys its first lots (before the river refills it); the
/// other first-day withdrawals (the brine from the lake) are the same for
/// every choice.
#[test]
fn the_chosen_intake_is_where_the_water_is_withdrawn() {
    let (region, runtime, _, _) = game(SodaRoute::Solvay, 1.0, None);
    let candidate = city_candidate(&region);
    let quote = runtime
        .quote_build_scaled(
            &region,
            candidate,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    let mut kinds = std::collections::BTreeSet::new();
    let mut others = None;
    for option in &quote.intakes {
        let (mut region, mut runtime, mut account, id) =
            game(SodaRoute::Solvay, 1.0, Some(option.node));
        assert_eq!(
            runtime.factory_intake(id).unwrap(),
            Some((option.node, option.kind, option.water_node))
        );
        let water = |r: &RegionalIndustry| -> Vec<(u32, u128)> {
            r.environment()
                .water_nodes()
                .values()
                .map(|n| (n.id, n.stock.water_mass().0))
                .collect()
        };
        let exported = |r: &RegionalIndustry| r.environment().ledger().water_exports.water_mass().0;
        let before = water(&runtime);
        let exported_before = exported(&runtime);
        let mut budget = RegionalIndustry::day_budget(&account, 0).unwrap();
        let mut stage = runtime
            .begin_stage(&mut region, &account, 0, &mut [], &mut budget)
            .unwrap();
        let after = water(&runtime);
        let mut changed: std::collections::BTreeMap<u32, u128> = before
            .iter()
            .zip(&after)
            .filter(|(a, b)| a != b)
            .map(|(a, b)| (a.0, a.1 - b.1))
            .collect();
        let liters = u128::from(quote.water_liters_per_day)
            * 1_000_000_000
            * (1 + u128::from(quote.settings.brine_purification.is_some()));
        let total: u128 = changed.values().sum();
        assert_eq!(exported(&runtime) - exported_before, total);
        let at_intake = changed.get_mut(&option.water_node).expect("intake node");
        assert!(*at_intake >= liters, "{option:?}");
        *at_intake -= liters;
        changed.retain(|_, w| *w > 0);
        // What remains (the lake's brine) is the same whatever the intake.
        match &others {
            None => others = Some(changed),
            Some(o) => assert_eq!(o, &changed, "{option:?}"),
        }
        // The day completes and every gram is accounted for.
        runtime.stage_environment(&mut stage).unwrap();
        let staged = runtime.finish_stage(&mut region, stage).unwrap();
        RegionalIndustry::book_days(
            &mut account,
            &[(chemifacta_economy::LedgerRegion::HOME, &staged)],
        )
        .unwrap();
        for _ in 0..3 {
            runtime.advance_day(&mut region, &mut account).unwrap();
            assert!(runtime.conservation_audit(&region).unwrap().balanced);
        }
        assert!(runtime.factories()[&id].produced_days > 0);
        kinds.insert(option.kind);
    }
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        vec![WaterSourceKind::River]
    );
    assert!(quote.intakes.len() > 1);
}

#[test]
fn reasons_follow_the_day_report() {
    let (mut region, mut runtime, mut account, id) = game(SodaRoute::Solvay, 1.0, None);
    // Drain the intake reach: today's water is refused by the environment.
    let (_, _, node) = runtime.factory_intake(id).unwrap().unwrap();
    let p = runtime.environment().water_nodes()[&node].position;
    let position = chemifacta_world::Position {
        x_m: u32::try_from(p.x_m).unwrap(),
        z_m: u32::try_from(p.z_m).unwrap(),
    };
    let liters = runtime.environment().water_nodes()[&node]
        .stock
        .water_mass()
        .0
        / 1_000_000_000;
    runtime
        .extract_surface_water(
            &mut region,
            position,
            chemifacta_world::WaterLiters(u64::try_from(liters).unwrap()),
        )
        .unwrap();
    let report = runtime.advance_day(&mut region, &mut account).unwrap();
    let day = &report.factories[&id];
    assert_eq!(day.idle, Some(IdleReason::Feeds));
    let reasons = day.reasons();
    assert!(reasons.contains(&FactoryReason::Water {
        material: Material::Water
    }));
    // One line per material and cause; lots still on their way carry the
    // freight's arrival day, lots delivered by the end of today give no line.
    for feed in &day.feeds {
        let still_travelling = feed.arrival_day.is_some();
        if matches!(
            feed.replenishment,
            Replenishment::InTransit | Replenishment::Procured
        ) {
            let line = FactoryReason::InTransit {
                material: feed.material,
                arrival_day: feed.arrival_day,
            };
            assert_eq!(reasons.contains(&line), still_travelling && !feed.ready);
            if let Some(arrival) = feed.arrival_day {
                assert!(arrival >= report.day);
            }
        }
    }
    for (i, reason) in reasons.iter().enumerate() {
        assert!(!reasons[i + 1..].contains(reason));
    }
    // The codes are what a save keeps.
    let json = serde_json::to_string(&reasons).unwrap();
    let back: Vec<FactoryReason> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, reasons);
    assert!(json.contains(r#""kind":"water""#));
    // A running day has no reasons.
    for _ in 0..3 {
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    let report = runtime.advance_day(&mut region, &mut account).unwrap();
    assert!(report.produced.contains(&id));
    assert!(report.factories[&id].reasons().is_empty());
}

#[test]
fn operation_rules_are_deterministic_and_survive_save_and_load() {
    let run = |reload: bool| {
        let (mut region, mut runtime, mut account, id) = game(SodaRoute::Leblanc, 0.25, None);
        let mut days = Vec::new();
        for step in 0..14 {
            if step == 3 {
                runtime.pause(id).unwrap();
            }
            if step == 6 {
                runtime.resume(id).unwrap();
            }
            if reload && step % 4 == 2 {
                region = Region::load_json(&region.save_json().unwrap()).unwrap();
                runtime =
                    RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
                account = serde_json::from_slice(&serde_json::to_vec(&account).unwrap()).unwrap();
            }
            days.push(
                runtime
                    .advance_day(&mut region, &mut account)
                    .unwrap()
                    .factories,
            );
        }
        (
            runtime.save_json().unwrap(),
            region.save_json().unwrap(),
            serde_json::to_vec(&account).unwrap(),
            days,
        )
    };
    let first = run(false);
    assert_eq!(first, run(false));
    assert_eq!(first, run(true));
}

fn unpack(packed: &[u8]) -> Vec<u8> {
    assert_eq!(&packed[..6], b"PF1LZ1");
    let size = usize::try_from(u64::from_le_bytes(packed[6..14].try_into().unwrap())).unwrap();
    let mut result = Vec::with_capacity(size);
    let mut cursor = 14;
    while cursor < packed.len() {
        let tag = packed[cursor];
        cursor += 1;
        if tag < 128 {
            let count = usize::from(tag) + 1;
            result.extend_from_slice(&packed[cursor..cursor + count]);
            cursor += count;
        } else {
            let count = usize::from(tag & 127) + 3;
            let offset =
                u32::from_le_bytes(packed[cursor..cursor + 4].try_into().unwrap()) as usize;
            cursor += 4;
            for _ in 0..count {
                result.push(result[result.len() - offset]);
            }
        }
    }
    assert_eq!(result.len(), size);
    result
}

/// Saves keep the water source their factories were built with: a save from
/// before OPS1 (the BAL2 PERF1 fixture) keeps its intake, and so does a save
/// whose intake is not today's default (no intake is chosen again on load).
#[test]
fn saves_keep_the_intake_they_were_built_with() {
    let world = Region::load_json(&unpack(include_bytes!(
        "../fixtures/perf1/world-1.json.pf1"
    )))
    .unwrap();
    let mut runtime = RegionalIndustry::load_json(
        &unpack(include_bytes!("../fixtures/perf1/runtime-1.json.pf1")),
        &world,
    )
    .unwrap();
    let id = *runtime.factories().keys().next().unwrap();
    let saved_source = runtime.factories()[&id]
        .feeds
        .iter()
        .find(|f| f.material == Material::Water)
        .unwrap()
        .source
        .node;
    let (node, kind, water_node) = runtime.factory_intake(id).unwrap().unwrap();
    assert_eq!((node, kind), (saved_source, WaterSourceKind::River));
    let position = runtime.logistics().network().nodes()[&node].position;
    assert_eq!(
        runtime
            .environment()
            .world_grid()
            .unwrap()
            .water_node_at(position),
        Some(water_node)
    );
    // It still draws from there.
    let mut region = world.clone();
    let mut account = Economy::new(1).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "OPS1 test capital")
        .unwrap();
    while account.day() <= runtime.day() {
        account.advance_day(0).unwrap();
    }
    let report = runtime.advance_day(&mut region, &mut account).unwrap();
    assert!(report.produced.contains(&id));
    assert!(runtime.conservation_audit(&region).unwrap().balanced);

    // A factory on the lake shore drawing from a river that is not the
    // default intake keeps that river after a save.
    let mut region = surveyed();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    // T1b.1: the lake shore's factory site (1 m above the water).
    let shore = *topology.shore_sites.values().next().unwrap();
    let quote = runtime
        .quote_build_scaled(
            &region,
            shore,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    let other = quote
        .intakes
        .iter()
        .enumerate()
        .find(|(i, o)| Some(*i) != quote.intake && o.kind == WaterSourceKind::River)
        .map(|(_, o)| o.clone())
        .unwrap();
    let mut runtime = runtime;
    let mut account = Economy::new(99).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "OPS1 test capital")
        .unwrap();
    let id = runtime
        .build_intake_in(
            &mut region,
            shore,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
            Some(other.node),
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    let restored = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
    assert_eq!(restored, runtime);
    assert_eq!(
        restored.factory_intake(id).unwrap(),
        Some((other.node, WaterSourceKind::River, other.water_node))
    );
}

/// BAL7b B1: at scale 1.0 Solvay in the city, the local river (~3.8x withdrawal)
/// now satisfies the provisional 2x seasonal-minimum margin, avoiding the old
/// 10x fallback jump to an 11.25 km distant stream.
#[test]
fn b1_city_solvay_full_pilot_defaults_to_nearest_adequate_river() {
    let mut region = surveyed();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let city = city_candidate(&region);
    let quote = runtime
        .quote_build_scaled(
            &region,
            city,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    let idx = quote.intake.unwrap();
    let chosen = &quote.intakes[idx];
    assert!(
        chosen.distance_km < 1.0,
        "expected nearest river (< 1 km), got {} km ({:?})",
        chosen.distance_km,
        chosen
    );
    assert!(chosen.flow_ratio(quote.water_liters_per_day) >= 2.0);
}
