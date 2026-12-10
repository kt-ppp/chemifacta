//! W1.2 generation rules: volcanic field (4), alluvial plain (5), arid
//! plateau (6). Determinism, drainage, open-outlet water budget, 30-day
//! conservation, resource compositions, expedition reports, save/restore and a
//! planet with all six regions active.
use crate::support;
use chemifacta_environment::{Chemical, Phase};
use chemifacta_planet::*;
use chemifacta_world::{
    Cell, Grams, Mineral, Region, RegionKind, Substance, SurveyTarget, WaterLiters,
};
use support::*;

const SEEDS: [u64; 5] = [1, 2, 0x4348_454d, 99, 12345];

fn generate(seed: u64, number: RegionNumber) -> Region {
    PlanetConfig::bundled()
        .unwrap()
        .generate_region(seed, number)
        .unwrap()
}

fn rim(region: &Region) -> Vec<Cell> {
    let t = region.truth().terrain();
    let last = t.side() - 1;
    t.cells()
        .filter(|c| c.x == 0 || c.z == 0 || c.x == last || c.z == last)
        .collect()
}

#[test]
fn new_kinds_are_deterministic_per_seed() {
    for number in 4..=6 {
        let a = generate(7, number).save_json().unwrap();
        assert_eq!(a, generate(7, number).save_json().unwrap());
        assert_ne!(a, generate(8, number).save_json().unwrap());
    }
}

#[test]
fn drainage_is_valid_closed_basins_stay_closed_and_the_plain_has_an_outlet() {
    for number in 4..=6 {
        for seed in SEEDS {
            let region = generate(seed, number);
            let truth = region.truth();
            let t = truth.terrain();
            let lake = &truth.lakes()[0];
            assert_eq!(lake.minimum, t.minimum().unwrap());
            // Every cell but the terminal one drains strictly downhill (M10).
            for cell in t.cells() {
                match t.downstream(cell) {
                    Some(next) => {
                        assert!(t.elevation_mm(next).unwrap() < t.elevation_mm(cell).unwrap())
                    }
                    None => assert_eq!(cell, lake.minimum),
                }
            }
            for river in truth.rivers() {
                assert_eq!(river.path.last(), Some(&lake.minimum));
                for pair in river.path.windows(2) {
                    assert_eq!(t.downstream(pair[0]), Some(pair[1]));
                }
            }
            let geometry = t.lake_geometry(lake.stock.water).unwrap();
            let spill = t.spill_elevation_mm().unwrap();
            let lowest_rim = rim(&region)
                .into_iter()
                .min_by_key(|c| (t.elevation_mm(*c), *c))
                .unwrap();
            assert_eq!(t.elevation_mm(lowest_rim), Some(spill));
            // Lake + disjoint catchments = region area (quadrature).
            let catchments: u64 = truth.rivers().iter().map(|r| r.catchment_area_m2).sum();
            assert_eq!(
                catchments + geometry.surface_area_m2,
                u64::from(t.extent_m()).pow(2)
            );
            if truth.kind() == RegionKind::AlluvialPlain {
                // Open basin: the lake is full to the outlet sill, small, and
                // the outlet is on the southern edge, draining into the lake.
                assert_eq!(geometry.surface_elevation_mm, spill);
                assert_eq!(lake.stock.water, geometry.capacity);
                assert!(geometry.surface_area_m2 < 10_000_000);
                assert_eq!(lowest_rim.z, t.side() - 1);
                let below = t.downstream(lowest_rim).unwrap();
                assert!(t.elevation_mm(below).unwrap() < spill);
            } else {
                // Closed basin: the lake stays below its rim.
                assert!(geometry.surface_elevation_mm < spill);
                assert!(lake.minimum.x > 0 && lake.minimum.z > 0);
            }
        }
    }
}

