//! ELEC3d: the electrolytic copper refinery location comparison (「精製銅（電解精錬）」): every
//! estimate is the sum of its costs, the list is cheapest first, the slime is a credit, and
//! the direct current is a small part of the cost (the point of the study: the refining takes
//! about 0.3 MWh a tonne, so cheap power hardly moves the site).
use chemifacta_economy::{Economy, LedgerCategory};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;

const SEED: u64 = 0x4348_454d;

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "ELEC3d site test")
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
fn estimates_add_up_and_power_is_a_small_part_of_the_cost() {
    let world = planet();
    let mut seen = 0;
    for mode in [PowerMode::Steam, PowerMode::Water] {
        let c = world.compare_refinery_sites(HOME_REGION, mode).unwrap();
        assert_eq!(c.note, REFINERY_NOTE);
        let mut last = f64::NEG_INFINITY;
        for site in &c.sites {
            let Some(e) = &site.estimate else {
                last = f64::INFINITY;
                continue;
            };
            seen += 1;
            let sum: f64 = e.costs.values().sum();
            assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum.abs().max(1.0));
            assert!(e.total_cost_per_t >= last, "not cheapest first");
            last = e.total_cost_per_t;
            assert!(e.costs["credit:slime"] < 0.0);
            assert!(e.costs["raw:blister"] > 0.0);
            // 0.3 MWh a tonne at most (the model's cell voltage, not a fitted number).
            assert!(e.dc_mwh_per_t > 0.0 && e.dc_mwh_per_t < 1.0, "{e:?}");
            assert!(e.power_cost_share < 0.5, "{e:?}");
            eprintln!(
                "ELEC3D site {mode:?} {} per t {:.0} power share {:.3}",
                site.site, e.total_cost_per_t, e.power_cost_share
            );
        }
    }
    assert!(seen > 0, "no site was estimated");
}
