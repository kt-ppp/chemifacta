//! MET2a-2: the wet copper location comparison (「セメント銅（湿式）」):
//! unestimated without a pig iron market; with it, every estimate is the sum
//! of its costs, the list is cheapest first, the acid-to-iron ratio is the
//! chemistry's, and the note is the coordinator's wording.
use chemifacta_economy::{Economy, LedgerCategory, regional::works::wet_copper_reference};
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
        // The iron the day uses is what the copper took and the acid and the air's iron(III)
        // wasted, less the coarse iron picked out and returned (MET2b-1.2): at least the
        // stoichiometric iron of the copper cemented (1 mol per mol Cu, in the reference pig
        // iron of 96 % iron), and no more than the 2.0 times that is put in.
        let cu_in_ore_per_t0 = 1000.0 * estimate.copper_share / estimate.recovery;
        let iron_per_cu = estimate.iron_kg_per_t / cu_in_ore_per_t0;
        let stoich = 55.845 / 63.546 / 0.96;
        assert!(
            iron_per_cu >= stoich * estimate.recovery * 0.999 && iron_per_cu <= 2.0 * stoich,
            "iron per kg of copper {iron_per_cu} (stoichiometric {stoich}, recovery {})",
            estimate.recovery
        );
        // The acid itself, from the copper in the ore that makes a tonne of cement
        // copper (the cake's copper share over the recovery): 1.2 x 0.75 x 98.079 /
        // 63.546 kg of acid per kg of copper in the ore; about 0.84 t per tonne.
        let cu_in_ore_per_t = 1000.0 * estimate.copper_share / estimate.recovery;
        let acid = cu_in_ore_per_t * 1.2 * 0.75 * 98.079 / 63.546;
        assert!(
            (estimate.acid_kg_per_t - acid).abs() < 1e-3 * acid,
            "acid {} vs {acid}",
            estimate.acid_kg_per_t
        );
        assert!(
            estimate.recovery > 0.0 && estimate.recovery <= 1.0,
            "recovery {}",
            estimate.recovery
        );
        assert!(estimate.copper_share > 0.0 && estimate.copper_share < 1.0);
        // The ore needed holds that copper (atacamite is 59.5 % copper at most).
        assert!(estimate.ore_kg_per_t * 0.595 >= cu_in_ore_per_t);
        if last == estimate.total_cost_per_t {
            eprintln!(
                "COPPER_SITE recovery {:.4} share {:.4} ore {:.0} kg/t acid {:.0} kg/t iron {:.0} kg/t cement {:.3} t/day",
                estimate.recovery,
                estimate.copper_share,
                estimate.ore_kg_per_t,
                estimate.acid_kg_per_t,
                estimate.iron_kg_per_t,
                estimate.cement_t_per_day
            );
            eprintln!(
                "COPPER_SITE best {:.2} silver/t {:?}",
                estimate.total_cost_per_t, estimate.costs
            );
        }
    }
    assert!(priced > 0, "no site reaches the surveyed atacamite");
}

/// The comparison runs the works' own day at the deposit's grade: its recovery and
/// the cake's copper share are what a works day makes, and they fall as the ore gets
/// poorer (a fixed reference day priced every ore as the rich one).
#[test]
fn the_comparison_runs_the_works_day_at_the_deposits_grade() {
    let rich = wet_copper_reference(0.149).unwrap();
    let poor = wet_copper_reference(0.025).unwrap();
    // The reference day of the economy test (10 kg of ore holding 1.488 kg copper).
    assert!((rich.recovery - 0.881).abs() < 0.01, "{rich:?}");
    assert!((rich.copper_share - 0.5094).abs() < 0.01, "{rich:?}");
    assert!(poor.recovery < rich.recovery && poor.copper_share < rich.copper_share);
    // 1.2 x 0.75 x 98.079 / 63.546 kg of acid per kg of copper in the ore; the pig iron
    // the day uses (2.0 x 55.845 / 63.546 / 0.96 put in, less what is returned) is more
    // than the stoichiometric iron of the copper cemented and less than what is put in.
    for r in [rich, poor] {
        assert!(
            (r.acid_kg_per_kg_cu - 1.2 * 0.75 * 98.079 / 63.546).abs() < 2e-3,
            "{r:?}"
        );
        let stoich = 55.845 / 63.546 / 0.96;
        assert!(
            r.pig_iron_kg_per_kg_cu > stoich * r.recovery * 0.999
                && r.pig_iron_kg_per_kg_cu < 2.0 * stoich,
            "{r:?}"
        );
    }
}
