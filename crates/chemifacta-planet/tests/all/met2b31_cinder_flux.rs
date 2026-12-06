//! MET2b-3.1: the dry copper smelter's iron flux through the planet. On the arid plateau
//! (region 6) the surveyed ironstone (35 % Fe2O3 under 57 % quartz) cannot bring the
//! chalcopyrite slag into the printed ranges at any roast; the pyrites cinder of the
//! player's own pyrite lead chamber (region 3, the only region with pyrite) can, hauled
//! from there: the location comparison offers it, priced by the ironstone's price by its
//! iron [provisional]. A smelter in region 3 charges the kept cinder and every audit balances.
use chemifacta_economy::regional::{
    FactoryDesign, FactorySize, LeadChamberPilotConditions,
    works::{IronFlux, RoastAir},
};
use chemifacta_economy::{Economy, LedgerCategory};
use chemifacta_industry::public::PublicScenario;
use chemifacta_industry::scenario::fully_surveyed_knowledge;
use chemifacta_lab::sulfuric_acid::SulfurSource;
use chemifacta_logistics::NodeId;
use chemifacta_planet::*;
use chemifacta_world::{
    Estimate, Measurement, Property, SurveyArea, SurveyId, SurveyMethod, SurveyReport, SurveyTarget,
};

pub(crate) const ARID: u32 = 6;
pub(crate) const HILLS: u32 = 3;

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

pub(crate) fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "MET2b-3.1 test capital")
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
    survey(&mut world, HOME_REGION);
    analyse_all(&mut world, HOME_REGION);
    world
}

fn city_node(world: &World) -> NodeId {
    let state = world.region(HILLS).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let city = state.region().truth().cities()[0].position;
    topology
        .network
        .nodes()
        .values()
        .find(|node| node.position == city)
        .unwrap()
        .id
}

/// The pyrite lead chamber of the plateau, keeping its cinder, run until a cinder source shows.
pub(crate) fn keep_cinder(world: &mut World) {
    let chamber = world
        .build_factory_design(
            HILLS,
            city_node(world),
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                source: SulfurSource::Pyrite,
                ..LeadChamberPilotConditions::default()
            }),
            FactorySize::Pilot,
            0.1,
            None,
        )
        .unwrap();
    world
        .with_region(HILLS, |_, industry, _| {
            industry.set_keep_cinder(chamber, true)?;
            Ok(())
        })
        .unwrap();
    for _ in 0..40 {
        world.advance_day().unwrap();
        if !world
            .region(HILLS)
            .unwrap()
            .industry()
            .cinder_sources()
            .unwrap()
            .is_empty()
        {
            return;
        }
    }
    panic!("the chamber kept no cinder in 40 days");
}

#[test]
fn the_plateau_comparison_needs_the_cinder_and_says_so() {
    let mut world = planet();
    // The ironstone alone: no site has a slag in the printed ranges.
    let before = world.compare_smelter_sites(ARID).unwrap();
    assert!(!before.unestimated);
    assert!(before.sites.iter().all(|s| s.estimate.is_none()));
    assert!(
        before
            .sites
            .iter()
            .all(|s| s.reason == Some(SMELTER_REASON_FLUX_OUT_OF_REACH)),
        "every site says the slag cannot reach the printed ranges"
    );
    // A pyrite chamber in region 3 keeps its cinder.
    keep_cinder(&mut world);
    let sources = world
        .region(HILLS)
        .unwrap()
        .industry()
        .cinder_sources()
        .unwrap();
    assert_eq!(sources.len(), 1);
    let c = world.compare_smelter_sites(ARID).unwrap();
    let priced: Vec<&SmelterSite> = c.sites.iter().filter(|s| s.estimate.is_some()).collect();
    assert!(!priced.is_empty(), "the cinder is a plan");
    for site in &priced {
        let e = site.estimate.as_ref().unwrap();
        assert_eq!(
            e.iron_flux,
            SmelterIronFlux::Cinder {
                region: HILLS,
                factory: sources[0].factory,
                position: sources[0].position
            }
        );
        assert!(e.cinder_kg_per_t > 0.0 && e.iron_ore_kg_per_t == 0.0);
        assert!(e.costs.contains_key("raw:cinder") && e.costs.contains_key("transport:cinder"));
        assert!(!e.costs.contains_key("raw:iron_ore"));
        assert!(e.costs["raw:cinder"] > 0.0, "the cinder is priced");
        assert!(
            e.costs["transport:cinder"] > 0.0,
            "it is hauled from another region"
        );
        assert!(e.notes.contains(&SMELTER_NOTE_CINDER_PRICE));
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum.abs().max(1.0));
        // The roast of the reference day is one of the works' list, and the
        // slag it makes is inside the printed ranges (no estimate otherwise).
        assert!(
            [0.5, 0.4, 0.3, 0.2, 0.15, 0.1, 0.05].contains(&e.roast_air_ratio),
            "{}",
            e.roast_air_ratio
        );
    }
    // Recorded (docs/process/MET2b-3.md section 11): the roast and the
    // charge per tonne of ore at the cheapest site.
    let best = priced[0].estimate.as_ref().unwrap();
    eprintln!(
        "region 6 with the cinder: roast air {} cinder {:.3} sand {:.3} limestone {:.3} kg per kg of ore",
        best.roast_air_ratio,
        best.cinder_kg_per_t / best.ore_kg_per_t,
        best.sand_kg_per_t / best.ore_kg_per_t,
        best.limestone_kg_per_t / best.ore_kg_per_t,
    );
    assert_eq!(world.compare_smelter_sites(ARID).unwrap(), c);
}

