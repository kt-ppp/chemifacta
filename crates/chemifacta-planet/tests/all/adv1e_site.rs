//! ADV1e: the silicon metal location comparison (steam against water wheel),
//! on the seed of HP1d's ammonia study. Comparing changes nothing, the cost
//! breaks down into its parts, and the cheapest first.
use chemifacta_economy::LedgerCategory;
use chemifacta_planet::*;

#[test]
fn the_silicon_study_ranks_sites_and_breaks_down_the_cost() {
    let mut eco = chemifacta_economy::Economy::new(12).unwrap();
    eco.credit(LedgerCategory::Sale, 2_000_000_000, "ADV1e site capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 8141, eco).unwrap();
    let survey_all = |world: &mut World, n: RegionNumber| {
        let fresh = world.config().generate_region(world.seed(), n).unwrap();
        let knowledge = chemifacta_industry::scenario::fully_surveyed_knowledge(&fresh).unwrap();
        world
            .with_region(n, |r, industry, _| {
                for report in knowledge.reports() {
                    industry.apply_survey(r, report.clone())?;
                }
                Ok(())
            })
            .unwrap();
    };
    survey_all(&mut world, HOME_REGION);
    // The furnace takes no salt: with the coal surveyed and no salt source of
    // the player's own, the study already has costs.
    let early = world.compare_silicon_sites(HOME_REGION, PowerMode::Steam);
    assert!(!early.unwrap().unestimated);
    let caustic = world.compare_elec_sites(HOME_REGION, PowerMode::Steam);
    assert!(caustic.unwrap().unestimated, "no salt source is known yet");
    for n in 2..=6 {
        world.send_expedition(n).unwrap();
        while world.knowledge().region(n).unwrap().report.is_none() {
            world.advance_day().unwrap();
        }
        world.establish(n, BaseKind::FactorySite).unwrap();
        survey_all(&mut world, n);
    }
    let node = crate::support::city_node(&world, HOME_REGION);
    world
        .build_factory_design(
            HOME_REGION,
            node,
            chemifacta_economy::regional::FactoryDesign::Saltworks(
                chemifacta_industry::saltworks::SaltworksConditions::improved(0.85),
            ),
            chemifacta_economy::regional::FactorySize::Pilot,
            1.0,
            None,
        )
        .unwrap();
    let before = world.save_json().unwrap();
    let mut found = 0;
    for mode in [PowerMode::Steam, PowerMode::Water] {
        for n in 1..=6 {
            let c = world.compare_silicon_sites(n, mode).unwrap();
            let costs: Vec<f64> = c
                .sites
                .iter()
                .filter_map(|s| s.estimate.as_ref().map(|e| e.total_cost_per_t))
                .collect();
            assert!(costs.windows(2).all(|w| w[0] <= w[1]), "cheapest first");
            // A river too low for the wheel is told apart (silicon and
            // caustic soda alike): only with a wheel, only without a cost.
            let wheel = mode == PowerMode::Water;
            assert!(
                c.sites
                    .iter()
                    .all(|s| !s.low_water || (wheel && s.estimate.is_none()))
            );
            assert!(!c.low_water || (wheel && costs.is_empty()));
            let caustic = world.compare_elec_sites(n, mode).unwrap();
            assert!(
                caustic
                    .sites
                    .iter()
                    .all(|s| !s.low_water || (wheel && s.estimate.is_none()))
            );
            assert!(
                !caustic.low_water || (wheel && caustic.sites.iter().all(|s| s.estimate.is_none()))
            );
            println!(
                "{mode:?} region {n}: low river silicon {} ({} points), caustic {} ({} points)",
                c.low_water,
                c.sites.iter().filter(|s| s.low_water).count(),
                caustic.low_water,
                caustic.sites.iter().filter(|s| s.low_water).count(),
            );
            if let Some(e) = c.sites.first().and_then(|s| s.estimate.clone()) {
                found += 1;
                println!(
                    "{mode:?} region {n}: {:.0} silver/t, {:?} {} kW, {:.2} t/day, DC {:.1} MWh/t, coal {:.1} t/t",
                    e.total_cost_per_t,
                    e.power.engine,
                    e.power.rated_kw,
                    e.metal_t_per_day,
                    e.dc_mwh_per_t,
                    e.coal_t_per_t,
                );
                let sum: f64 = e.costs.values().sum();
                assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum);
                // The reference vat takes some ten kWh a kilogram of the metal.
                assert!((5.0..40.0).contains(&e.dc_mwh_per_t), "{}", e.dc_mwh_per_t);
            }
        }
    }
    assert!(found > 0, "no site was estimated");
    assert_eq!(world.save_json().unwrap(), before);
}
