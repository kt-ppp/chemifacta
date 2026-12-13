//! W1 World: shared economy, hidden-region updates, inter-region freight,
//! expeditions, determinism, conservation, save/restore.
use crate::support;
use chemifacta_economy::{LedgerCategory, LedgerRegion, regional::ShipmentSource};
use chemifacta_logistics::{Catalog, Container, Incompatibility};
use chemifacta_planet::*;
use support::*;

fn first_factory(world: &World, region: RegionNumber) -> u64 {
    *world
        .region(region)
        .unwrap()
        .industry()
        .factories()
        .keys()
        .next()
        .unwrap()
}

fn warehouse_kg(world: &World, region: RegionNumber, factory: u64) -> f64 {
    world.region(region).unwrap().industry().warehouse()[&factory]
        .total()
        .unwrap()
        .0 as f64
        / 1e9
}

#[test]
fn expedition_report_is_a_summary_without_deposit_positions_or_grades() {
    let mut world = planet(SEED);
    let quote = world.quote_expedition(3).unwrap();
    assert_eq!(quote.distance_km, 390);
    // 2 x ceil(390 / 40) + 10 survey days, 400 + 2 * 390 silver.
    assert_eq!(quote.arrival_day - quote.departure_day, 30);
    assert_eq!(quote.cost_silver, 1180);
    let funds = world.economy().funds();
    world.send_expedition(3).unwrap();
    assert_eq!(world.economy().funds(), funds - 1180);
    let entry = world.economy().player_view().ledger.last().unwrap().clone();
    assert_eq!(entry.category, LedgerCategory::Survey);
    assert_eq!(entry.region, LedgerRegion::region(3));
    assert!(matches!(
        world.send_expedition(3),
        Err(PlanetError::Stage {
            region: 3,
            stage: KnowledgeStage::Rumor
        })
    ));
    assert!(world.establish(3, BaseKind::ResearchStation).is_err());
    advance_until(&mut world, |w| w.today() == quote.arrival_day);
    let k = world.knowledge().region(3).unwrap();
    assert_eq!(k.stage, KnowledgeStage::Surveyed);
    let report = k.report.clone().unwrap();
    assert_eq!(report.geology.len(), 2);
    assert_eq!(report.climate_zone, ClimateZone::SemiArid);
    // Nothing about deposits beyond kinds: the serialized report has no
    // position, depth, grade or mass field at all.
    let json = serde_json::to_string(&report).unwrap();
    for hidden in ["position", "x_m", "depth", "grade", "ppm", "mass", "stock"] {
        assert!(!json.contains(hidden), "{hidden} in {json}");
    }
    // The report is planet-layer data: another planet seed (different deposit
    // positions and grades) yields exactly the same summary.
    let mut other = planet(SEED + 1);
    other.send_expedition(3).unwrap();
    advance_until(&mut other, |w| w.today() == quote.arrival_day);
    assert_eq!(other.knowledge().region(3).unwrap().report, Some(report));
    // Region 3 is still not generated or simulated.
    assert!(world.region(3).is_err());
    assert_eq!(world.regions().len(), 1);
}

