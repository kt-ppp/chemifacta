//! ELEC4-3: the aluminium location comparison (steam against water wheel), on the seed of
//! HP1d's ammonia study. Comparing changes nothing, the cost breaks down into its parts, the
//! cheapest first, and the price of the current decides.
use chemifacta_economy::LedgerCategory;
use chemifacta_planet::*;

#[test]
fn the_aluminium_study_ranks_sites_and_breaks_down_the_cost() {
    let mut eco = chemifacta_economy::Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 2_000_000_000, "ELEC4-3 site capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 8141, eco).unwrap();
    let survey_all = |world: &mut World, n: RegionNumber| {
        let fresh = world.config().generate_region(world.seed(), n).unwrap();
        let knowledge = chemifacta_industry::scenario::fully_surveyed_knowledge(&fresh).unwrap();
        world
            .with_region(n, |r, industry, _| {
                // No salt lake is known: the cell takes no salt.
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
    };
    survey_all(&mut world, HOME_REGION);
    for n in 2..=6 {
        world.send_expedition(n).unwrap();
        while world.knowledge().region(n).unwrap().report.is_none() {
            world.advance_day().unwrap();
        }
        world.establish(n, BaseKind::FactorySite).unwrap();
        survey_all(&mut world, n);
    }
    let before = world.save_json().unwrap();
    let mut found = 0;
    let mut dry = 0;
    // The best site of each mode, over the six regions, silver per tonne.
    let mut best: std::collections::BTreeMap<&str, f64> = Default::default();
    for mode in [PowerMode::Steam, PowerMode::Water] {
        for n in 1..=6 {
            let c = world.compare_aluminium_sites(n, mode).unwrap();
            let costs: Vec<f64> = c
                .sites
                .iter()
                .filter_map(|s| s.estimate.as_ref().map(|e| e.total_cost_per_t))
                .collect();
            assert!(costs.windows(2).all(|w| w[0] <= w[1]), "cheapest first");
            // A river too low for the wheel is told apart: only with a wheel,
            // only where there is no cost.
            assert!(
                c.sites
                    .iter()
                    .all(|s| !s.low_water || (mode == PowerMode::Water && s.estimate.is_none()))
            );
            assert!(!c.low_water || (mode == PowerMode::Water && costs.is_empty()));
            // With every source surveyed, a wheel study without any cost
            // lacks only water.
            if mode == PowerMode::Water && costs.is_empty() {
                assert!(c.low_water, "region {n}");
                dry += 1;
            }
            if let Some(e) = c.sites.first().and_then(|s| s.estimate.clone()) {
                found += 1;
                println!(
                    "{mode:?} region {n}: {:.0} silver/t, {:?} {} kW, {:.2} t/day, DC {:.1} MWh/t, coal {:.1} t/t, parts {:?}",
                    e.total_cost_per_t,
                    e.power.engine,
                    e.power.rated_kw,
                    e.metal_t_per_day,
                    e.dc_mwh_per_t,
                    e.coal_t_per_t,
                    e.costs,
                );
                let sum: f64 = e.costs.values().sum();
                assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum);
                // The reference pot takes some twenty kilowatt-hours a kilogram of the metal.
                assert!((13.0..40.0).contains(&e.dc_mwh_per_t), "{}", e.dc_mwh_per_t);
                let key = if mode == PowerMode::Steam {
                    "steam"
                } else {
                    "water"
                };
                let entry = best.entry(key).or_insert(f64::INFINITY);
                *entry = entry.min(e.total_cost_per_t);
                // The merchants' chemicals are in the cost.
                assert!(e.costs["merchants"] > 0.0);
                // FIX8: the city's merchants bring only a year's cap of each ware (what a
                // 20 kg a day works uses); a works of this size needs the player's own make
                // of the rest, which is listed and is no more than the whole need.
                let metal_kg_year = e.metal_t_per_day * 1000.0 * 365.0;
                assert!(e.metal_t_per_day * 1000.0 > 20.0, "{}", e.metal_t_per_day);
                let own_alumina = e.own_kg_per_year["alumina"];
                assert!(own_alumina > 0.0 && own_alumina < 2.0 * metal_kg_year);
                // The cap of the table of the shown city is the merchants' (14,000 kg).
                assert!(
                    (own_alumina + 14_000.0) / metal_kg_year > 1.8
                        && (own_alumina + 14_000.0) / metal_kg_year < 2.0
                );
            }
        }
    }
    assert!(found > 0, "no site was estimated");
    assert!(dry > 0, "every river of this seed gave a potline its power");
    println!("best by mode: {best:?}");
    assert_eq!(world.save_json().unwrap(), before);
}
