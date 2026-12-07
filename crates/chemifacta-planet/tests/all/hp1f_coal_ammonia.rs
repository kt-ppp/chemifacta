//! HP1f-1.1 planet-layer tests: the ammonia works on its own coal synthesis
//! gas in region 3 (coke from its coke ovens, boiler coal from its mine,
//! soda ash from region 2 and its own quicklime), with conservation, its
//! stoppages, determinism and saves, and the coal location comparison.
use crate::cpu_time::CpuTimer;
use std::collections::BTreeSet;

use crate::elec2d_works::{audits, item_kg, works_of};
use chemifacta_economy::{
    Economy, LedgerCategory,
    regional::{
        FactoryDesign, FactorySize, RegionalError, ShipmentSource,
        mine::MineOutput,
        works::{
            self, AmmoniaLimit, AmmoniaWorksInput, CompressorDrive, HydrogenSource, KilnForm,
            KilnFuel, WorksKind, WorksReason, WorksRefusal,
        },
    },
};
use chemifacta_industry::{saltworks::SaltworksConditions, scenario::fully_surveyed_knowledge};
use chemifacta_planet::*;
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::{DepositId, Mineral, Position};

const SEED: u64 = 0x4348_454d;
const COAL_SAMPLE: &str = "coal:usbm-b510-390";

fn surveyed(world: &mut World, n: RegionNumber) {
    if n != HOME_REGION {
        world.send_expedition(n).unwrap();
        while world.knowledge().region(n).unwrap().report.is_none() {
            world.advance_day().unwrap();
        }
        world.establish(n, BaseKind::FactorySite).unwrap();
    }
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

pub(crate) fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "HP1f test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    for n in [HOME_REGION, 2, 3] {
        surveyed(&mut world, n);
    }
    world
}

pub(crate) fn deposit(world: &World, n: RegionNumber, mineral: Mineral) -> (DepositId, Position) {
    let d = world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap();
    (d.id, d.position)
}

/// The candidate point of region `n` with the most river water.
pub(crate) fn wettest(world: &World, n: RegionNumber) -> (chemifacta_logistics::NodeId, Position) {
    let s = world.region(n).unwrap();
    let env = s.industry().environment();
    let grid = env.world_grid().unwrap();
    s.industry()
        .site_candidates(s.region())
        .unwrap()
        .into_iter()
        .filter_map(|(id, p)| {
            let wn = grid.water_node_at(p)?;
            let w = env.water_nodes().get(&wn)?.stock.water_mass().0;
            Some((w, std::cmp::Reverse(id.0), id, p))
        })
        .max_by_key(|x| (x.0, x.1))
        .map(|x| (x.2, x.3))
        .unwrap()
}

pub(crate) struct Chains {
    mines: Vec<(RegionNumber, u64)>,
}

pub(crate) fn step(world: &mut World, chains: &Chains) {
    for &(n, id) in &chains.mines {
        world
            .with_region(n, |_, industry, _| {
                if industry.mine_yard(id).is_some() || industry.mine_seam_yard(id).is_some() {
                    industry.move_mine_yard_to_depot(id)?;
                }
                Ok(())
            })
            .unwrap();
    }
    world.advance_day().unwrap();
    audits(world);
}