#[test]
fn thirty_days_conserve_mass_and_the_plain_exports_through_its_outlet() {
    for number in 4..=6 {
        let mut region = generate(0x4348_454d, number);
        let initial = region.truth().lakes()[0].stock.clone();
        let capacity = region
            .truth()
            .terrain()
            .lake_geometry(WaterLiters(0))
            .unwrap()
            .capacity;
        for _ in 0..30 {
            let report = region.advance_day().unwrap();
            assert!(region.conservation_audit().unwrap().is_balanced());
            if number == 5 {
                // Steady flow-through: full every day, inflow leaves by the
                // outlet, recorded on the boundary ledger with its salts.
                let day = &report.lakes[0];
                assert_eq!(day.after.water, capacity);
                assert!(day.spill.water.0 > 0);
                assert_eq!(
                    day.before.water.0 + day.runoff.water.0 + day.precipitation.0,
                    day.after.water.0 + day.evaporation.0 + day.spill.water.0
                );
            }
        }
        let ledger = region.truth().ledger();
        let lake = &region.truth().lakes()[0];
        if number == 5 {
            assert!(ledger.water_spilled.0 > 0);
            assert!(ledger.salts_spilled.total().unwrap().0 > 0);
            // Steady state: the lake salinity stays within 2% of the start.
            let before = initial.salts.total().unwrap().0 as f64 / initial.water.0 as f64;
            let after = lake.stock.salts.total().unwrap().0 as f64 / lake.stock.water.0 as f64;
            assert!((after / before - 1.0).abs() < 0.02, "{before} -> {after}");
        } else {
            assert_eq!(ledger.water_spilled.0, 0);
        }
    }
}

#[test]
fn deposits_and_waters_have_the_documented_compositions() {
    let pumice_ppm = [
        (Substance::SiO2, 744_630),
        (Substance::Al2O3, 135_694),
        (Substance::Na2O, 36_301),
        (Substance::K2O, 43_970),
        (Substance::CaO, 11_657),
        (Substance::Fe2O3, 27_748),
    ];
    assert_eq!(pumice_ppm.iter().map(|p| p.1).sum::<u32>(), 1_000_000);
    for seed in SEEDS {
        for number in 4..=6 {
            let region = generate(seed, number);
            let truth = region.truth();
            assert_eq!(
                truth
                    .deposits()
                    .iter()
                    .map(|d| d.mineral)
                    .collect::<Vec<_>>(),
                truth.kind().deposit_minerals()
            );
            for d in truth.deposits() {
                let total = d.stock.total().unwrap().0;
                let parts: u64 = d.stock.components().values().map(|g| g.0).sum();
                assert_eq!(parts, total);
                let cell = truth.terrain().cell_at(d.position).unwrap();
                assert_eq!(
                    truth.terrain().geology_at(cell),
                    Some(d.mineral.host_geology())
                );
                let grade = d.grade_ppm().unwrap();
                match d.mineral {
                    Mineral::Pumice => {
                        assert_eq!(d.stock.components().len(), 6);
                        for (s, ppm) in pumice_ppm {
                            let got = d.stock.fraction_ppm(s).unwrap();
                            assert!(got.abs_diff(ppm) <= 1, "{s:?} {got} vs {ppm}");
                        }
                    }
                    Mineral::NativeSulfur => assert!((300_000..=600_000).contains(&grade)),
                    Mineral::Clay => {
                        assert!((400_000..=750_000).contains(&grade));
                        assert!(d.stock.amount(Substance::SiO2).0 > 0);
                    }
                    Mineral::RiverSand => {
                        assert!((750_000..=950_000).contains(&grade));
                        assert!(d.stock.amount(Substance::Kaolinite).0 > 0);
                        // Sand bars sit on a mapped channel.
                        assert!(truth.rivers().iter().any(|r| r.path.contains(&cell)));
                    }
                    Mineral::Nitratine => assert!((60_000..=150_000).contains(&grade)),
                    Mineral::Borax => assert!((150_000..=400_000).contains(&grade)),
                    Mineral::Atacamite => assert!((15_000..=50_000).contains(&grade)),
                    // MET3a-2: galena of the carbonate hills, 15-30 % of the ore.
                    Mineral::Galena => assert!((150_000..=300_000).contains(&grade)),
                    // MET2b-2: chalcopyrite of the arid plateau, 15-25 % of the
                    // ore, with pyrite, calcite and clay as companions and a
                    // trace of silver sulfide.
                    Mineral::Chalcopyrite => {
                        assert!((150_000..=250_000).contains(&grade));
                        assert!(
                            d.stock
                                .fraction_ppm(Substance::FeS2)
                                .unwrap()
                                .abs_diff(180_000)
                                <= 1
                        );
                        assert!(d.stock.amount(Substance::SilverSulfide).0 > 0);
                    }
                    // ADV1f: nickel sulfide of the arid plateau, 3-8 % of
                    // the ore, with 20 % pyrite.
                    Mineral::Millerite => {
                        assert!((30_000..=80_000).contains(&grade));
                        assert!(
                            d.stock
                                .fraction_ppm(Substance::FeS2)
                                .unwrap()
                                .abs_diff(200_000)
                                <= 1
                        );
                    }
                    // MET5: cinnabar of the volcanic field, HgS 2-9 % of the ore (the grade
                    // draw is 20 000-70 000 ppm of the deposit before the companions), with
                    // 2 % pyrite.
                    Mineral::Cinnabar => {
                        assert!((20_000..=90_000).contains(&grade), "{grade}");
                        assert!(
                            d.stock
                                .fraction_ppm(Substance::FeS2)
                                .unwrap()
                                .abs_diff(20_000)
                                <= 1
                        );
                    }
                    // MET6: the silver vein of the volcanic field, Ag2S 0.10-0.30 % of the ore
                    // (the grade draw is 1 000-3 000 ppm), with 2 % pyrite.
                    Mineral::Acanthite => {
                        assert!((1_000..=3_000).contains(&grade), "{grade}");
                        assert!(
                            d.stock
                                .fraction_ppm(Substance::FeS2)
                                .unwrap()
                                .abs_diff(20_000)
                                <= 1
                        );
                    }
                    other => panic!("unexpected {other:?}"),
                }
            }
        }
        // The volcanic field's hot spring: cited composition, own brook.
        let region = generate(seed, 4);
        let truth = region.truth();
        let (water, temperature, discharge) = chemifacta_world::hot_spring_water().unwrap();
        assert_eq!(truth.springs().len(), 1);
        let spring = &truth.springs()[0];
        assert_eq!(spring.mg_per_liter, water);
        assert_eq!(spring.temperature_millikelvin, 349_150);
        assert_eq!((temperature, discharge), (349_150, 172_800));
        assert_eq!(
            water.iter().map(|(s, mg)| (*s, *mg)).collect::<Vec<_>>(),
            vec![
                (Substance::NaCl, 848),
                (Substance::MgCl2, 1),
                (Substance::CaCl2, 8),
                (Substance::Na2SO4, 104),
                (Substance::KCl, 130),
            ]
        );
        let brook = truth
            .rivers()
            .iter()
            .find(|r| r.id == spring.river)
            .unwrap();
        assert_eq!(brook.catchment_area_m2, 0);
        assert_eq!(
            truth.terrain().cell_at(spring.position),
            brook.path.first().copied()
        );
        assert!(generate(seed, 5).truth().springs().is_empty());
        assert!(generate(seed, 6).truth().springs().is_empty());
    }
}

