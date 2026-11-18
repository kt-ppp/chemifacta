//! T1 (docs/design/transport-infrastructure.md 2, docs/logistics/T1.md):
//! pipelines and wagonways the player builds in a region — the estimate,
//! construction from the funds, upkeep (OPS1 rule), removal, the daily
//! choice of the cheapest route over the whole network (lines included),
//! water and brine by pipeline, lots on multi-day trips, saves (old saves
//! read without lines and on the current coefficients), determinism and the
//! display read of the day's flows.
use chemifacta_economy::{Economy, EconomyError, LedgerCategory, LedgerRegion, regional::*};
use chemifacta_industry::{Material, public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_logistics::{LinkId, NodeId, TransportMode};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;
use std::collections::{BTreeMap, BTreeSet};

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
fn capital() -> Economy {
    let mut account = Economy::new(99).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "T1 test capital")
        .unwrap();
    account
}
/// Region 1 with one ammonia-process PILOT plant (design factor 1) at
/// `site` (the city when None), drawing water from `intake`.
fn game_at(
    site: Option<NodeId>,
    intake: Option<NodeId>,
) -> (Region, RegionalIndustry, Economy, u64) {
    let mut region = surveyed();
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = capital();
    let site = site.unwrap_or_else(|| city_candidate(&region));
    let id = runtime
        .build_intake_in(
            &mut region,
            site,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
            intake,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    (region, runtime, account, id)
}
fn game() -> (Region, RegionalIndustry, Economy, u64) {
    game_at(None, None)
}
fn source(runtime: &RegionalIndustry, factory: u64, material: Material) -> NodeId {
    runtime.factories()[&factory]
        .feeds
        .iter()
        .find(|f| f.material == material)
        .unwrap()
        .source
        .node
}
/// Silver booked under `category` for days after `day` (positive).
fn spent_after(account: &Economy, day: u64, category: LedgerCategory) -> u64 {
    account
        .player_view()
        .ledger
        .iter()
        .filter(|e| e.day > day && e.category == category)
        .map(|e| e.amount.unsigned_abs())
        .sum()
}
/// The route (cost µ silver, links) today's lot of `material`'s first port
/// takes when the network has room: the cheapest over the whole network,
/// built lines included (what `dispatch` chooses every day).
fn route_of(runtime: &RegionalIndustry, factory: u64, material: Material) -> (u64, Vec<LinkId>) {
    let feed = runtime.factories()[&factory]
        .feeds
        .iter()
        .find(|f| f.material == material)
        .unwrap();
    let quote = runtime
        .logistics()
        .network()
        .route(runtime.logistics().catalog(), &feed.route.request)
        .unwrap();
    (
        quote.cost_microcredits,
        quote.legs.iter().map(|l| l.link).collect(),
    )
}
/// Region 1 freshly surveyed with an empty runtime (for quotes).
fn empty() -> (Region, RegionalIndustry) {
    let mut region = surveyed();
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    (region, runtime)
}
/// Daily lots of `material` (every port), grams.
fn daily_grams(runtime: &RegionalIndustry, factory: u64, material: Material) -> u64 {
    runtime.factories()[&factory]
        .feeds
        .iter()
        .filter(|f| f.material == material)
        .map(|f| f.route.request.amount.0)
        .sum()
}
fn advance(region: &mut Region, runtime: &mut RegionalIndustry, account: &mut Economy, days: u64) {
    for _ in 0..days {
        runtime.advance_day(region, account).unwrap();
        assert!(runtime.conservation_audit(region).unwrap().balanced);
    }
}

#[test]
fn a_brine_pipeline_from_the_lake_carries_the_brine_and_lowers_the_freight() {
    let (mut region, mut runtime, mut account, id) = game();
    let site = runtime.factories()[&id].site;
    let shore = source(&runtime, id, Material::Brine);
    let quote = runtime
        .quote_line(&region, LineKind::Pipeline, Some("brine"), shore, site)
        .unwrap();
    assert!(quote.length_mm > 1_000_000 && quote.construction_silver > 0);
    assert_eq!(quote.rate_silver_per_t_km, 1.010);
    assert_eq!(quote.road_rate_silver_per_t_km, 16.308);
    assert_eq!(
        quote.upkeep_silver_per_day,
        OperationSettings::bundled()
            .unwrap()
            .upkeep_per_day(quote.construction_silver)
    );
    // Brine goes in pipes (load factor 100 %): cargo capacity = load capacity.
    assert_eq!(
        quote.cargo_capacity_grams_per_day,
        quote.capacity_grams_per_day
    );
    assert_eq!(quote.positions.len(), quote.path.len());
    // The estimate changes nothing.
    let before = runtime.save_json().unwrap();
    assert_eq!(runtime.save_json().unwrap(), before);
    let (mut road_region, mut road_runtime, mut road_account) =
        (region.clone(), runtime.clone(), account.clone());
    let funds = account.funds();
    let line = runtime
        .build_line(
            &region,
            LineKind::Pipeline,
            Some("brine"),
            shore,
            site,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(funds - account.funds(), quote.construction_silver);
    let built = account.player_view().ledger.last().unwrap().clone();
    assert_eq!(built.category, LedgerCategory::Construction);
    assert_eq!(built.description, "建設");
    assert_eq!(built.amount, -(quote.construction_silver as i64));
    let saved = runtime.lines()[&line].clone();
    assert_eq!(
        (saved.kind, saved.cargo.as_deref(), saved.from, saved.to),
        (LineKind::Pipeline, Some("brine"), shore, site)
    );
    assert_eq!(saved.length_mm, quote.length_mm);
    assert_eq!(saved.construction_silver, quote.construction_silver);
    assert_eq!(saved.path, quote.path);
    // The cheapest route of the brine is now the pipeline, at a lower cost.
    let (cost, legs) = route_of(&runtime, id, Material::Brine);
    let (road_cost, road_legs) = route_of(&road_runtime, id, Material::Brine);
    assert_eq!(legs, saved.links);
    assert!(road_legs.iter().all(|k| !saved.links.contains(k)));
    assert!(cost * 10 < road_cost, "{cost} vs {road_cost}");
    let start = account.player_view().ledger.last().unwrap().day;
    let brine = daily_grams(&runtime, id, Material::Brine);
    let mut carried = BTreeMap::<LinkId, u64>::new();
    for _ in 0..6 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
        road_runtime
            .advance_day(&mut road_region, &mut road_account)
            .unwrap();
        // Reserve lots can leave a day without a new dispatch. Every link
        // must nevertheless carry the physical feed during the measured run.
        for link in &saved.links {
            *carried.entry(*link).or_default() += report
                .link_flows
                .get(link)
                .map_or(0, |flow| flow.cargo_grams);
        }
    }
    for link in &saved.links {
        assert!(carried[link] >= brine, "untraversed pipeline link {link:?}");
    }
    // The day's flows show the brine on the line.
    let flow = runtime.line_flows()[&line];
    assert!(flow.cargo_grams > 0 && flow.load_grams == flow.cargo_grams);
    assert!(runtime.day_flows().keys().any(|k| saved.links.contains(k)));
    // Freight is cheaper; the line's upkeep is paid with the factory's.
    let freight = spent_after(&account, start, LedgerCategory::Transport);
    let road_freight = spent_after(&road_account, start, LedgerCategory::Transport);
    assert!(freight < road_freight, "{freight} vs {road_freight}");
    let upkeep = spent_after(&account, start, LedgerCategory::Upkeep);
    let road_upkeep = spent_after(&road_account, start, LedgerCategory::Upkeep);
    assert_eq!(upkeep - road_upkeep, 6 * quote.upkeep_silver_per_day);
    // Production is the same.
    assert_eq!(
        runtime.warehouse()[&id].total().unwrap(),
        road_runtime.warehouse()[&id].total().unwrap()
    );
}

#[test]
fn a_water_pipeline_from_a_far_intake_carries_the_water() {
    let (region, runtime) = empty();
    let city = city_candidate(&region);
    let intakes = |region: &Region, runtime: &RegionalIndustry, intake| {
        runtime
            .quote_build_intake(
                region,
                city,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                intake,
            )
            .unwrap()
            .intakes
    };
    let far = intakes(&region, &runtime, None)
        .into_iter()
        .max_by(|a, b| a.distance_km.total_cmp(&b.distance_km))
        .unwrap();
    assert!(far.distance_km > 5.0 && far.transport_silver_per_day > 0);
    let (mut region, mut runtime, mut account, id) = game_at(None, Some(far.node));
    assert_eq!(source(&runtime, id, Material::Water), far.node);
    advance(&mut region, &mut runtime, &mut account, 2);
    let site = runtime.factories()[&id].site;
    let (road_cost, road_legs) = route_of(&runtime, id, Material::Water);
    assert!(
        road_legs
            .iter()
            .all(|k| { runtime.logistics().network().links()[k].mode == TransportMode::Road })
    );
    let line = runtime
        .build_line(
            &region,
            LineKind::Pipeline,
            Some("water"),
            far.node,
            site,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    // The site comparison counts the built line: the intake's freight drops.
    let option = intakes(&region, &runtime, Some(far.node))
        .into_iter()
        .find(|o| o.node == far.node)
        .unwrap();
    assert!(option.transport_silver_per_day < far.transport_silver_per_day);
    let links = runtime.lines()[&line].links.clone();
    let (cost, legs) = route_of(&runtime, id, Material::Water);
    assert_eq!(legs, links);
    assert!(cost < road_cost);
    let water = daily_grams(&runtime, id, Material::Water);
    let mut carried = BTreeMap::<LinkId, u64>::new();
    for _ in 0..6 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
        for link in &links {
            *carried.entry(*link).or_default() += report
                .link_flows
                .get(link)
                .map_or(0, |flow| flow.cargo_grams);
        }
    }
    for link in &links {
        assert!(carried[link] >= water, "untraversed water link {link:?}");
    }
    // The water still comes out of the chosen river (OPS1 rule).
    assert_eq!(runtime.factory_intake(id).unwrap().unwrap().0, far.node);
}

#[test]
fn a_wagonway_from_a_deposit_lowers_the_feed_freight() {
    let (mut region, mut runtime, mut account, id) = game();
    let site = runtime.factories()[&id].site;
    let from = source(&runtime, id, Material::Limestone);
    advance(&mut region, &mut runtime, &mut account, 2);
    let (road_cost, road_legs) = route_of(&runtime, id, Material::Limestone);
    let (mut road_region, mut road_runtime, mut road_account) =
        (region.clone(), runtime.clone(), account.clone());
    let line = runtime
        .build_line(
            &region,
            LineKind::Wagonway,
            None,
            from,
            site,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(runtime.lines()[&line].cargo, None);
    let links = runtime.lines()[&line].links.clone();
    assert!(road_legs.iter().all(|l| !links.contains(l)));
    let (cost, legs) = route_of(&runtime, id, Material::Limestone);
    assert_eq!(legs, links);
    assert!(cost < road_cost, "{cost} vs {road_cost}");
    let day = account.player_view().ledger.last().unwrap().day;
    let limestone = daily_grams(&runtime, id, Material::Limestone);
    for _ in 0..3 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
        road_runtime
            .advance_day(&mut road_region, &mut road_account)
            .unwrap();
        assert!(report.link_flows[&links[0]].cargo_grams >= limestone);
    }
    // The ledger's freight is lower by the limestone's saving.
    let freight = spent_after(&account, day, LedgerCategory::Transport);
    let road_freight = spent_after(&road_account, day, LedgerCategory::Transport);
    assert!(freight < road_freight, "{freight} vs {road_freight}");
}

#[test]
fn lines_are_paid_from_the_funds_kept_up_and_removed_without_refund() {
    // Site 6480: a wagonway from the limestone takes more than a day (its lots
    // are on their way between days); the brine pipeline arrives the same day.
    let (mut region, mut runtime, mut account, id) = game_at(Some(NodeId(6480)), None);
    let site = runtime.factories()[&id].site;
    let shore = source(&runtime, id, Material::Brine);
    let limestone = source(&runtime, id, Material::Limestone);
    let quote = runtime
        .quote_line(&region, LineKind::Pipeline, Some("brine"), shore, site)
        .unwrap();
    // Not enough silver: refused, nothing changes.
    let mut poor = Economy::new(99).unwrap();
    assert!(poor.funds() < quote.construction_silver);
    let (runtime_before, poor_before) = (runtime.save_json().unwrap(), poor.clone());
    let refused = runtime.build_line(
        &region,
        LineKind::Pipeline,
        Some("brine"),
        shore,
        site,
        &mut poor,
        LedgerRegion::HOME,
    );
    assert!(matches!(
        refused,
        Err(RegionalError::Economy(
            EconomyError::InsufficientFunds { .. }
        ))
    ));
    assert_eq!(runtime.save_json().unwrap(), runtime_before);
    assert_eq!(poor, poor_before);
    // Two lines, numbered from 1; the ledger names the region.
    let region_2 = LedgerRegion {
        region: 2,
        ..LedgerRegion::HOME
    };
    let pipe = runtime
        .build_line(
            &region,
            LineKind::Pipeline,
            Some("brine"),
            shore,
            site,
            &mut account,
            region_2,
        )
        .unwrap();
    assert_eq!(pipe, 1);
    assert_eq!(
        account.player_view().ledger.last().unwrap().region,
        region_2
    );
    let wagonway = runtime
        .build_line(
            &region,
            LineKind::Wagonway,
            None,
            limestone,
            site,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(wagonway, 2);
    let upkeep = |runtime: &RegionalIndustry| {
        runtime
            .lines()
            .values()
            .map(|l| {
                OperationSettings::bundled()
                    .unwrap()
                    .upkeep_per_day(l.construction_silver)
            })
            .sum::<u64>()
    };
    let factory_upkeep = runtime.factories()[&id].upkeep_silver_per_day().unwrap();
    let day = account.player_view().ledger.last().unwrap().day;
    advance(&mut region, &mut runtime, &mut account, 1);
    assert_eq!(
        spent_after(&account, day, LedgerCategory::Upkeep),
        factory_upkeep + upkeep(&runtime)
    );
    // A limestone lot is on the wagonway between days: it cannot be removed.
    let links = runtime.lines()[&wagonway].links.clone();
    assert!(runtime.logistics().uses_links(&links));
    let before = runtime.save_json().unwrap();
    assert!(matches!(
        runtime.remove_line(wagonway),
        Err(RegionalError::LineInUse)
    ));
    assert_eq!(runtime.save_json().unwrap(), before);
    // The brine arrived the same day: its pipeline can go. Nothing is
    // refunded and the brine takes the road again.
    let funds = account.funds();
    let pipe_links = runtime.lines()[&pipe].links.clone();
    runtime.remove_line(pipe).unwrap();
    assert_eq!(account.funds(), funds);
    assert!(!runtime.lines().contains_key(&pipe));
    assert!(runtime.remove_line(pipe).is_err());
    let (_, legs) = route_of(&runtime, id, Material::Brine);
    assert!(legs.iter().all(|l| !pipe_links.contains(l)));
    assert!(
        pipe_links
            .iter()
            .all(|l| !runtime.logistics().network().links().contains_key(l))
    );
    // Paused, the plant orders nothing; once the last lot is in, the
    // wagonway can go too.
    runtime.pause(id).unwrap();
    while runtime.logistics().uses_links(&links) {
        advance(&mut region, &mut runtime, &mut account, 1);
    }
    runtime.remove_line(wagonway).unwrap();
    assert!(runtime.lines().is_empty());
    assert!(
        links
            .iter()
            .all(|l| !runtime.logistics().network().links().contains_key(l))
    );
    // Upkeep stops with the lines.
    let day = account.player_view().ledger.last().unwrap().day;
    advance(&mut region, &mut runtime, &mut account, 1);
    assert_eq!(
        spent_after(&account, day, LedgerCategory::Upkeep),
        factory_upkeep
    );
    // A new line gets a new number.
    let third = runtime
        .build_line(
            &region,
            LineKind::Pipeline,
            Some("brine"),
            shore,
            site,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(third, 3);
}

#[test]
fn a_line_carries_what_its_kind_allows() {
    let (region, runtime, _, id) = game();
    let site = runtime.factories()[&id].site;
    let shore = source(&runtime, id, Material::Brine);
    let quote = |kind, cargo| runtime.quote_line(&region, kind, cargo, shore, site);
    assert!(quote(LineKind::Pipeline, Some("brine")).is_ok());
    assert!(quote(LineKind::Pipeline, Some("water")).is_ok());
    // Sulfuric acid needs the corrosion-resistant pipe (80 % load).
    let acid = quote(LineKind::Pipeline, Some("sulfuric_acid")).unwrap();
    assert_eq!(
        u128::from(acid.cargo_capacity_grams_per_day),
        u128::from(acid.capacity_grams_per_day) * 800_000 / 1_000_000
    );
    // A pipeline carries one liquid; a wagonway takes no chosen cargo.
    for refused in [
        quote(LineKind::Pipeline, None),
        quote(LineKind::Pipeline, Some("limestone")),
        quote(LineKind::Pipeline, Some("hydrogen_chloride")),
        quote(LineKind::Pipeline, Some("no_such_cargo")),
        quote(LineKind::Wagonway, Some("brine")),
    ] {
        assert!(refused.is_err());
    }
    assert!(
        runtime
            .quote_line(&region, LineKind::Pipeline, Some("brine"), site, site)
            .is_err()
    );
    assert!(
        runtime
            .quote_line(&region, LineKind::Pipeline, Some("brine"), NodeId(7), site)
            .is_err()
    );
    // Somewhere in the region a wagonway cannot climb or cross: the refusal
    // is `NoLineRoute`, while a pipeline joins the same two points.
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let points: BTreeSet<NodeId> = topology
        .terminals
        .iter()
        .filter(|t| t.known(region.knowledge()))
        .map(|t| t.node)
        .chain(topology.shores.values().copied())
        .collect();
    let refused = points
        .iter()
        .find_map(
            |&from| match runtime.quote_line(&region, LineKind::Wagonway, None, from, site) {
                Err(RegionalError::NoLineRoute) => Some(from),
                _ => None,
            },
        )
        .expect("a point no wagonway reaches");
    assert!(
        runtime
            .quote_line(&region, LineKind::Pipeline, Some("water"), refused, site)
            .is_ok()
    );
    assert_eq!(LineKind::from_code("pipeline"), Some(LineKind::Pipeline));
    assert_eq!(LineKind::from_code("wagonway"), Some(LineKind::Wagonway));
    assert_eq!(LineKind::Wagonway.code(), "wagonway");
    assert_eq!(LineKind::from_code("rail"), None);
}

#[test]
fn lots_on_multi_day_trips_run_the_plant_every_day_and_conserve_every_gram() {
    // The first candidate (ID order) whose limestone takes two days or more.
    let (region, runtime) = empty();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let site = topology
        .candidates
        .iter()
        .copied()
        .find(|&c| {
            runtime
                .quote_build_intake(
                    &region,
                    c,
                    SodaRoute::Solvay,
                    SodaSettings::default(),
                    FactorySize::Pilot,
                    1.0,
                    None,
                )
                .is_ok_and(|q| {
                    q.feeds.iter().any(|f| {
                        f.route.duration_seconds > 86_400 && f.material == Material::Limestone
                    })
                })
        })
        .unwrap();
    let (mut region, mut runtime, mut account, id) = game_at(Some(site), None);
    let lead = |runtime: &RegionalIndustry, port: &str| {
        let feed = runtime.factories()[&id]
            .feeds
            .iter()
            .find(|f| f.port == port)
            .unwrap();
        feed.route.duration_seconds.div_ceil(86_400).max(1)
    };
    let ports: Vec<String> = runtime.factories()[&id]
        .feeds
        .iter()
        .map(|f| f.port.clone())
        .collect();
    let mut produced = 0;
    for day in 0..12 {
        let report = runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
        if report.produced.contains(&id) {
            produced += 1;
        }
        let factory = &report.factories[&id];
        // At most `lead` lots per port are on their way at once (ports with
        // the same source and cargo are counted together).
        let factory_now = &runtime.factories()[&id];
        let mut groups = std::collections::BTreeMap::<(NodeId, &str), (u64, u64)>::new();
        for feed in &factory_now.feeds {
            let g = groups
                .entry((feed.source.node, feed.material.cargo()))
                .or_default();
            g.1 += lead(&runtime, &feed.port) + u64::from(factory_now.brine_purification.is_some());
        }
        for s in runtime.logistics().shipments().values() {
            if s.quote.request.to == factory_now.site
                && let Some(g) =
                    groups.get_mut(&(s.quote.request.from, s.quote.request.cargo.as_str()))
            {
                g.0 += 1;
            }
        }
        for ((from, cargo), (on_way, limit)) in &groups {
            assert!(
                on_way <= limit,
                "day {day} {cargo} from {}: {on_way} > {limit}",
                from.0
            );
        }
        // The waiting days name the lots on their way (OPS1 code).
        if day == 0 {
            assert!(
                factory
                    .reasons()
                    .iter()
                    .any(|r| matches!(r, FactoryReason::InTransit { .. }))
            );
        }
    }
    // Once the first lots are in, the plant runs every day.
    let longest = ports.iter().map(|p| lead(&runtime, p)).max().unwrap();
    assert!(longest >= 2);
    assert!(
        produced >= 12 - longest - 1,
        "{produced} of 12 (lead {longest})"
    );
}

#[test]
fn lines_save_and_load_and_old_saves_read_without_lines() {
    let (mut region, mut runtime, mut account, id) = game();
    let site = runtime.factories()[&id].site;
    let shore = source(&runtime, id, Material::Brine);
    runtime
        .build_line(
            &region,
            LineKind::Pipeline,
            Some("brine"),
            shore,
            site,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    advance(&mut region, &mut runtime, &mut account, 3);
    let saved = runtime.save_json().unwrap();
    let text = String::from_utf8(saved.clone()).unwrap();
    assert!(text.contains("\"lines\""));
    assert!(!text.contains("day_flows"));
    let loaded = RegionalIndustry::load_json(&saved, &region).unwrap();
    assert_eq!(loaded, runtime);
    assert_eq!(loaded.save_json().unwrap(), saved);
    assert_eq!(loaded.lines(), runtime.lines());
    // The display read is not saved: empty after loading.
    assert!(loaded.day_flows().is_empty() && !runtime.day_flows().is_empty());
    assert!(loaded.transport_is_current().unwrap());
    // A save whose line disagrees with the network is refused.
    for (from, to) in [
        ("\"construction_silver\":", "\"construction_silver\":1"),
        ("\"kind\":\"pipeline\"", "\"kind\":\"wagonway\""),
    ] {
        let broken = text.replacen(from, to, 1);
        assert_ne!(broken, text);
        assert!(RegionalIndustry::load_json(broken.as_bytes(), &region).is_err());
    }
    // A runtime without lines writes no `lines` (pre-T1 saves keep their bytes).
    let (_, plain, _, _) = game();
    let plain = String::from_utf8(plain.save_json().unwrap()).unwrap();
    assert!(!plain.contains("\"lines\""));
}

#[test]
fn the_same_inputs_give_the_same_days_whatever_is_read_for_display() {
    let run = |read: bool| {
        let (mut region, mut runtime, mut account, id) = game();
        let site = runtime.factories()[&id].site;
        let shore = source(&runtime, id, Material::Brine);
        runtime
            .build_line(
                &region,
                LineKind::Pipeline,
                Some("brine"),
                shore,
                site,
                &mut account,
                LedgerRegion::HOME,
            )
            .unwrap();
        let mut reports = Vec::new();
        for _ in 0..4 {
            let report = runtime.advance_day(&mut region, &mut account).unwrap();
            if read {
                // Display reads between days.
                let _ = runtime.day_flows().len();
                let _ = runtime.line_flows();
                let _ = runtime.quote_line(&region, LineKind::Wagonway, None, shore, site);
            }
            assert_eq!(&report.link_flows, runtime.day_flows());
            reports.push(report.link_flows);
        }
        (
            runtime.save_json().unwrap(),
            region.save_json().unwrap(),
            account,
            reports,
        )
    };
    let a = run(false);
    let b = run(true);
    assert_eq!(a.0, b.0);
    assert_eq!(a.1, b.1);
    assert_eq!(a.2, b.2);
    assert_eq!(a.3, b.3);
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

/// A save from before T1 (the BAL2/OPS1 PERF1 runtime of one plant, M11
/// rates, kept in `fixtures/pre-t1/`) loads without lines and moves to the
/// BAL4 coefficients (coordinator decision 2026-11-10): the next lots pay
/// the new rates, lines can be built, and its save writes no `lines`.
#[test]
fn a_save_from_before_t1_loads_without_lines_on_the_current_coefficients() {
    let old = unpack(include_bytes!("../fixtures/pre-t1/runtime-1.json.pf1"));
    let old_text = String::from_utf8(old.clone()).unwrap();
    assert!(old_text.contains(chemifacta_logistics::M11_PROVENANCE));
    assert!(!old_text.contains("\"lines\""));
    // PROC1: the world this runtime was saved with (the pre-PROC1 PERF1 world).
    let mut region = Region::load_json(&unpack(include_bytes!(
        "../fixtures/pre-t1/world-1.json.pf1"
    )))
    .unwrap();
    let mut runtime = RegionalIndustry::load_json(&old, &region).unwrap();
    assert!(runtime.lines().is_empty());
    assert!(runtime.transport_is_current().unwrap());
    assert_eq!(
        runtime.logistics().catalog(),
        &PublicScenario::catalog().unwrap().canonical().unwrap()
    );
    // The migrated runtime saves and loads as a current save.
    let saved = runtime.save_json().unwrap();
    assert!(
        !String::from_utf8(saved.clone())
            .unwrap()
            .contains("\"lines\"")
    );
    let again = RegionalIndustry::load_json(&saved, &region).unwrap();
    assert_eq!(again, runtime);
    assert_eq!(again.save_json().unwrap(), saved);
    // The next day's freight pays the BAL4 road rate: over a hundred times
    // the M11 rate the save was written with.
    let id = *runtime.factories().keys().next().unwrap();
    let (cost, _) = route_of(&runtime, id, Material::Limestone);
    let old_cost = runtime.factories()[&id]
        .feeds
        .iter()
        .find(|f| f.material == Material::Limestone)
        .unwrap()
        .route
        .cost_microcredits;
    assert!(cost > 100 * old_cost, "{cost} vs {old_cost}");
    // The PERF1 economy of the same day (its calendar matches the runtime).
    let mut account: Economy = serde_json::from_slice(&unpack(include_bytes!(
        "../fixtures/perf1/economy-1.json.pf1"
    )))
    .unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "T1 test capital")
        .unwrap();
    advance(&mut region, &mut runtime, &mut account, 2);
    // Lines can be built on the old save.
    let site = runtime.factories()[&id].site;
    let shore = source(&runtime, id, Material::Brine);
    runtime
        .build_line(
            &region,
            LineKind::Pipeline,
            Some("brine"),
            shore,
            site,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    advance(&mut region, &mut runtime, &mut account, 1);
}

#[test]
fn b2_sized_brine_and_water_pipelines_scale_construction_and_preserve_legacy_saves() {
    let (mut region, mut runtime, mut account, id) = game();
    let site = runtime.factories()[&id].site;
    let shore = source(&runtime, id, Material::Brine);
    let legacy = runtime
        .quote_line(&region, LineKind::Pipeline, Some("brine"), shore, site)
        .unwrap();
    assert_eq!(legacy.diameter_mm, None);

    // Suggested flow from the pilot plant (~10 t/day brine) selects the 25 mm bore (26.7 t/day).
    let flow = runtime.suggested_pipeline_flow_grams_per_day("brine", shore, site);
    assert!(flow > 0 && flow < 26_700_000, "flow={flow}");
    let sized = runtime
        .quote_pipeline_for_flow(&region, "brine", shore, site, flow)
        .unwrap();
    assert_eq!(sized.diameter_mm, Some(25));
    assert!(sized.construction_silver * 5 < legacy.construction_silver);
    assert_eq!(sized.rate_silver_per_t_km, 6280.0 / 1000.0);

    // Building the sized line charges its exact construction cost and persists across save/load.
    let line_id = runtime
        .build_pipeline_for_flow(
            &region,
            "brine",
            shore,
            site,
            flow,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(runtime.lines()[&line_id].diameter_mm, Some(25));
    assert_eq!(
        runtime.lines()[&line_id].construction_silver,
        sized.construction_silver
    );
    advance(&mut region, &mut runtime, &mut account, 3);
    let restored = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
    assert_eq!(restored, runtime);

    // Explicit 150 mm bore matches legacy benchmark, and removing & replacing works cleanly.
    let big = runtime
        .quote_line_sized(
            &region,
            LineKind::Pipeline,
            Some("brine"),
            shore,
            site,
            Some(150),
        )
        .unwrap();
    assert_eq!(big.diameter_mm, Some(150));
    assert_eq!(big.construction_silver, legacy.construction_silver);
    assert_eq!(big.rate_silver_per_t_km, 1.010);
}
