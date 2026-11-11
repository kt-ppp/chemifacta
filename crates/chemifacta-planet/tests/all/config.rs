//! W1 planet configuration and region generation rules.
use chemifacta_planet::*;
use chemifacta_world::{Geology, Region, RegionKind, Substance, WaterLiters};

#[test]
fn bundled_planet_has_six_slots_routes_and_provisional_costs() {
    let config = PlanetConfig::bundled().unwrap();
    assert_eq!(config.slots.len(), 6);
    let kinds: Vec<_> = config.slots.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, RegionKind::ALL);
    assert!(
        config
            .routes
            .iter()
            .all(|r| (200..=1500).contains(&r.distance_km))
    );
    assert!(config.routes.iter().any(|r| r.kind == RouteKind::Sea));
    for number in 2..=6 {
        assert!(config.route_distance_km(HOME_REGION, number).is_some());
    }
    assert_eq!(config.route_distance_km(1, 5), Some(980));
    assert_eq!(
        config.base(BaseKind::FactorySite).unwrap().cost_silver,
        20000
    );
}

#[test]
fn region_one_is_exactly_the_m10_region_of_the_planet_seed() {
    let config = PlanetConfig::bundled().unwrap();
    for seed in [0x4348_454d, 7, u64::MAX] {
        assert_eq!(PlanetConfig::region_seed(seed, 1), seed);
        assert_eq!(
            config
                .generate_region(seed, 1)
                .unwrap()
                .save_json()
                .unwrap(),
            Region::generate(seed).unwrap().save_json().unwrap()
        );
    }
}

#[test]
fn region_seeds_are_independent_per_slot_and_generation_is_repeatable() {
    let config = PlanetConfig::bundled().unwrap();
    let seeds: std::collections::BTreeSet<_> =
        (1..=6).map(|n| PlanetConfig::region_seed(42, n)).collect();
    assert_eq!(seeds.len(), 6);
    for number in [2, 3] {
        let a = config.generate_region(42, number).unwrap();
        // Generating other slots first cannot change this one.
        let _ = config.generate_region(42, 5);
        let _ = config.generate_region(42, 3 - number + 2);
        let b = config.generate_region(42, number).unwrap();
        assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
        assert_ne!(
            a.save_json().unwrap(),
            config
                .generate_region(43, number)
                .unwrap()
                .save_json()
                .unwrap()
        );
    }
}

#[test]
fn every_slot_kind_has_a_generation_rule_matching_its_resources() {
    let config = PlanetConfig::bundled().unwrap();
    for slot in &config.slots {
        assert!(slot.kind.generation_implemented());
        assert_eq!(
            ResourceKind::of_region_kind(slot.kind).unwrap(),
            slot.resources
        );
        let region = config.generate_region(1, slot.number).unwrap();
        assert_eq!(region.truth().kind(), slot.kind);
    }
}

fn land_composition(region: &Region) -> std::collections::BTreeMap<Geology, f64> {
    let truth = region.truth();
    let terrain = truth.terrain();
    let level = terrain
        .lake_geometry(truth.lakes()[0].stock.water)
        .unwrap()
        .surface_elevation_mm;
    let mut counts = std::collections::BTreeMap::new();
    let mut land = 0.0;
    for cell in terrain.cells() {
        if terrain.elevation_mm(cell).unwrap() >= level {
            land += 1.0;
            *counts
                .entry(terrain.geology_at(cell).unwrap())
                .or_insert(0.0) += 1.0;
        }
    }
    counts.values_mut().for_each(|v| *v = *v * 100.0 / land);
    counts
}

#[test]
fn planet_summaries_match_the_generated_regions() {
    let config = PlanetConfig::bundled().unwrap();
    for number in 1..=6 {
        let slot = config.slot(number).unwrap();
        for seed in [1, 2, 0x4348_454d, 99, 12345] {
            let region = config.generate_region(seed, number).unwrap();
            let actual = land_composition(&region);
            for (geology, percent) in &slot.geology {
                let got = actual.get(geology).copied().unwrap_or(0.0);
                assert!(
                    (got - f64::from(*percent)).abs() <= 5.0,
                    "slot {number} seed {seed} {geology:?}: {got:.1}% vs {percent}%"
                );
            }
            let minerals: Vec<_> = region
                .truth()
                .deposits()
                .iter()
                .map(|d| d.mineral)
                .collect();
            assert_eq!(minerals, slot.kind.deposit_minerals());
            if number > 1 {
                assert_eq!(region.truth().cities()[0].population, slot.population);
                assert!(region.truth().sites().is_empty());
            }
        }
    }
}

