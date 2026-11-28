use std::collections::BTreeMap;

use chemifacta_economy::{
    Economy, FertilizerFeedstock, LedgerCategory,
    regional::{
        FactoryDesign, FactorySize, LeadChamberPilotConditions, ShipmentSource,
        works::{self, PHOSPHATE_ROCK, SUPERPHOSPHATE, SuperphosphateInput},
    },
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_planet::*;
use chemifacta_world::{Geology, Position};

fn surveyed_establish(world: &mut World, n: RegionNumber) {
    world.send_expedition(n).unwrap();
    while world.knowledge().region(n).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(n, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), n).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(n, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
}

fn city_node(world: &World, n: RegionNumber) -> (chemifacta_logistics::NodeId, Position) {
    let r = world.region(n).unwrap().region();
    let map = PublicScenario::build(r, r.knowledge()).unwrap();
    let pos = r.truth().cities()[0].position;
    let id = map
        .network
        .nodes()
        .values()
        .find(|node| node.position == pos)
        .unwrap()
        .id;
    (id, pos)
}

fn planet_with(regions: &[RegionNumber]) -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 800_000_000, "ACID2d-1 planet test")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    for &n in regions {
        if n != HOME_REGION {
            surveyed_establish(&mut world, n);
        } else {
            let fresh = world.config().generate_region(world.seed(), n).unwrap();
            let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
            world
                .with_region(n, |r, industry, _| {
                    for report in knowledge.reports() {
                        industry.apply_survey(r, report.clone())?;
                    }
                    Ok(())
                })
                .unwrap();
        }
    }
    world
}

fn assert_all_balanced(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for (&n, s) in world.regions() {
        let wa = s.industry().works_audit().unwrap();
        assert!(
            wa.balanced,
            "region {n} works account unbalanced: {}",
            wa.max_relative_error
        );
    }
}

fn cheapest_route_path(
    config: &PlanetConfig,
    from: RegionNumber,
    to: RegionNumber,
) -> Vec<(RegionNumber, RegionNumber, RouteKind)> {
    // Dijkstra over planet route transport cost per kg (Sea is ~14x cheaper than Road).
    let mut best: BTreeMap<RegionNumber, (u64, RegionNumber, RouteKind)> = BTreeMap::new();
    best.insert(from, (0, from, RouteKind::Road));
    let mut visited = std::collections::BTreeSet::new();
    while let Some((&cur, &(cur_cost, _, _))) = best
        .iter()
        .filter(|(n, _)| !visited.contains(*n))
        .min_by_key(|(n, t)| (t.0, *n))
    {
        if cur == to {
            break;
        }
        visited.insert(cur);
        for r in &config.routes {
            let next = if r.a == cur {
                r.b
            } else if r.b == cur {
                r.a
            } else {
                continue;
            };
            let per_km = match r.kind {
                RouteKind::Sea => 1019u64,
                RouteKind::Road => 16308u64,
            };
            let edge_cost = cur_cost + u64::from(r.distance_km) * per_km;
            if best.get(&next).is_none_or(|old| edge_cost < old.0) {
                best.insert(next, (edge_cost, cur, r.kind));
            }
        }
    }
    let mut hops = Vec::new();
    let mut cur = to;
    while cur != from {
        let &(_, prev, kind) = best.get(&cur).expect("connected route path");
        hops.push((prev, cur, kind));
        cur = prev;
    }
    hops.reverse();
    hops
}

fn ship_source_along_path(
    world: &mut World,
    from: RegionNumber,
    to: RegionNumber,
    first_hop: ShipmentSource,
    later_hop: ShipmentSource,
    kg: f64,
) {
    let path = cheapest_route_path(world.config(), from, to);
    for (idx, (u, v, kind)) in path.into_iter().enumerate() {
        let src = if idx == 0 {
            first_hop.clone()
        } else {
            later_hop.clone()
        };
        world.send(u, v, kind, src, kg).unwrap();
        while !world.network().shipments().is_empty() {
            world.advance_day().unwrap();
            assert_all_balanced(world);
        }
    }
}