#[test]
fn hot_spring_sample_is_spring_water_and_its_solutes_reach_the_lake_budget() {
    let mut region = generate(0x4348_454d, 4);
    let spring = region.truth().springs()[0].clone();
    assert_eq!(
        region.surface_target(spring.position).unwrap(),
        SurveyTarget::River(spring.river)
    );
    region
        .sample_surface(spring.position, Grams(1), WaterLiters(1000))
        .unwrap_err();
    region
        .sample_surface(spring.position, Grams(1), WaterLiters(10))
        .unwrap();
    // The aliquot is matched in and out on the boundary ledger (SX1 rule).
    let water = &region.truth().ledger().river_samples_in;
    assert_eq!(water.water, WaterLiters(10));
    for (s, mg) in &spring.mg_per_liter {
        assert_eq!(water.salts.amount(*s).0, u64::from(*mg) * 10 / 1000);
    }
    assert!(region.conservation_audit().unwrap().is_balanced());
    // The spring's KCl only enters the lake through its branch's runoff.
    let budget_kcl = region
        .truth()
        .rivers()
        .iter()
        .filter(|r| r.catchment_area_m2 > 0)
        .filter(|r| r.weathering_mg_per_liter.contains_key(&Substance::KCl))
        .count();
    assert_eq!(budget_kcl, 1);
}

