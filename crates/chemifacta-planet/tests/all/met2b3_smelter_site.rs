//! MET2b-3: the dry copper location comparison (「粗銅（乾式）」): every estimate is the sum of
//! its costs, the list is cheapest first, the SO2 sent and in the air add up to the SO2 made,
//! and an unestimated comparison says which input is missing.
use chemifacta_economy::{Economy, LedgerCategory};
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_planet::*;
use chemifacta_world::{
    Estimate, Measurement, Property, SurveyArea, SurveyId, SurveyMethod, SurveyReport, SurveyTarget,
};

const ARID: u32 = 6;

/// Regions that hold the plateau's smelting inputs: iron ore (3), river sand (5); the home
/// region (2) holds coal and limestone.
const SUPPLY_REGIONS: [u32; 2] = [3, 5];

fn survey(world: &mut World, n: u32) {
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

/// A sample analysis of every deposit of region `n` (every component of the ore, quantized to
/// 1000 ppm as `FieldSample::analyse` does), built from the deposit's initial composition
/// instead of debiting a sample from the deposit.
fn analyse_all(world: &mut World, n: u32) {
    let deposits = world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .to_vec();
    let day = world.day();
    for d in deposits {
        let next = world
            .region(n)
            .unwrap()
            .region()
            .knowledge()
            .reports()
            .iter()
            .map(|r| r.id.0)
            .max()
            .unwrap_or(0)
            + 1;
        let resolution = 1000_u64;
        let measurements = d
            .initial_stock
            .components()
            .keys()
            .map(|substance| {
                let ppm = u64::from(d.initial_stock.fraction_ppm(*substance).unwrap());
                Measurement {
                    property: Property::MassFractionPpm(*substance),
                    estimate: Estimate {
                        value: (ppm / resolution * resolution + resolution / 2).min(1_000_000),
                        absolute_uncertainty: resolution / 2 + 1,
                    },
                }
            })
            .collect();
        let report = SurveyReport {
            id: SurveyId(next),
            target: SurveyTarget::Deposit(d.id),
            area: SurveyArea {
                center: d.position,
                radius_m: 0,
            },
            day,
            method: SurveyMethod::SampleAnalysis,
            surface: None,
            measurements,
        };
        world
            .with_region(n, |r, industry, _| {
                industry.apply_survey(r, report)?;
                Ok(())
            })
            .unwrap();
    }
}

/// A pretend analysis (a test input, not the deposit's truth) of region `n`'s iron ore deposits as
/// a rich ironstone: 60 % Fe2O3, 35.2 % quartz, 4.8 % kaolinite (the model's reference iron
/// flux). The region's own ironstone as generated is 35 % Fe2O3 under 57 % quartz, and no
/// smelting of the plateau's ore with it brings the slag into the printed ranges
/// (`flux_out_of_reach`, docs/process/MET2b-3.md section 10).
fn analyse_rich_iron(world: &mut World, n: u32) {
    use chemifacta_world::{Mineral, Substance};
    let deposits = world
        .region(n)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .to_vec();
    let day = world.day() + 1;
    for d in deposits
        .into_iter()
        .filter(|d| d.mineral == Mineral::Hematite)
    {
        let next = world
            .region(n)
            .unwrap()
            .region()
            .knowledge()
            .reports()
            .iter()
            .map(|r| r.id.0)
            .max()
            .unwrap_or(0)
            + 1;
        let one = |substance, ppm: u64| Measurement {
            property: Property::MassFractionPpm(substance),
            estimate: Estimate {
                value: ppm,
                absolute_uncertainty: 501,
            },
        };
        let report = SurveyReport {
            id: SurveyId(next),
            target: SurveyTarget::Deposit(d.id),
            area: SurveyArea {
                center: d.position,
                radius_m: 0,
            },
            day,
            method: SurveyMethod::SampleAnalysis,
            surface: None,
            measurements: vec![
                one(Substance::Fe2O3, 600_000),
                one(Substance::SiO2, 352_000),
                one(Substance::Kaolinite, 48_000),
            ],
        };
        world
            .with_region(n, |r, industry, _| {
                industry.apply_survey(r, report)?;
                Ok(())
            })
            .unwrap();
    }
}

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "MET2b-3 site test")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    for n in [ARID, SUPPLY_REGIONS[0], SUPPLY_REGIONS[1]] {
        world.send_expedition(n).unwrap();
        while world.knowledge().region(n).unwrap().report.is_none() {
            world.advance_day().unwrap();
        }
        world.establish(n, BaseKind::FactorySite).unwrap();
        survey(&mut world, n);
        analyse_all(&mut world, n);
    }
    analyse_rich_iron(&mut world, SUPPLY_REGIONS[0]);
    // The home region's survey: its coal and limestone reach the plateau.
    survey(&mut world, HOME_REGION);
    analyse_all(&mut world, HOME_REGION);
    world
}

#[test]
fn the_comparison_adds_up_or_says_what_is_missing() {
    let world = planet();
    let c = world.compare_smelter_sites(ARID).unwrap();
    assert_eq!(c.note, SMELTER_NOTE);
    assert!(!c.sites.is_empty());
    assert!(!c.unestimated, "{:?}", c.unestimated_reason);
    assert!(c.unestimated_reason.is_none());
    let mut last = f64::NEG_INFINITY;
    let mut priced = 0;
    for site in &c.sites {
        let Some(e) = &site.estimate else {
            last = f64::INFINITY;
            continue;
        };
        priced += 1;
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum.abs().max(1.0));
        assert!(e.total_cost_per_t >= last, "not cheapest first");
        last = e.total_cost_per_t;
        for key in [
            "raw:ore",
            "transport:ore",
            "raw:iron_ore",
            "raw:sand",
            "raw:limestone",
            "raw:coal",
            "wages",
            "upkeep",
            "capital",
            "power",
        ] {
            assert!(e.costs.contains_key(key), "missing {key}");
        }
        assert!(
            e.blister_t_per_day > 0.0 && e.ore_kg_per_t > 1000.0,
            "{e:?}"
        );
        assert!(
            (e.so2_sent_kg_per_t + e.so2_air_kg_per_t - e.so2_kg_per_t).abs()
                < 1e-6 * e.so2_kg_per_t.max(1.0)
        );
        // No acid works stands here: nothing is sent and nothing credited.
        assert_eq!(e.so2_sent_kg_per_t, 0.0);
        assert!(!e.costs.contains_key("credit:acid_works"));
    }
    let why: std::collections::BTreeSet<_> = c.sites.iter().map(|s| s.reason).collect();
    assert!(priced > 0, "{} sites, reasons {why:?}", c.sites.len());
}

#[test]
fn without_the_other_regions_the_comparison_says_what_is_missing() {
    // The plateau alone: no coal and no flux in reach.
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 500_000_000, "MET2b-3 site test")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(ARID).unwrap();
    while world.knowledge().region(ARID).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(ARID, BaseKind::FactorySite).unwrap();
    survey(&mut world, ARID);
    analyse_all(&mut world, ARID);
    let c = world.compare_smelter_sites(ARID).unwrap();
    assert!(c.unestimated);
    assert_eq!(c.unestimated_reason, Some(SMELTER_NO_COAL));
    assert!(c.sites.iter().all(|s| s.estimate.is_none()));
}

#[test]
fn a_site_without_an_estimate_in_a_working_comparison_may_say_why() {
    let world = planet();
    let c = world.compare_smelter_sites(ARID).unwrap();
    for s in &c.sites {
        if s.estimate.is_some() {
            assert!(s.reason.is_none());
        }
    }
}