#[test]
fn bases_need_a_survey_and_every_region_kind_can_be_established() {
    let mut world = planet(SEED);
    assert!(matches!(
        world.quote_base(2, BaseKind::FactorySite),
        Err(PlanetError::Stage {
            region: 2,
            stage: KnowledgeStage::Rumor
        })
    ));
    world.send_expedition(4).unwrap();
    advance_until(&mut world, |w| {
        w.knowledge().region(4).unwrap().stage == KnowledgeStage::Surveyed
    });
    // W1.2: the volcanic field has a generation rule (was Unsupported in W1).
    world.establish(4, BaseKind::ResearchStation).unwrap();
    assert_eq!(
        world.region(4).unwrap().region().truth().kind(),
        chemifacta_world::RegionKind::VolcanicField
    );
    let funds = world.economy().funds();
    open(&mut world, 3, BaseKind::ResearchStation);
    let base = &world.knowledge().region(3).unwrap().bases[0];
    assert_eq!(base.kind, BaseKind::ResearchStation);
    let region = world.region(3).unwrap().region();
    assert_eq!(region.truth().day(), world.day());
    assert!(
        region
            .truth()
            .sites()
            .iter()
            .any(|s| s.id.0 == base.site && s.kind == chemifacta_world::SiteKind::FieldStation)
    );
    let construction = world
        .economy()
        .player_view()
        .ledger
        .into_iter()
        .rfind(|e| e.category == LedgerCategory::Construction)
        .unwrap();
    assert_eq!(construction.amount, -3000);
    assert_eq!(construction.region, LedgerRegion::region(3));
    assert!(world.economy().funds() < funds);
    // Outside region 1 a factory needs a factory site (W3.1, the same rule
    // as the regional screens): neither a research station nor a pilot base
    // can run one, of any size, and a refused build changes nothing.
    survey(&mut world, 3);
    let node = city_node(&world, 3);
    let refused = |world: &mut World| {
        for size in [
            chemifacta_economy::regional::FactorySize::Pilot,
            chemifacta_economy::regional::FactorySize::Industry,
        ] {
            let before = world.save_json().unwrap();
            let route = chemifacta_process::soda::SodaRoute::Solvay;
            assert!(
                world
                    .quote_factory(3, node, route, Default::default(), size, 0.1)
                    .is_err()
            );
            assert!(matches!(
                world.build_factory(3, node, route, Default::default(), size, 0.1),
                Err(PlanetError::Stage {
                    region: 3,
                    stage: KnowledgeStage::Established
                })
            ));
            assert_eq!(world.save_json().unwrap(), before);
        }
    };
    refused(&mut world);
    world.establish(3, BaseKind::PilotBase).unwrap();
    refused(&mut world);
    assert!(world.region(3).unwrap().industry().factories().is_empty());
    world.establish(3, BaseKind::FactorySite).unwrap();
    build_three(&mut world, 3);
}

#[test]
fn freight_uses_m11_containers_routes_days_and_capacity() {
    let mut world = planet(SEED);
    open(&mut world, 2, BaseKind::FactorySite);
    let catalog = world
        .region(1)
        .unwrap()
        .industry()
        .logistics()
        .catalog()
        .clone();
    let network = world.network().clone();
    let q = |kind, cargo: &str, grams| {
        network.quote(
            world.config(),
            &catalog,
            1,
            2,
            kind,
            cargo,
            grams,
            world.today(),
        )
    };
    // Bagged soda ash by road: sack (load factor 0.85), 460 km at 32 km/day
    // (BAL4: a waggon's 20 miles a day), M11 road rate 16,308 microsilver per
    // kg km of nominal load (BAL4: 8d per ton-mile).
    let road = q(RouteKind::Road, "soda_ash", 1_000_000).unwrap();
    assert_eq!(road.container, Container::Sack);
    assert_eq!(road.days, 15);
    assert_eq!(road.nominal_load_grams, 1_176_471);
    assert_eq!(
        road.cost_silver,
        (1_176_471u64 * 460 * 16_308).div_ceil(1_000_000_000)
    );
    // Corrosive hydrochloric acid travels only in a corrosion-protected tank.
    let acid = q(RouteKind::Road, "recovered_hydrochloric_acid", 1_000_000).unwrap();
    assert_eq!(acid.container, Container::LinedTank);
    // A catalogue whose only road container for corrosive liquids is a barrel
    // cannot carry the acid by road (「樽では運べない」).
    let mut barrels = catalog.clone();
    for rule in &mut barrels.rules {
        if rule.state == chemifacta_logistics::CargoState::CorrosiveLiquid
            && rule.container == Container::LinedTank
        {
            rule.container = Container::Barrel;
            rule.corrosion_protected = false;
        }
    }
    assert!(matches!(
        network.quote(
            world.config(),
            &barrels,
            1,
            2,
            RouteKind::Road,
            "recovered_hydrochloric_acid",
            1000,
            world.today()
        ),
        Err(PlanetError::IncompatibleCargo {
            kind: RouteKind::Road,
            reason: Incompatibility::Corrosive,
            ..
        })
    ));
    let mut hot = Catalog::bundled().unwrap();
    hot.cargo
        .iter_mut()
        .find(|c| c.id == "brine")
        .unwrap()
        .temperature_mk = 400_000;
    assert!(matches!(
        network.quote(
            world.config(),
            &hot,
            1,
            2,
            RouteKind::Road,
            "brine",
            1000,
            world.today()
        ),
        Err(PlanetError::IncompatibleCargo {
            reason: Incompatibility::Temperature,
            ..
        })
    ));
    // Region 1 has no port: there is no sea route to the coast.
    assert!(matches!(
        q(RouteKind::Sea, "soda_ash", 1000),
        Err(PlanetError::NoRoute {
            from: 1,
            to: 2,
            kind: RouteKind::Sea
        })
    ));
    // Daily nominal-load capacity of the M11 road mode (100 t/day, BAL4):
    // 85 t of soda ash in sacks is exactly 100 t of load, 86 t is over.
    assert!(q(RouteKind::Road, "soda_ash", 85_000_000).is_ok());
    assert!(matches!(
        q(RouteKind::Road, "soda_ash", 86_000_000),
        Err(PlanetError::Capacity)
    ));
}

