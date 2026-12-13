//! FIX14 (docs/process/FIX14.md): a new game's towns draw their water from a
//! river large enough for them; a configuration without `[town_water]` (every
//! game saved before) keeps the channel node nearest the city.
use chemifacta_environment::{
    AirModel, Chemical, DayForcing, Emission, Environment, Micrograms, Phase, Release, Stock,
    water_hardness_caco3_mg_l,
};
use chemifacta_planet::PlanetConfig;
use chemifacta_world::{AssayProtocol, Grams, SurveyId, SurveyTarget, WaterLiters};

fn protocol() -> AssayProtocol {
    AssayProtocol {
        grade_resolution_ppm: 1000,
        salinity_resolution_mg_per_water_liter: 100,
    }
}

/// Daily flow (m3), distance from the city (km) and hardness (mg/L `CaCO3`).
fn intake(env: &Environment, city_x: u32, city_z: u32) -> (f64, f64, f64) {
    let node = env.intakes()[0].water_node;
    let stock = env.water_node_stock(node).unwrap();
    let at = env.water_node_position(node).unwrap();
    let dx = (at.x_m - i64::from(city_x)) as f64;
    let dz = (at.z_m - i64::from(city_z)) as f64;
    (
        stock.water_mass().0 as f64 / 1e12,
        (dx * dx + dz * dz).sqrt() / 1000.0,
        water_hardness_caco3_mg_l(stock).unwrap().unwrap_or(0.0),
    )
}

#[test]
fn every_town_of_a_new_game_draws_from_a_river_of_its_size() {
    let config = PlanetConfig::bundled().unwrap();
    let rule = config.town_water.expect("a new game has [town_water]");
    // The sandbox planet (8141) and the planet of the great-work measurements.
    for seed in [8141, 0x4348_454d] {
        for number in 1..=6_u8 {
            let region = config.generate_region(seed, number.into()).unwrap();
            let city = &region.truth().cities()[0];
            let before = Environment::from_region_with(
                region.truth(),
                AirModel::bundled().unwrap(),
                config.hard_water.as_ref(),
            )
            .unwrap();
            let after = before
                .clone()
                .with_town_water(region.truth(), &rule)
                .unwrap();
            // Only the intake moved: the same water and salts everywhere.
            assert_eq!(before.water_nodes(), after.water_nodes());
            assert!(after.conservation_audit().unwrap().balanced);
            let (x, z) = (city.position.x_m, city.position.z_m);
            let (old_flow, _, old_hardness) = intake(&before, x, z);
            let (flow, km, hardness) = intake(&after, x, z);
            let demand = city.population as f64 * f64::from(rule.liters_per_person_day) / 1000.0;
            println!(
                "seed {seed} region {number}: {} people, {demand:.0} m3/d; \
                 {old_flow:.1} m3/d {old_hardness:.0} mg/L -> {flow:.0} m3/d \
                 ({:.1}x) {km:.2} km {hardness:.0} mg/L",
                city.population,
                flow / demand
            );
            assert!(flow >= old_flow);
            // Twice the demand, or (the semi-arid home basin of 8141) the
            // largest channel there is, still more than the demand.
            let largest = region
                .truth()
                .rivers()
                .iter()
                .flat_map(|r| r.path.iter())
                .filter_map(|c| {
                    let id = c.z * region.truth().terrain().side() + c.x;
                    after
                        .water_node_stock(id)
                        .filter(|_| after.lake_node() != Some(id))
                })
                .map(|s| s.water_mass().0 as f64 / 1e12)
                .fold(0.0, f64::max);
            assert!(flow >= demand * f64::from(rule.flow_ratio) || flow >= largest);
            assert!(flow > demand * 1.5, "{flow} {demand}");
            // Natural river water of the region, not a concentrated trickle.
            assert!(hardness < 120.0, "{hardness}");
        }
    }
}

#[test]
fn a_new_planet_takes_the_rule_and_an_older_configuration_does_not() {
    let new = super::support::planet(super::support::SEED);
    let mut config = PlanetConfig::bundled().unwrap();
    config.town_water = None;
    let old = super::support::planet_with_config(
        config,
        chemifacta_economy::Economy::new(12).unwrap(),
        super::support::SEED,
    );
    let flow = |w: &chemifacta_planet::World| {
        let env = w.region(1).unwrap().industry().environment();
        intake(env, 0, 0).0
    };
    assert!(flow(&new) > 600.0, "{}", flow(&new));
    assert!(flow(&old) < 20.0, "{}", flow(&old));
    // The saved configuration keeps the rule, or its absence.
    let saved = |w: &chemifacta_planet::World| String::from_utf8(w.save_json().unwrap()).unwrap();
    assert!(saved(&new).contains("\"town_water\""));
    assert!(!saved(&old).contains("\"town_water\""));
}