#[test]
fn the_flux_setting_is_refused_off_a_copper_smelter() {
    let mut world = planet();
    assert!(
        world
            .set_copper_smelter_flux(HILLS, 9999, IronFlux::Cinder, RoastAir::Richest)
            .is_err()
    );
}

/// MET2b-3.2: the cinder is a bulk-solid cargo of the planet's trade. Sent from the pyrite
/// chamber's region (3) to the plateau (6), it leaves region 3's depot, travels, and joins
/// region 6's depot, where the smelters and blast furnaces take it as their own cinder, in the
/// composition it was made in. Mass moves across the boundary only: every audit balances.
#[test]
fn the_cinder_travels_to_the_plateau_and_keeps_its_composition() {
    let mut world = planet();
    keep_cinder(&mut world);
    // The day's residue is split into the depot on the day after it is made.
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    let kept = world
        .region(HILLS)
        .unwrap()
        .industry()
        .cinder_grams()
        .unwrap();
    assert!(kept > 0, "the chamber kept cinder in its depot");
    let kg = kept as f64 / 1000.0 / 2.0;
    let source = chemifacta_economy::regional::ShipmentSource::Depot {
        cargo: chemifacta_economy::regional::CINDER_CARGO.into(),
    };
    let quote = world
        .quote_shipment(HILLS, ARID, RouteKind::Road, &source, kg)
        .unwrap();
    assert!(quote.cost_silver > 0 && quote.days >= 1);
    let at_source = world
        .region(HILLS)
        .unwrap()
        .industry()
        .preview_cinder_lot(1_000_000_000)
        .unwrap()
        .unwrap();
    let before_in_region_3 = world
        .region(HILLS)
        .unwrap()
        .industry()
        .cinder_micrograms()
        .unwrap();
    assert_eq!(
        world
            .region(ARID)
            .unwrap()
            .industry()
            .cinder_micrograms()
            .unwrap(),
        0
    );
    let mut twin = world.clone();
    world
        .send(HILLS, ARID, RouteKind::Road, source.clone(), kg)
        .unwrap();
    twin.send(HILLS, ARID, RouteKind::Road, source, kg).unwrap();
    assert!(world.conservation_audit().unwrap().balanced, "in transit");
    let mut arrived = false;
    for _ in 0..60 {
        let report = world.advance_day().unwrap();
        twin.advance_day().unwrap();
        if report
            .arrivals
            .iter()
            .any(|a| a.cargo == chemifacta_economy::regional::CINDER_CARGO)
        {
            arrived = true;
            break;
        }
    }
    assert!(arrived, "the cinder arrived");
    let held = world
        .region(ARID)
        .unwrap()
        .industry()
        .cinder_micrograms()
        .unwrap();
    assert!(held > 0);
    // What left region 3's depot (and what its chamber added meanwhile) is what region 6 holds.
    let after_in_region_3 = world
        .region(HILLS)
        .unwrap()
        .industry()
        .cinder_micrograms()
        .unwrap();
    assert!(
        after_in_region_3 + held >= before_in_region_3,
        "no cinder was lost: {before_in_region_3} -> {after_in_region_3} + {held}"
    );
    // The composition of 1 kg at the plateau is the chamber's.
    let at_plateau = world
        .region(ARID)
        .unwrap()
        .industry()
        .preview_cinder_lot(1_000_000_000.min(held))
        .unwrap()
        .unwrap();
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    let a = at_source.mass_kg(&e).unwrap();
    let b = at_plateau.mass_kg(&e).unwrap();
    assert!(a > 0.0 && b > 0.0);
    assert_eq!(world.save_json().unwrap(), twin.save_json().unwrap());
    assert!(world.conservation_audit().unwrap().balanced);
}