#[test]
fn soil_weights_and_arable_area_are_derived_from_geology_and_climate_never_hardcoded() {
    let world = planet_with(&[1, 2, 3, 4, 5]);
    let mut profiles = Vec::new();
    for n in 1..=6 {
        let p = world.soil_profile(n).unwrap();
        assert!(p.arable_ha_per_person > 0.0 && p.arable_ha_per_person < 2.0);
        for w in p.weights {
            assert!((0.25..=2.0).contains(&w));
        }
        profiles.push((n, p));
    }
    // Check regional differences emerge physically:
    // R4 arid sandstone vs R6 humid volcanic/alluvium: R4 N weight < R6 N weight, R4 P weight > R6 P weight.
    let p4 = &profiles[3].1;
    let p6 = &profiles[5].1;
    assert!(
        p4.weights[0] < p6.weights[0],
        "R4 arid N {} vs R6 humid N {}",
        p4.weights[0],
        p6.weights[0]
    );
    assert!(
        p4.weights[1] > p6.weights[1],
        "R4 sandstone P {} vs R6 {}",
        p4.weights[1],
        p6.weights[1]
    );
    // Check open regions already carry fertilizer markets on day 1+ without region hardcoding.
    for n in 1..=5 {
        let v = world.fertilizer_market_view(n).unwrap().unwrap();
        assert!(v.started);
        assert_eq!(v.soil_weights, profiles[(n - 1) as usize].1.weights);
        assert_eq!(v.phosphate_rock_port, n == 2);
    }

    // Mutate slot 3 (CoalIronHills) geology and P/E in a cloned config:
    // verify soil_profile & open market derive weights dynamically from geology & climate.
    let mut custom = PlanetConfig::bundled().unwrap();
    let s3 = custom.slots.iter_mut().find(|s| s.number == 3).unwrap();
    s3.geology = vec![(Geology::CarbonateHills, 80), (Geology::Evaporite, 20)];
    s3.generation.annual_precipitation_mm = Some(350);
    s3.generation.annual_evaporation_mm = Some(1000);
    s3.climate_zone = ClimateZone::from_climate(350, 1000).unwrap();
    let mut custom_econ = Economy::new(12).unwrap();
    custom_econ
        .credit(LedgerCategory::Sale, 50_000_000, "custom soil check")
        .unwrap();
    let mut w_custom = World::new(custom, 0x4348_454d, custom_econ).unwrap();
    surveyed_establish(&mut w_custom, 3);
    let v_default = world.fertilizer_market_view(3).unwrap().unwrap();
    let v_custom = w_custom.fertilizer_market_view(3).unwrap().unwrap();
    assert_ne!(v_default.soil_weights, v_custom.soil_weights);
    assert_ne!(
        v_default.arable_ha_per_person,
        v_custom.arable_ha_per_person
    );

    for (n, p) in &profiles {
        println!(
            "R{n}: weights=({:.2}, {:.2}, {:.2}) arable={:.3} ha/person",
            p.weights[0], p.weights[1], p.weights[2], p.arable_ha_per_person
        );
    }
}

#[test]
fn fertmkt1a_5_3_verification_conditions_and_r5_superphosphate_profitability() {
    let mut world = planet_with(&[1, 2, 5]);

    // Condition 1 & 2 (FERTMKT1a §5.3): D0 bounded/finite at 0 supply, and demand exceeds
    // incumbent bone meal cap (incumbent P2O5 utilization = 1.0, clearing price > P0).
    for n in [1, 2, 5] {
        let v = world.fertilizer_market_view(n).unwrap().unwrap();
        for nv in &v.nutrients {
            assert!(nv.demand_kg_per_day.is_finite() && nv.demand_kg_per_day > 0.0);
            assert!(nv.marginal_price_per_kg.is_finite() && nv.marginal_price_per_kg > 0.0);
        }
        assert!(
            v.nutrients[1].marginal_price_per_kg > v.nutrients[1].reference_price_per_kg,
            "R{n} P2O5 price at 0 supply must exceed P0 due to bone-meal ceiling"
        );
        assert!(
            (v.nutrients[1].incumbent_utilization_previous_day - 1.0).abs() < 1e-9,
            "R{n} bone meal runs at 100% cap before synthetic supply"
        );
    }

    // Condition 3: R5 profitability from imported R2 rock + LeadChamber H2SO4 shipped from R1 -> R5 + cured SSP sold in R5.
    // Set up standing R2 phosphate rock purchase order (4,000 kg/day within 1,000 t/yr limit).
    world
        .set_fertilizer_feed_order(2, FertilizerFeedstock::PhosphateRock, 4_000.0)
        .unwrap();
    // Build a LeadChamber sulfuric acid plant in R1 (which has surveyed Sulfur) and SuperphosphateWorks in R5.
    let (r1_node, _) = city_node(&world, 1);
    let r1_prices = world.merchant_prices(1).unwrap();
    let acid_id = world
        .with_region(1, |r, industry, economy| {
            Ok(industry.build_design_in(
                r,
                r1_node,
                FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
                FactorySize::Pilot,
                1.0,
                None,
                Some(r1_prices),
                economy,
                ledger_region(1),
            )?)
        })
        .unwrap();
    let (_, r5_city) = city_node(&world, 5);
    let _sp_id = world
        .build_superphosphate_works(
            5,
            r5_city,
            3_600_000,
            SuperphosphateInput {
                feed: FertilizerFeedstock::PhosphateRock,
                curing_days: 14,
            },
        )
        .unwrap();

    // Advance 6 days to accumulate R2 phosphate rock & R1 chamber acid.
    for _ in 0..6 {
        world.advance_day().unwrap();
        assert_all_balanced(&world);
    }
    let r2_rock_kg = world
        .region(2)
        .unwrap()
        .industry()
        .works_item_kg(PHOSPHATE_ROCK)
        .unwrap();
    assert!(
        r2_rock_kg > 5_000.0,
        "expected R2 phosphate rock, got {r2_rock_kg}"
    );
    let r1_acid_kg = world.region(1).unwrap().industry().warehouse()[&acid_id]
        .total()
        .unwrap()
        .0 as f64
        / 1e9;
    assert!(
        r1_acid_kg > 10_000.0,
        "expected R1 chamber acid, got {r1_acid_kg}"
    );

    // Ship 12 t phosphate rock R2 -> R5 and 12 t sulfuric acid R1 -> R5 (`depot["sulfuric_acid"]`).
    let cash_before_ship = world.economy().funds();
    ship_source_along_path(
        &mut world,
        2,
        5,
        ShipmentSource::WorksItem {
            item: PHOSPHATE_ROCK.to_owned(),
        },
        ShipmentSource::WorksItem {
            item: PHOSPHATE_ROCK.to_owned(),
        },
        12_000.0,
    );
    ship_source_along_path(
        &mut world,
        1,
        5,
        ShipmentSource::Warehouse { factory: acid_id },
        ShipmentSource::Depot {
            cargo: "sulfuric_acid".to_owned(),
        },
        12_000.0,
    );
    let ship_cost = cash_before_ship - world.economy().funds();
    assert!(
        world
            .region(5)
            .unwrap()
            .industry()
            .works_item_kg(PHOSPHATE_ROCK)
            .unwrap()
            > 11_000.0
    );

    // Run until batch 1 cures after 14 days (15th day releases the first single day's ~5.8 t SSP).
    let mut released_day = false;
    for _ in 0..20 {
        world.advance_day().unwrap();
        assert_all_balanced(&world);
        if world
            .region(5)
            .unwrap()
            .industry()
            .works_item_kg(SUPERPHATE_CONST)
            .unwrap()
            > 1_000.0
        {
            released_day = true;
            break;
        }
    }
    assert!(released_day, "expected first cured SSP batch in R5");
    let ssp_quote = world.quote_fertilizer(5).unwrap();
    let ssp_freight = world.fertilizer_sale_freight(5).unwrap();
    let sale = world.sell_fertilizer(5).unwrap();
    assert_eq!(sale.quote.amount, ssp_quote.silver);
    println!(
        "R5 1-day SSP batch: mass={:.1} kg eff_P2O5={:.1} kg quote={} silver price={:.2} silver/kg (ship 12t rock+12t acid={} freight={})",
        ssp_quote.total_mass_kg,
        ssp_quote.effective_p2o5_kg,
        ssp_quote.silver,
        ssp_quote.effective_price_per_kg,
        ship_cost,
        ssp_freight
    );
    // R5 1-day batch (at ~50% of R5 daily D0) clears well above feedstock + sea freight + acid cost.
    assert!(
        ssp_quote.effective_price_per_kg > 3.0,
        "R5 SSP price too low: {}",
        ssp_quote.effective_price_per_kg
    );
    let _ = works::SUPERPHOSPHATE;
}
const SUPERPHATE_CONST: &str = SUPERPHOSPHATE;

