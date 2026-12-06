//! MET2b-3 (question 10): why water-wheel sites could not be estimated in the home region. For
//! every river cell of the home region, which step of `wheel_at` fails: the wheel's site (fall),
//! the land cell, the water node, the river's flow, or the power.
use chemifacta_core::power;
use chemifacta_economy::{Economy, LedgerCategory};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;

const SEED: u64 = 0x4348_454d;

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "MET2b-3 wheel test")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), SEED, economy).unwrap();
    let fresh = world
        .config()
        .generate_region(world.seed(), HOME_REGION)
        .unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(HOME_REGION, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    world
}

#[test]
fn the_home_region_has_river_cells_a_wheel_can_use() {
    let world = planet();
    let s = world.region(HOME_REGION).unwrap();
    let terrain = s.region().truth().terrain();
    let grid = s.industry().environment().world_grid().unwrap();
    let settings = power::settings().unwrap();
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    let mut usable = 0;
    let mut best_kw = 0.0_f64;
    for river in s.region().truth().rivers() {
        for c in &river.path {
            let Some(p) = terrain.position(*c) else {
                *counts.entry("no position").or_default() += 1;
                continue;
            };
            let step = (|| {
                let site = chemifacta_economy::regional::works::water_wheel_site(s.region(), p)
                    .map_err(|_| "no site (fall)")?;
                grid.land_cell_at(p).ok_or("no land cell")?;
                let node = grid.water_node_at(p).ok_or("no water node")?;
                let flow = s.industry().reach_flow_m3_s(node);
                if flow <= 0.0 {
                    return Err("no flow");
                }
                let kw =
                    power::water_power_kw(settings.water_wheel.intake_share * flow, site.head_m)
                        .map_err(|_| "power refused")?;
                if kw <= 0.0 { Err("no power") } else { Ok(kw) }
            })();
            match step {
                Ok(kw) => {
                    usable += 1;
                    best_kw = best_kw.max(kw);
                }
                Err(why) => *counts.entry(why).or_default() += 1,
            }
        }
    }
    // The refinery's load against the best wheel (the comparison skips a wheel that cannot carry
    // the load).
    let reference = chemifacta_economy::regional::works::electrolytic_reference(
        chemifacta_core::electro::copper_refining::AnodeGradeName::Blister,
    )
    .unwrap();
    let refined_day_kg = REFINERY_GRAMS_PER_DAY as f64 / 1000.0 / reference.anode_kg_per_kg;
    let load_kw = reference.kwh_per_kg * refined_day_kg / 24.0;
    eprintln!(
        "MET2b-3 wheel diagnosis: usable {usable}, refused {counts:?}; best wheel {best_kw:.1} kW, refinery load {load_kw:.1} kW"
    );
    assert!(
        usable > 0,
        "no river cell of the home region can carry a wheel: {counts:?}"
    );
}

#[test]
fn the_wheel_comparison_says_why_a_site_has_no_estimate() {
    let world = planet();
    let c = world
        .compare_refinery_sites(HOME_REGION, PowerMode::Water)
        .unwrap();
    let mut reasons = std::collections::BTreeMap::<&str, usize>::new();
    for s in &c.sites {
        match (&s.estimate, s.reason) {
            (Some(_), None) => *reasons.entry("estimated").or_default() += 1,
            (None, Some(r)) => *reasons.entry(r).or_default() += 1,
            other => panic!("a site without a reason or with both: {other:?}"),
        }
    }
    eprintln!(
        "MET2b-3 wheel comparison: {} sites {reasons:?}",
        c.sites.len()
    );
    // On the home region's rivers a wheel gives a few kilowatts against the refinery's
    // hundred: some river site is refused for its weakness, none for an unknown cause.
    assert!(
        reasons.contains_key(REFINERY_REASON_WHEEL_TOO_WEAK),
        "{reasons:?}"
    );
    // The steam power's sites carry no reason.
    let steam = world
        .compare_refinery_sites(HOME_REGION, PowerMode::Steam)
        .unwrap();
    assert!(steam.sites.iter().all(|s| s.reason.is_none()));
}