fn mine(world: &mut World, n: RegionNumber, mineral: Mineral, grams: u64) -> u64 {
    let id = world
        .build_mine(n, deposit(world, n, mineral).0, grams)
        .unwrap();
    world
        .with_region(n, |_, industry, _| {
            industry.set_mine_output(id, MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    id
}

fn lime_kiln(world: &mut World, n: RegionNumber, grams: u64) -> u64 {
    let at = deposit(world, n, Mineral::Limestone).1;
    world
        .build_kiln_works(
            n,
            WorksKind::LimeKiln,
            at,
            grams,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap()
}

pub(crate) fn send(
    world: &mut World,
    chains: &Chains,
    from: u8,
    to: u8,
    src: ShipmentSource,
    kg: f64,
) {
    let route = [RouteKind::Road, RouteKind::Sea]
        .into_iter()
        .find(|&k| {
            world
                .quote_shipment(from.into(), to.into(), k, &src, kg)
                .is_ok()
        })
        .unwrap();
    let days = world
        .quote_shipment(from.into(), to.into(), route, &src, kg)
        .unwrap()
        .days;
    world.send(from.into(), to.into(), route, src, kg).unwrap();
    for _ in 0..=days {
        step(world, chains);
    }
}

/// Region 2's soda ash shipped to region 3, whose coal mine, limestone,
/// lime kiln and coke ovens run.
pub(crate) fn coal_supplies() -> (World, Chains) {
    let mut world = planet();
    world
        .build_factory_design(
            HOME_REGION,
            wettest(&world, HOME_REGION).0,
            FactoryDesign::Saltworks(SaltworksConditions::improved(0.85)),
            FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let r2_coal = mine(&mut world, 2, Mineral::Coal, 8_000_000);
    let r2_lime = mine(&mut world, 2, Mineral::Limestone, 8_000_000);
    lime_kiln(&mut world, 2, 3_000_000);
    let node = wettest(&world, 2).0;
    let soda = world
        .build_factory(
            2,
            node,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
        )
        .unwrap();
    let r3_coal = mine(&mut world, 3, Mineral::Coal, 12_000_000);
    let r3_lime = mine(&mut world, 3, Mineral::Limestone, 6_000_000);
    lime_kiln(&mut world, 3, 2_000_000);
    let chains = Chains {
        mines: vec![(2, r2_coal), (2, r2_lime), (3, r3_coal), (3, r3_lime)],
    };
    for _ in 0..25 {
        step(&mut world, &chains);
    }
    let source = ShipmentSource::Warehouse { factory: soda };
    let held = world
        .region(2)
        .unwrap()
        .industry()
        .shipment_micrograms(&source)
        .unwrap()
        .1 as f64
        / 1e9;
    assert!(held > 100.0, "soda ash {held} kg");
    send(&mut world, &chains, 2, 3, source, (held * 0.99).min(3000.0));
    (world, chains)
}

fn coal_input(drive: CompressorDrive) -> AmmoniaWorksInput {
    AmmoniaWorksInput {
        pressure_atm: 200,
        bed_c: 500,
        drive,
        source: HydrogenSource::Coal,
        nitrogen_source: Default::default(),
    }
}

fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

#[test]
fn the_coal_works_runs_on_its_own_gas_with_conservation_and_determinism() {
    let (mut world, chains) = coal_supplies();
    let site = wettest(&world, 3).1;
    let quote = world
        .quote_ammonia_works(3, site, 100_000, coal_input(CompressorDrive::Steam))
        .unwrap();
    // 10,000,000 silver per t a day against the electrolytic 8,000,000.
    let electrolytic = world
        .quote_ammonia_works(
            3,
            site,
            100_000,
            AmmoniaWorksInput {
                source: HydrogenSource::Electrolysis,
                ..coal_input(CompressorDrive::Steam)
            },
        )
        .unwrap();
    assert!(quote.construction_silver > electrolytic.construction_silver + 150_000);
    assert!(quote.upkeep_per_day > electrolytic.upkeep_per_day);
    let plant = world
        .build_ammonia_works(3, site, 100_000, coal_input(CompressorDrive::Steam))
        .unwrap();
    // The source cannot be changed.
    let e = world
        .set_ammonia_works(
            3,
            plant,
            AmmoniaWorksInput {
                source: HydrogenSource::Electrolysis,
                ..coal_input(CompressorDrive::Steam)
            },
        )
        .unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidAmmoniaConditions), "{e:?}");
    // No coke yet.
    step(&mut world, &chains);
    assert_eq!(works_of(&world, 3, plant).reason, Some(WorksReason::NoCoke));
    let ovens_at = deposit(&world, 3, Mineral::Coal).1;
    let ovens = world
        .build_works(3, WorksKind::CokeOvens, ovens_at, 2_000_000, None, None)
        .unwrap();
    let mut record = None;
    for _ in 0..12 {
        step(&mut world, &chains);
        let w = works_of(&world, 3, plant);
        if let Some(last) = &w.last
            && let Some(a) = &last.ammonia
            && a.limit.is_none()
            && w.reason.is_none()
        {
            record = Some(a.clone());
            break;
        }
    }
    let record = record.unwrap_or_else(|| {
        panic!("a full day: {:?}", works_of(&world, 3, plant));
    });
    let coal = record.coal_gas.clone().unwrap();
    let per_t = coal.coke_kg / record.ammonia_kg;
    println!(
        "coal works per t NH3: coke {:.3} t, boiler coal {:.3} t, wash water {:.0} t, river {:.0} t, copper liquor NH3 {:.1} kg, soda ash {:.1} kg, lime {:.1} kg, engine steam {:.2} t",
        per_t,
        record.coal_kg / record.ammonia_kg,
        coal.wash_water_kg / record.ammonia_kg,
        record.water_t * 1000.0 / record.ammonia_kg,
        coal.copper_makeup_kg / record.ammonia_kg * 1000.0,
        coal.soda_ash_kg / record.ammonia_kg * 1000.0,
        coal.quicklime_kg / record.ammonia_kg * 1000.0,
        record.steam_t * 1000.0 / record.ammonia_kg,
    );
    assert!((record.ammonia_kg - 100.0).abs() < 0.5, "{record:?}");
    assert!((1.5..2.0).contains(&per_t), "coke {per_t}");
    assert!(record.hydrogen_kg == 0.0 && record.coal_kg > 0.0 && record.steam_t > 0.0);
    assert!(coal.soda_ash_kg > 0.0 && coal.quicklime_kg > 0.0 && coal.caustic_kg == 0.0);
    assert!(
        (coal.copper_makeup_kg / record.ammonia_kg - 0.005 / 0.995).abs() < 1e-3,
        "{coal:?}"
    );
    let liquid = item_kg(&world, 3, works::LIQUID_AMMONIA);
    assert!(liquid >= record.ammonia_kg - 1e-3, "{liquid}");
    audits(&world);
    // BUG2: the location comparison weighs the soda ash and quicklime as the
    // works does (the quicklime by region 3's free CaO).
    let lab: BTreeSet<String> = [COAL_SAMPLE.to_owned()].into();
    let study = world
        .compare_coal_ammonia_sites(3, PowerMode::Steam, &lab)
        .unwrap();
    let estimate = study
        .sites
        .iter()
        .filter_map(|s| s.estimate.as_ref())
        .find(|e| {
            e.legs
                .iter()
                .any(|l| l.material == "quicklime" && l.source.region == 3)
        })
        .expect("an estimate with region 3's quicklime");
    for (material, drawn_kg) in [
        ("quicklime", coal.quicklime_kg),
        ("soda_ash", coal.soda_ash_kg),
    ] {
        let leg = estimate
            .legs
            .iter()
            .find(|l| l.material == material)
            .unwrap();
        let actual = drawn_kg / record.ammonia_kg * 1000.0;
        println!(
            "{material} per t NH3: estimate {} actual {actual}",
            leg.kg_per_t
        );
        assert!(
            (leg.kg_per_t / actual - 1.0).abs() < 0.02,
            "{material}: estimate {} actual {actual}",
            leg.kg_per_t
        );
    }
    // Less coke than a day's: the day is cut.
    world.pause_works(3, ovens).unwrap();
    let mut cut = None;
    for _ in 0..40 {
        step(&mut world, &chains);
        let w = works_of(&world, 3, plant);
        if w.reason == Some(WorksReason::NoCoke) {
            break;
        }
        if let Some(a) = w.last.and_then(|r| r.ammonia)
            && a.limit == Some(AmmoniaLimit::Coke)
        {
            cut = Some(a);
        }
    }
    assert_eq!(works_of(&world, 3, plant).reason, Some(WorksReason::NoCoke));
    if let Some(a) = cut {
        assert!(a.ammonia_kg < 100.0);
    }
    // The catalyst is replaced with the shift catalyst's price.
    let silver = world.replace_ammonia_catalyst(3, plant).unwrap_or_default();
    assert!(silver > 0);
    audits(&world);
    // Save and load, and the same steps again give the same world.
    let bytes = world.save_json().unwrap();
    let mut again = World::load_json(&bytes).unwrap();
    assert_eq!(again.save_json().unwrap(), bytes);
    world.resume_works(3, ovens).unwrap();
    again.resume_works(3, ovens).unwrap();
    for _ in 0..4 {
        step(&mut world, &chains);
        step(&mut again, &chains);
    }
    assert_eq!(again.save_json().unwrap(), world.save_json().unwrap());
}

#[test]
fn the_coal_comparison_favours_the_coalfield_and_needs_the_coke_known() {
    let world = planet();
    let lab: BTreeSet<String> = [COAL_SAMPLE.to_owned()].into();
    let unknown = world
        .compare_coal_ammonia_sites(3, PowerMode::Steam, &BTreeSet::new())
        .unwrap();
    assert!(unknown.unestimated && unknown.coke_unknown);
    assert!(
        unknown
            .sites
            .iter()
            .all(|s| s.estimate.is_none() && s.shortage.is_none())
    );
    let started = CpuTimer::start();
    let c = world
        .compare_coal_ammonia_sites(3, PowerMode::Steam, &lab)
        .unwrap();
    println!("comparison in {:?}", started.elapsed());
    assert!(!c.unestimated && !c.coke_unknown);
    let coal_at = deposit(&world, 3, Mineral::Coal).1;
    let km = |p: Position| {
        let (dx, dz) = (
            f64::from(p.x_m) - f64::from(coal_at.x_m),
            f64::from(p.z_m) - f64::from(coal_at.z_m),
        );
        (dx * dx + dz * dz).sqrt() / 1000.0
    };
    let costed: Vec<(&CoalAmmoniaSite, &CoalAmmoniaEstimate)> = c
        .sites
        .iter()
        .filter_map(|s| s.estimate.as_ref().map(|e| (s, e)))
        .collect();
    assert!(costed.len() > 3, "{}", costed.len());
    for (s, e) in costed.iter().take(5) {
        println!(
            "site {} {:.0} km from the coal: {:.0} silver/t (coke {:.2} t, coal {:.2} t, drive {:?}, transport {:.0})",
            s.site,
            km(s.position),
            e.total_cost_per_t,
            e.coke_t_per_t,
            e.coal_t_per_t,
            e.works.drive,
            e.costs
                .iter()
                .filter(|(k, _)| k.starts_with("transport:"))
                .map(|(_, v)| v)
                .sum::<f64>(),
        );
    }
    // A point alone without an estimate says what it lacks: the day's river
    // water (about 320 t a day at this size) or a road.
    let mut needs = Vec::new();
    let mut roadless = 0;
    for s in &c.sites {
        match s.shortage {
            Some(CoalSiteShortage::RiverWater { need_t_per_day }) => needs.push(need_t_per_day),
            Some(CoalSiteShortage::Road) => roadless += 1,
            // With steam, only a point on water cannot be built on.
            Some(CoalSiteShortage::NoPlace) | None => {}
        }
        // A point has either an estimate or its reason.
        assert!(s.estimate.is_some() != s.shortage.is_some(), "{s:?}");
    }
    println!(
        "{} costed, {} short of river water ({:?} t), {roadless} without a road, of {}",
        costed.len(),
        needs.len(),
        needs.first(),
        c.sites.len()
    );
    assert!(!needs.is_empty());
    assert!(
        needs.iter().all(|t| (200.0..500.0).contains(t)),
        "{needs:?}"
    );
    // The cheapest point is nearer the coalfield than the middle point.
    let best = costed[0];
    let mut distances: Vec<f64> = costed.iter().map(|(s, _)| km(s.position)).collect();
    distances.sort_by(f64::total_cmp);
    let median = distances[distances.len() / 2];
    assert!(
        km(best.0.position) < median,
        "best {:.0} km, median {median:.0} km",
        km(best.0.position)
    );
    let farthest = costed
        .iter()
        .max_by(|a, b| km(a.0.position).total_cmp(&km(b.0.position)))
        .unwrap();
    assert!(farthest.1.total_cost_per_t > best.1.total_cost_per_t);
    // Costs add up and the legs carry the coke and the coal.
    let e = best.1;
    let sum: f64 = e.costs.values().sum();
    assert!((sum - e.total_cost_per_t).abs() < 1e-6);
    assert!(e.legs.iter().any(|l| l.material == "coke"));
    assert!(e.legs.iter().any(|l| l.material == "coal"));
    assert_eq!(
        world
            .compare_coal_ammonia_sites(3, PowerMode::Steam, &lab)
            .unwrap(),
        c
    );
}
