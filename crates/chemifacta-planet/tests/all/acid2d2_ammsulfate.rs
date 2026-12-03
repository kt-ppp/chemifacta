//! ACID2d-2 planet integration tests:
//! - Forwarding of scrubber, split tar/liquor disposal, ammonium sulfate works,
//!   Leblanc HCl absorber, and parameterized fertilizer sales
//! - Planet-level conservation (N, S, Cl, C, H2O, mass) and old-save deserialization
//! - Location comparison gating (`NoCokeOvens`, `NoLiquorAnalysis`, `NoPhosphateAnalysis`)
//!   and distinct optimal site rankings for `superphosphate` vs `ammonium_sulfate`

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::fertilizer::Amounts;
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        FactoryDesign, FactorySize, LeadChamberPilotConditions, ShipmentSource,
        mine::MineOutput,
        works::{
            self, AMMONIUM_SULFATE, AmmoniumSulfateInput, HYDROCHLORIC_ACID, KilnForm, KilnFuel,
            LIQUOR, QUICKLIME, SUPERPHOSPHATE, TAR, WorksKind,
        },
    },
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{Mineral, Position};

const SEED: u64 = 0x4143_4944;

fn survey_all(world: &mut World, n: RegionNumber) {
    let fresh = world.config().generate_region(world.seed(), n).unwrap();
    let k = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(n, |r, industry, _| {
            for rep in k.reports() {
                industry.apply_survey(r, rep.clone())?;
            }
            Ok(())
        })
        .unwrap();
}

fn setup_world(establish: &[RegionNumber]) -> World {
    let mut eco = Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 800_000_000, "ACID2d-2 planet capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, eco).unwrap();
    survey_all(&mut world, HOME_REGION);
    for &n in establish {
        world.send_expedition(n).unwrap();
        while world.knowledge().region(n).unwrap().report.is_none() {
            world.advance_day().unwrap();
        }
        world.establish(n, BaseKind::FactorySite).unwrap();
        survey_all(&mut world, n);
    }
    world
}

fn city_node(world: &World, n: RegionNumber) -> (chemifacta_logistics::NodeId, Position) {
    let r = world.region(n).unwrap().region();
    let map = PublicScenario::build(r, r.knowledge()).unwrap();
    let pos = r.truth().cities()[0].position;
    let id = map
        .network
        .nodes()
        .values()
        .find(|nd| nd.position == pos)
        .unwrap()
        .id;
    (id, pos)
}

fn ship_acid_r1_to_r3(world: &mut World, acid_factory: u64, kg: f64) {
    let routes = world.config().routes.clone();
    let mut dist: BTreeMap<RegionNumber, u32> = BTreeMap::from([(HOME_REGION, 0)]);
    let mut best: BTreeMap<RegionNumber, (u32, RegionNumber, RouteKind)> = BTreeMap::new();
    for _ in 0..routes.len() {
        for r in &routes {
            if let Some(&d) = dist.get(&r.a) {
                let nd = d + r.distance_km;
                if dist.get(&r.b).is_none_or(|&old| nd < old) {
                    dist.insert(r.b, nd);
                    best.insert(r.b, (nd, r.a, r.kind));
                }
            }
            if let Some(&d) = dist.get(&r.b) {
                let nd = d + r.distance_km;
                if dist.get(&r.a).is_none_or(|&old| nd < old) {
                    dist.insert(r.a, nd);
                    best.insert(r.a, (nd, r.b, r.kind));
                }
            }
        }
    }
    let mut hops = Vec::new();
    let mut cur = 3;
    while cur != HOME_REGION {
        let &(_, prev, kind) = best.get(&cur).unwrap();
        hops.push((prev, cur, kind));
        cur = prev;
    }
    hops.reverse();
    for (idx, (u, v, kind)) in hops.into_iter().enumerate() {
        let src = if idx == 0 {
            ShipmentSource::Warehouse {
                factory: acid_factory,
            }
        } else {
            ShipmentSource::Depot {
                cargo: "sulfuric_acid".to_owned(),
            }
        };
        world.send(u, v, kind, src, kg).unwrap();
        while !world.network().shipments().is_empty() {
            world.advance_day().unwrap();
            check_planet_conservation(world);
        }
    }
}

