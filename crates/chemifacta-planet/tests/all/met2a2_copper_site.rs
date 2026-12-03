//! MET2a-2: the wet copper location comparison (「セメント銅（湿式）」):
//! unestimated without a pig iron market; with it, every estimate is the sum
//! of its costs, the list is cheapest first, the acid-to-iron ratio is the
//! chemistry's, and the note is the coordinator's wording.
use chemifacta_economy::{Economy, LedgerCategory};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;

const ARID: u32 = 6;

fn planet(pig_market: bool) -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "MET2a-2 site test")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(ARID).unwrap();
    while world.knowledge().region(ARID).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(ARID, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), ARID).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(ARID, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    if pig_market {
        assert!(world.economy_mut().ensure_pig_iron_market().unwrap());
    }
    world
}

#[test]
fn without_a_pig_iron_market_the_comparison_is_unestimated() {
    let world = planet(false);
    let comparison = world.compare_copper_sites(ARID).unwrap();
    assert!(comparison.unestimated);
    assert!(comparison.sites.iter().all(|s| s.estimate.is_none()));
    assert_eq!(comparison.note, NOTE);
}

#[test]
fn every_estimate_adds_up_and_the_list_is_cheapest_first() {
    let world = planet(true);
    let comparison = world.compare_copper_sites(ARID).unwrap();
    assert!(!comparison.unestimated);
    assert_eq!(comparison.note, NOTE);
    assert!(!comparison.sites.is_empty());
    let mut last = f64::NEG_INFINITY;
    let mut priced = 0;
    for site in &comparison.sites {
        let Some(estimate) = &site.estimate else {
            last = f64::INFINITY;
            continue;
        };
        priced += 1;
        let sum: f64 = estimate.costs.values().sum();
        assert!((sum - estimate.total_cost_per_t).abs() < 1e-6 * sum.max(1.0));
        assert!(estimate.total_cost_per_t >= last, "not cheapest first");
        last = estimate.total_cost_per_t;
        for key in [
            "raw:ore",
            "transport:ore",
            "raw:sulfuric_acid",
            "raw:scrap_iron",
            "transport:scrap_iron",
            "wages",
            "upkeep",
            "capital",
            "power",
        ] {
            assert!(estimate.costs.contains_key(key), "missing {key}");
        }
        assert!(estimate.cement_t_per_day > 0.0);
        // 0.75 mol H2SO4 and 1 mol Fe per mol Cu, both with the excess 1.2:
        // acid per kg of iron = 0.75 * 98.079 / 55.845.
        let ratio = estimate.acid_kg_per_t / estimate.iron_kg_per_t;
        let expected = 0.75 * 98.079 / 55.845;
        assert!(
            (ratio - expected).abs() < 1e-3,
            "ratio {ratio} vs {expected}"
        );
        if last == estimate.total_cost_per_t {
            eprintln!(
                "COPPER_SITE best {:.2} silver/t {:?}",
                estimate.total_cost_per_t, estimate.costs
            );
        }
    }
    assert!(priced > 0, "no site reaches the surveyed atacamite");
}
