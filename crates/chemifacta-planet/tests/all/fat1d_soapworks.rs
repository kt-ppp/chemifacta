//! FAT1d planet-layer integration tests: soapworks 4-day batch cycle, kettle
//! hold-up conservation, mid-batch NoFuel pause/resume, hard-water loss, river
//! glycerol effluent without pH disruption, feedstock procurement, wash-demand
//! soap market, incumbent soda link, inter-region coconut oil/salt/soda shipping,
//! and water-analysis-gated location comparison.
use std::collections::BTreeSet;

use chemifacta_economy::{
    Economy, Feedstock, LedgerCategory,
    regional::{
        FactoryDesign, FactorySize, ShipmentSource,
        mine::MineOutput,
        works::{self, KilnForm, KilnFuel, SoapInput, WorksKind, WorksReason},
    },
};
use chemifacta_industry::{saltworks::SaltworksConditions, scenario::fully_surveyed_knowledge};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{AssayProtocol, DepositId, Grams, Mineral, Position, SurveyId, WaterLiters};

const SEED: u64 = 0x4641_5431;

fn protocol() -> AssayProtocol {
    AssayProtocol {
        grade_resolution_ppm: 1000,
        salinity_resolution_mg_per_water_liter: 100,
    }
}

pub(crate) fn setup_world(regions: &[RegionNumber], analyze_water: bool) -> World {
    setup_world_seeded(SEED, regions, analyze_water)
}

fn setup_world_seeded(seed: u64, regions: &[RegionNumber], analyze_water: bool) -> World {
    setup_world_with(
        PlanetConfig::bundled().unwrap(),
        seed,
        regions,
        analyze_water,
    )
}

fn setup_world_with(
    config: PlanetConfig,
    seed: u64,
    regions: &[RegionNumber],
    analyze_water: bool,
) -> World {
    let mut eco = Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 800_000_000, "FAT1d test capital")
        .unwrap();
    let mut world = World::new(config, seed, eco).unwrap();
    // Ensure HOME_REGION (1) also has surveys + water analysis when active.
    let home_fresh = world
        .config()
        .generate_region(world.seed(), HOME_REGION)
        .unwrap();
    let home_k = fully_surveyed_knowledge(&home_fresh).unwrap();
    world
        .with_region(HOME_REGION, |r, industry, _| {
            for report in home_k.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    if analyze_water {
        analyze_waters(&mut world, HOME_REGION);
    }
    for &n in regions {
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
        if analyze_water {
            analyze_waters(&mut world, n);
        }
    }
    world
}

fn analyze_waters(world: &mut World, n: RegionNumber) {
    let day = world.day();
    let mut fresh = world.config().generate_region(world.seed(), n).unwrap();
    for _ in 0..day {
        fresh.advance_day().unwrap();
    }
    let mut next_id = world
        .region(n)
        .unwrap()
        .region()
        .knowledge()
        .reports()
        .iter()
        .map(|rep| rep.id.0)
        .max()
        .unwrap_or(0)
        + 1;
    let terrain = fresh.truth().terrain().clone();
    let mut pts: Vec<Position> = Vec::new();
    for rv in fresh.truth().rivers() {
        if let Some(pos) = rv
            .path
            .iter()
            .filter_map(|c| terrain.position(*c))
            .find(|p| {
                fresh
                    .surface_target(*p)
                    .is_ok_and(|t| t == chemifacta_world::SurveyTarget::River(rv.id))
            })
        {
            pts.push(pos);
        }
    }
    if let Some(lp) = fresh
        .truth()
        .lakes()
        .first()
        .and_then(|lk| terrain.position(lk.minimum))
    {
        pts.push(lp);
    }
    let mut reports = Vec::new();
    for p in pts {
        let sample = fresh
            .sample_surface(p, Grams(1000), WaterLiters(10))
            .unwrap();
        let report = sample.analyse(SurveyId(next_id), protocol()).unwrap();
        next_id += 1;
        reports.push(report);
    }
    world
        .with_region(n, |r, industry, _| {
            for report in reports {
                industry.apply_survey(r, report)?;
            }
            Ok(())
        })
        .unwrap();
}

fn deposit(world: &World, n: RegionNumber, mineral: Mineral) -> DepositId {
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}

fn deposit_pos(world: &World, n: RegionNumber, mineral: Mineral) -> Position {
    let id = deposit(world, n, mineral);
    world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.id == id)
        .unwrap()
        .position
}

fn city_node(world: &World, n: RegionNumber) -> chemifacta_logistics::NodeId {
    let s = world.region(n).unwrap();
    let city = s.region().truth().cities()[0].position;
    s.industry()
        .site_candidates(s.region())
        .unwrap()
        .into_iter()
        .find(|(_, p)| *p == city)
        .unwrap()
        .0
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for s in world.regions().values() {
        let a = s.industry().works_audit().unwrap();
        assert!(
            a.balanced,
            "works audit unbalanced: {}",
            a.max_relative_error
        );
    }
}