#[test]
fn shipment_departs_travels_and_arrives_with_conserved_mass_and_transport_ledger() {
    let mut world = planet(SEED);
    survey(&mut world, 1);
    let factories = build_three(&mut world, 1);
    open(&mut world, 3, BaseKind::ResearchStation);
    let factory = factories[0];
    advance_until(&mut world, |w| warehouse_kg(w, 1, factory) > 5.0);
    let before = warehouse_kg(&world, 1, factory);
    let source = ShipmentSource::Warehouse { factory };
    let quote = world
        .quote_shipment(1, 3, RouteKind::Road, &source, 2.0)
        .unwrap();
    assert_eq!(quote.days, 13); // ceil(390 / 32), BAL4 road speed
    let funds = world.economy().funds();
    let id = world.send(1, 3, RouteKind::Road, source, 2.0).unwrap();
    let shipment = world.network().shipments()[&id].clone();
    assert_eq!(shipment.quote, quote);
    // Whole mixed lots quantize each constituent independently to ug.
    assert!(
        shipment.lot.total().unwrap().0.abs_diff(2_000_000_000)
            <= shipment.lot.entries().len() as u128
    );
    assert!(
        (before - warehouse_kg(&world, 1, factory) - 2.0).abs()
            <= shipment.lot.entries().len() as f64 * 1e-9
    );
    let entry = world.economy().player_view().ledger.last().unwrap().clone();
    assert_eq!(entry.category, LedgerCategory::Transport);
    assert_eq!(entry.region, LedgerRegion::route(1, 3));
    assert_eq!(entry.amount, -(quote.cost_silver as i64));
    assert_eq!(world.economy().funds(), funds - quote.cost_silver);
    let audit = world.conservation_audit().unwrap();
    assert!(audit.balanced && audit.transit_closed);
    assert_eq!(audit.in_transit, shipment.lot.total().unwrap());
    for day in 1..=quote.days {
        let report = world.advance_day().unwrap();
        assert!(world.conservation_audit().unwrap().balanced);
        let arrived = world.region(3).unwrap().industry().depot().get("soda_ash");
        if day < quote.days {
            assert!(arrived.is_none() && report.arrivals.is_empty());
        } else {
            assert_eq!(report.day, quote.arrival_day);
            assert_eq!(report.arrivals.len(), 1);
            assert_eq!(arrived.unwrap(), &shipment.lot);
        }
    }
    assert!(world.network().shipments().is_empty());
    // Forward the received lot again from the depot, then save/restore.
    let back = ShipmentSource::Depot {
        cargo: "soda_ash".into(),
    };
    world.send(3, 1, RouteKind::Road, back, 0.5).unwrap();
    let restored = World::load_json(&world.save_json().unwrap()).unwrap();
    assert_eq!(restored, world);
    assert_eq!(restored.save_json().unwrap(), world.save_json().unwrap());
}