fn check_planet_conservation(world: &World) {
    assert!(
        world.conservation_audit().unwrap().balanced,
        "planet conservation audit failed"
    );
    for (&n, s) in world.regions() {
        let m = s.industry().conservation_audit(s.region()).unwrap();
        assert!(m.balanced, "region {n} regional audit failed: {m:?}");
        let w = s.industry().works_audit().unwrap();
        assert!(w.balanced, "region {n} works audit failed: {w:?}");
    }
}

#[test]
fn planet_forwards_scrubber_as_works_hcl_absorber_and_fertilizer_sales() {
    let mut world = setup_world(&[3]);
    let (r1_city, _) = city_node(&world, HOME_REGION);
    let (_, r3_pos) = city_node(&world, 3);

    // Lead chamber in R1 (H2SO4 for shipping) + Coal mine in R3 (Coke Ovens feedstock).
    let acid_id = world
        .build_factory_design(
            HOME_REGION,
            r1_city,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let coal_dep = world
        .region(3)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == Mineral::Coal)
        .unwrap()
        .id;
    let coal_mine = world.build_mine(3, coal_dep, 25_000_000).unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(coal_mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();

    // 1. Coke ovens + retrofit scrubber in R3 + split disposal
    let oven_id = world
        .build_works(3, WorksKind::CokeOvens, r3_pos, 20_000_000, None, None)
        .unwrap();
    let scrub_cost = world.add_scrubber(3, oven_id).unwrap();
    assert!(scrub_cost > 0);
    for _ in 0..5 {
        world.advance_day().unwrap();
        world
            .with_region(3, |_, industry, _| {
                let _ = industry.move_mine_yard_to_depot(coal_mine);
                Ok(())
            })
            .unwrap();
        check_planet_conservation(&world);
    }
    let liq_kg = world
        .region(3)
        .unwrap()
        .industry()
        .works_item_kg(LIQUOR)
        .unwrap();
    let oven_state = &world.region(3).unwrap().industry().works()[&oven_id];
    assert!(
        liq_kg > 100.0,
        "expected LIQUOR > 100, got {liq_kg}; oven={oven_state:?}"
    );
    let tar_silver = world.dispose_works_tar(3).unwrap();
    assert!(tar_silver > 0);
    assert_eq!(
        world
            .region(3)
            .unwrap()
            .industry()
            .works_item_kg(TAR)
            .unwrap(),
        0.0
    );
    let liq_kg = world
        .region(3)
        .unwrap()
        .industry()
        .works_item_kg(LIQUOR)
        .unwrap();
    let oven_state = &world.region(3).unwrap().industry().works()[&oven_id];
    assert!(
        liq_kg > 100.0,
        "expected LIQUOR > 100, got {liq_kg}; oven={oven_state:?}"
    );

    // Ship chamber acid R1 -> R3 for AS saturator.
    ship_acid_r1_to_r3(&mut world, acid_id, 6_000.0);

    // 2. Ammonium sulfate works in R3 + sell in R3 nitrogen market
    let as_id = world
        .build_ammonium_sulfate_works(
            3,
            r3_pos,
            500_000,
            AmmoniumSulfateInput {
                fuel: KilnFuel::Coal,
                feed: Default::default(),
            },
        )
        .unwrap();
    assert!(as_id > 0);
    for _ in 0..4 {
        world.advance_day().unwrap();
        check_planet_conservation(&world);
    }
    let as_kg = world
        .region(3)
        .unwrap()
        .industry()
        .works_item_kg(AMMONIUM_SULFATE)
        .unwrap();
    assert!(as_kg > 50.0, "expected crystallized AS, got {as_kg}");
    let q = world.quote_fertilizer_for(3, AMMONIUM_SULFATE).unwrap();
    assert!(q.silver > 0 && (q.effective_n_kg / q.total_mass_kg) > 0.19);
    let sale = world.sell_fertilizer_for(3, AMMONIUM_SULFATE).unwrap();
    assert!(sale.quote.amount > 0);
    assert_eq!(
        world
            .region(3)
            .unwrap()
            .industry()
            .works_item_kg(AMMONIUM_SULFATE)
            .unwrap(),
        0.0
    );
    let _ = SUPERPHOSPHATE;

    // 3. Leblanc soda factory + HCl absorber in R1
    let leb_id = world
        .build_factory_design(
            HOME_REGION,
            r1_city,
            FactoryDesign::Soda {
                route: SodaRoute::Leblanc,
                settings: Box::new(SodaSettings {
                    fuel_model_revision: 3,
                    ..SodaSettings::default()
                }),
            },
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let abs_silver = world.add_hcl_absorber(HOME_REGION, leb_id).unwrap();
    assert!(abs_silver > 0);
    for _ in 0..3 {
        world.advance_day().unwrap();
        check_planet_conservation(&world);
    }
    let hcl_kg = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .works_item_kg(HYDROCHLORIC_ACID)
        .unwrap();
    assert!(
        hcl_kg > 10.0,
        "expected recovered HCl in warehouse, got {hcl_kg}"
    );
    let hcl_amt = Amounts::of(
        world
            .region(HOME_REGION)
            .unwrap()
            .industry()
            .works_store()
            .get(HYDROCHLORIC_ACID)
            .unwrap(),
    )
    .unwrap();
    assert!((hcl_amt.h_plus - hcl_amt.cl_minus).abs() < 1e-3);

    // Save/load roundtrip preserves scrubber, AS saturator state, and HCl absorber.
    let saved = world.save_json().unwrap();
    let mut loaded = World::load_json(&saved).unwrap();
    world.advance_day().unwrap();
    loaded.advance_day().unwrap();
    assert_eq!(world.save_json().unwrap(), loaded.save_json().unwrap());
}

#[test]
fn fertilizer_location_comparison_gates_on_analysis_and_ranks_distinct_sites() {
    let mut world = setup_world(&[]);
    let none = BTreeSet::new();

    let ssp_un = world
        .compare_superphosphate_sites(HOME_REGION, &none)
        .unwrap();
    assert!(ssp_un.unestimated);
    assert_eq!(
        ssp_un.unestimated_reason,
        FertilizerUnestimated::NoPhosphateAnalysis
    );

    let as_no_ovens = world
        .compare_ammonium_sulfate_sites(HOME_REGION, &none, &none)
        .unwrap();
    assert!(as_no_ovens.unestimated);
    assert_eq!(
        as_no_ovens.unestimated_reason,
        FertilizerUnestimated::NoCokeOvens
    );

    // Pick a candidate far from the city and build coke ovens there!
    let r1 = world.region(HOME_REGION).unwrap();
    let city_pos = r1.region().truth().cities()[0].position;
    let cands = r1.industry().site_candidates(r1.region()).unwrap();
    let dist = |a: Position, b: Position| {
        (f64::from(a.x_m) - f64::from(b.x_m)).hypot(f64::from(a.z_m) - f64::from(b.z_m))
    };
    let far_pos = cands
        .iter()
        .max_by(|(_, a), (_, b)| dist(*a, city_pos).total_cmp(&dist(*b, city_pos)))
        .unwrap()
        .1;

    world
        .build_works(
            HOME_REGION,
            WorksKind::CokeOvens,
            far_pos,
            20_000_000,
            None,
            None,
        )
        .unwrap();

    let as_un = world
        .compare_ammonium_sulfate_sites(HOME_REGION, &none, &none)
        .unwrap();
    assert!(as_un.unestimated);
    assert_eq!(
        as_un.unestimated_reason,
        FertilizerUnestimated::NoLiquorAnalysis
    );

    let mut analyzed = BTreeSet::new();
    analyzed.insert("phosphate_rock".into());
    analyzed.insert("ammonia_liquor".into());

    let ssp = world
        .compare_superphosphate_sites(HOME_REGION, &analyzed)
        .unwrap();
    assert!(!ssp.unestimated);
    let best_ssp = ssp.sites[0].clone();
    assert!(best_ssp.estimate.is_some());

    let ams = world
        .compare_ammonium_sulfate_sites(HOME_REGION, &analyzed, &none)
        .unwrap();
    assert!(!ams.unestimated);
    let best_as = ams.sites[0].clone();
    assert!(best_as.estimate.is_some());

    assert!(
        dist(best_as.position, far_pos) <= dist(best_ssp.position, far_pos),
        "AS optimal site ({:?}) should stay closer to coke ovens ({far_pos:?}) than SSP optimal site ({:?})",
        best_as.position,
        best_ssp.position
    );
}

/// BUG2: the ammonium sulfate location comparison weighs quicklime by its
/// free CaO (`reagent_estimate`), matching a steady day of the works.
#[test]
fn ammonium_sulfate_comparison_weighs_quicklime_by_free_cao_matching_works_day() {
    let mut world = setup_world(&[3]);
    let (r1_city, _) = city_node(&world, HOME_REGION);
    let (_, r3_pos) = city_node(&world, 3);

    let acid_id = world
        .build_factory_design(
            HOME_REGION,
            r1_city,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions::default()),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let (coal_dep, lime_dep, lime_pos) = {
        let truth = world.region(3).unwrap().region().truth();
        let coal_dep = truth
            .deposits()
            .iter()
            .find(|d| d.mineral == Mineral::Coal)
            .unwrap()
            .id;
        let lime = truth
            .deposits()
            .iter()
            .find(|d| d.mineral == Mineral::Limestone)
            .unwrap();
        (coal_dep, lime.id, lime.position)
    };
    let coal_mine = world.build_mine(3, coal_dep, 80_000_000).unwrap();
    let lime_mine = world.build_mine(3, lime_dep, 10_000_000).unwrap();
    world
        .with_region(3, |_, industry, _| {
            industry.set_mine_output(coal_mine, MineOutput::Lots)?;
            industry.set_mine_output(lime_mine, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();

    let oven_id = world
        .build_works(3, WorksKind::CokeOvens, r3_pos, 60_000_000, None, None)
        .unwrap();
    world.add_scrubber(3, oven_id).unwrap();
    world
        .build_kiln_works(
            3,
            WorksKind::LimeKiln,
            lime_pos,
            3_000_000,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();

    let move_r3_mines = |w: &mut World| {
        w.with_region(3, |_, industry, _| {
            for m in [coal_mine, lime_mine] {
                if industry.mine_yard(m).is_some() || industry.mine_seam_yard(m).is_some() {
                    industry.move_mine_yard_to_depot(m)?;
                }
            }
            Ok(())
        })
        .unwrap();
    };
    for _ in 0..12 {
        move_r3_mines(&mut world);
        world.advance_day().unwrap();
    }
    ship_acid_r1_to_r3(&mut world, acid_id, 6_000.0);
    // Pause coke ovens so held liquor matches the representative liquor in the
    // comparison, and keep impure quicklime in the warehouse.
    world.pause_works(3, oven_id).unwrap();
    let free_share = works::free_lime_share(
        world
            .region(3)
            .unwrap()
            .industry()
            .works_store()
            .get(QUICKLIME)
            .unwrap(),
    )
    .unwrap();
    assert!(
        free_share > 0.4 && free_share < 0.90,
        "free_share={free_share}"
    );

    let analyzed: BTreeSet<String> = ["ammonia_liquor".into()].into();
    let none = BTreeSet::new();
    let cmp = world
        .compare_ammonium_sulfate_sites(3, &analyzed, &none)
        .unwrap();
    let est = cmp
        .sites
        .iter()
        .find(|s| s.position == r3_pos)
        .and_then(|s| s.estimate.as_ref())
        .expect("AS estimate at r3_pos");
    let est_lime_per_t = est
        .legs
        .iter()
        .find(|l| l.material == "quicklime")
        .unwrap()
        .kg_per_t;

    let as_id = world
        .build_ammonium_sulfate_works(
            3,
            r3_pos,
            2_000_000,
            AmmoniumSulfateInput {
                fuel: KilnFuel::Coal,
                feed: Default::default(),
            },
        )
        .unwrap();
    for _ in 0..8 {
        move_r3_mines(&mut world);
        world.advance_day().unwrap();
        check_planet_conservation(&world);
    }
    let rec = world.region(3).unwrap().industry().works()[&as_id]
        .last
        .as_ref()
        .unwrap()
        .ammonium_sulfate
        .as_ref()
        .unwrap();
    assert!(rec.quicklime_kg > 0.0 && rec.crystallized_kg > 0.0);
    assert!(
        (rec.liquor_kg - 2000.0).abs() < 1e-3,
        "liquor_kg={}",
        rec.liquor_kg
    );
    let actual_lime_per_t = rec.quicklime_kg / rec.crystallized_kg * 1000.0;
    assert!(
        (est_lime_per_t / actual_lime_per_t - 1.0).abs() < 0.02,
        "estimate {est_lime_per_t} vs actual {actual_lime_per_t} (free_share={free_share})"
    );
}