#[test]
fn old_schema3_save_adopts_fertilizer_market_and_replays_deterministically() {
    // Authentic pre-ACID2d schema-3 planet save (config.market.fertilizer = None).
    let cfg = PlanetConfig::bundled().unwrap();
    let seed = 0x4348_454d;
    let mut econ_cfg = chemifacta_economy::EconomyConfig::bundled().unwrap();
    econ_cfg.market.as_mut().unwrap().fertilizer = None;
    let mut pre_economy = Economy::with_config(
        12,
        econ_cfg,
        chemifacta_economy::OrderDefinition::bundled().unwrap(),
    )
    .unwrap();
    pre_economy
        .credit(LedgerCategory::Sale, 100_000_000, "pre-ACID2d save")
        .unwrap();
    assert!(!pre_economy.fertilizer_market_started());
    let mut region = cfg.generate_region(seed, HOME_REGION).unwrap();
    let mut industry = chemifacta_economy::regional::RegionalIndustry::new(&mut region).unwrap();
    let city = region.truth().cities()[0].position;
    industry.advance_day(&mut region, &mut pre_economy).unwrap();
    let old_world = World::from_single_region(cfg, region, industry, pre_economy).unwrap();
    let old_bytes = old_world.save_json().unwrap();

    // Loading adopts fertilizer markets from load day and stays deterministic on further days.
    let mut loaded = World::load_json(&old_bytes).unwrap();
    assert!(loaded.economy().fertilizer_market_started());
    assert!(loaded.fertilizer_market_view(1).unwrap().is_some());
    loaded
        .build_superphosphate_works(
            1,
            city,
            3_600_000,
            SuperphosphateInput {
                feed: FertilizerFeedstock::PhosphateRock,
                curing_days: 7,
            },
        )
        .unwrap();

    // Determinism: clone `loaded`, advance 5 days on both, byte-exact match!
    let mut copy = World::load_json(&loaded.save_json().unwrap()).unwrap();
    for _ in 0..5 {
        loaded.advance_day().unwrap();
        copy.advance_day().unwrap();
    }
    assert_eq!(loaded.save_json().unwrap(), copy.save_json().unwrap());
    assert_all_balanced(&loaded);
}