#[test]
fn every_world_substance_is_identified_by_the_chemistry_core() {
    // Hill-order formula identity via chemifacta-core's parser.
    let expected = [
        (Substance::Al2O3, "Al2O3"),
        (Substance::Na2O, "Na2O"),
        (Substance::K2O, "K2O"),
        (Substance::CaO, "CaO"),
        (Substance::Kaolinite, "Al2H4O9Si2"),
        (Substance::NaNO3, "NNaO3"),
        (Substance::Borax, "B4H20Na2O17"),
        (Substance::Atacamite, "ClCu2H3O3"),
        (Substance::Galena, "PbS"),
        (Substance::SilverSulfide, "Ag2S"),
        (Substance::Chalcopyrite, "CuFeS2"),
    ];
    for s in Substance::ALL {
        Chemical::new(s.formula(), Phase::Solid).unwrap();
    }
    for (s, hill) in expected {
        assert_eq!(
            Chemical::new(s.formula(), Phase::Solid).unwrap().formula(),
            hill
        );
    }
}

#[test]
fn expedition_reports_for_new_kinds_are_summaries_only() {
    let mut world = planet(SEED);
    let config = world.config().clone();
    for number in 4..=6 {
        world.send_expedition(number).unwrap();
    }
    advance_until(&mut world, |w| {
        (4..=6).all(|n| w.knowledge().region(n).unwrap().stage == KnowledgeStage::Surveyed)
    });
    for number in 4..=6 {
        let slot = config.slot(number).unwrap();
        let report = world
            .knowledge()
            .region(number)
            .unwrap()
            .report
            .clone()
            .unwrap();
        assert_eq!(report.climate_zone, slot.climate_zone);
        assert_eq!(report.resources, slot.resources);
        assert_eq!(report.geology, slot.geology[..2].to_vec());
        let json = serde_json::to_string(&report).unwrap();
        for hidden in [
            "position",
            "x_m",
            "depth",
            "grade",
            "ppm",
            "mass",
            "stock",
            "discharge",
            "mg_per",
        ] {
            assert!(!json.contains(hidden), "{hidden} in {json}");
        }
        assert!(world.region(number).is_err());
    }
}

#[test]
fn new_kinds_save_and_restore_bit_identically() {
    for number in 4..=6 {
        let mut region = generate(3, number);
        for _ in 0..10 {
            region.advance_day().unwrap();
        }
        let bytes = region.save_json().unwrap();
        let mut restored = Region::load_json(&bytes).unwrap();
        assert_eq!(restored.save_json().unwrap(), bytes);
        for _ in 0..5 {
            region.advance_day().unwrap();
            restored.advance_day().unwrap();
        }
        assert_eq!(region.save_json().unwrap(), restored.save_json().unwrap());
        // A volcanic save whose spring disagrees with its brook is rejected.
        if number == 4 {
            let text = String::from_utf8(bytes).unwrap();
            let broken = text.replacen(
                "\"discharge_liters_per_day\":172800",
                "\"discharge_liters_per_day\":0",
                1,
            );
            assert_ne!(broken, text);
            assert!(Region::load_json(broken.as_bytes()).is_err());
        }
    }
}

#[test]
fn a_planet_with_all_six_regions_runs_thirty_days_conserved() {
    let mut world = planet(SEED);
    open(&mut world, 2, BaseKind::ResearchStation);
    open(&mut world, 3, BaseKind::ResearchStation);
    open(&mut world, 4, BaseKind::ResearchStation);
    open(&mut world, 5, BaseKind::FactorySite);
    open(&mut world, 6, BaseKind::PilotBase);
    assert_eq!(world.regions().len(), 6);
    let exported_before = outlet_water(&world);
    for _ in 0..30 {
        world.advance_day().unwrap();
        let audit = world.conservation_audit().unwrap();
        assert!(audit.balanced);
        assert!(audit.regions.values().all(|r| r.balanced));
    }
    for number in 1..=6 {
        assert_eq!(
            world.region(number).unwrap().region().truth().day(),
            world.day()
        );
    }
    // After the base, the environment model owns the plain's lake; its
    // overflow leaves the region on the environment boundary ledger.
    let exported = outlet_water(&world);
    assert!(exported > exported_before);
    let bytes = world.save_json().unwrap();
    let restored = World::load_json(&bytes).unwrap();
    assert_eq!(restored.save_json().unwrap(), bytes);
}

fn outlet_water(world: &World) -> u128 {
    world
        .region(5)
        .unwrap()
        .industry()
        .environment()
        .ledger()
        .water_exports
        .water_mass()
        .0
}
