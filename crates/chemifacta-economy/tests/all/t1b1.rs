//! T1b.1 (docs/design/transport-infrastructure.md, 「T1b の後の決定」;
//! docs/logistics/T1b.md 11): a factory stands at least the freeboard of
//! `data/industry/sites.toml` (1 m, provisional) above the day's lake and
//! sea level. The location study's candidates obey it, the lake shore's
//! candidate moves to the nearest point that does (ties: the lower cell),
//! the intake stays at the water's edge, and a construction at a lower point
//! is refused with its own code without changing anything.
use chemifacta_economy::{Economy, LedgerCategory, LedgerRegion, regional::*};
use chemifacta_industry::{
    Material, SiteRules, public::PublicScenario, scenario::fully_surveyed_knowledge,
};
use chemifacta_logistics::{NodeId, TransportMode};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Cell, Region};

fn surveyed(seed: u64) -> Region {
    let mut region = Region::generate(seed).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    region
}
fn capital() -> Economy {
    let mut account = Economy::new(99).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "T1b.1 test capital")
        .unwrap();
    account
}
fn water_mm(region: &Region) -> u32 {
    let terrain = region.truth().terrain();
    terrain
        .lake_geometry(region.lake_water_projection())
        .unwrap()
        .surface_elevation_mm
        .max(terrain.sea_level_mm().unwrap_or(0))
}
fn elevation(region: &Region, topology: &PublicScenario, node: NodeId) -> u32 {
    let terrain = region.truth().terrain();
    let cell = terrain
        .cell_at(topology.network.nodes()[&node].position)
        .unwrap();
    terrain.elevation_mm(cell).unwrap()
}
fn node_cell(region: &Region, node: NodeId) -> Cell {
    let side = region.truth().terrain().side();
    Cell {
        x: node.0 % side,
        z: node.0 / side,
    }
}

#[test]
fn the_site_rules_are_a_provisional_one_metre() {
    let rules = SiteRules::bundled().unwrap();
    assert_eq!(rules.min_freeboard_mm, 1000);
    assert_eq!(rules.floor_mm(281_046), 282_046);
    let text = include_str!("../../../../data/industry/sites.toml");
    assert!(text.contains("classification = \"game_setting\""));
    assert!(SiteRules::from_toml(&text.replace("game_setting", "data")).is_err());
}

#[test]
fn every_candidate_stands_a_metre_above_the_water_and_the_shore_site_is_the_nearest() {
    // Region 1 of the standard seed (BAL4 4.1) and the BAL1 region.
    for seed in [8141, 0x4348454d] {
        let region = surveyed(seed);
        let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
        let floor = SiteRules::bundled().unwrap().floor_mm(water_mm(&region));
        assert!(!topology.candidates.is_empty());
        for &candidate in &topology.candidates {
            assert!(elevation(&region, &topology, candidate) >= floor, "{seed}");
        }
        // The grid points that are dry but too low stay on the map (roads
        // pass them) and are not candidates.
        let terrain = region.truth().terrain();
        for (&id, node) in topology.network.nodes() {
            let h = terrain
                .elevation_mm(terrain.cell_at(node.position).unwrap())
                .unwrap();
            if h < floor {
                assert!(!topology.candidates.contains(&id));
            }
        }
        let (lake, &shore) = topology.shores.iter().next().unwrap();
        let site = topology.shore_sites[lake];
        assert!(
            elevation(&region, &topology, shore) < floor,
            "{seed}: shore"
        );
        assert!(!topology.candidates.contains(&shore));
        assert!(topology.candidates.contains(&site));
        // The nearest point high enough (squared metres, then the cell).
        let at = topology.network.nodes()[&shore].position;
        let nearest = terrain
            .cells()
            .filter(|&c| terrain.elevation_mm(c).is_some_and(|h| h >= floor))
            .min_by_key(|&c| {
                let p = terrain.position(c).unwrap();
                (
                    u64::from(p.x_m.abs_diff(at.x_m)).pow(2)
                        + u64::from(p.z_m.abs_diff(at.z_m)).pow(2),
                    c,
                )
            })
            .unwrap();
        assert_eq!(node_cell(&region, site), nearest, "{seed}");
        // The site hangs off the shore by one cart road (no new way between
        // other points); the shore stays the intake point. SALT1b-2: no pure
        // salt is taken at the shore any more (the city merchant sells salt).
        let roads: Vec<_> = topology
            .network
            .links()
            .values()
            .filter(|l| l.a == site || l.b == site)
            .collect();
        assert_eq!(roads.len(), 1, "{seed}");
        assert_eq!(roads[0].mode, TransportMode::Road);
        assert!(roads[0].a == shore || roads[0].b == shore);
        assert!(topology.network.nodes().contains_key(&shore));
        assert!(
            !topology
                .terminals
                .iter()
                .any(|t| t.material == Material::Salt && t.node == shore)
        );
        assert!(topology.terminals.iter().any(
            |t| t.material == Material::Salt && t.origin == chemifacta_industry::Origin::Public
        ));
        // Deterministic: the same map again.
        let again = PublicScenario::build(&region, region.knowledge()).unwrap();
        assert_eq!(again.candidates, topology.candidates);
        assert_eq!(again.shore_sites, topology.shore_sites);
        assert_eq!(again.network, topology.network);
    }
}