#[test]
fn thirty_days_with_three_regions_and_freight_are_deterministic_and_conserved() {
    let run = || {
        let mut world = three_regions(SEED);
        let f1 = first_factory(&world, 1);
        let f2 = first_factory(&world, 2);
        for day in 0..30 {
            if day == 5 {
                world
                    .send(
                        1,
                        3,
                        RouteKind::Road,
                        ShipmentSource::Warehouse { factory: f1 },
                        1.0,
                    )
                    .unwrap();
                world
                    .send(
                        2,
                        1,
                        RouteKind::Road,
                        ShipmentSource::Warehouse { factory: f2 },
                        1.0,
                    )
                    .unwrap();
            }
            world.advance_day().unwrap();
            let audit = world.conservation_audit().unwrap();
            assert!(audit.balanced, "day {day}: {audit:?}");
            assert!(audit.regions.values().all(|a| a.balanced));
        }
        world
    };
    let a = run();
    let b = run();
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    // Every region really produced, and freight reached the depots.
    for region in [1, 2, 3] {
        let industry = a.region(region).unwrap().industry();
        assert!(industry.factories().values().all(|f| f.produced_days > 0));
    }
    assert!(
        a.region(3)
            .unwrap()
            .industry()
            .depot()
            .contains_key("soda_ash")
    );
    assert!(
        a.region(1)
            .unwrap()
            .industry()
            .depot()
            .contains_key("soda_ash")
    );
    // The coastal sea held its level every day (ocean boundary inflow).
    let coast = a.region(2).unwrap();
    let node = coast.industry().environment().lake_node().unwrap();
    let sea = &coast.industry().environment().water_nodes()[&node];
    if let chemifacta_environment::WaterKind::Lake {
        capacity_liters, ..
    } = sea.kind
    {
        assert_eq!(
            sea.stock.water_mass().0,
            u128::from(capacity_liters) * 1_000_000_000
        );
    }
    assert!(coast.industry().ocean_inputs().total().unwrap().0 > 0);
    let restored = World::load_json(&a.save_json().unwrap()).unwrap();
    assert_eq!(restored.save_json().unwrap(), a.save_json().unwrap());
}

#[test]
fn region_content_does_not_depend_on_establishment_order() {
    let open_both = |order: [RegionNumber; 2]| {
        let mut world = planet(SEED);
        world.send_expedition(2).unwrap();
        world.send_expedition(3).unwrap();
        advance_until(&mut world, |w| {
            [2, 3]
                .iter()
                .all(|n| w.knowledge().region(*n).unwrap().stage == KnowledgeStage::Surveyed)
        });
        for n in order {
            world.establish(n, BaseKind::FactorySite).unwrap();
        }
        for _ in 0..3 {
            world.advance_day().unwrap();
        }
        world
    };
    let a = open_both([2, 3]);
    let b = open_both([3, 2]);
    for n in [1, 2, 3] {
        assert_eq!(region_bytes(&a, n), region_bytes(&b, n));
    }
    // Only the ledger order of the two construction payments differs.
    assert_eq!(a.economy().funds(), b.economy().funds());
    // A region established later equals the planet's standalone generation
    // advanced by its own natural rules to the same day.
    let mut standalone = a.config().generate_region(SEED, 3).unwrap();
    let mut c = planet(SEED);
    c.send_expedition(3).unwrap();
    advance_until(&mut c, |w| {
        w.knowledge().region(3).unwrap().stage == KnowledgeStage::Surveyed
    });
    for _ in 0..c.day() {
        standalone.advance_day().unwrap();
    }
    // RES3b: a new game's rivers carry the bicarbonates of its configuration.
    let mut runtime = chemifacta_economy::regional::RegionalIndustry::new_with(
        &mut standalone,
        c.config().hard_water.as_ref(),
        c.config().town_water.as_ref(),
    )
    .unwrap();
    c.establish(3, BaseKind::FactorySite).unwrap();
    let site = c.knowledge().region(3).unwrap().bases[0].site;
    let s = c.region(3).unwrap();
    assert_eq!(s.region().truth().terrain(), standalone.truth().terrain());
    assert_eq!(s.region().truth().deposits(), standalone.truth().deposits());
    assert!(s.region().truth().sites().iter().any(|x| x.id.0 == site));
    let _ = &mut runtime;
    assert_eq!(
        s.industry().save_json().unwrap(),
        runtime.save_json().unwrap()
    );
}