/// The calcium chloride of a soda works' waste still hardens a town's water
/// when it goes into the river above the intake, by as much as the river's
/// flow dilutes it: 440 kg a day turns the home town's soft water hard.
#[test]
fn a_large_works_upstream_still_hardens_the_towns_water() {
    let config = PlanetConfig::bundled().unwrap();
    let region = config.generate_region(super::support::SEED, 1).unwrap();
    let mut env = Environment::from_region_with(
        region.truth(),
        AirModel::bundled().unwrap(),
        config.hard_water.as_ref(),
    )
    .unwrap()
    .with_town_water(region.truth(), &config.town_water.unwrap())
    .unwrap();
    let node = env.intakes()[0].water_node;
    let hardness = |env: &Environment| {
        water_hardness_caco3_mg_l(env.water_node_stock(node).unwrap())
            .unwrap()
            .unwrap()
    };
    // A channel cell two cells above the intake (the soda works' outfall).
    let next = |id: u32| env.water_node_downstream(id).flatten();
    let outfall = env
        .water_nodes()
        .keys()
        .copied()
        .find(|&id| next(id).and_then(next) == Some(node))
        .expect("a channel above the intake");
    let position = env.water_node_position(outfall).unwrap();
    let before = hardness(&env);
    for day in 1..=10 {
        let waste = Stock::new([(
            Chemical::new("CaCl2", Phase::Aqueous).unwrap(),
            Micrograms(440 * 1_000_000_000),
        )])
        .unwrap();
        env.advance_day(DayForcing {
            day,
            emissions: vec![Emission {
                day,
                facility_id: 1,
                port: "effluent".into(),
                position,
                release: Release::Water(outfall),
                stock: waste,
            }],
            rain_mm_day: 0.0,
            withdrawals_liters: Default::default(),
        })
        .unwrap();
    }
    let after = hardness(&env);
    println!("outfall upstream: {before:.0} -> {after:.0} mg/L");
    assert!(after > before + 100.0, "{before} {after}");
    assert!(env.conservation_audit().unwrap().balanced);
}

/// The intake is shown on no screen: analysing the stream beside the town
/// still gives the town's water, as before the intake moved.
#[test]
fn analysing_the_stream_beside_the_town_still_reads_the_towns_water() {
    let mut world = super::support::planet(8141);
    assert!(!world.city_water_analyzed(1).unwrap());
    let state = world.region(1).unwrap();
    let env = state.industry().environment();
    let truth = state.region().truth();
    let beside = env
        .nearest_channel_node(truth, truth.cities()[0].position)
        .unwrap();
    assert_ne!(beside, env.intakes()[0].water_node);
    // A river through that node, sampled where the survey reads it as itself.
    let side = truth.terrain().side();
    let mut fresh = world.config().generate_region(8141, 1).unwrap();
    for _ in 0..truth.day() {
        fresh.advance_day().unwrap();
    }
    let (river, at) = fresh
        .truth()
        .rivers()
        .iter()
        .filter(|r| r.path.iter().any(|c| c.z * side + c.x == beside))
        .find_map(|r| {
            r.path
                .iter()
                .filter_map(|c| fresh.truth().terrain().position(*c))
                .find(|p| {
                    fresh
                        .surface_target(*p)
                        .is_ok_and(|t| t == SurveyTarget::River(r.id))
                })
                .map(|p| (r.id, p))
        })
        .expect("a river by the town");
    let report = fresh
        .sample_surface(at, Grams(1000), WaterLiters(10))
        .unwrap()
        .analyse(SurveyId(900), protocol())
        .unwrap();
    assert_eq!(report.target, SurveyTarget::River(river));
    world
        .with_region(1, |r, industry, _| {
            industry.apply_survey(r, report.clone())?;
            Ok(())
        })
        .unwrap();
    assert!(world.city_water_analyzed(1).unwrap());
    assert_eq!(
        world.analyzed_city_water_hardness_mg_l(1).unwrap(),
        Some(world.city_water_hardness_mg_l(1).unwrap())
    );
}