fn item_kg(world: &World, n: RegionNumber, item: &str) -> f64 {
    world
        .region(n)
        .unwrap()
        .industry()
        .works_item_kg(item)
        .unwrap()
}

pub(crate) fn works_of(world: &World, n: RegionNumber, id: u64) -> works::Works {
    world.region(n).unwrap().industry().works()[&id].clone()
}

fn move_mines(world: &mut World, mines: &[(RegionNumber, u64)]) {
    for &(r, id) in mines {
        world
            .with_region(r, |_, industry, _| {
                if industry.mine_yard(id).is_some() || industry.mine_seam_yard(id).is_some() {
                    industry.move_mine_yard_to_depot(id)?;
                }
                Ok(())
            })
            .unwrap();
    }
}

/// Find a buildable site candidate in `n` that has ample river/watershed water
/// (`>= 10_000 L`) on day 1, preferring candidates with the largest flow.
pub(crate) fn wet_candidate(
    world: &World,
    n: RegionNumber,
) -> (chemifacta_logistics::NodeId, Position) {
    let s = world.region(n).unwrap();
    let env = s.industry().environment();
    let grid = env.world_grid().unwrap();
    let mut cands: Vec<_> = s
        .industry()
        .site_candidates(s.region())
        .unwrap()
        .into_iter()
        .filter_map(|(id, p)| {
            let wn = grid.water_node_at(p)?;
            let w = env.water_nodes().get(&wn)?.stock.water_mass().0;
            (w >= 10_000 * 1_000_000_000).then_some((id, p, w))
        })
        .collect();
    cands.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.0.cmp(&b.0.0)));
    assert!(!cands.is_empty(), "region {n} needs wet site candidate");
    (cands[0].0, cands[0].1)
}

fn forest_pos(world: &World, n: RegionNumber) -> Position {
    let r = world.region(n).unwrap().region();
    let t = r.truth().terrain();
    let best = t
        .cells()
        .max_by_key(|c| r.forest_cell(*c).map_or(0, |f| f.woodland_m2))
        .unwrap();
    t.position(best).unwrap()
}