#[test]
fn hidden_regions_follow_the_same_rules_as_the_displayed_one() {
    let mut a = three_regions(SEED);
    let mut b = a.clone();
    a.set_displayed(Some(1)).unwrap();
    b.set_displayed(Some(2)).unwrap();
    let mut c = a.clone();
    c.set_displayed(None).unwrap();
    for _ in 0..10 {
        a.advance_day().unwrap();
        b.advance_day().unwrap();
        c.advance_day().unwrap();
    }
    for n in [1, 2, 3] {
        assert_eq!(region_bytes(&a, n), region_bytes(&b, n));
        assert_eq!(region_bytes(&a, n), region_bytes(&c, n));
    }
    assert_eq!(a.economy(), b.economy());
    // Region 2 (not displayed in `a`) produced every day like region 1, from
    // the day its first lots were in: a plant whose slowest feed takes k days
    // (at least 1; BAL4 rates and speeds) runs on 10 - k of the 10 days.
    let produced = |w: &World, n| -> Vec<u64> {
        w.region(n)
            .unwrap()
            .industry()
            .factories()
            .values()
            .map(|f| f.produced_days)
            .collect()
    };
    let expected = |w: &World, n| -> Vec<(u64, u64)> {
        w.region(n)
            .unwrap()
            .industry()
            .factories()
            .values()
            .map(|f| {
                let lead = f
                    .feeds
                    .iter()
                    .map(|feed| feed.route.duration_seconds.div_ceil(86_400).max(1))
                    .max()
                    .unwrap_or(1);
                (
                    10 - lead - u64::from(f.brine_purification.is_some()),
                    10 - lead,
                )
            })
            .collect()
    };
    for n in [1, 2] {
        for (actual, (lo, hi)) in produced(&a, n).into_iter().zip(expected(&a, n)) {
            assert!(
                (lo..=hi).contains(&actual),
                "region {n}: {actual} outside {lo}..{hi}"
            );
        }
    }
    assert!(produced(&a, 1).iter().all(|d| *d >= 8));
    assert!(produced(&a, 2).iter().all(|d| *d >= 7));
    // The environment moved too: factory releases (beyond the ocean-boundary
    // parcel, which M13 books as a release) reached the hidden coast.
    let coast = a.region(2).unwrap().industry();
    let released = coast.environment().ledger().emissions.total().unwrap().0;
    assert!(released > coast.ocean_inputs().total().unwrap().0);
}

#[test]
fn ledger_content_changes_load_but_future_schemas_do_not() {
    let world = planet(SEED);
    let bytes = world.save_json().unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    json["ledger"]["content_hash"] = "previous-dataset".into();
    let restored = World::load_json(&serde_json::to_vec(&json).unwrap()).unwrap();
    assert_eq!(restored.save_json().unwrap(), bytes);
    json["ledger"]["version"] = "ledger-2".into();
    assert!(matches!(
        World::load_json(&serde_json::to_vec(&json).unwrap()),
        Err(PlanetError::SaveVersion)
    ));
}

#[test]
fn invalid_or_foreign_planet_saves_are_rejected() {
    let world = planet(SEED);
    let bytes = world.save_json().unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["version"] = 2.into();
    assert!(matches!(
        World::load_json(&serde_json::to_vec(&value).unwrap()),
        Err(PlanetError::SaveVersion)
    ));
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["seed"] = (SEED + 1).into();
    assert!(World::load_json(&serde_json::to_vec(&value).unwrap()).is_err());
    assert!(World::load_json(b"{}").is_err());
    assert_eq!(World::load_json(&bytes).unwrap(), world);
}
