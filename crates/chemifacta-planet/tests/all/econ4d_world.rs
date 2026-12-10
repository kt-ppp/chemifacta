//! ECON4d (docs/process/ECON4.md 10): a new planet's cities learn the new method of the
//! basic chemicals from the player's sales, and the works of the region meet the later wares
//! at the prices of the day.
use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::{BasicIndex, Economy, LedgerCategory};
use chemifacta_lab::{ChemicalAmount, Phase, Vessel, VesselSpec};
use chemifacta_planet::*;

fn soda(kg: f64) -> Vessel {
    let elements = ElementTable::builtin().unwrap();
    let mut vessel = Vessel::empty(VesselSpec::beaker(1.0));
    vessel.inventory = vec![ChemicalAmount {
        formula: "Na2CO3".into(),
        phase: Phase::Solid,
        mol: kg
            / Formula::parse("Na2CO3", &elements)
                .unwrap()
                .molar_mass(&elements)
                .unwrap()
                .0,
    }];
    vessel
}

fn world() -> World {
    let mut eco = Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 2_000_000_000, "ECON4d capital")
        .unwrap();
    World::new(PlanetConfig::bundled().unwrap(), 8141, eco).unwrap()
}

fn prices(world: &World) -> chemifacta_economy::regional::works::WorksInputPrices {
    world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .input_prices()
        .unwrap()
}

#[test]
fn a_new_planet_starts_the_new_methods_and_the_later_wares_follow_the_sales() {
    let mut w = world();
    assert!(w.economy().new_methods_started());
    w.advance_day().unwrap();
    // No sale yet: the index is 1 and the wares are the base era's.
    let p = prices(&w);
    assert_eq!(p.index, Some(BasicIndex::NONE));
    assert_eq!(p.ferm2_price("cryolite").unwrap(), 113.07);
    assert_eq!(p.ferm2_price("alumina").unwrap(), 9.81);
    assert_eq!(p.ferm2_price("hydrochloric_acid").unwrap(), 33.06);
    // The player sells soda ash to the city for most of a year.
    for _ in 0..300 {
        let kg = 2.0
            * w.economy()
                .market_view()
                .iter()
                .find(|v| v.component == "Na2CO3")
                .unwrap()
                .demand_kg_per_day;
        w.economy_mut()
            .sell_to_market_with_transport_days("Na2CO3", &soda(kg), 0)
            .unwrap();
        w.advance_day().unwrap();
    }
    assert!(w.conservation_audit().unwrap().balanced);
    let index = w.economy().basic_price_index(HOME_REGION).unwrap();
    assert!(index.na2co3 < 0.9 && index.naoh < 1.0, "{index:?}");
    assert_eq!(index.h2so4, 1.0, "no acid was sold");
    // The works of the region read the day's prices: what holds soda ash or
    // the caustic soda is down, what holds only the acid is where it was.
    let p = prices(&w);
    // The works took it when their day began: the day before this one's.
    let seen = p.index.unwrap();
    assert!((seen.na2co3 / index.na2co3 - 1.0).abs() < 0.01, "{seen:?}");
    assert!(seen.na2co3 < 0.9);
    assert!(p.ferm2_price("cryolite").unwrap() < 113.07);
    assert!(p.ferm2_price("alumina").unwrap() < 9.81);
    assert_eq!(p.ferm2_price("hydrochloric_acid").unwrap(), 33.06);
    // The save keeps what the day needs and nothing of the index.
    let bytes = w.save_json().unwrap();
    let again = World::load_json(&bytes).unwrap();
    assert_eq!(again.save_json().unwrap(), bytes);
    assert_eq!(
        again
            .economy()
            .new_method_capacity_kg(HOME_REGION, "Na2CO3"),
        w.economy().new_method_capacity_kg(HOME_REGION, "Na2CO3")
    );
}

/// ECON4d measurement (docs/process/ECON4.md 10.4), not a check: the aluminium site
/// comparison of the home region (seed 8141) with the player selling soda ash and acid
/// to the city for 540 days. `--ignored --nocapture`.
#[test]
#[ignore = "a measurement that prints a table"]
fn measure_aluminium_site_after_sales() {
    use chemifacta_lab::{ChemicalAmount, Phase, Vessel, VesselSpec};
    let acid = |kg: f64| {
        let mut v = Vessel::empty(VesselSpec::beaker(1e6));
        v.inventory = vec![
            ChemicalAmount {
                formula: "H2SO4".into(),
                phase: Phase::Liquid,
                mol: kg / 0.098_072,
            },
            ChemicalAmount {
                formula: "H2O".into(),
                phase: Phase::Liquid,
                mol: kg * 4.0 / 96.0 / 0.018_015,
            },
        ];
        v
    };
    for times in [0.0, 1.0, 2.0, 4.0] {
        let mut w = world();
        let fresh = w.config().generate_region(w.seed(), HOME_REGION).unwrap();
        let knowledge = chemifacta_industry::scenario::fully_surveyed_knowledge(&fresh).unwrap();
        w.with_region(HOME_REGION, |r, industry, _| {
            for report in knowledge
                .reports()
                .iter()
                .filter(|r| !matches!(r.target, chemifacta_world::SurveyTarget::Lake(_)))
            {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
        for _ in 0..540 {
            if times > 0.0 {
                let view = w.economy().market_view();
                let soda_kg = times
                    * view
                        .iter()
                        .find(|v| v.component == "Na2CO3")
                        .unwrap()
                        .demand_kg_per_day;
                let acid_kg = times
                    * w.economy().chemical_market_view(1).unwrap().chemicals[0].demand_kg_per_day;
                w.economy_mut()
                    .sell_to_market_with_transport_days("Na2CO3", &soda(soda_kg), 0)
                    .unwrap();
                w.economy_mut()
                    .sell_to_market_with_transport_days("H2SO4", &acid(acid_kg), 0)
                    .unwrap();
            }
            w.advance_day().unwrap();
        }
        let index = w.economy().basic_price_index(HOME_REGION).unwrap();
        for mode in [PowerMode::Steam, PowerMode::Water] {
            let c = w.compare_aluminium_sites(HOME_REGION, mode).unwrap();
            if let Some(e) = c.sites.first().and_then(|s| s.estimate.as_ref()) {
                println!(
                    "sales {times}×D0 a day, 540 days (index {:.3}/{:.3}/{:.3}) {mode:?}: {:.0} silver/t, merchants {:.0}, parts {:?}",
                    index.h2so4,
                    index.na2co3,
                    index.naoh,
                    e.total_cost_per_t,
                    e.costs["merchants"],
                    e.costs
                );
            } else {
                println!("sales {times}×D0 {mode:?}: no site");
            }
        }
    }
}