#[test]
fn coastal_port_has_one_open_sea_edge_at_constant_level_and_standard_seawater() {
    let config = PlanetConfig::bundled().unwrap();
    let mut region = config.generate_region(0x4348_454d, 2).unwrap();
    let terrain = region.truth().terrain();
    let side = terrain.side();
    let sea = terrain.sea_level_mm().unwrap();
    assert_eq!(sea, config.sea_level_mm);
    let below = |x, z| {
        terrain
            .elevation_mm(chemifacta_world::Cell { x, z })
            .unwrap()
            < sea
    };
    // Southern edge under the sea, northern/eastern/western edges are land.
    assert!((0..side).all(|x| below(x, side - 1)));
    assert!((0..side).all(|x| !below(x, 0)));
    assert!((0..side / 2).all(|z| !below(0, z) && !below(side - 1, z)));
    let lake = &region.truth().lakes()[0];
    let geometry = terrain.lake_geometry(lake.stock.water).unwrap();
    assert_eq!(geometry.surface_elevation_mm, sea);
    assert_eq!(lake.stock.water, geometry.capacity);
    // Land + sea quadrature areas partition the region exactly.
    let catchment: u64 = region
        .truth()
        .rivers()
        .iter()
        .map(|r| r.catchment_area_m2)
        .sum();
    assert_eq!(
        catchment + geometry.surface_area_m2,
        u64::from(terrain.extent_m()).pow(2)
    );
    // Standard seawater: Millero et al. (2008) majors, mg per kg of water.
    let per_kg = |s| lake.stock.salts.amount(s).0 as f64 * 1000.0 / lake.stock.water.0 as f64;
    for (s, mg) in [
        (Substance::NaCl, 24802.0),
        (Substance::MgCl2, 5212.0),
        (Substance::CaCl2, 1183.0),
        (Substance::KCl, 789.0),
        (Substance::Na2SO4, 4157.0),
    ] {
        assert!((per_kg(s) - mg).abs() < 1.0, "{s:?}");
    }
    let total: f64 =
        lake.stock.salts.total().unwrap().0 as f64 * 1000.0 / lake.stock.water.0 as f64;
    // 35.165 g/kg solution = 36.45 g/kg water; minor ions (~0.29 g/kg) omitted.
    assert!((total - 36_143.0).abs() < 5.0);
    // Net evaporation is replaced by ocean inflow: level stays constant.
    for _ in 0..60 {
        region.advance_day().unwrap();
        let water = region.truth().lakes()[0].stock.water;
        assert_eq!(water, geometry.capacity);
    }
    assert!(region.truth().ledger().ocean_in.water.0 > 0);
    assert!(region.conservation_audit().unwrap().is_balanced());
    let restored = Region::load_json(&region.save_json().unwrap()).unwrap();
    assert_eq!(restored, region);
}

#[test]
fn coal_and_iron_hills_hold_coal_hematite_and_pyrite_on_their_hosts() {
    let config = PlanetConfig::bundled().unwrap();
    let region = config.generate_region(5, 3).unwrap();
    let truth = region.truth();
    assert!(truth.terrain().sea_level_mm().is_none());
    for d in truth.deposits() {
        let cell = truth.terrain().cell_at(d.position).unwrap();
        assert_eq!(
            truth.terrain().geology_at(cell),
            Some(d.mineral.host_geology())
        );
        assert!(d.grade_ppm().unwrap() > 0 && d.grade_ppm().unwrap() < 1_000_000);
    }
    let pyrite = truth
        .deposits()
        .iter()
        .find(|d| d.mineral == chemifacta_world::Mineral::Pyrite)
        .unwrap();
    assert!(pyrite.stock.amount(Substance::FeS2).0 > 0);
    assert_eq!(
        pyrite.stock.amount(Substance::S).0,
        0,
        "sulfur is bound in FeS2"
    );
    let mut region = region;
    for _ in 0..30 {
        region.advance_day().unwrap();
    }
    assert!(region.conservation_audit().unwrap().is_balanced());
    assert!(region.truth().lakes()[0].stock.water > WaterLiters(0));
}

#[test]
fn climate_zones_follow_the_aridity_index() {
    assert_eq!(
        ClimateZone::from_climate(280, 1250).unwrap(),
        ClimateZone::SemiArid
    );
    assert_eq!(
        ClimateZone::from_climate(700, 1000).unwrap(),
        ClimateZone::Humid
    );
    assert_eq!(
        ClimateZone::from_climate(120, 1800).unwrap(),
        ClimateZone::Arid
    );
    assert_eq!(
        ClimateZone::from_climate(10, 1000).unwrap(),
        ClimateZone::HyperArid
    );
    let mut text = include_str!("../../../../data/planet/planet.toml").to_owned();
    text = text.replacen("climate_zone = \"humid\"", "climate_zone = \"arid\"", 1);
    assert!(PlanetConfig::from_toml(&text).is_err());
}