#[test]
fn a_site_too_close_to_the_water_is_refused_and_nothing_changes() {
    let mut region = surveyed(8141);
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = capital();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let shore = *topology.shores.values().next().unwrap();
    let site = *topology.shore_sites.values().next().unwrap();
    let quote = |runtime: &RegionalIndustry, region: &Region, node| {
        runtime.quote_build_scaled(
            region,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
    };
    assert!(matches!(
        quote(&runtime, &region, shore),
        Err(RegionalError::SiteTooLow)
    ));
    let (before, world_before, funds) = (runtime.clone(), region.clone(), account.funds());
    let refused = runtime.build_intake_in(
        &mut region,
        shore,
        SodaRoute::Solvay,
        SodaSettings::default(),
        FactorySize::Pilot,
        1.0,
        None,
        &mut account,
        LedgerRegion::HOME,
    );
    assert!(matches!(refused, Err(RegionalError::SiteTooLow)));
    assert_eq!(runtime, before);
    assert_eq!(region, world_before);
    assert_eq!(account.funds(), funds);
    // The shore's site, 1 m above the water, is built; its brine comes from
    // the intake at the water's edge, down the one cart road.
    let built = quote(&runtime, &region, site).unwrap();
    assert!(built.feeds.iter().any(|f| f.material == Material::Brine));
    let id = runtime
        .build_intake_in(
            &mut region,
            site,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
            None,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    assert_eq!(runtime.factories()[&id].site, site);
    // A point that is not on the map at all stays an unknown candidate.
    assert!(matches!(
        quote(&runtime, &region, NodeId(u32::MAX)),
        Err(RegionalError::Invalid(_))
    ));
}

/// A day with no open route (every road under the day's water) names the
/// flooded road, not the fallback 「…が届いていません」.
#[test]
fn a_feed_with_no_open_route_names_the_flooded_road() {
    let day = FactoryDay {
        status: FactoryStatus::Waiting,
        idle: Some(IdleReason::Feeds),
        feeds: vec![
            FeedDay {
                port: "coal".into(),
                material: Material::FuelCarbon,
                ready: false,
                replenishment: Replenishment::Refused {
                    cause: RefusalCause::NoRoute,
                    detail: String::new(),
                },
                arrival_day: None,
                acid_supply: None,
                bypassed: Vec::new(),
            },
            FeedDay {
                port: "brine".into(),
                material: Material::Brine,
                ready: false,
                replenishment: Replenishment::Refused {
                    cause: RefusalCause::Environment,
                    detail: String::new(),
                },
                arrival_day: None,
                acid_supply: None,
                bypassed: Vec::new(),
            },
        ],
        wages_paid: true,
    };
    assert_eq!(
        day.reasons(),
        vec![
            FactoryReason::RoadFlooded {
                material: Material::FuelCarbon
            },
            FactoryReason::Missing {
                material: Material::Brine
            },
        ]
    );
    // Saved as a code (`kind`), like the other reasons.
    let saved = serde_json::to_value(&day.reasons()[0]).unwrap();
    assert_eq!(saved["kind"], "road_flooded");
}

/// The day's salt-water floor of a fresh-water intake: the salt lake (or
/// sea) level plus the freeboard (region 1's lake is salt).
fn intake_floor(region: &Region) -> u32 {
    SiteRules::bundled().unwrap().floor_mm(water_mm(region))
}
fn position_elevation(region: &Region, position: chemifacta_world::Position) -> u32 {
    let terrain = region.truth().terrain();
    terrain
        .elevation_mm(terrain.cell_at(position).unwrap())
        .unwrap()
}

/// Fresh-water intakes obey the same freeboard above the salt lake (river
/// mouths at the salt lake take salt water when it rises). Region 1's
/// shore site: the river intake by the lake (node 13285, 0.04 m above the
/// water) is no choice; the default moves to one that stands high enough.
#[test]
fn fresh_water_intakes_stand_a_metre_above_the_salt_lake() {
    let mut region = surveyed(8141);
    let runtime = RegionalIndustry::new(&mut region).unwrap();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let site = *topology.shore_sites.values().next().unwrap();
    let quote = runtime
        .quote_build_scaled(
            &region,
            site,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    let floor = intake_floor(&region);
    assert!(!quote.intakes.is_empty());
    for option in &quote.intakes {
        assert!(position_elevation(&region, option.position) >= floor);
    }
    let low = NodeId(13285);
    assert!(
        topology
            .terminals
            .iter()
            .any(|t| t.material == Material::Water && t.node == low)
    );
    assert!(position_elevation(&region, topology.network.nodes()[&low].position) < floor);
    assert!(quote.intakes.iter().all(|o| o.node != low));
    assert!(
        runtime
            .quote_build_intake(
                &region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                Some(low),
            )
            .is_err()
    );
}

/// A factory whose intake stands within the freeboard of the salt lake (an
/// older save) takes no water: the day names the intake
/// (`intake_salted`), nothing is drawn from the river, and the books stay
/// balanced.
#[test]
fn an_intake_that_lost_its_freeboard_gives_no_water() {
    let mut region = surveyed(8141);
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = capital();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let site = *topology.shore_sites.values().next().unwrap();
    let id = runtime
        .build_intake_in(
            &mut region,
            site,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
            None,
            &mut account,
            LedgerRegion::HOME,
        )
        .unwrap();
    // The save of a factory built before T1b.1 at the river intake by the
    // lake (node 13285): the water ports' source is that point.
    let low = 13285u64;
    let mut saved: serde_json::Value =
        serde_json::from_slice(&runtime.save_json().unwrap()).unwrap();
    let water = serde_json::to_value(Material::Water).unwrap();
    let network = runtime.freight_network(&region).unwrap();
    let route_for = |amount: u64| {
        let quote = network
            .route(
                runtime.logistics().catalog(),
                &chemifacta_logistics::FreightRequest {
                    from: NodeId(low as u32),
                    to: site,
                    cargo: Material::Water.cargo().into(),
                    amount: chemifacta_logistics::Grams(amount),
                    metric: chemifacta_logistics::RouteMetric::Cost,
                },
            )
            .unwrap();
        serde_json::to_value(&quote).unwrap()
    };
    let mut changed = 0;
    fn visit(
        v: &mut serde_json::Value,
        water: &serde_json::Value,
        low: u64,
        route: &dyn Fn(u64) -> serde_json::Value,
        changed: &mut usize,
    ) {
        match v {
            serde_json::Value::Object(map) => {
                if map.get("material") == Some(water)
                    && map.contains_key("route")
                    && let Some(source) = map.get_mut("source")
                    && source.get("node").is_some()
                {
                    source["node"] = low.into();
                    let amount = map["route"]["request"]["amount"].as_u64().unwrap();
                    map.insert("route".into(), route(amount));
                    *changed += 1;
                }
                for child in map.values_mut() {
                    visit(child, water, low, route, changed);
                }
            }
            serde_json::Value::Array(items) => {
                for child in items {
                    visit(child, water, low, route, changed);
                }
            }
            _ => {}
        }
    }
    visit(&mut saved, &water, low, &route_for, &mut changed);
    assert!(changed > 0);
    let mut old = RegionalIndustry::load_json(saved.to_string().as_bytes(), &region).unwrap();
    assert_eq!(
        old.factory_intake(id).unwrap().unwrap().0,
        NodeId(low as u32)
    );
    let mut salted = false;
    for _ in 0..6 {
        let report = old.advance_day(&mut region, &mut account).unwrap();
        assert!(old.conservation_audit(&region).unwrap().balanced);
        if let Some(day) = report.factories.get(&id) {
            salted |= day.reasons().contains(&FactoryReason::IntakeSalted {
                material: Material::Water,
            });
            assert!(!day.feeds.iter().any(
                |f| f.material == Material::Water && f.replenishment == Replenishment::Procured
            ));
        }
    }
    assert!(salted);
    let saved = serde_json::to_value(FactoryReason::IntakeSalted {
        material: Material::Water,
    })
    .unwrap();
    assert_eq!(saved["kind"], "intake_salted");
}