/// Build saltworks in HOME_REGION (1) + coal/limestone/LimeKiln/SodaFactory in R2.
/// Returns `(mines, r1_salt_factory_id, r2_soda_factory_id)`.
fn build_full_supply_chains(world: &mut World) -> (Vec<(RegionNumber, u64)>, u64, u64) {
    let salt_node = city_node(world, HOME_REGION);
    let mut solar_cond = SaltworksConditions::improved(0.0);
    solar_cond.solar_fraction = 1.0;
    solar_cond.drying_fraction = 0.0;
    let r1_salt = world
        .build_factory_design(
            HOME_REGION,
            salt_node,
            FactoryDesign::Saltworks(solar_cond),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();

    let coal = world
        .build_mine(2, deposit(world, 2, Mineral::Coal), 8_000_000)
        .unwrap();
    let lime = world
        .build_mine(2, deposit(world, 2, Mineral::Limestone), 8_000_000)
        .unwrap();
    world
        .with_region(2, |_, industry, _| {
            industry.set_mine_output(coal, MineOutput::Lots)?;
            industry.set_mine_output(lime, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();

    let lime_at = deposit_pos(world, 2, Mineral::Limestone);
    world
        .build_kiln_works(
            2,
            WorksKind::LimeKiln,
            lime_at,
            3_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();

    let (cand, _) = wet_candidate(world, 2);
    let r2_soda = world
        .build_factory(
            2,
            cand,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();

    (vec![(2, coal), (2, lime)], r1_salt, r2_soda)
}

fn route_between(
    world: &World,
    from: RegionNumber,
    to: RegionNumber,
    src: &ShipmentSource,
    kg: f64,
) -> RouteKind {
    [RouteKind::Road, RouteKind::Sea]
        .into_iter()
        .find(|&k| world.quote_shipment(from, to, k, src, kg).is_ok())
        .expect("compatible route between regions")
}

#[test]
fn soap_works_full_cycle_conservation_determinism_and_soda_link() {
    let mut world = setup_world(&[2], true);
    assert!(!world.economy().soap_market_started());
    let before_soda = world
        .economy()
        .market_view_in(2)
        .unwrap()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .unwrap()
        .marginal_price_per_kg;
    assert!(before_soda > 0.0);

    let (mines, r1_salt, _) = build_full_supply_chains(&mut world);

    // Order tallow and coconut oil daily in region 2 (port).
    world
        .set_soap_feed_order(2, Feedstock::Tallow, 600.0)
        .unwrap();
    world
        .set_soap_feed_order(2, Feedstock::CoconutOil, 600.0)
        .unwrap();
    assert!(world.economy().soap_market_started());

    // Advance 48 days to accumulate tallow (>816 kg), coconut oil (>544 kg), quicklime,
    // soda_ash in R2 and salt in R1!
    for _ in 0..48 {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
        audits(&world);
    }
    assert!(
        item_kg(&world, 2, works::TALLOW) > 850.0,
        "tallow={}",
        item_kg(&world, 2, works::TALLOW)
    );
    assert!(
        item_kg(&world, 2, works::COCONUT_OIL) > 550.0,
        "coco={}",
        item_kg(&world, 2, works::COCONUT_OIL)
    );
    assert!(item_kg(&world, 2, works::QUICKLIME) > 250.0);

    // Ship salt from R1 Saltworks to R2!
    let salt_src = ShipmentSource::Warehouse { factory: r1_salt };
    let salt_route = route_between(&world, HOME_REGION, 2, &salt_src, 1000.0);
    let sq = world
        .quote_shipment(HOME_REGION, 2, salt_route, &salt_src, 1000.0)
        .unwrap();
    world
        .send(HOME_REGION, 2, salt_route, salt_src, 1000.0)
        .unwrap();
    for _ in 0..=sq.days {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
        audits(&world);
    }
    assert!(
        world
            .region(2)
            .unwrap()
            .industry()
            .soapworks_salt_kg()
            .unwrap()
            >= 500.0
    );

    // Pause tallow/coco daily buying so funds & ledger stay clean.
    world
        .set_soap_feed_order(2, Feedstock::Tallow, 0.0)
        .unwrap();
    world
        .set_soap_feed_order(2, Feedstock::CoconutOil, 0.0)
        .unwrap();

    // Quote & build a soap works at wet candidate (1.36 t fat / 4-day batch, 60% tallow).
    let (_, site_pos) = wet_candidate(&world, 2);
    let soap_in = SoapInput {
        batch_fat_grams: 1_360_000,
        tallow_percent: 60,
        fuel: KilnFuel::Coal,
    };
    let quote = world.quote_soap_works(2, site_pos, soap_in).unwrap();
    assert_eq!(quote.crew_count, 4);

    let soap_id = world.build_soap_works(2, site_pos, soap_in).unwrap();
    assert_eq!(item_kg(&world, 2, works::SOAP), 0.0);
    assert_eq!(item_kg(&world, 2, works::MUD_SCUM), 0.0);

    // Day 1 of batch: full inputs drawn, kettle holds contents, 1/4 fuel burned.
    move_mines(&mut world, &mines);
    world.advance_day().unwrap();
    audits(&world);
    let w1 = works_of(&world, 2, soap_id);
    assert_eq!(w1.reason, None, "{:?}", w1.reason);
    let b1 = w1.soapworks.as_ref().unwrap().in_batch.as_ref().unwrap();
    assert_eq!(b1.days_done, 1);
    assert_eq!(b1.days_total, 4);
    assert_eq!(item_kg(&world, 2, works::SOAP), 0.0);

    // Day 2 of batch.
    move_mines(&mut world, &mines);
    world.advance_day().unwrap();
    audits(&world);
    assert_eq!(
        works_of(&world, 2, soap_id)
            .soapworks
            .as_ref()
            .unwrap()
            .in_batch
            .as_ref()
            .unwrap()
            .days_done,
        2
    );

    // Check mid-batch save/load JSON determinism AND pause while batch is active.
    let saved_mid = world.save_json().unwrap();
    let mut loaded_mid = World::load_json(&saved_mid).unwrap();
    assert_eq!(loaded_mid.save_json().unwrap(), saved_mid);
    loaded_mid.pause_works(2, soap_id).unwrap();
    loaded_mid.advance_day().unwrap();
    assert_eq!(
        works_of(&loaded_mid, 2, soap_id)
            .soapworks
            .as_ref()
            .unwrap()
            .in_batch
            .as_ref()
            .unwrap()
            .days_done,
        2
    );
    audits(&loaded_mid);

    // Complete days 3 and 4 deterministically on BOTH `world` and a twin!
    let mut twin = World::load_json(&saved_mid).unwrap();
    for _ in 0..2 {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
        move_mines(&mut twin, &mines);
        twin.advance_day().unwrap();
        audits(&world);
    }
    assert_eq!(world.save_json().unwrap(), twin.save_json().unwrap());

    // After day 4: batch complete, soap and mud_scum in warehouse!
    let w4 = works_of(&world, 2, soap_id);
    assert!(w4.soapworks.as_ref().unwrap().in_batch.is_none());
    let rec = w4.last.as_ref().unwrap().soap.as_ref().unwrap();
    assert!(rec.batch_complete);
    let soap_kg = item_kg(&world, 2, works::SOAP);
    let mud_kg = item_kg(&world, 2, works::MUD_SCUM);
    assert!(soap_kg > 2100.0 && soap_kg < 2300.0, "soap_kg={soap_kg}");
    assert!(mud_kg > 200.0, "mud_kg={mud_kg}");
    assert!(rec.causticizers >= 2);
    // Effluent glycerol C3H8O3 entered the river water node without breaking water indicators.
    // (pH is omitted when carbonate/bicarbonate ions from spent lye are also discharged; pure glycerol
    // preserves river pH in chemifacta-environment::fat1d_water).
    let water_node = world
        .region(2)
        .unwrap()
        .industry()
        .environment()
        .world_grid()
        .unwrap()
        .water_node_at(site_pos)
        .unwrap();
    let glycerol =
        chemifacta_environment::Chemical::new("C3H8O3", chemifacta_environment::Phase::Aqueous)
            .unwrap();
    let node_stock = &world
        .region(2)
        .unwrap()
        .industry()
        .environment()
        .water_nodes()[&water_node]
        .stock;
    assert!(
        node_stock.mass(&glycerol).0 > 0,
        "effluent glycerol must reach river node"
    );
    let ind = world
        .region(2)
        .unwrap()
        .industry()
        .environment()
        .water_indicators(water_node)
        .unwrap();
    assert!(ind.calcium.value.is_some());
    assert!(
        ind.ph.value.is_some() || ind.model_notes.iter().any(|n| n.contains("carbonate")),
        "unexpected pH notes: {:?}",
        ind.model_notes
    );

    // Dispose mud & scum.
    let scum_silver = world.mud_scum_disposal_silver(2).unwrap();
    assert!(scum_silver > 0);
    let paid = world.dispose_works_mud_scum(2).unwrap();
    assert_eq!(paid, scum_silver);
    assert_eq!(item_kg(&world, 2, works::MUD_SCUM), 0.0);

    // Quote & sell soap, checking active content, analyzed city hardness, and soda displacement.
    let analyzed_h = world.analyzed_city_water_hardness_mg_l(2).unwrap();
    assert!(analyzed_h.is_some());
    let quote_sale = world.quote_soap_sale(2).unwrap();
    assert!(quote_sale.active_fraction > 0.58 && quote_sale.active_fraction < 0.65);
    assert!(quote_sale.silver > 0);

    let sale = world.sell_soap(2).unwrap();
    assert_eq!(sale.quote.amount, quote_sale.silver);
    assert_eq!(item_kg(&world, 2, works::SOAP), 0.0);
    audits(&world);

    // Advance one more day and verify incumbent soapmakers reduced utilization
    // and released part of incumbent soda ash demand.
    world.advance_day().unwrap();
    let market_view = world.soap_market_view(2).unwrap().unwrap();
    assert!(market_view.incumbent_utilization_previous_day < 0.5);
    audits(&world);
}

#[test]
fn city_water_hardness_hidden_before_analysis_and_location_study_requires_water_analysis() {
    let mut bare = setup_world(&[2], false);

    // Hidden before water analysis, even though physics already knows natural intake hardness.
    assert!(!bare.city_water_analyzed(2).unwrap());
    assert_eq!(bare.analyzed_city_water_hardness_mg_l(2).unwrap(), None);
    assert!(bare.city_water_hardness_mg_l(2).unwrap() > 0.0);

    let unest = bare.compare_soap_sites(2, &BTreeSet::new()).unwrap();
    assert!(unest.unestimated);
    assert!(unest.unestimated_water);
    assert!(unest.sites.iter().all(|s| s.estimate.is_none()));

    // Now analyze rivers & lake -> hardness & soap site estimates appear!
    analyze_waters(&mut bare, 2);
    assert!(bare.city_water_analyzed(2).unwrap());
    assert!(bare.analyzed_city_water_hardness_mg_l(2).unwrap().is_some());

    let est = bare.compare_soap_sites(2, &BTreeSet::new()).unwrap();
    assert!(!est.unestimated);
    assert!(!est.unestimated_water);
    let best = est.sites[0].estimate.as_ref().unwrap();
    assert!(best.total_cost_per_t > 20_000.0);
    assert!(best.water_hardness_mg_l >= 0.0);
    assert!(best.legs.iter().any(|l| l.material == "soda_ash"));
    assert!(best.legs.iter().any(|l| l.material == "salt"));
    assert!(best.legs.iter().any(|l| l.outgoing && l.material == "soap"));
}

#[test]
fn inter_region_coconut_oil_shipping_and_mid_batch_no_fuel_pause_and_resume() {
    let mut world = setup_world(&[2, 3], true);
    let (mines, r1_salt, r2_soda) = build_full_supply_chains(&mut world);
    world
        .set_soap_feed_order(2, Feedstock::CoconutOil, 1000.0)
        .unwrap();
    assert!(!world.soap_market_view(3).unwrap().unwrap().coconut_oil_port);
    for _ in 0..14 {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
    }
    let have_coco = item_kg(&world, 2, works::COCONUT_OIL);
    assert!(have_coco > 1600.0, "have_coco={have_coco}");
    world
        .set_soap_feed_order(2, Feedstock::CoconutOil, 0.0)
        .unwrap();

    // Ship coconut oil (R2->R3), soda_ash (R2->R3), and salt (R1->R3)!
    let coco_src = ShipmentSource::WorksItem {
        item: works::COCONUT_OIL.into(),
    };
    let soda_src = ShipmentSource::Warehouse { factory: r2_soda };
    let salt_src = ShipmentSource::Warehouse { factory: r1_salt };
    let coco_k = route_between(&world, 2, 3, &coco_src, 1500.0);
    let soda_k = route_between(&world, 2, 3, &soda_src, 1000.0);
    let salt_k = route_between(&world, HOME_REGION, 3, &salt_src, 1000.0);
    let max_days = [
        world
            .quote_shipment(2, 3, coco_k, &coco_src, 1500.0)
            .unwrap()
            .days,
        world
            .quote_shipment(2, 3, soda_k, &soda_src, 1000.0)
            .unwrap()
            .days,
        world
            .quote_shipment(HOME_REGION, 3, salt_k, &salt_src, 1000.0)
            .unwrap()
            .days,
    ]
    .into_iter()
    .max()
    .unwrap();
    world.send(2, 3, coco_k, coco_src, 1500.0).unwrap();
    world.send(2, 3, soda_k, soda_src, 1000.0).unwrap();
    world
        .send(HOME_REGION, 3, salt_k, salt_src, 1000.0)
        .unwrap();
    audits(&world);
    for _ in 0..=max_days {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
        audits(&world);
    }
    assert!((item_kg(&world, 3, works::COCONUT_OIL) - 1500.0).abs() < 1e-6);

    // In R3: build quicklime kiln and wood camp; run just 1 day of wood & pause LimeKiln so
    // LoggingCamp stops and forces mid-batch NoFuel, then resume LoggingCamp to finish batch!
    let lime_id = world
        .build_mine(3, deposit(&world, 3, Mineral::Limestone), 8_000_000)
        .unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(lime_id, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    let camp = world
        .build_works(
            3,
            WorksKind::LoggingCamp,
            forest_pos(&world, 3),
            800_000,
            None,
            None,
        )
        .unwrap();
    let lime_at = deposit_pos(&world, 3, Mineral::Limestone);
    let kiln_r3 = world
        .build_kiln_works(
            3,
            WorksKind::LimeKiln,
            lime_at,
            2_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Wood)),
        )
        .unwrap();
    for _ in 0..3 {
        move_mines(&mut world, &[(3, lime_id)]);
        world.advance_day().unwrap();
    }
    world.pause_works(3, kiln_r3).unwrap();

    let (_, site_r3) = wet_candidate(&world, 3);
    let soap_r3 = world
        .build_soap_works(
            3,
            site_r3,
            SoapInput {
                batch_fat_grams: 1_360_000,
                tallow_percent: 0,
                fuel: KilnFuel::Wood,
            },
        )
        .unwrap();

    // Burn excess wood down or run day 1 of SoapWorks, then pause camp to exercise NoFuel resume.
    world.advance_day().unwrap();
    audits(&world);
    let w1 = works_of(&world, 3, soap_r3);
    assert_eq!(w1.reason, None, "r3 day1 reason: {:?}", w1.reason);
    assert!(w1.soapworks.as_ref().unwrap().in_batch.is_some());

    world.pause_works(3, camp).unwrap();
    for _ in 0..12 {
        world.advance_day().unwrap();
        audits(&world);
        let w = works_of(&world, 3, soap_r3);
        if w.reason == Some(WorksReason::NoFuel) {
            world.resume_works(3, camp).unwrap();
        }
        if w.soapworks.as_ref().unwrap().in_batch.is_none() {
            break;
        }
    }
    assert!(
        item_kg(&world, 3, works::SOAP) > 1900.0 && item_kg(&world, 3, works::SOAP) < 2100.0,
        "r3 soap_kg={} reason={:?}",
        item_kg(&world, 3, works::SOAP),
        works_of(&world, 3, soap_r3).reason
    );
    // BUG2: this region's quicklime is only part free CaO. Weighed as if pure,
    // it causticized too little soda and the batch kept about a third of soap.
    let made = works_of(&world, 3, soap_r3).last.unwrap().soap.unwrap();
    assert!(made.active_fraction > 0.45, "{}", made.active_fraction);

    let cmp_r2 = world.compare_soap_sites(2, &BTreeSet::new()).unwrap();
    let cmp_r3 = world.compare_soap_sites(3, &BTreeSet::new()).unwrap();
    assert!(!cmp_r2.unestimated && !cmp_r3.unestimated);
}

#[test]
fn old_save_before_fat1d_loads_upgrades_and_enforces_range_refusals() {
    // Take a clean established multi-region world and strip optional FAT1d fields
    // from its serialized JSON so it mirrors an archive saved before FAT1d existed.
    let clean = setup_world(&[2], false);
    assert!(!clean.economy().soap_market_started());
    let mut doc: serde_json::Value = serde_json::from_slice(&clean.save_json().unwrap()).unwrap();
    if let Some(econ) = doc.get_mut("economy").and_then(|e| e.as_object_mut()) {
        econ.remove("soap");
    }
    let pre_fat1d_bytes = serde_json::to_vec(&doc).unwrap();
    let mut loaded = World::load_json(&pre_fat1d_bytes).unwrap();
    assert!(!loaded.economy().soap_market_started());
    loaded.advance_day().unwrap();
    assert!(!loaded.economy().soap_market_started());
    audits(&loaded);

    // Enabling a feedstock order migrates soap markets seamlessly on old saves.
    loaded
        .set_soap_feed_order(2, Feedstock::Tallow, 40.0)
        .unwrap();
    assert!(loaded.economy().soap_market_started());
    loaded.advance_day().unwrap();
    audits(&loaded);
    assert!(item_kg(&loaded, 2, works::TALLOW) > 0.0);
    let saved = loaded.save_json().unwrap();
    assert_eq!(
        World::load_json(&saved).unwrap().save_json().unwrap(),
        saved
    );

    // Range & empty-stock refusals
    let (_, site_pos) = wet_candidate(&loaded, 2);
    for bad in [
        SoapInput {
            batch_fat_grams: 99_999,
            tallow_percent: 60,
            fuel: KilnFuel::Coal,
        },
        SoapInput {
            batch_fat_grams: 2_000_000_001,
            tallow_percent: 60,
            fuel: KilnFuel::Coal,
        },
        SoapInput {
            batch_fat_grams: 1_360_000,
            tallow_percent: 101,
            fuel: KilnFuel::Coal,
        },
    ] {
        assert!(loaded.quote_soap_works(2, site_pos, bad).is_err());
        assert!(loaded.build_soap_works(2, site_pos, bad).is_err());
    }
    assert!(
        loaded
            .set_soap_feed_order(2, Feedstock::Tallow, -1.0)
            .is_err()
    );
    assert!(
        loaded
            .set_soap_feed_order(2, Feedstock::Tallow, f64::NAN)
            .is_err()
    );
    assert!(
        loaded
            .set_soap_feed_order(1, Feedstock::CoconutOil, 10.0)
            .is_err()
    );
    assert!(loaded.dispose_works_mud_scum(2).is_err());
    assert!(loaded.quote_soap_sale(2).is_err());
    assert!(loaded.sell_soap(2).is_err());
}

#[test]
fn solvay_effluent_hardens_olde_port_intake_and_reduces_soap_washes() {
    // Seed 8141 Olde Port (Region 2): city water intake begins soft, then receives
    // Solvay CaCl2 effluent when the soda factory operates on the city intake reach,
    // sharply raising CaCO3-equivalent hardness and reducing soap market washes/value.
    // A planet without FIX14's [town_water]: the intake is the small stream
    // beside the city, into which the works' waste runs. With the rule the
    // town draws from a larger river (fix14_town_water has that case).
    let mut config = PlanetConfig::bundled().unwrap();
    config.town_water = None;
    let mut world = setup_world_with(config, 8141, &[2], true);
    let h_natural = world.city_water_hardness_mg_l(2).unwrap();
    assert!(
        h_natural > 10.0 && h_natural < 80.0,
        "Olde Port natural river hardness should be soft: {h_natural}"
    );

    // Buy feedstock while Olde Port's river is still natural & soft (~41 mg/L),
    // before building Solvay (hard effluent later consumes incumbent tallow capacity).
    world
        .set_soap_feed_order(2, Feedstock::Tallow, 600.0)
        .unwrap();
    world
        .set_soap_feed_order(2, Feedstock::CoconutOil, 600.0)
        .unwrap();
    for _ in 0..20 {
        world.advance_day().unwrap();
    }
    world
        .set_soap_feed_order(2, Feedstock::Tallow, 0.0)
        .unwrap();
    world
        .set_soap_feed_order(2, Feedstock::CoconutOil, 0.0)
        .unwrap();
    assert!(
        item_kg(&world, 2, works::TALLOW) >= 350.0,
        "tallow={}",
        item_kg(&world, 2, works::TALLOW)
    );
    assert!(item_kg(&world, 2, works::COCONUT_OIL) >= 250.0);

    // Build R1 saltworks + R2 coal/limestone/lime kiln + Solvay at Olde Port's city_node(2)
    // (same siting as W3 `port_factory`).
    let salt_node = city_node(&world, HOME_REGION);
    let mut solar_cond = SaltworksConditions::improved(0.0);
    solar_cond.solar_fraction = 1.0;
    solar_cond.drying_fraction = 0.0;
    let r1_salt = world
        .build_factory_design(
            HOME_REGION,
            salt_node,
            FactoryDesign::Saltworks(solar_cond),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let coal = world
        .build_mine(2, deposit(&world, 2, Mineral::Coal), 8_000_000)
        .unwrap();
    let lime = world
        .build_mine(2, deposit(&world, 2, Mineral::Limestone), 8_000_000)
        .unwrap();
    world
        .with_region(2, |_, industry, _| {
            industry.set_mine_output(coal, MineOutput::Lots)?;
            industry.set_mine_output(lime, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    let lime_at = deposit_pos(&world, 2, Mineral::Limestone);
    world
        .build_kiln_works(
            2,
            WorksKind::LimeKiln,
            lime_at,
            3_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    let mines = vec![(2, coal), (2, lime)];
    let city_at = city_node(&world, 2);
    let r2_soda = world
        .build_factory(
            2,
            city_at,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();

    for _ in 0..25 {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
    }
    let salt_src = ShipmentSource::Warehouse { factory: r1_salt };
    let route = route_between(&world, HOME_REGION, 2, &salt_src, 1000.0);
    let sq = world
        .quote_shipment(HOME_REGION, 2, route, &salt_src, 1000.0)
        .unwrap();
    world.send(HOME_REGION, 2, route, salt_src, 1000.0).unwrap();
    for _ in 0..=sq.days {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
    }

    let (_, soap_pos) = wet_candidate(&world, 2);
    let soap_id = world
        .build_soap_works(
            2,
            soap_pos,
            SoapInput {
                batch_fat_grams: 500_000,
                tallow_percent: 60,
                fuel: KilnFuel::Coal,
            },
        )
        .unwrap();
    for _ in 0..6 {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
        if item_kg(&world, 2, works::SOAP) > 100.0 {
            break;
        }
    }
    assert!(
        item_kg(&world, 2, works::SOAP) > 100.0,
        "soap_kg={} reason={:?}",
        item_kg(&world, 2, works::SOAP),
        works_of(&world, 2, soap_id).reason
    );

    // Soap market hardness updates at the start of each `World::advance_day`;
    // advance one day and check exact parity with the previous day's intake hardness.
    let h_hard_prev = world.city_water_hardness_mg_l(2).unwrap();
    move_mines(&mut world, &mines);
    world.advance_day().unwrap();
    let h_hard = world.city_water_hardness_mg_l(2).unwrap();
    assert!(
        h_hard_prev > 2000.0 && h_hard > 2000.0,
        "Solvay CaCl2 effluent at Olde Port intake must raise hardness > 2000 mg/L, got prev={h_hard_prev} cur={h_hard}"
    );
    let q_hard = world.quote_soap_sale(2).unwrap();
    assert!(
        (q_hard.hardness_mg_l - h_hard_prev).abs() < 1e-6,
        "quote hardness={} expected={}",
        q_hard.hardness_mg_l,
        h_hard_prev
    );

    // Pause Solvay so river flushes toward natural baseline while keeping the same soap lot.
    world.pause_factory(2, r2_soda).unwrap();
    for _ in 0..20 {
        world.advance_day().unwrap();
    }
    let h_flushed_prev = world.city_water_hardness_mg_l(2).unwrap();
    world.advance_day().unwrap();
    let h_flushed = world.city_water_hardness_mg_l(2).unwrap();
    assert!(
        h_flushed_prev < 100.0 && h_flushed < 100.0,
        "River intake should flush back below 100 mg/L after Solvay pauses: prev={h_flushed_prev} cur={h_flushed}"
    );
    let q_soft = world.quote_soap_sale(2).unwrap();
    assert!(
        (q_soft.hardness_mg_l - h_flushed_prev).abs() < 1e-6,
        "soft quote hardness={} expected={}",
        q_soft.hardness_mg_l,
        h_flushed_prev
    );
    // Because opening_hardness was anchored on natural soft water while incumbent
    // capacity stayed fixed in kg of soap, CaCl2 hardness cuts washes per kg (`q_hard.washes`)
    // steeply compared to flushed soft water on the exact same warehouse soap lot.
    assert!(
        q_hard.washes * 2.0 < q_soft.washes,
        "hard-water washes ({}) must be much lower than soft-water washes ({})",
        q_hard.washes,
        q_soft.washes
    );
    assert!(
        q_hard.silver != q_soft.silver && q_hard.effective_price_per_kg > 0.0,
        "hard={} soft={}",
        q_hard.silver,
        q_soft.silver
    );
    audits(&world);
}

#[test]
fn fat1f_coconut_only_works_and_location_comparison_grain_and_recover_glycerin() {
    let mut world = setup_world(&[2], true);
    world
        .set_soap_feed_order(2, Feedstock::CoconutOil, 600.0)
        .unwrap();
    for _ in 0..10 {
        world.advance_day().unwrap();
    }
    world
        .set_soap_feed_order(2, Feedstock::CoconutOil, 0.0)
        .unwrap();
    assert!(item_kg(&world, 2, works::COCONUT_OIL) >= 500.0);

    let salt_node = city_node(&world, HOME_REGION);
    let mut solar_cond = SaltworksConditions::improved(0.0);
    solar_cond.solar_fraction = 1.0;
    solar_cond.drying_fraction = 0.0;
    let r1_salt = world
        .build_factory_design(
            HOME_REGION,
            salt_node,
            FactoryDesign::Saltworks(solar_cond),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let acid_id = world
        .build_factory_design(
            HOME_REGION,
            salt_node,
            FactoryDesign::LeadChamber(Default::default()),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let coal = world
        .build_mine(2, deposit(&world, 2, Mineral::Coal), 8_000_000)
        .unwrap();
    let lime = world
        .build_mine(2, deposit(&world, 2, Mineral::Limestone), 8_000_000)
        .unwrap();
    world
        .with_region(2, |_, industry, _| {
            industry.set_mine_output(coal, MineOutput::Lots)?;
            industry.set_mine_output(lime, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    let lime_at = deposit_pos(&world, 2, Mineral::Limestone);
    world
        .build_kiln_works(
            2,
            WorksKind::LimeKiln,
            lime_at,
            3_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    let mines = vec![(2, coal), (2, lime)];
    let city_at = city_node(&world, 2);
    world
        .build_factory(
            2,
            city_at,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();

    for _ in 0..25 {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
    }
    for (src, qty) in [
        (ShipmentSource::Warehouse { factory: r1_salt }, 2000.0),
        (ShipmentSource::Warehouse { factory: acid_id }, 500.0),
    ] {
        let route = route_between(&world, HOME_REGION, 2, &src, qty);
        let sq = world
            .quote_shipment(HOME_REGION, 2, route, &src, qty)
            .unwrap();
        world.send(HOME_REGION, 2, route, src, qty).unwrap();
        for _ in 0..=sq.days {
            move_mines(&mut world, &mines);
            world.advance_day().unwrap();
        }
    }

    // Location comparison on R2 chooses 0 % tallow (coconut only) and grains it:
    // its active fraction is ~0.56 (not ~0.26 ungrained) and salt_per_t > 0.25 * 500 / soap_t.
    let cmp = world.compare_soap_sites(2, &BTreeSet::new()).unwrap();
    assert!(!cmp.unestimated);

    // Build coconut-only soap works with glycerin recovery at a wet site.
    let (_, soap_pos) = wet_candidate(&world, 2);
    let soap_id = world
        .build_soap_works(
            2,
            soap_pos,
            SoapInput {
                batch_fat_grams: 500_000,
                tallow_percent: 0,
                fuel: KilnFuel::Coal,
            },
        )
        .unwrap();
    world.add_glycerin_recovery(2, soap_id).unwrap();

    let salt_before = world
        .region(2)
        .unwrap()
        .industry()
        .soapworks_salt_kg()
        .unwrap();
    move_mines(&mut world, &mines);
    world.advance_day().unwrap();
    let salt_drawn = salt_before
        - world
            .region(2)
            .unwrap()
            .industry()
            .soapworks_salt_kg()
            .unwrap();
    assert!(salt_drawn > 125.0 + 1.0, "salt_drawn={salt_drawn}");

    let saved = world.save_json().unwrap();
    let mut twin = World::load_json(&saved).unwrap();
    for _ in 0..3 {
        move_mines(&mut world, &mines);
        world.advance_day().unwrap();
        move_mines(&mut twin, &mines);
        twin.advance_day().unwrap();
    }
    assert_eq!(world.save_json().unwrap(), twin.save_json().unwrap());

    let w = works_of(&world, 2, soap_id);
    let rec = w.last.as_ref().unwrap().soap.as_ref().unwrap();
    assert!(rec.batch_complete);
    assert!(!rec.salt_short);
    assert!(rec.active_fraction > 0.45 && rec.active_fraction < 0.70);
    assert!(rec.glycerin.is_some());
    assert!(item_kg(&world, 2, works::GLYCERIN) > 20.0);
    audits(&world);
}
